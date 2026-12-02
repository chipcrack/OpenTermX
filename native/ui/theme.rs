use iced::font::{Family, Weight};
use iced::overlay::menu;
use iced::theme::Palette;
use iced::widget::{button, checkbox, container, pick_list, scrollable, text, text_input, Space};
use iced::{Background, Border, Color, Element, Font, Length, Shadow, Theme, Vector};
use opentermx_native::models::SessionRecord;

pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb8(r, g, b)
}

pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba8(r, g, b, a)
}

pub fn with_alpha(color: Color, alpha: f32) -> Color {
    Color { a: alpha, ..color }
}

pub const SWATCH_COLORS: &[(&str, &str)] = &[
    ("#3b82f6", "Azul"),
    ("#6366f1", "Índigo"),
    ("#8b5cf6", "Violeta"),
    ("#06b6d4", "Cian"),
    ("#10b981", "Esmeralda"),
    ("#22c55e", "Verde"),
    ("#f59e0b", "Ámbar"),
    ("#f97316", "Naranja"),
    ("#ef4444", "Rojo"),
    ("#ec4899", "Rosa"),
];

pub fn font_medium() -> Font {
    Font {
        weight: Weight::Medium,
        ..Font::DEFAULT
    }
}

pub fn font_semibold() -> Font {
    Font {
        weight: Weight::Semibold,
        ..Font::DEFAULT
    }
}

pub fn font_mono() -> Font {
    Font {
        family: Family::Monospace,
        ..Font::DEFAULT
    }
}

pub fn font_mono_semibold() -> Font {
    Font {
        family: Family::Monospace,
        weight: Weight::Semibold,
        ..Font::DEFAULT
    }
}

pub fn app_theme(dark: bool) -> Theme {
    if dark {
        Theme::custom(
            "OpenTermX Dark",
            Palette {
                background: rgb(0x08, 0x0c, 0x15),
                text: rgb(0xee, 0xf2, 0xf9),
                primary: rgb(0x3b, 0x82, 0xf6),
                success: rgb(0x22, 0xc5, 0x5e),
                warning: rgb(0xf5, 0x9e, 0x0b),
                danger: rgb(0xf8, 0x71, 0x71),
            },
        )
    } else {
        Theme::custom(
            "OpenTermX Light",
            Palette {
                background: rgb(0xee, 0xf2, 0xf7),
                text: rgb(0x0f, 0x17, 0x2a),
                primary: rgb(0x25, 0x63, 0xeb),
                success: rgb(0x16, 0xa3, 0x4a),
                warning: rgb(0xd9, 0x77, 0x06),
                danger: rgb(0xdc, 0x26, 0x26),
            },
        )
    }
}

pub fn is_dark(theme: &Theme) -> bool {
    theme.palette().background.r < 0.2
}

#[derive(Clone, Copy)]
pub struct UiTokens {
    pub canvas: Color,
    pub chrome: Color,
    pub surface: Color,
    pub surface_alt: Color,
    pub surface_elevated: Color,
    pub input: Color,
    pub border: Color,
    pub border_strong: Color,
    pub text: Color,
    pub text_soft: Color,
    pub text_dim: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_soft: Color,
    pub accent_border: Color,
    pub warning: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub shadow: Color,
    pub terminal_bg: Color,
}

