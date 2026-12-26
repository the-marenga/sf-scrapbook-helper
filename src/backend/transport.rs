use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

use chrono::Utc;
use log::{debug, error};
use sf_api::{
    error::SFError,
    gamestate::{GameState, character::*},
    session::*,
};
use tokio::{sync::RwLock, time::sleep};

use crate::{
    PER_PAGE,
    domain::{
        crawl_queue::{CrawlerError, PagePlayer},
        hof::CharacterInfo,
        simulation::fighter_from_other_player,
    },
};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Network-facing operations of a crawler. The crawler service owns queue and
/// job state; a transport only executes one request and reports the result.
pub trait CrawlTransport: Send + Sync + 'static {
    fn fetch_page(
        &self,
        page: usize,
    ) -> BoxFuture<'_, Result<Vec<PagePlayer>, CrawlerError>>;

    fn fetch_character(
        &self,
        name: String,
    ) -> BoxFuture<'_, Result<Option<CharacterInfo>, CrawlerError>>;

    fn total_pages(&self) -> usize;

    /// Re-establish the crawler session and game state after repeated
    /// failures. Production transports retry until successful.
    fn relog(&self) -> BoxFuture<'_, ()>;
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

/// Production transport backed by `sf_api` sessions.
#[derive(Debug)]
pub struct SfTransport {
    state: Arc<CrawlerState>,
}

impl SfTransport {
    pub fn new(state: Arc<CrawlerState>) -> Self {
        Self { state }
    }
}

impl CrawlTransport for SfTransport {
    fn fetch_page(
        &self,
        page: usize,
    ) -> BoxFuture<'_, Result<Vec<PagePlayer>, CrawlerError>> {
        Box::pin(async move {
            use sf_api::command::Command;

            let cmd = Command::HallOfFamePage { page };
            let session = self.state.session.read().await;
            let resp = match session.send_command_raw(&cmd).await {
                Ok(resp) => resp,
                Err(e) => {
                    let error = CrawlerError::from_err(e);
                    if error == CrawlerError::RateLimit {
                        sleep_until_rate_limit_reset().await;
                    }
                    return Err(error);
                }
            };
            drop(session);

            let mut gs = self.state.gs.lock().unwrap();
            if let Err(e) = gs.update(resp) {
                return Err(CrawlerError::from_err(e));
            }
            let players = gs
                .hall_of_fames
                .players
                .drain(..)
                .map(|acc| PagePlayer {
                    name: acc.name,
                    level: acc.level,
                    has_guild: acc.guild.is_some(),
                })
                .collect();
            Ok(players)
        })
    }

    fn fetch_character(
        &self,
        name: String,
    ) -> BoxFuture<'_, Result<Option<CharacterInfo>, CrawlerError>> {
        Box::pin(async move {
            use sf_api::command::Command;

            let cmd = Command::ViewPlayer {
                ident: name.clone(),
            };
            let session = self.state.session.read().await;
            let resp = match session.send_command_raw(&cmd).await {
                Ok(resp) => resp,
                Err(e) => {
                    let error = CrawlerError::from_err(e);
                    if error == CrawlerError::RateLimit {
                        sleep_until_rate_limit_reset().await;
                    }
                    return Err(error);
                }
            };
            drop(session);

            let mut gs = self.state.gs.lock().unwrap();
            if let Err(e) = gs.update(&resp) {
                return Err(CrawlerError::from_err(e));
            }
            let Some(player) = gs.lookup.remove_name(&name) else {
                return Ok(None);
            };
            let equipment = player
                .equipment
                .0
                .as_array()
                .iter()
                .flatten()
                .filter_map(|a| a.equipment_ident())
                .collect();
            let stats = player.attribute_basis.as_array().iter().sum::<u32>()
                + player.attribute_additions.as_array().iter().sum::<u32>();
            let fighter = fighter_from_other_player(&player);
            Ok(Some(CharacterInfo {
                equipment,
                name: player.name,
                uid: player.player_id,
                level: player.level,
                fetch_date: Some(Utc::now().date_naive()),
                stats: Some(stats),
                class: Some(player.class),
                fighter: Some(Arc::new(fighter)),
            }))
        })
    }

    fn total_pages(&self) -> usize {
        let gs = self.state.gs.lock().unwrap();
        (gs.hall_of_fames.players_total as usize).div_ceil(PER_PAGE)
    }

    fn relog(&self) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            let mut session_lock = self.state.session.write().await;
            loop {
                debug!("Relog crawler");
                let Ok(resp) = session_lock.login().await else {
                    error!("Could not login crawler");
                    sleep(Duration::from_millis(fastrand::u64(1000..3000)))
                        .await;
                    continue;
                };
                let Ok(new_gs) = GameState::new(resp) else {
                    error!("Could not parse GS for crawler");
                    sleep(Duration::from_millis(fastrand::u64(1000..3000)))
                        .await;
                    continue;
                };
                sleep(Duration::from_secs(5)).await;
                *self.state.gs.lock().unwrap() = new_gs;
                break;
            }
            drop(session_lock);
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
