use std::{collections::HashMap, time::Duration};

use crate::domain::config::{AccountConfig, Config};
use crate::{
    AccountIdent, CrawlView, PER_PAGE,
    backend::{Command, RuntimeHandle, RuntimeKey, crawler::CrawlCommand},
    login::{LoginState, LoginType, SSOStatus},
    message::{
        AccountMessage, CrawlingMessage, LoginMessage, Message,
        SettingsMessage, SystemMessage,
    },
    overview::OverviewState,
    player::AccountStatus,
    server::CrawlingStatus,
    server::Servers,
    update,
};
use iced::{
    Element, Subscription, Task, Theme,
    futures::{Stream, stream},
};
use log::{debug, warn};
use sf_api::gamestate::character::Class;
use tokio::time::sleep;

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
        let (runtime, runtime_key) = crate::backend::start_runtime(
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
        format!("Scrapbook Helper v{}", env!("CARGO_PKG_VERSION"))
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
            crate::backend::runtime_stream,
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
    fn handle_account(&mut self, message: AccountMessage) -> Task<Message> {
        use AccountMessage as Msg;
        match message {
            Msg::ViewSubPage { player, page } => {
                self.overview.confirm_paid_attack = None;
                self.current_view = View::Account {
                    ident: player,
                    page,
                };
                self.runtime.send(Command::SetFocusedAccount(Some(player)));
            }
            Msg::ShowPlayer { ident } => {
                if self.servers.get_ident(&ident).is_none() {
                    return Task::none();
                }
                self.overview.crawler_settings_open = false;
                self.overview.account_config_open = false;
                self.overview.confirm_paid_attack = None;
                self.current_view = View::Account {
                    ident,
                    page: AccountPage::Scrapbook,
                };
                self.runtime.send(Command::SetFocusedAccount(Some(ident)));
                self.runtime.send(Command::RefreshRanking(ident));
            }
            Msg::SetCrawlerSettings { open } => {
                self.overview.crawler_settings_open = open;
            }
            Msg::SetAccountConfig { open } => {
                self.overview.account_config_open = open;
            }
            Msg::PlayerSetMaxUndergroundLvl { ident, lvl } => {
                self.runtime.account(ident, crate::backend::account::AccountCommand::SetMaxUndergroundLevel(lvl));
            }
            Msg::PlayerSetMaxLvl { ident, max } => {
                self.runtime.account(
                    ident,
                    crate::backend::account::AccountCommand::SetMaxLevel(max),
                );
            }
            Msg::PlayerSetMaxAttributes { ident, max } => {
                self.runtime.account(
                    ident,
                    crate::backend::account::AccountCommand::SetMaxAttributes(
                        max,
                    ),
                );
            }
            Msg::PlayerSetMinWinrate { ident, value } => {
                self.runtime.account(
                    ident,
                    crate::backend::account::AccountCommand::SetMinWinrate(
                        value,
                    ),
                );
            }
            Msg::PlayerAttack { ident, target } => {
                let Some((_, player)) = self.servers.get_ident(&ident) else {
                    return Task::none();
                };
                let needs_confirmation = player.attack_costs_mushroom();
                let confirm_key = (ident, target.info.uid);
                if needs_confirmation
                    && self.overview.confirm_paid_attack != Some(confirm_key)
                {
                    self.overview.confirm_paid_attack = Some(confirm_key);
                    return Task::none();
                }
                self.overview.confirm_paid_attack = None;
                self.runtime.account(
                    ident,
                    crate::backend::account::AccountCommand::Attack {
                        target,
                        use_mushroom: needs_confirmation,
                    },
                );
            }
            Msg::PlayerLure { ident, target } => {
                self.runtime.account(
                    ident,
                    crate::backend::account::AccountCommand::Lure(target),
                );
            }
            Msg::AutoBattle { ident, state } => {
                self.runtime.account(
                    ident,
                    crate::backend::account::AccountCommand::SetAutoBattle(
                        state,
                    ),
                );
            }
            Msg::AutoLure { ident, state } => {
                self.runtime.account(
                    ident,
                    crate::backend::account::AccountCommand::SetAutoLure(state),
                );
            }
            Msg::CopyBattleOrder { ident } => {
                self.runtime.send(Command::CopyBattleOrder(ident));
            }
            Msg::CopyBestLures { ident } => {
                self.runtime.send(Command::CopyBestLures(ident));
            }
            Msg::Snapshot(snapshot) => {
                let snapshot = *snapshot;
                let Some(server) =
                    self.servers.get_mut(&snapshot.ident.server_id)
                else {
                    return Task::none();
                };
                server.accounts.insert(snapshot.ident.account, snapshot);
            }
            Msg::PreferenceChanged {
                ident,
                auto_battle,
                auto_lure,
            } => {
                let Some(server) = self.servers.get(&ident.server_id) else {
                    return Task::none();
                };
                let Some(account) = server.accounts.get(&ident.account) else {
                    return Task::none();
                };
                let name = account.name.clone();
                let Some(char_config) =
                    self.config.get_char_conf_mut(&name, ident.server_id)
                else {
                    return Task::none();
                };
                if let Some(auto_battle) = auto_battle {
                    char_config.auto_battle = auto_battle;
                }
                if let Some(auto_lure) = auto_lure {
                    char_config.auto_lure = auto_lure;
                }
                self.config.save();
            }
            Msg::ClipboardText(text) => {
                return iced::clipboard::write(text);
            }
        }
        Task::none()
    }

    fn handle_crawling(&mut self, message: CrawlingMessage) -> Task<Message> {
        use CrawlingMessage as Msg;
        match message {
            Msg::CrawlerSetMinMax { server, min, max } => {
                self.runtime
                    .crawl(server, CrawlCommand::SetMinMax { min, max });
            }
            Msg::CrawlerSetOnlyInGuild {
                server,
                only_in_guild,
            } => {
                self.runtime
                    .crawl(server, CrawlCommand::SetOnlyInGuild(only_in_guild));
            }
            Msg::OrderChange { server, new } => {
                self.runtime.crawl(server, CrawlCommand::SetOrder(new));
            }
            Msg::ClearHof(server_id) => {
                let Some(server) = self.servers.get_mut(&server_id) else {
                    return Task::none();
                };

                let Some(tp) =
                    server.accounts.iter().find_map(|(_, b)| match &b.status {
                        AccountStatus::LoggingInAgain
                        | AccountStatus::LoggingIn
                        | AccountStatus::FatalError(_) => None,
                        AccountStatus::Idle | AccountStatus::Busy(_) => {
                            Some(b.total_players)
                        }
                    })
                else {
                    return Task::none();
                };

                let tp = (tp as usize).div_ceil(PER_PAGE);
                let id = server.ident.id;
                let settings = match &server.crawling {
                    CrawlingStatus::Crawling { view } => Some((
                        view.order, view.min_level, view.max_level,
                        view.only_in_guild,
                    )),
                    _ => None,
                };

                return Task::perform(
                    async move {
                        let mut job =
                            crate::backup::restore_backup(None, tp).await;
                        if let Some((order, min, max, only_in_guild)) = settings
                        {
                            job.que.order = order;
                            job.que.min_level = min;
                            job.que.max_level = max;
                            job.que.only_in_guild = only_in_guild;
                            order.apply_order(&mut job.que.todo_pages);
                        }
                        Box::new(job)
                    },
                    move |res| {
                        Message::Crawling(Msg::ResetCrawling {
                            server: id,
                            status: res,
                        })
                    },
                );
            }
            Msg::SaveHoF(server_id) => {
                let Some(server) = self.servers.get(&server_id) else {
                    return Task::none();
                };
                if !matches!(server.crawling, CrawlingStatus::Crawling { .. }) {
                    return Task::none();
                }
                self.runtime.crawl(
                    server_id,
                    CrawlCommand::SaveBackup(server.ident.ident.to_string()),
                );
            }
            Msg::BackupRes { server, error } => {
                if let Some(error) = error {
                    warn!("Failed to save backup for {server}: {error}");
                }
            }
            Msg::ResetCrawling {
                server: server_id,
                status,
            } => {
                let Some(server) = self.servers.get_mut(&server_id) else {
                    return Task::none();
                };

                let restored = *status;
                match &mut server.crawling {
                    CrawlingStatus::Waiting | CrawlingStatus::Restoring => {
                        let initial_view = CrawlView::from_job(&restored);
                        server.crawling =
                            CrawlingStatus::Crawling { view: initial_view };
                        self.runtime.send(Command::StartCrawler {
                            server_id,
                            job: Box::new(restored),
                            connection: server.connection.clone(),
                            base_name: self.config.base_name.clone(),
                        });
                    }
                    CrawlingStatus::Crawling { .. } => {
                        self.runtime.crawl(
                            server_id,
                            CrawlCommand::Restore(Box::new(restored)),
                        );
                    }
                    CrawlingStatus::CrawlingFailed(_) => {}
                }
            }
            Msg::Progress { server, view: new } => {
                let Some(server) = self.servers.get_mut(&server) else {
                    return Task::none();
                };
                if let CrawlingStatus::Crawling { view, .. } =
                    &mut server.crawling
                {
                    *view = new;
                }
            }
            Msg::CrawlFailed { server, error } => {
                log::error!("Crawler died on {server} - {error}");
                if let Some(server) = self.servers.get_mut(&server) {
                    server.crawling = CrawlingStatus::CrawlingFailed(error);
                }
            }
        }
        Task::none()
    }

    fn handle_settings(&mut self, message: SettingsMessage) -> Task<Message> {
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