pub fn tokens(theme: &Theme) -> UiTokens {
    if is_dark(theme) {
        UiTokens {
            canvas: rgb(0x08, 0x0c, 0x15),
            chrome: rgb(0x0d, 0x13, 0x21),
            surface: rgb(0x11, 0x18, 0x27),
            surface_alt: rgb(0x17, 0x21, 0x35),
            surface_elevated: rgb(0x1e, 0x2b, 0x44),
            input: rgb(0x0b, 0x11, 0x1e),
            border: rgba(0x94, 0xa3, 0xb8, 0.15),
            border_strong: rgba(0x94, 0xa3, 0xb8, 0.28),
            text: rgb(0xee, 0xf2, 0xf9),
            text_soft: rgb(0xba, 0xc7, 0xdd),
            text_dim: rgb(0x7c, 0x8f, 0xb0),
            accent: rgb(0x3b, 0x82, 0xf6),
            accent_hover: rgb(0x60, 0xa5, 0xfa),
            accent_soft: rgba(0x3b, 0x82, 0xf6, 0.16),
            accent_border: rgba(0x3b, 0x82, 0xf6, 0.42),
            warning: rgb(0xf5, 0x9e, 0x0b),
            danger: rgb(0xf8, 0x71, 0x71),
            danger_soft: rgba(0xf8, 0x71, 0x71, 0.14),
            shadow: rgba(0x00, 0x00, 0x00, 0.45),
            terminal_bg: rgb(0x07, 0x0c, 0x17),
        }
    } else {
        UiTokens {
            canvas: rgb(0xee, 0xf2, 0xf7),
            chrome: rgb(0xff, 0xff, 0xff),
            surface: rgb(0xff, 0xff, 0xff),
            surface_alt: rgb(0xf4, 0xf7, 0xfb),
            surface_elevated: rgb(0xe8, 0xee, 0xf7),
            input: rgb(0xf8, 0xfa, 0xfc),
            border: rgba(0x0f, 0x17, 0x2a, 0.10),
            border_strong: rgba(0x0f, 0x17, 0x2a, 0.20),
            text: rgb(0x0f, 0x17, 0x2a),
            text_soft: rgb(0x33, 0x41, 0x55),
            text_dim: rgb(0x64, 0x74, 0x8b),
            accent: rgb(0x25, 0x63, 0xeb),
            accent_hover: rgb(0x1d, 0x4e, 0xd8),
            accent_soft: rgba(0x25, 0x63, 0xeb, 0.10),
            accent_border: rgba(0x25, 0x63, 0xeb, 0.34),
            warning: rgb(0xd9, 0x77, 0x06),
            danger: rgb(0xdc, 0x26, 0x26),
            danger_soft: rgba(0xdc, 0x26, 0x26, 0.10),
            shadow: rgba(0x0f, 0x17, 0x2a, 0.08),
            terminal_bg: rgb(0xf6, 0xf9, 0xff),
        }
    }
}

pub fn terminal_palette(dark: bool) -> iced_term::ColorPalette {
    let mut palette = iced_term::ColorPalette::default();
    if dark {
        palette.background = "#070c17".into();
        palette.foreground = "#e6edf8".into();
        palette.black = "#151c2c".into();
        palette.red = "#f87171".into();
        palette.green = "#4ade80".into();
        palette.yellow = "#fbbf24".into();
        palette.blue = "#60a5fa".into();
        palette.magenta = "#c084fc".into();
        palette.cyan = "#22d3ee".into();
        palette.white = "#cbd5e1".into();
        palette.bright_black = "#475569".into();
        palette.bright_red = "#fca5a5".into();
        palette.bright_green = "#86efac".into();
        palette.bright_yellow = "#fde68a".into();
        palette.bright_blue = "#93c5fd".into();
        palette.bright_magenta = "#d8b4fe".into();
        palette.bright_cyan = "#67e8f9".into();
        palette.bright_white = "#f8fafc".into();
    } else {
        palette.background = "#f6f9ff".into();
        palette.foreground = "#0f172a".into();
        palette.black = "#1e293b".into();
        palette.red = "#dc2626".into();
        palette.green = "#15803d".into();
        palette.yellow = "#b45309".into();
        palette.blue = "#2563eb".into();
        palette.magenta = "#7c3aed".into();
        palette.cyan = "#0e7490".into();
        palette.white = "#475569".into();
        palette.bright_black = "#64748b".into();
        palette.bright_red = "#ef4444".into();
        palette.bright_green = "#16a34a".into();
        palette.bright_yellow = "#d97706".into();
        palette.bright_blue = "#3b82f6".into();
        palette.bright_magenta = "#8b5cf6".into();
        palette.bright_cyan = "#0891b2".into();
        palette.bright_white = "#0f172a".into();
    }
    palette
}

pub fn parse_hex_color(value: &str) -> Option<Color> {
    let hex = value.trim().strip_prefix('#')?;
    match hex.len() {
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some(rgb(r, g, b))
        }
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            Some(rgb(r, g, b))
        }
        _ => None,
    }
}

