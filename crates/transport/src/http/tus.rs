//! Téléversement resumable (protocole tus 1.0.0, extension *creation*) sur `/api/files`
//! et service des fichiers (`GET /api/uploads/:filename`). Sources : `docs/systems/uploads.md`
//! §1 et §6 ; `packages/server/src/routes/{files,uploads}.ts`.
//!
//! Le serveur parle tus : création `POST /api/files/`, reprise `HEAD` (offset), envoi `PATCH`
//! (`Upload-Offset`), abandon `DELETE`. Il n'existe pas de `GET /api/files/:id` ni de
//! `POST /api/files/:id` : « statut » = `HEAD`, « reprendre » = `PATCH` à l'offset du `HEAD`.
use super::{is_transient, map_reqwest, read_response, HttpClient};
use crate::error::TransportError;
use base64::{engine::general_purpose::STANDARD, Engine};
use bs_protocol::AttachmentWire;
use reqwest::{header, Response};
use std::{path::Path, time::Duration};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use url::Url;

const TUS_VERSION: &str = "1.0.0";
const OFFSET_CONTENT_TYPE: &str = "application/offset+octet-stream";

/// Session de téléversement : l'URL absolue renvoyée par `POST /api/files/` (le serveur
/// envoie un chemin relatif, résolu contre l'instance, jamais contre un autre hôte).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TusUpload {
    url: Url,
}

impl TusUpload {
    /// À conserver pour reprendre après un redémarrage (expire après 24 h côté serveur).
    pub fn location(&self) -> &str {
        self.url.as_str()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct UploadOptions {
    /// Taille d'un `PATCH`.
    pub chunk_size: usize,
    /// Erreurs transitoires consécutives tolérées avant d'abandonner.
    pub max_retries: u32,
    /// Délai avant la 1re reprise ; doublé ensuite.
    pub base_delay: Duration,
}

impl Default for UploadOptions {
    fn default() -> Self {
        Self {
            chunk_size: 1024 * 1024,
            max_retries: 3,
            base_delay: Duration::from_millis(500),
        }
    }
}

/// Résultat d'un `PATCH` : nouvel offset, et l'attachment si c'était le dernier morceau.
#[derive(Debug)]
pub struct TusPatch {
    pub offset: u64,
    pub attachment: Option<AttachmentWire>,
}

/// Erreur HTTP -> `TransportError`, y compris pour les corps texte de la bibliothèque tus.
async fn ensure_success(r: Response) -> Result<Response, TransportError> {
    let status = r.status();
    if status.is_success() {
        return Ok(r);
    }
    match read_response(r).await {
        Err(e) => Err(e),
        Ok(_) => Err(TransportError::Api {
            status: status.as_u16(),
            code: None,
            message: status
                .canonical_reason()
                .unwrap_or("réponse inattendue")
                .into(),
            details: None,
        }),
    }
}

fn offset_header(r: &Response) -> Result<u64, TransportError> {
    r.headers()
        .get("upload-offset")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| TransportError::Decode("en-tête Upload-Offset absent ou invalide".into()))
}

impl HttpClient {
    fn tus_request(&self, method: reqwest::Method, url: Url) -> reqwest::RequestBuilder {
        let mut q = self
            .client
            .request(method, url)
            .header("Tus-Resumable", TUS_VERSION);
        if let Some(t) = &self.token {
            q = q.bearer_auth(t.expose());
        }
        q
    }

    /// Ne suit que des URL de l'instance : le jeton Bearer ne doit jamais partir ailleurs.
    fn tus_resolve(&self, location: &str) -> Result<TusUpload, TransportError> {
        let url = self
            .base
            .join(location)
            .map_err(|e| TransportError::Decode(e.to_string()))?;
        if url.origin() != self.base.origin() {
            return Err(TransportError::Decode(
                "Location hors de l'instance : refusée".into(),
            ));
        }
        Ok(TusUpload { url })
    }

    /// Reconstruit une session à partir d'un `TusUpload::location()` conservé.
    pub fn tus_from_location(&self, location: &str) -> Result<TusUpload, TransportError> {
        self.tus_resolve(location)
    }

