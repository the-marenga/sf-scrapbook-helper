use std::collections::{HashMap, HashSet};

use iced::widget::combo_box;
use sf_api::session::{PWHash, ServerConnection};

use crate::model::server::{ServerIdent, Servers};
use crate::persist::config::{Config, SFCharIdent};
use crate::runtime::{ImportEntry, ImportID};
use crate::{AccountID, AccountIdent, AccountInfo, AttemptID, View};

#[derive(Debug, Clone)]
pub enum LoginMessage {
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

pub const ADD_ACCOUNT_USERNAME_ID: &str = "add-account-username";
pub const ACTIVE_ACCOUNT_ERROR: &str = "Account is already active";

pub struct LoginState {
    pub login_typ: LoginType,
    pub name: String,
    pub password: String,
    pub server: String,
    pub error: Option<String>,
    pub active_sso: Vec<SSOLogin>,
    pub import_que: Vec<ImportEntry>,
    pub pending_sf_imports: Vec<SFCharIdent>,
    pub google_sso: SSOStatus,
    pub steam_sso: SSOStatus,
    pub modal: Option<AddAccountModal>,
    pub selected_sf: Option<String>,
    pub imported_entries: HashSet<ImportID>,
    pub server_options: Vec<ServerOption>,
    pub server_combo: combo_box::State<ServerOption>,
    pub server_list_loading: bool,
    pub server_list_error: Option<String>,
    pub next_attempt: u64,
    pub add_account_attempt: Option<ModalAttempt>,
    pub import_attempts: Vec<ImportAttempt>,
}

#[derive(Debug)]
pub enum AddAccountModal {
    Entry,
    Import(Box<ImportSelection>),
}

#[derive(Debug)]
pub enum ModalAttempt {
    Regular { id: AttemptID, ident: AccountIdent },
    Sf { id: AttemptID, name: String },
}

#[derive(Debug, Clone, Copy)]
pub struct ImportAttempt {
    pub id: AttemptID,
    pub import_id: ImportID,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerOption {
    pub url: String,
    pub label: String,
}

impl ServerOption {
    pub fn new(url: String) -> Self {
        let label = format!("{} · {url}", crate::get_server_code(&url));
        Self { url, label }
    }
}

impl std::fmt::Display for ServerOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Debug, Clone)]
pub enum SSOStatus {
    Waiting { url: String },
    Initializing,
    Failed { error: String },
    Authenticated,
}

#[derive(Debug)]
pub struct SSOLogin {
    pub ident: SSOIdent,
    pub status: SSOLoginStatus,
    pub entries: Vec<ImportEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SSOIdent {
    SF(String),
    Google(String),
    Steam(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SSOLoginStatus {
    Loading,
    Success,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportUnavailable {
    Active,
    Configured,
}

impl ImportUnavailable {
    pub fn label(self) -> String {
        match self {
            Self::Active => crate::t!("login-already-active"),
            Self::Configured => crate::t!("login-already-added"),
        }
    }
}

/// The second step of the Add Account dialog: choose which of the freshly
/// fetched SF account characters should be imported.
#[derive(Debug)]
pub struct ImportSelection {
    pub sso_name: String,
    pub password: Option<PWHash>,
    pub remember: bool,
    pub entries: Vec<ImportEntry>,
    pub selected: HashSet<ImportID>,
    pub pending: HashSet<ImportID>,
    pub unavailable: HashMap<ImportID, ImportUnavailable>,
    pub errors: HashMap<ImportID, String>,
}

impl ImportSelection {
    pub fn new(
        sso_name: String,
        password: Option<PWHash>,
        remember: bool,
        entries: Vec<ImportEntry>,
        imported: &HashSet<ImportID>,
    ) -> Self {
        let selected = entries
            .iter()
            .filter(|entry| !imported.contains(&entry.id))
            .map(|entry| entry.id)
            .collect();
        Self {
            sso_name,
            password,
            remember,
            entries,
            selected,
            pending: HashSet::new(),
            unavailable: HashMap::new(),
            errors: HashMap::new(),
        }
    }

    pub fn toggle(
        &mut self,
        id: ImportID,
        selected: bool,
        imported: &HashSet<ImportID>,
    ) {
        if imported.contains(&id)
            || self.pending.contains(&id)
            || self.unavailable.contains_key(&id)
        {
            return;
        }
        self.errors.remove(&id);
        if selected {
            self.selected.insert(id);
        } else {
            self.selected.remove(&id);
        }
    }

    pub fn selected_count(&self, imported: &HashSet<ImportID>) -> usize {
        self.selected
            .iter()
            .filter(|id| {
                !imported.contains(id)
                    && !self.pending.contains(id)
                    && !self.unavailable.contains_key(id)
            })
            .count()
    }

    /// Exclude entries that are already active or configured in the helper.
    pub fn mark_existing_accounts(
        &mut self,
        servers: &Servers,
        config: &Config,
    ) {
        for entry in &self.entries {
            let server_id = ServerIdent::new(entry.server()).id;
            let unavailable = if servers
                .find_account_by_name(&server_id, entry.name())
                .is_some()
            {
                Some(ImportUnavailable::Active)
            } else if config.get_char_conf(entry.name(), server_id).is_some() {
                Some(ImportUnavailable::Configured)
            } else {
                None
            };
            if let Some(reason) = unavailable {
                self.selected.remove(&entry.id);
                self.errors.remove(&entry.id);
                self.unavailable.insert(entry.id, reason);
            }
        }
    }
}

impl LoginState {
    pub fn selection(&self) -> Option<&ImportSelection> {
        match &self.modal {
            Some(AddAccountModal::Import(selection)) => {
                Some(selection.as_ref())
            }
            _ => None,
        }
    }

    pub fn selection_mut(&mut self) -> Option<&mut ImportSelection> {
        match &mut self.modal {
            Some(AddAccountModal::Import(selection)) => {
                Some(selection.as_mut())
            }
            _ => None,
        }
    }

    pub fn is_add_account_open(&self) -> bool {
        self.modal.is_some()
    }

    pub fn close_modal(&mut self) {
        self.modal = None;
    }
}

impl LoginState {
    pub fn next_attempt_id(&mut self) -> AttemptID {
        self.next_attempt += 1;
        AttemptID(self.next_attempt)
    }
}

impl LoginState {
    /// Find the queued import entry matching a character identity (stable
    /// identity rather than queue position).
    pub fn import_id_for(&self, ident: &SFCharIdent) -> Option<ImportID> {
        let i_name = ident.name.trim().to_lowercase();
        let i_server = ServerIdent::new(&ident.server);
        self.import_que
            .iter()
            .find(|entry| {
                let server = ServerIdent::new(&entry.ident.server);
                let name = entry.ident.name.trim().to_lowercase();
                server == i_server && name == i_name
            })
            .map(|entry| entry.id)
    }

    /// Remove the UI metadata for a queued import session.
    pub fn take_import_entry(&mut self, id: ImportID) -> Option<ImportEntry> {
        let pos = self.import_que.iter().position(|entry| entry.id == id)?;
        Some(self.import_que.remove(pos))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Copy)]
pub enum LoginType {
    Regular,
    SFAccount,
    Steam,
    Google,
}

pub struct LoginTarget {
    pub ident: AccountIdent,
    pub server_id: crate::ServerID,
    pub server_url: String,
    pub username: String,
    pub name: String,
}

/// Create the server/account snapshot placeholder for a login and update the
/// view. Returns `None` when the input is invalid or the account is already
/// logged in (in which case the existing account view is selected).
pub fn prepare_login(
    login_state: &mut LoginState,
    servers: &mut Servers,
    view: &mut View,
    name: &str,
    server: &str,
    auto_login: bool,
) -> Option<LoginTarget> {
    let server = server.trim();
    let Some(connection) = ServerConnection::new(server) else {
        login_state.error = Some(crate::t!("login-error-invalid-server"));
        return None;
    };
    let server_ident = ServerIdent::new(server);
    let username = name.trim().to_string();
    let name: String =
        username.chars().map(|c| c.to_ascii_lowercase()).collect();

    let account_id = AccountID::new();
    let ident = AccountIdent {
        server_id: server_ident.id,
        account: account_id,
    };
    let info = AccountInfo::new(&name, ident);
    let server_entry =
        servers.get_or_insert_default(server_ident.clone(), connection);

    if let Some(_existing) =
        server_entry.accounts.values().find(|a| a.name == name)
    {
        login_state.close_modal();
        login_state.selected_sf = None;
        login_state.error = None;
        *view = View::Overview;
        return None;
    }
    login_state.close_modal();
    login_state.selected_sf = None;
    login_state.error = None;
    *view = View::Overview;
    let _ = auto_login;
    server_entry.accounts.insert(account_id, info);

    Some(LoginTarget {
        ident,
        server_id: server_ident.id,
        server_url: server_ident.url,
        username,
        name,
    })
}

use LoginMessage as LoginMsg;
use iced::Task;
use log::error;
use sf_api::sso::{SSOProvider, ServerLookup};

use crate::app::Message as AppMessage;
use crate::model::server::CrawlingStatus;
use crate::persist::backup::{get_newest_backup, restore_backup};
use crate::persist::config::{AccountConfig, CharacterConfig, SFAccCharacter};
use crate::runtime::{Command, RuntimeHandle};
use crate::*;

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
    iced::widget::operation::focus(
        crate::features::login::ADD_ACCOUNT_USERNAME_ID,
    )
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
                        Err(crate::t!("login-error-no-servers"))
                    } else {
                        Ok(options)
                    }
                }
                Err(err) => Err(err.to_string()),
            }
        },
        |result| AppMessage::Login(LoginMsg::ServersLoaded(result)),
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
        return Err(crate::t!("login-error-register-failed"));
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

