pub mod crawler;
pub mod domain;
pub mod fs_util;
pub mod login;
pub mod message;
pub mod overview;
pub mod player;
pub mod server;
pub mod ui;

pub use domain::backup;
pub use domain::config;
pub use domain::crawl_queue::{
    CrawlAction, CrawlJobState, CrawlerError, CrawlingOrder, FailureOutcome,
    PagePlayer, WorkerQue,
};
pub use domain::hof::{CharacterInfo, HofIndex};
pub use domain::ids::{AccountID, AccountIdent, QueID, ServerID};
pub use domain::ranking::{AttackTarget, calc_per_player_count, find_best};

use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    sync::Arc,
    time::Duration,
};

use crawler::CrawlerState;
use domain::config::{AccountConfig, Config};
use iced::{
    Alignment, Element, Length, Subscription, Task, Theme,
    futures::{Stream, stream},
    widget::{button, container, row, space, text},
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
use login::{LoginState, LoginType, PlayerAuth, SSOStatus};
use player::{AccountInfo, AccountStatus};
use serde::Deserialize;
use server::{CrawlingStatus, ServerInfo, Servers};
use sf_api::{gamestate::character::Class, sso::SSOProvider};
use tokio::time::sleep;

use crate::{
    message::{
        AccountMessage, CrawlingMessage, LoginMessage, Message,
        SettingsMessage, SystemMessage,
    },
    overview::ActionSelection,
};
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
}

// Disambiguates running subscriptions
#[derive(Debug, Hash, PartialEq, Eq)]
enum SubIdent {
    RefreshUI,
    AutoPoll(AccountIdent),
    AutoBattle(AccountIdent),
    AutoLure(AccountIdent),
}

struct Keyed<T> {
    key: SubIdent,
    state: T,
}

impl<T> Hash for Keyed<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key.hash(state);
    }
}

fn refresh_stream(_: &Keyed<()>) -> impl Stream<Item = Message> + Send + use<> {
    stream::unfold((), |()| async {
        sleep(Duration::from_millis(200)).await;
        Some((Message::System(SystemMessage::UIActive), ()))
    })
}

fn auto_poll_stream(
    d: &Keyed<AccountIdent>,
) -> impl Stream<Item = Message> + Send + use<> {
    let ident = d.state;
    stream::unfold(ident, |ident: AccountIdent| async move {
        sleep(Duration::from_millis(fastrand::u64(5000..=10000))).await;
        let msg = Message::Account(AccountMessage::AutoPollDue { ident });
        Some((msg, ident))
    })
}

fn auto_battle_stream(
    d: &Keyed<AccountIdent>,
) -> impl Stream<Item = Message> + Send + use<> {
    let ident = d.state;
    stream::unfold(ident, |ident: AccountIdent| async move {
        sleep(Duration::from_secs(2)).await;
        let msg =
            Message::Account(AccountMessage::AutoBattlePossible { ident });
        Some((msg, ident))
    })
}

