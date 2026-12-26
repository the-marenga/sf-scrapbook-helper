use iced::Task;
use log::warn;

use crate::{
    Config,
    backend::{BackendHandle, crawler::start_crawler_service},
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
        invalid_accounts: Vec<String>,
        finished: bool,
    },
    HofReset {
        server: ServerID,
        characters: Vec<CharacterInfo>,
        invalid_accounts: Vec<String>,
    },
    CrawlFailed {
        server: ServerID,
        error: String,
    },
}

pub fn update(
    servers: &mut Servers,
    config: &Config,
    backend: &BackendHandle,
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
            let task = server.set_threads(new_count);
            backend.set_crawl_threads(server_id, new_count);
            return task;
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
                    AccountStatus::Idle | AccountStatus::Busy(_) => {
                        Some(b.total_players)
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
            match &mut server.crawling {
                CrawlingStatus::Waiting | CrawlingStatus::Restoring => {
                    let initial_view = CrawlView::from_job(&restored);
                    let hof_characters: Vec<CharacterInfo> =
                        restored.hof.player_info.values().cloned().collect();
                    let invalid_accounts =
                        restored.que.invalid_accounts.clone();
                    let server_id = server.ident.id;
                    let (handle, stream) = start_crawler_service(
                        server_id,
                        restored,
                        server.connection.clone(),
                        config.base_name.clone(),
                        config.start_threads,
                    );
                    backend
                        .hof_reset(server_id, hof_characters, invalid_accounts);
                    backend.register_crawler(
                        server_id,
                        handle.clone(),
                        config.start_threads,
                    );
                    server.crawling = CrawlingStatus::Crawling {
                        threads: config.start_threads,
                        crawler: handle,
                        view: initial_view,
                    };
                    return Task::run(stream, |msg| msg);
                }
                CrawlingStatus::Crawling { crawler, .. } => {
                    crawler.restore(Box::new(restored));
                    return Task::none();
                }
                CrawlingStatus::CrawlingFailed(_) => {
                    return Task::none();
                }
            }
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
            invalid_accounts,
            finished,
        } => {
            backend.hof_batch(server, characters, invalid_accounts, finished);
        }
        Message::HofReset {
            server,
            characters,
            invalid_accounts,
        } => {
            backend.hof_reset(server, characters, invalid_accounts);
        }
        Message::CrawlFailed { server, error } => {
            log::error!("Crawler died on {server} - {error}");
            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };
            backend.unregister_crawler(server.ident.id);
            server.crawling = CrawlingStatus::CrawlingFailed(error);
        }
    }
    Task::none()
}
