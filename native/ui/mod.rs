mod dialogs;
mod explorer;
mod icons;
mod sidebar;
mod theme;
mod workspace;

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::Duration,
};

use iced::keyboard::{
    self,
    key::{Code, Named, Physical},
    Key, Modifiers,
};
use iced::mouse::{self, ScrollDelta};
use iced::widget::{
    button, column, container, image, mouse_area, opaque, row, scrollable, stack, text, Space,
};
use iced::{Alignment, Color, Element, Length, Padding, Point, Size, Subscription, Task, Theme};
use iced_term::{BackendCommand, Terminal, TerminalView};
use opentermx_native::{
    connection, data_directory,
    host_keys::HostKeyStore,
    models::*,
    sftp::{self, Conflict, Entry, Progress, Transfer},
    storage::DatabaseState,
    updater::{self, DownloadProgress, InstallOutcome, UpdateInfo},
    vault,
};
use serde::{Deserialize, Serialize};

use self::icons::{icon, IconColor, IconKind};
use self::theme::{font_medium, font_mono, font_mono_semibold, font_semibold};

const APP_ICON_BYTES: &[u8] = include_bytes!("../../assets/app-icon.png");
const JETBRAINS_MONO_REGULAR: &[u8] =
    include_bytes!("../../assets/fonts/JetBrainsMono-Regular.ttf");
const JETBRAINS_MONO_BOLD: &[u8] =
    include_bytes!("../../assets/fonts/JetBrainsMono-Bold.ttf");
const JETBRAINS_MONO_ITALIC: &[u8] =
    include_bytes!("../../assets/fonts/JetBrainsMono-Italic.ttf");
const JETBRAINS_MONO_BOLD_ITALIC: &[u8] =
    include_bytes!("../../assets/fonts/JetBrainsMono-BoldItalic.ttf");
const JETBRAINS_MONO_SEMIBOLD: &[u8] =
    include_bytes!("../../assets/fonts/JetBrainsMono-SemiBold.ttf");

