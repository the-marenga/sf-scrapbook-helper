use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Write as _;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use iced::futures::{SinkExt, Stream, future};
use sf_api::gamestate::unlockables::EquipmentIdent;
use sf_api::session::{PWHash, ServerConnection, Session};
use sf_api::sso::SSOProvider;
use tokio::sync::mpsc::{
    UnboundedReceiver, UnboundedSender, unbounded_channel,
};
use tokio::task::spawn_blocking;
use tokio::time::{MissedTickBehavior, interval};

use super::account::*;
use super::auth;
use super::crawler::{self, CrawlCommand, CrawlEvent};
use crate::core::crawl_queue::CrawlJobState;
use crate::core::hof::{HofIndex, SharedHof};
use crate::core::ranking::{PlayerCounts, calc_per_player_count, find_best};
use crate::core::simulation::{SimJob, SimKey, SimPriority, simulate_winrate};
use crate::features::account::AccountMessage;
use crate::features::crawling::CrawlingMessage;
use crate::features::login::LoginMessage;
use crate::model::player::{AccountInfo, PlayerAuth};
use crate::persist::config::{CharacterConfig, SFCharIdent};
use crate::*;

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
        sessions
            .into_iter()
            .map(|session| self.push(session))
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
        attempt: Option<AttemptID>,
    },
    LoginSf {
        name: String,
        pwhash: PWHash,
        remember: bool,
        auto_login: bool,
        attempt: Option<AttemptID>,
    },
    RetrySso {
        provider: SSOProvider,
    },
    LoginImported {
        import_id: ImportID,
        ident: AccountIdent,
        server_id: ServerID,
        server_url: String,
        name: String,
        char_config: CharacterConfig,
        attempt: Option<AttemptID>,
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
    },
    Crawl {
        server: ServerID,
        command: CrawlCommand,
    },
    SetAutoPoll(bool),
    SetSimulationIterations(u32),
    SetFocusedAccount(Option<AccountIdent>),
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
    SimulationRequest(SimJob),
    SimulationDone {
        ident: AccountIdent,
        request_id: u64,
        target_uid: u32,
        key: SimKey,
        winrate: u8,
    },
    Crawl(CrawlEvent),
    Ranked(RankedUpdate),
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

#[derive(Clone)]
pub struct RuntimeKey {
    runtime: Arc<Mutex<Option<Runtime>>>,
}

impl PartialEq for RuntimeKey {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for RuntimeKey {}

impl Hash for RuntimeKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        0x5f3759df_u32.hash(state);
    }
}

pub fn start_runtime(
    blacklist_threshold: usize,
    auto_poll: bool,
    simulation_iterations: u32,
) -> (RuntimeHandle, RuntimeKey) {
    let (handle, runtime) =
        Runtime::spawn(blacklist_threshold, auto_poll, simulation_iterations);
    let key = RuntimeKey {
        runtime: Arc::new(Mutex::new(Some(runtime))),
    };
    (handle, key)
}

pub fn runtime_stream(
    key: &RuntimeKey,
) -> impl Stream<Item = Message> + Send + use<> {
    let runtime = key.runtime.lock().unwrap().take();
    iced::stream::channel(64, async move |mut output| {
        let Some(runtime) = runtime else {
            future::pending::<()>().await;
            return;
        };
        run_runtime(runtime, &mut output).await;
    })
}

#[derive(Debug, Default, Clone)]
pub(super) struct RankedResults {
    pub(super) scrapbook_best: Vec<AttackTarget>,
    pub(super) underworld_best: Vec<CharacterInfo>,
}

pub(super) struct RankedUpdate {
    ident: AccountIdent,
    server: ServerID,
    seq: u64,
    results: RankedResults,
    to_add: Vec<String>,
    has_old: bool,
    hof_is_empty: bool,
}

