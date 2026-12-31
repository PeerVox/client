//! Mise à jour automatique : vérification par canal (`stable` / `preview`),
//! persistance du canal et téléchargement avec progression.
//!
//! Les commandes du plugin `tauri-plugin-updater` sont `pub(crate)` : on passe
//! par `updater_builder()` (public) et on enregistre le `Update` obtenu dans la
//! table de ressources du webview, ce qui donne un `rid` réutilisable côté JS.

use std::fs;
use std::path::PathBuf;

use bs_core::update::Version;
use serde::Serialize;
#[cfg(desktop)]
use tauri::Emitter;
use tauri::{AppHandle, Manager, Runtime, Webview};
use url::Url;

#[cfg(desktop)]
use tauri_plugin_updater::{Update, UpdaterExt};

const CHANNEL_FILE: &str = "update_channel";

/// Événement émis pendant le téléchargement (`updater-download`).
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", content = "data")]
pub enum DownloadEvent {
    Progress { chunk: usize, total: Option<u64> },
    Finished,
    Error { message: String },
}

fn channel_file<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    Ok(dir.join(CHANNEL_FILE))
}

/// Accepte uniquement `stable` ou `preview`.
fn parse_channel(raw: &str) -> Result<&'static str, String> {
    match raw.trim() {
        "stable" => Ok("stable"),
        "preview" => Ok("preview"),
        other => Err(format!("canal de mise à jour inconnu : {other}")),
    }
}

/// Sans choix enregistré, une préversion (rc) suit les préversions.
fn default_channel(current: &str) -> &'static str {
    if Version::parse(current).is_some_and(|v| v.is_prerelease()) {
        "preview"
    } else {
        "stable"
    }
}

/// Le canal `preview` reçoit aussi la version finale : on garde la plus récente
/// des deux manifestes. Un manifeste stable illisible (pas encore de version
/// stable) n'empêche pas de proposer la préversion, et inversement.
fn newest<T>(
    channel: Result<Option<T>, String>,
    stable: Result<Option<T>, String>,
    version: impl Fn(&T) -> Option<Version>,
) -> Result<Option<T>, String> {
    match (channel, stable) {
        (Ok(Some(a)), Ok(Some(b))) => Ok(Some(if version(&b) > version(&a) { b } else { a })),
        (Ok(Some(found)), _) | (_, Ok(Some(found))) => Ok(Some(found)),
        (channel, _) => channel,
    }
}

fn read_channel<R: Runtime>(app: &AppHandle<R>) -> &'static str {
    channel_file(app)
        .ok()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|raw| parse_channel(&raw).ok())
        .unwrap_or_else(|| default_channel(&app.package_info().version.to_string()))
}

/// URL du manifeste du canal, fournie à la compilation (aucune URL en dur).
fn channel_endpoint(channel: &str) -> Result<Url, String> {
    let raw = match channel {
        "stable" => option_env!("PEERVOX_UPDATE_ENDPOINT_STABLE"),
        "preview" => option_env!("PEERVOX_UPDATE_ENDPOINT_PREVIEW"),
        other => return Err(format!("canal de mise à jour inconnu : {other}")),
    };
    let raw = raw
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("endpoint de mise à jour non configuré pour le canal {channel}"))?;
    Url::parse(raw).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_get_channel(app: AppHandle) -> String {
    read_channel(&app).to_owned()
}

#[tauri::command]
pub fn update_set_channel(app: AppHandle, channel: String) -> Result<(), String> {
    let channel = parse_channel(&channel)?;
    let path = channel_file(&app)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::write(path, channel).map_err(|e| e.to_string())
}

/// Vérifie une mise à jour sur le canal demandé (canal persistant si absent).
/// Retourne `rid` (ressource `Update`, `null` si à jour), `currentVersion`,
/// `version`, `date`, `body` et `rawJson`.
#[tauri::command]
pub async fn update_check<R: Runtime>(
    webview: Webview<R>,
    channel: Option<String>,
) -> Result<serde_json::Value, String> {
    let channel = match channel {
        Some(raw) => parse_channel(&raw)?,
        None => read_channel(webview.app_handle()),
    };
    check_inner(&webview, channel).await
}

