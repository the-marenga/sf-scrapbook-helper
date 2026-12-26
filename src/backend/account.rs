use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use chrono::{DateTime, Local};
use log::{info, warn};
use nohash_hasher::IntMap;
use sf_api::{
    command::Command,
    gamestate::{
        GameState,
        underworld::Underworld,
        unlockables::{EquipmentIdent, ScrapBook},
    },
    session::Session,
    simulate::Fighter,
};
use tokio::{
    sync::mpsc::{UnboundedReceiver, UnboundedSender},
    time::{Instant, MissedTickBehavior, interval_at, sleep},
};

use super::runtime::RuntimeInput;
use crate::{
    AccountIdent, AttackTarget, CharacterInfo, ServerID,
    config::CharacterConfig,
    domain::simulation::{
        SimJob, SimKey, SimPriority, fighter_fingerprint, own_fighter,
    },
    player::{
        AccountInfo, AccountStatus, LureTarget, PlayerAuth, ScrapbookInfo,
        UnderworldInfo, WinrateState,
    },
};

const MAX_ATTACK_LOG: usize = 200;
const MIN_ATTACK_INTERVAL: Duration = Duration::from_secs(10 * 60 + 15);

fn attack_cooldown_active(last_attack: Option<Instant>, now: Instant) -> bool {
    last_attack.is_some_and(|last| {
        now.saturating_duration_since(last) < MIN_ATTACK_INTERVAL
    })
}

#[derive(Debug)]
pub enum AccountCommand {
    Attack {
        target: AttackTarget,
        use_mushroom: bool,
    },
    Lure(LureTarget),
    SetMaxLevel(u16),
    SetMaxUndergroundLevel(u16),
    SetMaxAttributes(u32),
    SetMinWinrate(u8),
    SetAutoBattle(bool),
    SetAutoLure(bool),
    SetBest {
        scrapbook: Vec<AttackTarget>,
        underworld: Vec<CharacterInfo>,
    },
    SetAutoPoll(bool),
    SetSimulationIterations(u32),
    SetSimulationFocus(bool),
    SimulationResult {
        request_id: u64,
        target_uid: u32,
        key: SimKey,
        winrate: u8,
    },
    SetCrawlActive(bool),
    Logout,
}

#[derive(Debug, Clone)]
pub(super) struct ScrapbookCriteria {
    pub items: HashSet<EquipmentIdent>,
    pub max_level: u16,
    pub max_attributes: u32,
    pub blacklist: IntMap<u32, (String, usize)>,
}

#[derive(Debug, Clone)]
pub(super) struct AccountCriteria {
    pub ident: AccountIdent,
    pub server_id: ServerID,
    pub server_url: String,
    pub name: String,
    pub scrapbook: Option<ScrapbookCriteria>,
    pub underworld_max_level: Option<u16>,
}

pub struct AccountInit {
    pub ident: AccountIdent,
    pub server_id: ServerID,
    pub server_url: String,
    pub name: String,
    pub auth: PlayerAuth,
    pub session: Session,
    pub gs: GameState,
    pub config: CharacterConfig,
    pub auto_poll: bool,
    pub crawl_active: bool,
    pub simulation_iterations: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CachedWinrate {
    key: SimKey,
    value: u8,
}

#[derive(Debug, Clone, Copy)]
struct PendingSim {
    request_id: u64,
    key: SimKey,
    priority: SimPriority,
}

struct RuntimeScrapbook {
    scrapbook: ScrapBook,
    best: Vec<AttackTarget>,
    max_level: u16,
    max_attributes: u32,
    min_winrate: u8,
    winrates: HashMap<u32, CachedWinrate>,
    pending_sims: HashMap<u32, PendingSim>,
    blacklist: IntMap<u32, (String, usize)>,
    attack_log: Vec<(DateTime<Local>, AttackTarget, bool)>,
    auto_battle: bool,
}

impl RuntimeScrapbook {
    fn new(gs: &GameState, config: &CharacterConfig) -> Option<Self> {
        let max_attributes = {
            let base = gs.character.attribute_basis.as_array();
            let bonus = gs.character.attribute_additions.as_array();
            let total = base.iter().chain(bonus).sum::<u32>();
            let expected_battle_luck = 1.2f32;
            (total as f32 * expected_battle_luck) as u32
        };

        Some(Self {
            scrapbook: gs.character.scrapbook.as_ref()?.clone(),
            best: Vec::new(),
            max_level: gs.character.level,
            max_attributes,
            min_winrate: 50,
            winrates: HashMap::new(),
            pending_sims: HashMap::new(),
            blacklist: IntMap::default(),
            attack_log: Vec::new(),
            auto_battle: config.auto_battle,
        })
    }

