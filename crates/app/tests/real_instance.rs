//! Tests destructifs et opt-in contre une instance Backspace de test.
//! Lancer avec `scripts/integration-test.sh`; les identifiants ne sont jamais affichés.

use bs_protocol::{
    ChosenStatus, ClientEvent, CreateDmRequest, LiveKitTarget, LoginRequest, Secret,
};
use bs_transport::{spawn_ws, HttpClient, WsConfig, WsHandle, WsMessage};
use serde_json::Value;
use std::{collections::HashMap, fs, path::PathBuf, time::Duration};
use tokio::time::timeout;
use url::Url;

const ENV_FILE: &str = ".config/backspace-clientrs/test.env";
const TEST_INSTANCE: &str = "https://backspace-test.thelasky.fr";

struct Credentials {
    username: String,
    password: String,
}

fn test_config() -> (String, Credentials, Credentials) {
    let path = dirs_path().join(ENV_FILE);
    let contents = fs::read_to_string(path)
        .expect("fichier de configuration des tests d'intégration absent ou illisible");
    let values: HashMap<String, String> = contents
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let line = line.strip_prefix("export ").unwrap_or(line);
            let (key, value) = line.split_once('=')?;
            let value = value.trim().trim_matches(['\'', '"']).to_owned();
            Some((key.trim().to_owned(), value))
        })
        .collect();
    let required = |key: &str| {
        values
            .get(key)
            .filter(|value| !value.is_empty())
            .cloned()
            .unwrap_or_else(|| panic!("variable {key} absente de test.env"))
    };
    let instance = values
        .get("BACKSPACE_TEST_URL")
        .cloned()
        .unwrap_or_else(|| TEST_INSTANCE.to_owned());
    let password = required("BACKSPACE_TEST_PASSWORD");
    (
        instance,
        Credentials {
            username: required("BACKSPACE_TEST_USER1"),
            password: password.clone(),
        },
        Credentials {
            username: required("BACKSPACE_TEST_USER2"),
            password,
        },
    )
}

fn dirs_path() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .expect("HOME indisponible")
}

async fn login(base: &str, credentials: &Credentials) -> (HttpClient, String, String) {
    let client = HttpClient::new(base, "backspace-client-integration-test/1.0")
        .expect("création du client HTTP de test impossible");
    let response = client
        .login(&LoginRequest {
            username: credentials.username.clone(),
            password: Secret::new(credentials.password.clone()),
        })
        .await
        .expect("authentification de l'utilisateur de test échouée");
    let token = response.token.expose().clone();
    let user_id = response.user.id.clone();
    (
        client.with_token(Secret::new(token.clone())),
        token,
        user_id,
    )
}

async fn connect_ws(base: &str, token: &str) -> WsHandle {
    let mut url = Url::parse(base).expect("URL de test invalide");
    url.set_scheme(if url.scheme() == "https" { "wss" } else { "ws" })
        .expect("conversion de l'URL en WebSocket échouée");
    url.set_path("/ws");
    let mut config = WsConfig::new(url);
    config.auth_timeout = Duration::from_secs(10);
    let mut handle = spawn_ws(config, Secret::new(token.to_owned()));
    let ready = timeout(Duration::from_secs(10), async {
        loop {
            match handle.events.recv().await {
                Some(WsMessage::Ready(ready)) => break ready,
                Some(WsMessage::Event(_)) => continue,
                None => panic!("WebSocket fermé avant l'événement ready"),
            }
        }
    })
    .await
    .expect("handshake WebSocket supérieur à 10 secondes");
    assert!(
        !ready.user.id.is_empty(),
        "ready ne contient aucun ID utilisateur"
    );
    handle
}

async fn wait_event(handle: &mut WsHandle, predicate: impl Fn(&Value) -> bool) -> Value {
    timeout(Duration::from_secs(15), async {
        loop {
            match handle.events.recv().await {
                Some(WsMessage::Event(event)) if predicate(&event) => break event,
                Some(_) => continue,
                None => panic!("flux d'événements WebSocket fermé prématurément"),
            }
        }
    })
    .await
    .expect("événement WebSocket attendu non reçu dans les 15 secondes")
}

fn field<'a>(event: &'a Value, key: &str) -> &'a str {
    event[key]
        .as_str()
        .unwrap_or_else(|| panic!("champ {key} absent de l'événement attendu"))
}

