//! Cross-platform auto-updater against GitHub Releases (`chipcrack/OpenTermX`).
//!
//! Guarantees safe updates across Linux, macOS, and Windows:
//! - Only accepts HTTPS URLs from official GitHub release hosts.
//! - Requires `SHA256SUMS.txt` and verifies the exact SHA-256 digest before
//!   replacing any binary or launching any installer.
//! - Supports both atomic in-place replacement (`self-replace` / AppImage) and
//!   native system installers (Windows NSIS, macOS DMG, Linux DEB) when the
//!   installed executable lives in a read-only system directory.
//! - Never touches user data (`opentermx.sqlite3`, `known-hosts.sqlite3`, preferences).

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde::Deserialize;
use sha2::{Digest, Sha256};

pub const GITHUB_REPO: &str = "chipcrack/OpenTermX";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const CHECKSUMS_ASSET: &str = "SHA256SUMS.txt";

const ALLOWED_HOSTS: &[&str] = &[
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallStrategy {
    /// Atomically replace the running executable (or AppImage) and relaunch.
    SelfReplace,
    /// Verify SHA-256 and open/execute the platform's native installer package.
    RunInstaller,
}

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub tag: String,
    pub release_url: String,
    pub notes: String,
    pub asset_name: String,
    pub asset_url: String,
    pub asset_size: u64,
    pub checksums_url: Option<String>,
    pub strategy: InstallStrategy,
}

impl UpdateInfo {
    pub fn strategy_summary(&self) -> &'static str {
        match self.strategy {
            InstallStrategy::SelfReplace => "Reemplazo automático del ejecutable y reinicio",
            InstallStrategy::RunInstaller => match std::env::consts::OS {
                "windows" => "Instalador oficial de Windows (NSIS)",
                "macos" => "Imagen oficial de macOS (.dmg)",
                _ => "Paquete oficial del sistema (.deb)",
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DownloadProgress {
    pub downloaded: u64,
    pub total: u64,
}

#[derive(Clone, Debug)]
pub enum InstallOutcome {
    /// Binary replaced and new instance spawned; current process should exit.
    Restarting,
    /// Native installer or package was verified and launched.
    InstallerLaunched {
        path: PathBuf,
        close_app: bool,
        message: String,
    },
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Clone, Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

fn http_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(60))
        .user_agent(&format!("OpenTermX/{CURRENT_VERSION}"))
        .build()
}

pub fn validate_github_https_url(url: &str) -> Result<(), String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| format!("URL insegura rechazada: {url}"))?;
    let host = rest
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if ALLOWED_HOSTS.contains(&host.as_str()) {
        Ok(())
    } else {
        Err(format!("Host de actualización no autorizado: {host}"))
    }
}

