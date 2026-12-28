use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use foldhash::fast::RandomState;
use sf_api::gamestate::unlockables::EquipmentIdent;

use super::hof::{CharacterInfo, HofIndex, PlayerIndex};

const DENSE_COUNTS_MAX_UID: u32 = 8_000_000;

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct AttackTarget {
    pub missing: usize,
    pub info: CharacterInfo,
}

fn compare_selection_best_first(
    a_missing: usize,
    a: &CharacterInfo,
    b_missing: usize,
    b: &CharacterInfo,
) -> Ordering {
    b_missing
        .cmp(&a_missing)
        .then_with(|| a.level.cmp(&b.level))
        .then_with(|| b.name.cmp(&a.name))
        .then_with(|| b.uid.cmp(&a.uid))
}

fn compare_display_best_first(
    a_missing: usize,
    a: &CharacterInfo,
    b_missing: usize,
    b: &CharacterInfo,
) -> Ordering {
    b_missing
        .cmp(&a_missing)
        .then_with(|| {
            a.stats
                .unwrap_or(u32::MAX)
                .cmp(&b.stats.unwrap_or(u32::MAX))
        })
        .then_with(|| a.level.cmp(&b.level))
        .then_with(|| b.name.cmp(&a.name))
        .then_with(|| b.uid.cmp(&a.uid))
}

impl PartialOrd for AttackTarget {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for AttackTarget {
    fn cmp(&self, other: &Self) -> Ordering {
        compare_display_best_first(
            self.missing, &self.info, other.missing, &other.info,
        )
    }
}

impl AttackTarget {
    pub fn is_old(&self) -> bool {
        self.info.is_old()
    }
}

#[derive(Debug, Clone)]
pub struct PlayerCounts {
    inner: CountsInner,
}

#[derive(Debug, Clone)]
enum CountsInner {
    Dense { values: Vec<u16>, touched: Vec<u32> },
    Sparse(HashMap<u32, u16, RandomState>),
}

impl PlayerCounts {
    fn new(player_info: &PlayerIndex) -> Self {
        let inner = match player_info.max_uid() {
            Some(max_uid)
                if player_info.is_dense()
                    && max_uid <= DENSE_COUNTS_MAX_UID =>
            {
                CountsInner::Dense {
                    values: vec![0; max_uid as usize + 1],
                    touched: Vec::new(),
                }
            }
            _ => CountsInner::Sparse(HashMap::with_hasher(
                RandomState::default(),
            )),
        };
        Self { inner }
    }

    fn increment(&mut self, uid: u32) {
        match &mut self.inner {
            CountsInner::Dense { values, touched } => {
                let idx = uid as usize;
                if idx >= values.len() {
                    values.resize(idx + 1, 0);
                }
                if values[idx] == 0 {
                    touched.push(uid);
                }
                values[idx] += 1;
            }
            CountsInner::Sparse(map) => {
                *map.entry(uid).or_insert(0) += 1;
            }
        }
    }

    pub(crate) fn decrement(&mut self, uid: u32) {
        match &mut self.inner {
            CountsInner::Dense { values, .. } => {
                let Some(slot) = values.get_mut(uid as usize) else {
                    return;
                };
                if *slot > 0 {
                    *slot -= 1;
                }
            }
            CountsInner::Sparse(map) => {
                let remove = if let Some(count) = map.get_mut(&uid) {
                    *count = count.saturating_sub(1);
                    *count == 0
                } else {
                    false
                };
                if remove {
                    map.remove(&uid);
                }
            }
        }
    }

    fn retain(&mut self, mut keep: impl FnMut(u32) -> bool) {
        match &mut self.inner {
            CountsInner::Dense { values, touched } => {
                let mut write_idx = 0;
                for read_idx in 0..touched.len() {
                    let uid = touched[read_idx];
                    let idx = uid as usize;
                    if values[idx] > 0 && keep(uid) {
                        touched[write_idx] = uid;
                        write_idx += 1;
                    } else {
                        values[idx] = 0;
                    }
                }
                touched.truncate(write_idx);
            }
            CountsInner::Sparse(map) => {
                map.retain(|&uid, count| *count > 0 && keep(uid));
            }
        }
    }

    pub fn get(&self, uid: &u32) -> Option<&u16> {
        match &self.inner {
            CountsInner::Dense { values, .. } => {
                values.get(*uid as usize).filter(|&&count| count > 0)
            }
            CountsInner::Sparse(map) => map.get(uid),
        }
    }

