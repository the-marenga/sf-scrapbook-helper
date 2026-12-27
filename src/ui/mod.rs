use iced::alignment::Horizontal;
use iced::widget::{button, column, container, row, rule, space, text};
use iced::{Alignment, Element, Length};
use iced_fonts::lucide;

use crate::app::{Message, SystemMessage};
use crate::features::account::*;
use crate::features::crawling::crawler_modal_content;
use crate::features::login::*;
use crate::features::overview::*;
use crate::features::settings::{SettingsMessage, settings_modal_content};
use crate::model::server::Servers;
use crate::persist::config::Config;
use crate::{ClassImages, View};

pub(crate) mod modal;
pub(crate) mod style;
pub(crate) mod widgets;

use widgets::*;

pub(crate) fn back_button(
    label: impl Into<String>,
    message: Message,
) -> Element<'static, Message> {
    toolbar_action(
        lucide::arrow_left().size(16.0),
        text(label.into()),
        style::toolbar_button_style,
        Some(message),
    )
}

pub(crate) fn subview_header<'a>(
    title: impl Into<String>,
    back_message: Message,
) -> Element<'a, Message> {
    column![
        container(
            row!(
                back_button(crate::t!("common-accounts"), back_message),
                text(title.into()).size(20),
                space::horizontal(),
                button(lucide::settings().size(16.0))
                    .padding([4, 8])
                    .style(style::toolbar_button_style)
                    .on_press(Message::Settings(SettingsMessage::OpenSettings)),
            )
            .spacing(15)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .padding([10, 16])
        .width(Length::Fill),
        rule::horizontal(1).style(style::separator_style),
    ]
    .into()
}

pub fn view<'a>(
    current_view: &'a View,
    config: &'a Config,
    login_state: &'a LoginState,
    servers: &'a Servers,
    overview: &'a OverviewState,
    class_images: &'a ClassImages,
    should_update: bool,
) -> Element<'a, Message> {
    let view: Element<'a, Message> = match current_view {
        View::Account { ident, page } => view_account(
            *ident, *page, servers, config, class_images,
            overview.confirm_paid_attack,
        ),
        View::Overview => view_overview(servers, overview, config, login_state),
    };
    let view = if overview.settings_open {
        modal::modal(
            view,
            settings_modal_content(config),
            true,
            Some(Message::Settings(SettingsMessage::CloseSettings)),
        )
    } else if overview.account_config_open
        && let View::Account { ident, .. } = current_view
        && let Some((server, player)) = servers.get_ident(ident)
    {
        modal::modal(
            view,
            account_config_modal_content(config, server.ident.id, &player.name),
            true,
            Some(Message::Account(AccountMessage::SetAccountConfig {
                open: false,
            })),
        )
    } else if overview.crawler_settings_open
        && let View::Account { ident, .. } = current_view
        && let Some(server) = servers.get(&ident.server_id)
    {
        modal::modal(
            view,
            crawler_modal_content(server, config),
            true,
            Some(Message::Account(AccountMessage::SetCrawlerSettings {
                open: false,
            })),
        )
    } else if matches!(current_view, View::Overview) {
        if login_state.is_add_account_open() {
            let add_overlay = add_account_modal_content(config, login_state);
            modal::modal(
                view,
                add_overlay,
                true,
                Some(Message::Login(LoginMessage::CloseAddAccount)),
            )
        } else {
            let settings_overlay = account_settings_modal_content(
                servers, config, login_state, overview,
            );
            modal::modal(
                view,
                settings_overlay,
                overview.settings_draft.is_some(),
                Some(Message::Overview(OverviewMessage::CloseAccountSettings)),
            )
        }
    } else {
        view
    };
    let main_part = container(view)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Horizontal::Center);
    let mut res = column!().height(Length::Fill);

    if should_update {
        let dl_button = button(text(crate::t!("app-download"))).on_press(
                Message::System(SystemMessage::OpenLink("https://github.com/the-marenga/sf-scrapbook-helper/releases/latest".to_string()))
            );

        let ignore_button = button(text(crate::t!("app-ignore")))
            .on_press(Message::System(SystemMessage::UpdateResult(false)))
            .style(button::danger);

        let update_msg = row!(
            space::horizontal(),
            text(crate::t!("app-update-available")).size(20),
            dl_button,
            space::horizontal(),
            ignore_button,
        )
        .align_y(Alignment::Center)
        .spacing(10)
        .width(Length::Fill)
        .padding(15);

        res = res.push(update_msg);
    }
    if matches!(current_view, View::Overview) {
        res = res.push(app_bar(
            current_view, servers, config, login_state, overview,
        ));
    }
    res.push(main_part).into()
}
