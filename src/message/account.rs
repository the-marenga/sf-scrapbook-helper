use std::fmt::Write;
use std::time::Duration;

use chrono::Local;
use iced::Task;
use log::{trace, warn};
use sf_api::{
    gamestate::GameState,
    session::{Response, Session},
};
use tokio::time::sleep;

use crate::{Config, View, server::Servers, ui::underworld::LureTarget, *};

use super::Message as AppMessage;

pub(super) fn update_best(
    servers: &mut Servers,
    config: &Config,
    ident: AccountIdent,
    keep_recent: bool,
) -> Task<AppMessage> {
    trace!("Updating best for {ident:?} - keep recent: {keep_recent}");
    let Some(server) = servers.get_mut(&ident.server_id) else {
        return Task::none();
    };

    let CrawlingStatus::Crawling {
        job,
        threads,
        crawler,
        ..
    } = &mut server.crawling
    else {
        return Task::none();
    };
    let CrawlJobState { que, hof, .. } = job;

    let Some(account) = server.accounts.get_mut(&ident.account) else {
        return Task::none();
    };

    if keep_recent
        && account.last_updated + Duration::from_millis(500) >= Local::now()
    {
        return Task::none();
    }

    let mut has_old = false;
    let mut to_add: Vec<String> = Vec::new();

    let invalid = que.invalid_accounts.iter().map(|a| a.as_str()).collect();

    let result_limit = 50;

    if let Some(si) = &mut account.scrapbook_info {
        let per_player_counts = calc_per_player_count(
            hof, &si.scrapbook.items, si.max_level, si.max_attributes,
            &si.blacklist, config.blacklist_threshold,
        );
        let mut best_players = find_best(
            &per_player_counts, &hof.player_info, result_limit, &invalid,
        );

        best_players.sort_by(|a, b| {
            b.missing
                .cmp(&a.missing)
                .then(a.info.stats.cmp(&b.info.stats))
                .then(a.info.level.cmp(&b.info.level))
        });

        si.best = best_players;

        for target in &si.best {
            if target.is_old()
                && !to_add.contains(&target.info.name)
                && !que.todo_accounts.contains(&target.info.name)
                && !que.invalid_accounts.contains(&target.info.name)
                && !que.in_flight_accounts.contains(&target.info.name)
            {
                has_old = true;
                to_add.push(target.info.name.to_string())
            }
        }
    };

    if let Some(ui) = &mut account.underworld_info {
        ui.best.clear();
        'a: for (_, players) in hof.naked.range(..=ui.max_level).rev() {
            for player in players.iter() {
                if ui.best.len() >= result_limit {
                    break 'a;
                }
                let Some(info) = hof.player_info.get(player) else {
                    continue;
                };
                if info.is_old()
                    && !to_add.contains(&info.name)
                    && !que.todo_accounts.contains(&info.name)
                    && !que.invalid_accounts.contains(&info.name)
                    && !que.in_flight_accounts.contains(&info.name)
                {
                    has_old = true;
                    to_add.push(info.name.to_string())
                }
                ui.best.push(info.to_owned());
            }
        }
    }

    if !to_add.is_empty()
        && let Some(handle) = crawler
    {
        handle.mutate(move |que| {
            for name in to_add {
                if !que.todo_accounts.contains(&name)
                    && !que.invalid_accounts.contains(&name)
                    && !que.in_flight_accounts.contains(&name)
                {
                    que.todo_accounts.push(name);
                }
            }
        });
    }

    account.last_updated = Local::now();

    if (has_old || hof.player_info.is_empty()) && *threads == 0 {
        return server.set_threads(1, &config.base_name);
    }
    Task::none()
}

