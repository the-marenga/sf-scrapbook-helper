use chrono::{DateTime, Local};
use iced::{
    Alignment, Element, Font, Length, Padding, Theme,
    alignment::Horizontal,
    widget::{
        self, Image, button, checkbox, column, combo_box, container,
        mouse_area, pick_list, progress_bar, row, rule, space, text,
        text_input, tooltip,
    },
};
use iced_aw::number_input;
use iced_fonts::lucide;
use num_format::ToFormattedString;
use options::account_config_modal_content;
use sf_api::sso::SSOProvider;

use self::{scrapbook::view_scrapbook, underworld::view_underworld};
use crate::{
    AccountIdent, AccountPage, ClassImages, View,
    config::{AccountConfig, CharacterConfig, Config},
    domain::crawl_queue::CrawlingOrder,
    get_server_code,
    login::{
        ADD_ACCOUNT_USERNAME_ID, LoginState, LoginType, ModalAttempt, SSOIdent,
        SSOLoginStatus, SSOStatus, ServerOption,
    },
    message::{
        AccountMessage, CrawlingMessage, LoginMessage, Message,
        OverviewMessage, SettingsMessage, SystemMessage,
    },
    overview::{
        BulkSetting, CrawlKind, CrawlingDisplay, OverviewRow, OverviewState,
        RowKey, RowKind, RowStatusKind, SettingSummary, SortColumn, SortOrder,
        SortSpec, TriChange, build_rows, row_config, setting_summary,
        visible_rows,
    },
    player::{AccountInfo, AccountStatus},
    server::{CrawlingStatus, ServerIdent, ServerInfo, Servers},
};

mod modal;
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
    let mut login = button(
        row!(lucide::log_in().size(13.0), text("Log in").size(12))
            .spacing(4)
            .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .style(style::toolbar_success_button_style);
    if login_enabled {
        login = login.on_press(Message::Overview(OverviewMessage::BatchLogin));
    }

    let mut logout = button(
        row!(lucide::log_out().size(13.0), text("Log out").size(12))
            .spacing(4)
            .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .style(style::toolbar_danger_button_style);
    if logout_enabled {
        logout =
            logout.on_press(Message::Overview(OverviewMessage::BatchLogout));
    }

    let mut actions = row!(login, logout).spacing(4).align_y(Alignment::Center);
    let settings_button = button(
        row!(lucide::settings().size(13.0), text("Settings").size(12))
            .spacing(4)
            .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .style(style::toolbar_button_style);
    let settings_button = if settings_enabled {
        settings_button
            .on_press(Message::Overview(OverviewMessage::OpenAccountSettings))
    } else {
        settings_button
    };
    actions = actions.push(settings_button);

    let forget_label = if overview.confirm_batch_forget {
        "Remove?"
    } else {
        "Remove"
    };
    let mut forget = button(
        row!(lucide::trash().size(13.0), text(forget_label).size(12))
            .spacing(4)
            .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .style(if overview.confirm_batch_forget {
        button::danger
    } else {
        style::toolbar_button_style
    });
    if forget_enabled {
        forget =
            forget.on_press(Message::Overview(OverviewMessage::BatchForget));
    }

    actions = actions.push(forget);
    actions.into()
}

fn search_box<'a>(overview: &'a OverviewState) -> Element<'a, Message> {
    let input = text_input("Search characters or servers...", &overview.search)
        .on_input(|value| {
            Message::Overview(OverviewMessage::SearchChanged(value))
        })
        .padding([5, 8])
        .size(12)
        .style(style::search_input_style)
        .width(Length::Fill);
    row!(lucide::search().size(14.0), input)
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

fn app_bar<'a>(
    current_view: &View,
    servers: &'a Servers,
    config: &'a Config,
    login_state: &'a LoginState,
    overview: &'a OverviewState,
) -> Element<'a, Message> {
    let overview_active =
        matches!(current_view, View::Overview | View::Account { .. });
    let settings_active = overview.settings_open;
    let tab = |label: &'static str,
               active: bool,
               message: Message|
     -> Element<'static, Message> {
        button(text(label))
            .padding([4, 8])
            .style(if active {
                style::toolbar_active_button_style
                    as fn(&Theme, button::Status) -> button::Style
            } else {
                style::toolbar_button_style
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

    let global_settings = button(
        row!(lucide::settings().size(16.0), text("Global Settings"))
            .spacing(4)
            .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .style(if settings_active {
        style::toolbar_active_button_style
    } else {
        style::toolbar_button_style
    })
    .on_press(Message::Settings(SettingsMessage::OpenSettings));

    let mut bar = row!(left)
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    if matches!(current_view, View::Overview) {
        let state = overview_bar_state(servers, config, login_state, overview);
        bar = bar.push(batch_actions(
            overview, state.login_enabled, state.logout_enabled,
            state.settings_enabled, state.forget_enabled,
        ));
        if state.selected_count > 0 {
            bar = bar.push(tip(
                icon_button(
                    lucide::x().size(13.0),
                    Message::Overview(OverviewMessage::ClearSelection),
                ),
                "Clear selection",
            ));
        }
        bar = bar.push(search_box(overview));
        bar = bar.push(
            button(
                row!(lucide::user_plus().size(16.0), text("Add Account"))
                    .spacing(4)
                    .align_y(Alignment::Center),
            )
            .padding([4, 8])
            .style(style::toolbar_accent_button_style)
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
    button(lucide::settings().size(16.0))
        .padding([4, 8])
        .style(style::toolbar_button_style)
        .on_press(Message::Settings(SettingsMessage::OpenSettings))
        .into()
}

fn back_button(
    label: &'static str,
    message: Message,
) -> Element<'static, Message> {
    button(
        row!(lucide::arrow_left().size(16.0), text(label))
            .spacing(4)
            .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .style(style::toolbar_button_style)
    .on_press(message)
    .into()
}

fn subview_header<'a>(
    title: impl Into<String>,
    back_message: Message,
) -> Element<'a, Message> {
    column![
        container(
            row!(
                back_button("Accounts", back_message),
                text(title.into()).size(20),
                space::horizontal(),
                settings_button(),
            )
            .spacing(15)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .padding([10, 16])
        .width(Length::Fill),
        rule::horizontal(1).style(style::separator_style),
    ]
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
    let view: Element<'a, Message> = match current_view {
        View::Account { ident, page } => view_account(
            *ident, *page, servers, config, class_images,
            overview.confirm_paid_attack,
        ),
        View::Overview => view_overview(servers, overview, config, login_state),
    };
    let view = if overview.settings_open {
        modal::modal(
            view,
            settings_modal_content(config),
            true,
            Some(Message::Settings(SettingsMessage::CloseSettings)),
        )
    } else if overview.account_config_open
        && let View::Account { ident, .. } = current_view
        && let Some((server, player)) = servers.get_ident(ident)
    {
        modal::modal(
            view,
            account_config_modal_content(config, server.ident.id, &player.name),
            true,
            Some(Message::Account(AccountMessage::SetAccountConfig {
                open: false,
            })),
        )
    } else if overview.crawler_settings_open
        && let View::Account { ident, .. } = current_view
        && let Some(server) = servers.get(&ident.server_id)
    {
        modal::modal(
            view,
            crawler_modal_content(server, config),
            true,
            Some(Message::Account(AccountMessage::SetCrawlerSettings {
                open: false,
            })),
        )
    } else if matches!(current_view, View::Overview) {
        if login_state.add_account_open {
            let add_overlay = add_account_modal_content(config, login_state);
            modal::modal(
                view,
                add_overlay,
                true,
                Some(Message::Login(LoginMessage::CloseAddAccount)),
            )
        } else {
            let settings_overlay = account_settings_modal_content(
                servers, config, login_state, overview,
            );
            modal::modal(
                view,
                settings_overlay,
                overview.settings_draft.is_some(),
                Some(Message::Overview(OverviewMessage::CloseAccountSettings)),
            )
        }
    } else {
        view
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
    if matches!(current_view, View::Overview) {
        res = res.push(app_bar(
            current_view, servers, config, login_state, overview,
        ));
    }
    res.push(main_part).into()
}

fn account_status_indicator(
    player: &AccountInfo,
) -> Option<Element<'static, Message>> {
    let muted = |content: &'static str| {
        text(content).size(12).style(|theme: &Theme| text::Style {
            color: Some(style::muted_color(theme)),
        })
    };
    match &player.status {
        AccountStatus::Idle => None,
        AccountStatus::LoggingIn => Some(
            row!(lucide::loader().size(14.0), muted("Logging in"),)
                .spacing(5)
                .align_y(Alignment::Center)
                .into(),
        ),
        AccountStatus::LoggingInAgain => Some(
            row!(lucide::loader().size(14.0), muted("Logging in again"),)
                .spacing(5)
                .align_y(Alignment::Center)
                .into(),
        ),
        AccountStatus::Busy(label) => Some(tip(
            row!(lucide::loader_circle().size(14.0), muted("Busy"),)
                .spacing(5)
                .align_y(Alignment::Center),
            label.clone(),
        )),
        AccountStatus::FatalError(error) => Some(tip(
            row!(
                lucide::triangle_alert().size(14.0).style(|theme: &Theme| {
                    text::Style {
                        color: Some(theme.extended_palette().danger.base.color),
                    }
                }),
                text("Error").size(12).style(|theme: &Theme| text::Style {
                    color: Some(theme.extended_palette().danger.base.color),
                }),
            )
            .spacing(5)
            .align_y(Alignment::Center),
            error.clone(),
        )),
    }
}

fn crawler_panel<'a>(
    server: &'a ServerInfo,
    config: &'a Config,
) -> Element<'a, Message> {
    let status: Element<'a, Message> = match &server.crawling {
        CrawlingStatus::Waiting => row!(
            lucide::hourglass()
                .size(13.0)
                .style(|theme: &Theme| text::Style {
                    color: Some(style::muted_color(theme)),
                }),
            muted_text("Crawler waiting").size(12),
        )
        .spacing(6)
        .align_y(Alignment::Center)
        .into(),
        CrawlingStatus::Restoring => row!(
            lucide::refresh_cw().size(13.0).style(|theme: &Theme| {
                text::Style {
                    color: Some(style::muted_color(theme)),
                }
            }),
            muted_text("Loading server data...").size(12),
        )
        .spacing(6)
        .align_y(Alignment::Center)
        .into(),
        CrawlingStatus::CrawlingFailed(error) => tip(
            row!(
                lucide::triangle_alert().size(13.0).style(|theme: &Theme| {
                    text::Style {
                        color: Some(theme.extended_palette().danger.base.color),
                    }
                }),
                text("Crawling failed").size(12).style(|theme: &Theme| {
                    text::Style {
                        color: Some(theme.extended_palette().danger.base.color),
                    }
                }),
            )
            .spacing(6)
            .align_y(Alignment::Center),
            error.clone(),
        ),
        CrawlingStatus::Crawling { view } => {
            let remaining = view.remaining;
            let crawled = view.crawled;
            let total = crawled + remaining;
            if remaining == 0 {
                row!(
                    lucide::circle_check().size(13.0).style(|theme: &Theme| {
                        text::Style {
                            color: Some(
                                theme.extended_palette().success.base.color,
                            ),
                        }
                    }),
                    muted_text(format!(
                        "HoF complete · {}",
                        crawled.to_formatted_string(&config.num_format)
                    ))
                    .size(12),
                )
                .spacing(6)
                .align_y(Alignment::Center)
                .into()
            } else {
                row!(
                    lucide::loader_circle().size(13.0).style(
                        |theme: &Theme| text::Style {
                            color: Some(
                                theme.extended_palette().primary.base.color
                            ),
                        }
                    ),
                    text(format!(
                        "Fetched {}/{}",
                        crawled.to_formatted_string(&config.num_format),
                        total.to_formatted_string(&config.num_format)
                    ))
                    .size(12),
                )
                .spacing(6)
                .align_y(Alignment::Center)
                .into()
            }
        }
    };

    let gear = tip(
        icon_button(
            lucide::settings().size(14.0),
            Message::Account(AccountMessage::SetCrawlerSettings { open: true }),
        ),
        "Crawler settings",
    );

    let mut panel = column!(
        row!(status, space::horizontal(), gear)
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .spacing(5)
    .width(Length::Fill);

    if let CrawlingStatus::Crawling { view } = &server.crawling
        && view.remaining > 0
    {
        let total = view.crawled + view.remaining;
        if total > 0 {
            panel = panel.push(
                container(
                    progress_bar(0.0..=total as f32, view.crawled as f32)
                        .girth(Length::Fixed(8.0)),
                )
                .width(Length::Fill),
            );
        }
    }

    panel.into()
}

