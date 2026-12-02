//! Remote paths are POSIX strings; local paths are OS paths. No shell commands.
use std::{collections::HashSet, fs::{self, File, OpenOptions}, io::{Read, Write}, path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicBool, Ordering}}};
use ssh2::{ErrorCode, FileStat, FileType, OpenFlags, OpenType, RenameFlags, Session, Sftp};

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub directory: bool,
    pub symlink: bool,
    pub size: u64,
    pub modified: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Conflict { #[default] Skip, Overwrite, Fail }
impl std::fmt::Display for Conflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self { Self::Skip => "Omitir existentes", Self::Overwrite => "Reemplazar existentes", Self::Fail => "Detener ante conflicto" })
    }
}

#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub current: String,
    pub bytes: u64,
    pub files: u64,
    pub directories: u64,
    pub skipped: u64,
}

pub struct Transfer<'a> {
    pub sftp: &'a Sftp,
    pub ssh: &'a Session,
    pub cancel: Arc<AtomicBool>,
    pub conflict: Conflict,
    pub progress: Progress,
    pub notify: Box<dyn Fn(&Progress) + 'a>,
}

fn error(context: &str, e: impl std::fmt::Display) -> String { format!("{context}: {e}") }
fn missing(e: &ssh2::Error) -> bool { e.code() == ErrorCode::SFTP(2) }
fn symlink(stat: &FileStat) -> bool { stat.file_type() == FileType::Symlink }
pub fn join(base: &str, name: &str) -> String {
    format!("{}/{}", base.trim_end_matches('/'), name)
}
pub fn parent(path: &str) -> String {
    path.trim_end_matches('/').rsplit_once('/').map(|(p, _)| if p.is_empty() { "/" } else { p }).unwrap_or("/").into()
}
pub fn valid_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') || name.contains('\0') {
        Err("Nombre de archivo inválido".into())
    } else { Ok(()) }
}
fn local_name(name: &str) -> Result<(), String> {
    valid_name(name)?;
    // Also reject Windows special names when downloading on other platforms.
    let head = name.split('.').next().unwrap_or("").to_uppercase();
    if name.contains(['\\', ':', '*', '?', '"', '<', '>', '|']) || name.ends_with(['.', ' '])
        || matches!(head.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (head.len() == 4 && (head.starts_with("COM") || head.starts_with("LPT")) && head.as_bytes()[3].is_ascii_digit()) {
        return Err(format!("Nombre no portable para descarga: {name}"));
    }
    Ok(())
}
pub fn home(sftp: &Sftp) -> Result<String, String> {
    sftp.realpath(Path::new(".")).map(|p| p.to_string_lossy().replace('\\', "/"))
        .map_err(|e| error("Directorio inicial SFTP", e))
}
pub fn list(sftp: &Sftp, path: &str) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    for (p, stat) in sftp.readdir(Path::new(path)).map_err(|e| error(path, e))? {
        let name = p.file_name().ok_or("Entrada remota sin nombre")?.to_str()
            .ok_or("El nombre remoto no es UTF-8; no se realizará una conversión destructiva")?.to_owned();
        if name == "." || name == ".." { continue; }
        valid_name(&name)?;
        // ssh2 already prepends the directory. Rebuild from basename once.
        entries.push(Entry { path: join(path, &name), name, directory: stat.is_dir(), symlink: symlink(&stat), size: stat.size.unwrap_or(0), modified: stat.mtime.unwrap_or(0) });
    }
    entries.sort_by(|a,b| b.directory.cmp(&a.directory).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(entries)
}
pub fn rename(sftp: &Sftp, source: &str, name: &str) -> Result<(), String> {
    valid_name(name)?;
    let target = join(&parent(source), name);
    match sftp.lstat(Path::new(&target)) {
        Ok(_) => return Err("El destino ya existe; no se sobrescribirá al renombrar".into()),
        Err(e) if missing(&e) => (), Err(e) => return Err(error(&target,e)),
    }
    sftp.rename(Path::new(source), Path::new(&target), Some(RenameFlags::empty())).map_err(|e| error("Renombrar", e))
}
pub fn mkdir(sftp: &Sftp, directory: &str, name: &str) -> Result<(), String> {
    valid_name(name)?;
    sftp.mkdir(Path::new(&join(directory,name)), 0o755).map_err(|e| error("Crear carpeta",e))
}
pub fn remove(sftp: &Sftp, path: &str, cancel: &AtomicBool, depth: usize) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) { return Err("Eliminación cancelada".into()); }
    if path.trim_matches('/').is_empty() || depth > 128 { return Err("No se permite eliminar raíz o exceder 128 niveles".into()); }
    let stat = sftp.lstat(Path::new(path)).map_err(|e| error(path,e))?;
    if stat.is_dir() && !symlink(&stat) {
        for entry in list(sftp,path)? { remove(sftp,&entry.path,cancel,depth+1)?; }
        sftp.rmdir(Path::new(path)).map_err(|e| error(path,e))
    } else { sftp.unlink(Path::new(path)).map_err(|e| error(path,e)) }
}

