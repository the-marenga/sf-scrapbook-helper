use std::collections::HashSet;

use chrono::{DateTime, Local};
use num_format::ToFormattedString;

use crate::features::login::LoginState;
use crate::model::player::{AccountInfo, AccountStatus};
use crate::model::server::{CrawlingStatus, ServerIdent, ServerInfo, Servers};
use crate::persist::config::{AccountConfig, CharacterConfig, Config};
use crate::runtime::{ImportEntry, ImportID};
use crate::{AccountIdent, ServerID};

#[derive(Debug, Clone)]
pub enum OverviewMessage {
    ViewOverview,
    SetOverviewSelected {
        keys: Vec<RowKey>,
        val: bool,
    },
    ClearSelection,
    SearchChanged(String),
    SortBy(SortColumn),
    SetHovered {
        key: RowKey,
        hovered: bool,
    },
    BatchLogin,
    BatchLogout,
    BatchForget,
    OpenAccountSettings,
    CloseAccountSettings,
    SetBulkSetting {
        setting: BulkSetting,
        change: TriChange,
    },
    ApplyAccountSettings,
    ForgetSaved {
        server_id: ServerID,
        name: String,
    },
    RemoveAccount {
        ident: AccountIdent,
    },
    ForgetAccount {
        ident: AccountIdent,
    },
}

