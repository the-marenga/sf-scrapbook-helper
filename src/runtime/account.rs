use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Local};
use log::{info, warn};
use sf_api::command::Command;
use sf_api::gamestate::GameState;
use sf_api::gamestate::underworld::Underworld;
use sf_api::gamestate::unlockables::{EquipmentIdent, ScrapBook};
use sf_api::session::Session;
use sf_api::simulate::Fighter;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::time::{Instant, Interval, MissedTickBehavior, interval_at, sleep};

use super::engine::RuntimeInput;
use crate::core::simulation::*;
use crate::model::player::*;
use crate::persist::config::CharacterConfig;
use crate::{AccountIdent, AttackTarget, CharacterInfo, ServerID};

const MAX_ATTACK_LOG: usize = 200;
const MIN_ATTACK_INTERVAL: Duration = Duration::from_secs(10 * 60 + 15);

fn attack_cooldown_active(last_attack: Option<Instant>, now: Instant) -> bool {
    last_attack.is_some_and(|last| {
        now.saturating_duration_since(last) < MIN_ATTACK_INTERVAL
    })
}

fn periodic_tick(period: Duration) -> Interval {
    let mut tick = interval_at(Instant::now() + period, period);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    tick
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
    pub blacklist: HashMap<u32, (String, usize)>,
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
    pub gs: Box<GameState>,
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

fn compare_winrate_best_first(
    a: Option<WinrateState>,
    b: Option<WinrateState>,
) -> Ordering {
    fn group(state: Option<WinrateState>) -> u8 {
        match state {
            Some(WinrateState::Ready(_)) => 0,
            Some(WinrateState::Pending) => 1,
            None => 2,
        }
    }
    group(a).cmp(&group(b)).then_with(|| match (a, b) {
        (
            Some(WinrateState::Ready(a_value)),
            Some(WinrateState::Ready(b_value)),
        ) => b_value.cmp(&a_value),
        _ => Ordering::Equal,
    })
}

fn compare_scrapbook_targets(
    a: &AttackTarget,
    a_winrate: Option<WinrateState>,
    b: &AttackTarget,
    b_winrate: Option<WinrateState>,
) -> Ordering {
    b.missing
        .cmp(&a.missing)
        .then_with(|| compare_winrate_best_first(a_winrate, b_winrate))
        .then_with(|| a.cmp(b))
}

struct RuntimeScrapbook {
    scrapbook: ScrapBook,
    best: Vec<AttackTarget>,
    max_level: u16,
    max_attributes: u32,
    min_winrate: u8,
    winrates: HashMap<u32, CachedWinrate>,
    pending_sims: HashMap<u32, PendingSim>,
    blacklist: HashMap<u32, (String, usize)>,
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
            blacklist: HashMap::new(),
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

    fn winrate_state(
        &self,
        target: &AttackTarget,
        own_fp: Option<u64>,
        iterations: u32,
    ) -> Option<WinrateState> {
        let own_fp = own_fp?;
        let key = Self::current_key(target, own_fp, iterations)?;
        let uid = target.info.uid;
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
    }

    fn ordered_best(
        &self,
        own_fp: Option<u64>,
        iterations: u32,
    ) -> Vec<(&AttackTarget, Option<WinrateState>)> {
        let mut ordered: Vec<_> = self
            .best
            .iter()
            .map(|target| {
                let state = self.winrate_state(target, own_fp, iterations);
                (target, state)
            })
            .collect();
        ordered.sort_by(|(a, a_state), (b, b_state)| {
            compare_scrapbook_targets(a, *a_state, b, *b_state)
        });
        ordered
    }

    fn snapshot(&self, own_fp: Option<u64>, iterations: u32) -> ScrapbookInfo {
        let mut best = Vec::new();
        let mut winrates = HashMap::new();
        for (target, state) in self.ordered_best(own_fp, iterations) {
            if let Some(WinrateState::Ready(value)) = state
                && value < self.min_winrate
            {
                continue;
            }
            winrates.extend(state.map(|state| (target.info.uid, state)));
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

enum AutoBattleAction {
    Attack(AttackTarget),
    RequestSimulation {
        target_uid: u32,
        key: SimKey,
        target: Arc<Fighter>,
    },
    Wait,
}

fn auto_battle_action(
    si: &RuntimeScrapbook,
    own_fp: Option<u64>,
    iterations: u32,
    min_winrate: u8,
) -> AutoBattleAction {
    let ordered = si.ordered_best(own_fp, iterations);
    if min_winrate == 0 {
        return ordered
            .into_iter()
            .find(|(target, _)| !target.is_old())
            .map(|(target, _)| AutoBattleAction::Attack(target.clone()))
            .unwrap_or(AutoBattleAction::Wait);
    }
    let Some(own_fp) = own_fp else {
        return AutoBattleAction::Wait;
    };
    for (target, state) in ordered {
        if target.is_old() {
            continue;
        }
        match state {
            Some(WinrateState::Ready(value)) => {
                if value >= min_winrate {
                    return AutoBattleAction::Attack(target.clone());
                }
            }
            Some(WinrateState::Pending) => {
                return AutoBattleAction::Wait;
            }
            None => {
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
                return AutoBattleAction::RequestSimulation {
                    target_uid: target.info.uid,
                    key,
                    target: target_fighter,
                };
            }
        }
    }
    AutoBattleAction::Wait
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
        let units = underworld.units.as_array();
        let avg_lvl =
            units.iter().map(|a| a.level as u64).sum::<u64>() as f32 / 3.0;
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

enum CommandOutcome {
    Continue,
    Logout,
}

struct AccountActor {
    ident: AccountIdent,
    server_id: ServerID,
    server_url: String,
    name: String,
    auth: PlayerAuth,
    session: Session,
    gs: Box<GameState>,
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
        let character = &self.gs.character;
        let total_attributes = character
            .attribute_basis
            .as_array()
            .iter()
            .chain(character.attribute_additions.as_array())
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
        let Some(si) = &self.scrapbook_info else {
            return;
        };
        for target in &si.best {
            let Some(target_fighter) = target.info.fighter.as_ref().cloned()
            else {
                continue;
            };
            let uid = target.info.uid;
            let key = SimKey {
                own_fp,
                target_fp: fighter_fingerprint(&target_fighter),
                iterations,
            };
            let cached = si.winrates.get(&uid).is_some_and(|c| c.key == key);
            let pending = si.pending_sims.get(&uid).is_some_and(|p| {
                p.key == key && p.priority == SimPriority::Focused
            });
            if !cached && !pending {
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
        let (total_len, fresh_len) = {
            let best = &self.scrapbook_info.as_ref()?.best;
            (best.len(), best.iter().filter(|a| !a.is_old()).count())
        };
        if total_len == 0 || (fresh_len as f32 / total_len as f32) < 0.9 {
            return None;
        }
        let iterations = self.simulation_iterations;
        let (own_fp, own) = if min_winrate == 0 {
            (self.own_fighter.as_ref().map(|(fp, _)| *fp), None)
        } else {
            let (own_fp, own) = self.ensure_own_fighter()?;
            (Some(own_fp), Some(own))
        };
        let action = {
            let Some(si) = &self.scrapbook_info else {
                return None;
            };
            auto_battle_action(si, own_fp, iterations, min_winrate)
        };
        match action {
            AutoBattleAction::Attack(target) => Some(target),
            AutoBattleAction::RequestSimulation {
                target_uid,
                key,
                target,
            } => {
                let own = own?;
                self.request_simulation(
                    target_uid,
                    key,
                    own,
                    target,
                    SimPriority::Background,
                );
                None
            }
            AutoBattleAction::Wait => None,
        }
    }

    fn with_scrapbook(
        &mut self,
        emit_criteria: bool,
        f: impl FnOnce(&mut RuntimeScrapbook),
    ) -> bool {
        let Some(si) = &mut self.scrapbook_info else {
            return false;
        };
        f(si);
        self.emit_snapshot();
        if emit_criteria {
            self.emit_criteria();
        }
        true
    }

    fn with_underworld(
        &mut self,
        emit_criteria: bool,
        f: impl FnOnce(&mut RuntimeUnderworld),
    ) -> bool {
        let Some(ui) = &mut self.underworld_info else {
            return false;
        };
        f(ui);
        self.emit_snapshot();
        if emit_criteria {
            self.emit_criteria();
        }
        true
    }

    async fn handle_command(
        &mut self,
        command: AccountCommand,
    ) -> CommandOutcome {
        use AccountCommand as Cmd;
        match command {
            Cmd::Attack {
                target,
                use_mushroom,
            } => {
                self.attack(target, false, use_mushroom).await;
            }
            Cmd::Lure(target) => self.lure(target).await,
            Cmd::SetMaxLevel(level) => {
                self.with_scrapbook(true, |si| si.max_level = level);
            }
            Cmd::SetMaxUndergroundLevel(level) => {
                self.with_underworld(true, |ui| ui.max_level = level);
            }
            Cmd::SetMaxAttributes(max) => {
                self.with_scrapbook(true, |si| si.max_attributes = max);
            }
            Cmd::SetMinWinrate(value) => {
                self.with_scrapbook(false, |si| {
                    si.min_winrate = value.clamp(0, 100)
                });
            }
            Cmd::SetAutoBattle(state) => {
                if self.with_scrapbook(true, |si| si.auto_battle = state) {
                    let _ = self.events.send(RuntimeInput::PreferenceChanged {
                        ident: self.ident,
                        auto_battle: Some(state),
                        auto_lure: None,
                    });
                }
            }
            Cmd::SetAutoLure(state) => {
                if self.with_underworld(true, |ui| ui.auto_lure = state) {
                    let _ = self.events.send(RuntimeInput::PreferenceChanged {
                        ident: self.ident,
                        auto_battle: None,
                        auto_lure: Some(state),
                    });
                }
            }
            Cmd::SetBest {
                scrapbook,
                underworld,
            } => {
                if let Some(si) = &mut self.scrapbook_info {
                    si.best = scrapbook;
                }
                if let Some(ui) = &mut self.underworld_info {
                    ui.best = underworld;
                }
                self.schedule_focused_simulations();
                self.emit_snapshot();
            }
            Cmd::SetAutoPoll(enabled) => self.auto_poll = enabled,
            Cmd::SetSimulationIterations(iterations) => {
                self.simulation_iterations = iterations.clamp(1_000, 50_000);
                if let Some(si) = &mut self.scrapbook_info {
                    si.pending_sims.clear();
                    si.winrates.retain(|_, cached| {
                        cached.key.iterations == self.simulation_iterations
                    });
                }
                self.schedule_focused_simulations();
                self.emit_snapshot();
            }
            Cmd::SetSimulationFocus(focused) => {
                self.focused = focused;
                if focused {
                    if !self.auto_poll
                        && self.last_gs_refresh.elapsed()
                            >= Duration::from_secs(300)
                    {
                        self.refresh_own_state().await;
                    }
                    self.schedule_focused_simulations();
                } else if let Some(si) = &mut self.scrapbook_info {
                    si.pending_sims.retain(|_, pending| {
                        pending.priority == SimPriority::Background
                    });
                }
                self.emit_snapshot();
            }
            Cmd::SimulationResult {
                request_id,
                target_uid,
                key,
                winrate,
            } => {
                if let Some(si) = &mut self.scrapbook_info
                    && let Some(pending) =
                        si.pending_sims.get(&target_uid).copied()
                    && pending.request_id == request_id
                    && pending.key == key
                {
                    si.pending_sims.remove(&target_uid);
                    si.winrates.insert(
                        target_uid,
                        CachedWinrate {
                            key,
                            value: winrate,
                        },
                    );
                }
                self.emit_snapshot();
                self.try_auto_battle().await;
            }
            Cmd::SetCrawlActive(active) => self.crawl_active = active,
            Cmd::Logout => return CommandOutcome::Logout,
        }
        CommandOutcome::Continue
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

    fn last_fight_won(&self) -> bool {
        self.gs
            .last_fight
            .as_ref()
            .is_some_and(|last| last.has_player_won)
    }

    /// Put the account in a busy state, send a game command and fold the
    /// response into the local game state. Returns `None` when the failure has
    /// already been handled (relog or fatal error) and the caller should stop.
    async fn exchange(
        &mut self,
        command: Command,
        busy: &str,
        send_fail: &str,
        update_fail: Option<&str>,
    ) -> Option<()> {
        self.status = AccountStatus::Busy(busy.to_string());
        self.emit_snapshot();
        let Ok(resp) = self.session.send_command(&command).await else {
            self.relog(send_fail).await;
            return None;
        };
        if let Err(e) = self.gs.update(resp) {
            if let Some(reason) = update_fail {
                self.relog(reason).await;
            } else {
                self.status = AccountStatus::FatalError(e.to_string());
                self.emit_snapshot();
            }
            return None;
        }
        self.last_gs_refresh = Instant::now();
        self.invalidate_own_fighter();
        Some(())
    }

    async fn relog(&mut self, reason: &str) {
        self.status = AccountStatus::LoggingInAgain;
        self.emit_snapshot();
        warn!("Logging in {} again ({reason})", self.ident);

        let mut attempt: u64 = 0;
        loop {
            let new_gs = match self.session.login().await {
                Ok(resp) => GameState::new_boxed(resp).ok(),
                Err(_) => None,
            };
            let Some(new_gs) = new_gs else {
                sleep(Duration::from_secs(5)).await;
                attempt += 1;
                continue;
            };
            if attempt > 0 {
                sleep(Duration::from_secs(attempt)).await;
            }
            self.gs = new_gs;
            self.own_fighter = None;
            self.last_gs_refresh = Instant::now();
            self.status = AccountStatus::Busy("Waiting".to_string());
            self.emit_snapshot();
            // The game does not like sending requests immediately
            // after relogging.
            sleep(Duration::from_secs(10)).await;
            self.status = AccountStatus::Idle;
            self.emit_snapshot();
            return;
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

        let cmd = Command::Fight {
            name: target.info.name.clone(),
            use_mushroom,
        };
        let busy = if auto { "A Fighting" } else { "Fighting" };
        if self
            .exchange(cmd, busy, "fight request failed", None)
            .await
            .is_none()
        {
            return;
        }

        let won = self.last_fight_won();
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

        let cmd = Command::UnderworldAttack {
            player_id: target.uid,
        };
        if self
            .exchange(cmd, "Luring", "lure request failed", None)
            .await
            .is_none()
        {
            return;
        }

        let underworld = self.gs.underworld.clone();
        let won = self.last_fight_won();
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
        if self
            .exchange(
                Command::Update,
                "Auto Poll",
                "poll request failed",
                Some("poll state update failed"),
            )
            .await
            .is_none()
        {
            return;
        }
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
        if self
            .exchange(
                Command::Update,
                "Updating",
                "winrate refresh failed",
                None,
            )
            .await
            .is_none()
        {
            return;
        }
        self.status = AccountStatus::Idle;
        self.emit_snapshot();
    }

    async fn try_auto_battle(&mut self) {
        if !self.is_idle()
            || !self.crawl_active
            || !self
                .scrapbook_info
                .as_ref()
                .is_some_and(|si| si.auto_battle)
            || self.gs.arena.next_free_fight.unwrap_or_default()
                > Local::now() + Duration::from_millis(200)
        {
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

    let mut auto_battle_tick = periodic_tick(Duration::from_secs(2));
    let mut auto_lure_tick = periodic_tick(Duration::from_secs(5));
    let poll_period = Duration::from_millis(fastrand::u64(5000..=10000));
    let mut poll_tick = periodic_tick(poll_period);

    loop {
        tokio::select! {
            command = commands.recv() => {
                let Some(command) = command else {
                    break;
                };
                let outcome = actor.handle_command(command).await;
                if matches!(outcome, CommandOutcome::Logout) {
                    if matches!(actor.auth, PlayerAuth::SSO) {
                        let _ = actor.events.send(RuntimeInput::SessionReleased {
                            session: Box::new(actor.session),
                        });
                    }
                    break;
                }
            }
            _ = auto_battle_tick.tick() => actor.try_auto_battle().await,
            _ = auto_lure_tick.tick() => actor.try_auto_lure().await,
            _ = poll_tick.tick() => actor.poll().await,
        }
    }
}

#[cfg(test)]
mod tests {
    use sf_api::gamestate::social::OtherPlayer;

    use super::*;

    const OWN_FP: u64 = 42;
    const ITERATIONS: u32 = 1000;

    fn test_target(
        uid: u32,
        name: &str,
        missing: usize,
        stats: u32,
        fresh: bool,
    ) -> AttackTarget {
        let fighter = fighter_from_other_player(&OtherPlayer::default());
        AttackTarget {
            missing,
            info: CharacterInfo {
                name: name.to_string(),
                uid,
                level: 100,
                stats: Some(stats),
                fetch_date: fresh.then(|| chrono::Utc::now().date_naive()),
                fighter: Some(Arc::new(fighter)),
                ..Default::default()
            },
        }
    }

    fn key_for(target: &AttackTarget) -> SimKey {
        SimKey {
            own_fp: OWN_FP,
            target_fp: fighter_fingerprint(
                target.info.fighter.as_deref().unwrap(),
            ),
            iterations: ITERATIONS,
        }
    }

    fn runtime_scrapbook(best: Vec<AttackTarget>) -> RuntimeScrapbook {
        RuntimeScrapbook {
            scrapbook: ScrapBook {
                items: HashSet::new(),
                monster: HashSet::new(),
            },
            best,
            max_level: 150,
            max_attributes: 1000,
            min_winrate: 50,
            winrates: HashMap::new(),
            pending_sims: HashMap::new(),
            blacklist: HashMap::new(),
            attack_log: Vec::new(),
            auto_battle: true,
        }
    }

    fn set_ready(si: &mut RuntimeScrapbook, target: &AttackTarget, value: u8) {
        si.winrates.insert(
            target.info.uid,
            CachedWinrate {
                key: key_for(target),
                value,
            },
        );
    }

    fn set_pending(si: &mut RuntimeScrapbook, target: &AttackTarget) {
        si.pending_sims.insert(
            target.info.uid,
            PendingSim {
                request_id: 1,
                key: key_for(target),
                priority: SimPriority::Focused,
            },
        );
    }

    #[test]
    fn scrapbook_results_sort_by_missing_then_winrate() {
        let high_missing = test_target(1, "high-missing", 3, 500, false);
        let best_ready = test_target(2, "best-ready", 2, 400, false);
        let mid_ready = test_target(3, "mid-ready", 2, 300, false);
        let pending = test_target(4, "pending", 2, 100, false);
        let low_unknown = test_target(5, "low-unknown", 2, 100, false);
        let high_unknown = test_target(6, "high-unknown", 2, 200, false);
        let filtered = test_target(7, "filtered", 2, 50, false);
        let mut si = runtime_scrapbook(vec![
            high_unknown.clone(),
            low_unknown,
            pending.clone(),
            filtered.clone(),
            mid_ready.clone(),
            best_ready.clone(),
            high_missing.clone(),
        ]);
        set_ready(&mut si, &high_missing, 60);
        set_ready(&mut si, &best_ready, 95);
        set_ready(&mut si, &mid_ready, 80);
        set_pending(&mut si, &pending);
        set_ready(&mut si, &filtered, 40);

        let snapshot = si.snapshot(Some(OWN_FP), ITERATIONS);
        let uids: Vec<u32> = snapshot.best.iter().map(|t| t.info.uid).collect();
        assert_eq!(uids, vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(snapshot.winrates.get(&1), Some(&WinrateState::Ready(60)));
        assert_eq!(snapshot.winrates.get(&4), Some(&WinrateState::Pending));
        assert!(!snapshot.winrates.contains_key(&5));
        assert!(!snapshot.best.iter().any(|t| t.info.uid == 7));
    }

    #[test]
    fn auto_battle_uses_scrapbook_order_and_prefers_highest_winrate() {
        let lower = test_target(1, "lower", 2, 100, true);
        let higher = test_target(2, "higher", 2, 200, true);
        let mut si = runtime_scrapbook(vec![lower.clone(), higher.clone()]);
        set_ready(&mut si, &lower, 70);
        set_ready(&mut si, &higher, 95);
        match auto_battle_action(&si, Some(OWN_FP), ITERATIONS, 50) {
            AutoBattleAction::Attack(target) => {
                assert_eq!(target.info.uid, 2);
            }
            _ => panic!("expected attack"),
        }

        // Missing count is still the primary key.
        let high_missing = test_target(3, "high-missing", 3, 900, true);
        let low_missing = test_target(4, "low-missing", 2, 100, true);
        let mut si =
            runtime_scrapbook(vec![low_missing.clone(), high_missing.clone()]);
        set_ready(&mut si, &low_missing, 99);
        set_ready(&mut si, &high_missing, 55);
        match auto_battle_action(&si, Some(OWN_FP), ITERATIONS, 50) {
            AutoBattleAction::Attack(target) => {
                assert_eq!(target.info.uid, 3);
            }
            _ => panic!("expected attack"),
        }

        // A ready winrate below the threshold is skipped; an unknown target
        // triggers a background simulation.
        let below = test_target(5, "below", 2, 50, true);
        let unknown = test_target(6, "unknown", 2, 100, true);
        let mut si = runtime_scrapbook(vec![below.clone(), unknown.clone()]);
        set_ready(&mut si, &below, 40);
        match auto_battle_action(&si, Some(OWN_FP), ITERATIONS, 50) {
            AutoBattleAction::RequestSimulation { target_uid, .. } => {
                assert_eq!(target_uid, 6);
            }
            _ => panic!("expected simulation request"),
        }

        // Pending sorts ahead of unknown, so we wait instead of requesting.
        let pending = test_target(7, "pending", 2, 25, true);
        let unknown = test_target(8, "unknown", 2, 100, true);
        let mut si = runtime_scrapbook(vec![pending.clone(), unknown]);
        set_pending(&mut si, &pending);
        assert!(matches!(
            auto_battle_action(&si, Some(OWN_FP), ITERATIONS, 50),
            AutoBattleAction::Wait
        ));

        // A zero minimum still uses the winrate-sorted order.
        let low = test_target(9, "low", 2, 100, true);
        let high = test_target(10, "high", 2, 200, true);
        let mut si = runtime_scrapbook(vec![low.clone(), high.clone()]);
        set_ready(&mut si, &low, 60);
        set_ready(&mut si, &high, 90);
        match auto_battle_action(&si, Some(OWN_FP), ITERATIONS, 0) {
            AutoBattleAction::Attack(target) => {
                assert_eq!(target.info.uid, 10);
            }
            _ => panic!("expected attack"),
        }
    }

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
