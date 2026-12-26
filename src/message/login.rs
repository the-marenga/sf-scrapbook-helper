use std::collections::HashSet;

use iced::Task;
use log::error;
use sf_api::{
    session::{PWHash, ServerConnection},
    sso::{SSOProvider, ServerLookup},
};

use super::Message as AppMessage;
use crate::{
    AttemptID, View,
    backend::{Command, ImportEntry, ImportID, RuntimeHandle},
    backup::{get_newest_backup, restore_backup},
    config::{
        AccountConfig, CharacterConfig, Config, SFAccCharacter, SFCharIdent,
    },
    login::{
        ACTIVE_ACCOUNT_ERROR, ImportAttempt, ImportSelection,
        ImportUnavailable, LoginState, ModalAttempt, SSOIdent, SSOLogin,
        SSOLoginStatus, SSOStatus, ServerOption, prepare_login,
    },
    server::{CrawlingStatus, ServerIdent, Servers},
    *,
};

#[derive(Debug, Clone)]
pub enum Message {
    ViewAddAccount,
    CloseAddAccount,
    SelectSfAccount(String),
    SelectServer(String),
    LoadServers,
    ServersLoaded(Result<Vec<ServerOption>, String>),
    ToggleImportEntry {
        id: ImportID,
        selected: bool,
    },
    SetAllImportEntries {
        selected: bool,
    },
    ApplyImportSelection,
    BackToLogin,
    LoginSaved {
        server_id: ServerID,
        name: String,
    },
    DiscardImport {
        id: ImportID,
    },
    LoginNameInputChange(String),
    LoginPWInputChange(String),
    LoginSFSubmit,
    LoginRegularSubmit,
    LoginViewChanged(LoginType),
    Login {
        account: AccountConfig,
        auto_login: bool,
    },
    LoggininSuccess {
        ident: AccountIdent,
        total_pages: usize,
        auth: PlayerAuth,
        remember: bool,
        server_url: String,
        name: String,
        attempt: Option<AttemptID>,
    },
    LoggininFailure {
        ident: AccountIdent,
        error: String,
        attempt: Option<AttemptID>,
    },
    SSOLoginSuccess {
        name: String,
        pass: PWHash,
        entries: Vec<ImportEntry>,
        remember: bool,
        auto_login: bool,
        attempt: Option<AttemptID>,
    },
    SSOLoginFailure {
        name: String,
        error: String,
        attempt: Option<AttemptID>,
    },
    SSOSuccess {
        auth_name: String,
        entries: Vec<ImportEntry>,
        provider: SSOProvider,
    },
    SSORetry {
        provider: SSOProvider,
    },
    SSOAuthError {
        provider: SSOProvider,
        error: String,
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

#[allow(clippy::too_many_arguments)]
fn start_sf_login(
    login_state: &mut LoginState,
    rt: &RuntimeHandle,
    name: String,
    pwhash: PWHash,
    remember: bool,
    auto_login: bool,
    attempt: Option<AttemptID>,
) -> bool {
    let ident = SSOIdent::SF(name.clone());
    if let Some(existing) = login_state.active_sso.iter_mut().find(
        |a| matches!(&a.ident, SSOIdent::SF(s) if s.as_str() == name.as_str()),
    ) {
        if matches!(existing.status, SSOLoginStatus::Loading) {
            return false;
        }
        existing.status = SSOLoginStatus::Loading;
        existing.entries.clear();
    } else {
        login_state.active_sso.push(SSOLogin {
            ident,
            status: SSOLoginStatus::Loading,
            entries: vec![],
        });
    }
    rt.send(Command::LoginSf {
        name,
        pwhash,
        remember,
        auto_login,
        attempt,
    });
    true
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
    login_state.imported_entries.insert(id);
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
            attempt: None,
        });
    }
}

fn import_selection(
    servers: &Servers,
    config: &Config,
    sso_name: String,
    password: Option<PWHash>,
    remember: bool,
    entries: Vec<ImportEntry>,
    imported: &HashSet<ImportID>,
) -> ImportSelection {
    let mut selection =
        ImportSelection::new(sso_name, password, remember, entries, imported);
    selection.mark_existing_accounts(servers, config);
    selection
}

#[allow(clippy::too_many_arguments)]
fn start_modal_import_login(
    attempt_id: AttemptID,
    entry: &ImportEntry,
    login_state: &mut LoginState,
    servers: &Servers,
    config: &Config,
    rt: &RuntimeHandle,
) -> Result<(), ImportUnavailable> {
    let server_ident = ServerIdent::new(entry.server());
    if servers
        .find_account_by_name(&server_ident.id, entry.name())
        .is_some()
    {
        return Err(ImportUnavailable::Active);
    }
    if config
        .get_char_conf(entry.name(), server_ident.id)
        .is_some()
    {
        return Err(ImportUnavailable::Configured);
    }
    let ident = AccountIdent {
        server_id: server_ident.id,
        account: AccountID::new(),
    };
    let name = entry.name().trim().to_lowercase();
    let char_config = char_config_for(config, &name, &server_ident.url);
    rt.send(Command::LoginImported {
        import_id: entry.id,
        ident,
        server_id: server_ident.id,
        server_url: server_ident.url,
        name,
        char_config,
        attempt: Some(attempt_id),
    });
    login_state.import_attempts.push(ImportAttempt {
        id: attempt_id,
        import_id: entry.id,
    });
    Ok(())
}

fn focus_first_field() -> Task<AppMessage> {
    iced::widget::operation::focus(crate::login::ADD_ACCOUNT_USERNAME_ID)
}