use OverviewMessage as OverviewMsg;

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
                crate::t!("overview-status-logging-in"),
                RowStatusKind::LoggingIn,
                None,
                None,
            ),
            AccountStatus::Idle => (
                crate::t!("overview-status-idle"),
                RowStatusKind::Idle,
                None,
                account.next_free_fight,
            ),
            AccountStatus::Busy(reason) => (
                if reason.is_empty() {
                    crate::t!("overview-status-busy")
                } else {
                    reason.clone()
                },
                RowStatusKind::Busy,
                None,
                account.next_free_fight,
            ),
            AccountStatus::FatalError(error) => (
                crate::t!("overview-status-error"),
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
        status_label: crate::t!("overview-status-logged-out"),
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
        status_label: crate::t!("overview-status-sso-pending"),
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
            label: crate::t!("overview-crawl-waiting"),
            tooltip: crate::t!("overview-crawl-tooltip-waiting"),
        },
        CrawlingStatus::Restoring => CrawlingDisplay {
            kind: CrawlKind::Restoring,
            label: crate::t!("overview-crawl-restoring"),
            tooltip: crate::t!("overview-crawl-tooltip-restoring"),
        },
        CrawlingStatus::CrawlingFailed(_) => CrawlingDisplay {
            kind: CrawlKind::Error,
            label: crate::t!("overview-crawl-error"),
            tooltip: crate::t!("overview-crawl-tooltip-error"),
        },
        CrawlingStatus::Crawling { view, .. } => {
            let remaining = view.remaining;
            if remaining == 0 {
                CrawlingDisplay {
                    kind: CrawlKind::Finished,
                    label: crate::t!("overview-crawl-finished"),
                    tooltip: crate::t!("overview-crawl-tooltip-finished"),
                }
            } else {
                CrawlingDisplay {
                    kind: CrawlKind::Crawling,
                    label: compact_count(remaining),
                    tooltip: crate::t!(
                        "overview-crawl-tooltip-remaining",
                        remaining =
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

// --- Message handling -------------------------------------------------------

use iced::Task;

use crate::app::Message as AppMessage;
use crate::features::login::LoginMessage;
use crate::runtime::Command;
use crate::runtime::crawler::CrawlCommand;
use crate::{App, View};

impl App {
    pub(crate) fn handle_overview(
        &mut self,
        message: OverviewMsg,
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
            OverviewMsg::ViewOverview => {
                self.overview = OverviewState::default();
                self.current_view = View::Overview;
                self.runtime.send(Command::SetFocusedAccount(None));
            }
            OverviewMsg::SetOverviewSelected { keys, val } => {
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
            OverviewMsg::ClearSelection => {
                self.overview.selected.clear();
                self.overview.confirm_batch_forget = false;
                self.overview.settings_draft = None;
            }
            OverviewMsg::SearchChanged(query) => {
                self.overview.search = query;
                self.overview.confirm_batch_forget = false;
            }
            OverviewMsg::SortBy(column) => {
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
            OverviewMsg::SetHovered { key, hovered } => {
                if hovered {
                    self.overview.confirm_batch_forget = false;
                    self.overview.hovered = Some(key);
                } else if self.overview.hovered.as_ref() == Some(&key) {
                    self.overview.hovered = None;
                }
            }
            OverviewMsg::BatchLogin => {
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
            OverviewMsg::BatchLogout => {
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
                        self.handle_overview(OverviewMsg::RemoveAccount {
                            ident,
                        }),
                    );
                }
                return Task::batch(tasks);
            }
            OverviewMsg::BatchForget => {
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
                                OverviewMsg::ForgetAccount { ident },
                            ))
                        }
                        RowKey::Saved {
                            server_id, name, ..
                        } => tasks.push(self.handle_overview(
                            OverviewMsg::ForgetSaved { server_id, name },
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
            OverviewMsg::OpenAccountSettings => {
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
            OverviewMsg::CloseAccountSettings => {
                self.overview.settings_draft = None;
            }
            OverviewMsg::SetBulkSetting { setting, change } => {
                if let Some(draft) = &mut self.overview.settings_draft {
                    draft.choose(setting, change);
                }
            }
            OverviewMsg::ApplyAccountSettings => {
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
            OverviewMsg::ForgetSaved { server_id, name } => {
                self.forget_saved(server_id, &name);
                self.overview.confirm_batch_forget = false;
            }
            OverviewMsg::RemoveAccount { ident } => {
                self.remove_active_account(ident);
            }
            OverviewMsg::ForgetAccount { ident } => {
                if let Some((server, player)) = self.servers.get_ident(&ident) {
                    let name = player.name.clone();
                    let server_id = server.ident.id;
                    self.forget_saved(server_id, &name);
                }
                self.remove_active_account(ident);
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

// --- View ---------------------------------------------------------------

use iced::alignment::Horizontal;
use iced::widget::{
    button, checkbox, column, container, mouse_area, row, rule, space, text,
    text_input,
};
use iced::{Alignment, Element, Font, Length, Theme};
use iced_fonts::lucide;

use crate::app::Message;
use crate::features::account::AccountMessage;
use crate::features::settings::SettingsMessage;
use crate::get_server_code;
use crate::ui::widgets::*;
use crate::ui::{style, subview_header};
struct OverviewBarState {
    login_enabled: bool,
    logout_enabled: bool,
    settings_enabled: bool,
    forget_enabled: bool,
    selected_count: usize,
}

fn overview_bar_state(
    servers: &Servers,
    config: &Config,
    login_state: &LoginState,
    overview: &OverviewState,
) -> OverviewBarState {
    let rows = build_rows(servers, config, login_state);
    let selected_count = rows
        .iter()
        .filter(|row| overview.selected.contains(&row.key))
        .count();
    let login_enabled = rows
        .iter()
        .any(|row| overview.selected.contains(&row.key) && !row.online);
    let logout_enabled = rows
        .iter()
        .any(|row| overview.selected.contains(&row.key) && row.online);
    let settings_enabled = rows.iter().any(|row| {
        overview.selected.contains(&row.key)
            && row_config(row, config).is_some()
    });
    OverviewBarState {
        login_enabled,
        logout_enabled,
        settings_enabled,
        forget_enabled: selected_count > 0,
        selected_count,
    }
}

fn batch_actions<'a>(
    overview: &'a OverviewState,
    login_enabled: bool,
    logout_enabled: bool,
    settings_enabled: bool,
    forget_enabled: bool,
) -> Element<'a, Message> {
    let login = toolbar_action(
        lucide::log_in().size(13.0),
        text(crate::t!("overview-log-in")).size(12),
        style::toolbar_success_button_style,
        login_enabled.then_some(Message::Overview(OverviewMessage::BatchLogin)),
    );

    let logout = toolbar_action(
        lucide::log_out().size(13.0),
        text(crate::t!("overview-log-out")).size(12),
        style::toolbar_danger_button_style,
        logout_enabled
            .then_some(Message::Overview(OverviewMessage::BatchLogout)),
    );

    let mut actions = row!(login, logout).spacing(4).align_y(Alignment::Center);
    actions = actions.push(toolbar_action(
        lucide::settings().size(13.0),
        text(crate::t!("overview-settings")).size(12),
        style::toolbar_button_style,
        settings_enabled
            .then_some(Message::Overview(OverviewMessage::OpenAccountSettings)),
    ));

    let forget_label = if overview.confirm_batch_forget {
        crate::t!("overview-remove-confirm")
    } else {
        crate::t!("overview-remove")
    };
    actions = actions.push(toolbar_action(
        lucide::trash().size(13.0),
        text(forget_label).size(12),
        if overview.confirm_batch_forget {
            button::danger
        } else {
            style::toolbar_button_style
        },
        forget_enabled
            .then_some(Message::Overview(OverviewMessage::BatchForget)),
    ));
    actions.into()
}

fn search_box<'a>(overview: &'a OverviewState) -> Element<'a, Message> {
    let input =
        text_input(&crate::t!("overview-search-placeholder"), &overview.search)
            .on_input(|value| {
                Message::Overview(OverviewMessage::SearchChanged(value))
            })
            .padding([5, 8])
            .size(12)
            .style(style::search_input_style)
            .width(Length::Fill);
    row!(lucide::search().size(14.0), input)
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

pub(crate) fn app_bar<'a>(
    current_view: &View,
    servers: &'a Servers,
    config: &'a Config,
    login_state: &'a LoginState,
    overview: &'a OverviewState,
) -> Element<'a, Message> {
    let overview_active =
        matches!(current_view, View::Overview | View::Account { .. });
    let settings_active = overview.settings_open;
    let tab = |label: String,
               active: bool,
               message: Message|
     -> Element<'static, Message> {
        button(text(label))
            .padding([4, 8])
            .style(active_toolbar_button_style(active))
            .on_press(message)
            .into()
    };
    let mut tabs = row!().spacing(8).align_y(Alignment::Center);
    if !matches!(current_view, View::Overview) {
        tabs = tabs.push(tab(
            crate::t!("overview-tab"),
            overview_active,
            Message::Overview(OverviewMessage::ViewOverview),
        ));
    }
    let left = tabs;

    let global_settings = toolbar_action(
        lucide::settings().size(16.0),
        text(crate::t!("settings-title")),
        active_toolbar_button_style(settings_active),
        Some(Message::Settings(SettingsMessage::OpenSettings)),
    );

    let mut bar = row!(left)
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    if matches!(current_view, View::Overview) {
        let state = overview_bar_state(servers, config, login_state, overview);
        bar = bar.push(batch_actions(
            overview, state.login_enabled, state.logout_enabled,
            state.settings_enabled, state.forget_enabled,
        ));
        if state.selected_count > 0 {
            bar = bar.push(tip(
                icon_button(
                    lucide::x().size(13.0),
                    Message::Overview(OverviewMessage::ClearSelection),
                ),
                crate::t!("overview-clear-selection"),
            ));
        }
        bar = bar.push(search_box(overview));
        bar = bar.push(toolbar_action(
            lucide::user_plus().size(16.0),
            text(crate::t!("overview-add-account")),
            style::toolbar_accent_button_style,
            Some(Message::Login(LoginMessage::ViewAddAccount)),
        ));
        bar = bar.push(global_settings);
    } else {
        bar = bar.push(space::horizontal());
        bar = bar.push(global_settings);
    }

    column![
        container(bar).padding([9, 16]).width(Length::Fill),
        rule::horizontal(1).style(style::separator_style),
    ]
    .into()
}

pub(crate) fn view_overview<'a>(
    servers: &'a Servers,
    overview: &'a OverviewState,
    config: &'a Config,
    login_state: &'a LoginState,
) -> Element<'a, Message> {
    let rows = build_rows(servers, config, login_state);

    if rows.is_empty() {
        let empty = column![
            lucide::users().size(34.0),
            text(crate::t!("overview-no-accounts")).size(20),
            muted_text(crate::t!("overview-no-accounts-hint")).size(13),
            button(
                row!(
                    lucide::user_plus().size(16.0),
                    text(crate::t!("overview-add-account"))
                )
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .padding([6, 10])
            .style(button::primary)
            .on_press(Message::Login(LoginMessage::ViewAddAccount)),
        ]
        .spacing(10)
        .align_x(Alignment::Center)
        .padding(40);
        return container(empty_card(empty))
            .padding([8, 16])
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
    }

    let visible = visible_rows(rows.clone(), &overview.search, overview.sort);

    let table_card: Element<'a, Message> = if visible.is_empty() {
        let empty = column![
            lucide::search().size(30.0),
            text(crate::t!("overview-no-matches")).size(18),
            muted_text(crate::t!("overview-no-matches-hint")).size(13),
            button(text(crate::t!("overview-clear-search")))
                .padding([5, 10])
                .style(button::secondary)
                .on_press(Message::Overview(OverviewMessage::SearchChanged(
                    String::new(),
                ))),
        ]
        .spacing(8)
        .align_x(Alignment::Center)
        .padding(40);
        empty_card(empty)
    } else {
        let all_keys: Vec<RowKey> =
            visible.iter().map(|row| row.key.clone()).collect();
        let all_selected = !all_keys.is_empty()
            && all_keys.iter().all(|key| overview.selected.contains(key));
        let header = overview_header(all_keys, all_selected, overview.sort);

        let mut body = column!().width(Length::Fill);
        for (index, entry) in visible.iter().enumerate() {
            if index > 0 {
                body = body
                    .push(rule::horizontal(1).style(style::separator_style));
            }
            let hovered = overview.hovered.as_ref() == Some(&entry.key);
            let selected = overview.selected.contains(&entry.key);
            body =
                body.push(table_row(entry, index, hovered, selected, config));
        }
        scrollable_card(header, body)
    };

    container(table_card)
        .padding([8, 16])
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

pub(crate) fn account_settings_modal_content<'a>(
    servers: &'a Servers,
    config: &'a Config,
    login_state: &'a LoginState,
    overview: &'a OverviewState,
) -> Element<'a, Message> {
    let Some(draft) = overview.settings_draft else {
        return space::horizontal().into();
    };

    let rows = build_rows(servers, config, login_state);
    let selected_rows: Vec<&OverviewRow> = rows
        .iter()
        .filter(|row| overview.selected.contains(&row.key))
        .collect();
    let configs: Vec<&CharacterConfig> = selected_rows
        .iter()
        .filter_map(|row| row_config(row, config))
        .collect();
    let skipped = selected_rows.len().saturating_sub(configs.len());
    let selected_names = selected_rows
        .iter()
        .map(|row| titlecase::titlecase(&row.name).to_string())
        .collect::<Vec<_>>()
        .join(", ");

    let mut summary_row = row!(
        text(crate::t!("overview-account-settings")).size(14),
        space::horizontal()
    )
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    let summary =
        crate::t!("overview-selected-accounts", count = selected_rows.len());
    summary_row =
        summary_row.push(tip(muted_text(summary).size(12), selected_names));
    if skipped > 0 {
        let skipped_hint = crate::t!("overview-skipped-hint", count = skipped);
        summary_row = summary_row.push(tip(
            row!(
                lucide::triangle_alert()
                    .size(12.0)
                    .style(style::warning_text_style),
                text(crate::t!("overview-skipped", count = skipped)).size(11),
            )
            .spacing(4)
            .align_y(Alignment::Center),
            skipped_hint,
        ));
    }
    let summary_header = modal_header(summary_row);

    let mut sections: Vec<Element<'a, Message>> = vec![summary_header];
    for setting in [
        BulkSetting::AutoLogin,
        BulkSetting::AutoBattle,
        BulkSetting::AutoLure,
    ] {
        sections.push(
            container(bulk_setting_row(setting, &configs, draft.get(setting)))
                .padding([10, 14])
                .width(Length::Fill)
                .into(),
        );
    }

    let cancel = modal_button(
        crate::t!("common-cancel"),
        style::toolbar_button_style,
        Message::Overview(OverviewMessage::CloseAccountSettings),
    );
    let apply = modal_primary_button(
        crate::t!("common-apply"),
        draft.is_dirty(),
        Message::Overview(OverviewMessage::ApplyAccountSettings),
    );
    sections.push(modal_footer(
        row!(space::horizontal(), cancel, apply)
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    ));
    modal_card(560.0, sections)
}

fn bulk_setting_row<'a>(
    setting: BulkSetting,
    configs: &[&CharacterConfig],
    current: TriChange,
) -> Element<'a, Message> {
    let (label, hint) = match setting {
        BulkSetting::AutoLogin => (
            crate::t!("overview-bulk-auto-login"),
            crate::t!("overview-bulk-auto-login-hint"),
        ),
        BulkSetting::AutoBattle => (
            crate::t!("overview-bulk-auto-battle"),
            crate::t!("overview-bulk-auto-battle-hint"),
        ),
        BulkSetting::AutoLure => (
            crate::t!("overview-bulk-auto-lure"),
            crate::t!("overview-bulk-auto-lure-hint"),
        ),
    };
    let summary = setting_summary(configs.iter().copied(), setting);
    let mixed_counts = match summary {
        Some(SettingSummary::Mixed { enabled, disabled }) => {
            Some((enabled, disabled))
        }
        _ => None,
    };
    let allow_on = !matches!(summary, Some(SettingSummary::AllEnabled(_)))
        || current == TriChange::Disable;
    let allow_off = !matches!(summary, Some(SettingSummary::AllDisabled(_)))
        || current == TriChange::Enable;

    let mut right = row!().spacing(6).align_y(Alignment::Center);
    if let Some((enabled, disabled)) = mixed_counts {
        right = right.push(tip(
            container(
                row!(
                    lucide::triangle_alert()
                        .size(11.0)
                        .style(style::warning_text_style),
                    text(crate::t!("overview-bulk-mixed")).size(10),
                )
                .spacing(3)
                .align_y(Alignment::Center),
            )
            .padding([1, 6])
            .style(style::neutral_badge_style),
            {
                let total: usize = enabled + disabled;
                crate::t!(
                    "overview-bulk-mixed-tooltip",
                    enabled = enabled,
                    disabled = disabled,
                    total = total
                )
            },
        ));
    }
    right = right.push(tri_choice(
        crate::t!("overview-bulk-on"),
        current == TriChange::Enable,
        allow_on,
        Message::Overview(OverviewMessage::SetBulkSetting {
            setting,
            change: TriChange::Enable,
        }),
    ));
    right = right.push(tri_choice(
        crate::t!("overview-bulk-off"),
        current == TriChange::Disable,
        allow_off,
        Message::Overview(OverviewMessage::SetBulkSetting {
            setting,
            change: TriChange::Disable,
        }),
    ));

    row!(tip(text(label).size(13), hint), space::horizontal(), right,)
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

