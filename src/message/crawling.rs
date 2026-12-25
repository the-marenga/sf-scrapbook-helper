use std::{sync::Arc, time::Duration};

use chrono::Local;
use iced::Task;
use log::{error, trace, warn};
use sf_api::gamestate::GameState;
use tokio::time::sleep;

use crate::{
    backup::{RestoreData, restore_backup},
    crawler::CrawlerError,
    *,
};

use super::Message as AppMessage;

#[derive(Debug, Clone)]
pub enum Message {
    CrawlerSetMinMax {
        server: ServerID,
        min: u32,
        max: u32,
    },
    CrawlerSetOnlyInGuild {
        server: ServerID,
        only_in_guild: bool,
    },
    CrawlerSetThreads {
        server: ServerID,
        new_count: usize,
    },
    OrderChange {
        server: ServerID,
        new: CrawlingOrder,
    },
    ClearHof(ServerID),
    SaveHoF(ServerID),
    BackupRes {
        server: ServerID,
        error: Option<String>,
    },
    ResetCrawling {
        server: ServerID,
        status: Box<RestoreData>,
    },
    PageCrawled,
    CharacterCrawled {
        server: ServerID,
        que_id: QueID,
        character: CharacterInfo,
    },
    CrawlerDied {
        server: ServerID,
        error: String,
    },
    CrawlerIdle,
    CrawlerNoPlayerResult,
    CrawlerUnable {
        server: ServerID,
        action: CrawlAction,
        error: CrawlerError,
    },
    CrawlerRevived {
        server_id: ServerID,
    },
    CrawlerStartup {
        server: ServerID,
        state: Arc<CrawlerState>,
    },
}