pub fn env_color(environment: &str) -> Color {
    match environment.to_ascii_lowercase().as_str() {
        "production" | "prod" => rgb(0xef, 0x44, 0x44),
        "staging" | "stage" => rgb(0xf5, 0x9e, 0x0b),
        _ => rgb(0x3b, 0x82, 0xf6),
    }
}

pub fn env_badge(environment: &str) -> &'static str {
    match environment.to_ascii_lowercase().as_str() {
        "production" | "prod" => "PRD",
        "staging" | "stage" => "STG",
        _ => "DEV",
    }
}

pub fn session_accent(session: &SessionRecord) -> Color {
    parse_hex_color(&session.color).unwrap_or_else(|| env_color(&session.environment))
}

pub fn truncate_text(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn border(color: Color, radius: f32) -> Border {
    Border {
        color,
        width: 1.0,
        radius: radius.into(),
    }
}

pub fn border_width(color: Color, width: f32, radius: f32) -> Border {
    Border {
        color,
        width,
        radius: radius.into(),
    }
}

pub fn panel_shadow(c: UiTokens) -> Shadow {
    Shadow {
        color: c.shadow,
        offset: Vector::new(0.0, 4.0),
        blur_radius: 16.0,
    }
}

pub fn modal_shadow(c: UiTokens) -> Shadow {
    Shadow {
        color: with_alpha(c.shadow, (c.shadow.a * 1.6).min(0.75)),
        offset: Vector::new(0.0, 14.0),
        blur_radius: 40.0,
    }
}

pub fn hairline_h<'a, M: 'a>() -> Element<'a, M> {
    container(Space::new())
        .width(Length::Fill)
        .height(1)
        .style(|theme| container::Style {
            background: Some(tokens(theme).border.into()),
            ..Default::default()
        })
        .into()
}

pub fn hairline_v<'a, M: 'a>(height: impl Into<Length>) -> Element<'a, M> {
    container(Space::new())
        .width(1)
        .height(height)
        .style(|theme| container::Style {
            background: Some(tokens(theme).border.into()),
            ..Default::default()
        })
        .into()
}

// ── Container styles ────────────────────────────────────────────────────────

pub fn app_shell(theme: &Theme) -> container::Style {
    let c = tokens(theme);
    container::Style {
        background: Some(c.canvas.into()),
        text_color: Some(c.text),
        ..Default::default()
    }
}

pub fn top_bar(theme: &Theme) -> container::Style {
    let c = tokens(theme);
    container::Style {
        background: Some(c.chrome.into()),
        border: border(c.border, 12.0),
        shadow: panel_shadow(c),
        ..Default::default()
    }
}

pub fn panel_surface(theme: &Theme) -> container::Style {
    let c = tokens(theme);
    container::Style {
        background: Some(c.surface.into()),
        border: border(c.border, 12.0),
        shadow: panel_shadow(c),
        ..Default::default()
    }
}

pub fn inset_surface(theme: &Theme) -> container::Style {
    let c = tokens(theme);
    container::Style {
        background: Some(c.surface_alt.into()),
        border: border(c.border, 9.0),
        ..Default::default()
    }
}

pub fn input_shell(theme: &Theme) -> container::Style {
    let c = tokens(theme);
    container::Style {
        background: Some(c.input.into()),
        border: border(c.border, 8.0),
        ..Default::default()
    }
}

pub fn tab_strip(theme: &Theme) -> container::Style {
    let c = tokens(theme);
    container::Style {
        background: Some(c.surface_alt.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: iced::border::Radius {
                top_left: 11.0,
                top_right: 11.0,
                bottom_right: 0.0,
                bottom_left: 0.0,
            },
        },
        ..Default::default()
    }
}

pub fn workspace_toolbar(theme: &Theme) -> container::Style {
    let c = tokens(theme);
    container::Style {
        background: Some(c.surface.into()),
        ..Default::default()
    }
}

pub fn status_bar(theme: &Theme) -> container::Style {
    let c = tokens(theme);
    container::Style {
        background: Some(c.surface_alt.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: iced::border::Radius {
                top_left: 0.0,
                top_right: 0.0,
                bottom_right: 11.0,
                bottom_left: 11.0,
            },
        },
        ..Default::default()
    }
}

