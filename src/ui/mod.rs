use chrono::{DateTime, Local};
use iced::{
    Alignment, Element, Length, Theme,
    alignment::Horizontal,
    widget::{
        self, button, checkbox, column, container, mouse_area, pick_list,
        progress_bar, row, rule, space, text, text_input,
    },
};
use iced_aw::number_input;
use iced_fonts::lucide;
use num_format::ToFormattedString;
use options::view_options;

use self::{scrapbook::view_scrapbook, underworld::view_underworld};
use crate::{
    AccountIdent, AccountPage, ClassImages, ServerID, View,
    config::{CharacterConfig, Config},
    domain::crawl_queue::CrawlingOrder,
    get_server_code,
    login::LoginState,
    message::{
        AccountMessage, CrawlingMessage, LoginMessage, Message,
        OverviewMessage, SettingsMessage, SystemMessage,
    },
    overview::{
        BulkSetting, OverviewRow, OverviewState, RowKey,
        RowKind, RowStatusKind, SettingSummary, SortColumn, SortOrder,
        SortSpec, TriChange, build_rows, row_config, setting_summary,
        visible_rows,
    },
    server::{CrawlingStatus, ServerInfo, Servers},
};

mod options;
mod scrapbook;
mod style;
pub mod underworld;

struct OverviewBarState {
    login_enabled: bool,
    logout_enabled: bool,
    settings_enabled: bool,
    forget_enabled: bool,
    selected_count: usize,
}

fn overview_bar_state(
    servers: &Servers,
    config: &Config,
    login_state: &LoginState,
    overview: &OverviewState,
) -> OverviewBarState {
    let rows = build_rows(servers, config, login_state);
    let selected_count = rows
        .iter()
        .filter(|row| overview.selected.contains(&row.key))
        .count();
    let login_enabled = rows
        .iter()
        .any(|row| overview.selected.contains(&row.key) && !row.online);
    let logout_enabled = rows
        .iter()
        .any(|row| overview.selected.contains(&row.key) && row.online);
    let settings_enabled = rows.iter().any(|row| {
        overview.selected.contains(&row.key)
            && row_config(row, config).is_some()
    });
    OverviewBarState {
        login_enabled,
        logout_enabled,
        settings_enabled,
        forget_enabled: selected_count > 0,
        selected_count,
    }
}

fn batch_actions<'a>(
    overview: &'a OverviewState,
    login_enabled: bool,
    logout_enabled: bool,
    settings_enabled: bool,
    forget_enabled: bool,
) -> Element<'a, Message> {
    let mut login = button(row!(
        lucide::log_in().size(13.0),
        text("Log in").size(12)
    ).spacing(4))
    .padding([4, 8])
    .style(style::toolbar_button_style);
    if login_enabled {
        login = login.on_press(Message::Overview(OverviewMessage::BatchLogin));
    }

    let mut logout = button(row!(
        lucide::log_out().size(13.0),
        text("Log out").size(12)
    ).spacing(4))
    .padding([4, 8])
    .style(style::toolbar_button_style);
    if logout_enabled {
        logout = logout.on_press(Message::Overview(OverviewMessage::BatchLogout));
    }

    let mut actions = row!(login, logout)
        .spacing(4)
        .align_y(Alignment::Center);
    let settings_button = button(row!(
        lucide::settings().size(13.0),
        text("Settings").size(12)
    ).spacing(4))
    .padding([4, 8])
    .style(style::toolbar_button_style);
    let settings_button = if settings_enabled {
        settings_button.on_press(Message::Overview(
            OverviewMessage::OpenAccountSettings,
        ))
    } else {
        settings_button
    };
    actions = actions.push(settings_button);

    let forget_label = if overview.confirm_batch_forget {
        "Confirm Forget"
    } else {
        "Forget"
    };
    let mut forget = button(row!(
        lucide::trash().size(13.0),
        text(forget_label).size(12)
    ).spacing(4))
    .padding([4, 8])
    .style(if overview.confirm_batch_forget {
        button::danger
    } else {
        style::toolbar_button_style
    });
    if forget_enabled {
        forget = forget.on_press(Message::Overview(OverviewMessage::BatchForget));
    }

    actions = actions.push(forget);
    actions.into()
}