fn tri_choice<'a>(
    label: String,
    selected: bool,
    enabled: bool,
    message: Message,
) -> Element<'a, Message> {
    let style: ButtonStyle = if selected {
        button::primary
    } else if !enabled {
        style::current_choice_style
    } else {
        button::secondary
    };
    let button = button(text(label).size(12)).padding([4, 12]).style(style);
    if selected {
        tip(
            button.on_press(message),
            crate::t!("overview-bulk-click-again"),
        )
    } else if enabled {
        button.on_press(message).into()
    } else {
        tip(button, crate::t!("overview-bulk-current"))
    }
}

fn overview_header<'a>(
    all_keys: Vec<RowKey>,
    all_selected: bool,
    sort: Option<SortSpec>,
) -> Element<'a, Message> {
    let select_all = tip(
        fixed_cell(CHECK_WIDTH, select_checkbox(all_selected, all_keys)),
        if all_selected {
            crate::t!("overview-clear-selection")
        } else {
            crate::t!("overview-select-all")
        },
    );
    let contents = row!(
        select_all,
        fixed_cell(
            STATUS_WIDTH,
            sort_icon_header(
                lucide::activity().size(14.0).into(),
                crate::t!("overview-col-status"),
                SortColumn::Status,
                sort,
            )
        ),
        fixed_cell(
            SERVER_CODE_WIDTH,
            sort_header(
                crate::t!("overview-col-server"),
                SortColumn::Server,
                sort,
            )
        ),
        name_cell(sort_header(
            crate::t!("overview-col-character"),
            SortColumn::Character,
            sort,
        )),
        fixed_cell(
            ARENA_WIDTH,
            sort_header(
                crate::t!("overview-col-arena"),
                SortColumn::Arena,
                sort
            ),
        ),
        fixed_cell(
            AUTO_BATTLE_WIDTH,
            sort_icon_header(
                lucide::sword().size(14.0).into(),
                crate::t!("overview-col-auto-battle"),
                SortColumn::AutoBattle,
                sort,
            )
        ),
        fixed_cell(
            AUTO_LURE_WIDTH,
            sort_icon_header(
                lucide::ghost().size(14.0).into(),
                crate::t!("overview-col-auto-lure"),
                SortColumn::AutoLure,
                sort,
            )
        ),
        fixed_cell(
            SCRAPBOOK_COUNT_WIDTH,
            tip(
                lucide::book_open()
                    .size(14.0)
                    .style(style::muted_text_style),
                crate::t!("overview-col-scrapbook"),
            )
        ),
        fixed_cell(
            CRAWLING_STATUS_WIDTH,
            header_label(crate::t!("overview-col-crawl"))
        ),
    )
    .spacing(ROW_SPACING)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    container(contents)
        .padding([6, ROW_PADDING_X])
        .style(style::table_header_style)
        .width(Length::Fill)
        .into()
}

