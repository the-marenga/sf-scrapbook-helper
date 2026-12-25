use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
    hash::{Hash, Hasher},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use iced::futures::{SinkExt, Stream, future};
use sf_api::session::Session;
use tokio::{
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    time::{MissedTickBehavior, interval},
};

use super::{
    account::{
        AccountCommand, AccountCriteria, AccountEvent, AccountInit, run_account,
    },
    crawler::CrawlerHandle,
};
use crate::{
    AccountIdent, AttackTarget, CharacterInfo, Message, ServerID,
    config::SFCharIdent,
    domain::{
        hof::HofIndex,
        ranking::{calc_per_player_count, find_best},
    },
    player::{AccountInfo, LureTarget},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImportID(pub(crate) u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportEntry {
    pub id: ImportID,
    pub ident: SFCharIdent,
}

impl ImportEntry {
    pub fn name(&self) -> &str {
        &self.ident.name
    }

    pub fn server(&self) -> &str {
        &self.ident.server
    }
}

#[derive(Clone, Default)]
pub struct ImportStore {
    inner: Arc<Mutex<ImportState>>,
}

#[derive(Default)]
struct ImportState {
    next_id: u64,
    sessions: HashMap<ImportID, Session>,
}

impl ImportStore {
    pub fn store_sessions(&self, sessions: Vec<Session>) -> Vec<ImportEntry> {
        let mut state = self.inner.lock().unwrap();
        sessions
            .into_iter()
            .map(|session| {
                let id = ImportID(state.next_id);
                state.next_id += 1;
                let entry = ImportEntry {
                    id,
                    ident: SFCharIdent {
                        name: session.username().to_string(),
                        server: session.server_url().as_str().to_string(),
                    },
                };
                state.sessions.insert(id, session);
                entry
            })
            .collect()
    }

    pub fn push(&self, session: Session) -> ImportEntry {
        let mut state = self.inner.lock().unwrap();
        let id = ImportID(state.next_id);
        state.next_id += 1;
        let entry = ImportEntry {
            id,
            ident: SFCharIdent {
                name: session.username().to_string(),
                server: session.server_url().as_str().to_string(),
            },
        };
        state.sessions.insert(id, session);
        entry
    }

    pub fn take(&self, id: ImportID) -> Option<Session> {
        self.inner.lock().unwrap().sessions.remove(&id)
    }
}

#[derive(Debug, Clone)]
pub enum BackendEvent {
    AccountSnapshot(Box<AccountInfo>),
    ImportEntryAdded(ImportEntry),
    PreferenceChanged {
        ident: AccountIdent,
        auto_battle: Option<bool>,
        auto_lure: Option<bool>,
    },
    CrawlThreadsChanged {
        server: ServerID,
        threads: usize,
    },
    ClipboardText(String),
}

enum BackendCommand {
    AddAccount(Box<AccountInit>),
    RemoveAccount(AccountIdent),
    Attack {
        ident: AccountIdent,
        target: AttackTarget,
    },
    Lure {
        ident: AccountIdent,
        target: LureTarget,
    },
    SetMaxLevel {
        ident: AccountIdent,
        level: u16,
    },
    SetMaxUndergroundLevel {
        ident: AccountIdent,
        level: u16,
    },
    SetMaxAttributes {
        ident: AccountIdent,
        attributes: u32,
    },
    SetAutoBattle {
        ident: AccountIdent,
        state: bool,
    },
    SetAutoLure {
        ident: AccountIdent,
        state: bool,
    },
    CopyBattleOrder(AccountIdent),
    CopyBestLures(AccountIdent),
    RefreshRanking(AccountIdent),
    RegisterCrawler {
        server: ServerID,
        crawler: CrawlerHandle,
        threads: usize,
    },
    UnregisterCrawler(ServerID),
    SetCrawlThreads {
        server: ServerID,
        threads: usize,
    },
    HofBatch {
        server: ServerID,
        characters: Vec<CharacterInfo>,
        invalid_accounts: Vec<String>,
        finished: bool,
    },
    HofReset {
        server: ServerID,
        characters: Vec<CharacterInfo>,
        invalid_accounts: Vec<String>,
    },
    SetAutoPoll(bool),
    SetBlacklistThreshold(usize),
    SetPreferenceByName {
        server: ServerID,
        name: String,
        auto_battle: Option<bool>,
        auto_lure: Option<bool>,
    },
}

#[derive(Clone)]
pub struct BackendHandle {
    commands: UnboundedSender<BackendCommand>,
    import_store: ImportStore,
}

impl BackendHandle {
    pub fn add_account(&self, init: AccountInit) {
        let _ = self
            .commands
            .send(BackendCommand::AddAccount(Box::new(init)));
    }

    pub fn remove_account(&self, ident: AccountIdent) {
        let _ = self.commands.send(BackendCommand::RemoveAccount(ident));
    }

    pub fn attack(&self, ident: AccountIdent, target: AttackTarget) {
        let _ = self.commands.send(BackendCommand::Attack { ident, target });
    }

    pub fn lure(&self, ident: AccountIdent, target: LureTarget) {
        let _ = self.commands.send(BackendCommand::Lure { ident, target });
    }

    pub fn set_max_level(&self, ident: AccountIdent, level: u16) {
        let _ = self
            .commands
            .send(BackendCommand::SetMaxLevel { ident, level });
    }

    pub fn set_max_underground_level(&self, ident: AccountIdent, level: u16) {
        let _ = self
            .commands
            .send(BackendCommand::SetMaxUndergroundLevel { ident, level });
    }

    pub fn set_max_attributes(&self, ident: AccountIdent, attributes: u32) {
        let _ = self
            .commands
            .send(BackendCommand::SetMaxAttributes { ident, attributes });
    }

    pub fn set_auto_battle(&self, ident: AccountIdent, state: bool) {
        let _ = self
            .commands
            .send(BackendCommand::SetAutoBattle { ident, state });
    }

    pub fn set_auto_lure(&self, ident: AccountIdent, state: bool) {
        let _ = self
            .commands
            .send(BackendCommand::SetAutoLure { ident, state });
    }

    pub fn copy_battle_order(&self, ident: AccountIdent) {
        let _ = self.commands.send(BackendCommand::CopyBattleOrder(ident));
    }

    pub fn copy_best_lures(&self, ident: AccountIdent) {
        let _ = self.commands.send(BackendCommand::CopyBestLures(ident));
    }

    pub fn refresh_ranking(&self, ident: AccountIdent) {
        let _ = self.commands.send(BackendCommand::RefreshRanking(ident));
    }

    pub fn register_crawler(
        &self,
        server: ServerID,
        crawler: CrawlerHandle,
        threads: usize,
    ) {
        let _ = self.commands.send(BackendCommand::RegisterCrawler {
            server,
            crawler,
            threads,
        });
    }

    pub fn unregister_crawler(&self, server: ServerID) {
        let _ = self
            .commands
            .send(BackendCommand::UnregisterCrawler(server));
    }

    pub fn set_crawl_threads(&self, server: ServerID, threads: usize) {
        let _ = self
            .commands
            .send(BackendCommand::SetCrawlThreads { server, threads });
    }

    pub fn hof_batch(
        &self,
        server: ServerID,
        characters: Vec<CharacterInfo>,
        invalid_accounts: Vec<String>,
        finished: bool,
    ) {
        let _ = self.commands.send(BackendCommand::HofBatch {
            server,
            characters,
            invalid_accounts,
            finished,
        });
    }

    pub fn hof_reset(
        &self,
        server: ServerID,
        characters: Vec<CharacterInfo>,
        invalid_accounts: Vec<String>,
    ) {
        let _ = self.commands.send(BackendCommand::HofReset {
            server,
            characters,
            invalid_accounts,
        });
    }

    pub fn set_auto_poll(&self, value: bool) {
        let _ = self.commands.send(BackendCommand::SetAutoPoll(value));
    }

    pub fn set_blacklist_threshold(&self, threshold: usize) {
        let _ = self
            .commands
            .send(BackendCommand::SetBlacklistThreshold(threshold));
    }

    pub fn set_preference_by_name(
        &self,
        server: ServerID,
        name: String,
        auto_battle: Option<bool>,
        auto_lure: Option<bool>,
    ) {
        let _ = self.commands.send(BackendCommand::SetPreferenceByName {
            server,
            name,
            auto_battle,
            auto_lure,
        });
    }

    pub fn store_import_sessions(
        &self,
        sessions: Vec<Session>,
    ) -> Vec<ImportEntry> {
        self.import_store.store_sessions(sessions)
    }

    pub fn take_import_session(&self, id: ImportID) -> Option<Session> {
        self.import_store.take(id)
    }
}

struct HubParts {
    commands: UnboundedReceiver<BackendCommand>,
    account_events: UnboundedReceiver<AccountEvent>,
    account_event_tx: UnboundedSender<AccountEvent>,
    import_store: ImportStore,
    blacklist_threshold: usize,
    auto_poll: bool,
}

#[derive(Clone)]
pub struct BackendKey {
    parts: Arc<Mutex<Option<HubParts>>>,
}

impl PartialEq for BackendKey {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for BackendKey {}

impl Hash for BackendKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        0x5f3759df_u32.hash(state);
    }
}

pub fn start_backend(
    blacklist_threshold: usize,
    auto_poll: bool,
) -> (BackendHandle, BackendKey) {
    let (commands_tx, commands) = unbounded_channel();
    let (account_event_tx, account_events) = unbounded_channel();
    let import_store = ImportStore::default();
    let handle = BackendHandle {
        commands: commands_tx,
        import_store: import_store.clone(),
    };
    let parts = HubParts {
        commands,
        account_events,
        account_event_tx,
        import_store,
        blacklist_threshold,
        auto_poll,
    };
    let key = BackendKey {
        parts: Arc::new(Mutex::new(Some(parts))),
    };
    (handle, key)
}

pub fn backend_stream(
    key: &BackendKey,
) -> impl Stream<Item = Message> + Send + use<> {
    let parts = key.parts.lock().unwrap().take();
    iced::stream::channel(64, async move |mut output| {
        let Some(parts) = parts else {
            future::pending::<()>().await;
            return;
        };
        run_hub(parts, &mut output).await;
    })
}

#[derive(Debug, Default, Clone)]
struct RankedResults {
    scrapbook_best: Vec<AttackTarget>,
    underworld_best: Vec<CharacterInfo>,
}

struct Hub {
    commands: UnboundedReceiver<BackendCommand>,
    account_events: UnboundedReceiver<AccountEvent>,
    account_event_tx: UnboundedSender<AccountEvent>,
    import_store: ImportStore,
    blacklist_threshold: usize,
    auto_poll: bool,
    accounts: HashMap<AccountIdent, UnboundedSender<AccountCommand>>,
    account_servers: HashMap<AccountIdent, ServerID>,
    criteria: HashMap<AccountIdent, AccountCriteria>,
    hof: HashMap<ServerID, HofIndex>,
    invalid: HashMap<ServerID, HashSet<String>>,
    ranked: HashMap<AccountIdent, RankedResults>,
    crawlers: HashMap<ServerID, CrawlerHandle>,
    crawl_threads: HashMap<ServerID, usize>,
    dirty: HashSet<AccountIdent>,
    last_ranked: HashMap<AccountIdent, Instant>,
}

impl Hub {
    fn new(parts: HubParts) -> Self {
        Self {
            commands: parts.commands,
            account_events: parts.account_events,
            account_event_tx: parts.account_event_tx,
            import_store: parts.import_store,
            blacklist_threshold: parts.blacklist_threshold,
            auto_poll: parts.auto_poll,
            accounts: HashMap::new(),
            account_servers: HashMap::new(),
            criteria: HashMap::new(),
            hof: HashMap::new(),
            invalid: HashMap::new(),
            ranked: HashMap::new(),
            crawlers: HashMap::new(),
            crawl_threads: HashMap::new(),
            dirty: HashSet::new(),
            last_ranked: HashMap::new(),
        }
    }

    fn send_account(&self, ident: AccountIdent, command: AccountCommand) {
        if let Some(tx) = self.accounts.get(&ident) {
            let _ = tx.send(command);
        }
    }

    fn accounts_on_server(&self, server: ServerID) -> Vec<AccountIdent> {
        self.account_servers
            .iter()
            .filter(|(_, account_server)| **account_server == server)
            .map(|(ident, _)| *ident)
            .collect()
    }

    fn rank_account(
        &mut self,
        ident: AccountIdent,
        force: bool,
    ) -> Option<BackendEvent> {
        if !force
            && self
                .last_ranked
                .get(&ident)
                .is_some_and(|time| time.elapsed() < Duration::from_millis(500))
        {
            self.dirty.insert(ident);
            return None;
        }
        let criteria = self.criteria.get(&ident)?.clone();
        let server = criteria.server_id;
        let invalid_names =
            self.invalid.get(&server).cloned().unwrap_or_default();
        let invalid: HashSet<&str> =
            invalid_names.iter().map(String::as_str).collect();

        let mut results = RankedResults::default();
        let mut to_add: Vec<String> = Vec::new();
        let mut has_old = false;
        let hof_is_empty;
        let threads;

        {
            let hof = self.hof.entry(server).or_default();
            if let Some(scrapbook) = &criteria.scrapbook {
                let counts = calc_per_player_count(
                    hof, &scrapbook.items, scrapbook.max_level,
                    scrapbook.max_attributes, &scrapbook.blacklist,
                    self.blacklist_threshold,
                );
                let mut best =
                    find_best(&counts, &hof.player_info, 50, &invalid);
                best.sort_by(|a, b| {
                    b.missing
                        .cmp(&a.missing)
                        .then(a.info.stats.cmp(&b.info.stats))
                        .then(a.info.level.cmp(&b.info.level))
                });
                for target in &best {
                    if target.is_old() && !to_add.contains(&target.info.name) {
                        has_old = true;
                        to_add.push(target.info.name.clone());
                    }
                }
                results.scrapbook_best = best;
            }

            if let Some(max_level) = criteria.underworld_max_level {
                let mut best = Vec::new();
                'a: for (_, players) in hof.naked.range(..=max_level).rev() {
                    for player in players.iter() {
                        if best.len() >= 50 {
                            break 'a;
                        }
                        let Some(info) = hof.player_info.get(player) else {
                            continue;
                        };
                        if info.is_old() && !to_add.contains(&info.name) {
                            has_old = true;
                            to_add.push(info.name.clone());
                        }
                        best.push(info.clone());
                    }
                }
                results.underworld_best = best;
            }

            hof_is_empty = hof.player_info.is_empty();
            threads = self.crawl_threads.get(&server).copied().unwrap_or(0);
        }

        self.ranked.insert(ident, results.clone());
        self.last_ranked.insert(ident, Instant::now());
        self.send_account(
            ident,
            AccountCommand::SetBest {
                scrapbook: results.scrapbook_best,
                underworld: results.underworld_best,
            },
        );

        if !to_add.is_empty()
            && let Some(crawler) = self.crawlers.get(&server)
        {
            crawler.enqueue_accounts(to_add);
        }

        if (has_old || hof_is_empty)
            && threads == 0
            && let Some(crawler) = self.crawlers.get(&server)
        {
            crawler.set_threads(1);
            self.crawl_threads.insert(server, 1);
            return Some(BackendEvent::CrawlThreadsChanged {
                server,
                threads: 1,
            });
        }
        None
    }

    fn rank_accounts_on_server(
        &mut self,
        server: ServerID,
        force: bool,
    ) -> Vec<BackendEvent> {
        let ids = self.accounts_on_server(server);
        let mut events = Vec::new();
        for ident in ids {
            if let Some(event) = self.rank_account(ident, force) {
                events.push(event);
            }
        }
        events
    }

    fn copy_battle_order(&mut self, ident: AccountIdent) -> Option<String> {
        let criteria = self.criteria.get(&ident)?.clone();
        let hof = self.hof.get(&criteria.server_id)?;
        let invalid_names = self
            .invalid
            .get(&criteria.server_id)
            .cloned()
            .unwrap_or_default();
        let invalid: HashSet<&str> =
            invalid_names.iter().map(String::as_str).collect();
        let scrapbook_criteria = criteria.scrapbook.as_ref()?;
        let mut best = self
            .ranked
            .get(&ident)
            .and_then(|ranked| ranked.scrapbook_best.first().cloned());
        let mut scrapbook = scrapbook_criteria.items.clone();
        let mut per_player_counts = calc_per_player_count(
            hof, &scrapbook, scrapbook_criteria.max_level,
            scrapbook_criteria.max_attributes, &scrapbook_criteria.blacklist,
            self.blacklist_threshold,
        );
        let mut target_list = Vec::new();
        let mut loop_count = 0;
        while let Some(target) = best {
            if loop_count > 300 || target.missing == 0 {
                break;
            }
            loop_count += 1;
            for eq in &target.info.equipment {
                if scrapbook.contains(eq) {
                    continue;
                }
                let Some(players) = hof.equipment.get(eq) else {
                    continue;
                };
                for player in players {
                    let ppc = per_player_counts.entry(*player).or_insert(1);
                    *ppc = ppc.saturating_sub(1);
                }
            }
            scrapbook.extend(target.info.equipment);
            target_list.push(target.info.name);
            best = find_best(&per_player_counts, &hof.player_info, 1, &invalid)
                .into_iter()
                .next();
        }
        Some(target_list.join("/"))
    }

    fn copy_best_lures(&self, ident: AccountIdent) -> Option<String> {
        let criteria = self.criteria.get(&ident)?;
        let max_level = criteria.underworld_max_level?;
        let ranked = self.ranked.get(&ident)?;
        let mut result = format!(
            "Best lure targets on {}. Max Lvl = {}\n",
            criteria.server_url, max_level
        );
        for target in &ranked.underworld_best {
            if target.is_old() {
                continue;
            }
            let _ = writeln!(
                result,
                "lvl: {:3}, items: {}, name: {}",
                target.level,
                target.equipment.len(),
                target.name,
            );
        }
        Some(result)
    }

    fn emit_accounts_on_server(
        &self,
        server: ServerID,
        command: impl Fn() -> AccountCommand,
    ) {
        for ident in self.accounts_on_server(server) {
            self.send_account(ident, command());
        }
    }
}