fn search_box<'a>(overview: &'a OverviewState) -> Element<'a, Message> {
    let input =
        text_input("Search characters or servers...", &overview.search)
            .on_input(|value| {
                Message::Overview(OverviewMessage::SearchChanged(value))
            })
            .padding([5, 8])
            .size(12)
            .style(style::search_input_style)
            .width(Length::Fill);
    let mut search = row!(lucide::search().size(14.0), input)
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    if !overview.search.is_empty() {
        search = search.push(icon_button(
            lucide::x().size(13.0),
            Message::Overview(OverviewMessage::SearchChanged(
                String::new(),
            )),
        ));
    }
    search.into()
}

fn selection_indicator<'a>(
    selected_count: usize,
) -> Element<'a, Message> {
    container(
        row!(
            text(format!("{selected_count} selected")).size(11),
            icon_button(
                lucide::x().size(12.0),
                Message::Overview(OverviewMessage::ClearSelection),
            ),
        )
        .spacing(2)
        .align_y(Alignment::Center),
    )
    .padding([2, 6])
    .style(style::badge_style(style::BadgeTone::Primary))
    .into()
}

fn app_bar<'a>(
    current_view: &View,
    servers: &'a Servers,
    config: &'a Config,
    login_state: &'a LoginState,
    overview: &'a OverviewState,
) -> Element<'a, Message> {
    let overview_active = matches!(
        current_view,
        View::Overview
            | View::Account { .. }
            | View::AddAccount
            | View::SavedConfig { .. }
            | View::AccountSettings
    );
    let settings_active = matches!(current_view, View::Settings);
    let tab = |label: &'static str,
               active: bool,
               message: Message|
     -> Element<'static, Message> {
        button(text(label))
            .padding(4)
            .style(if active {
                button::primary
            } else {
                button::secondary
            })
            .on_press(message)
            .into()
    };
    let mut tabs = row!().spacing(8).align_y(Alignment::Center);
    if !matches!(current_view, View::Overview) {
        tabs = tabs.push(tab(
            "Overview",
            overview_active,
            Message::Overview(OverviewMessage::ViewOverview),
        ));
    }
    let left = tabs;

    let global_settings = button(row!(
        lucide::settings().size(16.0),
        text("Global Settings")
    ).spacing(4))
    .padding(4)
    .style(if settings_active {
        button::primary
    } else {
        button::secondary
    })
    .on_press(Message::Settings(SettingsMessage::ViewSettings));

    let mut bar = row!(left)
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    if matches!(current_view, View::Overview) {
        let state =
            overview_bar_state(servers, config, login_state, overview);
        bar = bar.push(batch_actions(
            overview,
            state.login_enabled,
            state.logout_enabled,
            state.settings_enabled,
            state.forget_enabled,
        ));
        bar = bar.push(search_box(overview));
        if state.selected_count > 0 {
            bar = bar.push(selection_indicator(state.selected_count));
        }
        bar = bar.push(
            button(row!(
                lucide::user_plus().size(16.0),
                text("Add Account")
            ).spacing(4))
            .padding(4)
            .style(button::primary)
            .on_press(Message::Login(LoginMessage::ViewAddAccount)),
        );
        bar = bar.push(global_settings);
    } else {
        bar = bar.push(space::horizontal());
        bar = bar.push(global_settings);
    }

    column![
        container(bar).padding([9, 16]).width(Length::Fill),
        rule::horizontal(1).style(style::separator_style),
    ]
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
        View::AccountSettings => {
            view_account_settings(servers, config, login_state, overview)
        }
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
        .height(Length::Fill)
        .align_x(Horizontal::Center);
    let mut res = column!().height(Length::Fill);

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
        res = res.push(app_bar(
            current_view, servers, config, login_state, overview,
        ));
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
    let rows = build_rows(servers, config, login_state);

    if rows.is_empty() {
        let empty = column![
            lucide::users().size(34.0),
            text("No accounts yet").size(20),
            muted_text("Add an account to start using the helper.").size(13),
            button(row!(
                lucide::user_plus().size(16.0),
                text("Add Account")
            ))
            .padding([6, 10])
            .style(button::primary)
            .on_press(Message::Login(LoginMessage::ViewAddAccount)),
        ]
        .spacing(10)
        .align_x(Alignment::Center)
        .padding(40);
        return container(empty)
            .height(Length::Fill)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into();
    }

    let visible = visible_rows(rows.clone(), &overview.search, overview.sort);

    let table_card: Element<'a, Message> = if visible.is_empty() {
        let empty = column![
            lucide::search().size(30.0),
            text("No matches").size(18),
            muted_text("No characters match your search.").size(13),
            button("Clear search")
                .padding([5, 10])
                .style(button::secondary)
                .on_press(Message::Overview(OverviewMessage::SearchChanged(
                    String::new(),
                ))),
        ]
        .spacing(8)
        .align_x(Alignment::Center)
        .padding(40);
        container(empty)
            .style(style::card_style)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Horizontal::Center)
            .align_y(Alignment::Center)
            .into()
    } else {
        let all_keys: Vec<RowKey> =
            visible.iter().map(|row| row.key.clone()).collect();
        let all_selected = !all_keys.is_empty()
            && all_keys.iter().all(|key| overview.selected.contains(key));
        let header = overview_header(all_keys, all_selected, overview.sort);

        let mut body = column!().width(Length::Fill);
        for (index, entry) in visible.iter().enumerate() {
            if index > 0 {
                body = body.push(
                    rule::horizontal(1).style(style::separator_style),
                );
            }
            let hovered = overview.hovered.as_ref() == Some(&entry.key);
            let selected = overview.selected.contains(&entry.key);
            body = body.push(table_row(
                entry, index, hovered, selected, config,
            ));
        }
        container(
            column![
                header,
                rule::horizontal(1).style(style::separator_style),
                widget::scrollable(body)
                    .height(Length::Fill)
                    .width(Length::Fill),
            ]
            .height(Length::Fill)
            .width(Length::Fill),
        )
        .style(style::card_style)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };

    container(table_card)
        .padding([8, 16])
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_account_settings<'a>(
    servers: &'a Servers,
    config: &'a Config,
    login_state: &'a LoginState,
    overview: &'a OverviewState,
) -> Element<'a, Message> {
    let header = row!(
        button(row!(
            lucide::arrow_left().size(16.0),
            text("Accounts")
        ))
        .padding(4)
        .style(button::secondary)
        .on_press(Message::Overview(
            OverviewMessage::CloseAccountSettings,
        )),
        text("Account Settings").size(20),
        space::horizontal(),
        settings_button(),
    )
    .spacing(15)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .padding(15);

    let Some(draft) = overview.settings_draft else {
        let body = column![
            text("No accounts selected").size(18),
            button("Back to Overview")
                .on_press(Message::Overview(
                    OverviewMessage::CloseAccountSettings,
                )),
        ]
        .spacing(10)
        .align_x(Alignment::Center)
        .padding(40);
        return column![
            header,
            container(body)
                .height(Length::Fill)
                .align_y(Alignment::Center)
        ]
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .into();
    };

    let rows = build_rows(servers, config, login_state);
    let selected_rows: Vec<&OverviewRow> = rows
        .iter()
        .filter(|row| overview.selected.contains(&row.key))
        .collect();
    let configs: Vec<&CharacterConfig> = selected_rows
        .iter()
        .filter_map(|row| row_config(row, config))
        .collect();
    let skipped = selected_rows.len().saturating_sub(configs.len());

    let mut settings_rows = column!().spacing(14).width(Length::Fill);
    for setting in [
        BulkSetting::AutoLogin,
        BulkSetting::AutoBattle,
        BulkSetting::AutoLure,
    ] {
        settings_rows = settings_rows.push(bulk_setting_row(
            setting,
            &configs,
            draft.get(setting),
        ));
    }

    let mut footer = row!()
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    if skipped > 0 {
        footer = footer.push(
            muted_text(format!(
                "{skipped} selected {} skipped (no saved config)",
                if skipped == 1 { "account" } else { "accounts" }
            ))
            .size(11),
        );
    }
    footer = footer.push(space::horizontal());
    footer = footer.push(
        button(text("Cancel").size(12))
            .padding([4, 8])
            .style(button::secondary)
            .on_press(Message::Overview(
                OverviewMessage::CloseAccountSettings,
            )),
    );
    let mut apply = button(text("Apply").size(12))
        .padding([4, 8])
        .style(button::primary);
    if draft.is_dirty() {
        apply = apply.on_press(Message::Overview(
            OverviewMessage::ApplyAccountSettings,
        ));
    }
    footer = footer.push(apply);

    let summary = format!(
        "{} selected account{}",
        selected_rows.len(),
        if selected_rows.len() == 1 { "" } else { "s" }
    );
    let settings_column = column![
        muted_text(summary).size(12),
        settings_rows,
        rule::horizontal(1).style(style::separator_style),
        footer,
    ]
    .spacing(16)
    .width(Length::Fixed(520.0));

    column![
        header,
        container(settings_column)
            .height(Length::Fill)
            .align_y(Alignment::Start)
            .align_x(Horizontal::Center)
            .padding([20, 16])
    ]
    .height(Length::Fill)
    .align_x(Alignment::Center)
    .into()
}

