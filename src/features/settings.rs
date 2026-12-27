use iced::{Task, Theme};

use crate::ServerID;
use crate::app::{App, Message};
use crate::runtime::Command;

#[derive(Debug, Clone)]
pub enum SettingsMessage {
    SetBlacklistThr(usize),
    SetAutoFetch(bool),
    SetAutoPoll(bool),
    SetSimulationIterations(u32),
    OpenSettings,
    CloseSettings,
    ChangeTheme(Theme),
    ChangeLanguage(Option<String>),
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

impl App {
    pub(crate) fn handle_settings(
        &mut self,
        message: SettingsMessage,
    ) -> Task<Message> {
        use SettingsMessage as Msg;
        match message {
            Msg::SetBlacklistThr(nv) => {
                self.config.blacklist_threshold = nv.max(1);
                self.config.save();
                self.runtime.send(Command::SetBlacklistThreshold(
                    self.config.blacklist_threshold,
                ));
            }
            Msg::SetAutoFetch(b) => {
                self.config.auto_fetch_newest = b;
                self.config.save();
            }
            Msg::SetAutoPoll(new_val) => {
                self.config.auto_poll = new_val;
                self.config.save();
                self.runtime.send(Command::SetAutoPoll(new_val));
            }
            Msg::SetSimulationIterations(nv) => {
                self.config.simulation_iterations = nv.clamp(1_000, 50_000);
                self.config.save();
                self.runtime.send(Command::SetSimulationIterations(
                    self.config.simulation_iterations,
                ));
            }
            Msg::OpenSettings => {
                self.overview.settings_open = true;
            }
            Msg::CloseSettings => {
                self.overview.settings_open = false;
            }
            Msg::ChangeTheme(theme) => {
                self.config.theme = theme;
                self.config.save();
            }
            Msg::ChangeLanguage(language) => {
                match language.as_deref() {
                    Some(code) => crate::i18n::set_language(code),
                    None => {
                        if let Some(system) = crate::i18n::system_language() {
                            crate::i18n::set_language(&system);
                        } else {
                            crate::i18n::set_language(
                                crate::i18n::DEFAULT_LANGUAGE,
                            );
                        }
                    }
                }
                self.config.language = language;
                self.config.save();
            }
            Msg::ConfigSetAutoLogin { name, server, nv } => {
                let Some(char_config) =
                    self.config.get_char_conf_mut(&name, server)
                else {
                    return Task::none();
                };
                char_config.login = nv;
                self.config.save();
            }
            Msg::ConfigSetAutoBattle { name, server, nv } => {
                let Some(char_config) =
                    self.config.get_char_conf_mut(&name, server)
                else {
                    return Task::none();
                };
                char_config.auto_battle = nv;
                self.config.save();
                self.runtime.send(Command::SetPreferenceByName {
                    server,
                    name,
                    auto_battle: Some(nv),
                    auto_lure: None,
                });
            }
            Msg::ConfigSetAutoLure { name, server, nv } => {
                let Some(char_config) =
                    self.config.get_char_conf_mut(&name, server)
                else {
                    return Task::none();
                };
                char_config.auto_lure = nv;
                self.config.save();
                self.runtime.send(Command::SetPreferenceByName {
                    server,
                    name,
                    auto_battle: None,
                    auto_lure: Some(nv),
                });
            }
        }
        Task::none()
    }
}

// --- View ---------------------------------------------------------------

use iced::widget::{checkbox, column, container, pick_list, row, space, text};
use iced::{Alignment, Element, Length};
use iced_aw::number_input;

use crate::persist::config::Config;
use crate::ui::widgets::*;

pub(crate) fn settings_modal_content<'a>(
    config: &'a Config,
) -> Element<'a, Message> {
    let theme_picker = pick_list(Theme::ALL, Some(config.theme.clone()), |v| {
        Message::Settings(SettingsMessage::ChangeTheme(v))
    })
    .width(Length::Fill);

    let theme_row = setting_row(
        crate::t!("settings-theme-label"),
        crate::t!("settings-theme-hint"),
        8.0,
        container(theme_picker).width(Length::Fixed(190.0)),
    );

    #[derive(Clone, PartialEq)]
    struct LanguageOption {
        code: Option<String>,
        label: String,
    }
    impl std::fmt::Display for LanguageOption {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(&self.label)
        }
    }
    let mut language_options = vec![LanguageOption {
        code: None,
        label: crate::t!("settings-language-system"),
    }];
    for (code, name) in crate::i18n::SUPPORTED_LANGUAGES {
        language_options.push(LanguageOption {
            code: Some(code.to_string()),
            label: name.to_string(),
        });
    }
    let current_language = language_options
        .iter()
        .find(|option| option.code == config.language)
        .cloned();
    let language_picker =
        pick_list(language_options, current_language, |option| {
            Message::Settings(SettingsMessage::ChangeLanguage(option.code))
        })
        .width(Length::Fill);

    let language_row = setting_row(
        crate::t!("settings-language-label"),
        crate::t!("settings-language-hint"),
        8.0,
        container(language_picker).width(Length::Fixed(190.0)),
    );

    let auto_fetch_hof = checkbox_help_row(
        checkbox(config.auto_fetch_newest)
            .label(crate::t!("settings-auto-fetch-label"))
            .on_toggle(|v| Message::Settings(SettingsMessage::SetAutoFetch(v))),
        crate::t!("settings-auto-fetch-hint"),
    );

    let auto_poll = checkbox_help_row(
        checkbox(config.auto_poll)
            .label(crate::t!("settings-auto-poll-label"))
            .on_toggle(|v| Message::Settings(SettingsMessage::SetAutoPoll(v))),
        crate::t!("settings-auto-poll-hint"),
    );

    let simulation_iterations =
        number_input(&config.simulation_iterations, 1_000..=50_000u32, |v| {
            Message::Settings(SettingsMessage::SetSimulationIterations(v))
        })
        .step(1_000);
    let simulation_iterations = setting_row(
        crate::t!("settings-simulation-label"),
        crate::t!("settings-simulation-hint"),
        8.0,
        simulation_iterations,
    );

    let blacklist_threshold =
        number_input(&config.blacklist_threshold, 0..=10, |v| {
            Message::Settings(SettingsMessage::SetBlacklistThr(v))
        });

    let blacklist_threshold = setting_row(
        crate::t!("settings-blacklist-label"),
        crate::t!("settings-blacklist-hint"),
        8.0,
        blacklist_threshold,
    );

    let header = modal_header(
        row!(text(crate::t!("settings-title")).size(14))
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    );

    let body = container(
        column!(
            language_row, theme_row, auto_fetch_hof, auto_poll,
            simulation_iterations, blacklist_threshold,
        )
        .spacing(12)
        .width(Length::Fill),
    )
    .padding([12, 14])
    .width(Length::Fill);

    let done = done_button(Message::Settings(SettingsMessage::CloseSettings));
    modal_card(
        460.0,
        vec![
            header,
            body.into(),
            modal_footer(
                row!(space::horizontal(), done)
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
            ),
        ],
    )
}
