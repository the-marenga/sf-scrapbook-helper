use iced::{
    Alignment, Element, Length,
    widget::{checkbox, column, text},
};

use crate::{
    ServerID,
    config::Config,
    message::{Message, SettingsMessage},
};

pub fn view_options<'a>(
    config: &'a Config,
    server_id: ServerID,
    name: &'a str,
) -> Element<'a, Message> {
    let Some(config) = config.get_char_conf(name, server_id) else {
        return text(
            "Use 'Remember me' during login to store player configurations",
        )
        .size(20)
        .into();
    };

    let mut all = column!().spacing(20).width(Length::Fixed(300.0));
    let select_name = name.to_string();

    all = all.push(
        checkbox(config.login)
            .label("Automatically login on startup")
            .on_toggle({
                let name = select_name.clone();
                move |nv| {
                    Message::Settings(SettingsMessage::ConfigSetAutoLogin {
                        name: name.clone(),
                        server: server_id,
                        nv,
                    })
                }
            }),
    );

    all = all.push(
        checkbox(config.auto_battle)
            .label("Enable auto-battle on login")
            .on_toggle({
                let name = select_name.clone();
                move |nv| {
                    Message::Settings(SettingsMessage::ConfigSetAutoBattle {
                        name: name.clone(),
                        server: server_id,
                        nv,
                    })
                }
            }),
    );

    all = all.push(
        checkbox(config.auto_lure)
            .label("Enable auto-lure on login")
            .on_toggle({
                let name = select_name.clone();
                move |nv| {
                    Message::Settings(SettingsMessage::ConfigSetAutoLure {
                        name: name.clone(),
                        server: server_id,
                        nv,
                    })
                }
            }),
    );

    column!(all)
        .padding(20)
        .height(Length::Fill)
        .width(Length::Fill)
        .align_x(Alignment::Center)
        .into()
}
