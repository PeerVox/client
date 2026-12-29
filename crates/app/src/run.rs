use anyhow::{bail, Context, Result};
use bs_core::Origin;
use bs_protocol::{ClientKind, LoginRequest, RegisterRequest, Secret};
use bs_secrets::{delete_token, get_token, store_token};
use bs_transport::{spawn_ws, HttpClient, WsConfig, WsMessage};
use std::{
    io::{self, BufRead, IsTerminal},
    time::Duration,
};
use tracing::info;

use crate::{
    cli::{Cli, Commands},
    config::Config,
};

/// `true` seulement quand `bs_secrets` persiste les jetons dans le trousseau du système.
/// Il ne le fait pas encore (store en mémoire : blocage n° 1 de l'audit, `crates/secrets`
/// hors de portée de l'assistant) : un jeton obtenu par `login` disparaît avec le processus et
/// reste lisible en mémoire. À passer à `true` avec le correctif du backend, pas avant.
pub const SECURE_TOKEN_STORE: bool = false;

pub fn require_secure_store() -> Result<()> {
    require_secure_store_with(SECURE_TOKEN_STORE)
}

fn require_secure_store_with(available: bool) -> Result<()> {
    if available {
        return Ok(());
    }
    bail!(
        "trousseau sécurisé indisponible dans cette préversion : les jetons ne sont pas \
         enregistrés dans le trousseau du système, la commande est désactivée \
         (voir le wiki, page « État des critères de release », blocage n° 1)"
    )
}

/// Le trousseau est initialisé une seule fois, par `main` (un second appel échoue).
pub async fn run(cli: Cli) -> Result<()> {
    if matches!(
        cli.command,
        Commands::Login { .. } | Commands::Register { .. } | Commands::Connect { .. }
    ) {
        require_secure_store()?;
    }
    match cli.command {
        Commands::Login {
            instance,
            username,
            password_stdin,
        } => login(instance, username, password_stdin).await,
        Commands::Register {
            instance,
            username,
            invite,
            password_stdin,
        } => register(instance, username, invite, password_stdin).await,
        Commands::Connect {
            instance,
            timeout,
            stay,
        } => connect(instance, timeout, stay).await,
        Commands::Logout { instance } => logout(instance),
        // Traité par `main` (Iced doit tourner hors du runtime).
        Commands::Chat { .. } => bail!("la commande chat doit être lancée via main"),
    }
}

/// Lit le mot de passe sans jamais l'afficher ni le passer en argument.
/// - terminal interactif : invite **sans écho** (même avec `--password-stdin`) ;
/// - `--password-stdin` redirigé : une ligne de l'entrée standard ;
/// - ni l'un ni l'autre (entrée redirigée sans le drapeau) : refus explicite plutôt que de lire
///   en silence un secret d'une source inattendue.
fn read_password(explicit_stdin: bool) -> Result<String> {
    let tty = io::stdin().is_terminal();
    read_password_with(explicit_stdin, tty, &mut io::stdin().lock(), || {
        rpassword::prompt_password("Mot de passe : ")
    })
}

fn read_password_with(
    explicit_stdin: bool,
    tty: bool,
    input: &mut impl BufRead,
    prompt: impl FnOnce() -> io::Result<String>,
) -> Result<String> {
    let password = if tty {
        prompt().context("Erreur lecture du mot de passe")?
    } else if explicit_stdin {
        let mut line = String::new();
        input
            .read_line(&mut line)
            .context("Erreur lecture du mot de passe")?;
        // Seule la fin de ligne est retirée : les espaces font partie du mot de passe.
        let line = line.strip_suffix('\n').unwrap_or(&line);
        line.strip_suffix('\r').unwrap_or(line).to_owned()
    } else {
        bail!("mot de passe : lancez la commande dans un terminal ou ajoutez --password-stdin");
    };
    if password.is_empty() {
        bail!("mot de passe vide");
    }
    Ok(password)
}

async fn login(instance: String, username: String, password_stdin: bool) -> Result<()> {
    let cfg = Config::from_instance(&instance)?;
    let password = read_password(password_stdin)?;
    let http = HttpClient::new(cfg.origin.as_str(), "peervox-client/0.0.1")?;
    let auth = http
        .login(&LoginRequest {
            username,
            password: Secret::new(password),
        })
        .await
        .context("Échec de connexion")?;
    let token = auth.token.expose().clone();
    tokio::task::spawn_blocking(move || store_token("home", &token))
        .await
        .context("Échec du stockage du token")??;
    info!(username = %auth.user.username, "Connexion réussie");
    Ok(())
}

async fn register(
    instance: String,
    username: String,
    invite: Option<String>,
    password_stdin: bool,
) -> Result<()> {
    let cfg = Config::from_instance(&instance)?;
    let password = read_password(password_stdin)?;
    let http = HttpClient::new(cfg.origin.as_str(), "peervox-client/0.0.1")?;
    let auth = http
        .register(&RegisterRequest {
            username,
            password: Secret::new(password),
            invite_token: invite,
            ..Default::default()
        })
        .await
        .context("Échec d'inscription")?;
    let token = auth.token.expose().clone();
    tokio::task::spawn_blocking(move || store_token("home", &token))
        .await
        .context("Échec du stockage du token")??;
    info!(username = %auth.user.username, "Compte créé");
    Ok(())
}

