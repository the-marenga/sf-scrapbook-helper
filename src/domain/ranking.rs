use std::collections::HashSet;

use nohash_hasher::IntMap;
use sf_api::gamestate::unlockables::EquipmentIdent;

use super::hof::{CharacterInfo, HofIndex};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone)]
pub struct AttackTarget {
    pub missing: usize,
    pub info: CharacterInfo,
}

impl AttackTarget {
    pub fn is_old(&self) -> bool {
        self.info.is_old()
    }
}

pub fn calc_per_player_count(
    hof: &HofIndex,
    scrapbook: &HashSet<EquipmentIdent>,
    max_level: u16,
    max_attributes: u32,
    blacklist: &IntMap<u32, (String, usize)>,
    blacklist_threshold: usize,
) -> IntMap<u32, usize> {
    let mut per_player_counts = IntMap::default();
    per_player_counts.reserve(hof.player_info.len());

    for (eq, players) in hof.equipment.iter() {
        if scrapbook.contains(eq) || eq.model_id >= 100 {
            continue;
        }
        for player in players.iter() {
            *per_player_counts.entry(*player).or_insert(0) += 1;
        }
    }

    per_player_counts.retain(|player_uid, _| {
        let Some(info) = hof.player_info.get(player_uid) else {
            return false;
        };

        if info.level > max_level {
            return false;
        }

        if info.stats.unwrap_or_default() > max_attributes {
            return false;
        }

        if let Some((_, lost)) = blacklist.get(&info.uid)
            && *lost >= blacklist_threshold.max(1)
        {
            return false;
        }
        true
    });
    per_player_counts
}

pub fn find_best(
    per_player_counts: &IntMap<u32, usize>,
    player_info: &IntMap<u32, CharacterInfo>,
    max_out: usize,
    invalid: &HashSet<&str>,
) -> Vec<AttackTarget> {
    // Prune the counts to make computation faster
    let mut max = 1;
    let mut counts = [(); 10].map(|_| vec![]);
    for (player, count) in per_player_counts.iter().map(|a| (*a.0, *a.1)) {
        if max_out == 1 && count < max || count == 0 {
            continue;
        }
        max = max.max(count);
        counts[(count - 1).clamp(0, 9)].push(player);
    }

    let mut best_players = Vec::new();
    for (count, players) in counts.iter().enumerate().rev() {
        best_players.extend(
            players
                .iter()
                .flat_map(|a| player_info.get(a))
                .filter(|a| !invalid.contains(&a.name.as_str()))
                .map(|a| AttackTarget {
                    missing: count + 1,
                    info: a.to_owned(),
                }),
        );
        if best_players.len() >= max_out {
            break;
        }
    }
    best_players.sort_by(|a, b| b.cmp(a));
    best_players.truncate(max_out);

    best_players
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
        let blacklist =
            IntMap::from_iter([(5, ("blacklisted".to_string(), 2))]);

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
        let blacklist = IntMap::default();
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
}