#[cfg(desktop)]
async fn check_inner<R: Runtime>(
    webview: &Webview<R>,
    channel: &str,
) -> Result<serde_json::Value, String> {
    let current = webview.app_handle().package_info().version.to_string();
    let found = if channel == "preview" {
        // Les deux manifestes en même temps : un aller-retour réseau au lieu de deux.
        let (preview, stable) = tokio::join!(
            check_manifest(webview, channel),
            check_manifest(webview, "stable")
        );
        newest(preview, stable, |update| Version::parse(&update.version))
    } else {
        check_manifest(webview, channel).await
    };
    let Some(update) = found? else {
        return Ok(serde_json::json!({
            "rid": null,
            "currentVersion": current,
            "version": null,
            "date": null,
            "body": null,
            "rawJson": null,
        }));
    };
    // `Update::date` est un `OffsetDateTime` : on relit la date RFC 3339 brute
    // du manifeste plutôt que d'ajouter la dépendance `time`.
    let date = update
        .raw_json
        .get("pub_date")
        .and_then(|value| value.as_str())
        .map(str::to_owned);
    let mut payload = serde_json::json!({
        "currentVersion": update.current_version,
        "version": update.version,
        "date": date,
        "body": update.body,
        "rawJson": update.raw_json,
    });
    let rid = webview.resources_table().add(update);
    payload["rid"] = serde_json::json!(rid);
    Ok(payload)
}

#[cfg(desktop)]
async fn check_manifest<R: Runtime>(
    webview: &Webview<R>,
    channel: &str,
) -> Result<Option<Update>, String> {
    let endpoint = channel_endpoint(channel)?;
    let mut builder = webview.updater_builder();
    // L'AppImage Arch a sa propre entrée dans le manifeste : sans cette cible,
    // elle serait remplacée par l'AppImage générique.
    if option_env!("PEERVOX_BUILD_VARIANT") == Some("arch") {
        builder = builder.target("linux-x86_64-appimage-arch");
    }
    let updater = builder
        .endpoints(vec![endpoint])
        .map_err(|e| e.to_string())?
        .build()
        .map_err(|e| e.to_string())?;
    updater.check().await.map_err(|e| e.to_string())
}

#[cfg(target_os = "ios")]
async fn check_inner<R: Runtime>(
    _webview: &Webview<R>,
    _channel: &str,
) -> Result<serde_json::Value, String> {
    Err("mise à jour automatique indisponible sur cette plateforme".into())
}

/// Télécharge, vérifie la signature puis installe la mise à jour `rid`
/// (obtenue par `update_check`). La progression est émise sur `updater-download`.
/// Le redémarrage est laissé au frontend (`process:allow-restart`).
#[tauri::command]
pub async fn update_install<R: Runtime>(webview: Webview<R>, rid: u32) -> Result<(), String> {
    install_inner(&webview, rid).await
}

#[cfg(desktop)]
async fn install_inner<R: Runtime>(webview: &Webview<R>, rid: u32) -> Result<(), String> {
    let update = webview
        .resources_table()
        .get::<Update>(rid)
        .map_err(|e| e.to_string())?;
    let mut progress = Progress::default();
    let result = update
        .download_and_install(
            |chunk, total| {
                if let Some(chunk) = progress.add(chunk, total) {
                    let _ =
                        webview.emit("updater-download", DownloadEvent::Progress { chunk, total });
                }
            },
            || {
                let _ = webview.emit("updater-download", DownloadEvent::Finished);
            },
        )
        .await;
    if let Err(error) = result {
        let message = error.to_string();
        let _ = webview.emit(
            "updater-download",
            DownloadEvent::Error {
                message: message.clone(),
            },
        );
        return Err(message);
    }
    Ok(())
}

/// Regroupe les paquets réseau (quelques Ko chacun) : un événement par point de pourcentage,
/// ou par Mio sans taille connue, au lieu de milliers d'appels à la WebView pour une
/// progression que l'interface n'affiche qu'au pourcent près. `chunk` reste le nombre
/// d'octets depuis l'événement précédent : la somme côté interface ne change pas.
#[cfg(desktop)]
#[derive(Default)]
struct Progress {
    done: u64,
    pending: u64,
}

