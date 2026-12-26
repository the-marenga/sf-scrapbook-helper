use std::collections::HashMap;

use chrono::{DateTime, Local};
use sf_api::{gamestate::underworld::Underworld, session::PWHash};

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
            scrapbook_info: None,
            underworld_info: None,
        }
    }
}