impl Transfer<'_> {
    fn check(&self) -> Result<(), String> {
        if self.cancel.load(Ordering::Relaxed) { Err("Transferencia cancelada. Los archivos parciales conservan el sufijo .part".into()) } else { Ok(()) }
    }
    fn report(&self) { (self.notify)(&self.progress); }
    fn conflict(&mut self, exists: bool, path: &str) -> Result<bool, String> {
        if !exists { return Ok(false); }
        match self.conflict {
            Conflict::Skip => { self.progress.skipped += 1; self.report(); Ok(true) }
            Conflict::Fail => Err(format!("El destino ya existe: {path}")),
            Conflict::Overwrite => Ok(false),
        }
    }
    pub fn upload(&mut self, locals: &[PathBuf], destination: &str) -> Result<Progress, String> {
        let mut names = HashSet::new();
        for local in locals {
            self.check()?;
            let name = local.file_name().and_then(|s| s.to_str()).ok_or("Nombre local inválido")?;
            valid_name(name)?;
            if !names.insert(name.to_string()) { return Err(format!("Selección con nombres repetidos: {name}")); }
            self.upload_entry(local,&join(destination,name),0)?;
        }
        Ok(self.progress.clone())
    }
    fn upload_entry(&mut self, local: &Path, remote: &str, depth: usize) -> Result<(), String> {
        self.check()?;
        if depth > 128 { return Err("Carpeta con más de 128 niveles".into()); }
        self.progress.current = local.display().to_string(); self.report();
        let meta = fs::symlink_metadata(local).map_err(|e| error("Leer origen",e))?;
        if meta.file_type().is_symlink() { self.progress.skipped += 1; self.report(); return Ok(()); }
        let existing = match self.sftp.lstat(Path::new(remote)) {
            Ok(stat) => Some(stat), Err(e) if missing(&e) => None, Err(e) => return Err(error(remote,e)),
        };
        if existing.as_ref().is_some_and(symlink) { return Err(format!("El destino es un enlace simbólico: {remote}")); }
        if meta.is_dir() {
            if existing.as_ref().is_some_and(|s| !s.is_dir()) { return Err(format!("El destino no es una carpeta: {remote}")); }
            if existing.is_none() { self.sftp.mkdir(Path::new(remote),0o755).map_err(|e| error(remote,e))?; }
            self.progress.directories += 1;
            for item in fs::read_dir(local).map_err(|e| error("Listar origen",e))? {
                let item = item.map_err(|e| e.to_string())?;
                let name = item.file_name().into_string().map_err(|_| "Nombre local no UTF-8")?;
                valid_name(&name)?;
                self.upload_entry(&item.path(),&join(remote,&name),depth+1)?;
            }
        } else if meta.is_file() {
            if existing.as_ref().is_some_and(|s| !s.is_file()) { return Err(format!("El destino no es un archivo regular: {remote}")); }
            if self.conflict(existing.is_some(),remote)? { return Ok(()); }
            let temporary = format!("{remote}.opentermx-{}.part",uuid::Uuid::new_v4());
            let mut input = File::open(local).map_err(|e| error("Abrir origen",e))?;
            let mut output = self.sftp.open_mode(Path::new(&temporary),OpenFlags::WRITE|OpenFlags::CREATE|OpenFlags::EXCLUSIVE,0o600,OpenType::File)
                .map_err(|e| error(&temporary,e))?;
            self.copy(&mut input,&mut output).map_err(|e| format!("{e}. Parcial remoto: {temporary}"))?;
            output.close().map_err(|e| error("Cerrar archivo remoto",e))?;
            self.check()?;
            let flags = if self.conflict == Conflict::Overwrite { RenameFlags::OVERWRITE|RenameFlags::ATOMIC } else { RenameFlags::empty() };
            self.sftp.rename(Path::new(&temporary),Path::new(remote),Some(flags))
                .map_err(|e| format!("No se pudo publicar {remote}: {e}. Parcial completo: {temporary}"))?;
            self.progress.files += 1; self.report();
        } else { self.progress.skipped += 1; self.report(); }
        Ok(())
    }
    pub fn download(&mut self, remotes: &[String], destination: &Path) -> Result<Progress,String> {
        let root = fs::canonicalize(destination).map_err(|e| error("Destino local",e))?;
        let mut names = HashSet::new();
        for remote in remotes {
            self.check()?;
            let name = remote.trim_end_matches('/').rsplit('/').next().ok_or("Ruta remota inválida")?;
            local_name(name)?;
            if !names.insert(name.to_string()) { return Err(format!("Selección con nombres repetidos: {name}")); }
            self.download_entry(remote,&root.join(name),0)?;
        }
        Ok(self.progress.clone())
    }
    fn download_entry(&mut self, remote: &str, local: &Path, depth: usize) -> Result<(),String> {
        self.check()?;
        if depth > 128 { return Err("Carpeta con más de 128 niveles".into()); }
        self.progress.current = remote.into(); self.report();
        let stat = self.sftp.lstat(Path::new(remote)).map_err(|e| error(remote,e))?;
        if symlink(&stat) { self.progress.skipped += 1; self.report(); return Ok(()); }
        let existing = match fs::symlink_metadata(local) {
            Ok(meta) => Some(meta), Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(error("Consultar destino",e)),
        };
        if existing.as_ref().is_some_and(|m| m.file_type().is_symlink()) { return Err(format!("El destino es un enlace simbólico: {}",local.display())); }
        if stat.is_dir() {
            if existing.as_ref().is_some_and(|m| !m.is_dir()) { return Err("Conflicto entre carpeta y archivo local".into()); }
            if existing.is_none() { fs::create_dir(local).map_err(|e| error("Crear carpeta local",e))?; }
            self.progress.directories += 1;
            for entry in list(self.sftp,remote)? {
                local_name(&entry.name)?;
                self.download_entry(&entry.path,&local.join(&entry.name),depth+1)?;
            }
        } else if stat.is_file() {
            if existing.as_ref().is_some_and(|m| !m.is_file()) { return Err("Destino local no regular".into()); }
            if self.conflict(existing.is_some(),&local.display().to_string())? { return Ok(()); }
            let temporary = local.with_file_name(format!("{}.opentermx-{}.part",local.file_name().unwrap().to_string_lossy(),uuid::Uuid::new_v4()));
            let mut output = OpenOptions::new().write(true).create_new(true).open(&temporary).map_err(|e| error("Crear parcial local",e))?;
            let mut input = self.sftp.open(Path::new(remote)).map_err(|e| error(remote,e))?;
            self.copy(&mut input,&mut output).map_err(|e| format!("{e}. Parcial local: {}",temporary.display()))?;
            output.sync_all().map_err(|e| error("Guardar descarga",e))?;
            drop(output);
            self.check()?;
            if self.conflict == Conflict::Overwrite {
                fs::rename(&temporary,local).map_err(|e| error("Publicar descarga",e))?;
            } else {
                // Hard-link publication is atomic and cannot overwrite a racing file.
                fs::hard_link(&temporary,local).map_err(|e| error("Publicar descarga sin sobrescribir",e))?;
                // Only remove the temporary link created by this transfer.
                fs::remove_file(&temporary).map_err(|e| error("Cerrar parcial local",e))?;
            }
            self.progress.files += 1; self.report();
        } else { self.progress.skipped += 1; self.report(); }
        Ok(())
    }
    fn copy(&mut self, input: &mut impl Read, output: &mut impl Write) -> Result<(),String> {
        let mut buffer = [0u8; 64*1024];
        let mut reported = std::time::Instant::now();
        let mut keepalive = std::time::Instant::now();
        loop {
            self.check()?;
            let size = input.read(&mut buffer).map_err(|e| error("Leer transferencia",e))?;
            if size == 0 { break; }
            output.write_all(&buffer[..size]).map_err(|e| error("Escribir transferencia",e))?;
            self.progress.bytes += size as u64;
            if reported.elapsed().as_millis() >= 100 { self.report(); reported=std::time::Instant::now(); }
            if keepalive.elapsed().as_secs() >= 15 { self.ssh.keepalive_send().map_err(|e| error("Mantener conexión",e))?; keepalive=std::time::Instant::now(); }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remote_paths_keep_spaces_and_never_use_local_separators() {
        assert_eq!(join("/home/user/","file with spaces "),"/home/user/file with spaces ");
        assert_eq!(parent("/home/user"),"/home");
        assert_eq!(parent("/file"),"/");
        for name in ["..",".","a/b",""] { assert!(valid_name(name).is_err()); }
    }
    #[test]
    fn downloads_reject_platform_escape_names() {
        for name in ["../x","a\\b","C:escape","NUL","con.txt","name."] { assert!(local_name(name).is_err(),"{name}"); }
        assert!(local_name("datos ñ.txt").is_ok());
    }
}
