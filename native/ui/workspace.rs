use iced::widget::{
    button, column, container, image, mouse_area, pick_list, row, scrollable, text, Space,
};
use iced::{Alignment, Element, Length};
use iced_term::TerminalView;

use super::icons::{icon, IconColor, IconKind};
use super::theme::{self, font_medium, font_mono, font_mono_semibold, font_semibold};
use super::{App, Message};

pub fn view(app: &App) -> Element<'_, Message> {
    let tab_bar = tab_strip(app);
    let mut body = column![tab_bar, theme::hairline_h()]
        .spacing(0)
        .width(Length::Fill)
        .height(Length::Fill);

    if let Some(tab) = app.tabs.iter().find(|t| Some(t.id) == app.active) {
        let session = app.sessions.iter().find(|s| s.id == tab.session_id);

        let status_color = if tab.closed {
            theme::rgb(0xf8, 0x71, 0x71)
        } else if tab.status.contains("Conectando") {
            theme::rgb(0xf5, 0x9e, 0x0b)
        } else {
            theme::rgb(0x22, 0xc5, 0x5e)
        };

        let mut left_info = row![
            container(
                row![
                    container(Space::new())
                        .width(7)
                        .height(7)
                        .style(theme::status_dot(status_color)),
                    text(&tab.status)
                        .size(11)
                        .font(font_medium())
                        .style(theme::text_color(status_color)),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
            )
            .padding([3, 9])
            .style(theme::tinted_pill(status_color)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if let Some(s) = session {
            let accent = theme::session_accent(s);
            left_info = left_info
                .push(
                    container(
                        text(theme::env_badge(&s.environment))
                            .size(10)
                            .font(font_mono_semibold())
                            .style(theme::text_color(accent)),
                    )
                    .padding([3, 7])
                    .style(theme::tinted_pill(accent)),
                )
                .push(
                    text(format!("{}@{}:{}", s.username, s.host, s.port))
                        .size(11)
                        .font(font_mono())
                        .style(theme::dim_text),
                );
        }

        let zoom_control = container(
            row![
                button(icon(IconKind::Minus, 11.0, IconColor::Soft))
                    .on_press(Message::Zoom(-1))
                    .padding([4, 7])
                    .style(theme::ghost_button),
                button(
                    text(format!(
                        "{} px",
                        app.preferences.font_size.unwrap_or(13.0) as u8
                    ))
                    .size(11)
                    .font(font_mono())
                )
                .on_press(Message::Zoom(0))
                .padding([4, 7])
                .style(theme::ghost_button),
                button(icon(IconKind::Plus, 11.0, IconColor::Soft))
                    .on_press(Message::Zoom(1))
                    .padding([4, 7])
                    .style(theme::ghost_button),
            ]
            .spacing(1)
            .align_y(Alignment::Center),
        )
        .padding(2)
        .style(theme::segmented_shell);

        let has_selection = !tab.terminal.selected_text().is_empty();

        let toolbar = container(
            row![
                left_info,
                Space::new().width(Length::Fill),
                button(
                    row![
                        icon(
                            IconKind::Copy,
                            13.0,
                            if has_selection {
                                IconColor::Soft
                            } else {
                                IconColor::Dim
                            }
                        ),
                        text("Copiar").size(11).font(font_medium()),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center)
                )
                .on_press_maybe(has_selection.then_some(Message::TerminalCopy))
                .padding([5, 9])
                .style(theme::secondary_button),
                button(
                    row![
                        icon(IconKind::Paste, 13.0, IconColor::Soft),
                        text("Pegar").size(11).font(font_medium()),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center)
                )
                .on_press(Message::TerminalPasteRequest)
                .padding([5, 9])
                .style(theme::secondary_button),
                button(
                    row![
                        icon(
                            IconKind::Plug,
                            13.0,
                            if tab.closed {
                                IconColor::White
                            } else {
                                IconColor::Soft
                            }
                        ),
                        text("Reconectar").size(11).font(font_medium()),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center)
                )
                .on_press(Message::Reconnect)
                .padding([5, 10])
                .style(if tab.closed {
                    theme::primary_button
                } else {
                    theme::secondary_button
                }),
                pick_list(
                    theme::TerminalTheme::ALL,
                    Some(app.active_terminal_theme()),
                    Message::TerminalTheme,
                )
                .text_size(11)
                .padding([5, 9])
                .width(Length::Fixed(116.0))
                .style(theme::pick_list_style)
                .menu_style(theme::menu_style),
                zoom_control,
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([7, 12])
        .width(Length::Fill)
        .style(theme::workspace_toolbar);

        let accent = session
            .map(theme::session_accent)
            .unwrap_or_else(|| theme::rgb(0x3b, 0x82, 0xf6));
        let accent_strip = container(Space::new())
            .width(Length::Fill)
            .height(2)
            .style(theme::accent_bar(accent));

        body = body.push(toolbar).push(accent_strip);

        body = body.push(
            mouse_area(
                container(TerminalView::show(&tab.terminal).map(Message::Terminal))
                    .padding(iced::Padding {
                        top: 10.0,
                        right: 12.0,
                        bottom: 10.0,
                        left: 16.0,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .clip(true)
                    .style(theme::terminal_surface_for(app.active_terminal_theme())),
            )
            .on_right_press(Message::OpenTerminalMenu),
        );

        if let Some(s) = session {
            let mut footer_left = row![
                icon(IconKind::Terminal, 12.0, IconColor::Dim),
                text(format!("ssh://{}@{}:{}", s.username, s.host, s.port))
                    .size(11)
                    .font(font_mono())
                    .style(theme::dim_text),
            ]
            .spacing(6)
            .align_y(Alignment::Center);

            if !s.description.trim().is_empty() {
                footer_left = footer_left
                    .push(text("·").size(11).style(theme::dim_text))
                    .push(
                        text(&s.description)
                            .size(11)
                            .wrapping(text::Wrapping::None)
                            .style(theme::dim_text),
                    );
            }

            let footer = container(
                row![
                    footer_left,
                    Space::new().width(Length::Fill),
                    text(format!(
                        "{} terminal{}",
                        app.tabs.len(),
                        if app.tabs.len() == 1 { "" } else { "es" }
                    ))
                    .size(11)
                    .font(font_mono())
                    .style(theme::dim_text),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([6, 12])
            .width(Length::Fill)
            .style(theme::status_bar);

            body = body.push(theme::hairline_h()).push(footer);
        }
    } else {
        body = body.push(empty_workspace(app));
    }

    container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::panel_surface)
        .into()
}

fn tab_strip(app: &App) -> Element<'_, Message> {
    let mut tabs = row![].spacing(6).align_y(Alignment::Center);

    for tab in &app.tabs {
        let active = Some(tab.id) == app.active;
        let accent = app
            .sessions
            .iter()
            .find(|s| s.id == tab.session_id)
            .map(theme::session_accent)
            .unwrap_or_else(|| theme::rgb(0x3b, 0x82, 0xf6));

        let dot_color = if tab.closed {
            theme::rgb(0xf8, 0x71, 0x71)
        } else if tab.status.contains("Conectando") {
            theme::rgb(0xf5, 0x9e, 0x0b)
        } else {
            theme::rgb(0x22, 0xc5, 0x5e)
        };

        let tab_card = container(
            row![
                container(Space::new())
                    .width(3)
                    .height(16)
                    .style(theme::accent_bar(accent)),
                button(
                    row![
                        container(Space::new())
                            .width(6)
                            .height(6)
                            .style(theme::status_dot(dot_color)),
                        text(theme::truncate_text(&tab.title, 22))
                            .size(12)
                            .font(if active { font_semibold() } else { font_medium() })
                            .style(if active {
                                theme::soft_text
                            } else {
                                theme::dim_text
                            }),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::Activate(tab.id))
                .padding([5, 6])
                .style(theme::transparent_button),
                button(icon(IconKind::Close, 11.0, IconColor::Dim))
                    .on_press(Message::Close(tab.id))
                    .padding([4, 5])
                    .style(theme::ghost_button),
            ]
            .spacing(2)
            .align_y(Alignment::Center),
        )
        .padding([1, 4])
        .style(theme::tab_shell(active, accent));

        tabs = tabs.push(tab_card);
    }

    if app.tabs.is_empty() {
        tabs = tabs.push(
            row![
                icon(IconKind::Terminal, 13.0, IconColor::Accent),
                text("TERMINAL")
                    .size(10)
                    .font(font_semibold())
                    .style(theme::section_text),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
    }

    let scroll_id = app.tab_strip_scroll_id.clone();

    container(
        row![
            mouse_area(
                scrollable(tabs)
                    .id(scroll_id.clone())
                    .direction(scrollable::Direction::Horizontal(
                        scrollable::Scrollbar::new().width(4).scroller_width(4),
                    ))
                    .style(theme::slim_scrollable)
                    .width(Length::Fill),
            )
            .on_scroll(move |delta| Message::ScrollHorizontal(scroll_id.clone(), delta)),
            button(icon(IconKind::Plus, 13.0, IconColor::Soft))
                .on_press(Message::NewSession)
                .padding([6, 7])
                .style(theme::ghost_button),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([6, 10])
    .width(Length::Fill)
    .style(theme::tab_strip)
    .into()
}

fn empty_workspace(app: &App) -> Element<'_, Message> {
    let mut hero = column![
        container(
            image(app.logo.clone()).width(42).height(42)
        )
        .padding(12)
        .style(theme::hero_emblem),
        column![
            text("Espacio de trabajo SSH")
                .size(22)
                .font(font_semibold()),
            text("Selecciona una sesión en el panel lateral o inicia una conexión rápida.")
                .size(13)
                .style(theme::dim_text),
        ]
        .spacing(5)
        .align_x(Alignment::Center),
        row![
            button(
                row![
                    icon(IconKind::Plus, 14.0, IconColor::White),
                    text("Nueva sesión").size(13).font(font_semibold()),
                ]
                .spacing(7)
                .align_y(Alignment::Center)
            )
            .on_press(Message::NewSession)
            .padding([9, 16])
            .style(theme::primary_button),
            button(
                row![
                    icon(IconKind::Key, 14.0, IconColor::Soft),
                    text("Credenciales").size(13).font(font_medium()),
                ]
                .spacing(7)
                .align_y(Alignment::Center)
            )
            .on_press(Message::Credentials)
            .padding([9, 16])
            .style(theme::secondary_button),
        ]
        .spacing(10),
    ]
    .spacing(16)
    .align_x(Alignment::Center);

    if !app.sessions.is_empty() {
        let mut quick_sessions: Vec<_> = app.sessions.iter().collect();
        quick_sessions.sort_by(|a, b| {
            b.favorite
                .cmp(&a.favorite)
                .then_with(|| b.last_connection.cmp(&a.last_connection))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        quick_sessions.truncate(4);

        let mut grid = column![].spacing(10).width(Length::Fill);
        for chunk in quick_sessions.chunks(2) {
            let mut cards_row = row![].spacing(10).width(Length::Fill);
            for s in chunk {
                let accent = theme::session_accent(s);
                let badge = theme::env_badge(&s.environment);
                let card = button(
                    column![
                        row![
                            container(Space::new())
                                .width(8)
                                .height(8)
                                .style(theme::status_dot(accent)),
                            text(theme::truncate_text(&s.name, 18))
                                .size(12)
                                .font(font_semibold())
                                .wrapping(text::Wrapping::None)
                                .width(Length::Fill),
                            container(
                                text(badge)
                                    .size(9)
                                    .font(font_mono_semibold())
                                    .style(theme::text_color(accent))
                            )
                            .padding([1, 5])
                            .style(theme::tinted_pill(accent)),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                        text(theme::truncate_text(
                            &format!("{}@{}", s.username, s.host),
                            26
                        ))
                        .size(11)
                        .font(font_mono())
                        .wrapping(text::Wrapping::None)
                        .style(theme::dim_text),
                        text(theme::truncate_text(&s.group_name, 22))
                            .size(10)
                            .style(theme::dim_text),
                    ]
                    .spacing(5),
                )
                .on_press(Message::Open(s.id.clone()))
                .padding([11, 13])
                .width(Length::Fill)
                .style(theme::quick_card_button(accent));

                cards_row = cards_row.push(card);
            }
            if chunk.len() == 1 {
                cards_row = cards_row.push(Space::new().width(Length::Fill));
            }
            grid = grid.push(cards_row);
        }

        hero = hero.push(Space::new().height(8)).push(
            container(
                column![
                    text("ACCESO RÁPIDO")
                        .size(10)
                        .font(font_semibold())
                        .style(theme::dim_text),
                    grid,
                ]
                .spacing(10)
                .align_x(Alignment::Center),
            )
            .max_width(480),
        );
    }

    container(hero)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(24)
        .into()
}