fn bulk_setting_row<'a>(
    setting: BulkSetting,
    configs: &[&CharacterConfig],
    current: TriChange,
) -> Element<'a, Message> {
    let label = match setting {
        BulkSetting::AutoLogin => "Automatically login on startup",
        BulkSetting::AutoBattle => "Enable auto-battle on login",
        BulkSetting::AutoLure => "Enable auto-lure on login",
    };
    let summary = setting_summary(configs.iter().copied(), setting);
    let mixed = matches!(summary, Some(SettingSummary::Mixed { .. }));
    let allow_on = !matches!(summary, Some(SettingSummary::AllEnabled(_)))
        || current == TriChange::Disable;
    let allow_off = !matches!(summary, Some(SettingSummary::AllDisabled(_)))
        || current == TriChange::Enable;

    let mut right = row!().spacing(6).align_y(Alignment::Center);
    if mixed {
        right = right.push(
            container(
                row!(
                    lucide::triangle_alert().size(11.0).style(
                        |theme: &Theme| text::Style {
                            color: Some(
                                theme.extended_palette().warning.base.color
                            ),
                        }
                    ),
                    text("Mixed").size(10),
                )
                .spacing(3)
                .align_y(Alignment::Center),
            )
            .padding([1, 6])
            .style(style::neutral_badge_style),
        );
    }
    right = right.push(tri_choice(
        "On",
        current == TriChange::Enable,
        allow_on,
        Message::Overview(OverviewMessage::SetBulkSetting {
            setting,
            change: TriChange::Enable,
        }),
    ));
    right = right.push(tri_choice(
        "Off",
        current == TriChange::Disable,
        allow_off,
        Message::Overview(OverviewMessage::SetBulkSetting {
            setting,
            change: TriChange::Disable,
        }),
    ));

    row!(
        text(label).size(13),
        space::horizontal(),
        right,
    )
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

