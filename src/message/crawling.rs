use std::sync::Arc;

use chrono::Local;
use iced::Task;
use log::{trace, warn};

use crate::{
    Config, View,
    backup::{ZHofBackup, restore_backup},
    crawler::CrawlerState,
    server::{CrawlingStatus, Servers},
    *,
};

use super::Message as AppMessage;

#[derive(Debug, Clone)]
pub enum Message {
    QueueUpdated {
        server: ServerID,
        que: WorkerQue,
    },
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
    CharacterCrawled {
        server: ServerID,
        que_id: QueID,
        character: CharacterInfo,
    },
    CrawlerDied {
        server: ServerID,
        error: String,
    },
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

pub fn update(
    servers: &mut Servers,
    config: &Config,
    view: &View,
    message: Message,
) -> Task<AppMessage> {
    match message {
        Message::QueueUpdated {
            server,
            que: snapshot,
        } => {
            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };
            if let CrawlingStatus::Crawling { job, .. } = &mut server.crawling {
                job.que = snapshot;
            }
        }
        Message::CrawlerSetMinMax { server, min, max } => {
            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };
            if let CrawlingStatus::Crawling { crawler, .. } = &server.crawling
                && let Some(handle) = crawler
            {
                handle.mutate(move |que| que.set_min_max(min, max));
            }
        }
        Message::CrawlerSetOnlyInGuild {
            server,
            only_in_guild,
        } => {
            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };
            if let CrawlingStatus::Crawling { crawler, .. } = &server.crawling
                && let Some(handle) = crawler
            {
                handle.mutate(move |que| que.set_only_in_guild(only_in_guild));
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

            return server.set_threads(new_count, &config.base_name);
        }
        Message::OrderChange { server, new } => {
            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };
            if let CrawlingStatus::Crawling { crawler, .. } = &server.crawling
                && let Some(handle) = crawler
            {
                handle.mutate(move |que| que.set_order(new));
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

            let CrawlingStatus::Crawling { job, .. } = &server.crawling else {
                return Task::none();
            };

            let backup = ZHofBackup::from_job(job);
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
            let Some(server) = servers.get_mut(&server_id) else {
                return Task::none();
            };

            let mut commands = vec![];
            let restored = *status;
            match &mut server.crawling {
                CrawlingStatus::Waiting | CrawlingStatus::Restoring => {
                    server.crawling = CrawlingStatus::from_restore(restored);
                    commands.push(
                        server.set_threads(
                            config.start_threads, &config.base_name,
                        ),
                    );
                }
                CrawlingStatus::Crawling { job, crawler, .. } => {
                    job.apply_restore(restored);
                    if let Some(handle) = crawler {
                        handle.replace_queue(job.que.clone());
                    }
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
                    servers, config, acc, false,
                ));
            }
            return Task::batch(commands);
        }
        Message::CharacterCrawled {
            server,
            que_id,
            character,
        } => {
            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };

            trace!("{} crawled {}", server.ident.ident, character.name);

            let CrawlingStatus::Crawling { job, .. } = &mut server.crawling
            else {
                return Task::none();
            };

            let crawler_finished = job.que.todo_pages.is_empty()
                && job.que.todo_accounts.is_empty();

            if job.que.que_id != que_id {
                // This was crawled for an outdated que version (we cleared
                // the queue)
                return Task::none();
            }

            // We were able to make this request, so something must work
            job.recent_failures.clear();

            job.last_update = Local::now();

            job.hof.insert(character);

            if crawler_finished {
                let mut commands = vec![];
                let todo: Vec<_> =
                    server.accounts.values().map(|a| a.ident).collect();
                for acc in todo {
                    commands.push(super::account::update_best(
                        servers, config, acc, false,
                    ));
                }
                return Task::batch(commands);
            }

            if let View::Account { ident, .. } = *view
                && let Some(current) = server.accounts.get_mut(&ident.account)
            {
                let ident = current.ident;
                return super::account::update_best(
                    servers, config, ident, true,
                );
            }
        }
        Message::CrawlerDied { server, error } => {
            log::error!("Crawler died on {server} - {error}");

            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };
            server.crawling = CrawlingStatus::CrawlingFailed(error)
        }
        Message::CrawlerNoPlayerResult => {
            // Maybe we want to count this as an error?
            warn!("No player result");
        }
        Message::CrawlerUnable {
            server: server_id,
            action,
            error,
        } => {
            let Some(server) = servers.get_mut(&server_id) else {
                return Task::none();
            };
            let CrawlingStatus::Crawling { job, crawler, .. } =
                &mut server.crawling
            else {
                return Task::none();
            };

            let Some(handle) = crawler.clone() else {
                return Task::none();
            };

            let outcome = job.que.failure_disposition(&action, &error);
            let mutates_queue = match &action {
                CrawlAction::Page(_, action_que_id)
                | CrawlAction::Character(_, action_que_id) => {
                    *action_que_id == job.que.que_id
                }
                CrawlAction::Wait | CrawlAction::InitTodo => false,
            };
            if mutates_queue {
                let action = action.clone();
                let error = error.clone();
                handle.mutate(move |que| {
                    que.apply_failure(&action, &error);
                });
            }

            if outcome == FailureOutcome::Ignore {
                return Task::none();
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

            job.recent_failures.push(action);

            if job.recent_failures.len() != 10 {
                return Task::none();
            }
            debug!("Restarting crawler on {}", server.ident.ident);

            handle.relog();
            return Task::none();
        }
        Message::CrawlerRevived { server_id } => {
            info!("Crawler revived");
            let Some(server) = servers.get_mut(&server_id) else {
                return Task::none();
            };
            let CrawlingStatus::Crawling { job, crawler, .. } =
                &mut server.crawling
            else {
                return Task::none();
            };

            let failures = std::mem::take(&mut job.recent_failures);
            if let Some(handle) = crawler {
                handle.mutate(move |que| {
                    let mut failures = failures;
                    que.recover_failed_actions(&mut failures);
                });
            }
        }
        Message::CrawlerStartup { server, state } => {
            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };
            let server_id = server.ident.id;
            let CrawlingStatus::Crawling {
                job,
                crawler,
                threads,
                ..
            } = &mut server.crawling
            else {
                return Task::none();
            };
            let (handle, stream) = crate::crawler::start_crawler_service(
                server_id,
                job.que.clone(),
                state,
                *threads,
            );
            *crawler = Some(handle);
            return Task::run(stream, |msg| msg);
        }
    }
    Task::none()
}