    fn criteria(&self) -> ScrapbookCriteria {
        ScrapbookCriteria {
            items: self.scrapbook.items.clone(),
            max_level: self.max_level,
            max_attributes: self.max_attributes,
            blacklist: self.blacklist.clone(),
        }
    }

    fn current_key(
        target: &AttackTarget,
        own_fp: u64,
        iterations: u32,
    ) -> Option<SimKey> {
        let target_fighter = target.info.fighter.as_ref()?;
        Some(SimKey {
            own_fp,
            target_fp: fighter_fingerprint(target_fighter),
            iterations,
        })
    }

    fn snapshot(&self, own_fp: Option<u64>, iterations: u32) -> ScrapbookInfo {
        let mut best = Vec::new();
        let mut winrates = HashMap::new();
        for target in &self.best {
            let uid = target.info.uid;
            let state = own_fp.and_then(|own_fp| {
                let key = Self::current_key(target, own_fp, iterations)?;
                if let Some(cached) = self.winrates.get(&uid)
                    && cached.key == key
                {
                    return Some(WinrateState::Ready(cached.value));
                }
                if let Some(pending) = self.pending_sims.get(&uid)
                    && pending.key == key
                {
                    return Some(WinrateState::Pending);
                }
                None
            });
            if let Some(WinrateState::Ready(value)) = state
                && value < self.min_winrate
            {
                continue;
            }
            if let Some(state) = state {
                winrates.insert(uid, state);
            }
            best.push(target.clone());
        }
        ScrapbookInfo {
            items_count: self.scrapbook.items.len(),
            best,
            max_level: self.max_level,
            max_attributes: self.max_attributes,
            min_winrate: self.min_winrate,
            winrates,
            attack_log: self.attack_log.clone(),
            auto_battle: self.auto_battle,
        }
    }
}

struct RuntimeUnderworld {
    underworld: Underworld,
    best: Vec<CharacterInfo>,
    max_level: u16,
    attack_log: Vec<(DateTime<Local>, String, bool)>,
    auto_lure: bool,
}

impl RuntimeUnderworld {
    fn new(gs: &GameState, config: &CharacterConfig) -> Option<Self> {
        let underworld = gs.underworld.as_ref()?.clone();
        let avg_lvl = underworld
            .units
            .as_array()
            .iter()
            .map(|a| a.level as u64)
            .sum::<u64>() as f32
            / 3.0;
        Some(Self {
            underworld,
            best: Vec::new(),
            max_level: avg_lvl as u16 + 20,
            attack_log: Vec::new(),
            auto_lure: config.auto_lure,
        })
    }

