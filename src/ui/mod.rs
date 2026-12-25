use chrono::{DateTime, Local};
use iced::{
    Alignment, Element, Length, Theme,
    alignment::Horizontal,
    widget::{
        self, Button, button, checkbox, column, container, pick_list,
        progress_bar, row, space, text,
    },
};
use iced_aw::{DropDown, number_input};
use iced_fonts::lucide;
use num_format::ToFormattedString;
use options::view_options;

use self::{scrapbook::view_scrapbook, underworld::view_underworld};
use crate::{
    AccountIdent, AccountPage, ClassImages, ServerID, View,
    config::Config,
    domain::crawl_queue::CrawlingOrder,
    get_server_code,
    login::LoginState,
    message::{
        AccountMessage, CrawlingMessage, LoginMessage, Message,
        OverviewMessage, SettingsMessage, SystemMessage,
    },
    overview::{
        ActionSelection, OfflineKey, OverviewAction, OverviewEntry,
        OverviewState, SavedAccount, build_entries,
    },
    player::{AccountInfo, AccountStatus},
    server::{CrawlingStatus, ServerInfo, Servers},
};

mod options;
mod scrapbook;
pub mod underworld;

fn app_bar(current_view: &View) -> Element<'static, Message> {
    let overview_active = matches!(
        current_view,
        View::Overview
            | View::Account { .. }
            | View::AddAccount
            | View::SavedConfig { .. }
    );
    let settings_active = matches!(current_view, View::Settings);
    let tab = |label: &'static str,
               active: bool,
               message: Message|
     -> Element<'static, Message> {
        button(text(label).size(16))
            .padding(6)
            .style(if active {
                button::primary
            } else {
                button::text
            })
            .on_press(message)
            .into()
    };
    let left = row!(
        tab(
            "Overview",
            overview_active,
            Message::Overview(OverviewMessage::ViewOverview),
        ),
        tab(
            "Settings",
            settings_active,
            Message::Settings(SettingsMessage::ViewSettings),
        ),
    )
    .spacing(8)
    .align_y(Alignment::Center);
    let right: Element<'static, Message> =
        if matches!(current_view, View::Overview) {
            button(row!(
                lucide::user_plus().size(18.0),
                text("Add Account")
            ))
            .padding(4)
            .style(button::primary)
            .on_press(Message::Login(LoginMessage::ViewAddAccount))
            .into()
        } else {
            space::horizontal().into()
        };
    row!(left, space::horizontal(), right)
        .padding(15)
        .align_y(Alignment::Center)
        .into()
}

fn settings_button() -> Element<'static, Message> {
    button(lucide::settings().size(18.0))
        .padding(4)
        .style(button::secondary)
        .on_press(Message::Settings(SettingsMessage::ViewSettings))
        .into()
}

pub fn view<'a>(
    current_view: &'a View,
    config: &'a Config,
    login_state: &'a LoginState,
    servers: &'a Servers,
    overview: &'a OverviewState,
    class_images: &'a ClassImages,
    should_update: bool,
) -> Element<'a, Message> {
    let view: Element<Message> = match current_view {
        View::Account { ident, page } => view_account(
            *ident, *page, servers, config, class_images,
        ),
        View::AddAccount => view_add_account(login_state),
        View::Overview => {
            view_overview(servers, overview, config, login_state)
        }
        View::SavedConfig {
            server_id,
            server_url,
            name,
        } => view_saved_config(config, *server_id, server_url, name),
        View::Settings => view_settings(config),
    };
    let main_part = container(view)
        .width(Length::Fill)
        .align_x(Horizontal::Center);
    let mut res = column!();

    if should_update {
        let dl_button =  button("Download").on_press(
                Message::System(SystemMessage::OpenLink("https://github.com/the-marenga/sf-scrapbook-helper/releases/latest".to_string()))
            );

        let ignore_button = button("Ignore")
            .on_press(Message::System(SystemMessage::UpdateResult(false)))
            .style(button::danger);

        let update_msg = row!(
            space::horizontal(),
            text("A new Version is available!").size(20),
            dl_button,
            space::horizontal(),
            ignore_button,
        )
        .align_y(Alignment::Center)
        .spacing(10)
        .width(Length::Fill)
        .padding(15);

        res = res.push(update_msg);
    }
    if matches!(current_view, View::Overview | View::Settings) {
        res = res.push(app_bar(current_view));
    }
    res.push(main_part).into()
}