    /// `POST /api/files/` : crée la session. `filename` est le nom d'origine (métadonnée
    /// `filename`, base64) ; 413 si le fichier dépasse la limite de l'instance, 429 si plus
    /// de 30 créations par minute.
    pub async fn tus_create(&self, size: u64, filename: &str) -> Result<TusUpload, TransportError> {
        let url = self.url("api/files/")?;
        let meta = format!("filename {}", STANDARD.encode(filename));
        let r = self
            .tus_request(reqwest::Method::POST, url)
            .header("Upload-Length", size.to_string())
            .header("Upload-Metadata", meta)
            .send()
            .await
            .map_err(map_reqwest)?;
        let r = ensure_success(r).await?;
        let loc = r
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| TransportError::Decode("en-tête Location absent".into()))?
            .to_owned();
        self.tus_resolve(&loc)
    }

    /// `HEAD` : octets déjà reçus par le serveur (« statut » de la session).
    pub async fn tus_offset(&self, up: &TusUpload) -> Result<u64, TransportError> {
        let r = self
            .tus_request(reqwest::Method::HEAD, up.url.clone())
            .send()
            .await
            .map_err(map_reqwest)?;
        offset_header(&ensure_success(r).await?)
    }

    /// `PATCH` : ajoute `chunk` à `offset`. Le dernier morceau répond 200 avec l'`Attachment`.
    pub async fn tus_patch(
        &self,
        up: &TusUpload,
        offset: u64,
        chunk: Vec<u8>,
    ) -> Result<TusPatch, TransportError> {
        let r = self
            .tus_request(reqwest::Method::PATCH, up.url.clone())
            .header(header::CONTENT_TYPE, OFFSET_CONTENT_TYPE)
            .header("Upload-Offset", offset.to_string())
            .body(chunk)
            .send()
            .await
            .map_err(map_reqwest)?;
        let r = ensure_success(r).await?;
        let new_offset = offset_header(&r);
        let bytes = r.bytes().await.map_err(map_reqwest)?;
        if bytes.is_empty() {
            return Ok(TusPatch {
                offset: new_offset?,
                attachment: None,
            });
        }
        let att: AttachmentWire =
            serde_json::from_slice(&bytes).map_err(|e| TransportError::Decode(e.to_string()))?;
        Ok(TusPatch {
            offset: new_offset.unwrap_or(att.size),
            attachment: Some(att),
        })
    }

    /// `DELETE` : abandonne la session et supprime les octets reçus.
    pub async fn tus_abort(&self, up: &TusUpload) -> Result<(), TransportError> {
        let r = self
            .tus_request(reqwest::Method::DELETE, up.url.clone())
            .send()
            .await
            .map_err(map_reqwest)?;
        ensure_success(r).await.map(|_| ())
    }