#[cfg(desktop)]
impl Progress {
    fn add(&mut self, chunk: usize, total: Option<u64>) -> Option<usize> {
        let before = self.done;
        self.done += chunk as u64;
        self.pending += chunk as u64;
        let step = match total {
            Some(total) if total > 0 => total.div_ceil(100),
            _ => 1 << 20,
        };
        let finished = total.is_some_and(|total| self.done >= total);
        (finished || before / step != self.done / step)
            .then(|| std::mem::take(&mut self.pending) as usize)
    }
}

#[cfg(target_os = "ios")]
async fn install_inner<R: Runtime>(_webview: &Webview<R>, _rid: u32) -> Result<(), String> {
    Err("mise à jour automatique indisponible sur cette plateforme".into())
}

// Android : l'APK annoncé par le manifeste (entrée `android-aarch64`) est
// téléchargé par le module Kotlin, vérifié ici comme le fait le plugin updater
// sur desktop (signature minisign + version signée), puis remis à l'installeur
// du système, qui demande confirmation à l'utilisateur.

/// Plateforme de l'APK dans le manifeste (convention `{os}-{arch}` du plugin updater).
#[cfg(any(test, target_os = "android"))]
const APK_PLATFORM: &str = "android-aarch64";

/// APK annoncé : ressource gardée entre `update_check` et `update_install`.
#[cfg(any(test, target_os = "android"))]
#[derive(Debug, PartialEq)]
struct ApkUpdate {
    version: String,
    url: String,
    signature: String,
}

#[cfg(target_os = "android")]
impl tauri::Resource for ApkUpdate {}

/// Entrée Android du manifeste, seulement si sa version dépasse `current`.
#[cfg(any(test, target_os = "android"))]
fn apk_update(manifest: &str, current: &str) -> Result<Option<ApkUpdate>, String> {
    let json: serde_json::Value = serde_json::from_str(manifest).map_err(|e| e.to_string())?;
    let version = json["version"].as_str().ok_or("manifeste sans version")?;
    let (Some(remote), Some(installed)) = (Version::parse(version), Version::parse(current)) else {
        return Err(format!("version illisible : {version} ou {current}"));
    };
    let entry = &json["platforms"][APK_PLATFORM];
    Ok(match (entry["url"].as_str(), entry["signature"].as_str()) {
        (Some(url), Some(signature)) if remote > installed => Some(ApkUpdate {
            version: version.to_owned(),
            url: url.to_owned(),
            signature: signature.to_owned(),
        }),
        _ => None,
    })
}

/// Vérifie l'APK comme le plugin updater : signature minisign du fichier, puis
/// version du commentaire de confiance (couvert par la signature) égale à celle annoncée.
#[cfg(any(test, target_os = "android"))]
fn verify_apk(data: &[u8], signature: &str, pubkey: &str, version: &str) -> Result<(), String> {
    use base64::Engine;
    let decode = |text: &str| {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(text.trim())
            .map_err(|e| e.to_string())?;
        String::from_utf8(bytes).map_err(|e| e.to_string())
    };
    let key = minisign_verify::PublicKey::decode(&decode(pubkey)?).map_err(|e| e.to_string())?;
    let signature =
        minisign_verify::Signature::decode(&decode(signature)?).map_err(|e| e.to_string())?;
    key.verify(data, &signature, true)
        .map_err(|e| format!("signature de l'APK invalide : {e}"))?;
    let signed = signature
        .trusted_comment()
        .split('\t')
        .find_map(|field| field.strip_prefix("version:"));
    if signed.map(|v| v.trim_start_matches('v')) == Some(version.trim_start_matches('v')) {
        Ok(())
    } else {
        Err(format!("l'APK n'est pas signé pour la version {version}"))
    }
}

#[cfg(target_os = "android")]
fn updates_dir<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    // Seul ce dossier est partagé avec l'installeur (FileProvider du module Kotlin).
    Ok(app
        .path()
        .app_cache_dir()
        .map_err(|e| e.to_string())?
        .join("updates"))
}

