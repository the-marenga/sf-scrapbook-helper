use std::collections::{HashMap, HashSet};

use iced::widget::combo_box;
use sf_api::session::{PWHash, ServerConnection};

use crate::{
    AccountID, AccountIdent, AccountInfo, AttemptID, View,
    backend::{ImportEntry, ImportID},
    config::{Config, SFCharIdent},
    server::{ServerIdent, Servers},
};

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
    pub add_account_open: bool,
    pub selected_sf: Option<String>,
    pub import_select: Option<ImportSelection>,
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
    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "Already active",
            Self::Configured => "Already added",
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
        login_state.error = Some("Invalid Server URL".to_string());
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
        login_state.add_account_open = false;
        login_state.import_select = None;
        login_state.selected_sf = None;
        login_state.error = None;
        *view = View::Overview;
        return None;
    }
    login_state.add_account_open = false;
    login_state.import_select = None;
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
            add_account_open: false,
            selected_sf: None,
            import_select: None,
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
        use crate::config::{AccountConfig, CharacterConfig, SFAccCharacter};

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
            add_account_open: false,
            selected_sf: None,
            import_select: None,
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
