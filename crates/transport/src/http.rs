use crate::error::TransportError;
use bs_protocol::{ApiErrorBody, AuthResponse, LoginRequest, RegisterRequest, Secret};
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
}
