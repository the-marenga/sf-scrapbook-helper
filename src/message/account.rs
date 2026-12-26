use iced::Task;

use super::Message as AppMessage;
use crate::{
    AccountIdent, AccountPage, AttackTarget, LureTarget, View,
    backend::{Command, RuntimeHandle, account::AccountCommand},
    config::Config,
    overview::OverviewState,
    player::AccountInfo,
    server::Servers,
};

#[derive(Debug, Clone)]
pub enum Message {
    ViewSubPage {
        player: AccountIdent,
        page: AccountPage,
    },
    ShowPlayer {
        ident: AccountIdent,
    },
    SetCrawlerSettings {
        open: bool,
    },
    SetAccountConfig {
        open: bool,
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
    PlayerSetMinWinrate {
        ident: AccountIdent,
        value: u8,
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
    Snapshot(Box<AccountInfo>),
    PreferenceChanged {
        ident: AccountIdent,
        auto_battle: Option<bool>,
        auto_lure: Option<bool>,
    },
    ClipboardText(String),
}

pub fn update(
    servers: &mut Servers,
    view: &mut View,
    config: &mut Config,
    overview: &mut OverviewState,
    rt: &RuntimeHandle,
    message: Message,
) -> Task<AppMessage> {
    match message {
        Message::ViewSubPage { player, page } => {
            overview.confirm_paid_attack = None;
            *view = View::Account {
                ident: player,
                page,
            };
            rt.send(Command::SetFocusedAccount(Some(player)));
        }
        Message::ShowPlayer { ident } => {
            if servers.get_ident(&ident).is_none() {
                return Task::none();
            }
            overview.crawler_settings_open = false;
            overview.account_config_open = false;
            overview.confirm_paid_attack = None;
            *view = View::Account {
                ident,
                page: AccountPage::Scrapbook,
            };
            rt.send(Command::SetFocusedAccount(Some(ident)));
            rt.send(Command::RefreshRanking(ident));
        }
        Message::SetCrawlerSettings { open } => {
            overview.crawler_settings_open = open;
        }
        Message::SetAccountConfig { open } => {
            overview.account_config_open = open;
        }
        Message::PlayerSetMaxUndergroundLvl { ident, lvl } => {
            rt.send(Command::Account {
                ident,
                command: AccountCommand::SetMaxUndergroundLevel(lvl),
            });
        }
        Message::PlayerSetMaxLvl { ident, max } => {
            rt.send(Command::Account {
                ident,
                command: AccountCommand::SetMaxLevel(max),
            });
        }
        Message::PlayerSetMaxAttributes { ident, max } => {
            rt.send(Command::Account {
                ident,
                command: AccountCommand::SetMaxAttributes(max),
            });
        }
        Message::PlayerSetMinWinrate { ident, value } => {
            rt.send(Command::Account {
                ident,
                command: AccountCommand::SetMinWinrate(value),
            });
        }
        Message::PlayerAttack { ident, target } => {
            let Some((_, player)) = servers.get_ident(&ident) else {
                return Task::none();
            };
            let needs_confirmation = player.attack_costs_mushroom();
            let confirm_key = (ident, target.info.uid);
            if needs_confirmation
                && overview.confirm_paid_attack != Some(confirm_key)
            {
                overview.confirm_paid_attack = Some(confirm_key);
                return Task::none();
            }
            overview.confirm_paid_attack = None;
            rt.send(Command::Account {
                ident,
                command: AccountCommand::Attack {
                    target,
                    use_mushroom: needs_confirmation,
                },
            });
        }
        Message::PlayerLure { ident, target } => {
            rt.send(Command::Account {
                ident,
                command: AccountCommand::Lure(target),
            });
        }
        Message::AutoBattle { ident, state } => {
            rt.send(Command::Account {
                ident,
                command: AccountCommand::SetAutoBattle(state),
            });
        }
        Message::AutoLure { ident, state } => {
            rt.send(Command::Account {
                ident,
                command: AccountCommand::SetAutoLure(state),
            });
        }
        Message::CopyBattleOrder { ident } => {
            rt.send(Command::CopyBattleOrder(ident));
        }
        Message::CopyBestLures { ident } => {
            rt.send(Command::CopyBestLures(ident));
        }
        Message::Snapshot(snapshot) => {
            let snapshot = *snapshot;
            let Some(server) = servers.get_mut(&snapshot.ident.server_id)
            else {
                return Task::none();
            };
            server.accounts.insert(snapshot.ident.account, snapshot);
        }
        Message::PreferenceChanged {
            ident,
            auto_battle,
            auto_lure,
        } => {
            let Some(server) = servers.get(&ident.server_id) else {
                return Task::none();
            };
            let Some(account) = server.accounts.get(&ident.account) else {
                return Task::none();
            };
            let name = account.name.clone();
            let Some(char_config) =
                config.get_char_conf_mut(&name, ident.server_id)
            else {
                return Task::none();
            };
            if let Some(auto_battle) = auto_battle {
                char_config.auto_battle = auto_battle;
            }
            if let Some(auto_lure) = auto_lure {
                char_config.auto_lure = auto_lure;
            }
            config.save();
        }
        Message::ClipboardText(text) => {
            return iced::clipboard::write(text);
        }
    }
    Task::none()
}
