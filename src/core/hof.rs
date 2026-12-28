use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, RwLock};

use chrono::{NaiveDate, Utc};
use foldhash::fast::RandomState;
use serde::{Deserialize, Serialize};
use sf_api::gamestate::character::Class;
use sf_api::gamestate::unlockables::EquipmentIdent;
use sf_api::simulate::Fighter;

pub const EQ_CUTOFF: usize = 4;
pub const NAKED_MIN_LEVEL: u16 = 100;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CharacterInfo {
    pub equipment: Vec<EquipmentIdent>,
    pub name: String,
    pub uid: u32,
    pub level: u16,
    #[serde(skip)]
    pub stats: Option<u32>,
    #[serde(skip)]
    pub fetch_date: Option<NaiveDate>,
    #[serde(skip)]
    pub class: Option<Class>,
    #[serde(skip)]
    pub fighter: Option<Arc<Fighter>>,
}

impl PartialEq for CharacterInfo {
    fn eq(&self, other: &Self) -> bool {
        self.equipment == other.equipment
            && self.name == other.name
            && self.uid == other.uid
            && self.level == other.level
            && self.stats == other.stats
            && self.fetch_date == other.fetch_date
            && self.class == other.class
    }
}

impl Eq for CharacterInfo {}

impl CharacterInfo {
    pub fn is_old(&self) -> bool {
        self.fetch_date.unwrap_or_default() < Utc::now().date_naive()
    }
}

impl PartialOrd for CharacterInfo {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CharacterInfo {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .level
            .cmp(&self.level)
            .then_with(|| self.name.cmp(&other.name))
            .then_with(|| self.uid.cmp(&other.uid))
    }
}

pub type EquipmentIndex = HashMap<EquipmentIdent, Vec<u32>, RandomState>;

const DENSE_MAX_UID: u32 = 4_000_000;
const DENSE_DENSITY_NUM: usize = 3;
const DENSE_DENSITY_DEN: usize = 4;

/// UID-indexed player store. Switches to a dense array when UIDs are dense
/// enough to make it worthwhile, otherwise falls back to a sparse map so
/// sparse servers and large future UIDs do not waste memory.
#[derive(Debug, Clone)]
pub struct PlayerIndex {
    inner: PlayerIndexInner,
}

#[derive(Debug, Clone)]
enum PlayerIndexInner {
    Dense {
        entries: Vec<Option<CharacterInfo>>,
        len: usize,
    },
    Sparse {
        map: HashMap<u32, CharacterInfo, RandomState>,
        max_uid: u32,
    },
}

impl Default for PlayerIndex {
    fn default() -> Self {
        Self {
            inner: PlayerIndexInner::Sparse {
                map: HashMap::with_hasher(RandomState::default()),
                max_uid: 0,
            },
        }
    }
}

impl PlayerIndex {
    pub(crate) fn preallocate(
        player_count: usize,
        max_uid: Option<u32>,
    ) -> Self {
        match max_uid {
            Some(max_uid)
                if max_uid <= DENSE_MAX_UID
                    && Self::should_densify(player_count, max_uid) =>
            {
                Self {
                    inner: PlayerIndexInner::Dense {
                        entries: vec![None; max_uid as usize + 1],
                        len: 0,
                    },
                }
            }
            _ => Self {
                inner: PlayerIndexInner::Sparse {
                    map: HashMap::with_capacity_and_hasher(
                        player_count,
                        RandomState::default(),
                    ),
                    max_uid: 0,
                },
            },
        }
    }

    fn should_densify(len: usize, max_uid: u32) -> bool {
        if len == 0 || max_uid > DENSE_MAX_UID {
            return false;
        }
        let span = max_uid as usize + 1;
        len.saturating_mul(DENSE_DENSITY_DEN)
            >= span.saturating_mul(DENSE_DENSITY_NUM)
    }

    fn densify(&mut self) {
        let PlayerIndexInner::Sparse { map, max_uid } = &mut self.inner else {
            return;
        };
        let max_uid = *max_uid;
        let map = std::mem::take(map);
        let len = map.len();
        let mut entries = vec![None; max_uid as usize + 1];
        for (uid, character) in map {
            if let Some(slot) = entries.get_mut(uid as usize) {
                *slot = Some(character);
            }
        }
        self.inner = PlayerIndexInner::Dense { entries, len };
    }

