use std::collections::{BTreeMap, HashSet};
use std::fmt;

use chrono::{DateTime, Local};
use log::debug;
use serde::{Deserialize, Serialize};
use sf_api::error::SFError;

use crate::PER_PAGE;
use crate::core::hof::{HofIndex, SharedHof, shared_hof};
use crate::model::ids::QueID;

#[derive(Debug, Clone)]
pub enum CrawlAction {
    Wait,
    InitTodo,
    Page(usize, QueID),
    Character(String, QueID),
}

impl fmt::Display for CrawlAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CrawlAction::Wait => f.write_str("Waiting"),
            CrawlAction::InitTodo => f.write_str("Inititialization"),
            CrawlAction::Page(page, _) => write!(f, "Fetch page {page}"),
            CrawlAction::Character(name, _) => write!(f, "Fetch char {name}"),
        }
    }
}

#[derive(
    Debug, Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq,
)]
pub enum CrawlingOrder {
    #[default]
    Random,
    TopDown,
    BottomUp,
}

impl CrawlingOrder {
    pub fn apply_order(&self, todo_pages: &mut [usize]) {
        match self {
            CrawlingOrder::Random => fastrand::shuffle(todo_pages),
            CrawlingOrder::TopDown => todo_pages.sort_by(|a, b| b.cmp(a)),
            CrawlingOrder::BottomUp => todo_pages.sort(),
        }
    }
}