fn crawler_modal_content<'a>(
    server: &'a ServerInfo,
    config: &'a Config,
) -> Element<'a, Message> {
    let sid = server.ident.id;
    let header = container(
        row!(
            text("Crawler Settings").size(14),
            space::horizontal(),
            muted_text(get_server_code(&server.ident.url)).size(12),
        )
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .padding([10, 14])
    .style(style::table_header_style)
    .width(Length::Fill);

    let setting_row = |label: &'static str,
                       hint: &'static str,
                       control: Element<'a, Message>|
     -> Element<'a, Message> {
        row!(
            text(label).size(12),
            help_icon(hint),
            space::horizontal(),
            container(control)
                .width(Length::Fixed(190.0))
                .align_x(Horizontal::Right),
        )
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
    };

    let mut body_col = column!().spacing(12).width(Length::Fill);
    let mut footer_actions: Vec<Element<'a, Message>> = Vec::new();

    match &server.crawling {
        CrawlingStatus::Crawling { view } => {
            let remaining = view.remaining;
            let crawled = view.crawled;
            let total = crawled + remaining;
            let percent = if total > 0 {
                ((crawled as f32 / total as f32) * 100.0).round() as u32
            } else {
                0
            };
            let mut progress_block = column!(
                row!(
                    muted_text("Crawler progress").size(12),
                    space::horizontal(),
                    text(format!(
                        "{} / {} · {percent}%",
                        crawled.to_formatted_string(&config.num_format),
                        total.to_formatted_string(&config.num_format),
                    ))
                    .size(12),
                )
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .spacing(6)
            .width(Length::Fill);
            if total > 0 {
                progress_block = progress_block.push(
                    container(
                        progress_bar(0.0..=total as f32, crawled as f32)
                            .girth(Length::Fixed(8.0)),
                    )
                    .width(Length::Fill),
                );
            }
            body_col = body_col.push(progress_block);
            body_col = body_col
                .push(rule::horizontal(1).style(style::separator_style));

            let order_picker = pick_list(
                [
                    CrawlingOrder::Random,
                    CrawlingOrder::TopDown,
                    CrawlingOrder::BottomUp,
                ],
                Some(view.order),
                move |new| {
                    Message::Crawling(CrawlingMessage::OrderChange {
                        server: sid,
                        new,
                    })
                },
            );
            body_col = body_col.push(setting_row(
                "Crawl order",
                "Order used to fetch Hall of Fame pages during a crawl.",
                order_picker.width(Length::Fill).into(),
            ));

            let old_max = view.max_level;
            let old_min = view.min_level;
            let min_input =
                number_input(&view.min_level, 0..=9999u32, move |nv| {
                    Message::Crawling(CrawlingMessage::CrawlerSetMinMax {
                        server: sid,
                        min: nv,
                        max: old_max,
                    })
                });
            body_col = body_col.push(setting_row(
                "Min level",
                "Only include players at or above this level.",
                min_input.into(),
            ));

            let max_input =
                number_input(&view.max_level, 0..=9999u32, move |nv| {
                    Message::Crawling(CrawlingMessage::CrawlerSetMinMax {
                        server: sid,
                        min: old_min,
                        max: nv,
                    })
                });
            body_col = body_col.push(setting_row(
                "Max level",
                "Only include players at or below this level.",
                max_input.into(),
            ));

            body_col = body_col.push(
                row!(
                    checkbox(view.only_in_guild)
                        .label("Only players in a guild")
                        .on_toggle(move |only_in_guild| {
                            Message::Crawling(
                                CrawlingMessage::CrawlerSetOnlyInGuild {
                                    server: sid,
                                    only_in_guild,
                                },
                            )
                        }),
                    help_icon(
                        "Only include players who are currently in a guild."
                    ),
                )
                .spacing(4)
                .align_y(Alignment::Center),
            );

            footer_actions.push(tip(
                button(text("Clear HoF").size(12))
                    .padding([4, 10])
                    .style(style::toolbar_danger_button_style)
                    .on_press(Message::Crawling(CrawlingMessage::ClearHof(
                        sid,
                    ))),
                "Discard local crawl progress and start over from the server's player list.",
            ));
            footer_actions.push(tip(
                button(text("Save HoF").size(12))
                    .padding([4, 10])
                    .style(style::toolbar_button_style)
                    .on_press(Message::Crawling(CrawlingMessage::SaveHoF(sid))),
                "Save the current crawl progress to a local HoF backup.",
            ));
        }
        CrawlingStatus::Waiting => {
            body_col = body_col.push(
                muted_text("Crawler is waiting for player data.").size(12),
            );
        }
        CrawlingStatus::Restoring => {
            body_col = body_col.push(
                row!(
                    lucide::refresh_cw().size(13.0),
                    muted_text("Loading server data...").size(12),
                )
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }
        CrawlingStatus::CrawlingFailed(error) => {
            body_col = body_col.push(
                column!(
                    row!(
                        lucide::triangle_alert().size(13.0).style(
                            |theme: &Theme| text::Style {
                                color: Some(
                                    theme.extended_palette().danger.base.color
                                ),
                            }
                        ),
                        text("Crawling failed").size(12),
                    )
                    .spacing(6)
                    .align_y(Alignment::Center),
                    muted_text(error.clone()).size(11),
                )
                .spacing(4),
            );
        }
    }

    let done = button(text("Done").size(12))
        .padding([4, 10])
        .style(button::primary)
        .on_press(Message::Account(AccountMessage::SetCrawlerSettings {
            open: false,
        }));
    let mut footer_row = row!().spacing(8).align_y(Alignment::Center);
    for action in footer_actions {
        footer_row = footer_row.push(action);
    }
    footer_row = footer_row.push(space::horizontal()).push(done);
    let footer = container(footer_row.width(Length::Fill))
        .padding([10, 14])
        .width(Length::Fill);

    let card = container(
        column![
            header,
            rule::horizontal(1).style(style::separator_style),
            container(body_col).padding([12, 14]).width(Length::Fill),
            rule::horizontal(1).style(style::separator_style),
            footer,
        ]
        .width(Length::Fill),
    )
    .style(style::modal_card_style)
    .width(Length::Fixed(460.0));

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Horizontal::Center)
        .align_y(Alignment::Center)
        .padding(20)
        .style(style::modal_scrim_style)
        .into()
}

