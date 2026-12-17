use anyhow::{bail, Context, Result};
use bs_core::Origin;
use bs_protocol::{ClientKind, LoginRequest, RegisterRequest, Secret};
use bs_secrets::{delete_token, get_token, init_default_store, store_token};
use bs_transport::{spawn_ws, HttpClient, WsConfig, WsMessage};
use std::{
    io::{self, BufRead},
    time::Duration,
};
use tracing::info;

use crate::{
    cli::{Cli, Commands},
    config::Config,
};

pub async fn run(cli: Cli) -> Result<()> {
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

fn init_store() -> Result<()> {
    init_default_store().context("Keyring indisponible")?;
    Ok(())
}

fn read_password(_stdin: bool) -> Result<String> {
    let mut line = String::new();
    io::stdin()
        .lock()
        .read_line(&mut line)
        .context("Erreur lecture du mot de passe")?;
    Ok(line.trim_end().to_owned())
}

async fn login(instance: String, username: String, password_stdin: bool) -> Result<()> {
    init_store()?;
    let cfg = Config::from_instance(&instance)?;
    let password = read_password(password_stdin)?;
    let http = HttpClient::new(cfg.origin.as_str(), "backspace-client/0.0.1")?;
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
    init_store()?;
    let cfg = Config::from_instance(&instance)?;
    let password = read_password(password_stdin)?;
    let http = HttpClient::new(cfg.origin.as_str(), "backspace-client/0.0.1")?;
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
    init_store()?;
    let cfg = Config::from_instance(&instance)?;
    let token = tokio::task::spawn_blocking(|| get_token("home"))
        .await
        .context("Erreur keyring")??
        .ok_or_else(|| anyhow::anyhow!("Aucun token : exécutez backspace login"))?;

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
    init_store()?;
    tokio::task::block_in_place(|| delete_token("home"))?;
    info!("Déconnecté");
    Ok(())
}