fn sort_header<'a>(
    label: impl Into<String>,
    column: SortColumn,
    current: Option<SortSpec>,
) -> Element<'a, Message> {
    let label: String = label.into();
    let (active, suffix) = match current {
        Some(spec) if spec.column == column => (
            true,
            match spec.order {
                SortOrder::Ascending => " ↑",
                SortOrder::Descending => " ↓",
            },
        ),
        _ => (false, ""),
    };
    button(text(format!("{label}{suffix}")).size(10))
        .padding(0)
        .style(style::header_sort_style(active))
        .on_press(Message::Overview(OverviewMessage::SortBy(column)))
        .into()
}

fn sort_icon_header<'a>(
    icon: Element<'a, Message>,
    hint: impl Into<String>,
    column: SortColumn,
    current: Option<SortSpec>,
) -> Element<'a, Message> {
    let active_order = match current {
        Some(spec) if spec.column == column => Some(spec.order),
        _ => None,
    };
    let mut content = row!().spacing(2).align_y(Alignment::Center);
    content = content.push(icon);
    if let Some(order) = active_order {
        content = content.push(
            text(match order {
                SortOrder::Ascending => "↑",
                SortOrder::Descending => "↓",
            })
            .size(9),
        );
    }
    let button = button(content)
        .padding(0)
        .style(style::header_sort_style(active_order.is_some()))
        .on_press(Message::Overview(OverviewMessage::SortBy(column)));
    tip(button, hint)
}