fn view_add_account<'a>(
    login_state: &'a LoginState,
) -> Element<'a, Message> {
    let header = row!(
        button(row!(
            lucide::arrow_left().size(16.0),
            text("Accounts")
        ))
        .padding(4)
        .style(button::secondary)
        .on_press(Message::Overview(OverviewMessage::ViewOverview)),
        text("Add Account").size(20),
        space::horizontal(),
        settings_button(),
    )
    .spacing(15)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .padding(15);
    column!(header, login_state.view())
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .into()
}

fn view_saved_config<'a>(
    config: &'a Config,
    server_id: ServerID,
    server_url: &'a str,
    name: &'a str,
) -> Element<'a, Message> {
    let header = row!(
        button(row!(
            lucide::arrow_left().size(16.0),
            text("Accounts")
        ))
        .padding(4)
        .style(button::secondary)
        .on_press(Message::Overview(OverviewMessage::ViewOverview)),
        text(format!(
            "Config · {} ({})",
            titlecase::titlecase(name),
            get_server_code(server_url)
        ))
        .size(20),
        space::horizontal(),
        settings_button(),
    )
    .spacing(15)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .padding(15);
    let body = container(view_options(config, server_id, name))
        .align_y(Alignment::Center);
    column!(header, body)
        .spacing(10)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .into()
}

fn view_account<'a>(
    ident: AccountIdent,
    page: AccountPage,
    servers: &'a Servers,
    config: &'a Config,
    class_images: &'a ClassImages,
) -> Element<'a, Message> {
    let Some((server, player)) = servers.get_ident(&ident) else {
        return view_overview_empty_hint();
    };

    let selection = |this_page: AccountPage| -> Element<Message> {
        button(text(format!("{this_page:?}")))
            .on_press(Message::Account(AccountMessage::ViewSubPage {
                player: player.ident,
                page: this_page,
            }))
            .padding(4)
            .style(if this_page == page {
                button::primary
            } else {
                button::secondary
            })
            .into()
    };

    let top = row!(
        button(row!(
            lucide::arrow_left().size(16.0),
            text("Accounts")
        ))
        .padding(4)
        .style(button::secondary)
        .on_press(Message::Overview(OverviewMessage::ViewOverview)),
        text(titlecase::titlecase(&player.name).to_string()).size(20),
        text(get_server_code(&server.ident.url)).size(16),
        selection(AccountPage::Scrapbook),
        selection(AccountPage::Underworld),
        selection(AccountPage::Config),
        space::horizontal(),
        settings_button(),
    )
    .spacing(15)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .padding(15);

    let middle = match page {
        AccountPage::Scrapbook => {
            view_scrapbook(server, player, config, class_images)
        }
        AccountPage::Underworld => {
            view_underworld(server, player, config, class_images)
        }
        AccountPage::Config => view_options(config, server.ident.id, &player.name),
    };

    let col_container = container(middle).align_y(Alignment::Center);

    column!(top, col_container)
        .spacing(5)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .into()
}