/// Parse `v1.2.3` or `1.2.3` (ignoring pre-release/build suffixes) into `(major, minor, patch)`.
pub fn parse_semver(version: &str) -> Option<(u64, u64, u64)> {
    let clean = version
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V');
    let core = clean.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

/// Parse a `SHA256SUMS.txt` file (`<hex>  <filename>` or `<hex> *<filename>`) for `target_name`.
pub fn parse_checksum_for(checksums_text: &str, target_name: &str) -> Option<String> {
    let normalized_target = target_name.trim_start_matches("./");
    for line in checksums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let hash = parts.next()?;
        let rest = trimmed[hash.len()..].trim_start();
        let filename = rest.trim_start_matches('*').trim_start_matches("./");
        if filename == normalized_target
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn executable_is_writable(path: &Path) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    let probe = parent.join(format!(".opentermx-write-probe-{}", std::process::id()));
    match OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn select_platform_asset(
    assets: &[GithubAsset],
    os: &str,
    arch: &str,
    exe_writable: bool,
    appimage_path: Option<&Path>,
    in_program_files: bool,
) -> Option<(GithubAsset, InstallStrategy)> {
    let find_exact = |name: &str| {
        assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(name))
            .cloned()
    };
    let find_matching = |pred: &dyn Fn(&str) -> bool| {
        assets
            .iter()
            .find(|a| pred(&a.name.to_ascii_lowercase()))
            .cloned()
    };

    match os {
        "windows" => {
            let portable_name = format!("opentermx-windows-{arch}.exe");
            let installer = find_matching(&|n| {
                n.ends_with(".exe") && (n.contains("setup") || n.contains("nsis"))
            })
            .or_else(|| find_matching(&|n| n.ends_with(".msi")));

            if (!exe_writable || in_program_files) && installer.is_some() {
                return installer.map(|a| (a, InstallStrategy::RunInstaller));
            }
            if exe_writable {
                if let Some(bin) = find_exact(&portable_name) {
                    return Some((bin, InstallStrategy::SelfReplace));
                }
            }
            installer.map(|a| (a, InstallStrategy::RunInstaller))
        }
        "macos" => {
            let bin_name = format!("opentermx-macos-{arch}");
            let arch_aliases: &[&str] = match arch {
                "aarch64" => &["aarch64", "arm64", "universal"],
                "x86_64" => &["x86_64", "x64", "amd64", "universal"],
                _ => &[arch],
            };
            let dmg = find_matching(&|n| {
                n.ends_with(".dmg") && arch_aliases.iter().any(|tag| n.contains(tag))
            })
            .or_else(|| find_matching(&|n| n.ends_with(".dmg")));

            if exe_writable {
                if let Some(bin) = find_exact(&bin_name) {
                    return Some((bin, InstallStrategy::SelfReplace));
                }
            }
            dmg.map(|a| (a, InstallStrategy::RunInstaller))
                .or_else(|| find_exact(&bin_name).map(|a| (a, InstallStrategy::SelfReplace)))
        }
        "linux" => {
            let bin_name = format!("opentermx-linux-{arch}");
            let arch_aliases: &[&str] = match arch {
                "x86_64" => &["amd64", "x86_64", "x64"],
                "aarch64" => &["arm64", "aarch64"],
                _ => &[arch],
            };

            if let Some(ai_path) = appimage_path {
                if executable_is_writable(ai_path) {
                    let appimage = find_matching(&|n| {
                        n.ends_with(".appimage") && arch_aliases.iter().any(|tag| n.contains(tag))
                    })
                    .or_else(|| find_matching(&|n| n.ends_with(".appimage")));
                    if let Some(asset) = appimage {
                        return Some((asset, InstallStrategy::SelfReplace));
                    }
                }
            }

            if exe_writable {
                if let Some(bin) = find_exact(&bin_name) {
                    return Some((bin, InstallStrategy::SelfReplace));
                }
            }

            let deb = find_matching(&|n| {
                n.ends_with(".deb") && arch_aliases.iter().any(|tag| n.contains(tag))
            })
            .or_else(|| find_matching(&|n| n.ends_with(".deb")));

            deb.map(|a| (a, InstallStrategy::RunInstaller))
                .or_else(|| find_exact(&bin_name).map(|a| (a, InstallStrategy::SelfReplace)))
        }
        _ => None,
    }
}

/// Checks GitHub Releases for a newer version of OpenTermX.
pub fn check_for_updates() -> Result<Option<UpdateInfo>, String> {
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    validate_github_https_url(&url)?;

    let response = http_agent()
        .get(&url)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("No se pudo consultar actualizaciones: {e}"))?;

    let release: GithubRelease = response
        .into_json()
        .map_err(|e| format!("Respuesta inválida del servidor de versiones: {e}"))?;

    if release.draft || release.prerelease {
        return Ok(None);
    }

    if !is_newer_version(CURRENT_VERSION, &release.tag_name) {
        return Ok(None);
    }

    validate_github_https_url(&release.html_url)?;

    let current_exe = std::env::current_exe().ok();
    let exe_writable = current_exe
        .as_deref()
        .map(executable_is_writable)
        .unwrap_or(false);
    let appimage_env = std::env::var_os("APPIMAGE").map(PathBuf::from);
    let in_program_files = current_exe
        .as_deref()
        .map(|p| {
            let lower = p.to_string_lossy().to_ascii_lowercase();
            lower.contains("program files")
        })
        .unwrap_or(false);

    let Some((asset, strategy)) = select_platform_asset(
        &release.assets,
        std::env::consts::OS,
        std::env::consts::ARCH,
        exe_writable,
        appimage_env.as_deref(),
        in_program_files,
    ) else {
        return Ok(None);
    };

    validate_github_https_url(&asset.browser_download_url)?;

    let checksums_url = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(CHECKSUMS_ASSET))
        .map(|a| a.browser_download_url.clone());

    if let Some(ref url) = checksums_url {
        validate_github_https_url(url)?;
    }

    let version = release
        .tag_name
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_string();

    Ok(Some(UpdateInfo {
        version,
        tag: release.tag_name,
        release_url: release.html_url,
        notes: release.body.trim().to_string(),
        asset_name: asset.name,
        asset_url: asset.browser_download_url,
        asset_size: asset.size,
        checksums_url,
        strategy,
    }))
}

