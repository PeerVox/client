use crate::{
    model::{AuthResult, PublicChannel, PublicMessage, PublicSpace},
    state::{
        clear_saved_origin, delete_token, emit_restore_unavailable, emit_session_restored,
        ensure_keyring, get_token, load_saved_origin, open_session, safe_transport_error,
        save_origin, store_token, BackendState, SessionOpenError,
    },
};
use bs_core::{message_from_wire, Origin};
use bs_protocol::{LoginRequest, RegisterRequest, Secret, Snowflake};
use bs_transport::HttpClient;
use std::sync::Arc;
use tauri::{AppHandle, State};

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
    let http = HttpClient::new(&origin, "backspace-client-tauri/0.1.0")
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
    let http = HttpClient::new(&origin, "backspace-client-tauri/0.1.0")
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