/// Appel bloquant au module Kotlin, hors du runtime async.
#[cfg(target_os = "android")]
async fn apk_installer<R: Runtime>(
    app: &AppHandle<R>,
    call: impl FnOnce(&tauri_plugin_apk_installer::ApkInstaller<R>) -> Result<(), String>
        + Send
        + 'static,
) -> Result<(), String> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        call(&app.state::<tauri_plugin_apk_installer::ApkInstaller<R>>())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(target_os = "android")]
async fn check_apk<R: Runtime>(
    app: &AppHandle<R>,
    channel: &str,
) -> Result<Option<ApkUpdate>, String> {
    let url = channel_endpoint(channel)?.to_string();
    let path = updates_dir(app)?.join(format!("{channel}.json"));
    let target = path.clone();
    apk_installer(app, move |installer| installer.download(&url, &target)).await?;
    let manifest = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    apk_update(&manifest, &app.package_info().version.to_string())
}

#[cfg(target_os = "android")]
async fn check_inner<R: Runtime>(
    webview: &Webview<R>,
    channel: &str,
) -> Result<serde_json::Value, String> {
    let app = webview.app_handle();
    let found = if channel == "preview" {
        let (preview, stable) = tokio::join!(check_apk(app, channel), check_apk(app, "stable"));
        newest(preview, stable, |update| Version::parse(&update.version))
    } else {
        check_apk(app, channel).await
    }?;
    let version = found.as_ref().map(|update| update.version.clone());
    let rid = found.map(|update| webview.resources_table().add(update));
    Ok(serde_json::json!({
        "rid": rid,
        "currentVersion": app.package_info().version.to_string(),
        "version": version,
        "date": null,
        "body": null,
        "rawJson": null,
    }))
}

