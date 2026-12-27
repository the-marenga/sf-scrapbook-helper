use std::collections::HashMap;

use chrono::{DateTime, Local};
use sf_api::gamestate::underworld::Underworld;
use sf_api::session::PWHash;

use crate::{AccountIdent, AttackTarget, CharacterInfo};

#[derive(Debug, Clone)]
pub struct LureTarget {
    pub uid: u32,
    pub name: String,
}

#[derive(Debug, Clone)]
pub enum PlayerAuth {
    Normal(PWHash),
    SSO,
}

/// UI-facing account snapshot. All runtime session/game state lives in the
/// backend account actor.
#[derive(Debug, Clone)]
pub struct AccountInfo {
    pub name: String,
    pub ident: AccountIdent,
    pub status: AccountStatus,
    pub level: u16,
    pub mushrooms: u32,
    pub total_attributes: u32,
    pub total_players: u32,
    pub next_free_fight: Option<DateTime<Local>>,
    /// When the local post-attack guard ends, if the account has attacked.
    pub attack_cooldown_until: Option<DateTime<Local>>,
    pub scrapbook_info: Option<ScrapbookInfo>,
    pub underworld_info: Option<UnderworldInfo>,
}

#[derive(Debug, Clone)]
pub enum AccountStatus {
    LoggingIn,
    Idle,
    Busy(String),
    FatalError(String),
    LoggingInAgain,
}

#[derive(Debug, Clone)]
pub struct UnderworldInfo {
    pub underworld: Underworld,
    pub best: Vec<CharacterInfo>,
    pub max_level: u16,
    pub attack_log: Vec<(DateTime<Local>, String, bool)>,
    pub auto_lure: bool,
}

#[derive(Debug, Clone)]
pub struct ScrapbookInfo {
    pub items_count: usize,
    pub best: Vec<AttackTarget>,
    pub max_level: u16,
    pub max_attributes: u32,
    pub min_winrate: u8,
    pub winrates: HashMap<u32, WinrateState>,
    pub attack_log: Vec<(DateTime<Local>, AttackTarget, bool)>,
    pub auto_battle: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WinrateState {
    Pending,
    Ready(u8),
}

impl AccountInfo {
    /// Whether an arena attack now would spend a mushroom: either the local
    /// cooldown guard is still active or the server's free fight is not ready.
    pub fn attack_costs_mushroom(&self) -> bool {
        if self.mushrooms == 0 {
            return false;
        }
        let now = Local::now();
        self.attack_cooldown_until.is_some_and(|until| until > now)
            || self.next_free_fight.is_some_and(|ready| {
                ready > now + chrono::Duration::milliseconds(200)
            })
    }

    pub fn new(name: &str, ident: AccountIdent) -> AccountInfo {
        AccountInfo {
            name: name.to_string(),
            ident,
            status: AccountStatus::LoggingIn,
            level: 0,
            mushrooms: 0,
            total_attributes: 0,
            total_players: 0,
            next_free_fight: None,
            attack_cooldown_until: None,
            scrapbook_info: None,
            underworld_info: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AccountID, ServerID};

    fn test_ident() -> AccountIdent {
        AccountIdent {
            server_id: ServerID(1),
            account: AccountID(1),
        }
    }

    #[test]
    fn attack_costs_mushroom_during_cooldown_or_while_server_timer_runs() {
        let mut info = AccountInfo::new("test", test_ident());
        let now = Local::now();

        assert!(!info.attack_costs_mushroom());

        info.attack_cooldown_until = Some(now + chrono::Duration::seconds(60));
        assert!(!info.attack_costs_mushroom());

        info.mushrooms = 1;
        assert!(info.attack_costs_mushroom());

        info.attack_cooldown_until = Some(now - chrono::Duration::seconds(60));
        assert!(!info.attack_costs_mushroom());

        info.next_free_fight = Some(now + chrono::Duration::seconds(60));
        assert!(info.attack_costs_mushroom());

        info.next_free_fight = Some(now - chrono::Duration::seconds(60));
        assert!(!info.attack_costs_mushroom());
    }
}
