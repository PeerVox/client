//! Scénario de bout en bout contre une instance réelle. `#[ignore]` : exécuté à la demande
//! (`cargo test -p backspace-app --test live -- --ignored --nocapture`) avec, dans
//! l'environnement, `BACKSPACE_TEST_URL`, `BACKSPACE_TEST_USER1`, `BACKSPACE_TEST_USER2`,
//! `BACKSPACE_TEST_PASSWORD`. Les identifiants ne sont jamais affichés ni écrits ; les jetons
//! restent en mémoire.
use backspace_app::chat::TransportConnector;
use bs_core::{Connector, Credentials, Session};
use bs_protocol::{Secret, Snowflake};
use std::time::Duration;

fn var(k: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| panic!("variable d'environnement {k} absente"))
}

async fn login(user_var: &str) -> Session {
    TransportConnector
        .login(Credentials {
            instance: var("BACKSPACE_TEST_URL"),
            username: var(user_var),
            password: Secret::new(var("BACKSPACE_TEST_PASSWORD")),
            invite: None,
        })
        .await
        .unwrap_or_else(|e| panic!("connexion de {user_var} refusée : {e}"))
}

async fn until<F: Fn() -> bool>(what: &str, f: F) {
    for _ in 0..80 {
        if f() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    panic!("délai dépassé : {what}");
}

fn id(s: &Session) -> Snowflake {
    s.auth.user.id.parse().unwrap()
}

#[tokio::test]
#[ignore = "instance réelle et identifiants requis"]
async fn dm_roundtrip_in_real_time() {
    let (alice, bob) = (
        login("BACKSPACE_TEST_USER1").await,
        login("BACKSPACE_TEST_USER2").await,
    );
    let (a_id, b_id) = (id(&alice), id(&bob));
    assert_ne!(a_id, b_id);
    println!("espaces d'alice : {}", alice.stores.spaces.list().len());

    // Alice ouvre (ou retrouve) le DM avec bob.
    let dm = alice.backend.open_dm(b_id).await.expect("open_dm");
    assert!(!dm.is_group && dm.members.iter().any(|m| m.id == b_id));
    println!(
        "bob connaît le DM avant tout message : {}",
        bob.stores.dms.contains(dm.id)
    );

    // Alice → bob, en temps réel.
    let text = format!("[test auto] bonjour {}", std::process::id());
    let sent = alice
        .backend
        .send_dm_message(dm.id, text.clone())
        .await
        .expect("send");
    alice.stores.messages.upsert(sent.clone());
    until("bob reçoit le message", || {
        bob.stores.messages.contains(sent.id)
    })
    .await;
    // Notification : bob (ni DND ni auteur) reçoit une alerte pour ce DM.
    let mut alerts = Vec::new();
    for _ in 0..40 {
        alerts.extend(bob.stores.alerts.drain());
        if !alerts.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    assert!(
        alerts
            .iter()
            .any(|a| a.is_dm && a.conversation == dm.id && a.author == a_id),
        "alerte DM attendue pour bob (statut {:?})",
        bob.stores.presence.status(b_id)
    );
    assert!(
        alice.stores.alerts.drain().iter().all(|a| a.author != a_id),
        "pas d'alerte pour soi"
    );
    assert_eq!(
        bob.stores.messages.get(sent.id).unwrap().content.as_deref(),
        Some(text.as_str())
    );
    tokio::time::sleep(Duration::from_secs(1)).await;
    println!(
        "bob connaît le DM après réception : {}",
        bob.stores.dms.contains(dm.id)
    );
    until("bob voit le DM dans sa liste", || {
        bob.stores.dms.contains(dm.id)
    })
    .await;

    // Bob → alice.
    let reply = bob
        .backend
        .send_dm_message(dm.id, "[test auto] réponse".into())
        .await
        .expect("reply");
    until("alice reçoit la réponse", || {
        alice.stores.messages.contains(reply.id)
    })
    .await;

    // L'historique REST contient les deux, dans l'ordre chronologique.
    let page = alice
        .backend
        .load_dm_messages(dm.id, None)
        .await
        .expect("history");
    let pos = |m: Snowflake| page.iter().position(|x| x.id == m);
    assert!(pos(sent.id).unwrap() < pos(reply.id).unwrap());

    // Non-lus : le message de bob est non lu pour alice tant qu'elle n'a pas accusé réception.
    alice.backend.ack(dm.id, reply.id);
    until("non-lu effacé", || !alice.stores.unread.is_unread(dm.id)).await;

    (alice.shutdown)();
    (bob.shutdown)();
}

#[tokio::test]
#[ignore = "instance réelle et identifiants requis"]
async fn status_is_replicated_and_invites_fail_cleanly() {
    use bs_protocol::{ChosenStatus, UserStatus};
    let (alice, bob) = (
        login("BACKSPACE_TEST_USER1").await,
        login("BACKSPACE_TEST_USER2").await,
    );
    let b_id = id(&bob);

    // Statut choisi par bob → réplique de présence chez alice (puis retour à « en ligne »).
    bob.backend
        .set_status(ChosenStatus::Idle)
        .await
        .expect("set_status");
    until("alice voit bob absent", || {
        alice.stores.presence.status(b_id) == UserStatus::Idle
    })
    .await;
    bob.backend
        .set_status(ChosenStatus::Online)
        .await
        .expect("retour en ligne");
    until("alice voit bob en ligne", || {
        alice.stores.presence.status(b_id) == UserStatus::Online
    })
    .await;

    // Découverte : la requête aboutit (liste éventuellement vide) ; un faux code est refusé
    // avec un message lisible, sans rejoindre quoi que ce soit.
    let found = alice.backend.explore(String::new()).await.expect("explore");
    println!("espaces publics visibles : {}", found.len());
    let before = alice.stores.spaces.list().len();
    let err = alice
        .backend
        .join_by_code("codeinexistant00".into())
        .await
        .unwrap_err();
    assert!(!err.is_empty());
    println!("refus attendu : {err}");
    assert_eq!(alice.stores.spaces.list().len(), before);

    (alice.shutdown)();
    (bob.shutdown)();
}
