use std::path::Path;

use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::models::WorkspaceTransferData;

const KEYRING_SERVICE: &str = "com.opentermx.desktop";
const KEYRING_ACCOUNT: &str = "sqlite-master-key-v1";
const VAULT_FORMAT: &str = "opentermx-vault";
const VAULT_VERSION: u32 = 1;
const VAULT_AAD: &[u8] = b"opentermx-vault-v1";

#[derive(Debug, Error)]
pub enum VaultError {
    #[error("el llavero del sistema operativo no está disponible: {0}")]
    KeyringUnavailable(String),
    #[error("error al guardar o verificar la llave en el llavero del sistema: {0}")]
    KeyringPersistence(String),
    #[error("la llave almacenada en el llavero tiene un formato inválido")]
    InvalidStoredKey,
}

#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct DatabaseKey {
    hex: String,
}

impl DatabaseKey {
    pub fn from_hex(hex: String) -> Result<Self, VaultError> {
        let trimmed = hex.trim().to_string();
        if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(VaultError::InvalidStoredKey);
        }
        Ok(Self { hex: trimmed })
    }

    pub fn generate() -> Self {
        let mut bytes = [0u8; 32];
        OsRng.fill_bytes(&mut bytes);
        let hex = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        bytes.zeroize();
        Self { hex }
    }

    pub fn as_hex(&self) -> &str {
        &self.hex
    }
}

/// Loads the 256-bit SQLCipher database key from the native OS keyring,
/// or generates, stores, and verifies a new one if none exists yet.
pub fn load_or_create_os_db_key() -> Result<DatabaseKey, VaultError> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_ACCOUNT)
        .map_err(|e| VaultError::KeyringUnavailable(e.to_string()))?;

    match entry.get_password() {
        Ok(existing) => DatabaseKey::from_hex(existing),
        Err(keyring::Error::NoEntry) => {
            let key = DatabaseKey::generate();
            entry
                .set_password(key.as_hex())
                .map_err(|e| VaultError::KeyringPersistence(e.to_string()))?;
            // Verify read-back before encrypting user data so we never lock a DB
            // with a key that the keyring silently dropped.
            let verified = entry
                .get_password()
                .map_err(|e| VaultError::KeyringPersistence(e.to_string()))?;
            if verified.trim() != key.as_hex() {
                return Err(VaultError::KeyringPersistence(
                    "la llave leída no coincide con la generada".into(),
                ));
            }
            Ok(key)
        }
        Err(other) => Err(VaultError::KeyringUnavailable(other.to_string())),
    }
}

/// Restricts file permissions to owner read/write (0600) on Unix systems.
pub fn enforce_private_file_permissions(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(path) {
            if meta.is_file() {
                let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
            }
        }
        if let Some(parent) = path.parent() {
            if let Ok(meta) = std::fs::metadata(parent) {
                if meta.is_dir() {
                    let _ =
                        std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
                }
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

/// Hashes a user-chosen privacy passphrase (used to gate viewing/exporting passwords)
/// with Argon2id into a standard PHC string.
pub fn hash_privacy_passphrase(passphrase: &str) -> Result<String, String> {
    if passphrase.len() < 4 {
        return Err("La clave de privacidad debe tener al menos 4 caracteres".into());
    }
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(passphrase.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|e| format!("No se pudo generar el hash de privacidad: {e}"))
}

/// Verifies a privacy passphrase against a stored Argon2id PHC hash.
pub fn verify_privacy_passphrase(passphrase: &str, phc_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(phc_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(passphrase.as_bytes(), &parsed)
        .is_ok()
}

#[derive(Debug, Serialize, Deserialize)]
struct EncryptedVaultEnvelope {
    format: String,
    version: u32,
    kdf: String,
    salt: String,
    nonce: String,
    ciphertext: String,
}

fn derive_backup_key(passphrase: &str, salt: &[u8]) -> Result<[u8; 32], String> {
    let mut key = [0u8; 32];
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, &mut key)
        .map_err(|e| format!("Error derivando llave de respaldo: {e}"))?;
    Ok(key)
}

/// Returns true if the given bytes look like an encrypted `.otxvault` backup.
pub fn is_encrypted_backup(bytes: &[u8]) -> bool {
    serde_json::from_slice::<EncryptedVaultEnvelope>(bytes)
        .map(|env| env.format == VAULT_FORMAT)
        .unwrap_or(false)
}

/// Encrypts workspace sessions & credentials into an authenticated `.otxvault` file
/// using Argon2id + AES-256-GCM.
pub fn encrypt_workspace_backup(
    data: &WorkspaceTransferData,
    passphrase: &str,
) -> Result<Vec<u8>, String> {
    if passphrase.len() < 4 {
        return Err("La contraseña del respaldo debe tener al menos 4 caracteres".into());
    }
    let mut plaintext = serde_json::to_vec(data).map_err(|e| e.to_string())?;

    let mut salt = [0u8; 16];
    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut nonce_bytes);

    let mut key = derive_backup_key(passphrase, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| format!("Error inicializando cifrado: {e}"))?;
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: &plaintext,
                aad: VAULT_AAD,
            },
        )
        .map_err(|_| "No se pudo cifrar el respaldo".to_string());

    key.zeroize();
    plaintext.zeroize();

    let ciphertext = ciphertext?;
    let envelope = EncryptedVaultEnvelope {
        format: VAULT_FORMAT.into(),
        version: VAULT_VERSION,
        kdf: "argon2id".into(),
        salt: BASE64.encode(salt),
        nonce: BASE64.encode(nonce_bytes),
        ciphertext: BASE64.encode(ciphertext),
    };
    serde_json::to_vec_pretty(&envelope).map_err(|e| e.to_string())
}