fn view_settings<'a>(config: &'a Config) -> Element<'a, Message> {
    let theme_picker = pick_list(Theme::ALL, Some(config.theme.clone()), |v| {
        Message::Settings(SettingsMessage::ChangeTheme(v))
    })
    .width(Length::Fixed(200.0));

    let theme_row =
        row!(text("Theme: ").width(Length::Fixed(100.0)), theme_picker)
            .width(Length::Fill)
            .align_y(Alignment::Center);

    let auto_fetch_hof = checkbox(config.auto_fetch_newest)
        .label("Fetch online HoF backup during login")
        .on_toggle(|v| Message::Settings(SettingsMessage::SetAutoFetch(v)));

    let auto_poll = checkbox(config.auto_poll)
        .label("Keep characters logged in")
        .on_toggle(|v| Message::Settings(SettingsMessage::SetAutoPoll(v)));

    let crawling_restrict = checkbox(config.show_crawling_restrict)
        .label("Show advanced crawling options")
        .on_toggle(|v| {
            Message::Settings(SettingsMessage::AdvancedLevelRestrict(v))
        });

    let show_class_icons = checkbox(config.show_class_icons)
        .label("Show class icons")
        .on_toggle(|v| Message::Settings(SettingsMessage::ShowClasses(v)));

    let max_threads = number_input(&config.max_threads, 0..=50, |v| {
        Message::Settings(SettingsMessage::SetMaxThreads(v))
    });

    let max_threads = row!("Max threads:", space::horizontal(), max_threads)
        .width(Length::Fill)
        .align_y(Alignment::Center);

    let start_threads = number_input(
        &config.start_threads,
        0..=50.min(config.max_threads),
        |v| Message::Settings(SettingsMessage::SetStartThreads(v)),
    );

    let start_threads =
        row!("Starting threads:", space::horizontal(), start_threads)
            .width(Length::Fill)
            .align_y(Alignment::Center);

    let blacklist_threshold =
        number_input(&config.blacklist_threshold, 0..=10, |v| {
            Message::Settings(SettingsMessage::SetBlacklistThr(v))
        });

    let blacklist_threshold = row!(
        "Blacklist threshhold:",
        space::horizontal(),
        blacklist_threshold
    )
    .width(Length::Fill)
    .align_y(Alignment::Center);

    let settings_column = column!(
        theme_row, auto_fetch_hof, auto_poll, max_threads, start_threads,
        blacklist_threshold, crawling_restrict, show_class_icons
    )
    .width(Length::Fixed(300.0))
    .spacing(20);

    column!(settings_column)
        .spacing(20)
        .height(Length::Fill)
        .width(Length::Fill)
        .align_x(Alignment::Center)
        .padding(20)
        .into()
}