fn view_account<'a>(
    ident: AccountIdent,
    page: AccountPage,
    servers: &'a Servers,
    config: &'a Config,
    class_images: &'a ClassImages,
    confirm_paid_attack: Option<(AccountIdent, u32)>,
) -> Element<'a, Message> {
    let Some((server, player)) = servers.get_ident(&ident) else {
        return view_overview_empty_hint();
    };

    let selection = |this_page: AccountPage| -> Element<Message> {
        button(text(format!("{this_page:?}")).size(12))
            .on_press(Message::Account(AccountMessage::ViewSubPage {
                player: player.ident,
                page: this_page,
            }))
            .padding([4, 8])
            .style(if this_page == page {
                style::toolbar_active_button_style
                    as fn(&Theme, button::Status) -> button::Style
            } else {
                style::toolbar_button_style
            })
            .into()
    };

    let mut header_row = row!(
        back_button(
            "Accounts",
            Message::Overview(OverviewMessage::ViewOverview)
        ),
        text(titlecase::titlecase(&player.name).to_string()).size(18),
        muted_text(get_server_code(&server.ident.url)).size(13),
    )
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    if let Some(status) = account_status_indicator(player) {
        header_row = header_row.push(status);
    }
    header_row = header_row
        .push(space::horizontal())
        .push(
            row!(
                selection(AccountPage::Scrapbook),
                selection(AccountPage::Underworld),
            )
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .push(tip(
            icon_button(
                lucide::sliders_vertical().size(15.0),
                Message::Account(AccountMessage::SetAccountConfig {
                    open: true,
                }),
            ),
            "Account configuration",
        ));

    let header = container(header_row).padding([8, 16]).width(Length::Fill);

    let middle = match page {
        AccountPage::Scrapbook => view_scrapbook(
            server, player, config, class_images, confirm_paid_attack,
        ),
        AccountPage::Underworld => {
            view_underworld(server, player, config, class_images)
        }
    };

    column![
        header,
        rule::horizontal(1).style(style::separator_style),
        container(middle)
            .padding([12, 16])
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(Alignment::Start),
    ]
    .height(Length::Fill)
    .into()
}

fn settings_modal_content<'a>(config: &'a Config) -> Element<'a, Message> {
    let theme_picker = pick_list(Theme::ALL, Some(config.theme.clone()), |v| {
        Message::Settings(SettingsMessage::ChangeTheme(v))
    })
    .width(Length::Fill);

    let theme_row = row!(
        text("Theme").size(12),
        help_icon("Changes the app's color theme."),
        space::horizontal(),
        container(theme_picker).width(Length::Fixed(190.0)),
    )
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let auto_fetch_hof = row!(
        checkbox(config.auto_fetch_newest)
            .label("Auto-download newer HoF backup")
            .on_toggle(|v| Message::Settings(SettingsMessage::SetAutoFetch(v))),
        help_icon(
            "Checks the shared online Hall of Fame backup on login and downloads it when it is newer than your local copy."
        ),
    )
    .spacing(4)
    .align_y(Alignment::Center);

    let auto_poll = row!(
        checkbox(config.auto_poll)
            .label("Keep characters logged in")
            .on_toggle(|v| Message::Settings(SettingsMessage::SetAutoPoll(v))),
        help_icon(
            "Periodically polls logged-in characters so their sessions stay alive and their tracked data stays fresh."
        ),
    )
    .spacing(4)
    .align_y(Alignment::Center);

    let simulation_iterations =
        number_input(&config.simulation_iterations, 1_000..=50_000u32, |v| {
            Message::Settings(SettingsMessage::SetSimulationIterations(v))
        })
        .step(1_000);
    let simulation_iterations = row!(
        text("Simulation iterations").size(12),
        help_icon(
            "Number of simulated fights per target when estimating winrate. Higher values are more accurate but take longer."
        ),
        space::horizontal(),
        simulation_iterations,
    )
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let blacklist_threshold =
        number_input(&config.blacklist_threshold, 0..=10, |v| {
            Message::Settings(SettingsMessage::SetBlacklistThr(v))
        });

    let blacklist_threshold = row!(
        text("Blacklist threshold").size(12),
        help_icon(
            "Hides players from attack target rankings after they have defeated you this many times."
        ),
        space::horizontal(),
        blacklist_threshold,
    )
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let header = container(
        row!(text("Global Settings").size(14))
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .padding([10, 14])
    .style(style::table_header_style)
    .width(Length::Fill);

    let body = container(
        column!(
            theme_row, auto_fetch_hof, auto_poll, simulation_iterations,
            blacklist_threshold,
        )
        .spacing(12)
        .width(Length::Fill),
    )
    .padding([12, 14])
    .width(Length::Fill);

    let done = button(text("Done").size(12))
        .padding([4, 10])
        .style(button::primary)
        .on_press(Message::Settings(SettingsMessage::CloseSettings));
    let footer = container(
        row!(space::horizontal(), done)
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .padding([10, 14])
    .width(Length::Fill);

    let card = container(
        column![
            header,
            rule::horizontal(1).style(style::separator_style),
            body,
            rule::horizontal(1).style(style::separator_style),
            footer,
        ]
        .width(Length::Fill),
    )
    .style(style::modal_card_style)
    .width(Length::Fixed(460.0));

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Horizontal::Center)
        .align_y(Alignment::Center)
        .padding(20)
        .style(style::modal_scrim_style)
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
            button(
                row!(lucide::user_plus().size(16.0), text("Add Account"))
                    .spacing(4)
                    .align_y(Alignment::Center),
            )
            .padding([6, 10])
            .style(button::primary)
            .on_press(Message::Login(LoginMessage::ViewAddAccount)),
        ]
        .spacing(10)
        .align_x(Alignment::Center)
        .padding(40);
        return container(
            container(empty)
                .style(style::card_style)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Horizontal::Center)
                .align_y(Alignment::Center),
        )
        .padding([8, 16])
        .width(Length::Fill)
        .height(Length::Fill)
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
                body = body
                    .push(rule::horizontal(1).style(style::separator_style));
            }
            let hovered = overview.hovered.as_ref() == Some(&entry.key);
            let selected = overview.selected.contains(&entry.key);
            body =
                body.push(table_row(entry, index, hovered, selected, config));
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

