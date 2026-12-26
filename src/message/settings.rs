use iced::{Task, Theme};

use super::Message as AppMessage;
use crate::{
    Config, ServerID,
    backend::{Command, RuntimeHandle},
    overview::OverviewState,
};

#[derive(Debug, Clone)]
pub enum Message {
    SetBlacklistThr(usize),
    SetAutoFetch(bool),
    SetAutoPoll(bool),
    SetSimulationIterations(u32),
    OpenSettings,
    CloseSettings,
    ChangeTheme(Theme),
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
    overview: &mut OverviewState,
    rt: &RuntimeHandle,
    message: Message,
) -> Task<AppMessage> {
    match message {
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
        Message::SetSimulationIterations(nv) => {
            config.simulation_iterations = nv.clamp(1_000, 50_000);
            config.save();
            rt.send(Command::SetSimulationIterations(
                config.simulation_iterations,
            ));
        }
        Message::OpenSettings => {
            overview.settings_open = true;
        }
        Message::CloseSettings => {
            overview.settings_open = false;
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