fn view_overview<'a>(
    servers: &'a Servers,
    overview: &'a OverviewState,
    config: &'a Config,
    login_state: &'a LoginState,
) -> Element<'a, Message> {
    let entries = build_entries(servers, config, login_state);

    if entries.is_empty() {
        let empty = column![
            text("No accounts yet").size(24),
            text("Add an account to start using the helper."),
            button(row!(
                lucide::user_plus().size(18.0),
                text("Add Account")
            ))
            .padding(8)
            .style(button::primary)
            .on_press(Message::Login(LoginMessage::ViewAddAccount)),
        ]
        .spacing(15)
        .align_x(Alignment::Center)
        .padding(40);
        return container(empty)
            .height(Length::Fill)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into();
    }

    let selected = &overview.selected;
    let current_action = &overview.action;

    let mut accounts = column!()
        .padding(20)
        .spacing(5)
        .width(Length::Fill)
        .align_x(Alignment::Center);

    let info_row = row!(
        center(text("Status").width(ACC_STATUS_WIDTH)),
        center(text("Server").width(SERVER_CODE_WIDTH)),
        text("Name").width(ACC_NAME_WIDTH),
        space::horizontal(),
        center(text("Underworld").width(UNDERWORLD_WIDTH)),
        center(text("Arena").width(NEXT_FIGHT_WIDTH)),
        center(text("Scrapbook").width(SCRAPBOOK_COUNT_WIDTH)),
        text("Crawling").width(CRAWLING_STATUS_WIDTH),
    )
    .spacing(10.0)
    .width(Length::Fill)
    .padding(5.0);

    let all_active: Vec<_> = entries
        .iter()
        .filter_map(|entry| match entry {
            OverviewEntry::Active(ident) => Some(*ident),
            _ => None,
        })
        .collect();

    let all_selected = !all_active.is_empty()
        && all_active.iter().all(|a| selected.contains(a));
    let cb = checkbox(all_selected)
        .on_toggle(move |nv| {
            Message::Overview(OverviewMessage::SetOverviewSelected {
                ident: all_active.clone(),
                val: nv,
            })
        })
        .size(13.0);

    let this_action = Some(ActionSelection::Multi);
    let is_acting = current_action == &this_action;
    let mut action_button =
        button(lucide::ellipsis_vertical().size(18.0)).padding(4.0);
    if is_acting {
        action_button = action_button
            .on_press(Message::Overview(OverviewMessage::SetAction(None)))
    } else if !selected.is_empty() {
        action_button = action_button.on_press(Message::Overview(
            OverviewMessage::SetAction(this_action),
        ))
    }
    let action_dd = DropDown::new(action_button, overview_actions(), is_acting)
        .width(Length::Fill)
        .on_dismiss(Message::Overview(OverviewMessage::SetAction(None)))
        .alignment(iced_aw::drop_down::Alignment::BottomStart);
    let full_row = row!(cb, info_row, action_dd).align_y(Alignment::Center);
    accounts = accounts.push(full_row);

    for entry in &entries {
        match entry {
            OverviewEntry::Active(ident) => {
                let Some((server, acc)) = servers.get_ident(ident) else {
                    continue;
                };
                let server_status = crawling_status(server, config);
                let info_row =
                    overview_row(acc, server, &server_status, config);
                let is_selected = selected.contains(ident);
                let cb_ident = *ident;
                let cb = checkbox(is_selected)
                    .on_toggle(move |nv| {
                        Message::Overview(
                            OverviewMessage::SetOverviewSelected {
                                ident: vec![cb_ident],
                                val: nv,
                            },
                        )
                    })
                    .size(13.0);
                let this_action = Some(ActionSelection::Character(*ident));
                let row_acting = current_action == &this_action;
                let action_button =
                    button(lucide::ellipsis_vertical().size(18.0))
                        .on_press(if row_acting {
                            Message::Overview(OverviewMessage::SetAction(None))
                        } else {
                            Message::Overview(OverviewMessage::SetAction(
                                this_action,
                            ))
                        })
                        .padding(4.0);
                let action_dd = DropDown::new(
                    action_button,
                    overview_actions(),
                    row_acting,
                )
                .width(Length::Fill)
                .on_dismiss(Message::Overview(OverviewMessage::SetAction(
                    None,
                )))
                .alignment(iced_aw::drop_down::Alignment::BottomStart);
                let full_row = row!(cb, info_row, action_dd)
                    .spacing(5.0)
                    .align_y(Alignment::Center);
                accounts = accounts.push(full_row);
            }
            OverviewEntry::Saved(saved) => {
                let row =
                    overview_offline_row(overview, saved.key(), saved_row(saved), offline_saved_actions(saved));
                accounts = accounts.push(row);
            }
            OverviewEntry::Pending(pending) => {
                let key = OfflineKey::Pending(pending.id);
                let row = overview_offline_row(
                    overview,
                    key,
                    pending_row(pending),
                    offline_pending_actions(pending),
                );
                accounts = accounts.push(row);
            }
        }
    }

    widget::scrollable(accounts)
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
}