fn saved_sf_accounts(config: &Config) -> Vec<String> {
    let mut names: Vec<String> = config
        .accounts
        .iter()
        .filter_map(|account| match account {
            AccountConfig::SF { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup_by(|a, b| a.trim().eq_ignore_ascii_case(b.trim()));
    names
}

fn sf_loading_name(login_state: &LoginState) -> Option<String> {
    login_state.active_sso.iter().find_map(|sso| {
        let SSOIdent::SF(name) = &sso.ident else {
            return None;
        };
        if !matches!(sso.status, SSOLoginStatus::Loading) {
            return None;
        }
        let selected =
            login_state.selected_sf.as_deref().is_some_and(|value| {
                value.trim().eq_ignore_ascii_case(name.trim())
            });
        let manual = login_state.name.trim().eq_ignore_ascii_case(name.trim());
        (selected || manual).then(|| name.clone())
    })
}

fn modal_or_divider<'a>() -> Element<'a, Message> {
    row!(
        container(rule::horizontal(1).style(style::separator_style))
            .width(Length::Fill),
        muted_text("or").size(11),
        container(rule::horizontal(1).style(style::separator_style))
            .width(Length::Fill),
    )
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

fn modal_primary_button<'a>(
    label: impl Into<String>,
    enabled: bool,
    message: Message,
) -> Element<'a, Message> {
    let button = button(text(label.into()).size(12))
        .padding([4, 10])
        .style(button::primary);
    if enabled {
        button.on_press(message).into()
    } else {
        button.into()
    }
}

fn add_account_modal_content<'a>(
    config: &'a Config,
    login_state: &'a LoginState,
) -> Element<'a, Message> {
    let importing = login_state.import_select.is_some();
    let mut header_row = row!(
        text(if importing {
            "Import Accounts"
        } else {
            "Add Account"
        })
        .size(14)
    )
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    if let Some(selection) = login_state.import_select.as_ref() {
        header_row = header_row
            .push(space::horizontal())
            .push(muted_text(selection.sso_name.clone()).size(12));
    }
    let header = container(header_row)
        .padding([10, 14])
        .style(style::table_header_style)
        .width(Length::Fill);

    let (body, footer): (Element<'a, Message>, Element<'a, Message>) =
        if let Some(selection) = login_state.import_select.as_ref() {
            let imported = &login_state.imported_entries;
            let total = selection.entries.len();
            let selected_count = selection.selected_count(imported);
            let mut sorted: Vec<_> = selection.entries.iter().collect();
            sorted.sort_by_key(|entry| {
                (
                    get_server_code(&entry.ident.server),
                    entry.ident.name.to_lowercase(),
                )
            });

            let body: Element<'a, Message> = if sorted.is_empty() {
                container(
                    muted_text("No accounts were found for this account.")
                        .size(12),
                )
                .width(Length::Fill)
                .into()
            } else {
                let mut list = column!().width(Length::Fill);
                for (index, entry) in sorted.iter().enumerate() {
                    if index > 0 {
                        list = list.push(
                            rule::horizontal(1).style(style::separator_style),
                        );
                    }
                    let name =
                        titlecase::titlecase(&entry.ident.name).to_string();
                    let code = get_server_code(&entry.ident.server);
                    let line: Element<'a, Message> = if imported
                        .contains(&entry.id)
                    {
                        row!(
                            lucide::circle_check().size(14.0).style(
                                |theme: &Theme| text::Style {
                                    color: Some(
                                        theme
                                            .extended_palette()
                                            .success
                                            .base
                                            .color
                                    ),
                                }
                            ),
                            text(name).size(12).style(|theme: &Theme| {
                                text::Style {
                                    color: Some(style::muted_color(theme)),
                                }
                            }),
                            space::horizontal(),
                            muted_text(format!("{code} · Added")).size(11),
                        )
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .into()
                    } else if let Some(reason) =
                        selection.unavailable.get(&entry.id)
                    {
                        row!(
                            lucide::circle_check().size(14.0).style(
                                |theme: &Theme| text::Style {
                                    color: Some(style::muted_color(theme)),
                                }
                            ),
                            text(name).size(12).style(|theme: &Theme| {
                                text::Style {
                                    color: Some(style::muted_color(theme)),
                                }
                            }),
                            space::horizontal(),
                            muted_text(format!("{code} · {}", reason.label()))
                                .size(11),
                        )
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .into()
                    } else if selection.pending.contains(&entry.id) {
                        row!(
                            lucide::loader().size(14.0),
                            text(name).size(12),
                            space::horizontal(),
                            muted_text(format!("{code} · Logging in..."))
                                .size(11),
                        )
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .into()
                    } else if let Some(error) = selection.errors.get(&entry.id)
                    {
                        column!(
                            row!(
                                lucide::triangle_alert().size(14.0).style(
                                    |theme: &Theme| text::Style {
                                        color: Some(
                                            theme
                                                .extended_palette()
                                                .danger
                                                .base
                                                .color
                                        ),
                                    }
                                ),
                                text(name).size(12),
                                space::horizontal(),
                                muted_text(code).size(11),
                            )
                            .spacing(8)
                            .align_y(Alignment::Center)
                            .width(Length::Fill),
                            text(format!("Failed: {error}")).size(11).style(
                                |theme: &Theme| text::Style {
                                    color: Some(
                                        theme
                                            .extended_palette()
                                            .danger
                                            .base
                                            .color
                                    ),
                                }
                            ),
                        )
                        .spacing(2)
                        .width(Length::Fill)
                        .into()
                    } else {
                        let id = entry.id;
                        let checked = selection.selected.contains(&id);
                        row!(
                            checkbox(checked).on_toggle(move |value| {
                                Message::Login(
                                    LoginMessage::ToggleImportEntry {
                                        id,
                                        selected: value,
                                    },
                                )
                            }),
                            text(name).size(12),
                            space::horizontal(),
                            muted_text(code).size(11),
                        )
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .into()
                    };
                    list = list.push(
                        container(line)
                            .padding(Padding {
                                top: 6.0,
                                right: 18.0,
                                bottom: 6.0,
                                left: 8.0,
                            })
                            .width(Length::Fill),
                    );
                }
                let selectable: Vec<_> = sorted
                    .iter()
                    .filter(|entry| {
                        !imported.contains(&entry.id)
                            && !selection.pending.contains(&entry.id)
                            && !selection.unavailable.contains_key(&entry.id)
                            && !selection.errors.contains_key(&entry.id)
                    })
                    .collect();
                let available_count = selectable.len();
                let all_selected = available_count > 0
                    && selectable
                        .iter()
                        .all(|entry| selection.selected.contains(&entry.id));
                let mut select_all = checkbox(all_selected).label("Select all");
                if available_count > 0 {
                    select_all = select_all.on_toggle(|value| {
                        Message::Login(LoginMessage::SetAllImportEntries {
                            selected: value,
                        })
                    });
                }
                let failed_count = selection.errors.len();
                let height = (sorted.len().clamp(1, 7) as f32) * 33.0
                    + failed_count as f32 * 16.0;
                let mut summary = row!(
                    text(format!(
                        "{total} account{} found",
                        if total == 1 { "" } else { "s" }
                    ))
                    .size(12),
                    space::horizontal(),
                    muted_text(format!("{selected_count} selected")).size(11),
                )
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::Fill);
                if failed_count > 0 {
                    summary = summary.push(
                        text(format!("{failed_count} failed")).size(11).style(
                            |theme: &Theme| text::Style {
                                color: Some(
                                    theme.extended_palette().danger.base.color,
                                ),
                            },
                        ),
                    );
                }
                summary = summary.push(select_all);
                column!(
                    summary,
                    container(
                        widget::scrollable(list)
                            .height(Length::Fixed(height))
                            .width(Length::Fill)
                    )
                    .style(style::card_style)
                    .width(Length::Fill),
                )
                .spacing(8)
                .width(Length::Fill)
                .into()
            };

            let back = button(
                row!(lucide::arrow_left().size(14.0), text("Back"))
                    .spacing(4)
                    .align_y(Alignment::Center),
            )
            .padding([4, 10])
            .style(style::toolbar_button_style)
            .on_press(Message::Login(LoginMessage::BackToLogin));
            let cancel = button(text("Cancel").size(12))
                .padding([4, 10])
                .style(style::toolbar_button_style)
                .on_press(Message::Login(LoginMessage::CloseAddAccount));
            let pending_count = selection.pending.len();
            let add_label = if pending_count > 0 {
                format!("Adding {pending_count}...")
            } else if selected_count == 1 {
                "Add 1 account".to_string()
            } else {
                format!("Add {selected_count} accounts")
            };
            let add = modal_primary_button(
                add_label,
                selected_count > 0 && pending_count == 0,
                Message::Login(LoginMessage::ApplyImportSelection),
            );
            let footer = container(
                row!(back, space::horizontal(), cancel, add)
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
            )
            .padding([10, 14])
            .width(Length::Fill)
            .into();
            (body, footer)
        } else {
            let logging_in = login_state.add_account_attempt.is_some();
            let tab = |kind: LoginType,
                       label: &'static str|
             -> Element<'static, Message> {
                let tab = button(text(label).size(12)).padding([4, 10]).style(
                    if kind == login_state.login_typ {
                        style::toolbar_active_button_style
                            as fn(&Theme, button::Status) -> button::Style
                    } else {
                        style::toolbar_button_style
                    },
                );
                if logging_in {
                    tab.into()
                } else {
                    tab.on_press(Message::Login(
                        LoginMessage::LoginViewChanged(kind),
                    ))
                    .into()
                }
            };
            let tabs = row!(
                tab(LoginType::SFAccount, "S&F Account"),
                tab(LoginType::Regular, "Regular"),
                tab(LoginType::Steam, "Steam"),
                tab(LoginType::Google, "Google"),
            )
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Length::Fill);

            let error_style = |theme: &Theme| text::Style {
                color: Some(theme.extended_palette().danger.base.color),
            };
            let error: Option<Element<'a, Message>> =
                login_state.error.as_ref().map(|error| {
                    row!(
                        lucide::triangle_alert().size(14.0).style(error_style),
                        text(error.clone()).size(12).style(error_style),
                    )
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .width(Length::Fill)
                    .into()
                });

            let input_style = style::search_input_style;
            let content: Element<'a, Message> = match login_state.login_typ {
                LoginType::SFAccount => {
                    let saved = saved_sf_accounts(config);
                    let placeholder = if saved.is_empty() {
                        "No saved S&F accounts"
                    } else {
                        "Select saved S&F account..."
                    };
                    let picker = pick_list(
                        saved,
                        login_state.selected_sf.clone(),
                        |name| {
                            Message::Login(LoginMessage::SelectSfAccount(name))
                        },
                    )
                    .placeholder(placeholder)
                    .width(Length::Fill);
                    let username =
                        text_input("S&F username", &login_state.name)
                            .id(ADD_ACCOUNT_USERNAME_ID)
                            .on_input(|value| {
                                Message::Login(
                                    LoginMessage::LoginNameInputChange(value),
                                )
                            })
                            .padding([7, 10])
                            .size(12)
                            .style(input_style)
                            .width(Length::Fill);
                    let password =
                        text_input("Password", &login_state.password)
                            .on_input(|value| {
                                Message::Login(
                                    LoginMessage::LoginPWInputChange(value),
                                )
                            })
                            .on_submit(Message::Login(
                                LoginMessage::LoginSFSubmit,
                            ))
                            .secure(true)
                            .padding([7, 10])
                            .size(12)
                            .style(input_style)
                            .width(Length::Fill);
                    let mut sf = column!(
                        header_label("Log in with username"),
                        username,
                        password,
                    )
                    .spacing(8)
                    .width(Length::Fill);
                    sf = sf.push(modal_or_divider());
                    sf = sf.push(header_label("Saved accounts")).push(picker);
                    if let Some(name) = sf_loading_name(login_state) {
                        sf = sf.push(
                            row!(
                                lucide::loader().size(14.0),
                                muted_text(format!("Logging in as {name}..."))
                                    .size(12),
                            )
                            .spacing(6)
                            .align_y(Alignment::Center),
                        );
                    }
                    sf.into()
                }
                LoginType::Regular => {
                    let username = text_input("Username", &login_state.name)
                        .id(ADD_ACCOUNT_USERNAME_ID)
                        .on_input(|value| {
                            Message::Login(LoginMessage::LoginNameInputChange(
                                value,
                            ))
                        })
                        .padding([7, 10])
                        .size(12)
                        .style(input_style)
                        .width(Length::Fill);
                    let password =
                        text_input("Password", &login_state.password)
                            .on_input(|value| {
                                Message::Login(
                                    LoginMessage::LoginPWInputChange(value),
                                )
                            })
                            .on_submit(Message::Login(
                                LoginMessage::LoginRegularSubmit,
                            ))
                            .secure(true)
                            .padding([7, 10])
                            .size(12)
                            .style(input_style)
                            .width(Length::Fill);
                    let server_picker: Element<'a, Message> = if !login_state
                        .server_options
                        .is_empty()
                    {
                        let selected: Option<ServerOption> = login_state
                            .server_options
                            .iter()
                            .find(|option| {
                                ServerIdent::new(&option.url)
                                    == ServerIdent::new(&login_state.server)
                            })
                            .cloned();
                        combo_box(
                            &login_state.server_combo,
                            "Search servers...",
                            selected.as_ref(),
                            |option: ServerOption| {
                                Message::Login(LoginMessage::SelectServer(
                                    option.url,
                                ))
                            },
                        )
                        .padding([7, 10])
                        .size(12)
                        .input_style(input_style)
                        .width(Length::Fill)
                        .menu_height(Length::Fixed(220.0))
                        .into()
                    } else if login_state.server_list_loading {
                        row!(
                            lucide::loader().size(14.0),
                            muted_text("Loading servers...").size(12),
                        )
                        .spacing(6)
                        .align_y(Alignment::Center)
                        .into()
                    } else if let Some(error) = &login_state.server_list_error {
                        column!(
                            row!(
                                lucide::triangle_alert().size(14.0).style(
                                    |theme: &Theme| text::Style {
                                        color: Some(
                                            theme
                                                .extended_palette()
                                                .danger
                                                .base
                                                .color
                                        ),
                                    }
                                ),
                                text(format!(
                                    "Could not load servers: {error}"
                                ))
                                .size(11),
                            )
                            .spacing(6)
                            .align_y(Alignment::Center),
                            button(text("Retry").size(12))
                                .padding([4, 10])
                                .style(style::toolbar_button_style)
                                .on_press(Message::Login(
                                    LoginMessage::LoadServers,
                                )),
                        )
                        .spacing(6)
                        .width(Length::Fill)
                        .into()
                    } else {
                        row!(
                            muted_text("No servers available.").size(12),
                            space::horizontal(),
                            button(text("Retry").size(12))
                                .padding([4, 10])
                                .style(style::toolbar_button_style)
                                .on_press(Message::Login(
                                    LoginMessage::LoadServers,
                                )),
                        )
                        .spacing(6)
                        .align_y(Alignment::Center)
                        .width(Length::Fill)
                        .into()
                    };
                    let mut regular = column!(
                        username,
                        password,
                        header_label("Server"),
                        server_picker,
                    )
                    .spacing(8)
                    .width(Length::Fill);
                    if matches!(
                        login_state.add_account_attempt,
                        Some(ModalAttempt::Regular { .. })
                    ) {
                        regular = regular.push(
                            row!(
                                lucide::loader().size(14.0),
                                muted_text(format!(
                                    "Logging in as {}...",
                                    login_state.name
                                ))
                                .size(12),
                            )
                            .spacing(6)
                            .align_y(Alignment::Center),
                        );
                    }
                    regular.into()
                }
                LoginType::Steam | LoginType::Google => {
                    let (status, provider) = match login_state.login_typ {
                        LoginType::Steam => (&login_state.steam_sso, "Steam"),
                        _ => (&login_state.google_sso, "Google"),
                    };
                    match status {
                        SSOStatus::Waiting { .. } => column!(
                            text(format!(
                                "Sign in through {provider} in your browser."
                            ))
                            .size(12),
                            muted_text(
                                "This step finishes automatically once authorization completes."
                            )
                            .size(11),
                        )
                        .spacing(4)
                        .width(Length::Fill)
                        .into(),
                        SSOStatus::Initializing => row!(
                            lucide::loader().size(14.0),
                            muted_text(format!(
                                "Preparing {provider} login..."
                            ))
                            .size(12),
                        )
                        .spacing(6)
                        .align_y(Alignment::Center)
                        .into(),
                        SSOStatus::Failed { error } => column!(
                            row!(
                                lucide::triangle_alert()
                                    .size(14.0)
                                    .style(error_style),
                                text(format!("{provider} login failed"))
                                    .size(12)
                                    .style(error_style),
                            )
                            .spacing(6)
                            .align_y(Alignment::Center),
                            muted_text(error.clone()).size(11),
                        )
                        .spacing(4)
                        .width(Length::Fill)
                        .into(),
                        SSOStatus::Authenticated => column!(
                            text(format!("Signed in through {provider}."))
                                .size(12),
                            muted_text(
                                "Open the account list to choose characters to import."
                            )
                            .size(11),
                        )
                        .spacing(4)
                        .width(Length::Fill)
                        .into(),
                    }
                }
            };

            let mut body_col = column!(tabs).spacing(14).width(Length::Fill);
            if let Some(error) = error {
                body_col = body_col.push(error);
            }
            body_col = body_col.push(content);

            let cancel = button(text("Cancel").size(12))
                .padding([4, 10])
                .style(style::toolbar_button_style)
                .on_press(Message::Login(LoginMessage::CloseAddAccount));
            let action: Element<'a, Message> = match login_state.login_typ {
                LoginType::SFAccount => modal_primary_button(
                    if logging_in {
                        "Logging in..."
                    } else {
                        "Log in"
                    },
                    !logging_in
                        && !login_state.name.trim().is_empty()
                        && !login_state.password.is_empty(),
                    Message::Login(LoginMessage::LoginSFSubmit),
                ),
                LoginType::Regular => modal_primary_button(
                    if logging_in {
                        "Logging in..."
                    } else {
                        "Log in"
                    },
                    !logging_in
                        && !login_state.name.trim().is_empty()
                        && !login_state.password.is_empty()
                        && !login_state.server.trim().is_empty(),
                    Message::Login(LoginMessage::LoginRegularSubmit),
                ),
                LoginType::Steam | LoginType::Google => {
                    let (status, provider) = match login_state.login_typ {
                        LoginType::Steam => {
                            (&login_state.steam_sso, SSOProvider::Steam)
                        }
                        _ => (&login_state.google_sso, SSOProvider::Google),
                    };
                    match status {
                        SSOStatus::Waiting { url } => modal_primary_button(
                            "Open login page",
                            true,
                            Message::System(SystemMessage::OpenLink(
                                url.clone(),
                            )),
                        ),
                        SSOStatus::Initializing => modal_primary_button(
                            "Waiting...",
                            false,
                            Message::Login(LoginMessage::SSORetry { provider }),
                        ),
                        SSOStatus::Failed { .. } => modal_primary_button(
                            "Retry",
                            true,
                            Message::Login(LoginMessage::SSORetry { provider }),
                        ),
                        SSOStatus::Authenticated => modal_primary_button(
                            "View accounts",
                            true,
                            Message::Login(LoginMessage::LoginViewChanged(
                                login_state.login_typ,
                            )),
                        ),
                    }
                }
            };
            let footer = container(
                row!(space::horizontal(), cancel, action)
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
            )
            .padding([10, 14])
            .width(Length::Fill)
            .into();
            (body_col.into(), footer)
        };

    let card = container(
        column![
            header,
            rule::horizontal(1).style(style::separator_style),
            container(body).padding([12, 14]).width(Length::Fill),
            rule::horizontal(1).style(style::separator_style),
            footer,
        ]
        .width(Length::Fill),
    )
    .style(style::modal_card_style)
    .width(Length::Fixed(480.0));

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Horizontal::Center)
        .align_y(Alignment::Center)
        .padding(20)
        .style(style::modal_scrim_style)
        .into()
}