    /// Téléverse un fichier, ou reprend `existing` (offset relu par `HEAD`). Les erreurs
    /// transitoires (réseau, 502-504) et les conflits d'offset (409) relisent l'offset puis
    /// continuent, `opts.max_retries` fois de suite au plus. `progress(envoyés, total)`.
    ///
    /// Limite : si la connexion tombe après le dernier `PATCH` accepté, le serveur a
    /// l'attachment mais le client n'en reçoit pas l'identifiant (il n'est renvoyé qu'une
    /// fois) : l'erreur le signale et il faut renvoyer le fichier.
    pub async fn upload_file(
        &self,
        path: &Path,
        filename: &str,
        existing: Option<TusUpload>,
        opts: &UploadOptions,
        mut progress: impl FnMut(u64, u64),
    ) -> Result<AttachmentWire, TransportError> {
        let mut file = tokio::fs::File::open(path)
            .await
            .map_err(|e| TransportError::Decode(format!("fichier illisible : {e}")))?;
        let size = file
            .metadata()
            .await
            .map_err(|e| TransportError::Decode(e.to_string()))?
            .len();
        if size == 0 {
            return Err(TransportError::Decode("fichier vide".into()));
        }
        let chunk_size = opts.chunk_size.max(1);
        let (up, mut offset) = match existing {
            Some(up) => {
                let o = self.tus_offset(&up).await?;
                (up, o)
            }
            None => (self.tus_create(size, filename).await?, 0),
        };
        let mut failures = 0u32;
        while offset < size {
            file.seek(std::io::SeekFrom::Start(offset))
                .await
                .map_err(|e| TransportError::Decode(e.to_string()))?;
            let len = chunk_size.min((size - offset) as usize);
            let mut buf = vec![0u8; len];
            file.read_exact(&mut buf)
                .await
                .map_err(|e| TransportError::Decode(format!("lecture : {e}")))?;
            match self.tus_patch(&up, offset, buf).await {
                Ok(p) => {
                    failures = 0;
                    offset = p.offset;
                    progress(offset, size);
                    if let Some(a) = p.attachment {
                        return Ok(a);
                    }
                }
                Err(e)
                    if (is_transient(&e)
                        || matches!(e, TransportError::Api { status: 409, .. }))
                        && failures < opts.max_retries =>
                {
                    tokio::time::sleep(opts.base_delay * 2u32.pow(failures)).await;
                    failures += 1;
                    // Le serveur fait foi pour l'offset ; un `HEAD` qui échoue compte aussi.
                    match self.tus_offset(&up).await {
                        Ok(o) => offset = o,
                        Err(e2) if is_transient(&e2) && failures < opts.max_retries => {}
                        Err(e2) => return Err(e2),
                    }
                }
                Err(e) => return Err(e),
            }
        }
        Err(TransportError::Decode(
            "téléversement terminé mais attachment non reçu : renvoyer le fichier".into(),
        ))
    }

    /// `GET /api/uploads/:filename` (route publique : le jeton n'est pas envoyé). Refuse
    /// au-delà de `max_bytes` (en-tête `Content-Length` ou octets reçus).
    pub async fn fetch_upload(
        &self,
        filename: &str,
        max_bytes: u64,
    ) -> Result<Vec<u8>, TransportError> {
        let url = self.url_segments(&["api", "uploads", filename])?;
        let mut r = ensure_success(self.client.get(url).send().await.map_err(map_reqwest)?).await?;
        let too_big = || TransportError::Decode("fichier trop volumineux".into());
        if r.content_length().is_some_and(|n| n > max_bytes) {
            return Err(too_big());
        }
        let mut out = Vec::new();
        while let Some(c) = r.chunk().await.map_err(map_reqwest)? {
            if (out.len() + c.len()) as u64 > max_bytes {
                return Err(too_big());
            }
            out.extend_from_slice(&c);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::RetryPolicy;
    use bs_protocol::Secret;
    use wiremock::{
        matchers::{body_bytes, header, method, path},
        Mock, MockServer, ResponseTemplate,
    };

    fn client(s: &MockServer) -> HttpClient {
        HttpClient::new(&s.uri(), "t")
            .unwrap()
            .with_token(Secret::new("tok".into()))
            .with_retry(RetryPolicy {
                max_retries: 0,
                base_delay: Duration::ZERO,
            })
    }
    fn fast(chunk: usize) -> UploadOptions {
        UploadOptions {
            chunk_size: chunk,
            max_retries: 3,
            base_delay: Duration::ZERO,
        }
    }
    fn att_json() -> serde_json::Value {
        serde_json::json!({"id":"9","messageId":"","filename":"9.txt","originalName":"é.txt","mimetype":"text/plain","size":8,"createdAt":1})
    }
    /// Fichier temporaire de 8 octets « 01234567 ».
    fn tmp(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("bs-tus-{}-{name}", std::process::id()));
        std::fs::write(&p, b"01234567").unwrap();
        p
    }
    fn patch_ok(offset: u64) -> ResponseTemplate {
        ResponseTemplate::new(204).insert_header("Upload-Offset", offset.to_string())
    }

    #[tokio::test]
    async fn create_sends_tus_headers_and_resolves_relative_location() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/files/"))
            .and(header("tus-resumable", "1.0.0"))
            .and(header("upload-length", "8"))
            .and(header(
                "upload-metadata",
                format!("filename {}", STANDARD.encode("é.txt")).as_str(),
            ))
            .and(header("authorization", "Bearer tok"))
            .respond_with(ResponseTemplate::new(201).insert_header("Location", "/api/files/abc"))
            .expect(1)
            .mount(&s)
            .await;
        let up = client(&s).tus_create(8, "é.txt").await.unwrap();
        assert_eq!(up.location(), format!("{}/api/files/abc", s.uri()));
    }