fn status_cell(entry: &OverviewRow) -> Element<'static, Message> {
    let kind = entry.status_kind;
    let tone = status_tone(kind);
    let status_hint = match kind {
        RowStatusKind::Idle => crate::t!("overview-status-idle"),
        RowStatusKind::Busy
            if entry.status_label == crate::t!("overview-status-busy") =>
        {
            crate::t!("overview-status-busy")
        }
        RowStatusKind::Busy => {
            crate::t!(
                "overview-status-busy-with",
                reason = entry.status_label.clone()
            )
        }
        RowStatusKind::LoggingIn => crate::t!("overview-status-logging-in"),
        RowStatusKind::Error => match &entry.status_detail {
            Some(detail) => {
                crate::t!("overview-status-error-with", error = detail.clone())
            }
            None => crate::t!("overview-status-error"),
        },
        RowStatusKind::LoggedOut => crate::t!("overview-status-logged-out"),
        RowStatusKind::SsoPending => crate::t!("overview-status-sso-pending"),
    };
    let (action_hint, action) = match &entry.kind {
        RowKind::Active(ident) => (
            crate::t!("overview-action-open"),
            Message::Account(AccountMessage::ShowPlayer { ident: *ident }),
        ),
        RowKind::Saved(saved) => (
            crate::t!("overview-action-log-in"),
            Message::Login(LoginMessage::LoginSaved {
                server_id: saved.server_id,
                name: saved.name.clone(),
            }),
        ),
        RowKind::Pending(pending) => (
            crate::t!("overview-action-continue-login"),
            Message::Login(LoginMessage::SSOImport { id: pending.id }),
        ),
    };
    let tooltip_text = format!("{status_hint} · {action_hint}");
    let glyph = match kind {
        RowStatusKind::Idle => lucide::circle_check(),
        RowStatusKind::Busy => lucide::loader_circle(),
        RowStatusKind::LoggingIn => lucide::loader(),
        RowStatusKind::Error => lucide::triangle_alert(),
        RowStatusKind::LoggedOut | RowStatusKind::SsoPending => {
            lucide::log_in()
        }
    };
    let icon: Element<'static, Message> = glyph
        .size(16.0)
        .style(move |theme: &Theme| text::Style {
            color: Some(badge_tone_color(theme, tone)),
        })
        .into();
    let button = button(icon)
        .padding([3, 4])
        .style(style::ghost_button_style)
        .on_press(action);
    fixed_cell(STATUS_WIDTH, tip(button, tooltip_text))
}

