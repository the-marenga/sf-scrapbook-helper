pub mod backend;
pub mod domain;
pub mod fs_util;
pub mod login;
pub mod message;
pub mod overview;
pub mod player;
pub mod server;
pub mod ui;

mod update;

use std::{collections::HashMap, time::Duration};


use domain::config::{AccountConfig, Config};
pub use domain::{
    backup, config,
    crawl_queue::{
        CrawlAction, CrawlJobState, CrawlerError, CrawlingOrder,
        FailureOutcome, PagePlayer, WorkerQue,
    },
    hof::{CharacterInfo, HofIndex},
    ids::{AccountID, AccountIdent, AttemptID, QueID, ServerID},
    ranking::{AttackTarget, calc_per_player_count, find_best},
    summary::CrawlView,
};
use iced::{
    Element, Subscription, Task, Theme,
    futures::{Stream, stream},
};
use log::{debug, info, warn};
use log4rs::{
    append::{
        console::{ConsoleAppender, Target},
        file::FileAppender,
    },
    config::{Appender, Logger, Root},
    encode::pattern::PatternEncoder,
};
use login::{LoginState, LoginType, SSOStatus};
use player::{AccountInfo, AccountStatus};
pub use player::{LureTarget, PlayerAuth};
use server::Servers;
use sf_api::gamestate::character::Class;
use tokio::time::sleep;

use crate::message::{LoginMessage, Message, SystemMessage};
pub const PER_PAGE: usize = 51;