async fn emit<S>(output: &mut S, event: BackendEvent) -> bool
where
    S: iced::futures::Sink<Message> + Unpin,
{
    output.send(Message::Backend(event)).await.is_ok()
}

async fn run_hub<S>(parts: HubParts, output: &mut S)
where
    S: iced::futures::Sink<Message> + Unpin,
{
    let mut hub = Hub::new(parts);
    let mut rank_tick = interval(Duration::from_millis(250));
    rank_tick.set_missed_tick_behavior(MissedTickBehavior::Delay);

    loop {
        let mut events = Vec::new();
        tokio::select! {
            command = hub.commands.recv() => {
                let Some(command) = command else {
                    break;
                };
                match command {
                    BackendCommand::AddAccount(init) => {
                        let mut init = *init;
                        let ident = init.ident;
                        init.auto_poll = hub.auto_poll;
                        init.crawl_active =
                            hub.crawlers.contains_key(&init.server_id);
                        let (tx, rx) = unbounded_channel();
                        hub.accounts.insert(ident, tx);
                        hub.account_servers.insert(ident, init.server_id);
                        tokio::spawn(run_account(
                            init,
                            rx,
                            hub.account_event_tx.clone(),
                        ));
                    }
                    BackendCommand::RemoveAccount(ident) => {
                        if let Some(tx) = hub.accounts.remove(&ident) {
                            let _ = tx.send(AccountCommand::Logout);
                        }
                        hub.account_servers.remove(&ident);
                        hub.criteria.remove(&ident);
                        hub.ranked.remove(&ident);
                        hub.dirty.remove(&ident);
                        hub.last_ranked.remove(&ident);
                    }
                    BackendCommand::Attack { ident, target } => {
                        hub.send_account(ident, AccountCommand::Attack(target));
                    }
                    BackendCommand::Lure { ident, target } => {
                        hub.send_account(ident, AccountCommand::Lure(target));
                    }
                    BackendCommand::SetMaxLevel { ident, level } => {
                        hub.send_account(
                            ident,
                            AccountCommand::SetMaxLevel(level),
                        );
                    }
                    BackendCommand::SetMaxUndergroundLevel { ident, level } => {
                        hub.send_account(
                            ident,
                            AccountCommand::SetMaxUndergroundLevel(level),
                        );
                    }
                    BackendCommand::SetMaxAttributes {
                        ident, attributes,
                    } => {
                        hub.send_account(
                            ident,
                            AccountCommand::SetMaxAttributes(attributes),
                        );
                    }
                    BackendCommand::SetAutoBattle { ident, state } => {
                        hub.send_account(
                            ident,
                            AccountCommand::SetAutoBattle(state),
                        );
                    }
                    BackendCommand::SetAutoLure { ident, state } => {
                        hub.send_account(
                            ident,
                            AccountCommand::SetAutoLure(state),
                        );
                    }
                    BackendCommand::CopyBattleOrder(ident) => {
                        if let Some(text) = hub.copy_battle_order(ident) {
                            events.push(BackendEvent::ClipboardText(text));
                        }
                    }
                    BackendCommand::CopyBestLures(ident) => {
                        if let Some(text) = hub.copy_best_lures(ident) {
                            events.push(BackendEvent::ClipboardText(text));
                        }
                    }
                    BackendCommand::RefreshRanking(ident) => {
                        if let Some(event) = hub.rank_account(ident, true) {
                            events.push(event);
                        }
                    }
                    BackendCommand::RegisterCrawler {
                        server, crawler, threads,
                    } => {
                        hub.crawlers.insert(server, crawler);
                        hub.crawl_threads.insert(server, threads);
                        hub.emit_accounts_on_server(server, || {
                            AccountCommand::SetCrawlActive(true)
                        });
                        events.extend(hub.rank_accounts_on_server(server, true));
                    }
                    BackendCommand::UnregisterCrawler(server) => {
                        hub.crawlers.remove(&server);
                        hub.crawl_threads.remove(&server);
                        hub.hof.remove(&server);
                        hub.invalid.remove(&server);
                        hub.emit_accounts_on_server(server, || {
                            AccountCommand::SetCrawlActive(false)
                        });
                    }
                    BackendCommand::SetCrawlThreads { server, threads } => {
                        hub.crawl_threads.insert(server, threads);
                    }
                    BackendCommand::HofBatch {
                        server,
                        characters,
                        invalid_accounts,
                        finished,
                    } => {
                        let hof = hub.hof.entry(server).or_default();
                        for character in characters {
                            hof.insert(character);
                        }
                        hub.invalid.insert(
                            server,
                            invalid_accounts.into_iter().collect(),
                        );
                        let ids = hub.accounts_on_server(server);
                        for ident in ids {
                            if let Some(event) =
                                hub.rank_account(ident, finished)
                            {
                                events.push(event);
                            }
                        }
                    }
                    BackendCommand::HofReset {
                        server,
                        characters,
                        invalid_accounts,
                    } => {
                        let mut hof = HofIndex::default();
                        for character in characters {
                            hof.insert(character);
                        }
                        hub.hof.insert(server, hof);
                        hub.invalid.insert(
                            server,
                            invalid_accounts.into_iter().collect(),
                        );
                        events.extend(hub.rank_accounts_on_server(server, true));
                    }
                    BackendCommand::SetAutoPoll(enabled) => {
                        hub.auto_poll = enabled;
                        for ident in hub.accounts.keys().copied().collect::<Vec<_>>() {
                            hub.send_account(
                                ident,
                                AccountCommand::SetAutoPoll(enabled),
                            );
                        }
                    }
                    BackendCommand::SetBlacklistThreshold(threshold) => {
                        hub.blacklist_threshold = threshold;
                        for ident in hub.accounts.keys().copied().collect::<Vec<_>>() {
                            hub.dirty.insert(ident);
                        }
                    }
                    BackendCommand::SetPreferenceByName {
                        server,
                        name,
                        auto_battle,
                        auto_lure,
                    } => {
                        let target = hub.criteria.iter().find_map(|(ident, c)| {
                            (c.server_id == server
                                && c.name.trim().eq_ignore_ascii_case(name.trim()))
                                .then_some(*ident)
                        });
                        if let Some(ident) = target {
                            if let Some(state) = auto_battle {
                                hub.send_account(
                                    ident,
                                    AccountCommand::SetAutoBattle(state),
                                );
                            }
                            if let Some(state) = auto_lure {
                                hub.send_account(
                                    ident,
                                    AccountCommand::SetAutoLure(state),
                                );
                            }
                        }
                    }
                }
            }
            event = hub.account_events.recv() => {
                let Some(event) = event else {
                    break;
                };
                match event {
                    AccountEvent::Snapshot(snapshot) => {
                        let snapshot = *snapshot;
                        if hub.accounts.contains_key(&snapshot.ident) {
                            events.push(BackendEvent::AccountSnapshot(
                                Box::new(snapshot),
                            ));
                        }
                    }
                    AccountEvent::Criteria(criteria) => {
                        let ident = criteria.ident;
                        let server = criteria.server_id;
                        if hub.accounts.contains_key(&ident) {
                            hub.criteria.insert(ident, criteria);
                            if hub.crawlers.contains_key(&server) {
                                hub.send_account(
                                    ident,
                                    AccountCommand::SetCrawlActive(true),
                                );
                            }
                            if let Some(event) = hub.rank_account(ident, false) {
                                events.push(event);
                            }
                        }
                    }
                    AccountEvent::PreferenceChanged {
                        ident,
                        auto_battle,
                        auto_lure,
                    } => {
                        if hub.accounts.contains_key(&ident) {
                            events.push(BackendEvent::PreferenceChanged {
                                ident,
                                auto_battle,
                                auto_lure,
                            });
                        }
                    }
                    AccountEvent::SessionReleased { session, .. } => {
                        let entry = hub.import_store.push(*session);
                        events.push(BackendEvent::ImportEntryAdded(entry));
                    }
                }
            }
            _ = rank_tick.tick() => {
                let due: Vec<_> = hub
                    .dirty
                    .iter()
                    .copied()
                    .filter(|ident| {
                        hub.last_ranked
                            .get(ident)
                            .is_none_or(|time| {
                                time.elapsed() >= Duration::from_millis(500)
                            })
                    })
                    .collect();
                for ident in due {
                    hub.dirty.remove(&ident);
                    if let Some(event) = hub.rank_account(ident, true) {
                        events.push(event);
                    }
                }
            }
        }

        for event in events {
            if !emit(output, event).await {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use chrono::{NaiveDate, Utc};
    use nohash_hasher::IntMap;
    use sf_api::gamestate::{
        character::Class, items::EquipmentSlot, unlockables::EquipmentIdent,
    };

    use super::*;
    use crate::{
        AccountID,
        backend::account::ScrapbookCriteria,
        domain::{hof::CharacterInfo, ranking::AttackTarget},
    };

    fn ident(server: ServerID, _id: u64) -> AccountIdent {
        AccountIdent {
            server_id: server,
            account: AccountID::new(),
        }
    }

    fn item(model_id: u16) -> EquipmentIdent {
        EquipmentIdent {
            class: None,
            typ: EquipmentSlot::Hat,
            model_id,
            color: 0,
        }
    }

    fn character(
        uid: u32,
        name: &str,
        level: u16,
        models: &[u16],
        fresh: bool,
    ) -> CharacterInfo {
        CharacterInfo {
            equipment: models.iter().copied().map(item).collect(),
            name: name.to_string(),
            uid,
            level,
            stats: Some(100),
            fetch_date: fresh.then(|| Utc::now().date_naive()),
            class: Some(Class::Warrior),
        }
    }

    fn test_hub(threshold: usize) -> Hub {
        let (_commands_tx, commands) = unbounded_channel();
        let (account_event_tx, account_events) = unbounded_channel();
        let (actor_tx, _actor_rx) = unbounded_channel::<AccountCommand>();
        drop(actor_tx);
        Hub::new(HubParts {
            commands,
            account_events,
            account_event_tx,
            import_store: ImportStore::default(),
            blacklist_threshold: threshold,
            auto_poll: false,
        })
    }

    fn criteria(ident: AccountIdent, server: ServerID) -> AccountCriteria {
        AccountCriteria {
            ident,
            server_id: server,
            server_url: "f1.sfgame.net".to_string(),
            name: "player".to_string(),
            scrapbook: Some(ScrapbookCriteria {
                items: HashSet::new(),
                max_level: 150,
                max_attributes: 999,
                blacklist: IntMap::default(),
            }),
            underworld_max_level: Some(200),
        }
    }

    #[test]
    fn import_store_assigns_stable_ids_and_returns_sessions() {
        let store = ImportStore::default();
        let session = Session::new(
            "Alice",
            "pw",
            sf_api::session::ServerConnection::new("f1.sfgame.net").unwrap(),
        );
        let entries = store.store_sessions(vec![session]);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name(), "Alice");
        assert!(entries[0].server().contains("f1.sfgame.net"));
        let taken = store.take(entries[0].id).unwrap();
        assert_eq!(taken.username(), "Alice");
        assert!(store.take(entries[0].id).is_none());
    }

    #[test]
    fn rank_account_sends_ranked_best_and_uses_invalid_list() {
        let server = ServerID(7);
        let account = ident(server, 1);
        let mut hub = test_hub(2);
        let (tx, mut rx) = unbounded_channel();
        hub.accounts.insert(account, tx);
        hub.account_servers.insert(account, server);
        hub.criteria.insert(account, criteria(account, server));
        let mut hof = HofIndex::default();
        hof.insert(character(1, "best", 100, &[1, 2], false));
        hof.insert(character(2, "invalid", 110, &[1, 2, 3, 4], false));
        hof.insert(character(3, "too-high", 200, &[1, 2, 3, 4], false));
        hub.hof.insert(server, hof);
        hub.invalid
            .insert(server, ["invalid".to_string()].into_iter().collect());

        let event = hub.rank_account(account, true);
        assert!(event.is_none());

        let command = rx.try_recv().expect("SetBest command");
        match command {
            AccountCommand::SetBest {
                scrapbook,
                underworld,
            } => {
                assert_eq!(scrapbook.len(), 1);
                assert_eq!(scrapbook[0].info.name, "best");
                assert_eq!(scrapbook[0].missing, 2);
                // Only valid naked players are returned in underworld best.
                assert_eq!(underworld.len(), 1);
                assert_eq!(underworld[0].name, "best");
            }
            other => panic!("unexpected command: {other:?}"),
        }
        assert!(hub.ranked.contains_key(&account));
    }

    #[test]
    fn copy_battle_order_and_best_lures_format_ranked_results() {
        let server = ServerID(8);
        let account = ident(server, 1);
        let mut hub = test_hub(2);
        let (tx, _rx) = unbounded_channel();
        hub.accounts.insert(account, tx);
        hub.account_servers.insert(account, server);
        let mut crit = criteria(account, server);
        crit.underworld_max_level = Some(250);
        hub.criteria.insert(account, crit);
        let mut hof = HofIndex::default();
        hof.insert(character(1, "best", 100, &[1, 2], true));
        hub.hof.insert(server, hof.clone());
        hub.invalid.insert(server, HashSet::new());
        let best_info = hof.player_info.get(&1).unwrap().clone();
        hub.ranked.insert(
            account,
            RankedResults {
                scrapbook_best: vec![AttackTarget {
                    missing: 2,
                    info: best_info.clone(),
                }],
                underworld_best: vec![
                    best_info,
                    character(2, "old", 120, &[3], false),
                ],
            },
        );

        let order = hub.copy_battle_order(account).unwrap();
        assert!(order.starts_with("best"));
        let lures = hub.copy_best_lures(account).unwrap();
        assert!(lures.contains("lvl: 100"));
        assert!(lures.contains("name: best"));
        assert!(!lures.contains("name: old"));
        assert!(lures.contains("Max Lvl = 250"));
    }

    #[test]
    fn fresh_character_check_uses_current_day() {
        let fresh = character(1, "fresh", 100, &[], true);
        let old = character(1, "old", 100, &[], false);
        assert_eq!(fresh.fetch_date, Some(Utc::now().date_naive()));
        assert!(old.is_old());
        assert!(!fresh.is_old());
        let _ = NaiveDate::from_ymd_opt(2020, 1, 1);
    }
}