fn compute_ranked(
    ident: AccountIdent,
    server: ServerID,
    criteria: &AccountCriteria,
    shared_hof: Option<SharedHof>,
    invalid_names: HashSet<String>,
    blacklist_threshold: usize,
    seq: u64,
) -> RankedUpdate {
    let invalid: HashSet<&str> =
        invalid_names.iter().map(String::as_str).collect();

    let mut results = RankedResults::default();
    let mut to_add: Vec<String> = Vec::new();
    let mut has_old = false;
    let hof_is_empty;
    let empty_hof = HofIndex::default();
    {
        let hof_guard = shared_hof.as_ref().map(|hof| hof.read().unwrap());
        let hof = hof_guard.as_deref().unwrap_or(&empty_hof);
        let mut mark_old = |name: &str, old: bool| {
            if old && !to_add.iter().any(|n| n.as_str() == name) {
                has_old = true;
                to_add.push(name.to_string());
            }
        };
        if let Some(scrapbook) = &criteria.scrapbook {
            let counts = calc_per_player_count(
                hof, &scrapbook.items, scrapbook.max_level,
                scrapbook.max_attributes, &scrapbook.blacklist,
                blacklist_threshold,
            );
            let mut best = find_best(&counts, &hof.player_info, 50, &invalid);
            best.sort_by(|a, b| {
                b.missing
                    .cmp(&a.missing)
                    .then(a.info.stats.cmp(&b.info.stats))
                    .then(a.info.level.cmp(&b.info.level))
            });
            for target in &best {
                mark_old(&target.info.name, target.is_old());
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
                    mark_old(&info.name, info.is_old());
                    best.push(info.clone());
                }
            }
            results.underworld_best = best;
        }

        hof_is_empty = hof.player_info.is_empty();
    }

    RankedUpdate {
        ident,
        server,
        seq,
        results,
        to_add,
        has_old,
        hof_is_empty,
    }
}

const BATTLE_ORDER_PRUNE_INTERVAL: usize = 8;
const BUCKET_ORDER_MAX_UID: u32 = 8_000_000;

struct BattleOrderBuckets {
    buckets: [Vec<u32>; 11],
    positions: Vec<u32>,
}

impl BattleOrderBuckets {
    fn new(
        per_player_counts: &PlayerCounts,
        hof: &HofIndex,
        invalid: &HashSet<&str>,
    ) -> Option<Self> {
        if !hof.player_info.is_dense() {
            return None;
        }
        let max_uid = hof.player_info.max_uid()?;
        if max_uid > BUCKET_ORDER_MAX_UID {
            return None;
        }
        let mut buckets: [Vec<u32>; 11] = std::array::from_fn(|_| Vec::new());
        let mut positions = vec![u32::MAX; max_uid as usize + 1];
        for uid in 0..=max_uid {
            let Some(count) = per_player_counts.get(&uid) else {
                continue;
            };
            let Some(info) = hof.player_info.get(&uid) else {
                continue;
            };
            if invalid.contains(info.name.as_str()) {
                continue;
            }
            let bucket = (*count).min(10) as usize;
            if bucket == 0 {
                continue;
            }
            positions[uid as usize] = buckets[bucket].len() as u32;
            buckets[bucket].push(uid);
        }
        Some(Self { buckets, positions })
    }

    fn highest(&self) -> Option<u32> {
        for bucket in (1..=10).rev() {
            if let Some(&uid) = self.buckets[bucket].last() {
                return Some(uid);
            }
        }
        None
    }

    fn on_decrement(&mut self, uid: u32, old_count: u32, new_count: u32) {
        let old_bucket = old_count.min(10) as usize;
        let new_bucket = new_count.min(10) as usize;
        if old_bucket == new_bucket {
            return;
        }
        let idx = uid as usize;
        let pos = self.positions[idx];
        if pos == u32::MAX {
            return;
        }
        let list = &mut self.buckets[old_bucket];
        let removed_pos = pos as usize;
        let Some(last) = list.pop() else {
            return;
        };
        if removed_pos < list.len() {
            list[removed_pos] = last;
            self.positions[last as usize] = pos;
        }
        self.positions[idx] = u32::MAX;
        if new_bucket > 0 {
            let list = &mut self.buckets[new_bucket];
            self.positions[idx] = list.len() as u32;
            list.push(uid);
        }
    }
}

