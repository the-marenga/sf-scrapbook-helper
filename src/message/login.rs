use std::collections::HashSet;

use iced::Task;
use log::error;
use sf_api::{session::PWHash, sso::SSOProvider};

use super::Message as AppMessage;
use crate::{
    View,
    backend::{Command, ImportEntry, ImportID, RuntimeHandle},
    backup::{get_newest_backup, restore_backup},
    config::{CharacterConfig, Config, SFAccCharacter, SFCharIdent},
    login::{
        LoginState, SSOIdent, SSOLogin, SSOLoginStatus, SSOStatus,
        prepare_login,
    },
    server::{CrawlingStatus, ServerIdent, Servers},
    *,
};

#[derive(Debug, Clone)]
pub enum Message {
    ViewAddAccount,
    LoginSaved {
        server_id: ServerID,
        name: String,
    },
    DiscardImport {
        id: ImportID,
    },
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
        total_pages: usize,
        auth: PlayerAuth,
        remember: bool,
    },
    LoggininFailure {
        ident: AccountIdent,
        error: String,
    },
    SSOLoginSuccess {
        name: String,
        pass: PWHash,
        entries: Vec<ImportEntry>,
        remember: bool,
        auto_login: bool,
    },
    SSOLoginFailure {
        name: String,
        error: String,
    },
    SSOSuccess {
        auth_name: String,
        entries: Vec<ImportEntry>,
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
        id: ImportID,
    },
    SSOImportAuto {
        ident: SFCharIdent,
    },
    ImportEntryAdded(ImportEntry),
}

fn char_config_for(
    config: &Config,
    name: &str,
    server: &str,
) -> CharacterConfig {
    let server_id = ServerIdent::new(server).id;
    config
        .get_char_conf(name, server_id)
        .cloned()
        .unwrap_or_default()
}

fn start_sf_login(
    login_state: &mut LoginState,
    rt: &RuntimeHandle,
    name: String,
    pwhash: PWHash,
    remember: bool,
    auto_login: bool,
) {
    let ident = SSOIdent::SF(name.clone());
    if let Some(existing) = login_state
        .active_sso
        .iter_mut()
        .find(|a| matches!(&a.ident, SSOIdent::SF(s) if s.as_str() == name.as_str()))
    {
        if matches!(existing.status, SSOLoginStatus::Loading) {
            return;
        }
        existing.status = SSOLoginStatus::Loading;
    } else {
        login_state.active_sso.push(SSOLogin {
            ident,
            status: SSOLoginStatus::Loading,
        });
    }
    rt.send(Command::LoginSf {
        name,
        pwhash,
        remember,
        auto_login,
    });
}

#[allow(clippy::too_many_arguments)]
fn start_import_login(
    entry: ImportEntry,
    login_state: &mut LoginState,
    servers: &mut Servers,
    config: &Config,
    view: &mut View,
    rt: &RuntimeHandle,
    auto_login: bool,
) {
    let id = entry.id;
    let char_config = char_config_for(config, entry.name(), entry.server());
    if let Some(target) = prepare_login(
        login_state,
        servers,
        view,
        entry.name(),
        entry.server(),
        auto_login,
    ) {
        rt.send(Command::LoginImported {
            import_id: id,
            ident: target.ident,
            server_id: target.server_id,
            server_url: target.server_url,
            name: target.name,
            char_config,
        });
    }
}

