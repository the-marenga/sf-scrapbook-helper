use iced::Task;
use log::error;
use sf_api::{
    gamestate::GameState,
    session::{PWHash, Session},
    sso::SSOProvider,
};

use crate::{
    backup::{get_newest_backup, restore_backup},
    config::{CharacterConfig, SFAccCharacter, SFCharIdent},
    login::{SSOIdent, SSOLogin, SSOLoginStatus},
    player::{ScrapbookInfo, UnderworldInfo},
    server::ServerIdent,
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
    SSOImport {
        pos: usize,
    },
    SSOImportAuto {
        ident: SFCharIdent,
    },
}

impl Helper {
    pub(super) fn handle_login(
        &mut self,
        message: Message,
    ) -> Task<AppMessage> {
        match message {
            Message::ViewLogin => self.current_view = View::Login,
            Message::LoginNameInputChange(a) => self.login_state.name = a,
            Message::LoginPWInputChange(a) => self.login_state.password = a,
            Message::LoginServerChange(a) => self.login_state.server = a,
            Message::LoginSFSubmit => {
                return self.login_sf_acc(
                    self.login_state.name.clone(),
                    PWHash::new(&self.login_state.password),
                    self.login_state.remember_me,
                    false,
                );
            }
            Message::LoginRegularSubmit => {
                let pw_hash = PWHash::new(&self.login_state.password.clone());

                return self.login_regular(
                    self.login_state.name.to_string(),
                    self.login_state.server.to_string(),
                    pw_hash,
                    self.login_state.remember_me,
                    Default::default(),
                );
            }
            Message::LoginViewChanged(a) => {
                self.login_state.login_typ = a;
            }
            Message::RememberMe(val) => self.login_state.remember_me = val,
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
                    return self.login_regular(
                        name, server, pw_hash, false, auto_login,
                    );
                }
                AccountConfig::SF { name, pw_hash, .. } => {
                    return self.login_sf_acc(name, pw_hash, false, auto_login);
                }
            },
            Message::LoggininSuccess {
                gs,
                session,
                remember,
                ident,
            } => {
                info!("Successfully logged in {ident}",);

                let Some(server) = self.servers.0.get_mut(&ident.server_id)
                else {
                    return Task::none();
                };
                let Some(player) = server.accounts.get_mut(&ident.account)
                else {
                    return Task::none();
                };

                if remember {
                    match &player.auth {
                        PlayerAuth::Normal(hash) => {
                            self.config.accounts.retain(|a| match &a {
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
                            self.config.accounts.push(AccountConfig::new(
                                AccountCreds::Regular {
                                    name: player.name.clone(),
                                    pw_hash: hash.clone(),
                                    server: server.ident.url.clone(),
                                },
                            ));
                            _ = self.config.write();
                        }
                        PlayerAuth::SSO => {}
                    }
                }

                let total_players = gs.hall_of_fames.players_total;
                let total_pages = (total_players as usize).div_ceil(PER_PAGE);

                let char_conf =
                    self.config.get_char_conf(&player.name, ident.server_id);

                player.scrapbook_info = ScrapbookInfo::new(&gs, char_conf);
                player.underworld_info = UnderworldInfo::new(&gs, char_conf);

                *player.status.lock().unwrap() =
                    AccountStatus::Idle(session, gs);

                let server_ident = server.ident.ident.clone();
                let server_id = server.ident.id;
                let afn = self.config.auto_fetch_newest;
                match &server.crawling {
                    CrawlingStatus::Waiting => {
                        server.crawling = CrawlingStatus::Restoring;
                        return Task::perform(
                            async move {
                                let backup =
                                    get_newest_backup(server_ident, afn).await;
                                Box::new(
                                    restore_backup(backup, total_pages).await,
                                )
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
                        return self.update_best(ident, false);
                    }
                    _ => (),
                }
            }
            Message::LoggininFailure { error, ident } => {
                error!("Error loggin in {ident}: {error}");
                let Some((_, player)) = self.servers.get_ident(&ident) else {
                    return Task::none();
                };
                *player.status.lock().unwrap() =
                    AccountStatus::FatalError(error)
            }
            Message::SSOLoginSuccess {
                name,
                pass,
                mut chars,
                remember,
                auto_login,
            } => {
                let ident = SSOIdent::SF(name.clone());

                let Some(res) = self
                    .login_state
                    .active_sso
                    .iter_mut()
                    .find(|a| a.ident == ident)
                else {
                    // Already logged in
                    return Task::none();
                };
                if remember {
                    self.config.accounts.retain(|a| match &a {
                        AccountConfig::Regular { .. } => true,
                        AccountConfig::SF { name: uuu, .. } => {
                            name.to_lowercase() != uuu.to_lowercase()
                        }
                    });

                    self.config.accounts.push(AccountConfig::SF {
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
                    _ = self.config.write();
                }

                if let Some(existing) = self.config.get_sso_accounts_mut(&name)
                {
                    let mut new: HashSet<(ServerIdent, String)> =
                        HashSet::new();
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
                        _ = self.config.write();
                    }
                }

                self.login_state.import_que.append(&mut chars);

                res.status = SSOLoginStatus::Success;
                if auto_login {
                    for acc in &self.config.accounts {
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
                                AppMessage::Login(Message::SSOImportAuto {
                                    ident,
                                })
                            }))
                        }
                        return Task::batch(commands);
                    }
                }

                if self.current_view == View::Login
                    && self.login_state.login_typ == LoginType::SSOAccounts
                {
                    self.login_state.login_typ = LoginType::SSOChars;
                };
            }
            Message::SSOLoginFailure { name, error } => {
                self
                    .login_state
                    .active_sso
                    .retain(|a| !matches!(&a.ident, SSOIdent::SF(s) if s.as_str() == name.as_str()));
                self.login_state.login_typ = LoginType::SFAccount;
                self.login_state.error = Some(error)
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
                if self.login_state.active_sso.iter().any(|a| a.ident == ident)
                {
                    // Already logged in
                    return Task::none();
                };

                let new_sso = SSOLogin {
                    ident,
                    status: SSOLoginStatus::Success,
                };

                self.login_state.active_sso.push(new_sso);
                self.login_state.import_que.append(&mut chars);

                if self.current_view == View::Login
                    && self.login_state.login_typ == LoginType::Google
                    || self.login_state.login_typ == LoginType::Steam
                {
                    self.login_state.login_typ = LoginType::SSOChars;
                };
            }
            Message::SSORetry => {
                // The subscription will handle this
            }
            Message::SSOAuthError { .. } => {
                // TODO: Display this I guess
            }
            Message::SSOImport { pos } => {
                // TODO: Bounds check this?
                let account = self.login_state.import_que.remove(pos);
                return self.login(account, false, PlayerAuth::SSO, false);
            }
            Message::SSOImportAuto { ident } => {
                let i_name = ident.name.to_lowercase();
                let i_server = ServerIdent::new(&ident.server);

                let pos = self.login_state.import_que.iter().position(|char| {
                    let server = ServerIdent::new(char.server_url().as_str());
                    let name = char.username().to_lowercase();
                    server == i_server && name == i_name
                });
                let Some(pos) = pos else {
                    return Task::none();
                };
                let account = self.login_state.import_que.remove(pos);
                return self.login(account, false, PlayerAuth::SSO, true);
            }
        }
        Task::none()
    }
}
