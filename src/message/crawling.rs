use iced::Task;
use log::warn;

use crate::{
    Config,
    backend::{Command, RuntimeHandle, crawler::CrawlCommand},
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
    CrawlFailed {
        server: ServerID,
        error: String,
    },
    ThreadsChanged {
        server: ServerID,
        threads: usize,
    },
}

pub fn update(
    servers: &mut Servers,
    config: &Config,
    rt: &RuntimeHandle,
    message: Message,
) -> Task<AppMessage> {
    match message {
        Message::CrawlerSetMinMax { server, min, max } => {
            rt.send(Command::Crawl {
                server,
                command: CrawlCommand::SetMinMax { min, max },
            });
        }
        Message::CrawlerSetOnlyInGuild {
            server,
            only_in_guild,
        } => {
            rt.send(Command::Crawl {
                server,
                command: CrawlCommand::SetOnlyInGuild(only_in_guild),
            });
        }
        Message::CrawlerSetThreads {
            server: server_id,
            new_count,
        } => {
            let new_count = new_count.clamp(0, config.max_threads);
            if let Some(server) = servers.get_mut(&server_id)
                && let CrawlingStatus::Crawling { threads, .. } =
                    &mut server.crawling
            {
                *threads = new_count;
            }
            rt.send(Command::Crawl {
                server: server_id,
                command: CrawlCommand::SetThreads(new_count),
            });
        }
        Message::OrderChange { server, new } => {
            rt.send(Command::Crawl {
                server,
                command: CrawlCommand::SetOrder(new),
            });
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
            if !matches!(server.crawling, CrawlingStatus::Crawling { .. }) {
                return Task::none();
            }
            rt.send(Command::Crawl {
                server: server_id,
                command: CrawlCommand::SaveBackup(
                    server.ident.ident.to_string(),
                ),
            });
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
                    server.crawling = CrawlingStatus::Crawling {
                        threads: config.start_threads,
                        view: initial_view,
                    };
                    rt.send(Command::StartCrawler {
                        server_id,
                        job: Box::new(restored),
                        connection: server.connection.clone(),
                        base_name: config.base_name.clone(),
                        threads: config.start_threads,
                    });
                }
                CrawlingStatus::Crawling { .. } => {
                    rt.send(Command::Crawl {
                        server: server_id,
                        command: CrawlCommand::Restore(Box::new(restored)),
                    });
                }
                CrawlingStatus::CrawlingFailed(_) => {}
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
        Message::CrawlFailed { server, error } => {
            log::error!("Crawler died on {server} - {error}");
            if let Some(server) = servers.get_mut(&server) {
                server.crawling = CrawlingStatus::CrawlingFailed(error);
            }
        }
        Message::ThreadsChanged { server, threads } => {
            if let Some(server) = servers.get_mut(&server)
                && let CrawlingStatus::Crawling {
                    threads: current, ..
                } = &mut server.crawling
            {
                *current = threads;
            }
        }
    }
    Task::none()
}
