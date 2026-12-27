use iced::widget::{button, column, container, row, rule, space, text};
use iced::{Alignment, Element, Length, Task};
use iced_fonts::lucide;

use crate::ui::style;
use crate::ui::widgets::*;

mod options;
mod scrapbook;
mod underworld;
pub(crate) use options::account_config_modal_content;

use self::scrapbook::view_scrapbook;
use self::underworld::view_underworld;
use crate::app::{App, Message};
use crate::features::overview::{OverviewMessage, view_overview_empty_hint};
use crate::model::player::{AccountInfo, AccountStatus, LureTarget};
use crate::model::server::Servers;
use crate::persist::config::Config;
use crate::runtime::Command;
use crate::runtime::account::AccountCommand;
use crate::ui::back_button;
use crate::{
    AccountIdent, AccountPage, AttackTarget, ClassImages, View, get_server_code,
};

#[derive(Debug, Clone)]
pub enum AccountMessage {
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

impl App {
    pub(crate) fn handle_account(
        &mut self,
        message: AccountMessage,
    ) -> Task<Message> {
        use AccountMessage as Msg;
        match message {
            Msg::ViewSubPage { player, page } => {
                self.overview.confirm_paid_attack = None;
                self.current_view = View::Account {
                    ident: player,
                    page,
                };
                self.runtime.send(Command::SetFocusedAccount(Some(player)));
            }
            Msg::ShowPlayer { ident } => {
                if self.servers.get_ident(&ident).is_none() {
                    return Task::none();
                }
                self.overview.crawler_settings_open = false;
                self.overview.account_config_open = false;
                self.overview.confirm_paid_attack = None;
                self.current_view = View::Account {
                    ident,
                    page: AccountPage::Scrapbook,
                };
                self.runtime.send(Command::SetFocusedAccount(Some(ident)));
                self.runtime.send(Command::RefreshRanking(ident));
            }
            Msg::SetCrawlerSettings { open } => {
                self.overview.crawler_settings_open = open;
            }
            Msg::SetAccountConfig { open } => {
                self.overview.account_config_open = open;
            }
            Msg::PlayerSetMaxUndergroundLvl { ident, lvl } => {
                self.runtime.account(
                    ident,
                    AccountCommand::SetMaxUndergroundLevel(lvl),
                );
            }
            Msg::PlayerSetMaxLvl { ident, max } => {
                self.runtime
                    .account(ident, AccountCommand::SetMaxLevel(max));
            }
            Msg::PlayerSetMaxAttributes { ident, max } => {
                self.runtime
                    .account(ident, AccountCommand::SetMaxAttributes(max));
            }
            Msg::PlayerSetMinWinrate { ident, value } => {
                self.runtime
                    .account(ident, AccountCommand::SetMinWinrate(value));
            }
            Msg::PlayerAttack { ident, target } => {
                let Some((_, player)) = self.servers.get_ident(&ident) else {
                    return Task::none();
                };
                let needs_confirmation = player.attack_costs_mushroom();
                let confirm_key = (ident, target.info.uid);
                if needs_confirmation
                    && self.overview.confirm_paid_attack != Some(confirm_key)
                {
                    self.overview.confirm_paid_attack = Some(confirm_key);
                    return Task::none();
                }
                self.overview.confirm_paid_attack = None;
                self.runtime.account(
                    ident,
                    AccountCommand::Attack {
                        target,
                        use_mushroom: needs_confirmation,
                    },
                );
            }
            Msg::PlayerLure { ident, target } => {
                self.runtime.account(ident, AccountCommand::Lure(target));
            }
            Msg::AutoBattle { ident, state } => {
                self.runtime
                    .account(ident, AccountCommand::SetAutoBattle(state));
            }
            Msg::AutoLure { ident, state } => {
                self.runtime
                    .account(ident, AccountCommand::SetAutoLure(state));
            }
            Msg::CopyBattleOrder { ident } => {
                self.runtime.send(Command::CopyBattleOrder(ident));
            }
            Msg::CopyBestLures { ident } => {
                self.runtime.send(Command::CopyBestLures(ident));
            }
            Msg::Snapshot(snapshot) => {
                let snapshot = *snapshot;
                let Some(server) =
                    self.servers.get_mut(&snapshot.ident.server_id)
                else {
                    return Task::none();
                };
                server.accounts.insert(snapshot.ident.account, snapshot);
            }
            Msg::PreferenceChanged {
                ident,
                auto_battle,
                auto_lure,
            } => {
                let Some(server) = self.servers.get(&ident.server_id) else {
                    return Task::none();
                };
                let Some(account) = server.accounts.get(&ident.account) else {
                    return Task::none();
                };
                let name = account.name.clone();
                let Some(char_config) =
                    self.config.get_char_conf_mut(&name, ident.server_id)
                else {
                    return Task::none();
                };
                if let Some(auto_battle) = auto_battle {
                    char_config.auto_battle = auto_battle;
                }
                if let Some(auto_lure) = auto_lure {
                    char_config.auto_lure = auto_lure;
                }
                self.config.save();
            }
            Msg::ClipboardText(text) => {
                return iced::clipboard::write(text);
            }
        }
        Task::none()
    }
}

// --- View ---------------------------------------------------------------

fn account_status_indicator(
    player: &AccountInfo,
) -> Option<Element<'static, Message>> {
    let muted =
        |content: String| text(content).size(12).style(style::muted_text_style);
    let line = |icon: Element<'static, Message>,
                label: Element<'static, Message>| {
        row!(icon, label)
            .spacing(5)
            .align_y(Alignment::Center)
            .into()
    };
    match &player.status {
        AccountStatus::Idle => None,
        AccountStatus::LoggingIn => Some(line(
            lucide::loader().size(14.0).into(),
            muted(crate::t!("account-status-logging-in")).into(),
        )),
        AccountStatus::LoggingInAgain => Some(line(
            lucide::loader().size(14.0).into(),
            muted(crate::t!("account-status-logging-in-again")).into(),
        )),
        AccountStatus::Busy(label) => Some(tip(
            line(
                lucide::loader_circle().size(14.0).into(),
                muted(crate::t!("account-status-busy")).into(),
            ),
            label.clone(),
        )),
        AccountStatus::FatalError(error) => Some(tip(
            line(
                lucide::triangle_alert()
                    .size(14.0)
                    .style(style::danger_text_style)
                    .into(),
                text(crate::t!("account-status-error"))
                    .size(12)
                    .style(style::danger_text_style)
                    .into(),
            ),
            error.clone(),
        )),
    }
}

