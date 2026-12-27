use std::collections::HashMap;
use std::time::Duration;

use iced::futures::{Stream, stream};
use iced::{Element, Subscription, Task, Theme};
use log::{debug, warn};
use sf_api::gamestate::character::Class;
use tokio::time::sleep;

use crate::AccountIdent;
use crate::features::account::AccountMessage;
use crate::features::crawling::CrawlingMessage;
use crate::features::login::{LoginMessage, LoginState, LoginType, SSOStatus};
use crate::features::overview::{OverviewMessage, OverviewState};
use crate::features::settings::SettingsMessage;
use crate::model::server::Servers;
use crate::persist::config::{AccountConfig, Config};
use crate::persist::update;
use crate::runtime::{RuntimeHandle, RuntimeKey};

#[derive(Debug, Clone)]
pub enum SystemMessage {
    UIActive,
    FontLoaded(Result<(), iced::font::Error>),
    ClassImagesLoaded(Vec<ClassIconData>),
    UpdateResult(bool),
    OpenLink(String),
    FocusNext,
    FocusPrevious,
}

#[derive(Debug, Clone)]
pub enum Message {
    Login(LoginMessage),
    Overview(OverviewMessage),
    Account(AccountMessage),
    Crawling(CrawlingMessage),
    Settings(SettingsMessage),
    System(SystemMessage),
}

pub struct App {
    pub(crate) servers: Servers,
    pub(crate) current_view: View,
    pub(crate) login_state: LoginState,
    pub(crate) overview: OverviewState,
    pub(crate) config: Config,
    pub(crate) should_update: bool,
    pub(crate) class_images: ClassImages,
    pub(crate) runtime: RuntimeHandle,
    pub(crate) runtime_key: RuntimeKey,
}

// Disambiguates running subscriptions
#[derive(Debug, Hash, PartialEq, Eq)]
enum SubIdent {
    RefreshUI,
}

fn refresh_stream(_: &SubIdent) -> impl Stream<Item = Message> + Send + use<> {
    stream::unfold((), |()| async {
        sleep(Duration::from_millis(200)).await;
        Some((Message::System(SystemMessage::UIActive), ()))
    })
}

pub struct ClassImages {
    handles: HashMap<Class, iced::widget::image::Handle>,
}

#[derive(Clone)]
pub struct ClassIconData {
    pub class: Class,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl std::fmt::Debug for ClassIconData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClassIconData")
            .field("class", &self.class)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("pixels_len", &self.pixels.len())
            .finish()
    }
}

const CLASS_ICON_BASE: &str = "https://files.marenga.dev/sfgame/assets/icons/";

const CLASS_ICONS: [(Class, &str); 13] = [
    (Class::Warrior, "1_warrior_icon.png"),
    (Class::Mage, "2_mage_icon.png"),
    (Class::Scout, "3_scout_icon.png"),
    (Class::Assassin, "4_assassin_icon.png"),
    (Class::BattleMage, "5_battlemage_icon.png"),
    (Class::Berserker, "6_berserker_icon.png"),
    (Class::DemonHunter, "7_demonhunter_icon.png"),
    (Class::Druid, "8_druid_icon.png"),
    (Class::Bard, "9_bard_icon.png"),
    (Class::Necromancer, "10_necromancer_icon.png"),
    (Class::Paladin, "11_paladin_icon.png"),
    (Class::PlagueDoctor, "12_plaguedoctor_icon.png"),
    (Class::BloodWeaver, "13_bloodweaver_icon.png"),
];

async fn fetch_class_icon(
    client: &reqwest::Client,
    class: Class,
    file: &str,
) -> Option<ClassIconData> {
    let url = format!("{CLASS_ICON_BASE}{file}");
    let resp = match client.get(&url).send().await {
        Ok(resp) => resp,
        Err(e) => {
            warn!("Failed to request class icon for {class:?}: {e}");
            return None;
        }
    };
    let status = resp.status();
    if !status.is_success() {
        if status == reqwest::StatusCode::NOT_FOUND {
            debug!("Class icon for {class:?} is not available at {url}");
        } else {
            warn!("Class icon request for {class:?} failed with {status}");
        }
        return None;
    }
    let bytes = match resp.bytes().await {
        Ok(bytes) => bytes,
        Err(e) => {
            warn!("Failed to read class icon for {class:?}: {e}");
            return None;
        }
    };
    let image = match image::load_from_memory(&bytes) {
        Ok(image) => image,
        Err(e) => {
            warn!("Failed to decode class icon for {class:?}: {e}");
            return None;
        }
    };
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(ClassIconData {
        class,
        width,
        height,
        pixels: rgba.into_raw(),
    })
}

async fn fetch_class_images() -> Vec<ClassIconData> {
    let client = match reqwest::ClientBuilder::new()
        .user_agent("sf-scrapbook-helper")
        .build()
    {
        Ok(client) => client,
        Err(e) => {
            warn!("Failed to build HTTP client for class images: {e}");
            return Vec::new();
        }
    };

    let tasks = CLASS_ICONS.into_iter().map(|(class, file)| {
        let client = client.clone();
        async move { fetch_class_icon(&client, class, file).await }
    });
    iced::futures::future::join_all(tasks)
        .await
        .into_iter()
        .flatten()
        .collect()
}

impl Default for ClassImages {
    fn default() -> Self {
        Self::new()
    }
}

impl ClassImages {
    pub fn new() -> ClassImages {
        ClassImages {
            handles: HashMap::new(),
        }
    }

    pub fn get_handle(
        &self,
        class: Class,
    ) -> Option<iced::widget::image::Handle> {
        self.handles.get(&class).cloned()
    }

