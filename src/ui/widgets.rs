use crate::ui::style;
use chrono::{DateTime, Local};
use iced::{
    Alignment, Element, Length, Theme,
    alignment::Horizontal,
    widget::{
        self, Image, button, checkbox, column, container, progress_bar, row,
        rule, space, text, tooltip,
    },
};
use iced_fonts::lucide;

use crate::{
    ClassImages,
    app::Message,
    features::overview::{OverviewMessage, RowKey, RowStatusKind},
};

pub(crate) type ButtonStyle = fn(&Theme, button::Status) -> button::Style;
pub(crate) fn active_toolbar_button_style(active: bool) -> ButtonStyle {
    if active {
        style::toolbar_active_button_style
    } else {
        style::toolbar_button_style
    }
}

pub(crate) fn modal_button<'a>(
    label: impl Into<String>,
    button_style: ButtonStyle,
    message: Message,
) -> Element<'a, Message> {
    button(text(label.into()).size(12))
        .padding([4, 10])
        .style(button_style)
        .on_press(message)
        .into()
}

pub(crate) fn toolbar_action<'a>(
    icon: impl Into<Element<'a, Message>>,
    label: impl Into<Element<'a, Message>>,
    button_style: ButtonStyle,
    message: Option<Message>,
) -> Element<'a, Message> {
    let icon: Element<'a, Message> = icon.into();
    let label: Element<'a, Message> = label.into();
    let button =
        button(row!(icon, label).spacing(4).align_y(Alignment::Center))
            .padding([4, 8])
            .style(button_style);
    match message {
        Some(message) => button.on_press(message).into(),
        None => button.into(),
    }
}

pub(crate) fn done_button(message: Message) -> Element<'static, Message> {
    modal_primary_button("Done", true, message)
}

pub(crate) fn checkbox_help_row<'a>(
    input: impl Into<Element<'a, Message>>,
    hint: &'static str,
) -> Element<'a, Message> {
    let input: Element<'a, Message> = input.into();
    row!(input, help_icon(hint))
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
}

pub(crate) fn option_row<'a>(
    input: impl Into<Element<'a, Message>>,
    hint: &'static str,
) -> Element<'a, Message> {
    container(checkbox_help_row(input, hint))
        .padding([10, 14])
        .width(Length::Fill)
        .into()
}

pub(crate) fn setting_row<'a>(
    label: &'static str,
    hint: &'static str,
    spacing: f32,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row!(
        text(label).size(12),
        help_icon(hint),
        space::horizontal(),
        control.into(),
    )
    .spacing(spacing)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

pub(crate) fn control_row<'a>(
    label: &'static str,
    hint: &'static str,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row!(
        text(label).size(12),
        help_icon(hint),
        space::horizontal(),
        control.into(),
    )
    .spacing(4)
    .align_y(Alignment::Center)
    .into()
}

pub(crate) fn empty_card<'a>(
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(content)
        .style(style::card_style)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Horizontal::Center)
        .align_y(Alignment::Center)
        .into()
}

pub(crate) fn table_header<'a>(
    contents: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(contents.into())
        .padding([8, 10])
        .style(style::table_header_style)
        .width(Length::Fill)
        .into()
}

pub(crate) fn scrollable_card<'a>(
    header: Element<'a, Message>,
    body: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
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
}

pub(crate) fn crawl_progress<'a>(
    total: usize,
    crawled: usize,
) -> Element<'a, Message> {
    container(
        progress_bar(0.0..=total as f32, crawled as f32)
            .girth(Length::Fixed(8.0)),
    )
    .width(Length::Fill)
    .into()
}

pub(crate) fn status_row<'a>(
    icon: impl Into<Element<'a, Message>>,
    label: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let icon: Element<'a, Message> = icon.into();
    let label: Element<'a, Message> = label.into();
    row!(icon, label)
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
}

pub(crate) fn loader_row(
    text_content: impl Into<String>,
) -> Element<'static, Message> {
    row!(
        lucide::loader().size(14.0),
        muted_text(text_content).size(12),
    )
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

pub(crate) fn error_row(
    message: impl Into<String>,
) -> Element<'static, Message> {
    row!(
        lucide::triangle_alert()
            .size(14.0)
            .style(style::danger_text_style),
        text(message.into())
            .size(11)
            .style(style::danger_text_style),
    )
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

pub(crate) fn modal_footer<'a>(
    contents: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(contents.into())
        .padding([10, 14])
        .width(Length::Fill)
        .into()
}

pub(crate) fn modal_header<'a>(
    contents: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(contents.into())
        .padding([10, 14])
        .style(style::table_header_style)
        .width(Length::Fill)
        .into()
}

pub(crate) fn modal_card<'a>(
    width: f32,
    sections: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut col = column!().width(Length::Fill);
    for (index, section) in sections.into_iter().enumerate() {
        if index > 0 {
            col = col.push(rule::horizontal(1).style(style::separator_style));
        }
        col = col.push(section);
    }
    container(
        container(col)
            .style(style::modal_card_style)
            .width(Length::Fixed(width)),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .align_x(Horizontal::Center)
    .align_y(Alignment::Center)
    .padding(20)
    .style(style::modal_scrim_style)
    .into()
}

pub(crate) fn tip<'a>(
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