    fn snapshot(&self) -> UnderworldInfo {
        UnderworldInfo {
            underworld: self.underworld.clone(),
            best: self.best.clone(),
            max_level: self.max_level,
            attack_log: self.attack_log.clone(),
            auto_lure: self.auto_lure,
        }
    }
}

struct AccountActor {
    ident: AccountIdent,
    server_id: ServerID,
    server_url: String,
    name: String,
    auth: PlayerAuth,
    session: Session,
    gs: GameState,
    status: AccountStatus,
    scrapbook_info: Option<RuntimeScrapbook>,
    underworld_info: Option<RuntimeUnderworld>,
    auto_poll: bool,
    crawl_active: bool,
    focused: bool,
    simulation_iterations: u32,
    next_sim_request: u64,
    own_fighter: Option<(u64, Arc<Fighter>)>,
    last_gs_refresh: Instant,
    last_attack_attempt: Option<Instant>,
    events: UnboundedSender<RuntimeInput>,
}

impl AccountActor {
    fn new(init: AccountInit, events: UnboundedSender<RuntimeInput>) -> Self {
        let scrapbook_info = RuntimeScrapbook::new(&init.gs, &init.config);
        let underworld_info = RuntimeUnderworld::new(&init.gs, &init.config);
        Self {
            ident: init.ident,
            server_id: init.server_id,
            server_url: init.server_url,
            name: init.name,
            auth: init.auth,
            session: init.session,
            gs: init.gs,
            status: AccountStatus::Idle,
            scrapbook_info,
            underworld_info,
            auto_poll: init.auto_poll,
            crawl_active: init.crawl_active,
            focused: false,
            simulation_iterations: init.simulation_iterations,
            next_sim_request: 0,
            own_fighter: None,
            last_gs_refresh: Instant::now(),
            last_attack_attempt: None,
            events,
        }
    }

    fn snapshot(&self) -> AccountInfo {
        let total_attributes = self
            .gs
            .character
            .attribute_basis
            .as_array()
            .iter()
            .sum::<u32>()
            + self
                .gs
                .character
                .attribute_additions
                .as_array()
                .iter()
                .sum::<u32>();
        AccountInfo {
            name: self.name.clone(),
            ident: self.ident,
            status: self.status.clone(),
            level: self.gs.character.level,
            mushrooms: self.gs.character.mushrooms,
            total_attributes,
            total_players: self.gs.hall_of_fames.players_total,
            next_free_fight: self.gs.arena.next_free_fight,
            attack_cooldown_until: self.last_attack_attempt.map(|last| {
                let remaining = (last + MIN_ATTACK_INTERVAL)
                    .saturating_duration_since(Instant::now());
                Local::now()
                    + chrono::Duration::from_std(remaining).unwrap_or_default()
            }),
            scrapbook_info: self.scrapbook_info.as_ref().map(|info| {
                info.snapshot(
                    self.own_fighter.as_ref().map(|(fp, _)| *fp),
                    self.simulation_iterations,
                )
            }),
            underworld_info: self
                .underworld_info
                .as_ref()
                .map(RuntimeUnderworld::snapshot),
        }
    }

    fn criteria(&self) -> AccountCriteria {
        AccountCriteria {
            ident: self.ident,
            server_id: self.server_id,
            server_url: self.server_url.clone(),
            name: self.name.clone(),
            scrapbook: self
                .scrapbook_info
                .as_ref()
                .map(RuntimeScrapbook::criteria),
            underworld_max_level: self
                .underworld_info
                .as_ref()
                .map(|u| u.max_level),
        }
    }

    fn ensure_own_fighter(&mut self) -> Option<(u64, Arc<Fighter>)> {
        if self.own_fighter.is_none() {
            let fighter = own_fighter(&self.gs);
            let fingerprint = fighter_fingerprint(&fighter);
            self.own_fighter = Some((fingerprint, Arc::new(fighter)));
        }
        self.own_fighter.clone()
    }

    fn invalidate_own_fighter(&mut self) {
        self.own_fighter = None;
        if self.focused {
            self.schedule_focused_simulations();
        }
    }

    fn request_simulation(
        &mut self,
        target_uid: u32,
        key: SimKey,
        own: Arc<Fighter>,
        target: Arc<Fighter>,
        priority: SimPriority,
    ) {
        self.next_sim_request = self.next_sim_request.wrapping_add(1);
        let request_id = self.next_sim_request;
        if let Some(si) = &mut self.scrapbook_info {
            si.pending_sims.insert(
                target_uid,
                PendingSim {
                    request_id,
                    key,
                    priority,
                },
            );
        }
        let _ = self.events.send(RuntimeInput::SimulationRequest(SimJob {
            ident: self.ident,
            request_id,
            target_uid,
            key,
            priority,
            own,
            target,
        }));
    }

