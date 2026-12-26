use std::{
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

use chrono::Utc;
use iced::futures::SinkExt;
use sf_api::{
    error::SFError,
    gamestate::{GameState, character::*},
    session::*,
};
use tokio::{
    sync::{RwLock, mpsc::unbounded_channel},
    task::JoinHandle,
    time::sleep,
};

use crate::{message::CrawlingMessage, *};

/// Internal worker output. Queue-only progress is kept out of the app message
/// bus; the service still snapshots the queue for the UI, but no no-op
/// `PageCrawled`/`CrawlerIdle` messages are sent.
enum WorkerEvent {
    Progress,
    Message(Box<Message>),
}

#[derive(Clone)]
pub struct Crawler {
    pub que: Arc<Mutex<WorkerQue>>,
    pub state: Arc<CrawlerState>,
    pub server_id: ServerID,
}

impl Crawler {
    async fn crawl(&mut self) -> Option<WorkerEvent> {
        let action = {
            // The action selection is in a separate scope to immediately drop
            // the guard before awaiting the network.
            let mut lock = self.que.lock().unwrap();
            lock.next_action()
        };

        use sf_api::command::Command;
        let session = self.state.session.read().await;
        match &action {
            CrawlAction::Wait => {
                drop(session);
                sleep(Duration::from_secs(1)).await;
                None
            }
            CrawlAction::Page(page, _) => {
                let cmd = Command::HallOfFamePage { page: *page };
                let resp = match session.send_command_raw(&cmd).await {
                    Ok(resp) => resp,
                    Err(e) => {
                        let error = CrawlerError::from_err(e);
                        if error == CrawlerError::RateLimit {
                            sleep_until_rate_limit_reset().await;
                        }
                        return Some(WorkerEvent::Message(Box::new(
                            Message::Crawling(CrawlingMessage::CrawlerUnable {
                                server: self.server_id,
                                action,
                                error,
                            }),
                        )));
                    }
                };
                drop(session);
                let mut gs = self.state.gs.lock().unwrap();
                if let Err(e) = gs.update(resp) {
                    let error = CrawlerError::from_err(e);
                    return Some(WorkerEvent::Message(Box::new(
                        Message::Crawling(CrawlingMessage::CrawlerUnable {
                            server: self.server_id,
                            action,
                            error,
                        }),
                    )));
                };

                let players: Vec<PagePlayer> = gs
                    .hall_of_fames
                    .players
                    .drain(..)
                    .map(|acc| PagePlayer {
                        name: acc.name,
                        level: acc.level,
                        has_guild: acc.guild.is_some(),
                    })
                    .collect();
                drop(gs);
                self.que.lock().unwrap().apply_page(*page, players);
                Some(WorkerEvent::Progress)
            }
            CrawlAction::Character(name, que_id) => {
                let cmd = Command::ViewPlayer {
                    ident: name.clone(),
                };
                let resp = match session.send_command_raw(&cmd).await {
                    Ok(resp) => resp,
                    Err(e) => {
                        let error = CrawlerError::from_err(e);
                        if error == CrawlerError::RateLimit {
                            sleep_until_rate_limit_reset().await;
                        }
                        return Some(WorkerEvent::Message(Box::new(
                            Message::Crawling(CrawlingMessage::CrawlerUnable {
                                server: self.server_id,
                                action,
                                error,
                            }),
                        )));
                    }
                };
                drop(session);
                let mut gs = self.state.gs.lock().unwrap();
                if let Err(e) = gs.update(&resp) {
                    let error = CrawlerError::from_err(e);
                    return Some(WorkerEvent::Message(Box::new(
                        Message::Crawling(CrawlingMessage::CrawlerUnable {
                            server: self.server_id,
                            action,
                            error,
                        }),
                    )));
                }

                let character = match gs.lookup.remove_name(name) {
                    Some(player) => {
                        let equipment = player
                            .equipment
                            .0
                            .as_array()
                            .iter()
                            .flatten()
                            .filter_map(|a| a.equipment_ident())
                            .collect();
                        let stats = player
                            .attribute_basis
                            .as_array()
                            .iter()
                            .sum::<u32>()
                            + player
                                .attribute_additions
                                .as_array()
                                .iter()
                                .sum::<u32>();
                        CharacterInfo {
                            equipment,
                            name: player.name,
                            uid: player.player_id,
                            level: player.level,
                            fetch_date: Some(Utc::now().date_naive()),
                            stats: Some(stats),
                            class: Some(player.class),
                        }
                    }
                    None => {
                        drop(gs);
                        self.que
                            .lock()
                            .unwrap()
                            .mark_missing_character(name, *que_id);
                        return Some(WorkerEvent::Message(Box::new(
                            Message::Crawling(
                                CrawlingMessage::CrawlerNoPlayerResult,
                            ),
                        )));
                    }
                };
                drop(gs);
                self.que.lock().unwrap().finish_character(&character.name);
                Some(WorkerEvent::Message(Box::new(Message::Crawling(
                    CrawlingMessage::CharacterCrawled {
                        server: self.server_id,
                        que_id: *que_id,
                        character,
                    },
                ))))
            }
            CrawlAction::InitTodo => {
                drop(session);
                let gs = self.state.gs.lock().unwrap();
                let pages = (gs.hall_of_fames.players_total as usize)
                    .div_ceil(PER_PAGE);
                drop(gs);
                self.que.lock().unwrap().init_todo(pages);
                Some(WorkerEvent::Progress)
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct CrawlerHandle {
    commands: tokio::sync::mpsc::UnboundedSender<CrawlerCommand>,
}

impl CrawlerHandle {
    pub fn mutate(&self, f: impl FnOnce(&mut WorkerQue) + Send + 'static) {
        let _ = self.commands.send(CrawlerCommand::Mutate(Box::new(f)));
    }

    pub fn replace_queue(&self, que: WorkerQue) {
        let _ = self
            .commands
            .send(CrawlerCommand::ReplaceQueue(Box::new(que)));
    }

    pub fn set_threads(&self, threads: usize) {
        let _ = self.commands.send(CrawlerCommand::SetThreads(threads));
    }

    pub fn relog(&self) {
        let _ = self.commands.send(CrawlerCommand::Relog);
    }
}

pub enum CrawlerCommand {
    Mutate(Box<dyn FnOnce(&mut WorkerQue) + Send>),
    ReplaceQueue(Box<WorkerQue>),
    SetThreads(usize),
    Relog,
}

fn spawn_crawler_worker(
    que: Arc<Mutex<WorkerQue>>,
    state: Arc<CrawlerState>,
    server_id: ServerID,
    events: tokio::sync::mpsc::UnboundedSender<WorkerEvent>,
) -> JoinHandle<()> {
    let mut crawler = Crawler {
        que,
        state,
        server_id,
    };
    tokio::spawn(async move {
        loop {
            let Some(event) = crawler.crawl().await else {
                continue;
            };
            if events.send(event).is_err() {
                break;
            }
        }
    })
}

fn resize_workers(
    workers: &mut Vec<JoinHandle<()>>,
    target: usize,
    que: &Arc<Mutex<WorkerQue>>,
    state: &Arc<CrawlerState>,
    server_id: ServerID,
    events: &tokio::sync::mpsc::UnboundedSender<WorkerEvent>,
) {
    while workers.len() > target {
        if let Some(worker) = workers.pop() {
            worker.abort();
        }
    }
    while workers.len() < target {
        workers.push(spawn_crawler_worker(
            que.clone(),
            state.clone(),
            server_id,
            events.clone(),
        ));
    }
}

pub fn start_crawler_service(
    server_id: ServerID,
    que: WorkerQue,
    state: Arc<CrawlerState>,
    threads: usize,
) -> (
    CrawlerHandle,
    impl iced::futures::Stream<Item = Message> + Send + use<>,
) {
    let que = Arc::new(Mutex::new(que));
    let (commands, mut command_rx) = unbounded_channel();
    let (event_tx, mut event_rx) = unbounded_channel::<WorkerEvent>();
    let handle = CrawlerHandle { commands };

    let stream = iced::stream::channel(64, async move |mut output| {
        let mut workers = Vec::new();
        resize_workers(
            &mut workers, threads, &que, &state, server_id, &event_tx,
        );

        loop {
            tokio::select! {
                command = command_rx.recv() => {
                    let Some(command) = command else {
                        break;
                    };
                    match command {
                        CrawlerCommand::Mutate(f) => {
                            let snapshot = {
                                let mut guard = que.lock().unwrap();
                                f(&mut guard);
                                guard.clone()
                            };
                            let msg = Message::Crawling(
                                CrawlingMessage::QueueUpdated {
                                    server: server_id,
                                    que: snapshot,
                                },
                            );
                            if output.send(msg).await.is_err() {
                                break;
                            }
                        }
                        CrawlerCommand::ReplaceQueue(new_que) => {
                            let snapshot = {
                                let mut guard = que.lock().unwrap();
                                *guard = *new_que;
                                guard.clone()
                            };
                            let msg = Message::Crawling(
                                CrawlingMessage::QueueUpdated {
                                    server: server_id,
                                    que: snapshot,
                                },
                            );
                            if output.send(msg).await.is_err() {
                                break;
                            }
                        }
                        CrawlerCommand::SetThreads(target) => {
                            resize_workers(
                                &mut workers,
                                target,
                                &que,
                                &state,
                                server_id,
                                &event_tx,
                            );
                        }
                        CrawlerCommand::Relog => {
                            let state = state.clone();
                            let events = event_tx.clone();
                            tokio::spawn(async move {
                                let mut session_lock = state.session.write().await;
                                loop {
                                    debug!("Relog crawler on {server_id}");
                                    let Ok(resp) = session_lock.login().await else {
                                        log::error!("Could not login crawler on {server_id}");
                                        sleep(Duration::from_millis(fastrand::u64(
                                            1000..3000,
                                        )))
                                        .await;
                                        continue;
                                    };
                                    let Ok(new_gs) = GameState::new(resp) else {
                                        log::error!("Could not parse GS for crawler on {server_id}");
                                        sleep(Duration::from_millis(fastrand::u64(
                                            1000..3000,
                                        )))
                                        .await;
                                        continue;
                                    };
                                    sleep(Duration::from_secs(5)).await;
                                    let mut gs = state.gs.lock().unwrap();
                                    *gs = new_gs;
                                    break;
                                }
                                drop(session_lock);
                                let _ = events.send(WorkerEvent::Message(
                                    Box::new(Message::Crawling(
                                        CrawlingMessage::CrawlerRevived {
                                            server_id,
                                        },
                                    )),
                                ));
                            });
                        }
                    }
                }
                Some(event) = event_rx.recv() => {
                    let snapshot = que.lock().unwrap().clone();
                    let update = Message::Crawling(
                        CrawlingMessage::QueueUpdated {
                            server: server_id,
                            que: snapshot,
                        },
                    );
                    if output.send(update).await.is_err() {
                        break;
                    }
                    if let WorkerEvent::Message(event) = event
                        && output.send(*event).await.is_err()
                    {
                        break;
                    }
                }
            }
        }

        for worker in workers {
            worker.abort();
        }
    });

    (handle, stream)
}

#[derive(Debug)]
pub struct CrawlerState {
    pub session: RwLock<Session>,
    pub gs: Mutex<GameState>,
}
impl CrawlerState {
    pub async fn try_login(
        name: String,
        server: ServerConnection,
    ) -> Result<Self, SFError> {
        let password = name.chars().rev().collect::<String>();
        let mut session = Session::new(&name, &password, server.clone());
        debug!("Logging in {name} on {}", session.server_url());
        if let Ok(resp) = session.login().await {
            debug!("Successfully logged in {name} on {}", session.server_url());
            let gs = GameState::new(resp)?;
            sleep(Duration::from_secs(3)).await;
            return Ok(Self {
                session: RwLock::new(session),
                gs: Mutex::new(gs),
            });
        };

        let all_races = [
            Race::Human,
            Race::Elf,
            Race::Dwarf,
            Race::Gnome,
            Race::Orc,
            Race::DarkElf,
            Race::Goblin,
            Race::Demon,
        ];

        let mut all_classes = vec![
            Class::Warrior,
            Class::Mage,
            Class::Scout,
            Class::Assassin,
            Class::BattleMage,
            Class::Berserker,
            Class::DemonHunter,
            Class::Druid,
            Class::Bard,
            Class::Necromancer,
        ];

        if session.server_url().as_str().contains("s27.") {
            all_classes = vec![Class::Warrior, Class::Mage, Class::Scout];
        }

        let mut rng = fastrand::Rng::new();
        let gender = rng.choice([Gender::Female, Gender::Male]).unwrap();
        let race = rng.choice(all_races).unwrap();
        let class = rng.choice(all_classes).unwrap();
        debug!(
            "Registering new crawler account {name} on {}",
            session.server_url()
        );

        let (session, resp) = Session::register(
            &name,
            &password,
            server.clone(),
            gender,
            race,
            class,
        )
        .await?;
        let gs = GameState::new(resp)?;

        debug!("Registered {name} successfull {}", session.server_url());

        Ok(Self {
            session: RwLock::new(session),
            gs: Mutex::new(gs),
        })
    }
}

async fn sleep_until_rate_limit_reset() {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .expect("Time went backwards");

    let mut timeout = 60 - (now.as_secs() % 60);

    if timeout == 0 || timeout == 59 {
        timeout = 1;
    }

    // make sure we dont cause a thundering herd (everyone sending requests at
    // exactly :00s)
    timeout += fastrand::u64(1..40);

    sleep(Duration::from_secs(timeout)).await;
}