pub fn terminal_surface(theme: &Theme) -> container::Style {
    let c = tokens(theme);
    container::Style {
        background: Some(c.terminal_bg.into()),
        ..Default::default()
    }
}

pub fn dialog_surface(theme: &Theme) -> container::Style {
    let c = tokens(theme);
    container::Style {
        background: Some(c.surface.into()),
        border: border(c.border_strong, 16.0),
        shadow: modal_shadow(c),
        ..Default::default()
    }
}

pub fn chip_surface(theme: &Theme) -> container::Style {
    let c = tokens(theme);
    container::Style {
        background: Some(c.surface_alt.into()),
        border: border(c.border, 999.0),
        ..Default::default()
    }
}

pub fn tinted_pill(accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(with_alpha(accent, 0.14).into()),
        border: border(with_alpha(accent, 0.30), 999.0),
        text_color: Some(accent),
        ..Default::default()
    }
}

pub fn accent_bar(accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(accent.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

pub fn status_dot(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(color.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

pub fn tab_shell(active: bool, accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let c = tokens(theme);
        if active {
            container::Style {
                background: Some(c.surface.into()),
                border: border(with_alpha(accent, 0.42), 8.0),
                shadow: Shadow {
                    color: c.shadow,
                    offset: Vector::new(0.0, 1.0),
                    blur_radius: 4.0,
                },
                ..Default::default()
            }
        } else {
            container::Style {
                background: Some(with_alpha(c.surface, 0.45).into()),
                border: border(c.border, 8.0),
                ..Default::default()
            }
        }
    }
}

pub fn session_row_shell(active: bool, accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let c = tokens(theme);
        if active {
            container::Style {
                background: Some(with_alpha(accent, if is_dark(theme) { 0.15 } else { 0.09 }).into()),
                border: border(with_alpha(accent, 0.36), 9.0),
                ..Default::default()
            }
        } else {
            container::Style {
                background: Some(Color::TRANSPARENT.into()),
                border: border(Color::TRANSPARENT, 9.0),
                text_color: Some(c.text),
                ..Default::default()
            }
        }
    }
}

pub fn list_header(theme: &Theme) -> container::Style {
    let c = tokens(theme);
    container::Style {
        background: Some(c.surface_alt.into()),
        border: border(c.border, 7.0),
        ..Default::default()
    }
}

pub fn transfer_bar(theme: &Theme) -> container::Style {
    let c = tokens(theme);
    container::Style {
        background: Some(c.accent_soft.into()),
        border: border(c.accent_border, 10.0),
        ..Default::default()
    }
}

pub fn notice_bar(is_error: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let c = tokens(theme);
        let (bg, brd) = if is_error {
            (c.danger_soft, with_alpha(c.danger, 0.40))
        } else {
            (c.surface_elevated, c.accent_border)
        };
        container::Style {
            background: Some(bg.into()),
            border: border(brd, 10.0),
            shadow: panel_shadow(c),
            ..Default::default()
        }
    }
}

pub fn hero_emblem(theme: &Theme) -> container::Style {
    let c = tokens(theme);
    container::Style {
        background: Some(c.accent_soft.into()),
        border: border(c.accent_border, 18.0),
        ..Default::default()
    }
}

pub fn segmented_shell(theme: &Theme) -> container::Style {
    let c = tokens(theme);
    container::Style {
        background: Some(c.surface_alt.into()),
        border: border(c.border, 8.0),
        ..Default::default()
    }
}

// ── Text styles ─────────────────────────────────────────────────────────────

pub fn text_color(color: Color) -> impl Fn(&Theme) -> text::Style {
    move |_| text::Style { color: Some(color) }
}

pub fn soft_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens(theme).text_soft),
    }
}

pub fn dim_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens(theme).text_dim),
    }
}

pub fn section_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens(theme).accent),
    }
}

pub fn accent_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens(theme).accent),
    }
}

pub fn danger_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens(theme).danger),
    }
}