fn tri_choice<'a>(
    label: &'static str,
    selected: bool,
    enabled: bool,
    message: Message,
) -> Element<'a, Message> {
    let style: fn(&Theme, button::Status) -> button::Style = if selected {
        button::primary
    } else if !enabled {
        style::current_choice_style
    } else {
        button::secondary
    };
    let button = button(text(label).size(12))
        .padding([4, 12])
        .style(style);
    if enabled || selected {
        button.on_press(message).into()
    } else {
        button.into()
    }
}

fn muted_text<'a>(content: impl Into<String>) -> text::Text<'a> {
    text(content.into()).style(|theme| text::Style {
        color: Some(style::muted_color(theme)),
    })
}

fn header_label(label: &'static str) -> Element<'static, Message> {
    text(label)
        .size(10)
        .style(|theme| text::Style {
            color: Some(style::muted_color(theme)),
        })
        .into()
}

fn fixed_cell<'a>(
    width: f32,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(content)
        .width(Length::Fixed(width))
        .align_x(Horizontal::Center)
        .into()
}

fn name_cell<'a>(
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(content)
        .width(Length::Fill)
        .align_x(Horizontal::Left)
        .into()
}

fn dash_cell(width: f32) -> Element<'static, Message> {
    fixed_cell(width, muted_text("—").size(12))
}