pub fn run() -> iced::Result {
    let config = get_log_config();
    log4rs::init_config(config).unwrap();
    info!("Starting up");

    let settings = iced::Settings {
        default_text_size: 13.0f32.into(),
        ..Default::default()
    };

    let mut window = iced::window::Settings {
        min_size: Some(iced::Size::new(700.0, 700.0)),
        ..Default::default()
    };

    let raw_img = include_bytes!("../assets/icon.ico");
    let img =
        image::load_from_memory_with_format(raw_img, image::ImageFormat::Ico)
            .ok();
    if let Some(img) = img {
        let height = img.height();
        let width = img.width();
        let icon =
            iced::window::icon::from_rgba(img.into_bytes(), width, height).ok();
        window.icon = icon;
    }

    iced::application(App::new, App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .subscription(App::subscription)
        .settings(settings)
        .window(window)
        .font(iced_aw::ICED_AW_FONT_BYTES)
        .run()
}

struct App {
    servers: Servers,
    current_view: View,
    login_state: LoginState,
    overview: crate::overview::OverviewState,
    config: Config,
    should_update: bool,
    class_images: ClassImages,
    runtime: backend::RuntimeHandle,
    runtime_key: backend::RuntimeKey,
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

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum View {
    Account {
        ident: AccountIdent,
        page: AccountPage,
    },
    Overview,
    SavedConfig {
        server_id: ServerID,
        server_url: String,
        name: String,
    },
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum AccountPage {
    Scrapbook,
    Underworld,
}

fn get_server_code(server: &str) -> String {
    let lower = server.trim().to_ascii_lowercase();
    let host = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .unwrap_or(&lower);
    let host = host.split('/').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    let labels: Vec<&str> = host
        .trim_matches('.')
        .split('.')
        .filter(|label| !label.is_empty())
        .collect();
    let Some(&label) = labels.first() else {
        return String::new();
    };
    let tld = labels.last().copied().unwrap_or("");

    // Country servers like s10.sfgame.eu -> EU10 (s1.sfgame.de -> DE1).
    if tld != "net"
        && tld.len() <= 3
        && tld.chars().all(|c| c.is_ascii_alphabetic())
        && let Some(number) = label.strip_prefix('s')
        && !number.is_empty()
        && number.chars().all(|c| c.is_ascii_digit())
    {
        return format!("{}{number}", tld.to_ascii_uppercase());
    }

    // Numbered server codes like f21, am1, w54.
    if label.chars().any(|c| c.is_ascii_digit()) {
        return label.to_ascii_uppercase();
    }

    // Named servers get a compact three-letter code: gnarogrim -> GNA.
    label
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(3)
        .collect::<String>()
        .to_ascii_uppercase()
}

impl App {
    fn new() -> (Self, Task<Message>) {
        let config = Config::load();
        let (runtime, runtime_key) = backend::start_runtime(
            config.blacklist_threshold,
            config.auto_poll,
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
                pending_sf_import: None,
                google_sso: SSOStatus::Initializing,
                steam_sso: SSOStatus::Initializing,
                add_account_open: false,
                selected_sf: None,
                import_select: None,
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

    fn theme(&self) -> Theme {
        self.config.theme.clone()
    }

    fn title(&self) -> String {
        format!("Scrapbook Helper v{}", env!("CARGO_PKG_VERSION"))
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        // let start = std::time::Instant::now();
        // let msg = format!("{message:?}");
        let res = self.handle_msg(message);
        _ = &res;
        // let time = start.elapsed();
        // if true{
        //     println!(
        //         "{} took: {time:?}",
        //         msg.split('{').next().unwrap_or(&msg).trim(),
        //     );
        // }
        res
    }

    fn view(&self) -> Element<'_, Message> {
        ui::view(
            &self.current_view, &self.config, &self.login_state, &self.servers,
            &self.overview, &self.class_images, self.should_update,
        )
    }

    fn subscription(&self) -> Subscription<Message> {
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
            backend::runtime_stream,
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

#[derive(Debug)]
struct IgnoreUpdateIgnored;

impl log4rs::filter::Filter for IgnoreUpdateIgnored {
    fn filter(&self, record: &log::Record<'_>) -> log4rs::filter::Response {
        if record.level() == log::Level::Warn
            && record.args().to_string().contains("Update ignored")
        {
            log4rs::filter::Response::Reject
        } else {
            log4rs::filter::Response::Neutral
        }
    }
}

fn get_log_config() -> log4rs::Config {
    let pattern = PatternEncoder::new(
        "{d(%Y-%m-%d %H:%M:%S)} | {({l}):5.5} | {M}:{L} | {m}{n}",
    );
    let stderr = ConsoleAppender::builder()
        .target(Target::Stderr)
        .encoder(Box::new(pattern.clone()))
        .build();

    let logfile = FileAppender::builder()
        .encoder(Box::new(pattern.clone()))
        .build("helper.log")
        .unwrap();

    let logger = log4rs::Config::builder()
        .appender(
            Appender::builder()
                .filter(Box::new(IgnoreUpdateIgnored))
                .build("logfile", Box::new(logfile)),
        )
        .appender(
            Appender::builder()
                .filter(Box::new(IgnoreUpdateIgnored))
                .build("stderr", Box::new(stderr)),
        );
    let root = Root::builder().appender("stderr");

    logger
        .logger(
            Logger::builder()
                .appender("logfile")
                .build("sf_scrapbook_helper", log::LevelFilter::Debug),
        )
        .logger(
            Logger::builder()
                .appender("logfile")
                .build("sf_api", log::LevelFilter::Warn),
        )
        .build(root.build(log::LevelFilter::Error))
        .unwrap()
}

#[cfg(test)]
mod server_code_tests {
    use super::get_server_code;

    #[test]
    fn formats_server_codes() {
        assert_eq!(get_server_code("https://f21.sfgame.net/"), "F21");
        assert_eq!(get_server_code("f1.sfgame.net"), "F1");
        assert_eq!(get_server_code("https://s10.sfgame.eu/"), "EU10");
        assert_eq!(get_server_code("s16.sfgame.eu"), "EU16");
        assert_eq!(get_server_code("https://gnarogrim.sfgame.net/"), "GNA");
        assert_eq!(get_server_code("stumblesteppe.sfgame.net"), "STU");
        assert_eq!(get_server_code("am1.sfgame.net"), "AM1");
        assert_eq!(get_server_code("s1.sfgame.de"), "DE1");
        assert_eq!(get_server_code(""), "");
    }
}
