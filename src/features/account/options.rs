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
        checkbox(char_config.login)
            .label(crate::t!("account-option-auto-login"))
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
        crate::t!("account-option-auto-login-hint"),
    );

    let battle_row = option_row(
        checkbox(char_config.auto_battle)
            .label(crate::t!("account-option-auto-battle"))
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
        crate::t!("account-option-auto-battle-hint"),
    );

    let lure_row = option_row(
        checkbox(char_config.auto_lure)
            .label(crate::t!("account-option-auto-lure"))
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
        crate::t!("account-option-auto-lure-hint"),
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
            text(crate::t!("account-config-title")).size(14),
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
            container(muted_text(crate::t!("account-config-empty")).size(12))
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