// ── Button styles ───────────────────────────────────────────────────────────

#[derive(Clone, Copy)]
enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
    Selected,
    Danger,
    DangerSolid,
    Session,
    File,
    FileSelected,
    SegmentActive,
    SegmentInactive,
    Transparent,
}

fn styled_button(theme: &Theme, status: button::Status, kind: ButtonKind) -> button::Style {
    let c = tokens(theme);
    let radius = match kind {
        ButtonKind::Session | ButtonKind::File | ButtonKind::FileSelected => 8.0,
        ButtonKind::SegmentActive | ButtonKind::SegmentInactive => 6.0,
        _ => 8.0,
    };

    let (mut background, mut text_color, mut border_color, mut shadow) = match kind {
        ButtonKind::Primary => (
            Some(c.accent),
            Color::WHITE,
            c.accent,
            Shadow {
                color: with_alpha(c.accent, 0.25),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 8.0,
            },
        ),
        ButtonKind::Secondary => (Some(c.surface_alt), c.text, c.border, Shadow::default()),
        ButtonKind::Ghost => (None, c.text_soft, Color::TRANSPARENT, Shadow::default()),
        ButtonKind::Selected => (
            Some(c.accent_soft),
            c.accent,
            c.accent_border,
            Shadow::default(),
        ),
        ButtonKind::Danger => (
            Some(c.danger_soft),
            c.danger,
            with_alpha(c.danger, 0.28),
            Shadow::default(),
        ),
        ButtonKind::DangerSolid => (Some(c.danger), Color::WHITE, c.danger, Shadow::default()),
        ButtonKind::Session => (None, c.text, Color::TRANSPARENT, Shadow::default()),
        ButtonKind::File => (None, c.text, Color::TRANSPARENT, Shadow::default()),
        ButtonKind::FileSelected => (
            Some(c.accent_soft),
            c.text,
            c.accent_border,
            Shadow::default(),
        ),
        ButtonKind::SegmentActive => (
            Some(c.surface),
            c.text,
            c.border,
            Shadow {
                color: c.shadow,
                offset: Vector::new(0.0, 1.0),
                blur_radius: 3.0,
            },
        ),
        ButtonKind::SegmentInactive => (None, c.text_dim, Color::TRANSPARENT, Shadow::default()),
        ButtonKind::Transparent => (None, c.text, Color::TRANSPARENT, Shadow::default()),
    };

    match status {
        button::Status::Hovered => match kind {
            ButtonKind::Primary => {
                background = Some(c.accent_hover);
                border_color = c.accent_hover;
            }
            ButtonKind::Secondary => {
                background = Some(c.surface_elevated);
                border_color = c.border_strong;
            }
            ButtonKind::Ghost => {
                background = Some(c.surface_alt);
                text_color = c.text;
            }
            ButtonKind::Selected | ButtonKind::FileSelected => {
                background = Some(with_alpha(c.accent, 0.22));
                border_color = c.accent;
            }
            ButtonKind::Danger => {
                background = Some(with_alpha(c.danger, 0.22));
                border_color = with_alpha(c.danger, 0.50);
            }
            ButtonKind::DangerSolid => {
                background = Some(with_alpha(c.danger, 0.88));
            }
            ButtonKind::Session | ButtonKind::File => {
                background = Some(c.surface_alt);
            }
            ButtonKind::SegmentInactive => {
                text_color = c.text;
                background = Some(with_alpha(c.surface, 0.5));
            }
            ButtonKind::SegmentActive => {}
            ButtonKind::Transparent => {
                background = Some(with_alpha(c.text, 0.06));
            }
        },
        button::Status::Pressed => match kind {
            ButtonKind::Primary => {
                background = Some(with_alpha(c.accent, 0.82));
                shadow = Shadow::default();
            }
            ButtonKind::Secondary | ButtonKind::Ghost | ButtonKind::Session | ButtonKind::File => {
                background = Some(c.surface_elevated);
            }
            ButtonKind::Danger => {
                background = Some(with_alpha(c.danger, 0.28));
            }
            _ => {}
        },
        button::Status::Disabled => {
            text_color = with_alpha(text_color, 0.38);
            background = background.map(|col| with_alpha(col, col.a * 0.45));
            border_color = with_alpha(border_color, border_color.a * 0.45);
            shadow = Shadow::default();
        }
        button::Status::Active => {}
    }

    button::Style {
        background: background.map(Background::Color),
        text_color,
        border: border(border_color, radius),
        shadow,
        snap: true,
    }
}

