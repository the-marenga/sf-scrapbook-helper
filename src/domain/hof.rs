use std::{
    cmp::Ordering,
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, RwLock},
};

use ahash::RandomState;
use chrono::{NaiveDate, Utc};
use nohash_hasher::{IntMap, IntSet};
use serde::{Deserialize, Serialize};
use sf_api::{
    gamestate::{character::Class, unlockables::EquipmentIdent},
    simulate::Fighter,
};

pub const EQ_CUTOFF: usize = 4;
pub const NAKED_MIN_LEVEL: u16 = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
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
        match self.level.cmp(&other.level) {
            Ordering::Equal => {}
            ord => return ord.reverse(),
        }
        match self.name.cmp(&other.name) {
            Ordering::Equal => {}
            ord => return ord,
        }
        self.uid.cmp(&other.uid)
    }
}

pub type EquipmentIndex =
    HashMap<EquipmentIdent, HashSet<u32, RandomState>, RandomState>;

/// Indexed Hall of Fame data used for target ranking and backup/restore.
#[derive(Debug, Clone, Default)]
pub struct HofIndex {
    pub player_info: IntMap<u32, CharacterInfo>,
    pub equipment: EquipmentIndex,
    pub naked: BTreeMap<u16, IntSet<u32>>,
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
            for eq in &old_info.equipment {
                if let Some(players) = self.equipment.get_mut(eq) {
                    players.remove(&old_info.uid);
                }
            }
            if old_info.equipment.len() < EQ_CUTOFF
                && let Some(players) = self.naked.get_mut(&old_info.level)
            {
                players.remove(&old_info.uid);
            }
        }
        for eq in character.equipment.clone() {
            self.equipment.entry(eq).or_default().insert(character.uid);
        }
        if is_naked(&character) {
            self.naked
                .entry(character.level)
                .or_default()
                .insert(character.uid);
        }
        self.player_info.insert(character.uid, character);
    }

    pub fn is_empty(&self) -> bool {
        self.player_info.is_empty()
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
            stats: None,
            fetch_date: None,
            class: None,
            fighter: None,
        }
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
