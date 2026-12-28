use iced::widget::{
    button, checkbox, column, container, row, rule, scrollable, space, text,
};
use iced::{Alignment, Element, Length};
use iced_aw::number_input;
use iced_fonts::lucide;
use num_format::ToFormattedString;

use super::{
    account_page_message, checkbox_help_row, class_cell, control_row,
    empty_card, fixed_cell, header_tip, muted_text, primary_action_button,
    scrollable_card, stat_row, style, table_header, table_header_label, tip,
};
use crate::ClassImages;
use crate::app::Message;
use crate::features::account::AccountMessage;
use crate::model::player::{AccountInfo, AccountStatus, WinrateState};
use crate::model::server::ServerInfo;
use crate::persist::config::Config;

pub fn view_scrapbook<'a>(
    server: &'a ServerInfo,
    player: &'a AccountInfo,
    config: &'a Config,
    images: &'a ClassImages,
    confirm_paid_attack: Option<(crate::AccountIdent, u32)>,
) -> Element<'a, Message> {
    match &player.status {
        AccountStatus::LoggingIn => {
            return account_page_message(crate::t!("common-logging-in"), false);
        }
        AccountStatus::Idle | AccountStatus::Busy(_) => {}
        AccountStatus::FatalError(err) => {
            return account_page_message(
                crate::t!("common-error", error = err),
                true,
            );
        }
        AccountStatus::LoggingInAgain => {
            return account_page_message(
                crate::t!("common-logging-in-again"),
                false,
            );
        }
    }

    let Some(si) = &player.scrapbook_info else {
        return account_page_message(crate::t!("scrapbook-missing"), false);
    };

    let aid = player.ident;
    let next_fight = match player.next_free_fight {
        Some(time) if time >= chrono::Local::now() => {
            let secs = (time - chrono::Local::now()).num_seconds() % 60;
            let mins = (time - chrono::Local::now()).num_seconds() / 60;
            format!("{mins}:{secs:02}")
        }
        _ => crate::t!("scrapbook-ready"),
    };
    let mut sidebar = column!(
        crate::features::crawling::crawler_panel(server, config),
        rule::horizontal(1).style(style::separator_style),
        stat_row(
            crate::t!("scrapbook-stat-mushrooms"),
            player.mushrooms.to_string()
        ),
        stat_row(
            crate::t!("scrapbook-stat-items"),
            si.items_count.to_formatted_string(&config.num_format),
        ),
        stat_row(
            crate::t!("scrapbook-stat-attributes"),
            player
                .total_attributes
                .to_formatted_string(&config.num_format),
        ),
        stat_row(crate::t!("scrapbook-stat-level"), player.level.to_string()),
        stat_row(crate::t!("scrapbook-stat-next-fight"), next_fight),
        rule::horizontal(1).style(style::separator_style),
        muted_text(crate::t!("scrapbook-target-filters")).size(11),
    )
    .spacing(10)
    .width(Length::Fill);

    let max_lvl = number_input(&si.max_level, 0..=9999, move |nv| {
        Message::Account(AccountMessage::PlayerSetMaxLvl {
            ident: aid,
            max: nv,
        })
    });
    sidebar = sidebar.push(control_row(
        crate::t!("scrapbook-max-level"),
        crate::t!("scrapbook-max-level-hint"),
        max_lvl,
    ));

    let max_attributes =
        number_input(&si.max_attributes, 0..=9_999_999, move |nv| {
            Message::Account(AccountMessage::PlayerSetMaxAttributes {
                ident: aid,
                max: nv,
            })
        });
    sidebar = sidebar.push(control_row(
        crate::t!("scrapbook-max-attributes"),
        crate::t!("scrapbook-max-attributes-hint"),
        max_attributes,
    ));

    let min_winrate = number_input(&si.min_winrate, 0..=100u8, move |value| {
        Message::Account(AccountMessage::PlayerSetMinWinrate {
            ident: aid,
            value,
        })
    })
    .step(5);
    sidebar = sidebar.push(control_row(
        crate::t!("scrapbook-min-winrate"),
        crate::t!("scrapbook-min-winrate-hint"),
        min_winrate,
    ));

    sidebar = sidebar.push(rule::horizontal(1).style(style::separator_style));
    sidebar = sidebar.push(checkbox_help_row(
        checkbox(si.auto_battle)
            .label(crate::t!("scrapbook-auto-battle"))
            .on_toggle(|state| {
                Message::Account(AccountMessage::AutoBattle {
                    ident: player.ident,
                    state,
                })
            }),
        crate::t!("scrapbook-auto-battle-hint"),
    ));
    sidebar = sidebar.push(tip(
        button(text(crate::t!("scrapbook-copy-battle-order")).size(12))
            .padding([5, 10])
            .style(style::toolbar_button_style)
            .on_press(Message::Account(AccountMessage::CopyBattleOrder {
                ident: player.ident,
            })),
        crate::t!("scrapbook-copy-battle-order-hint"),
    ));

    if !si.attack_log.is_empty() {
        sidebar =
            sidebar.push(rule::horizontal(1).style(style::separator_style));
        sidebar = sidebar
            .push(muted_text(crate::t!("scrapbook-recent-attacks")).size(11));
        let mut log = column!().spacing(3).width(Length::Fill);
        for (time, target, won) in si.attack_log.iter().rev() {
            let (icon, tone) = if *won {
                (
                    lucide::check().size(12.0).style(style::success_text_style),
                    crate::t!(
                        "scrapbook-attack-gain",
                        missing = target.missing
                    ),
                )
            } else {
                (
                    lucide::x().size(12.0).style(style::danger_text_style),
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
        sidebar = sidebar.push(scrollable(log).height(Length::Fixed(130.0)));
    }

    let sidebar = container(sidebar)
        .width(Length::Fixed(220.0))
        .height(Length::Fill)
        .align_y(Alignment::Start);

    let table: Element<'a, Message> = if si.best.is_empty() {
        empty_card(muted_text(crate::t!("scrapbook-no-targets")).size(12))
    } else {
        let header = table_header(
            row!(
                fixed_cell(40.0, table_header_label("")),
                fixed_cell(
                    38.0,
                    header_tip(
                        crate::t!("table-col-class"),
                        crate::t!("table-col-class-hint"),
                    ),
                ),
                fixed_cell(
                    54.0,
                    header_tip(
                        crate::t!("scrapbook-col-missing"),
                        crate::t!("scrapbook-col-missing-hint"),
                    ),
                ),
                fixed_cell(
                    48.0,
                    header_tip(
                        crate::t!("table-col-level"),
                        crate::t!("table-col-level-hint"),
                    ),
                ),
                fixed_cell(
                    78.0,
                    header_tip(
                        crate::t!("scrapbook-col-attributes"),
                        crate::t!("scrapbook-col-attributes-hint"),
                    ),
                ),
                fixed_cell(
                    72.0,
                    header_tip(
                        crate::t!("scrapbook-col-winrate"),
                        crate::t!(
                            "scrapbook-col-winrate-hint",
                            count = config
                                .simulation_iterations
                                .to_formatted_string(&config.num_format)
                        ),
                    ),
                ),
                container(header_tip(
                    crate::t!("table-col-name"),
                    crate::t!("table-col-name-hint"),
                ))
                .width(Length::Fill),
            )
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        );

        let mut body = column!().width(Length::Fill);
        for (index, target) in si.best.iter().enumerate() {
            if index > 0 {
                body = body
                    .push(rule::horizontal(1).style(style::separator_style));
            }
            let attack_message =
                Message::Account(AccountMessage::PlayerAttack {
                    ident: player.ident,
                    target: target.to_owned(),
                });
            let confirming = player.attack_costs_mushroom()
                && confirm_paid_attack == Some((player.ident, target.info.uid));
            let attack = if confirming {
                tip(
                    button(
                        row!(lucide::sword().size(14.0), text("?").size(12),)
                            .spacing(2)
                            .align_y(Alignment::Center),
                    )
                    .padding([4, 7])
                    .style(button::danger)
                    .on_press(attack_message),
                    crate::t!("scrapbook-attack-confirm"),
                )
            } else {
                tip(
                    primary_action_button(
                        lucide::sword().size(14.0),
                        attack_message,
                    ),
                    crate::t!("scrapbook-attack"),
                )
            };
            let attributes = target
                .info
                .stats
                .map(|value| value.to_formatted_string(&config.num_format))
                .unwrap_or_else(|| "???".to_string());
            let winrate_cell: Element<'a, Message> =
                match si.winrates.get(&target.info.uid) {
                    Some(WinrateState::Ready(value)) => fixed_cell(
                        72.0,
                        tip(
                            text(format!("{value}%")).size(12),
                            crate::t!(
                                "scrapbook-winrate-tooltip",
                                value = value,
                                count = config
                                    .simulation_iterations
                                    .to_formatted_string(&config.num_format)
                            ),
                        ),
                    ),
                    Some(WinrateState::Pending) => fixed_cell(
                        72.0,
                        tip(
                            lucide::loader_circle()
                                .size(13.0)
                                .style(style::primary_text_style),
                            crate::t!("scrapbook-simulating"),
                        ),
                    ),
                    None => {
                        let hint = if target.info.fighter.is_none() {
                            crate::t!("scrapbook-no-combat-data")
                        } else {
                            crate::t!("scrapbook-winrate-pending")
                        };
                        fixed_cell(72.0, tip(muted_text("—").size(12), hint))
                    }
                };
            body = body.push(
                container(
                    row!(
                        fixed_cell(40.0, attack),
                        class_cell(target.info.class, images, 38.0),
                        fixed_cell(
                            54.0,
                            text(target.missing.to_string()).size(12),
                        ),
                        fixed_cell(
                            48.0,
                            text(target.info.level.to_string()).size(12),
                        ),
                        fixed_cell(78.0, text(attributes).size(12)),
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