fn overview_header<'a>(
    all_keys: Vec<RowKey>,
    all_selected: bool,
    sort: Option<SortSpec>,
) -> Element<'a, Message> {
    let select_all = checkbox(all_selected)
        .on_toggle(move |nv| {
            Message::Overview(OverviewMessage::SetOverviewSelected {
                keys: all_keys.clone(),
                val: nv,
            })
        })
        .size(14);
    let contents = row!(
        fixed_cell(CHECK_WIDTH, select_all),
        fixed_cell(
            STATUS_WIDTH,
            sort_header("STATUS", SortColumn::Status, sort)
        ),
        name_cell(sort_header("CHARACTER", SortColumn::Character, sort)),
        fixed_cell(
            SERVER_CODE_WIDTH,
            sort_header("SERVER", SortColumn::Server, sort)
        ),
        fixed_cell(
            ARENA_WIDTH,
            sort_header("ARENA", SortColumn::Arena, sort)
        ),
        fixed_cell(
            AUTO_BATTLE_WIDTH,
            sort_header("AUTO\nBATTLE", SortColumn::AutoBattle, sort)
        ),
        fixed_cell(
            AUTO_LURE_WIDTH,
            sort_header("AUTO\nLURE", SortColumn::AutoLure, sort)
        ),
        fixed_cell(
            SCRAPBOOK_COUNT_WIDTH,
            header_label("SCRAPBOOK")
        ),
        fixed_cell(CRAWLING_STATUS_WIDTH, header_label("CRAWL")),
    )
    .spacing(ROW_SPACING)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    container(contents)
        .padding([6, ROW_PADDING_X])
        .style(style::table_header_style)
        .width(Length::Fill)
        .into()
}

fn sort_header<'a>(
    label: &'static str,
    column: SortColumn,
    current: Option<SortSpec>,
) -> Element<'a, Message> {
    let (active, suffix) = match current {
        Some(spec) if spec.column == column => (
            true,
            match spec.order {
                SortOrder::Ascending => " ↑",
                SortOrder::Descending => " ↓",
            },
        ),
        _ => (false, ""),
    };
    button(text(format!("{label}{suffix}")).size(10))
        .padding(0)
        .style(style::header_sort_style(active))
        .on_press(Message::Overview(OverviewMessage::SortBy(column)))
        .into()
}

fn status_tone(kind: RowStatusKind) -> style::BadgeTone {
    match kind {
        RowStatusKind::Idle => style::BadgeTone::Success,
        RowStatusKind::Busy => style::BadgeTone::Primary,
        RowStatusKind::LoggingIn => style::BadgeTone::Warning,
        RowStatusKind::Error => style::BadgeTone::Danger,
        RowStatusKind::LoggedOut => style::BadgeTone::Neutral,
        RowStatusKind::SsoPending => style::BadgeTone::Primary,
    }
}

fn badge_tone_color(theme: &Theme, tone: style::BadgeTone) -> iced::Color {
    let palette = theme.extended_palette();
    match tone {
        style::BadgeTone::Success => palette.success.base.color,
        style::BadgeTone::Primary => palette.primary.base.color,
        style::BadgeTone::Warning => palette.warning.base.color,
        style::BadgeTone::Danger => palette.danger.base.color,
        style::BadgeTone::Neutral => style::muted_color(theme),
    }
}

