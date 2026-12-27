use iced::widget::{button, container, rule, text, text_input};
use iced::{Background, Border, Color, Shadow, Theme};

#[derive(Debug, Clone, Copy)]
pub enum BadgeTone {
    Success,
    Primary,
    Warning,
    Danger,
    Neutral,
}

pub fn muted_color(theme: &Theme) -> Color {
    theme
        .extended_palette()
        .background
        .base
        .text
        .scale_alpha(0.6)
}

pub fn card_style(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(Background::Color(palette.background.weak.color)),
        border: Border {
            color: palette.background.strong.color,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn table_header_style(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(Background::Color(palette.background.neutral.color)),
        border: Border {
            radius: iced::border::Radius {
                top_left: 8.0,
                top_right: 8.0,
                bottom_left: 0.0,
                bottom_right: 0.0,
            },
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn row_style(
    odd: bool,
    selected: bool,
    hovered: bool,
) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let palette = theme.extended_palette();
        let background = if selected {
            Some(Background::Color(palette.primary.weak.color))
        } else if hovered {
            Some(Background::Color(palette.background.strong.color))
        } else if odd {
            Some(Background::Color(
                palette.background.base.color.scale_alpha(0.35),
            ))
        } else {
            None
        };
        container::Style {
            background,
            ..Default::default()
        }
    }
}

pub fn separator_style(theme: &Theme) -> rule::Style {
    let palette = theme.extended_palette();
    rule::Style {
        color: palette.background.strong.color,
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

pub fn ghost_button_style(
    theme: &Theme,
    status: button::Status,
) -> button::Style {
    let palette = theme.extended_palette();
    let active_color = palette.background.base.text.scale_alpha(0.75);
    let (background, text_color) = match status {
        button::Status::Hovered | button::Status::Pressed => (
            Some(Background::Color(palette.background.strong.color)),
            active_color,
        ),
        button::Status::Disabled => {
            (None, palette.background.base.text.scale_alpha(0.3))
        }
        button::Status::Active => (None, active_color),
    };
    button::Style {
        background,
        text_color,
        border: Border {
            radius: 5.0.into(),
            ..Default::default()
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn link_button_style(
    theme: &Theme,
    status: button::Status,
) -> button::Style {
    let palette = theme.extended_palette();
    let text_color = match status {
        button::Status::Hovered | button::Status::Pressed => {
            palette.primary.strong.color
        }
        button::Status::Disabled => muted_color(theme),
        button::Status::Active => palette.primary.base.color,
    };
    button::Style {
        background: None,
        text_color,
        border: Border::default(),
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn header_sort_style(
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let palette = theme.extended_palette();
        let base = if active {
            palette.primary.base.color
        } else {
            muted_color(theme)
        };
        let text_color = match status {
            button::Status::Hovered | button::Status::Pressed => {
                palette.background.base.text
            }
            _ => base,
        };
        button::Style {
            background: None,
            text_color,
            border: Border::default(),
            shadow: Shadow::default(),
            ..Default::default()
        }
    }
}

pub fn toolbar_button_style(
    theme: &Theme,
    status: button::Status,
) -> button::Style {
    let palette = theme.extended_palette();
    let text_color = match status {
        button::Status::Disabled => {
            palette.background.base.text.scale_alpha(0.3)
        }
        _ => palette.background.base.text.scale_alpha(0.85),
    };
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => {
            Some(Background::Color(palette.background.strong.color))
        }
        _ => None,
    };
    button::Style {
        background,
        text_color,
        border: Border {
            radius: 5.0.into(),
            ..Default::default()
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

fn toolbar_tinted_button_style(
    theme: &Theme,
    status: button::Status,
    accent: Color,
    hover_background: Color,
) -> button::Style {
    let palette = theme.extended_palette();
    let (background, text_color) = match status {
        button::Status::Hovered | button::Status::Pressed => {
            (Some(Background::Color(hover_background)), accent)
        }
        button::Status::Disabled => {
            (None, palette.background.base.text.scale_alpha(0.3))
        }
        button::Status::Active => (None, accent),
    };
    button::Style {
        background,
        text_color,
        border: Border {
            radius: 5.0.into(),
            ..Default::default()
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn toolbar_success_button_style(
    theme: &Theme,
    status: button::Status,
) -> button::Style {
    let palette = theme.extended_palette();
    toolbar_tinted_button_style(
        theme, status, palette.success.base.color, palette.success.weak.color,
    )
}

pub fn toolbar_danger_button_style(
    theme: &Theme,
    status: button::Status,
) -> button::Style {
    let palette = theme.extended_palette();
    toolbar_tinted_button_style(
        theme, status, palette.danger.base.color, palette.danger.weak.color,
    )
}

pub fn toolbar_accent_button_style(
    theme: &Theme,
    status: button::Status,
) -> button::Style {
    let palette = theme.extended_palette();
    let accent = palette.primary.base.color;
    let (background, text_color) = match status {
        button::Status::Hovered | button::Status::Pressed => {
            (Some(Background::Color(palette.primary.weak.color)), accent)
        }
        button::Status::Disabled => {
            (None, palette.background.base.text.scale_alpha(0.3))
        }
        button::Status::Active => (None, accent),
    };
    button::Style {
        background,
        text_color,
        border: Border {
            radius: 5.0.into(),
            ..Default::default()
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn table_action_button_style(
    theme: &Theme,
    status: button::Status,
) -> button::Style {
    let palette = theme.extended_palette();
    let (background, border_color, text_color) = match status {
        button::Status::Active => (
            Some(Background::Color(palette.background.weak.color)),
            palette.background.strong.color,
            palette.background.base.text.scale_alpha(0.85),
        ),
        button::Status::Hovered | button::Status::Pressed => (
            Some(Background::Color(palette.primary.weak.color)),
            palette.primary.base.color.scale_alpha(0.6),
            palette.primary.weak.text,
        ),
        button::Status::Disabled => (
            None,
            palette.background.strong.color.scale_alpha(0.5),
            palette.background.base.text.scale_alpha(0.3),
        ),
    };
    button::Style {
        background,
        text_color,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 5.0.into(),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn primary_action_button_style(
    theme: &Theme,
    status: button::Status,
) -> button::Style {
    let palette = theme.extended_palette();
    let base = palette.primary.base;
    let strong = palette.primary.strong;
    let disabled_text = palette.background.base.text.scale_alpha(0.3);
    let (background, text_color, border_color) = match status {
        button::Status::Active => {
            (Some(Background::Color(base.color)), base.text, base.color)
        }
        button::Status::Hovered => (
            Some(Background::Color(strong.color)),
            strong.text,
            strong.color,
        ),
        button::Status::Pressed => (
            Some(Background::Color(strong.color.scale_alpha(0.85))),
            strong.text,
            strong.color,
        ),
        button::Status::Disabled => {
            (None, disabled_text, palette.background.strong.color)
        }
    };
    button::Style {
        background,
        text_color,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 6.0.into(),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn toolbar_active_button_style(
    theme: &Theme,
    _status: button::Status,
) -> button::Style {
    let palette = theme.extended_palette();
    button::Style {
        background: Some(Background::Color(palette.primary.weak.color)),
        text_color: palette.primary.weak.text,
        border: Border {
            color: palette.primary.base.color.scale_alpha(0.3),
            width: 1.0,
            radius: 5.0.into(),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn search_input_style(
    theme: &Theme,
    status: text_input::Status,
) -> text_input::Style {
    let palette = theme.extended_palette();
    let base = text_input::Style {
        background: Background::Color(palette.background.weak.color),
        border: Border {
            color: palette.background.strong.color,
            width: 1.0,
            radius: 6.0.into(),
        },
        icon: palette.background.base.text.scale_alpha(0.7),
        placeholder: muted_color(theme),
        value: palette.background.base.text,
        selection: palette.primary.weak.color,
    };
    match status {
        text_input::Status::Active => base,
        text_input::Status::Hovered => text_input::Style {
            border: Border {
                color: palette.background.base.text.scale_alpha(0.4),
                ..base.border
            },
            ..base
        },
        text_input::Status::Focused { .. } => text_input::Style {
            border: Border {
                color: palette.primary.base.color,
                ..base.border
            },
            ..base
        },
        text_input::Status::Disabled => text_input::Style {
            background: Background::Color(palette.background.weak.color),
            value: muted_color(theme),
            ..base
        },
    }
}

/// Marks the current uniform value of a bulk setting: accented like a chosen
/// option, but non-interactive.
pub fn current_choice_style(
    theme: &Theme,
    _status: button::Status,
) -> button::Style {
    let palette = theme.extended_palette();
    let base = palette.primary.base;
    button::Style {
        background: Some(Background::Color(base.color.scale_alpha(0.65))),
        text_color: base.text,
        border: Border {
            radius: 5.0.into(),
            ..Default::default()
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn neutral_badge_style(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(Background::Color(palette.background.neutral.color)),
        text_color: Some(palette.background.base.text),
        border: Border {
            color: palette.background.stronger.color,
            width: 1.0,
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

pub fn tooltip_style(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(Background::Color(palette.background.strongest.color)),
        text_color: Some(palette.background.base.text),
        border: Border {
            color: palette.background.stronger.color,
            width: 1.0,
            radius: 5.0.into(),
        },
        ..Default::default()
    }
}

pub fn modal_scrim_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::BLACK.scale_alpha(0.45))),
        ..Default::default()
    }
}

pub fn modal_card_style(theme: &Theme) -> container::Style {
    let mut style = card_style(theme);
    style.shadow = Shadow {
        color: Color::BLACK.scale_alpha(0.35),
        offset: iced::Vector::new(0.0, 6.0),
        blur_radius: 20.0,
    };
    style
}

pub fn muted_text_style(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(muted_color(theme)),
    }
}

pub fn danger_text_style(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(theme.extended_palette().danger.base.color),
    }
}

pub fn success_text_style(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(theme.extended_palette().success.base.color),
    }
}

pub fn primary_text_style(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(theme.extended_palette().primary.base.color),
    }
}

pub fn warning_text_style(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(theme.extended_palette().warning.base.color),
    }
}