fn auto_lure_stream(
    d: &Keyed<AccountIdent>,
) -> impl Stream<Item = Message> + Send + use<> {
    let ident = d.state;
    stream::unfold(ident, |ident: AccountIdent| async move {
        sleep(Duration::from_secs(5)).await;
        let msg = Message::Account(AccountMessage::AutoLurePossible { ident });
        Some((msg, ident))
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

const ALL_CLASSES: [Class; 13] = [
    Class::Warrior,
    Class::Mage,
    Class::Scout,
    Class::Assassin,
    Class::BattleMage,
    Class::Berserker,
    Class::DemonHunter,
    Class::Druid,
    Class::Bard,
    Class::Necromancer,
    Class::Paladin,
    Class::PlagueDoctor,
    Class::BloodWeaver,
];

fn class_icon_file(class: Class) -> &'static str {
    match class {
        Class::Warrior => "1_warrior_icon.png",
        Class::Mage => "2_mage_icon.png",
        Class::Scout => "3_scout_icon.png",
        Class::Assassin => "4_assassin_icon.png",
        Class::BattleMage => "5_battlemage_icon.png",
        Class::Berserker => "6_berserker_icon.png",
        Class::DemonHunter => "7_demonhunter_icon.png",
        Class::Druid => "8_druid_icon.png",
        Class::Bard => "9_bard_icon.png",
        Class::Necromancer => "10_necromancer_icon.png",
        Class::Paladin => "11_paladin_icon.png",
        Class::PlagueDoctor => "12_plaguedoctor_icon.png",
        Class::BloodWeaver => "13_bloodweaver_icon.png",
    }
}

async fn fetch_class_icon(
    client: &reqwest::Client,
    class: Class,
) -> Option<ClassIconData> {
    let url = format!("{CLASS_ICON_BASE}{}", class_icon_file(class));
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

    let tasks = ALL_CLASSES.into_iter().map(|class| {
        let client = client.clone();
        async move { fetch_class_icon(&client, class).await }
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

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum View {
    Account {
        ident: AccountIdent,
        page: AccountPage,
    },
    Overview,
    Login,
    Settings,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum AccountPage {
    Scrapbook,
    Underworld,
    Options,
}

fn get_server_code(server: &str) -> String {
    let server = server.trim_start_matches("https:");
    let server = server.trim_start_matches("http:");
    let server = server.replace('/', "");
    let mut parts = server.split('.');
    let a = parts.next();
    _ = parts.next();
    let b = parts.next();

    match (a, b) {
        (Some(a), Some(b)) => {
            format!("{a}.{b}")
        }
        _ => String::new(),
    }
}

impl App {
    fn new() -> (Self, Task<Message>) {
        let config = Config::load();
        let mut helper = App {
            servers: Default::default(),
            login_state: LoginState {
                login_typ: if config.accounts.is_empty() {
                    LoginType::Regular
                } else {
                    LoginType::Saved
                },
                name: String::new(),
                password: String::new(),
                server: "f1.sfgame.net".to_string(),
                error: None,
                remember_me: true,
                active_sso: vec![],
                import_que: vec![],
                google_sso: SSOStatus::Initializing,
                steam_sso: SSOStatus::Initializing,
            },
            current_view: View::Login,
            overview: Default::default(),
            should_update: false,
            class_images: ClassImages::new(),
            config,
        };

        let fetch_update =
            Task::perform(async { check_update().await }, |res| {
                Message::System(SystemMessage::UpdateResult(
                    res.unwrap_or_default(),
                ))
            });
        let fetch_class_images = Task::perform(fetch_class_images(), |icons| {
            Message::System(SystemMessage::ClassImagesLoaded(icons))
        });
        let mut commands = vec![fetch_update, fetch_class_images];

        commands.push(
            iced::font::load(iced_fonts::BOOTSTRAP_FONT_BYTES)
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

        if loading > 0 {
            helper.overview = Default::default();
            helper.current_view = View::Overview;
        }

        (helper, Task::batch(commands))
    }

    fn theme(&self) -> Theme {
        self.config.theme.theme()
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
                Keyed {
                    key: SubIdent::RefreshUI,
                    state: (),
                },
                refresh_stream,
            ));
        }

        for server in self.servers.0.values() {
            for acc in server.accounts.values() {
                if self.config.auto_poll {
                    let subscription = Subscription::run_with(
                        Keyed {
                            key: SubIdent::AutoPoll(acc.ident),
                            state: acc.ident,
                        },
                        auto_poll_stream,
                    );
                    subs.push(subscription);
                }

                if let Some(si) = &acc.scrapbook_info
                    && si.auto_battle
                {
                    let subscription = Subscription::run_with(
                        Keyed {
                            key: SubIdent::AutoBattle(acc.ident),
                            state: acc.ident,
                        },
                        auto_battle_stream,
                    );
                    subs.push(subscription);
                };

                if let Some(ui) = &acc.underworld_info
                    && ui.auto_lure
                {
                    let subscription = Subscription::run_with(
                        Keyed {
                            key: SubIdent::AutoLure(acc.ident),
                            state: acc.ident,
                        },
                        auto_lure_stream,
                    );
                    subs.push(subscription);
                }
            }
        }

        for provider in [SSOProvider::Steam, SSOProvider::Google] {
            let subscription =
                Subscription::run_with(provider, login::sso_stream);
            subs.push(subscription);
        }

        Subscription::batch(subs)
    }
}

impl ServerInfo {
    pub fn set_threads(
        &mut self,
        new_count: usize,
        base_name: &str,
    ) -> Task<Message> {
        let CrawlingStatus::Crawling {
            threads, crawler, ..
        } = &mut self.crawling
        else {
            return Task::none();
        };

        let not_logged_in = *threads == 0 && crawler.is_none();
        *threads = new_count;

        if let Some(handle) = crawler {
            handle.set_threads(new_count);
            return Task::none();
        }

        let base_name = base_name.to_string();
        let con = self.connection.clone();
        let id = self.ident.id;

        if not_logged_in {
            Task::perform(CrawlerState::try_login(base_name, con), move |res| {
                match res {
                    Ok(state) => {
                        Message::Crawling(CrawlingMessage::CrawlerStartup {
                            server: id,
                            state: Arc::new(state),
                        })
                    }
                    Err(err) => {
                        Message::Crawling(CrawlingMessage::CrawlerDied {
                            server: id,
                            error: err.to_string(),
                        })
                    }
                }
            })
        } else {
            Task::none()
        }
    }
}

fn top_bar(
    center: Element<Message>,
    back: Option<Message>,
) -> Element<Message> {
    let back_button: Element<Message> = if let Some(back) = back {
        button("Back")
            .padding(4)
            .style(button::danger)
            .on_press(back)
            .into()
    } else {
        text("").into()
    };

    let back_button = container(back_button).width(Length::Fixed(100.0));

    let settings = container(
        button("Settings")
            .padding(4)
            .on_press(Message::Settings(SettingsMessage::ViewSettings)),
    )
    .width(Length::Fixed(100.0))
    .align_x(iced::alignment::Horizontal::Right);

    row!(
        back_button,
        space::horizontal(),
        center,
        space::horizontal(),
        settings
    )
    .align_y(Alignment::Center)
    .padding(15)
    .into()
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

async fn check_update() -> Result<bool, Box<dyn std::error::Error + Send + Sync>>
{
    sleep(Duration::from_millis(fastrand::u64(500..=5000))).await;
    let client = reqwest::ClientBuilder::new()
        .user_agent("sf-scrapbook-helper")
        .build()?;
    let url =
        "https://api.github.com/repos/the-marenga/sf-scrapbook-helper/tags";
    let resp = client.get(url).send().await?;

    let text = resp.text().await?;

    #[derive(Debug, Deserialize)]
    struct GitTag {
        name: String,
    }

    let tags: Vec<GitTag> = serde_json::from_str(&text)?;

    let mut should_update = false;
    if let Some(newest) = tags.first() {
        let git_version =
            semver::Version::parse(newest.name.trim_start_matches('v'))?;
        let own_version = semver::Version::parse(env!("CARGO_PKG_VERSION"))?;
        should_update = own_version < git_version;
    }
    Ok(should_update)
}