async fn connect(instance: String, timeout_secs: u64, stay: bool) -> Result<()> {
    let cfg = Config::from_instance(&instance)?;
    let token = tokio::task::spawn_blocking(|| get_token("home"))
        .await
        .context("Erreur keyring")??
        .ok_or_else(|| anyhow::anyhow!("Aucun token : exécutez peervox login"))?;

    let mut url = url::Url::parse(cfg.origin.as_str())?;
    url.set_scheme(if url.scheme() == "https" { "wss" } else { "ws" })
        .map_err(|_| anyhow::anyhow!("Schéma WS invalide"))?;
    url.set_path("/ws");

    let mut ws_cfg = WsConfig::new(url);
    ws_cfg.client_kind = ClientKind::Desktop;
    // auth_timeout reste à 10s (imposé par serveur handler.ts:2029-2031)
    // timeout_secs contrôle le délai global de connexion, pas auth_timeout
    ws_cfg.auth_timeout = Duration::from_secs(10);

    let mut h = spawn_ws(ws_cfg, Secret::new(token));
    // Délai global d'attente du `ready` (distinct de auth_timeout, imposé à 10 s).
    let deadline = tokio::time::sleep(Duration::from_secs(timeout_secs));
    tokio::pin!(deadline);

    loop {
        tokio::select! {
            _ = &mut deadline => {
                h.cancel.cancel();
                bail!("Délai de {timeout_secs}s dépassé en attendant ready");
            }
            msg = h.events.recv() => match msg {
                Some(WsMessage::Ready(r)) => {
                    info!(username = %r.user.username, spaces = r.spaces.len(), dms = r.dm_channels.len(), "Connecté");
                    if !stay {
                        h.cancel.cancel();
                        let _ = h.join.await;
                        return Ok(());
                    }
                    break;
                }
                Some(WsMessage::Event(_)) => {},
                None => bail!("Connexion WS fermée"),
            },
            _ = h.state.changed() => {
                if let bs_transport::ConnState::Closed(reason) = h.state.borrow().clone() {
                    // Supprimer le token après échec d'auth WS
                    if format!("{reason:?}").contains("AuthFailed") {
                        tokio::task::block_in_place(|| delete_token("home"))?;
                        bail!("Échec d'authentification WS : {reason:?}");
                    }
                    bail!("Connexion fermée : {reason:?}");
                }
            }
        }
    }

    if stay {
        tokio::signal::ctrl_c().await.context("Erreur signal")?;
        h.cancel.cancel();
        let _ = h.join.await;
    }

    Ok(())
}

fn logout(instance: String) -> Result<()> {
    let _origin = Origin::new(&instance)?;
    tokio::task::block_in_place(|| delete_token("home"))?;
    info!("Déconnecté");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_prompt() -> io::Result<String> {
        panic!("l'invite ne doit pas être appelée hors terminal")
    }

    #[test]
    fn commands_are_disabled_without_a_secure_store() {
        assert!(require_secure_store_with(true).is_ok());
        let e = require_secure_store_with(false).unwrap_err().to_string();
        assert!(e.contains("trousseau sécurisé indisponible"), "{e}");
    }

    #[test]
    fn explicit_stdin_reads_one_line_and_keeps_spaces() {
        let mut inp = io::Cursor::new("s3cr et \nsuite\n");
        assert_eq!(
            read_password_with(true, false, &mut inp, no_prompt).unwrap(),
            "s3cr et "
        );
        let mut crlf = io::Cursor::new("pw\r\n");
        assert_eq!(
            read_password_with(true, false, &mut crlf, no_prompt).unwrap(),
            "pw"
        );
        let mut no_nl = io::Cursor::new("pw");
        assert_eq!(
            read_password_with(true, false, &mut no_nl, no_prompt).unwrap(),
            "pw"
        );
    }

    #[test]
    fn terminal_uses_the_silent_prompt_and_never_reads_stdin() {
        for explicit in [false, true] {
            let mut inp = io::Cursor::new("ne doit pas être lu\n");
            let pw = read_password_with(explicit, true, &mut inp, || Ok("saisi".into())).unwrap();
            assert_eq!(pw, "saisi");
            assert_eq!(inp.position(), 0);
        }
    }

    #[test]
    fn redirected_input_without_the_flag_is_refused_without_reading() {
        let mut inp = io::Cursor::new("secret\n");
        let e = read_password_with(false, false, &mut inp, no_prompt).unwrap_err();
        assert!(e.to_string().contains("--password-stdin"));
        assert_eq!(inp.position(), 0);
        assert!(!format!("{e:#}").contains("secret"));
    }

    #[test]
    fn empty_password_is_refused_on_every_path() {
        let mut inp = io::Cursor::new("\n");
        assert!(read_password_with(true, false, &mut inp, no_prompt).is_err());
        let mut empty = io::Cursor::new("");
        assert!(read_password_with(true, false, &mut empty, no_prompt).is_err());
        assert!(
            read_password_with(false, true, &mut io::Cursor::new(""), || Ok(String::new()))
                .is_err()
        );
    }

    #[test]
    fn prompt_failure_is_reported_without_a_secret() {
        let e = read_password_with(false, true, &mut io::Cursor::new(""), || {
            Err(io::Error::other("pas de terminal"))
        })
        .unwrap_err();
        assert!(format!("{e:#}").contains("pas de terminal"));
    }
}
