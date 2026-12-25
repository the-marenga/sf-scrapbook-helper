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

use crate::{ui::underworld::LureTarget, *};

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
        que,
        threads,
        player_info,
        equipment,
        naked,
        ..
    } = &mut server.crawling
    else {
        return Task::none();
    };

    let Some(account) = server.accounts.get_mut(&ident.account) else {
        return Task::none();
    };

    if keep_recent
        && account.last_updated + Duration::from_millis(500) >= Local::now()
    {
        return Task::none();
    }

    let mut has_old = false;

    let mut lock = que.lock().unwrap();
    let invalid = lock.invalid_accounts.iter().map(|a| a.as_str()).collect();

    let result_limit = 50;

    if let Some(si) = &mut account.scrapbook_info {
        let per_player_counts = calc_per_player_count(
            player_info, equipment, &si.scrapbook.items, si,
            config.blacklist_threshold,
        );
        let mut best_players =
            find_best(&per_player_counts, player_info, result_limit, &invalid);

        best_players.sort_by(|a, b| {
            b.missing
                .cmp(&a.missing)
                .then(a.info.stats.cmp(&b.info.stats))
                .then(a.info.level.cmp(&b.info.level))
        });

        si.best = best_players;

        for target in &si.best {
            if target.is_old()
                && !lock.todo_accounts.contains(&target.info.name)
                && !lock.invalid_accounts.contains(&target.info.name)
                && !lock.in_flight_accounts.contains(&target.info.name)
            {
                has_old = true;
                lock.todo_accounts.push(target.info.name.to_string())
            }
        }
    };

    if let Some(ui) = &mut account.underworld_info {
        ui.best.clear();
        'a: for (_, players) in naked.range(..=ui.max_level).rev() {
            for player in players.iter() {
                if ui.best.len() >= result_limit {
                    break 'a;
                }
                let Some(info) = player_info.get(player) else {
                    continue;
                };
                if info.is_old()
                    && !lock.todo_accounts.contains(&info.name)
                    && !lock.invalid_accounts.contains(&info.name)
                    && !lock.in_flight_accounts.contains(&info.name)
                {
                    has_old = true;
                    lock.todo_accounts.push(info.name.to_string())
                }
                ui.best.push(info.to_owned());
            }
        }
    }
    drop(lock);

    account.last_updated = Local::now();

    if (has_old || player_info.is_empty()) && *threads == 0 {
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
    AutoLureIdle,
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
    PlayerNotPolled {
        ident: AccountIdent,
    },
    PlayerPolled {
        ident: AccountIdent,
    },
}