fn overview_offline_row<'a>(
    overview: &OverviewState,
    key: OfflineKey,
    info_row: Element<'a, Message>,
    action_menu: Element<'a, Message>,
) -> Element<'a, Message> {
    let is_acting = overview.offline_action.as_ref() == Some(&key);
    let action_key = key.clone();
    let action_button = button(lucide::ellipsis_vertical().size(18.0))
        .on_press(if is_acting {
            Message::Overview(OverviewMessage::SetOfflineAction(None))
        } else {
            Message::Overview(OverviewMessage::SetOfflineAction(Some(
                action_key,
            )))
        })
        .padding(4.0);
    let action_dd = DropDown::new(action_button, action_menu, is_acting)
        .width(Length::Fill)
        .on_dismiss(Message::Overview(
            OverviewMessage::SetOfflineAction(None),
        ))
        .alignment(iced_aw::drop_down::Alignment::BottomStart);
    let placeholder =
        space::horizontal().width(Length::Fixed(18.0));
    row!(placeholder, info_row, action_dd)
        .spacing(5.0)
        .align_y(Alignment::Center)
        .into()
}

fn saved_row(saved: &SavedAccount) -> Element<'static, Message> {
    let server_code = center(
        text(get_server_code(&saved.server_url)).width(SERVER_CODE_WIDTH),
    );
    let name = text(titlecase::titlecase(&saved.name).to_string())
        .width(ACC_NAME_WIDTH);
    let auto_battle = center(
        (if saved.config.auto_battle {
            lucide::zap()
        } else {
            lucide::zap_off()
        })
        .size(18.0),
    )
    .width(NEXT_FIGHT_WIDTH);
    let auto_lure = center(
        (if saved.config.auto_lure {
            lucide::zap()
        } else {
            lucide::zap_off()
        })
        .size(18.0),
    )
    .width(UNDERWORLD_WIDTH);
    let info_row = row!(
        center(text("Logged out").width(ACC_STATUS_WIDTH)),
        server_code,
        name,
        space::horizontal(),
        auto_lure,
        auto_battle,
        text("").width(SCRAPBOOK_COUNT_WIDTH),
        text("").width(CRAWLING_STATUS_WIDTH),
    )
    .spacing(10.0)
    .align_y(Alignment::Center);
    let server_id = saved.server_id;
    let name = saved.name.clone();
    button(info_row)
        .on_press(Message::Login(LoginMessage::LoginSaved {
            server_id,
            name,
        }))
        .width(Length::Fill)
        .height(Length::Shrink)
        .padding(4.0)
        .style(button::secondary)
        .into()
}

fn pending_row(
    pending: &crate::backend::ImportEntry,
) -> Element<'static, Message> {
    let server_code = center(
        text(get_server_code(&pending.ident.server)).width(SERVER_CODE_WIDTH),
    );
    let name = text(titlecase::titlecase(&pending.ident.name).to_string())
        .width(ACC_NAME_WIDTH);
    let info_row = row!(
        center(text("SSO pending").width(ACC_STATUS_WIDTH)),
        server_code,
        name,
        space::horizontal(),
        center(lucide::x().size(18.0)).width(UNDERWORLD_WIDTH),
        center(lucide::x().size(18.0)).width(NEXT_FIGHT_WIDTH),
        text("").width(SCRAPBOOK_COUNT_WIDTH),
        text("").width(CRAWLING_STATUS_WIDTH),
    )
    .spacing(10.0)
    .align_y(Alignment::Center);
    let id = pending.id;
    button(info_row)
        .on_press(Message::Login(LoginMessage::SSOImport { id }))
        .width(Length::Fill)
        .height(Length::Shrink)
        .padding(4.0)
        .style(button::secondary)
        .into()
}

fn offline_saved_actions(saved: &SavedAccount) -> Element<'static, Message> {
    let server_id = saved.server_id;
    let server_url = saved.server_url.clone();
    let name = saved.name.clone();
    let login_name = name.clone();
    let config_name = name.clone();
    let config_url = server_url.clone();
    let forget_name = name;
    column!(
        button("Login")
            .width(100.0)
            .on_press(Message::Login(LoginMessage::LoginSaved {
                server_id,
                name: login_name,
            })),
        button("Config").width(100.0).on_press(Message::Overview(
            OverviewMessage::OpenSavedConfig {
                server_id,
                server_url: config_url,
                name: config_name,
            }
        )),
        button("Forget")
            .width(100.0)
            .style(button::danger)
            .on_press(Message::Overview(OverviewMessage::ForgetSaved {
                server_id,
                name: forget_name,
            })),
    )
    .spacing(4.0)
    .into()
}