impl Helper {
    pub(super) fn handle_crawling(
        &mut self,
        message: Message,
    ) -> Task<AppMessage> {
        match message {
            Message::CrawlerSetMinMax { server, min, max } => {
                let Some(server) = self.servers.get_mut(&server) else {
                    return Task::none();
                };
                if let CrawlingStatus::Crawling { que, .. } = &server.crawling {
                    let mut que = que.lock().unwrap();
                    que.min_level = min.max(1);
                    que.max_level = max.max(min).min(9999);

                    debug!(
                        "Changed MinMax to {}/{}",
                        que.min_level, que.max_level
                    );
                    let mut to_remove = IntSet::default();
                    for (lvl, _) in
                        que.lvl_skipped_accounts.range(0..que.min_level)
                    {
                        to_remove.insert(*lvl);
                    }
                    for (lvl, _) in
                        que.lvl_skipped_accounts.range(que.max_level + 1..)
                    {
                        to_remove.insert(*lvl);
                    }
                    for lvl in to_remove {
                        let Some(mut todo) =
                            que.lvl_skipped_accounts.remove(&lvl)
                        else {
                            continue;
                        };
                        que.todo_accounts.append(&mut todo);
                    }
                }
            }
            Message::CrawlerSetOnlyInGuild {
                server,
                only_in_guild,
            } => {
                let Some(server) = self.servers.get_mut(&server) else {
                    return Task::none();
                };
                if let CrawlingStatus::Crawling { que, .. } = &server.crawling {
                    let mut que = que.lock().unwrap();
                    que.only_in_guild = only_in_guild;
                    if !only_in_guild {
                        que.drain_guild_skipped();
                    }
                }
            }
            Message::CrawlerSetThreads {
                server: server_id,
                new_count,
            } => {
                let new_count = new_count.clamp(0, self.config.max_threads);
                let Some(server) = self.servers.get_mut(&server_id) else {
                    return Task::none();
                };

                return server.set_threads(new_count, &self.config.base_name);
            }
            Message::OrderChange { server, new } => {
                let Some(server) = self.servers.get_mut(&server) else {
                    return Task::none();
                };
                if let CrawlingStatus::Crawling { que, .. } = &server.crawling {
                    let mut que = que.lock().unwrap();
                    que.order = new;
                    new.apply_order(&mut que.todo_pages);
                }
            }
            Message::ClearHof(server_id) => {
                let Some(server) = self.servers.get_mut(&server_id) else {
                    return Task::none();
                };

                let Some(tp) = server.accounts.iter().find_map(|(_, b)| {
                    match &*b.status.lock().unwrap() {
                        AccountStatus::LoggingInAgain
                        | AccountStatus::LoggingIn
                        | AccountStatus::FatalError(_) => None,
                        AccountStatus::Idle(_, gs)
                        | AccountStatus::Busy(gs, _) => {
                            Some(gs.hall_of_fames.players_total)
                        }
                    }
                }) else {
                    return Task::none();
                };

                let tp = (tp as usize).div_ceil(PER_PAGE);

                let id = server.ident.id;

                return Task::perform(
                    async move { Box::new(restore_backup(None, tp).await) },
                    move |res| {
                        AppMessage::Crawling(Message::ResetCrawling {
                            server: id,
                            status: res,
                        })
                    },
                );
            }
            Message::SaveHoF(server_id) => {
                let Some(server) = self.servers.get(&server_id) else {
                    return Task::none();
                };

                let CrawlingStatus::Crawling {
                    que, player_info, ..
                } = &server.crawling
                else {
                    return Task::none();
                };

                let lock = que.lock().unwrap();
                let backup = lock.create_backup(player_info);
                drop(lock);
                let id = server.ident.id;
                let ident = server.ident.ident.to_string();

                return Task::perform(
                    async move { backup.write(&ident).await },
                    move |res| {
                        AppMessage::Crawling(Message::BackupRes {
                            server: id,
                            error: res.err().map(|a| a.to_string()),
                        })
                    },
                );
            }
            Message::BackupRes { server, error } => {
                if let Some(error) = error {
                    warn!("Failed to save backup for {server}: {error}");
                }
            }
            Message::ResetCrawling {
                server: server_id,
                status,
            } => {
                let Some(server) = self.servers.get_mut(&server_id) else {
                    return Task::none();
                };

                let mut commands = vec![];
                match &mut server.crawling {
                    CrawlingStatus::Waiting | CrawlingStatus::Restoring => {
                        server.crawling = status.into_status();
                        commands.push(server.set_threads(
                            self.config.start_threads, &self.config.base_name,
                        ));
                    }
                    CrawlingStatus::Crawling {
                        que_id,
                        que,
                        player_info,
                        equipment,
                        last_update,
                        recent_failures,
                        naked,
                        threads: _,
                        crawling_session: _,
                    } => {
                        let mut que = que.lock().unwrap();
                        que.que_id = status.que_id;
                        que.todo_accounts = status.todo_accounts;
                        que.todo_pages = status.todo_pages;
                        que.invalid_accounts = status.invalid_accounts;
                        que.invalid_pages = status.invalid_pages;
                        que.order = status.order;
                        que.guild_skipped_accounts.clear();
                        que.in_flight_pages = vec![];
                        que.in_flight_accounts = Default::default();
                        *que_id = status.que_id;
                        *naked = status.naked;
                        *player_info = status.player_info;
                        *equipment = status.equipment;
                        *last_update = Local::now();
                        recent_failures.clear();
                        drop(que);
                    }
                    CrawlingStatus::CrawlingFailed(_) => {
                        return Task::none();
                    }
                }

                let CrawlingStatus::Crawling { .. } = &server.crawling else {
                    return Task::none();
                };

                let todo: Vec<_> =
                    server.accounts.values().map(|a| a.ident).collect();
                for acc in todo {
                    commands.push(super::account::update_best(
                        &mut self.servers, &self.config, acc, false,
                    ));
                }
                return Task::batch(commands);
            }
            Message::PageCrawled => {
                // Gets handled in crawling
            }
            Message::CharacterCrawled {
                server,
                que_id,
                character,
            } => {
                let Some(server) = self.servers.get_mut(&server) else {
                    return Task::none();
                };

                trace!("{} crawled {}", server.ident.ident, character.name);

                let CrawlingStatus::Crawling {
                    player_info,
                    equipment,
                    que_id: crawl_que_id,
                    last_update,
                    que,
                    recent_failures,
                    naked,
                    ..
                } = &mut server.crawling
                else {
                    return Task::none();
                };

                let crawler_finished = {
                    let mut lock = que.lock().unwrap();
                    lock.in_flight_accounts.remove(&character.name);
                    lock.todo_pages.is_empty() && lock.todo_accounts.is_empty()
                };

                if *crawl_que_id != que_id {
                    // This was crawled for an outdated que version (we cleared
                    // the que)
                    return Task::none();
                }

                // We were able to make this request, so something must work
                recent_failures.clear();

                *last_update = Local::now();

                handle_new_char_info(character, equipment, player_info, naked);

                if crawler_finished {
                    let mut commands = vec![];
                    let todo: Vec<_> =
                        server.accounts.values().map(|a| a.ident).collect();
                    for acc in todo {
                        commands.push(super::account::update_best(
                            &mut self.servers, &self.config, acc, false,
                        ));
                    }
                    return Task::batch(commands);
                }

                if let View::Account { ident, .. } = self.current_view
                    && let Some(current) =
                        server.accounts.get_mut(&ident.account)
                {
                    let ident = current.ident;
                    return super::account::update_best(
                        &mut self.servers, &self.config, ident, true,
                    );
                }
            }
            Message::CrawlerDied { server, error } => {
                log::error!("Crawler died on {server} - {error}");

                let Some(server) = self.servers.get_mut(&server) else {
                    return Task::none();
                };
                server.crawling = CrawlingStatus::CrawlingFailed(error)
            }
            Message::CrawlerIdle => {}
            Message::CrawlerNoPlayerResult => {
                // Maybe we want to count this as an error?
                warn!("No player result");
            }
            Message::CrawlerUnable {
                server: server_id,
                action,
                error,
            } => {
                let Some(server) = self.servers.get_mut(&server_id) else {
                    return Task::none();
                };
                let CrawlingStatus::Crawling {
                    que_id,
                    que,
                    recent_failures,
                    crawling_session,
                    ..
                } = &mut server.crawling
                else {
                    return Task::none();
                };

                let mut lock = que.lock().unwrap();
                match &action {
                    CrawlAction::Wait | CrawlAction::InitTodo => {}
                    CrawlAction::Page(a, b) => {
                        if *b != *que_id {
                            return Task::none();
                        }
                        lock.in_flight_pages.retain(|x| x != a);
                        if error == CrawlerError::RateLimit {
                            lock.todo_pages.push(*a);
                            return Task::none();
                        } else {
                            lock.invalid_pages.push(*a);
                        }
                    }
                    CrawlAction::Character(a, b) => {
                        if *b != *que_id {
                            return Task::none();
                        }
                        lock.in_flight_accounts.remove(a);
                        if error == CrawlerError::RateLimit {
                            lock.todo_accounts.push(a.clone());
                            return Task::none();
                        } else {
                            lock.invalid_accounts.push(a.clone());
                        }
                    }
                }

                match error {
                    CrawlerError::NotFound => {
                        return Task::none();
                    }
                    CrawlerError::Generic(err) => warn!(
                        "Crawler was unable to complete: '{action}' on {} -> \
                         {err}",
                        server.ident.id
                    ),
                    CrawlerError::RateLimit => {}
                }

                recent_failures.push(action);

                if recent_failures.len() != 10 {
                    return Task::none();
                }
                debug!("Restarting crawler on {}", server.ident.ident);

                // The last 10 command failed consecutively. This means there
                // is some sort of issue with either the internet connection, or
                // the session. To resolve this, we try to login the crawler
                // again.

                let Some(state) = crawling_session.clone() else {
                    return Task::none();
                };

                let id = server.ident.ident.clone();

                return Task::perform(
                    async move {
                        let mut session_lock = state.session.write().await;
                        loop {
                            debug!("Relog crawler on {}", id);
                            let Ok(resp) = session_lock.login().await else {
                                error!("Could not login crawler on {}", id);
                                sleep(Duration::from_millis(fastrand::u64(
                                    1000..3000,
                                )))
                                .await;
                                continue;
                            };
                            let Ok(new_gs) = GameState::new(resp) else {
                                error!(
                                    "Could not parse GS for crawler on {}",
                                    id
                                );
                                // we can not hold mutex guards accross awaits
                                sleep(Duration::from_millis(fastrand::u64(
                                    1000..3000,
                                )))
                                .await;
                                continue;
                            };
                            sleep(Duration::from_secs(5)).await;

                            let mut gs = state.gs.lock().unwrap();
                            *gs = new_gs;
                            return;
                        }
                    },
                    move |()| {
                        AppMessage::Crawling(Message::CrawlerRevived {
                            server_id,
                        })
                    },
                );
            }
            Message::CrawlerRevived { server_id } => {
                info!("Crawler revived");
                let Some(server) = self.servers.get_mut(&server_id) else {
                    return Task::none();
                };
                let CrawlingStatus::Crawling {
                    que,
                    recent_failures,
                    ..
                } = &mut server.crawling
                else {
                    return Task::none();
                };

                let mut que = que.lock().unwrap();

                let mut ok_pages = vec![];
                let mut ok_character = vec![];
                for action in recent_failures.drain(..) {
                    match action {
                        CrawlAction::Wait | CrawlAction::InitTodo => {}
                        CrawlAction::Page(page, que_id) => {
                            if que_id != que.que_id {
                                continue;
                            }
                            ok_pages.push(page);
                        }
                        CrawlAction::Character(name, que_id) => {
                            if que_id != que.que_id {
                                continue;
                            }
                            ok_character.push(name);
                        }
                    }
                }

                que.invalid_pages.retain(|a| !ok_pages.contains(a));
                que.invalid_accounts.retain(|a| !ok_character.contains(a));
                que.todo_accounts.append(&mut ok_character);
                que.todo_pages.append(&mut ok_pages);
            }
            Message::CrawlerStartup { server, state } => {
                let Some(server) = self.servers.get_mut(&server) else {
                    return Task::none();
                };

                let CrawlingStatus::Crawling {
                    crawling_session, ..
                } = &mut server.crawling
                else {
                    return Task::none();
                };
                *crawling_session = Some(state);
            }
        }
        Task::none()
    }
}