    fn schedule_focused_simulations(&mut self) {
        if !self.focused {
            return;
        }
        let Some((own_fp, own)) = self.ensure_own_fighter() else {
            return;
        };
        let iterations = self.simulation_iterations;
        let mut requests = Vec::new();
        if let Some(si) = &self.scrapbook_info {
            for target in &si.best {
                let Some(target_fighter) =
                    target.info.fighter.as_ref().cloned()
                else {
                    continue;
                };
                let uid = target.info.uid;
                let key = SimKey {
                    own_fp,
                    target_fp: fighter_fingerprint(&target_fighter),
                    iterations,
                };
                if si
                    .winrates
                    .get(&uid)
                    .is_some_and(|cached| cached.key == key)
                {
                    continue;
                }
                if let Some(pending) = si.pending_sims.get(&uid)
                    && pending.key == key
                    && pending.priority == SimPriority::Focused
                {
                    continue;
                }
                requests.push((uid, key, target_fighter));
            }
        }
        for (uid, key, target_fighter) in requests {
            self.request_simulation(
                uid,
                key,
                own.clone(),
                target_fighter,
                SimPriority::Focused,
            );
        }
    }

    fn pick_auto_battle_target(&mut self) -> Option<AttackTarget> {
        let min_winrate =
            self.scrapbook_info.as_ref().map(|si| si.min_winrate)?;
        if min_winrate == 0 {
            return ready_fresh_target(
                &self.scrapbook_info.as_ref()?.best,
                |a| a.is_old(),
            );
        }
        let total_len = self.scrapbook_info.as_ref()?.best.len();
        let fresh_len = self
            .scrapbook_info
            .as_ref()?
            .best
            .iter()
            .filter(|a| !a.is_old())
            .count();
        if total_len == 0 || (fresh_len as f32 / total_len as f32) < 0.9 {
            return None;
        }
        let (own_fp, own) = self.ensure_own_fighter()?;
        let iterations = self.simulation_iterations;
        let mut attack = None;
        let mut request = None;
        {
            let Some(si) = &self.scrapbook_info else {
                return None;
            };
            for target in si.best.iter().filter(|a| !a.is_old()) {
                let uid = target.info.uid;
                let Some(target_fighter) =
                    target.info.fighter.as_ref().cloned()
                else {
                    continue;
                };
                let key = SimKey {
                    own_fp,
                    target_fp: fighter_fingerprint(&target_fighter),
                    iterations,
                };
                if let Some(cached) = si.winrates.get(&uid)
                    && cached.key == key
                {
                    if cached.value >= min_winrate {
                        attack = Some(target.clone());
                        break;
                    }
                    continue;
                }
                if let Some(pending) = si.pending_sims.get(&uid)
                    && pending.key == key
                {
                    break;
                }
                request = Some((uid, key, target_fighter));
                break;
            }
        }
        if let Some(target) = attack {
            return Some(target);
        }
        if let Some((uid, key, target_fighter)) = request {
            self.request_simulation(
                uid,
                key,
                own,
                target_fighter,
                SimPriority::Background,
            );
        }
        None
    }

    fn emit_snapshot(&self) {
        let _ = self
            .events
            .send(RuntimeInput::Snapshot(Box::new(self.snapshot())));
    }

    fn emit_criteria(&self) {
        let _ = self.events.send(RuntimeInput::Criteria(self.criteria()));
    }

    fn is_idle(&self) -> bool {
        matches!(self.status, AccountStatus::Idle)
    }