pub fn primary_button(theme: &Theme, status: button::Status) -> button::Style {
    styled_button(theme, status, ButtonKind::Primary)
}

pub fn secondary_button(theme: &Theme, status: button::Status) -> button::Style {
    styled_button(theme, status, ButtonKind::Secondary)
}

pub fn ghost_button(theme: &Theme, status: button::Status) -> button::Style {
    styled_button(theme, status, ButtonKind::Ghost)
}

pub fn selected_button(theme: &Theme, status: button::Status) -> button::Style {
    styled_button(theme, status, ButtonKind::Selected)
}

pub fn danger_button(theme: &Theme, status: button::Status) -> button::Style {
    styled_button(theme, status, ButtonKind::Danger)
}

pub fn danger_solid_button(theme: &Theme, status: button::Status) -> button::Style {
    styled_button(theme, status, ButtonKind::DangerSolid)
}

pub fn session_button(theme: &Theme, status: button::Status) -> button::Style {
    styled_button(theme, status, ButtonKind::Session)
}

pub fn file_button(theme: &Theme, status: button::Status) -> button::Style {
    styled_button(theme, status, ButtonKind::File)
}

pub fn file_selected_button(theme: &Theme, status: button::Status) -> button::Style {
    styled_button(theme, status, ButtonKind::FileSelected)
}

pub fn segment_active_button(theme: &Theme, status: button::Status) -> button::Style {
    styled_button(theme, status, ButtonKind::SegmentActive)
}

pub fn segment_inactive_button(theme: &Theme, status: button::Status) -> button::Style {
    styled_button(theme, status, ButtonKind::SegmentInactive)
}

pub fn transparent_button(theme: &Theme, status: button::Status) -> button::Style {
    styled_button(theme, status, ButtonKind::Transparent)
}

pub fn sidebar_rail_button(theme: &Theme, status: button::Status) -> button::Style {
    let c = tokens(theme);
    let (bg, brd, txt) = match status {
        button::Status::Hovered | button::Status::Pressed => {
            (c.accent_soft, c.accent_border, c.accent)
        }
        _ => (c.surface, c.border, c.text_dim),
    };
    button::Style {
        background: Some(bg.into()),
        text_color: txt,
        border: border(brd, 999.0),
        shadow: panel_shadow(c),
        snap: true,
    }
}

pub fn color_swatch_button(
    swatch: Color,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let c = tokens(theme);
        let brd_color = if selected {
            c.text
        } else if matches!(status, button::Status::Hovered) {
            with_alpha(c.text, 0.55)
        } else {
            with_alpha(Color::BLACK, 0.18)
        };
        button::Style {
            background: Some(swatch.into()),
            text_color: Color::WHITE,
            border: border_width(brd_color, if selected { 2.2 } else { 1.0 }, 999.0),
            shadow: if selected {
                Shadow {
                    color: with_alpha(swatch, 0.45),
                    offset: Vector::new(0.0, 0.0),
                    blur_radius: 8.0,
                }
            } else {
                Shadow::default()
            },
            snap: true,
        }
    }
}

pub fn quick_card_button(accent: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let c = tokens(theme);
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(
                if hovered {
                    c.surface_elevated
                } else {
                    c.surface_alt
                }
                .into(),
            ),
            text_color: c.text,
            border: border(if hovered { with_alpha(accent, 0.50) } else { c.border }, 11.0),
            shadow: if hovered {
                panel_shadow(c)
            } else {
                Shadow::default()
            },
            snap: true,
        }
    }
}

// ── TextInput, Checkbox, PickList, Scrollable styles ────────────────────────