fn start_server_fetch(login_state: &mut LoginState) -> Task<AppMessage> {
    login_state.server_list_loading = true;
    login_state.server_list_error = None;
    Task::perform(
        async {
            match ServerLookup::fetch().await {
                Ok(lookup) => {
                    let mut options: Vec<ServerOption> = lookup
                        .all()
                        .into_iter()
                        .map(|url| {
                            let host = url
                                .host_str()
                                .map(str::to_string)
                                .unwrap_or_else(|| url.as_str().to_string());
                            ServerOption::new(host)
                        })
                        .collect();
                    options.sort_by_key(|option| {
                        let code = crate::get_server_code(&option.url);
                        let split = code
                            .find(|c: char| c.is_ascii_digit())
                            .unwrap_or(code.len());
                        (
                            code[..split].to_string(),
                            code[split..].parse::<u32>().unwrap_or(0),
                            code,
                        )
                    });
                    options.dedup_by(|a, b| a.url == b.url);
                    if options.is_empty() {
                        Err("No servers returned".to_string())
                    } else {
                        Ok(options)
                    }
                }
                Err(err) => Err(err.to_string()),
            }
        },
        |result| AppMessage::Login(Message::ServersLoaded(result)),
    )
}

fn sso_status_mut(
    login_state: &mut LoginState,
    provider: SSOProvider,
) -> &mut SSOStatus {
    match provider {
        SSOProvider::Google => &mut login_state.google_sso,
        SSOProvider::Steam => &mut login_state.steam_sso,
    }
}

fn same_character(a: &SFCharIdent, b: &SFCharIdent) -> bool {
    ServerIdent::new(&a.server).id == ServerIdent::new(&b.server).id
        && a.name.trim().eq_ignore_ascii_case(b.name.trim())
}

fn cached_entry_for(
    login_state: &LoginState,
    ident: &SFCharIdent,
) -> Option<ImportEntry> {
    login_state.active_sso.iter().find_map(|sso| {
        if !matches!(sso.status, SSOLoginStatus::Success) {
            return None;
        }
        sso.entries
            .iter()
            .find(|entry| {
                !login_state.imported_entries.contains(&entry.id)
                    && same_character(&entry.ident, ident)
            })
            .cloned()
    })
}

fn take_entry_for(
    login_state: &mut LoginState,
    ident: &SFCharIdent,
) -> Option<ImportEntry> {
    if let Some(id) = login_state.import_id_for(ident) {
        login_state.take_import_entry(id)
    } else {
        cached_entry_for(login_state, ident)
    }
}

fn cached_provider_selection(
    login_state: &LoginState,
    servers: &Servers,
    config: &Config,
    login_typ: LoginType,
) -> Option<ImportSelection> {
    let provider_name = |ident: &SSOIdent| match (login_typ, ident) {
        (LoginType::Steam, SSOIdent::Steam(name))
        | (LoginType::Google, SSOIdent::Google(name)) => Some(name.clone()),
        _ => None,
    };
    login_state.active_sso.iter().rev().find_map(|sso| {
        if !matches!(sso.status, SSOLoginStatus::Success) {
            return None;
        }
        let sso_name = provider_name(&sso.ident)?;
        Some(import_selection(
            servers,
            config,
            sso_name,
            None,
            false,
            sso.entries.clone(),
            &login_state.imported_entries,
        ))
    })
}

fn persist_sf_characters(
    config: &mut Config,
    sso_name: &str,
    password: &PWHash,
    remember: bool,
    idents: &[SFCharIdent],
) {
    let existing_idx = config.accounts.iter().position(|acc| {
        matches!(
            acc,
            AccountConfig::SF { name, .. }
                if name.trim().eq_ignore_ascii_case(sso_name.trim())
        )
    });
    if !remember && existing_idx.is_none() {
        return;
    }

    let mut merged: Vec<SFAccCharacter> = existing_idx
        .and_then(|idx| match &config.accounts[idx] {
            AccountConfig::SF { characters, .. } => Some(characters.clone()),
            _ => None,
        })
        .unwrap_or_default();

    for ident in idents {
        let server_id = ServerIdent::new(&ident.server).id;
        if let Some(existing) = merged.iter_mut().find(|character| {
            ServerIdent::new(&character.ident.server).id == server_id
                && character
                    .ident
                    .name
                    .trim()
                    .eq_ignore_ascii_case(ident.name.trim())
        }) {
            existing.ident = ident.clone();
        } else {
            merged.push(SFAccCharacter {
                config: CharacterConfig::default(),
                ident: ident.clone(),
            });
        }
    }

    config.remember_sf_account(sso_name.to_string(), password.clone(), merged);
    config.save();
}

fn register_account(
    servers: &mut Servers,
    ident: AccountIdent,
    server_url: &str,
    name: &str,
) -> Result<(), String> {
    let server_ident = ServerIdent::new(server_url);
    let Some(connection) = ServerConnection::new(&server_ident.url) else {
        return Err("Failed to register account".to_string());
    };
    let server = servers.get_or_insert_default(server_ident, connection);
    let duplicate = server.accounts.iter().any(|(account_id, account)| {
        *account_id != ident.account
            && account.name.trim().eq_ignore_ascii_case(name.trim())
    });
    if duplicate {
        return Err(ACTIVE_ACCOUNT_ERROR.to_string());
    }
    server
        .accounts
        .entry(ident.account)
        .or_insert_with(|| AccountInfo::new(name, ident));
    Ok(())
}