fn status_badge(
    label: String,
    kind: RowStatusKind,
) -> Element<'static, Message> {
    let tone = status_tone(kind);
    let icon: Element<'static, Message> = match kind {
        RowStatusKind::Idle => lucide::circle_check()
            .size(12.0)
            .style(move |theme: &Theme| text::Style {
                color: Some(badge_tone_color(theme, tone)),
            })
            .into(),
        RowStatusKind::Busy => lucide::loader_circle()
            .size(12.0)
            .style(move |theme: &Theme| text::Style {
                color: Some(badge_tone_color(theme, tone)),
            })
            .into(),
        RowStatusKind::LoggingIn => lucide::loader()
            .size(12.0)
            .style(move |theme: &Theme| text::Style {
                color: Some(badge_tone_color(theme, tone)),
            })
            .into(),
        RowStatusKind::Error => lucide::triangle_alert()
            .size(12.0)
            .style(move |theme: &Theme| text::Style {
                color: Some(badge_tone_color(theme, tone)),
            })
            .into(),
        RowStatusKind::LoggedOut => lucide::log_out()
            .size(12.0)
            .style(move |theme: &Theme| text::Style {
                color: Some(badge_tone_color(theme, tone)),
            })
            .into(),
        RowStatusKind::SsoPending => lucide::hourglass()
            .size(12.0)
            .style(move |theme: &Theme| text::Style {
                color: Some(badge_tone_color(theme, tone)),
            })
            .into(),
    };
    let label = text(label).size(11).style(move |theme: &Theme| text::Style {
        color: Some(match tone {
            style::BadgeTone::Neutral => style::muted_color(theme),
            _ => theme.extended_palette().background.base.text,
        }),
    });
    container(row!(icon, label).spacing(4).align_y(Alignment::Center))
        .padding([0, 7])
        .height(Length::Fixed(20.0))
        .align_y(Alignment::Center)
        .style(style::neutral_badge_style)
        .into()
}

fn arena_cell(next: Option<DateTime<Local>>) -> Element<'static, Message> {
    match next {
        None => dash_cell(ARENA_WIDTH),
        Some(time) if time <= Local::now() => fixed_cell(
            ARENA_WIDTH,
            text("Ready").size(11).style(|theme: &Theme| text::Style {
                color: Some(theme.extended_palette().success.base.color),
            }),
        ),
        Some(time) => {
            let seconds = (time - Local::now()).num_seconds().max(0);
            fixed_cell(
                ARENA_WIDTH,
                text(format!("{:02}:{:02}", seconds / 60, seconds % 60))
                    .size(11),
            )
        }
    }
}

fn auto_cell(
    width: f32,
    value: Option<bool>,
    ident: Option<AccountIdent>,
    is_battle: bool,
) -> Element<'static, Message> {
    let Some(value) = value else {
        return dash_cell(width);
    };
    match ident {
        Some(ident) => {
            let toggle = checkbox(value).size(14).on_toggle(move |nv| {
                if is_battle {
                    Message::Account(AccountMessage::AutoBattle {
                        ident,
                        state: nv,
                    })
                } else {
                    Message::Account(AccountMessage::AutoLure {
                        ident,
                        state: nv,
                    })
                }
            });
            fixed_cell(width, toggle)
        }
        None => {
            // Saved configuration state; read-only until logged in.
            let toggle = checkbox(value)
                .size(14)
                .on_toggle_maybe(None::<fn(bool) -> Message>);
            fixed_cell(width, toggle)
        }
    }
}

fn icon_button<'a>(
    icon: impl Into<Element<'a, Message>>,
    message: Message,
) -> Element<'a, Message> {
    button(icon)
        .padding([3, 4])
        .style(style::ghost_button_style)
        .on_press(message)
        .into()
}

