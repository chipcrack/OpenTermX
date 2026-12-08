use std::collections::BTreeMap;

use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Element, Length};
use opentermx_native::models::SessionRecord;

use super::icons::{icon, IconColor, IconKind};
use super::theme::{self, font_medium, font_mono, font_mono_semibold, font_semibold};
use super::{App, Message};

pub fn sidebar_rail(app: &App) -> Element<'_, Message> {
    let chevron = if app.preferences.sidebar_hidden {
        IconKind::ChevronRight
    } else {
        IconKind::ChevronLeft
    };
    container(
        button(
            container(icon(chevron, 11.0, IconColor::Dim))
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .on_press(Message::Sidebar)
        .width(14)
        .height(48)
        .padding(0)
        .style(theme::sidebar_rail_button),
    )
    .width(Length::Shrink)
    .height(Length::Fill)
    .center_y(Length::Fill)
    .into()
}

pub fn view(app: &App) -> Element<'_, Message> {
    let header = row![
        column![
            text("CONEXIONES")
                .size(10)
                .font(font_semibold())
                .style(theme::section_text),
            row![
                text("Sesiones SSH").size(15).font(font_semibold()),
                container(
                    text(format!("{}", app.sessions.len()))
                        .size(10)
                        .font(font_mono_semibold())
                        .style(theme::dim_text)
                )
                .padding([2, 7])
                .style(theme::chip_surface),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        ]
        .spacing(2),
        Space::new().width(Length::Fill),
        button(icon(IconKind::Plus, 14.0, IconColor::White))
            .on_press(Message::NewSession)
            .padding([7, 8])
            .style(theme::primary_button),
    ]
    .align_y(Alignment::Center);

    let mut search_row = row![
        icon(IconKind::Search, 14.0, IconColor::Dim),
        text_input("Buscar host, sesión o grupo…", &app.query)
            .on_input(Message::Query)
            .size(12)
            .padding([6, 4])
            .width(Length::Fill)
            .style(theme::borderless_field_style),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if !app.query.is_empty() {
        search_row = search_row.push(
            button(icon(IconKind::Close, 12.0, IconColor::Dim))
                .on_press(Message::ClearQuery)
                .padding([3, 4])
                .style(theme::ghost_button),
        );
    }

    let search_bar = container(search_row)
        .padding([2, 8])
        .width(Length::Fill)
        .style(theme::input_shell);

    let has_favorites = app.sessions.iter().any(|s| s.favorite);
    let mut top_controls = column![header, search_bar].spacing(10);

    if has_favorites {
        let fav_count = app.sessions.iter().filter(|s| s.favorite).count();
        let filter_bar = container(
            row![
                button(
                    text("Todas")
                        .size(11)
                        .font(if !app.favorites_only {
                            font_semibold()
                        } else {
                            font_medium()
                        })
                        .align_x(iced::alignment::Horizontal::Center)
                )
                .on_press(Message::SetFavoritesOnly(false))
                .padding([4, 8])
                .width(Length::Fill)
                .style(if !app.favorites_only {
                    theme::segment_active_button
                } else {
                    theme::segment_inactive_button
                }),
                button(
                    row![
                        icon(
                            IconKind::StarFilled,
                            11.0,
                            if app.favorites_only {
                                IconColor::Warning
                            } else {
                                IconColor::Dim
                            }
                        ),
                        text(format!("Favoritas ({fav_count})")).size(11).font(
                            if app.favorites_only {
                                font_semibold()
                            } else {
                                font_medium()
                            }
                        ),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center)
                )
                .on_press(Message::SetFavoritesOnly(true))
                .padding([4, 8])
                .width(Length::Fill)
                .style(if app.favorites_only {
                    theme::segment_active_button
                } else {
                    theme::segment_inactive_button
                }),
            ]
            .spacing(3),
        )
        .padding(3)
        .width(Length::Fill)
        .style(theme::segmented_shell);

        top_controls = top_controls.push(filter_bar);
    }

    let query = app.query.trim().to_lowercase();
    let mut grouped: BTreeMap<String, Vec<&SessionRecord>> = BTreeMap::new();
    for session in &app.sessions {
        if app.favorites_only && !session.favorite {
            continue;
        }
        if !query.is_empty() {
            let haystack = format!(
                "{} {} {} {} {} {}",
                session.name,
                session.host,
                session.username,
                session.group_name,
                session.environment,
                session.description
            )
            .to_lowercase();
            if !haystack.contains(&query) {
                continue;
            }
        }
        let group_key = if session.group_name.trim().is_empty() {
            "General".to_string()
        } else {
            session.group_name.clone()
        };
        grouped.entry(group_key).or_default().push(session);
    }

    let mut list = column![].spacing(4);
    let active_id = app.active_session();

    for (group_name, mut items) in grouped {
        items.sort_by(|a, b| {
            b.favorite
                .cmp(&a.favorite)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| a.host.to_lowercase().cmp(&b.host.to_lowercase()))
        });
        let expanded = !app.collapsed_groups.contains(&group_name);
        let group_header = button(
            row![
                icon(
                    if expanded {
                        IconKind::ChevronDown
                    } else {
                        IconKind::ChevronRight
                    },
                    12.0,
                    IconColor::Dim,
                ),
                icon(
                    if expanded {
                        IconKind::FolderOpen
                    } else {
                        IconKind::Folder
                    },
                    13.0,
                    IconColor::Soft,
                ),
                text(group_name.clone())
                    .size(11)
                    .font(font_semibold())
                    .style(theme::soft_text)
                    .width(Length::Fill),
                container(
                    text(format!("{}", items.len()))
                        .size(10)
                        .font(font_mono())
                        .style(theme::dim_text)
                )
                .padding([1, 6])
                .style(theme::chip_surface),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .on_press(Message::ToggleGroup(group_name.clone()))
        .padding([6, 6])
        .width(Length::Fill)
        .style(theme::ghost_button);

        list = list.push(group_header);

        if expanded {
            let mut group_items = column![].spacing(3);
            for s in items {
                let is_active = active_id == Some(s.id.as_str());
                let accent = theme::session_accent(s);
                let badge = theme::env_badge(&s.environment);
                let endpoint = if s.port == 22 {
                    format!("{}@{}", s.username, s.host)
                } else {
                    format!("{}@{}:{}", s.username, s.host, s.port)
                };

                let mut title_row = row![
                    text(theme::truncate_text(&s.name, 18))
                        .size(12)
                        .font(if is_active {
                            font_semibold()
                        } else {
                            font_medium()
                        })
                        .wrapping(text::Wrapping::None)
                        .width(Length::Fill),
                ]
                .spacing(5)
                .align_y(Alignment::Center);

                if s.favorite {
                    title_row = title_row.push(icon(IconKind::StarFilled, 11.0, IconColor::Warning));
                }

                title_row = title_row.push(
                    container(
                        text(badge)
                            .size(9)
                            .font(font_mono_semibold())
                            .style(theme::text_color(accent)),
                    )
                    .padding([1, 5])
                    .style(theme::tinted_pill(accent)),
                );

                let open_btn = button(
                    row![
                        container(Space::new())
                            .width(3)
                            .height(26)
                            .style(theme::accent_bar(accent)),
                        column![
                            title_row,
                            text(theme::truncate_text(&endpoint, 26))
                                .size(10)
                                .font(font_mono())
                                .wrapping(text::Wrapping::None)
                                .style(theme::dim_text),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::Open(s.id.clone()))
                .padding([6, 6])
                .width(Length::Fill)
                .style(if is_active {
                    theme::transparent_button
                } else {
                    theme::session_button
                });

                let edit_btn = button(icon(IconKind::Edit, 12.0, IconColor::Dim))
                    .on_press(Message::EditSession(s.id.clone()))
                    .padding([6, 6])
                    .style(theme::ghost_button);

                let row_card = container(
                    row![open_btn, edit_btn]
                        .spacing(2)
                        .align_y(Alignment::Center),
                )
                .padding([1, 2])
                .width(Length::Fill)
                .style(theme::session_row_shell(is_active, accent));

                group_items = group_items.push(row_card);
            }
            list = list.push(container(group_items).padding(iced::Padding {
                top: 0.0,
                right: 0.0,
                bottom: 6.0,
                left: 6.0,
            }));
        }
    }

    if app.sessions.is_empty() {
        list = list.push(
            container(
                column![
                    icon(IconKind::Server, 24.0, IconColor::Accent),
                    text("Aún no hay sesiones").size(13).font(font_semibold()),
                    text("Crea tu primera conexión SSH para comenzar.")
                        .size(11)
                        .style(theme::dim_text)
                        .align_x(iced::alignment::Horizontal::Center),
                    button(
                        row![
                            icon(IconKind::Plus, 13.0, IconColor::White),
                            text("Crear sesión").size(12).font(font_semibold()),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::NewSession)
                    .padding([7, 12])
                    .style(theme::primary_button),
                ]
                .spacing(8)
                .align_x(Alignment::Center),
            )
            .padding(18)
            .width(Length::Fill)
            .style(theme::inset_surface),
        );
    } else if list_is_empty(app, &query) {
        list = list.push(
            container(
                column![
                    text("Sin coincidencias").size(12).font(font_semibold()),
                    text("Prueba otro término o limpia el filtro.")
                        .size(11)
                        .style(theme::dim_text),
                ]
                .spacing(4)
                .align_x(Alignment::Center),
            )
            .padding(16)
            .width(Length::Fill)
            .style(theme::inset_surface),
        );
    }

    let body = column![
        top_controls,
        theme::hairline_h(),
        scrollable(list)
            .height(Length::Fill)
            .style(theme::slim_scrollable),
    ]
    .spacing(10)
    .height(Length::Fill);

    container(body)
        .padding(12)
        .width(276)
        .height(Length::Fill)
        .style(theme::panel_surface)
        .into()
}

fn list_is_empty(app: &App, query: &str) -> bool {
    !app.sessions.iter().any(|session| {
        if app.favorites_only && !session.favorite {
            return false;
        }
        if query.is_empty() {
            return true;
        }
        format!(
            "{} {} {} {} {} {}",
            session.name,
            session.host,
            session.username,
            session.group_name,
            session.environment,
            session.description
        )
        .to_lowercase()
        .contains(query)
    })
}
