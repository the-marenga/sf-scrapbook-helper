use iced::widget::{
    button, checkbox, column, container, row, rule, scrollable, space, text,
};
use iced::{Alignment, Element, Length};
use iced_aw::number_input;
use iced_fonts::lucide;

use super::{
    account_page_message, checkbox_help_row, class_cell, control_row,
    empty_card, fixed_cell, header_tip, muted_text, scrollable_card, stat_row,
    style, table_action_button, table_header, table_header_label, tip,
};
use crate::ClassImages;
use crate::app::Message;
use crate::features::account::AccountMessage;
use crate::model::player::{AccountInfo, AccountStatus, LureTarget};
use crate::model::server::ServerInfo;
use crate::persist::config::Config;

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
            "Underworld is not unlocked for this account.", false,
        );
    };

    let aid = player.ident;
    let souls = info.underworld.souls_current;
    let souls_limit = info.underworld.souls_limit;
    let avg_level = info
        .underworld
        .units
        .as_array()
        .iter()
        .map(|unit| unit.level as u64)
        .sum::<u64>() as f32
        / 3.0;
    let mut sidebar = column!(
        crate::features::crawling::crawler_panel(server, config),
        rule::horizontal(1).style(style::separator_style),
        stat_row("Lured today", format!("{}/5", info.underworld.lured_today),),
        stat_row(
            "Souls filled",
            format!(
                "{:.0}%",
                (souls as f32 / souls_limit.max(1) as f32) * 100.0
            ),
        ),
        stat_row("Avg unit level", format!("{avg_level:.0}")),
        rule::horizontal(1).style(style::separator_style),
        muted_text("Lure filter").size(11),
    )
    .spacing(10)
    .width(Length::Fill);

    let max_lvl = number_input(&info.max_level, 0..=9999, move |lvl| {
        Message::Account(AccountMessage::PlayerSetMaxUndergroundLvl {
            ident: aid,
            lvl,
        })
    });
    sidebar = sidebar.push(control_row(
        "Max level",
        "Only include lure targets whose level is at most this value.",
        max_lvl,
    ));

    sidebar = sidebar.push(rule::horizontal(1).style(style::separator_style));
    sidebar = sidebar.push(checkbox_help_row(
        checkbox(info.auto_lure)
            .label("Auto-lure")
            .on_toggle(|state| {
                Message::Account(AccountMessage::AutoLure {
                    ident: player.ident,
                    state,
                })
            }),
        "Automatically lures a fresh target from the list while daily lures \
         remain.",
    ));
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
        sidebar =
            sidebar.push(rule::horizontal(1).style(style::separator_style));
        sidebar = sidebar.push(muted_text("Recent lures").size(11));
        let mut log = column!().spacing(3).width(Length::Fill);
        for (time, target, won) in info.attack_log.iter().rev() {
            let icon = if *won {
                lucide::check().size(12.0).style(style::success_text_style)
            } else {
                lucide::x().size(12.0).style(style::danger_text_style)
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
        sidebar = sidebar.push(scrollable(log).height(Length::Fixed(130.0)));
    }

    let sidebar = container(sidebar)
        .width(Length::Fixed(220.0))
        .height(Length::Fill)
        .align_y(Alignment::Start);

    let lure_limit_reached = info.underworld.lured_today >= 5;
    let table: Element<'a, Message> = if info.best.is_empty() {
        empty_card(muted_text("No lure targets yet.").size(12))
    } else {
        let header = table_header(
            row!(
                fixed_cell(44.0, table_header_label("")),
                fixed_cell(44.0, header_tip("Class", "Character class")),
                fixed_cell(52.0, header_tip("Level", "Character level")),
                fixed_cell(
                    56.0,
                    header_tip(
                        "Items", "Equipment items carried by the target",
                    ),
                ),
                container(header_tip("Name", "Character name"))
                    .width(Length::Fill),
            )
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        );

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
                        fixed_cell(44.0, lure),
                        class_cell(target.class, images, 44.0),
                        fixed_cell(
                            52.0,
                            text(target.level.to_string()).size(12),
                        ),
                        fixed_cell(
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
                .style(style::row_style(
                    index % 2 == 1,
                    false,
                    false,
                )),
            );
        }

        scrollable_card(header, body)
    };

    row!(sidebar, table)
        .spacing(16)
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
}