/// Télécharge et vérifie l'APK, puis ouvre l'installeur d'Android. Rend la main
/// dès l'installeur affiché : Android remplace ensuite l'application.
#[cfg(target_os = "android")]
async fn install_inner<R: Runtime>(webview: &Webview<R>, rid: u32) -> Result<(), String> {
    let update = webview
        .resources_table()
        .get::<ApkUpdate>(rid)
        .map_err(|e| e.to_string())?;
    let pubkey = option_env!("PEERVOX_UPDATE_PUBKEY")
        .filter(|key| !key.is_empty())
        .ok_or("clé publique de mise à jour absente de ce build")?;
    let app = webview.app_handle();
    let apk = updates_dir(app)?.join("PeerVox.apk");
    let (url, target) = (update.url.clone(), apk.clone());
    apk_installer(app, move |installer| installer.download(&url, &target)).await?;
    let data = fs::read(&apk).map_err(|e| e.to_string())?;
    if let Err(error) = verify_apk(&data, &update.signature, pubkey, &update.version) {
        let _ = fs::remove_file(&apk);
        return Err(error);
    }
    apk_installer(app, move |installer| installer.install(&apk)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"{"version":"1.0.0-rc.55","platforms":{
        "android-aarch64":{"url":"https://example.test/PeerVox.apk","signature":"c2ln"}}}"#;

    #[test]
    fn apk_propose_seulement_plus_recent() {
        let update = apk_update(MANIFEST, "1.0.0-rc.54").unwrap().unwrap();
        assert_eq!(update.version, "1.0.0-rc.55");
        assert_eq!(update.url, "https://example.test/PeerVox.apk");
        assert_eq!(update.signature, "c2ln");
        assert_eq!(apk_update(MANIFEST, "1.0.0-rc.55"), Ok(None));
        assert_eq!(apk_update(MANIFEST, "1.0.0"), Ok(None));
        // Manifeste d'avant le support Android : rien à proposer.
        assert_eq!(
            apk_update(r#"{"version":"1.0.0","platforms":{}}"#, "1.0.0-rc.54"),
            Ok(None)
        );
        assert!(apk_update("{}", "1.0.0-rc.54").is_err());
    }

    // Clé jetable générée pour ce test (clé privée détruite) ; fichier signé
    // avec `tauri signer sign --app-version 1.2.3`.
    const TEST_PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEIwMTZGRjZERjI3ODU0QjAKUldTd1ZIanliZjhXc0psOHBTT3dBekhRcEZiZlRmT2NaS1prRk5PQjhFd0gwVXpZMW9VQzNkZjUK";
    const TEST_SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTd1ZIanliZjhXc0pFWVgrQUZRRU13WEswZkVsekRtNDl4bDVnOUZxVW83cll4YU1JWGE4bUF5akN0Y0VkS3hXcGpuYXYzTktkSFExdkgzZEEyWXZEdmhRRnc4VTg1RHdZPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4NzE4MzUyCWZpbGU6ZGF0YS5iaW4JdmVyc2lvbjoxLjIuMwpRcUt1bGZJY2lUWTBtb0RWd3ZORHloeDVlem81Wnp2RnltazF0aW82U3JFRlVOaW8rUDA5TFE0YXhhZEd4MUllWVNwdjZPTjZDTUlVblBYdUxidkVCQT09Cg==";

    #[test]
    fn apk_verifie_signature_et_version_signee() {
        let data = b"apk de test";
        assert_eq!(
            verify_apk(data, TEST_SIGNATURE, TEST_PUBKEY, "1.2.3"),
            Ok(())
        );
        assert_eq!(
            verify_apk(data, TEST_SIGNATURE, TEST_PUBKEY, "v1.2.3"),
            Ok(())
        );
        // Fichier modifié, ou signature d'une autre version rejouée.
        assert!(verify_apk(b"apk modifie", TEST_SIGNATURE, TEST_PUBKEY, "1.2.3").is_err());
        assert!(verify_apk(data, TEST_SIGNATURE, TEST_PUBKEY, "1.2.4").is_err());
        assert!(verify_apk(data, "pas du base64", TEST_PUBKEY, "1.2.3").is_err());
    }

    #[test]
    fn canal_valide_ou_refuse() {
        assert_eq!(parse_channel("stable"), Ok("stable"));
        assert_eq!(parse_channel(" preview\n"), Ok("preview"));
        assert!(parse_channel("nightly").is_err());
        assert!(parse_channel("").is_err());
    }

    #[test]
    fn une_rc_suit_les_preversions_par_defaut() {
        assert_eq!(default_channel("1.0.0-rc.45"), "preview");
        assert_eq!(default_channel("1.0.0"), "stable");
    }

    #[test]
    fn preview_propose_la_plus_recente_des_deux() {
        let pick = |a: Result<Option<&'static str>, String>, b| newest(a, b, |v| Version::parse(v));
        let rc = || Ok(Some("1.0.0-rc.46"));
        assert_eq!(pick(rc(), Ok(Some("1.0.0"))), Ok(Some("1.0.0")));
        assert_eq!(pick(rc(), Ok(Some("0.9.0"))), Ok(Some("1.0.0-rc.46")));
        assert_eq!(pick(rc(), Err("404".into())), Ok(Some("1.0.0-rc.46")));
        assert_eq!(
            pick(Err("404".into()), Ok(Some("1.0.0"))),
            Ok(Some("1.0.0"))
        );
        assert_eq!(pick(Ok(None), Err("404".into())), Ok(None));
        assert_eq!(pick(Err("réseau".into()), Ok(None)), Err("réseau".into()));
    }

    #[test]
    fn endpoints_pointent_sur_les_manifestes_du_canal() {
        assert!(channel_endpoint("stable")
            .unwrap()
            .path()
            .ends_with("/latest.json"));
        assert!(channel_endpoint("preview")
            .unwrap()
            .path()
            .ends_with("/latest-preview.json"));
        assert!(channel_endpoint("nightly").is_err());
    }

    #[test]
    fn progression_regroupee_par_pourcent_sans_perte() {
        let mut progress = Progress::default();
        let total = 1_000_000u64;
        let emitted: Vec<usize> = (0..250)
            .filter_map(|_| progress.add(4_000, Some(total)))
            .collect();
        assert_eq!(emitted.len(), 100);
        assert_eq!(emitted.iter().sum::<usize>() as u64, total);
        // Sans taille connue : un événement par Mio.
        let mut progress = Progress::default();
        let emitted = (0..1024).filter_map(|_| progress.add(4096, None)).count();
        assert_eq!(emitted, 4);
    }

    #[test]
    fn evenement_serialise_en_tag_data() {
        let json = serde_json::to_value(DownloadEvent::Progress {
            chunk: 10,
            total: Some(100),
        })
        .unwrap();
        assert_eq!(json["event"], "Progress");
        assert_eq!(json["data"]["chunk"], 10);
        assert_eq!(
            serde_json::to_value(DownloadEvent::Finished).unwrap()["event"],
            "Finished"
        );
    }
}
