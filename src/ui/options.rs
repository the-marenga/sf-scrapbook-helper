use iced::{
    Alignment, Element, Length,
    widget::{checkbox, column, text},
};

use crate::{
    config::Config,
    message::{Message, SettingsMessage},
    player::AccountInfo,
    server::ServerInfo,
};

pub fn view_options<'a>(
    player: &'a AccountInfo,
    og_server: &'a ServerInfo,
    config: &'a Config,
) -> Element<'a, Message> {
    let config = config.get_char_conf(&player.name, og_server.ident.id);

    let Some(config) = config else {
        return text(
            "Use 'Remember me' during login to store player configurations",
        )
        .size(20)
        .into();
    };

    let mut all = column!().spacing(20).width(Length::Fixed(300.0));

    all = all.push(
        checkbox(config.login)
            .label("Automatically login on startup")
            .on_toggle(|nv| {
                Message::Settings(SettingsMessage::ConfigSetAutoLogin {
                    name: player.name.clone(),
                    server: og_server.ident.id,
                    nv,
                })
            }),
    );

    all = all.push(
        checkbox(config.auto_battle)
            .label("Enable auto-battle on login")
            .on_toggle(|nv| {
                Message::Settings(SettingsMessage::ConfigSetAutoBattle {
                    name: player.name.clone(),
                    server: og_server.ident.id,
                    nv,
                })
            }),
    );

    all = all.push(
        checkbox(config.auto_lure)
            .label("Enable auto-lure on login")
            .on_toggle(|nv| {
                Message::Settings(SettingsMessage::ConfigSetAutoLure {
                    name: player.name.clone(),
                    server: og_server.ident.id,
                    nv,
                })
            }),
    );

    column!(all)
        .padding(20)
        .height(Length::Fill)
        .width(Length::Fill)
        .align_x(Alignment::Center)
        .into()
}