fn apply_battle_target(
    info: &CharacterInfo,
    hof: &HofIndex,
    scrapbook: &mut HashSet<EquipmentIdent>,
    per_player_counts: &mut PlayerCounts,
    mut buckets: Option<&mut BattleOrderBuckets>,
) {
    for eq in info.equipment.iter().filter(|eq| !scrapbook.contains(*eq)) {
        let Some(players) = hof.equipment.get(eq) else {
            continue;
        };
        for &player in players {
            let Some(old_count) = per_player_counts.get(&player).copied()
            else {
                continue;
            };
            per_player_counts.decrement(player);
            if let Some(buckets) = buckets.as_deref_mut() {
                buckets.on_decrement(
                    player,
                    old_count,
                    old_count.saturating_sub(1),
                );
            }
        }
    }
    scrapbook.extend(info.equipment.iter().copied());
}

fn compute_battle_order(
    criteria: AccountCriteria,
    shared_hof: SharedHof,
    invalid_names: HashSet<String>,
    best: Option<AttackTarget>,
    blacklist_threshold: usize,
) -> Option<String> {
    let hof_guard = shared_hof.read().unwrap();
    let hof = &*hof_guard;
    let invalid: HashSet<&str> =
        invalid_names.iter().map(String::as_str).collect();
    let scrapbook_criteria = criteria.scrapbook.as_ref()?;
    let mut scrapbook = scrapbook_criteria.items.clone();
    let mut per_player_counts = calc_per_player_count(
        hof, &scrapbook, scrapbook_criteria.max_level,
        scrapbook_criteria.max_attributes, &scrapbook_criteria.blacklist,
        blacklist_threshold,
    );
    let mut target_list = Vec::new();
    let mut buckets =
        BattleOrderBuckets::new(&per_player_counts, hof, &invalid);

    if let Some(mut buckets) = buckets.take() {
        let Some(first) = best else {
            return Some(String::new());
        };
        if first.missing == 0 {
            return Some(String::new());
        }
        let mut loop_count = 1;
        apply_battle_target(
            &first.info,
            hof,
            &mut scrapbook,
            &mut per_player_counts,
            Some(&mut buckets),
        );
        target_list.push(first.info.name);

        while loop_count <= 300 {
            let Some(uid) = buckets.highest() else {
                break;
            };
            let Some(info) = hof.player_info.get(&uid) else {
                break;
            };
            apply_battle_target(
                info,
                hof,
                &mut scrapbook,
                &mut per_player_counts,
                Some(&mut buckets),
            );
            target_list.push(info.name.clone());
            loop_count += 1;
        }
    } else {
        let mut best = best;
        let mut loop_count = 0;
        while let Some(target) = best {
            if loop_count > 300 || target.missing == 0 {
                break;
            }
            loop_count += 1;
            apply_battle_target(
                &target.info, hof, &mut scrapbook, &mut per_player_counts, None,
            );
            target_list.push(target.info.name);
            if loop_count % BATTLE_ORDER_PRUNE_INTERVAL == 0 {
                per_player_counts.prune_zero();
            }
            best = find_best(&per_player_counts, &hof.player_info, 1, &invalid)
                .into_iter()
                .next();
        }
    }
    Some(target_list.join("/"))
}

struct Runtime {
    commands: UnboundedReceiver<Command>,
    command_tx: UnboundedSender<Command>,
    inputs: UnboundedReceiver<RuntimeInput>,
    input_tx: UnboundedSender<RuntimeInput>,
    import_store: ImportStore,
    blacklist_threshold: usize,
    auto_poll: bool,
    simulation_iterations: u32,
    focused_account: Option<AccountIdent>,
    simulation_high: VecDeque<SimJob>,
    simulation_low: VecDeque<SimJob>,
    simulation_active: usize,
    accounts: HashMap<AccountIdent, UnboundedSender<AccountCommand>>,
    account_servers: HashMap<AccountIdent, ServerID>,
    criteria: HashMap<AccountIdent, AccountCriteria>,
    hof: HashMap<ServerID, SharedHof>,
    invalid: HashMap<ServerID, HashSet<String>>,
    ranked: HashMap<AccountIdent, RankedResults>,
    crawlers: HashMap<ServerID, UnboundedSender<CrawlCommand>>,
    crawl_active: HashMap<ServerID, bool>,
    dirty: HashSet<AccountIdent>,
    last_ranked: HashMap<AccountIdent, Instant>,
    in_flight: HashSet<AccountIdent>,
    rank_seq: HashMap<AccountIdent, u64>,
}

