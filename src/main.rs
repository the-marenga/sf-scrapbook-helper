#![windows_subsystem = "windows"]
mod backup;
mod config;
mod crawler;
mod login;
mod message;
mod player;
mod server;
mod ui;

use std::{
    collections::{BTreeMap, HashMap, HashSet, hash_map::Entry},
    hash::{Hash, Hasher},
    sync::{Arc, Mutex, atomic::AtomicU64},
    time::Duration,
};

use chrono::{Local, NaiveDate, Utc};
use config::{AccountConfig, Config};
use crawler::{CrawlAction, Crawler, CrawlerState, CrawlingOrder, WorkerQue};
use iced::{
    Alignment, Element, Length, Subscription, Task, Theme,
    futures::{Stream, stream},
    widget::{button, container, row, space, text},
};
use log::{debug, info, trace, warn};
use log4rs::{
    append::{
        console::{ConsoleAppender, Target},
        file::FileAppender,
    },
    config::{Appender, Logger, Root},
    encode::pattern::PatternEncoder,
};
use login::{LoginState, LoginType, PlayerAuth, SSOStatus, SSOValidator};
use nohash_hasher::{IntMap, IntSet};
use player::{
    AccountInfo, AccountStatus, AutoAttackChecker, AutoLureChecker, AutoPoll,
    ScrapbookInfo,
};
use serde::{Deserialize, Serialize};
use server::{CrawlingStatus, ServerInfo, Servers};
use sf_api::{
    gamestate::{character::Class, unlockables::EquipmentIdent},
    sso::SSOProvider,
};
use tokio::time::sleep;

use crate::{
    config::{AccountCreds, AvailableTheme},
    message::{
        CrawlingMessage, LoginMessage, Message, SettingsMessage, SystemMessage,
    },
};
pub const PER_PAGE: usize = 51;

fn main() -> iced::Result {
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

    iced::application(Helper::new, Helper::update, Helper::view)
        .title(Helper::title)
        .theme(Helper::theme)
        .subscription(Helper::subscription)
        .settings(settings)
        .window(window)
        .font(iced_aw::ICED_AW_FONT_BYTES)
        .run()
}

struct Helper {
    servers: Servers,
    current_view: View,
    login_state: LoginState,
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
    SSOCheck(SSOProvider),
    Crawling(usize, ServerID),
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
    d: &Keyed<AutoPoll>,
) -> impl Stream<Item = Message> + Send + use<> {
    let state = d.state.clone();
    stream::unfold(state, |a: AutoPoll| async move {
        let msg = a.check().await;
        Some((msg, a))
    })
}

fn auto_battle_stream(
    d: &Keyed<AutoAttackChecker>,
) -> impl Stream<Item = Message> + Send + use<> {
    let state = d.state.clone();
    stream::unfold(state, |a: AutoAttackChecker| async move {
        let msg = a.check().await;
        Some((msg, a))
    })
}

fn auto_lure_stream(
    d: &Keyed<AutoLureChecker>,
) -> impl Stream<Item = Message> + Send + use<> {
    let state = d.state.clone();
    stream::unfold(state, |a: AutoLureChecker| async move {
        let msg = a.check().await;
        Some((msg, a))
    })
}

fn crawling_stream(
    d: &Keyed<Crawler>,
) -> impl Stream<Item = Message> + Send + use<> {
    let state = d.state.clone();
    stream::unfold(state, |mut a: Crawler| async move {
        let msg = a.crawl().await;
        Some((msg, a))
    })
}

fn sso_stream(
    d: &Keyed<SSOValidator>,
) -> impl Stream<Item = Message> + Send + use<> {
    let state = d.state.clone();
    stream::unfold(state, |a: SSOValidator| async move {
        let msg = match a.check().await {
            Ok(Some((chars, name))) => {
                let chars = chars.into_iter().flatten().collect();
                Message::Login(LoginMessage::SSOSuccess {
                    auth_name: name,
                    chars,
                    provider: a.provider,
                })
            }
            Ok(None) => Message::Login(LoginMessage::SSORetry),
            Err(e) => Message::Login(LoginMessage::SSOAuthError {
                _error: e.to_string(),
            }),
        };
        Some((msg, a))
    })
}