fn offline_pending_actions(
    entry: &crate::backend::ImportEntry,
) -> Element<'static, Message> {
    let id = entry.id;
    column!(
        button("Login")
            .width(100.0)
            .on_press(Message::Login(LoginMessage::SSOImport { id })),
        button("Forget")
            .width(100.0)
            .style(button::danger)
            .on_press(Message::Login(LoginMessage::DiscardImport { id })),
    )
    .spacing(4.0)
    .into()
}

fn crawling_status(server: &ServerInfo, config: &Config) -> String {
    match &server.crawling {
        CrawlingStatus::Waiting => "Waiting".into(),
        CrawlingStatus::Restoring => "Restoring".into(),
        CrawlingStatus::CrawlingFailed(_) => "Error".into(),
        CrawlingStatus::Crawling { view, .. } => {
            let remaining = view.remaining;
            if remaining == 0 {
                "Finished".into()
            } else {
                remaining.to_formatted_string(&config.num_format)
            }
        }
    }
}

fn view_overview_empty_hint() -> Element<'static, Message> {
    let header = row!(
        button(row!(
            lucide::arrow_left().size(16.0),
            text("Accounts")
        ))
        .padding(4)
        .style(button::secondary)
        .on_press(Message::Overview(OverviewMessage::ViewOverview)),
        text("Account").size(20),
        space::horizontal(),
        settings_button(),
    )
    .spacing(15)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .padding(15);
    let body = column![
        text("This account is no longer available").size(18),
        button("Back to Overview")
            .on_press(Message::Overview(OverviewMessage::ViewOverview)),
    ]
    .spacing(15)
    .align_x(Alignment::Center)
    .padding(40);
    column!(header, container(body).align_y(Alignment::Center))
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .into()
}

fn overview_actions<'a>() -> Element<'a, Message> {
    let mut all_actions = column!().spacing(4.0);

    fn action(button: Button<Message>) -> Button<Message> {
        button.width(100.0)
    }

    all_actions = all_actions.push(action(
        button(row!(
            text("Auto Battle"),
            space::horizontal(),
            lucide::check().size(18.0)
        ))
        .on_press(Message::Overview(OverviewMessage::MultiAction {
            action: OverviewAction::AutoBattle(true),
        })),
    ));

    all_actions = all_actions.push(action(
        button(row!(
            text("Auto Battle"),
            space::horizontal(),
            lucide::x().size(18.0)
        ))
        .on_press(Message::Overview(OverviewMessage::MultiAction {
            action: OverviewAction::AutoBattle(false),
        })),
    ));

    all_actions = all_actions.push(action(
        button("Logout")
            .on_press(Message::Overview(OverviewMessage::MultiAction {
                action: OverviewAction::Logout,
            }))
            .style(button::secondary),
    ));

    all_actions = all_actions.push(action(
        button("Forget")
            .on_press(Message::Overview(OverviewMessage::MultiAction {
                action: OverviewAction::Forget,
            }))
            .style(button::danger),
    ));

    all_actions.into()
}
const ACC_STATUS_WIDTH: f32 = 80.0;
const ACC_NAME_WIDTH: f32 = 200.0;
const SERVER_CODE_WIDTH: f32 = 50.0;
const SCRAPBOOK_COUNT_WIDTH: f32 = 60.0;
const NEXT_FIGHT_WIDTH: f32 = 60.0;
const UNDERWORLD_WIDTH: f32 = 60.0;
const CRAWLING_STATUS_WIDTH: f32 = 80.0;