fn arena_cell(next: Option<DateTime<Local>>) -> Element<'static, Message> {
    match next {
        None => dash_cell(ARENA_WIDTH),
        Some(time) if time <= Local::now() => fixed_cell(
            ARENA_WIDTH,
            tip(
                row!(
                    lucide::circle_check()
                        .size(12.0)
                        .style(style::success_text_style),
                    text(crate::t!("overview-arena-ready")).size(11),
                )
                .spacing(3)
                .align_y(Alignment::Center),
                crate::t!("overview-arena-ready-hint"),
            ),
        ),
        Some(time) => {
            let seconds = (time - Local::now()).num_seconds().max(0);
            fixed_cell(
                ARENA_WIDTH,
                tip(
                    row!(
                        lucide::timer()
                            .size(11.0)
                            .style(style::muted_text_style),
                        text(format!(
                            "{:02}:{:02}",
                            seconds / 60,
                            seconds % 60
                        ))
                        .size(11)
                        .font(Font::MONOSPACE),
                    )
                    .spacing(3)
                    .align_y(Alignment::Center),
                    crate::t!(
                        "overview-next-arena",
                        time = time.format("%H:%M:%S").to_string()
                    ),
                ),
            )
        }
    }
}

fn auto_cell(
    width: f32,
    value: Option<bool>,
    ident: Option<AccountIdent>,
    is_battle: bool,
    name: &str,
) -> Element<'static, Message> {
    let setting = if is_battle {
        crate::t!("overview-auto-battle")
    } else {
        crate::t!("overview-auto-lure")
    };
    match (value, ident) {
        (Some(value), Some(ident)) => {
            let hint = if value {
                crate::t!(
                    "overview-auto-tooltip-on",
                    setting = setting.clone(),
                    name = name
                )
            } else {
                crate::t!(
                    "overview-auto-tooltip-off",
                    setting = setting.clone(),
                    name = name
                )
            };
            let toggle = checkbox(value).size(14).on_toggle(move |nv| {
                if is_battle {
                    Message::Account(AccountMessage::AutoBattle {
                        ident,
                        state: nv,
                    })
                } else {
                    Message::Account(AccountMessage::AutoLure {
                        ident,
                        state: nv,
                    })
                }
            });
            fixed_cell(width, tip(toggle, hint))
        }
        (Some(true), None) => {
            let icon =
                lucide::check().size(14.0).style(style::success_text_style);
            fixed_cell(
                width,
                tip(
                    icon,
                    crate::t!(
                        "overview-auto-saved-on",
                        setting = setting.clone()
                    ),
                ),
            )
        }
        (Some(false), None) => {
            let icon =
                lucide::minus().size(14.0).style(style::muted_text_style);
            fixed_cell(
                width,
                tip(
                    icon,
                    crate::t!(
                        "overview-auto-saved-off",
                        setting = setting.clone()
                    ),
                ),
            )
        }
        (None, _) => dash_cell(width),
    }
}

