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

use super::{
    account_page_message, class_cell, help_icon, muted_text, stat_row, style,
    table_action_button, table_header_label, tip,
};
use crate::{
    ClassImages,
    config::Config,
    message::{AccountMessage, Message},
    player::{AccountInfo, AccountStatus, LureTarget},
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

pub fn view_underworld<'a>(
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

    let Some(info) = &player.underworld_info else {
        return account_page_message(
            "Underworld is not unlocked for this account.",
            false,
        );
    };

    let aid = player.ident;
    let mut sidebar = column!().spacing(10).width(Length::Fill);

    sidebar = sidebar.push(super::crawler_panel(server, config));
    sidebar = sidebar
        .push(rule::horizontal(1).style(style::separator_style));

    sidebar = sidebar.push(stat_row(
        "Lured today",
        format!("{}/5", info.underworld.lured_today),
    ));
    let souls = info.underworld.souls_current;
    let souls_limit = info.underworld.souls_limit;
    sidebar = sidebar.push(stat_row(
        "Souls filled",
        format!(
            "{:.0}%",
            (souls as f32 / souls_limit.max(1) as f32) * 100.0
        ),
    ));
    let avg_level = info
        .underworld
        .units
        .as_array()
        .iter()
        .map(|unit| unit.level as u64)
        .sum::<u64>() as f32
        / 3.0;
    sidebar = sidebar.push(stat_row(
        "Avg unit level",
        format!("{avg_level:.0}"),
    ));

    sidebar = sidebar
        .push(rule::horizontal(1).style(style::separator_style));
    sidebar = sidebar.push(muted_text("Lure filter").size(11));
    let max_lvl = number_input(&info.max_level, 0..=9999, move |lvl| {
        Message::Account(AccountMessage::PlayerSetMaxUndergroundLvl {
            ident: aid,
            lvl,
        })
    });
    sidebar = sidebar.push(
        row!(
            text("Max level").size(12),
            help_icon(
                "Only include lure targets whose level is at most this value."
            ),
            space::horizontal(),
            max_lvl,
        )
        .spacing(4)
        .align_y(Alignment::Center),
    );

    sidebar = sidebar
        .push(rule::horizontal(1).style(style::separator_style));
    sidebar = sidebar.push(
        row!(
            checkbox(info.auto_lure)
                .label("Auto-lure")
                .on_toggle(|state| {
                    Message::Account(AccountMessage::AutoLure {
                        ident: player.ident,
                        state,
                    })
                }),
            help_icon(
                "Automatically lures a fresh target from the list while daily lures remain."
            ),
        )
        .spacing(4)
        .align_y(Alignment::Center),
    );
    sidebar = sidebar.push(tip(
        button(text("Copy best lures").size(12))
            .padding([5, 10])
            .style(style::toolbar_button_style)
            .on_press(Message::Account(AccountMessage::CopyBestLures {
                ident: player.ident,
            })),
        "Copy the ranked list of lure targets to the clipboard.",
    ));

    if !info.attack_log.is_empty() {
        sidebar = sidebar
            .push(rule::horizontal(1).style(style::separator_style));
        sidebar = sidebar.push(muted_text("Recent lures").size(11));
        let mut log = column!().spacing(3).width(Length::Fill);
        for (time, target, won) in info.attack_log.iter().rev() {
            let icon = if *won {
                lucide::check().size(12.0).style(|theme: &Theme| {
                    text::Style {
                        color: Some(
                            theme.extended_palette().success.base.color,
                        ),
                    }
                })
            } else {
                lucide::x().size(12.0).style(|theme: &Theme| {
                    text::Style {
                        color: Some(
                            theme.extended_palette().danger.base.color,
                        ),
                    }
                })
            };
            log = log.push(
                row!(
                    icon,
                    text(target.as_str()).size(12),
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

    let lure_limit_reached = info.underworld.lured_today >= 5;
    let table: Element<'a, Message> = if info.best.is_empty() {
        container(muted_text("No lure targets yet.").size(12))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Horizontal::Center)
            .align_y(Alignment::Center)
            .style(style::card_style)
            .into()
    } else {
        let header = container(
            row!(
                centered_cell(44.0, table_header_label("")),
                centered_cell(
                    44.0,
                    tip(table_header_label("Class"), "Character class"),
                ),
                centered_cell(
                    52.0,
                    tip(table_header_label("Level"), "Character level"),
                ),
                centered_cell(
                    56.0,
                    tip(
                        table_header_label("Items"),
                        "Equipment items carried by the target",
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
        for (index, target) in info.best.iter().enumerate() {
            if index > 0 {
                body = body
                    .push(rule::horizontal(1).style(style::separator_style));
            }
            let lure_icon = lucide::ghost().size(14.0);
            let lure = if lure_limit_reached {
                tip(
                    button(lure_icon)
                        .padding([4, 7])
                        .style(style::table_action_button_style),
                    "Daily lure limit reached",
                )
            } else {
                tip(
                    table_action_button(
                        lure_icon,
                        Message::Account(AccountMessage::PlayerLure {
                            ident: player.ident,
                            target: LureTarget {
                                uid: target.uid,
                                name: target.name.clone(),
                            },
                        }),
                    ),
                    "Lure",
                )
            };
            body = body.push(
                container(
                    row!(
                        centered_cell(44.0, lure),
                        class_cell(target.class, images, 44.0),
                        centered_cell(
                            52.0,
                            text(target.level.to_string()).size(12),
                        ),
                        centered_cell(
                            56.0,
                            text(target.equipment.len().to_string()).size(12),
                        ),
                        container(text(&target.name).size(12))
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