pub fn run() -> iced::Result {
    let icon = iced::window::icon::from_file_data(APP_ICON_BYTES, None).ok();
    iced::application(App::new, App::update, App::view)
        .font(JETBRAINS_MONO_REGULAR)
        .font(JETBRAINS_MONO_BOLD)
        .font(JETBRAINS_MONO_ITALIC)
        .font(JETBRAINS_MONO_BOLD_ITALIC)
        .font(JETBRAINS_MONO_SEMIBOLD)
        .title("OpenTermX")
        .theme(App::theme)
        .subscription(App::subscription)
        .window_size((1400.0, 880.0))
        .window(iced::window::Settings {
            min_size: Some(iced::Size::new(880.0, 520.0)),
            icon,
            #[cfg(target_os = "linux")]
            platform_specific: iced::window::settings::PlatformSpecific {
                application_id: "opentermx".into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .run()
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Preferences {
    pub dark: bool,
    pub font_size: Option<f32>,
    pub sidebar_hidden: bool,
    pub terminal_theme: Option<String>,
    pub privacy_pin_hash: Option<String>,
}

struct Backend {
    db: DatabaseState,
    trust: HostKeyStore,
}

impl Backend {
    fn connect(&self, id: &str) -> Result<ssh2::Session, String> {
        let auth = self
            .db
            .resolve_session_auth(id)
            .map_err(|e| e.to_string())?;
        connection::connect(&auth, &self.trust, &connection::confirm_native)
    }

    fn snapshot(&self) -> Result<Snapshot, String> {
        Ok(Snapshot {
            sessions: self.db.list_sessions().map_err(|e| e.to_string())?,
            credentials: self.db.list_credentials().map_err(|e| e.to_string())?,
        })
    }
}

#[derive(Debug)]
struct Snapshot {
    sessions: Vec<SessionRecord>,
    credentials: Vec<CredentialRecord>,
}

enum Background {
    Snapshot(Result<Snapshot, String>),
    Directory {
        generation: u64,
        result: Result<(String, Vec<Entry>), String>,
    },
    Progress(Progress),
    TransferFinished(Result<Option<Progress>, String>),
    Changed(Result<String, String>),
    UpdateChecked {
        manual: bool,
        result: Result<Option<UpdateInfo>, String>,
    },
    UpdateProgress(DownloadProgress),
    UpdateFinished(Result<InstallOutcome, String>),
    ImportVaultLoaded {
        path: PathBuf,
        bytes: Vec<u8>,
    },
}

#[derive(Debug, Clone)]
pub enum Message {
    Tick,
    Terminal(iced_term::Event),
    WindowEvent(iced::Event),
    OpenTerminalMenu,
    CloseContextMenu,
    TerminalCopy,
    TerminalPasteRequest,
    TerminalPasteData(Option<String>),
    TerminalTheme(theme::TerminalTheme),
    Theme,
    Sidebar,
    Sftp,
    CheckUpdates,
    OpenUpdateDialog,
    StartUpdateInstall,
    OpenReleasePage,
    Query(String),
    ClearQuery,
    ToggleGroup(String),
    SetFavoritesOnly(bool),
    Open(String),
    Activate(u64),
    Close(u64),
    ScrollHorizontal(iced::widget::Id, ScrollDelta),
    Reconnect,
    Zoom(i32),
    NewSession,
    EditSession(String),
    Credentials,
    EditCredential(String),
    RequestRevealCredential(String),
    CopyCredentialPassword(String),
    OpenPrivacyConfig,
    SavePrivacyConfig,
    RemovePrivacyConfig,
    SubmitPrivacyPrompt,
    SetExportEncrypted(bool),
    SubmitExportVault,
    SubmitImportVault,
    Field(String, String),
    Flag(bool),
    Reveal(bool),
    Save,
    DeleteRecord,
    Dismiss,
    Import,
    Export,
    RemotePath(String),
    Navigate(String),
    Home,
    Up,
    Refresh,
    Selected(String, bool),
    SelectAll,
    Hidden(bool),
    Sort(String),
    Conflict(Conflict),
    Upload(bool),
    Download,
    Cancel,
    NewDirectory,
    Rename,
    DeleteRemote,
    RemoteApply,
    ClearNotice,
}

#[derive(Clone)]
pub(crate) enum FormKind {
    Session,
    Credential,
}

#[derive(Clone)]
pub(crate) struct Form {
    pub kind: FormKind,
    pub id: Option<String>,
    pub values: BTreeMap<String, String>,
    pub flag: bool,
    pub reveal: bool,
}

impl Form {
    fn new(kind: FormKind) -> Self {
        Self {
            kind,
            id: None,
            flag: false,
            reveal: false,
            values: BTreeMap::new(),
        }
    }

    fn get(&self, key: &str) -> String {
        self.values.get(key).cloned().unwrap_or_default()
    }

    fn set(&mut self, key: &str, value: impl ToString) {
        self.values.insert(key.into(), value.to_string());
    }
}

#[derive(Clone)]
pub(crate) enum PrivacyAction {
    RevealCredential(String),
    RevealFormPassword(Form),
    OpenExport,
}

pub(crate) enum Dialog {
    Form(Form),
    Credentials,
    PrivacyConfig {
        current: String,
        new_pin: String,
        confirm_pin: String,
        error: String,
    },
    PrivacyPrompt {
        action: PrivacyAction,
        input: String,
        error: String,
    },
    ExportVault {
        encrypted: bool,
        password: String,
        confirm: String,
        error: String,
    },
    ImportVault {
        path: PathBuf,
        bytes: Vec<u8>,
        password: String,
        error: String,
    },
    Remote {
        rename: Option<String>,
        value: String,
    },
    Update,
}

pub(crate) struct Tab {
    pub id: u64,
    pub session_id: String,
    pub title: String,
    pub terminal: Terminal,
    pub closed: bool,
    pub status: String,
}

pub struct App {
    backend: Option<Arc<Backend>>,
    pub(crate) db_encrypted: bool,
    pub(crate) revealed_credentials: BTreeSet<String>,
    pub(crate) logo: image::Handle,
    directory: PathBuf,
    tx: mpsc::Sender<Background>,
    rx: mpsc::Receiver<Background>,
    pub(crate) sessions: Vec<SessionRecord>,
    pub(crate) credentials: Vec<CredentialRecord>,
    pub(crate) tabs: Vec<Tab>,
    pub(crate) active: Option<u64>,
    pub(crate) tab_strip_scroll_id: iced::widget::Id,
    pub(crate) crumbs_scroll_id: iced::widget::Id,
    next_tab: u64,
    pub(crate) query: String,
    pub(crate) collapsed_groups: BTreeSet<String>,
    pub(crate) favorites_only: bool,
    pub(crate) preferences: Preferences,
    pub(crate) sftp_visible: bool,
    dialog: Option<Dialog>,
    pub(crate) notice: String,
    pub(crate) notice_is_error: bool,
    pub(crate) remote_path: String,
    pub(crate) remote_draft: String,
    pub(crate) entries: Vec<Entry>,
    pub(crate) selected: BTreeSet<String>,
    generation: u64,
    pub(crate) listing: bool,
    pub(crate) hidden: bool,
    pub(crate) sort: String,
    pub(crate) conflict: Conflict,
    pub(crate) transfer: Option<Arc<AtomicBool>>,
    pub(crate) progress: Progress,
    pub(crate) working: bool,
    pub(crate) update_available: Option<UpdateInfo>,
    pub(crate) checking_updates: bool,
    pub(crate) updating: bool,
    pub(crate) update_progress: DownloadProgress,
    cursor_position: Point,
    window_size: Size,
    modifiers: Modifiers,
    context_menu: Option<Point>,
}

impl App {
    fn new() -> (Self, Task<Message>) {
        let (tx, rx) = mpsc::channel();
        let directory = data_directory().unwrap_or_default();
        let preferences = std::fs::read(directory.join("native-preferences.json"))
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        let result = (|| -> Result<(Arc<Backend>, Option<String>), String> {
            if directory.as_os_str().is_empty() {
                return Err("No se encontró la ubicación de datos".to_string());
            }
            let db_path = directory.join("opentermx.sqlite3");
            let known_hosts_path = directory.join("known-hosts.sqlite3");
            let (db, warning) = match vault::load_or_create_os_db_key() {
                Ok(key) => (
                    DatabaseState::open_with_key(&db_path, Some(&key))
                        .map_err(|e| e.to_string())?,
                    None,
                ),
                Err(vault_err) => {
                    let db = DatabaseState::open_with_key(&db_path, None)
                        .map_err(|e| format!("{e} ({vault_err})"))?;
                    (
                        db,
                        Some(format!(
                            "Llavero del sistema no disponible ({vault_err}); usando modo sin cifrado"
                        )),
                    )
                }
            };
            let trust = HostKeyStore::open(&known_hosts_path)?;
            vault::enforce_private_file_permissions(&known_hosts_path);
            Ok((Arc::new(Backend { db, trust }), warning))
        })();
        let (backend, db_encrypted, notice, notice_is_error) = match result {
            Ok((backend, warning)) => {
                let encrypted = backend.db.is_encrypted();
                let notice = warning.unwrap_or_default();
                (Some(backend), encrypted, notice, false)
            }
            Err(e) => (None, false, e, true),
        };
        let app = Self {
            backend,
            db_encrypted,
            revealed_credentials: BTreeSet::new(),
            logo: image::Handle::from_bytes(APP_ICON_BYTES),
            directory,
            tx,
            rx,
            sessions: vec![],
            credentials: vec![],
            tabs: vec![],
            active: None,
            tab_strip_scroll_id: iced::widget::Id::unique(),
            crumbs_scroll_id: iced::widget::Id::unique(),
            next_tab: 0,
            query: String::new(),
            collapsed_groups: BTreeSet::new(),
            favorites_only: false,
            preferences,
            sftp_visible: false,
            dialog: None,
            notice,
            notice_is_error,
            remote_path: String::new(),
            remote_draft: String::new(),
            entries: vec![],
            selected: BTreeSet::new(),
            generation: 0,
            listing: false,
            hidden: false,
            sort: "Nombre".into(),
            conflict: Conflict::Skip,
            transfer: None,
            progress: Progress::default(),
            working: false,
            update_available: None,
            checking_updates: false,
            updating: false,
            update_progress: DownloadProgress::default(),
            cursor_position: Point::ORIGIN,
            window_size: Size::new(1400.0, 880.0),
            modifiers: Modifiers::empty(),
            context_menu: None,
        };
        app.reload();
        let mut app = app;
        app.check_updates(false);
        (app, Task::none())
    }

    fn theme(&self) -> Theme {
        theme::app_theme(self.preferences.dark)
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = vec![
            iced::time::every(Duration::from_millis(50)).map(|_| Message::Tick),
            iced::event::listen_with(|event, _status, _window| Some(Message::WindowEvent(event))),
        ];
        subscriptions.extend(
            self.tabs
                .iter()
                .filter(|t| !t.closed)
                .map(|t| t.terminal.subscription().map(Message::Terminal)),
        );
        Subscription::batch(subscriptions)
    }

    fn set_notice(&mut self, msg: impl Into<String>, is_error: bool) {
        self.notice = msg.into();
        self.notice_is_error = is_error;
    }

    fn reload(&self) {
        if let Some(backend) = self.backend.clone() {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Background::Snapshot(backend.snapshot()));
            });
        }
    }

    fn check_updates(&mut self, manual: bool) {
        if self.checking_updates || self.updating {
            return;
        }
        self.checking_updates = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = updater::check_for_updates();
            let _ = tx.send(Background::UpdateChecked { manual, result });
        });
    }

    fn start_update_install(&mut self) {
        if self.updating {
            return;
        }
        let Some(info) = self.update_available.clone() else {
            return;
        };
        self.updating = true;
        self.notice.clear();
        self.update_progress = DownloadProgress {
            downloaded: 0,
            total: info.asset_size,
        };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let progress_tx = tx.clone();
            let result = updater::download_and_install(&info, move |p| {
                let _ = progress_tx.send(Background::UpdateProgress(p));
            });
            let _ = tx.send(Background::UpdateFinished(result));
        });
    }

    fn save_preferences(&mut self) {
        if let Err(e) = (|| -> Result<(), String> {
            let payload =
                serde_json::to_vec_pretty(&self.preferences).map_err(|e| e.to_string())?;
            let path = self.directory.join("native-preferences.json");
            let temporary = self
                .directory
                .join(format!("native-preferences-{}.tmp", std::process::id()));
            std::fs::write(&temporary, payload).map_err(|e| e.to_string())?;
            std::fs::rename(temporary, path).map_err(|e| e.to_string())
        })() {
            self.set_notice(format!("No se pudieron guardar preferencias: {e}"), true);
        }
    }

    pub(crate) fn active_session(&self) -> Option<&str> {
        self.tabs
            .iter()
            .find(|t| Some(t.id) == self.active)
            .map(|t| t.session_id.as_str())
    }

    pub(crate) fn active_terminal_theme(&self) -> theme::TerminalTheme {
        self.preferences
            .terminal_theme
            .as_deref()
            .and_then(theme::TerminalTheme::from_id)
            .unwrap_or(if self.preferences.dark {
                theme::TerminalTheme::TokyoNight
            } else {
                theme::TerminalTheme::Daylight
            })
    }

    fn open_tab(&mut self, session_id: String) -> Task<Message> {
        let Some(session) = self.sessions.iter().find(|s| s.id == session_id) else {
            return Task::none();
        };
        let executable = match std::env::current_exe() {
            Ok(p) => p,
            Err(e) => {
                self.set_notice(e.to_string(), true);
                return Task::none();
            }
        };
        let (program, args) = resolve_worker_command(&executable, &session_id);
        self.next_tab += 1;
        let term_theme = self.active_terminal_theme();
        let settings = iced_term::settings::Settings {
            font: iced_term::settings::FontSettings {
                size: self.preferences.font_size.unwrap_or(13.0),
                scale_factor: 1.4,
                font_type: font_mono(),
            },
            theme: iced_term::settings::ThemeSettings::new(Box::new(term_theme.palette())),
            backend: iced_term::settings::BackendSettings {
                program,
                args,
                ..Default::default()
            },
        };
        match Terminal::new(self.next_tab, settings) {
            Ok(terminal) => {
                let wid = terminal.widget_id().clone();
                let term_id = self.next_tab;
                let task = Task::batch([
                    TerminalView::focus(wid.clone()),
                    TerminalView::sync_size(wid, term_id).map(Message::Terminal),
                    iced::widget::operation::snap_to_end(self.tab_strip_scroll_id.clone()),
                ]);
                self.tabs.push(Tab {
                    id: term_id,
                    session_id,
                    title: session.name.clone(),
                    terminal,
                    closed: false,
                    status: "Conectando…".into(),
                });
                self.active = Some(term_id);
                self.load_directory(None);
                task
            }
            Err(e) => {
                self.set_notice(format!("No se pudo abrir terminal: {e}"), true);
                Task::none()
            }
        }
    }

    fn load_directory(&mut self, path: Option<String>) {
        self.generation += 1;
        self.selected.clear();
        if !self.sftp_visible {
            return;
        }
        let Some(id) = self.active_session().map(str::to_owned) else {
            self.entries.clear();
            self.listing = false;
            return;
        };
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let generation = self.generation;
        let tx = self.tx.clone();
        self.listing = true;
        self.entries.clear();
        std::thread::spawn(move || {
            let result = (|| {
                let ssh = backend.connect(&id)?;
                let sftp = ssh.sftp().map_err(|e| format!("Subsistema SFTP: {e}"))?;
                let path = match path {
                    Some(p) if !p.is_empty() => p,
                    _ => sftp::home(&sftp)?,
                };
                let canonical = sftp
                    .realpath(std::path::Path::new(&path))
                    .map_err(|e| format!("Ruta {path}: {e}"))?
                    .to_string_lossy()
                    .replace('\\', "/");
                let entries = sftp::list(&sftp, &canonical)?;
                Ok((canonical, entries))
            })();
            let _ = tx.send(Background::Directory { generation, result });
        });
    }

    fn apply_zoom(&mut self, delta: i32) {
        let size = if delta == 0 {
            13.0
        } else {
            (self.preferences.font_size.unwrap_or(13.0) + delta as f32).clamp(8.0, 32.0)
        };
        if self.preferences.font_size == Some(size) {
            return;
        }
        self.preferences.font_size = Some(size);
        for tab in &mut self.tabs {
            tab.terminal.handle(iced_term::Command::ChangeFont(
                iced_term::settings::FontSettings {
                    size,
                    scale_factor: 1.4,
                    font_type: font_mono(),
                },
            ));
        }
        self.save_preferences();
    }

    fn focus_active_terminal(&self) -> Task<Message> {
        if let Some(tab) = self.tabs.iter().find(|t| Some(t.id) == self.active) {
            TerminalView::focus(tab.terminal.widget_id().clone())
        } else {
            Task::none()
        }
    }

    fn sync_active_terminal_size(&self) -> Task<Message> {
        if let Some(tab) = self.tabs.iter().find(|t| Some(t.id) == self.active) {
            TerminalView::sync_size(tab.terminal.widget_id().clone(), tab.id)
                .map(Message::Terminal)
        } else {
            Task::none()
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => {
                while let Ok(event) = self.rx.try_recv() {
                    match event {
                        Background::Snapshot(result) => match result {
                            Ok(data) => {
                                self.sessions = data.sessions;
                                self.credentials = data.credentials;
                                if self.favorites_only
                                    && !self.sessions.iter().any(|s| s.favorite)
                                {
                                    self.favorites_only = false;
                                }
                            }
                            Err(e) => self.set_notice(e, true),
                        },
                        Background::Directory { generation, result }
                            if generation == self.generation =>
                        {
                            self.listing = false;
                            match result {
                                Ok((path, entries)) => {
                                    self.remote_draft = path.clone();
                                    self.remote_path = path;
                                    self.entries = entries;
                                }
                                Err(e) => self.set_notice(e, true),
                            }
                        }
                        Background::Directory { .. } => (),
                        Background::Progress(progress) => self.progress = progress,
                        Background::TransferFinished(result) => {
                            self.transfer = None;
                            match result {
                                Ok(Some(p)) => {
                                    let msg = format!(
                                        "Transferencia completada: {} archivos, {} carpetas, {} omitidos ({})",
                                        p.files,
                                        p.directories,
                                        p.skipped,
                                        theme::format_bytes(p.bytes)
                                    );
                                    self.progress = p;
                                    self.set_notice(msg, false);
                                }
                                Ok(None) => self.set_notice("Selección cancelada", false),
                                Err(e) => {
                                    let msg = format!(
                                        "Transferencia detenida: {e}. Completados: {} archivos ({})",
                                        self.progress.files,
                                        theme::format_bytes(self.progress.bytes)
                                    );
                                    self.set_notice(msg, true);
                                }
                            }
                            self.load_directory(Some(self.remote_path.clone()));
                        }
                        Background::Changed(result) => {
                            self.working = false;
                            match result {
                                Ok(message) => {
                                    self.set_notice(message, false);
                                    self.dialog = None;
                                    self.reload();
                                    self.load_directory(Some(self.remote_path.clone()));
                                }
                                Err(e) => self.set_notice(e, true),
                            }
                        }
                        Background::UpdateChecked { manual, result } => {
                            self.checking_updates = false;
                            match result {
                                Ok(Some(info)) => {
                                    self.update_available = Some(info);
                                    if manual {
                                        self.notice.clear();
                                        self.dialog = Some(Dialog::Update);
                                    }
                                }
                                Ok(None) => {
                                    self.update_available = None;
                                    if manual {
                                        self.set_notice(
                                            format!(
                                                "OpenTermX v{} ya está actualizado.",
                                                updater::CURRENT_VERSION
                                            ),
                                            false,
                                        );
                                    }
                                }
                                Err(e) => {
                                    if manual {
                                        self.set_notice(e, true);
                                    }
                                }
                            }
                        }
                        Background::UpdateProgress(progress) => {
                            self.update_progress = progress;
                        }
                        Background::UpdateFinished(result) => {
                            self.updating = false;
                            match result {
                                Ok(InstallOutcome::Restarting) => {
                                    return iced::exit();
                                }
                                Ok(InstallOutcome::InstallerLaunched {
                                    close_app,
                                    message,
                                    ..
                                }) => {
                                    if close_app {
                                        return iced::exit();
                                    }
                                    self.dialog = None;
                                    self.set_notice(message, false);
                                }
                                Err(e) => {
                                    self.set_notice(e, true);
                                }
                            }
                        }
                        Background::ImportVaultLoaded { path, bytes } => {
                            self.working = false;
                            self.notice.clear();
                            self.dialog = Some(Dialog::ImportVault {
                                path,
                                bytes,
                                password: String::new(),
                                error: String::new(),
                            });
                        }
                    }
                }
            }
            Message::Terminal(event) => {
                let iced_term::Event::BackendCall(id, command) = event;
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                    match tab
                        .terminal
                        .handle(iced_term::Command::ProxyToBackend(command))
                    {
                        iced_term::actions::Action::Shutdown => {
                            tab.closed = true;
                            tab.status = "Sesión terminada · Reconectar disponible".into();
                            self.reload();
                        }
                        iced_term::actions::Action::ChangeTitle(title) => tab.status = title,
                        _ => (),
                    }
                }
            }
            Message::WindowEvent(event) => match event {
                iced::Event::Window(iced::window::Event::Resized(size)) => {
                    self.window_size = size;
                }
                iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    self.cursor_position = position;
                }
                iced::Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                    self.modifiers = m;
                }
                iced::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                    if self.modifiers.command() && self.dialog.is_none() && self.active.is_some() {
                        let y = match delta {
                            ScrollDelta::Lines { y, .. } => y,
                            ScrollDelta::Pixels { y, .. } => y,
                        };
                        if y > 0.0 {
                            self.apply_zoom(1);
                        } else if y < 0.0 {
                            self.apply_zoom(-1);
                        }
                    }
                }
                iced::Event::Keyboard(keyboard::Event::KeyPressed {
                    key,
                    physical_key,
                    modifiers,
                    ..
                }) => {
                    self.modifiers = modifiers;
                    match &key {
                        Key::Named(Named::Escape) => {
                            if self.context_menu.is_some() {
                                self.context_menu = None;
                            } else if self.dialog.is_some() && !self.working && !self.updating {
                                self.dialog = None;
                            }
                        }
                        _ if modifiers.command()
                            && self.dialog.is_none()
                            && self.active.is_some() =>
                        {
                            let zoom_delta = match (&key, physical_key) {
                                (Key::Character(c), _) if matches!(c.as_str(), "+" | "=") => {
                                    Some(1)
                                }
                                (Key::Character(c), _) if c.as_str() == "-" => Some(-1),
                                (Key::Character(c), _) if c.as_str() == "0" => Some(0),
                                (_, Physical::Code(Code::NumpadAdd | Code::Equal)) => Some(1),
                                (_, Physical::Code(Code::NumpadSubtract | Code::Minus)) => {
                                    Some(-1)
                                }
                                (_, Physical::Code(Code::Numpad0 | Code::Digit0)) => Some(0),
                                _ => None,
                            };
                            if let Some(delta) = zoom_delta {
                                self.apply_zoom(delta);
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            },
            Message::OpenTerminalMenu => {
                if self.dialog.is_none() && self.active.is_some() {
                    self.context_menu = Some(self.cursor_position);
                }
            }
            Message::CloseContextMenu => {
                self.context_menu = None;
            }
            Message::TerminalCopy => {
                self.context_menu = None;
                if let Some(tab) = self.tabs.iter().find(|t| Some(t.id) == self.active) {
                    let selected = tab.terminal.selected_text();
                    if !selected.is_empty() {
                        return Task::batch([
                            iced::clipboard::write(selected),
                            self.focus_active_terminal(),
                        ]);
                    }
                }
                return self.focus_active_terminal();
            }
            Message::TerminalPasteRequest => {
                self.context_menu = None;
                return iced::clipboard::read().map(Message::TerminalPasteData);
            }
            Message::TerminalPasteData(data) => {
                if let Some(text) = data {
                    if !text.is_empty() {
                        if let Some(tab) = self.tabs.iter_mut().find(|t| Some(t.id) == self.active)
                        {
                            tab.terminal.handle(iced_term::Command::ProxyToBackend(
                                BackendCommand::Write(text.into_bytes()),
                            ));
                        }
                    }
                }
                return self.focus_active_terminal();
            }
            Message::TerminalTheme(selected_theme) => {
                self.preferences.terminal_theme = Some(selected_theme.id().to_string());
                let palette = selected_theme.palette();
                for tab in &mut self.tabs {
                    tab.terminal
                        .handle(iced_term::Command::ChangeTheme(Box::new(palette.clone())));
                }
                self.save_preferences();
                return self.focus_active_terminal();
            }
            Message::Theme => {
                self.preferences.dark = !self.preferences.dark;
                let palette = self.active_terminal_theme().palette();
                for tab in &mut self.tabs {
                    tab.terminal
                        .handle(iced_term::Command::ChangeTheme(Box::new(palette.clone())));
                }
                self.save_preferences();
            }
            Message::Sidebar => {
                self.preferences.sidebar_hidden = !self.preferences.sidebar_hidden;
                self.save_preferences();
                return self.sync_active_terminal_size();
            }
            Message::Sftp => {
                self.sftp_visible = !self.sftp_visible;
                self.load_directory(None);
                return self.sync_active_terminal_size();
            }
            Message::CheckUpdates => self.check_updates(true),
            Message::OpenUpdateDialog => {
                if self.update_available.is_some() {
                    self.notice.clear();
                    self.dialog = Some(Dialog::Update);
                }
            }
            Message::StartUpdateInstall => self.start_update_install(),
            Message::OpenReleasePage => {
                if let Some(info) = &self.update_available {
                    if let Err(e) = open::that(&info.release_url) {
                        self.set_notice(format!("No se pudo abrir el navegador: {e}"), true);
                    }
                }
            }
            Message::Query(value) => self.query = value,
            Message::ClearQuery => self.query.clear(),
            Message::ToggleGroup(group) => {
                if !self.collapsed_groups.remove(&group) {
                    self.collapsed_groups.insert(group);
                }
            }
            Message::SetFavoritesOnly(value) => self.favorites_only = value,
            Message::Open(id) => return self.open_tab(id),
            Message::ScrollHorizontal(id, delta) => {
                if !self.modifiers.command() {
                    let dx = match delta {
                        ScrollDelta::Lines { x, y } => {
                            let primary = if y.abs() > 0.0 { y } else { x };
                            -primary * 60.0
                        }
                        ScrollDelta::Pixels { x, y } => {
                            let primary = if y.abs() > 0.0 { y } else { x };
                            -primary
                        }
                    };
                    if dx.abs() > f32::EPSILON {
                        return iced::widget::operation::scroll_by(
                            id,
                            scrollable::AbsoluteOffset { x: dx, y: 0.0 },
                        );
                    }
                }
            }
            Message::Activate(id) => {
                self.active = Some(id);
                self.load_directory(None);
                if let Some(t) = self.tabs.iter().find(|t| t.id == id) {
                    let wid = t.terminal.widget_id().clone();
                    return Task::batch([
                        TerminalView::focus(wid.clone()),
                        TerminalView::sync_size(wid, t.id).map(Message::Terminal),
                    ]);
                }
            }
            Message::Close(id) => {
                self.tabs.retain(|t| t.id != id);
                if self.active == Some(id) {
                    self.active = self.tabs.last().map(|t| t.id);
                    self.load_directory(None);
                }
            }
            Message::Reconnect => {
                self.context_menu = None;
                if let Some(id) = self.active_session().map(str::to_owned) {
                    let previous = self.active;
                    self.tabs.retain(|t| Some(t.id) != previous);
                    return self.open_tab(id);
                }
            }
            Message::Zoom(delta) => {
                self.context_menu = None;
                self.apply_zoom(delta);
                return self.focus_active_terminal();
            }
            Message::NewSession => {
                let mut form = Form::new(FormKind::Session);
                for (k, v) in [
                    ("port", "22"),
                    ("environment", "development"),
                    ("group", "General"),
                    ("color", "#3b82f6"),
                    ("auth", "manual"),
                ] {
                    form.set(k, v);
                }
                self.notice.clear();
                self.dialog = Some(Dialog::Form(form));
            }
            Message::EditSession(id) => {
                if let Some(s) = self.sessions.iter().find(|s| s.id == id) {
                    let mut f = Form::new(FormKind::Session);
                    f.id = Some(id);
                    f.flag = s.favorite;
                    for (k, v) in [
                        ("name", &s.name),
                        ("host", &s.host),
                        ("username", &s.username),
                        ("environment", &s.environment),
                        ("group", &s.group_name),
                        ("color", &s.color),
                        ("description", &s.description),
                        ("auth", &s.auth_kind),
                    ] {
                        f.set(k, v);
                    }
                    f.set("port", s.port);
                    f.set("credential", s.credential_id.as_deref().unwrap_or(""));
                    self.notice.clear();
                    self.dialog = Some(Dialog::Form(f));
                }
            }
            Message::Credentials => {
                self.notice.clear();
                self.revealed_credentials.clear();
                self.dialog = Some(Dialog::Credentials);
            }
            Message::EditCredential(id) => {
                let mut f = Form::new(FormKind::Credential);
                if let Some(c) = self.credentials.iter().find(|c| c.id == id) {
                    f.id = Some(id);
                    for (k, v) in [
                        ("label", &c.label),
                        ("username", &c.username),
                        ("password", &c.password),
                        ("note", &c.note),
                    ] {
                        f.set(k, v);
                    }
                }
                self.notice.clear();
                self.dialog = Some(Dialog::Form(f));
            }
            Message::RequestRevealCredential(id) => {
                if self.revealed_credentials.remove(&id) {
                    return Task::none();
                }
                if self.preferences.privacy_pin_hash.is_some() {
                    self.notice.clear();
                    self.dialog = Some(Dialog::PrivacyPrompt {
                        action: PrivacyAction::RevealCredential(id),
                        input: String::new(),
                        error: String::new(),
                    });
                } else {
                    self.revealed_credentials.insert(id);
                }
            }
            Message::CopyCredentialPassword(id) => {
                if self.revealed_credentials.contains(&id) {
                    if let Some(password) = self
                        .credentials
                        .iter()
                        .find(|c| c.id == id)
                        .map(|c| c.password.clone())
                    {
                        self.set_notice("Contraseña copiada al portapapeles", false);
                        return iced::clipboard::write(password);
                    }
                }
            }
            Message::OpenPrivacyConfig => {
                self.notice.clear();
                self.dialog = Some(Dialog::PrivacyConfig {
                    current: String::new(),
                    new_pin: String::new(),
                    confirm_pin: String::new(),
                    error: String::new(),
                });
            }
            Message::SavePrivacyConfig => {
                if let Some(Dialog::PrivacyConfig {
                    current,
                    new_pin,
                    confirm_pin,
                    error,
                }) = &mut self.dialog
                {
                    if let Some(existing_hash) = &self.preferences.privacy_pin_hash {
                        if !vault::verify_privacy_passphrase(current, existing_hash) {
                            *error = "La clave de privacidad actual es incorrecta".into();
                            return Task::none();
                        }
                    }
                    if new_pin.len() < 4 {
                        *error = "La nueva clave debe tener al menos 4 caracteres".into();
                        return Task::none();
                    }
                    if new_pin != confirm_pin {
                        *error = "Las claves no coinciden".into();
                        return Task::none();
                    }
                    match vault::hash_privacy_passphrase(new_pin) {
                        Ok(hash) => {
                            self.preferences.privacy_pin_hash = Some(hash);
                            self.save_preferences();
                            self.revealed_credentials.clear();
                            self.dialog = Some(Dialog::Credentials);
                            self.set_notice(
                                "Clave de privacidad activada para ver y exportar contraseñas",
                                false,
                            );
                        }
                        Err(e) => *error = e,
                    }
                }
            }
            Message::RemovePrivacyConfig => {
                if let Some(Dialog::PrivacyConfig {
                    current, error, ..
                }) = &mut self.dialog
                {
                    if let Some(existing_hash) = &self.preferences.privacy_pin_hash {
                        if !vault::verify_privacy_passphrase(current, existing_hash) {
                            *error = "Introduce tu clave actual para desactivarla".into();
                            return Task::none();
                        }
                    }
                    self.preferences.privacy_pin_hash = None;
                    self.save_preferences();
                    self.dialog = Some(Dialog::Credentials);
                    self.set_notice("Clave de privacidad desactivada", false);
                }
            }
            Message::SubmitPrivacyPrompt => {
                let Some(Dialog::PrivacyPrompt {
                    action,
                    input,
                    error,
                }) = &mut self.dialog
                else {
                    return Task::none();
                };
                let valid = self
                    .preferences
                    .privacy_pin_hash
                    .as_deref()
                    .map(|h| vault::verify_privacy_passphrase(input, h))
                    .unwrap_or(true);
                if !valid {
                    *error = "Clave de privacidad incorrecta".into();
                    return Task::none();
                }
                let action = action.clone();
                match action {
                    PrivacyAction::RevealCredential(id) => {
                        self.revealed_credentials.insert(id);
                        self.dialog = Some(Dialog::Credentials);
                    }
                    PrivacyAction::RevealFormPassword(mut form) => {
                        form.reveal = true;
                        self.dialog = Some(Dialog::Form(form));
                    }
                    PrivacyAction::OpenExport => {
                        self.dialog = Some(Dialog::ExportVault {
                            encrypted: true,
                            password: String::new(),
                            confirm: String::new(),
                            error: String::new(),
                        });
                    }
                }
            }
            Message::SetExportEncrypted(value) => {
                if let Some(Dialog::ExportVault {
                    encrypted, error, ..
                }) = &mut self.dialog
                {
                    *encrypted = value;
                    error.clear();
                }
            }
            Message::SubmitExportVault => {
                let Some(Dialog::ExportVault {
                    encrypted,
                    password,
                    confirm,
                    error,
                }) = &mut self.dialog
                else {
                    return Task::none();
                };
                if *encrypted {
                    if password.len() < 4 {
                        *error = "La contraseña del respaldo debe tener al menos 4 caracteres".into();
                        return Task::none();
                    }
                    if password != confirm {
                        *error = "Las contraseñas no coinciden".into();
                        return Task::none();
                    }
                    let pass = password.clone();
                    self.start_export_workspace(Some(pass));
                } else {
                    self.start_export_workspace(None);
                }
            }
            Message::SubmitImportVault => {
                let Some(Dialog::ImportVault {
                    path,
                    bytes,
                    password,
                    error,
                }) = &mut self.dialog
                else {
                    return Task::none();
                };
                if password.is_empty() {
                    *error = "Introduce la contraseña del respaldo".into();
                    return Task::none();
                }
                match vault::decrypt_workspace_backup(bytes, password) {
                    Ok(data) => {
                        let _ = path;
                        self.finish_import_data(data);
                    }
                    Err(e) => {
                        *error = e;
                    }
                }
            }
            Message::Field(key, value) => match &mut self.dialog {
                Some(Dialog::Form(f)) => {
                    f.values.insert(key, value);
                }
                Some(Dialog::Remote { value: current, .. }) => *current = value,
                Some(Dialog::PrivacyConfig {
                    current,
                    new_pin,
                    confirm_pin,
                    error,
                }) => {
                    error.clear();
                    match key.as_str() {
                        "current" => *current = value,
                        "new_pin" => *new_pin = value,
                        "confirm_pin" => *confirm_pin = value,
                        _ => (),
                    }
                }
                Some(Dialog::PrivacyPrompt { input, error, .. }) => {
                    error.clear();
                    *input = value;
                }
                Some(Dialog::ExportVault {
                    password,
                    confirm,
                    error,
                    ..
                }) => {
                    error.clear();
                    match key.as_str() {
                        "password" => *password = value,
                        "confirm" => *confirm = value,
                        _ => (),
                    }
                }
                Some(Dialog::ImportVault {
                    password, error, ..
                }) => {
                    error.clear();
                    *password = value;
                }
                _ => (),
            },
            Message::Flag(value) => {
                if let Some(Dialog::Form(f)) = &mut self.dialog {
                    f.flag = value;
                }
            }
            Message::Reveal(value) => {
                if let Some(Dialog::Form(f)) = &mut self.dialog {
                    if value
                        && f.id.is_some()
                        && !f.get("password").is_empty()
                        && self.preferences.privacy_pin_hash.is_some()
                    {
                        let form_clone = f.clone();
                        self.dialog = Some(Dialog::PrivacyPrompt {
                            action: PrivacyAction::RevealFormPassword(form_clone),
                            input: String::new(),
                            error: String::new(),
                        });
                    } else {
                        f.reveal = value;
                    }
                }
            }
            Message::Save => self.save_form(),
            Message::DeleteRecord => self.delete_record(),
            Message::Dismiss => {
                if !self.working && !self.updating {
                    self.revealed_credentials.clear();
                    self.dialog = None;
                }
            }
            Message::Import => self.start_import_picker(),
            Message::Export => {
                if self.preferences.privacy_pin_hash.is_some() {
                    self.notice.clear();
                    self.dialog = Some(Dialog::PrivacyPrompt {
                        action: PrivacyAction::OpenExport,
                        input: String::new(),
                        error: String::new(),
                    });
                } else {
                    self.notice.clear();
                    self.dialog = Some(Dialog::ExportVault {
                        encrypted: true,
                        password: String::new(),
                        confirm: String::new(),
                        error: String::new(),
                    });
                }
            }
            Message::RemotePath(value) => self.remote_draft = value,
            Message::Navigate(path) => self.load_directory(Some(path)),
            Message::Home => self.load_directory(None),
            Message::Up => self.load_directory(Some(sftp::parent(&self.remote_path))),
            Message::Refresh => self.load_directory(Some(self.remote_path.clone())),
            Message::Selected(path, selected) => {
                if selected {
                    self.selected.insert(path);
                } else {
                    self.selected.remove(&path);
                }
            }
            Message::SelectAll => {
                let visible: Vec<_> = self
                    .entries
                    .iter()
                    .filter(|e| self.hidden || !e.name.starts_with('.'))
                    .map(|e| e.path.clone())
                    .collect();
                if visible.iter().all(|p| self.selected.contains(p)) {
                    self.selected.clear();
                } else {
                    self.selected.extend(visible);
                }
            }
            Message::Hidden(value) => self.hidden = value,
            Message::Sort(value) => self.sort = value,
            Message::Conflict(value) => self.conflict = value,
            Message::Upload(folders) => self.start_transfer(Some(folders)),
            Message::Download => self.start_transfer(None),
            Message::Cancel => {
                if let Some(cancel) = &self.transfer {
                    cancel.store(true, Ordering::Relaxed);
                    self.set_notice(
                        "Cancelando… una operación de red puede tardar hasta 30 s",
                        false,
                    );
                }
            }
            Message::NewDirectory => {
                self.notice.clear();
                self.dialog = Some(Dialog::Remote {
                    rename: None,
                    value: String::new(),
                });
            }
            Message::Rename => {
                if self.selected.len() == 1 {
                    let path = self.selected.iter().next().unwrap().clone();
                    let value = path.rsplit('/').next().unwrap_or("").to_string();
                    self.notice.clear();
                    self.dialog = Some(Dialog::Remote {
                        rename: Some(path),
                        value,
                    });
                }
            }
            Message::DeleteRemote => self.remote_change(true),
            Message::RemoteApply => self.remote_change(false),
            Message::ClearNotice => {
                self.notice.clear();
                self.notice_is_error = false;
            }
        }
        Task::none()
    }

    fn save_form(&mut self) {
        if self.working {
            return;
        }
        let Some(Dialog::Form(form)) = &self.dialog else {
            return;
        };
        let form = form.clone();
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let tx = self.tx.clone();
        self.working = true;
        std::thread::spawn(move || {
            let result = (|| {
                let required = |key: &str| -> Result<String, String> {
                    let value = form.get(key);
                    if value.trim().is_empty() {
                        Err(format!("Falta completar: {key}"))
                    } else {
                        Ok(value)
                    }
                };
                let port = |key: &str| -> Result<i64, String> {
                    let p = required(key)?
                        .parse::<u16>()
                        .map_err(|_| format!("Puerto inválido: {key}"))?;
                    if p == 0 {
                        Err("El puerto debe estar entre 1 y 65535".into())
                    } else {
                        Ok(p as i64)
                    }
                };
                match form.kind {
                    FormKind::Session => {
                        let auth = form.get("auth");
                        let credential = form.get("credential");
                        let password = form.get("password");
                        if auth == "manual" && form.id.is_none() && password.is_empty() {
                            return Err("Introduce la contraseña para la nueva sesión".into());
                        }
                        backend
                            .db
                            .save_session(SessionUpsertInput {
                                id: form.id.clone(),
                                name: required("name")?,
                                host: required("host")?,
                                port: port("port")?,
                                username: if auth == "manual" {
                                    required("username")?
                                } else {
                                    String::new()
                                },
                                environment: required("environment")?,
                                group_name: required("group")?,
                                color: form.get("color"),
                                description: form.get("description"),
                                favorite: form.flag,
                                auth_kind: auth,
                                credential_id: if credential.is_empty() {
                                    None
                                } else {
                                    Some(credential)
                                },
                                password: if password.is_empty() {
                                    None
                                } else {
                                    Some(password)
                                },
                            })
                            .map_err(|e| e.to_string())?;
                    }
                    FormKind::Credential => {
                        backend
                            .db
                            .save_credential(CredentialUpsertInput {
                                id: form.id.clone(),
                                label: required("label")?,
                                username: required("username")?,
                                password: required("password")?,
                                note: form.get("note"),
                            })
                            .map_err(|e| e.to_string())?;
                    }
                }
                Ok("Cambios guardados".into())
            })();
            let _ = tx.send(Background::Changed(result));
        });
    }

    fn delete_record(&mut self) {
        if self.working {
            return;
        }
        let Some(Dialog::Form(form)) = &self.dialog else {
            return;
        };
        let Some(id) = form.id.clone() else {
            return;
        };
        let kind = form.kind.clone();
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let tx = self.tx.clone();
        self.working = true;
        std::thread::spawn(move || {
            let result = (|| {
                if !confirm(
                    "Eliminar registro",
                    "¿Eliminar este registro guardado? Las sesiones vinculadas pueden verse afectadas.",
                ) {
                    return Err("Eliminación cancelada".into());
                }
                match kind {
                    FormKind::Session => backend.db.delete_session(&id),
                    FormKind::Credential => backend.db.delete_credential(&id),
                }
                .map_err(|e| e.to_string())?;
                Ok("Registro eliminado".into())
            })();
            let _ = tx.send(Background::Changed(result));
        });
    }

    fn start_export_workspace(&mut self, passphrase: Option<String>) {
        if self.working {
            return;
        }
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let tx = self.tx.clone();
        self.working = true;
        std::thread::spawn(move || {
            let result = (|| {
                let is_encrypted = passphrase.is_some();
                let dialog = if is_encrypted {
                    rfd::FileDialog::new()
                        .add_filter("Respaldo cifrado OpenTermX", &["otxvault"])
                        .set_file_name("opentermx-respaldo.otxvault")
                } else {
                    rfd::FileDialog::new()
                        .add_filter("JSON", &["json"])
                        .set_file_name("opentermx-credenciales-sesiones.json")
                };
                let Some(path) = dialog.save_file() else {
                    return Err("Exportación cancelada".into());
                };
                let data = backend
                    .db
                    .export_workspace_data()
                    .map_err(|e| e.to_string())?;
                let bytes = match passphrase {
                    Some(pass) => vault::encrypt_workspace_backup(&data, &pass)?,
                    None => serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?,
                };
                std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
                vault::enforce_private_file_permissions(&path);
                if is_encrypted {
                    Ok(format!("Respaldo cifrado exportado: {}", path.display()))
                } else {
                    Ok(format!("Exportado (JSON): {}", path.display()))
                }
            })();
            let _ = tx.send(Background::Changed(result));
        });
    }

    fn start_import_picker(&mut self) {
        if self.working {
            return;
        }
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let tx = self.tx.clone();
        self.working = true;
        std::thread::spawn(move || {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("Respaldo OpenTermX", &["otxvault", "json"])
                .pick_file()
            else {
                let _ = tx.send(Background::Changed(Err("Importación cancelada".into())));
                return;
            };
            let bytes = match std::fs::read(&path) {
                Ok(b) => b,
                Err(e) => {
                    let _ = tx.send(Background::Changed(Err(e.to_string())));
                    return;
                }
            };
            if vault::is_encrypted_backup(&bytes) {
                let _ = tx.send(Background::ImportVaultLoaded { path, bytes });
                return;
            }
            let result = (|| {
                let data: WorkspaceTransferData =
                    serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                if !confirm(
                    "Importar sesiones y credenciales",
                    &format!(
                        "Importar {} sesiones y {} credenciales. Los registros con el mismo ID se actualizarán. ¿Continuar?",
                        data.sessions.len(),
                        data.credentials.len()
                    ),
                ) {
                    return Err("Importación cancelada".into());
                }
                backend
                    .db
                    .import_workspace_data(data)
                    .map_err(|e| e.to_string())?;
                Ok("Importación completada".into())
            })();
            let _ = tx.send(Background::Changed(result));
        });
    }

    fn finish_import_data(&mut self, data: WorkspaceTransferData) {
        if self.working {
            return;
        }
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let tx = self.tx.clone();
        self.working = true;
        std::thread::spawn(move || {
            let result = (|| {
                if !confirm(
                    "Importar respaldo cifrado",
                    &format!(
                        "Importar {} sesiones y {} credenciales. Los registros con el mismo ID se actualizarán. ¿Continuar?",
                        data.sessions.len(),
                        data.credentials.len()
                    ),
                ) {
                    return Err("Importación cancelada".into());
                }
                backend
                    .db
                    .import_workspace_data(data)
                    .map_err(|e| e.to_string())?;
                Ok("Respaldo cifrado importado correctamente".into())
            })();
            let _ = tx.send(Background::Changed(result));
        });
    }

    fn start_transfer(&mut self, upload: Option<bool>) {
        if self.transfer.is_some() || self.listing || self.remote_path.is_empty() {
            return;
        }
        if upload.is_none() && self.selected.is_empty() {
            return;
        }
        let Some(id) = self.active_session().map(str::to_owned) else {
            return;
        };
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let tx = self.tx.clone();
        let remote = self.remote_path.clone();
        let selected: Vec<_> = self.selected.iter().cloned().collect();
        let conflict = self.conflict;
        let cancel = Arc::new(AtomicBool::new(false));
        self.transfer = Some(cancel.clone());
        self.progress = Progress::default();
        std::thread::spawn(move || {
            let result = (|| {
                let mut sources = Vec::new();
                let mut destination = PathBuf::new();
                match upload {
                    Some(folders) => {
                        let dialog = rfd::FileDialog::new().set_title(if folders {
                            "Subir carpetas (incluye su contenido)"
                        } else {
                            "Subir archivos"
                        });
                        let picked = if folders {
                            dialog.pick_folders()
                        } else {
                            dialog.pick_files()
                        };
                        let Some(paths) = picked else {
                            return Ok(None);
                        };
                        sources = paths;
                    }
                    None => {
                        let Some(path) = rfd::FileDialog::new()
                            .set_title("Carpeta de destino de la descarga")
                            .pick_folder()
                        else {
                            return Ok(None);
                        };
                        destination = path;
                    }
                }
                if cancel.load(Ordering::Relaxed) {
                    return Err("Transferencia cancelada".into());
                }
                if conflict == Conflict::Overwrite
                    && !confirm(
                        "Reemplazar archivos",
                        "Los archivos existentes con el mismo nombre serán reemplazados cuando cada transferencia termine. ¿Continuar?",
                    )
                {
                    return Ok(None);
                }
                let ssh = backend.connect(&id)?;
                let sftp = ssh.sftp().map_err(|e| e.to_string())?;
                let mut transfer = Transfer {
                    sftp: &sftp,
                    ssh: &ssh,
                    cancel,
                    conflict,
                    progress: Progress::default(),
                    notify: Box::new(|p| {
                        let _ = tx.send(Background::Progress(p.clone()));
                    }),
                };
                let result = if upload.is_some() {
                    transfer.upload(&sources, &remote)
                } else {
                    transfer.download(&selected, &destination)
                };
                let _ = tx.send(Background::Progress(transfer.progress.clone()));
                result.map(Some)
            })();
            let _ = tx.send(Background::TransferFinished(result));
        });
    }

    fn remote_change(&mut self, delete: bool) {
        if self.working || self.transfer.is_some() {
            return;
        }
        let Some(id) = self.active_session().map(str::to_owned) else {
            return;
        };
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let (rename, value) = match &self.dialog {
            Some(Dialog::Remote { rename, value }) => (rename.clone(), value.clone()),
            _ if delete => (None, String::new()),
            _ => return,
        };
        let selected: Vec<_> = self.selected.iter().cloned().collect();
        if delete && selected.is_empty() {
            return;
        }
        let remote = self.remote_path.clone();
        let tx = self.tx.clone();
        self.working = true;
        std::thread::spawn(move || {
            let result = (|| {
                if delete
                    && !confirm(
                        "Eliminar del servidor",
                        &format!(
                            "¿Eliminar permanentemente {} elemento(s) y el contenido de sus carpetas?\n{}",
                            selected.len(),
                            selected.join("\n")
                        ),
                    )
                {
                    return Err("Eliminación cancelada".into());
                }
                let ssh = backend.connect(&id)?;
                let sftp = ssh.sftp().map_err(|e| e.to_string())?;
                if delete {
                    for path in &selected {
                        sftp::remove(&sftp, path, &AtomicBool::new(false), 0)?;
                    }
                } else if let Some(path) = rename {
                    sftp::rename(&sftp, &path, &value)?;
                } else {
                    sftp::mkdir(&sftp, &remote, &value)?;
                }
                Ok("Operación SFTP completada".into())
            })();
            let _ = tx.send(Background::Changed(result));
        });
    }

    fn topbar_view(&self) -> Element<'_, Message> {
        let context = self
            .active_session()
            .and_then(|id| self.sessions.iter().find(|s| s.id == id));

        let mut brand_row = row![
            button(icon(
                IconKind::Sidebar,
                16.0,
                if self.preferences.sidebar_hidden {
                    IconColor::Dim
                } else {
                    IconColor::Accent
                }
            ))
            .on_press(Message::Sidebar)
            .padding([6, 7])
            .style(if self.preferences.sidebar_hidden {
                theme::ghost_button
            } else {
                theme::selected_button
            }),
            image(self.logo.clone()).width(30).height(30),
            column![
                row![
                    text("OpenTermX").size(15).font(font_semibold()),
                    button(
                        text(if self.checking_updates {
                            "Buscando…".to_string()
                        } else {
                            format!("v{}", updater::CURRENT_VERSION)
                        })
                        .size(10)
                        .font(font_mono())
                        .style(theme::dim_text)
                    )
                    .on_press_maybe((!self.checking_updates && !self.updating).then_some(Message::CheckUpdates))
                    .padding([2, 7])
                    .style(theme::secondary_button),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            ]
            .spacing(1),
        ]
        .spacing(9)
        .align_y(Alignment::Center);

        if let Some(s) = context {
            let accent = theme::session_accent(s);
            brand_row = brand_row
                .push(Space::new().width(4))
                .push(theme::hairline_v(22))
                .push(Space::new().width(4))
                .push(
                    container(
                        row![
                            container(Space::new())
                                .width(7)
                                .height(7)
                                .style(theme::status_dot(accent)),
                            text(theme::env_badge(&s.environment))
                                .size(10)
                                .font(font_mono_semibold())
                                .style(theme::text_color(accent)),
                            text(theme::truncate_text(
                                &format!("{} · {}@{}", s.name, s.username, s.host),
                                36
                            ))
                            .size(11)
                            .font(font_mono())
                            .style(theme::soft_text),
                        ]
                        .spacing(7)
                        .align_y(Alignment::Center),
                    )
                    .padding([4, 10])
                    .style(theme::chip_surface),
                );
        }

        let mut actions = row![].spacing(7).align_y(Alignment::Center);

        if let Some(info) = &self.update_available {
            let emerald = theme::rgb(0x16, 0xa3, 0x4a);
            actions = actions.push(
                button(
                    row![
                        icon(IconKind::Download, 13.0, IconColor::Fixed(emerald)),
                        text(format!("Actualizar v{}", info.version))
                            .size(11)
                            .font(font_semibold())
                            .style(theme::text_color(emerald)),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::OpenUpdateDialog)
                .padding([6, 10])
                .style(theme::selected_button),
            );
        }

        actions = actions
            .push(
                button(
                    row![
                        icon(IconKind::Plus, 13.0, IconColor::White),
                        text("Nueva sesión").size(12).font(font_semibold()),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::NewSession)
                .padding([7, 12])
                .style(theme::primary_button),
            )
            .push(
                button(
                    row![
                        icon(IconKind::Key, 13.0, IconColor::Soft),
                        text("Credenciales").size(12).font(font_medium()),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::Credentials)
                .padding([7, 11])
                .style(theme::secondary_button),
            )
            .push(
                button(
                    row![
                        icon(
                            IconKind::FolderOpen,
                            13.0,
                            if self.sftp_visible {
                                IconColor::Accent
                            } else {
                                IconColor::Soft
                            }
                        ),
                        text("SFTP").size(12).font(font_medium()),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::Sftp)
                .padding([7, 11])
                .style(if self.sftp_visible {
                    theme::selected_button
                } else {
                    theme::secondary_button
                }),
            )
            .push(theme::hairline_v(22))
            .push(
                button(icon(
                    if self.preferences.dark {
                        IconKind::Sun
                    } else {
                        IconKind::Moon
                    },
                    15.0,
                    if self.preferences.dark {
                        IconColor::Warning
                    } else {
                        IconColor::Accent
                    },
                ))
                .on_press(Message::Theme)
                .padding([7, 8])
                .style(theme::secondary_button),
            );

        container(
            row![brand_row, Space::new().width(Length::Fill), actions]
                .spacing(10)
                .align_y(Alignment::Center),
        )
        .padding([8, 12])
        .width(Length::Fill)
        .style(theme::top_bar)
        .into()
    }

    fn view(&self) -> Element<'_, Message> {
        let workspace_pane = stack![workspace::view(self), sidebar::sidebar_rail(self)]
            .width(Length::Fill)
            .height(Length::Fill);

        let mut body = row![]
            .spacing(4)
            .width(Length::Fill)
            .height(Length::Fill);
        if !self.preferences.sidebar_hidden {
            body = body.push(sidebar::view(self));
        }
        body = body.push(workspace_pane);
        if self.sftp_visible {
            body = body.push(explorer::view(self));
        }

        let mut layout = column![self.topbar_view(), body]
            .spacing(8)
            .width(Length::Fill)
            .height(Length::Fill);

        if self.transfer.is_some() {
            layout = layout.push(
                container(
                    row![
                        icon(IconKind::Upload, 14.0, IconColor::Accent),
                        text("TRANSFIRIENDO")
                            .size(10)
                            .font(font_semibold())
                            .style(theme::accent_text),
                        text(format!(
                            "{} archivos · {} · {}",
                            self.progress.files,
                            theme::format_bytes(self.progress.bytes),
                            self.progress.current
                        ))
                        .size(12)
                        .font(font_mono())
                        .width(Length::Fill),
                        button(
                            row![
                                icon(IconKind::Close, 12.0, IconColor::White),
                                text("Cancelar").size(11).font(font_semibold()),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center)
                        )
                        .on_press(Message::Cancel)
                        .padding([5, 11])
                        .style(theme::danger_solid_button),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding([8, 14])
                .width(Length::Fill)
                .style(theme::transfer_bar),
            );
        }

        if !self.notice.is_empty() && self.dialog.is_none() {
            layout = layout.push(
                container(
                    row![
                        icon(
                            if self.notice_is_error {
                                IconKind::Warning
                            } else {
                                IconKind::Info
                            },
                            15.0,
                            if self.notice_is_error {
                                IconColor::Danger
                            } else {
                                IconColor::Accent
                            }
                        ),
                        text(if self.notice_is_error {
                            "AVISO"
                        } else {
                            "ESTADO"
                        })
                        .size(10)
                        .font(font_semibold())
                        .style(if self.notice_is_error {
                            theme::danger_text
                        } else {
                            theme::accent_text
                        }),
                        scrollable(text(&self.notice).size(12))
                            .height(Length::Shrink)
                            .style(theme::slim_scrollable)
                            .width(Length::Fill),
                        button(icon(IconKind::Close, 12.0, IconColor::Dim))
                            .on_press(Message::ClearNotice)
                            .padding([4, 6])
                            .style(theme::ghost_button),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding([8, 14])
                .width(Length::Fill)
                .style(theme::notice_bar(self.notice_is_error)),
            );
        }

        let base: Element<_> = container(layout)
            .padding(10)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::app_shell)
            .into();

        if let Some(dialog) = &self.dialog {
            let width = dialogs::dialog_width(dialog);
            let overlay = container(opaque(
                container(dialogs::view(self, dialog))
                    .padding(22)
                    .width(width)
                    .max_height(760)
                    .style(theme::dialog_surface),
            ))
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(|_| container::Style {
                background: Some(Color::from_rgba(0.02, 0.04, 0.09, 0.68).into()),
                ..Default::default()
            });
            stack![base, opaque(overlay)].into()
        } else if let Some(pos) = self.context_menu {
            stack![base, self.terminal_context_menu(pos)].into()
        } else {
            base
        }
    }

    fn terminal_context_menu(&self, pos: Point) -> Element<'_, Message> {
        let menu_w = 232.0_f32;
        let menu_h = 248.0_f32;
        let x = pos
            .x
            .min((self.window_size.width - menu_w - 12.0).max(8.0))
            .max(8.0);
        let y = pos
            .y
            .min((self.window_size.height - menu_h - 12.0).max(8.0))
            .max(8.0);

        let has_selection = self
            .tabs
            .iter()
            .find(|t| Some(t.id) == self.active)
            .map(|t| !t.terminal.selected_text().is_empty())
            .unwrap_or(false);

        let (copy_key, paste_key, zoom_in_key, zoom_out_key, zoom_reset_key) =
            if cfg!(target_os = "macos") {
                ("⌘C", "⌘V", "⌘+", "⌘-", "⌘0")
            } else {
                ("Ctrl+Shift+C", "Ctrl+Shift+V", "Ctrl++", "Ctrl+-", "Ctrl+0")
            };

        let menu_item = |kind: IconKind,
                         label: &'static str,
                         shortcut: &'static str,
                         msg: Option<Message>|
         -> Element<'_, Message> {
            button(
                row![
                    icon(
                        kind,
                        13.0,
                        if msg.is_some() {
                            IconColor::Soft
                        } else {
                            IconColor::Dim
                        }
                    ),
                    text(label)
                        .size(12)
                        .font(font_medium())
                        .width(Length::Fill),
                    text(shortcut)
                        .size(10)
                        .font(font_mono())
                        .style(theme::dim_text),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .on_press_maybe(msg)
            .padding([7, 10])
            .width(Length::Fill)
            .style(theme::ghost_button)
            .into()
        };

        let menu_card = opaque(
            container(
                column![
                    menu_item(
                        IconKind::Copy,
                        "Copiar",
                        copy_key,
                        has_selection.then_some(Message::TerminalCopy),
                    ),
                    menu_item(
                        IconKind::Paste,
                        "Pegar",
                        paste_key,
                        Some(Message::TerminalPasteRequest),
                    ),
                    theme::hairline_h(),
                    menu_item(IconKind::Plus, "Acercar", zoom_in_key, Some(Message::Zoom(1))),
                    menu_item(
                        IconKind::Minus,
                        "Alejar",
                        zoom_out_key,
                        Some(Message::Zoom(-1)),
                    ),
                    menu_item(
                        IconKind::Refresh,
                        "Tamaño normal",
                        zoom_reset_key,
                        Some(Message::Zoom(0)),
                    ),
                    theme::hairline_h(),
                    menu_item(
                        IconKind::Plug,
                        "Reconectar sesión",
                        "",
                        Some(Message::Reconnect),
                    ),
                ]
                .spacing(2),
            )
            .padding(6)
            .width(menu_w)
            .style(theme::dialog_surface),
        );

        let backdrop = mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
            .on_press(Message::CloseContextMenu)
            .on_right_press(Message::CloseContextMenu);

        let positioned_menu = container(menu_card)
            .padding(Padding {
                top: y,
                left: x,
                right: 0.0,
                bottom: 0.0,
            })
            .width(Length::Fill)
            .height(Length::Fill);

        stack![backdrop, positioned_menu].into()
    }
}

fn resolve_worker_command(executable: &std::path::Path, session_id: &str) -> (String, Vec<String>) {
    let worker_name = if cfg!(windows) {
        "opentermx-worker.exe"
    } else {
        "opentermx-worker"
    };
    if let Some(worker_path) = executable
        .parent()
        .map(|dir| dir.join(worker_name))
        .filter(|path| path.is_file())
    {
        return (
            worker_path.to_string_lossy().into_owned(),
            vec!["--ssh-worker".into(), session_id.to_owned()],
        );
    }
    (
        executable.to_string_lossy().into_owned(),
        vec!["--ssh-worker".into(), session_id.to_owned()],
    )
}

fn confirm(title: &str, description: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title(title)
        .set_description(description)
        .set_level(rfd::MessageLevel::Warning)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}