/// Downloads the release asset, verifies its SHA-256 against `SHA256SUMS.txt`,
/// and applies the update for Linux, macOS, or Windows.
pub fn download_and_install(
    info: &UpdateInfo,
    mut on_progress: impl FnMut(DownloadProgress),
) -> Result<InstallOutcome, String> {
    validate_github_https_url(&info.asset_url)?;
    let checksums_url = info.checksums_url.as_deref().ok_or_else(|| {
        format!(
            "El release {} no incluye {CHECKSUMS_ASSET}; por seguridad no se instalará automáticamente. Puedes abrir el release manualmente en GitHub.",
            info.tag
        )
    })?;
    validate_github_https_url(checksums_url)?;

    let agent = http_agent();
    let checksums_body = agent
        .get(checksums_url)
        .call()
        .map_err(|e| format!("No se pudo descargar {CHECKSUMS_ASSET}: {e}"))?
        .into_string()
        .map_err(|e| format!("No se pudo leer {CHECKSUMS_ASSET}: {e}"))?;

    let expected_hash = parse_checksum_for(&checksums_body, &info.asset_name).ok_or_else(|| {
        format!(
            "No se encontró el hash SHA-256 para '{}' dentro de {CHECKSUMS_ASSET}",
            info.asset_name
        )
    })?;

    let safe_name = Path::new(&info.asset_name)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty() && !s.contains(['/', '\\', '\0']))
        .ok_or("Nombre de archivo de actualización inválido")?;

    let work_dir = std::env::temp_dir()
        .join("opentermx-updates")
        .join(&info.version);
    fs::create_dir_all(&work_dir)
        .map_err(|e| format!("No se pudo crear carpeta temporal de actualización: {e}"))?;

    let final_path = work_dir.join(safe_name);
    let partial_path = work_dir.join(format!("{safe_name}.{}.part", uuid::Uuid::new_v4()));

    let response = agent
        .get(&info.asset_url)
        .call()
        .map_err(|e| format!("Error al descargar actualización: {e}"))?;

    let total = response
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(info.asset_size);

    let mut reader = response.into_reader();
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&partial_path)
        .map_err(|e| format!("No se pudo crear archivo temporal: {e}"))?;

    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut downloaded = 0u64;
    let mut last_report = Instant::now();

    on_progress(DownloadProgress { downloaded, total });

    loop {
        let n = reader
            .read(&mut buffer)
            .map_err(|e| format!("Error durante la descarga: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buffer[..n])
            .map_err(|e| format!("Error al guardar archivo descargado: {e}"))?;
        hasher.update(&buffer[..n]);
        downloaded += n as u64;
        if last_report.elapsed() >= Duration::from_millis(80) {
            on_progress(DownloadProgress { downloaded, total });
            last_report = Instant::now();
        }
    }
    file.sync_all()
        .map_err(|e| format!("No se pudo sincronizar archivo descargado: {e}"))?;
    drop(file);
    on_progress(DownloadProgress { downloaded, total });

    let actual_hash = format!("{:x}", hasher.finalize());
    if actual_hash != expected_hash {
        let _ = fs::remove_file(&partial_path);
        return Err(format!(
            "Verificación SHA-256 fallida para {safe_name}. Esperado: {expected_hash}, recibido: {actual_hash}."
        ));
    }

    if final_path.exists() {
        let _ = fs::remove_file(&final_path);
    }
    fs::rename(&partial_path, &final_path)
        .map_err(|e| format!("No se pudo finalizar archivo descargado: {e}"))?;

    apply_verified_update(&final_path, info)
}

fn apply_verified_update(downloaded: &Path, info: &UpdateInfo) -> Result<InstallOutcome, String> {
    match info.strategy {
        InstallStrategy::SelfReplace => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(downloaded, fs::Permissions::from_mode(0o755))
                    .map_err(|e| format!("No se pudieron asignar permisos de ejecución: {e}"))?;
            }

            // If running as a Linux AppImage, replace the AppImage file directly.
            if let Some(appimage_target) = std::env::var_os("APPIMAGE").map(PathBuf::from) {
                if info
                    .asset_name
                    .to_ascii_lowercase()
                    .ends_with(".appimage")
                {
                    let staging = appimage_target.with_extension("AppImage.new");
                    fs::copy(downloaded, &staging)
                        .map_err(|e| format!("No se pudo preparar la nueva AppImage: {e}"))?;
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let _ =
                            fs::set_permissions(&staging, fs::Permissions::from_mode(0o755));
                    }
                    fs::rename(&staging, &appimage_target)
                        .map_err(|e| format!("No se pudo reemplazar la AppImage actual: {e}"))?;
                    let _ = fs::remove_file(downloaded);
                    Command::new(&appimage_target)
                        .spawn()
                        .map_err(|e| format!("No se pudo reiniciar la nueva versión: {e}"))?;
                    return Ok(InstallOutcome::Restarting);
                }
            }

            let current_exe = std::env::current_exe()
                .map_err(|e| format!("No se pudo ubicar el ejecutable actual: {e}"))?;

            self_replace::self_replace(downloaded)
                .map_err(|e| format!("No se pudo reemplazar el ejecutable actual: {e}"))?;
            let _ = fs::remove_file(downloaded);

            Command::new(&current_exe)
                .spawn()
                .map_err(|e| format!("Actualización instalada, pero no se pudo reiniciar automáticamente: {e}"))?;

            Ok(InstallOutcome::Restarting)
        }
        InstallStrategy::RunInstaller => {
            if cfg!(target_os = "windows") && downloaded.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
                Command::new(downloaded)
                    .spawn()
                    .map_err(|e| format!("No se pudo ejecutar el instalador: {e}"))?;
                Ok(InstallOutcome::InstallerLaunched {
                    path: downloaded.to_path_buf(),
                    close_app: true,
                    message: format!(
                        "Instalador v{} verificado (SHA-256) e iniciado. OpenTermX se cerrará para completar la actualización.",
                        info.version
                    ),
                })
            } else {
                open::that(downloaded).map_err(|e| {
                    format!(
                        "Actualización descargada y verificada en {}, pero no se pudo abrir automáticamente: {e}",
                        downloaded.display()
                    )
                })?;
                let hint = if cfg!(target_os = "macos") {
                    format!(
                        "Imagen v{} verificada (SHA-256) y abierta. Arrastra OpenTermX a Aplicaciones para completar.",
                        info.version
                    )
                } else {
                    format!(
                        "Paquete v{} verificado (SHA-256) y abierto en {}. También puedes instalarlo con: sudo apt install \"{}\"",
                        info.version,
                        downloaded.display(),
                        downloaded.display()
                    )
                };
                Ok(InstallOutcome::InstallerLaunched {
                    path: downloaded.to_path_buf(),
                    close_app: true,
                    message: hint,
                })
            }
        }
    }
}

