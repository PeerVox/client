use crate::{
    model::{
        AuthResult, PublicChannel, PublicDmChannel, PublicDmMessage, PublicMessage, PublicSpace,
    },
    state::{
        clear_saved_origin, delete_token, emit_restore_unavailable, emit_session_restored,
        ensure_keyring, get_token, load_saved_origin, open_session, safe_transport_error,
        save_origin, store_token, BackendState, SessionOpenError, SessionSnapshot,
    },
};
use bs_core::{message_from_wire, Origin};
use bs_protocol::{
    ChosenStatus, ClientEvent, CreateDmRequest, LoginRequest, RegisterRequest, Secret, Snowflake,
};
use bs_transport::HttpClient;
#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, State};
#[cfg(desktop)]
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
use tauri_plugin_notification::NotificationExt;

#[derive(Default)]
pub(crate) struct PttShortcutState {
    shortcut: Mutex<Option<String>>,
    #[cfg(target_os = "linux")]
    portal_stop: Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    #[cfg(target_os = "linux")]
    portal_active: AtomicBool,
    #[cfg(target_os = "linux")]
    native_fallback: AtomicBool,
    #[cfg(target_os = "linux")]
    operation: tokio::sync::Mutex<()>,
}

#[tauri::command(rename_all = "camelCase")]
pub async fn ptt_set_shortcut(
    app: AppHandle,
    state: State<'_, PttShortcutState>,
    shortcut: Option<String>,
) -> Result<(), String> {
    #[cfg(desktop)]
    {
        use std::str::FromStr;

        let shortcut = shortcut
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        if shortcut.as_ref().is_some_and(|value| value.len() > 96) {
            return Err("Raccourci PTT invalide".to_owned());
        }
        let parsed = shortcut
            .as_deref()
            .map(Shortcut::from_str)
            .transpose()
            .map_err(|_| "Raccourci PTT invalide".to_owned())?;

        #[cfg(target_os = "linux")]
        {
            let session_type = std::env::var("XDG_SESSION_TYPE").ok();
            let wayland_display = std::env::var("WAYLAND_DISPLAY").ok();
            if crate::ptt_portal::is_wayland_session(
                session_type.as_deref(),
                wayland_display.as_deref(),
            ) {
                return set_wayland_ptt(&app, &state, shortcut, parsed).await;
            }
        }

        let mut current = state
            .shortcut
            .lock()
            .map_err(|_| "État des raccourcis indisponible".to_owned())?;
        if *current == shortcut {
            return Ok(());
        }
        let previous = current.clone();
        if let Some(previous) = &previous {
            app.global_shortcut()
                .unregister(previous.as_str())
                .map_err(|_| "Impossible de remplacer le raccourci PTT".to_owned())?;
        }
        if let Some(parsed) = parsed {
            if app.global_shortcut().register(parsed).is_err() {
                if let Some(previous) = &previous {
                    let _ = app.global_shortcut().register(previous.as_str());
                }
                return Err("Raccourci PTT indisponible ou déjà utilisé".to_owned());
            }
        }
        *current = shortcut;
        Ok(())
    }
    #[cfg(not(desktop))]
    {
        let _ = (app, state, shortcut);
        Err("Raccourcis globaux indisponibles sur cette plateforme".to_owned())
    }
}