fn overview_row<'a>(
    acc: &'a AccountInfo,
    server: &'a ServerInfo,
    crawling_status: &'_ str,
    config: &'a Config,
) -> Element<'a, Message> {
    let status_text =
        |t: &str| center(text(t.to_string()).width(ACC_STATUS_WIDTH));

    let mut next_free_fight = None;

    let acc_status = match &acc.status {
        AccountStatus::LoggingIn => status_text("Logging in"),
        AccountStatus::Idle => {
            next_free_fight = Some(acc.next_free_fight);
            status_text("Active")
        }
        AccountStatus::Busy(reason) => {
            next_free_fight = Some(acc.next_free_fight);
            status_text(reason)
        }
        AccountStatus::FatalError(_) => status_text("Error!"),
        AccountStatus::LoggingInAgain => status_text("Logging in"),
    };

    let server_code = center(
        text(get_server_code(&server.ident.url)).width(SERVER_CODE_WIDTH),
    );

    let acc_name = text(titlecase::titlecase(acc.name.as_str()).to_string())
        .width(ACC_NAME_WIDTH);

    let scrapbook_count: String = match &acc.scrapbook_info {
        Some(si) => si.items_count.to_formatted_string(&config.num_format),
        None => "".into(),
    };
    let scrapbook_count = text(scrapbook_count)
        .width(SCRAPBOOK_COUNT_WIDTH)
        .align_x(Horizontal::Center);

    let abs = match acc.scrapbook_info.as_ref() {
        Some(a) if a.auto_battle => lucide::zap(),
        Some(_) => lucide::zap_off(),
        None => lucide::circle_help(),
    }
    .size(18.0);

    let next_free_fight = match next_free_fight {
        None => lucide::circle_help().size(18.0),
        Some(Some(x)) if x >= Local::now() => text(remaining_minutes(x)),
        Some(_) => lucide::check().size(18.0),
    };

    let next_free_fight =
        row!(center(next_free_fight.width(25.0)), center(abs))
            .align_y(Alignment::Center)
            .spacing(4.0);

    let next_free_fight = column!(next_free_fight)
        .align_x(Alignment::Center)
        .width(NEXT_FIGHT_WIDTH);

    let underworld_info: Element<Message> = acc
        .underworld_info
        .as_ref()
        .map(|a| {
            let auto_status = if a.auto_lure {
                lucide::zap()
            } else {
                lucide::zap_off()
            }
            .size(18.0);

            let remaining = 5u16.saturating_sub(a.underworld.lured_today);
            let remaining = if remaining == 0 {
                lucide::check().size(18.0)
            } else {
                text(remaining.to_string())
            };

            let row = row!(center(remaining.width(25.0)), center(auto_status))
                .align_y(Alignment::Center)
                .spacing(4.0);

            column!(row)
                .width(UNDERWORLD_WIDTH)
                .align_x(Alignment::Center)
                .into()
        })
        .unwrap_or(
            center(lucide::x().size(18.0))
                .width(UNDERWORLD_WIDTH)
                .into(),
        );

    let crawling_status =
        text(crawling_status.to_string()).width(CRAWLING_STATUS_WIDTH);

    let info_row = row!(
        acc_status,
        server_code,
        acc_name,
        space::horizontal(),
        underworld_info,
        next_free_fight,
        scrapbook_count,
        crawling_status
    )
    .spacing(10.0)
    .align_y(Alignment::Center);

    button(info_row)
        .on_press(Message::Account(AccountMessage::ShowPlayer {
            ident: acc.ident,
        }))
        .width(Length::Fill)
        .height(Length::Shrink)
        .padding(4.0)
        .style(button::secondary)
        .into()
}

fn remaining_minutes(time: DateTime<Local>) -> String {
    let now = Local::now();
    let secs = (time - now).num_seconds() % 60;
    let mins = (time - now).num_seconds() / 60;
    format!("{mins}:{secs:02}")
}

fn center(t: text::Text) -> text::Text {
    t.align_x(Horizontal::Center)
}