#[tokio::test]
#[ignore = "test réel: écrit et supprime des données sur l'instance partagée"]
async fn parcours_reel_auth_ws_messages_dm_invites_presence_upload_et_livekit() {
    let (base, alice_credentials, bob_credentials) = test_config();
    let (alice_http, alice_token, _alice_id) = login(&base, &alice_credentials).await;
    let (bob_http, bob_token, bob_id) = login(&base, &bob_credentials).await;

    // Vérifie le stockage natif disponible et l'effacement du jeton de test. Sous Linux, la
    // plateforme peut volontairement répondre Unavailable faute de service Secret Service.
    match bs_secrets::init_default_store() {
        Ok(store) => {
            store
                .store_token(&base, &alice_token)
                .expect("écriture du jeton dans le keyring système échouée");
            assert_eq!(
                store
                    .get_token(&base)
                    .expect("lecture du keyring échouée")
                    .as_deref(),
                Some(alice_token.as_str()),
                "le jeton de session n'a pas persisté dans le keyring"
            );
            store
                .delete_token(&base)
                .expect("suppression du jeton temporaire du keyring échouée");
        }
        Err(_) => {
            eprintln!("keyring natif indisponible sur cette plateforme; persistance non vérifiée")
        }
    }

    // Login et handshake auth→ready des deux comptes, avec le timeout client de 10 s.
    let mut alice_ws = connect_ws(&base, &alice_token).await;
    let mut bob_ws = connect_ws(&base, &bob_token).await;
    let alice_info = alice_http
        .instance_info()
        .await
        .expect("GET /api/instance/info a échoué");
    assert!(
        alice_info.is_object(),
        "la réponse instance info n'est pas un objet"
    );

    // Salon texte commun : message REST observé en WS par l'autre utilisateur, puis édition et
    // suppression. L'API réelle utilise PATCH pour l'édition (pas PUT).
    let alice_spaces = alice_http
        .list_spaces()
        .await
        .expect("liste des espaces Alice indisponible");
    let bob_spaces = bob_http
        .list_spaces()
        .await
        .expect("liste des espaces Bob indisponible");
    let mut common = None;
    'spaces: for space in &alice_spaces {
        if !bob_spaces.iter().any(|other| other.id == space.id) {
            continue;
        }
        let channels = alice_http
            .list_channels(&space.id)
            .await
            .expect("liste des salons Alice indisponible");
        for channel in channels
            .into_iter()
            .filter(|channel| channel.kind == "text")
        {
            let bob_channels = bob_http
                .list_channels(&space.id)
                .await
                .expect("liste des salons Bob indisponible");
            if bob_channels.iter().any(|other| other.id == channel.id) {
                common = Some((space.id.clone(), channel.id));
                break 'spaces;
            }
        }
    }
    let (space_id, channel_id) = common.expect("aucun salon texte partagé entre Alice et Bob");
    let marker = format!("integration-test-{}", std::process::id());
    let message = alice_http
        .send_message(&channel_id, &marker)
        .await
        .expect("création REST du message de test échouée");
    let message_id = message.id.clone();
    let received = wait_event(&mut bob_ws, |event| {
        event["type"] == "message_created" && event["message"]["id"] == message_id
    })
    .await;
    assert_eq!(field(&received, "type"), "message_created");
    let edited = alice_http
        .edit_message(&message_id, &format!("{marker}-edited"))
        .await
        .expect("PATCH /api/messages/:id a échoué");
    assert_eq!(
        edited.content.as_deref(),
        Some(format!("{marker}-edited").as_str())
    );
    alice_http
        .delete_message(&message_id)
        .await
        .expect("DELETE /api/messages/:id a échoué");

    // DM 1-on-1, message REST observable côté Bob, puis nettoyage du message.
    let dm = alice_http
        .create_dm(&CreateDmRequest {
            user_id: Some(bob_id),
            ..Default::default()
        })
        .await
        .expect("création du DM Alice/Bob échouée")
        .0;
    let dm_marker = format!("integration-dm-{}", std::process::id());
    let dm_message = alice_http
        .send_dm_message(&dm.id, &dm_marker)
        .await
        .expect("envoi REST du message privé échoué");
    let dm_message_id = dm_message.id.clone();
    let dm_event = wait_event(&mut bob_ws, |event| {
        event["type"] == "dm_message_created" && event["message"]["id"] == dm_message_id
    })
    .await;
    assert_eq!(field(&dm_event, "type"), "dm_message_created");
    alice_http
        .delete_dm_message(&dm_message_id)
        .await
        .expect("suppression du message privé de test échouée");

    // Génération d'invitation. Si un espace accessible à Alice n'est pas encore rejoint par Bob,
    // l'invitation est consommée et le nouvel accès est vérifié. Sinon on vérifie le refus 409
    // déjà-membre du serveur sans modifier les adhésions existantes.
    let mut invite_checked = false;
    for candidate in &alice_spaces {
        let Ok(invite) = alice_http.create_invite(&candidate.id).await else {
            continue;
        };
        if bob_spaces.iter().any(|other| other.id == candidate.id) {
            match bob_http.join_by_code(&invite).await {
                Err(bs_transport::TransportError::Api {
                    status: 409,
                    code: Some(code),
                    ..
                }) if code.as_str() == "already_member" => invite_checked = true,
                other => panic!("refus inattendu de réadhésion: {other:?}"),
            }
        } else {
            let joined = bob_http
                .join_by_code(&invite)
                .await
                .expect("POST /api/spaces/join a échoué");
            assert_eq!(
                joined.id, candidate.id,
                "le code a rejoint le mauvais espace"
            );
            invite_checked = true;
        }
        break;
    }
    assert!(
        invite_checked,
        "aucune invitation de test accessible à Alice"
    );

    // Statuts choisis, vérifiés sur l'écho WS du compte Alice, puis retour à online.
    for status in [ChosenStatus::Idle, ChosenStatus::Dnd, ChosenStatus::Online] {
        alice_http
            .set_status(status)
            .await
            .expect("mise à jour REST du statut échouée");
        let expected = match status {
            ChosenStatus::Online => "online",
            ChosenStatus::Idle => "idle",
            ChosenStatus::Dnd => "dnd",
        };
        let event = wait_event(&mut alice_ws, |event| {
            event["type"] == "presence_update"
                && event["userId"] == _alice_id
                && event["status"] == expected
        })
        .await;
        assert_eq!(field(&event, "status"), expected);
    }

    // Upload tus puis téléchargement public; le contenu reste une ressource orpheline du test.
    let local_file = std::env::temp_dir().join(format!("backspace-it-{}.txt", std::process::id()));
    let bytes = b"backspace real integration upload";
    fs::write(&local_file, bytes).expect("création du fichier temporaire échouée");
    let attachment = alice_http
        .upload_file(
            &local_file,
            "backspace-integration.txt",
            None,
            &Default::default(),
            |_, _| {},
        )
        .await
        .expect("upload tus /api/files échoué");
    let upload_message = alice_http
        .send_message_with(&channel_id, &marker, &[attachment.id])
        .await
        .expect("liaison de la pièce jointe au message de test échouée");
    let downloaded = alice_http
        .fetch_upload(&attachment.filename, 1024)
        .await
        .expect("GET /api/uploads/:filename a échoué");
    alice_http
        .delete_message(&upload_message.id)
        .await
        .expect("nettoyage du message avec pièce jointe échoué");
    let _ = fs::remove_file(local_file);
    assert_eq!(downloaded, bytes, "le contenu uploadé a changé");

    // Nouvelle connexion utilisant le même JWT : handshake d'une session restaurée.
    let mut reconnect = connect_ws(&base, &alice_token).await;
    assert!(matches!(
        reconnect.state.borrow().clone(),
        bs_transport::ConnState::Ready
    ));

    // Jeton LiveKit et signalisation audio; aucune trame média/RTP n'est simulée ici.
    let voice_channel = alice_http
        .list_channels(&space_id)
        .await
        .expect("liste des salons vocaux indisponible")
        .into_iter()
        .find(|channel| channel.kind == "voice");
    if let Some(channel) = voice_channel {
        if let Ok(livekit) = alice_http
            .livekit_token(&LiveKitTarget::ChannelId(channel.id.clone()))
            .await
        {
            assert!(livekit.url.starts_with("ws"), "URL LiveKit invalide");
            alice_ws
                .outbound
                .send(ClientEvent::VoiceJoin {
                    channel_id: channel.id,
                })
                .await
                .expect("envoi voice_join impossible");
            alice_ws
                .outbound
                .send(ClientEvent::VoiceLeave)
                .await
                .expect("envoi voice_leave impossible");
        } else {
            eprintln!("LiveKit non disponible pour le compte/salon de test; média non vérifié");
        }
    } else {
        eprintln!("aucun salon vocal accessible; voice_join/LiveKit non vérifiés");
    }

    for handle in [&mut alice_ws, &mut bob_ws, &mut reconnect] {
        handle.cancel.cancel();
        let _ = timeout(Duration::from_secs(3), &mut handle.join).await;
    }
}
