use iced::Task;
use log::warn;

use crate::app::{App, Message};
use crate::model::server::CrawlingStatus;
use crate::persist::backup::restore_backup;
use crate::runtime::Command;
use crate::runtime::crawler::CrawlCommand;
use crate::{
    AccountStatus, CrawlJobState, CrawlView, CrawlingOrder, PER_PAGE, ServerID,
};

#[derive(Debug, Clone)]
pub enum CrawlingMessage {
    CrawlerSetMinMax {
        server: ServerID,
        min: u32,
        max: u32,
    },
    CrawlerSetOnlyInGuild {
        server: ServerID,
        only_in_guild: bool,
    },
    OrderChange {
        server: ServerID,
        new: CrawlingOrder,
    },
    ClearHof(ServerID),
    SaveHoF(ServerID),
    BackupRes {
        server: ServerID,
        error: Option<String>,
    },
    ResetCrawling {
        server: ServerID,
        status: Box<CrawlJobState>,
    },
    Progress {
        server: ServerID,
        view: CrawlView,
    },
    CrawlFailed {
        server: ServerID,
        error: String,
    },
}

impl App {
    pub(crate) fn handle_crawling(
        &mut self,
        message: CrawlingMessage,
    ) -> Task<Message> {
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
                        let mut job = restore_backup(None, tp).await;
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
}

// --- View ---------------------------------------------------------------

use iced::alignment::Horizontal;
use iced::widget::{
    checkbox, column, container, pick_list, row, rule, space, text,
};
use iced::{Alignment, Element, Length};
use iced_aw::number_input;
use iced_fonts::lucide;
use num_format::ToFormattedString;

use crate::features::account::AccountMessage;
use crate::get_server_code;
use crate::model::server::ServerInfo;
use crate::persist::config::Config;
use crate::ui::style;
use crate::ui::widgets::*;

pub(crate) fn crawler_panel<'a>(
    server: &'a ServerInfo,
    config: &'a Config,
) -> Element<'a, Message> {
    let status: Element<'a, Message> = match &server.crawling {
        CrawlingStatus::Waiting => status_row(
            lucide::hourglass()
                .size(13.0)
                .style(style::muted_text_style),
            muted_text(crate::t!("crawling-waiting")).size(12),
        ),
        CrawlingStatus::Restoring => status_row(
            lucide::refresh_cw()
                .size(13.0)
                .style(style::muted_text_style),
            muted_text(crate::t!("crawling-restoring")).size(12),
        ),
        CrawlingStatus::CrawlingFailed(error) => tip(
            status_row(
                lucide::triangle_alert()
                    .size(13.0)
                    .style(style::danger_text_style),
                text(crate::t!("crawling-failed"))
                    .size(12)
                    .style(style::danger_text_style),
            ),
            error.clone(),
        ),
        CrawlingStatus::Crawling { view } => {
            let remaining = view.remaining;
            let crawled = view.crawled;
            let total = crawled + remaining;
            if remaining == 0 {
                status_row(
                    lucide::circle_check()
                        .size(13.0)
                        .style(style::success_text_style),
                    muted_text(crate::t!(
                        "crawling-complete",
                        crawled =
                            crawled.to_formatted_string(&config.num_format)
                    ))
                    .size(12),
                )
            } else {
                status_row(
                    lucide::loader_circle()
                        .size(13.0)
                        .style(style::primary_text_style),
                    text(crate::t!(
                        "crawling-fetched",
                        crawled =
                            crawled.to_formatted_string(&config.num_format),
                        total = total.to_formatted_string(&config.num_format)
                    ))
                    .size(12),
                )
            }
        }
    };

    let gear = tip(
        icon_button(
            lucide::settings().size(14.0),
            Message::Account(AccountMessage::SetCrawlerSettings { open: true }),
        ),
        crate::t!("crawling-settings-tooltip"),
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
            panel = panel.push(crawl_progress(total, view.crawled));
        }
    }

    panel.into()
}