pub(crate) fn view_account<'a>(
    ident: AccountIdent,
    page: AccountPage,
    servers: &'a Servers,
    config: &'a Config,
    class_images: &'a ClassImages,
    confirm_paid_attack: Option<(AccountIdent, u32)>,
) -> Element<'a, Message> {
    let Some((server, player)) = servers.get_ident(&ident) else {
        return view_overview_empty_hint();
    };

    let selection = |this_page: AccountPage| -> Element<Message> {
        let label = match this_page {
            AccountPage::Scrapbook => crate::t!("account-tab-scrapbook"),
            AccountPage::Underworld => crate::t!("account-tab-underworld"),
        };
        button(text(label).size(12))
            .on_press(Message::Account(AccountMessage::ViewSubPage {
                player: player.ident,
                page: this_page,
            }))
            .padding([4, 8])
            .style(active_toolbar_button_style(this_page == page))
            .into()
    };

    let mut header_row = row!(
        back_button(
            crate::t!("common-accounts"),
            Message::Overview(OverviewMessage::ViewOverview)
        ),
        text(titlecase::titlecase(&player.name).to_string()).size(18),
        muted_text(get_server_code(&server.ident.url)).size(13),
    )
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    if let Some(status) = account_status_indicator(player) {
        header_row = header_row.push(status);
    }
    header_row = header_row
        .push(space::horizontal())
        .push(
            row!(
                selection(AccountPage::Scrapbook),
                selection(AccountPage::Underworld),
            )
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .push(tip(
            icon_button(
                lucide::sliders_vertical().size(15.0),
                Message::Account(AccountMessage::SetAccountConfig {
                    open: true,
                }),
            ),
            crate::t!("account-config-tooltip"),
        ));

    let header = container(header_row).padding([8, 16]).width(Length::Fill);

    let middle = match page {
        AccountPage::Scrapbook => view_scrapbook(
            server, player, config, class_images, confirm_paid_attack,
        ),
        AccountPage::Underworld => {
            view_underworld(server, player, config, class_images)
        }
    };

    column![
        header,
        rule::horizontal(1).style(style::separator_style),
        container(middle)
            .padding([12, 16])
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(Alignment::Start),
    ]
    .height(Length::Fill)
    .into()
}