/// Decrypts an `.otxvault` backup using the user's passphrase.
pub fn decrypt_workspace_backup(
    bytes: &[u8],
    passphrase: &str,
) -> Result<WorkspaceTransferData, String> {
    let envelope: EncryptedVaultEnvelope = serde_json::from_slice(bytes)
        .map_err(|_| "El archivo no es un respaldo cifrado válido de OpenTermX".to_string())?;
    if envelope.format != VAULT_FORMAT || envelope.version != VAULT_VERSION {
        return Err("Versión de respaldo cifrado no soportada".into());
    }
    let salt = BASE64
        .decode(envelope.salt.as_bytes())
        .map_err(|_| "Respaldo corrupto (salt inválido)".to_string())?;
    let nonce_bytes = BASE64
        .decode(envelope.nonce.as_bytes())
        .map_err(|_| "Respaldo corrupto (nonce inválido)".to_string())?;
    if nonce_bytes.len() != 12 {
        return Err("Respaldo corrupto (longitud de nonce inválida)".into());
    }
    let ciphertext = BASE64
        .decode(envelope.ciphertext.as_bytes())
        .map_err(|_| "Respaldo corrupto (datos cifrados inválidos)".to_string())?;

    let mut key = derive_backup_key(passphrase, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| format!("Error inicializando descifrado: {e}"))?;
    let plaintext = cipher.decrypt(
        Nonce::from_slice(&nonce_bytes),
        Payload {
            msg: &ciphertext,
            aad: VAULT_AAD,
        },
    );
    key.zeroize();

    let mut plaintext = plaintext.map_err(|_| {
        "Contraseña incorrecta o archivo de respaldo alterado".to_string()
    })?;
    let parsed = serde_json::from_slice::<WorkspaceTransferData>(&plaintext)
        .map_err(|e| format!("Contenido del respaldo inválido: {e}"));
    plaintext.zeroize();
    parsed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{CredentialUpsertInput, SessionUpsertInput};

    #[test]
    fn generated_key_is_valid_64_hex_chars() {
        let key = DatabaseKey::generate();
        assert_eq!(key.as_hex().len(), 64);
        assert!(DatabaseKey::from_hex(key.as_hex().to_string()).is_ok());
        assert!(DatabaseKey::from_hex("short".into()).is_err());
        assert!(DatabaseKey::from_hex("z".repeat(64)).is_err());
    }

    #[test]
    fn privacy_passphrase_hashes_and_verifies() {
        assert!(hash_privacy_passphrase("123").is_err());
        let hash = hash_privacy_passphrase("mi-clave-segura").expect("hash");
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_privacy_passphrase("mi-clave-segura", &hash));
        assert!(!verify_privacy_passphrase("otra-clave", &hash));
    }

    #[test]
    fn encrypted_backup_roundtrip_and_tamper_detection() {
        let sample = WorkspaceTransferData {
            version: 1,
            exported_at: "2026-12-07T00:00:00Z".into(),
            credentials: vec![CredentialUpsertInput {
                id: Some("c1".into()),
                label: "Prod".into(),
                username: "root".into(),
                password: "super-secret-password".into(),
                note: "nota".into(),
            }],
            sessions: vec![SessionUpsertInput {
                id: Some("s1".into()),
                name: "API".into(),
                host: "10.0.0.10".into(),
                port: 22,
                username: "root".into(),
                password: None,
                auth_kind: "credential".into(),
                credential_id: Some("c1".into()),
                environment: "PRD".into(),
                group_name: "Core".into(),
                color: "#3b82f6".into(),
                description: String::new(),
                favorite: true,
            }],
        };

        let encrypted = encrypt_workspace_backup(&sample, "clave-backup-2026").expect("encrypt");
        assert!(is_encrypted_backup(&encrypted));
        // Plaintext password & host must not appear in encrypted bytes
        let text = String::from_utf8_lossy(&encrypted);
        assert!(!text.contains("super-secret-password"));
        assert!(!text.contains("10.0.0.10"));

        // Wrong passphrase fails
        assert!(decrypt_workspace_backup(&encrypted, "mala-clave").is_err());

        // Correct passphrase recovers exact data
        let decoded = decrypt_workspace_backup(&encrypted, "clave-backup-2026").expect("decrypt");
        assert_eq!(decoded.credentials.len(), 1);
        assert_eq!(decoded.credentials[0].password, "super-secret-password");
        assert_eq!(decoded.sessions.len(), 1);
        assert_eq!(decoded.sessions[0].host, "10.0.0.10");

        // Plain JSON is not flagged as encrypted backup
        let plain = serde_json::to_vec(&sample).unwrap();
        assert!(!is_encrypted_backup(&plain));
    }
}
