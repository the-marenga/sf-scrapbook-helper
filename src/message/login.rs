use iced::Task;
use log::error;
use sf_api::{
    gamestate::GameState,
    session::{PWHash, Session},
    sso::SSOProvider,
};

use crate::{
    View,
    backup::{get_newest_backup, restore_backup},
    config::{CharacterConfig, Config, SFAccCharacter, SFCharIdent},
    login::{LoginState, SSOIdent, SSOLogin, SSOLoginStatus, SSOStatus},
    player::{ScrapbookInfo, UnderworldInfo},
    server::{ServerIdent, Servers},
    *,
};

use super::Message as AppMessage;

#[derive(Debug, Clone)]
pub enum Message {
    ViewLogin,
    LoginNameInputChange(String),
    LoginPWInputChange(String),
    LoginServerChange(String),
    LoginSFSubmit,
    LoginRegularSubmit,
    LoginViewChanged(LoginType),
    RememberMe(bool),
    Login {
        account: AccountConfig,
        auto_login: bool,
    },
    LoggininSuccess {
        ident: AccountIdent,
        gs: Box<GameState>,
        session: Box<Session>,
        remember: bool,
    },
    LoggininFailure {
        ident: AccountIdent,
        error: String,
    },
    SSOLoginSuccess {
        name: String,
        pass: PWHash,
        chars: Vec<Session>,
        remember: bool,
        auto_login: bool,
    },
    SSOLoginFailure {
        name: String,
        error: String,
    },
    SSOSuccess {
        auth_name: String,
        chars: Vec<Session>,
        provider: SSOProvider,
    },
    SSORetry,
    SSOAuthError {
        _error: String,
    },
    SSOStatusUpdated {
        provider: SSOProvider,
        status: SSOStatus,
    },
    SSOImport {
        pos: usize,
    },
    SSOImportAuto {
        ident: SFCharIdent,
    },
}

