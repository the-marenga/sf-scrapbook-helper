use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
    hash::{Hash, Hasher},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use iced::futures::{SinkExt, Stream, future};
use sf_api::session::{PWHash, ServerConnection, Session};
use tokio::{
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    time::{MissedTickBehavior, interval},
};

use super::{
    account::{AccountCommand, AccountCriteria, AccountInit, run_account},
    auth,
    crawler::{self, CrawlCommand, CrawlEvent},
};
use crate::{
    AccountIdent, AttackTarget, CharacterInfo, Message, ServerID,
    config::{CharacterConfig, SFCharIdent},
    domain::{
        crawl_queue::CrawlJobState,
        hof::{HofIndex, SharedHof},
        ranking::{calc_per_player_count, find_best},
    },
    message::{AccountMessage, CrawlingMessage, LoginMessage},
    player::{AccountInfo, PlayerAuth},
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

/// Everything the background runtime receives from the UI or from
/// internally spawned tasks.
pub enum Command {
    LoginRegular {
        ident: AccountIdent,
        server_id: ServerID,
        server_url: String,
        username: String,
        name: String,
        pw_hash: PWHash,
        remember: bool,
        char_config: CharacterConfig,
    },
    LoginSf {
        name: String,
        pwhash: PWHash,
        remember: bool,
        auto_login: bool,
    },
    LoginImported {
        import_id: ImportID,
        ident: AccountIdent,
        server_id: ServerID,
        server_url: String,
        name: String,
        char_config: CharacterConfig,
    },
    AddAccount(Box<AccountInit>),
    RemoveAccount(AccountIdent),
    Account {
        ident: AccountIdent,
        command: AccountCommand,
    },
    CopyBattleOrder(AccountIdent),
    CopyBestLures(AccountIdent),
    RefreshRanking(AccountIdent),
    StartCrawler {
        server_id: ServerID,
        job: Box<CrawlJobState>,
        connection: ServerConnection,
        base_name: String,
        threads: usize,
    },
    Crawl {
        server: ServerID,
        command: CrawlCommand,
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

pub(super) enum RuntimeInput {
    Snapshot(Box<AccountInfo>),
    Criteria(AccountCriteria),
    PreferenceChanged {
        ident: AccountIdent,
        auto_battle: Option<bool>,
        auto_lure: Option<bool>,
    },
    SessionReleased {
        session: Box<Session>,
    },
    Crawl(CrawlEvent),
    Ui(Message),
}

#[derive(Clone)]
pub struct RuntimeHandle {
    commands: UnboundedSender<Command>,
}

impl RuntimeHandle {
    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    pub fn account(&self, ident: AccountIdent, command: AccountCommand) {
        self.send(Command::Account { ident, command });
    }

    pub fn crawl(&self, server: ServerID, command: CrawlCommand) {
        self.send(Command::Crawl { server, command });
    }
}

struct RuntimeParts {
    commands: UnboundedReceiver<Command>,
    command_tx: UnboundedSender<Command>,
    inputs: UnboundedReceiver<RuntimeInput>,
    input_tx: UnboundedSender<RuntimeInput>,
    import_store: ImportStore,
    blacklist_threshold: usize,
    auto_poll: bool,
}

#[derive(Clone)]
pub struct RuntimeKey {
    parts: Arc<Mutex<Option<RuntimeParts>>>,
}

impl PartialEq for RuntimeKey {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for RuntimeKey {
}

impl Hash for RuntimeKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        0x5f3759df_u32.hash(state);
    }
}

pub fn start_runtime(
    blacklist_threshold: usize,
    auto_poll: bool,
) -> (RuntimeHandle, RuntimeKey) {
    let (command_tx, commands) = unbounded_channel();
    let (input_tx, inputs) = unbounded_channel();
    let handle = RuntimeHandle {
        commands: command_tx.clone(),
    };
    let parts = RuntimeParts {
        commands,
        command_tx,
        inputs,
        input_tx,
        import_store: ImportStore::default(),
        blacklist_threshold,
        auto_poll,
    };
    let key = RuntimeKey {
        parts: Arc::new(Mutex::new(Some(parts))),
    };
    (handle, key)
}

pub fn runtime_stream(
    key: &RuntimeKey,
) -> impl Stream<Item = Message> + Send + use<> {
    let parts = key.parts.lock().unwrap().take();
    iced::stream::channel(64, async move |mut output| {
        let Some(parts) = parts else {
            future::pending::<()>().await;
            return;
        };
        run_runtime(parts, &mut output).await;
    })
}

#[derive(Debug, Default, Clone)]
struct RankedResults {
    scrapbook_best: Vec<AttackTarget>,
    underworld_best: Vec<CharacterInfo>,
}

struct Runtime {
    commands: UnboundedReceiver<Command>,
    command_tx: UnboundedSender<Command>,
    inputs: UnboundedReceiver<RuntimeInput>,
    input_tx: UnboundedSender<RuntimeInput>,
    import_store: ImportStore,
    blacklist_threshold: usize,
    auto_poll: bool,
    accounts: HashMap<AccountIdent, UnboundedSender<AccountCommand>>,
    account_servers: HashMap<AccountIdent, ServerID>,
    criteria: HashMap<AccountIdent, AccountCriteria>,
    hof: HashMap<ServerID, SharedHof>,
    invalid: HashMap<ServerID, HashSet<String>>,
    ranked: HashMap<AccountIdent, RankedResults>,
    crawlers: HashMap<ServerID, UnboundedSender<CrawlCommand>>,
    crawl_threads: HashMap<ServerID, usize>,
    dirty: HashSet<AccountIdent>,
    last_ranked: HashMap<AccountIdent, Instant>,
}

impl Runtime {
    fn new(parts: RuntimeParts) -> Self {
        Self {
            commands: parts.commands,
            command_tx: parts.command_tx,
            inputs: parts.inputs,
            input_tx: parts.input_tx,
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
    ) -> Option<Message> {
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
        let empty_hof = HofIndex::default();
        let shared_hof = self.hof.get(&server).cloned();
        let hof_guard = shared_hof.as_ref().map(|hof| hof.read().unwrap());
        {
            let hof: &HofIndex = match &hof_guard {
                Some(guard) => guard,
                None => &empty_hof,
            };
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
        drop(hof_guard);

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
            let _ = crawler.send(CrawlCommand::EnqueueAccounts(to_add));
        }

        if (has_old || hof_is_empty)
            && threads == 0
            && let Some(crawler) = self.crawlers.get(&server)
        {
            let _ = crawler.send(CrawlCommand::SetThreads(1));
            self.crawl_threads.insert(server, 1);
            return Some(Message::Crawling(CrawlingMessage::ThreadsChanged {
                server,
                threads: 1,
            }));
        }
        None
    }

    fn rank_accounts_on_server(
        &mut self,
        server: ServerID,
        force: bool,
    ) -> Vec<Message> {
        let ids = self.accounts_on_server(server);
        let mut messages = Vec::new();
        for ident in ids {
            if let Some(msg) = self.rank_account(ident, force) {
                messages.push(msg);
            }
        }
        messages
    }

    fn copy_battle_order(&mut self, ident: AccountIdent) -> Option<String> {
        let criteria = self.criteria.get(&ident)?.clone();
        let shared_hof = self.hof.get(&criteria.server_id)?.clone();
        let hof_guard = shared_hof.read().unwrap();
        let hof = &*hof_guard;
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

    fn handle_command(
        &mut self,
        command: Command,
        messages: &mut Vec<Message>,
    ) {
        match command {
            Command::LoginRegular {
                ident,
                server_id,
                server_url,
                username,
                name,
                pw_hash,
                remember,
                char_config,
            } => {
                let commands = self.command_tx.clone();
                let inputs = self.input_tx.clone();
                let auth = PlayerAuth::Normal(pw_hash.clone());
                tokio::spawn(auth::finish_login(
                    commands,
                    inputs,
                    ident,
                    server_id,
                    server_url,
                    username,
                    name,
                    Some(pw_hash),
                    None,
                    auth,
                    remember,
                    char_config,
                ));
            }
            Command::LoginSf {
                name,
                pwhash,
                remember,
                auto_login,
            } => {
                auth::spawn_sf_login(
                    name,
                    pwhash,
                    remember,
                    auto_login,
                    self.import_store.clone(),
                    self.input_tx.clone(),
                );
            }
            Command::LoginImported {
                import_id,
                ident,
                server_id,
                server_url,
                name,
                char_config,
            } => {
                let Some(session) = self.import_store.take(import_id) else {
                    messages.push(Message::Login(
                        LoginMessage::LoggininFailure {
                            ident,
                            error: "imported session missing".to_string(),
                        },
                    ));
                    return;
                };
                let username = session.username().to_string();
                let commands = self.command_tx.clone();
                let inputs = self.input_tx.clone();
                tokio::spawn(auth::finish_login(
                    commands,
                    inputs,
                    ident,
                    server_id,
                    server_url,
                    username,
                    name,
                    None,
                    Some(session),
                    PlayerAuth::SSO,
                    false,
                    char_config,
                ));
            }
            Command::AddAccount(init) => {
                let mut init = *init;
                let ident = init.ident;
                init.auto_poll = self.auto_poll;
                init.crawl_active = self.crawlers.contains_key(&init.server_id);
                let (tx, rx) = unbounded_channel();
                self.accounts.insert(ident, tx);
                self.account_servers.insert(ident, init.server_id);
                tokio::spawn(run_account(init, rx, self.input_tx.clone()));
            }
            Command::RemoveAccount(ident) => {
                if let Some(tx) = self.accounts.remove(&ident) {
                    let _ = tx.send(AccountCommand::Logout);
                }
                self.account_servers.remove(&ident);
                self.criteria.remove(&ident);
                self.ranked.remove(&ident);
                self.dirty.remove(&ident);
                self.last_ranked.remove(&ident);
            }
            Command::Account { ident, command } => {
                self.send_account(ident, command);
            }
            Command::CopyBattleOrder(ident) => {
                if let Some(text) = self.copy_battle_order(ident) {
                    messages.push(Message::Account(
                        AccountMessage::ClipboardText(text),
                    ));
                }
            }
            Command::CopyBestLures(ident) => {
                if let Some(text) = self.copy_best_lures(ident) {
                    messages.push(Message::Account(
                        AccountMessage::ClipboardText(text),
                    ));
                }
            }
            Command::RefreshRanking(ident) => {
                if let Some(msg) = self.rank_account(ident, true) {
                    messages.push(msg);
                }
            }
            Command::StartCrawler {
                server_id,
                job,
                connection,
                base_name,
                threads,
            } => {
                let job = *job;
                let invalid: HashSet<String> =
                    job.que.invalid_accounts.iter().cloned().collect();
                let shared_hof = job.hof.clone();
                let crawler = crawler::spawn_crawler(
                    server_id,
                    job,
                    connection,
                    base_name,
                    threads,
                    self.input_tx.clone(),
                );
                self.crawlers.insert(server_id, crawler);
                self.hof.insert(server_id, shared_hof);
                self.crawl_threads.insert(server_id, threads);
                self.invalid.insert(server_id, invalid);
                self.emit_accounts_on_server(server_id, || {
                    AccountCommand::SetCrawlActive(true)
                });
                messages.extend(self.rank_accounts_on_server(server_id, true));
            }
            Command::Crawl { server, command } => {
                if let CrawlCommand::SetThreads(threads) = &command {
                    self.crawl_threads.insert(server, *threads);
                }
                if let Some(crawler) = self.crawlers.get(&server) {
                    let _ = crawler.send(command);
                }
            }
            Command::SetAutoPoll(enabled) => {
                self.auto_poll = enabled;
                for ident in self.accounts.keys().copied().collect::<Vec<_>>() {
                    self.send_account(
                        ident,
                        AccountCommand::SetAutoPoll(enabled),
                    );
                }
            }
            Command::SetBlacklistThreshold(threshold) => {
                self.blacklist_threshold = threshold;
                for ident in self.accounts.keys().copied().collect::<Vec<_>>() {
                    self.dirty.insert(ident);
                }
            }
            Command::SetPreferenceByName {
                server,
                name,
                auto_battle,
                auto_lure,
            } => {
                let target = self.criteria.iter().find_map(|(ident, c)| {
                    (c.server_id == server
                        && c.name.trim().eq_ignore_ascii_case(name.trim()))
                    .then_some(*ident)
                });
                if let Some(ident) = target {
                    if let Some(state) = auto_battle {
                        self.send_account(
                            ident,
                            AccountCommand::SetAutoBattle(state),
                        );
                    }
                    if let Some(state) = auto_lure {
                        self.send_account(
                            ident,
                            AccountCommand::SetAutoLure(state),
                        );
                    }
                }
            }
        }
    }

    fn handle_input(
        &mut self,
        input: RuntimeInput,
        messages: &mut Vec<Message>,
    ) {
        match input {
            RuntimeInput::Snapshot(snapshot) => {
                let snapshot = *snapshot;
                if self.accounts.contains_key(&snapshot.ident) {
                    messages.push(Message::Account(AccountMessage::Snapshot(
                        Box::new(snapshot),
                    )));
                }
            }
            RuntimeInput::Criteria(criteria) => {
                let ident = criteria.ident;
                let server = criteria.server_id;
                if self.accounts.contains_key(&ident) {
                    self.criteria.insert(ident, criteria);
                    if self.crawlers.contains_key(&server) {
                        self.send_account(
                            ident,
                            AccountCommand::SetCrawlActive(true),
                        );
                    }
                    if let Some(msg) = self.rank_account(ident, false) {
                        messages.push(msg);
                    }
                }
            }
            RuntimeInput::PreferenceChanged {
                ident,
                auto_battle,
                auto_lure,
            } => {
                if self.accounts.contains_key(&ident) {
                    messages.push(Message::Account(
                        AccountMessage::PreferenceChanged {
                            ident,
                            auto_battle,
                            auto_lure,
                        },
                    ));
                }
            }
            RuntimeInput::SessionReleased { session } => {
                let entry = self.import_store.push(*session);
                messages.push(Message::Login(LoginMessage::ImportEntryAdded(
                    entry,
                )));
            }
            RuntimeInput::Crawl(event) => match event {
                CrawlEvent::HofBatch {
                    server,
                    invalid_accounts,
                    finished,
                } => {
                    self.invalid
                        .insert(server, invalid_accounts.into_iter().collect());
                    let ids = self.accounts_on_server(server);
                    for ident in ids {
                        if let Some(msg) = self.rank_account(ident, finished) {
                            messages.push(msg);
                        }
                    }
                }
                CrawlEvent::HofReset {
                    server,
                    invalid_accounts,
                } => {
                    self.invalid
                        .insert(server, invalid_accounts.into_iter().collect());
                    messages.extend(self.rank_accounts_on_server(server, true));
                }
                CrawlEvent::Failed { server, error } => {
                    self.crawlers.remove(&server);
                    self.crawl_threads.remove(&server);
                    self.hof.remove(&server);
                    self.invalid.remove(&server);
                    self.emit_accounts_on_server(server, || {
                        AccountCommand::SetCrawlActive(false)
                    });
                    messages.push(Message::Crawling(
                        CrawlingMessage::CrawlFailed { server, error },
                    ));
                }
                CrawlEvent::BackupDone { server, error } => {
                    messages.push(Message::Crawling(
                        CrawlingMessage::BackupRes { server, error },
                    ));
                }
            },
            RuntimeInput::Ui(message) => messages.push(message),
        }
    }
}

async fn run_runtime<S>(parts: RuntimeParts, output: &mut S)
where
    S: iced::futures::Sink<Message> + Unpin,
{
    let mut runtime = Runtime::new(parts);
    auth::spawn_sso_providers(
        runtime.import_store.clone(),
        runtime.input_tx.clone(),
    );
    let mut rank_tick = interval(Duration::from_millis(250));
    rank_tick.set_missed_tick_behavior(MissedTickBehavior::Delay);

    loop {
        let mut messages = Vec::new();
        tokio::select! {
            command = runtime.commands.recv() => {
                let Some(command) = command else {
                    break;
                };
                runtime.handle_command(command, &mut messages);
            }
            input = runtime.inputs.recv() => {
                let Some(input) = input else {
                    break;
                };
                runtime.handle_input(input, &mut messages);
            }
            _ = rank_tick.tick() => {
                let due: Vec<_> = runtime
                    .dirty
                    .iter()
                    .copied()
                    .filter(|ident| {
                        runtime
                            .last_ranked
                            .get(ident)
                            .is_none_or(|time| {
                                time.elapsed() >= Duration::from_millis(500)
                            })
                    })
                    .collect();
                for ident in due {
                    runtime.dirty.remove(&ident);
                    if let Some(msg) = runtime.rank_account(ident, true) {
                        messages.push(msg);
                    }
                }
            }
        }

        for message in messages {
            if output.send(message).await.is_err() {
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
        domain::{
            hof::{CharacterInfo, shared_hof},
            ranking::AttackTarget,
        },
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

    fn test_runtime(threshold: usize) -> Runtime {
        let (command_tx, commands) = unbounded_channel();
        let (input_tx, inputs) = unbounded_channel();
        Runtime::new(RuntimeParts {
            commands,
            command_tx,
            inputs,
            input_tx,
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
        let mut runtime = test_runtime(2);
        let (tx, mut rx) = unbounded_channel();
        runtime.accounts.insert(account, tx);
        runtime.account_servers.insert(account, server);
        runtime.criteria.insert(account, criteria(account, server));
        let mut hof = HofIndex::default();
        hof.insert(character(1, "best", 100, &[1, 2], false));
        hof.insert(character(2, "invalid", 110, &[1, 2, 3, 4], false));
        hof.insert(character(3, "too-high", 200, &[1, 2, 3, 4], false));
        runtime.hof.insert(server, shared_hof(hof));
        runtime
            .invalid
            .insert(server, ["invalid".to_string()].into_iter().collect());

        let msg = runtime.rank_account(account, true);
        assert!(msg.is_none());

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
        assert!(runtime.ranked.contains_key(&account));
    }

    #[test]
    fn copy_battle_order_and_best_lures_format_ranked_results() {
        let server = ServerID(8);
        let account = ident(server, 1);
        let mut runtime = test_runtime(2);
        let (tx, _rx) = unbounded_channel();
        runtime.accounts.insert(account, tx);
        runtime.account_servers.insert(account, server);
        let mut crit = criteria(account, server);
        crit.underworld_max_level = Some(250);
        runtime.criteria.insert(account, crit);
        let mut hof = HofIndex::default();
        hof.insert(character(1, "best", 100, &[1, 2], true));
        runtime.hof.insert(server, shared_hof(hof.clone()));
        runtime.invalid.insert(server, HashSet::new());
        let best_info = hof.player_info.get(&1).unwrap().clone();
        runtime.ranked.insert(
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

        let order = runtime.copy_battle_order(account).unwrap();
        assert!(order.starts_with("best"));
        let lures = runtime.copy_best_lures(account).unwrap();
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
