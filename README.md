<div align="center">

<img src="assets/app-icon.png" alt="OpenTermX Logo" width="104" />

# OpenTermX

**Cliente SSH y explorador SFTP de escritorio, 100% nativo en Rust.**

Rápido, liviano y multiplataforma — construido con `iced`, `alacritty_terminal` (`iced_term`), `ssh2` y `SQLite`, sin Electron ni WebViews.

[![Rust](https://img.shields.io/badge/Rust-100%25%20Nativo-orange?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Release](https://img.shields.io/github/v/release/chipcrack/OpenTermX?style=for-the-badge&logo=github&color=2563EB)](https://github.com/chipcrack/OpenTermX/releases/latest)
[![Plataformas](https://img.shields.io/badge/Plataformas-Linux%20%7C%20macOS%20%7C%20Windows-10B981?style=for-the-badge)](#descarga-e-instalación)
[![Licencia](https://img.shields.io/badge/Licencia-MIT-6366F1?style=for-the-badge)](Cargo.toml)

<p>
  <a href="#características">Características</a> •
  <a href="#descarga-e-instalación">Descarga e instalación</a> •
  <a href="#atajos-de-teclado">Atajos</a> •
  <a href="#arquitectura-y-stack">Arquitectura</a> •
  <a href="#desarrollo-local">Desarrollo</a> •
  <a href="#empaquetado-y-releases">Releases</a>
</p>

</div>

---

## Características

| Módulo | Qué incluye |
| :--- | :--- |
| **Terminal SSH moderna** | Múltiples pestañas con color por sesión, cursor vertical luminoso, selección estilizada, menú contextual con clic derecho, zoom fluido y soporte completo de teclado numérico (*Numpad*). |
| **6 temas de terminal en vivo** | Cambia el esquema de colores al instante desde la barra de herramientas: **Tokyo Night**, **Catppuccin**, **Dracula**, **Cyber Ocean**, **Emerald** y **Daylight**. |
| **Explorador SFTP integrado** | Navegación remota con *breadcrumbs* clicables, subida y descarga de archivos, creación de carpetas, renombrado, borrado y control de conflictos. |
| **Sesiones y credenciales** | Organización por grupos colapsables, búsqueda en tiempo real, filtro de favoritos, etiquetas de entorno (`DEV`, `STG`, `PRD`), colores personalizados e importación/exportación en JSON. |
| **Bóveda cifrada (SQLCipher)** | Toda la base de datos `opentermx.sqlite3` (contraseñas, IPs, hosts y usuarios) se cifra con **AES-256** mediante llave aleatoria guardada en el **llavero nativo del SO** (*GNOME Keyring / KWallet*, *Keychain*, *Credential Manager*), con desbloqueo silencioso al abrir la app y permisos `0600`. |
| **Clave de privacidad y respaldos** | Clave opcional (**Argon2id**) que solo se solicita al **ver contraseñas** o **exportar** (sin interrumpir tus conexiones SSH), más exportación e importación cifrada en formato **`.otxvault`** (`Argon2id + AES-256-GCM`). |
| **Seguridad SSH (TOFU)** | Verificación de huella **SHA-256** del servidor antes de enviar credenciales, almacén dedicado (`known-hosts.sqlite3`) y bloqueo automático ante cambios inesperados de clave. |
| **Actualizador integrado** | Comprueba nuevas versiones en GitHub Releases, valida integridad con `SHA256SUMS.txt` y aplica o lanza el instalador cerrando la instancia anterior de forma segura. |
| **Interfaz Claro / Oscuro** | Diseño nativo GPU-acelerado con `iced 0.14`, barra superior flotante e íconos vectoriales nítidos sin dependencias web. |

---

## Descarga e instalación

Descarga la última versión desde [**GitHub Releases**](https://github.com/chipcrack/OpenTermX/releases/latest). Cada publicación incluye verificación de integridad mediante `SHA256SUMS.txt`.

| Sistema Operativo | Arquitectura | Formatos disponibles |
| :--- | :--- | :--- |
| **Linux** (Ubuntu / Debian / otros) | `x86_64` | `.deb`, `.AppImage`, binario portable |
| **macOS** (Apple Silicon) | `aarch64` | `.dmg` (instalador visual), binario portable |
| **Windows** | `x86_64` | `setup.exe` (NSIS en Español / Inglés), binario portable `.exe` |

### Linux

- **Debian / Ubuntu (`.deb`)**:
  ```bash
  sudo apt install ./OpenTermX_*.deb
  ```
- **Portable (`.AppImage`)**:
  ```bash
  chmod +x OpenTermX_*.AppImage
  ./OpenTermX_*.AppImage
  ```

### Windows

Descarga y ejecuta `OpenTermX_*_setup.exe` (instalador NSIS con selector de idioma Español/Inglés), o usa directamente el ejecutable portable `.exe`.

### macOS (Apple Silicon)

1. Descarga y abre el archivo `.dmg`.
2. Arrastra **OpenTermX** a la carpeta **Applications**.

> [!NOTE]
> **Aviso de Gatekeeper en macOS:** Al no contar con una firma de pago del *Apple Developer Program*, macOS aplica cuarentena a las apps descargadas de internet y puede mostrar el aviso *"OpenTermX está dañado y no puede abrirse"*.
>
> Para habilitarlo una única vez después de copiarlo a `/Applications`, ejecuta en Terminal:
> ```bash
> xattr -cr /Applications/OpenTermX.app
> ```
> Luego ábrelo normalmente (si solicita confirmación adicional, ve a **Configuración del Sistema → Privacidad y seguridad → Abrir de todas formas**).

---

## Atajos de teclado

| Acción | Linux / Windows | macOS |
| :--- | :--- | :--- |
| **Copiar selección** | `Ctrl + Shift + C` o `Ctrl + Insert` | `⌘ + C` |
| **Pegar** | `Ctrl + Shift + V` o `Shift + Insert` | `⌘ + V` |
| **Acercar texto (Zoom +)** | `Ctrl + +` / `Ctrl + =` / `Ctrl + Rueda arriba` | `⌘ + +` / `⌘ + Rueda arriba` |
| **Alejar texto (Zoom -)** | `Ctrl + -` / `Ctrl + Rueda abajo` | `⌘ + -` / `⌘ + Rueda abajo` |
| **Restablecer tamaño** | `Ctrl + 0` | `⌘ + 0` |
| **Menú contextual** | Clic derecho sobre la terminal | Clic derecho sobre la terminal |

---

## Arquitectura y stack

OpenTermX es un único proyecto Rust sin dependencias de Node.js ni motores de navegador:

| Componente | Crate / Tecnología |
| :--- | :--- |
| **Interfaz gráfica nativa** | [`iced 0.14`](https://iced.rs/) (`tokio`, `canvas`, `image`, `advanced`) |
| **Emulador de terminal** | `iced_term` + `alacritty_terminal` (vendored en `vendor/iced_term/`) |
| **Protocolo SSH & SFTP** | `ssh2` (`vendored-openssl` en Linux/macOS, `openssl-on-win32` en Windows) |
| **Persistencia cifrada** | `rusqlite` con **SQLCipher** embebido (`AES-256`) + `keyring` (llavero nativo del SO) |
| **Criptografía de respaldos** | `argon2` (`Argon2id`) + `aes-gcm` (`AES-256-GCM`) + `zeroize` |
| **Actualizador seguro** | `ureq` (TLS/rustls) + `sha2` + `self-replace` |
| **Empaquetado nativo** | `cargo-packager` (`.deb`, `.AppImage`, `.app`, `NSIS`) + `create-dmg` |

<details>
<summary><strong>Estructura del repositorio</strong></summary>

```text
OpenTermX/
├── assets/                  # Logo e íconos multiplataforma (.png, .ico, .icns)
├── database/                # Esquema SQLite (schema.sql)
├── native/
│   ├── main.rs              # Punto de entrada del binario `opentermx`
│   ├── lib.rs               # Módulos del core
│   ├── connection.rs        # Conexiones SSH y autenticación
│   ├── host_keys.rs         # Verificación TOFU y almacén known-hosts
│   ├── sftp.rs              # Cliente y transferencias SFTP
│   ├── storage.rs           # Persistencia SQLite (sesiones y credenciales)
│   ├── updater.rs           # Auto-actualizador multiplataforma con SHA-256
│   ├── vault.rs             # Llavero del SO, clave de privacidad y respaldos .otxvault
│   ├── worker.rs            # Tareas asíncronas en segundo plano
│   ├── models/              # Modelos de datos (Session, Credential, Transfer)
│   └── ui/                  # Interfaz modular en iced
│       ├── mod.rs           # Estado global, barra superior, eventos y atajos
│       ├── theme.rs         # Tokens Claro/Oscuro y 6 temas de terminal
│       ├── sidebar.rs       # Lista de sesiones, grupos, buscador y favoritos
│       ├── workspace.rs     # Pestañas, toolbar y vista de terminal
│       ├── explorer.rs      # Panel explorador SFTP
│       ├── dialogs.rs       # Modales (sesión, credenciales, SFTP, updates)
│       └── icons.rs         # Íconos vectoriales con iced::canvas
├── packaging/               # Plantilla .desktop (Linux) y fondo .dmg (macOS)
├── vendor/iced_term/        # Emulador de terminal adaptado (Numpad, zoom, cursor)
├── build.rs                 # Recursos e ícono embebido en Windows
└── Cargo.toml               # Configuración del paquete y cargo-packager
```

</details>

---

## Desarrollo local

### Requisitos

- **Rust** (edición 2021, `rustc` y `cargo` recientes vía [rustup](https://rustup.rs/)).
- En **Linux**, librerías de desarrollo básicas de ventana/gráficos y compilación C (`build-essential`, `pkg-config`, `libxkbcommon-dev`, `libwayland-dev` o `libx11-dev`). OpenSSL y SQLite se compilan embebidos automáticamente.

### Comandos principales

```bash
# Clonar el repositorio
git clone https://github.com/chipcrack/OpenTermX.git
cd OpenTermX

# Ejecutar en modo desarrollo
cargo run --bin opentermx

# Ejecutar la suite de pruebas
cargo test --locked

# Compilar binario optimizado de producción
cargo build --release --bin opentermx
```

---

## Almacenamiento de datos

OpenTermX guarda toda tu configuración localmente en el directorio estándar de datos de tu sistema operativo, manteniendo **compatibilidad total** con bases de datos de versiones anteriores (`v0.1.x`):

| Sistema Operativo | Ruta de datos |
| :--- | :--- |
| **Linux** | `~/.local/share/com.opentermx.desktop/` |
| **macOS** | `~/Library/Application Support/com.opentermx.desktop/` |
| **Windows** | `%APPDATA%\com.opentermx.desktop\` |

Archivos almacenados:
- `opentermx.sqlite3` — Base de datos cifrada con **SQLCipher (AES-256)** usando una llave de 256 bits guardada en el llavero del sistema operativo (permisos `0600` en Linux/macOS). Si actualizas desde una versión anterior en texto plano, se migra automáticamente de forma atómica y verificada.
- `known-hosts.sqlite3` — Huellas SHA-256 de servidores SSH verificados.
- `native-preferences.json` — Tema de la app, tema de terminal, tamaño de fuente y hash `Argon2id` de la clave de privacidad (si está activada).

---

## Empaquetado y releases

El proyecto incluye integración continua en [`.github/workflows/release.yml`](.github/workflows/release.yml) que compila automáticamente para **Linux**, **macOS (Apple Silicon)** y **Windows**, firma *ad-hoc* el bundle de macOS, genera `SHA256SUMS.txt` y construye las notas de la versión a partir de los commits.

Para publicar una nueva versión:

```bash
git tag -a v0.2.3 -m "Resumen de la versión"
git push origin v0.2.3
```

Para empaquetar localmente con [`cargo-packager`](https://github.com/crabnebula-dev/cargo-packager):

```bash
cargo install cargo-packager --locked
cargo packager --release
```

---

## Licencia

Distribuido bajo licencia **MIT**. Consulta [`Cargo.toml`](Cargo.toml) para más información.