#[cfg(all(desktop, target_os = "linux"))]
async fn set_wayland_ptt(
    app: &AppHandle,
    state: &PttShortcutState,
    shortcut: Option<String>,
    parsed: Option<Shortcut>,
) -> Result<(), String> {
    use std::str::FromStr;

    let _operation = state.operation.lock().await;
    let (previous, previous_was_portal, same_shortcut) = {
        let current = state
            .shortcut
            .lock()
            .map_err(|_| "État des raccourcis indisponible".to_owned())?;
        (
            current.clone(),
            state.portal_active.load(Ordering::Acquire),
            *current == shortcut,
        )
    };
    if same_shortcut {
        if previous_was_portal {
            return Ok(());
        }
        if state.native_fallback.load(Ordering::Acquire) {
            return Err("PTT_WAYLAND_PORTAL_FALLBACK: raccourci actif via le repli X11".into());
        }
        return Ok(());
    }

    if let Some(stop) = state
        .portal_stop
        .lock()
        .map_err(|_| "État des raccourcis indisponible".to_owned())?
        .take()
    {
        let _ = stop.send(());
    }
    if let Some(previous) = &previous {
        if !previous_was_portal {
            app.global_shortcut()
                .unregister(previous.as_str())
                .map_err(|_| "Impossible de remplacer le raccourci PTT".to_owned())?;
        }
    }
    state.portal_active.store(false, Ordering::Release);
    state.native_fallback.store(false, Ordering::Release);

    let Some(shortcut_value) = shortcut else {
        *state
            .shortcut
            .lock()
            .map_err(|_| "État des raccourcis indisponible".to_owned())? = None;
        return Ok(());
    };

    let portal_result = match crate::ptt_portal::portal_trigger(&shortcut_value) {
        Some(trigger) => crate::ptt_portal::register(app.clone(), trigger)
            .await
            .map(Some),
        None => Err("raccourci non convertible au format XDG".to_owned()),
    };
    match portal_result {
        Ok(task) => {
            *state
                .shortcut
                .lock()
                .map_err(|_| "État des raccourcis indisponible".to_owned())? = Some(shortcut_value);
            *state
                .portal_stop
                .lock()
                .map_err(|_| "État des raccourcis indisponible".to_owned())? = task;
            state.portal_active.store(true, Ordering::Release);
            Ok(())
        }
        Err(portal_error) => {
            let fallback =
                parsed.is_some_and(|parsed| app.global_shortcut().register(parsed).is_ok());
            let message = if fallback {
                *state
                    .shortcut
                    .lock()
                    .map_err(|_| "État des raccourcis indisponible".to_owned())? =
                    Some(shortcut_value);
                state.native_fallback.store(true, Ordering::Release);
                format!("PTT_WAYLAND_PORTAL_FALLBACK: {portal_error}")
            } else {
                if let Some(previous) = &previous {
                    if let Ok(previous_shortcut) = Shortcut::from_str(previous) {
                        if app.global_shortcut().register(previous_shortcut).is_ok() {
                            *state
                                .shortcut
                                .lock()
                                .map_err(|_| "État des raccourcis indisponible".to_owned())? =
                                Some(previous.clone());
                            state.native_fallback.store(true, Ordering::Release);
                        } else {
                            *state
                                .shortcut
                                .lock()
                                .map_err(|_| "État des raccourcis indisponible".to_owned())? = None;
                        }
                    }
                } else {
                    *state
                        .shortcut
                        .lock()
                        .map_err(|_| "État des raccourcis indisponible".to_owned())? = None;
                }
                format!("PTT_WAYLAND_PORTAL_FALLBACK_FAILED: {portal_error}")
            };
            crate::ptt_portal::emit_fallback(app, &message);
            Err(message)
        }
    }
}

fn normalize_origin(instance: &str) -> Result<String, String> {
    Origin::new(instance)
        .map(|origin| origin.to_string())
        .map_err(|_| "URL d'instance invalide".to_owned())
}

fn validate_snowflake(value: &str, name: &str) -> Result<(), String> {
    Snowflake::parse(value)
        .map(|_| ())
        .map_err(|_| format!("Identifiant {name} invalide"))
}

fn parse_chosen_status(status: &str) -> Result<ChosenStatus, String> {
    match status {
        "online" => Ok(ChosenStatus::Online),
        "idle" => Ok(ChosenStatus::Idle),
        "dnd" => Ok(ChosenStatus::Dnd),
        _ => Err("Statut de présence invalide".to_owned()),
    }
}

fn validate_notification_text(title: &str, body: &str) -> Result<(), String> {
    if title.trim().is_empty() || title.chars().count() > 120 {
        return Err("Titre de notification invalide".to_owned());
    }
    if body.trim().is_empty() || body.chars().count() > 1000 {
        return Err("Corps de notification invalide".to_owned());
    }
    Ok(())
}

async fn install_authenticated_session(
    app: &AppHandle,
    state: &BackendState,
    origin: String,
    token: String,
) -> Result<AuthResult, String> {
    let (session, snapshot) = open_session(app, origin.clone(), Secret::new(token.clone()))
        .await
        .map_err(|error| match error {
            SessionOpenError::AuthRejected => "Jeton refusé par l'instance".to_owned(),
            SessionOpenError::Failed => "Connexion temps réel impossible".to_owned(),
        })?;

    let previous_origin = load_saved_origin(state).await;
    save_origin(state, &origin).await?;
    if let Err(error) = store_token(origin.clone(), token.clone()).await {
        if let Some(previous_origin) = previous_origin {
            let _ = save_origin(state, &previous_origin).await;
        } else {
            clear_saved_origin(state).await;
        }
        session.close();
        return Err(error);
    }

    let result = session.auth_result();
    state.install(session).await;
    emit_session_restored(app, &snapshot);
    Ok(result)
}