    pub fn update(&mut self, icons: Vec<ClassIconData>) {
        for icon in icons {
            self.handles.insert(
                icon.class,
                iced::widget::image::Handle::from_rgba(
                    icon.width, icon.height, icon.pixels,
                ),
            );
        }
    }
}

impl App {
    pub fn new() -> (Self, Task<Message>) {
        let config = Config::load();
        crate::i18n::init(config.language.as_deref());
        let (runtime, runtime_key) = crate::runtime::start_runtime(
            config.blacklist_threshold, config.auto_poll,
            config.simulation_iterations,
        );
        let helper = App {
            servers: Default::default(),
            login_state: LoginState {
                login_typ: LoginType::SFAccount,
                name: String::new(),
                password: String::new(),
                server: "f1.sfgame.net".to_string(),
                error: None,
                active_sso: vec![],
                import_que: vec![],
                pending_sf_imports: vec![],
                google_sso: SSOStatus::Initializing,
                steam_sso: SSOStatus::Initializing,
                selected_sf: None,
                modal: None,
                imported_entries: Default::default(),
                server_options: vec![],
                server_combo: Default::default(),
                server_list_loading: false,
                server_list_error: None,
                next_attempt: 0,
                add_account_attempt: None,
                import_attempts: vec![],
            },
            current_view: View::Overview,
            overview: Default::default(),
            should_update: false,
            class_images: ClassImages::new(),
            config,
            runtime,
            runtime_key,
        };

        let fetch_update =
            Task::perform(async { update::check_update().await }, |res| {
                let update = match res {
                    Ok(update) => update,
                    Err(err) => {
                        debug!("Update check failed: {err:#}");
                        false
                    }
                };
                Message::System(SystemMessage::UpdateResult(update))
            });
        let fetch_class_images = Task::perform(fetch_class_images(), |icons| {
            Message::System(SystemMessage::ClassImagesLoaded(icons))
        });
        let mut commands = vec![fetch_update, fetch_class_images];

        commands.push(
            iced::font::load(iced_fonts::LUCIDE_FONT_BYTES)
                .map(|res| Message::System(SystemMessage::FontLoaded(res))),
        );

        let mut loading = 0;

        for acc in &helper.config.accounts {
            match acc {
                AccountConfig::Regular { config, .. } => {
                    if config.login {
                        let acc = acc.clone();
                        loading += 1;
                        commands.push(Task::perform(
                            async move {
                                sleep(Duration::from_millis(
                                    (loading - 1) * 200,
                                ))
                                .await
                            },
                            move |_| {
                                Message::Login(LoginMessage::Login {
                                    account: acc,
                                    auto_login: true,
                                })
                            },
                        ));
                    }
                }
                AccountConfig::SF { characters, .. } => {
                    if characters.iter().any(|a| a.config.login) {
                        loading += 1;
                        let acc = acc.clone();
                        commands.push(Task::perform(
                            async move {
                                sleep(Duration::from_millis(
                                    (loading - 1) * 200,
                                ))
                                .await
                            },
                            move |_| {
                                Message::Login(LoginMessage::Login {
                                    account: acc,
                                    auto_login: true,
                                })
                            },
                        ));
                    }
                }
            }
        }

        (helper, Task::batch(commands))
    }

    pub fn theme(&self) -> Theme {
        self.config.theme.clone()
    }

    pub fn title(&self) -> String {
        crate::t!("app-window-title", version = env!("CARGO_PKG_VERSION"))
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Login(msg) => self.handle_login(msg),
            Message::Overview(msg) => self.handle_overview(msg),
            Message::Account(msg) => self.handle_account(msg),
            Message::Crawling(msg) => self.handle_crawling(msg),
            Message::Settings(msg) => self.handle_settings(msg),
            Message::System(msg) => self.handle_system(msg),
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        crate::ui::view(
            &self.current_view, &self.config, &self.login_state, &self.servers,
            &self.overview, &self.class_images, self.should_update,
        )
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![];
        let needs_clock = matches!(
            self.current_view,
            View::Overview
                | View::Account {
                    page: AccountPage::Scrapbook,
                    ..
                }
        );
        if needs_clock {
            subs.push(Subscription::run_with(
                SubIdent::RefreshUI,
                refresh_stream,
            ));
        }

        subs.push(Subscription::run_with(
            self.runtime_key.clone(),
            crate::runtime::runtime_stream,
        ));
        subs.push(iced::keyboard::listen().filter_map(|event| match event {
            iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(
                    iced::keyboard::key::Named::Tab,
                ),
                modifiers,
                ..
            } if modifiers.shift() => Some(Message::System(
                SystemMessage::FocusPrevious,
            )),
            iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(
                    iced::keyboard::key::Named::Tab,
                ),
                ..
            } => Some(Message::System(SystemMessage::FocusNext)),
            _ => None,
        }));

        Subscription::batch(subs)
    }
}

// --- Feature handlers -------------------------------------------------------

impl App {
    fn handle_system(&mut self, message: SystemMessage) -> Task<Message> {
        use SystemMessage as Msg;
        match message {
            Msg::UIActive => {}
            Msg::FontLoaded(_) => {}
            Msg::ClassImagesLoaded(icons) => {
                self.class_images.update(icons);
            }
            Msg::UpdateResult(update) => {
                self.should_update = update;
            }
            Msg::OpenLink(url) => {
                _ = open::that(url);
            }
            Msg::FocusNext => {
                return iced::widget::operation::focus_next::<Message>();
            }
            Msg::FocusPrevious => {
                return iced::widget::operation::focus_previous::<Message>();
            }
        }
        Task::none()
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum View {
    Account {
        ident: AccountIdent,
        page: AccountPage,
    },
    Overview,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum AccountPage {
    Scrapbook,
    Underworld,
}