pub(crate) fn crawler_modal_content<'a>(
    server: &'a ServerInfo,
    config: &'a Config,
) -> Element<'a, Message> {
    let sid = server.ident.id;
    let header = modal_header(
        row!(
            text(crate::t!("crawling-settings-title")).size(14),
            space::horizontal(),
            muted_text(get_server_code(&server.ident.url)).size(12),
        )
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    );

    let form_row = |label: String,
                    hint: String,
                    control: Element<'a, Message>|
     -> Element<'a, Message> {
        setting_row(
            label,
            hint,
            6.0,
            container(control)
                .width(Length::Fixed(190.0))
                .align_x(Horizontal::Right),
        )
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
                    muted_text(crate::t!("crawling-progress")).size(12),
                    space::horizontal(),
                    text(crate::t!(
                        "crawling-progress-value",
                        crawled =
                            crawled.to_formatted_string(&config.num_format),
                        total = total.to_formatted_string(&config.num_format),
                        percent = percent,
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
                progress_block =
                    progress_block.push(crawl_progress(total, crawled));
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
            body_col = body_col.push(form_row(
                crate::t!("crawling-order-label"),
                crate::t!("crawling-order-hint"),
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
            body_col = body_col.push(form_row(
                crate::t!("crawling-min-level-label"),
                crate::t!("crawling-min-level-hint"),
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
            body_col = body_col.push(form_row(
                crate::t!("crawling-max-level-label"),
                crate::t!("crawling-max-level-hint"),
                max_input.into(),
            ));

            body_col = body_col.push(checkbox_help_row(
                checkbox(view.only_in_guild)
                    .label(crate::t!("crawling-only-guild-label"))
                    .on_toggle(move |only_in_guild| {
                        Message::Crawling(
                            CrawlingMessage::CrawlerSetOnlyInGuild {
                                server: sid,
                                only_in_guild,
                            },
                        )
                    }),
                crate::t!("crawling-only-guild-hint"),
            ));

            footer_actions.push(tip(
                modal_button(
                    crate::t!("crawling-clear-hof"),
                    style::toolbar_danger_button_style,
                    Message::Crawling(CrawlingMessage::ClearHof(sid)),
                ),
                crate::t!("crawling-clear-hof-hint"),
            ));
            footer_actions.push(tip(
                modal_button(
                    crate::t!("crawling-save-hof"),
                    style::toolbar_button_style,
                    Message::Crawling(CrawlingMessage::SaveHoF(sid)),
                ),
                crate::t!("crawling-save-hof-hint"),
            ));
        }
        CrawlingStatus::Waiting => {
            body_col = body_col
                .push(muted_text(crate::t!("crawling-waiting-data")).size(12));
        }
        CrawlingStatus::Restoring => {
            body_col = body_col.push(status_row(
                lucide::refresh_cw().size(13.0),
                muted_text(crate::t!("crawling-restoring")).size(12),
            ));
        }
        CrawlingStatus::CrawlingFailed(error) => {
            body_col = body_col.push(
                column!(
                    status_row(
                        lucide::triangle_alert()
                            .size(13.0)
                            .style(style::danger_text_style),
                        text(crate::t!("crawling-failed")).size(12),
                    ),
                    muted_text(error.clone()).size(11),
                )
                .spacing(4),
            );
        }
    }

    let done =
        done_button(Message::Account(AccountMessage::SetCrawlerSettings {
            open: false,
        }));
    let mut footer_row = row!().spacing(8).align_y(Alignment::Center);
    for action in footer_actions {
        footer_row = footer_row.push(action);
    }
    footer_row = footer_row.push(space::horizontal()).push(done);
    let footer = modal_footer(footer_row.width(Length::Fill));

    modal_card(
        460.0,
        vec![
            header,
            container(body_col)
                .padding([12, 14])
                .width(Length::Fill)
                .into(),
            footer,
        ],
    )
}