async fn clear_saved_origin_if_matching(state: &BackendState, origin: &str) {
    if load_saved_origin(state).await.as_deref() == Some(origin) {
        clear_saved_origin(state).await;
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn auth_login(
    app: AppHandle,
    state: State<'_, Arc<BackendState>>,
    instance: String,
    username: String,
    password: String,
) -> Result<AuthResult, String> {
    ensure_keyring().await?;
    let origin = normalize_origin(&instance)?;
    let http = HttpClient::new(&origin, "peervox-client-tauri/0.1.0")
        .map_err(|_| "URL d'instance non sécurisée".to_owned())?;
    let response = http
        .login(&LoginRequest {
            username,
            password: Secret::new(password),
        })
        .await
        .map_err(|error| safe_transport_error(&error))?;

    install_authenticated_session(
        &app,
        state.inner().as_ref(),
        origin,
        response.token.expose().clone(),
    )
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn auth_register(
    app: AppHandle,
    state: State<'_, Arc<BackendState>>,
    instance: String,
    username: String,
    password: String,
    invite_token: Option<String>,
) -> Result<AuthResult, String> {
    ensure_keyring().await?;
    let origin = normalize_origin(&instance)?;
    let http = HttpClient::new(&origin, "peervox-client-tauri/0.1.0")
        .map_err(|_| "URL d'instance non sécurisée".to_owned())?;
    let response = http
        .register(&RegisterRequest {
            username,
            password: Secret::new(password),
            invite_token,
            ..Default::default()
        })
        .await
        .map_err(|error| safe_transport_error(&error))?;

    install_authenticated_session(
        &app,
        state.inner().as_ref(),
        origin,
        response.token.expose().clone(),
    )
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn auth_restore(
    app: AppHandle,
    state: State<'_, Arc<BackendState>>,
    instance: String,
) -> Result<Option<AuthResult>, String> {
    restore_for_instance(&app, state.inner().clone(), &instance).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn token_store(origin: String, token: String) -> Result<(), String> {
    store_token(origin, token).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn token_load(origin: String) -> Result<Option<String>, String> {
    get_token(origin).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn token_delete(origin: String) -> Result<(), String> {
    delete_token(origin).await
}

#[tauri::command]
pub async fn vault_available() -> bool {
    ensure_keyring().await.is_ok()
}

#[tauri::command]
pub async fn vault_load(key: String) -> Result<Option<String>, String> {
    crate::vault::load(key).await
}

#[tauri::command]
pub async fn vault_store(key: String, value: String) -> Result<(), String> {
    crate::vault::store(key, value).await
}

#[tauri::command]
pub async fn vault_delete(key: String) -> Result<(), String> {
    crate::vault::delete(key).await
}

pub async fn restore_at_startup(app: AppHandle, state: Arc<BackendState>) {
    let Some(origin) = super::state::load_saved_origin(&state).await else {
        return;
    };
    match restore_for_instance(&app, state, &origin).await {
        Ok(Some(_)) => {}
        Ok(None) | Err(_) => emit_restore_unavailable(&app),
    }
}

async fn restore_for_instance(
    app: &AppHandle,
    state: Arc<BackendState>,
    instance: &str,
) -> Result<Option<AuthResult>, String> {
    let origin = normalize_origin(instance)?;
    let Some(token) = get_token(origin.clone()).await? else {
        return Ok(None);
    };
    match open_session(app, origin.clone(), Secret::new(token)).await {
        Ok((session, snapshot)) => {
            let auth = session.auth_result();
            state.install(session).await;
            emit_session_restored(app, &snapshot);
            Ok(Some(auth))
        }
        Err(SessionOpenError::AuthRejected) => {
            let _ = delete_token(origin.clone()).await;
            clear_saved_origin_if_matching(&state, &origin).await;
            Ok(None)
        }
        Err(SessionOpenError::Failed) => Err("Restauration de session impossible".to_owned()),
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn auth_logout(
    state: State<'_, Arc<BackendState>>,
    instance: String,
) -> Result<(), String> {
    let origin = normalize_origin(&instance)?;
    state.remove(&origin).await;
    let result = delete_token(origin.clone()).await;
    clear_saved_origin_if_matching(state.inner().as_ref(), &origin).await;
    result
}

#[tauri::command(rename_all = "camelCase")]
pub async fn session_status(
    state: State<'_, Arc<BackendState>>,
    instance: String,
) -> Result<Option<AuthResult>, String> {
    let origin = normalize_origin(&instance)?;
    Ok(state.session_result(&origin).await)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn session_snapshot(
    state: State<'_, Arc<BackendState>>,
    instance: String,
) -> Result<SessionSnapshot, String> {
    let origin = normalize_origin(&instance)?;
    let session = state.get_session(&origin).await?;
    Ok(SessionSnapshot {
        origin,
        user: session.user.clone(),
        spaces: session
            .stores
            .spaces
            .list()
            .into_iter()
            .map(PublicSpace::from)
            .collect(),
        extra: session.ready_extra.clone(),
    })
}

#[tauri::command(rename_all = "camelCase")]
pub async fn spaces_list(
    state: State<'_, Arc<BackendState>>,
    instance: String,
) -> Result<Vec<PublicSpace>, String> {
    let origin = normalize_origin(&instance)?;
    let session = state.get_session(&origin).await?;
    let wire_spaces = session
        .http
        .list_spaces()
        .await
        .map_err(|error| safe_transport_error(&error))?;
    for space in &wire_spaces {
        session.stores.ingest_space(space);
    }
    Ok(session
        .stores
        .spaces
        .list()
        .into_iter()
        .map(PublicSpace::from)
        .collect())
}

#[tauri::command(rename_all = "camelCase")]
pub async fn spaces_create(
    state: State<'_, Arc<BackendState>>,
    instance: String,
    name: String,
) -> Result<PublicSpace, String> {
    let origin = normalize_origin(&instance)?;
    let session = state.get_session(&origin).await?;
    let space = session
        .http
        .create_space(&name)
        .await
        .map_err(|error| safe_transport_error(&error))?;
    session.stores.ingest_space(&space);
    Ok(PublicSpace::from(bs_core::Space {
        id: Snowflake::parse(&space.id).map_err(|_| "Identifiant d'espace invalide".to_owned())?,
        name: space.name,
        owner_id: Snowflake::parse(&space.owner_id)
            .map_err(|_| "Identifiant de propriétaire invalide".to_owned())?,
        created_at: space.created_at,
    }))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn channels_list(
    state: State<'_, Arc<BackendState>>,
    instance: String,
    space_id: String,
) -> Result<Vec<PublicChannel>, String> {
    validate_snowflake(&space_id, "d'espace")?;
    let origin = normalize_origin(&instance)?;
    let session = state.get_session(&origin).await?;
    let space = session
        .http
        .get_space(&space_id)
        .await
        .map_err(|error| safe_transport_error(&error))?;
    session.stores.ingest_space(&space);
    let space_id = Snowflake::parse(&space_id).map_err(|_| "Identifiant invalide".to_owned())?;
    Ok(session
        .stores
        .channels
        .list_by_space(space_id)
        .into_iter()
        .map(PublicChannel::from)
        .collect())
}

#[tauri::command(rename_all = "camelCase")]
pub async fn channel_list(
    state: State<'_, Arc<BackendState>>,
    instance: String,
    space_id: String,
) -> Result<Vec<PublicChannel>, String> {
    channels_list(state, instance, space_id).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn channels_create(
    state: State<'_, Arc<BackendState>>,
    instance: String,
    space_id: String,
    name: String,
    kind: String,
) -> Result<PublicChannel, String> {
    validate_snowflake(&space_id, "d'espace")?;
    if !matches!(kind.as_str(), "text" | "voice") {
        return Err("Type de canal invalide".to_owned());
    }
    let origin = normalize_origin(&instance)?;
    let session = state.get_session(&origin).await?;
    let channel = session
        .http
        .create_channel(&space_id, &name, &kind)
        .await
        .map_err(|error| safe_transport_error(&error))?;
    let channel_id =
        Snowflake::parse(&channel.id).map_err(|_| "Identifiant de canal invalide".to_owned())?;
    let space_id = Snowflake::parse(&channel.space_id)
        .map_err(|_| "Identifiant d'espace invalide".to_owned())?;
    Ok(PublicChannel {
        id: channel_id.to_string(),
        space_id: space_id.to_string(),
        name: channel.name,
        kind: if channel.kind == "voice" {
            "voice"
        } else {
            "text"
        },
        position: channel.position,
        my_permissions: channel.my_permissions,
    })
}

#[tauri::command(rename_all = "camelCase")]
pub async fn messages_list(
    state: State<'_, Arc<BackendState>>,
    instance: String,
    channel_id: String,
    before: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<PublicMessage>, String> {
    validate_snowflake(&channel_id, "de canal")?;
    if let Some(before) = &before {
        validate_snowflake(before, "de pagination")?;
    }
    let origin = normalize_origin(&instance)?;
    let session = state.get_session(&origin).await?;
    let messages = session
        .http
        .list_messages(&channel_id, before.as_deref(), limit)
        .await
        .map_err(|error| safe_transport_error(&error))?;
    for wire in &messages {
        if let Some(message) = message_from_wire(wire) {
            session.stores.messages.upsert(message);
        }
    }
    Ok(messages.into_iter().map(PublicMessage::from).collect())
}

#[tauri::command(rename_all = "camelCase")]
pub async fn messages_send(
    state: State<'_, Arc<BackendState>>,
    instance: String,
    channel_id: String,
    content: String,
) -> Result<PublicMessage, String> {
    validate_snowflake(&channel_id, "de canal")?;
    let origin = normalize_origin(&instance)?;
    let session = state.get_session(&origin).await?;
    let message = session
        .http
        .send_message(&channel_id, &content)
        .await
        .map_err(|error| safe_transport_error(&error))?;
    if let Some(core_message) = message_from_wire(&message) {
        session.stores.messages.upsert(core_message);
    }
    Ok(PublicMessage::from(message))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn message_send(
    state: State<'_, Arc<BackendState>>,
    instance: String,
    channel_id: String,
    content: String,
) -> Result<PublicMessage, String> {
    messages_send(state, instance, channel_id, content).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn messages_edit(
    state: State<'_, Arc<BackendState>>,
    instance: String,
    message_id: String,
    content: String,
) -> Result<PublicMessage, String> {
    validate_snowflake(&message_id, "de message")?;
    let origin = normalize_origin(&instance)?;
    let session = state.get_session(&origin).await?;
    let message = session
        .http
        .edit_message(&message_id, &content)
        .await
        .map_err(|error| safe_transport_error(&error))?;
    if let Some(core_message) = message_from_wire(&message) {
        session.stores.messages.upsert(core_message);
    }
    Ok(PublicMessage::from(message))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn messages_delete(
    state: State<'_, Arc<BackendState>>,
    instance: String,
    message_id: String,
) -> Result<(), String> {
    validate_snowflake(&message_id, "de message")?;
    let origin = normalize_origin(&instance)?;
    let session = state.get_session(&origin).await?;
    session
        .http
        .delete_message(&message_id)
        .await
        .map_err(|error| safe_transport_error(&error))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn dm_list(
    state: State<'_, Arc<BackendState>>,
    instance: String,
) -> Result<Vec<PublicDmChannel>, String> {
    let origin = normalize_origin(&instance)?;
    let session = state.get_session(&origin).await?;
    session
        .http
        .list_dms()
        .await
        .map(|channels| channels.into_iter().map(PublicDmChannel::from).collect())
        .map_err(|error| safe_transport_error(&error))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn dm_create(
    state: State<'_, Arc<BackendState>>,
    instance: String,
    user_id: String,
) -> Result<PublicDmChannel, String> {
    validate_snowflake(&user_id, "d'utilisateur")?;
    let origin = normalize_origin(&instance)?;
    let session = state.get_session(&origin).await?;
    session
        .http
        .create_dm(&CreateDmRequest {
            user_id: Some(user_id),
            ..Default::default()
        })
        .await
        .map(|(dm, _created)| PublicDmChannel::from(dm))
        .map_err(|error| safe_transport_error(&error))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn dm_send(
    state: State<'_, Arc<BackendState>>,
    instance: String,
    dm_id: String,
    content: String,
) -> Result<PublicDmMessage, String> {
    validate_snowflake(&dm_id, "de conversation")?;
    let origin = normalize_origin(&instance)?;
    let session = state.get_session(&origin).await?;
    session
        .http
        .send_dm_message(&dm_id, &content)
        .await
        .map(PublicDmMessage::from)
        .map_err(|error| safe_transport_error(&error))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn presence_update(
    state: State<'_, Arc<BackendState>>,
    instance: String,
    status: String,
) -> Result<(), String> {
    let status = parse_chosen_status(&status)?;
    let origin = normalize_origin(&instance)?;
    let session = state.get_session(&origin).await?;
    session
        .outbound
        .send(ClientEvent::PresenceUpdate { status })
        .await
        .map_err(|_| "Connexion temps réel indisponible".to_owned())
}

#[tauri::command(rename_all = "camelCase")]
pub fn send_notification(
    app: AppHandle,
    title: String,
    body: String,
    channel_id: Option<String>,
    space_id: Option<String>,
    user_id: Option<String>,
) -> Result<(), String> {
    validate_notification_text(&title, &body)?;
    if let Some(channel_id) = &channel_id {
        validate_snowflake(channel_id, "de canal")?;
    }
    if let Some(space_id) = &space_id {
        validate_snowflake(space_id, "d'espace")?;
    }
    if let Some(user_id) = &user_id {
        validate_snowflake(user_id, "d'utilisateur")?;
    }

    let mut notification = app.notification().builder().title(title).body(body);
    if let Some(channel_id) = channel_id {
        notification = notification.extra("channelId", channel_id);
    }
    if let Some(space_id) = space_id {
        notification = notification.extra("spaceId", space_id);
    }
    // Sans l'auteur, le frontend ne sait pas où mener le clic (`localClickTarget`).
    if let Some(user_id) = user_id {
        notification = notification.extra("userId", user_id);
    }
    notification
        .show()
        .map_err(|_| "Notification native indisponible".to_owned())
}

#[tauri::command(rename_all = "camelCase")]
pub fn set_badge_count(
    app: AppHandle,
    window: tauri::WebviewWindow,
    count: u32,
) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let overlay = if count == 0 {
            None
        } else {
            Some(
                app.default_window_icon()
                    .cloned()
                    .ok_or_else(|| "Icône de badge indisponible".to_owned())?,
            )
        };
        window
            .set_overlay_icon(overlay)
            .map_err(|_| "Impossible de mettre à jour le badge".to_owned())
    }
    #[cfg(any(target_os = "macos", target_os = "linux", target_os = "ios"))]
    {
        let _ = app;
        window
            .set_badge_count((count > 0).then_some(i64::from(count)))
            .map_err(|_| "Impossible de mettre à jour le badge".to_owned())
    }
    #[cfg(target_os = "android")]
    {
        let _ = (app, window, count);
        Ok(())
    }
}

#[tauri::command(rename_all = "camelCase")]
pub fn autostart_set_enabled(app: AppHandle, enabled: bool) -> Result<(), String> {
    #[cfg(desktop)]
    {
        use tauri_plugin_autostart::ManagerExt;

        let manager = app.autolaunch();
        if enabled {
            manager.enable()
        } else {
            manager.disable()
        }
        .map_err(|_| "Impossible de modifier le démarrage automatique".to_owned())
    }
    #[cfg(not(desktop))]
    {
        let _ = (app, enabled);
        Err("Démarrage automatique indisponible sur cette plateforme".to_owned())
    }
}

#[tauri::command(rename_all = "camelCase")]
pub fn autostart_is_enabled(app: AppHandle) -> Result<bool, String> {
    #[cfg(desktop)]
    {
        use tauri_plugin_autostart::ManagerExt;

        app.autolaunch()
            .is_enabled()
            .map_err(|_| "Impossible de lire le démarrage automatique".to_owned())
    }
    #[cfg(not(desktop))]
    {
        let _ = app;
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        normalize_origin, parse_chosen_status, validate_notification_text, validate_snowflake,
    };
    use bs_protocol::ChosenStatus;

    #[test]
    fn valide_origine_et_identifiants_snowflake() {
        assert_eq!(
            normalize_origin("https://example.test/").unwrap(),
            "https://example.test"
        );
        assert!(validate_snowflake("123", "test").is_ok());
        assert!(validate_snowflake("not-an-id", "test").is_err());
    }

    #[test]
    fn statut_accepte_uniquement_les_valeurs_choisissables() {
        assert!(matches!(
            parse_chosen_status("online"),
            Ok(ChosenStatus::Online)
        ));
        assert!(matches!(
            parse_chosen_status("idle"),
            Ok(ChosenStatus::Idle)
        ));
        assert!(matches!(parse_chosen_status("dnd"), Ok(ChosenStatus::Dnd)));
        assert!(parse_chosen_status("offline").is_err());
    }

    #[test]
    fn validation_notification_refuse_les_champs_vides_et_trop_longs() {
        assert!(validate_notification_text("Message", "Nouveau message").is_ok());
        assert!(validate_notification_text(" ", "Contenu").is_err());
        assert!(validate_notification_text("Titre", " ").is_err());
        assert!(validate_notification_text("x".repeat(121).as_str(), "Corps").is_err());
        assert!(validate_notification_text("Titre", "x".repeat(1001).as_str()).is_err());
    }
}