impl Runtime {
    fn spawn(
        blacklist_threshold: usize,
        auto_poll: bool,
        simulation_iterations: u32,
    ) -> (RuntimeHandle, Runtime) {
        let (command_tx, commands) = unbounded_channel();
        let (input_tx, inputs) = unbounded_channel();
        let handle = RuntimeHandle {
            commands: command_tx.clone(),
        };
        let runtime = Self {
            commands,
            command_tx,
            inputs,
            input_tx,
            import_store: ImportStore::default(),
            blacklist_threshold,
            auto_poll,
            simulation_iterations,
            focused_account: None,
            simulation_high: VecDeque::new(),
            simulation_low: VecDeque::new(),
            simulation_active: 0,
            accounts: HashMap::new(),
            account_servers: HashMap::new(),
            criteria: HashMap::new(),
            hof: HashMap::new(),
            invalid: HashMap::new(),
            ranked: HashMap::new(),
            crawlers: HashMap::new(),
            crawl_active: HashMap::new(),
            dirty: HashSet::new(),
            last_ranked: HashMap::new(),
            in_flight: HashSet::new(),
            rank_seq: HashMap::new(),
        };
        (handle, runtime)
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

    fn invalidate_rank(&mut self, ident: AccountIdent) {
        *self.rank_seq.entry(ident).or_insert(0) += 1;
        if self.in_flight.contains(&ident) {
            self.dirty.insert(ident);
        }
    }

    fn ranked_recently(&self, ident: &AccountIdent) -> bool {
        self.last_ranked
            .get(ident)
            .is_some_and(|time| time.elapsed() < Duration::from_millis(500))
    }

    fn rank_account(&mut self, ident: AccountIdent, force: bool) {
        if self.in_flight.contains(&ident) {
            self.dirty.insert(ident);
            if force {
                *self.rank_seq.entry(ident).or_insert(0) += 1;
            }
            return;
        }
        if !force && self.ranked_recently(&ident) {
            self.dirty.insert(ident);
            return;
        }
        let Some(criteria) = self.criteria.get(&ident).cloned() else {
            return;
        };
        let server = criteria.server_id;
        let shared_hof = self.hof.get(&server).cloned();
        let invalid_names =
            self.invalid.get(&server).cloned().unwrap_or_default();
        let seq = {
            let entry = self.rank_seq.entry(ident).or_insert(0);
            *entry += 1;
            *entry
        };
        self.in_flight.insert(ident);
        self.dirty.remove(&ident);
        let input_tx = self.input_tx.clone();
        let blacklist_threshold = self.blacklist_threshold;
        spawn_blocking(move || {
            let update = compute_ranked(
                ident, server, &criteria, shared_hof, invalid_names,
                blacklist_threshold, seq,
            );
            let _ = input_tx.send(RuntimeInput::Ranked(update));
        });
    }

    fn rank_accounts_on_server(&mut self, server: ServerID, force: bool) {
        for ident in self.accounts_on_server(server) {
            self.rank_account(ident, force);
        }
    }

    fn dispatch_simulations(&mut self) {
        const MAX_SIMULATION_WORKERS: usize = 2;
        while self.simulation_active < MAX_SIMULATION_WORKERS {
            let job = self
                .simulation_high
                .pop_front()
                .or_else(|| self.simulation_low.pop_front());
            let Some(job) = job else {
                break;
            };
            if !self.accounts.contains_key(&job.ident) {
                continue;
            }
            self.simulation_active += 1;
            let input_tx = self.input_tx.clone();
            tokio::task::spawn_blocking(move || {
                let winrate =
                    simulate_winrate(&job.own, &job.target, job.key.iterations);
                let _ = input_tx.send(RuntimeInput::SimulationDone {
                    ident: job.ident,
                    request_id: job.request_id,
                    target_uid: job.target_uid,
                    key: job.key,
                    winrate,
                });
            });
        }
    }

    fn apply_ranked(&mut self, update: RankedUpdate) {
        let RankedUpdate {
            ident,
            server,
            seq,
            results,
            to_add,
            has_old,
            hof_is_empty,
        } = update;
        self.in_flight.remove(&ident);
        let current_seq = self.rank_seq.get(&ident).copied().unwrap_or(0);
        if seq != current_seq || !self.accounts.contains_key(&ident) {
            if self.accounts.contains_key(&ident) {
                self.dirty.insert(ident);
            }
            return;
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
            let _ = crawler.send(CrawlCommand::EnqueueAccounts(to_add));
        }

        let active = self.crawl_active.get(&server).copied().unwrap_or(false);
        if (has_old || hof_is_empty)
            && !active
            && let Some(crawler) = self.crawlers.get(&server)
        {
            let _ = crawler.send(CrawlCommand::SetActive(true));
            self.crawl_active.insert(server, true);
        }
    }

    fn copy_battle_order(&self, ident: AccountIdent) {
        let Some(criteria) = self.criteria.get(&ident).cloned() else {
            return;
        };
        let server = criteria.server_id;
        let Some(shared_hof) = self.hof.get(&server).cloned() else {
            return;
        };
        let invalid_names =
            self.invalid.get(&server).cloned().unwrap_or_default();
        let best = self
            .ranked
            .get(&ident)
            .and_then(|ranked| ranked.scrapbook_best.first().cloned());
        let input_tx = self.input_tx.clone();
        let blacklist_threshold = self.blacklist_threshold;
        spawn_blocking(move || {
            if let Some(text) = compute_battle_order(
                criteria, shared_hof, invalid_names, best, blacklist_threshold,
            ) {
                let _ = input_tx.send(RuntimeInput::Ui(Message::Account(
                    AccountMessage::ClipboardText(text),
                )));
            }
        });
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

    fn set_crawl_active_on_server(&self, server: ServerID, active: bool) {
        for ident in self.accounts_on_server(server) {
            self.send_account(ident, AccountCommand::SetCrawlActive(active));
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
                attempt,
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
                    attempt,
                ));
            }
            Command::LoginSf {
                name,
                pwhash,
                remember,
                auto_login,
                attempt,
            } => auth::spawn_sf_login(
                name,
                pwhash,
                remember,
                auto_login,
                attempt,
                self.import_store.clone(),
                self.input_tx.clone(),
            ),
            Command::RetrySso { provider } => auth::spawn_sso_provider(
                provider,
                self.import_store.clone(),
                self.input_tx.clone(),
            ),
            Command::LoginImported {
                import_id,
                ident,
                server_id,
                server_url,
                name,
                char_config,
                attempt,
            } => {
                let Some(session) = self.import_store.take(import_id) else {
                    messages.push(Message::Login(
                        LoginMessage::LoggininFailure {
                            ident,
                            error: "imported session missing".to_string(),
                            attempt,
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
                    attempt,
                ));
            }
            Command::AddAccount(init) => {
                let mut init = *init;
                let ident = init.ident;
                init.auto_poll = self.auto_poll;
                init.simulation_iterations = self.simulation_iterations;
                init.crawl_active = self.crawlers.contains_key(&init.server_id);
                let (tx, rx) = unbounded_channel();
                self.accounts.insert(ident, tx);
                self.account_servers.insert(ident, init.server_id);
                tokio::spawn(run_account(init, rx, self.input_tx.clone()));
                if self.focused_account == Some(ident) {
                    self.send_account(
                        ident,
                        AccountCommand::SetSimulationFocus(true),
                    );
                }
            }
            Command::RemoveAccount(ident) => {
                if self.focused_account == Some(ident) {
                    self.focused_account = None;
                }
                self.simulation_high.retain(|job| job.ident != ident);
                self.simulation_low.retain(|job| job.ident != ident);
                if let Some(tx) = self.accounts.remove(&ident) {
                    let _ = tx.send(AccountCommand::Logout);
                }
                self.account_servers.remove(&ident);
                self.criteria.remove(&ident);
                self.ranked.remove(&ident);
                self.dirty.remove(&ident);
                self.last_ranked.remove(&ident);
                self.in_flight.remove(&ident);
                self.rank_seq.remove(&ident);
            }
            Command::Account { ident, command } => {
                self.send_account(ident, command)
            }
            Command::CopyBattleOrder(ident) => self.copy_battle_order(ident),
            Command::CopyBestLures(ident) => {
                if let Some(text) = self.copy_best_lures(ident) {
                    messages.push(Message::Account(
                        AccountMessage::ClipboardText(text),
                    ));
                }
            }
            Command::RefreshRanking(ident) => self.rank_account(ident, true),
            Command::StartCrawler {
                server_id,
                job,
                connection,
                base_name,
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
                    self.input_tx.clone(),
                );
                self.crawlers.insert(server_id, crawler);
                self.hof.insert(server_id, shared_hof);
                self.crawl_active.insert(server_id, true);
                self.invalid.insert(server_id, invalid);
                self.set_crawl_active_on_server(server_id, true);
                for ident in self.accounts_on_server(server_id) {
                    self.invalidate_rank(ident);
                }
                self.rank_accounts_on_server(server_id, true);
            }
            Command::Crawl { server, command } => {
                if let CrawlCommand::SetActive(active) = &command {
                    self.crawl_active.insert(server, *active);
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
            Command::SetSimulationIterations(iterations) => {
                self.simulation_iterations = iterations;
                self.simulation_high.clear();
                self.simulation_low.clear();
                for ident in self.accounts.keys().copied().collect::<Vec<_>>() {
                    self.send_account(
                        ident,
                        AccountCommand::SetSimulationIterations(iterations),
                    );
                }
            }
            Command::SetFocusedAccount(focused) => {
                if self.focused_account == focused {
                    return;
                }
                let previous =
                    std::mem::replace(&mut self.focused_account, focused);
                self.simulation_high.clear();
                if let Some(previous) = previous {
                    self.send_account(
                        previous,
                        AccountCommand::SetSimulationFocus(false),
                    );
                }
                if let Some(focused) = focused {
                    self.send_account(
                        focused,
                        AccountCommand::SetSimulationFocus(true),
                    );
                }
            }
            Command::SetBlacklistThreshold(threshold) => {
                self.blacklist_threshold = threshold;
                for ident in self.accounts.keys().copied().collect::<Vec<_>>() {
                    self.dirty.insert(ident);
                    self.invalidate_rank(ident);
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
                    self.invalidate_rank(ident);
                    self.rank_account(ident, false);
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
            RuntimeInput::SimulationRequest(job) => {
                if !self.accounts.contains_key(&job.ident) {
                    return;
                }
                match job.priority {
                    SimPriority::Focused
                        if self.focused_account != Some(job.ident) => {}
                    SimPriority::Focused => self.simulation_high.push_back(job),
                    SimPriority::Background => {
                        self.simulation_low.push_back(job)
                    }
                }
            }
            RuntimeInput::SimulationDone {
                ident,
                request_id,
                target_uid,
                key,
                winrate,
            } => {
                self.simulation_active =
                    self.simulation_active.saturating_sub(1);
                if self.accounts.contains_key(&ident) {
                    self.send_account(
                        ident,
                        AccountCommand::SimulationResult {
                            request_id,
                            target_uid,
                            key,
                            winrate,
                        },
                    );
                }
            }
            RuntimeInput::Crawl(event) => match event {
                CrawlEvent::HofBatch {
                    server,
                    invalid_accounts,
                    finished,
                } => {
                    self.invalid
                        .insert(server, invalid_accounts.into_iter().collect());
                    for ident in self.accounts_on_server(server) {
                        self.rank_account(ident, finished);
                    }
                }
                CrawlEvent::HofReset {
                    server,
                    invalid_accounts,
                } => {
                    self.invalid
                        .insert(server, invalid_accounts.into_iter().collect());
                    for ident in self.accounts_on_server(server) {
                        self.invalidate_rank(ident);
                    }
                    self.rank_accounts_on_server(server, true);
                }
                CrawlEvent::Failed { server, error } => {
                    self.crawlers.remove(&server);
                    self.crawl_active.remove(&server);
                    self.hof.remove(&server);
                    self.invalid.remove(&server);
                    self.set_crawl_active_on_server(server, false);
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
            RuntimeInput::Ranked(update) => self.apply_ranked(update),
            RuntimeInput::Ui(message) => messages.push(message),
        }
    }
}

async fn run_runtime<S>(mut runtime: Runtime, output: &mut S)
where
    S: iced::futures::Sink<Message> + Unpin,
{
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
                        !runtime.in_flight.contains(ident)
                            && !runtime.ranked_recently(ident)
                    })
                    .collect();
                for ident in due {
                    runtime.dirty.remove(&ident);
                    runtime.rank_account(ident, true);
                }
            }
        }

        runtime.dispatch_simulations();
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
    use sf_api::gamestate::character::Class;
    use sf_api::gamestate::items::EquipmentSlot;
    use sf_api::gamestate::unlockables::EquipmentIdent;

    use super::*;
    use crate::AccountID;
    use crate::core::hof::{CharacterInfo, shared_hof};
    use crate::core::ranking::AttackTarget;
    use crate::runtime::account::ScrapbookCriteria;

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
            fighter: None,
        }
    }