    async fn relog(&mut self, reason: &str) {
        self.status = AccountStatus::LoggingInAgain;
        self.emit_snapshot();
        warn!("Logging in {} again ({reason})", self.ident);

        let mut attempt: u64 = 0;
        loop {
            match self.session.login().await {
                Ok(resp) => match GameState::new(resp) {
                    Ok(new_gs) => {
                        if attempt > 0 {
                            sleep(Duration::from_secs(attempt)).await;
                        }
                        self.gs = new_gs;
                        self.own_fighter = None;
                        self.last_gs_refresh = Instant::now();
                        self.status =
                            AccountStatus::Busy("Waiting".to_string());
                        self.emit_snapshot();
                        // The game does not like sending requests immediately
                        // after relogging.
                        sleep(Duration::from_secs(10)).await;
                        self.status = AccountStatus::Idle;
                        self.emit_snapshot();
                        return;
                    }
                    Err(_) => {
                        sleep(Duration::from_secs(5)).await;
                        attempt += 1;
                    }
                },
                Err(_) => {
                    sleep(Duration::from_secs(5)).await;
                    attempt += 1;
                }
            }
        }
    }

    async fn attack(
        &mut self,
        target: AttackTarget,
        auto: bool,
        use_mushroom: bool,
    ) {
        if !self.is_idle() || !self.crawl_active {
            return;
        }
        let now = Instant::now();
        let cooling = attack_cooldown_active(self.last_attack_attempt, now);
        let next = self.gs.arena.next_free_fight.unwrap_or_default();
        let waiting = next > Local::now() + Duration::from_millis(200);
        if auto && (cooling || waiting) {
            return;
        }
        if cooling && !use_mushroom {
            return;
        }
        if waiting && (self.gs.character.mushrooms == 0 || !use_mushroom) {
            return;
        }
        // A mushroom-paid attack does not reset the game's next-free-fight
        // timer, so keep the existing safety timer instead of restarting it.
        if !use_mushroom {
            self.last_attack_attempt = Some(now);
        }

        self.status = AccountStatus::Busy(
            if auto { "A Fighting" } else { "Fighting" }.to_string(),
        );
        self.emit_snapshot();

        let cmd = Command::Fight {
            name: target.info.name.clone(),
            use_mushroom,
        };
        let resp = match self.session.send_command(&cmd).await {
            Ok(resp) => resp,
            Err(_) => {
                self.relog("fight request failed").await;
                return;
            }
        };
        if let Err(e) = self.gs.update(resp) {
            self.status = AccountStatus::FatalError(e.to_string());
            self.emit_snapshot();
            return;
        }
        self.last_gs_refresh = Instant::now();
        self.invalidate_own_fighter();

        let won = self
            .gs
            .last_fight
            .as_ref()
            .map(|last| last.has_player_won)
            .unwrap_or(false);
        let target_name = target.info.name.clone();
        let target_uid = target.info.uid;
        let mut criteria_changed = false;
        if let Some(si) = &mut self.scrapbook_info {
            if won {
                for item in &target.info.equipment {
                    si.scrapbook.items.insert(*item);
                }
                criteria_changed = true;
            }
            if !won {
                si.blacklist.entry(target_uid).or_insert((target_name, 0)).1 +=
                    1;
                criteria_changed = true;
            }
            si.attack_log.push((Local::now(), target, won));
            trim_log(&mut si.attack_log);
        }

        self.status = AccountStatus::Idle;
        self.emit_snapshot();
        if criteria_changed {
            self.emit_criteria();
        }
    }