#[derive(Debug, Clone)]
pub enum Message {
    ViewSubPage {
        player: AccountIdent,
        page: AccountPage,
    },
    ShowPlayer {
        ident: AccountIdent,
    },
    PlayerSetMaxUndergroundLvl {
        ident: AccountIdent,
        lvl: u16,
    },
    PlayerSetMaxLvl {
        ident: AccountIdent,
        max: u16,
    },
    PlayerSetMaxAttributes {
        ident: AccountIdent,
        max: u32,
    },
    PlayerAttack {
        ident: AccountIdent,
        target: AttackTarget,
    },
    PlayerLure {
        ident: AccountIdent,
        target: LureTarget,
    },
    PlayerCommandFailed {
        ident: AccountIdent,
        session: Box<Session>,
        attempt: u64,
    },
    PlayerAttackResult {
        ident: AccountIdent,
        session: Box<Session>,
        against: AttackTarget,
        resp: Box<Response>,
    },
    PlayerLureResult {
        ident: AccountIdent,
        session: Box<Session>,
        against: LureTarget,
        resp: Box<Response>,
    },
    AutoBattle {
        ident: AccountIdent,
        state: bool,
    },
    AutoLure {
        ident: AccountIdent,
        state: bool,
    },
    AutoBattlePossible {
        ident: AccountIdent,
    },
    AutoLurePossible {
        ident: AccountIdent,
    },
    CopyBattleOrder {
        ident: AccountIdent,
    },
    CopyBestLures {
        ident: AccountIdent,
    },
    PlayerRelogSuccess {
        ident: AccountIdent,
        gs: Box<GameState>,
        session: Box<Session>,
    },
    PlayerRelogDelay {
        ident: AccountIdent,
        session: Box<Session>,
    },
    AutoPollDue {
        ident: AccountIdent,
    },
    PlayerPolledResult {
        ident: AccountIdent,
        session: Box<Session>,
        resp: Box<Response>,
    },
}