struct ClassImages {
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
enum View {
    Account {
        ident: AccountIdent,
        page: AccountPage,
    },
    Overview {
        selected: HashSet<AccountIdent>,
        action: Option<ActionSelection>,
    },
    Login,
    Settings,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum ActionSelection {
    Multi,
    Character(AccountIdent),
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum AccountPage {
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

#[derive(Debug, PartialEq, Eq, Clone, Serialize, Deserialize)]
pub struct CharacterInfo {
    equipment: Vec<EquipmentIdent>,
    name: String,
    uid: u32,
    level: u16,
    #[serde(skip)]
    stats: Option<u32>,
    #[serde(skip)]
    fetch_date: Option<NaiveDate>,
    #[serde(skip)]
    class: Option<Class>,
}

impl CharacterInfo {
    pub fn is_old(&self) -> bool {
        self.fetch_date.unwrap_or_default() < Utc::now().date_naive()
    }
}

impl PartialOrd for CharacterInfo {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CharacterInfo {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match self.level.cmp(&other.level) {
            core::cmp::Ordering::Equal => {}
            ord => return ord.reverse(),
        }
        match self.name.cmp(&other.name) {
            core::cmp::Ordering::Equal => {}
            ord => return ord,
        }
        self.uid.cmp(&other.uid)
    }
}

impl Helper {
    fn new() -> (Self, Task<Message>) {
        let config = Config::restore().unwrap_or_default();
        let mut helper = Helper {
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
                google_sso: Arc::new(Mutex::new(SSOStatus::Initializing)),
                steam_sso: Arc::new(Mutex::new(SSOStatus::Initializing)),
            },
            current_view: View::Login,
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
            helper.current_view = View::Overview {
                selected: Default::default(),
                action: Default::default(),
            };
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
        self.view_current_page()
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![];
        subs.push(Subscription::run_with(
            Keyed {
                key: SubIdent::RefreshUI,
                state: (),
            },
            refresh_stream,
        ));

        for (server_id, server) in &self.servers.0 {
            for acc in server.accounts.values() {
                if self.config.auto_poll {
                    let subscription = Subscription::run_with(
                        Keyed {
                            key: SubIdent::AutoPoll(acc.ident),
                            state: AutoPoll {
                                player_status: acc.status.clone(),
                                ident: acc.ident,
                            },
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
                            state: AutoAttackChecker {
                                player_status: acc.status.clone(),
                                ident: acc.ident,
                            },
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
                            state: AutoLureChecker {
                                player_status: acc.status.clone(),
                                ident: acc.ident,
                            },
                        },
                        auto_lure_stream,
                    );
                    subs.push(subscription);
                }
            }

            if let CrawlingStatus::Crawling {
                crawling_session,
                threads,
                que,
                ..
            } = &server.crawling
            {
                let Some(session) = crawling_session else {
                    continue;
                };
                for thread in 0..*threads {
                    let subscription = Subscription::run_with(
                        Keyed {
                            key: SubIdent::Crawling(thread, server.ident.id),
                            state: Crawler {
                                que: que.clone(),
                                state: session.clone(),
                                server_id: *server_id,
                            },
                        },
                        crawling_stream,
                    );
                    subs.push(subscription);
                }
            }
        }

        for (arc, prov) in [
            (&self.login_state.steam_sso, SSOProvider::Steam),
            (&self.login_state.google_sso, SSOProvider::Google),
        ] {
            let arc = arc.clone();
            let subscription = Subscription::run_with(
                Keyed {
                    key: SubIdent::SSOCheck(prov),
                    state: SSOValidator {
                        status: arc,
                        provider: prov,
                    },
                },
                sso_stream,
            );
            subs.push(subscription);
        }

        Subscription::batch(subs)
    }
}

impl Helper {
    fn has_accounts(&self) -> bool {
        self.servers.0.iter().any(|a| !a.1.accounts.is_empty())
    }

    fn update_best(
        &mut self,
        ident: AccountIdent,
        keep_recent: bool,
    ) -> Task<Message> {
        trace!("Updating best for {ident:?} - keep recent: {keep_recent}");
        let Some(server) = self.servers.get_mut(&ident.server_id) else {
            return Task::none();
        };

        let CrawlingStatus::Crawling {
            que,
            threads,
            player_info,
            equipment,
            naked,
            ..
        } = &mut server.crawling
        else {
            return Task::none();
        };

        let Some(account) = server.accounts.get_mut(&ident.account) else {
            return Task::none();
        };

        if keep_recent
            && account.last_updated + Duration::from_millis(500) >= Local::now()
        {
            return Task::none();
        }

        let mut has_old = false;

        let mut lock = que.lock().unwrap();
        let invalid =
            lock.invalid_accounts.iter().map(|a| a.as_str()).collect();

        let result_limit = 50;

        if let Some(si) = &mut account.scrapbook_info {
            let per_player_counts = calc_per_player_count(
                player_info, equipment, &si.scrapbook.items, si,
                self.config.blacklist_threshold,
            );
            let mut best_players = find_best(
                &per_player_counts, player_info, result_limit, &invalid,
            );

            best_players.sort_by(|a, b| {
                b.missing
                    .cmp(&a.missing)
                    .then(a.info.stats.cmp(&b.info.stats))
                    .then(a.info.level.cmp(&b.info.level))
            });

            si.best = best_players;

            for target in &si.best {
                if target.is_old()
                    && !lock.todo_accounts.contains(&target.info.name)
                    && !lock.invalid_accounts.contains(&target.info.name)
                    && !lock.in_flight_accounts.contains(&target.info.name)
                {
                    has_old = true;
                    lock.todo_accounts.push(target.info.name.to_string())
                }
            }
        };

        if let Some(ui) = &mut account.underworld_info {
            ui.best.clear();
            'a: for (_, players) in naked.range(..=ui.max_level).rev() {
                for player in players.iter() {
                    if ui.best.len() >= result_limit {
                        break 'a;
                    }
                    let Some(info) = player_info.get(player) else {
                        continue;
                    };
                    if info.is_old()
                        && !lock.todo_accounts.contains(&info.name)
                        && !lock.invalid_accounts.contains(&info.name)
                        && !lock.in_flight_accounts.contains(&info.name)
                    {
                        has_old = true;
                        lock.todo_accounts.push(info.name.to_string())
                    }
                    ui.best.push(info.to_owned());
                }
            }
        }
        drop(lock);

        account.last_updated = Local::now();

        if (has_old || player_info.is_empty()) && *threads == 0 {
            return server.set_threads(1, &self.config.base_name);
        }
        Task::none()
    }
}

pub fn calc_per_player_count(
    player_info: &HashMap<
        u32,
        CharacterInfo,
        std::hash::BuildHasherDefault<nohash_hasher::NoHashHasher<u32>>,
    >,
    equipment: &HashMap<
        EquipmentIdent,
        HashSet<u32, ahash::RandomState>,
        ahash::RandomState,
    >,
    scrapbook: &HashSet<EquipmentIdent>,
    si: &ScrapbookInfo,
    blacklist_th: usize,
) -> IntMap<u32, usize> {
    let mut per_player_counts = IntMap::default();
    per_player_counts.reserve(player_info.len());

    for (eq, players) in equipment.iter() {
        if scrapbook.contains(eq) || eq.model_id >= 100 {
            continue;
        }
        for player in players.iter() {
            *per_player_counts.entry(*player).or_insert(0) += 1;
        }
    }

    per_player_counts.retain(|a, _| {
        let Some(info) = player_info.get(a) else {
            return false;
        };

        if info.level > si.max_level {
            return false;
        }

        if info.stats.unwrap_or_default() > si.max_attributes {
            return false;
        }

        if let Some((_, lost)) = si.blacklist.get(&info.uid)
            && *lost >= blacklist_th.max(1)
        {
            return false;
        }
        true
    });
    per_player_counts
}

macro_rules! impl_unique_id {
    ($type:ty) => {
        impl $type {
            fn new() -> Self {
                static COUNTER: AtomicU64 = AtomicU64::new(0);
                Self(COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst))
            }
        }
    };
}

#[derive(Debug, Hash, PartialEq, Eq, Copy, Clone)]
pub struct ServerID(u64);

impl std::fmt::Display for ServerID {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_fmt(format_args!("server-{}", self.0))
    }
}

#[derive(Debug, Hash, PartialEq, Eq, Copy, Clone)]
pub struct QueID(u64);
impl_unique_id!(QueID);

#[derive(Debug, Hash, PartialEq, Eq, Copy, Clone)]
pub struct AccountID(u64);
impl_unique_id!(AccountID);

impl std::fmt::Display for AccountID {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_fmt(format_args!("character-{}", self.0))
    }
}

