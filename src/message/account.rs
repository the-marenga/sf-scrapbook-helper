use iced::Task;

use crate::{View, backend::BackendHandle, server::Servers, *};

use super::Message as AppMessage;

#[derive(Debug, Clone)]
pub enum Message {
    ViewSubPage {
        player: AccountIdent,
        page: AccountPage,
    },
    ShowPlayer {
        ident: AccountIdent,
    },
    PlayerSetMaxUndergroundLvl {
        ident: AccountIdent,
        lvl: u16,
    },
    PlayerSetMaxLvl {
        ident: AccountIdent,
        max: u16,
    },
    PlayerSetMaxAttributes {
        ident: AccountIdent,
        max: u32,
    },
    PlayerAttack {
        ident: AccountIdent,
        target: AttackTarget,
    },
    PlayerLure {
        ident: AccountIdent,
        target: LureTarget,
    },
    AutoBattle {
        ident: AccountIdent,
        state: bool,
    },
    AutoLure {
        ident: AccountIdent,
        state: bool,
    },
    CopyBattleOrder {
        ident: AccountIdent,
    },
    CopyBestLures {
        ident: AccountIdent,
    },
}

pub fn update(
    servers: &Servers,
    view: &mut View,
    backend: &BackendHandle,
    message: Message,
) -> Task<AppMessage> {
    match message {
        Message::ViewSubPage { player, page } => {
            *view = View::Account {
                ident: player,
                page,
            };
        }
        Message::ShowPlayer { ident } => {
            if servers.get_ident(&ident).is_none() {
                return Task::none();
            }
            *view = View::Account {
                ident,
                page: AccountPage::Scrapbook,
            };
            backend.refresh_ranking(ident);
        }
        Message::PlayerSetMaxUndergroundLvl { ident, lvl } => {
            backend.set_max_underground_level(ident, lvl);
        }
        Message::PlayerSetMaxLvl { ident, max } => {
            backend.set_max_level(ident, max);
        }
        Message::PlayerSetMaxAttributes { ident, max } => {
            backend.set_max_attributes(ident, max);
        }
        Message::PlayerAttack { ident, target } => {
            backend.attack(ident, target);
        }
        Message::PlayerLure { ident, target } => {
            backend.lure(ident, target);
        }
        Message::AutoBattle { ident, state } => {
            backend.set_auto_battle(ident, state);
        }
        Message::AutoLure { ident, state } => {
            backend.set_auto_lure(ident, state);
        }
        Message::CopyBattleOrder { ident } => {
            backend.copy_battle_order(ident);
        }
        Message::CopyBestLures { ident } => {
            backend.copy_best_lures(ident);
        }
    }
    Task::none()
}
