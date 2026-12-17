use crate::error::TransportError;
use bs_protocol::{
    ApiErrorBody, AuthResponse, CreateMessageRequest, LoginRequest, MessageWithUser,
    RegisterRequest, Secret,
};
use reqwest::{header, redirect::Policy, Client, Response, StatusCode};
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;
use url::Url;
#[derive(Clone)]
pub struct HttpClient {
    client: Client,
    base: Url,
    token: Option<Secret<String>>,
}
impl HttpClient {
    pub fn new(base_url: &str, user_agent: &str) -> Result<Self, TransportError> {
        let mut base = Url::parse(base_url).map_err(|e| TransportError::Decode(e.to_string()))?;
        let local = matches!(base.host_str(), Some("localhost" | "127.0.0.1" | "::1"));
        if base.scheme() != "https" && !(base.scheme() == "http" && local) {
            return Err(TransportError::Decode("HTTPS requis hors localhost".into()));
        }
        if !base.path().ends_with('/') {
            let p = format!("{}/", base.path());
            base.set_path(&p)
        }
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent(user_agent)
            .redirect(Policy::custom(|attempt| {
                let old = attempt.previous().last();
                let downgrade =
                    old.is_some_and(|u| u.scheme() == "https") && attempt.url().scheme() != "https";
                let too_many = attempt.previous().len() >= 3;
                if downgrade || too_many {
                    attempt.stop()
                } else {
                    attempt.follow()
                }
            }))
            .build()
            .map_err(|e| TransportError::Network(e.to_string()))?;
        Ok(Self {
            client,
            base,
            token: None,
        })
    }
    pub fn with_token(&self, token: Secret<String>) -> Self {
        let mut n = self.clone();
        n.token = Some(token);
        n
    }
    async fn json<T: Serialize>(&self, path: &str, body: &T) -> Result<Value, TransportError> {
        let u = self
            .base
            .join(path)
            .map_err(|e| TransportError::Decode(e.to_string()))?;
        let mut q = self.client.post(u).json(body);
        if let Some(t) = &self.token {
            q = q.bearer_auth(t.expose())
        }
        let r = q.send().await.map_err(map_reqwest)?;
        read_response(r).await
    }
    pub async fn login(&self, req: &LoginRequest) -> Result<AuthResponse, TransportError> {
        serde_json::from_value(self.json("api/auth/login", req).await?)
            .map_err(|e| TransportError::Decode(e.to_string()))
    }
    pub async fn register(&self, req: &RegisterRequest) -> Result<AuthResponse, TransportError> {
        serde_json::from_value(self.json("api/auth/register", req).await?)
            .map_err(|e| TransportError::Decode(e.to_string()))
    }
    /// `GET /api/channels/:id/messages?before=&limit=` — page triée du plus
    /// ancien au plus récent (docs/systems/api.md, « Message history paging »).
    /// Sans `before` : les `limit` messages les plus récents (défaut serveur 50, borné 1-100).
    pub async fn list_messages(
        &self,
        channel_id: &str,
        before: Option<&str>,
        limit: Option<u32>,
    ) -> Result<Vec<MessageWithUser>, TransportError> {
        let mut u = self
            .base
            .join(&format!("api/channels/{channel_id}/messages"))
            .map_err(|e| TransportError::Decode(e.to_string()))?;
        if before.is_some() || limit.is_some() {
            let mut q = u.query_pairs_mut();
            if let Some(b) = before {
                q.append_pair("before", b);
            }
            if let Some(l) = limit {
                q.append_pair("limit", &l.to_string());
            }
        }
        let mut q = self.client.get(u);
        if let Some(t) = &self.token {
            q = q.bearer_auth(t.expose())
        }
        let r = q.send().await.map_err(map_reqwest)?;
        serde_json::from_value(read_response(r).await?)
            .map_err(|e| TransportError::Decode(e.to_string()))
    }
    /// `POST /api/channels/:id/messages` `{content}` → 201 `MessageWithUser`.
    /// Pas de nouvelle tentative automatique : le serveur n'offre pas de clé
    /// d'idempotence, un retry pourrait dupliquer le message.
    pub async fn send_message(
        &self,
        channel_id: &str,
        content: &str,
    ) -> Result<MessageWithUser, TransportError> {
        let body = CreateMessageRequest {
            content: content.to_owned(),
        };
        serde_json::from_value(
            self.json(&format!("api/channels/{channel_id}/messages"), &body)
                .await?,
        )
        .map_err(|e| TransportError::Decode(e.to_string()))
    }
    pub async fn instance_info(&self) -> Result<Value, TransportError> {
        let u = self
            .base
            .join("api/instance/info")
            .map_err(|e| TransportError::Decode(e.to_string()))?;
        let mut q = self.client.get(u);
        if let Some(t) = &self.token {
            q = q.bearer_auth(t.expose())
        }
        let r = q.send().await.map_err(map_reqwest)?;
        read_response(r).await
    }
}
fn map_reqwest(e: reqwest::Error) -> TransportError {
    if e.is_timeout() {
        TransportError::Timeout
    } else {
        TransportError::Network("requête HTTP échouée".into())
    }
}
async fn read_response(r: Response) -> Result<Value, TransportError> {
    let status = r.status();
    let retry_header = r
        .headers()
        .get(header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    let bytes = r.bytes().await.map_err(map_reqwest)?;
    if status == StatusCode::TOO_MANY_REQUESTS {
        let retry = serde_json::from_slice::<ApiErrorBody>(&bytes)
            .ok()
            .and_then(|b| b.retry_after)
            .or(retry_header)
            .unwrap_or(60);
        return Err(TransportError::RateLimited { retry_after: retry });
    }
    if status.is_client_error() || status.is_server_error() {
        if let Ok(b) = serde_json::from_slice::<ApiErrorBody>(&bytes) {
            return Err(TransportError::Api {
                status: status.as_u16(),
                code: b.known_code(),
                message: b.error,
                details: b.details,
            });
        }
        return Err(TransportError::Api {
            status: status.as_u16(),
            code: None,
            message: status
                .canonical_reason()
                .unwrap_or("réponse HTTP en erreur")
                .into(),
            details: None,
        });
    }
    serde_json::from_slice(&bytes).map_err(|e| TransportError::Decode(e.to_string()))
}
#[cfg(test)]
mod tests {
    use super::*;
    use bs_protocol::{LoginRequest, Secret};
    use wiremock::{
        matchers::{header, method, path},
        Mock, MockServer, ResponseTemplate,
    };
    fn req() -> LoginRequest {
        LoginRequest {
            username: "u".into(),
            password: Secret::new("p".into()),
        }
    }
    #[tokio::test]
    async fn login_ok() {
        let s = MockServer::start().await;
        Mock::given(method("POST")).and(path("/api/auth/login")).respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"token":"t","user":{"id":"1","username":"u","status":"offline"}}))).mount(&s).await;
        assert!(HttpClient::new(&s.uri(), "test")
            .unwrap()
            .login(&req())
            .await
            .is_ok())
    }
    #[tokio::test]
    async fn unauthorized_maps_api() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(401)
                    .set_body_json(serde_json::json!({"error":"bad","code":"invalid_credentials"})),
            )
            .mount(&s)
            .await;
        assert!(matches!(
            HttpClient::new(&s.uri(), "t").unwrap().login(&req()).await,
            Err(TransportError::Api { .. })
        ))
    }
    #[tokio::test]
    async fn rate_body() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(429)
                    .set_body_json(serde_json::json!({"error":"slow","retryAfter":5})),
            )
            .mount(&s)
            .await;
        assert!(matches!(
            HttpClient::new(&s.uri(), "t").unwrap().login(&req()).await,
            Err(TransportError::RateLimited { retry_after: 5 })
        ))
    }
    #[tokio::test]
    async fn bearer_header() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(header("authorization", "Bearer tok"))
            .and(path("/api/instance/info"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
            .mount(&s)
            .await;
        assert!(HttpClient::new(&s.uri(), "t")
            .unwrap()
            .with_token(Secret::new("tok".into()))
            .instance_info()
            .await
            .is_ok())
    }
    fn msg(id: &str, content: &str) -> serde_json::Value {
        serde_json::json!({"id":id,"channelId":"10","userId":"7","content":content,"createdAt":1,
            "user":{"id":"7","username":"u","status":"online"}})
    }
    #[tokio::test]
    async fn list_messages_sends_cursor_limit_and_bearer() {
        use wiremock::matchers::query_param;
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/channels/10/messages"))
            .and(query_param("before", "99"))
            .and(query_param("limit", "20"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!([msg("5", "a"), msg("6", "b")])),
            )
            .expect(1)
            .mount(&s)
            .await;
        let c = HttpClient::new(&s.uri(), "t")
            .unwrap()
            .with_token(Secret::new("tok".into()));
        let v = c.list_messages("10", Some("99"), Some(20)).await.unwrap();
        assert_eq!(
            v.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            ["5", "6"]
        );
    }
    #[tokio::test]
    async fn list_messages_latest_has_no_query() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/channels/10/messages"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
            .mount(&s)
            .await;
        let c = HttpClient::new(&s.uri(), "t").unwrap();
        assert!(c.list_messages("10", None, None).await.unwrap().is_empty());
        let reqs = s.received_requests().await.unwrap();
        assert_eq!(reqs[0].url.query(), None);
    }
    #[tokio::test]
    async fn send_message_posts_content_and_reads_201() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/channels/10/messages"))
            .and(header("authorization", "Bearer tok"))
            .and(body_json(serde_json::json!({"content":"salut"})))
            .respond_with(ResponseTemplate::new(201).set_body_json(msg("8", "salut")))
            .expect(1)
            .mount(&s)
            .await;
        let c = HttpClient::new(&s.uri(), "t")
            .unwrap()
            .with_token(Secret::new("tok".into()));
        assert_eq!(c.send_message("10", "salut").await.unwrap().id, "8");
    }
    #[tokio::test]
    async fn send_message_maps_403_and_429() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(403).set_body_json(
                serde_json::json!({"error":"x","code":"forbidden","statusCode":403}),
            ))
            .up_to_n_times(1)
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "4"))
            .mount(&s)
            .await;
        let c = HttpClient::new(&s.uri(), "t").unwrap();
        assert!(matches!(
            c.send_message("10", "a").await,
            Err(TransportError::Api { status: 403, .. })
        ));
        assert!(matches!(
            c.send_message("10", "a").await,
            Err(TransportError::RateLimited { retry_after: 4 })
        ));
    }
}