pub fn update(
    login_state: &mut LoginState,
    servers: &mut Servers,
    config: &mut Config,
    view: &mut View,
    message: Message,
) -> Task<AppMessage> {
    match message {
        Message::ViewLogin => *view = View::Login,
        Message::LoginNameInputChange(a) => login_state.name = a,
        Message::LoginPWInputChange(a) => login_state.password = a,
        Message::LoginServerChange(a) => login_state.server = a,
        Message::LoginSFSubmit => {
            return crate::login::login_sf_acc(
                login_state,
                login_state.name.clone(),
                PWHash::new(&login_state.password),
                login_state.remember_me,
                false,
            );
        }
        Message::LoginRegularSubmit => {
            let pw_hash = PWHash::new(&login_state.password.clone());

            return crate::login::login_regular(
                login_state,
                servers,
                view,
                login_state.name.to_string(),
                login_state.server.to_string(),
                pw_hash,
                login_state.remember_me,
                Default::default(),
            );
        }
        Message::LoginViewChanged(a) => {
            login_state.login_typ = a;
        }
        Message::RememberMe(val) => login_state.remember_me = val,
        Message::Login {
            account,
            auto_login,
        } => match account {
            AccountConfig::Regular {
                name,
                pw_hash,
                server,
                ..
            } => {
                return crate::login::login_regular(
                    login_state, servers, view, name, server, pw_hash, false,
                    auto_login,
                );
            }
            AccountConfig::SF { name, pw_hash, .. } => {
                return crate::login::login_sf_acc(
                    login_state, name, pw_hash, false, auto_login,
                );
            }
        },
        Message::LoggininSuccess {
            gs,
            session,
            remember,
            ident,
        } => {
            info!("Successfully logged in {ident}",);

            let Some(server) = servers.0.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(player) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };

            if remember {
                match &player.auth {
                    PlayerAuth::Normal(hash) => {
                        config.accounts.retain(|a| match &a {
                            AccountConfig::Regular {
                                name,
                                server: server_url,
                                ..
                            } => {
                                !(name == &player.name
                                    && server_url == &server.ident.url)
                            }
                            _ => true,
                        });
                        config.accounts.push(AccountConfig::new(
                            AccountCreds::Regular {
                                name: player.name.clone(),
                                pw_hash: hash.clone(),
                                server: server.ident.url.clone(),
                            },
                        ));
                        _ = config.write();
                    }
                    PlayerAuth::SSO => {}
                }
            }

            let total_players = gs.hall_of_fames.players_total;
            let total_pages = (total_players as usize).div_ceil(PER_PAGE);

            let char_conf = config.get_char_conf(&player.name, ident.server_id);

            player.scrapbook_info = ScrapbookInfo::new(&gs, char_conf);
            player.underworld_info = UnderworldInfo::new(&gs, char_conf);

            player.status = AccountStatus::Idle(session, gs);

            let server_ident = server.ident.ident.clone();
            let server_id = server.ident.id;
            let afn = config.auto_fetch_newest;
            match &server.crawling {
                CrawlingStatus::Waiting => {
                    server.crawling = CrawlingStatus::Restoring;
                    return Task::perform(
                        async move {
                            let backup =
                                get_newest_backup(server_ident, afn).await;
                            Box::new(restore_backup(backup, total_pages).await)
                        },
                        move |backup| {
                            AppMessage::Crawling(
                                super::crawling::Message::ResetCrawling {
                                    server: server_id,
                                    status: backup,
                                },
                            )
                        },
                    );
                }
                CrawlingStatus::Crawling { .. } => {
                    let ident = player.ident;
                    return super::account::update_best(
                        servers, config, ident, false,
                    );
                }
                _ => (),
            }
        }
        Message::LoggininFailure { error, ident } => {
            error!("Error loggin in {ident}: {error}");
            let Some(server) = servers.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(player) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };
            player.status = AccountStatus::FatalError(error)
        }
        Message::SSOLoginSuccess {
            name,
            pass,
            mut chars,
            remember,
            auto_login,
        } => {
            let ident = SSOIdent::SF(name.clone());

            let Some(res) =
                login_state.active_sso.iter_mut().find(|a| a.ident == ident)
            else {
                // Already logged in
                return Task::none();
            };
            if remember {
                config.accounts.retain(|a| match &a {
                    AccountConfig::Regular { .. } => true,
                    AccountConfig::SF { name: uuu, .. } => {
                        name.to_lowercase() != uuu.to_lowercase()
                    }
                });

                config.accounts.push(AccountConfig::SF {
                    name: name.clone(),
                    pw_hash: pass,
                    characters: chars
                        .iter()
                        .map(|a| SFAccCharacter {
                            config: CharacterConfig::default(),
                            ident: SFCharIdent {
                                name: a.username().to_string(),
                                server: a.server_url().as_str().to_string(),
                            },
                        })
                        .collect(),
                });
                _ = config.write();
            }

            if let Some(existing) = config.get_sso_accounts_mut(&name) {
                let mut new: HashSet<(ServerIdent, String)> = HashSet::new();
                for char in &chars {
                    let name = char.username().trim().to_lowercase();
                    new.insert((
                        ServerIdent::new(char.server_url().as_str()),
                        name,
                    ));
                }

                let mut modified = false;

                existing.retain(|a| {
                    let res = new.remove(&(
                        ServerIdent::new(&a.ident.server),
                        a.ident.name.trim().to_lowercase(),
                    ));
                    if !res {
                        modified = true;
                        info!("Removed a SSO char")
                    }
                    res
                });

                for (server, name) in new {
                    modified = true;
                    info!("Registered a a new SSO chars");
                    existing.push(SFAccCharacter {
                        config: CharacterConfig::default(),
                        ident: SFCharIdent {
                            name,
                            server: server.url.to_string(),
                        },
                    })
                }

                if modified {
                    _ = config.write();
                }
            }

            login_state.import_que.append(&mut chars);

            res.status = SSOLoginStatus::Success;
            if auto_login {
                for acc in &config.accounts {
                    let AccountConfig::SF {
                        name: s_name,
                        characters,
                        ..
                    } = acc
                    else {
                        continue;
                    };
                    if s_name != &name {
                        continue;
                    }
                    let mut commands = vec![];
                    for SFAccCharacter { ident, config } in characters {
                        if !config.login {
                            continue;
                        }
                        let ident = ident.clone();
                        commands.push(Task::perform(async {}, move |_| {
                            AppMessage::Login(Message::SSOImportAuto { ident })
                        }))
                    }
                    return Task::batch(commands);
                }
            }

            if *view == View::Login
                && login_state.login_typ == LoginType::SSOAccounts
            {
                login_state.login_typ = LoginType::SSOChars;
            };
        }
        Message::SSOLoginFailure { name, error } => {
            login_state
                .active_sso
                    .retain(|a| !matches!(&a.ident, SSOIdent::SF(s) if s.as_str() == name.as_str()));
            login_state.login_typ = LoginType::SFAccount;
            login_state.error = Some(error)
        }
        Message::SSOSuccess {
            auth_name,
            mut chars,
            provider,
        } => {
            let ident = match provider {
                SSOProvider::Google => SSOIdent::Google(auth_name.clone()),
                SSOProvider::Steam => SSOIdent::Steam(auth_name.clone()),
            };
            if login_state.active_sso.iter().any(|a| a.ident == ident) {
                // Already logged in
                return Task::none();
            };

            let new_sso = SSOLogin {
                ident,
                status: SSOLoginStatus::Success,
            };

            login_state.active_sso.push(new_sso);
            login_state.import_que.append(&mut chars);

            if *view == View::Login
                && login_state.login_typ == LoginType::Google
                || login_state.login_typ == LoginType::Steam
            {
                login_state.login_typ = LoginType::SSOChars;
            };
        }
        Message::SSORetry => {
            // The subscription will handle this
        }
        Message::SSOAuthError { .. } => {
            // TODO: Display this I guess
        }
        Message::SSOStatusUpdated { provider, status } => match provider {
            SSOProvider::Google => login_state.google_sso = status,
            SSOProvider::Steam => login_state.steam_sso = status,
        },
        Message::SSOImport { pos } => {
            // TODO: Bounds check this?
            let account = login_state.import_que.remove(pos);
            return crate::login::login(
                login_state,
                servers,
                view,
                account,
                false,
                PlayerAuth::SSO,
                false,
            );
        }
        Message::SSOImportAuto { ident } => {
            let i_name = ident.name.to_lowercase();
            let i_server = ServerIdent::new(&ident.server);

            let pos = login_state.import_que.iter().position(|char| {
                let server = ServerIdent::new(char.server_url().as_str());
                let name = char.username().to_lowercase();
                server == i_server && name == i_name
            });
            let Some(pos) = pos else {
                return Task::none();
            };
            let account = login_state.import_que.remove(pos);
            return crate::login::login(
                login_state,
                servers,
                view,
                account,
                false,
                PlayerAuth::SSO,
                true,
            );
        }
    }
    Task::none()
}
