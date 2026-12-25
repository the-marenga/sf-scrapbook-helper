use chrono::{DateTime, Local};
use nohash_hasher::IntMap;
use sf_api::{
    gamestate::{GameState, underworld::Underworld, unlockables::ScrapBook},
    session::Session,
};

use crate::{
    AccountIdent, AttackTarget, CharacterInfo, config::CharacterConfig,
    login::PlayerAuth,
};

pub struct AccountInfo {
    pub name: String,
    pub ident: AccountIdent,
    pub auth: PlayerAuth,
    pub last_updated: DateTime<Local>,
    pub status: AccountStatus,
    pub scrapbook_info: Option<ScrapbookInfo>,
    pub underworld_info: Option<UnderworldInfo>,
}

pub struct UnderworldInfo {
    pub underworld: Underworld,
    pub best: Vec<CharacterInfo>,
    pub max_level: u16,
    pub attack_log: Vec<(DateTime<Local>, String, bool)>,
    pub auto_lure: bool,
}

impl UnderworldInfo {
    pub fn new(
        gs: &GameState,
        config: Option<&CharacterConfig>,
    ) -> Option<Self> {
        let underworld = gs.underworld.as_ref()?.clone();
        let avg_lvl = underworld
            .units
            .as_array()
            .iter()
            .map(|a| a.level as u64)
            .sum::<u64>() as f32
            / 3.0;
        Some(Self {
            underworld,
            best: Default::default(),
            max_level: avg_lvl as u16 + 20,
            attack_log: Vec::new(),
            auto_lure: config.map(|a| a.auto_lure).unwrap_or(false),
        })
    }
}

pub struct ScrapbookInfo {
    pub scrapbook: ScrapBook,
    pub best: Vec<AttackTarget>,
    pub max_level: u16,
    pub max_attributes: u32,
    pub blacklist: IntMap<u32, (String, usize)>,
    pub attack_log: Vec<(DateTime<Local>, AttackTarget, bool)>,
    pub auto_battle: bool,
}

impl ScrapbookInfo {
    pub fn new(
        gs: &GameState,
        config: Option<&CharacterConfig>,
    ) -> Option<Self> {
        let max_attributes = {
            let base = gs.character.attribute_basis.as_array();
            let bonus = gs.character.attribute_additions.as_array();
            let total = base.iter().chain(bonus).sum::<u32>();
            let expected_battle_luck = 1.2f32;
            (total as f32 * expected_battle_luck) as u32
        };

        Some(Self {
            scrapbook: gs.character.scrapbook.as_ref()?.clone(),
            best: Default::default(),
            max_level: gs.character.level,
            max_attributes,
            blacklist: Default::default(),
            attack_log: Default::default(),
            auto_battle: config.map(|a| a.auto_battle).unwrap_or(false),
        })
    }
}

impl AccountInfo {
    pub fn new(
        name: &str,
        auth: PlayerAuth,
        ident: AccountIdent,
    ) -> AccountInfo {
        AccountInfo {
            name: name.to_string(),
            auth,
            scrapbook_info: None,
            underworld_info: None,
            last_updated: Local::now(),
            status: AccountStatus::LoggingIn,
            ident,
        }
    }
}

pub enum AccountStatus {
    LoggingIn,
    Idle(Box<Session>, Box<GameState>),
    Busy(Box<GameState>, Box<str>),
    FatalError(String),
    LoggingInAgain,
}

impl AccountStatus {
    pub fn take_session<T: Into<Box<str>>>(
        &mut self,
        reason: T,
    ) -> Option<Box<Session>> {
        let mut res = None;
        *self = match std::mem::replace(self, AccountStatus::LoggingInAgain) {
            AccountStatus::Idle(a, b) => {
                res = Some(a);
                AccountStatus::Busy(b, reason.into())
            }
            x => x,
        };
        res
    }

    pub fn put_session(&mut self, session: Box<Session>) {
        *self = match std::mem::replace(self, AccountStatus::LoggingInAgain) {
            AccountStatus::Busy(a, _) => AccountStatus::Idle(session, a),
            x => x,
        };
    }
}
