use std::collections::HashSet;

use chrono::{DateTime, Local};
use num_format::ToFormattedString;

use crate::{
    AccountIdent, ServerID,
    backend::{ImportEntry, ImportID},
    config::{AccountConfig, CharacterConfig, Config},
    login::LoginState,
    player::{AccountInfo, AccountStatus},
    server::{CrawlingStatus, ServerIdent, ServerInfo, Servers},
};

#[derive(Default, Debug)]
pub struct OverviewState {
    pub selected: HashSet<RowKey>,
    pub search: String,
    pub sort: Option<SortSpec>,
    pub hovered: Option<RowKey>,
    pub confirm_batch_forget: bool,
    pub confirm_paid_attack: Option<(AccountIdent, u32)>,
    pub settings_draft: Option<BulkSettingsDraft>,
    pub settings_open: bool,
    pub crawler_settings_open: bool,
    pub account_config_open: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulkSetting {
    AutoLogin,
    AutoBattle,
    AutoLure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TriChange {
    #[default]
    Unchanged,
    Enable,
    Disable,
}

impl TriChange {
    pub fn desired(self) -> Option<bool> {
        match self {
            TriChange::Unchanged => None,
            TriChange::Enable => Some(true),
            TriChange::Disable => Some(false),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BulkSettingsDraft {
    pub login: TriChange,
    pub auto_battle: TriChange,
    pub auto_lure: TriChange,
}

impl BulkSettingsDraft {
    pub fn is_dirty(&self) -> bool {
        self.login != TriChange::Unchanged
            || self.auto_battle != TriChange::Unchanged
            || self.auto_lure != TriChange::Unchanged
    }

    pub fn get(&self, setting: BulkSetting) -> TriChange {
        match setting {
            BulkSetting::AutoLogin => self.login,
            BulkSetting::AutoBattle => self.auto_battle,
            BulkSetting::AutoLure => self.auto_lure,
        }
    }

    pub fn set(&mut self, setting: BulkSetting, change: TriChange) {
        match setting {
            BulkSetting::AutoLogin => self.login = change,
            BulkSetting::AutoBattle => self.auto_battle = change,
            BulkSetting::AutoLure => self.auto_lure = change,
        }
    }

    /// Selecting the already-selected choice reverts the field to unchanged.
    pub fn choose(&mut self, setting: BulkSetting, change: TriChange) {
        let next = if self.get(setting) == change {
            TriChange::Unchanged
        } else {
            change
        };
        self.set(setting, next);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingSummary {
    AllEnabled(usize),
    AllDisabled(usize),
    Mixed { enabled: usize, disabled: usize },
}

pub fn setting_summary<'a>(
    configs: impl IntoIterator<Item = &'a CharacterConfig>,
    setting: BulkSetting,
) -> Option<SettingSummary> {
    let mut enabled = 0usize;
    let mut disabled = 0usize;
    for config in configs {
        let value = match setting {
            BulkSetting::AutoLogin => config.login,
            BulkSetting::AutoBattle => config.auto_battle,
            BulkSetting::AutoLure => config.auto_lure,
        };
        if value {
            enabled += 1;
        } else {
            disabled += 1;
        }
    }
    if enabled + disabled == 0 {
        None
    } else if disabled == 0 {
        Some(SettingSummary::AllEnabled(enabled))
    } else if enabled == 0 {
        Some(SettingSummary::AllDisabled(disabled))
    } else {
        Some(SettingSummary::Mixed { enabled, disabled })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortColumn {
    Status,
    Character,
    Server,
    Arena,
    AutoBattle,
    AutoLure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    Ascending,
    Descending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortSpec {
    pub column: SortColumn,
    pub order: SortOrder,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RowKey {
    Active(AccountIdent),
    Saved {
        server_id: ServerID,
        server_url: String,
        name: String,
    },
    Pending(ImportID),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrawlKind {
    Waiting,
    Restoring,
    Crawling,
    Finished,
    Error,
}

#[derive(Debug, Clone)]
pub struct CrawlingDisplay {
    pub kind: CrawlKind,
    pub label: String,
    pub tooltip: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowStatusKind {
    Idle,
    Busy,
    LoggingIn,
    Error,
    LoggedOut,
    SsoPending,
}

#[derive(Debug, Clone)]
pub struct SavedAccount {
    pub server_id: ServerID,
    pub server_url: String,
    pub name: String,
    pub config: CharacterConfig,
}

#[derive(Debug, Clone)]
pub enum RowKind {
    Active(AccountIdent),
    Saved(SavedAccount),
    Pending(ImportEntry),
}

#[derive(Debug, Clone)]
pub struct OverviewRow {
    pub key: RowKey,
    pub kind: RowKind,
    pub name: String,
    pub server_url: String,
    pub status_label: String,
    pub status_detail: Option<String>,
    pub status_kind: RowStatusKind,
    pub online: bool,
    pub next_free_fight: Option<DateTime<Local>>,
    pub auto_battle: Option<bool>,
    pub auto_lure: Option<bool>,
    pub scrapbook_count: Option<usize>,
    pub crawling: Option<CrawlingDisplay>,
}

fn active_row(
    account: &AccountInfo,
    server: &ServerInfo,
    config: &Config,
) -> OverviewRow {
    let (status_label, status_kind, status_detail, next_free_fight) =
        match &account.status {
            AccountStatus::LoggingIn | AccountStatus::LoggingInAgain => (
                "Logging in".to_string(),
                RowStatusKind::LoggingIn,
                None,
                None,
            ),
            AccountStatus::Idle => (
                "Idle".to_string(),
                RowStatusKind::Idle,
                None,
                account.next_free_fight,
            ),
            AccountStatus::Busy(reason) => (
                if reason.is_empty() {
                    "Busy".to_string()
                } else {
                    reason.clone()
                },
                RowStatusKind::Busy,
                None,
                account.next_free_fight,
            ),
            AccountStatus::FatalError(error) => (
                "Error".to_string(),
                RowStatusKind::Error,
                (!error.trim().is_empty()).then(|| error.clone()),
                None,
            ),
        };

    let ident = account.ident;
    OverviewRow {
        key: RowKey::Active(ident),
        kind: RowKind::Active(ident),
        name: account.name.clone(),
        server_url: server.ident.url.clone(),
        status_label,
        status_detail,
        status_kind,
        online: true,
        next_free_fight,
        auto_battle: account.scrapbook_info.as_ref().map(|i| i.auto_battle),
        auto_lure: account.underworld_info.as_ref().map(|i| i.auto_lure),
        scrapbook_count: account.scrapbook_info.as_ref().map(|i| i.items_count),
        crawling: Some(crawling_display(server, config)),
    }
}

fn saved_row(
    server_id: ServerID,
    server_url: String,
    name: String,
    config: &CharacterConfig,
) -> OverviewRow {
    let key = RowKey::Saved {
        server_id,
        server_url: server_url.clone(),
        name: name.clone(),
    };
    OverviewRow {
        key: key.clone(),
        kind: RowKind::Saved(SavedAccount {
            server_id,
            server_url: server_url.clone(),
            name: name.clone(),
            config: config.clone(),
        }),
        name,
        server_url,
        status_label: "Logged out".to_string(),
        status_detail: None,
        status_kind: RowStatusKind::LoggedOut,
        online: false,
        next_free_fight: None,
        auto_battle: Some(config.auto_battle),
        auto_lure: Some(config.auto_lure),
        scrapbook_count: None,
        crawling: None,
    }
}

fn pending_row(entry: &ImportEntry) -> OverviewRow {
    OverviewRow {
        key: RowKey::Pending(entry.id),
        kind: RowKind::Pending(entry.clone()),
        name: entry.ident.name.clone(),
        server_url: entry.ident.server.clone(),
        status_label: "SSO pending".to_string(),
        status_detail: None,
        status_kind: RowStatusKind::SsoPending,
        online: false,
        next_free_fight: None,
        auto_battle: None,
        auto_lure: None,
        scrapbook_count: None,
        crawling: None,
    }
}

/// Merges active sessions, saved configs, and pending SSO imports into one
/// deduplicated overview table. Active wins over saved, which wins over
/// pending.
pub fn build_rows(
    servers: &Servers,
    config: &Config,
    login_state: &LoginState,
) -> Vec<OverviewRow> {
    let mut rows = Vec::new();
    let mut active_keys: HashSet<(ServerID, String)> = HashSet::new();
    for server in servers.0.values() {
        for account in server.accounts.values() {
            active_keys
                .insert((server.ident.id, account.name.trim().to_lowercase()));
            rows.push(active_row(account, server, config));
        }
    }

    let mut saved_keys: HashSet<(ServerID, String)> = HashSet::new();
    for account in &config.accounts {
        match account {
            AccountConfig::Regular {
                name,
                server,
                config,
                ..
            } => {
                let server_id = ServerIdent::new(server).id;
                let key = (server_id, name.trim().to_lowercase());
                if !active_keys.contains(&key) && saved_keys.insert(key) {
                    rows.push(saved_row(
                        server_id,
                        server.clone(),
                        name.clone(),
                        config,
                    ));
                }
            }
            AccountConfig::SF { characters, .. } => {
                for character in characters {
                    let server_id =
                        ServerIdent::new(&character.ident.server).id;
                    let key =
                        (server_id, character.ident.name.trim().to_lowercase());
                    if !active_keys.contains(&key) && saved_keys.insert(key) {
                        rows.push(saved_row(
                            server_id,
                            character.ident.server.clone(),
                            character.ident.name.clone(),
                            &character.config,
                        ));
                    }
                }
            }
        }
    }

    let mut pending_keys: HashSet<(ServerID, String)> = HashSet::new();
    for entry in &login_state.import_que {
        let server_id = ServerIdent::new(&entry.ident.server).id;
        let key = (server_id, entry.ident.name.trim().to_lowercase());
        if !active_keys.contains(&key)
            && !saved_keys.contains(&key)
            && pending_keys.insert(key)
        {
            rows.push(pending_row(entry));
        }
    }

    rows.sort_by_key(|row| {
        (
            ServerIdent::new(&row.server_url).ident,
            row.name.to_lowercase(),
        )
    });
    rows
}

pub fn visible_rows(
    mut rows: Vec<OverviewRow>,
    search: &str,
    sort: Option<SortSpec>,
) -> Vec<OverviewRow> {
    let query = search.trim().to_lowercase();
    if !query.is_empty() {
        rows.retain(|row| {
            row.name.to_lowercase().contains(&query)
                || row.server_url.to_lowercase().contains(&query)
        });
    }
    if let Some(sort) = sort {
        rows.sort_by(|a, b| {
            let ordering = match sort.column {
                SortColumn::Status => a
                    .status_label
                    .to_lowercase()
                    .cmp(&b.status_label.to_lowercase()),
                SortColumn::Character => {
                    a.name.to_lowercase().cmp(&b.name.to_lowercase())
                }
                SortColumn::Server => a
                    .server_url
                    .to_lowercase()
                    .cmp(&b.server_url.to_lowercase()),
                SortColumn::Arena => a.next_free_fight.cmp(&b.next_free_fight),
                SortColumn::AutoBattle => a.auto_battle.cmp(&b.auto_battle),
                SortColumn::AutoLure => a.auto_lure.cmp(&b.auto_lure),
            };
            match sort.order {
                SortOrder::Ascending => ordering,
                SortOrder::Descending => ordering.reverse(),
            }
        });
    }
    rows
}

pub fn row_config<'a>(
    row: &OverviewRow,
    config: &'a Config,
) -> Option<&'a CharacterConfig> {
    let server_id = ServerIdent::new(&row.server_url).id;
    config.get_char_conf(&row.name, server_id)
}

fn crawling_display(server: &ServerInfo, config: &Config) -> CrawlingDisplay {
    match &server.crawling {
        CrawlingStatus::Waiting => CrawlingDisplay {
            kind: CrawlKind::Waiting,
            label: "Waiting".into(),
            tooltip: "Crawler waiting".into(),
        },
        CrawlingStatus::Restoring => CrawlingDisplay {
            kind: CrawlKind::Restoring,
            label: "Restoring".into(),
            tooltip: "Restoring crawler state".into(),
        },
        CrawlingStatus::CrawlingFailed(_) => CrawlingDisplay {
            kind: CrawlKind::Error,
            label: "Error".into(),
            tooltip: "Crawl failed".into(),
        },
        CrawlingStatus::Crawling { view, .. } => {
            let remaining = view.remaining;
            if remaining == 0 {
                CrawlingDisplay {
                    kind: CrawlKind::Finished,
                    label: "Finished".into(),
                    tooltip: "Crawl finished".into(),
                }
            } else {
                CrawlingDisplay {
                    kind: CrawlKind::Crawling,
                    label: compact_count(remaining),
                    tooltip: format!(
                        "Crawler: {} remaining",
                        remaining.to_formatted_string(&config.num_format)
                    ),
                }
            }
        }
    }
}

fn compact_count(count: usize) -> String {
    if count < 1_000 {
        count.to_string()
    } else if count < 10_000 {
        format!("{:.1}k", count as f64 / 1_000.0)
    } else if count < 1_000_000 {
        format!("{}k", count / 1_000)
    } else if count < 10_000_000 {
        format!("{:.1}M", count as f64 / 1_000_000.0)
    } else {
        format!("{}M", count / 1_000_000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_api::session::{PWHash, ServerConnection};

    use crate::{
        backend::{ImportEntry, ImportID},
        config::{AccountConfig, CharacterConfig, SFAccCharacter, SFCharIdent},
        domain::ids::AccountID,
        login::{LoginState, LoginType, SSOStatus},
        player::AccountInfo,
        server::ServerIdent,
    };

    fn login_state() -> LoginState {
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

    fn char_ident(name: &str) -> SFCharIdent {
        SFCharIdent {
            name: name.to_string(),
            server: "https://f1.sfgame.net".to_string(),
        }
    }

    #[test]
    fn merges_and_deduplicates_active_saved_and_pending_accounts() {
        let mut config = Config::default();
        config.accounts.push(AccountConfig::Regular {
            name: "alice".to_string(),
            pw_hash: PWHash::from_hash("hash".to_string()),
            server: "f1.sfgame.net".to_string(),
            config: CharacterConfig::default(),
        });
        config.accounts.push(AccountConfig::SF {
            name: "master".to_string(),
            pw_hash: PWHash::from_hash("hash2".to_string()),
            characters: vec![SFAccCharacter {
                ident: char_ident("bob"),
                config: CharacterConfig::default(),
            }],
        });

        let server_ident = ServerIdent::new("https://f1.sfgame.net");
        let mut servers = Servers::default();
        let server = servers.get_or_insert_default(
            server_ident.clone(),
            ServerConnection::new("f1.sfgame.net").unwrap(),
        );
        let ident = AccountIdent {
            server_id: server_ident.id,
            account: AccountID::new(),
        };
        server
            .accounts
            .insert(ident.account, AccountInfo::new("Alice", ident));

        let mut state = login_state();
        // Duplicate of saved "bob" must not create a pending row.
        state.import_que.push(ImportEntry {
            id: ImportID(1),
            ident: char_ident("bob"),
        });
        state.import_que.push(ImportEntry {
            id: ImportID(2),
            ident: char_ident("carol"),
        });
        state.import_que.push(ImportEntry {
            id: ImportID(3),
            ident: char_ident("carol"),
        });

        let rows = build_rows(&servers, &config, &state);
        assert_eq!(rows.len(), 3);

        assert!(matches!(
            &rows[0].kind,
            RowKind::Active(found) if *found == ident
        ));
        assert_eq!(rows[0].status_kind, RowStatusKind::LoggingIn);

        match &rows[1].kind {
            RowKind::Saved(saved) => {
                assert_eq!(saved.name, "bob");
                assert_eq!(saved.server_id, server_ident.id);
            }
            other => panic!("expected saved bob, got {other:?}"),
        }
        assert_eq!(rows[1].status_kind, RowStatusKind::LoggedOut);

        match &rows[2].kind {
            RowKind::Pending(pending) => {
                assert_eq!(pending.name(), "carol");
            }
            other => panic!("expected pending carol, got {other:?}"),
        }
        assert_eq!(rows[2].status_kind, RowStatusKind::SsoPending);
    }
    #[test]
    fn filters_and_sorts_rows() {
        let mut config = Config::default();
        config.accounts.push(AccountConfig::Regular {
            name: "zeta".to_string(),
            pw_hash: PWHash::from_hash("hash".to_string()),
            server: "f1.sfgame.net".to_string(),
            config: CharacterConfig::default(),
        });
        config.accounts.push(AccountConfig::Regular {
            name: "alpha".to_string(),
            pw_hash: PWHash::from_hash("hash2".to_string()),
            server: "s16.sfgame.eu".to_string(),
            config: CharacterConfig::default(),
        });
        let state = login_state();
        let rows = build_rows(&Servers::default(), &config, &state);

        let filtered = visible_rows(rows.clone(), "zeta", None);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "zeta");

        let by_server = visible_rows(
            rows.clone(),
            "",
            Some(SortSpec {
                column: SortColumn::Server,
                order: SortOrder::Ascending,
            }),
        );
        assert_eq!(by_server[0].name, "zeta");

        let descending = visible_rows(
            rows,
            "",
            Some(SortSpec {
                column: SortColumn::Character,
                order: SortOrder::Descending,
            }),
        );
        assert_eq!(descending[0].name, "zeta");
        assert_eq!(descending[1].name, "alpha");
    }

    #[test]
    fn summarizes_bulk_settings_and_tracks_dirty_draft() {
        let configs = [
            CharacterConfig {
                login: true,
                auto_battle: true,
                auto_lure: false,
            },
            CharacterConfig {
                login: true,
                auto_battle: false,
                auto_lure: false,
            },
            CharacterConfig {
                login: false,
                auto_battle: false,
                auto_lure: false,
            },
        ];
        let refs: Vec<_> = configs.iter().collect();

        assert_eq!(
            setting_summary(refs.iter().copied(), BulkSetting::AutoLogin),
            Some(SettingSummary::Mixed {
                enabled: 2,
                disabled: 1,
            })
        );
        assert_eq!(
            setting_summary(refs.iter().copied(), BulkSetting::AutoBattle),
            Some(SettingSummary::Mixed {
                enabled: 1,
                disabled: 2,
            })
        );
        assert_eq!(
            setting_summary(refs.iter().copied(), BulkSetting::AutoLure),
            Some(SettingSummary::AllDisabled(3))
        );

        let mut draft = BulkSettingsDraft::default();
        assert!(!draft.is_dirty());
        draft.set(BulkSetting::AutoBattle, TriChange::Enable);
        assert!(draft.is_dirty());
        assert_eq!(draft.get(BulkSetting::AutoBattle), TriChange::Enable);
        draft.choose(BulkSetting::AutoBattle, TriChange::Enable);
        assert_eq!(draft.get(BulkSetting::AutoBattle), TriChange::Unchanged);
        assert!(!draft.is_dirty());
        draft.choose(BulkSetting::AutoBattle, TriChange::Enable);
        draft.choose(BulkSetting::AutoBattle, TriChange::Disable);
        assert_eq!(draft.get(BulkSetting::AutoBattle), TriChange::Disable);
        assert_eq!(TriChange::Disable.desired(), Some(false));
        assert_eq!(TriChange::Unchanged.desired(), None);
    }

    #[test]
    fn compacts_large_crawl_counts() {
        assert_eq!(compact_count(999), "999");
        assert_eq!(compact_count(1_260), "1.3k");
        assert_eq!(compact_count(12_400), "12k");
        assert_eq!(compact_count(1_260_000), "1.3M");
    }
}

// --- Message handling -------------------------------------------------------

use iced::Task;

use crate::{
    App, View,
    backend::{Command, crawler::CrawlCommand},
    message::{
        LoginMessage, Message as AppMessage, OverviewMessage as Message,
    },
};

impl App {
    pub(crate) fn handle_overview(
        &mut self,
        message: Message,
    ) -> Task<AppMessage> {
        if !self.overview.selected.is_empty() || self.overview.hovered.is_some()
        {
            let existing: Vec<RowKey> =
                self.rows().into_iter().map(|row| row.key).collect();
            let selected_before = self.overview.selected.len();
            self.overview.selected.retain(|key| existing.contains(key));
            if self.overview.selected.len() != selected_before {
                self.overview.settings_draft = None;
            }
            if self
                .overview
                .hovered
                .as_ref()
                .is_some_and(|key| !existing.contains(key))
            {
                self.overview.hovered = None;
            }
        }
        match message {
            Message::ViewOverview => {
                self.overview = OverviewState::default();
                self.current_view = View::Overview;
                self.runtime.send(Command::SetFocusedAccount(None));
            }
            Message::SetOverviewSelected { keys, val } => {
                if !matches!(self.current_view, View::Overview) {
                    return Task::none();
                }
                self.overview.confirm_batch_forget = false;
                self.overview.settings_draft = None;
                if val {
                    self.overview.selected.extend(keys);
                } else {
                    for key in keys {
                        self.overview.selected.remove(&key);
                    }
                }
            }
            Message::ClearSelection => {
                self.overview.selected.clear();
                self.overview.confirm_batch_forget = false;
                self.overview.settings_draft = None;
            }
            Message::SearchChanged(query) => {
                self.overview.search = query;
                self.overview.confirm_batch_forget = false;
            }
            Message::SortBy(column) => {
                self.overview.sort = match self.overview.sort {
                    Some(current) if current.column == column => {
                        match current.order {
                            SortOrder::Ascending => Some(SortSpec {
                                column,
                                order: SortOrder::Descending,
                            }),
                            SortOrder::Descending => None,
                        }
                    }
                    _ => Some(SortSpec {
                        column,
                        order: SortOrder::Ascending,
                    }),
                };
                self.overview.confirm_batch_forget = false;
            }
            Message::SetHovered { key, hovered } => {
                if hovered {
                    self.overview.confirm_batch_forget = false;
                    self.overview.hovered = Some(key);
                } else if self.overview.hovered.as_ref() == Some(&key) {
                    self.overview.hovered = None;
                }
            }
            Message::BatchLogin => {
                if !matches!(self.current_view, View::Overview) {
                    return Task::none();
                }
                self.overview.confirm_batch_forget = false;
                self.overview.settings_draft = None;

                let all_rows = self.rows();
                let targets: Vec<_> = all_rows
                    .into_iter()
                    .filter(|row| {
                        self.overview.selected.contains(&row.key) && !row.online
                    })
                    .collect();
                if targets.is_empty() {
                    return Task::none();
                }
                self.overview.selected.clear();
                let mut tasks = vec![];
                for target in targets {
                    match target.kind {
                        RowKind::Saved(saved) => {
                            tasks.push(self.handle_login(
                                LoginMessage::LoginSaved {
                                    server_id: saved.server_id,
                                    name: saved.name,
                                },
                            ));
                        }
                        RowKind::Pending(pending) => {
                            tasks.push(self.handle_login(
                                LoginMessage::SSOImport { id: pending.id },
                            ));
                        }
                        RowKind::Active(_) => {}
                    }
                }
                return Task::batch(tasks);
            }
            Message::BatchLogout => {
                if !matches!(self.current_view, View::Overview) {
                    return Task::none();
                }
                self.overview.confirm_batch_forget = false;
                self.overview.settings_draft = None;

                let all_rows = self.rows();
                let targets: Vec<AccountIdent> = all_rows
                    .iter()
                    .filter(|row| {
                        self.overview.selected.contains(&row.key) && row.online
                    })
                    .filter_map(|row| match row.kind {
                        RowKind::Active(ident) => Some(ident),
                        _ => None,
                    })
                    .collect();
                if targets.is_empty() {
                    return Task::none();
                }
                self.overview.selected.clear();
                let mut tasks: Vec<Task<AppMessage>> = vec![];
                for ident in targets {
                    tasks.push(
                        self.handle_overview(Message::RemoveAccount { ident }),
                    );
                }
                return Task::batch(tasks);
            }
            Message::BatchForget => {
                if !matches!(self.current_view, View::Overview) {
                    return Task::none();
                }
                self.overview.settings_draft = None;
                let all_rows = self.rows();
                let selected_rows: Vec<RowKey> = all_rows
                    .into_iter()
                    .filter(|row| self.overview.selected.contains(&row.key))
                    .map(|row| row.key)
                    .collect();
                if selected_rows.is_empty() {
                    self.overview.confirm_batch_forget = false;
                    return Task::none();
                }
                if !self.overview.confirm_batch_forget {
                    self.overview.confirm_batch_forget = true;
                    return Task::none();
                }
                self.overview.confirm_batch_forget = false;
                self.overview.selected.clear();
                let mut tasks = vec![];
                for key in selected_rows {
                    match key {
                        RowKey::Active(ident) => {
                            tasks.push(self.handle_overview(
                                Message::ForgetAccount { ident },
                            ))
                        }
                        RowKey::Saved {
                            server_id, name, ..
                        } => tasks.push(self.handle_overview(
                            Message::ForgetSaved { server_id, name },
                        )),
                        RowKey::Pending(id) => {
                            tasks.push(self.handle_login(
                                LoginMessage::DiscardImport { id },
                            ))
                        }
                    }
                }
                return Task::batch(tasks);
            }
            Message::OpenAccountSettings => {
                if !matches!(self.current_view, View::Overview) {
                    return Task::none();
                }
                self.overview.confirm_batch_forget = false;
                let rows = self.rows();
                let has_eligible = rows.iter().any(|row| {
                    self.overview.selected.contains(&row.key)
                        && row_config(row, &self.config).is_some()
                });
                if has_eligible {
                    self.overview.settings_draft =
                        Some(BulkSettingsDraft::default());
                }
            }
            Message::CloseAccountSettings => {
                self.overview.settings_draft = None;
            }
            Message::SetBulkSetting { setting, change } => {
                if let Some(draft) = &mut self.overview.settings_draft {
                    draft.choose(setting, change);
                }
            }
            Message::ApplyAccountSettings => {
                if !matches!(self.current_view, View::Overview) {
                    return Task::none();
                }
                let Some(draft) = self.overview.settings_draft.take() else {
                    return Task::none();
                };
                if !draft.is_dirty() {
                    self.overview.settings_draft = Some(draft);
                    return Task::none();
                }
                let rows = self.rows();
                let targets: Vec<(String, ServerID)> = rows
                    .iter()
                    .filter(|row| {
                        self.overview.selected.contains(&row.key)
                            && row_config(row, &self.config).is_some()
                    })
                    .map(|row| {
                        (row.name.clone(), ServerIdent::new(&row.server_url).id)
                    })
                    .collect();
                if targets.is_empty() {
                    return Task::none();
                }
                let battle = draft.auto_battle.desired();
                let lure = draft.auto_lure.desired();
                let login = draft.login.desired();
                for (name, server_id) in targets {
                    let Some(char_config) =
                        self.config.get_char_conf_mut(&name, server_id)
                    else {
                        continue;
                    };
                    if let Some(value) = login {
                        char_config.login = value;
                    }
                    if let Some(value) = battle {
                        char_config.auto_battle = value;
                    }
                    if let Some(value) = lure {
                        char_config.auto_lure = value;
                    }
                    if battle.is_some() || lure.is_some() {
                        self.runtime.send(Command::SetPreferenceByName {
                            server: server_id,
                            name,
                            auto_battle: battle,
                            auto_lure: lure,
                        });
                    }
                }
                self.config.save();
                self.overview.selected.clear();
                self.overview.confirm_batch_forget = false;
                self.overview.settings_draft = None;
            }
            Message::ForgetSaved { server_id, name } => {
                self.forget_saved(server_id, &name);
                self.overview.confirm_batch_forget = false;
            }
            Message::RemoveAccount { ident } => {
                self.remove_active_account(ident);
            }
            Message::ForgetAccount { ident } => {
                self.forget_active(ident);
            }
        }
        Task::none()
    }

    fn rows(&self) -> Vec<OverviewRow> {
        build_rows(&self.servers, &self.config, &self.login_state)
    }

    fn forget_saved(&mut self, server_id: ServerID, name: &str) {
        if self.config.forget_account(name, server_id) {
            self.config.save();
        }
    }

    fn forget_active(&mut self, ident: AccountIdent) {
        if let Some((server, player)) = self.servers.get_ident(&ident) {
            let name = player.name.clone();
            let server_id = server.ident.id;
            self.forget_saved(server_id, &name);
        }
        self.remove_active_account(ident);
    }

    fn remove_active_account(&mut self, ident: AccountIdent) {
        let Some(server) = self.servers.get_mut(&ident.server_id) else {
            return;
        };
        let removed = server.accounts.remove(&ident.account).is_some();
        if removed {
            self.runtime.send(Command::RemoveAccount(ident));
        }
        if server.accounts.is_empty() {
            match &mut server.crawling {
                CrawlingStatus::Crawling { .. } => {
                    self.runtime
                        .crawl(ident.server_id, CrawlCommand::SetActive(false));
                }
                CrawlingStatus::CrawlingFailed(_) => {
                    server.crawling = CrawlingStatus::Waiting;
                }
                _ => {}
            }
        }

        self.overview.selected.remove(&RowKey::Active(ident));
        self.overview.hovered = None;
        self.overview.confirm_batch_forget = false;
        if let View::Account { ident: current, .. } = self.current_view
            && current == ident
        {
            self.current_view = View::Overview;
        }
    }
}