    #[tokio::test]
    async fn create_refuses_a_location_on_another_host() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/files/"))
            .respond_with(
                ResponseTemplate::new(201)
                    .insert_header("Location", "https://evil.example/api/files/abc"),
            )
            .expect(1)
            .mount(&s)
            .await;
        assert!(matches!(
            client(&s).tus_create(8, "a").await,
            Err(TransportError::Decode(_))
        ));
        assert!(client(&s)
            .tus_from_location("http://evil.example/x")
            .is_err());
    }

    #[tokio::test]
    async fn create_maps_413_and_429_without_retry() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/files/"))
            .respond_with(ResponseTemplate::new(413).set_body_string("File too large"))
            .up_to_n_times(1)
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/files/"))
            .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "20"))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        assert!(matches!(
            c.tus_create(8, "a").await,
            Err(TransportError::Api { status: 413, .. })
        ));
        assert!(matches!(
            c.tus_create(8, "a").await,
            Err(TransportError::RateLimited { retry_after: 20 })
        ));
    }

    #[tokio::test]
    async fn head_returns_offset_and_requires_header() {
        let s = MockServer::start().await;
        Mock::given(method("HEAD"))
            .and(path("/api/files/abc"))
            .and(header("tus-resumable", "1.0.0"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("Upload-Offset", "4")
                    .insert_header("Upload-Length", "8"),
            )
            .up_to_n_times(1)
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("HEAD"))
            .and(path("/api/files/abc"))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        let up = c.tus_from_location("/api/files/abc").unwrap();
        assert_eq!(c.tus_offset(&up).await.unwrap(), 4);
        assert!(matches!(
            c.tus_offset(&up).await,
            Err(TransportError::Decode(_))
        ));
    }

    #[tokio::test]
    async fn head_404_and_403_are_api_errors() {
        let s = MockServer::start().await;
        Mock::given(method("HEAD"))
            .and(path("/api/files/gone"))
            .respond_with(ResponseTemplate::new(404))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("HEAD"))
            .and(path("/api/files/other"))
            .respond_with(ResponseTemplate::new(403))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        for (id, st) in [("gone", 404u16), ("other", 403)] {
            let up = c.tus_from_location(&format!("/api/files/{id}")).unwrap();
            assert!(
                matches!(c.tus_offset(&up).await, Err(TransportError::Api { status, .. }) if status == st)
            );
        }
    }

    #[tokio::test]
    async fn patch_intermediate_and_final() {
        let s = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path("/api/files/abc"))
            .and(header("upload-offset", "0"))
            .and(header("content-type", "application/offset+octet-stream"))
            .and(header("tus-resumable", "1.0.0"))
            .and(body_bytes(b"0123".to_vec()))
            .respond_with(patch_ok(4))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("PATCH"))
            .and(path("/api/files/abc"))
            .and(header("upload-offset", "4"))
            .and(body_bytes(b"4567".to_vec()))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("Upload-Offset", "8")
                    .set_body_json(att_json()),
            )
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        let up = c.tus_from_location("/api/files/abc").unwrap();
        let p = c.tus_patch(&up, 0, b"0123".to_vec()).await.unwrap();
        assert_eq!((p.offset, p.attachment.is_none()), (4, true));
        let p = c.tus_patch(&up, 4, b"4567".to_vec()).await.unwrap();
        assert_eq!((p.offset, p.attachment.unwrap().id), (8, "9".to_string()));
    }

    #[tokio::test]
    async fn abort_deletes_session() {
        let s = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/api/files/abc"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        c.tus_abort(&c.tus_from_location("/api/files/abc").unwrap())
            .await
            .unwrap();
    }

    async fn mount_create(s: &MockServer) {
        Mock::given(method("POST"))
            .and(path("/api/files/"))
            .and(header("upload-length", "8"))
            .respond_with(ResponseTemplate::new(201).insert_header("Location", "/api/files/abc"))
            .expect(1)
            .mount(s)
            .await;
    }

    #[tokio::test]
    async fn upload_file_sends_chunks_in_order_and_reports_progress() {
        let s = MockServer::start().await;
        mount_create(&s).await;
        Mock::given(method("PATCH"))
            .and(header("upload-offset", "0"))
            .and(body_bytes(b"0123".to_vec()))
            .respond_with(patch_ok(4))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("PATCH"))
            .and(header("upload-offset", "4"))
            .and(body_bytes(b"4567".to_vec()))
            .respond_with(ResponseTemplate::new(200).set_body_json(att_json()))
            .expect(1)
            .mount(&s)
            .await;
        let p = tmp("full");
        let mut seen = vec![];
        let a = client(&s)
            .upload_file(&p, "é.txt", None, &fast(4), |d, t| seen.push((d, t)))
            .await
            .unwrap();
        assert_eq!((a.id.as_str(), a.filename.as_str()), ("9", "9.txt"));
        assert_eq!(seen, [(4, 8), (8, 8)]);
        let _ = std::fs::remove_file(p);
    }

    #[tokio::test]
    async fn upload_file_resumes_existing_session_from_head_offset() {
        let s = MockServer::start().await;
        Mock::given(method("HEAD"))
            .and(path("/api/files/abc"))
            .respond_with(ResponseTemplate::new(200).insert_header("Upload-Offset", "4"))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("PATCH"))
            .and(header("upload-offset", "4"))
            .and(body_bytes(b"4567".to_vec()))
            .respond_with(ResponseTemplate::new(200).set_body_json(att_json()))
            .expect(1)
            .mount(&s)
            .await;
        // aucun POST : la session existe déjà
        let c = client(&s);
        let up = c.tus_from_location("/api/files/abc").unwrap();
        let p = tmp("resume");
        let a = c
            .upload_file(&p, "é.txt", Some(up), &fast(4), |_, _| {})
            .await
            .unwrap();
        assert_eq!(a.id, "9");
        let reqs = s.received_requests().await.unwrap();
        assert!(reqs.iter().all(|r| r.method.as_str() != "POST"));
        let _ = std::fs::remove_file(p);
    }

    #[tokio::test]
    async fn upload_file_recovers_from_network_failure_via_head() {
        let s = MockServer::start().await;
        mount_create(&s).await;
        // 1er PATCH : 503 ; le serveur n'a rien reçu (offset 0) ; le 2e passe
        Mock::given(method("PATCH"))
            .and(header("upload-offset", "0"))
            .respond_with(ResponseTemplate::new(503))
            .up_to_n_times(1)
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("HEAD"))
            .and(path("/api/files/abc"))
            .respond_with(ResponseTemplate::new(200).insert_header("Upload-Offset", "0"))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("PATCH"))
            .and(header("upload-offset", "0"))
            .respond_with(patch_ok(4))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("PATCH"))
            .and(header("upload-offset", "4"))
            .respond_with(ResponseTemplate::new(200).set_body_json(att_json()))
            .expect(1)
            .mount(&s)
            .await;
        let p = tmp("flaky");
        let a = client(&s)
            .upload_file(&p, "a.txt", None, &fast(4), |_, _| {})
            .await
            .unwrap();
        assert_eq!(a.id, "9");
        let _ = std::fs::remove_file(p);
    }

    #[tokio::test]
    async fn upload_file_realigns_on_offset_conflict() {
        let s = MockServer::start().await;
        mount_create(&s).await;
        // le serveur a déjà 4 octets (PATCH précédent perdu côté client) : 409 puis HEAD=4
        Mock::given(method("PATCH"))
            .and(header("upload-offset", "0"))
            .respond_with(ResponseTemplate::new(409))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("HEAD"))
            .and(path("/api/files/abc"))
            .respond_with(ResponseTemplate::new(200).insert_header("Upload-Offset", "4"))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("PATCH"))
            .and(header("upload-offset", "4"))
            .and(body_bytes(b"4567".to_vec()))
            .respond_with(ResponseTemplate::new(200).set_body_json(att_json()))
            .expect(1)
            .mount(&s)
            .await;
        let p = tmp("conflict");
        assert!(client(&s)
            .upload_file(&p, "a.txt", None, &fast(4), |_, _| {})
            .await
            .is_ok());
        let _ = std::fs::remove_file(p);
    }

    #[tokio::test]
    async fn upload_file_gives_up_after_max_retries_and_stops_on_403() {
        let s = MockServer::start().await;
        mount_create(&s).await;
        Mock::given(method("PATCH"))
            .respond_with(ResponseTemplate::new(503))
            .expect(4)
            .mount(&s)
            .await; // 1 + 3 reprises
        Mock::given(method("HEAD"))
            .respond_with(ResponseTemplate::new(200).insert_header("Upload-Offset", "0"))
            .mount(&s)
            .await;
        let p = tmp("giveup");
        let e = client(&s)
            .upload_file(&p, "a", None, &fast(4), |_, _| {})
            .await;
        assert!(matches!(e, Err(TransportError::Api { status: 503, .. })));

        let s2 = MockServer::start().await;
        mount_create(&s2).await;
        Mock::given(method("PATCH"))
            .respond_with(ResponseTemplate::new(403))
            .expect(1)
            .mount(&s2)
            .await; // jamais rejoué
        let e = client(&s2)
            .upload_file(&p, "a", None, &fast(4), |_, _| {})
            .await;
        assert!(matches!(e, Err(TransportError::Api { status: 403, .. })));
        let _ = std::fs::remove_file(p);
    }

    #[tokio::test]
    async fn upload_file_rejects_empty_and_missing_files_before_any_request() {
        let s = MockServer::start().await;
        let c = client(&s);
        let empty = std::env::temp_dir().join(format!("bs-tus-{}-empty", std::process::id()));
        std::fs::write(&empty, b"").unwrap();
        assert!(matches!(
            c.upload_file(&empty, "a", None, &fast(4), |_, _| {}).await,
            Err(TransportError::Decode(_))
        ));
        assert!(c
            .upload_file(
                std::path::Path::new("/nonexistent/x"),
                "a",
                None,
                &fast(4),
                |_, _| {}
            )
            .await
            .is_err());
        assert!(s.received_requests().await.unwrap().is_empty());
        let _ = std::fs::remove_file(empty);
    }

    #[tokio::test]
    async fn fetch_upload_is_public_encodes_name_and_caps_size() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/uploads/9.txt"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(b"01234567".to_vec()))
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/uploads/nope.txt"))
            .respond_with(
                ResponseTemplate::new(404)
                    .set_body_json(serde_json::json!({"error":"x","code":"file_not_found"})),
            )
            .mount(&s)
            .await;
        let c = client(&s);
        assert_eq!(c.fetch_upload("9.txt", 100).await.unwrap(), b"01234567");
        assert!(matches!(
            c.fetch_upload("9.txt", 4).await,
            Err(TransportError::Decode(_))
        ));
        assert!(matches!(
            c.fetch_upload("nope.txt", 100).await,
            Err(TransportError::Api { status: 404, .. })
        ));
        assert!(matches!(
            c.fetch_upload("..", 100).await,
            Err(TransportError::Decode(_))
        ));
        let reqs = s.received_requests().await.unwrap();
        assert!(
            reqs.iter()
                .all(|r| !r.headers.contains_key("authorization")),
            "route publique : pas de jeton"
        );
    }
}