pub fn update(
    login_state: &mut LoginState,
    servers: &mut Servers,
    config: &mut Config,
    view: &mut View,
    rt: &RuntimeHandle,
    message: Message,
) -> Task<AppMessage> {
    match message {
        Message::ViewAddAccount => *view = View::AddAccount,
        Message::LoginSaved { server_id, name } => {
            let lower = name.trim().to_lowercase();
            let regular = config.accounts.iter().find_map(|acc| match acc {
                AccountConfig::Regular {
                    name,
                    pw_hash,
                    server,
                    config: char_config,
                    ..
                } if ServerIdent::new(server).id == server_id
                    && name.trim().to_lowercase() == lower =>
                {
                    Some((
                        name.clone(),
                        pw_hash.clone(),
                        server.clone(),
                        char_config.clone(),
                    ))
                }
                _ => None,
            });
            if let Some((name, pw_hash, server, char_config)) = regular {
                if let Some(target) = prepare_login(
                    login_state, servers, view, &name, &server, false,
                ) {
                    rt.send(Command::LoginRegular {
                        ident: target.ident,
                        server_id: target.server_id,
                        server_url: target.server_url,
                        username: target.username,
                        name: target.name,
                        pw_hash,
                        remember: false,
                        char_config,
                    });
                }
                return Task::none();
            }

            let sf_char = config.accounts.iter().find_map(|acc| {
                let AccountConfig::SF {
                    name: master,
                    pw_hash,
                    characters,
                } = acc
                else {
                    return None;
                };
                characters.iter().find_map(|character| {
                    (ServerIdent::new(&character.ident.server).id == server_id
                        && character.ident.name.trim().to_lowercase()
                            == lower)
                        .then(|| {
                            (
                                master.clone(),
                                pw_hash.clone(),
                                character.ident.clone(),
                            )
                        })
                })
            });
            if let Some((master, pw_hash, ident)) = sf_char {
                if let Some(id) = login_state.import_id_for(&ident) {
                    if let Some(entry) = login_state.take_import_entry(id) {
                        start_import_login(
                            entry, login_state, servers, config, view, rt,
                            false,
                        );
                    }
                } else {
                    login_state.pending_sf_import = Some(ident);
                    start_sf_login(
                        login_state, rt, master, pw_hash, false, false,
                    );
                }
            }
        }
        Message::DiscardImport { id } => {
            _ = login_state.take_import_entry(id);
        }
        Message::LoginNameInputChange(a) => login_state.name = a,
        Message::LoginPWInputChange(a) => login_state.password = a,
        Message::LoginServerChange(a) => login_state.server = a,
        Message::LoginSFSubmit => {
            login_state.pending_sf_import = None;
            start_sf_login(
                login_state,
                rt,
                login_state.name.clone(),
                PWHash::new(&login_state.password),
                login_state.remember_me,
                false,
            );
        }
        Message::LoginRegularSubmit => {
            let pw_hash = PWHash::new(&login_state.password.clone());
            let char_config =
                char_config_for(config, &login_state.name, &login_state.server);
            let name = login_state.name.clone();
            let server = login_state.server.clone();
            if let Some(target) =
                prepare_login(login_state, servers, view, &name, &server, false)
            {
                rt.send(Command::LoginRegular {
                    ident: target.ident,
                    server_id: target.server_id,
                    server_url: target.server_url,
                    username: target.username,
                    name: target.name,
                    pw_hash,
                    remember: login_state.remember_me,
                    char_config,
                });
            }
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
                config: char_config,
                ..
            } => {
                if let Some(target) = prepare_login(
                    login_state, servers, view, &name, &server, auto_login,
                ) {
                    rt.send(Command::LoginRegular {
                        ident: target.ident,
                        server_id: target.server_id,
                        server_url: target.server_url,
                        username: target.username,
                        name: target.name,
                        pw_hash,
                        remember: false,
                        char_config,
                    });
                }
            }
            AccountConfig::SF { name, pw_hash, .. } => {
                login_state.pending_sf_import = None;
                start_sf_login(
                    login_state, rt, name, pw_hash, false, auto_login,
                );
            }
        },
        Message::LoggininSuccess {
            ident,
            total_pages,
            auth,
            remember,
        } => {
            info!("Successfully logged in {ident}",);

            let Some(server) = servers.0.get_mut(&ident.server_id) else {
                return Task::none();
            };
            let Some(player) = server.accounts.get_mut(&ident.account) else {
                return Task::none();
            };

            if remember && let PlayerAuth::Normal(hash) = &auth {
                config.remember_regular_account(
                    player.name.clone(),
                    hash.clone(),
                    server.ident.url.clone(),
                );
                config.save();
            }

            let server_ident = server.ident.ident.clone();
            let server_id = server.ident.id;
            let afn = config.auto_fetch_newest;
            match &server.crawling {
                CrawlingStatus::Waiting | CrawlingStatus::CrawlingFailed(_) => {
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
                    rt.send(Command::RefreshRanking(ident));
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
            entries,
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
                let new_characters = entries
                    .iter()
                    .map(|entry| SFAccCharacter {
                        config: CharacterConfig::default(),
                        ident: entry.ident.clone(),
                    })
                    .collect();
                config.remember_sf_account(name.clone(), pass, new_characters);
                config.save();
            }

            if let Some(existing) = config.get_sso_accounts_mut(&name) {
                let mut new: HashSet<(ServerIdent, String)> = HashSet::new();
                for entry in &entries {
                    let name = entry.name().trim().to_lowercase();
                    new.insert((ServerIdent::new(entry.server()), name));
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
                    config.save();
                }
            }

            login_state.import_que.extend(entries);

            res.status = SSOLoginStatus::Success;
            if matches!(view, View::AddAccount) {
                *view = View::Overview;
            }
            if let Some(target) = login_state.pending_sf_import.take() {
                if let Some(id) = login_state.import_id_for(&target)
                    && let Some(entry) = login_state.take_import_entry(id)
                {
                    start_import_login(
                        entry, login_state, servers, config, view, rt,
                        false,
                    );
                }
                return Task::none();
            }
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
        }
        Message::SSOLoginFailure { name, error } => {
            login_state
                .active_sso
                .retain(|a| !matches!(&a.ident, SSOIdent::SF(s) if s.as_str() == name.as_str()));
            login_state.pending_sf_import = None;
            login_state.error = Some(error)
        }
        Message::SSOSuccess {
            auth_name,
            entries,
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
            login_state.import_que.extend(entries);
            if matches!(view, View::AddAccount) {
                *view = View::Overview;
            }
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
        Message::SSOImport { id } => {
            let Some(entry) = login_state.take_import_entry(id) else {
                return Task::none();
            };
            start_import_login(
                entry, login_state, servers, config, view, rt, false,
            );
        }
        Message::ImportEntryAdded(entry) => {
            if !login_state
                .import_que
                .iter()
                .any(|existing| existing.id == entry.id)
            {
                login_state.import_que.push(entry);
            }
        }
        Message::SSOImportAuto { ident } => {
            let Some(id) = login_state.import_id_for(&ident) else {
                return Task::none();
            };
            let Some(entry) = login_state.take_import_entry(id) else {
                return Task::none();
            };
            start_import_login(
                entry, login_state, servers, config, view, rt, true,
            );
        }
    }
    Task::none()
}