    async fn lure(&mut self, target: LureTarget) {
        if !self.is_idle() || !self.crawl_active {
            return;
        }
        let Some(ui) = &self.underworld_info else {
            return;
        };
        if ui.underworld.lured_today >= 5 {
            return;
        }

        self.status = AccountStatus::Busy("Luring".to_string());
        self.emit_snapshot();

        let cmd = Command::UnderworldAttack {
            player_id: target.uid,
        };
        let resp = match self.session.send_command(&cmd).await {
            Ok(resp) => resp,
            Err(_) => {
                self.relog("lure request failed").await;
                return;
            }
        };
        if let Err(e) = self.gs.update(resp) {
            self.status = AccountStatus::FatalError(e.to_string());
            self.emit_snapshot();
            return;
        }
        self.last_gs_refresh = Instant::now();
        self.invalidate_own_fighter();

        let (won, underworld) = (
            self.gs
                .last_fight
                .as_ref()
                .map(|last| last.has_player_won)
                .unwrap_or(false),
            self.gs.underworld.clone(),
        );
        if let Some(ui) = &mut self.underworld_info {
            ui.attack_log.push((Local::now(), target.name, won));
            trim_log(&mut ui.attack_log);
            if let Some(underworld) = underworld {
                ui.underworld = underworld;
            }
        }

        self.status = AccountStatus::Idle;
        self.emit_snapshot();
    }

    async fn poll(&mut self) {
        if !self.is_idle() || !self.auto_poll {
            return;
        }
        self.status = AccountStatus::Busy("Auto Poll".to_string());
        self.emit_snapshot();
        let resp = match self.session.send_command(&Command::Update).await {
            Ok(resp) => resp,
            Err(_) => {
                self.relog("poll request failed").await;
                return;
            }
        };
        if self.gs.update(resp).is_err() {
            self.relog("poll state update failed").await;
            return;
        }
        self.last_gs_refresh = Instant::now();
        self.invalidate_own_fighter();
        let underworld = self.gs.underworld.clone();
        if let (Some(ui), Some(underworld)) =
            (&mut self.underworld_info, underworld)
        {
            ui.underworld = underworld;
        }
        self.status = AccountStatus::Idle;
        self.emit_snapshot();
    }

    async fn refresh_own_state(&mut self) {
        if !self.is_idle() {
            return;
        }
        self.status = AccountStatus::Busy("Updating".to_string());
        self.emit_snapshot();
        let resp = match self.session.send_command(&Command::Update).await {
            Ok(resp) => resp,
            Err(_) => {
                self.relog("winrate refresh failed").await;
                return;
            }
        };
        if let Err(error) = self.gs.update(resp) {
            self.status = AccountStatus::FatalError(error.to_string());
            self.emit_snapshot();
            return;
        }
        self.last_gs_refresh = Instant::now();
        self.invalidate_own_fighter();
        self.status = AccountStatus::Idle;
        self.emit_snapshot();
    }

    async fn try_auto_battle(&mut self) {
        if !self.is_idle() || !self.crawl_active {
            return;
        }
        if !self
            .scrapbook_info
            .as_ref()
            .is_some_and(|si| si.auto_battle)
        {
            return;
        }
        let next = self.gs.arena.next_free_fight.unwrap_or_default();
        if next > Local::now() + Duration::from_millis(200) {
            return;
        }
        let Some(target) = self.pick_auto_battle_target() else {
            return;
        };
        self.attack(target, true, false).await;
    }