    fn sparsify(&mut self) {
        let PlayerIndexInner::Dense { entries, len } = &mut self.inner else {
            return;
        };
        let capacity = *len;
        let entries = std::mem::take(entries);
        let mut map =
            HashMap::with_capacity_and_hasher(capacity, RandomState::default());
        let mut max_uid = 0;
        for (idx, entry) in entries.into_iter().enumerate() {
            if let Some(character) = entry {
                let uid = idx as u32;
                max_uid = max_uid.max(uid);
                map.insert(uid, character);
            }
        }
        self.inner = PlayerIndexInner::Sparse { map, max_uid };
    }

    pub fn insert(
        &mut self,
        uid: u32,
        character: CharacterInfo,
    ) -> Option<CharacterInfo> {
        let should_sparsify = match &self.inner {
            PlayerIndexInner::Dense { entries, .. } => {
                let idx = uid as usize;
                idx > DENSE_MAX_UID as usize
                    && idx > entries.len().saturating_mul(2)
            }
            PlayerIndexInner::Sparse { .. } => false,
        };
        if should_sparsify {
            self.sparsify();
        }

        let old = match &mut self.inner {
            PlayerIndexInner::Dense { entries, len } => {
                let idx = uid as usize;
                if idx >= entries.len() {
                    entries.resize(idx + 1, None);
                }
                let old = entries[idx].replace(character);
                if old.is_none() {
                    *len += 1;
                }
                old
            }
            PlayerIndexInner::Sparse { map, max_uid } => {
                let old = map.insert(uid, character);
                if uid > *max_uid {
                    *max_uid = uid;
                }
                old
            }
        };

        let should_densify = match &self.inner {
            PlayerIndexInner::Sparse { map, max_uid } => {
                Self::should_densify(map.len(), *max_uid)
            }
            PlayerIndexInner::Dense { .. } => false,
        };
        if should_densify {
            self.densify();
        }
        old
    }

    pub fn remove(&mut self, uid: &u32) -> Option<CharacterInfo> {
        match &mut self.inner {
            PlayerIndexInner::Dense { entries, len } => {
                let idx = *uid as usize;
                let old = entries.get_mut(idx)?.take()?;
                *len -= 1;
                Some(old)
            }
            PlayerIndexInner::Sparse { map, .. } => map.remove(uid),
        }
    }

    pub fn get(&self, uid: &u32) -> Option<&CharacterInfo> {
        match &self.inner {
            PlayerIndexInner::Dense { entries, .. } => {
                entries.get(*uid as usize).and_then(Option::as_ref)
            }
            PlayerIndexInner::Sparse { map, .. } => map.get(uid),
        }
    }

    pub fn contains_key(&self, uid: &u32) -> bool {
        self.get(uid).is_some()
    }