fn crawl_cell(crawling: &Option<CrawlingDisplay>) -> Element<'static, Message> {
    let Some(crawling) = crawling else {
        return dash_cell(CRAWLING_STATUS_WIDTH);
    };
    let tone = match crawling.kind {
        CrawlKind::Waiting | CrawlKind::Restoring => style::BadgeTone::Neutral,
        CrawlKind::Crawling => style::BadgeTone::Primary,
        CrawlKind::Finished => style::BadgeTone::Success,
        CrawlKind::Error => style::BadgeTone::Danger,
    };
    let tone_style = move |theme: &Theme| text::Style {
        color: Some(badge_tone_color(theme, tone)),
    };
    let (glyph, size) = match crawling.kind {
        CrawlKind::Waiting => (lucide::hourglass(), 13.0),
        CrawlKind::Restoring => (lucide::refresh_cw(), 13.0),
        CrawlKind::Crawling => (lucide::loader_circle(), 12.0),
        CrawlKind::Finished => (lucide::circle_check(), 13.0),
        CrawlKind::Error => (lucide::triangle_alert(), 13.0),
    };
    let icon: Element<'static, Message> =
        glyph.size(size).style(tone_style).into();
    if crawling.kind == CrawlKind::Crawling {
        let label = text(crawling.label.clone()).size(10).font(Font::MONOSPACE);
        tip(
            fixed_cell(
                CRAWLING_STATUS_WIDTH,
                row!(icon, label).spacing(3).align_y(Alignment::Center),
            ),
            crawling.tooltip.clone(),
        )
    } else {
        fixed_cell(CRAWLING_STATUS_WIDTH, tip(icon, crawling.tooltip.clone()))
    }
}