    fn test_runtime(threshold: usize) -> Runtime {
        Runtime::spawn(threshold, false, 10_000).1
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
                blacklist: HashMap::new(),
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

    #[tokio::test]
    async fn rank_account_sends_ranked_best_and_uses_invalid_list() {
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

        runtime.rank_account(account, true);
        let input =
            tokio::time::timeout(Duration::from_secs(5), runtime.inputs.recv())
                .await
                .expect("rank timed out")
                .expect("rank result missing");
        runtime.handle_input(input, &mut Vec::new());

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

    #[tokio::test]
    async fn copy_battle_order_and_best_lures_format_ranked_results() {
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

        runtime.copy_battle_order(account);
        let input =
            tokio::time::timeout(Duration::from_secs(5), runtime.inputs.recv())
                .await
                .expect("copy timed out")
                .expect("copy result missing");
        let mut messages = Vec::new();
        runtime.handle_input(input, &mut messages);
        let order = match messages.into_iter().next().unwrap() {
            Message::Account(AccountMessage::ClipboardText(text)) => text,
            other => panic!("unexpected message: {other:?}"),
        };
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
    #[tokio::test]
    #[ignore = "manual benchmark; set ZHOF_BENCH or use zhof/f8sfgamenet.zhof3"]
    async fn bench_rank_real_hof() {
        let path = std::env::var("ZHOF_BENCH")
            .unwrap_or_else(|_| "zhof/f8sfgamenet.zhof3".to_string());
        let path = std::path::Path::new(&path);

        let start = Instant::now();
        let backup = crate::persist::backup::ZHofBackup::read_from(path)
            .await
            .expect("read backup");
        println!(
            "read_from: {:?} ({} characters, {})",
            start.elapsed(),
            backup.characters.len(),
            path.display()
        );

        let start = Instant::now();
        let job =
            crate::persist::backup::restore_backup(Some(Box::new(backup)), 0)
                .await;
        println!(
            "restore_backup (parse + HofIndex insert): {:?}",
            start.elapsed()
        );

        {
            let hof = job.hof.read().unwrap();
            let owner_entries: usize =
                hof.equipment.values().map(|s| s.len()).sum();
            println!(
                "hof: {} players, {} equipment keys, {} owner entries",
                hof.player_info.len(),
                hof.equipment.len(),
                owner_entries
            );
        }

        let server = ServerID(1);
        let account = ident(server, 1);
        let mut runtime = test_runtime(2);
        let (tx, _rx) = unbounded_channel();
        runtime.accounts.insert(account, tx);
        runtime.account_servers.insert(account, server);
        let mut crit = criteria(account, server);
        crit.scrapbook = Some(ScrapbookCriteria {
            items: HashSet::new(),
            max_level: 9999,
            max_attributes: 9_999_999,
            blacklist: HashMap::new(),
        });
        crit.underworld_max_level = None;
        runtime.criteria.insert(account, crit);
        runtime.hof.insert(server, job.hof.clone());

        let scrapbook_items = HashSet::new();
        let blacklist = HashMap::new();
        let invalid: HashSet<&str> = HashSet::new();
        for iter in 0..3 {
            let start = Instant::now();
            let counts = {
                let hof = job.hof.read().unwrap();
                calc_per_player_count(
                    &hof, &scrapbook_items, 9999, 9_999_999, &blacklist, 2,
                )
            };
            let calc_time = start.elapsed();
            let start = Instant::now();
            let best = {
                let hof = job.hof.read().unwrap();
                find_best(&counts, &hof.player_info, 50, &invalid)
            };
            println!(
                "iter {iter}: calc_per_player_count={calc_time:?}, \
                 find_best={:?} ({} counted, {} best)",
                start.elapsed(),
                counts.len(),
                best.len()
            );
        }

        let start = Instant::now();
        runtime.rank_account(account, true);
        let input = tokio::time::timeout(
            Duration::from_secs(30),
            runtime.inputs.recv(),
        )
        .await
        .expect("rank timed out")
        .expect("rank result missing");
        let mut messages = Vec::new();
        runtime.handle_input(input, &mut messages);
        println!("rank_account(force): {:?}", start.elapsed());

        let start = Instant::now();
        runtime.copy_battle_order(account);
        let input = tokio::time::timeout(
            Duration::from_secs(30),
            runtime.inputs.recv(),
        )
        .await
        .expect("copy timed out")
        .expect("copy result missing");
        let mut messages = Vec::new();
        runtime.handle_input(input, &mut messages);
        let order = match messages.into_iter().next().unwrap() {
            Message::Account(AccountMessage::ClipboardText(text)) => text,
            other => panic!("unexpected message: {other:?}"),
        };
        println!(
            "copy_battle_order: {:?} ({} entries, {} chars)",
            start.elapsed(),
            order.matches('/').count() + 1,
            order.len()
        );
    }
    #[tokio::test]
    #[ignore = "manual benchmark; set ZHOF_BENCH or use zhof/f8sfgamenet.zhof3"]
    async fn bench_update_real_hof() {
        let path = std::env::var("ZHOF_BENCH")
            .unwrap_or_else(|_| "zhof/f8sfgamenet.zhof3".to_string());
        let backup = crate::persist::backup::ZHofBackup::read_from(
            std::path::Path::new(&path),
        )
        .await
        .expect("read backup");
        let job =
            crate::persist::backup::restore_backup(Some(Box::new(backup)), 0)
                .await;
        let base = job.hof.read().unwrap().clone();

        let sample: Vec<CharacterInfo> = {
            let players: Vec<&CharacterInfo> = base
                .player_info
                .values()
                .filter(|character| !character.equipment.is_empty())
                .collect();
            let step = (players.len() / 20_000).max(1);
            players
                .into_iter()
                .step_by(step)
                .take(20_000)
                .map(CharacterInfo::clone)
                .collect()
        };
        println!(
            "{} sampled players from {path} for update benchmark",
            sample.len()
        );

        let scenarios: [(&str, fn(&CharacterInfo) -> CharacterInfo); 4] = [
            ("unchanged gear", CharacterInfo::clone),
            ("metadata only", |character| {
                let mut updated = character.clone();
                updated.stats = Some(updated.stats.unwrap_or_default() + 1);
                updated.fetch_date = Some(Utc::now().date_naive());
                updated
            }),
            ("single item swap", |character| {
                let mut updated = character.clone();
                if let Some(item) = updated.equipment.first_mut() {
                    item.color = item.color.wrapping_add(1);
                }
                updated
            }),
            ("full gear swap", |character| {
                let mut updated = character.clone();
                for item in &mut updated.equipment {
                    item.color = item.color.wrapping_add(1);
                }
                updated
            }),
        ];

        for (label, make_update) in scenarios {
            let updates: Vec<CharacterInfo> =
                sample.iter().map(make_update).collect();
            let mut hof = base.clone();
            let start = Instant::now();
            for character in updates {
                hof.insert(character);
            }
            let elapsed = start.elapsed();
            println!(
                "update {label}: {elapsed:?} ({:?}/update, {} updates)",
                elapsed / sample.len() as u32,
                sample.len()
            );
        }
    }
}
