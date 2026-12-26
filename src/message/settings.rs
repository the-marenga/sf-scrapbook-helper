use iced::Task;

use crate::{Config, ServerID, View, config::AvailableTheme};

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
    message: Message,
) -> Task<AppMessage> {
    match message {
        Message::AdvancedLevelRestrict(val) => {
            config.show_crawling_restrict = val;
            _ = config.write();
        }
        Message::ShowClasses(val) => {
            config.show_class_icons = val;
            _ = config.write();
        }
        Message::SetMaxThreads(nv) => {
            config.max_threads = nv.clamp(0, 50);
            config.start_threads =
                config.start_threads.clamp(0, 50.min(config.max_threads));
            _ = config.write();
        }
        Message::SetStartThreads(nv) => {
            config.start_threads = nv.clamp(0, 50.min(config.max_threads));
            _ = config.write();
        }
        Message::SetBlacklistThr(nv) => {
            config.blacklist_threshold = nv.max(1);
            _ = config.write();
        }
        Message::SetAutoFetch(b) => {
            config.auto_fetch_newest = b;
            _ = config.write();
        }
        Message::SetAutoPoll(new_val) => {
            config.auto_poll = new_val;
            _ = config.write();
        }
        Message::ViewSettings => {
            *current_view = View::Settings;
        }
        Message::ChangeTheme(theme) => {
            config.theme = theme;
            _ = config.write();
        }
        Message::ConfigSetAutoLogin { name, server, nv } => {
            let Some(char_config) = config.get_char_conf_mut(&name, server)
            else {
                return Task::none();
            };
            char_config.login = nv;
            _ = config.write();
        }
        Message::ConfigSetAutoBattle { name, server, nv } => {
            let Some(char_config) = config.get_char_conf_mut(&name, server)
            else {
                return Task::none();
            };
            char_config.auto_battle = nv;
            _ = config.write();
        }
        Message::ConfigSetAutoLure { name, server, nv } => {
            let Some(char_config) = config.get_char_conf_mut(&name, server)
            else {
                return Task::none();
            };
            char_config.auto_lure = nv;
            _ = config.write();
        }
    }
    Task::none()
}