#[allow(clippy::to_string_trait_impl)]
impl ToString for CrawlingOrder {
    fn to_string(&self) -> String {
        match self {
            CrawlingOrder::Random => crate::t!("crawling-order-random"),
            CrawlingOrder::TopDown => crate::t!("crawling-order-top-down"),
            CrawlingOrder::BottomUp => crate::t!("crawling-order-bottom-up"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrawlerError {
    Generic(Box<str>),
    NotFound,
    RateLimit,
}

impl CrawlerError {
    pub fn from_err(value: SFError) -> Self {
        if let SFError::ServerError(serr) = &value {
            match serr.as_str() {
                "too many request" | "cannot do this right now2" => {
                    return CrawlerError::RateLimit;
                }
                "player not found" => return CrawlerError::NotFound,
                _ => {}
            }
        }
        CrawlerError::Generic(value.to_string().into())
    }
}

/// One player row returned by a Hall of Fame page request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PagePlayer {
    pub name: String,
    pub level: u32,
    pub has_guild: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureOutcome {
    /// The failure was fully handled and should not trigger a relog.
    Ignore,
    /// The failure should be recorded in recent failure history.
    RecordFailure,
}

#[derive(Debug, Clone)]
pub struct WorkerQue {
    pub que_id: QueID,
    pub todo_pages: Vec<usize>,
    pub todo_accounts: Vec<String>,
    pub invalid_pages: Vec<usize>,
    pub invalid_accounts: Vec<String>,
    pub in_flight_pages: Vec<usize>,
    pub in_flight_accounts: HashSet<String>,
    pub order: CrawlingOrder,
    pub lvl_skipped_accounts: BTreeMap<u32, Vec<String>>,
    pub guild_skipped_accounts: BTreeMap<u32, Vec<String>>,
    pub only_in_guild: bool,
    pub min_level: u32,
    pub max_level: u32,
    pub self_init: bool,
}

impl WorkerQue {
    /// Select and mark the next unit of work, updating queue bookkeeping.
    pub fn next_action(&mut self) -> CrawlAction {
        while let Some(entry) = self.todo_accounts.pop() {
            if !entry.chars().all(|a| a.is_ascii_digit()) {
                self.in_flight_accounts.insert(entry.clone());
                return CrawlAction::Character(entry, self.que_id);
            }
            // Numeric names would be fetched as player ids, not names.
            self.invalid_accounts.push(entry);
        }
        if let Some(idx) = self.todo_pages.pop() {
            self.in_flight_pages.push(idx);
            return CrawlAction::Page(idx, self.que_id);
        }
        if self.self_init {
            self.self_init = false;
            return CrawlAction::InitTodo;
        }
        CrawlAction::Wait
    }

    /// Replace todo pages with `0..pages` in the current crawling order.
    pub fn init_todo(&mut self, pages: usize) {
        self.todo_pages = (0..pages).collect();
        self.order.apply_order(&mut self.todo_pages);
    }

    /// Ingest the players returned by a completed Hall of Fame page.
    pub fn apply_page(
        &mut self,
        page: usize,
        players: impl IntoIterator<Item = PagePlayer>,
    ) {
        for player in players {
            if self.only_in_guild && !player.has_guild {
                self.guild_skipped_accounts
                    .entry(player.level)
                    .or_default()
                    .push(player.name);
            } else if !(self.min_level..=self.max_level).contains(&player.level)
            {
                self.lvl_skipped_accounts
                    .entry(player.level)
                    .or_default()
                    .push(player.name);
            } else {
                self.todo_accounts.push(player.name);
            }
        }
        self.in_flight_pages.retain(|in_flight| *in_flight != page);
    }

    /// A character request succeeded; remove it from the in-flight set.
    pub fn finish_character(&mut self, name: &str) {
        self.in_flight_accounts.remove(name);
    }

    /// Mark a missing character invalid if its generation is current.
    pub fn mark_missing_character(&mut self, name: &str, que_id: QueID) {
        if self.que_id == que_id {
            self.invalid_accounts.retain(|existing| existing != name);
            self.in_flight_accounts.remove(name);
            self.invalid_accounts.push(name.to_string());
        }
    }

    /// Decide whether a failed action should be recorded in failure history.
    pub fn failure_disposition(
        &self,
        action: &CrawlAction,
        error: &CrawlerError,
    ) -> FailureOutcome {
        let ignore = match action {
            CrawlAction::Wait | CrawlAction::InitTodo => {
                matches!(error, CrawlerError::NotFound)
            }
            CrawlAction::Page(_, que_id)
            | CrawlAction::Character(_, que_id) => {
                *que_id != self.que_id
                    || matches!(
                        error,
                        CrawlerError::RateLimit | CrawlerError::NotFound
                    )
            }
        };
        if ignore {
            FailureOutcome::Ignore
        } else {
            FailureOutcome::RecordFailure
        }
    }

    /// Rate limits requeue, other failures invalidate; stale/Wait unchanged.
    pub fn apply_failure(
        &mut self,
        action: &CrawlAction,
        error: &CrawlerError,
    ) {
        let rate_limited = matches!(error, CrawlerError::RateLimit);
        match action {
            CrawlAction::Page(page, que_id) if *que_id == self.que_id => {
                self.in_flight_pages.retain(|in_flight| in_flight != page);
                if rate_limited {
                    self.todo_pages.push(*page);
                } else {
                    self.invalid_pages.push(*page);
                }
            }
            CrawlAction::Character(name, que_id) if *que_id == self.que_id => {
                self.in_flight_accounts.remove(name);
                if rate_limited {
                    self.todo_accounts.push(name.clone());
                } else {
                    self.invalid_accounts.push(name.clone());
                }
            }
            _ => {}
        }
    }

    /// Re-queue current-generation failed actions after a crawler relog.
    pub fn recover_failed_actions(
        &mut self,
        recent_failures: &mut Vec<CrawlAction>,
    ) {
        let queue_id = self.que_id;
        for action in recent_failures.drain(..) {
            match action {
                CrawlAction::Page(page, que_id) if que_id == queue_id => {
                    self.invalid_pages.retain(|existing| *existing != page);
                    self.todo_pages.push(page);
                }
                CrawlAction::Character(name, que_id) if que_id == queue_id => {
                    self.invalid_accounts.retain(|existing| *existing != name);
                    self.todo_accounts.push(name);
                }
                _ => {}
            }
        }
    }

    /// Update the level bounds and re-queue previously skipped accounts that
    /// now fall within the new range.
    pub fn set_min_max(&mut self, min: u32, max: u32) {
        self.min_level = min.max(1);
        self.max_level = max.max(min).min(9999);

        debug!("Changed MinMax to {}/{}", self.min_level, self.max_level);

        for (lvl, mut todo) in std::mem::take(&mut self.lvl_skipped_accounts) {
            if (self.min_level..=self.max_level).contains(&lvl) {
                self.todo_accounts.append(&mut todo);
            } else {
                self.lvl_skipped_accounts.insert(lvl, todo);
            }
        }
    }

    pub fn set_only_in_guild(&mut self, only_in_guild: bool) {
        self.only_in_guild = only_in_guild;
        if !only_in_guild {
            self.drain_guild_skipped();
        }
    }

    pub fn set_order(&mut self, order: CrawlingOrder) {
        self.order = order;
        order.apply_order(&mut self.todo_pages);
    }

    /// Re-queue guild-skipped accounts by current `min_level..=max_level`.
    pub fn drain_guild_skipped(&mut self) {
        for (lvl, mut names) in std::mem::take(&mut self.guild_skipped_accounts)
        {
            if (self.min_level..=self.max_level).contains(&lvl) {
                self.todo_accounts.append(&mut names);
            } else {
                self.lvl_skipped_accounts
                    .entry(lvl)
                    .or_default()
                    .append(&mut names);
            }
        }
    }

    /// Queue unseen names, preserving priority order for `next_action`.
    pub fn enqueue_accounts(
        &mut self,
        names: impl IntoIterator<Item = String>,
    ) -> bool {
        let mut added = Vec::new();
        for name in names {
            let known = self.todo_accounts.contains(&name)
                || self.invalid_accounts.contains(&name)
                || self.in_flight_accounts.contains(&name);
            if !known && !added.contains(&name) {
                added.push(name);
            }
        }
        let changed = !added.is_empty();
        self.todo_accounts.extend(added.into_iter().rev());
        changed
    }

    pub fn count_remaining(&self) -> usize {
        (self.todo_pages.len() + self.in_flight_pages.len()) * PER_PAGE
            + self.todo_accounts.len()
            + self.in_flight_accounts.len()
    }
}

/// Complete crawl job data (queue + indexed Hall of Fame results). Runtime
/// handles live outside this type in `CrawlingStatus`.
#[derive(Debug, Clone)]
pub struct CrawlJobState {
    pub que: WorkerQue,
    pub hof: SharedHof,
    pub last_update: DateTime<Local>,
    pub recent_failures: Vec<CrawlAction>,
}

impl CrawlJobState {
    pub fn new(que: WorkerQue, hof: HofIndex) -> Self {
        Self {
            que,
            hof: shared_hof(hof),
            last_update: Local::now(),
            recent_failures: Vec::new(),
        }
    }

    /// Apply restored job data, preserving live settings and runtime state.
    pub fn apply_restore(&mut self, restored: CrawlJobState) {
        self.que.que_id = restored.que.que_id;
        self.que.todo_accounts = restored.que.todo_accounts;
        self.que.todo_pages = restored.que.todo_pages;
        self.que.invalid_accounts = restored.que.invalid_accounts;
        self.que.invalid_pages = restored.que.invalid_pages;
        self.que.order.apply_order(&mut self.que.todo_pages);
        self.que.lvl_skipped_accounts.clear();
        self.que.guild_skipped_accounts.clear();
        self.que.in_flight_pages = Vec::new();
        self.que.in_flight_accounts = Default::default();
        let restored_hof = restored.hof.read().unwrap().clone();
        *self.hof.write().unwrap() = restored_hof;
        self.last_update = Local::now();
        self.recent_failures.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::CrawlAction::{Character, InitTodo, Page, Wait};
    use super::CrawlerError::{Generic, NotFound, RateLimit};
    use super::FailureOutcome::{Ignore, RecordFailure};
    use super::*;
    use crate::core::hof::CharacterInfo;

    fn queue_with(pages: Vec<usize>, accounts: Vec<String>) -> WorkerQue {
        WorkerQue {
            que_id: QueID::new(),
            todo_pages: pages,
            todo_accounts: accounts,
            invalid_pages: vec![],
            invalid_accounts: vec![],
            in_flight_pages: vec![],
            in_flight_accounts: HashSet::new(),
            order: CrawlingOrder::Random,
            lvl_skipped_accounts: BTreeMap::new(),
            guild_skipped_accounts: BTreeMap::new(),
            only_in_guild: false,
            min_level: 0,
            max_level: 9999,
            self_init: false,
        }
    }

    fn names(values: &[&str]) -> Vec<String> {
        values.iter().map(|s| s.to_string()).collect()
    }

    fn page_player(name: &str, level: u32, has_guild: bool) -> PagePlayer {
        PagePlayer {
            name: name.to_string(),
            level,
            has_guild,
        }
    }

    fn character(uid: u32, name: &str) -> CharacterInfo {
        CharacterInfo {
            equipment: vec![],
            name: name.to_string(),
            uid,
            level: 150,
            stats: Some(100),
            fetch_date: None,
            class: None,
            fighter: None,
        }
    }

    #[test]
    fn next_action_and_count_remaining_track_in_flight_work() {
        let mut que = queue_with(vec![0, 1], names(&["Alice", "12345", "Bob"]));
        assert_eq!(que.count_remaining(), 2 * PER_PAGE + 3);
        assert!(matches!(que.next_action(), Character(n, _) if n == "Bob"));
        // Popping a character into in-flight keeps the remaining count equal.
        assert_eq!(que.count_remaining(), 2 * PER_PAGE + 3);
        // Numeric names are moved to invalid instead of being fetched.
        assert!(matches!(que.next_action(), Character(n, _) if n == "Alice"));
        assert_eq!(que.invalid_accounts, vec!["12345".to_string()]);
        assert_eq!(que.count_remaining(), 2 * PER_PAGE + 2);
        assert!(matches!(que.next_action(), Page(1, _)));
        assert!(matches!(que.next_action(), Page(0, _)));
        assert_eq!(que.count_remaining(), 2 * PER_PAGE + 2);
        assert!(matches!(que.next_action(), Wait));
        assert!(matches!(que.next_action(), Wait));
        que.self_init = true;
        assert!(matches!(que.next_action(), InitTodo));
        assert!(!que.self_init);
    }
    #[test]
    fn apply_page_filters_guild_and_level_and_completes_page() {
        let mut que = queue_with(vec![], vec![]);
        que.min_level = 10;
        que.max_level = 200;
        que.only_in_guild = true;
        que.in_flight_pages.push(5);
        que.apply_page(
            5,
            [
                page_player("valid", 150, true),
                page_player("no-guild", 150, false),
                page_player("too-low", 5, true),
                page_player("too-high", 2000, true),
            ],
        );
        assert!(que.in_flight_pages.is_empty());
        assert_eq!(que.todo_accounts, names(&["valid"]));
        assert_eq!(que.guild_skipped_accounts[&150], names(&["no-guild"]));
        assert_eq!(que.lvl_skipped_accounts[&5], names(&["too-low"]));
        assert_eq!(que.lvl_skipped_accounts[&2000], names(&["too-high"]));
    }
    #[test]
    fn min_max_and_guild_changes_requeue_skipped_accounts() {
        let mut que = queue_with(vec![], vec![]);
        que.min_level = 50;
        que.max_level = 100;
        que.lvl_skipped_accounts = BTreeMap::from([
            (10, names(&["a"])),
            (120, names(&["c"])),
            (200, names(&["d"])),
        ]);
        que.set_min_max(70, 150);
        assert_eq!(que.min_level, 70);
        assert_eq!(que.max_level, 150);
        let mut todo = que.todo_accounts.clone();
        todo.sort();
        assert_eq!(todo, names(&["c"]));
        assert!(que.lvl_skipped_accounts.contains_key(&10));
        assert!(que.lvl_skipped_accounts.contains_key(&200));
        assert!(!que.lvl_skipped_accounts.contains_key(&120));
        que.min_level = 50;
        que.max_level = 100;
        que.only_in_guild = true;
        que.guild_skipped_accounts =
            BTreeMap::from([(50, names(&["g1"])), (150, names(&["g2"]))]);
        que.set_only_in_guild(false);
        assert!(!que.only_in_guild);
        let mut todo = que.todo_accounts.clone();
        todo.sort();
        assert_eq!(todo, names(&["c", "g1"]));
        assert_eq!(que.lvl_skipped_accounts[&150], names(&["g2"]));
        assert!(que.guild_skipped_accounts.is_empty());
    }
    #[test]
    fn order_changes_and_init_todo_apply_ordering() {
        let mut que = queue_with(vec![0, 1, 2], vec![]);
        que.set_order(CrawlingOrder::TopDown);
        assert_eq!(que.todo_pages, vec![2, 1, 0]);
        que.set_order(CrawlingOrder::BottomUp);
        assert_eq!(que.todo_pages, vec![0, 1, 2]);
        que.order = CrawlingOrder::TopDown;
        que.todo_pages.clear();
        que.init_todo(3);
        assert_eq!(que.todo_pages, vec![2, 1, 0]);
        que.order = CrawlingOrder::BottomUp;
        que.init_todo(3);
        assert_eq!(que.todo_pages, vec![0, 1, 2]);
    }
    #[test]
    fn failure_transitions_distinguish_rate_limit_stale_and_invalid() {
        let mut que = queue_with(vec![], vec![]);
        let old_id = QueID::new();
        assert_ne!(old_id, que.que_id);
        let boom = Generic("boom".into());
        // Rate-limited page/failed character are requeued and not recorded.
        que.in_flight_pages.push(3);
        let page = Page(3, que.que_id);
        que.apply_failure(&page, &RateLimit);
        assert_eq!(que.failure_disposition(&page, &RateLimit), Ignore);
        assert_eq!(que.todo_pages, vec![3]);
        assert!(que.in_flight_pages.is_empty());
        assert!(que.invalid_pages.is_empty());
        // Generic page failure invalidates the page and records a failure.
        que.in_flight_pages.push(4);
        let page = Page(4, que.que_id);
        que.apply_failure(&page, &boom);
        assert_eq!(que.failure_disposition(&page, &boom), RecordFailure);
        assert_eq!(que.invalid_pages, vec![4]);
        assert!(que.todo_pages.len() == 1);
        // Character not-found invalidates the account but is not recorded.
        que.in_flight_accounts.insert("gone".to_string());
        let gone = Character("gone".to_string(), que.que_id);
        que.apply_failure(&gone, &NotFound);
        assert_eq!(que.failure_disposition(&gone, &NotFound), Ignore);
        assert_eq!(que.invalid_accounts, names(&["gone"]));
        // Stale generation actions are ignored and do not mutate the queue.
        let before_pages = que.todo_pages.clone();
        let before_invalid = que.invalid_pages.clone();
        let old = Generic("old".into());
        que.apply_failure(&Page(8, old_id), &old);
        let old_char = Character("old".to_string(), old_id);
        assert_eq!(que.failure_disposition(&old_char, &old), Ignore);
        assert_eq!(que.todo_pages, before_pages);
        assert_eq!(que.invalid_pages, before_invalid);
        // Wait/InitTodo only record generic failures.
        assert_eq!(que.failure_disposition(&Wait, &boom), RecordFailure);
        assert_eq!(que.failure_disposition(&InitTodo, &NotFound), Ignore);
    }
    #[test]
    fn missing_and_finished_character_bookkeeping() {
        let mut que = queue_with(vec![], vec![]);
        let old_id = QueID::new();
        que.in_flight_accounts.insert("missing".to_string());
        // Stale completion does not mutate the queue.
        que.mark_missing_character("missing", old_id);
        assert!(que.in_flight_accounts.contains("missing"));
        assert!(que.invalid_accounts.is_empty());
        que.mark_missing_character("missing", que.que_id);
        assert!(!que.in_flight_accounts.contains("missing"));
        assert_eq!(que.invalid_accounts, names(&["missing"]));
        que.in_flight_accounts.insert("ok".to_string());
        que.finish_character("ok");
        assert!(!que.in_flight_accounts.contains("ok"));
    }
    #[test]
    fn recovery_requeues_only_current_generation_failures() {
        let mut que = queue_with(vec![], vec![]);
        let stale = QueID::new();
        assert_ne!(stale, que.que_id);
        que.invalid_pages = vec![3, 4];
        que.invalid_accounts = names(&["bad", "ok"]);
        let mut recent = vec![
            Page(3, que.que_id),
            Page(4, stale),
            Character("bad".to_string(), que.que_id),
            Character("ok".to_string(), stale),
            Wait,
            InitTodo,
        ];
        que.recover_failed_actions(&mut recent);
        assert!(recent.is_empty());
        assert_eq!(que.invalid_pages, vec![4]);
        assert_eq!(que.invalid_accounts, names(&["ok"]));
        assert_eq!(que.todo_pages, vec![3]);
        assert_eq!(que.todo_accounts, names(&["bad"]));
    }
    #[test]
    fn enqueue_accounts_skips_duplicates_in_todo_invalid_and_in_flight() {
        let mut que = queue_with(vec![], names(&["todo"]));
        que.invalid_accounts = names(&["bad"]);
        que.in_flight_accounts.insert("flight".to_string());
        let changed = que
            .enqueue_accounts(names(&["new", "todo", "bad", "flight", "new"]));
        assert!(changed);
        assert_eq!(que.todo_accounts, names(&["todo", "new"]));
        assert!(!que.enqueue_accounts(names(&["todo", "new", "bad"])));
    }
    #[test]
    fn enqueue_accounts_preserves_input_priority_order() {
        let mut que = queue_with(vec![], vec![]);
        assert!(
            que.enqueue_accounts(names(&["best", "second", "third", "best",]))
        );
        for expected in ["best", "second", "third"] {
            assert!(matches!(
                que.next_action(),
                Character(name, _) if name == expected
            ));
        }
        assert!(matches!(que.next_action(), Wait));
    }
    #[test]
    fn apply_restore_preserves_live_settings_and_replaces_job_data() {
        let mut live_que = queue_with(vec![], names(&["live"]));
        live_que.order = CrawlingOrder::BottomUp;
        live_que.min_level = 30;
        live_que.max_level = 90;
        live_que.only_in_guild = true;
        live_que.self_init = true;
        live_que.lvl_skipped_accounts =
            BTreeMap::from([(20, names(&["kept"]))]);
        live_que.in_flight_pages = vec![7];
        live_que.in_flight_accounts.insert("inflight".to_string());
        live_que.guild_skipped_accounts =
            BTreeMap::from([(50, names(&["guild"]))]);
        let mut live_hof = HofIndex::default();
        live_hof.insert(character(1, "live"));
        let mut live = CrawlJobState::new(live_que, live_hof);
        live.recent_failures.push(Wait);
        let old_update = live.last_update;
        let mut restored_que = queue_with(vec![4, 5], names(&["restored"]));
        restored_que.order = CrawlingOrder::TopDown;
        restored_que.invalid_pages = vec![9];
        restored_que.invalid_accounts = names(&["bad"]);
        restored_que.min_level = 1;
        restored_que.max_level = 9999;
        restored_que.only_in_guild = false;
        let mut restored_hof = HofIndex::default();
        restored_hof.insert(character(2, "restored"));
        let restored_id = restored_que.que_id;
        let restored = CrawlJobState::new(restored_que, restored_hof);
        live.apply_restore(restored);
        // Restored job data.
        assert_eq!(live.que.que_id, restored_id);
        assert_eq!(live.que.todo_accounts, names(&["restored"]));
        assert_eq!(live.que.todo_pages, vec![4, 5]);
        assert_eq!(live.que.invalid_pages, vec![9]);
        assert_eq!(live.que.invalid_accounts, names(&["bad"]));
        assert!(live.que.lvl_skipped_accounts.is_empty());
        assert!(live.que.guild_skipped_accounts.is_empty());
        assert!(live.que.in_flight_pages.is_empty());
        assert!(live.que.in_flight_accounts.is_empty());
        assert!(live.hof.read().unwrap().player_info.contains_key(&2));
        assert!(!live.hof.read().unwrap().player_info.contains_key(&1));
        assert!(live.recent_failures.is_empty());
        assert!(live.last_update >= old_update);
        // Live settings preserved.
        assert_eq!(live.que.order, CrawlingOrder::BottomUp);
        assert_eq!(live.que.min_level, 30);
        assert_eq!(live.que.max_level, 90);
        assert!(live.que.only_in_guild);
        assert!(live.que.self_init);
    }
}