pub(crate) fn table_action_button<'a>(
    icon: impl Into<Element<'a, Message>>,
    message: Message,
) -> Element<'a, Message> {
    button(icon)
        .padding([4, 7])
        .style(style::table_action_button_style)
        .on_press(message)
        .into()
}

pub(crate) fn class_name(
    class: sf_api::gamestate::character::Class,
) -> &'static str {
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

pub(crate) fn class_cell<'a>(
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
                .style(style::muted_text_style)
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

pub(crate) fn account_page_message(
    message: impl Into<String>,
    error: bool,
) -> Element<'static, Message> {
    let message = message.into();
    let content: Element<'static, Message> = if error {
        row!(
            lucide::triangle_alert()
                .size(16.0)
                .style(style::danger_text_style),
            text(message).size(13).style(style::danger_text_style),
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

pub(crate) fn stat_row<'a>(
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

pub(crate) fn help_icon(hint: &'static str) -> Element<'static, Message> {
    tip(
        container(
            lucide::circle_help()
                .size(13.0)
                .style(style::muted_text_style),
        )
        .padding([0, 2]),
        hint,
    )
}

pub(crate) fn muted_text<'a>(content: impl Into<String>) -> text::Text<'a> {
    text(content.into()).style(style::muted_text_style)
}

pub(crate) fn table_header_label(
    label: &'static str,
) -> Element<'static, Message> {
    text(label).size(12).style(style::muted_text_style).into()
}

pub(crate) fn header_tip<'a>(
    label: &'static str,
    hint: impl Into<String>,
) -> Element<'a, Message> {
    tip(table_header_label(label), hint)
}

pub(crate) fn header_label(label: &'static str) -> Element<'static, Message> {
    text(label).size(10).style(style::muted_text_style).into()
}

pub(crate) fn fixed_cell<'a>(
    width: f32,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(content)
        .width(Length::Fixed(width))
        .align_x(Horizontal::Center)
        .into()
}

pub(crate) fn right_cell<'a>(
    width: f32,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(content)
        .width(Length::Fixed(width))
        .align_x(Horizontal::Right)
        .into()
}

pub(crate) fn name_cell<'a>(
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(content)
        .width(Length::Fill)
        .align_x(Horizontal::Left)
        .into()
}

pub(crate) fn dash_cell(width: f32) -> Element<'static, Message> {
    fixed_cell(width, muted_text("—").size(12))
}

pub(crate) fn select_checkbox<'a>(
    selected: bool,
    keys: Vec<RowKey>,
) -> Element<'a, Message> {
    checkbox(selected)
        .size(14)
        .on_toggle(move |val| {
            Message::Overview(OverviewMessage::SetOverviewSelected {
                keys: keys.clone(),
                val,
            })
        })
        .into()
}

pub(crate) fn modal_or_divider<'a>() -> Element<'a, Message> {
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

pub(crate) fn modal_primary_button<'a>(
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

pub(crate) fn icon_button<'a>(
    icon: impl Into<Element<'a, Message>>,
    message: Message,
) -> Element<'a, Message> {
    button(icon)
        .padding([3, 4])
        .style(style::ghost_button_style)
        .on_press(message)
        .into()
}

pub(crate) fn badge_tone_color(
    theme: &Theme,
    tone: style::BadgeTone,
) -> iced::Color {
    let palette = theme.extended_palette();
    match tone {
        style::BadgeTone::Success => palette.success.base.color,
        style::BadgeTone::Primary => palette.primary.base.color,
        style::BadgeTone::Warning => palette.warning.base.color,
        style::BadgeTone::Danger => palette.danger.base.color,
        style::BadgeTone::Neutral => style::muted_color(theme),
    }
}

pub(crate) fn status_tone(kind: RowStatusKind) -> style::BadgeTone {
    match kind {
        RowStatusKind::Idle => style::BadgeTone::Success,
        RowStatusKind::Busy => style::BadgeTone::Primary,
        RowStatusKind::LoggingIn => style::BadgeTone::Warning,
        RowStatusKind::Error => style::BadgeTone::Danger,
        RowStatusKind::LoggedOut => style::BadgeTone::Neutral,
        RowStatusKind::SsoPending => style::BadgeTone::Primary,
    }
}

pub(crate) fn remaining_minutes(time: DateTime<Local>) -> String {
    let now = Local::now();
    let secs = (time - now).num_seconds() % 60;
    let mins = (time - now).num_seconds() / 60;
    format!("{mins}:{secs:02}")
}

pub(crate) const CHECK_WIDTH: f32 = 24.0;

pub(crate) const STATUS_WIDTH: f32 = 32.0;

pub(crate) const SERVER_CODE_WIDTH: f32 = 56.0;

pub(crate) const ARENA_WIDTH: f32 = 58.0;

pub(crate) const AUTO_BATTLE_WIDTH: f32 = 56.0;

pub(crate) const AUTO_LURE_WIDTH: f32 = 56.0;

pub(crate) const SCRAPBOOK_COUNT_WIDTH: f32 = 58.0;

pub(crate) const CRAWLING_STATUS_WIDTH: f32 = 68.0;

pub(crate) const ROW_SPACING: f32 = 6.0;

pub(crate) const ROW_PADDING_X: u16 = 10;

pub(crate) const ROW_HEIGHT: f32 = 36.0;