#[derive(Debug, Hash, PartialEq, Eq, Copy, Clone)]
pub struct AccountIdent {
    server_id: ServerID,
    account: AccountID,
}

impl std::fmt::Display for AccountIdent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_fmt(format_args!(
            "character-{}@{}",
            self.account.0, self.server_id.0
        ))
    }
}

impl ServerInfo {
    pub fn set_threads(
        &mut self,
        new_count: usize,
        base_name: &str,
    ) -> Task<Message> {
        let CrawlingStatus::Crawling {
            threads,
            crawling_session,
            ..
        } = &mut self.crawling
        else {
            return Task::none();
        };

        let not_logged_in = *threads == 0 && crawling_session.is_none();

        *threads = new_count;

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

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone)]
pub struct AttackTarget {
    missing: usize,
    info: CharacterInfo,
}
impl AttackTarget {
    fn is_old(&self) -> bool {
        self.info.is_old()
    }
}

fn find_best(
    per_player_counts: &IntMap<u32, usize>,
    player_info: &IntMap<u32, CharacterInfo>,
    max_out: usize,
    invalid: &HashSet<&str>,
) -> Vec<AttackTarget> {
    // Prune the counts to make computation faster
    let mut max = 1;
    let mut counts = [(); 10].map(|_| vec![]);
    for (player, count) in per_player_counts.iter().map(|a| (*a.0, *a.1)) {
        if max_out == 1 && count < max || count == 0 {
            continue;
        }
        max = max.max(count);
        counts[(count - 1).clamp(0, 9)].push(player);
    }

    let mut best_players = Vec::new();
    for (count, players) in counts.iter().enumerate().rev() {
        best_players.extend(
            players
                .iter()
                .flat_map(|a| player_info.get(a))
                .filter(|a| !invalid.contains(&a.name.as_str()))
                .map(|a| AttackTarget {
                    missing: count + 1,
                    info: a.to_owned(),
                }),
        );
        if best_players.len() >= max_out {
            break;
        }
    }
    best_players.sort_by(|a, b| b.cmp(a));
    best_players.truncate(max_out);

    best_players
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

pub fn handle_new_char_info(
    char: CharacterInfo,
    equipment: &mut HashMap<
        EquipmentIdent,
        HashSet<u32, ahash::RandomState>,
        ahash::RandomState,
    >,
    player_info: &mut IntMap<u32, CharacterInfo>,
    naked: &mut BTreeMap<u16, IntSet<u32>>,
) {
    let player_entry = player_info.entry(char.uid);

    const EQ_CUTOFF: usize = 4;

    match player_entry {
        Entry::Occupied(mut old) => {
            // We have already seen this player. We have to remove the old info
            // and add the updated info
            let old_info = old.get();
            for eq in &old_info.equipment {
                if let Some(x) = equipment.get_mut(eq) {
                    x.remove(&old_info.uid);
                }
            }
            for eq in char.equipment.clone() {
                equipment
                    .entry(eq)
                    .and_modify(|a| {
                        a.insert(char.uid);
                    })
                    .or_insert_with(|| {
                        HashSet::from_iter([char.uid].into_iter())
                    });
            }
            if old_info.equipment.len() < EQ_CUTOFF {
                naked.entry(old_info.level).and_modify(|a| {
                    a.remove(&old_info.uid);
                });
            }

            if char.equipment.len() < EQ_CUTOFF {
                naked.entry(char.level).or_default().insert(char.uid);
            }
            old.insert(char);
        }
        Entry::Vacant(v) => {
            for eq in char.equipment.clone() {
                equipment
                    .entry(eq)
                    .and_modify(|a| {
                        a.insert(char.uid);
                    })
                    .or_insert_with(|| {
                        HashSet::from_iter([char.uid].into_iter())
                    });
            }
            if char.equipment.len() < EQ_CUTOFF && char.level >= 100 {
                naked.entry(char.level).or_default().insert(char.uid);
            }
            v.insert(char);
        }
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