pub fn view_crawling<'a>(
    server: &'a ServerInfo,
    config: &'a Config,
) -> Element<'a, Message> {
    let mut left_col = column!().align_x(Alignment::Center).spacing(10);

    let sid = server.ident.id;

    match &server.crawling {
        CrawlingStatus::Crawling { threads, view, .. } => {
            let remaining = view.remaining;
            let crawled = view.crawled;
            let total = remaining + crawled;

            let progress_text = text(format!(
                "Fetched {}/{}",
                crawled.to_formatted_string(&config.num_format),
                total.to_formatted_string(&config.num_format)
            ));
            left_col = left_col.push(progress_text);

            let progress = progress_bar(0.0..=total as f32, crawled as f32)
                .girth(Length::Fixed(10.0));
            left_col = left_col.push(progress);

            let thread_num =
                number_input(threads, 0..=config.max_threads, move |nv| {
                    Message::Crawling(CrawlingMessage::CrawlerSetThreads {
                        server: sid,
                        new_count: nv,
                    })
                });
            let thread_num =
                row!(text("Threads: "), space::horizontal(), thread_num)
                    .align_y(Alignment::Center);
            left_col = left_col.push(thread_num);
            let order_picker = pick_list(
                [
                    CrawlingOrder::Random,
                    CrawlingOrder::TopDown,
                    CrawlingOrder::BottomUp,
                ],
                Some(view.order),
                |nv| {
                    Message::Crawling(CrawlingMessage::OrderChange {
                        server: server.ident.id,
                        new: nv,
                    })
                },
            );
            left_col = left_col.push(
                row!(
                    text("Crawling Order:").width(Length::FillPortion(1)),
                    order_picker.width(Length::FillPortion(1))
                )
                .align_y(Alignment::Center),
            );

            if config.show_crawling_restrict
                || view.has_lvl_skipped
                || view.only_in_guild
                || view.has_guild_skipped
            {
                let old_max = view.max_level;
                let old_min = view.min_level;

                let set_min_lvl =
                    number_input(&view.min_level, 0..=9999u32, move |nv| {
                        Message::Crawling(CrawlingMessage::CrawlerSetMinMax {
                            server: sid,
                            min: nv,
                            max: old_max,
                        })
                    });
                let thread_num =
                    row!(text("Min Lvl: "), space::horizontal(), set_min_lvl)
                        .align_y(Alignment::Center);
                left_col = left_col.push(thread_num);

                let set_min_lvl =
                    number_input(&view.max_level, 0..=9999u32, move |nv| {
                        Message::Crawling(CrawlingMessage::CrawlerSetMinMax {
                            server: sid,
                            min: old_min,
                            max: nv,
                        })
                    });
                let thread_num =
                    row!(text("Max Lvl: "), space::horizontal(), set_min_lvl)
                        .align_y(Alignment::Center);
                left_col = left_col.push(thread_num);

                let only_in_guild = checkbox(view.only_in_guild)
                    .label("Only in Guild")
                    .on_toggle(move |nv| {
                        Message::Crawling(
                            CrawlingMessage::CrawlerSetOnlyInGuild {
                                server: sid,
                                only_in_guild: nv,
                            },
                        )
                    });
                left_col = left_col.push(only_in_guild);
            }

            let clear = button("Clear HoF")
                .on_press(Message::Crawling(CrawlingMessage::ClearHof(sid)));
            let save = button("Save HoF")
                .on_press(Message::Crawling(CrawlingMessage::SaveHoF(sid)));
            left_col = left_col.push(
                column!(row!(clear, save).spacing(10))
                    .align_x(Alignment::Center),
            );
        }
        CrawlingStatus::Waiting => {
            left_col = left_col.push(text("Waiting for Player..."));
        }
        CrawlingStatus::Restoring => {
            left_col = left_col.push(text("Loading Server Data..."));
        }
        CrawlingStatus::CrawlingFailed(reason) => {
            // TODO: Maybe display this?
            _ = reason;
            left_col = left_col.push(text("Crawling Failed"));
        }
    }

    left_col.into()
}