pub fn update(
    servers: &mut Servers,
    config: &Config,
    view: &mut View,
    message: Message,
) -> Task<AppMessage> {
    match message {
        Message::ViewSubPage { player, page } => {
            *view = View::Account {
                ident: player,
                page,
            }
        }
        Message::ShowPlayer { ident } => {
            let Some(server) = servers.0.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(account) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };

            *view = View::Account {
                ident,
                page: AccountPage::Scrapbook,
            };

            let CrawlingStatus::Crawling { job, .. } = &server.crawling else {
                return Task::none();
            };

            if account.last_updated < job.last_update {
                let ident = account.ident;
                return update_best(servers, config, ident, false);
            }
        }
        Message::PlayerSetMaxUndergroundLvl { ident, lvl } => {
            let Some(server) = servers.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(account) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };
            let Some(si) = &mut account.underworld_info else {
                return Task::none();
            };
            si.max_level = lvl;
            return update_best(servers, config, ident, false);
        }
        Message::PlayerSetMaxLvl { ident, max } => {
            let Some(server) = servers.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(account) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };
            let Some(si) = &mut account.scrapbook_info else {
                return Task::none();
            };
            si.max_level = max;
            return update_best(servers, config, ident, false);
        }
        Message::PlayerSetMaxAttributes { ident, max } => {
            let Some(server) = servers.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(account) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };
            let Some(si) = &mut account.scrapbook_info else {
                return Task::none();
            };
            si.max_attributes = max;
            return update_best(servers, config, ident, false);
        }
        Message::PlayerAttack { ident, target } => {
            let Some(server) = servers.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(account) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };
            let CrawlingStatus::Crawling { .. } = &server.crawling else {
                return Task::none();
            };

            let AccountStatus::Idle(_, gs) = &account.status else {
                return Task::none();
            };
            let next = gs.arena.next_free_fight.unwrap_or_default();
            if next > Local::now() + Duration::from_millis(200)
                && gs.character.mushrooms == 0
            {
                return Task::none();
            }

            let Some(mut session) = account.status.take_session("Fighting")
            else {
                return Task::none();
            };
            let ident = account.ident;
            let tn = target.info.name.clone();
            return Task::perform(
                async move {
                    let cmd = sf_api::command::Command::Fight {
                        name: tn,
                        use_mushroom: false,
                    };
                    let resp = session.send_command(&cmd).await;
                    (resp, session)
                },
                move |r| match r.0 {
                    Ok(resp) => {
                        AppMessage::Account(Message::PlayerAttackResult {
                            ident,
                            session: r.1,
                            against: target,
                            resp: Box::new(resp),
                        })
                    }
                    Err(_) => {
                        AppMessage::Account(Message::PlayerCommandFailed {
                            ident,
                            session: r.1,
                            attempt: 0,
                        })
                    }
                },
            );
        }
        Message::PlayerLure { ident, target } => {
            let Some(server) = servers.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(account) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };
            let Some(ud) = &account.underworld_info else {
                return Task::none();
            };
            if ud.underworld.lured_today >= 5 {
                return Task::none();
            }

            let CrawlingStatus::Crawling { .. } = &server.crawling else {
                return Task::none();
            };

            let Some(mut session) = account.status.take_session("Luring")
            else {
                return Task::none();
            };
            let ident = account.ident;
            let tid = target.uid;
            return Task::perform(
                async move {
                    let cmd = sf_api::command::Command::UnderworldAttack {
                        player_id: tid,
                    };
                    let resp = session.send_command(&cmd).await;
                    (resp, session)
                },
                move |r| match r.0 {
                    Ok(resp) => {
                        AppMessage::Account(Message::PlayerLureResult {
                            ident,
                            session: r.1,
                            against: target,
                            resp: Box::new(resp),
                        })
                    }
                    Err(_) => {
                        AppMessage::Account(Message::PlayerCommandFailed {
                            ident,
                            session: r.1,
                            attempt: 0,
                        })
                    }
                },
            );
        }
        Message::PlayerCommandFailed {
            ident,
            mut session,
            attempt,
        } => {
            let Some(server) = servers.0.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(player) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };

            player.status = AccountStatus::LoggingInAgain;
            warn!("Logging in {ident} again");
            return Task::perform(
                async move {
                    let Ok(resp) = session.login().await else {
                        sleep(Duration::from_secs(5)).await;
                        return Err(session);
                    };
                    let Ok(gamestate) = GameState::new(resp) else {
                        sleep(Duration::from_secs(5)).await;
                        return Err(session);
                    };
                    sleep(Duration::from_secs(attempt)).await;
                    Ok((Box::new(gamestate), session))
                },
                move |res| match res {
                    Ok((gs, session)) => {
                        AppMessage::Account(Message::PlayerRelogSuccess {
                            ident,
                            gs,
                            session,
                        })
                    }
                    Err(session) => {
                        AppMessage::Account(Message::PlayerCommandFailed {
                            ident,
                            session,
                            attempt: attempt + 1,
                        })
                    }
                },
            );
        }
        Message::PlayerAttackResult {
            ident,
            session,
            against,
            resp,
        } => {
            let Some(server) = servers.0.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(account) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };

            let update_error = {
                let AccountStatus::Busy(s, _) = &mut account.status else {
                    return Task::none();
                };
                s.update(*resp).err().map(|e| e.to_string())
            };
            if let Some(e) = update_error {
                account.status = AccountStatus::FatalError(e);
                return Task::none();
            }

            let won = {
                let AccountStatus::Busy(s, _) = &account.status else {
                    return Task::none();
                };
                let Some(last) = &s.last_fight else {
                    return Task::none();
                };
                last.has_player_won
            };

            let nt = against.info.name.clone();
            let ut = against.info.uid;

            let Some(si) = &mut account.scrapbook_info else {
                return Task::none();
            };

            if won {
                for new in &against.info.equipment {
                    si.scrapbook.items.insert(*new);
                }
            }

            si.attack_log.push((Local::now(), against, won));

            let request_refetch = won
                && matches!(server.crawling, CrawlingStatus::Crawling { .. });

            if !won {
                si.blacklist.entry(ut).or_insert((nt, 0)).1 += 1;
            }

            let account_ident = account.ident;
            account.status.put_session(session);

            if request_refetch {
                return update_best(servers, config, account_ident, false);
            }
            return Task::none();
        }
        Message::PlayerLureResult {
            ident,
            session,
            against,
            resp,
        } => {
            let Some(server) = servers.0.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(account) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };

            let update_error = {
                let AccountStatus::Busy(s, _) = &mut account.status else {
                    return Task::none();
                };
                s.update(*resp).err().map(|e| e.to_string())
            };
            if let Some(e) = update_error {
                account.status = AccountStatus::FatalError(e);
                return Task::none();
            }

            let (won, underworld) = {
                let AccountStatus::Busy(s, _) = &account.status else {
                    return Task::none();
                };
                let Some(last) = &s.last_fight else {
                    return Task::none();
                };
                (last.has_player_won, s.underworld.clone())
            };

            let Some(si) = &mut account.underworld_info else {
                return Task::none();
            };

            si.attack_log.push((Local::now(), against.name, won));

            if let Some(underworld) = underworld {
                si.underworld = underworld;
            }
            account.status.put_session(session);
        }
        Message::AutoBattle { ident, state } => {
            let Some(server) = servers.0.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(player) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };

            let Some(si) = &mut player.scrapbook_info else {
                return Task::none();
            };

            si.auto_battle = state;
        }
        Message::AutoLure { ident, state } => {
            let Some(server) = servers.0.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(player) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };

            let Some(si) = &mut player.underworld_info else {
                return Task::none();
            };

            si.auto_lure = state;
        }
        Message::AutoBattlePossible { ident } => {
            let refetch = update_best(servers, config, ident, true);

            let Some(server) = servers.0.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(account) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };

            let CrawlingStatus::Crawling { .. } = &server.crawling else {
                return Task::none();
            };

            let AccountStatus::Idle(_, gs) = &account.status else {
                return refetch;
            };
            let next = gs.arena.next_free_fight.unwrap_or_default();
            if next > Local::now() + Duration::from_millis(200) {
                return refetch;
            }

            let Some(mut session) = account.status.take_session("A Fighting")
            else {
                return refetch;
            };

            let Some(si) = &account.scrapbook_info else {
                account.status.put_session(session);
                return refetch;
            };

            let total_len = si.best.len();
            let new_len = si.best.iter().filter(|a| !a.is_old()).count();

            // The list will be mostly old at startup.
            // Therefore, we should wait until the list is mostly fetched,
            // until we actually start. This is not new_len == total_len in
            // case there is an off by one error/other bug somewhere, that
            // would leave the auto-battle perma stuck here
            if total_len == 0 || (new_len as f32 / total_len as f32) < 0.9 {
                account.status.put_session(session);
                return refetch;
            }

            let Some(target) = si.best.iter().find(|a| !a.is_old()).cloned()
            else {
                account.status.put_session(session);
                return refetch;
            };

            let tn = target.info.name.clone();
            let fight = Task::perform(
                async move {
                    let cmd = sf_api::command::Command::Fight {
                        name: tn,
                        use_mushroom: false,
                    };
                    let resp = session.send_command(&cmd).await;
                    (resp, session)
                },
                move |r| match r.0 {
                    Ok(resp) => {
                        AppMessage::Account(Message::PlayerAttackResult {
                            ident,
                            session: r.1,
                            against: target,
                            resp: Box::new(resp),
                        })
                    }
                    Err(_) => {
                        AppMessage::Account(Message::PlayerCommandFailed {
                            ident,
                            session: r.1,
                            attempt: 0,
                        })
                    }
                },
            );

            return Task::batch([refetch, fight]);
        }
        Message::AutoLurePossible { ident } => {
            let refetch = update_best(servers, config, ident, true);

            let Some(server) = servers.0.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(account) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };

            let CrawlingStatus::Crawling { .. } = &server.crawling else {
                return Task::none();
            };

            let AccountStatus::Idle(_, gs) = &account.status else {
                return refetch;
            };

            let Some(0..=4) = gs.underworld.as_ref().map(|a| a.lured_today)
            else {
                return refetch;
            };

            let Some(mut session) = account.status.take_session("Luring")
            else {
                return refetch;
            };

            let Some(ui) = &account.underworld_info else {
                account.status.put_session(session);
                return refetch;
            };

            let total_len = ui.best.len();
            let new_len = ui.best.iter().filter(|a| !a.is_old()).count();

            // Thelist will be mostly old at startup.
            // Therefore, we should wait until the list is mostly fetched,
            // until we actually start. This is not new_len == total_len in
            // case there is an off by one error/other bug somewhere, that
            // would leave the auto-battle perma stuck here
            if total_len == 0 || (new_len as f32 / total_len as f32) < 0.9 {
                account.status.put_session(session);
                return refetch;
            }

            let Some(target) = ui.best.iter().find(|a| !a.is_old()).cloned()
            else {
                account.status.put_session(session);
                return refetch;
            };
            info!("Auto Underworld attack {ident}");
            let fight = Task::perform(
                async move {
                    let cmd = sf_api::command::Command::UnderworldAttack {
                        player_id: target.uid,
                    };
                    let resp = session.send_command(&cmd).await;
                    (resp, session)
                },
                move |r| match r.0 {
                    Ok(resp) => {
                        AppMessage::Account(Message::PlayerLureResult {
                            ident,
                            session: r.1,
                            against: LureTarget {
                                uid: target.uid,
                                name: target.name,
                            },
                            resp: Box::new(resp),
                        })
                    }
                    Err(_) => {
                        AppMessage::Account(Message::PlayerCommandFailed {
                            ident,
                            session: r.1,
                            attempt: 0,
                        })
                    }
                },
            );

            return Task::batch([refetch, fight]);
        }
        Message::CopyBattleOrder { ident } => {
            let Some((server, account)) = servers.get_ident(&ident) else {
                return Task::none();
            };

            let CrawlingStatus::Crawling { job, .. } = &server.crawling else {
                return Task::none();
            };
            let que = &job.que;
            let hof = &job.hof;

            let Some(si) = &account.scrapbook_info else {
                return Task::none();
            };

            let mut best = si.best.first().cloned();
            let mut scrapbook = si.scrapbook.items.clone();

            let mut per_player_counts = calc_per_player_count(
                hof, &scrapbook, si.max_level, si.max_attributes,
                &si.blacklist, config.blacklist_threshold,
            );

            let mut target_list = Vec::new();
            let mut loop_count = 0;
            let invalid =
                que.invalid_accounts.iter().map(|a| a.as_str()).collect();

            while let Some(AttackTarget { missing, info }) = best {
                if loop_count > 300 || missing == 0 {
                    break;
                }
                loop_count += 1;

                for eq in &info.equipment {
                    if scrapbook.contains(eq) {
                        continue;
                    }
                    let Some(players) = hof.equipment.get(eq) else {
                        continue;
                    };
                    // We decrease the new equipment count of all players,
                    // that have the same item as
                    // the one we just "found"
                    for player in players {
                        let ppc = per_player_counts.entry(*player).or_insert(1);
                        *ppc = ppc.saturating_sub(1);
                    }
                }

                scrapbook.extend(info.equipment);
                target_list.push(info.name);
                let best_players = find_best(
                    &per_player_counts, &hof.player_info, 1, &invalid,
                );
                best = best_players.into_iter().next();
            }
            return iced::clipboard::write(target_list.join("/"));
        }
        Message::CopyBestLures { ident } => {
            let Some(server) = servers.0.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(player) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };

            let Some(si) = &mut player.underworld_info else {
                return Task::none();
            };

            let mut res = format!(
                "Best lure targets on {}. Max Lvl = {}\n",
                server.ident.url, si.max_level
            );

            for a in &si.best {
                if a.is_old() {
                    continue;
                }
                _ = res.write_fmt(format_args!(
                    "lvl: {:3}, items: {}, name: {}\n",
                    a.level,
                    a.equipment.len(),
                    a.name,
                ));
            }

            return iced::clipboard::write(res);
        }
        Message::PlayerRelogSuccess { ident, gs, session } => {
            info!("Relogin success");
            let Some(server) = servers.0.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(player) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };

            player.status = AccountStatus::Busy(gs, "Waiting".into());
            // For some reason the game does not like sending requests
            // immediately
            return Task::perform(
                async {
                    sleep(Duration::from_secs(10)).await;
                },
                move |_| {
                    AppMessage::Account(Message::PlayerRelogDelay {
                        ident,
                        session,
                    })
                },
            );
        }
        Message::PlayerRelogDelay { ident, session } => {
            let Some(server) = servers.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(account) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };

            account.status.put_session(session);
        }
        Message::AutoPollDue { ident } => {
            let Some(server) = servers.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(account) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };
            let Some(mut session) = account.status.take_session("Auto Poll")
            else {
                warn!("Unable to update {ident}");
                return Task::none();
            };

            return Task::perform(
                async move {
                    let resp = session
                        .send_command(&sf_api::command::Command::Update)
                        .await;
                    (resp, session)
                },
                move |(resp, session)| match resp {
                    Ok(resp) => {
                        AppMessage::Account(Message::PlayerPolledResult {
                            ident,
                            session,
                            resp: Box::new(resp),
                        })
                    }
                    Err(_) => {
                        AppMessage::Account(Message::PlayerCommandFailed {
                            ident,
                            session,
                            attempt: 0,
                        })
                    }
                },
            );
        }
        Message::PlayerPolledResult {
            ident,
            session,
            resp,
        } => {
            let Some(server) = servers.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(account) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };

            let underworld = {
                let AccountStatus::Busy(gs, _) = &mut account.status else {
                    account.status.put_session(session);
                    return Task::none();
                };
                if gs.update(*resp).is_err() {
                    return Task::done(AppMessage::Account(
                        Message::PlayerCommandFailed {
                            ident,
                            session,
                            attempt: 0,
                        },
                    ));
                }
                gs.underworld.clone()
            };

            account.status.put_session(session);

            if let Some(sbi) = &mut account.underworld_info
                && let Some(sb) = underworld
            {
                sbi.underworld = sb;
            }
        }
    }
    Task::none()
}