fn account_settings_modal_content<'a>(
    servers: &'a Servers,
    config: &'a Config,
    login_state: &'a LoginState,
    overview: &'a OverviewState,
) -> Element<'a, Message> {
    let Some(draft) = overview.settings_draft else {
        return space::horizontal().into();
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
    let selected_names = selected_rows
        .iter()
        .map(|row| titlecase::titlecase(&row.name).to_string())
        .collect::<Vec<_>>()
        .join(", ");

    let mut summary_row =
        row!(text("Account Settings").size(14), space::horizontal())
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill);
    let summary = format!(
        "{} selected account{}",
        selected_rows.len(),
        if selected_rows.len() == 1 { "" } else { "s" }
    );
    summary_row =
        summary_row.push(tip(muted_text(summary).size(12), selected_names));
    if skipped > 0 {
        let skipped_hint = format!(
            "{skipped} selected {} no saved config and will be skipped.",
            if skipped == 1 {
                "account has"
            } else {
                "accounts have"
            }
        );
        summary_row = summary_row.push(tip(
            row!(
                lucide::triangle_alert().size(12.0).style(|theme: &Theme| {
                    text::Style {
                        color: Some(
                            theme.extended_palette().warning.base.color,
                        ),
                    }
                }),
                text(format!("{skipped} skipped")).size(11),
            )
            .spacing(4)
            .align_y(Alignment::Center),
            skipped_hint,
        ));
    }
    let summary_header = container(summary_row)
        .padding([10, 14])
        .style(style::table_header_style)
        .width(Length::Fill);

    let mut card_body = column!().width(Length::Fill);
    card_body = card_body.push(summary_header);
    card_body =
        card_body.push(rule::horizontal(1).style(style::separator_style));
    for (index, setting) in [
        BulkSetting::AutoLogin,
        BulkSetting::AutoBattle,
        BulkSetting::AutoLure,
    ]
    .into_iter()
    .enumerate()
    {
        if index > 0 {
            card_body = card_body
                .push(rule::horizontal(1).style(style::separator_style));
        }
        card_body = card_body.push(
            container(bulk_setting_row(setting, &configs, draft.get(setting)))
                .padding([10, 14])
                .width(Length::Fill),
        );
    }
    card_body =
        card_body.push(rule::horizontal(1).style(style::separator_style));

    let cancel = button(text("Cancel").size(12))
        .padding([4, 10])
        .style(style::toolbar_button_style)
        .on_press(Message::Overview(OverviewMessage::CloseAccountSettings));
    let mut apply = button(text("Apply").size(12))
        .padding([4, 10])
        .style(button::primary);
    if draft.is_dirty() {
        apply = apply
            .on_press(Message::Overview(OverviewMessage::ApplyAccountSettings));
    }
    let footer = container(
        row!(space::horizontal(), cancel, apply)
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .padding([10, 14])
    .width(Length::Fill);
    card_body = card_body.push(footer);

    let card = container(card_body)
        .style(style::modal_card_style)
        .width(Length::Fixed(560.0));

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Horizontal::Center)
        .align_y(Alignment::Center)
        .padding(20)
        .style(style::modal_scrim_style)
        .into()
}

