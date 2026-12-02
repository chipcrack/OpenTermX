#[path = "../src-tauri/src/models/mod.rs"]
pub mod models;
pub mod storage;
pub mod host_keys;
pub mod connection;
pub mod sftp;
pub mod updater;

pub fn data_directory() -> Result<std::path::PathBuf, String> {
    // Same dirs::data_dir + bundle identifier used by Tauri 2.
    if let Some(path) = std::env::var_os("OPENTERMX_DATA_DIR") {
        return Ok(path.into());
    }
    dirs::data_dir().map(|path| path.join("com.opentermx.desktop"))
        .ok_or_else(|| "No se pudo localizar el directorio de datos de OpenTermX".into())
}
