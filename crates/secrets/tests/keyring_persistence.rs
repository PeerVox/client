#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
#[test]
fn native_keyring_persists_across_processes() {
    use std::{
        env,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };

    const CHILD_ORIGIN: &str = "BACKSPACE_KEYRING_TEST_ORIGIN";
    const CHILD_TOKEN: &str = "BACKSPACE_KEYRING_TEST_TOKEN";

    if let (Ok(origin), Ok(token)) = (env::var(CHILD_ORIGIN), env::var(CHILD_TOKEN)) {
        assert_eq!(
            bs_secrets::get_token(&origin).unwrap().as_deref(),
            Some(token.as_str())
        );
        return;
    }

    match bs_secrets::init_default_store() {
        Ok(_) => {}
        Err(bs_secrets::SecretsError::Unavailable(_)) if cfg!(target_os = "linux") => {
            assert!(matches!(
                bs_secrets::store_token("home", "synthetic-test-token"),
                Err(bs_secrets::SecretsError::Unavailable(_))
            ));
            return;
        }
        Err(error) => panic!("initialisation du keyring natif échouée: {error}"),
    }
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let origin = format!("integration-test-{}-{nonce}", std::process::id());
    let token = format!("synthetic-token-{nonce}");
    bs_secrets::store_token(&origin, &token).expect("écriture du jeton synthétique");

    let output = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "native_keyring_persists_across_processes",
            "--nocapture",
        ])
        .env(CHILD_ORIGIN, &origin)
        .env(CHILD_TOKEN, &token)
        .output()
        .expect("démarrage du sous-processus de vérification");

    let _ = bs_secrets::delete_token(&origin);
    assert!(
        output.status.success(),
        "le sous-processus n'a pas relu le jeton du keyring : {}",
        String::from_utf8_lossy(&output.stderr)
    );
}
