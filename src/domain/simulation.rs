use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    sync::Arc,
};

use sf_api::{
    gamestate::{GameState, social::OtherPlayer},
    simulate::{
        Fighter, PlayerFighterSquad, UpgradeableFighter, Weapon,
        simulate_battle,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SimKey {
    pub own_fp: u64,
    pub target_fp: u64,
    pub iterations: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimPriority {
    Focused,
    Background,
}

#[derive(Debug, Clone)]
pub struct SimJob {
    pub ident: crate::domain::ids::AccountIdent,
    pub request_id: u64,
    pub target_uid: u32,
    pub key: SimKey,
    pub priority: SimPriority,
    pub own: Arc<Vec<Fighter>>,
    pub target: Arc<Fighter>,
}

pub fn own_fighters(gs: &GameState) -> Vec<Fighter> {
    let squad = PlayerFighterSquad::new(gs);
    vec![Fighter::from(&squad.character)]
}

pub fn fighter_from_other_player(other: &OtherPlayer) -> Fighter {
    let upgradeable = UpgradeableFighter::from_other(other);
    Fighter::from(&upgradeable)
}

pub fn fighters_fingerprint(fighters: &[Fighter]) -> u64 {
    let mut hasher = DefaultHasher::new();
    for fighter in fighters {
        hash_fighter(fighter, &mut hasher);
    }
    hasher.finish()
}

fn hash_fighter(fighter: &Fighter, hasher: &mut DefaultHasher) {
    fighter.class.hash(hasher);
    fighter.level.hash(hasher);
    for value in fighter.attributes.as_array() {
        value.hash(hasher);
    }
    fighter.max_health.to_bits().hash(hasher);
    fighter.armor.hash(hasher);
    for weapon in [&fighter.first_weapon, &fighter.second_weapon] {
        hash_weapon(weapon, hasher);
    }
    fighter.has_reaction_enchant.hash(hasher);
    fighter.crit_dmg_multi.to_bits().hash(hasher);
    for value in fighter.resistances.as_array() {
        value.hash(hasher);
    }
    fighter.portal_dmg_bonus.to_bits().hash(hasher);
    fighter.is_companion.hash(hasher);
    fighter.gladiator_lvl.hash(hasher);
}

fn hash_weapon(weapon: &Option<Weapon>, hasher: &mut DefaultHasher) {
    match weapon {
        Some(weapon) => {
            true.hash(hasher);
            weapon.rune_value.hash(hasher);
            weapon.rune_type.map(|element| element as u8).hash(hasher);
            weapon.damage.min.to_bits().hash(hasher);
            weapon.damage.max.to_bits().hash(hasher);
        }
        None => false.hash(hasher),
    }
}

pub fn fighter_fingerprint(fighter: &Fighter) -> u64 {
    fighters_fingerprint(std::slice::from_ref(fighter))
}

pub fn simulate_winrate(
    own: &[Fighter],
    target: &Fighter,
    iterations: u32,
) -> u8 {
    let result = simulate_battle(
        own,
        std::slice::from_ref(target),
        iterations.max(1),
        true,
    );
    (result.win_ratio * 100.0).round().clamp(0.0, 100.0) as u8
}

#[cfg(test)]
mod tests {
    use sf_api::{
        command::AttributeType,
        gamestate::{character::Class, social::OtherPlayer},
        misc::EnumMapGet,
    };

    use super::*;

    fn sample_other() -> OtherPlayer {
        let mut other = OtherPlayer {
            name: "Target".to_string(),
            class: Class::Warrior,
            level: 100,
            ..Default::default()
        };
        *other.attribute_basis.get_mut(AttributeType::Strength) = 100;
        *other.attribute_basis.get_mut(AttributeType::Constitution) = 80;
        other
    }

    #[test]
    fn other_player_fighter_fingerprint_tracks_combat_stats() {
        let other = sample_other();
        let fighter = fighter_from_other_player(&other);
        assert_eq!(
            fighter_fingerprint(&fighter),
            fighter_fingerprint(&fighter)
        );
        assert!(fighter.max_health > 0.0);
        let mut changed = fighter.clone();
        changed.armor += 1;
        assert_ne!(
            fighter_fingerprint(&fighter),
            fighter_fingerprint(&changed)
        );
    }

    #[test]
    fn simulation_returns_a_percentage() {
        let fighter = fighter_from_other_player(&sample_other());
        let winrate =
            simulate_winrate(std::slice::from_ref(&fighter), &fighter, 10);
        assert!(winrate <= 100);
    }
}
