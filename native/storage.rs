use std::fs;
use std::collections::HashSet;
use std::io::Read;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection, Transaction};
use std::path::Path;
use thiserror::Error;

use crate::models::{
  CredentialRecord,
  CredentialUpsertInput,
  SessionRecord,
  SessionUpsertInput,
  TunnelRecord,
  TunnelUpsertInput,
  WorkspaceTransferData,
};
use crate::vault::{enforce_private_file_permissions, DatabaseKey};

const SQLITE_PLAINTEXT_HEADER: &[u8; 16] = b"SQLite format 3\0";

#[derive(Debug, Error)]
pub enum StorageError {
  #[error("database error: {0}")]
  Database(#[from] rusqlite::Error),
  #[error("io error: {0}")]
  Io(#[from] std::io::Error),
  #[error("path error: {0}")]
  Path(String),
  #[error("validation error: {0}")]
  Validation(String),
  #[error("state lock poisoned")]
  StatePoisoned,
}

#[derive(Clone)]
pub struct SessionAuth {
  pub host: String,
  pub port: i64,
  pub username: String,
  pub password: String,
}

pub struct DatabaseState {
  connection: Mutex<Connection>,
  encrypted: bool,
}

fn is_plaintext_sqlite_file(path: &Path) -> Result<bool, StorageError> {
  let meta = fs::metadata(path)?;
  if meta.len() < SQLITE_PLAINTEXT_HEADER.len() as u64 {
    return Ok(false);
  }
  let mut file = fs::File::open(path)?;
  let mut header = [0u8; 16];
  file.read_exact(&mut header)?;
  Ok(&header == SQLITE_PLAINTEXT_HEADER)
}

fn apply_sqlcipher_key(connection: &Connection, key: &DatabaseKey) -> Result<(), StorageError> {
  // Raw 256-bit hex key (x'...') skips PBKDF2 overhead because the key is already
  // a full-entropy 256-bit random key protected by the OS keyring.
  connection.execute_batch(&format!("PRAGMA key = \"x'{}'\";", key.as_hex()))?;
  Ok(())
}

fn table_counts(connection: &Connection) -> Result<(i64, i64, i64), StorageError> {
  let sessions: i64 = connection.query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))?;
  let credentials: i64 = connection.query_row("SELECT COUNT(*) FROM credentials", [], |r| r.get(0))?;
  let tunnels: i64 = connection.query_row("SELECT COUNT(*) FROM tunnels", [], |r| r.get(0))?;
  Ok((sessions, credentials, tunnels))
}

fn migrate_plaintext_to_sqlcipher(path: &Path, key: &DatabaseKey) -> Result<(), StorageError> {
  let tmp_path = path.with_extension("sqlite3.migrating");
  if tmp_path.exists() {
    let _ = fs::remove_file(&tmp_path);
  }

  let expected_counts = {
    let source = Connection::open(path)?;
    source.busy_timeout(std::time::Duration::from_secs(5))?;
    // Ensure WAL changes (if any) are checkpointed before exporting.
    let _ = source.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    let counts = table_counts(&source)?;

    let escaped_tmp = tmp_path
      .to_str()
      .ok_or_else(|| StorageError::Path("Ruta temporal de migración inválida".into()))?
      .replace('\'', "''");
    let attach_sql = format!(
      "ATTACH DATABASE '{escaped_tmp}' AS encrypted KEY \"x'{}'\";
       SELECT sqlcipher_export('encrypted');
       DETACH DATABASE encrypted;",
      key.as_hex()
    );
    if let Err(err) = source.execute_batch(&attach_sql) {
      let _ = fs::remove_file(&tmp_path);
      return Err(StorageError::Database(err));
    }
    counts
  };

  // Verify the encrypted copy opens cleanly and matches every table count before swapping.
  {
    let verify = Connection::open(&tmp_path)?;
    apply_sqlcipher_key(&verify, key)?;
    verify.execute_batch("PRAGMA foreign_keys = ON;")?;
    let actual_counts = match table_counts(&verify) {
      Ok(c) => c,
      Err(err) => {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
      }
    };
    if actual_counts != expected_counts {
      let _ = fs::remove_file(&tmp_path);
      return Err(StorageError::Validation(
        "La verificación posterior al cifrado no coincidió; se conservó la base original".into(),
      ));
    }
  }

  enforce_private_file_permissions(&tmp_path);
  // Replace original atomically (on Windows remove target first if rename fails).
  if let Err(rename_err) = fs::rename(&tmp_path, path) {
    #[cfg(windows)]
    {
      let backup = path.with_extension("sqlite3.bak");
      let _ = fs::remove_file(&backup);
      fs::rename(path, &backup)?;
      if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::rename(&backup, path);
        let _ = fs::remove_file(&tmp_path);
        return Err(StorageError::Io(err));
      }
      let _ = fs::remove_file(&backup);
    }
    #[cfg(not(windows))]
    {
      let _ = fs::remove_file(&tmp_path);
      return Err(StorageError::Io(rename_err));
    }
  }

  // Clean up any stale journal/WAL sidecars from the unencrypted database.
  for suffix in ["-wal", "-shm", "-journal"] {
    let sidecar = path.with_file_name(format!(
      "{}{}",
      path.file_name().and_then(|n| n.to_str()).unwrap_or("opentermx.sqlite3"),
      suffix
    ));
    let _ = fs::remove_file(sidecar);
  }
  enforce_private_file_permissions(path);
  Ok(())
}