    pub fn contains_key(&self, uid: &u32) -> bool {
        self.get(uid).is_some()
    }

    pub fn len(&self) -> usize {
        match &self.inner {
            CountsInner::Dense { touched, .. } => touched.len(),
            CountsInner::Sparse(map) => map.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(crate) fn prune_zero(&mut self) {
        match &mut self.inner {
            CountsInner::Dense { values, touched } => {
                let mut write_idx = 0;
                for read_idx in 0..touched.len() {
                    let uid = touched[read_idx];
                    if values[uid as usize] > 0 {
                        touched[write_idx] = uid;
                        write_idx += 1;
                    }
                }
                touched.truncate(write_idx);
            }
            CountsInner::Sparse(map) => {
                map.retain(|_, count| *count > 0);
            }
        }
    }

    fn iter(&self) -> Box<dyn Iterator<Item = (u32, u16)> + '_> {
        match &self.inner {
            CountsInner::Dense { values, touched } => {
                Box::new(touched.iter().filter_map(move |&uid| {
                    let count = values[uid as usize];
                    (count > 0).then_some((uid, count))
                }))
            }
            CountsInner::Sparse(map) => {
                Box::new(map.iter().map(|(&uid, &count)| (uid, count)))
            }
        }
    }
}

pub fn calc_per_player_count(
    hof: &HofIndex,
    scrapbook: &HashSet<EquipmentIdent>,
    max_level: u16,
    max_attributes: u32,
    blacklist: &HashMap<u32, (String, usize)>,
    blacklist_threshold: usize,
) -> PlayerCounts {
    let mut per_player_counts = PlayerCounts::new(&hof.player_info);

    for (eq, players) in hof.equipment.iter() {
        if scrapbook.contains(eq) || eq.model_id >= 100 {
            continue;
        }
        for player in players.iter() {
            per_player_counts.increment(*player);
        }
    }

    let check_blacklist = !blacklist.is_empty();
    let threshold = blacklist_threshold.max(1);
    per_player_counts.retain(|player_uid| {
        let Some(info) = hof.player_info.get(&player_uid) else {
            return false;
        };

        if info.level > max_level {
            return false;
        }

        if info.stats.unwrap_or_default() > max_attributes {
            return false;
        }

        if check_blacklist
            && let Some((_, lost)) = blacklist.get(&info.uid)
            && *lost >= threshold
        {
            return false;
        }
        true
    });
    per_player_counts
}

pub fn find_best(
    per_player_counts: &PlayerCounts,
    player_info: &PlayerIndex,
    max_out: usize,
    invalid: &HashSet<&str>,
) -> Vec<AttackTarget> {
    if per_player_counts.is_empty() || max_out == 0 {
        return Vec::new();
    }
    let mut buckets = [(); 10].map(|_| vec![]);
    for (player, count) in per_player_counts.iter() {
        if count == 0 {
            continue;
        }
        buckets[(count as usize - 1).clamp(0, 9)].push(player);
    }

    let mut candidates: Vec<(usize, &CharacterInfo)> = Vec::new();
    for (bucket, players) in buckets.iter().enumerate().rev() {
        let missing = bucket + 1;
        candidates.extend(players.iter().filter_map(|player| {
            let info = player_info.get(player)?;
            if invalid.contains(info.name.as_str()) {
                return None;
            }
            Some((missing, info))
        }));
        if candidates.len() >= max_out {
            break;
        }
    }
    let select_cmp = |a: &(usize, &CharacterInfo),
                      b: &(usize, &CharacterInfo)| {
        compare_selection_best_first(a.0, a.1, b.0, b.1)
    };
    if candidates.len() > max_out {
        candidates.select_nth_unstable_by(max_out, select_cmp);
        candidates.truncate(max_out);
    }
    candidates.sort_unstable_by(|a, b| {
        compare_display_best_first(a.0, a.1, b.0, b.1)
    });
    candidates
        .into_iter()
        .map(|(missing, info)| AttackTarget {
            missing,
            info: info.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(model_id: u16) -> EquipmentIdent {
        EquipmentIdent {
            class: None,
            typ: sf_api::gamestate::items::EquipmentSlot::Hat,
            model_id,
            color: 0,
        }
    }

    fn character(
        uid: u32,
        name: &str,
        level: u16,
        stats: u32,
        models: &[u16],
    ) -> CharacterInfo {
        CharacterInfo {
            equipment: models.iter().copied().map(item).collect(),
            name: name.to_string(),
            uid,
            level,
            stats: Some(stats),
            fetch_date: None,
            class: None,
            fighter: None,
        }
    }

    fn hof_with(players: &[CharacterInfo]) -> HofIndex {
        let mut hof = HofIndex::default();
        for p in players {
            hof.insert(p.clone());
        }
        hof
    }

    #[test]
    fn ranking_counts_only_uncollected_valid_items_and_filters_players() {
        let hof = hof_with(&[
            // Valid: two missing items (models 1, 2).
            character(1, "valid", 100, 500, &[1, 2]),
            // Has model 3 collected, model 4 is >= 100 (ignored), model 2
            // missing.
            character(2, "partial", 100, 500, &[2, 3, 100]),
            // Too high level.
            character(3, "too-high", 200, 500, &[1, 2]),
            // Too many attributes.
            character(4, "too-many-stats", 100, 900, &[1, 2]),
            // Blacklisted.
            character(5, "blacklisted", 100, 500, &[1, 2]),
        ]);
        let scrapbook: HashSet<EquipmentIdent> =
            [item(3)].into_iter().collect();
        let blacklist = HashMap::from([(5, ("blacklisted".to_string(), 2))]);

        let counts =
            calc_per_player_count(&hof, &scrapbook, 150, 600, &blacklist, 2);

        assert_eq!(counts.get(&1), Some(&2));
        // model 2 missing; model 3 in scrapbook; model 4 and 100 are >= 100.
        assert_eq!(counts.get(&2), Some(&1));
        assert!(!counts.contains_key(&3));
        assert!(!counts.contains_key(&4));
        assert!(!counts.contains_key(&5));

        // A higher threshold keeps the blacklisted player.
        let counts =
            calc_per_player_count(&hof, &scrapbook, 150, 600, &blacklist, 3);
        assert_eq!(counts.get(&5), Some(&2));
    }

    #[test]
    fn find_best_orders_by_missing_then_ignores_invalid_and_respects_limit() {
        let hof = hof_with(&[
            character(1, "one-missing", 100, 100, &[1]),
            character(2, "three-missing", 90, 100, &[1, 2, 3]),
            character(3, "invalid", 110, 100, &[1, 2, 3, 4]),
        ]);
        let empty = HashSet::new();
        let blacklist = HashMap::default();
        let counts =
            calc_per_player_count(&hof, &empty, 150, 999, &blacklist, 2);

        let invalid: HashSet<&str> = ["invalid"].into_iter().collect();
        let best = find_best(&counts, &hof.player_info, 2, &invalid);
        assert_eq!(best.len(), 2);
        assert_eq!(best[0].info.name, "three-missing");
        assert_eq!(best[0].missing, 3);
        assert_eq!(best[1].info.name, "one-missing");
        assert_eq!(best[1].missing, 1);

        let best = find_best(&counts, &hof.player_info, 1, &invalid);
        assert_eq!(best[0].info.name, "three-missing");
        assert_eq!(best[0].missing, 3);
    }
    #[test]
    fn sparse_counts_are_used_for_sparse_player_index() {
        let mut hof = HofIndex::default();
        hof.insert(character(10_000_000, "far-away", 100, 500, &[1, 2]));
        let scrapbook = HashSet::new();
        let blacklist = HashMap::default();
        let counts =
            calc_per_player_count(&hof, &scrapbook, 150, 600, &blacklist, 2);
        assert!(matches!(counts.inner, CountsInner::Sparse(_)));
        assert_eq!(counts.get(&10_000_000), Some(&2));
        assert_eq!(counts.len(), 1);
        assert_eq!(counts.iter().collect::<Vec<_>>(), vec![(10_000_000, 2)]);
    }

    #[test]
    fn dense_counts_iterate_only_touched_entries_after_retain() {
        let hof = hof_with(&[
            character(1, "kept", 100, 500, &[1, 2]),
            character(2, "too-high", 200, 500, &[1]),
            character(3, "kept-two", 100, 500, &[2]),
        ]);
        let scrapbook = HashSet::new();
        let blacklist = HashMap::default();
        let counts =
            calc_per_player_count(&hof, &scrapbook, 150, 600, &blacklist, 2);
        assert!(matches!(counts.inner, CountsInner::Dense { .. }));
        assert_eq!(counts.len(), 2);
        let mut entries = counts.iter().collect::<Vec<_>>();
        entries.sort_unstable();
        assert_eq!(entries, vec![(1, 2), (3, 1)]);
    }
    #[test]
    fn find_best_uses_canonical_ranking_order_and_top_k() {
        let hof = hof_with(&[
            character(1, "a", 100, 200, &[1, 2]),
            character(2, "b", 100, 100, &[1, 2]),
            character(3, "c", 90, 100, &[1, 2]),
            character(4, "z", 90, 100, &[1, 2]),
            character(5, "low", 100, 50, &[1, 2]),
        ]);
        let scrapbook = HashSet::new();
        let blacklist = HashMap::default();
        let counts =
            calc_per_player_count(&hof, &scrapbook, 150, 600, &blacklist, 2);
        let invalid = HashSet::new();

        // Top-K selection ignores stats so membership stays stable while
        // stats are refreshed: level 90, lexicographically larger name.
        let best = find_best(&counts, &hof.player_info, 2, &invalid);
        assert_eq!(best.len(), 2);
        assert_eq!(best[0].info.name, "z");
        assert_eq!(best[1].info.name, "c");

        // Output is ordered for display with stats as a secondary key.
        let all = find_best(&counts, &hof.player_info, 10, &invalid);
        let names: Vec<&str> =
            all.iter().map(|target| target.info.name.as_str()).collect();
        assert_eq!(names, vec!["low", "z", "c", "b", "a"]);
    }

    #[test]
    fn find_best_sorts_unknown_stats_after_known_stats() {
        let mut hof = HofIndex::default();
        hof.insert(character(1, "known", 100, 100, &[1]));
        let mut unknown = character(2, "unknown", 100, 0, &[1]);
        unknown.stats = None;
        hof.insert(unknown);
        let scrapbook = HashSet::new();
        let blacklist = HashMap::default();
        let counts =
            calc_per_player_count(&hof, &scrapbook, 150, 600, &blacklist, 2);
        let invalid = HashSet::new();
        let best = find_best(&counts, &hof.player_info, 2, &invalid);
        let names: Vec<&str> = best
            .iter()
            .map(|target| target.info.name.as_str())
            .collect();
        assert_eq!(names, vec!["known", "unknown"]);
    }

    #[test]
    fn find_best_single_result_keeps_lower_count_when_higher_is_invalid() {
        let hof = hof_with(&[
            character(1, "valid", 100, 100, &[1]),
            character(2, "filler", 100, 100, &[1]),
            character(3, "invalid", 110, 100, &[1, 2, 3]),
            character(4, "filler2", 100, 100, &[1]),
        ]);
        let mut counts = PlayerCounts::new(&hof.player_info);
        assert!(matches!(counts.inner, CountsInner::Dense { .. }));
        // Insert the higher count first so the old max_out == 1 pruning
        // would have discarded the lower valid candidate.
        for _ in 0..3 {
            counts.increment(3);
        }
        counts.increment(1);
        let invalid: HashSet<&str> = ["invalid"].into_iter().collect();
        let best = find_best(&counts, &hof.player_info, 1, &invalid);
        assert_eq!(best.len(), 1);
        assert_eq!(best[0].info.name, "valid");
        assert_eq!(best[0].missing, 1);
    }
    #[test]
    fn prune_zero_removes_dead_touched_entries() {
        let hof = hof_with(&[
            character(1, "one", 100, 100, &[1]),
            character(2, "two", 100, 100, &[1]),
            character(3, "three", 100, 100, &[1]),
            character(4, "four", 100, 100, &[1]),
        ]);
        let mut counts = PlayerCounts::new(&hof.player_info);
        assert!(matches!(counts.inner, CountsInner::Dense { .. }));
        for uid in 1..=4 {
            counts.increment(uid);
        }
        counts.decrement(2);
        counts.decrement(4);
        counts.decrement(4);
        assert_eq!(counts.len(), 4);
        counts.prune_zero();
        assert_eq!(counts.len(), 2);
        assert_eq!(counts.get(&2), None);
        assert_eq!(counts.get(&4), None);
        let mut entries = counts.iter().collect::<Vec<_>>();
        entries.sort_unstable();
        assert_eq!(entries, vec![(1, 1), (3, 1)]);
    }
}
