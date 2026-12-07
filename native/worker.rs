//! A Rust PTY child bridges iced_term to libssh2. No shell, ssh executable,
//! command interpolation, passwords in argv or browser runtime are involved.
use std::{io::{Read, Write, ErrorKind}, sync::mpsc, time::{Duration, Instant}, collections::VecDeque};
use opentermx_native::{
    connection, data_directory, host_keys::HostKeyStore, storage::DatabaseState, vault,
};

struct RawMode;
impl Drop for RawMode { fn drop(&mut self) { let _ = crossterm::terminal::disable_raw_mode(); } }

pub fn run(session_id: &str) -> Result<(),String> {
    crossterm::terminal::enable_raw_mode().map_err(|e| format!("PTY local: {e}"))?;
    let _raw = RawMode;
    let directory = data_directory()?;
    let db_path = directory.join("opentermx.sqlite3");
    let db = match vault::load_or_create_os_db_key() {
        Ok(key) => {
            DatabaseState::open_with_key(&db_path, Some(&key)).map_err(|e| e.to_string())?
        }
        Err(vault_err) => DatabaseState::open_with_key(&db_path, None)
            .map_err(|e| format!("{e} ({vault_err})"))?,
    };
    let trust = HostKeyStore::open(&directory.join("known-hosts.sqlite3"))?;
    let auth = db.resolve_session_auth(session_id).map_err(|e| e.to_string())?;
    let ssh = connection::connect(&auth,&trust,&connection::confirm_native)?;
    let mut channel = ssh.channel_session().map_err(|e| e.to_string())?;
    channel.handle_extended_data(ssh2::ExtendedData::Merge).map_err(|e| e.to_string())?;
    let mut size = crossterm::terminal::size().unwrap_or((100,30));
    channel.request_pty("xterm-256color", None, Some((size.0 as u32,size.1 as u32,0,0))).map_err(|e| e.to_string())?;
    channel.shell().map_err(|e| e.to_string())?;
    db.touch_session_connection(session_id).map_err(|e| e.to_string())?;
    let (tx,rx) = mpsc::sync_channel::<Vec<u8>>(64);
    std::thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        let mut bytes = [0u8;8192];
        loop {
            match input.read(&mut bytes) {
                Ok(0) => break,
                Ok(n) => if tx.send(bytes[..n].to_vec()).is_err() { break; },
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
    });
    ssh.set_blocking(false);
    let mut output = std::io::stdout().lock();
    output.write_all(b"\x1b]0;SSH activo\x07").map_err(|e| e.to_string())?;
    output.flush().map_err(|e| e.to_string())?;
    let mut buffer = [0u8;32768];
    let mut queue = VecDeque::new();
    let mut keepalive = Instant::now();
    loop {
        // A single thread owns libssh2 I/O: partial writes and EAGAIN retain bytes.
        if queue.len() < 1024*1024 {
            match rx.try_recv() {
                Ok(bytes) => queue.extend(bytes),
                Err(mpsc::TryRecvError::Disconnected) => break,
                Err(mpsc::TryRecvError::Empty) => (),
            }
        }
        if !queue.is_empty() {
            let (front,_) = queue.as_slices();
            match channel.write(front) {
                Ok(0) => return Err("El canal SSH dejó de aceptar datos".into()),
                Ok(n) => { queue.drain(..n); },
                Err(e) if matches!(e.kind(),ErrorKind::WouldBlock|ErrorKind::Interrupted) => (),
                Err(e) => return Err(format!("Escribir SSH: {e}")),
            }
        }
        match channel.read(&mut buffer) {
            Ok(0) if channel.eof() => break,
            Ok(0) => (),
            Ok(n) => { output.write_all(&buffer[..n]).map_err(|e| e.to_string())?; output.flush().map_err(|e| e.to_string())?; },
            Err(e) if matches!(e.kind(),ErrorKind::WouldBlock|ErrorKind::Interrupted) => (),
            Err(e) => return Err(format!("Leer SSH: {e}")),
        }
        if let Ok(next) = crossterm::terminal::size() {
            if next != size {
                match channel.request_pty_size(next.0.max(2) as u32,next.1.max(1) as u32,None,None) {
                    Ok(_) => size=next,
                    Err(e) if e.code() == ssh2::ErrorCode::Session(-37) => (),
                    Err(e) => return Err(format!("Redimensionar SSH: {e}")),
                }
            }
        }
        if keepalive.elapsed() >= Duration::from_secs(15) {
            match ssh.keepalive_send() {
                Ok(_) => keepalive=Instant::now(),
                Err(e) if e.code() == ssh2::ErrorCode::Session(-37) => (),
                Err(e) => return Err(format!("Conexión SSH interrumpida: {e}")),
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let _ = channel.close();
    let _ = ssh.disconnect(None,"OpenTermX",None);
    Ok(())
}