    async fn try_auto_lure(&mut self) {
        if !self.is_idle() || !self.crawl_active {
            return;
        }
        let lured_today = self.gs.underworld.as_ref().map(|a| a.lured_today);
        if !matches!(lured_today, Some(0..=4)) {
            return;
        }
        let Some(ui) = &self.underworld_info else {
            return;
        };
        if !ui.auto_lure {
            return;
        }
        let Some(target) = ready_fresh_target(&ui.best, |a| a.is_old()) else {
            return;
        };
        info!("Auto Underworld attack {}", self.ident);
        self.lure(LureTarget {
            uid: target.uid,
            name: target.name,
        })
        .await;
    }
}

/// Auto-battle/lure only starts when at least 90% of the current target
/// list has been refreshed recently, then picks the first fresh target.
fn ready_fresh_target<T: Clone>(
    best: &[T],
    is_old: impl Fn(&T) -> bool,
) -> Option<T> {
    let total_len = best.len();
    let new_len = best.iter().filter(|a| !is_old(a)).count();
    if total_len == 0 || (new_len as f32 / total_len as f32) < 0.9 {
        return None;
    }
    best.iter().find(|a| !is_old(a)).cloned()
}

fn trim_log<T>(log: &mut Vec<T>) {
    if log.len() > MAX_ATTACK_LOG {
        let excess = log.len() - MAX_ATTACK_LOG;
        log.drain(..excess);
    }
}

pub(super) async fn run_account(
    init: AccountInit,
    mut commands: UnboundedReceiver<AccountCommand>,
    events: UnboundedSender<RuntimeInput>,
) {
    let mut actor = AccountActor::new(init, events);
    actor.emit_snapshot();
    actor.emit_criteria();

    let mut auto_battle_tick = interval_at(
        Instant::now() + Duration::from_secs(2),
        Duration::from_secs(2),
    );
    auto_battle_tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut auto_lure_tick = interval_at(
        Instant::now() + Duration::from_secs(5),
        Duration::from_secs(5),
    );
    auto_lure_tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let poll_period = fastrand::u64(5000..=10000);
    let mut poll_tick = interval_at(
        Instant::now() + Duration::from_millis(poll_period),
        Duration::from_millis(poll_period),
    );
    poll_tick.set_missed_tick_behavior(MissedTickBehavior::Delay);

    loop {
        tokio::select! {
            command = commands.recv() => {
                let Some(command) = command else {
                    break;
                };
                match command {
                    AccountCommand::Attack {
                        target,
                        use_mushroom,
                    } => {
                        actor.attack(target, false, use_mushroom).await;
                    }
                    AccountCommand::Lure(target) => {
                        actor.lure(target).await;
                    }
                    AccountCommand::SetMaxLevel(level) => {
                        if let Some(si) = &mut actor.scrapbook_info {
                            si.max_level = level;
                            actor.emit_snapshot();
                            actor.emit_criteria();
                        }
                    }
                    AccountCommand::SetMaxUndergroundLevel(level) => {
                        if let Some(ui) = &mut actor.underworld_info {
                            ui.max_level = level;
                            actor.emit_snapshot();
                            actor.emit_criteria();
                        }
                    }
                    AccountCommand::SetMaxAttributes(max) => {
                        if let Some(si) = &mut actor.scrapbook_info {
                            si.max_attributes = max;
                            actor.emit_snapshot();
                            actor.emit_criteria();
                        }
                    }
                    AccountCommand::SetMinWinrate(value) => {
                        if let Some(si) = &mut actor.scrapbook_info {
                            si.min_winrate = value.clamp(0, 100);
                            actor.emit_snapshot();
                        }
                    }
                    AccountCommand::SetAutoBattle(state) => {
                        if let Some(si) = &mut actor.scrapbook_info {
                            si.auto_battle = state;
                            actor.emit_snapshot();
                            let _ = actor.events.send(RuntimeInput::PreferenceChanged {
                                    ident: actor.ident,
                                    auto_battle: Some(state),
                                    auto_lure: None,
                                },
                            );
                        }
                    }
                    AccountCommand::SetAutoLure(state) => {
                        if let Some(ui) = &mut actor.underworld_info {
                            ui.auto_lure = state;
                            actor.emit_snapshot();
                            let _ = actor.events.send(RuntimeInput::PreferenceChanged {
                                    ident: actor.ident,
                                    auto_battle: None,
                                    auto_lure: Some(state),
                                },
                            );
                        }
                    }
                    AccountCommand::SetBest {
                        scrapbook,
                        underworld,
                    } => {
                        if let Some(si) = &mut actor.scrapbook_info {
                            si.best = scrapbook;
                        }
                        if let Some(ui) = &mut actor.underworld_info {
                            ui.best = underworld;
                        }
                        actor.schedule_focused_simulations();
                        actor.emit_snapshot();
                    }
                    AccountCommand::SetAutoPoll(enabled) => {
                        actor.auto_poll = enabled;
                    }
                    AccountCommand::SetSimulationIterations(iterations) => {
                        actor.simulation_iterations =
                            iterations.clamp(1_000, 50_000);
                        if let Some(si) = &mut actor.scrapbook_info {
                            si.pending_sims.clear();
                            si.winrates.retain(|_, cached| {
                                cached.key.iterations
                                    == actor.simulation_iterations
                            });
                        }
                        actor.schedule_focused_simulations();
                        actor.emit_snapshot();
                    }
                    AccountCommand::SetSimulationFocus(focused) => {
                        actor.focused = focused;
                        if focused {
                            if !actor.auto_poll
                                && actor.last_gs_refresh.elapsed()
                                    >= Duration::from_secs(300)
                            {
                                actor.refresh_own_state().await;
                            }
                            actor.schedule_focused_simulations();
                        } else if let Some(si) = &mut actor.scrapbook_info {
                            si.pending_sims.retain(|_, pending| {
                                pending.priority == SimPriority::Background
                            });
                        }
                        actor.emit_snapshot();
                    }
                    AccountCommand::SimulationResult {
                        request_id,
                        target_uid,
                        key,
                        winrate,
                    } => {
                        if let Some(si) = &mut actor.scrapbook_info
                            && let Some(pending) =
                                si.pending_sims.get(&target_uid).copied()
                            && pending.request_id == request_id
                            && pending.key == key
                        {
                            si.pending_sims.remove(&target_uid);
                            si.winrates.insert(
                                target_uid,
                                CachedWinrate { key, value: winrate },
                            );
                        }
                        actor.emit_snapshot();
                        actor.try_auto_battle().await;
                    }
                    AccountCommand::SetCrawlActive(active) => {
                        actor.crawl_active = active;
                    }
                    AccountCommand::Logout => {
                        if matches!(actor.auth, PlayerAuth::SSO) {
                            let _ = actor.events.send(RuntimeInput::SessionReleased {
                                    session: Box::new(actor.session),
                                },
                            );
                        }
                        break;
                    }
                }
            }
            _ = auto_battle_tick.tick() => {
                actor.try_auto_battle().await;
            }
            _ = auto_lure_tick.tick() => {
                actor.try_auto_lure().await;
            }
            _ = poll_tick.tick() => {
                actor.poll().await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_fresh_target_requires_ninety_percent_fresh() {
        assert!(ready_fresh_target::<bool>(&[], |_| true).is_none());

        // 8/9 = 88.9% is below the threshold.
        let mut items = vec![false; 8];
        items.push(true);
        assert!(ready_fresh_target(&items, |old| *old).is_none());

        // 9/10 = 90% is enough; the first fresh item is selected.
        let items = vec![
            true, false, false, false, false, false, false, false, false, false,
        ];
        assert_eq!(ready_fresh_target(&items, |old| *old), Some(false));

        // All old.
        let items = vec![true; 5];
        assert!(ready_fresh_target(&items, |old| *old).is_none());
    }

    #[test]
    fn attack_cooldown_blocks_repeated_attempts_for_ten_minutes() {
        let start = Instant::now();
        let blocked = Some(start);
        assert!(attack_cooldown_active(blocked, start));
        assert!(attack_cooldown_active(
            blocked,
            start + Duration::from_secs(10 * 60 + 14)
        ));
        assert!(!attack_cooldown_active(
            blocked,
            start + Duration::from_secs(10 * 60 + 15)
        ));
        assert!(!attack_cooldown_active(None, start));
    }

    #[test]
    fn attack_log_is_bounded() {
        let mut log: Vec<u32> = (0..MAX_ATTACK_LOG as u32).collect();
        log.push(9999);
        trim_log(&mut log);
        assert_eq!(log.len(), MAX_ATTACK_LOG);
        assert_eq!(log.last(), Some(&9999));
        assert_eq!(log[0], 1);
    }
}
