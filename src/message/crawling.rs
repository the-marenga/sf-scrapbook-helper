use iced::Task;
use log::warn;

use crate::{
    Config, View,
    backend::crawler::start_crawler_service,
    backup::restore_backup,
    server::{CrawlingStatus, Servers},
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
        status: Box<CrawlJobState>,
    },
    Progress {
        server: ServerID,
        view: CrawlView,
    },
    HofBatch {
        server: ServerID,
        characters: Vec<CharacterInfo>,
        finished: bool,
    },
    HofReset {
        server: ServerID,
        characters: Vec<CharacterInfo>,
    },
    CrawlFailed {
        server: ServerID,
        error: String,
    },
}

pub fn update(
    servers: &mut Servers,
    config: &Config,
    view: &View,
    message: Message,
) -> Task<AppMessage> {
    match message {
        Message::CrawlerSetMinMax { server, min, max } => {
            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };
            if let CrawlingStatus::Crawling { crawler, .. } = &server.crawling {
                crawler.set_min_max(min, max);
            }
        }
        Message::CrawlerSetOnlyInGuild {
            server,
            only_in_guild,
        } => {
            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };
            if let CrawlingStatus::Crawling { crawler, .. } = &server.crawling {
                crawler.set_only_in_guild(only_in_guild);
            }
        }
        Message::CrawlerSetThreads {
            server: server_id,
            new_count,
        } => {
            let new_count = new_count.clamp(0, config.max_threads);
            let Some(server) = servers.get_mut(&server_id) else {
                return Task::none();
            };
            return server.set_threads(new_count);
        }
        Message::OrderChange { server, new } => {
            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };
            if let CrawlingStatus::Crawling { crawler, .. } = &server.crawling {
                crawler.set_order(new);
            }
        }
        Message::ClearHof(server_id) => {
            let Some(server) = servers.get_mut(&server_id) else {
                return Task::none();
            };

            let Some(tp) =
                server.accounts.iter().find_map(|(_, b)| match &b.status {
                    AccountStatus::LoggingInAgain
                    | AccountStatus::LoggingIn
                    | AccountStatus::FatalError(_) => None,
                    AccountStatus::Idle(_, gs) | AccountStatus::Busy(gs, _) => {
                        Some(gs.hall_of_fames.players_total)
                    }
                })
            else {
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
            let Some(server) = servers.get(&server_id) else {
                return Task::none();
            };
            let CrawlingStatus::Crawling { crawler, .. } = &server.crawling
            else {
                return Task::none();
            };
            crawler.save_backup(server.ident.ident.to_string());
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
            let Some(server) = servers.get_mut(&server_id) else {
                return Task::none();
            };

            let restored = *status;
            let mut commands = vec![];
            match &mut server.crawling {
                CrawlingStatus::Waiting | CrawlingStatus::Restoring => {
                    let initial_view = CrawlView::from_job(&restored);
                    let hof = restored.hof.clone();
                    let server_id = server.ident.id;
                    let (handle, stream) = start_crawler_service(
                        server_id,
                        restored,
                        server.connection.clone(),
                        config.base_name.clone(),
                        config.start_threads,
                    );
                    server.crawling = CrawlingStatus::Crawling {
                        threads: config.start_threads,
                        crawler: handle,
                        view: initial_view,
                        hof,
                    };
                    commands.push(Task::run(stream, |msg| msg));
                }
                CrawlingStatus::Crawling { crawler, .. } => {
                    crawler.restore(Box::new(restored));
                    // The service answers with HofReset/Progress and the
                    // HofReset handler refreshes rankings for all accounts.
                    return Task::none();
                }
                CrawlingStatus::CrawlingFailed(_) => {
                    return Task::none();
                }
            }

            let todo: Vec<_> =
                server.accounts.values().map(|a| a.ident).collect();
            for acc in todo {
                commands.push(super::account::update_best(
                    servers, config, acc, false,
                ));
            }
            return Task::batch(commands);
        }
        Message::Progress { server, view: new } => {
            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };
            if let CrawlingStatus::Crawling { view, .. } = &mut server.crawling
            {
                *view = new;
            }
        }
        Message::HofBatch {
            server,
            characters,
            finished,
        } => {
            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };
            if let CrawlingStatus::Crawling { hof, .. } = &mut server.crawling {
                for character in characters {
                    hof.insert(character);
                }
            }

            if finished {
                let todo: Vec<_> =
                    server.accounts.values().map(|a| a.ident).collect();
                let mut commands = vec![];
                for acc in todo {
                    commands.push(super::account::update_best(
                        servers, config, acc, false,
                    ));
                }
                return Task::batch(commands);
            }

            if let View::Account { ident, .. } = *view {
                let current = server
                    .accounts
                    .get(&ident.account)
                    .map(|account| account.ident);
                if let Some(ident) = current {
                    return super::account::update_best(
                        servers, config, ident, true,
                    );
                }
            }
        }
        Message::HofReset { server, characters } => {
            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };
            let mut new_hof = HofIndex::default();
            for character in characters {
                new_hof.insert(character);
            }
            if let CrawlingStatus::Crawling { hof, .. } = &mut server.crawling {
                *hof = new_hof;
            }
            let todo: Vec<_> =
                server.accounts.values().map(|a| a.ident).collect();
            let mut commands = vec![];
            for acc in todo {
                commands.push(super::account::update_best(
                    servers, config, acc, false,
                ));
            }
            return Task::batch(commands);
        }
        Message::CrawlFailed { server, error } => {
            log::error!("Crawler died on {server} - {error}");
            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };
            server.crawling = CrawlingStatus::CrawlingFailed(error);
        }
    }
    Task::none()
}
