use iced::{
    Alignment, Element, Length, Theme,
    alignment::Horizontal,
    widget::{
        button, checkbox, column, container, row, rule, scrollable, space,
        text,
    },
};
use iced_aw::number_input;
use iced_fonts::lucide;
use num_format::ToFormattedString;

use super::{
    account_page_message, class_cell, help_icon, muted_text,
    remaining_minutes, stat_row, style, table_action_button,
    table_header_label, tip,
};
use crate::{
    ClassImages,
    config::Config,
    message::{AccountMessage, Message},
    player::{AccountInfo, AccountStatus, WinrateState},
    server::ServerInfo,
};

fn centered_cell<'a>(
    width: f32,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(content)
        .width(Length::Fixed(width))
        .align_x(Horizontal::Center)
        .into()
}

pub fn view_scrapbook<'a>(
    server: &'a ServerInfo,
    player: &'a AccountInfo,
    config: &'a Config,
    images: &'a ClassImages,
) -> Element<'a, Message> {
    match &player.status {
        AccountStatus::LoggingIn => {
            return account_page_message("Logging in...", false);
        }
        AccountStatus::Idle | AccountStatus::Busy(_) => {}
        AccountStatus::FatalError(err) => {
            return account_page_message(format!("Error: {err}"), true);
        }
        AccountStatus::LoggingInAgain => {
            return account_page_message("Logging in again...", false);
        }
    }

    let Some(si) = &player.scrapbook_info else {
        return account_page_message(
            "This account does not have a scrapbook.",
            false,
        );
    };

    let aid = player.ident;
    let mut sidebar = column!().spacing(10).width(Length::Fill);

    sidebar = sidebar.push(super::crawler_panel(server, config));
    sidebar = sidebar
        .push(rule::horizontal(1).style(style::separator_style));

    sidebar = sidebar.push(stat_row(
        "Mushrooms",
        player.mushrooms.to_string(),
    ));
    sidebar = sidebar.push(stat_row(
        "Items found",
        si.items_count.to_formatted_string(&config.num_format),
    ));
    sidebar = sidebar.push(stat_row(
        "Total attributes",
        player
            .total_attributes
            .to_formatted_string(&config.num_format),
    ));
    sidebar = sidebar.push(stat_row("Level", player.level.to_string()));
    let next_fight = match player.next_free_fight {
        Some(time) if time >= chrono::Local::now() => {
            remaining_minutes(time)
        }
        _ => "Ready".to_string(),
    };
    sidebar = sidebar.push(stat_row("Next free fight", next_fight));

    sidebar = sidebar
        .push(rule::horizontal(1).style(style::separator_style));
    sidebar = sidebar.push(muted_text("Target filters").size(11));

    let max_lvl = number_input(&si.max_level, 0..=9999, move |nv| {
        Message::Account(AccountMessage::PlayerSetMaxLvl {
            ident: aid,
            max: nv,
        })
    });
    sidebar = sidebar.push(
        row!(
            text("Max level").size(12),
            help_icon(
                "Only include targets whose level is at most this value."
            ),
            space::horizontal(),
            max_lvl,
        )
        .spacing(4)
        .align_y(Alignment::Center),
    );

    let max_attributes =
        number_input(&si.max_attributes, 0..=9_999_999, move |nv| {
            Message::Account(AccountMessage::PlayerSetMaxAttributes {
                ident: aid,
                max: nv,
            })
        });
    sidebar = sidebar.push(
        row!(
            text("Max attributes").size(12),
            help_icon(
                "Only include targets whose total attributes are at most this value."
            ),
            space::horizontal(),
            max_attributes,
        )
        .spacing(4)
        .align_y(Alignment::Center),
    );

    let min_winrate = number_input(&si.min_winrate, 0..=100u8, move |value| {
        Message::Account(AccountMessage::PlayerSetMinWinrate {
            ident: aid,
            value,
        })
    })
    .step(5);
    sidebar = sidebar.push(
        row!(
            text("Min winrate %").size(12),
            help_icon(
                "Only show and auto-attack targets with at least this winrate."
            ),
            space::horizontal(),
            min_winrate,
        )
        .spacing(4)
        .align_y(Alignment::Center),
    );

    sidebar = sidebar
        .push(rule::horizontal(1).style(style::separator_style));
    sidebar = sidebar.push(
        row!(
            checkbox(si.auto_battle)
                .label("Auto-battle")
                .on_toggle(|state| {
                    Message::Account(AccountMessage::AutoBattle {
                        ident: player.ident,
                        state,
                    })
                }),
            help_icon(
                "Automatically attacks a fresh target from the list when your arena fight is ready."
            ),
        )
        .spacing(4)
        .align_y(Alignment::Center),
    );
    sidebar = sidebar.push(tip(
        button(text("Copy optimal battle order").size(12))
            .padding([5, 10])
            .style(style::toolbar_button_style)
            .on_press(Message::Account(AccountMessage::CopyBattleOrder {
                ident: player.ident,
            })),
        "Copy the ranked list of scrapbook targets to the clipboard.",
    ));

    if !si.attack_log.is_empty() {
        sidebar = sidebar
            .push(rule::horizontal(1).style(style::separator_style));
        sidebar = sidebar.push(muted_text("Recent attacks").size(11));
        let mut log = column!().spacing(3).width(Length::Fill);
        for (time, target, won) in si.attack_log.iter().rev() {
            let (icon, tone) = if *won {
                (
                    lucide::check().size(12.0).style(|theme: &Theme| {
                        text::Style {
                            color: Some(
                                theme.extended_palette().success.base.color,
                            ),
                        }
                    }),
                    format!(" (+{})", target.missing),
                )
            } else {
                (
                    lucide::x().size(12.0).style(|theme: &Theme| {
                        text::Style {
                            color: Some(
                                theme.extended_palette().danger.base.color,
                            ),
                        }
                    }),
                    String::new(),
                )
            };
            log = log.push(
                row!(
                    icon,
                    text(format!("{}{tone}", target.info.name)).size(12),
                    space::horizontal(),
                    muted_text(time.time().format("%H:%M").to_string())
                        .size(11),
                )
                .spacing(6)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            );
        }
        sidebar =
            sidebar.push(scrollable(log).height(Length::Fixed(130.0)));
    }

    let sidebar = container(sidebar)
        .width(Length::Fixed(220.0))
        .height(Length::Fill)
        .align_y(Alignment::Start);

    let table: Element<'a, Message> = if si.best.is_empty() {
        container(muted_text("No targets match the current filters.").size(12))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Horizontal::Center)
            .align_y(Alignment::Center)
            .style(style::card_style)
            .into()
    } else {
        let header = container(
            row!(
                centered_cell(40.0, table_header_label("")),
                centered_cell(
                    38.0,
                    tip(table_header_label("Class"), "Character class"),
                ),
                centered_cell(
                    54.0,
                    tip(
                        table_header_label("Missing"),
                        "Scrapbook items this target is missing",
                    ),
                ),
                centered_cell(
                    48.0,
                    tip(table_header_label("Level"), "Character level"),
                ),
                centered_cell(
                    78.0,
                    tip(
                        table_header_label("Attributes"),
                        "Total attributes of the target",
                    ),
                ),
                centered_cell(
                    60.0,
                    tip(
                        table_header_label("Winrate"),
                        format!(
                            "Estimated chance to win an arena fight over {} simulated fights.",
                            config
                                .simulation_iterations
                                .to_formatted_string(&config.num_format)
                        ),
                    ),
                ),
                container(tip(
                    table_header_label("Name"),
                    "Character name",
                ))
                .width(Length::Fill),
            )
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .padding([8, 10])
        .style(style::table_header_style)
        .width(Length::Fill);

        let mut body = column!().width(Length::Fill);
        for (index, target) in si.best.iter().enumerate() {
            if index > 0 {
                body = body
                    .push(rule::horizontal(1).style(style::separator_style));
            }
            let attack = tip(
                table_action_button(
                    lucide::sword().size(14.0),
                    Message::Account(AccountMessage::PlayerAttack {
                        ident: player.ident,
                        target: target.to_owned(),
                    }),
                ),
                "Attack",
            );
            let attributes = target
                .info
                .stats
                .map(|value| value.to_formatted_string(&config.num_format))
                .unwrap_or_else(|| "???".to_string());
            let winrate_cell: Element<'a, Message> =
                match si.winrates.get(&target.info.uid) {
                    Some(WinrateState::Ready(value)) => centered_cell(
                        60.0,
                        tip(
                            text(format!("{value}%")).size(12),
                            format!(
                                "Estimated winrate: {value}% over {} simulated fights.",
                                config
                                    .simulation_iterations
                                    .to_formatted_string(&config.num_format)
                            ),
                        ),
                    ),
                    Some(WinrateState::Pending) => centered_cell(
                        60.0,
                        tip(
                            lucide::loader_circle().size(13.0).style(
                                |theme: &Theme| text::Style {
                                    color: Some(
                                        theme
                                            .extended_palette()
                                            .primary
                                            .base
                                            .color
                                    ),
                                }
                            ),
                            "Simulating fights...",
                        ),
                    ),
                    None => {
                        let hint = if target.info.fighter.is_none() {
                            "Target combat data is not available yet."
                        } else {
                            "Winrate not simulated yet."
                        };
                        centered_cell(
                            60.0,
                            tip(muted_text("—").size(12), hint),
                        )
                    }
                };
            body = body.push(
                container(
                    row!(
                        centered_cell(40.0, attack),
                        class_cell(target.info.class, images, 38.0),
                        centered_cell(
                            54.0,
                            text(target.missing.to_string()).size(12),
                        ),
                        centered_cell(
                            48.0,
                            text(target.info.level.to_string()).size(12),
                        ),
                        centered_cell(78.0, text(attributes).size(12)),
                        winrate_cell,
                        container(text(&target.info.name).size(12))
                            .width(Length::Fill),
                    )
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
                )
                .padding([6, 10])
                .width(Length::Fill)
                .style(style::row_style(index % 2 == 1, false, false)),
            );
        }

        container(
            column![
                header,
                rule::horizontal(1).style(style::separator_style),
                scrollable(body)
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

    row!(sidebar, table)
        .spacing(16)
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
}
