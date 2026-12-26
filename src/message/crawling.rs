use std::sync::Arc;

use chrono::Local;
use iced::Task;
use log::{trace, warn};

use crate::{
    Config, View,
    backup::{RestoreData, restore_backup},
    crawler::CrawlerError,
    server::Servers,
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
            if let CrawlingStatus::Crawling { que, .. } = &mut server.crawling {
                *que = snapshot;
            }
        }
        Message::CrawlerSetMinMax { server, min, max } => {
            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };
            if let CrawlingStatus::Crawling { crawler, .. } = &server.crawling
                && let Some(handle) = crawler
            {
                handle.mutate(move |que| {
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
                });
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
                handle.mutate(move |que| {
                    que.only_in_guild = only_in_guild;
                    if !only_in_guild {
                        que.drain_guild_skipped();
                    }
                });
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
                handle.mutate(move |que| {
                    que.order = new;
                    new.apply_order(&mut que.todo_pages);
                });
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

            let CrawlingStatus::Crawling {
                que, player_info, ..
            } = &server.crawling
            else {
                return Task::none();
            };

            let backup = que.create_backup(player_info);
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
            match &mut server.crawling {
                CrawlingStatus::Waiting | CrawlingStatus::Restoring => {
                    server.crawling = status.into_status();
                    commands.push(
                        server.set_threads(
                            config.start_threads, &config.base_name,
                        ),
                    );
                }
                CrawlingStatus::Crawling {
                    que_id,
                    que,
                    crawler,
                    player_info,
                    equipment,
                    last_update,
                    recent_failures,
                    naked,
                    threads: _,
                } => {
                    let status = *status;
                    que.que_id = status.que_id;
                    que.todo_accounts = status.todo_accounts;
                    que.todo_pages = status.todo_pages;
                    que.invalid_accounts = status.invalid_accounts;
                    que.invalid_pages = status.invalid_pages;
                    que.order = status.order;
                    que.guild_skipped_accounts.clear();
                    que.in_flight_pages = vec![];
                    que.in_flight_accounts = Default::default();
                    if let Some(handle) = crawler {
                        handle.replace_queue(que.clone());
                    }
                    *que_id = status.que_id;
                    *naked = status.naked;
                    *player_info = status.player_info;
                    *equipment = status.equipment;
                    *last_update = Local::now();
                    recent_failures.clear();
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
        Message::PageCrawled => {
            // Gets handled in crawling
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

            let CrawlingStatus::Crawling {
                player_info,
                equipment,
                que_id: crawl_que_id,
                last_update,
                que,
                crawler,
                recent_failures,
                naked,
                ..
            } = &mut server.crawling
            else {
                return Task::none();
            };

            let crawler_finished =
                que.todo_pages.is_empty() && que.todo_accounts.is_empty();
            if let Some(handle) = crawler {
                let name = character.name.clone();
                handle.mutate(move |que| {
                    que.in_flight_accounts.remove(&name);
                });
            }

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
            let Some(server) = servers.get_mut(&server_id) else {
                return Task::none();
            };
            let CrawlingStatus::Crawling {
                que_id,
                crawler,
                recent_failures,
                ..
            } = &mut server.crawling
            else {
                return Task::none();
            };

            let Some(handle) = crawler.clone() else {
                return Task::none();
            };
            let que_id = *que_id;
            match &action {
                CrawlAction::Wait | CrawlAction::InitTodo => {}
                CrawlAction::Page(a, b) => {
                    if *b != que_id {
                        return Task::none();
                    }
                    let a = *a;
                    if error == CrawlerError::RateLimit {
                        handle.mutate(move |que| {
                            que.in_flight_pages.retain(|x| x != &a);
                            que.todo_pages.push(a);
                        });
                        return Task::none();
                    } else {
                        handle.mutate(move |que| {
                            que.in_flight_pages.retain(|x| x != &a);
                            que.invalid_pages.push(a);
                        });
                    }
                }
                CrawlAction::Character(name, b) => {
                    if *b != que_id {
                        return Task::none();
                    }
                    let name = name.clone();
                    if error == CrawlerError::RateLimit {
                        handle.mutate(move |que| {
                            que.in_flight_accounts.remove(&name);
                            que.todo_accounts.push(name);
                        });
                        return Task::none();
                    } else {
                        handle.mutate(move |que| {
                            que.in_flight_accounts.remove(&name);
                            que.invalid_accounts.push(name);
                        });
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

            handle.relog();
            return Task::none();
        }
        Message::CrawlerRevived { server_id } => {
            info!("Crawler revived");
            let Some(server) = servers.get_mut(&server_id) else {
                return Task::none();
            };
            let CrawlingStatus::Crawling {
                que,
                crawler,
                recent_failures,
                ..
            } = &mut server.crawling
            else {
                return Task::none();
            };

            let queue_id = que.que_id;
            let mut ok_pages = vec![];
            let mut ok_character = vec![];
            for action in recent_failures.drain(..) {
                match action {
                    CrawlAction::Wait | CrawlAction::InitTodo => {}
                    CrawlAction::Page(page, que_id) => {
                        if que_id != queue_id {
                            continue;
                        }
                        ok_pages.push(page);
                    }
                    CrawlAction::Character(name, que_id) => {
                        if que_id != queue_id {
                            continue;
                        }
                        ok_character.push(name);
                    }
                }
            }

            if let Some(handle) = crawler {
                handle.mutate(move |que| {
                    que.invalid_pages.retain(|a| !ok_pages.contains(a));
                    que.invalid_accounts.retain(|a| !ok_character.contains(a));
                    que.todo_accounts.append(&mut ok_character);
                    que.todo_pages.append(&mut ok_pages);
                });
            }
        }
        Message::CrawlerStartup { server, state } => {
            let Some(server) = servers.get_mut(&server) else {
                return Task::none();
            };
            let server_id = server.ident.id;
            let CrawlingStatus::Crawling {
                que,
                crawler,
                threads,
                ..
            } = &mut server.crawling
            else {
                return Task::none();
            };
            let (handle, stream) = crate::crawler::start_crawler_service(
                server_id,
                que.clone(),
                state,
                *threads,
            );
            *crawler = Some(handle);
            return Task::run(stream, |msg| msg);
        }
    }
    Task::none()
}