pub fn field_style(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let c = tokens(theme);
    let focused = matches!(status, text_input::Status::Focused { .. });
    let hovered = matches!(status, text_input::Status::Hovered);
    let disabled = matches!(status, text_input::Status::Disabled);
    text_input::Style {
        background: Background::Color(c.input),
        border: border_width(
            if focused {
                c.accent
            } else if hovered {
                c.border_strong
            } else {
                c.border
            },
            if focused { 1.5 } else { 1.0 },
            8.0,
        ),
        icon: c.text_dim,
        placeholder: with_alpha(c.text_dim, 0.72),
        value: if disabled {
            with_alpha(c.text, 0.45)
        } else {
            c.text
        },
        selection: c.accent_soft,
    }
}

pub fn borderless_field_style(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let c = tokens(theme);
    let disabled = matches!(status, text_input::Status::Disabled);
    text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border::default(),
        icon: c.text_dim,
        placeholder: with_alpha(c.text_dim, 0.72),
        value: if disabled {
            with_alpha(c.text, 0.45)
        } else {
            c.text
        },
        selection: c.accent_soft,
    }
}

pub fn checkbox_style(theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    let c = tokens(theme);
    let (is_checked, hovered, disabled) = match status {
        checkbox::Status::Active { is_checked } => (is_checked, false, false),
        checkbox::Status::Hovered { is_checked } => (is_checked, true, false),
        checkbox::Status::Disabled { is_checked } => (is_checked, false, true),
    };
    let bg = if is_checked {
        if hovered {
            c.accent_hover
        } else {
            c.accent
        }
    } else if hovered {
        c.surface_elevated
    } else {
        c.input
    };
    let brd = if is_checked {
        c.accent
    } else if hovered {
        c.border_strong
    } else {
        c.border_strong
    };
    checkbox::Style {
        background: Background::Color(if disabled { with_alpha(bg, 0.4) } else { bg }),
        icon_color: Color::WHITE,
        border: border(if disabled { with_alpha(brd, 0.4) } else { brd }, 5.0),
        text_color: Some(if disabled { c.text_dim } else { c.text_soft }),
    }
}

pub fn pick_list_style(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let c = tokens(theme);
    let opened = matches!(status, pick_list::Status::Opened { .. });
    let hovered = matches!(status, pick_list::Status::Hovered);
    pick_list::Style {
        text_color: c.text,
        placeholder_color: c.text_dim,
        handle_color: c.text_dim,
        background: Background::Color(if hovered || opened {
            c.surface_elevated
        } else {
            c.surface_alt
        }),
        border: border(
            if opened {
                c.accent
            } else if hovered {
                c.border_strong
            } else {
                c.border
            },
            8.0,
        ),
    }
}

pub fn menu_style(theme: &Theme) -> menu::Style {
    let c = tokens(theme);
    menu::Style {
        background: Background::Color(c.surface),
        border: border(c.border_strong, 10.0),
        text_color: c.text,
        selected_text_color: c.accent,
        selected_background: Background::Color(c.accent_soft),
        shadow: panel_shadow(c),
    }
}

pub fn slim_scrollable(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let c = tokens(theme);
    let hovered = matches!(
        status,
        scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. }
    );
    let scroller_color = if hovered {
        with_alpha(c.text_dim, 0.55)
    } else {
        with_alpha(c.text_dim, 0.24)
    };
    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            background: Background::Color(scroller_color),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 999.0.into(),
            },
        },
    };
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        auto_scroll: scrollable::AutoScroll {
            background: Background::Color(c.surface),
            border: border(c.border, 999.0),
            shadow: panel_shadow(c),
            icon: c.text_dim,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_color_parser_supports_short_and_long_hex() {
        assert_eq!(parse_hex_color("#2563eb"), Some(rgb(0x25, 0x63, 0xeb)));
        assert_eq!(parse_hex_color("#0f8"), Some(rgb(0x00, 0xff, 0x88)));
        assert_eq!(parse_hex_color("invalid"), None);
    }

    #[test]
    fn bytes_formatter_scales_cleanly() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(2 * 1024 * 1024), "2.0 MB");
    }

    #[test]
    fn truncate_text_preserves_utf8_boundaries() {
        assert_eq!(truncate_text("Producción", 10), "Producción");
        assert_eq!(truncate_text("Producción API", 10), "Producción…");
    }
}
