use iced::widget::{checkbox, column, container, row, rule, space, text};
use iced::{Alignment, Element, Length};

use super::{
    done_button, modal_card, modal_footer, modal_header, muted_text,
    option_row, style,
};
use crate::ServerID;
use crate::app::Message;
use crate::features::account::AccountMessage;
use crate::features::settings::SettingsMessage;
use crate::persist::config::Config;

pub(crate) fn view_options_rows<'a>(
    config: &'a Config,
    server_id: ServerID,
    name: &'a str,
) -> Option<Element<'a, Message>> {
    let char_config = config.get_char_conf(name, server_id)?;
    let input_name = name.to_string();

    let login_row = option_row(
        checkbox(char_config.login).label("Auto-login").on_toggle({
            let name = input_name.clone();
            move |nv| {
                Message::Settings(SettingsMessage::ConfigSetAutoLogin {
                    name: name.clone(),
                    server: server_id,
                    nv,
                })
            }
        }),
        "Log in automatically when the helper starts.",
    );

    let battle_row = option_row(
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
        "Enables auto-battle for future logins and immediately while the \
         account is online.",
    );

    let lure_row = option_row(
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
        "Enables auto-lure for future logins and immediately while the \
         account is online.",
    );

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

pub(crate) fn account_config_modal_content<'a>(
    config: &'a Config,
    server_id: ServerID,
    name: &'a str,
) -> Element<'a, Message> {
    let header = modal_header(
        row!(
            text("Account Configuration").size(14),
            space::horizontal(),
            muted_text(titlecase::titlecase(name).to_string()).size(12),
        )
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    );

    let body: Element<'a, Message> =
        if let Some(rows) = view_options_rows(config, server_id, name) {
            rows
        } else {
            container(
                muted_text("This account has no saved configuration.").size(12),
            )
            .padding([12, 14])
            .width(Length::Fill)
            .into()
        };

    let done =
        done_button(Message::Account(AccountMessage::SetAccountConfig {
            open: false,
        }));
    let footer = modal_footer(
        row!(space::horizontal(), done)
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    );

    modal_card(460.0, vec![header, body, footer])
}