fn bulk_setting_row<'a>(
    setting: BulkSetting,
    configs: &[&CharacterConfig],
    current: TriChange,
) -> Element<'a, Message> {
    let (label, hint) = match setting {
        BulkSetting::AutoLogin => (
            "Auto-login", "Logs in automatically when the helper starts.",
        ),
        BulkSetting::AutoBattle => (
            "Auto-battle",
            "Changes online accounts now; saved for the next login.",
        ),
        BulkSetting::AutoLure => (
            "Auto-lure",
            "Changes online accounts now; saved for the next login.",
        ),
    };
    let summary = setting_summary(configs.iter().copied(), setting);
    let mixed_counts = match summary {
        Some(SettingSummary::Mixed { enabled, disabled }) => {
            Some((enabled, disabled))
        }
        _ => None,
    };
    let allow_on = !matches!(summary, Some(SettingSummary::AllEnabled(_)))
        || current == TriChange::Disable;
    let allow_off = !matches!(summary, Some(SettingSummary::AllDisabled(_)))
        || current == TriChange::Enable;

    let mut right = row!().spacing(6).align_y(Alignment::Center);
    if let Some((enabled, disabled)) = mixed_counts {
        right = right.push(tip(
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
            format!(
                "{enabled} enabled, {disabled} disabled across {} accounts",
                enabled + disabled
            ),
        ));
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

    row!(tip(text(label).size(13), hint), space::horizontal(), right,)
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
    let button = button(text(label).size(12)).padding([4, 12]).style(style);
    if selected {
        tip(button.on_press(message), "Click again to leave unchanged")
    } else if enabled {
        button.on_press(message).into()
    } else {
        tip(button, "Current value for all selected accounts")
    }
}

fn tip<'a>(
    content: impl Into<Element<'a, Message>>,
    hint: impl Into<String>,
) -> Element<'a, Message> {
    tooltip(
        content,
        container(text(hint.into()).size(11))
            .padding([3, 6])
            .style(style::tooltip_style),
        iced::widget::tooltip::Position::Bottom,
    )
    .gap(4)
    .delay(iced::time::Duration::from_millis(250))
    .into()
}