impl Helper {
    pub(super) fn handle_account(
        &mut self,
        message: Message,
    ) -> Task<AppMessage> {
        match message {
            Message::ViewSubPage { player, page } => {
                self.current_view = View::Account {
                    ident: player,
                    page,
                }
            }
            Message::ShowPlayer { ident } => {
                let Some(server) = self.servers.0.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(account) = server.accounts.get_mut(&ident.account)
                else {
                    return Task::none();
                };

                self.current_view = View::Account {
                    ident,
                    page: AccountPage::Scrapbook,
                };

                let CrawlingStatus::Crawling { last_update, .. } =
                    &server.crawling
                else {
                    return Task::none();
                };

                if account.last_updated < *last_update {
                    let ident = account.ident;
                    return update_best(
                        &mut self.servers, &self.config, ident, false,
                    );
                }
            }
            Message::PlayerSetMaxUndergroundLvl { ident, lvl } => {
                let Some(server) = self.servers.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(account) = server.accounts.get_mut(&ident.account)
                else {
                    return Task::none();
                };
                let Some(si) = &mut account.underworld_info else {
                    return Task::none();
                };
                si.max_level = lvl;
                return update_best(
                    &mut self.servers, &self.config, ident, false,
                );
            }
            Message::PlayerSetMaxLvl { ident, max } => {
                let Some(server) = self.servers.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(account) = server.accounts.get_mut(&ident.account)
                else {
                    return Task::none();
                };
                let Some(si) = &mut account.scrapbook_info else {
                    return Task::none();
                };
                si.max_level = max;
                return update_best(
                    &mut self.servers, &self.config, ident, false,
                );
            }
            Message::PlayerSetMaxAttributes { ident, max } => {
                let Some(server) = self.servers.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(account) = server.accounts.get_mut(&ident.account)
                else {
                    return Task::none();
                };
                let Some(si) = &mut account.scrapbook_info else {
                    return Task::none();
                };
                si.max_attributes = max;
                return update_best(
                    &mut self.servers, &self.config, ident, false,
                );
            }
            Message::PlayerAttack { ident, target } => {
                let Some(server) = self.servers.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(account) = server.accounts.get_mut(&ident.account)
                else {
                    return Task::none();
                };
                let CrawlingStatus::Crawling { .. } = &server.crawling else {
                    return Task::none();
                };

                let mut status = account.status.lock().unwrap();
                let AccountStatus::Idle(_, gs) = &*status else {
                    return Task::none();
                };
                let next = gs.arena.next_free_fight.unwrap_or_default();
                if next > Local::now() + Duration::from_millis(200)
                    && gs.character.mushrooms == 0
                {
                    return Task::none();
                }

                let Some(mut session) = status.take_session("Fighting") else {
                    return Task::none();
                };
                drop(status);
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
                let Some(server) = self.servers.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(account) = server.accounts.get_mut(&ident.account)
                else {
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

                let mut status = account.status.lock().unwrap();
                let Some(mut session) = status.take_session("Luring") else {
                    return Task::none();
                };
                drop(status);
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
                let Some(server) = self.servers.0.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(player) = server.accounts.get_mut(&ident.account)
                else {
                    return Task::none();
                };

                let mut lock = player.status.lock().unwrap();
                *lock = AccountStatus::LoggingInAgain;
                drop(lock);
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
                let Some(server) = self.servers.0.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(account) = server.accounts.get_mut(&ident.account)
                else {
                    return Task::none();
                };

                let v = account.status.clone();
                let mut lock = v.lock().unwrap();

                let AccountStatus::Busy(s, _) = &mut *lock else {
                    return Task::none();
                };

                if let Err(e) = s.update(*resp) {
                    // it would *probably* be ok to just ignore this in most
                    // cases, but whatever
                    *lock = AccountStatus::FatalError(e.to_string());
                    return Task::none();
                };

                let Some(last) = &s.last_fight else {
                    return Task::none();
                };

                let nt = against.info.name.clone();
                let ut = against.info.uid;

                let Some(si) = &mut account.scrapbook_info else {
                    return Task::none();
                };

                if last.has_player_won {
                    for new in &against.info.equipment {
                        si.scrapbook.items.insert(*new);
                    }
                }

                si.attack_log.push((
                    Local::now(),
                    against,
                    last.has_player_won,
                ));

                let mut res = Task::none();

                if !last.has_player_won {
                    si.blacklist.entry(ut).or_insert((nt, 0)).1 += 1;
                } else if let CrawlingStatus::Crawling { .. } = &server.crawling
                {
                    let ident = account.ident;
                    res = update_best(
                        &mut self.servers, &self.config, ident, false,
                    );
                }

                lock.put_session(session);
                return res;
            }
            Message::PlayerLureResult {
                ident,
                session,
                against,
                resp,
            } => {
                let Some(server) = self.servers.0.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(account) = server.accounts.get_mut(&ident.account)
                else {
                    return Task::none();
                };

                let v = account.status.clone();
                let mut lock = v.lock().unwrap();

                let AccountStatus::Busy(s, _) = &mut *lock else {
                    return Task::none();
                };

                if let Err(e) = s.update(*resp) {
                    // it would *probably* be ok to just ignore this in most
                    // cases, but whatever
                    *lock = AccountStatus::FatalError(e.to_string());
                    return Task::none();
                };

                let Some(last) = &s.last_fight else {
                    return Task::none();
                };

                let Some(si) = &mut account.underworld_info else {
                    return Task::none();
                };

                si.attack_log.push((
                    Local::now(),
                    against.name,
                    last.has_player_won,
                ));

                if let Some(underworld) = s.underworld.as_ref() {
                    si.underworld = underworld.clone();
                }
                lock.put_session(session);
            }
            Message::AutoBattle { ident, state } => {
                let Some(server) = self.servers.0.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(player) = server.accounts.get_mut(&ident.account)
                else {
                    return Task::none();
                };

                let Some(si) = &mut player.scrapbook_info else {
                    return Task::none();
                };

                si.auto_battle = state;
            }
            Message::AutoLure { ident, state } => {
                let Some(server) = self.servers.0.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(player) = server.accounts.get_mut(&ident.account)
                else {
                    return Task::none();
                };

                let Some(si) = &mut player.underworld_info else {
                    return Task::none();
                };

                si.auto_lure = state;
            }
            Message::AutoBattlePossible { ident } => {
                let refetch =
                    update_best(&mut self.servers, &self.config, ident, true);

                let Some(server) = self.servers.0.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(account) = server.accounts.get_mut(&ident.account)
                else {
                    return Task::none();
                };

                let CrawlingStatus::Crawling { .. } = &server.crawling else {
                    return Task::none();
                };

                let mut status = account.status.lock().unwrap();
                let AccountStatus::Idle(_, gs) = &*status else {
                    return refetch;
                };
                let next = gs.arena.next_free_fight.unwrap_or_default();
                if next > Local::now() + Duration::from_millis(200) {
                    return refetch;
                }

                let Some(mut session) = status.take_session("A Fighting")
                else {
                    return refetch;
                };

                let Some(si) = &account.scrapbook_info else {
                    status.put_session(session);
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
                    status.put_session(session);
                    return refetch;
                }

                let Some(target) =
                    si.best.iter().find(|a| !a.is_old()).cloned()
                else {
                    status.put_session(session);
                    return refetch;
                };
                drop(status);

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
            Message::AutoLureIdle => {}
            Message::AutoLurePossible { ident } => {
                let refetch =
                    update_best(&mut self.servers, &self.config, ident, true);

                let Some(server) = self.servers.0.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(account) = server.accounts.get_mut(&ident.account)
                else {
                    return Task::none();
                };

                let CrawlingStatus::Crawling { .. } = &server.crawling else {
                    return Task::none();
                };

                let mut status = account.status.lock().unwrap();
                let AccountStatus::Idle(_, gs) = &*status else {
                    return refetch;
                };

                let Some(0..=4) = gs.underworld.as_ref().map(|a| a.lured_today)
                else {
                    return refetch;
                };

                let Some(mut session) = status.take_session("Luring") else {
                    return refetch;
                };

                let Some(ui) = &account.underworld_info else {
                    status.put_session(session);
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
                    status.put_session(session);
                    return refetch;
                }

                let Some(target) =
                    ui.best.iter().find(|a| !a.is_old()).cloned()
                else {
                    status.put_session(session);
                    return refetch;
                };
                drop(status);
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
                let Some((server, account)) = self.servers.get_ident(&ident)
                else {
                    return Task::none();
                };

                let CrawlingStatus::Crawling {
                    player_info,
                    equipment,
                    que,
                    ..
                } = &server.crawling
                else {
                    return Task::none();
                };

                let Some(si) = &account.scrapbook_info else {
                    return Task::none();
                };

                let mut best = si.best.first().cloned();
                let mut scrapbook = si.scrapbook.items.clone();

                let mut per_player_counts = calc_per_player_count(
                    player_info, equipment, &scrapbook, si,
                    self.config.blacklist_threshold,
                );

                let mut target_list = Vec::new();
                let mut loop_count = 0;
                let lock = que.lock().unwrap();
                let invalid =
                    lock.invalid_accounts.iter().map(|a| a.as_str()).collect();

                while let Some(AttackTarget { missing, info }) = best {
                    if loop_count > 300 || missing == 0 {
                        break;
                    }
                    loop_count += 1;

                    for eq in &info.equipment {
                        if scrapbook.contains(eq) {
                            continue;
                        }
                        let Some(players) = equipment.get(eq) else {
                            continue;
                        };
                        // We decrease the new equipment count of all players,
                        // that have the same item as
                        // the one we just "found"
                        for player in players {
                            let ppc =
                                per_player_counts.entry(*player).or_insert(1);
                            *ppc = ppc.saturating_sub(1);
                        }
                    }

                    scrapbook.extend(info.equipment);
                    target_list.push(info.name);
                    let best_players =
                        find_best(&per_player_counts, player_info, 1, &invalid);
                    best = best_players.into_iter().next();
                }
                drop(lock);
                return iced::clipboard::write(target_list.join("/"));
            }
            Message::CopyBestLures { ident } => {
                let Some(server) = self.servers.0.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(player) = server.accounts.get_mut(&ident.account)
                else {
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
                let Some(server) = self.servers.0.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(player) = server.accounts.get_mut(&ident.account)
                else {
                    return Task::none();
                };

                let mut lock = player.status.lock().unwrap();
                *lock = AccountStatus::Busy(gs, "Waiting".into());
                drop(lock);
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
                let Some(server) = self.servers.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(account) = server.accounts.get_mut(&ident.account)
                else {
                    return Task::none();
                };

                let mut lock = account.status.lock().unwrap();
                lock.put_session(session);
                drop(lock);
            }
            Message::PlayerNotPolled { ident } => {
                warn!("Unable to update {ident}")
            }
            Message::PlayerPolled { ident } => {
                let Some(server) = self.servers.0.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(account) = server.accounts.get_mut(&ident.account)
                else {
                    return Task::none();
                };
                let mut lock = account.status.lock().unwrap();
                let gs = match &mut *lock {
                    AccountStatus::Busy(gs, _) | AccountStatus::Idle(_, gs) => {
                        gs
                    }
                    _ => {
                        return Task::none();
                    }
                };

                if let Some(sbi) = &mut account.underworld_info
                    && let Some(sb) = &gs.underworld
                {
                    sbi.underworld = sb.clone();
                }

                drop(lock);
            }
        }
        Task::none()
    }
}