/// Computes SHA-256 hex digest of a local file (used in tests and verification helpers).
#[allow(dead_code)]
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 32 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_assets() -> Vec<GithubAsset> {
        vec![
            GithubAsset {
                name: "OpenTermX_0.2.0_x64-setup.exe".into(),
                browser_download_url: "https://github.com/chipcrack/OpenTermX/releases/download/v0.2.0/OpenTermX_0.2.0_x64-setup.exe".into(),
                size: 15_000_000,
            },
            GithubAsset {
                name: "opentermx-windows-x86_64.exe".into(),
                browser_download_url: "https://github.com/chipcrack/OpenTermX/releases/download/v0.2.0/opentermx-windows-x86_64.exe".into(),
                size: 14_000_000,
            },
            GithubAsset {
                name: "OpenTermX_0.2.0_aarch64.dmg".into(),
                browser_download_url: "https://github.com/chipcrack/OpenTermX/releases/download/v0.2.0/OpenTermX_0.2.0_aarch64.dmg".into(),
                size: 16_000_000,
            },
            GithubAsset {
                name: "opentermx-macos-aarch64".into(),
                browser_download_url: "https://github.com/chipcrack/OpenTermX/releases/download/v0.2.0/opentermx-macos-aarch64".into(),
                size: 15_000_000,
            },
            GithubAsset {
                name: "opentermx-macos-x86_64".into(),
                browser_download_url: "https://github.com/chipcrack/OpenTermX/releases/download/v0.2.0/opentermx-macos-x86_64".into(),
                size: 15_000_000,
            },
            GithubAsset {
                name: "OpenTermX_0.2.0_amd64.deb".into(),
                browser_download_url: "https://github.com/chipcrack/OpenTermX/releases/download/v0.2.0/OpenTermX_0.2.0_amd64.deb".into(),
                size: 14_000_000,
            },
            GithubAsset {
                name: "OpenTermX_0.2.0_amd64.AppImage".into(),
                browser_download_url: "https://github.com/chipcrack/OpenTermX/releases/download/v0.2.0/OpenTermX_0.2.0_amd64.AppImage".into(),
                size: 14_500_000,
            },
            GithubAsset {
                name: "opentermx-linux-x86_64".into(),
                browser_download_url: "https://github.com/chipcrack/OpenTermX/releases/download/v0.2.0/opentermx-linux-x86_64".into(),
                size: 13_500_000,
            },
        ]
    }

    #[test]
    fn semver_comparison_handles_tags_and_multi_digit_versions() {
        assert!(is_newer_version("0.1.9", "v0.2.0"));
        assert!(is_newer_version("0.1.9", "v0.1.10"));
        assert!(is_newer_version("0.9.0", "1.0.0"));
        assert!(!is_newer_version("0.2.0", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
        assert!(!is_newer_version("0.1.9", "invalid"));
    }

    #[test]
    fn checksum_parser_matches_standard_formats() {
        let sha = "a".repeat(64);
        let body = format!(
            "# comment\n{sha}  opentermx-linux-x86_64\n{sha} *./OpenTermX_0.2.0_x64-setup.exe\n"
        );
        assert_eq!(
            parse_checksum_for(&body, "opentermx-linux-x86_64").as_deref(),
            Some(sha.as_str())
        );
        assert_eq!(
            parse_checksum_for(&body, "OpenTermX_0.2.0_x64-setup.exe").as_deref(),
            Some(sha.as_str())
        );
        assert_eq!(parse_checksum_for(&body, "missing.bin"), None);
    }

    #[test]
    fn url_validation_rejects_untrusted_hosts_and_http() {
        assert!(validate_github_https_url(
            "https://api.github.com/repos/chipcrack/OpenTermX/releases/latest"
        )
        .is_ok());
        assert!(validate_github_https_url(
            "https://objects.githubusercontent.com/github-production-release-asset/foo"
        )
        .is_ok());
        assert!(validate_github_https_url("http://github.com/chipcrack/OpenTermX").is_err());
        assert!(validate_github_https_url("https://evil.example.com/opentermx").is_err());
    }

    #[test]
    fn platform_selection_covers_windows_macos_and_linux() {
        let assets = sample_assets();

        // Windows portable (writable) -> self-replace
        let (a, strat) =
            select_platform_asset(&assets, "windows", "x86_64", true, None, false).unwrap();
        assert_eq!(a.name, "opentermx-windows-x86_64.exe");
        assert_eq!(strat, InstallStrategy::SelfReplace);

        // Windows Program Files -> NSIS installer
        let (a, strat) =
            select_platform_asset(&assets, "windows", "x86_64", false, None, true).unwrap();
        assert_eq!(a.name, "OpenTermX_0.2.0_x64-setup.exe");
        assert_eq!(strat, InstallStrategy::RunInstaller);

        // macOS Apple Silicon writable -> self-replace
        let (a, strat) =
            select_platform_asset(&assets, "macos", "aarch64", true, None, false).unwrap();
        assert_eq!(a.name, "opentermx-macos-aarch64");
        assert_eq!(strat, InstallStrategy::SelfReplace);

        // macOS /Applications read-only -> DMG
        let (a, strat) =
            select_platform_asset(&assets, "macos", "aarch64", false, None, false).unwrap();
        assert_eq!(a.name, "OpenTermX_0.2.0_aarch64.dmg");
        assert_eq!(strat, InstallStrategy::RunInstaller);

        // Linux writable binary -> self-replace
        let (a, strat) =
            select_platform_asset(&assets, "linux", "x86_64", true, None, false).unwrap();
        assert_eq!(a.name, "opentermx-linux-x86_64");
        assert_eq!(strat, InstallStrategy::SelfReplace);

        // Linux /usr/bin (.deb installed, read-only) -> .deb package
        let (a, strat) =
            select_platform_asset(&assets, "linux", "x86_64", false, None, false).unwrap();
        assert_eq!(a.name, "OpenTermX_0.2.0_amd64.deb");
        assert_eq!(strat, InstallStrategy::RunInstaller);

        // Linux writable AppImage -> AppImage self-replace
        let fake_appimage = std::env::temp_dir().join("OpenTermX-test.AppImage");
        let (a, strat) = select_platform_asset(
            &assets,
            "linux",
            "x86_64",
            false,
            Some(&fake_appimage),
            false,
        )
        .unwrap();
        assert_eq!(a.name, "OpenTermX_0.2.0_amd64.AppImage");
        assert_eq!(strat, InstallStrategy::SelfReplace);
    }

    #[test]
    fn installer_only_release_selects_native_packages() {
        let installer_assets = vec![
            GithubAsset {
                name: "OpenTermX_0.2.6_x64-setup.exe".into(),
                browser_download_url: "https://github.com/chipcrack/OpenTermX/releases/download/v0.2.6/OpenTermX_0.2.6_x64-setup.exe".into(),
                size: 15_000_000,
            },
            GithubAsset {
                name: "OpenTermX_0.2.6_aarch64.dmg".into(),
                browser_download_url: "https://github.com/chipcrack/OpenTermX/releases/download/v0.2.6/OpenTermX_0.2.6_aarch64.dmg".into(),
                size: 16_000_000,
            },
            GithubAsset {
                name: "OpenTermX_0.2.6_amd64.deb".into(),
                browser_download_url: "https://github.com/chipcrack/OpenTermX/releases/download/v0.2.6/OpenTermX_0.2.6_amd64.deb".into(),
                size: 14_000_000,
            },
            GithubAsset {
                name: "OpenTermX_0.2.6_amd64.AppImage".into(),
                browser_download_url: "https://github.com/chipcrack/OpenTermX/releases/download/v0.2.6/OpenTermX_0.2.6_amd64.AppImage".into(),
                size: 14_500_000,
            },
        ];

        let (a, strat) =
            select_platform_asset(&installer_assets, "windows", "x86_64", true, None, false)
                .unwrap();
        assert_eq!(a.name, "OpenTermX_0.2.6_x64-setup.exe");
        assert_eq!(strat, InstallStrategy::RunInstaller);

        let (a, strat) =
            select_platform_asset(&installer_assets, "macos", "aarch64", true, None, false)
                .unwrap();
        assert_eq!(a.name, "OpenTermX_0.2.6_aarch64.dmg");
        assert_eq!(strat, InstallStrategy::RunInstaller);

        let (a, strat) =
            select_platform_asset(&installer_assets, "linux", "x86_64", true, None, false)
                .unwrap();
        assert_eq!(a.name, "OpenTermX_0.2.6_amd64.deb");
        assert_eq!(strat, InstallStrategy::RunInstaller);
    }
}
