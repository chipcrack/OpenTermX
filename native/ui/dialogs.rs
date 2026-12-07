use iced::widget::{button, checkbox, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Element, Length};
use opentermx_native::updater;

use super::icons::{icon, IconColor, IconKind};
use super::theme::{self, font_medium, font_mono, font_mono_semibold, font_semibold};
use super::{App, Dialog, Form, FormKind, Message, PrivacyAction};

pub fn dialog_width(dialog: &Dialog) -> f32 {
    match dialog {
        Dialog::Remote { .. } => 430.0,
        Dialog::Credentials => 640.0,
        Dialog::PrivacyConfig { .. } => 470.0,
        Dialog::PrivacyPrompt { .. } => 430.0,
        Dialog::ExportVault { .. } => 490.0,
        Dialog::ImportVault { .. } => 460.0,
        Dialog::Update => 540.0,
        Dialog::Form(f) => match f.kind {
            FormKind::Session => 600.0,
            FormKind::Credential => 520.0,
        },
    }
}

pub fn view<'a>(app: &'a App, dialog: &'a Dialog) -> Element<'a, Message> {
    let (kicker, title, subtitle) = match dialog {
        Dialog::Credentials => (
            "CREDENCIALES Y BÓVEDA",
            "Accesos guardados",
            "Administra identidades reutilizables, privacidad y respaldos cifrados.",
        ),
        Dialog::PrivacyConfig { .. } => (
            "PRIVACIDAD",
            "Clave de privacidad",
            "Se solicitará únicamente al revelar contraseñas o exportar respaldos.",
        ),
        Dialog::PrivacyPrompt { action, .. } => (
            "VERIFICACIÓN",
            "Introduce tu clave de privacidad",
            match action {
                PrivacyAction::RevealCredential(_) | PrivacyAction::RevealFormPassword(_) => {
                    "Confirma tu clave para mostrar la contraseña en pantalla."
                }
                PrivacyAction::OpenExport => {
                    "Confirma tu clave para exportar sesiones y credenciales."
                }
            },
        ),
        Dialog::ExportVault { .. } => (
            "EXPORTAR ESPACIO DE TRABAJO",
            "Crear respaldo",
            "Elige entre un respaldo cifrado (.otxvault) o JSON clásico.",
        ),
        Dialog::ImportVault { .. } => (
            "IMPORTAR RESPALDO CIFRADO",
            "Desbloquear archivo .otxvault",
            "Introduce la contraseña con la que se protegió este respaldo.",
        ),
        Dialog::Remote { rename, .. } => (
            "SFTP",
            if rename.is_some() {
                "Renombrar elemento"
            } else {
                "Crear carpeta remota"
            },
            if rename.is_some() {
                "Introduce el nuevo nombre en el directorio actual."
            } else {
                "Se creará dentro del directorio remoto abierto."
            },
        ),
        Dialog::Update => (
            "ACTUALIZACIÓN DISPONIBLE",
            "Nueva versión de OpenTermX",
            "Tus sesiones, credenciales y claves conocidas se conservan intactas.",
        ),
        Dialog::Form(f) => match f.kind {
            FormKind::Session => (
                "SESIÓN SSH",
                if f.id.is_some() {
                    "Editar sesión"
                } else {
                    "Nueva sesión"
                },
                "Configura una conexión SSH con autenticación manual o credencial guardada.",
            ),
            FormKind::Credential => (
                "CREDENCIAL",
                if f.id.is_some() {
                    "Editar credencial"
                } else {
                    "Nueva credencial"
                },
                "Guarda usuario y contraseña para reutilizarlos en múltiples sesiones.",
            ),
        },
    };

    let header = row![
        column![
            text(kicker)
                .size(10)
                .font(font_semibold())
                .style(theme::section_text),
            text(title).size(20).font(font_semibold()),
            text(subtitle).size(12).style(theme::dim_text),
        ]
        .spacing(3)
        .width(Length::Fill),
        button(icon(IconKind::Close, 14.0, IconColor::Dim))
            .on_press_maybe((!app.working && !app.updating).then_some(Message::Dismiss))
            .padding([6, 7])
            .style(theme::ghost_button),
    ]
    .spacing(12)
    .align_y(Alignment::Start);

    let (body, footer) = match dialog {
        Dialog::Credentials => credentials_dialog(app),
        Dialog::PrivacyConfig {
            current,
            new_pin,
            confirm_pin,
            error,
        } => privacy_config_dialog(app, current, new_pin, confirm_pin, error),
        Dialog::PrivacyPrompt { input, error, .. } => privacy_prompt_dialog(app, input, error),
        Dialog::ExportVault {
            encrypted,
            password,
            confirm,
            error,
        } => export_vault_dialog(app, *encrypted, password, confirm, error),
        Dialog::ImportVault {
            path,
            password,
            error,
            ..
        } => import_vault_dialog(app, path, password, error),
        Dialog::Remote { value, .. } => remote_dialog(app, value),
        Dialog::Update => update_dialog(app),
        Dialog::Form(form) => form_dialog(app, form),
    };

    let mut content = column![header, theme::hairline_h(), body].spacing(14);

    if app.working {
        content = content.push(
            row![
                icon(IconKind::Refresh, 13.0, IconColor::Accent),
                text("Procesando cambios…")
                    .size(12)
                    .font(font_medium())
                    .style(theme::accent_text),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        );
    }

    if !app.notice.is_empty() {
        content = content.push(
            container(
                row![
                    icon(
                        if app.notice_is_error {
                            IconKind::Warning
                        } else {
                            IconKind::Info
                        },
                        14.0,
                        if app.notice_is_error {
                            IconColor::Danger
                        } else {
                            IconColor::Accent
                        }
                    ),
                    scrollable(text(&app.notice).size(12))
                        .height(Length::Shrink)
                        .style(theme::slim_scrollable)
                        .width(Length::Fill),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([8, 11])
            .width(Length::Fill)
            .style(theme::notice_bar(app.notice_is_error)),
        );
    }

    content = content.push(theme::hairline_h()).push(footer);
    content.into()
}

fn credentials_dialog(app: &App) -> (Element<'_, Message>, Element<'_, Message>) {
    let has_privacy_pin = app.preferences.privacy_pin_hash.is_some();

    let vault_badge = if app.db_encrypted {
        container(
            row![
                icon(IconKind::Check, 12.0, IconColor::Fixed(theme::rgb(0x10, 0xb9, 0x81))),
                text("BD cifrada (AES-256 · Llavero del SO)")
                    .size(11)
                    .font(font_medium()),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([5, 10])
        .style(theme::tinted_pill(theme::rgb(0x10, 0xb9, 0x81)))
    } else {
        container(
            row![
                icon(IconKind::Warning, 12.0, IconColor::Warning),
                text("Llavero del SO no disponible")
                    .size(11)
                    .font(font_medium()),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([5, 10])
        .style(theme::tinted_pill(theme::rgb(0xf5, 0x9e, 0x0b)))
    };

    let security_bar = container(
        row![
            vault_badge,
            Space::new().width(Length::Fill),
            button(
                row![
                    icon(
                        IconKind::Key,
                        12.0,
                        if has_privacy_pin {
                            IconColor::Fixed(theme::rgb(0x10, 0xb9, 0x81))
                        } else {
                            IconColor::Soft
                        }
                    ),
                    text(if has_privacy_pin {
                        "Clave de privacidad: Activa"
                    } else {
                        "Configurar clave de privacidad"
                    })
                    .size(11)
                    .font(font_medium()),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
            )
            .on_press_maybe((!app.working).then_some(Message::OpenPrivacyConfig))
            .padding([6, 10])
            .style(theme::secondary_button),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([8, 10])
    .width(Length::Fill)
    .style(theme::inset_surface);

    let toolbar = row![
        button(
            row![
                icon(IconKind::Plus, 13.0, IconColor::White),
                text("Nueva credencial").size(12).font(font_semibold()),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .on_press(Message::EditCredential(String::new()))
        .padding([7, 12])
        .style(theme::primary_button),
        Space::new().width(Length::Fill),
        button(
            row![
                icon(IconKind::Import, 13.0, IconColor::Soft),
                text("Importar").size(12).font(font_medium()),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .on_press_maybe((!app.working).then_some(Message::Import))
        .padding([7, 11])
        .style(theme::secondary_button),
        button(
            row![
                icon(IconKind::Export, 13.0, IconColor::Soft),
                text("Exportar").size(12).font(font_medium()),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .on_press_maybe((!app.working).then_some(Message::Export))
        .padding([7, 11])
        .style(theme::secondary_button),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut list = column![].spacing(7);
    for credential in &app.credentials {
        let is_revealed = app.revealed_credentials.contains(&credential.id);
        let mut details = column![
            text(&credential.label).size(13).font(font_semibold()),
            text(&credential.username)
                .size(11)
                .font(font_mono())
                .style(theme::dim_text),
        ]
        .spacing(2)
        .width(Length::Fill);

        if !credential.note.trim().is_empty() {
            details = details.push(
                text(&credential.note)
                    .size(11)
                    .style(theme::dim_text),
            );
        }

        if is_revealed {
            details = details.push(
                container(
                    row![
                        text(&credential.password)
                            .size(12)
                            .font(font_mono_semibold())
                            .width(Length::Fill),
                        button(
                            row![
                                icon(IconKind::Copy, 11.0, IconColor::Soft),
                                text("Copiar").size(10).font(font_medium()),
                            ]
                            .spacing(4)
                            .align_y(Alignment::Center)
                        )
                        .on_press(Message::CopyCredentialPassword(credential.id.clone()))
                        .padding([3, 7])
                        .style(theme::secondary_button),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([5, 8])
                .width(Length::Fill)
                .style(theme::inset_surface),
            );
        }

        let card = container(
            row![
                container(icon(IconKind::Key, 15.0, IconColor::Accent))
                    .padding(8)
                    .style(theme::tinted_pill(theme::rgb(0x3b, 0x82, 0xf6))),
                details,
                button(
                    row![
                        icon(
                            if is_revealed {
                                IconKind::EyeOff
                            } else {
                                IconKind::Eye
                            },
                            12.0,
                            IconColor::Soft
                        ),
                        text(if is_revealed { "Ocultar" } else { "Ver" })
                            .size(11)
                            .font(font_medium())
                            .style(theme::soft_text),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center)
                )
                .on_press(Message::RequestRevealCredential(credential.id.clone()))
                .padding([5, 9])
                .style(theme::secondary_button),
                button(
                    row![
                        icon(IconKind::Edit, 12.0, IconColor::Soft),
                        text("Editar")
                            .size(11)
                            .font(font_medium())
                            .style(theme::soft_text),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center)
                )
                .on_press(Message::EditCredential(credential.id.clone()))
                .padding([5, 9])
                .style(theme::secondary_button),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([10, 12])
        .style(theme::chip_surface);

        list = list.push(card);
    }

    if app.credentials.is_empty() {
        list = list.push(
            container(
                column![
                    icon(IconKind::Key, 22.0, IconColor::Dim),
                    text("Aún no hay credenciales guardadas")
                        .size(13)
                        .font(font_semibold()),
                    text("Crea una credencial reutilizable o importa un respaldo (.otxvault / .json).")
                        .size(11)
                        .style(theme::dim_text),
                ]
                .spacing(6)
                .align_x(Alignment::Center),
            )
            .padding(24)
            .width(Length::Fill)
            .style(theme::inset_surface),
        );
    }

    let body = column![
        security_bar,
        toolbar,
        scrollable(list)
            .height(Length::Fixed(310.0))
            .style(theme::slim_scrollable),
    ]
    .spacing(12)
    .into();

    let footer = row![
        text(format!(
            "{} credencial{} · {} sesión{}",
            app.credentials.len(),
            if app.credentials.len() == 1 { "" } else { "es" },
            app.sessions.len(),
            if app.sessions.len() == 1 { "" } else { "es" },
        ))
        .size(11)
        .style(theme::dim_text),
        Space::new().width(Length::Fill),
        button(text("Cerrar").size(12).font(font_medium()))
            .on_press_maybe((!app.working).then_some(Message::Dismiss))
            .padding([7, 14])
            .style(theme::secondary_button),
    ]
    .align_y(Alignment::Center)
    .into();

    (body, footer)
}

fn privacy_config_dialog<'a>(
    app: &'a App,
    current: &'a str,
    new_pin: &'a str,
    confirm_pin: &'a str,
    error: &'a str,
) -> (Element<'a, Message>, Element<'a, Message>) {
    let has_existing = app.preferences.privacy_pin_hash.is_some();
    let mut fields = column![].spacing(10);

    if has_existing {
        fields = fields.push(
            column![
                text("Clave actual")
                    .size(11)
                    .font(font_semibold())
                    .style(theme::soft_text),
                text_input("Introduce tu clave actual", current)
                    .on_input(|v| Message::Field("current".into(), v))
                    .secure(true)
                    .size(13)
                    .padding([9, 11])
                    .style(theme::field_style),
            ]
            .spacing(5),
        );
    }

    fields = fields
        .push(
            column![
                text(if has_existing {
                    "Nueva clave de privacidad"
                } else {
                    "Clave de privacidad (mín. 4 caracteres)"
                })
                .size(11)
                .font(font_semibold())
                .style(theme::soft_text),
                text_input("Ej. PIN o contraseña corta", new_pin)
                    .on_input(|v| Message::Field("new_pin".into(), v))
                    .secure(true)
                    .size(13)
                    .padding([9, 11])
                    .style(theme::field_style),
            ]
            .spacing(5),
        )
        .push(
            column![
                text("Confirmar clave")
                    .size(11)
                    .font(font_semibold())
                    .style(theme::soft_text),
                text_input("Repite la clave", confirm_pin)
                    .on_input(|v| Message::Field("confirm_pin".into(), v))
                    .on_submit(Message::SavePrivacyConfig)
                    .secure(true)
                    .size(13)
                    .padding([9, 11])
                    .style(theme::field_style),
            ]
            .spacing(5),
        );

    if !error.is_empty() {
        fields = fields.push(
            container(text(error).size(12))
                .padding([7, 10])
                .width(Length::Fill)
                .style(theme::notice_bar(true)),
        );
    }

    let mut footer_row = row![].spacing(8).align_y(Alignment::Center);
    if has_existing {
        footer_row = footer_row.push(
            button(text("Desactivar clave").size(12).font(font_medium()))
                .on_press(Message::RemovePrivacyConfig)
                .padding([7, 12])
                .style(theme::danger_button),
        );
    }
    footer_row = footer_row
        .push(Space::new().width(Length::Fill))
        .push(
            button(text("Volver").size(12).font(font_medium()))
                .on_press(Message::Credentials)
                .padding([7, 14])
                .style(theme::ghost_button),
        )
        .push(
            button(
                row![
                    icon(IconKind::Check, 13.0, IconColor::White),
                    text("Guardar").size(12).font(font_semibold()),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .on_press(Message::SavePrivacyConfig)
            .padding([7, 16])
            .style(theme::primary_button),
        );

    (fields.into(), footer_row.into())
}

fn privacy_prompt_dialog<'a>(
    _app: &'a App,
    input: &'a str,
    error: &'a str,
) -> (Element<'a, Message>, Element<'a, Message>) {
    let mut body = column![
        text("Clave de privacidad")
            .size(11)
            .font(font_semibold())
            .style(theme::soft_text),
        text_input("Introduce tu clave de privacidad", input)
            .on_input(|v| Message::Field("pin".into(), v))
            .on_submit(Message::SubmitPrivacyPrompt)
            .secure(true)
            .size(13)
            .padding([9, 11])
            .style(theme::field_style),
    ]
    .spacing(6);

    if !error.is_empty() {
        body = body.push(
            container(text(error).size(12))
                .padding([7, 10])
                .width(Length::Fill)
                .style(theme::notice_bar(true)),
        );
    }

    let footer = row![
        Space::new().width(Length::Fill),
        button(text("Cancelar").size(12).font(font_medium()))
            .on_press(Message::Credentials)
            .padding([7, 14])
            .style(theme::ghost_button),
        button(
            row![
                icon(IconKind::Check, 13.0, IconColor::White),
                text("Desbloquear").size(12).font(font_semibold()),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .on_press(Message::SubmitPrivacyPrompt)
        .padding([7, 16])
        .style(theme::primary_button),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    (body.into(), footer.into())
}

fn export_vault_dialog<'a>(
    app: &'a App,
    encrypted: bool,
    password: &'a str,
    confirm: &'a str,
    error: &'a str,
) -> (Element<'a, Message>, Element<'a, Message>) {
    let mode_selector = row![
        button(
            text("Cifrado (.otxvault · Recomendado)")
                .size(12)
                .font(font_medium())
        )
        .on_press(Message::SetExportEncrypted(true))
        .padding([7, 12])
        .width(Length::Fill)
        .style(if encrypted {
            theme::primary_button
        } else {
            theme::secondary_button
        }),
        button(text("JSON sin cifrar").size(12).font(font_medium()))
            .on_press(Message::SetExportEncrypted(false))
            .padding([7, 12])
            .width(Length::Fill)
            .style(if !encrypted {
                theme::primary_button
            } else {
                theme::secondary_button
            }),
    ]
    .spacing(8);

    let mut body = column![mode_selector].spacing(12);

    if encrypted {
        body = body
            .push(
                text("Protege el archivo con Argon2id + AES-256-GCM. Úsalo para llevar tus sesiones a otra computadora de forma segura.")
                    .size(11)
                    .style(theme::dim_text),
            )
            .push(
                column![
                    text("Contraseña del respaldo (mín. 4 caracteres)")
                        .size(11)
                        .font(font_semibold())
                        .style(theme::soft_text),
                    text_input("Introduce una contraseña para este archivo", password)
                        .on_input(|v| Message::Field("password".into(), v))
                        .secure(true)
                        .size(13)
                        .padding([9, 11])
                        .style(theme::field_style),
                ]
                .spacing(5),
            )
            .push(
                column![
                    text("Confirmar contraseña")
                        .size(11)
                        .font(font_semibold())
                        .style(theme::soft_text),
                    text_input("Repite la contraseña", confirm)
                        .on_input(|v| Message::Field("confirm".into(), v))
                        .on_submit(Message::SubmitExportVault)
                        .secure(true)
                        .size(13)
                        .padding([9, 11])
                        .style(theme::field_style),
                ]
                .spacing(5),
            );
    } else {
        body = body.push(
            container(
                row![
                    icon(IconKind::Warning, 14.0, IconColor::Warning),
                    text("Atención: el archivo JSON contendrá las contraseñas en texto plano. Guárdalo en un lugar seguro y elimínalo tras importarlo.")
                        .size(11),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([9, 11])
            .width(Length::Fill)
            .style(theme::tinted_pill(theme::rgb(0xf5, 0x9e, 0x0b))),
        );
    }

    if !error.is_empty() {
        body = body.push(
            container(text(error).size(12))
                .padding([7, 10])
                .width(Length::Fill)
                .style(theme::notice_bar(true)),
        );
    }

    let footer = row![
        Space::new().width(Length::Fill),
        button(text("Cancelar").size(12).font(font_medium()))
            .on_press_maybe((!app.working).then_some(Message::Credentials))
            .padding([7, 14])
            .style(theme::ghost_button),
        button(
            row![
                icon(IconKind::Export, 13.0, IconColor::White),
                text(if encrypted {
                    "Exportar cifrado"
                } else {
                    "Exportar JSON"
                })
                .size(12)
                .font(font_semibold()),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .on_press_maybe((!app.working).then_some(Message::SubmitExportVault))
        .padding([7, 16])
        .style(theme::primary_button),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    (body.into(), footer.into())
}

fn import_vault_dialog<'a>(
    app: &'a App,
    path: &'a std::path::Path,
    password: &'a str,
    error: &'a str,
) -> (Element<'a, Message>, Element<'a, Message>) {
    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("respaldo.otxvault");

    let mut body = column![
        container(
            row![
                icon(IconKind::Key, 13.0, IconColor::Accent),
                text(filename).size(12).font(font_mono()),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([8, 10])
        .width(Length::Fill)
        .style(theme::inset_surface),
        column![
            text("Contraseña del respaldo")
                .size(11)
                .font(font_semibold())
                .style(theme::soft_text),
            text_input("Introduce la contraseña del archivo", password)
                .on_input(|v| Message::Field("password".into(), v))
                .on_submit(Message::SubmitImportVault)
                .secure(true)
                .size(13)
                .padding([9, 11])
                .style(theme::field_style),
        ]
        .spacing(5),
    ]
    .spacing(10);

    if !error.is_empty() {
        body = body.push(
            container(text(error).size(12))
                .padding([7, 10])
                .width(Length::Fill)
                .style(theme::notice_bar(true)),
        );
    }

    let footer = row![
        Space::new().width(Length::Fill),
        button(text("Cancelar").size(12).font(font_medium()))
            .on_press_maybe((!app.working).then_some(Message::Credentials))
            .padding([7, 14])
            .style(theme::ghost_button),
        button(
            row![
                icon(IconKind::Import, 13.0, IconColor::White),
                text("Descifrar e importar").size(12).font(font_semibold()),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .on_press_maybe((!app.working).then_some(Message::SubmitImportVault))
        .padding([7, 16])
        .style(theme::primary_button),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    (body.into(), footer.into())
}

fn remote_dialog<'a>(app: &'a App, value: &'a str) -> (Element<'a, Message>, Element<'a, Message>) {
    let body = column![
        text("Nombre")
            .size(11)
            .font(font_semibold())
            .style(theme::soft_text),
        text_input("Ej. logs-2026", value)
            .on_input(|v| Message::Field("name".into(), v))
            .on_submit(Message::RemoteApply)
            .font(font_mono())
            .size(13)
            .padding([9, 11])
            .style(theme::field_style),
    ]
    .spacing(6)
    .into();

    let footer = row![
        Space::new().width(Length::Fill),
        button(text("Cancelar").size(12).font(font_medium()))
            .on_press_maybe((!app.working).then_some(Message::Dismiss))
            .padding([7, 14])
            .style(theme::ghost_button),
        button(
            row![
                icon(IconKind::Check, 13.0, IconColor::White),
                text("Aplicar").size(12).font(font_semibold()),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .on_press_maybe((!app.working).then_some(Message::RemoteApply))
        .padding([7, 16])
        .style(theme::primary_button),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into();

    (body, footer)
}

fn form_dialog<'a>(app: &'a App, f: &'a Form) -> (Element<'a, Message>, Element<'a, Message>) {
    let form_body: Element<'a, Message> = match f.kind {
        FormKind::Session => session_form_body(app, f),
        FormKind::Credential => credential_form_body(f),
    };

    let scrollable_body = scrollable(form_body)
        .height(Length::Fixed(match f.kind {
            FormKind::Session => 430.0,
            FormKind::Credential => 310.0,
        }))
        .style(theme::slim_scrollable)
        .into();

    let mut footer = row![].spacing(8).align_y(Alignment::Center);
    if f.id.is_some() {
        footer = footer.push(
            button(
                row![
                    icon(IconKind::Trash, 13.0, IconColor::Danger),
                    text("Eliminar").size(12).font(font_medium()),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
            )
            .on_press_maybe((!app.working).then_some(Message::DeleteRecord))
            .padding([7, 12])
            .style(theme::danger_button),
        );
    }

    footer = footer
        .push(Space::new().width(Length::Fill))
        .push(
            button(text("Cancelar").size(12).font(font_medium()))
                .on_press_maybe((!app.working).then_some(Message::Dismiss))
                .padding([7, 14])
                .style(theme::ghost_button),
        )
        .push(
            button(
                row![
                    icon(IconKind::Check, 13.0, IconColor::White),
                    text("Guardar cambios").size(12).font(font_semibold()),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
            )
            .on_press_maybe((!app.working).then_some(Message::Save))
            .padding([7, 16])
            .style(theme::primary_button),
        );

    (scrollable_body, footer.into())
}

fn labeled_input<'a>(
    label: &'a str,
    placeholder: &'a str,
    key: &'static str,
    value: &'a str,
    mono: bool,
) -> Element<'a, Message> {
    let mut input = text_input(placeholder, value)
        .on_input(move |v| Message::Field(key.into(), v))
        .size(12)
        .padding([8, 10])
        .style(theme::field_style);
    if mono {
        input = input.font(font_mono());
    }
    column![
        text(label)
            .size(11)
            .font(font_semibold())
            .style(theme::soft_text),
        input,
    ]
    .spacing(5)
    .width(Length::Fill)
    .into()
}

fn password_field<'a>(
    label: &'a str,
    placeholder: &'a str,
    value: &'a str,
    reveal: bool,
) -> Element<'a, Message> {
    column![
        text(label)
            .size(11)
            .font(font_semibold())
            .style(theme::soft_text),
        row![
            text_input(placeholder, value)
                .secure(!reveal)
                .on_input(|v| Message::Field("password".into(), v))
                .size(12)
                .padding([8, 10])
                .width(Length::Fill)
                .style(theme::field_style),
            button(icon(
                if reveal {
                    IconKind::EyeOff
                } else {
                    IconKind::Eye
                },
                14.0,
                IconColor::Soft
            ))
            .on_press(Message::Reveal(!reveal))
            .padding([8, 10])
            .style(theme::secondary_button),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    ]
    .spacing(5)
    .width(Length::Fill)
    .into()
}

fn session_form_body<'a>(app: &'a App, f: &'a Form) -> Element<'a, Message> {
    let val = |k: &str| f.values.get(k).map(String::as_str).unwrap_or("");
    let auth = val("auth");
    let env = val("environment");
    let color_val = val("color");

    let host_port = row![
        container(labeled_input(
            "Host o dirección IP",
            "ej. 10.0.1.24 o api.midominio.com",
            "host",
            val("host"),
            true
        ))
        .width(Length::FillPortion(3)),
        container(labeled_input("Puerto", "22", "port", val("port"), true))
            .width(Length::FillPortion(1)),
    ]
    .spacing(10);

    let auth_toggle = column![
        text("Método de autenticación")
            .size(11)
            .font(font_semibold())
            .style(theme::soft_text),
        container(
            row![
                button(
                    text("Contraseña manual")
                        .size(12)
                        .font(if auth != "credential" {
                            font_semibold()
                        } else {
                            font_medium()
                        })
                        .align_x(iced::alignment::Horizontal::Center)
                )
                .on_press(Message::Field("auth".into(), "manual".into()))
                .padding([6, 10])
                .width(Length::Fill)
                .style(if auth != "credential" {
                    theme::segment_active_button
                } else {
                    theme::segment_inactive_button
                }),
                button(
                    text("Credencial guardada")
                        .size(12)
                        .font(if auth == "credential" {
                            font_semibold()
                        } else {
                            font_medium()
                        })
                        .align_x(iced::alignment::Horizontal::Center)
                )
                .on_press(Message::Field("auth".into(), "credential".into()))
                .padding([6, 10])
                .width(Length::Fill)
                .style(if auth == "credential" {
                    theme::segment_active_button
                } else {
                    theme::segment_inactive_button
                }),
            ]
            .spacing(4)
        )
        .padding(3)
        .width(Length::Fill)
        .style(theme::segmented_shell),
    ]
    .spacing(5);

    let mut form = column![
        labeled_input("Nombre de la sesión", "ej. Producción API", "name", val("name"), false),
        host_port,
        auth_toggle,
    ]
    .spacing(12);

    if auth == "credential" {
        let mut creds_col = column![
            text("Selecciona una credencial")
                .size(11)
                .font(font_semibold())
                .style(theme::soft_text),
        ]
        .spacing(6);

        if app.credentials.is_empty() {
            creds_col = creds_col.push(
                container(
                    text("No hay credenciales guardadas todavía. Crea una desde el botón Credenciales.")
                        .size(11)
                        .style(theme::dim_text),
                )
                .padding(12)
                .width(Length::Fill)
                .style(theme::inset_surface),
            );
        } else {
            let selected_cred = val("credential");
            for c in &app.credentials {
                let is_sel = selected_cred == c.id;
                creds_col = creds_col.push(
                    button(
                        row![
                            icon(
                                if is_sel {
                                    IconKind::Check
                                } else {
                                    IconKind::Key
                                },
                                13.0,
                                if is_sel {
                                    IconColor::Accent
                                } else {
                                    IconColor::Dim
                                }
                            ),
                            text(&c.label)
                                .size(12)
                                .font(if is_sel { font_semibold() } else { font_medium() })
                                .width(Length::Fill),
                            text(&c.username)
                                .size(11)
                                .font(font_mono())
                                .style(theme::dim_text),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::Field("credential".into(), c.id.clone()))
                    .padding([8, 11])
                    .width(Length::Fill)
                    .style(if is_sel {
                        theme::selected_button
                    } else {
                        theme::secondary_button
                    }),
                );
            }
        }
        form = form.push(creds_col);
    } else {
        let pwd_placeholder = if f.id.is_some() {
            "Dejar vacía para conservar la contraseña actual"
        } else {
            "Contraseña SSH"
        };
        form = form.push(
            row![
                container(labeled_input(
                    "Usuario",
                    "root / ubuntu",
                    "username",
                    val("username"),
                    true
                ))
                .width(Length::FillPortion(2)),
                container(password_field(
                    "Contraseña",
                    pwd_placeholder,
                    val("password"),
                    f.reveal
                ))
                .width(Length::FillPortion(3)),
            ]
            .spacing(10),
        );
    }

    let env_selector = column![
        text("Entorno")
            .size(11)
            .font(font_semibold())
            .style(theme::soft_text),
        container(
            row![
                env_segment_btn("development", "DEV", env),
                env_segment_btn("staging", "STG", env),
                env_segment_btn("production", "PRD", env),
            ]
            .spacing(3)
        )
        .padding(3)
        .width(Length::Fill)
        .style(theme::segmented_shell),
    ]
    .spacing(5);

    form = form.push(
        row![
            container(labeled_input("Grupo", "General", "group", val("group"), false))
                .width(Length::FillPortion(1)),
            container(env_selector).width(Length::FillPortion(1)),
        ]
        .spacing(10),
    );

    let mut swatches = row![].spacing(7).align_y(Alignment::Center);
    for &(hex, _) in theme::SWATCH_COLORS {
        let swatch_color = theme::parse_hex_color(hex).unwrap_or(theme::rgb(0x3b, 0x82, 0xf6));
        let is_selected = color_val.eq_ignore_ascii_case(hex);
        swatches = swatches.push(
            button(if is_selected {
                container(icon(IconKind::Check, 11.0, IconColor::White))
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
            } else {
                container(Space::new())
            })
            .on_press(Message::Field("color".into(), hex.to_string()))
            .width(24)
            .height(24)
            .padding(0)
            .style(theme::color_swatch_button(swatch_color, is_selected)),
        );
    }

    let color_picker = column![
        text("Color identificador")
            .size(11)
            .font(font_semibold())
            .style(theme::soft_text),
        row![
            swatches,
            Space::new().width(Length::Fill),
            text_input("#2563eb", color_val)
                .on_input(|v| Message::Field("color".into(), v))
                .font(font_mono())
                .size(11)
                .padding([6, 8])
                .width(92)
                .style(theme::field_style),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(6);

    form = form
        .push(color_picker)
        .push(labeled_input(
            "Descripción (opcional)",
            "Notas o propósito del servidor",
            "description",
            val("description"),
            false,
        ))
        .push(
            checkbox(f.flag)
                .label("Marcar como sesión favorita")
                .size(16)
                .text_size(12)
                .on_toggle(Message::Flag)
                .style(theme::checkbox_style),
        );

    container(form)
        .padding(iced::Padding {
            top: 2.0,
            right: 10.0,
            bottom: 4.0,
            left: 2.0,
        })
        .into()
}

fn env_segment_btn<'a>(key: &'static str, short: &'static str, current: &str) -> Element<'a, Message> {
    let active = current == key;
    let color = theme::env_color(key);
    button(
        row![
            container(Space::new())
                .width(6)
                .height(6)
                .style(theme::status_dot(color)),
            text(short)
                .size(11)
                .font(if active {
                    font_mono_semibold()
                } else {
                    font_mono()
                }),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .on_press(Message::Field("environment".into(), key.into()))
    .padding([6, 8])
    .width(Length::Fill)
    .style(if active {
        theme::segment_active_button
    } else {
        theme::segment_inactive_button
    })
    .into()
}

fn credential_form_body<'a>(f: &'a Form) -> Element<'a, Message> {
    let val = |k: &str| f.values.get(k).map(String::as_str).unwrap_or("");
    let form = column![
        labeled_input("Nombre de la credencial", "ej. Admin Producción", "label", val("label"), false),
        labeled_input("Usuario", "ej. ubuntu o deploy", "username", val("username"), true),
        password_field("Contraseña", "Contraseña SSH", val("password"), f.reveal),
        labeled_input("Nota (opcional)", "Información de contexto", "note", val("note"), false),
    ]
    .spacing(12);

    container(form)
        .padding(iced::Padding {
            top: 2.0,
            right: 10.0,
            bottom: 4.0,
            left: 2.0,
        })
        .into()
}

fn update_dialog(app: &App) -> (Element<'_, Message>, Element<'_, Message>) {
    let Some(info) = &app.update_available else {
        return (
            text("No hay una actualización disponible en este momento.")
                .size(12)
                .style(theme::dim_text)
                .into(),
            row![
                Space::new().width(Length::Fill),
                button(text("Cerrar").size(12).font(font_medium()))
                    .on_press(Message::Dismiss)
                    .padding([7, 14])
                    .style(theme::secondary_button),
            ]
            .into(),
        );
    };

    let emerald = theme::rgb(0x16, 0xa3, 0x4a);
    let version_row = row![
        container(
            text(format!("v{}", updater::CURRENT_VERSION))
                .size(12)
                .font(font_mono_semibold())
                .style(theme::dim_text)
        )
        .padding([4, 10])
        .style(theme::chip_surface),
        icon(IconKind::ChevronRight, 14.0, IconColor::Dim),
        container(
            text(format!("v{}", info.version))
                .size(12)
                .font(font_mono_semibold())
                .style(theme::text_color(emerald))
        )
        .padding([4, 10])
        .style(theme::tinted_pill(emerald)),
        Space::new().width(Length::Fill),
        container(
            text(if info.checksums_url.is_some() {
                "SHA-256 verificado"
            } else {
                "Sin SHA256SUMS"
            })
            .size(10)
            .font(font_mono_semibold())
            .style(theme::text_color(if info.checksums_url.is_some() {
                emerald
            } else {
                theme::rgb(0xf8, 0x71, 0x71)
            }))
        )
        .padding([3, 8])
        .style(theme::tinted_pill(if info.checksums_url.is_some() {
            emerald
        } else {
            theme::rgb(0xf8, 0x71, 0x71)
        })),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let details_card = container(
        column![
            row![
                text("Paquete").size(11).style(theme::dim_text),
                Space::new().width(Length::Fill),
                text(&info.asset_name)
                    .size(11)
                    .font(font_mono_semibold()),
            ]
            .align_y(Alignment::Center),
            row![
                text("Método").size(11).style(theme::dim_text),
                Space::new().width(Length::Fill),
                text(info.strategy_summary())
                    .size(11)
                    .font(font_medium())
                    .style(theme::soft_text),
            ]
            .align_y(Alignment::Center),
            row![
                text("Tamaño").size(11).style(theme::dim_text),
                Space::new().width(Length::Fill),
                text(if info.asset_size > 0 {
                    theme::format_bytes(info.asset_size)
                } else {
                    "—".into()
                })
                .size(11)
                .font(font_mono())
                .style(theme::dim_text),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(6),
    )
    .padding(12)
    .width(Length::Fill)
    .style(theme::inset_surface);

    let mut body = column![version_row, details_card].spacing(12);

    if !info.notes.is_empty() {
        body = body.push(
            column![
                text("NOVEDADES")
                    .size(10)
                    .font(font_semibold())
                    .style(theme::section_text),
                container(
                    scrollable(text(&info.notes).size(12).style(theme::soft_text))
                        .height(Length::Fixed(130.0))
                        .style(theme::slim_scrollable),
                )
                .padding(10)
                .width(Length::Fill)
                .style(theme::inset_surface),
            ]
            .spacing(6),
        );
    }

    if app.updating {
        let total = app.update_progress.total.max(1);
        let done = app.update_progress.downloaded.min(total);
        let pct = ((done as f64 / total as f64) * 100.0).round() as u16;
        let filled = pct.max(2);
        let remaining = 100u16.saturating_sub(filled);

        let bar_track = container(
            row![
                container(Space::new())
                    .width(Length::FillPortion(filled))
                    .height(8)
                    .style(theme::accent_bar(theme::rgb(0x3b, 0x82, 0xf6))),
                container(Space::new())
                    .width(Length::FillPortion(remaining.max(1)))
                    .height(8),
            ]
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .style(theme::inset_surface);

        body = body.push(
            column![
                row![
                    text("Descargando y verificando SHA-256…")
                        .size(11)
                        .font(font_semibold())
                        .style(theme::accent_text),
                    Space::new().width(Length::Fill),
                    text(format!(
                        "{} / {} ({}%)",
                        theme::format_bytes(app.update_progress.downloaded),
                        theme::format_bytes(app.update_progress.total),
                        pct
                    ))
                    .size(11)
                    .font(font_mono())
                    .style(theme::dim_text),
                ]
                .align_y(Alignment::Center),
                bar_track,
            ]
            .spacing(6),
        );
    }

    let can_auto_install = !app.updating && info.checksums_url.is_some();

    let footer = row![
        button(
            row![
                icon(IconKind::Export, 12.0, IconColor::Soft),
                text("Ver en GitHub").size(12).font(font_medium()),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .on_press(Message::OpenReleasePage)
        .padding([7, 12])
        .style(theme::secondary_button),
        Space::new().width(Length::Fill),
        button(text("Más tarde").size(12).font(font_medium()))
            .on_press_maybe((!app.updating).then_some(Message::Dismiss))
            .padding([7, 14])
            .style(theme::ghost_button),
        button(
            row![
                icon(IconKind::Download, 13.0, IconColor::White),
                text(if app.updating {
                    "Instalando…"
                } else {
                    "Descargar e instalar"
                })
                .size(12)
                .font(font_semibold()),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .on_press_maybe(can_auto_install.then_some(Message::StartUpdateInstall))
        .padding([7, 16])
        .style(theme::primary_button),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    (body.into(), footer.into())
}
