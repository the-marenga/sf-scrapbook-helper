use iced::Task;

use crate::{
    Config, ServerID, View,
    backend::{Command, RuntimeHandle},
    config::AvailableTheme,
};

use super::Message as AppMessage;

#[derive(Debug, Clone)]
pub enum Message {
    AdvancedLevelRestrict(bool),
    ShowClasses(bool),
    SetMaxThreads(usize),
    SetStartThreads(usize),
    SetBlacklistThr(usize),
    SetAutoFetch(bool),
    SetAutoPoll(bool),
    ViewSettings,
    ChangeTheme(AvailableTheme),
    ConfigSetAutoLogin {
        name: String,
        server: ServerID,
        nv: bool,
    },
    ConfigSetAutoBattle {
        name: String,
        server: ServerID,
        nv: bool,
    },
    ConfigSetAutoLure {
        name: String,
        server: ServerID,
        nv: bool,
    },
}

pub fn update(
    config: &mut Config,
    current_view: &mut View,
    rt: &RuntimeHandle,
    message: Message,
) -> Task<AppMessage> {
    match message {
        Message::AdvancedLevelRestrict(val) => {
            config.show_crawling_restrict = val;
            config.save();
        }
        Message::ShowClasses(val) => {
            config.show_class_icons = val;
            config.save();
        }
        Message::SetMaxThreads(nv) => {
            config.max_threads = nv.clamp(0, 50);
            config.start_threads =
                config.start_threads.clamp(0, 50.min(config.max_threads));
            config.save();
        }
        Message::SetStartThreads(nv) => {
            config.start_threads = nv.clamp(0, 50.min(config.max_threads));
            config.save();
        }
        Message::SetBlacklistThr(nv) => {
            config.blacklist_threshold = nv.max(1);
            config.save();
            rt.send(Command::SetBlacklistThreshold(config.blacklist_threshold));
        }
        Message::SetAutoFetch(b) => {
            config.auto_fetch_newest = b;
            config.save();
        }
        Message::SetAutoPoll(new_val) => {
            config.auto_poll = new_val;
            config.save();
            rt.send(Command::SetAutoPoll(new_val));
        }
        Message::ViewSettings => {
            *current_view = View::Settings;
        }
        Message::ChangeTheme(theme) => {
            config.theme = theme;
            config.save();
        }
        Message::ConfigSetAutoLogin { name, server, nv } => {
            let Some(char_config) = config.get_char_conf_mut(&name, server)
            else {
                return Task::none();
            };
            char_config.login = nv;
            config.save();
        }
        Message::ConfigSetAutoBattle { name, server, nv } => {
            let Some(char_config) = config.get_char_conf_mut(&name, server)
            else {
                return Task::none();
            };
            char_config.auto_battle = nv;
            config.save();
            rt.send(Command::SetPreferenceByName {
                server,
                name,
                auto_battle: Some(nv),
                auto_lure: None,
            });
        }
        Message::ConfigSetAutoLure { name, server, nv } => {
            let Some(char_config) = config.get_char_conf_mut(&name, server)
            else {
                return Task::none();
            };
            char_config.auto_lure = nv;
            config.save();
            rt.send(Command::SetPreferenceByName {
                server,
                name,
                auto_battle: None,
                auto_lure: Some(nv),
            });
        }
    }
    Task::none()
}