impl DatabaseState {
  /// Existing databases are opened without migrations or demo inserts.
  pub fn open(path: &Path) -> Result<Self, StorageError> {
    Self::open_with_key(path, None)
  }

  /// Opens the SQLite database. When `key` is provided:
  /// - New databases are created encrypted with SQLCipher (AES-256).
  /// - Existing plaintext databases are atomically migrated to SQLCipher after verification.
  /// - Existing encrypted databases are unlocked with `key`.
  pub fn open_with_key(path: &Path, key: Option<&DatabaseKey>) -> Result<Self, StorageError> {
    let exists = path.exists();
    if !exists {
      if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
      }
    }

    let mut encrypted = false;
    if let Some(db_key) = key {
      if exists && is_plaintext_sqlite_file(path)? {
        migrate_plaintext_to_sqlcipher(path, db_key)?;
      }
      encrypted = true;
    } else if exists && !is_plaintext_sqlite_file(path)? {
      return Err(StorageError::Validation(
        "La base de datos está cifrada, pero no se pudo obtener la llave del llavero del sistema".into(),
      ));
    }

    let connection = Connection::open(path)?;
    connection.busy_timeout(std::time::Duration::from_secs(5))?;
    if let Some(db_key) = key {
      apply_sqlcipher_key(&connection, db_key)?;
    }
    connection.execute_batch("PRAGMA foreign_keys = ON;")?;
    if !exists {
      connection.execute_batch(include_str!("../database/schema.sql"))?;
    }
    enforce_private_file_permissions(path);
    let state = Self {
      connection: Mutex::new(connection),
      encrypted,
    };
    // Validate compatibility using read-only queries. Never ALTER an existing DB.
    state.list_sessions()?;
    state.list_credentials()?;
    state.list_tunnels()?;
    Ok(state)
  }

  pub fn is_encrypted(&self) -> bool {
    self.encrypted
  }

  pub fn list_sessions(&self) -> Result<Vec<SessionRecord>, StorageError> {
    let connection = self.connection.lock().map_err(|_| StorageError::StatePoisoned)?;
    let mut statement = connection.prepare(
      "SELECT
         sessions.id,
         sessions.name,
         sessions.host,
         sessions.port,
         COALESCE(credentials.username, sessions.username),
         sessions.environment,
         sessions.group_name,
         sessions.color,
         sessions.description,
         COALESCE(sessions.last_connection, ''),
         sessions.favorite,
         sessions.auth_kind,
         sessions.credential_id,
         credentials.label,
         CASE WHEN sessions.password IS NOT NULL AND length(sessions.password) > 0 THEN 1 ELSE 0 END
       FROM sessions
       LEFT JOIN credentials ON credentials.id = sessions.credential_id
       ORDER BY favorite DESC, group_name ASC, name ASC",
    )?;

    let rows = statement.query_map([], |row| {
      Ok(SessionRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        host: row.get(2)?,
        port: row.get(3)?,
        username: row.get(4)?,
        environment: row.get(5)?,
        group_name: row.get(6)?,
        color: row.get(7)?,
        description: row.get(8)?,
        last_connection: row.get(9)?,
        favorite: row.get::<_, i64>(10)? == 1,
        auth_kind: row.get(11)?,
        credential_id: row.get(12)?,
        credential_label: row.get(13)?,
        has_password: row.get::<_, i64>(14)? == 1,
      })
    })?;

    rows.collect::<Result<Vec<_>, _>>().map_err(StorageError::from)
  }

  pub fn export_workspace_data(&self) -> Result<WorkspaceTransferData, StorageError> {
    let connection = self.connection.lock().map_err(|_| StorageError::StatePoisoned)?;

    let mut credential_statement = connection.prepare(
      "SELECT id, label, username, password, COALESCE(note, '')
       FROM credentials
       ORDER BY label ASC",
    )?;
    let credentials = credential_statement
      .query_map([], |row| {
        Ok(CredentialUpsertInput {
          id: Some(row.get(0)?),
          label: row.get(1)?,
          username: row.get(2)?,
          password: row.get(3)?,
          note: row.get(4)?,
        })
      })?
      .collect::<Result<Vec<_>, _>>()?;

    let mut session_statement = connection.prepare(
      "SELECT
         id,
         name,
         host,
         port,
         username,
         environment,
         group_name,
         color,
         COALESCE(description, ''),
         favorite,
         auth_kind,
         credential_id,
         password
       FROM sessions
       ORDER BY favorite DESC, group_name ASC, name ASC",
    )?;
    let sessions = session_statement
      .query_map([], |row| {
        Ok(SessionUpsertInput {
          id: Some(row.get(0)?),
          name: row.get(1)?,
          host: row.get(2)?,
          port: row.get(3)?,
          username: row.get(4)?,
          environment: row.get(5)?,
          group_name: row.get(6)?,
          color: row.get(7)?,
          description: row.get(8)?,
          favorite: row.get::<_, i64>(9)? == 1,
          auth_kind: row.get(10)?,
          credential_id: row.get(11)?,
          password: row.get(12)?,
        })
      })?
      .collect::<Result<Vec<_>, _>>()?;

    Ok(WorkspaceTransferData {
      version: 1,
      exported_at: Utc::now().to_rfc3339(),
      credentials,
      sessions,
    })
  }

  pub fn import_workspace_data(&self, input: WorkspaceTransferData) -> Result<(), StorageError> {
    Self::validate_workspace_transfer(&input)?;

    let mut connection = self.connection.lock().map_err(|_| StorageError::StatePoisoned)?;
    let transaction = connection.transaction()?;

    for credential in &input.credentials {
      Self::upsert_credential_in_transaction(&transaction, credential)?;
    }

    for session in &input.sessions {
      Self::upsert_session_in_transaction(&transaction, session)?;
    }

    transaction.commit()?;
    Ok(())
  }

  pub fn list_tunnels(&self) -> Result<Vec<TunnelRecord>, StorageError> {
    let connection = self.connection.lock().map_err(|_| StorageError::StatePoisoned)?;
    let mut statement = connection.prepare(
      "SELECT id, session_id, name, local_port, remote_host, remote_port, status
       FROM tunnels
       ORDER BY name ASC",
    )?;

    let rows = statement.query_map([], |row| {
      Ok(TunnelRecord {
        id: row.get(0)?,
        session_id: row.get(1)?,
        name: row.get(2)?,
        local_port: row.get(3)?,
        remote_host: row.get(4)?,
        remote_port: row.get(5)?,
        status: row.get(6)?,
      })
    })?;

    rows.collect::<Result<Vec<_>, _>>().map_err(StorageError::from)
  }

  pub fn get_session(&self, id: &str) -> Result<SessionRecord, StorageError> {
    let connection = self.connection.lock().map_err(|_| StorageError::StatePoisoned)?;

    connection.query_row(
      "SELECT
         sessions.id,
         sessions.name,
         sessions.host,
         sessions.port,
         COALESCE(credentials.username, sessions.username),
         sessions.environment,
         sessions.group_name,
         sessions.color,
         sessions.description,
         COALESCE(sessions.last_connection, ''),
         sessions.favorite,
         sessions.auth_kind,
         sessions.credential_id,
         credentials.label,
         CASE WHEN sessions.password IS NOT NULL AND length(sessions.password) > 0 THEN 1 ELSE 0 END
       FROM sessions
       LEFT JOIN credentials ON credentials.id = sessions.credential_id
       WHERE sessions.id = ?1",
      params![id],
      |row| {
        Ok(SessionRecord {
          id: row.get(0)?,
          name: row.get(1)?,
          host: row.get(2)?,
          port: row.get(3)?,
          username: row.get(4)?,
          environment: row.get(5)?,
          group_name: row.get(6)?,
          color: row.get(7)?,
          description: row.get(8)?,
          last_connection: row.get(9)?,
          favorite: row.get::<_, i64>(10)? == 1,
          auth_kind: row.get(11)?,
          credential_id: row.get(12)?,
          credential_label: row.get(13)?,
          has_password: row.get::<_, i64>(14)? == 1,
        })
      },
    )
    .map_err(StorageError::from)
  }

  pub fn save_session(&self, input: SessionUpsertInput) -> Result<SessionRecord, StorageError> {
    let session_id = input
      .id
      .clone()
      .unwrap_or_else(|| format!("session-{}", Utc::now().timestamp_millis()));
    let connection = self.connection.lock().map_err(|_| StorageError::StatePoisoned)?;
    let auth_kind = input.auth_kind.trim();

    let (username, password, credential_id) = match auth_kind {
      "credential" => {
        let credential_id = input
          .credential_id
          .clone()
          .ok_or_else(|| StorageError::Validation("Selecciona una credencial guardada".to_string()))?;
        let (credential_username,): (String,) = connection.query_row(
          "SELECT username FROM credentials WHERE id = ?1",
          params![credential_id],
          |row| Ok((row.get(0)?,)),
        )?;

        (credential_username, None::<String>, Some(credential_id))
      }
      "manual" => {
        let next_password = match input.password.clone() {
          Some(value) if !value.trim().is_empty() => Some(value),
          _ => connection
            .query_row(
              "SELECT password FROM sessions WHERE id = ?1",
              params![session_id],
              |row| row.get(0),
            )
            .ok(),
        };

        (input.username.clone(), next_password, None::<String>)
      }
      _ => {
        return Err(StorageError::Validation(
          "El tipo de autenticacion debe ser manual o credential".to_string()
        ));
      }
    };

    connection.execute(
      "INSERT INTO sessions (id, name, host, port, username, password, auth_kind, credential_id, environment, group_name, color, description, last_connection, favorite, updated_at)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, COALESCE((SELECT last_connection FROM sessions WHERE id = ?1), 'Nunca'), ?13, CURRENT_TIMESTAMP)
       ON CONFLICT(id) DO UPDATE SET
         name = excluded.name,
         host = excluded.host,
         port = excluded.port,
         username = excluded.username,
         password = excluded.password,
         auth_kind = excluded.auth_kind,
         credential_id = excluded.credential_id,
         environment = excluded.environment,
         group_name = excluded.group_name,
         color = excluded.color,
         description = excluded.description,
         favorite = excluded.favorite,
         updated_at = CURRENT_TIMESTAMP",
      params![
        session_id,
        input.name,
        input.host,
        input.port,
        username,
        password,
        auth_kind,
        credential_id,
        input.environment,
        input.group_name,
        input.color,
        input.description,
        if input.favorite { 1 } else { 0 },
      ],
    )?;

    drop(connection);
    self.get_session(&session_id)
  }

  pub fn list_credentials(&self) -> Result<Vec<CredentialRecord>, StorageError> {
    let connection = self.connection.lock().map_err(|_| StorageError::StatePoisoned)?;
    let mut statement = connection.prepare(
      "SELECT id, label, username, password, COALESCE(note, '')
       FROM credentials
       ORDER BY label ASC",
    )?;

    let rows = statement.query_map([], |row| {
      Ok(CredentialRecord {
        id: row.get(0)?,
        label: row.get(1)?,
        username: row.get(2)?,
        password: row.get(3)?,
        note: row.get(4)?,
      })
    })?;

    rows.collect::<Result<Vec<_>, _>>().map_err(StorageError::from)
  }

  pub fn save_credential(&self, input: CredentialUpsertInput) -> Result<CredentialRecord, StorageError> {
    let credential_id = input
      .id
      .clone()
      .unwrap_or_else(|| format!("credential-{}", Utc::now().timestamp_millis()));
    let connection = self.connection.lock().map_err(|_| StorageError::StatePoisoned)?;

    connection.execute(
      "INSERT INTO credentials (id, label, username, password, note, updated_at)
       VALUES (?1, ?2, ?3, ?4, ?5, CURRENT_TIMESTAMP)
       ON CONFLICT(id) DO UPDATE SET
         label = excluded.label,
         username = excluded.username,
         password = excluded.password,
         note = excluded.note,
         updated_at = CURRENT_TIMESTAMP",
      params![
        credential_id,
        input.label,
        input.username,
        input.password,
        input.note
      ],
    )?;

    connection.query_row(
      "SELECT id, label, username, password, COALESCE(note, '')
       FROM credentials
       WHERE id = ?1",
      params![credential_id],
      |row| {
        Ok(CredentialRecord {
          id: row.get(0)?,
          label: row.get(1)?,
          username: row.get(2)?,
          password: row.get(3)?,
          note: row.get(4)?,
        })
      },
    )
    .map_err(StorageError::from)
  }

  pub fn delete_credential(&self, id: &str) -> Result<(), StorageError> {
    let connection = self.connection.lock().map_err(|_| StorageError::StatePoisoned)?;
    let linked_count: i64 = connection.query_row(
      "SELECT COUNT(*) FROM sessions WHERE credential_id = ?1",
      params![id],
      |row| row.get(0),
    )?;

    if linked_count > 0 {
      return Err(StorageError::Validation(
        "No puedes eliminar una credencial que sigue asignada a sesiones".to_string()
      ));
    }

    connection.execute("DELETE FROM credentials WHERE id = ?1", params![id])?;
    Ok(())
  }

  pub fn delete_session(&self, id: &str) -> Result<(), StorageError> {
    let connection = self.connection.lock().map_err(|_| StorageError::StatePoisoned)?;
    connection.execute("DELETE FROM sessions WHERE id = ?1", params![id])?;
    Ok(())
  }

  pub fn save_tunnel(&self, input: TunnelUpsertInput) -> Result<TunnelRecord, StorageError> {
    let tunnel_id = input
      .id
      .clone()
      .unwrap_or_else(|| format!("tunnel-{}", Utc::now().timestamp_millis()));
    let connection = self.connection.lock().map_err(|_| StorageError::StatePoisoned)?;

    connection.execute(
      "INSERT INTO tunnels (id, session_id, name, local_port, remote_host, remote_port, status, updated_at)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, CURRENT_TIMESTAMP)
       ON CONFLICT(id) DO UPDATE SET
         session_id = excluded.session_id,
         name = excluded.name,
         local_port = excluded.local_port,
         remote_host = excluded.remote_host,
         remote_port = excluded.remote_port,
         status = excluded.status,
         updated_at = CURRENT_TIMESTAMP",
      params![
        tunnel_id,
        input.session_id,
        input.name,
        input.local_port,
        input.remote_host,
        input.remote_port,
        input.status
      ],
    )?;

    connection.query_row(
      "SELECT id, session_id, name, local_port, remote_host, remote_port, status
       FROM tunnels
       WHERE id = ?1",
      params![tunnel_id],
      |row| {
        Ok(TunnelRecord {
          id: row.get(0)?,
          session_id: row.get(1)?,
          name: row.get(2)?,
          local_port: row.get(3)?,
          remote_host: row.get(4)?,
          remote_port: row.get(5)?,
          status: row.get(6)?,
        })
      },
    )
    .map_err(StorageError::from)
  }

  pub fn delete_tunnel(&self, id: &str) -> Result<(), StorageError> {
    let connection = self.connection.lock().map_err(|_| StorageError::StatePoisoned)?;
    connection.execute("DELETE FROM tunnels WHERE id = ?1", params![id])?;
    Ok(())
  }

  pub fn resolve_session_auth(&self, id: &str) -> Result<SessionAuth, StorageError> {
    let connection = self.connection.lock().map_err(|_| StorageError::StatePoisoned)?;

    connection
      .query_row(
        "SELECT
           sessions.host,
           sessions.port,
           CASE
             WHEN sessions.auth_kind = 'credential' THEN credentials.username
             ELSE sessions.username
           END,
           CASE
             WHEN sessions.auth_kind = 'credential' THEN credentials.password
             ELSE sessions.password
           END
         FROM sessions
         LEFT JOIN credentials ON credentials.id = sessions.credential_id
         WHERE sessions.id = ?1",
        params![id],
        |row| {
          let username: Option<String> = row.get(2)?;
          let password: Option<String> = row.get(3)?;

          Ok(SessionAuth {
            host: row.get(0)?,
            port: row.get(1)?,
            username: username.ok_or_else(|| {
              rusqlite::Error::InvalidColumnType(
                2,
                "username".to_string(),
                rusqlite::types::Type::Null,
              )
            })?,
            password: password.ok_or_else(|| {
              rusqlite::Error::InvalidColumnType(
                3,
                "password".to_string(),
                rusqlite::types::Type::Null,
              )
            })?,
          })
        },
      )
      .map_err(|error| match error {
        rusqlite::Error::InvalidColumnType(..) => StorageError::Validation(
          "La sesion no tiene credenciales completas para autenticarse".to_string()
        ),
        other => StorageError::Database(other),
      })
  }

  pub fn touch_session_connection(&self, id: &str) -> Result<(), StorageError> {
    let connection = self.connection.lock().map_err(|_| StorageError::StatePoisoned)?;
    let now = Utc::now().format("%Y-%m-%d %H:%M").to_string();
    connection.execute(
      "UPDATE sessions
       SET last_connection = ?2, updated_at = CURRENT_TIMESTAMP
       WHERE id = ?1",
      params![id, now],
    )?;
    Ok(())
  }

  fn validate_workspace_transfer(input: &WorkspaceTransferData) -> Result<(), StorageError> {
    if input.version != 1 {
      return Err(StorageError::Validation(
        "La version del archivo no es compatible con esta importacion".to_string(),
      ));
    }

    let mut credential_ids = HashSet::new();
    for credential in &input.credentials {
      let credential_id = credential.id.as_ref().ok_or_else(|| {
        StorageError::Validation("Cada credencial importada debe incluir un id".to_string())
      })?;

      if !credential_ids.insert(credential_id.clone()) {
        return Err(StorageError::Validation(format!(
          "La credencial importada '{credential_id}' aparece duplicada"
        )));
      }
    }

    let mut session_ids = HashSet::new();
    for session in &input.sessions {
      let session_id = session.id.as_ref().ok_or_else(|| {
        StorageError::Validation("Cada sesion importada debe incluir un id".to_string())
      })?;

      if !session_ids.insert(session_id.clone()) {
        return Err(StorageError::Validation(format!(
          "La sesion importada '{session_id}' aparece duplicada"
        )));
      }

      match session.auth_kind.trim() {
        "manual" => {}
        "credential" => {
          if session
            .credential_id
            .as_ref()
            .map(|value| value.trim().is_empty())
            .unwrap_or(true)
          {
            return Err(StorageError::Validation(format!(
              "La sesion '{session_id}' requiere una credencial valida"
            )));
          }
        }
        _ => {
          return Err(StorageError::Validation(format!(
            "La sesion '{session_id}' tiene un tipo de autenticacion invalido"
          )));
        }
      }
    }

    Ok(())
  }

  fn upsert_credential_in_transaction(
    transaction: &Transaction<'_>,
    input: &CredentialUpsertInput,
  ) -> Result<(), StorageError> {
    let credential_id = input.id.as_ref().ok_or_else(|| {
      StorageError::Validation("Cada credencial importada debe incluir un id".to_string())
    })?;

    transaction.execute(
      "INSERT INTO credentials (id, label, username, password, note, updated_at)
       VALUES (?1, ?2, ?3, ?4, ?5, CURRENT_TIMESTAMP)
       ON CONFLICT(id) DO UPDATE SET
         label = excluded.label,
         username = excluded.username,
         password = excluded.password,
         note = excluded.note,
         updated_at = CURRENT_TIMESTAMP",
      params![
        credential_id,
        input.label,
        input.username,
        input.password,
        input.note
      ],
    )?;

    Ok(())
  }

  fn upsert_session_in_transaction(
    transaction: &Transaction<'_>,
    input: &SessionUpsertInput,
  ) -> Result<(), StorageError> {
    let session_id = input.id.as_ref().ok_or_else(|| {
      StorageError::Validation("Cada sesion importada debe incluir un id".to_string())
    })?;
    let auth_kind = input.auth_kind.trim();

    let (username, password, credential_id) = match auth_kind {
      "credential" => {
        let credential_id = input
          .credential_id
          .clone()
          .ok_or_else(|| StorageError::Validation("Selecciona una credencial guardada".to_string()))?;
        let (credential_username,): (String,) = transaction.query_row(
          "SELECT username FROM credentials WHERE id = ?1",
          params![credential_id],
          |row| Ok((row.get(0)?,)),
        )?;

        (credential_username, None::<String>, Some(credential_id))
      }
      "manual" => {
        let next_password = match input.password.clone() {
          Some(value) if !value.trim().is_empty() => Some(value),
          _ => transaction
            .query_row(
              "SELECT password FROM sessions WHERE id = ?1",
              params![session_id],
              |row| row.get(0),
            )
            .ok(),
        };

        (input.username.clone(), next_password, None::<String>)
      }
      _ => {
        return Err(StorageError::Validation(
          "El tipo de autenticacion debe ser manual o credential".to_string(),
        ));
      }
    };

    transaction.execute(
      "INSERT INTO sessions (id, name, host, port, username, password, auth_kind, credential_id, environment, group_name, color, description, last_connection, favorite, updated_at)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, COALESCE((SELECT last_connection FROM sessions WHERE id = ?1), 'Nunca'), ?13, CURRENT_TIMESTAMP)
       ON CONFLICT(id) DO UPDATE SET
         name = excluded.name,
         host = excluded.host,
         port = excluded.port,
         username = excluded.username,
         password = excluded.password,
         auth_kind = excluded.auth_kind,
         credential_id = excluded.credential_id,
         environment = excluded.environment,
         group_name = excluded.group_name,
         color = excluded.color,
         description = excluded.description,
         favorite = excluded.favorite,
         updated_at = CURRENT_TIMESTAMP",
      params![
        session_id,
        input.name,
        input.host,
        input.port,
        username,
        password,
        auth_kind,
        credential_id,
        input.environment,
        input.group_name,
        input.color,
        input.description,
        if input.favorite { 1 } else { 0 },
      ],
    )?;

    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::env;

  fn temp_db_path(name: &str) -> std::path::PathBuf {
    let dir = env::temp_dir().join(format!(
      "opentermx-sqlcipher-test-{}-{}",
      name,
      uuid::Uuid::new_v4()
    ));
    let _ = fs::create_dir_all(&dir);
    dir.join("opentermx.sqlite3")
  }

  #[test]
  fn new_database_with_key_is_fully_encrypted_on_disk() {
    let path = temp_db_path("new-enc");
    let key = DatabaseKey::generate();
    {
      let db = DatabaseState::open_with_key(&path, Some(&key)).expect("open encrypted db");
      assert!(db.is_encrypted());
      db.save_credential(CredentialUpsertInput {
        id: None,
        label: "Produccion".into(),
        username: "deploy".into(),
        password: "UltraSecretPassword123!".into(),
        note: "servidor critico".into(),
      })
      .expect("save credential");
    }

    // Raw file must NOT start with plaintext SQLite header or contain plaintext secrets
    let raw = fs::read(&path).expect("read raw db");
    assert!(!raw.starts_with(SQLITE_PLAINTEXT_HEADER));
    assert!(!raw
      .windows("UltraSecretPassword123!".len())
      .any(|w| w == b"UltraSecretPassword123!"));

    // Wrong key must fail
    let wrong_key = DatabaseKey::generate();
    assert!(DatabaseState::open_with_key(&path, Some(&wrong_key)).is_err());

    // Opening without key must fail
    assert!(DatabaseState::open_with_key(&path, None).is_err());

    // Correct key opens and reads data cleanly
    let db = DatabaseState::open_with_key(&path, Some(&key)).expect("reopen with key");
    let creds = db.list_credentials().expect("list credentials");
    assert_eq!(creds.len(), 1);
    assert_eq!(creds[0].password, "UltraSecretPassword123!");

    let _ = fs::remove_dir_all(path.parent().unwrap());
  }

  #[test]
  fn plaintext_database_migrates_atomically_to_sqlcipher_without_data_loss() {
    let path = temp_db_path("migrate");
    {
      let db = DatabaseState::open(&path).expect("open plaintext db");
      assert!(!db.is_encrypted());
      let cred = db
        .save_credential(CredentialUpsertInput {
          id: Some("cred-1".into()),
          label: "DB Master".into(),
          username: "admin".into(),
          password: "LegacyPlaintextPassword!".into(),
          note: "antes de cifrar".into(),
        })
        .expect("save cred");
      db.save_session(SessionUpsertInput {
        id: Some("sess-1".into()),
        name: "Prod API".into(),
        host: "192.168.99.42".into(),
        port: 2222,
        username: String::new(),
        environment: "PRD".into(),
        group_name: "Core".into(),
        color: "#3b82f6".into(),
        description: "legacy session".into(),
        favorite: true,
        auth_kind: "credential".into(),
        credential_id: Some(cred.id),
        password: None,
      })
      .expect("save session");
    }

    // Confirm it starts as plaintext SQLite
    assert!(is_plaintext_sqlite_file(&path).unwrap());

    // Reopen with SQLCipher key -> automatic atomic migration
    let key = DatabaseKey::generate();
    {
      let db = DatabaseState::open_with_key(&path, Some(&key)).expect("migrate to encrypted");
      assert!(db.is_encrypted());
      let creds = db.list_credentials().expect("list creds");
      let sessions = db.list_sessions().expect("list sessions");
      assert_eq!(creds.len(), 1);
      assert_eq!(creds[0].password, "LegacyPlaintextPassword!");
      assert_eq!(sessions.len(), 1);
      assert_eq!(sessions[0].host, "192.168.99.42");
      assert_eq!(sessions[0].port, 2222);
    }

    // Confirm raw file is now encrypted and leaks neither password nor host IP
    assert!(!is_plaintext_sqlite_file(&path).unwrap());
    let raw = fs::read(&path).expect("read migrated file");
    assert!(!raw
      .windows("LegacyPlaintextPassword!".len())
      .any(|w| w == b"LegacyPlaintextPassword!"));
    assert!(!raw
      .windows("192.168.99.42".len())
      .any(|w| w == b"192.168.99.42"));

    let _ = fs::remove_dir_all(path.parent().unwrap());
  }
}
