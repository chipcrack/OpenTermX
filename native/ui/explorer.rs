use iced::widget::{
    button, checkbox, column, container, mouse_area, pick_list, row, scrollable, text, text_input,
    Space,
};
use iced::{Alignment, Element, Length};
use opentermx_native::sftp::Conflict;

use super::icons::{icon, IconColor, IconKind};
use super::theme::{self, font_medium, font_mono, font_mono_semibold, font_semibold};
use super::{App, Message};

pub fn view(app: &App) -> Element<'_, Message> {
    let available =
        app.active_session().is_some() && !app.listing && !app.remote_path.is_empty();
    let idle = available && app.transfer.is_none() && !app.working;

    let active_host = app
        .active_session()
        .and_then(|id| app.sessions.iter().find(|s| s.id == id))
        .map(|s| format!("{}@{}", s.username, s.host))
        .unwrap_or_else(|| "Sin sesión activa".to_string());

    let header = row![
        container(icon(IconKind::FolderOpen, 16.0, IconColor::Accent))
            .padding(7)
            .style(theme::tinted_pill(theme::rgb(0x3b, 0x82, 0xf6))),
        column![
            text("ARCHIVOS REMOTOS")
                .size(10)
                .font(font_semibold())
                .style(theme::section_text),
            text(active_host)
                .size(12)
                .font(font_mono_semibold())
                .wrapping(text::Wrapping::None),
        ]
        .spacing(1)
        .width(Length::Fill),
        button(icon(IconKind::Close, 13.0, IconColor::Dim))
            .on_press(Message::Sftp)
            .padding([6, 7])
            .style(theme::ghost_button),
    ]
    .spacing(9)
    .align_y(Alignment::Center);

    let nav_bar = row![
        button(icon(IconKind::Home, 14.0, IconColor::Soft))
            .on_press_maybe(available.then_some(Message::Home))
            .padding([6, 8])
            .style(theme::secondary_button),
        button(icon(IconKind::ArrowUp, 14.0, IconColor::Soft))
            .on_press_maybe(available.then_some(Message::Up))
            .padding([6, 8])
            .style(theme::secondary_button),
        button(icon(IconKind::Refresh, 14.0, IconColor::Soft))
            .on_press_maybe(app.active_session().is_some().then_some(Message::Refresh))
            .padding([6, 8])
            .style(theme::secondary_button),
        button(
            row![
                icon(IconKind::FolderPlus, 13.0, IconColor::Soft),
                text("Carpeta").size(11).font(font_medium()),
            ]
            .spacing(5)
            .align_y(Alignment::Center)
        )
        .on_press_maybe(idle.then_some(Message::NewDirectory))
        .padding([6, 9])
        .style(theme::secondary_button),
        Space::new().width(Length::Fill),
        checkbox(app.hidden)
            .label("Ocultos")
            .size(15)
            .text_size(11)
            .on_toggle(Message::Hidden)
            .style(theme::checkbox_style),
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    let path_input = text_input("/ruta/remota", &app.remote_draft)
        .on_input(Message::RemotePath)
        .on_submit(Message::Navigate(app.remote_draft.clone()))
        .font(font_mono())
        .size(12)
        .padding([7, 10])
        .style(theme::field_style);

    let breadcrumbs = build_breadcrumbs(&app.remote_path, available, app.crumbs_scroll_id.clone());

    let transfer_card = container(
        column![
            row![
                button(
                    row![
                        icon(IconKind::Upload, 13.0, IconColor::White),
                        text("Subir archivos").size(11).font(font_semibold()),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                )
                .on_press_maybe(idle.then_some(Message::Upload(false)))
                .padding([7, 10])
                .width(Length::Fill)
                .style(theme::primary_button),
                button(
                    row![
                        icon(IconKind::Folder, 13.0, IconColor::Soft),
                        text("Subir carpeta").size(11).font(font_medium()),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                )
                .on_press_maybe(idle.then_some(Message::Upload(true)))
                .padding([7, 10])
                .width(Length::Fill)
                .style(theme::secondary_button),
            ]
            .spacing(6),
            row![
                button(
                    row![
                        icon(
                            IconKind::Download,
                            13.0,
                            if app.selected.is_empty() {
                                IconColor::Dim
                            } else {
                                IconColor::White
                            }
                        ),
                        text(format!("Descargar ({})", app.selected.len()))
                            .size(11)
                            .font(font_semibold()),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center)
                )
                .on_press_maybe((idle && !app.selected.is_empty()).then_some(Message::Download))
                .padding([6, 10])
                .width(Length::Fill)
                .style(if app.selected.is_empty() {
                    theme::secondary_button
                } else {
                    theme::primary_button
                }),
                button(icon(IconKind::Edit, 13.0, IconColor::Soft))
                    .on_press_maybe((idle && app.selected.len() == 1).then_some(Message::Rename))
                    .padding([6, 9])
                    .style(theme::secondary_button),
                button(icon(IconKind::Trash, 13.0, IconColor::Danger))
                    .on_press_maybe(
                        (idle && !app.selected.is_empty()).then_some(Message::DeleteRemote)
                    )
                    .padding([6, 9])
                    .style(theme::danger_button),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(6),
    )
    .padding(9)
    .width(Length::Fill)
    .style(theme::inset_surface);

    let filters_row = row![
        pick_list(
            [Conflict::Skip, Conflict::Overwrite, Conflict::Fail],
            Some(app.conflict),
            Message::Conflict,
        )
        .text_size(11)
        .padding([5, 8])
        .width(Length::Fill)
        .style(theme::pick_list_style)
        .menu_style(theme::menu_style),
        pick_list(
            [
                "Nombre".to_string(),
                "Tamaño".to_string(),
                "Fecha".to_string(),
            ],
            Some(app.sort.clone()),
            Message::Sort,
        )
        .text_size(11)
        .padding([5, 8])
        .width(Length::Fixed(104.0))
        .style(theme::pick_list_style)
        .menu_style(theme::menu_style),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let mut entries: Vec<_> = app
        .entries
        .iter()
        .filter(|e| app.hidden || !e.name.starts_with('.'))
        .collect();
    entries.sort_by(|a, b| {
        b.directory
            .cmp(&a.directory)
            .then_with(|| match app.sort.as_str() {
                "Tamaño" => b.size.cmp(&a.size),
                "Fecha" => b.modified.cmp(&a.modified),
                _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            })
    });

    let table_header = container(
        row![
            text(format!("ELEMENTOS ({})", entries.len()))
                .size(9)
                .font(font_semibold())
                .style(theme::dim_text),
            Space::new().width(Length::Fill),
            text("TAMAÑO · FECHA")
                .size(9)
                .font(font_semibold())
                .style(theme::dim_text),
        ]
        .align_y(Alignment::Center),
    )
    .padding([5, 10])
    .width(Length::Fill)
    .style(theme::list_header);

    let mut list = column![].spacing(3);
    for entry in entries {
        let path = entry.path.clone();
        let (entry_icon, entry_color) = if entry.symlink {
            (IconKind::Symlink, IconColor::Fixed(theme::rgb(0xa8, 0x55, 0xf7)))
        } else if entry.directory {
            (IconKind::Folder, IconColor::Fixed(theme::rgb(0xf5, 0x9e, 0x0b)))
        } else {
            (IconKind::File, IconColor::Soft)
        };

        let date = chrono::DateTime::from_timestamp(entry.modified as i64, 0)
            .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_default();
        let size_text = if entry.directory {
            "Carpeta".to_string()
        } else {
            theme::format_bytes(entry.size)
        };
        let selected = app.selected.contains(&entry.path);

        let item_btn = button(
            row![
                icon(entry_icon, 15.0, entry_color),
                column![
                    text(theme::truncate_text(&entry.name, 34))
                        .size(12)
                        .font(if entry.directory {
                            font_semibold()
                        } else {
                            font_medium()
                        })
                        .wrapping(text::Wrapping::None),
                    row![
                        text(size_text)
                            .size(10)
                            .font(font_mono())
                            .style(theme::dim_text),
                        text("·").size(10).style(theme::dim_text),
                        text(date)
                            .size(10)
                            .font(font_mono())
                            .style(theme::dim_text),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                ]
                .spacing(2)
                .width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .on_press(if entry.directory {
            Message::Navigate(entry.path.clone())
        } else {
            Message::Selected(entry.path.clone(), !selected)
        })
        .width(Length::Fill)
        .padding([6, 8])
        .style(if selected {
            theme::file_selected_button
        } else {
            theme::file_button
        });

        let row_item = row![
            checkbox(selected)
                .size(15)
                .on_toggle(move |value| Message::Selected(path.clone(), value))
                .style(theme::checkbox_style),
            item_btn,
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        list = list.push(row_item);
    }

    if app.listing {
        list = list.push(
            container(
                column![
                    icon(IconKind::Refresh, 20.0, IconColor::Accent),
                    text("Leyendo directorio…").size(12).font(font_semibold()),
                    text("Estableciendo el canal SFTP")
                        .size(11)
                        .style(theme::dim_text),
                ]
                .spacing(5)
                .align_x(Alignment::Center),
            )
            .padding(20)
            .width(Length::Fill)
            .style(theme::inset_surface),
        );
    } else if app.active_session().is_none() {
        list = list.push(
            container(
                column![
                    icon(IconKind::Server, 20.0, IconColor::Dim),
                    text("Sin conexión activa").size(12).font(font_semibold()),
                    text("Abre una sesión SSH para explorar archivos remotos.")
                        .size(11)
                        .style(theme::dim_text)
                        .align_x(iced::alignment::Horizontal::Center),
                ]
                .spacing(5)
                .align_x(Alignment::Center),
            )
            .padding(20)
            .width(Length::Fill)
            .style(theme::inset_surface),
        );
    } else if app.entries.is_empty() {
        list = list.push(
            container(
                column![
                    icon(IconKind::FolderOpen, 20.0, IconColor::Dim),
                    text("Carpeta vacía").size(12).font(font_semibold()),
                    text("No hay elementos para mostrar.")
                        .size(11)
                        .style(theme::dim_text),
                ]
                .spacing(5)
                .align_x(Alignment::Center),
            )
            .padding(20)
            .width(Length::Fill)
            .style(theme::inset_surface),
        );
    }

    let mut content = column![header, theme::hairline_h(), nav_bar, path_input].spacing(8);

    if let Some(crumbs) = breadcrumbs {
        content = content.push(crumbs);
    }

    content = content
        .push(transfer_card)
        .push(filters_row)
        .push(table_header)
        .push(
            scrollable(list)
                .height(Length::Fill)
                .style(theme::slim_scrollable),
        )
        .push(theme::hairline_h())
        .push(
            row![
                button(
                    text("Seleccionar todo")
                        .size(11)
                        .font(font_medium())
                )
                .on_press(Message::SelectAll)
                .padding([5, 9])
                .style(theme::ghost_button),
                Space::new().width(Length::Fill),
                container(
                    text(format!("{} seleccionados", app.selected.len()))
                        .size(10)
                        .font(font_mono_semibold())
                        .style(theme::dim_text)
                )
                .padding([3, 8])
                .style(theme::chip_surface),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .push(
            text("Los enlaces simbólicos y archivos especiales se omiten al transferir.")
                .size(10)
                .style(theme::dim_text),
        );

    container(content)
        .padding(12)
        .width(400)
        .height(Length::Fill)
        .style(theme::panel_surface)
        .into()
}

fn build_breadcrumbs<'a>(
    remote_path: &str,
    available: bool,
    scroll_id: iced::widget::Id,
) -> Option<Element<'a, Message>> {
    if remote_path.is_empty() {
        return None;
    }
    let mut crumbs = row![].spacing(3).align_y(Alignment::Center);
    crumbs = crumbs.push(
        button(text("/").size(11).font(font_mono_semibold()))
            .on_press_maybe(available.then_some(Message::Navigate("/".into())))
            .padding([2, 6])
            .style(theme::ghost_button),
    );
    let mut accum = String::new();
    for part in remote_path.split('/').filter(|s| !s.is_empty()) {
        accum.push('/');
        accum.push_str(part);
        let target = accum.clone();
        crumbs = crumbs
            .push(icon(IconKind::ChevronRight, 10.0, IconColor::Dim))
            .push(
                button(text(part.to_string()).size(11).font(font_mono()))
                    .on_press_maybe(available.then_some(Message::Navigate(target)))
                    .padding([2, 6])
                    .style(theme::ghost_button),
            );
    }

    Some(
        mouse_area(
            scrollable(crumbs)
                .id(scroll_id.clone())
                .direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::new().width(3).scroller_width(3),
                ))
                .style(theme::slim_scrollable)
                .width(Length::Fill),
        )
        .on_scroll(move |delta| Message::ScrollHorizontal(scroll_id.clone(), delta))
        .into(),
    )
}