impl App {
    pub(crate) fn handle_login(
        &mut self,
        message: LoginMessage,
    ) -> Task<AppMessage> {
        let login_state = &mut self.login_state;
        let servers = &mut self.servers;
        let config = &mut self.config;
        let view = &mut self.current_view;
        let rt = &self.runtime;
        match message {
            LoginMsg::ViewAddAccount => {
                cancel_modal_attempts(login_state);
                login_state.modal = Some(AddAccountModal::Entry);
                login_state.login_typ = LoginType::SFAccount;
                login_state.selected_sf = None;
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
            LoginMsg::LoadServers => {
                return start_server_fetch(login_state);
            }
            LoginMsg::ServersLoaded(result) => {
                login_state.server_list_loading = false;
                match result {
                    Ok(options) => {
                        login_state.server_combo =
                            iced::widget::combo_box::State::new(
                                options.clone(),
                            );
                        login_state.server_options = options;
                        login_state.server_list_error = None;
                    }
                    Err(error) => {
                        login_state.server_list_error = Some(error);
                    }
                }
            }
            LoginMsg::SelectServer(server) => {
                login_state.server = server;
                login_state.error = None;
            }
            LoginMsg::CloseAddAccount => {
                cancel_modal_attempts(login_state);
                login_state.close_modal();
                login_state.selected_sf = None;
                login_state.error = None;
                login_state.password.clear();
            }
            LoginMsg::SelectSfAccount(name) => {
                login_state.login_typ = LoginType::SFAccount;
                login_state.pending_sf_imports.clear();
                login_state.selected_sf = Some(name.clone());
                if login_state.is_add_account_open() {
                    login_state.modal = Some(AddAccountModal::Entry);
                }
                login_state.error = None;

                let Some((account_name, pw_hash)) =
                    config.accounts.iter().find_map(|acc| match acc {
                        AccountConfig::SF {
                            name: stored,
                            pw_hash,
                            ..
                        } if stored
                            .trim()
                            .eq_ignore_ascii_case(name.trim()) =>
                        {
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
                            login_state.modal = Some(AddAccountModal::Import(
                                Box::new(import_selection(
                                    servers,
                                    config,
                                    account_name,
                                    Some(pw_hash),
                                    true,
                                    entries,
                                    &login_state.imported_entries,
                                )),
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
                        Some(crate::t!("login-error-in-progress"));
                }
            }
            LoginMsg::ToggleImportEntry { id, selected } => {
                if let Some(AddAccountModal::Import(selection)) =
                    &mut login_state.modal
                {
                    selection
                        .toggle(id, selected, &login_state.imported_entries);
                }
            }
            LoginMsg::SetAllImportEntries { selected } => {
                let available: Vec<ImportID> = login_state
                    .selection()
                    .map(|selection| {
                        selection
                            .entries
                            .iter()
                            .filter(|entry| {
                                !login_state
                                    .imported_entries
                                    .contains(&entry.id)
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
                if let Some(selection) = login_state.selection_mut() {
                    if selected {
                        selection.selected.extend(available);
                    } else {
                        for id in available {
                            selection.selected.remove(&id);
                        }
                    }
                }
            }
            LoginMsg::BackToLogin => {
                cancel_modal_attempts(login_state);
                if login_state.is_add_account_open() {
                    login_state.modal = Some(AddAccountModal::Entry);
                }
                login_state.error = None;
                if matches!(
                    login_state.login_typ,
                    LoginType::SFAccount | LoginType::Regular
                ) {
                    return focus_first_field();
                }
            }
            LoginMsg::ApplyImportSelection => {
                let Some(AddAccountModal::Import(mut selection)) =
                    login_state.modal.take()
                else {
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
                login_state.modal = Some(AddAccountModal::Import(selection));
            }
            LoginMsg::LoginSaved { server_id, name } => {
                let lower = name.trim().to_lowercase();
                let regular =
                    config.accounts.iter().find_map(|acc| match acc {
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
                        (ServerIdent::new(&character.ident.server).id
                            == server_id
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
                    if let Some(entry) = take_entry_for(login_state, &ident) {
                        start_import_login(
                            entry, login_state, servers, config, view, rt,
                            false,
                        );
                    } else {
                        if !login_state.pending_sf_imports.contains(&ident) {
                            login_state.pending_sf_imports.push(ident);
                        }
                        let _ = start_sf_login(
                            login_state, rt, master, pw_hash, false, false,
                            None,
                        );
                    }
                }
            }
            LoginMsg::DiscardImport { id } => {
                _ = login_state.take_import_entry(id);
            }
            LoginMsg::LoginNameInputChange(a) => {
                login_state.name = a;
                login_state.error = None;
            }
            LoginMsg::LoginPWInputChange(a) => {
                login_state.password = a;
                login_state.error = None;
            }
            LoginMsg::LoginSFSubmit => {
                login_state.pending_sf_imports.clear();
                if login_state.is_add_account_open() {
                    login_state.modal = Some(AddAccountModal::Entry);
                }
                login_state.selected_sf = None;
                let name = login_state.name.trim().to_string();
                if name.is_empty() || login_state.password.is_empty() {
                    login_state.error =
                        Some(crate::t!("login-error-credentials"));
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
                        Some(crate::t!("login-error-in-progress"));
                }
            }
            LoginMsg::LoginRegularSubmit => {
                if login_state.is_add_account_open() {
                    login_state.modal = Some(AddAccountModal::Entry);
                }
                login_state.selected_sf = None;
                login_state.error = None;
                let username = login_state.name.trim().to_string();
                let server = login_state.server.trim().to_string();
                let password = login_state.password.clone();
                if username.is_empty() || password.is_empty() {
                    login_state.error =
                        Some(crate::t!("login-error-credentials"));
                    return Task::none();
                }
                if server.is_empty() {
                    login_state.error =
                        Some(crate::t!("login-error-select-server"));
                    return Task::none();
                }
                if ServerConnection::new(&server).is_none() {
                    login_state.error =
                        Some(crate::t!("login-error-invalid-server"));
                    return Task::none();
                }
                let server_ident = ServerIdent::new(&server);
                let name: String =
                    username.chars().map(|c| c.to_ascii_lowercase()).collect();
                if servers.0.get(&server_ident.id).is_some_and(|entry| {
                    entry.accounts.values().any(|acc| acc.name == name)
                }) {
                    login_state.error =
                        Some(crate::t!("login-error-already-added"));
                    return Task::none();
                }
                let pw_hash = PWHash::new(&password);
                let char_config =
                    char_config_for(config, &name, &server_ident.url);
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
            LoginMsg::LoginViewChanged(a) => {
                if login_state.add_account_attempt.is_some() {
                    return Task::none();
                }
                login_state.login_typ = a;
                login_state.error = None;
                if matches!(a, LoginType::SFAccount | LoginType::Regular) {
                    return focus_first_field();
                }
                if !matches!(
                    login_state.modal,
                    Some(AddAccountModal::Import(_))
                ) && let Some(selection) =
                    cached_provider_selection(login_state, servers, config, a)
                {
                    login_state.modal =
                        Some(AddAccountModal::Import(Box::new(selection)));
                }
            }
            LoginMsg::Login {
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
            LoginMsg::LoggininSuccess {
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
                        if !login_state.is_add_account_open() {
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
                        login_state.close_modal();
                        login_state.selected_sf = None;
                        login_state.error = None;
                        login_state.password.clear();
                    } else if let Some(pos) = import_pos {
                        let import_attempt =
                            login_state.import_attempts.remove(pos);
                        if !login_state.is_add_account_open() {
                            rt.send(Command::RemoveAccount(ident));
                            return Task::none();
                        }
                        let registered = register_account(
                            servers, ident, &server_url, &name,
                        );
                        let mut persist_info = None;
                        let mut close_candidate = false;
                        if let Some(selection) = login_state.selection_mut() {
                            selection.pending.remove(&import_attempt.import_id);
                            selection
                                .selected
                                .remove(&import_attempt.import_id);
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
                                    close_candidate =
                                        selection.pending.is_empty()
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
                            if let Some((
                                sso_name,
                                pass,
                                remember_sf,
                                ident_sf,
                            )) = persist_info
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
                            login_state.close_modal();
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
                let Some(player) = server.accounts.get_mut(&ident.account)
                else {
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
                    CrawlingStatus::Waiting
                    | CrawlingStatus::CrawlingFailed(_) => {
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
                                crate::features::crawling::CrawlingMessage::ResetCrawling {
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
            LoginMsg::LoggininFailure {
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
                        if login_state.is_add_account_open() {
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
                        if login_state.is_add_account_open()
                            && let Some(selection) = login_state.selection_mut()
                        {
                            selection.pending.remove(&import_attempt.import_id);
                            selection
                                .selected
                                .remove(&import_attempt.import_id);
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
                let Some(player) = server.accounts.get_mut(&ident.account)
                else {
                    return Task::none();
                };
                player.status = AccountStatus::FatalError(error)
            }
            LoginMsg::SSOLoginSuccess {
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
                        ) && login_state.is_add_account_open()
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
                    login_state.active_sso[idx].status =
                        SSOLoginStatus::Success;
                    login_state.active_sso[idx].entries = entries.clone();
                    login_state.add_account_attempt = None;
                    login_state.error = None;
                    login_state.modal = Some(AddAccountModal::Import(
                        Box::new(import_selection(
                            servers,
                            config,
                            name,
                            Some(pass),
                            remember,
                            entries,
                            &login_state.imported_entries,
                        )),
                    ));
                    return Task::none();
                }

                let ident = SSOIdent::SF(name.clone());

                let Some(idx) = login_state
                    .active_sso
                    .iter()
                    .position(|a| a.ident == ident)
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
                    let pending =
                        std::mem::take(&mut login_state.pending_sf_imports);
                    for target in pending {
                        if let Some(entry) =
                            take_entry_for(login_state, &target)
                        {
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
                                AppMessage::Login(LoginMsg::SSOImportAuto {
                                    ident,
                                })
                            }))
                        }
                        return Task::batch(commands);
                    }
                }
            }
            LoginMsg::SSOLoginFailure {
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
                    if login_state.is_add_account_open() {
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
                if login_state.is_add_account_open() {
                    login_state.modal = Some(AddAccountModal::Entry);
                }
                login_state.error = Some(error);
            }
            LoginMsg::SSOSuccess {
                auth_name,
                entries,
                provider,
            } => {
                *sso_status_mut(login_state, provider) =
                    SSOStatus::Authenticated;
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
                if login_state.is_add_account_open()
                    && !matches!(
                        login_state.modal,
                        Some(AddAccountModal::Import(_))
                    )
                    && login_state.login_typ == relevant_tab
                {
                    login_state.error = None;
                    login_state.modal = Some(AddAccountModal::Import(
                        Box::new(import_selection(
                            servers, config, auth_name, None, false, entries,
                            &login_state.imported_entries,
                        )),
                    ));
                }
            }
            LoginMsg::SSORetry { provider } => {
                *sso_status_mut(login_state, provider) =
                    SSOStatus::Initializing;
                rt.send(Command::RetrySso { provider });
            }
            LoginMsg::SSOAuthError { provider, error } => {
                *sso_status_mut(login_state, provider) =
                    SSOStatus::Failed { error };
            }
            LoginMsg::SSOStatusUpdated { provider, status } => {
                *sso_status_mut(login_state, provider) = status;
            }
            LoginMsg::SSOImport { id } => {
                let Some(entry) = login_state.take_import_entry(id) else {
                    return Task::none();
                };
                start_import_login(
                    entry, login_state, servers, config, view, rt, false,
                );
            }
            LoginMsg::ImportEntryAdded(entry) => {
                let mut updated = false;
                for sso in &mut login_state.active_sso {
                    if let Some(cached) =
                        sso.entries.iter_mut().find(|cached| {
                            same_character(&cached.ident, &entry.ident)
                        })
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
            LoginMsg::SSOImportAuto { ident } => {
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
}

// --- View ---------------------------------------------------------------

use iced::widget::{
    self, button, checkbox, column, container, pick_list, row, rule, space,
    text, text_input,
};
use iced::{Alignment, Element, Length, Padding};
use iced_fonts::lucide;

use crate::app::{Message, SystemMessage};
use crate::get_server_code;
use crate::ui::style;
use crate::ui::widgets::*;
fn saved_sf_accounts(config: &Config) -> Vec<String> {
    let mut names: Vec<String> = config
        .accounts
        .iter()
        .filter_map(|account| match account {
            AccountConfig::SF { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup_by(|a, b| a.trim().eq_ignore_ascii_case(b.trim()));
    names
}

fn sf_loading_name(login_state: &LoginState) -> Option<String> {
    login_state.active_sso.iter().find_map(|sso| {
        let SSOIdent::SF(name) = &sso.ident else {
            return None;
        };
        if !matches!(sso.status, SSOLoginStatus::Loading) {
            return None;
        }
        let selected =
            login_state.selected_sf.as_deref().is_some_and(|value| {
                value.trim().eq_ignore_ascii_case(name.trim())
            });
        let manual = login_state.name.trim().eq_ignore_ascii_case(name.trim());
        (selected || manual).then(|| name.clone())
    })
}

fn import_line<'a>(
    icon: impl Into<Element<'a, Message>>,
    name: impl Into<Element<'a, Message>>,
    trailing: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row!(
        icon.into(),
        name.into(),
        space::horizontal(),
        trailing.into()
    )
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn import_entry_line<'a>(
    entry: &'a ImportEntry,
    selection: &'a ImportSelection,
    imported: &'a HashSet<ImportID>,
) -> Element<'a, Message> {
    let name = titlecase::titlecase(&entry.ident.name).to_string();
    let code = get_server_code(&entry.ident.server);
    if imported.contains(&entry.id) {
        import_line(
            lucide::circle_check()
                .size(14.0)
                .style(style::success_text_style),
            text(name).size(12).style(style::muted_text_style),
            muted_text(crate::t!("login-import-added", code = code)).size(11),
        )
    } else if let Some(reason) = selection.unavailable.get(&entry.id) {
        import_line(
            lucide::circle_check()
                .size(14.0)
                .style(style::muted_text_style),
            text(name).size(12).style(style::muted_text_style),
            muted_text(format!("{code} · {}", reason.label())).size(11),
        )
    } else if selection.pending.contains(&entry.id) {
        import_line(
            lucide::loader().size(14.0),
            text(name).size(12),
            muted_text(crate::t!("login-import-logging-in", code = code))
                .size(11),
        )
    } else if let Some(error) = selection.errors.get(&entry.id) {
        column!(
            row!(
                lucide::triangle_alert()
                    .size(14.0)
                    .style(style::danger_text_style),
                text(name).size(12),
                space::horizontal(),
                muted_text(code).size(11),
            )
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
            text(crate::t!("login-import-failed", error = error.clone()))
                .size(11)
                .style(style::danger_text_style),
        )
        .spacing(2)
        .width(Length::Fill)
        .into()
    } else {
        let id = entry.id;
        import_line(
            checkbox(selection.selected.contains(&id)).on_toggle(
                move |value| {
                    Message::Login(LoginMessage::ToggleImportEntry {
                        id,
                        selected: value,
                    })
                },
            ),
            text(name).size(12),
            muted_text(code).size(11),
        )
    }
}

fn import_selection_modal<'a>(
    login_state: &'a LoginState,
    selection: &'a ImportSelection,
) -> (Element<'a, Message>, Element<'a, Message>) {
    let imported = &login_state.imported_entries;
    let total = selection.entries.len();
    let selected_count = selection.selected_count(imported);
    let mut sorted: Vec<_> = selection.entries.iter().collect();
    sorted.sort_by_key(|entry| {
        (
            get_server_code(&entry.ident.server),
            entry.ident.name.to_lowercase(),
        )
    });

    let body: Element<'a, Message> = if sorted.is_empty() {
        container(muted_text(crate::t!("login-import-none-found")).size(12))
            .width(Length::Fill)
            .into()
    } else {
        let mut list = column!().width(Length::Fill);
        for (index, entry) in sorted.iter().enumerate() {
            if index > 0 {
                list = list
                    .push(rule::horizontal(1).style(style::separator_style));
            }
            list = list.push(
                container(import_entry_line(entry, selection, imported))
                    .padding(Padding {
                        top: 6.0,
                        right: 18.0,
                        bottom: 6.0,
                        left: 8.0,
                    })
                    .width(Length::Fill),
            );
        }
        let selectable: Vec<_> = sorted
            .iter()
            .filter(|entry| {
                !imported.contains(&entry.id)
                    && !selection.pending.contains(&entry.id)
                    && !selection.unavailable.contains_key(&entry.id)
                    && !selection.errors.contains_key(&entry.id)
            })
            .collect();
        let available_count = selectable.len();
        let all_selected = available_count > 0
            && selectable
                .iter()
                .all(|entry| selection.selected.contains(&entry.id));
        let mut select_all =
            checkbox(all_selected).label(crate::t!("login-import-select-all"));
        if available_count > 0 {
            select_all = select_all.on_toggle(|value| {
                Message::Login(LoginMessage::SetAllImportEntries {
                    selected: value,
                })
            });
        }
        let failed_count = selection.errors.len();
        let height = (sorted.len().clamp(1, 7) as f32) * 33.0
            + failed_count as f32 * 16.0;
        let mut summary = row!(
            text(crate::t!("login-import-found", count = total)).size(12),
            space::horizontal(),
            muted_text(crate::t!(
                "login-import-selected",
                count = selected_count
            ))
            .size(11),
        )
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill);
        if failed_count > 0 {
            summary = summary.push(
                text(crate::t!(
                    "login-import-failed-count",
                    count = failed_count
                ))
                .size(11)
                .style(style::danger_text_style),
            );
        }
        summary = summary.push(select_all);
        column!(
            summary,
            container(
                widget::scrollable(list)
                    .height(Length::Fixed(height))
                    .width(Length::Fill)
            )
            .style(style::card_style)
            .width(Length::Fill),
        )
        .spacing(8)
        .width(Length::Fill)
        .into()
    };

    let back = button(
        row!(
            lucide::arrow_left().size(14.0),
            text(crate::t!("common-back"))
        )
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .padding([4, 10])
    .style(style::toolbar_button_style)
    .on_press(Message::Login(LoginMessage::BackToLogin));
    let cancel = modal_button(
        crate::t!("common-cancel"),
        style::toolbar_button_style,
        Message::Login(LoginMessage::CloseAddAccount),
    );
    let pending_count = selection.pending.len();
    let add_label = if pending_count > 0 {
        crate::t!("login-import-adding", count = pending_count)
    } else {
        crate::t!("login-import-add", count = selected_count)
    };
    let add = modal_primary_button(
        add_label,
        selected_count > 0 && pending_count == 0,
        Message::Login(LoginMessage::ApplyImportSelection),
    );
    let footer = modal_footer(row!(back, space::horizontal(), cancel, add));
    (body, footer)
}

fn login_entry_modal<'a>(
    config: &'a Config,
    login_state: &'a LoginState,
) -> (Element<'a, Message>, Element<'a, Message>) {
    let logging_in = login_state.add_account_attempt.is_some();
    let tab = |kind: LoginType, label: String| -> Element<'static, Message> {
        let tab = button(text(label).size(12))
            .padding([4, 10])
            .style(active_toolbar_button_style(kind == login_state.login_typ));
        if logging_in {
            tab.into()
        } else {
            tab.on_press(Message::Login(LoginMessage::LoginViewChanged(kind)))
                .into()
        }
    };
    let tabs = row!(
        tab(LoginType::SFAccount, crate::t!("login-tab-sf")),
        tab(LoginType::Regular, crate::t!("login-tab-regular")),
        tab(LoginType::Steam, crate::t!("login-tab-steam")),
        tab(LoginType::Google, crate::t!("login-tab-google")),
    )
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let error = login_state.error.as_ref().map(|error| {
        row!(
            lucide::triangle_alert()
                .size(14.0)
                .style(style::danger_text_style),
            text(error.clone()).size(12).style(style::danger_text_style),
        )
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill)
    });

    let input_style = style::search_input_style;
    let login_input = |placeholder: String, value: &'a str| {
        text_input(&placeholder, value)
            .id(ADD_ACCOUNT_USERNAME_ID)
            .on_input(|value| {
                Message::Login(LoginMessage::LoginNameInputChange(value))
            })
            .padding([7, 10])
            .size(12)
            .style(input_style)
            .width(Length::Fill)
    };
    let password_input = |on_submit: LoginMessage| {
        text_input(
            &crate::t!("login-password-placeholder"),
            &login_state.password,
        )
        .on_input(|value| {
            Message::Login(LoginMessage::LoginPWInputChange(value))
        })
        .on_submit(Message::Login(on_submit))
        .secure(true)
        .padding([7, 10])
        .size(12)
        .style(input_style)
        .width(Length::Fill)
    };

    let content: Element<'a, Message> = match login_state.login_typ {
        LoginType::SFAccount => {
            let saved = saved_sf_accounts(config);
            let placeholder = if saved.is_empty() {
                crate::t!("login-no-saved-sf")
            } else {
                crate::t!("login-select-saved-sf")
            };
            let picker =
                pick_list(saved, login_state.selected_sf.clone(), |name| {
                    Message::Login(LoginMessage::SelectSfAccount(name))
                })
                .placeholder(placeholder)
                .width(Length::Fill);
            let mut sf = column!(
                header_label(crate::t!("login-login-with-username")),
                login_input(crate::t!("login-sf-username"), &login_state.name),
                password_input(LoginMessage::LoginSFSubmit),
            )
            .spacing(8)
            .width(Length::Fill);
            sf = sf.push(
                row!(
                    container(
                        rule::horizontal(1).style(style::separator_style)
                    )
                    .width(Length::Fill),
                    muted_text(crate::t!("login-or")).size(11),
                    container(
                        rule::horizontal(1).style(style::separator_style)
                    )
                    .width(Length::Fill),
                )
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            );
            sf = sf
                .push(header_label(crate::t!("login-saved-accounts")))
                .push(picker);
            if let Some(name) = sf_loading_name(login_state) {
                sf = sf.push(loader_row(crate::t!(
                    "login-logging-in-as",
                    name = name
                )));
            }
            sf.into()
        }
        LoginType::Regular => {
            let server_picker: Element<'a, Message> = if !login_state
                .server_options
                .is_empty()
            {
                let selected: Option<ServerOption> = login_state
                    .server_options
                    .iter()
                    .find(|option| {
                        ServerIdent::new(&option.url)
                            == ServerIdent::new(&login_state.server)
                    })
                    .cloned();
                combo_box(
                    &login_state.server_combo,
                    &crate::t!("login-search-servers"),
                    selected.as_ref(),
                    |option: ServerOption| {
                        Message::Login(LoginMessage::SelectServer(option.url))
                    },
                )
                .padding([7, 10])
                .size(12)
                .input_style(input_style)
                .width(Length::Fill)
                .menu_height(Length::Fixed(220.0))
                .into()
            } else if login_state.server_list_loading {
                loader_row(crate::t!("login-loading-servers"))
            } else {
                let retry = || {
                    button(text(crate::t!("common-retry")).size(12))
                        .padding([4, 10])
                        .style(style::toolbar_button_style)
                        .on_press(Message::Login(LoginMessage::LoadServers))
                };
                if let Some(error) = &login_state.server_list_error {
                    column!(
                        error_row(crate::t!(
                            "login-could-not-load-servers",
                            error = error.clone()
                        )),
                        retry(),
                    )
                    .spacing(6)
                    .width(Length::Fill)
                    .into()
                } else {
                    row!(
                        muted_text(crate::t!("login-no-servers-available"))
                            .size(12),
                        space::horizontal(),
                        retry(),
                    )
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .width(Length::Fill)
                    .into()
                }
            };
            let mut regular = column!(
                login_input(crate::t!("login-username"), &login_state.name),
                password_input(LoginMessage::LoginRegularSubmit),
                header_label(crate::t!("login-server")),
                server_picker,
            )
            .spacing(8)
            .width(Length::Fill);
            if matches!(
                login_state.add_account_attempt,
                Some(ModalAttempt::Regular { .. })
            ) {
                regular = regular.push(loader_row(crate::t!(
                    "login-logging-in-as",
                    name = login_state.name.clone()
                )));
            }
            regular.into()
        }
        LoginType::Steam | LoginType::Google => {
            let (status, provider) = match login_state.login_typ {
                LoginType::Steam => (&login_state.steam_sso, "Steam"),
                _ => (&login_state.google_sso, "Google"),
            };
            match status {
                SSOStatus::Waiting { .. } => column!(
                    text(crate::t!(
                        "login-sign-in-browser",
                        provider = provider
                    ))
                    .size(12),
                    muted_text(crate::t!("login-sso-auto-finish")).size(11),
                )
                .spacing(4)
                .width(Length::Fill)
                .into(),
                SSOStatus::Initializing => loader_row(crate::t!(
                    "login-preparing-sso",
                    provider = provider
                )),
                SSOStatus::Failed { error } => column!(
                    error_row(crate::t!(
                        "login-sso-failed",
                        provider = provider
                    )),
                    muted_text(error.clone()).size(11),
                )
                .spacing(4)
                .width(Length::Fill)
                .into(),
                SSOStatus::Authenticated => column!(
                    text(crate::t!("login-signed-in", provider = provider))
                        .size(12),
                    muted_text(crate::t!("login-sso-open-list")).size(11),
                )
                .spacing(4)
                .width(Length::Fill)
                .into(),
            }
        }
    };

    let mut body_col = column!(tabs).spacing(14).width(Length::Fill);
    if let Some(error) = error {
        body_col = body_col.push(error);
    }
    body_col = body_col.push(content);

    let cancel = modal_button(
        crate::t!("common-cancel"),
        style::toolbar_button_style,
        Message::Login(LoginMessage::CloseAddAccount),
    );
    let creds_ready = !logging_in
        && !login_state.name.trim().is_empty()
        && !login_state.password.is_empty();
    let login_label = if logging_in {
        crate::t!("login-logging-in")
    } else {
        crate::t!("login-log-in")
    };
    let action: Element<'a, Message> = match login_state.login_typ {
        LoginType::SFAccount => modal_primary_button(
            login_label,
            creds_ready,
            Message::Login(LoginMessage::LoginSFSubmit),
        ),
        LoginType::Regular => modal_primary_button(
            login_label,
            creds_ready && !login_state.server.trim().is_empty(),
            Message::Login(LoginMessage::LoginRegularSubmit),
        ),
        LoginType::Steam | LoginType::Google => {
            let (status, provider) = match login_state.login_typ {
                LoginType::Steam => {
                    (&login_state.steam_sso, SSOProvider::Steam)
                }
                _ => (&login_state.google_sso, SSOProvider::Google),
            };
            let retry = Message::Login(LoginMessage::SSORetry { provider });
            match status {
                SSOStatus::Waiting { url } => modal_primary_button(
                    crate::t!("login-open-login-page"),
                    true,
                    Message::System(SystemMessage::OpenLink(url.clone())),
                ),
                SSOStatus::Initializing => modal_primary_button(
                    crate::t!("login-waiting"),
                    false,
                    retry,
                ),
                SSOStatus::Failed { .. } => {
                    modal_primary_button(crate::t!("common-retry"), true, retry)
                }
                SSOStatus::Authenticated => modal_primary_button(
                    crate::t!("login-view-accounts"),
                    true,
                    Message::Login(LoginMessage::LoginViewChanged(
                        login_state.login_typ,
                    )),
                ),
            }
        }
    };
    let footer = modal_footer(row!(space::horizontal(), cancel, action));
    (body_col.into(), footer)
}

pub(crate) fn add_account_modal_content<'a>(
    config: &'a Config,
    login_state: &'a LoginState,
) -> Element<'a, Message> {
    let (header_row, body, footer) =
        if let Some(selection) = login_state.selection() {
            let (body, footer) = import_selection_modal(login_state, selection);
            (
                row!(
                    text(crate::t!("login-import-title")).size(14),
                    space::horizontal(),
                    muted_text(selection.sso_name.clone()).size(12),
                )
                .spacing(10)
                .align_y(Alignment::Center)
                .width(Length::Fill),
                container(body).padding([12, 14]).width(Length::Fill).into(),
                footer,
            )
        } else {
            let (body, footer) = login_entry_modal(config, login_state);
            (
                row!(text(crate::t!("login-add-account-title")).size(14))
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
                container(body).padding([12, 14]).width(Length::Fill).into(),
                footer,
            )
        };
    modal_card(480.0, vec![modal_header(header_row), body, footer])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepare_login_creates_placeholder_and_detects_duplicates() {
        let mut state = LoginState {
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
            selected_sf: None,
            modal: None,
            imported_entries: HashSet::new(),
            server_options: vec![],
            server_combo: combo_box::State::default(),
            server_list_loading: false,
            server_list_error: None,
            next_attempt: 0,
            add_account_attempt: None,
            import_attempts: vec![],
        };
        let mut servers = Servers::default();
        let mut view = View::Overview;

        let target = prepare_login(
            &mut state, &mut servers, &mut view, " Alice ", "f1.sfgame.net",
            false,
        )
        .expect("new account");
        assert_eq!(target.name, "alice");
        assert_eq!(target.server_url, "f1.sfgame.net");
        assert!(matches!(view, View::Overview));
        assert_eq!(
            servers
                .get_ident(&target.ident)
                .expect("placeholder snapshot")
                .1
                .name,
            "alice"
        );

        // Logging in the same account again selects the existing snapshot.
        let duplicate = prepare_login(
            &mut state, &mut servers, &mut view, "alice", "f1.sfgame.net",
            false,
        );
        assert!(duplicate.is_none());

        let invalid = prepare_login(
            &mut state, &mut servers, &mut view, "bob", "not a valid url",
            false,
        );
        assert!(invalid.is_none());
        assert!(state.error.is_some());
    }

    #[test]
    fn import_selection_selects_available_entries_by_default() {
        let entries = vec![
            ImportEntry {
                id: ImportID(1),
                ident: SFCharIdent {
                    name: "Alice".to_string(),
                    server: "https://f1.sfgame.net".to_string(),
                },
            },
            ImportEntry {
                id: ImportID(2),
                ident: SFCharIdent {
                    name: "Bob".to_string(),
                    server: "https://f1.sfgame.net".to_string(),
                },
            },
        ];
        let imported = HashSet::from([ImportID(2)]);
        let mut selection = ImportSelection::new(
            "master".to_string(),
            None,
            true,
            entries,
            &imported,
        );
        assert!(selection.selected.contains(&ImportID(1)));
        assert!(!selection.selected.contains(&ImportID(2)));
        assert_eq!(selection.selected_count(&imported), 1);

        selection.toggle(ImportID(2), true, &imported);
        assert!(!selection.selected.contains(&ImportID(2)));
        selection.toggle(ImportID(1), false, &imported);
        assert_eq!(selection.selected_count(&imported), 0);
    }

    #[test]
    fn import_selection_marks_active_and_configured_accounts_unavailable() {
        use crate::persist::config::{
            AccountConfig, CharacterConfig, SFAccCharacter,
        };

        let mut servers = Servers::default();
        let server_ident = ServerIdent::new("https://f1.sfgame.net/");
        let connection = ServerConnection::new(&server_ident.url).unwrap();
        let active_ident = AccountIdent {
            server_id: server_ident.id,
            account: AccountID::new(),
        };
        servers
            .get_or_insert_default(server_ident.clone(), connection)
            .accounts
            .insert(
                active_ident.account,
                AccountInfo::new("Alice", active_ident),
            );
        let mut config = Config::default();
        config.accounts.push(AccountConfig::SF {
            name: "master".to_string(),
            pw_hash: PWHash::new("pw"),
            characters: vec![
                SFAccCharacter {
                    ident: SFCharIdent {
                        name: "Alice".to_string(),
                        server: "f1.sfgame.net".to_string(),
                    },
                    config: CharacterConfig::default(),
                },
                SFAccCharacter {
                    ident: SFCharIdent {
                        name: "Bob".to_string(),
                        server: "f1.sfgame.net".to_string(),
                    },
                    config: CharacterConfig::default(),
                },
            ],
        });
        let entries = vec![
            ImportEntry {
                id: ImportID(10),
                ident: SFCharIdent {
                    name: " alice ".to_string(),
                    server: "f1.sfgame.net".to_string(),
                },
            },
            ImportEntry {
                id: ImportID(11),
                ident: SFCharIdent {
                    name: "Bob".to_string(),
                    server: "https://f1.sfgame.net".to_string(),
                },
            },
            ImportEntry {
                id: ImportID(12),
                ident: SFCharIdent {
                    name: "Alice".to_string(),
                    server: "f2.sfgame.net".to_string(),
                },
            },
            ImportEntry {
                id: ImportID(13),
                ident: SFCharIdent {
                    name: "Carol".to_string(),
                    server: "f1.sfgame.net".to_string(),
                },
            },
        ];
        let imported = HashSet::new();
        let mut selection = ImportSelection::new(
            "master".to_string(),
            None,
            true,
            entries,
            &imported,
        );
        selection.mark_existing_accounts(&servers, &config);

        assert_eq!(
            selection.unavailable.get(&ImportID(10)),
            Some(&ImportUnavailable::Active)
        );
        assert_eq!(
            selection.unavailable.get(&ImportID(11)),
            Some(&ImportUnavailable::Configured)
        );
        assert!(!selection.unavailable.contains_key(&ImportID(12)));
        assert!(!selection.unavailable.contains_key(&ImportID(13)));
        assert!(!selection.selected.contains(&ImportID(10)));
        assert!(!selection.selected.contains(&ImportID(11)));
        assert!(selection.selected.contains(&ImportID(12)));
        assert!(selection.selected.contains(&ImportID(13)));
        assert!(selection.errors.is_empty());
        assert_eq!(
            selection.unavailable[&ImportID(10)].label(),
            "Already active"
        );
        assert_eq!(
            selection.unavailable[&ImportID(11)].label(),
            "Already added"
        );
        assert_eq!(selection.selected_count(&imported), 2);
        assert_eq!(
            servers.find_account_by_name(&server_ident.id, " ALICE "),
            Some(active_ident)
        );
        assert_eq!(
            servers.find_account_by_name(
                &ServerIdent::new("f2.sfgame.net").id,
                "alice"
            ),
            None
        );
    }

    #[test]
    fn import_metadata_is_looked_up_by_identity_and_id() {
        let mut state = LoginState {
            login_typ: LoginType::Regular,
            name: String::new(),
            password: String::new(),
            server: String::new(),
            error: None,
            active_sso: vec![],
            import_que: vec![
                ImportEntry {
                    id: ImportID(1),
                    ident: SFCharIdent {
                        name: "Alice".to_string(),
                        server: "https://f1.sfgame.net".to_string(),
                    },
                },
                ImportEntry {
                    id: ImportID(2),
                    ident: SFCharIdent {
                        name: "Bob".to_string(),
                        server: "https://f1.sfgame.net".to_string(),
                    },
                },
            ],
            pending_sf_imports: vec![],
            google_sso: SSOStatus::Initializing,
            steam_sso: SSOStatus::Initializing,
            selected_sf: None,
            modal: None,
            imported_entries: HashSet::new(),
            server_options: vec![],
            server_combo: combo_box::State::default(),
            server_list_loading: false,
            server_list_error: None,
            next_attempt: 0,
            add_account_attempt: None,
            import_attempts: vec![],
        };

        let id = state
            .import_id_for(&SFCharIdent {
                name: " alice ".to_string(),
                server: "F1.SFGAME.NET".to_string(),
            })
            .unwrap();
        assert_eq!(id, ImportID(1));
        let entry = state.take_import_entry(id).unwrap();
        assert_eq!(entry.name(), "Alice");
        assert_eq!(state.import_que.len(), 1);
        assert_eq!(state.import_que[0].name(), "Bob");
        assert!(state.take_import_entry(id).is_none());
    }
}

#[cfg(test)]
mod handler_tests {
    use super::*;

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
            selected_sf: None,
            modal: None,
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

    fn test_app(
        login_state: LoginState,
        servers: Servers,
        config: Config,
    ) -> App {
        let (runtime, runtime_key) = crate::runtime::start_runtime(2, false, 0);
        App {
            servers,
            current_view: View::Overview,
            login_state,
            overview: Default::default(),
            config,
            should_update: false,
            class_images: Default::default(),
            runtime,
            runtime_key,
        }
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
        state.modal = Some(AddAccountModal::Import(Box::new(selection)));
        let config = Config::default();

        let mut app = test_app(state, servers, config);
        let _ = app.handle_login(LoginMsg::ApplyImportSelection);

        let selection = app.login_state.selection().expect("selection remains");
        assert_eq!(
            selection.unavailable.get(&alice.id),
            Some(&ImportUnavailable::Active)
        );
        assert!(selection.errors.is_empty());
        assert!(!selection.selected.contains(&alice.id));
        assert!(!selection.pending.contains(&alice.id));
        assert!(selection.selected.contains(&bob.id));
        assert!(selection.pending.contains(&bob.id));
        assert_eq!(app.login_state.import_attempts.len(), 1);
        assert_eq!(app.login_state.import_attempts[0].import_id, bob.id);
        assert_eq!(
            app.servers
                .0
                .get(&existing.server_id)
                .expect("server")
                .accounts
                .len(),
            1
        );
        assert!(
            app.servers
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
        state.modal = Some(AddAccountModal::Import(Box::new(selection)));
        state.import_attempts.push(ImportAttempt {
            id: AttemptID(5),
            import_id: alice.id,
        });
        let config = Config::default();

        let mut app = test_app(state, servers, config);
        let _ = app.handle_login(LoginMsg::LoggininSuccess {
            ident: duplicate,
            total_pages: 1,
            auth: PlayerAuth::SSO,
            remember: false,
            server_url: "https://f1.sfgame.net".to_string(),
            name: "alice".to_string(),
            attempt: Some(AttemptID(5)),
        });

        let selection = app.login_state.selection().expect("selection remains");
        assert_eq!(
            selection.unavailable.get(&alice.id),
            Some(&ImportUnavailable::Active)
        );
        assert!(selection.errors.is_empty());
        assert!(!selection.pending.contains(&alice.id));
        assert!(!selection.selected.contains(&alice.id));
        assert!(app.login_state.import_attempts.is_empty());
        let accounts = &app
            .servers
            .0
            .get(&existing.server_id)
            .expect("server")
            .accounts;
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
        let servers = Servers::default();
        let mut state = test_login_state();
        state.active_sso.push(SSOLogin {
            ident: SSOIdent::SF("master".to_string()),
            status: SSOLoginStatus::Loading,
            entries: vec![],
        });
        state.pending_sf_imports = vec![bob_ident];
        let alice = entry(10, "Alice", "f1.sfgame.net");
        let bob = entry(11, "Bob", "https://f1.sfgame.net");

        let mut app = test_app(state, servers, config);
        let _ = app.handle_login(LoginMsg::SSOLoginSuccess {
            name: "master".to_string(),
            pass: PWHash::new("pw"),
            entries: vec![alice.clone(), bob.clone()],
            remember: false,
            auto_login: false,
            attempt: None,
        });

        let AccountConfig::SF { characters, .. } = &app.config.accounts[0]
        else {
            panic!("expected SF account");
        };
        assert_eq!(characters.len(), 1);
        assert_eq!(characters[0].ident.name, "Bob");
        assert!(app.login_state.import_que.is_empty());
        assert_eq!(app.login_state.active_sso[0].entries.len(), 2);
        assert!(
            app.login_state.active_sso[0]
                .entries
                .iter()
                .any(|entry| entry.id == alice.id)
        );
        assert!(app.login_state.imported_entries.contains(&bob.id));
        let server = app
            .servers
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

        let _ =
            app.handle_login(LoginMsg::SelectSfAccount("master".to_string()));
        let selection = app.login_state.selection().expect("import selection");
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
        let servers = Servers::default();
        let mut state = test_login_state();
        state.active_sso.push(SSOLogin {
            ident: SSOIdent::SF("master".to_string()),
            status: SSOLoginStatus::Loading,
            entries: vec![],
        });
        state.pending_sf_imports = vec![alice_ident, bob_ident];
        let alice = entry(10, "Alice", "f1.sfgame.net");
        let bob = entry(11, "Bob", "https://f1.sfgame.net");

        let mut app = test_app(state, servers, config);
        let _ = app.handle_login(LoginMsg::SSOLoginSuccess {
            name: "master".to_string(),
            pass: PWHash::new("pw"),
            entries: vec![alice.clone(), bob.clone()],
            remember: false,
            auto_login: false,
            attempt: None,
        });

        assert!(app.login_state.pending_sf_imports.is_empty());
        assert!(app.login_state.imported_entries.contains(&alice.id));
        assert!(app.login_state.imported_entries.contains(&bob.id));
        let server = app
            .servers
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
        let servers = Servers::default();
        let config = Config::default();

        let mut app = test_app(state, servers, config);
        let _ = app.handle_login(LoginMsg::ImportEntryAdded(entry(
            9, "Alice", "f1.sfgame.net",
        )));

        assert!(app.login_state.import_que.is_empty());
        assert_eq!(app.login_state.active_sso[0].entries.len(), 1);
        assert_eq!(app.login_state.active_sso[0].entries[0].id, ImportID(9));
    }

    #[test]
    fn sso_success_is_hidden_until_import_tab_selected() {
        let mut state = test_login_state();
        state.login_typ = LoginType::SFAccount;
        let entries = vec![entry(5, "Alice", "https://f1.sfgame.net")];
        let servers = Servers::default();
        let config = Config::default();

        let mut app = test_app(state, servers, config);
        let _ = app.handle_login(LoginMsg::SSOSuccess {
            auth_name: "google-user".to_string(),
            entries: entries.clone(),
            provider: SSOProvider::Google,
        });
        assert!(app.login_state.import_que.is_empty());
        assert_eq!(app.login_state.active_sso.len(), 1);

        let _ = app.handle_login(LoginMsg::LoginViewChanged(LoginType::Google));
        let selection = app.login_state.selection().expect("import selection");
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
        let servers = Servers::default();
        let config = Config::default();

        let mut app = test_app(state, servers, config);
        let _ = app.handle_login(LoginMsg::SSOAuthError {
            provider: SSOProvider::Steam,
            error: "network blip".to_string(),
        });
        assert!(matches!(
            &app.login_state.steam_sso,
            SSOStatus::Failed { error } if error == "network blip"
        ));
        assert!(matches!(
            &app.login_state.google_sso,
            SSOStatus::Waiting { url } if url == "https://google.example/auth"
        ));

        let _ = app.handle_login(LoginMsg::SSORetry {
            provider: SSOProvider::Steam,
        });
        assert!(matches!(app.login_state.steam_sso, SSOStatus::Initializing));
        assert!(matches!(
            &app.login_state.google_sso,
            SSOStatus::Waiting { url } if url == "https://google.example/auth"
        ));
    }

    #[test]
    fn sso_success_marks_provider_authenticated() {
        let state = test_login_state();
        let entries = vec![entry(5, "Alice", "https://f1.sfgame.net")];
        let servers = Servers::default();
        let config = Config::default();

        let mut app = test_app(state, servers, config);
        let _ = app.handle_login(LoginMsg::SSOSuccess {
            auth_name: "google-user".to_string(),
            entries,
            provider: SSOProvider::Google,
        });
        assert!(matches!(
            app.login_state.google_sso,
            SSOStatus::Authenticated
        ));
        assert!(matches!(app.login_state.steam_sso, SSOStatus::Initializing));
    }

    #[test]
    fn sso_import_auto_uses_cached_sf_entry() {
        let mut state = test_login_state();
        state.active_sso.push(SSOLogin {
            ident: SSOIdent::SF("master".to_string()),
            status: SSOLoginStatus::Success,
            entries: vec![entry(3, "Bob", "https://f1.sfgame.net")],
        });
        let servers = Servers::default();
        let config = Config::default();

        let mut app = test_app(state, servers, config);
        let _ = app.handle_login(LoginMsg::SSOImportAuto {
            ident: SFCharIdent {
                name: "Bob".to_string(),
                server: "f1.sfgame.net".to_string(),
            },
        });

        assert!(app.login_state.import_que.is_empty());
        assert!(app.login_state.imported_entries.contains(&ImportID(3)));
        let server = app
            .servers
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
