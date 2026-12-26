use iced::Theme;
use sf_api::{session::PWHash, sso::SSOProvider};

use crate::{
    AccountIdent, AccountPage, AttackTarget, AttemptID, ClassIconData,
    CrawlJobState, CrawlView, CrawlingOrder, ServerID,
    backend::{ImportEntry, ImportID},
    config::{AccountConfig, SFCharIdent},
    login::{LoginType, SSOStatus, ServerOption},
    overview::{BulkSetting, RowKey, SortColumn, TriChange},
    player::{AccountInfo, LureTarget, PlayerAuth},
};

#[derive(Debug, Clone)]
pub enum AccountMessage {
    ViewSubPage {
        player: AccountIdent,
        page: AccountPage,
    },
    ShowPlayer {
        ident: AccountIdent,
    },
    SetCrawlerSettings {
        open: bool,
    },
    SetAccountConfig {
        open: bool,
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
    PlayerSetMinWinrate {
        ident: AccountIdent,
        value: u8,
    },
    PlayerAttack {
        ident: AccountIdent,
        target: AttackTarget,
    },
    PlayerLure {
        ident: AccountIdent,
        target: LureTarget,
    },
    AutoBattle {
        ident: AccountIdent,
        state: bool,
    },
    AutoLure {
        ident: AccountIdent,
        state: bool,
    },
    CopyBattleOrder {
        ident: AccountIdent,
    },
    CopyBestLures {
        ident: AccountIdent,
    },
    Snapshot(Box<AccountInfo>),
    PreferenceChanged {
        ident: AccountIdent,
        auto_battle: Option<bool>,
        auto_lure: Option<bool>,
    },
    ClipboardText(String),
}

#[derive(Debug, Clone)]
pub enum CrawlingMessage {
    CrawlerSetMinMax {
        server: ServerID,
        min: u32,
        max: u32,
    },
    CrawlerSetOnlyInGuild {
        server: ServerID,
        only_in_guild: bool,
    },
    OrderChange {
        server: ServerID,
        new: CrawlingOrder,
    },
    ClearHof(ServerID),
    SaveHoF(ServerID),
    BackupRes {
        server: ServerID,
        error: Option<String>,
    },
    ResetCrawling {
        server: ServerID,
        status: Box<CrawlJobState>,
    },
    Progress {
        server: ServerID,
        view: CrawlView,
    },
    CrawlFailed {
        server: ServerID,
        error: String,
    },
}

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

#[derive(Debug, Clone)]
pub enum SettingsMessage {
    SetBlacklistThr(usize),
    SetAutoFetch(bool),
    SetAutoPoll(bool),
    SetSimulationIterations(u32),
    OpenSettings,
    CloseSettings,
    ChangeTheme(Theme),
    ConfigSetAutoLogin {
        name: String,
        server: ServerID,
        nv: bool,
    },
    ConfigSetAutoBattle {
        name: String,
        server: ServerID,
        nv: bool,
    },
    ConfigSetAutoLure {
        name: String,
        server: ServerID,
        nv: bool,
    },
}

#[derive(Debug, Clone)]
pub enum SystemMessage {
    UIActive,
    FontLoaded(Result<(), iced::font::Error>),
    ClassImagesLoaded(Vec<ClassIconData>),
    UpdateResult(bool),
    OpenLink(String),
    FocusNext,
    FocusPrevious,
}

#[derive(Debug, Clone)]
pub enum Message {
    Login(LoginMessage),
    Overview(OverviewMessage),
    Account(AccountMessage),
    Crawling(CrawlingMessage),
    Settings(SettingsMessage),
    System(SystemMessage),
}