fn cancel_modal_attempts(login_state: &mut LoginState) {
    if let Some(ModalAttempt::Sf { name, .. }) =
        login_state.add_account_attempt.take()
    {
        login_state.active_sso.retain(|sso| {
            !(matches!(
                &sso.ident,
                SSOIdent::SF(s)
                    if s.trim().eq_ignore_ascii_case(name.trim())
            ) && matches!(sso.status, SSOLoginStatus::Loading))
        });
    }
    login_state.import_attempts.clear();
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
        Message::ViewAddAccount => {
            cancel_modal_attempts(login_state);
            login_state.add_account_open = true;
            login_state.login_typ = LoginType::SFAccount;
            login_state.selected_sf = None;
            login_state.import_select = None;
            login_state.error = None;
            if login_state.server_options.is_empty()
                && !login_state.server_list_loading
            {
                return Task::batch(vec![
                    start_server_fetch(login_state),
                    focus_first_field(),
                ]);
            }
            return focus_first_field();
        }
        Message::LoadServers => {
            return start_server_fetch(login_state);
        }
        Message::ServersLoaded(result) => {
            login_state.server_list_loading = false;
            match result {
                Ok(options) => {
                    login_state.server_combo =
                        iced::widget::combo_box::State::new(options.clone());
                    login_state.server_options = options;
                    login_state.server_list_error = None;
                }
                Err(error) => {
                    login_state.server_list_error = Some(error);
                }
            }
        }
        Message::SelectServer(server) => {
            login_state.server = server;
            login_state.error = None;
        }
        Message::CloseAddAccount => {
            cancel_modal_attempts(login_state);
            login_state.add_account_open = false;
            login_state.import_select = None;
            login_state.selected_sf = None;
            login_state.error = None;
            login_state.password.clear();
        }
        Message::SelectSfAccount(name) => {
            login_state.login_typ = LoginType::SFAccount;
            login_state.pending_sf_imports.clear();
            login_state.selected_sf = Some(name.clone());
            login_state.import_select = None;
            login_state.error = None;

            let Some((account_name, pw_hash)) =
                config.accounts.iter().find_map(|acc| match acc {
                    AccountConfig::SF {
                        name: stored,
                        pw_hash,
                        ..
                    } if stored.trim().eq_ignore_ascii_case(name.trim()) => {
                        Some((stored.clone(), pw_hash.clone()))
                    }
                    _ => None,
                })
            else {
                return Task::none();
            };

            let existing = login_state
                .active_sso
                .iter()
                .find(|sso| {
                    matches!(
                        &sso.ident,
                        SSOIdent::SF(s)
                            if s.trim().eq_ignore_ascii_case(account_name.trim())
                    )
                })
                .map(|sso| (sso.status, sso.entries.clone()));
            if let Some((status, entries)) = existing {
                match status {
                    SSOLoginStatus::Loading => return Task::none(),
                    SSOLoginStatus::Success => {
                        login_state.import_select = Some(import_selection(
                            servers,
                            config,
                            account_name,
                            Some(pw_hash),
                            true,
                            entries,
                            &login_state.imported_entries,
                        ));
                        return Task::none();
                    }
                }
            }

            let attempt = login_state.next_attempt_id();
            if start_sf_login(
                login_state,
                rt,
                account_name.clone(),
                pw_hash,
                true,
                false,
                Some(attempt),
            ) {
                login_state.add_account_attempt = Some(ModalAttempt::Sf {
                    id: attempt,
                    name: account_name,
                });
            } else {
                login_state.error =
                    Some("Login already in progress".to_string());
            }
        }
        Message::ToggleImportEntry { id, selected } => {
            if let Some(selection) = login_state.import_select.as_mut() {
                selection.toggle(id, selected, &login_state.imported_entries);
            }
        }
        Message::SetAllImportEntries { selected } => {
            let available: Vec<ImportID> = login_state
                .import_select
                .as_ref()
                .map(|selection| {
                    selection
                        .entries
                        .iter()
                        .filter(|entry| {
                            !login_state.imported_entries.contains(&entry.id)
                                && !selection.pending.contains(&entry.id)
                                && !selection
                                    .unavailable
                                    .contains_key(&entry.id)
                                && !selection.errors.contains_key(&entry.id)
                        })
                        .map(|entry| entry.id)
                        .collect()
                })
                .unwrap_or_default();
            if let Some(selection) = login_state.import_select.as_mut() {
                if selected {
                    selection.selected.extend(available);
                } else {
                    for id in available {
                        selection.selected.remove(&id);
                    }
                }
            }
        }
        Message::BackToLogin => {
            cancel_modal_attempts(login_state);
            login_state.import_select = None;
            login_state.error = None;
            if matches!(
                login_state.login_typ,
                LoginType::SFAccount | LoginType::Regular
            ) {
                return focus_first_field();
            }
        }
        Message::ApplyImportSelection => {
            let Some(mut selection) = login_state.import_select.take() else {
                return Task::none();
            };
            let entries_to_start: Vec<ImportEntry> = selection
                .entries
                .iter()
                .filter(|entry| {
                    selection.selected.contains(&entry.id)
                        && !selection.pending.contains(&entry.id)
                        && !selection.unavailable.contains_key(&entry.id)
                        && !login_state.imported_entries.contains(&entry.id)
                })
                .cloned()
                .collect();
            for entry in entries_to_start {
                let attempt_id = login_state.next_attempt_id();
                selection.errors.remove(&entry.id);
                match start_modal_import_login(
                    attempt_id, &entry, login_state, servers, config, rt,
                ) {
                    Ok(()) => {
                        selection.pending.insert(entry.id);
                        if let Some(pos) = login_state
                            .import_que
                            .iter()
                            .position(|queued| queued.id == entry.id)
                        {
                            login_state.import_que.remove(pos);
                        }
                    }
                    Err(reason) => {
                        selection.selected.remove(&entry.id);
                        selection.unavailable.insert(entry.id, reason);
                    }
                }
            }
            login_state.import_select = Some(selection);
        }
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
                        attempt: None,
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
                        && character.ident.name.trim().to_lowercase() == lower)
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
                if let Some(entry) = take_entry_for(login_state, &ident) {
                    start_import_login(
                        entry, login_state, servers, config, view, rt, false,
                    );
                } else {
                    if !login_state.pending_sf_imports.contains(&ident) {
                        login_state.pending_sf_imports.push(ident);
                    }
                    let _ = start_sf_login(
                        login_state, rt, master, pw_hash, false, false, None,
                    );
                }
            }
        }
        Message::DiscardImport { id } => {
            _ = login_state.take_import_entry(id);
        }
        Message::LoginNameInputChange(a) => {
            login_state.name = a;
            login_state.error = None;
        }
        Message::LoginPWInputChange(a) => {
            login_state.password = a;
            login_state.error = None;
        }
        Message::LoginSFSubmit => {
            login_state.pending_sf_imports.clear();
            login_state.import_select = None;
            login_state.selected_sf = None;
            let name = login_state.name.trim().to_string();
            if name.is_empty() || login_state.password.is_empty() {
                login_state.error =
                    Some("Enter username and password".to_string());
                return Task::none();
            }
            login_state.error = None;
            login_state.name = name.clone();
            let attempt = login_state.next_attempt_id();
            if start_sf_login(
                login_state,
                rt,
                name.clone(),
                PWHash::new(&login_state.password),
                true,
                false,
                Some(attempt),
            ) {
                login_state.add_account_attempt =
                    Some(ModalAttempt::Sf { id: attempt, name });
            } else {
                login_state.error =
                    Some("Login already in progress".to_string());
            }
        }
        Message::LoginRegularSubmit => {
            login_state.import_select = None;
            login_state.selected_sf = None;
            login_state.error = None;
            let username = login_state.name.trim().to_string();
            let server = login_state.server.trim().to_string();
            let password = login_state.password.clone();
            if username.is_empty() || password.is_empty() {
                login_state.error =
                    Some("Enter username and password".to_string());
                return Task::none();
            }
            if server.is_empty() {
                login_state.error = Some("Select a server".to_string());
                return Task::none();
            }
            if ServerConnection::new(&server).is_none() {
                login_state.error = Some("Invalid Server URL".to_string());
                return Task::none();
            }
            let server_ident = ServerIdent::new(&server);
            let name: String =
                username.chars().map(|c| c.to_ascii_lowercase()).collect();
            if servers.0.get(&server_ident.id).is_some_and(|entry| {
                entry.accounts.values().any(|acc| acc.name == name)
            }) {
                login_state.error =
                    Some("Account is already added".to_string());
                return Task::none();
            }
            let pw_hash = PWHash::new(&password);
            let char_config = char_config_for(config, &name, &server_ident.url);
            let account_id = AccountID::new();
            let ident = AccountIdent {
                server_id: server_ident.id,
                account: account_id,
            };
            let attempt = login_state.next_attempt_id();
            login_state.add_account_attempt =
                Some(ModalAttempt::Regular { id: attempt, ident });
            login_state.name = username.clone();
            rt.send(Command::LoginRegular {
                ident,
                server_id: server_ident.id,
                server_url: server_ident.url,
                username,
                name,
                pw_hash,
                remember: true,
                char_config,
                attempt: Some(attempt),
            });
        }
        Message::LoginViewChanged(a) => {
            if login_state.add_account_attempt.is_some() {
                return Task::none();
            }
            login_state.login_typ = a;
            login_state.error = None;
            if matches!(a, LoginType::SFAccount | LoginType::Regular) {
                return focus_first_field();
            }
            if login_state.import_select.is_none()
                && let Some(selection) =
                    cached_provider_selection(login_state, servers, config, a)
            {
                login_state.import_select = Some(selection);
            }
        }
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
                        attempt: None,
                    });
                }
            }
            AccountConfig::SF { name, pw_hash, .. } => {
                login_state.pending_sf_imports.clear();
                let _ = start_sf_login(
                    login_state, rt, name, pw_hash, false, auto_login, None,
                );
            }
        },
        Message::LoggininSuccess {
            ident,
            total_pages,
            auth,
            remember,
            server_url,
            name,
            attempt,
        } => {
            info!("Successfully logged in {ident}",);

            if let Some(attempt_id) = attempt {
                let matches_regular = matches!(
                    &login_state.add_account_attempt,
                    Some(ModalAttempt::Regular {
                        id,
                        ident: pending_ident,
                    }) if *id == attempt_id && *pending_ident == ident
                );
                let import_pos = login_state
                    .import_attempts
                    .iter()
                    .position(|pending| pending.id == attempt_id);

                if matches_regular {
                    if !login_state.add_account_open {
                        login_state.add_account_attempt = None;
                        rt.send(Command::RemoveAccount(ident));
                        return Task::none();
                    }
                    if let Err(error) =
                        register_account(servers, ident, &server_url, &name)
                    {
                        login_state.add_account_attempt = None;
                        login_state.error = Some(error);
                        rt.send(Command::RemoveAccount(ident));
                        return Task::none();
                    }
                    login_state.add_account_attempt = None;
                    login_state.add_account_open = false;
                    login_state.import_select = None;
                    login_state.selected_sf = None;
                    login_state.error = None;
                    login_state.password.clear();
                } else if let Some(pos) = import_pos {
                    let import_attempt =
                        login_state.import_attempts.remove(pos);
                    if !login_state.add_account_open {
                        rt.send(Command::RemoveAccount(ident));
                        return Task::none();
                    }
                    let registered =
                        register_account(servers, ident, &server_url, &name);
                    let mut persist_info = None;
                    let mut close_candidate = false;
                    if let Some(selection) = login_state.import_select.as_mut()
                    {
                        selection.pending.remove(&import_attempt.import_id);
                        selection.selected.remove(&import_attempt.import_id);
                        match &registered {
                            Ok(()) => {
                                selection
                                    .errors
                                    .remove(&import_attempt.import_id);
                                let ident_sf = selection
                                    .entries
                                    .iter()
                                    .find(|entry| {
                                        entry.id == import_attempt.import_id
                                    })
                                    .map(|entry| entry.ident.clone());
                                if let (Some(password), Some(ident_sf)) =
                                    (selection.password.clone(), ident_sf)
                                {
                                    persist_info = Some((
                                        selection.sso_name.clone(),
                                        password,
                                        selection.remember,
                                        ident_sf,
                                    ));
                                }
                                close_candidate = selection.pending.is_empty()
                                    && selection.errors.is_empty();
                            }
                            Err(error) => {
                                if error == ACTIVE_ACCOUNT_ERROR {
                                    selection.unavailable.insert(
                                        import_attempt.import_id,
                                        ImportUnavailable::Active,
                                    );
                                } else {
                                    selection.errors.insert(
                                        import_attempt.import_id,
                                        error.clone(),
                                    );
                                }
                            }
                        }
                    }
                    if registered.is_ok() {
                        login_state
                            .imported_entries
                            .insert(import_attempt.import_id);
                        if let Some((sso_name, pass, remember_sf, ident_sf)) =
                            persist_info
                        {
                            persist_sf_characters(
                                config,
                                &sso_name,
                                &pass,
                                remember_sf,
                                &[ident_sf],
                            );
                        }
                    } else {
                        rt.send(Command::RemoveAccount(ident));
                        return Task::none();
                    }
                    if close_candidate {
                        login_state.import_select = None;
                        login_state.add_account_open = false;
                        login_state.selected_sf = None;
                        login_state.error = None;
                    }
                } else {
                    // Stale modal attempt (dialog closed or canceled).
                    rt.send(Command::RemoveAccount(ident));
                    return Task::none();
                }
            }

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
        Message::LoggininFailure {
            error,
            ident,
            attempt,
        } => {
            error!("Error loggin in {ident}: {error}");
            if let Some(attempt_id) = attempt {
                if matches!(
                    &login_state.add_account_attempt,
                    Some(ModalAttempt::Regular {
                        id,
                        ident: pending_ident,
                    }) if *id == attempt_id && *pending_ident == ident
                ) {
                    login_state.add_account_attempt = None;
                    if login_state.add_account_open {
                        login_state.error = Some(error);
                    }
                    return Task::none();
                }
                if let Some(pos) = login_state
                    .import_attempts
                    .iter()
                    .position(|pending| pending.id == attempt_id)
                {
                    let import_attempt =
                        login_state.import_attempts.remove(pos);
                    if login_state.add_account_open
                        && let Some(selection) =
                            login_state.import_select.as_mut()
                    {
                        selection.pending.remove(&import_attempt.import_id);
                        selection.selected.remove(&import_attempt.import_id);
                        selection
                            .errors
                            .insert(import_attempt.import_id, error);
                    }
                }
                return Task::none();
            }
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
            attempt,
        } => {
            if attempt.is_some() {
                let matches_modal = |login_state: &LoginState| {
                    matches!(
                        &login_state.add_account_attempt,
                        Some(ModalAttempt::Sf { id, name: pending })
                            if Some(*id) == attempt
                                && pending
                                    .trim()
                                    .eq_ignore_ascii_case(name.trim())
                    ) && login_state.add_account_open
                };
                if !matches_modal(login_state) {
                    return Task::none();
                }
                let ident = SSOIdent::SF(name.clone());
                let Some(idx) = login_state
                    .active_sso
                    .iter()
                    .position(|a| a.ident == ident)
                else {
                    return Task::none();
                };
                login_state.active_sso[idx].status = SSOLoginStatus::Success;
                login_state.active_sso[idx].entries = entries.clone();
                login_state.add_account_attempt = None;
                login_state.error = None;
                login_state.import_select = Some(import_selection(
                    servers,
                    config,
                    name,
                    Some(pass),
                    remember,
                    entries,
                    &login_state.imported_entries,
                ));
                return Task::none();
            }

            let ident = SSOIdent::SF(name.clone());

            let Some(idx) =
                login_state.active_sso.iter().position(|a| a.ident == ident)
            else {
                // Already logged in
                return Task::none();
            };
            login_state.active_sso[idx].status = SSOLoginStatus::Success;
            login_state.active_sso[idx].entries = entries.clone();

            if let Some(existing) = config.get_sso_accounts_mut(&name) {
                let mut returned: HashSet<(ServerIdent, String)> = entries
                    .iter()
                    .map(|entry| {
                        (
                            ServerIdent::new(entry.server()),
                            entry.name().trim().to_lowercase(),
                        )
                    })
                    .collect();
                let before = existing.len();
                existing.retain(|a| {
                    returned.remove(&(
                        ServerIdent::new(&a.ident.server),
                        a.ident.name.trim().to_lowercase(),
                    ))
                });
                if existing.len() != before {
                    info!("Removed a SSO char");
                    config.save();
                }
            }

            if !login_state.pending_sf_imports.is_empty() {
                let pending: Vec<SFCharIdent> =
                    login_state.pending_sf_imports.drain(..).collect();
                for target in pending {
                    if let Some(entry) = take_entry_for(login_state, &target) {
                        start_import_login(
                            entry, login_state, servers, config, view, rt,
                            false,
                        );
                    }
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
        Message::SSOLoginFailure {
            name,
            error,
            attempt,
        } => {
            if let Some(attempt_id) = attempt {
                let matches_modal = matches!(
                    &login_state.add_account_attempt,
                    Some(ModalAttempt::Sf { id, name: pending })
                        if *id == attempt_id
                            && pending
                                .trim()
                                .eq_ignore_ascii_case(name.trim())
                );
                if !matches_modal {
                    return Task::none();
                }
                login_state.add_account_attempt = None;
                login_state.active_sso.retain(|a| {
                    !matches!(
                        &a.ident,
                        SSOIdent::SF(s)
                            if s.trim().eq_ignore_ascii_case(name.trim())
                                && matches!(
                                    a.status,
                                    SSOLoginStatus::Loading
                                )
                    )
                });
                if login_state.add_account_open {
                    login_state.error = Some(error);
                }
                return Task::none();
            }
            login_state.active_sso.retain(|a| {
                !matches!(
                    &a.ident,
                    SSOIdent::SF(s)
                        if s.trim().eq_ignore_ascii_case(name.trim())
                )
            });
            login_state.pending_sf_imports.clear();
            login_state.import_select = None;
            login_state.error = Some(error);
        }
        Message::SSOSuccess {
            auth_name,
            entries,
            provider,
        } => {
            *sso_status_mut(login_state, provider) = SSOStatus::Authenticated;
            let ident = match provider {
                SSOProvider::Google => SSOIdent::Google(auth_name.clone()),
                SSOProvider::Steam => SSOIdent::Steam(auth_name.clone()),
            };
            if login_state.active_sso.iter().any(|a| a.ident == ident) {
                // Already logged in
                return Task::none();
            };

            let relevant_tab = match provider {
                SSOProvider::Google => LoginType::Google,
                SSOProvider::Steam => LoginType::Steam,
            };
            let new_sso = SSOLogin {
                ident,
                status: SSOLoginStatus::Success,
                entries: entries.clone(),
            };

            login_state.active_sso.push(new_sso);
            if login_state.add_account_open
                && login_state.import_select.is_none()
                && login_state.login_typ == relevant_tab
            {
                login_state.error = None;
                login_state.import_select = Some(import_selection(
                    servers, config, auth_name, None, false, entries,
                    &login_state.imported_entries,
                ));
            }
        }
        Message::SSORetry { provider } => {
            *sso_status_mut(login_state, provider) = SSOStatus::Initializing;
            rt.send(Command::RetrySso { provider });
        }
        Message::SSOAuthError { provider, error } => {
            *sso_status_mut(login_state, provider) =
                SSOStatus::Failed { error };
        }
        Message::SSOStatusUpdated { provider, status } => {
            *sso_status_mut(login_state, provider) = status;
        }
        Message::SSOImport { id } => {
            let Some(entry) = login_state.take_import_entry(id) else {
                return Task::none();
            };
            start_import_login(
                entry, login_state, servers, config, view, rt, false,
            );
        }
        Message::ImportEntryAdded(entry) => {
            let mut updated = false;
            for sso in &mut login_state.active_sso {
                if let Some(cached) = sso
                    .entries
                    .iter_mut()
                    .find(|cached| same_character(&cached.ident, &entry.ident))
                {
                    cached.id = entry.id;
                    updated = true;
                    break;
                }
            }
            if !updated
                && !login_state
                    .import_que
                    .iter()
                    .any(|existing| existing.id == entry.id)
            {
                login_state.import_que.push(entry);
            }
        }
        Message::SSOImportAuto { ident } => {
            let Some(entry) = take_entry_for(login_state, &ident) else {
                return Task::none();
            };
            start_import_login(
                entry, login_state, servers, config, view, rt, true,
            );
        }
    }
    Task::none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::ids::AccountID,
        login::{ACTIVE_ACCOUNT_ERROR, ImportAttempt, SSOStatus},
    };

    fn test_login_state() -> LoginState {
        LoginState {
            login_typ: LoginType::Regular,
            name: String::new(),
            password: String::new(),
            server: String::new(),
            error: None,
            active_sso: vec![],
            import_que: vec![],
            pending_sf_imports: vec![],
            google_sso: SSOStatus::Initializing,
            steam_sso: SSOStatus::Initializing,
            add_account_open: false,
            selected_sf: None,
            import_select: None,
            imported_entries: Default::default(),
            server_options: vec![],
            server_combo: Default::default(),
            server_list_loading: false,
            server_list_error: None,
            next_attempt: 0,
            add_account_attempt: None,
            import_attempts: vec![],
        }
    }

    fn test_runtime() -> RuntimeHandle {
        crate::backend::start_runtime(2, false, 0).0
    }

    fn entry(id: u64, name: &str, server: &str) -> ImportEntry {
        ImportEntry {
            id: ImportID(id),
            ident: SFCharIdent {
                name: name.to_string(),
                server: server.to_string(),
            },
        }
    }

    fn add_active_account(
        servers: &mut Servers,
        name: &str,
        server: &str,
    ) -> AccountIdent {
        let server_ident = ServerIdent::new(server);
        let connection = ServerConnection::new(&server_ident.url).unwrap();
        let ident = AccountIdent {
            server_id: server_ident.id,
            account: AccountID::new(),
        };
        servers
            .get_or_insert_default(server_ident, connection)
            .accounts
            .insert(ident.account, AccountInfo::new(name, ident));
        ident
    }

    #[test]
    fn apply_import_rejects_active_character_with_new_import_id() {
        let mut servers = Servers::default();
        let existing =
            add_active_account(&mut servers, "alice", "https://f1.sfgame.net");
        let alice = entry(42, "Alice", "f1.sfgame.net");
        let bob = entry(43, "Bob", "f1.sfgame.net");
        let selection = ImportSelection::new(
            "master".to_string(),
            None,
            true,
            vec![alice.clone(), bob.clone()],
            &HashSet::new(),
        );
        let mut state = test_login_state();
        state.add_account_open = true;
        state.import_select = Some(selection);
        let mut config = Config::default();
        let mut view = View::Overview;
        let rt = test_runtime();

        let _ = update(
            &mut state,
            &mut servers,
            &mut config,
            &mut view,
            &rt,
            Message::ApplyImportSelection,
        );

        let selection =
            state.import_select.as_ref().expect("selection remains");
        assert_eq!(
            selection.unavailable.get(&alice.id),
            Some(&ImportUnavailable::Active)
        );
        assert!(selection.errors.is_empty());
        assert!(!selection.selected.contains(&alice.id));
        assert!(!selection.pending.contains(&alice.id));
        assert!(selection.selected.contains(&bob.id));
        assert!(selection.pending.contains(&bob.id));
        assert_eq!(state.import_attempts.len(), 1);
        assert_eq!(state.import_attempts[0].import_id, bob.id);
        assert_eq!(
            servers
                .0
                .get(&existing.server_id)
                .expect("server")
                .accounts
                .len(),
            1
        );
        assert!(
            servers
                .0
                .get(&existing.server_id)
                .expect("server")
                .accounts
                .contains_key(&existing.account)
        );
    }

    #[test]
    fn logginin_success_rejects_duplicate_registration() {
        let mut servers = Servers::default();
        let existing =
            add_active_account(&mut servers, "alice", "f1.sfgame.net");
        let duplicate = AccountIdent {
            server_id: existing.server_id,
            account: AccountID::new(),
        };
        let alice = entry(77, "Alice", "https://f1.sfgame.net");
        let mut selection = ImportSelection::new(
            "master".to_string(),
            None,
            true,
            vec![alice.clone()],
            &HashSet::new(),
        );
        selection.pending.insert(alice.id);
        let mut state = test_login_state();
        state.add_account_open = true;
        state.import_select = Some(selection);
        state.import_attempts.push(ImportAttempt {
            id: AttemptID(5),
            import_id: alice.id,
        });
        let mut config = Config::default();
        let mut view = View::Overview;
        let rt = test_runtime();

        let _ = update(
            &mut state,
            &mut servers,
            &mut config,
            &mut view,
            &rt,
            Message::LoggininSuccess {
                ident: duplicate,
                total_pages: 1,
                auth: PlayerAuth::SSO,
                remember: false,
                server_url: "https://f1.sfgame.net".to_string(),
                name: "alice".to_string(),
                attempt: Some(AttemptID(5)),
            },
        );

        let selection =
            state.import_select.as_ref().expect("selection remains");
        assert_eq!(
            selection.unavailable.get(&alice.id),
            Some(&ImportUnavailable::Active)
        );
        assert!(selection.errors.is_empty());
        assert!(!selection.pending.contains(&alice.id));
        assert!(!selection.selected.contains(&alice.id));
        assert!(state.import_attempts.is_empty());
        let accounts =
            &servers.0.get(&existing.server_id).expect("server").accounts;
        assert_eq!(accounts.len(), 1);
        assert!(accounts.contains_key(&existing.account));
        assert!(!accounts.contains_key(&duplicate.account));
    }

    #[test]
    fn register_account_allows_same_ident_and_rejects_name_conflict() {
        let mut servers = Servers::default();
        let server_ident = ServerIdent::new("f1.sfgame.net");
        let ident = AccountIdent {
            server_id: server_ident.id,
            account: AccountID::new(),
        };
        assert!(
            register_account(
                &mut servers, ident, "https://f1.sfgame.net", "alice"
            )
            .is_ok()
        );
        assert!(
            register_account(
                &mut servers, ident, "https://f1.sfgame.net", "ALICE"
            )
            .is_ok()
        );
        let duplicate = AccountIdent {
            server_id: server_ident.id,
            account: AccountID::new(),
        };
        assert_eq!(
            register_account(
                &mut servers, duplicate, "https://f1.sfgame.net", " Alice "
            )
            .unwrap_err(),
            ACTIVE_ACCOUNT_ERROR
        );
        assert_eq!(
            servers
                .0
                .get(&server_ident.id)
                .expect("server")
                .accounts
                .len(),
            1
        );
    }

    #[test]
    fn sf_login_only_imports_requested_character_and_hides_other_sessions() {
        let bob_ident = SFCharIdent {
            name: "Bob".to_string(),
            server: "https://f1.sfgame.net".to_string(),
        };
        let mut config = Config::default();
        config.accounts.push(AccountConfig::SF {
            name: "master".to_string(),
            pw_hash: PWHash::new("pw"),
            characters: vec![SFAccCharacter {
                ident: bob_ident.clone(),
                config: CharacterConfig::default(),
            }],
        });
        let mut servers = Servers::default();
        let mut state = test_login_state();
        state.active_sso.push(SSOLogin {
            ident: SSOIdent::SF("master".to_string()),
            status: SSOLoginStatus::Loading,
            entries: vec![],
        });
        state.pending_sf_imports = vec![bob_ident];
        let alice = entry(10, "Alice", "f1.sfgame.net");
        let bob = entry(11, "Bob", "https://f1.sfgame.net");
        let mut view = View::Overview;
        let rt = test_runtime();

        let _ = update(
            &mut state,
            &mut servers,
            &mut config,
            &mut view,
            &rt,
            Message::SSOLoginSuccess {
                name: "master".to_string(),
                pass: PWHash::new("pw"),
                entries: vec![alice.clone(), bob.clone()],
                remember: false,
                auto_login: false,
                attempt: None,
            },
        );

        let AccountConfig::SF { characters, .. } = &config.accounts[0] else {
            panic!("expected SF account");
        };
        assert_eq!(characters.len(), 1);
        assert_eq!(characters[0].ident.name, "Bob");
        assert!(state.import_que.is_empty());
        assert_eq!(state.active_sso[0].entries.len(), 2);
        assert!(
            state.active_sso[0]
                .entries
                .iter()
                .any(|entry| entry.id == alice.id)
        );
        assert!(state.imported_entries.contains(&bob.id));
        let server = servers
            .0
            .get(&ServerIdent::new("f1.sfgame.net").id)
            .expect("server");
        assert_eq!(server.accounts.len(), 1);
        assert!(
            server
                .accounts
                .values()
                .any(|account| account.name == "bob")
        );

        let _ = update(
            &mut state,
            &mut servers,
            &mut config,
            &mut view,
            &rt,
            Message::SelectSfAccount("master".to_string()),
        );
        let selection = state.import_select.as_ref().expect("import selection");
        assert_eq!(selection.entries.len(), 2);
        assert_eq!(
            selection.unavailable.get(&bob.id),
            Some(&ImportUnavailable::Active)
        );
        assert!(selection.selected.contains(&alice.id));
        assert!(!selection.selected.contains(&bob.id));
    }

    #[test]
    fn sf_login_drains_all_pending_shared_characters() {
        let alice_ident = SFCharIdent {
            name: "Alice".to_string(),
            server: "https://f1.sfgame.net".to_string(),
        };
        let bob_ident = SFCharIdent {
            name: "Bob".to_string(),
            server: "https://f1.sfgame.net".to_string(),
        };
        let mut config = Config::default();
        config.accounts.push(AccountConfig::SF {
            name: "master".to_string(),
            pw_hash: PWHash::new("pw"),
            characters: vec![
                SFAccCharacter {
                    ident: alice_ident.clone(),
                    config: CharacterConfig::default(),
                },
                SFAccCharacter {
                    ident: bob_ident.clone(),
                    config: CharacterConfig::default(),
                },
            ],
        });
        let mut servers = Servers::default();
        let mut state = test_login_state();
        state.active_sso.push(SSOLogin {
            ident: SSOIdent::SF("master".to_string()),
            status: SSOLoginStatus::Loading,
            entries: vec![],
        });
        state.pending_sf_imports = vec![alice_ident, bob_ident];
        let alice = entry(10, "Alice", "f1.sfgame.net");
        let bob = entry(11, "Bob", "https://f1.sfgame.net");
        let mut view = View::Overview;
        let rt = test_runtime();

        let _ = update(
            &mut state,
            &mut servers,
            &mut config,
            &mut view,
            &rt,
            Message::SSOLoginSuccess {
                name: "master".to_string(),
                pass: PWHash::new("pw"),
                entries: vec![alice.clone(), bob.clone()],
                remember: false,
                auto_login: false,
                attempt: None,
            },
        );

        assert!(state.pending_sf_imports.is_empty());
        assert!(state.imported_entries.contains(&alice.id));
        assert!(state.imported_entries.contains(&bob.id));
        let server = servers
            .0
            .get(&ServerIdent::new("f1.sfgame.net").id)
            .expect("server");
        assert_eq!(server.accounts.len(), 2);
    }

    #[test]
    fn released_sso_session_replaces_cached_entry_without_pending_row() {
        let mut state = test_login_state();
        state.active_sso.push(SSOLogin {
            ident: SSOIdent::SF("master".to_string()),
            status: SSOLoginStatus::Success,
            entries: vec![entry(1, "Alice", "https://f1.sfgame.net")],
        });
        let mut servers = Servers::default();
        let mut config = Config::default();
        let mut view = View::Overview;
        let rt = test_runtime();

        let _ = update(
            &mut state,
            &mut servers,
            &mut config,
            &mut view,
            &rt,
            Message::ImportEntryAdded(entry(9, "Alice", "f1.sfgame.net")),
        );

        assert!(state.import_que.is_empty());
        assert_eq!(state.active_sso[0].entries.len(), 1);
        assert_eq!(state.active_sso[0].entries[0].id, ImportID(9));
    }

    #[test]
    fn sso_success_is_hidden_until_import_tab_selected() {
        let mut state = test_login_state();
        state.login_typ = LoginType::SFAccount;
        let entries = vec![entry(5, "Alice", "https://f1.sfgame.net")];
        let mut servers = Servers::default();
        let mut config = Config::default();
        let mut view = View::Overview;
        let rt = test_runtime();

        let _ = update(
            &mut state,
            &mut servers,
            &mut config,
            &mut view,
            &rt,
            Message::SSOSuccess {
                auth_name: "google-user".to_string(),
                entries: entries.clone(),
                provider: SSOProvider::Google,
            },
        );
        assert!(state.import_que.is_empty());
        assert_eq!(state.active_sso.len(), 1);

        let _ = update(
            &mut state,
            &mut servers,
            &mut config,
            &mut view,
            &rt,
            Message::LoginViewChanged(LoginType::Google),
        );
        let selection = state.import_select.as_ref().expect("import selection");
        assert_eq!(selection.entries, entries);
    }

    #[test]
    fn sso_error_marks_only_the_failing_provider_and_retry_resets_it() {
        let mut state = test_login_state();
        state.steam_sso = SSOStatus::Waiting {
            url: "https://steam.example/auth".to_string(),
        };
        state.google_sso = SSOStatus::Waiting {
            url: "https://google.example/auth".to_string(),
        };
        let mut servers = Servers::default();
        let mut config = Config::default();
        let mut view = View::Overview;
        let rt = test_runtime();

        let _ = update(
            &mut state,
            &mut servers,
            &mut config,
            &mut view,
            &rt,
            Message::SSOAuthError {
                provider: SSOProvider::Steam,
                error: "network blip".to_string(),
            },
        );
        assert!(matches!(
            &state.steam_sso,
            SSOStatus::Failed { error } if error == "network blip"
        ));
        assert!(matches!(
            &state.google_sso,
            SSOStatus::Waiting { url } if url == "https://google.example/auth"
        ));

        let _ = update(
            &mut state,
            &mut servers,
            &mut config,
            &mut view,
            &rt,
            Message::SSORetry {
                provider: SSOProvider::Steam,
            },
        );
        assert!(matches!(state.steam_sso, SSOStatus::Initializing));
        assert!(matches!(
            &state.google_sso,
            SSOStatus::Waiting { url } if url == "https://google.example/auth"
        ));
    }

    #[test]
    fn sso_success_marks_provider_authenticated() {
        let mut state = test_login_state();
        let entries = vec![entry(5, "Alice", "https://f1.sfgame.net")];
        let mut servers = Servers::default();
        let mut config = Config::default();
        let mut view = View::Overview;
        let rt = test_runtime();

        let _ = update(
            &mut state,
            &mut servers,
            &mut config,
            &mut view,
            &rt,
            Message::SSOSuccess {
                auth_name: "google-user".to_string(),
                entries,
                provider: SSOProvider::Google,
            },
        );
        assert!(matches!(state.google_sso, SSOStatus::Authenticated));
        assert!(matches!(state.steam_sso, SSOStatus::Initializing));
    }

    #[test]
    fn sso_import_auto_uses_cached_sf_entry() {
        let mut state = test_login_state();
        state.active_sso.push(SSOLogin {
            ident: SSOIdent::SF("master".to_string()),
            status: SSOLoginStatus::Success,
            entries: vec![entry(3, "Bob", "https://f1.sfgame.net")],
        });
        let mut servers = Servers::default();
        let mut config = Config::default();
        let mut view = View::Overview;
        let rt = test_runtime();

        let _ = update(
            &mut state,
            &mut servers,
            &mut config,
            &mut view,
            &rt,
            Message::SSOImportAuto {
                ident: SFCharIdent {
                    name: "Bob".to_string(),
                    server: "f1.sfgame.net".to_string(),
                },
            },
        );

        assert!(state.import_que.is_empty());
        assert!(state.imported_entries.contains(&ImportID(3)));
        let server = servers
            .0
            .get(&ServerIdent::new("f1.sfgame.net").id)
            .expect("server");
        assert_eq!(server.accounts.len(), 1);
        assert!(
            server
                .accounts
                .values()
                .any(|account| account.name == "bob")
        );
    }
}
