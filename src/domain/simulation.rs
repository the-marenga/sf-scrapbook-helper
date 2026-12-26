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
    pub own: Arc<Fighter>,
    pub target: Arc<Fighter>,
}

pub fn own_fighter(gs: &GameState) -> Fighter {
    let squad = PlayerFighterSquad::new(gs);
    Fighter::from(&squad.character)
}

pub fn fighter_from_other_player(other: &OtherPlayer) -> Fighter {
    let upgradeable = UpgradeableFighter::from_other(other);
    Fighter::from(&upgradeable)
}

pub fn fighter_fingerprint(fighter: &Fighter) -> u64 {
    let mut hasher = DefaultHasher::new();
    fighter.class.hash(&mut hasher);
    fighter.level.hash(&mut hasher);
    for value in fighter.attributes.as_array() {
        value.hash(&mut hasher);
    }
    fighter.max_health.to_bits().hash(&mut hasher);
    fighter.armor.hash(&mut hasher);
    for weapon in [&fighter.first_weapon, &fighter.second_weapon] {
        hash_weapon(weapon, &mut hasher);
    }
    fighter.has_reaction_enchant.hash(&mut hasher);
    fighter.crit_dmg_multi.to_bits().hash(&mut hasher);
    for value in fighter.resistances.as_array() {
        value.hash(&mut hasher);
    }
    fighter.portal_dmg_bonus.to_bits().hash(&mut hasher);
    fighter.is_companion.hash(&mut hasher);
    fighter.gladiator_lvl.hash(&mut hasher);
    hasher.finish()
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

pub fn simulate_winrate(
    own: &Fighter,
    target: &Fighter,
    iterations: u32,
) -> u8 {
    let result = simulate_battle(
        std::slice::from_ref(own),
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
        let winrate = simulate_winrate(&fighter, &fighter, 10);
        assert!(winrate <= 100);
    }
}