fn table_row<'a>(
    entry: &OverviewRow,
    index: usize,
    hovered: bool,
    selected: bool,
    config: &Config,
) -> Element<'a, Message> {
    let checkbox_cell: Element<'a, Message> = fixed_cell(
        CHECK_WIDTH,
        select_checkbox(selected, vec![entry.key.clone()]),
    );
    let status_cell = status_cell(entry);
    let name = titlecase::titlecase(&entry.name).to_string();
    let name_cell_el: Element<'a, Message> = match &entry.kind {
        RowKind::Active(ident) => {
            let ident = *ident;
            let open_hint =
                crate::t!("overview-open-account-hint", name = name.clone());
            name_cell(tip(
                button(text(name).size(13))
                    .padding(0)
                    .style(style::link_button_style)
                    .on_press(Message::Account(AccountMessage::ShowPlayer {
                        ident,
                    })),
                open_hint,
            ))
        }
        _ => name_cell(muted_text(name).size(13)),
    };
    let server_cell = tip(
        fixed_cell(
            SERVER_CODE_WIDTH,
            muted_text(get_server_code(&entry.server_url))
                .size(11)
                .font(Font::MONOSPACE),
        ),
        entry.server_url.clone(),
    );
    let active_ident = match &entry.kind {
        RowKind::Active(ident) => Some(*ident),
        _ => None,
    };
    let battle_cell = auto_cell(
        AUTO_BATTLE_WIDTH, entry.auto_battle, active_ident, true, &entry.name,
    );
    let lure_cell = auto_cell(
        AUTO_LURE_WIDTH, entry.auto_lure, active_ident, false, &entry.name,
    );
    let scrapbook_cell = match entry.scrapbook_count {
        Some(count) => container(
            text(count.to_formatted_string(&config.num_format))
                .size(11)
                .font(Font::MONOSPACE),
        )
        .width(Length::Fixed(SCRAPBOOK_COUNT_WIDTH))
        .align_x(Horizontal::Right)
        .into(),
        None => dash_cell(SCRAPBOOK_COUNT_WIDTH),
    };
    let crawl_cell = crawl_cell(&entry.crawling);
    let contents = row!(
        checkbox_cell,
        status_cell,
        server_cell,
        name_cell_el,
        arena_cell(entry.next_free_fight),
        battle_cell,
        lure_cell,
        scrapbook_cell,
        crawl_cell,
    )
    .spacing(ROW_SPACING)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    let row_container = container(contents)
        .width(Length::Fill)
        .height(Length::Fixed(ROW_HEIGHT))
        .padding([4, ROW_PADDING_X])
        .style(style::row_style(index % 2 == 1, selected, hovered));
    let enter_key = entry.key.clone();
    let exit_key = entry.key.clone();
    let select_key = entry.key.clone();
    mouse_area(row_container)
        .on_press(Message::Overview(OverviewMessage::SetOverviewSelected {
            keys: vec![select_key],
            val: !selected,
        }))
        .on_enter(Message::Overview(OverviewMessage::SetHovered {
            key: enter_key,
            hovered: true,
        }))
        .on_exit(Message::Overview(OverviewMessage::SetHovered {
            key: exit_key,
            hovered: false,
        }))
        .into()
}

pub(crate) fn view_overview_empty_hint() -> Element<'static, Message> {
    let header = subview_header(
        crate::t!("common-accounts"),
        Message::Overview(OverviewMessage::ViewOverview),
    );
    let body = column![
        text(crate::t!("overview-account-unavailable")).size(18),
        button(text(crate::t!("overview-back-to-overview")).size(12))
            .padding([5, 10])
            .style(style::toolbar_accent_button_style)
            .on_press(Message::Overview(OverviewMessage::ViewOverview)),
    ]
    .spacing(15)
    .align_x(Alignment::Center)
    .padding(40);
    column![
        header,
        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(Alignment::Center)
    ]
    .height(Length::Fill)
    .align_x(Alignment::Center)
    .into()
}

#[cfg(test)]
mod tests {
    use sf_api::session::{PWHash, ServerConnection};

    use super::*;
    use crate::features::login::{LoginState, LoginType, SSOStatus};
    use crate::model::ids::AccountID;
    use crate::model::player::AccountInfo;
    use crate::model::server::ServerIdent;
    use crate::persist::config::{
        AccountConfig, CharacterConfig, SFAccCharacter, SFCharIdent,
    };
    use crate::runtime::{ImportEntry, ImportID};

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