    pub fn values(&self) -> Box<dyn Iterator<Item = &CharacterInfo> + '_> {
        match &self.inner {
            PlayerIndexInner::Dense { entries, .. } => {
                Box::new(entries.iter().filter_map(Option::as_ref))
            }
            PlayerIndexInner::Sparse { map, .. } => Box::new(map.values()),
        }
    }

    pub fn len(&self) -> usize {
        match &self.inner {
            PlayerIndexInner::Dense { len, .. } => *len,
            PlayerIndexInner::Sparse { map, .. } => map.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(crate) fn is_dense(&self) -> bool {
        matches!(self.inner, PlayerIndexInner::Dense { .. })
    }

    pub(crate) fn shrink_to_fit(&mut self) {
        match &mut self.inner {
            PlayerIndexInner::Dense { entries, .. } => entries.shrink_to_fit(),
            PlayerIndexInner::Sparse { map, .. } => map.shrink_to_fit(),
        }
    }

    pub fn max_uid(&self) -> Option<u32> {
        match &self.inner {
            PlayerIndexInner::Dense { entries, len } => {
                (*len != 0).then(|| entries.len().saturating_sub(1) as u32)
            }
            PlayerIndexInner::Sparse { map, max_uid } => {
                (!map.is_empty()).then_some(*max_uid)
            }
        }
    }
}

/// Indexed Hall of Fame data used for target ranking and backup/restore.
#[derive(Debug, Clone, Default)]
pub struct HofIndex {
    pub player_info: PlayerIndex,
    pub equipment: EquipmentIndex,
    pub naked: BTreeMap<u16, BTreeSet<u32>>,
}

pub type SharedHof = Arc<RwLock<HofIndex>>;

pub fn shared_hof(hof: HofIndex) -> SharedHof {
    Arc::new(RwLock::new(hof))
}

impl HofIndex {
    /// Insert or update a character in the player, equipment, and naked
    /// indexes.
    pub fn insert(&mut self, character: CharacterInfo) {
        if let Some(old_info) = self.player_info.remove(&character.uid) {
            let new_naked = is_naked(&character);
            let old_naked = is_naked(&old_info);

            for (idx, eq) in old_info.equipment.iter().enumerate() {
                if old_info.equipment[..idx].contains(eq)
                    || character.equipment.contains(eq)
                {
                    continue;
                }
                if let Some(players) = self.equipment.get_mut(eq)
                    && let Some(pos) =
                        players.iter().position(|&uid| uid == old_info.uid)
                {
                    players.swap_remove(pos);
                }
            }
            if old_naked
                && (old_info.level != character.level || !new_naked)
                && let Some(players) = self.naked.get_mut(&old_info.level)
            {
                players.remove(&old_info.uid);
            }
            for (idx, eq) in character.equipment.iter().enumerate() {
                if character.equipment[..idx].contains(eq)
                    || old_info.equipment.contains(eq)
                {
                    continue;
                }
                self.equipment.entry(*eq).or_default().push(character.uid);
            }
            if new_naked && (character.level != old_info.level || !old_naked) {
                self.naked
                    .entry(character.level)
                    .or_default()
                    .insert(character.uid);
            }
        } else {
            for (idx, eq) in character.equipment.iter().enumerate() {
                if character.equipment[..idx].contains(eq) {
                    continue;
                }
                self.equipment.entry(*eq).or_default().push(character.uid);
            }
            if is_naked(&character) {
                self.naked
                    .entry(character.level)
                    .or_default()
                    .insert(character.uid);
            }
        }
        self.player_info.insert(character.uid, character);
    }

    pub fn is_empty(&self) -> bool {
        self.player_info.is_empty()
    }

    pub(crate) fn preallocated_for(characters: &[CharacterInfo]) -> Self {
        let max_uid = characters.iter().map(|character| character.uid).max();
        let player_info = PlayerIndex::preallocate(characters.len(), max_uid);
        Self {
            player_info,
            equipment: HashMap::with_hasher(RandomState::default()),
            naked: BTreeMap::new(),
        }
    }

    pub fn shrink_to_fit(&mut self) {
        self.player_info.shrink_to_fit();
        for owners in self.equipment.values_mut() {
            owners.shrink_to_fit();
        }
        self.equipment.shrink_to_fit();
    }
}

pub fn is_naked(character: &CharacterInfo) -> bool {
    character.equipment.len() < EQ_CUTOFF && character.level >= NAKED_MIN_LEVEL
}

#[cfg(test)]
mod tests {
    use sf_api::gamestate::items::EquipmentSlot;

    use super::*;

    fn test_char(
        uid: u32,
        name: &str,
        level: u16,
        equipment_count: usize,
    ) -> CharacterInfo {
        CharacterInfo {
            equipment: (0..equipment_count)
                .map(|i| EquipmentIdent {
                    class: None,
                    typ: EquipmentSlot::Hat,
                    model_id: i as u16,
                    color: 0,
                })
                .collect(),
            name: name.to_string(),
            uid,
            level,
            ..Default::default()
        }
    }

    fn test_char_with(
        uid: u32,
        name: &str,
        level: u16,
        equipment: Vec<EquipmentIdent>,
    ) -> CharacterInfo {
        let mut character = test_char(uid, name, level, 0);
        character.equipment = equipment;
        character
    }

    #[test]
    fn naked_index_requires_min_level_both_on_insert_and_update() {
        let mut hof = HofIndex::default();

        // New under-equipped characters below level 100 are not indexed.
        hof.insert(test_char(1, "low-new", 99, 0));
        assert!(!hof.naked.values().any(|set| set.contains(&1)));

        // The same happens when an existing player is updated to a low level.
        hof.insert(test_char(1, "low-new", 98, 0));
        assert!(!hof.naked.values().any(|set| set.contains(&1)));

        // Level 100+ characters are indexed on both insert and update.
        hof.insert(test_char(2, "high-new", 100, 0));
        assert!(hof.naked.get(&100).is_some_and(|set| set.contains(&2)));

        hof.insert(test_char(3, "grows-up", 50, 0));
        assert!(!hof.naked.values().any(|set| set.contains(&3)));
        hof.insert(test_char(3, "grows-up", 101, 0));
        assert!(hof.naked.get(&101).is_some_and(|set| set.contains(&3)));
    }

    #[test]
    fn naked_index_moves_and_removes_players_when_equipment_changes() {
        let mut hof = HofIndex::default();

        hof.insert(test_char(1, "p1", 120, 0));
        assert!(hof.naked.get(&120).is_some_and(|set| set.contains(&1)));

        // Level change while still under-equipped moves the player's bucket.
        hof.insert(test_char(1, "p1", 121, 0));
        assert!(!hof.naked.get(&120).is_some_and(|set| set.contains(&1)));
        assert!(hof.naked.get(&121).is_some_and(|set| set.contains(&1)));

        // Equipping enough items removes them from the naked index.
        hof.insert(test_char(1, "p1", 121, 4));
        assert!(!hof.naked.get(&121).is_some_and(|set| set.contains(&1)));

        // ...and unequipping brings them back under their new level.
        hof.insert(test_char(1, "p1", 122, 0));
        assert!(hof.naked.get(&122).is_some_and(|set| set.contains(&1)));
        assert!(hof.equipment.values().all(|players| !players.contains(&1)));
    }

    #[test]
    fn preallocated_hof_reserves_exact_player_capacity() {
        let characters: Vec<CharacterInfo> =
            (1..=10).map(|uid| test_char(uid, "p", 150, 3)).collect();
        let mut hof = HofIndex::preallocated_for(&characters);
        assert!(matches!(
            hof.player_info.inner,
            PlayerIndexInner::Dense { .. }
        ));
        let PlayerIndexInner::Dense { entries, .. } = &hof.player_info.inner
        else {
            panic!("expected dense player index");
        };
        assert_eq!(entries.capacity(), 11);
        for character in characters {
            hof.insert(character);
        }
        assert_eq!(hof.equipment.len(), 3);
        assert!(hof.equipment.values().all(|owners| owners.len() == 10));
        hof.shrink_to_fit();
        assert!(hof.equipment.values().all(|owners| owners.capacity() == 10));
    }

    #[test]
    fn player_index_uses_dense_and_sparse_backing_as_appropriate() {
        let mut dense = PlayerIndex::default();
        for uid in 1..=100 {
            dense.insert(uid, test_char(uid, "player", 150, 0));
        }
        assert!(matches!(dense.inner, PlayerIndexInner::Dense { .. }));
        assert_eq!(dense.len(), 100);
        assert_eq!(dense.get(&42).unwrap().uid, 42);
        assert!(dense.contains_key(&100));
        assert_eq!(dense.values().count(), 100);
        dense.remove(&42);
        assert!(!dense.contains_key(&42));
        assert_eq!(dense.len(), 99);

        // A very sparse UID range stays in the sparse fallback.
        let mut sparse = PlayerIndex::default();
        sparse.insert(10_000_000, test_char(10_000_000, "far", 150, 0));
        assert!(matches!(sparse.inner, PlayerIndexInner::Sparse { .. }));
        assert_eq!(sparse.get(&10_000_000).unwrap().uid, 10_000_000);

        // A dense index receiving a huge new UID falls back to sparse
        // instead of allocating a huge vector.
        let mut demoted = PlayerIndex::default();
        demoted.insert(0, test_char(0, "zero", 150, 0));
        demoted.insert(1, test_char(1, "one", 150, 0));
        assert!(matches!(demoted.inner, PlayerIndexInner::Dense { .. }));
        demoted.insert(10_000_000, test_char(10_000_000, "far", 150, 0));
        assert!(matches!(demoted.inner, PlayerIndexInner::Sparse { .. }));
        assert_eq!(demoted.len(), 3);
        assert!(demoted.contains_key(&0));
        assert!(demoted.contains_key(&10_000_000));
    }

    #[test]
    fn equipment_diff_updates_only_changed_owner_lists() {
        let mut hof = HofIndex::default();
        let a = EquipmentIdent {
            class: None,
            typ: EquipmentSlot::Hat,
            model_id: 1,
            color: 0,
        };
        let b = EquipmentIdent {
            class: None,
            typ: EquipmentSlot::Hat,
            model_id: 2,
            color: 0,
        };
        let c = EquipmentIdent {
            class: None,
            typ: EquipmentSlot::Hat,
            model_id: 3,
            color: 0,
        };
        let mut first = test_char(2, "second", 150, 0);
        first.equipment = vec![a, b];
        hof.insert(first);
        let mut player = test_char(1, "first", 150, 0);
        player.equipment = vec![a, b];
        hof.insert(player);

        // Unchanged gear must not remove/re-add (which would reorder owners).
        hof.insert(test_char_with(1, "first", 151, vec![a, b]));
        assert_eq!(hof.equipment[&a], vec![2, 1]);
        assert_eq!(hof.equipment[&b], vec![2, 1]);

        // Swap b for c: only b/c owner lists change; a order is untouched.
        hof.insert(test_char_with(1, "first", 151, vec![a, c]));
        assert_eq!(hof.equipment[&a], vec![2, 1]);
        assert_eq!(hof.equipment[&b], vec![2]);
        assert_eq!(hof.equipment[&c], vec![1]);

        // Remove c and add b again.
        hof.insert(test_char_with(1, "first", 151, vec![a, b]));
        assert_eq!(hof.equipment[&a], vec![2, 1]);
        assert_eq!(hof.equipment[&b], vec![2, 1]);
        assert!(hof.equipment[&c].is_empty());
    }

    #[test]
    fn equipment_diff_handles_duplicates_and_metadata_only_updates() {
        let mut hof = HofIndex::default();
        let a = EquipmentIdent {
            class: None,
            typ: EquipmentSlot::Hat,
            model_id: 1,
            color: 0,
        };
        let b = EquipmentIdent {
            class: None,
            typ: EquipmentSlot::Hat,
            model_id: 2,
            color: 0,
        };
        let mut character = test_char(1, "dup", 150, 0);
        character.equipment = vec![a, a, b];
        hof.insert(character);
        assert_eq!(hof.equipment[&a], vec![1]);
        assert_eq!(hof.equipment[&b], vec![1]);

        // Deduplicated representation is logically unchanged.
        let mut same_gear = test_char(1, "renamed", 160, 0);
        same_gear.equipment = vec![a, b, b];
        same_gear.stats = Some(999);
        hof.insert(same_gear);
        assert_eq!(hof.equipment[&a], vec![1]);
        assert_eq!(hof.equipment[&b], vec![1]);
        assert_eq!(hof.player_info.get(&1).unwrap().name, "renamed");
        assert_eq!(hof.player_info.get(&1).unwrap().stats, Some(999));
    }

    #[test]
    fn equipment_index_deduplicates_items_per_character() {
        let mut hof = HofIndex::default();
        let item = EquipmentIdent {
            class: None,
            typ: EquipmentSlot::Hat,
            model_id: 7,
            color: 0,
        };
        let mut character = test_char(1, "dup", 150, 0);
        character.equipment = vec![item, item];
        hof.insert(character);

        assert_eq!(hof.equipment.len(), 1);
        let owners = hof.equipment.values().next().unwrap();
        assert_eq!(owners, &vec![1]);
    }

    #[test]
    fn equipment_index_replaces_old_items_on_update() {
        let mut hof = HofIndex::default();

        hof.insert(test_char(1, "p1", 150, 4));
        assert_eq!(hof.equipment.len(), 4);
        assert!(hof.player_info.contains_key(&1));

        hof.insert(test_char(1, "p1", 150, 2));
        let indexed = hof
            .equipment
            .values()
            .filter(|players| players.contains(&1))
            .count();
        assert_eq!(indexed, 2);
    }
}