fn table_action_button<'a>(
    icon: impl Into<Element<'a, Message>>,
    message: Message,
) -> Element<'a, Message> {
    button(icon)
        .padding([4, 7])
        .style(style::table_action_button_style)
        .on_press(message)
        .into()
}

fn class_name(class: sf_api::gamestate::character::Class) -> &'static str {
    use sf_api::gamestate::character::Class;
    match class {
        Class::Warrior => "Warrior",
        Class::Mage => "Mage",
        Class::Scout => "Scout",
        Class::Assassin => "Assassin",
        Class::BattleMage => "Battle Mage",
        Class::Berserker => "Berserker",
        Class::DemonHunter => "Demon Hunter",
        Class::Druid => "Druid",
        Class::Bard => "Bard",
        Class::Necromancer => "Necromancer",
        Class::Paladin => "Paladin",
        Class::PlagueDoctor => "Plague Doctor",
        Class::BloodWeaver => "Blood Weaver",
    }
}

fn class_cell<'a>(
    class: Option<sf_api::gamestate::character::Class>,
    images: &'a ClassImages,
    width: f32,
) -> Element<'a, Message> {
    let content: Element<'a, Message> =
        match class.and_then(|class| images.get_handle(class)) {
            Some(handle) => Image::new(handle)
                .width(Length::Fixed(22.0))
                .height(Length::Fixed(22.0))
                .content_fit(iced::ContentFit::ScaleDown)
                .into(),
            None => lucide::users()
                .size(14.0)
                .style(|theme: &Theme| text::Style {
                    color: Some(style::muted_color(theme)),
                })
                .into(),
        };
    let hint = class
        .map(|class| format!("Class: {}", class_name(class)))
        .unwrap_or_else(|| "Class unavailable".to_string());
    container(tip(content, hint))
        .width(Length::Fixed(width))
        .align_x(Horizontal::Center)
        .into()
}

fn account_page_message(
    message: impl Into<String>,
    error: bool,
) -> Element<'static, Message> {
    let message = message.into();
    let content: Element<'static, Message> = if error {
        row!(
            lucide::triangle_alert().size(16.0).style(|theme: &Theme| {
                text::Style {
                    color: Some(theme.extended_palette().danger.base.color),
                }
            }),
            text(message).size(13).style(|theme: &Theme| text::Style {
                color: Some(theme.extended_palette().danger.base.color),
            }),
        )
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    } else {
        muted_text(message).size(13).into()
    };
    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Horizontal::Center)
        .align_y(Alignment::Center)
        .into()
}

fn stat_row<'a>(
    label: &'static str,
    value: impl Into<String>,
) -> Element<'a, Message> {
    row!(
        muted_text(label).size(12),
        space::horizontal(),
        text(value.into()).size(12),
    )
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

fn help_icon(hint: &'static str) -> Element<'static, Message> {
    tip(
        container(lucide::circle_help().size(13.0).style(|theme: &Theme| {
            text::Style {
                color: Some(style::muted_color(theme)),
            }
        }))
        .padding([0, 2]),
        hint,
    )
}

fn muted_text<'a>(content: impl Into<String>) -> text::Text<'a> {
    text(content.into()).style(|theme| text::Style {
        color: Some(style::muted_color(theme)),
    })
}

fn table_header_label(label: &'static str) -> Element<'static, Message> {
    text(label)
        .size(12)
        .style(|theme: &Theme| text::Style {
            color: Some(style::muted_color(theme)),
        })
        .into()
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

fn right_cell<'a>(
    width: f32,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(content)
        .width(Length::Fixed(width))
        .align_x(Horizontal::Right)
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
    let select_all = tip(
        fixed_cell(CHECK_WIDTH, select_all),
        if all_selected {
            "Clear selection"
        } else {
            "Select all visible accounts"
        },
    );
    let contents = row!(
        select_all,
        fixed_cell(
            STATUS_WIDTH,
            sort_icon_header(
                lucide::activity().size(14.0).into(),
                "Status",
                SortColumn::Status,
                sort,
            )
        ),
        fixed_cell(
            SERVER_CODE_WIDTH,
            sort_header("SERVER", SortColumn::Server, sort)
        ),
        name_cell(sort_header("CHARACTER", SortColumn::Character, sort)),
        fixed_cell(ARENA_WIDTH, sort_header("ARENA", SortColumn::Arena, sort)),
        fixed_cell(
            AUTO_BATTLE_WIDTH,
            sort_icon_header(
                lucide::sword().size(14.0).into(),
                "Auto-Battle",
                SortColumn::AutoBattle,
                sort,
            )
        ),
        fixed_cell(
            AUTO_LURE_WIDTH,
            sort_icon_header(
                lucide::ghost().size(14.0).into(),
                "Auto-Lure",
                SortColumn::AutoLure,
                sort,
            )
        ),
        fixed_cell(
            SCRAPBOOK_COUNT_WIDTH,
            tip(
                lucide::book_open().size(14.0).style(|theme: &Theme| {
                    text::Style {
                        color: Some(style::muted_color(theme)),
                    }
                }),
                "Scrapbook items",
            )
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

fn sort_icon_header<'a>(
    icon: Element<'a, Message>,
    hint: &'static str,
    column: SortColumn,
    current: Option<SortSpec>,
) -> Element<'a, Message> {
    let active_order = match current {
        Some(spec) if spec.column == column => Some(spec.order),
        _ => None,
    };
    let mut content = row!().spacing(2).align_y(Alignment::Center);
    content = content.push(icon);
    if let Some(order) = active_order {
        content = content.push(
            text(match order {
                SortOrder::Ascending => "↑",
                SortOrder::Descending => "↓",
            })
            .size(9),
        );
    }
    let button = button(content)
        .padding(0)
        .style(style::header_sort_style(active_order.is_some()))
        .on_press(Message::Overview(OverviewMessage::SortBy(column)));
    tip(button, hint)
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

fn status_cell(entry: &OverviewRow) -> Element<'static, Message> {
    let kind = entry.status_kind;
    let tone = status_tone(kind);
    let status_hint = match kind {
        RowStatusKind::Idle => "Idle".to_string(),
        RowStatusKind::Busy if entry.status_label == "Busy" => {
            "Busy".to_string()
        }
        RowStatusKind::Busy => format!("Busy: {}", entry.status_label),
        RowStatusKind::LoggingIn => "Logging in".to_string(),
        RowStatusKind::Error => match &entry.status_detail {
            Some(detail) => format!("Error: {detail}"),
            None => "Error".to_string(),
        },
        RowStatusKind::LoggedOut => "Logged out".to_string(),
        RowStatusKind::SsoPending => "SSO pending".to_string(),
    };
    let (action_hint, action) = match &entry.kind {
        RowKind::Active(ident) => (
            "Open account",
            Message::Account(AccountMessage::ShowPlayer { ident: *ident }),
        ),
        RowKind::Saved(saved) => (
            "Log in",
            Message::Login(LoginMessage::LoginSaved {
                server_id: saved.server_id,
                name: saved.name.clone(),
            }),
        ),
        RowKind::Pending(pending) => (
            "Continue login",
            Message::Login(LoginMessage::SSOImport { id: pending.id }),
        ),
    };
    let tooltip_text = format!("{status_hint} · {action_hint}");
    let icon: Element<'static, Message> = match kind {
        RowStatusKind::Idle => lucide::circle_check()
            .size(16.0)
            .style(move |theme: &Theme| text::Style {
                color: Some(badge_tone_color(theme, tone)),
            })
            .into(),
        RowStatusKind::Busy => lucide::loader_circle()
            .size(16.0)
            .style(move |theme: &Theme| text::Style {
                color: Some(badge_tone_color(theme, tone)),
            })
            .into(),
        RowStatusKind::LoggingIn => lucide::loader()
            .size(16.0)
            .style(move |theme: &Theme| text::Style {
                color: Some(badge_tone_color(theme, tone)),
            })
            .into(),
        RowStatusKind::Error => lucide::triangle_alert()
            .size(16.0)
            .style(move |theme: &Theme| text::Style {
                color: Some(badge_tone_color(theme, tone)),
            })
            .into(),
        RowStatusKind::LoggedOut | RowStatusKind::SsoPending => {
            lucide::log_in()
                .size(16.0)
                .style(move |theme: &Theme| text::Style {
                    color: Some(badge_tone_color(theme, tone)),
                })
                .into()
        }
    };
    let button = button(icon)
        .padding([3, 4])
        .style(style::ghost_button_style)
        .on_press(action);
    fixed_cell(STATUS_WIDTH, tip(button, tooltip_text))
}

fn arena_cell(next: Option<DateTime<Local>>) -> Element<'static, Message> {
    match next {
        None => dash_cell(ARENA_WIDTH),
        Some(time) if time <= Local::now() => fixed_cell(
            ARENA_WIDTH,
            tip(
                row!(
                    lucide::circle_check().size(12.0).style(|theme: &Theme| {
                        text::Style {
                            color: Some(
                                theme.extended_palette().success.base.color,
                            ),
                        }
                    }),
                    text("Ready").size(11),
                )
                .spacing(3)
                .align_y(Alignment::Center),
                "Arena fight ready",
            ),
        ),
        Some(time) => {
            let seconds = (time - Local::now()).num_seconds().max(0);
            fixed_cell(
                ARENA_WIDTH,
                tip(
                    row!(
                        lucide::timer().size(11.0).style(|theme: &Theme| {
                            text::Style {
                                color: Some(style::muted_color(theme)),
                            }
                        }),
                        text(format!(
                            "{:02}:{:02}",
                            seconds / 60,
                            seconds % 60
                        ))
                        .size(11)
                        .font(Font::MONOSPACE),
                    )
                    .spacing(3)
                    .align_y(Alignment::Center),
                    format!(
                        "Next free arena fight at {}",
                        time.format("%H:%M:%S")
                    ),
                ),
            )
        }
    }
}

fn auto_cell(
    width: f32,
    value: Option<bool>,
    ident: Option<AccountIdent>,
    is_battle: bool,
    name: &str,
) -> Element<'static, Message> {
    match (value, ident) {
        (Some(value), Some(ident)) => {
            let setting = if is_battle {
                "Auto-battle"
            } else {
                "Auto-lure"
            };
            let hint = format!(
                "{setting} for {name}: {}",
                if value { "on" } else { "off" }
            );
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
            fixed_cell(width, tip(toggle, hint))
        }
        (Some(true), None) => {
            let icon =
                lucide::check()
                    .size(14.0)
                    .style(|theme: &Theme| text::Style {
                        color: Some(
                            theme.extended_palette().success.base.color,
                        ),
                    });
            let setting = if is_battle {
                "Auto-battle"
            } else {
                "Auto-lure"
            };
            fixed_cell(width, tip(icon, format!("{setting} saved: on")))
        }
        (Some(false), None) => {
            let icon =
                lucide::minus()
                    .size(14.0)
                    .style(|theme: &Theme| text::Style {
                        color: Some(style::muted_color(theme)),
                    });
            let setting = if is_battle {
                "Auto-battle"
            } else {
                "Auto-lure"
            };
            fixed_cell(width, tip(icon, format!("{setting} saved: off")))
        }
        (None, _) => dash_cell(width),
    }
}

