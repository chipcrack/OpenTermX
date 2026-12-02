use std::{net::{TcpStream, ToSocketAddrs}, sync::Mutex, time::Duration};
use serde::Deserialize;
use ssh2::{KeyboardInteractivePrompt, Prompt, Session};
use crate::{host_keys::HostKeyStore, storage::SessionAuth};

static TRUST_DIALOG: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostChallenge {
    pub code: String,
    pub host: String,
    pub port: u16,
    pub algorithm: String,
    pub fingerprint: String,
    pub expected_fingerprint: Option<String>,
    pub token: Option<String>,
}

struct Password<'a>(&'a str);
impl KeyboardInteractivePrompt for Password<'_> {
    fn prompt<'a>(&mut self, _: &str, _: &str, prompts: &[Prompt<'a>]) -> Vec<String> {
        prompts.iter().map(|p| if p.echo { String::new() } else { self.0.into() }).collect()
    }
}

pub fn connect(
    auth: &SessionAuth,
    trust: &HostKeyStore,
    confirm: &dyn Fn(&HostChallenge) -> bool,
) -> Result<Session, String> {
    let port = u16::try_from(auth.port).ok().filter(|p| *p > 0)
        .ok_or("Puerto SSH inválido")?;
    let host = auth.host.trim().trim_start_matches('[').trim_end_matches(']');
    let addresses = (host, port).to_socket_addrs().map_err(|e| format!("DNS {host}: {e}"))?;
    let mut last_error = "El nombre no tiene direcciones disponibles".to_string();
    let mut stream = None;
    for address in addresses {
        match TcpStream::connect_timeout(&address, Duration::from_secs(8)) {
            Ok(tcp) => { stream = Some(tcp); break; }
            Err(error) => last_error = error.to_string(),
        }
    }
    let tcp = stream.ok_or_else(|| format!("Conexión {host}:{port}: {last_error}"))?;
    tcp.set_nodelay(true).map_err(|e| e.to_string())?;
    let mut ssh = Session::new().map_err(|e| e.to_string())?;
    ssh.set_tcp_stream(tcp);
    ssh.set_timeout(15_000);
    ssh.handshake().map_err(|e| format!("Handshake SSH: {e}"))?;
    {
        // Serialize only trust decisions, not transfers or terminal I/O.
        let _guard = TRUST_DIALOG.lock().map_err(|_| "No se pudo verificar la identidad SSH")?;
        if let Err(error) = trust.verify(&ssh, host, auth.port) {
            let challenge: HostChallenge = serde_json::from_str(
                error.strip_prefix("SSH_HOST_KEY:").ok_or(error.clone())?
            ).map_err(|_| error.clone())?;
            if challenge.code != "unknown" {
                return Err(format!("Clave SSH cambiada para {host}:{port}. Guardada: {}. Recibida: {}. Conexión bloqueada.",
                    challenge.expected_fingerprint.as_deref().unwrap_or("?"), challenge.fingerprint));
            }
            let accepted = confirm(&challenge);
            trust.resolve(challenge.token.as_deref().ok_or("Verificación SSH sin token")?, accepted)?;
            if !accepted { return Err("Conexión cancelada: identidad SSH no aceptada".into()); }
            trust.verify(&ssh, host, auth.port)?;
        }
    }
    if ssh.userauth_password(&auth.username, &auth.password).is_err() {
        ssh.userauth_keyboard_interactive(&auth.username, &mut Password(&auth.password))
            .map_err(|e| format!("Autenticación SSH (contraseña / keyboard-interactive): {e}"))?;
    }
    if !ssh.authenticated() { return Err("Autenticación SSH rechazada".into()); }
    ssh.set_keepalive(true, 20);
    ssh.set_timeout(30_000);
    Ok(ssh)
}

pub fn confirm_native(challenge: &HostChallenge) -> bool {
    rfd::MessageDialog::new()
        .set_title("Verificar identidad SSH")
        .set_description(format!("Servidor: {}:{}\nAlgoritmo: {}\nHuella: {}\n\nCompara esta huella con el administrador. ¿Confiar en esta clave?",
            challenge.host, challenge.port, challenge.algorithm, challenge.fingerprint))
        .set_level(rfd::MessageLevel::Warning)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show() == rfd::MessageDialogResult::Yes
}