fn table_row<'a>(
    entry: &OverviewRow,
    index: usize,
    hovered: bool,
    selected: bool,
    config: &Config,
) -> Element<'a, Message> {
    let checkbox_cell: Element<'a, Message> = {
        let key = entry.key.clone();
        fixed_cell(
            CHECK_WIDTH,
            checkbox(selected).size(14).on_toggle(move |nv| {
                Message::Overview(OverviewMessage::SetOverviewSelected {
                    keys: vec![key.clone()],
                    val: nv,
                })
            }),
        )
    };
    let status_cell = fixed_cell(
        STATUS_WIDTH,
        status_badge(entry.status_label.clone(), entry.status_kind),
    );
    let name = titlecase::titlecase(&entry.name).to_string();
    let name_cell_el: Element<'a, Message> = match &entry.kind {
        RowKind::Active(ident) => {
            let ident = *ident;
            name_cell(
                button(text(name).size(13))
                    .padding(0)
                    .style(style::link_button_style)
                    .on_press(Message::Account(AccountMessage::ShowPlayer {
                        ident,
                    })),
            )
        }
        _ => name_cell(muted_text(name).size(13)),
    };
    let server_cell = fixed_cell(
        SERVER_CODE_WIDTH,
        muted_text(get_server_code(&entry.server_url)).size(11),
    );
    let active_ident = match &entry.kind {
        RowKind::Active(ident) => Some(*ident),
        _ => None,
    };
    let battle_cell =
        auto_cell(AUTO_BATTLE_WIDTH, entry.auto_battle, active_ident, true);
    let lure_cell =
        auto_cell(AUTO_LURE_WIDTH, entry.auto_lure, active_ident, false);
    let scrapbook_cell = match entry.scrapbook_count {
        Some(count) => fixed_cell(
            SCRAPBOOK_COUNT_WIDTH,
            text(count.to_formatted_string(&config.num_format)).size(11),
        ),
        None => dash_cell(SCRAPBOOK_COUNT_WIDTH),
    };
    let crawl_cell = match &entry.crawling {
        Some(status) => fixed_cell(
            CRAWLING_STATUS_WIDTH,
            muted_text(status.clone()).size(10),
        ),
        None => dash_cell(CRAWLING_STATUS_WIDTH),
    };
    let contents = row!(
        checkbox_cell,
        status_cell,
        name_cell_el,
        server_cell,
        arena_cell(entry.next_free_fight),
        battle_cell,
        lure_cell,
        scrapbook_cell,
        crawl_cell,
    )
    .spacing(ROW_SPACING)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    let row_container = container(contents)
        .width(Length::Fill)
        .height(Length::Fixed(ROW_HEIGHT))
        .padding([4, ROW_PADDING_X])
        .style(style::row_style(index % 2 == 1, selected, hovered));
    let enter_key = entry.key.clone();
    let exit_key = entry.key.clone();
    mouse_area(row_container)
        .on_enter(Message::Overview(OverviewMessage::SetHovered {
            key: enter_key,
            hovered: true,
        }))
        .on_exit(Message::Overview(OverviewMessage::SetHovered {
            key: exit_key,
            hovered: false,
        }))
        .into()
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

const CHECK_WIDTH: f32 = 24.0;
const STATUS_WIDTH: f32 = 112.0;
const SERVER_CODE_WIDTH: f32 = 36.0;
const ARENA_WIDTH: f32 = 44.0;
const AUTO_BATTLE_WIDTH: f32 = 56.0;
const AUTO_LURE_WIDTH: f32 = 56.0;
const SCRAPBOOK_COUNT_WIDTH: f32 = 58.0;
const CRAWLING_STATUS_WIDTH: f32 = 52.0;
const ROW_SPACING: f32 = 6.0;
const ROW_PADDING_X: u16 = 10;
const ROW_HEIGHT: f32 = 36.0;

fn remaining_minutes(time: DateTime<Local>) -> String {
    let now = Local::now();
    let secs = (time - now).num_seconds() % 60;
    let mins = (time - now).num_seconds() / 60;
    format!("{mins}:{secs:02}")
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
