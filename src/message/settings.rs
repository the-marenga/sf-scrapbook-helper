use iced::Task;

use crate::*;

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

impl Helper {
    pub(super) fn handle_settings(
        &mut self,
        message: Message,
    ) -> Task<AppMessage> {
        match message {
            Message::AdvancedLevelRestrict(val) => {
                self.config.show_crawling_restrict = val;
                _ = self.config.write();
            }
            Message::ShowClasses(val) => {
                self.config.show_class_icons = val;
                _ = self.config.write();
            }
            Message::SetMaxThreads(nv) => {
                self.config.max_threads = nv.clamp(0, 50);
                self.config.start_threads = self
                    .config
                    .start_threads
                    .clamp(0, 50.min(self.config.max_threads));
                _ = self.config.write();
            }
            Message::SetStartThreads(nv) => {
                self.config.start_threads =
                    nv.clamp(0, 50.min(self.config.max_threads));
                _ = self.config.write();
            }
            Message::SetBlacklistThr(nv) => {
                self.config.blacklist_threshold = nv.max(1);
                _ = self.config.write();
            }
            Message::SetAutoFetch(b) => {
                self.config.auto_fetch_newest = b;
                _ = self.config.write();
            }
            Message::SetAutoPoll(new_val) => {
                self.config.auto_poll = new_val;
                _ = self.config.write();
            }
            Message::ViewSettings => {
                self.current_view = View::Settings;
            }
            Message::ChangeTheme(theme) => {
                self.config.theme = theme;
                _ = self.config.write();
            }
            Message::ConfigSetAutoLogin { name, server, nv } => {
                let Some(config) = self.config.get_char_conf_mut(&name, server)
                else {
                    return Task::none();
                };
                config.login = nv;
                _ = self.config.write();
            }
            Message::ConfigSetAutoBattle { name, server, nv } => {
                let Some(config) = self.config.get_char_conf_mut(&name, server)
                else {
                    return Task::none();
                };
                config.auto_battle = nv;
                _ = self.config.write();
            }
            Message::ConfigSetAutoLure { name, server, nv } => {
                let Some(config) = self.config.get_char_conf_mut(&name, server)
                else {
                    return Task::none();
                };
                config.auto_lure = nv;
                _ = self.config.write();
            }
        }
        Task::none()
    }
}
