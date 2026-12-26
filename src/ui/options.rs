use iced::{
    Alignment, Element, Length,
    alignment::Horizontal,
    widget::{button, checkbox, column, container, row, rule, space, text},
};

use super::style;
use crate::{
    ServerID,
    config::Config,
    message::{AccountMessage, Message, SettingsMessage},
};

fn view_options_rows<'a>(
    config: &'a Config,
    server_id: ServerID,
    name: &'a str,
) -> Option<Element<'a, Message>> {
    let char_config = config.get_char_conf(name, server_id)?;
    let input_name = name.to_string();

    let login_row = container(
        row!(
            checkbox(char_config.login)
                .label("Auto-login")
                .on_toggle({
                    let name = input_name.clone();
                    move |nv| {
                        Message::Settings(SettingsMessage::ConfigSetAutoLogin {
                            name: name.clone(),
                            server: server_id,
                            nv,
                        })
                    }
                }),
            super::help_icon(
                "Log in automatically when the helper starts."
            ),
        )
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .padding([10, 14])
    .width(Length::Fill);

    let battle_row = container(
        row!(
            checkbox(char_config.auto_battle)
                .label("Auto-battle")
                .on_toggle({
                    let name = input_name.clone();
                    move |nv| {
                        Message::Settings(SettingsMessage::ConfigSetAutoBattle {
                            name: name.clone(),
                            server: server_id,
                            nv,
                        })
                    }
                }),
            super::help_icon(
                "Enables auto-battle for future logins and immediately while the account is online."
            ),
        )
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .padding([10, 14])
    .width(Length::Fill);

    let lure_row = container(
        row!(
            checkbox(char_config.auto_lure)
                .label("Auto-lure")
                .on_toggle({
                    let name = input_name;
                    move |nv| {
                        Message::Settings(SettingsMessage::ConfigSetAutoLure {
                            name: name.clone(),
                            server: server_id,
                            nv,
                        })
                    }
                }),
            super::help_icon(
                "Enables auto-lure for future logins and immediately while the account is online."
            ),
        )
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .padding([10, 14])
    .width(Length::Fill);

    Some(
        column![
            login_row,
            rule::horizontal(1).style(style::separator_style),
            battle_row,
            rule::horizontal(1).style(style::separator_style),
            lure_row,
        ]
        .width(Length::Fill)
        .into(),
    )
}

pub fn view_options<'a>(
    config: &'a Config,
    server_id: ServerID,
    name: &'a str,
) -> Element<'a, Message> {
    let Some(rows) = view_options_rows(config, server_id, name) else {
        let empty = container(
            super::muted_text("This account has no saved configuration.")
                .size(13),
        )
        .padding(14)
        .style(style::card_style)
        .width(Length::Fixed(520.0));
        return container(empty)
            .width(Length::Fill)
            .align_x(Horizontal::Center)
            .into();
    };

    let header = container(
        row!(text("Configuration").size(14))
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .padding([10, 14])
    .style(style::table_header_style)
    .width(Length::Fill);

    let card = container(
        column![
            header,
            rule::horizontal(1).style(style::separator_style),
            rows,
        ]
        .width(Length::Fill),
    )
    .style(style::card_style)
    .width(Length::Fixed(520.0));

    container(card)
        .width(Length::Fill)
        .align_x(Horizontal::Center)
        .into()
}

pub(super) fn account_config_modal_content<'a>(
    config: &'a Config,
    server_id: ServerID,
    name: &'a str,
) -> Element<'a, Message> {
    let header = container(
        row!(
            text("Account Configuration").size(14),
            space::horizontal(),
            super::muted_text(titlecase::titlecase(name).to_string())
                .size(12),
        )
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .padding([10, 14])
    .style(style::table_header_style)
    .width(Length::Fill);

    let body: Element<'a, Message> =
        if let Some(rows) = view_options_rows(config, server_id, name) {
            rows
        } else {
            container(
                super::muted_text(
                    "This account has no saved configuration.",
                )
                .size(12),
            )
            .padding([12, 14])
            .width(Length::Fill)
            .into()
        };

    let done = button(text("Done").size(12))
        .padding([4, 10])
        .style(button::primary)
        .on_press(Message::Account(AccountMessage::SetAccountConfig {
            open: false,
        }));
    let footer = container(
        row!(space::horizontal(), done)
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .padding([10, 14])
    .width(Length::Fill);

    let card = container(
        column![
            header,
            rule::horizontal(1).style(style::separator_style),
            body,
            rule::horizontal(1).style(style::separator_style),
            footer,
        ]
        .width(Length::Fill),
    )
    .style(style::modal_card_style)
    .width(Length::Fixed(460.0));

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Horizontal::Center)
        .align_y(Alignment::Center)
        .padding(20)
        .style(style::modal_scrim_style)
        .into()
}