fn crawl_cell(crawling: &Option<CrawlingDisplay>) -> Element<'static, Message> {
    let Some(crawling) = crawling else {
        return dash_cell(CRAWLING_STATUS_WIDTH);
    };
    let tone = match crawling.kind {
        CrawlKind::Waiting | CrawlKind::Restoring => style::BadgeTone::Neutral,
        CrawlKind::Crawling => style::BadgeTone::Primary,
        CrawlKind::Finished => style::BadgeTone::Success,
        CrawlKind::Error => style::BadgeTone::Danger,
    };
    let icon: Element<'static, Message> = match crawling.kind {
        CrawlKind::Waiting => lucide::hourglass()
            .size(13.0)
            .style(move |theme: &Theme| text::Style {
                color: Some(badge_tone_color(theme, tone)),
            })
            .into(),
        CrawlKind::Restoring => lucide::refresh_cw()
            .size(13.0)
            .style(move |theme: &Theme| text::Style {
                color: Some(badge_tone_color(theme, tone)),
            })
            .into(),
        CrawlKind::Crawling => lucide::loader_circle()
            .size(12.0)
            .style(move |theme: &Theme| text::Style {
                color: Some(badge_tone_color(theme, tone)),
            })
            .into(),
        CrawlKind::Finished => lucide::circle_check()
            .size(13.0)
            .style(move |theme: &Theme| text::Style {
                color: Some(badge_tone_color(theme, tone)),
            })
            .into(),
        CrawlKind::Error => lucide::triangle_alert()
            .size(13.0)
            .style(move |theme: &Theme| text::Style {
                color: Some(badge_tone_color(theme, tone)),
            })
            .into(),
    };
    match crawling.kind {
        CrawlKind::Crawling => {
            let label =
                text(crawling.label.clone()).size(10).font(Font::MONOSPACE);
            tip(
                fixed_cell(
                    CRAWLING_STATUS_WIDTH,
                    row!(icon, label).spacing(3).align_y(Alignment::Center),
                ),
                crawling.tooltip.clone(),
            )
        }
        CrawlKind::Waiting
        | CrawlKind::Restoring
        | CrawlKind::Finished
        | CrawlKind::Error => fixed_cell(
            CRAWLING_STATUS_WIDTH,
            tip(icon, crawling.tooltip.clone()),
        ),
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
    let status_cell = status_cell(entry);
    let name = titlecase::titlecase(&entry.name).to_string();
    let name_cell_el: Element<'a, Message> = match &entry.kind {
        RowKind::Active(ident) => {
            let ident = *ident;
            let open_hint = format!("Open {name}");
            name_cell(tip(
                button(text(name).size(13))
                    .padding(0)
                    .style(style::link_button_style)
                    .on_press(Message::Account(AccountMessage::ShowPlayer {
                        ident,
                    })),
                open_hint,
            ))
        }
        _ => name_cell(muted_text(name).size(13)),
    };
    let server_cell = tip(
        fixed_cell(
            SERVER_CODE_WIDTH,
            muted_text(get_server_code(&entry.server_url))
                .size(11)
                .font(Font::MONOSPACE),
        ),
        entry.server_url.clone(),
    );
    let active_ident = match &entry.kind {
        RowKind::Active(ident) => Some(*ident),
        _ => None,
    };
    let battle_cell = auto_cell(
        AUTO_BATTLE_WIDTH, entry.auto_battle, active_ident, true, &entry.name,
    );
    let lure_cell = auto_cell(
        AUTO_LURE_WIDTH, entry.auto_lure, active_ident, false, &entry.name,
    );
    let scrapbook_cell = match entry.scrapbook_count {
        Some(count) => right_cell(
            SCRAPBOOK_COUNT_WIDTH,
            text(count.to_formatted_string(&config.num_format))
                .size(11)
                .font(Font::MONOSPACE),
        ),
        None => dash_cell(SCRAPBOOK_COUNT_WIDTH),
    };
    let crawl_cell = crawl_cell(&entry.crawling);
    let contents = row!(
        checkbox_cell,
        status_cell,
        server_cell,
        name_cell_el,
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
    let select_key = entry.key.clone();
    mouse_area(row_container)
        .on_press(Message::Overview(OverviewMessage::SetOverviewSelected {
            keys: vec![select_key],
            val: !selected,
        }))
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
    let header = subview_header(
        "Account",
        Message::Overview(OverviewMessage::ViewOverview),
    );
    let body = column![
        text("This account is no longer available").size(18),
        button(text("Back to Overview").size(12))
            .padding([5, 10])
            .style(style::toolbar_accent_button_style)
            .on_press(Message::Overview(OverviewMessage::ViewOverview)),
    ]
    .spacing(15)
    .align_x(Alignment::Center)
    .padding(40);
    column![
        header,
        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(Alignment::Center)
    ]
    .height(Length::Fill)
    .align_x(Alignment::Center)
    .into()
}

const CHECK_WIDTH: f32 = 24.0;
const STATUS_WIDTH: f32 = 32.0;
const SERVER_CODE_WIDTH: f32 = 56.0;
const ARENA_WIDTH: f32 = 58.0;
const AUTO_BATTLE_WIDTH: f32 = 56.0;
const AUTO_LURE_WIDTH: f32 = 56.0;
const SCRAPBOOK_COUNT_WIDTH: f32 = 58.0;
const CRAWLING_STATUS_WIDTH: f32 = 68.0;
const ROW_SPACING: f32 = 6.0;
const ROW_PADDING_X: u16 = 10;
const ROW_HEIGHT: f32 = 36.0;

fn remaining_minutes(time: DateTime<Local>) -> String {
    let now = Local::now();
    let secs = (time - now).num_seconds() % 60;
    let mins = (time - now).num_seconds() / 60;
    format!("{mins}:{secs:02}")
}
