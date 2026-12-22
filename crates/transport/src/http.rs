use crate::error::TransportError;
use bs_protocol::{
    AdminUserList, AdminUserQuery, ApiErrorBody, ApprovalRequest, ApprovalRequestsResponse,
    ApproveResult, AssignRoleRequest, AuthResponse, BanRequest, BanWire, ChannelSearchResponse,
    ChannelViewersResponse, ChannelWire, ChosenStatus, CreateDmMessageRequest, CreateDmRequest,
    CreateGroupDmRequest, CreateInvite, CreateMessageRequest, CreateRoleRequest, DirectoryEntry,
    DirectoryFeed, DiscoverResponse, DmChannelWire, DmMessageWire, DmSearchResponse,
    ExploreResponse, FolderInput, FriendDecision, FriendDecisionBody, FriendRequestWire,
    FriendWire, InstanceSettings, InviteCodeResponse, InviteLinkSummary, InvitePreview,
    InviteRedemption, JoinDecision, JoinDecisionBody, JoinRequestWire, JoinRequestsResponse,
    JoinSpaceRequest, LiveKitTarget, LiveKitTokenResponse, LoginRequest, MessageWithUser,
    MutualsResponse, NotificationSettingWire, NotificationSettingsResponse, OverridePutBody,
    OverridePutResponse, OverrideSyncRequest, OverrideSyncResponse, OverrideTarget, OverrideWire,
    PeeringNotification, PeeringNotificationsResponse, PeeringSubscription,
    PeeringSubscriptionsResponse, RegisterRequest, RegistryEntry, RegistryPut, RegistryResponse,
    ReinstateInvite, ReinstateResult, RequestJoinBody, ResetPasswordResponse, RoleWire,
    SearchFilters, Secret, SendFriendRequest, SendFriendResponse, SpaceInviteRequest,
    SpaceInviteResponse, SpaceLayoutItem, SpaceLayoutPut, SpaceLayoutResponse, SpaceWire,
    StatusPatch, UpdateInvite, UpdateMessageRequest, UpdateNotificationSetting, UpdateRoleRequest,
};
use reqwest::{header, redirect::Policy, Client, Response, StatusCode};
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;
use url::Url;
/// Nouvelles tentatives des lectures (GET) sur erreur transitoire : réseau, délai
/// dépassé, 502/503/504. Jamais sur 4xx ni 429 (affiché à l'utilisateur avec
/// `retry_after`). Les écritures (POST/PATCH/DELETE) ne sont jamais rejouées : sans
/// clé d'idempotence, un POST rejoué dupliquerait le message.
#[derive(Clone, Copy, Debug)]
pub struct RetryPolicy {
    pub max_retries: u32,
    /// Délai avant la 1re nouvelle tentative ; doublé ensuite.
    pub base_delay: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_retries: 2,
            base_delay: Duration::from_millis(300),
        }
    }
}

fn is_transient(e: &TransportError) -> bool {
    matches!(
        e,
        TransportError::Network(_)
            | TransportError::Timeout
            | TransportError::Api {
                status: 502..=504,
                ..
            }
    )
}

mod tus;
pub use tus::{TusUpload, UploadOptions};

#[derive(Clone)]
pub struct HttpClient {
    client: Client,
    base: Url,
    token: Option<Secret<String>>,
    retry: RetryPolicy,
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
            retry: RetryPolicy::default(),
        })
    }
    pub fn with_retry(&self, retry: RetryPolicy) -> Self {
        let mut n = self.clone();
        n.retry = retry;
        n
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
    /// GET authentifié avec nouvelles tentatives sur erreur transitoire.
    async fn get_value(&self, u: Url) -> Result<Value, TransportError> {
        let mut attempt = 0;
        loop {
            let mut q = self.client.get(u.clone());
            if let Some(t) = &self.token {
                q = q.bearer_auth(t.expose())
            }
            let res = match q.send().await {
                Ok(r) => read_response(r).await,
                Err(e) => Err(map_reqwest(e)),
            };
            match res {
                Err(e) if is_transient(&e) && attempt < self.retry.max_retries => {
                    tokio::time::sleep(self.retry.base_delay * 2u32.pow(attempt)).await;
                    attempt += 1;
                }
                other => return other,
            }
        }
    }
    /// Requête avec méthode arbitraire (PATCH, DELETE), sans nouvelle tentative.
    async fn send_value<T: Serialize>(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<&T>,
    ) -> Result<Value, TransportError> {
        self.send_status(method, path, body).await.map(|(_, v)| v)
    }
    async fn send_status<T: Serialize>(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<&T>,
    ) -> Result<(u16, Value), TransportError> {
        self.send_url_status(method, self.url(path)?, body).await
    }
    async fn send_url<T: Serialize>(
        &self,
        method: reqwest::Method,
        u: Url,
        body: Option<&T>,
    ) -> Result<Value, TransportError> {
        self.send_url_status(method, u, body).await.map(|(_, v)| v)
    }
    async fn send_url_status<T: Serialize>(
        &self,
        method: reqwest::Method,
        u: Url,
        body: Option<&T>,
    ) -> Result<(u16, Value), TransportError> {
        let mut q = self.client.request(method, u);
        if let Some(b) = body {
            q = q.json(b);
        }
        if let Some(t) = &self.token {
            q = q.bearer_auth(t.expose())
        }
        let r = q.send().await.map_err(map_reqwest)?;
        read_response_status(r).await
    }
    /// Chemin relatif à la base. Refuse `.`/`..` (que l'URL normaliserait, ce qui
    /// détournerait la requête vers une autre route) ainsi que `?` et `#`.
    fn url(&self, path: &str) -> Result<Url, TransportError> {
        if path.contains(['?', '#']) || path.split('/').any(|s| s == "." || s == "..") {
            return Err(TransportError::Decode("segment d'URL interdit".into()));
        }
        self.base
            .join(path)
            .map_err(|e| TransportError::Decode(e.to_string()))
    }
    /// `GET /api/spaces` → espaces dont l'utilisateur est membre (sans canaux :
    /// `channels` vide ; les canaux viennent de `ready` ou de `list_channels`).
    pub async fn list_spaces(&self) -> Result<Vec<SpaceWire>, TransportError> {
        decode(self.get_value(self.url("api/spaces")?).await?)
    }
    /// `POST /api/spaces` : crée un espace et ses catégories/canaux initiaux.
    pub async fn create_space(&self, name: &str) -> Result<SpaceWire, TransportError> {
        let body = serde_json::json!({"name": name});
        decode(
            self.send_value(reqwest::Method::POST, "api/spaces", Some(&body))
                .await?,
        )
    }
    /// `GET /api/spaces/:id` → détail avec `channels`.
    pub async fn get_space(&self, space_id: &str) -> Result<SpaceWire, TransportError> {
        decode(
            self.get_value(self.url(&format!("api/spaces/{space_id}"))?)
                .await?,
        )
    }
    /// `GET /api/spaces/:id/channels` → canaux visibles, triés par position.
    pub async fn list_channels(&self, space_id: &str) -> Result<Vec<ChannelWire>, TransportError> {
        decode(
            self.get_value(self.url(&format!("api/spaces/{space_id}/channels"))?)
                .await?,
        )
    }
    /// `GET /api/channels/:id/viewers` ; le serveur renvoie 403/404 comme erreurs API.
    pub async fn list_channel_viewers(
        &self,
        channel_id: &str,
    ) -> Result<ChannelViewersResponse, TransportError> {
        let u = self.url_segments(&["api", "channels", channel_id, "viewers"])?;
        decode(self.get_value(u).await?)
    }
    /// `POST /api/channels/:id/overrides/sync` avec la version lue du canal.
    pub async fn sync_channel_overrides(
        &self,
        channel_id: &str,
        version: &str,
    ) -> Result<OverrideSyncResponse, TransportError> {
        let u = self.url_segments(&["api", "channels", channel_id, "overrides", "sync"])?;
        let body = OverrideSyncRequest {
            version: version.to_owned(),
        };
        decode(self.send_url(reqwest::Method::POST, u, Some(&body)).await?)
    }
    /// `POST /api/spaces/:id/channels`.
    pub async fn create_channel(
        &self,
        space_id: &str,
        name: &str,
        kind: &str,
    ) -> Result<ChannelWire, TransportError> {
        let u = self.url_segments(&["api", "spaces", space_id, "channels"])?;
        let body = serde_json::json!({"name": name, "type": kind});
        decode(self.send_url(reqwest::Method::POST, u, Some(&body)).await?)
    }
    /// `PATCH /api/messages/:id` `{content}` → 200 `MessageWithUser` (auteur seul).
    pub async fn edit_message(
        &self,
        message_id: &str,
        content: &str,
    ) -> Result<MessageWithUser, TransportError> {
        let body = UpdateMessageRequest {
            content: content.to_owned(),
        };
        decode(
            self.send_value(
                reqwest::Method::PATCH,
                &format!("api/messages/{message_id}"),
                Some(&body),
            )
            .await?,
        )
    }
    /// `DELETE /api/messages/:id` → 200 `{success:true}` (auteur ou `MANAGE_MESSAGES`).
    pub async fn delete_message(&self, message_id: &str) -> Result<(), TransportError> {
        self.send_value::<()>(
            reqwest::Method::DELETE,
            &format!("api/messages/{message_id}"),
            None,
        )
        .await
        .map(|_| ())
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
        let u = self.history_url(
            &format!("api/channels/{channel_id}/messages"),
            before,
            limit,
        )?;
        decode(self.get_value(u).await?)
    }
    fn history_url(
        &self,
        path: &str,
        before: Option<&str>,
        limit: Option<u32>,
    ) -> Result<Url, TransportError> {
        let mut u = self.url(path)?;
        if before.is_some() || limit.is_some() {
            let mut q = u.query_pairs_mut();
            if let Some(b) = before {
                q.append_pair("before", b);
            }
            if let Some(l) = limit {
                q.append_pair("limit", &l.to_string());
            }
        }
        Ok(u)
    }
    /// URL à segments encodés : un code saisi par l'utilisateur ne peut pas changer de route.
    fn url_segments(&self, segments: &[&str]) -> Result<Url, TransportError> {
        if segments
            .iter()
            .any(|s| s.is_empty() || *s == "." || *s == "..")
        {
            return Err(TransportError::Decode("segment d'URL interdit".into()));
        }
        let mut u = self.base.clone();
        u.path_segments_mut()
            .map_err(|_| TransportError::Decode("URL de base invalide".into()))?
            .pop_if_empty()
            .extend(segments);
        Ok(u)
    }
    /// `GET /api/channels/:id/search` (`VIEW_CHANNEL` + `READ_MESSAGE_HISTORY`).
    pub async fn search_channel(
        &self,
        channel_id: &str,
        f: &SearchFilters,
    ) -> Result<ChannelSearchResponse, TransportError> {
        let u = self.url_segments(&["api", "channels", channel_id, "search"])?;
        decode(self.get_value(with_pairs(u, f.pairs())).await?)
    }
    /// `GET /api/dm/:id/search` (membre du DM).
    pub async fn search_dm(
        &self,
        dm_id: &str,
        f: &SearchFilters,
    ) -> Result<DmSearchResponse, TransportError> {
        let u = self.url_segments(&["api", "dm", dm_id, "search"])?;
        decode(self.get_value(with_pairs(u, f.pairs())).await?)
    }
    /// `GET /api/channels/:id/messages/around?messageId&limit` : fenêtre centrée sur le message
    /// (limite serveur 1–100, défaut 50), du plus ancien au plus récent.
    pub async fn messages_around(
        &self,
        channel_id: &str,
        message_id: &str,
        limit: Option<u32>,
    ) -> Result<Vec<MessageWithUser>, TransportError> {
        let u = self.url_segments(&["api", "channels", channel_id, "messages", "around"])?;
        decode(
            self.get_value(with_pairs(u, around_pairs(message_id, limit)))
                .await?,
        )
    }
    /// `GET /api/dm/:id/messages/around?messageId&limit`.
    pub async fn dm_messages_around(
        &self,
        dm_id: &str,
        message_id: &str,
        limit: Option<u32>,
    ) -> Result<Vec<DmMessageWire>, TransportError> {
        let u = self.url_segments(&["api", "dm", dm_id, "messages", "around"])?;
        decode(
            self.get_value(with_pairs(u, around_pairs(message_id, limit)))
                .await?,
        )
    }
    /// `GET /api/users/@me/federation-registry` → `(registre, updatedAt)`.
    pub async fn get_federation_registry(
        &self,
    ) -> Result<(Vec<RegistryEntry>, i64), TransportError> {
        let u = self.url_segments(&["api", "users", "@me", "federation-registry"])?;
        let r: RegistryResponse = decode(self.get_value(u).await?)?;
        Ok((r.registry, r.updated_at))
    }
    /// `PUT /api/users/@me/federation-registry` : `409` si `updated_at` n'est pas plus récent
    /// que celui du serveur (relire, fusionner, réessayer). Jamais rejoué automatiquement.
    pub async fn put_federation_registry(
        &self,
        registry: &[RegistryEntry],
        updated_at: i64,
    ) -> Result<(), TransportError> {
        let u = self.url_segments(&["api", "users", "@me", "federation-registry"])?;
        self.send_url(
            reqwest::Method::PUT,
            u,
            Some(&RegistryPut {
                registry,
                updated_at,
            }),
        )
        .await
        .map(|_| ())
    }
    /// `GET /api/federation/peering-subscriptions` (instance d'origine de l'utilisateur).
    pub async fn list_peering_subscriptions(
        &self,
    ) -> Result<Vec<PeeringSubscription>, TransportError> {
        let u = self.url_segments(&["api", "federation", "peering-subscriptions"])?;
        Ok(decode::<PeeringSubscriptionsResponse>(self.get_value(u).await?)?.subscriptions)
    }
    /// `DELETE /api/federation/peering-subscriptions/:id`.
    pub async fn cancel_peering_subscription(&self, id: &str) -> Result<(), TransportError> {
        let u = self.url_segments(&["api", "federation", "peering-subscriptions", id])?;
        self.send_url::<()>(reqwest::Method::DELETE, u, None)
            .await
            .map(|_| ())
    }
    /// `GET /api/federation/peering-notifications[?unread=1]`.
    pub async fn list_peering_notifications(
        &self,
        unread_only: bool,
    ) -> Result<Vec<PeeringNotification>, TransportError> {
        let mut u = self.url_segments(&["api", "federation", "peering-notifications"])?;
        if unread_only {
            u.query_pairs_mut().append_pair("unread", "1");
        }
        Ok(decode::<PeeringNotificationsResponse>(self.get_value(u).await?)?.notifications)
    }
    /// `POST /api/federation/peering-notifications/:id/read`.
    pub async fn mark_peering_notification_read(&self, id: &str) -> Result<(), TransportError> {
        let u = self.url_segments(&["api", "federation", "peering-notifications", id, "read"])?;
        self.send_url::<()>(reqwest::Method::POST, u, None)
            .await
            .map(|_| ())
    }
    /// `POST /api/federation/peering-notifications/read-all` → nombre de lignes modifiées.
    pub async fn mark_all_peering_notifications_read(&self) -> Result<u64, TransportError> {
        let u = self.url_segments(&["api", "federation", "peering-notifications", "read-all"])?;
        let v = self.send_url::<()>(reqwest::Method::POST, u, None).await?;
        Ok(v.get("count").and_then(Value::as_u64).unwrap_or(0))
    }
    /// `GET /api/users/@me/notification-settings` : réglages de l'utilisateur sur cette instance.
    pub async fn list_notification_settings(
        &self,
    ) -> Result<Vec<NotificationSettingWire>, TransportError> {
        let u = self.url_segments(&["api", "users", "@me", "notification-settings"])?;
        Ok(decode::<NotificationSettingsResponse>(self.get_value(u).await?)?.settings)
    }
    /// `PATCH /api/spaces/:id/notification-settings` (niveau, sourdine, `suppress*`).
    pub async fn update_space_notifications(
        &self,
        space_id: &str,
        body: &UpdateNotificationSetting,
    ) -> Result<NotificationSettingWire, TransportError> {
        self.patch_notifications("spaces", space_id, body).await
    }
    /// `PATCH /api/channels/:id/notification-settings` (niveau, sourdine ; pas de `suppress*`).
    pub async fn update_channel_notifications(
        &self,
        channel_id: &str,
        body: &UpdateNotificationSetting,
    ) -> Result<NotificationSettingWire, TransportError> {
        if body.suppress_everyone.is_some() || body.suppress_roles.is_some() {
            return Err(TransportError::Decode(
                "suppress* n'existe que pour un espace".into(),
            ));
        }
        self.patch_notifications("channels", channel_id, body).await
    }
    async fn patch_notifications(
        &self,
        kind: &str,
        id: &str,
        body: &UpdateNotificationSetting,
    ) -> Result<NotificationSettingWire, TransportError> {
        if body.is_empty() {
            return Err(TransportError::Decode("aucun champ à modifier".into()));
        }
        let u = self.url_segments(&["api", kind, id, "notification-settings"])?;
        decode(self.send_url(reqwest::Method::PATCH, u, Some(body)).await?)
    }
    /// `PATCH /api/users/@me {status}` : change le statut choisi (hors connexion WS ; avec une
    /// connexion, `ClientEvent::PresenceUpdate` fait la même chose). Jamais rejoué.
    pub async fn set_status(&self, status: ChosenStatus) -> Result<(), TransportError> {
        let u = self.url_segments(&["api", "users", "@me"])?;
        self.send_url(reqwest::Method::PATCH, u, Some(&StatusPatch { status }))
            .await
            .map(|_| ())
    }
    /// `GET /api/social/friends`.
    pub async fn list_friends(&self) -> Result<Vec<FriendWire>, TransportError> {
        decode(self.get_value(self.url("api/social/friends")?).await?)
    }
    /// `GET /api/social/requests` → demandes en attente, entrantes et sortantes.
    pub async fn list_friend_requests(&self) -> Result<Vec<FriendRequestWire>, TransportError> {
        decode(self.get_value(self.url("api/social/requests")?).await?)
    }
    /// `POST /api/social/requests` → id de la demande créée (écriture : jamais rejouée).
    pub async fn send_friend_request(
        &self,
        body: &SendFriendRequest,
    ) -> Result<String, TransportError> {
        let v = self
            .send_value(reqwest::Method::POST, "api/social/requests", Some(body))
            .await?;
        Ok(decode::<SendFriendResponse>(v)?.request_id)
    }
    /// `PATCH /api/social/requests/:id` `{status}` : seul le destinataire peut répondre.
    pub async fn respond_friend_request(
        &self,
        request_id: &str,
        accept: bool,
    ) -> Result<(), TransportError> {
        let body = FriendDecisionBody {
            status: if accept {
                FriendDecision::Accepted
            } else {
                FriendDecision::Declined
            },
        };
        let u = self.url_segments(&["api", "social", "requests", request_id])?;
        self.send_url(reqwest::Method::PATCH, u, Some(&body))
            .await
            .map(|_| ())
    }
    /// `DELETE /api/social/requests/:id` : annule une demande sortante en attente.
    pub async fn cancel_friend_request(&self, request_id: &str) -> Result<(), TransportError> {
        let u = self.url_segments(&["api", "social", "requests", request_id])?;
        self.send_url::<()>(reqwest::Method::DELETE, u, None)
            .await
            .map(|_| ())
    }
    /// `DELETE /api/social/friends/:id` (`:id` = ID de l'utilisateur ami).
    pub async fn remove_friend(&self, user_id: &str) -> Result<(), TransportError> {
        let u = self.url_segments(&["api", "social", "friends", user_id])?;
        self.send_url::<()>(reqwest::Method::DELETE, u, None)
            .await
            .map(|_| ())
    }
    /// `GET /api/social/discover?q&limit&offset` (limite serveur 1–100, défaut 24 ; 30 req/min).
    pub async fn discover_users(
        &self,
        q: Option<&str>,
        limit: Option<u32>,
        offset: Option<u32>,
    ) -> Result<DiscoverResponse, TransportError> {
        let mut u = self.url("api/social/discover")?;
        if q.is_some() || limit.is_some() || offset.is_some() {
            let mut pairs = u.query_pairs_mut();
            if let Some(q) = q {
                pairs.append_pair("q", q);
            }
            if let Some(l) = limit {
                pairs.append_pair("limit", &l.to_string());
            }
            if let Some(o) = offset {
                pairs.append_pair("offset", &o.to_string());
            }
        }
        decode(self.get_value(u).await?)
    }
    /// `GET /api/users/:id/mutuals[?homeUserId]` → amis et espaces en commun.
    pub async fn mutuals(
        &self,
        user_id: &str,
        home_user_id: Option<&str>,
    ) -> Result<MutualsResponse, TransportError> {
        let mut u = self.url_segments(&["api", "users", user_id, "mutuals"])?;
        if let Some(h) = home_user_id {
            u.query_pairs_mut().append_pair("homeUserId", h);
        }
        decode(self.get_value(u).await?)
    }
    /// `POST /api/livekit/token` → jeton + URL LiveKit (émis par le serveur ; permission `CONNECT`
    /// pour un salon, appartenance pour un DM). Écriture : jamais rejouée.
    pub async fn livekit_token(
        &self,
        target: &LiveKitTarget,
    ) -> Result<LiveKitTokenResponse, TransportError> {
        decode(
            self.send_value(reqwest::Method::POST, "api/livekit/token", Some(target))
                .await?,
        )
    }
    /// `POST /api/spaces/:id/invite` → code d'invitation (existant ou nouveau ; `CREATE_INVITE`).
    pub async fn create_invite(&self, space_id: &str) -> Result<String, TransportError> {
        let v = self
            .send_value::<()>(
                reqwest::Method::POST,
                &format!("api/spaces/{space_id}/invite"),
                None,
            )
            .await?;
        Ok(decode::<InviteCodeResponse>(v)?.invite_code)
    }
    /// `POST /api/spaces/join` `{inviteCode}` → 200 espace rejoint (sans canaux).
    pub async fn join_by_code(&self, code: &str) -> Result<SpaceWire, TransportError> {
        let body = JoinSpaceRequest {
            invite_code: code.to_owned(),
        };
        decode(
            self.send_value(reqwest::Method::POST, "api/spaces/join", Some(&body))
                .await?,
        )
    }
    /// `POST /api/spaces/:id/public-join` → 200 espace complet (espaces `public`).
    pub async fn public_join(&self, space_id: &str) -> Result<SpaceWire, TransportError> {
        decode(
            self.send_value::<()>(
                reqwest::Method::POST,
                &format!("api/spaces/{space_id}/public-join"),
                None,
            )
            .await?,
        )
    }
    /// `POST /api/spaces/:id/request-join` `{message?}` → 201 demande (espaces `request` ; 5/min).
    pub async fn request_join(
        &self,
        space_id: &str,
        message: Option<&str>,
    ) -> Result<JoinRequestWire, TransportError> {
        let body = RequestJoinBody {
            message: message.map(str::to_owned),
        };
        decode(
            self.send_value(
                reqwest::Method::POST,
                &format!("api/spaces/{space_id}/request-join"),
                Some(&body),
            )
            .await?,
        )
    }
    /// `GET /api/spaces/:id/join-requests?status=` (propriétaire ou `MANAGE_SPACE`).
    pub async fn list_join_requests(
        &self,
        space_id: &str,
        status: Option<&str>,
    ) -> Result<Vec<JoinRequestWire>, TransportError> {
        let mut u = self.url_segments(&["api", "spaces", space_id, "join-requests"])?;
        if let Some(s) = status {
            u.query_pairs_mut().append_pair("status", s);
        }
        Ok(decode::<JoinRequestsResponse>(self.get_value(u).await?)?.requests)
    }
    /// `PATCH /api/spaces/:id/join-requests/:requestId` `{action}` → demande mise à jour.
    pub async fn decide_join_request(
        &self,
        space_id: &str,
        request_id: &str,
        decision: JoinDecision,
    ) -> Result<JoinRequestWire, TransportError> {
        let body = JoinDecisionBody { action: decision };
        decode(
            self.send_value(
                reqwest::Method::PATCH,
                &format!("api/spaces/{space_id}/join-requests/{request_id}"),
                Some(&body),
            )
            .await?,
        )
    }
    /// `GET /api/spaces/invite/:code/preview` (route publique).
    pub async fn invite_preview(&self, code: &str) -> Result<InvitePreview, TransportError> {
        let u = self.url_segments(&["api", "spaces", "invite", code, "preview"])?;
        decode(self.get_value(u).await?)
    }
    /// `DELETE /api/spaces/:id/members/:uid` → quitter l'espace (`uid` = soi-même) ou
    /// exclure un membre (`KICK_MEMBERS`, hiérarchie des rôles). Le propriétaire ne peut
    /// ni partir (`space_owner_cannot_leave`) ni être exclu (`cannot_target_owner`).
    pub async fn remove_member(&self, space_id: &str, user_id: &str) -> Result<(), TransportError> {
        let u = self.url_segments(&["api", "spaces", space_id, "members", user_id])?;
        self.send_url::<()>(reqwest::Method::DELETE, u, None)
            .await
            .map(|_| ())
    }
    /// `POST /api/spaces/:id/bans` `{userId, reason?}` (`BAN_MEMBERS`) → 200.
    pub async fn ban_member(
        &self,
        space_id: &str,
        user_id: &str,
        reason: Option<&str>,
    ) -> Result<(), TransportError> {
        let body = BanRequest {
            user_id: user_id.to_owned(),
            reason: reason.map(str::to_owned),
        };
        let u = self.url_segments(&["api", "spaces", space_id, "bans"])?;
        self.send_url(reqwest::Method::POST, u, Some(&body))
            .await
            .map(|_| ())
    }
    /// `DELETE /api/spaces/:id/bans/:uid` (`BAN_MEMBERS`) ; 404 `ban_not_found` si absent.
    pub async fn unban_member(&self, space_id: &str, user_id: &str) -> Result<(), TransportError> {
        let u = self.url_segments(&["api", "spaces", space_id, "bans", user_id])?;
        self.send_url::<()>(reqwest::Method::DELETE, u, None)
            .await
            .map(|_| ())
    }
    /// `GET /api/spaces/:id/bans` (`BAN_MEMBERS`).
    pub async fn list_bans(&self, space_id: &str) -> Result<Vec<BanWire>, TransportError> {
        let u = self.url_segments(&["api", "spaces", space_id, "bans"])?;
        decode(self.get_value(u).await?)
    }
    /// Rôles d'un espace. Il n'existe pas de `GET /api/spaces/:id/roles` : les rôles
    /// viennent du détail de l'espace (`GET /api/spaces/:id`, champ `roles`) ; `permissions`
    /// n'y figure que si l'appelant a `MANAGE_ROLES`.
    pub async fn list_roles(&self, space_id: &str) -> Result<Vec<RoleWire>, TransportError> {
        Ok(self.get_space(space_id).await?.roles)
    }
    /// `POST /api/spaces/:id/roles` → 201 rôle créé (`MANAGE_ROLES`, hiérarchie, droits détenus).
    pub async fn create_role(
        &self,
        space_id: &str,
        req: &CreateRoleRequest,
    ) -> Result<RoleWire, TransportError> {
        let u = self.url_segments(&["api", "spaces", space_id, "roles"])?;
        decode(self.send_url(reqwest::Method::POST, u, Some(req)).await?)
    }
    /// `PATCH /api/spaces/:id/roles/:roleId` → 200 rôle modifié.
    pub async fn update_role(
        &self,
        space_id: &str,
        role_id: &str,
        req: &UpdateRoleRequest,
    ) -> Result<RoleWire, TransportError> {
        let u = self.url_segments(&["api", "spaces", space_id, "roles", role_id])?;
        decode(self.send_url(reqwest::Method::PATCH, u, Some(req)).await?)
    }
    /// `DELETE /api/spaces/:id/roles/:roleId` (400 `everyone_role_not_deletable` pour @everyone).
    pub async fn delete_role(&self, space_id: &str, role_id: &str) -> Result<(), TransportError> {
        let u = self.url_segments(&["api", "spaces", space_id, "roles", role_id])?;
        self.send_url::<()>(reqwest::Method::DELETE, u, None)
            .await
            .map(|_| ())
    }
    /// `POST /api/spaces/:id/members/:uid/roles` `{roleId}` → 200.
    pub async fn assign_role(
        &self,
        space_id: &str,
        user_id: &str,
        role_id: &str,
    ) -> Result<(), TransportError> {
        let body = AssignRoleRequest {
            role_id: role_id.to_owned(),
        };
        let u = self.url_segments(&["api", "spaces", space_id, "members", user_id, "roles"])?;
        self.send_url(reqwest::Method::POST, u, Some(&body))
            .await
            .map(|_| ())
    }
    /// `DELETE /api/spaces/:id/members/:uid/roles/:roleId` → 200.
    pub async fn unassign_role(
        &self,
        space_id: &str,
        user_id: &str,
        role_id: &str,
    ) -> Result<(), TransportError> {
        let u = self.url_segments(&[
            "api", "spaces", space_id, "members", user_id, "roles", role_id,
        ])?;
        self.send_url::<()>(reqwest::Method::DELETE, u, None)
            .await
            .map(|_| ())
    }
    /// `GET /api/channels/:id/overrides` (réservé à `MANAGE_ROLES`).
    pub async fn list_overrides(
        &self,
        channel_id: &str,
    ) -> Result<Vec<OverrideWire>, TransportError> {
        let u = self.url_segments(&["api", "channels", channel_id, "overrides"])?;
        decode(self.get_value(u).await?)
    }
    /// `PUT /api/channels/:id/overrides` : crée ou remplace l'override d'une cible
    /// (rôle ou membre). Ce n'est pas un `POST`/`PATCH` : une seule route d'écriture.
    pub async fn put_override(
        &self,
        channel_id: &str,
        body: &OverridePutBody,
    ) -> Result<OverridePutResponse, TransportError> {
        let u = self.url_segments(&["api", "channels", channel_id, "overrides"])?;
        decode(self.send_url(reqwest::Method::PUT, u, Some(body)).await?)
    }
    /// `DELETE /api/channels/:id/overrides/:targetType/:targetId?version=`.
    pub async fn delete_override(
        &self,
        channel_id: &str,
        target_type: OverrideTarget,
        target_id: &str,
        version: Option<&str>,
    ) -> Result<(), TransportError> {
        let mut u = self.url_segments(&[
            "api",
            "channels",
            channel_id,
            "overrides",
            target_type.as_str(),
            target_id,
        ])?;
        if let Some(v) = version {
            u.query_pairs_mut().append_pair("version", v);
        }
        self.send_url::<()>(reqwest::Method::DELETE, u, None)
            .await
            .map(|_| ())
    }
    /// `GET /api/dm` → DM ouverts, activité la plus récente d'abord.
    pub async fn list_dms(&self) -> Result<Vec<DmChannelWire>, TransportError> {
        decode(self.get_value(self.url("api/dm")?).await?)
    }
    /// `POST /api/dm` → DM 1-to-1 ; `true` si créé (201), `false` s'il existait (200).
    pub async fn create_dm(
        &self,
        req: &CreateDmRequest,
    ) -> Result<(DmChannelWire, bool), TransportError> {
        let (status, v) = self
            .send_status(reqwest::Method::POST, "api/dm", Some(req))
            .await?;
        Ok((decode(v)?, status == 201))
    }
    /// `POST /api/dm/group` → 201 DM de groupe (2 à 9 utilisateurs + l'appelant).
    pub async fn create_group_dm(
        &self,
        req: &CreateGroupDmRequest,
    ) -> Result<DmChannelWire, TransportError> {
        decode(
            self.send_value(reqwest::Method::POST, "api/dm/group", Some(req))
                .await?,
        )
    }
    /// `POST /api/dm/space-invite` : carte d'invitation envoyée par DM à un ami (à adresser à
    /// l'instance qui détient l'amitié). Erreurs serveur : `not_a_friend`, `invite_invalid`,
    /// `user_not_found`, `cannot_invite_self`. Jamais rejoué (écriture).
    pub async fn send_space_invite(
        &self,
        req: &SpaceInviteRequest,
    ) -> Result<SpaceInviteResponse, TransportError> {
        decode(
            self.send_value(reqwest::Method::POST, "api/dm/space-invite", Some(req))
                .await?,
        )
    }
    /// `GET /api/dm/:id/messages?before=&limit=` (même pagination que les canaux).
    pub async fn list_dm_messages(
        &self,
        dm_id: &str,
        before: Option<&str>,
        limit: Option<u32>,
    ) -> Result<Vec<DmMessageWire>, TransportError> {
        let u = self.history_url(&format!("api/dm/{dm_id}/messages"), before, limit)?;
        decode(self.get_value(u).await?)
    }
    /// `POST /api/dm/:id/messages` `{content}` → 201. Jamais rejoué (pas d'idempotence).
    pub async fn send_dm_message(
        &self,
        dm_id: &str,
        content: &str,
    ) -> Result<DmMessageWire, TransportError> {
        self.send_dm_message_with(dm_id, content, &[]).await
    }
    /// Comme `send_dm_message`, avec des attachments déjà téléversés.
    pub async fn send_dm_message_with(
        &self,
        dm_id: &str,
        content: &str,
        attachments: &[String],
    ) -> Result<DmMessageWire, TransportError> {
        let body = CreateDmMessageRequest {
            content: content.to_owned(),
            attachments: attachments.to_vec(),
        };
        decode(
            self.send_value(
                reqwest::Method::POST,
                &format!("api/dm/{dm_id}/messages"),
                Some(&body),
            )
            .await?,
        )
    }
    /// `PATCH /api/dm/messages/:id` `{content}` → 200 (auteur seul).
    pub async fn edit_dm_message(
        &self,
        message_id: &str,
        content: &str,
    ) -> Result<DmMessageWire, TransportError> {
        let body = UpdateMessageRequest {
            content: content.to_owned(),
        };
        decode(
            self.send_value(
                reqwest::Method::PATCH,
                &format!("api/dm/messages/{message_id}"),
                Some(&body),
            )
            .await?,
        )
    }
    /// `DELETE /api/dm/messages/:id` → 200 `{success:true}` (auteur seul).
    pub async fn delete_dm_message(&self, message_id: &str) -> Result<(), TransportError> {
        self.send_value::<()>(
            reqwest::Method::DELETE,
            &format!("api/dm/messages/{message_id}"),
            None,
        )
        .await
        .map(|_| ())
    }
    /// `POST /api/channels/:id/messages` `{content}` → 201 `MessageWithUser`.
    /// Pas de nouvelle tentative automatique : le serveur n'offre pas de clé
    /// d'idempotence, un retry pourrait dupliquer le message.
    pub async fn send_message(
        &self,
        channel_id: &str,
        content: &str,
    ) -> Result<MessageWithUser, TransportError> {
        self.send_message_with(channel_id, content, &[]).await
    }
    /// Comme `send_message`, avec des attachments déjà téléversés (`AttachmentWire::id`).
    pub async fn send_message_with(
        &self,
        channel_id: &str,
        content: &str,
        attachments: &[String],
    ) -> Result<MessageWithUser, TransportError> {
        let body = CreateMessageRequest {
            content: content.to_owned(),
            attachments: attachments.to_vec(),
        };
        serde_json::from_value(
            self.json(&format!("api/channels/{channel_id}/messages"), &body)
                .await?,
        )
        .map_err(|e| TransportError::Decode(e.to_string()))
    }
    /// `GET /api/spaces/explore?q&limit&offset` (limite serveur 1–100, décalage ≥ 0 : bornés,
    /// non refusés).
    pub async fn explore_spaces(
        &self,
        q: &str,
        limit: Option<u32>,
        offset: Option<u32>,
    ) -> Result<ExploreResponse, TransportError> {
        let mut u = self.url_segments(&["api", "spaces", "explore"])?;
        paged_query(&mut u, q, limit, offset);
        decode(self.get_value(u).await?)
    }
    /// `GET /api/directory?q&limit&offset` : espaces d'autres instances via le hub.
    /// `404 directory_disabled` / `502 directory_unreachable` arrivent en `TransportError::Api`.
    pub async fn directory_spaces(
        &self,
        q: &str,
        limit: Option<u32>,
        offset: Option<u32>,
    ) -> Result<Vec<DirectoryEntry>, TransportError> {
        let mut u = self.url_segments(&["api", "directory"])?;
        paged_query(&mut u, q, limit, offset);
        Ok(decode::<DirectoryFeed>(self.get_value(u).await?)?.spaces)
    }
    /// `PUT /api/users/@me/space-layout`. Garde LWW côté serveur : si `updated_at` est plus
    /// ancien que l'état stocké, la réponse est l'état courant (HTTP 200, `updatedAt`
    /// supérieur) et rien n'est écrit : comparer `updated_at` de la réponse. Jamais rejoué.
    pub async fn put_space_layout(
        &self,
        items: &[SpaceLayoutItem],
        folders: &std::collections::BTreeMap<String, FolderInput>,
        updated_at: i64,
    ) -> Result<SpaceLayoutResponse, TransportError> {
        let u = self.url_segments(&["api", "users", "@me", "space-layout"])?;
        let v = self
            .send_url(
                reqwest::Method::PUT,
                u,
                Some(&SpaceLayoutPut {
                    items,
                    folders,
                    updated_at,
                }),
            )
            .await?;
        decode(v)
    }
    // ─── Administration (rôle admin requis ; sinon 403 `admin_required`) ────────────────
    /// `GET /api/settings/instance`.
    pub async fn get_instance_settings(&self) -> Result<InstanceSettings, TransportError> {
        let u = self.url_segments(&["api", "settings", "instance"])?;
        InstanceSettings::from_response(self.get_value(u).await?)
            .map_err(|e| TransportError::Decode(e.to_string()))
    }
    /// `PATCH /api/settings/instance` : seuls les champs du corps changent (validation
    /// serveur : `instance_name_length`, `field_not_boolean`, `directory_requires_discovery`…).
    pub async fn patch_instance_settings(
        &self,
        patch: &serde_json::Map<String, Value>,
    ) -> Result<InstanceSettings, TransportError> {
        let u = self.url_segments(&["api", "settings", "instance"])?;
        let v = self
            .send_url(reqwest::Method::PATCH, u, Some(patch))
            .await?;
        InstanceSettings::from_response(v).map_err(|e| TransportError::Decode(e.to_string()))
    }
    /// `GET /api/admin/users`.
    pub async fn list_admin_users(
        &self,
        f: &AdminUserQuery,
    ) -> Result<AdminUserList, TransportError> {
        let mut u = self.url_segments(&["api", "admin", "users"])?;
        {
            let mut p = u.query_pairs_mut();
            let mut add = |k: &str, v: &Option<String>| {
                if let Some(v) = v.as_deref().filter(|v| !v.is_empty()) {
                    p.append_pair(k, v);
                }
            };
            add("q", &f.q);
            add("homeInstance", &f.home_instance);
            add("role", &f.role);
            add("sort", &f.sort);
            if let Some(n) = f.page {
                p.append_pair("page", &n.to_string());
            }
            if let Some(n) = f.page_size {
                p.append_pair("pageSize", &n.to_string());
            }
            if f.show_deleted {
                p.append_pair("showDeleted", "true");
            }
        }
        decode(self.get_value(u).await?)
    }
    /// `PATCH /api/admin/users/:id/role { isAdmin }`.
    pub async fn set_user_admin(&self, id: &str, is_admin: bool) -> Result<(), TransportError> {
        let u = self.url_segments(&["api", "admin", "users", id, "role"])?;
        self.send_url(
            reqwest::Method::PATCH,
            u,
            Some(&serde_json::json!({ "isAdmin": is_admin })),
        )
        .await
        .map(|_| ())
    }
    /// `POST /api/admin/users/:id/reset-password` → mot de passe temporaire (secret).
    pub async fn reset_user_password(
        &self,
        id: &str,
    ) -> Result<ResetPasswordResponse, TransportError> {
        let u = self.url_segments(&["api", "admin", "users", id, "reset-password"])?;
        decode(self.send_url::<()>(reqwest::Method::POST, u, None).await?)
    }
    /// `DELETE /api/admin/users/:id` (anonymise le compte). `400 user_owns_spaces` si
    /// l'utilisateur possède des espaces : transférer d'abord.
    pub async fn delete_admin_user(&self, id: &str) -> Result<(), TransportError> {
        let u = self.url_segments(&["api", "admin", "users", id])?;
        self.send_url::<()>(reqwest::Method::DELETE, u, None)
            .await
            .map(|_| ())
    }
    /// `POST /api/admin/invites` (201).
    pub async fn create_invite_link(
        &self,
        req: &CreateInvite,
    ) -> Result<InviteLinkSummary, TransportError> {
        let u = self.url_segments(&["api", "admin", "invites"])?;
        decode(self.send_url(reqwest::Method::POST, u, Some(req)).await?)
    }
    /// `GET /api/admin/invites?status=active|archived`.
    pub async fn list_invite_links(
        &self,
        archived: bool,
    ) -> Result<Vec<InviteLinkSummary>, TransportError> {
        let mut u = self.url_segments(&["api", "admin", "invites"])?;
        u.query_pairs_mut()
            .append_pair("status", if archived { "archived" } else { "active" });
        let v = self.get_value(u).await?;
        decode(v.get("invites").cloned().unwrap_or(Value::Array(vec![])))
    }
    /// `PATCH /api/admin/invites/:id` (409 si révoquée : réactiver d'abord).
    pub async fn update_invite_link(
        &self,
        id: &str,
        req: &UpdateInvite,
    ) -> Result<InviteLinkSummary, TransportError> {
        let u = self.url_segments(&["api", "admin", "invites", id])?;
        decode(self.send_url(reqwest::Method::PATCH, u, Some(req)).await?)
    }
    /// `POST /api/admin/invites/:id/revoke` (409 si déjà révoquée).
    pub async fn revoke_invite_link(&self, id: &str) -> Result<InviteLinkSummary, TransportError> {
        let u = self.url_segments(&["api", "admin", "invites", id, "revoke"])?;
        let v = self.send_url::<()>(reqwest::Method::POST, u, None).await?;
        decode(v.get("invite").cloned().unwrap_or(Value::Null))
    }
    /// `POST /api/admin/invites/:id/reinstate` (révoquée → nouveau jeton ; 409 si active).
    pub async fn reinstate_invite_link(
        &self,
        id: &str,
        req: &ReinstateInvite,
    ) -> Result<ReinstateResult, TransportError> {
        let u = self.url_segments(&["api", "admin", "invites", id, "reinstate"])?;
        decode(self.send_url(reqwest::Method::POST, u, Some(req)).await?)
    }
    /// `DELETE /api/admin/invites/:id` (suppression définitive, avec ses utilisations).
    pub async fn delete_invite_link(&self, id: &str) -> Result<(), TransportError> {
        let u = self.url_segments(&["api", "admin", "invites", id])?;
        self.send_url::<()>(reqwest::Method::DELETE, u, None)
            .await
            .map(|_| ())
    }
    /// `GET /api/admin/invites/:id/redemptions`.
    pub async fn invite_redemptions(
        &self,
        id: &str,
    ) -> Result<Vec<InviteRedemption>, TransportError> {
        let u = self.url_segments(&["api", "admin", "invites", id, "redemptions"])?;
        let v = self.get_value(u).await?;
        decode(
            v.get("redemptions")
                .cloned()
                .unwrap_or(Value::Array(vec![])),
        )
    }
    /// `GET /api/federation/approval-requests` (file de pairage, `autoAcceptPeering = 0`).
    pub async fn list_approval_requests(&self) -> Result<Vec<ApprovalRequest>, TransportError> {
        let u = self.url_segments(&["api", "federation", "approval-requests"])?;
        Ok(decode::<ApprovalRequestsResponse>(self.get_value(u).await?)?.requests)
    }
    /// `POST /api/federation/approval-requests/:id/approve`. Déclenche une poignée de main
    /// serveur-à-serveur : peut être lent, jamais rejoué.
    pub async fn approve_approval_request(
        &self,
        id: &str,
    ) -> Result<ApproveResult, TransportError> {
        let u = self.url_segments(&["api", "federation", "approval-requests", id, "approve"])?;
        decode(self.send_url::<()>(reqwest::Method::POST, u, None).await?)
    }
    /// `POST /api/federation/approval-requests/:id/deny`.
    pub async fn deny_approval_request(&self, id: &str) -> Result<(), TransportError> {
        let u = self.url_segments(&["api", "federation", "approval-requests", id, "deny"])?;
        self.send_url::<()>(reqwest::Method::POST, u, None)
            .await
            .map(|_| ())
    }
    /// Epoch (`instanceId`, UUID d'incarnation) annoncé par `/api/instance/info`.
    /// `None` si absent ou vide (serveur ancien) : jamais une erreur.
    pub async fn instance_epoch(&self) -> Result<Option<String>, TransportError> {
        Ok(self
            .instance_info()
            .await?
            .get("instanceId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned))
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
fn paged_query(u: &mut Url, q: &str, limit: Option<u32>, offset: Option<u32>) {
    let mut p = u.query_pairs_mut();
    if !q.is_empty() {
        p.append_pair("q", q);
    }
    if let Some(l) = limit {
        p.append_pair("limit", &l.to_string());
    }
    if let Some(o) = offset {
        p.append_pair("offset", &o.to_string());
    }
}
fn around_pairs(message_id: &str, limit: Option<u32>) -> Vec<(&'static str, String)> {
    let mut v = vec![("messageId", message_id.to_owned())];
    if let Some(l) = limit {
        v.push(("limit", l.to_string()));
    }
    v
}
fn with_pairs(mut u: Url, pairs: Vec<(&'static str, String)>) -> Url {
    if !pairs.is_empty() {
        let mut q = u.query_pairs_mut();
        for (k, v) in pairs {
            q.append_pair(k, &v);
        }
    }
    u
}
fn decode<T: serde::de::DeserializeOwned>(v: Value) -> Result<T, TransportError> {
    serde_json::from_value(v).map_err(|e| TransportError::Decode(e.to_string()))
}
fn map_reqwest(e: reqwest::Error) -> TransportError {
    if e.is_timeout() {
        TransportError::Timeout
    } else {
        TransportError::Network("requête HTTP échouée".into())
    }
}
async fn read_response(r: Response) -> Result<Value, TransportError> {
    read_response_status(r).await.map(|(_, v)| v)
}
/// Comme `read_response`, en rendant aussi le code HTTP (200 vs 201 pour `POST /api/dm`).
async fn read_response_status(r: Response) -> Result<(u16, Value), TransportError> {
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
    serde_json::from_slice(&bytes)
        .map(|v| (status.as_u16(), v))
        .map_err(|e| TransportError::Decode(e.to_string()))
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
    async fn register_posts_credentials_and_parses_201_response() {
        use bs_protocol::RegisterRequest;
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/auth/register"))
            .and(body_json(
                serde_json::json!({"username":"new-user","password":"synthetic-password"}),
            ))
            .respond_with(ResponseTemplate::new(201).set_body_json(serde_json::json!({
                "token":"synthetic-token",
                "user":{"id":"1","username":"new-user","status":"offline"}
            })))
            .expect(1)
            .mount(&s)
            .await;
        let request = RegisterRequest {
            username: "new-user".into(),
            password: Secret::new("synthetic-password".into()),
            ..Default::default()
        };
        let response = HttpClient::new(&s.uri(), "test")
            .unwrap()
            .register(&request)
            .await
            .unwrap();
        assert_eq!(response.user.username, "new-user");
        assert_eq!(response.token.expose(), "synthetic-token");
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
    #[tokio::test]
    async fn instance_epoch_reads_instance_id() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/instance/info"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"instanceId":"e1"})),
            )
            .mount(&s)
            .await;
        assert_eq!(
            client(&s).instance_epoch().await.unwrap().as_deref(),
            Some("e1")
        );
        let s2 = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/instance/info"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"name":"old"})),
            )
            .mount(&s2)
            .await;
        assert_eq!(client(&s2).instance_epoch().await.unwrap(), None);
    }

    #[tokio::test]
    async fn explore_and_directory_queries() {
        use wiremock::matchers::query_param;
        let s = MockServer::start().await;
        Mock::given(method("GET")).and(path("/api/spaces/explore")).and(query_param("q", "a b")).and(query_param("limit", "20")).and(query_param("offset", "40"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"spaces":[{"id":"1","name":"S"}],"total":1,"totalAll":1,"discoveryEnabled":true}))).expect(1).mount(&s).await;
        Mock::given(method("GET")).and(path("/api/directory"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"schema":1,"spaces":[{"origin":"https://o.example","id":"2","name":"N"}]}))).expect(1).mount(&s).await;
        let c = client(&s);
        let r = c.explore_spaces("a b", Some(20), Some(40)).await.unwrap();
        assert_eq!(r.spaces[0].name, "S");
        assert_eq!(
            c.directory_spaces("", None, None).await.unwrap()[0].origin,
            "https://o.example"
        );
    }
    #[tokio::test]
    async fn directory_disabled_is_api_error() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/directory"))
            .respond_with(
                ResponseTemplate::new(404)
                    .set_body_json(serde_json::json!({"error":"directory_disabled"})),
            )
            .mount(&s)
            .await;
        assert!(matches!(
            client(&s).directory_spaces("", None, None).await,
            Err(TransportError::Api { status: 404, .. })
        ));
    }
    #[tokio::test]
    async fn put_space_layout_body_and_stale_answer() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(path("/api/users/@me/space-layout"))
            .and(body_json(
                serde_json::json!({"items":[{"t":"s","id":"1"}],"folders":{},"updatedAt":5}),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                serde_json::json!({"items":[{"t":"s","id":"2"}],"folders":[],"updatedAt":9}),
            ))
            .expect(1)
            .mount(&s)
            .await;
        let r = client(&s)
            .put_space_layout(
                &[SpaceLayoutItem::Space { id: "1".into() }],
                &Default::default(),
                5,
            )
            .await
            .unwrap();
        // Écriture périmée : le serveur répond l'état courant, plus récent.
        assert_eq!(r.updated_at, 9);
    }

    fn invite_json(id: &str, status: &str) -> serde_json::Value {
        serde_json::json!({"id":id,"token":"t","name":"n","status":status,"maxUses":null,"usedCount":0,"expiresAt":null,"revokedAt":null,"createdBy":"1","createdByUsername":"a","createdAt":1,"lastRedeemedAt":null,"url":"https://h/register?invite=t"})
    }
    #[tokio::test]
    async fn instance_settings_get_and_patch() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/settings/instance"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(
                    serde_json::json!({"instanceName":"N","registrationOpen":false}),
                ),
            )
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("PATCH"))
            .and(path("/api/settings/instance"))
            .and(body_json(serde_json::json!({"registrationOpen":true})))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"instanceName":"N","registrationOpen":true})),
            )
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        assert_eq!(
            c.get_instance_settings().await.unwrap().registration_open,
            Some(false)
        );
        let mut p = serde_json::Map::new();
        p.insert("registrationOpen".into(), true.into());
        assert_eq!(
            c.patch_instance_settings(&p)
                .await
                .unwrap()
                .registration_open,
            Some(true)
        );
    }
    #[tokio::test]
    async fn admin_users_routes() {
        use wiremock::matchers::{body_json, query_param};
        let s = MockServer::start().await;
        Mock::given(method("GET")).and(path("/api/admin/users")).and(query_param("q", "al")).and(query_param("pageSize", "20")).and(query_param("showDeleted", "true"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"users":[{"id":"1","username":"alice","isAdmin":false,"isDeleted":false,"createdAt":1}],"total":1,"page":1,"pageSize":20}))).expect(1).mount(&s).await;
        Mock::given(method("PATCH"))
            .and(path("/api/admin/users/1/role"))
            .and(body_json(serde_json::json!({"isAdmin":true})))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/admin/users/1/reset-password"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"temporaryPassword":"pw"})),
            )
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/api/admin/users/1"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"success":true})),
            )
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        let q = AdminUserQuery {
            q: Some("al".into()),
            page_size: Some(20),
            show_deleted: true,
            ..Default::default()
        };
        assert_eq!(
            c.list_admin_users(&q).await.unwrap().users[0].username,
            "alice"
        );
        c.set_user_admin("1", true).await.unwrap();
        assert_eq!(
            c.reset_user_password("1").await.unwrap().temporary_password,
            "pw"
        );
        c.delete_admin_user("1").await.unwrap();
        assert!(c.delete_admin_user("..").await.is_err());
    }
    #[tokio::test]
    async fn admin_delete_user_owning_spaces_is_400() {
        let s = MockServer::start().await;
        Mock::given(method("DELETE")).and(path("/api/admin/users/1"))
            .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!({"error":"x","code":"user_owns_spaces","statusCode":400,"ownedSpaces":[{"id":"5","name":"S"}]}))).expect(1).mount(&s).await;
        assert!(matches!(
            client(&s).delete_admin_user("1").await,
            Err(TransportError::Api { status: 400, .. })
        ));
    }
    #[tokio::test]
    async fn invite_link_routes() {
        use wiremock::matchers::{body_json, query_param};
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/admin/invites"))
            .and(body_json(
                serde_json::json!({"name":"n","maxUses":5,"expiresAt":null}),
            ))
            .respond_with(ResponseTemplate::new(201).set_body_json(invite_json("1", "active")))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/admin/invites"))
            .and(query_param("status", "archived"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"invites":[invite_json("2","revoked")]})),
            )
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("PATCH"))
            .and(path("/api/admin/invites/1"))
            .and(body_json(serde_json::json!({"maxUses":null})))
            .respond_with(ResponseTemplate::new(200).set_body_json(invite_json("1", "active")))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/admin/invites/1/revoke"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"invite":invite_json("1","revoked")})),
            )
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/admin/invites/1/reinstate"))
            .and(body_json(serde_json::json!({})))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                serde_json::json!({"invite":invite_json("1","active"),"tokenRotated":true}),
            ))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("GET")).and(path("/api/admin/invites/1/redemptions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"redemptions":[{"id":"9","userId":null,"registrantUsername":"bob","currentUsername":null,"isDeleted":true,"redeemedAt":3}]}))).expect(1).mount(&s).await;
        Mock::given(method("DELETE"))
            .and(path("/api/admin/invites/1"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"success":true})),
            )
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        let made = c
            .create_invite_link(&CreateInvite {
                name: "n".into(),
                max_uses: Some(5),
                expires_at: None,
            })
            .await
            .unwrap();
        assert_eq!(made.status, "active");
        assert_eq!(
            c.list_invite_links(true).await.unwrap()[0].status,
            "revoked"
        );
        c.update_invite_link(
            "1",
            &UpdateInvite {
                max_uses: Some(None),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(c.revoke_invite_link("1").await.unwrap().status, "revoked");
        assert!(
            c.reinstate_invite_link("1", &ReinstateInvite::default())
                .await
                .unwrap()
                .token_rotated
        );
        assert!(c.invite_redemptions("1").await.unwrap()[0].is_deleted);
        c.delete_invite_link("1").await.unwrap();
    }
    #[tokio::test]
    async fn approval_request_routes() {
        let s = MockServer::start().await;
        Mock::given(method("GET")).and(path("/api/federation/approval-requests"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"requests":[{"id":"1","direction":"inbound","origin":"https://a.example","requestedAt":1,"expiresAt":2}]}))).expect(1).mount(&s).await;
        Mock::given(method("POST"))
            .and(path("/api/federation/approval-requests/1/approve"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                serde_json::json!({"success":true,"peerStatus":"awaiting_approval"}),
            ))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/federation/approval-requests/1/deny"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"success":true})),
            )
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        assert_eq!(
            c.list_approval_requests().await.unwrap()[0].origin,
            "https://a.example"
        );
        assert_eq!(
            c.approve_approval_request("1")
                .await
                .unwrap()
                .peer_status
                .as_deref(),
            Some("awaiting_approval")
        );
        c.deny_approval_request("1").await.unwrap();
    }
    #[tokio::test]
    async fn admin_writes_are_not_retried() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/federation/approval-requests/1/approve"))
            .respond_with(ResponseTemplate::new(503))
            .expect(1)
            .mount(&s)
            .await;
        assert!(client(&s).approve_approval_request("1").await.is_err());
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
    fn client(s: &MockServer) -> HttpClient {
        HttpClient::new(&s.uri(), "t")
            .unwrap()
            .with_token(Secret::new("tok".into()))
            .with_retry(RetryPolicy {
                max_retries: 2,
                base_delay: Duration::ZERO,
            })
    }
    fn space(id: &str) -> serde_json::Value {
        serde_json::json!({"id":id,"name":"S","ownerId":"2","createdAt":5})
    }
    #[tokio::test]
    async fn list_spaces_and_get_space() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/spaces"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!([space("1"), space("2")])),
            )
            .expect(1)
            .mount(&s)
            .await;
        let mut detail = space("1");
        detail["channels"] =
            serde_json::json!([{"id":"10","spaceId":"1","name":"g","type":"text"}]);
        Mock::given(method("GET"))
            .and(path("/api/spaces/1"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(ResponseTemplate::new(200).set_body_json(detail))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        assert_eq!(c.list_spaces().await.unwrap().len(), 2);
        let d = c.get_space("1").await.unwrap();
        assert_eq!((d.name.as_str(), d.channels.len()), ("S", 1));
    }
    #[tokio::test]
    async fn create_space_posts_name() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/spaces"))
            .and(header("authorization", "Bearer tok"))
            .and(body_json(serde_json::json!({"name":"Nouveau"})))
            .respond_with(ResponseTemplate::new(201).set_body_json(space("5")))
            .expect(1)
            .mount(&s)
            .await;
        assert_eq!(client(&s).create_space("Nouveau").await.unwrap().id, "5");
    }
    #[tokio::test]
    async fn list_channels_route() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/spaces/1/channels"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
                {"id":"10","spaceId":"1","name":"a","type":"text","position":0},
                {"id":"11","spaceId":"1","name":"b","type":"voice","position":1}])))
            .expect(1)
            .mount(&s)
            .await;
        let v = client(&s).list_channels("1").await.unwrap();
        assert_eq!(
            v.iter().map(|c| c.kind.as_str()).collect::<Vec<_>>(),
            ["text", "voice"]
        );
    }
    #[tokio::test]
    async fn channel_viewers_uses_route_and_preserves_api_errors() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/channels/10/viewers"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "channelId":"10","userIds":["1","8"]
            })))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/channels/11/viewers"))
            .respond_with(err(403, "missing_permission"))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/channels/12/viewers"))
            .respond_with(err(404, "channel_not_found"))
            .expect(1)
            .mount(&s)
            .await;

        let c = client(&s);
        let viewers = c.list_channel_viewers("10").await.unwrap();
        assert_eq!(viewers.channel_id, "10");
        assert_eq!(viewers.user_ids, ["1", "8"]);
        assert!(matches!(
            c.list_channel_viewers("11").await,
            Err(TransportError::Api { status: 403, .. })
        ));
        assert!(matches!(
            c.list_channel_viewers("12").await,
            Err(TransportError::Api { status: 404, .. })
        ));
    }
    #[tokio::test]
    async fn channel_override_sync_posts_version_and_parses_conflict() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/channels/10/overrides/sync"))
            .and(header("authorization", "Bearer tok"))
            .and(body_json(serde_json::json!({"version":"v1"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "success":true,"version":"v2"
            })))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/channels/11/overrides/sync"))
            .respond_with(err(409, "overrides_conflict"))
            .expect(1)
            .mount(&s)
            .await;

        let c = client(&s);
        let response = c.sync_channel_overrides("10", "v1").await.unwrap();
        assert!(response.success);
        assert_eq!(response.version, "v2");
        assert!(matches!(
            c.sync_channel_overrides("11", "stale").await,
            Err(TransportError::Api { status: 409, .. })
        ));
    }
    #[tokio::test]
    async fn create_channel_posts_name_and_type() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/spaces/1/channels"))
            .and(header("authorization", "Bearer tok"))
            .and(body_json(
                serde_json::json!({"name":"general","type":"text"}),
            ))
            .respond_with(ResponseTemplate::new(201).set_body_json(serde_json::json!({
                "id":"10","spaceId":"1","name":"general","type":"text","position":0
            })))
            .expect(1)
            .mount(&s)
            .await;
        let channel = client(&s)
            .create_channel("1", "general", "text")
            .await
            .unwrap();
        assert_eq!((channel.id.as_str(), channel.kind.as_str()), ("10", "text"));
    }
    #[tokio::test]
    async fn edit_message_patches_content() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path("/api/messages/8"))
            .and(header("authorization", "Bearer tok"))
            .and(body_json(serde_json::json!({"content":"nouveau"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(msg("8", "nouveau")))
            .expect(1)
            .mount(&s)
            .await;
        assert_eq!(
            client(&s)
                .edit_message("8", "nouveau")
                .await
                .unwrap()
                .content
                .as_deref(),
            Some("nouveau")
        );
    }
    #[tokio::test]
    async fn delete_message_route_and_404() {
        let s = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/api/messages/8"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"success":true})),
            )
            .up_to_n_times(1)
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/api/messages/9"))
            .respond_with(ResponseTemplate::new(404).set_body_json(
                serde_json::json!({"error":"x","code":"message_not_found","statusCode":404}),
            ))
            .expect(1)
            .mount(&s)
            .await; // 404 : une seule requête, aucune nouvelle tentative
        let c = client(&s);
        c.delete_message("8").await.unwrap();
        assert!(matches!(
            c.delete_message("9").await,
            Err(TransportError::Api { status: 404, .. })
        ));
    }
    #[tokio::test]
    async fn status_mapping_401_403_404_429_on_get() {
        let s = MockServer::start().await;
        for (p, st) in [("a", 401u16), ("b", 403), ("c", 404)] {
            Mock::given(method("GET"))
                .and(path(format!("/api/spaces/{p}")))
                .respond_with(
                    ResponseTemplate::new(st)
                        .set_body_json(serde_json::json!({"error":"e","code":"unauthorized"})),
                )
                .expect(1)
                .mount(&s)
                .await; // 4xx : jamais rejoué
        }
        Mock::given(method("GET"))
            .and(path("/api/spaces/d"))
            .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "9"))
            .expect(1)
            .mount(&s)
            .await; // 429 : jamais rejoué
        let c = client(&s);
        for (p, st) in [("a", 401u16), ("b", 403), ("c", 404)] {
            assert!(
                matches!(c.get_space(p).await, Err(TransportError::Api { status, .. }) if status == st)
            );
        }
        assert!(matches!(
            c.get_space("d").await,
            Err(TransportError::RateLimited { retry_after: 9 })
        ));
    }
    #[tokio::test]
    async fn get_retries_transient_5xx_then_succeeds() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/spaces"))
            .respond_with(ResponseTemplate::new(503))
            .up_to_n_times(2)
            .expect(2)
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/spaces"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
            .expect(1)
            .mount(&s)
            .await;
        assert!(client(&s).list_spaces().await.unwrap().is_empty());
    }
    #[tokio::test]
    async fn get_gives_up_after_max_retries() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/spaces"))
            .respond_with(ResponseTemplate::new(502))
            .expect(3)
            .mount(&s)
            .await; // 1 + 2 nouvelles tentatives
        assert!(matches!(
            client(&s).list_spaces().await,
            Err(TransportError::Api { status: 502, .. })
        ));
    }
    #[tokio::test]
    async fn writes_are_never_retried() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/channels/10/messages"))
            .respond_with(ResponseTemplate::new(503))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("PATCH"))
            .and(path("/api/messages/8"))
            .respond_with(ResponseTemplate::new(503))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        assert!(c.send_message("10", "a").await.is_err());
        assert!(c.edit_message("8", "a").await.is_err());
    }
    #[tokio::test]
    async fn network_error_is_retried_then_reported() {
        let c = HttpClient::new("http://127.0.0.1:1", "t")
            .unwrap()
            .with_retry(RetryPolicy {
                max_retries: 1,
                base_delay: Duration::ZERO,
            });
        assert!(matches!(
            c.list_spaces().await,
            Err(TransportError::Network(_))
        ));
    }
    fn dm(id: &str) -> serde_json::Value {
        serde_json::json!({"id":id,"federatedId":"f","ownerId":null,"createdAt":1,
            "members":[{"id":"7","username":"u","status":"online"},{"id":"8","username":"v","status":"offline"}],
            "lastMessage":null,"name":null,"icon":null,"metadataUpdatedAt":1})
    }

    #[tokio::test]
    async fn space_invite_route_and_error() {
        use bs_protocol::SpaceInviteTarget;
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST")).and(path("/api/dm/space-invite"))
            .and(body_json(serde_json::json!({"target":{"userId":"7"},"spaceId":"5","spaceInstanceOrigin":"","inviteCode":"abc"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"dmChannelId":"1","messageId":"2","message":dmmsg("2","{}")}))).expect(1).mount(&s).await;
        let req = SpaceInviteRequest {
            target: SpaceInviteTarget::Local {
                user_id: "7".into(),
            },
            space_id: "5".into(),
            space_instance_origin: String::new(),
            invite_code: "abc".into(),
        };
        let r = client(&s).send_space_invite(&req).await.unwrap();
        assert_eq!(
            (r.dm_channel_id.as_str(), r.message.id.as_str()),
            ("1", "2")
        );
        let s2 = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/dm/space-invite"))
            .respond_with(
                ResponseTemplate::new(400)
                    .set_body_json(serde_json::json!({"error":"not_a_friend"})),
            )
            .expect(1)
            .mount(&s2)
            .await;
        assert!(matches!(
            client(&s2).send_space_invite(&req).await,
            Err(TransportError::Api { status: 400, .. })
        ));
    }
    fn dmmsg(id: &str, content: &str) -> serde_json::Value {
        serde_json::json!({"id":id,"dmChannelId":"1","userId":"7","content":content,"createdAt":1,
            "user":{"id":"7","username":"u","status":"online"},"attachments":[],"embeds":[],"reactions":[]})
    }
    #[tokio::test]
    async fn list_dms_route() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/dm"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!([dm("1"), dm("2")])),
            )
            .expect(1)
            .mount(&s)
            .await;
        let v = client(&s).list_dms().await.unwrap();
        assert_eq!((v.len(), v[0].members.len()), (2, 2));
    }
    #[tokio::test]
    async fn create_dm_distinguishes_created_from_existing() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/dm"))
            .and(header("authorization", "Bearer tok"))
            .and(body_json(serde_json::json!({"userId":"8"})))
            .respond_with(ResponseTemplate::new(201).set_body_json(dm("1")))
            .up_to_n_times(1)
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/dm"))
            .respond_with(ResponseTemplate::new(200).set_body_json(dm("1")))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        let req = CreateDmRequest {
            user_id: Some("8".into()),
            ..Default::default()
        };
        assert!(c.create_dm(&req).await.unwrap().1);
        assert!(!c.create_dm(&req).await.unwrap().1);
    }
    #[tokio::test]
    async fn create_dm_maps_api_error() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/dm"))
            .respond_with(
                ResponseTemplate::new(403)
                    .set_body_json(serde_json::json!({"error":"x","code":"forbidden"})),
            )
            .expect(1)
            .mount(&s)
            .await;
        let req = CreateDmRequest {
            user_id: Some("8".into()),
            ..Default::default()
        };
        assert!(matches!(
            client(&s).create_dm(&req).await,
            Err(TransportError::Api { status: 403, .. })
        ));
    }
    #[tokio::test]
    async fn create_group_dm_route() {
        use bs_protocol::GroupDmUserIdentity;
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/dm/group"))
            .and(header("authorization", "Bearer tok"))
            .and(body_json(
                serde_json::json!({"users":[{"id":"8"},{"id":"9"}]}),
            ))
            .respond_with(ResponseTemplate::new(201).set_body_json(dm("3")))
            .expect(1)
            .mount(&s)
            .await;
        let id = |i: &str| GroupDmUserIdentity {
            id: i.into(),
            home_user_id: None,
            home_instance: None,
        };
        let req = CreateGroupDmRequest {
            users: vec![id("8"), id("9")],
            from_dm_channel_id: None,
        };
        assert_eq!(client(&s).create_group_dm(&req).await.unwrap().id, "3");
    }
    #[tokio::test]
    async fn list_dm_messages_uses_cursor() {
        use wiremock::matchers::query_param;
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/dm/1/messages"))
            .and(query_param("before", "50"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!([dmmsg("4", "a"), dmmsg("5", "b")])),
            )
            .expect(1)
            .mount(&s)
            .await;
        let v = client(&s)
            .list_dm_messages("1", Some("50"), None)
            .await
            .unwrap();
        assert_eq!(
            v.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            ["4", "5"]
        );
    }
    #[tokio::test]
    async fn send_edit_delete_dm_message_routes() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/dm/1/messages"))
            .and(header("authorization", "Bearer tok"))
            .and(body_json(serde_json::json!({"content":"salut"})))
            .respond_with(ResponseTemplate::new(201).set_body_json(dmmsg("6", "salut")))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("PATCH"))
            .and(path("/api/dm/messages/6"))
            .and(header("authorization", "Bearer tok"))
            .and(body_json(serde_json::json!({"content":"edit"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(dmmsg("6", "edit")))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/api/dm/messages/6"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"success":true})),
            )
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        assert_eq!(c.send_dm_message("1", "salut").await.unwrap().id, "6");
        assert_eq!(
            c.edit_dm_message("6", "edit")
                .await
                .unwrap()
                .content
                .as_deref(),
            Some("edit")
        );
        c.delete_dm_message("6").await.unwrap();
    }
    #[tokio::test]
    async fn dm_writes_are_not_retried_and_429_is_mapped() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/dm/1/messages"))
            .respond_with(ResponseTemplate::new(503))
            .up_to_n_times(1)
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/dm/1/messages"))
            .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "5"))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        assert!(matches!(
            c.send_dm_message("1", "a").await,
            Err(TransportError::Api { status: 503, .. })
        ));
        assert!(matches!(
            c.send_dm_message("1", "a").await,
            Err(TransportError::RateLimited { retry_after: 5 })
        ));
    }
    fn sp(id: &str) -> serde_json::Value {
        serde_json::json!({"id":id,"name":"S","ownerId":"2","createdAt":1,"channels":[]})
    }
    fn jr(status: &str) -> serde_json::Value {
        serde_json::json!({"id":"9","spaceId":"1","userId":"7","message":null,"status":status,
            "decidedBy":null,"createdAt":1,"decidedAt":null})
    }
    #[tokio::test]
    async fn create_invite_returns_code() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/spaces/1/invite"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"inviteCode":"a3f1b2c4"})),
            )
            .expect(1)
            .mount(&s)
            .await;
        assert_eq!(client(&s).create_invite("1").await.unwrap(), "a3f1b2c4");
    }
    #[tokio::test]
    async fn create_invite_maps_missing_permission() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/spaces/1/invite"))
            .respond_with(
                ResponseTemplate::new(403)
                    .set_body_json(serde_json::json!({"error":"x","code":"forbidden"})),
            )
            .expect(1)
            .mount(&s)
            .await;
        assert!(matches!(
            client(&s).create_invite("1").await,
            Err(TransportError::Api { status: 403, .. })
        ));
    }
    #[tokio::test]
    async fn join_by_code_posts_invite_code() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/spaces/join"))
            .and(header("authorization", "Bearer tok"))
            .and(body_json(serde_json::json!({"inviteCode":"ab12"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(sp("1")))
            .expect(1)
            .mount(&s)
            .await;
        assert_eq!(client(&s).join_by_code("ab12").await.unwrap().id, "1");
    }
    #[tokio::test]
    async fn join_by_code_unknown_is_404_and_not_retried() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/spaces/join"))
            .respond_with(
                ResponseTemplate::new(404)
                    .set_body_json(serde_json::json!({"error":"x","code":"invite_not_found"})),
            )
            .expect(1)
            .mount(&s)
            .await;
        assert!(matches!(
            client(&s).join_by_code("zz").await,
            Err(TransportError::Api { status: 404, .. })
        ));
    }
    #[tokio::test]
    async fn public_join_route() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/spaces/1/public-join"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(ResponseTemplate::new(200).set_body_json(sp("1")))
            .expect(1)
            .mount(&s)
            .await;
        assert_eq!(client(&s).public_join("1").await.unwrap().name, "S");
    }
    #[tokio::test]
    async fn request_join_sends_optional_message_and_reads_201() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/spaces/1/request-join"))
            .and(body_json(serde_json::json!({"message":"coucou"})))
            .respond_with(ResponseTemplate::new(201).set_body_json(jr("pending")))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/spaces/1/request-join"))
            .and(body_json(serde_json::json!({})))
            .respond_with(ResponseTemplate::new(201).set_body_json(jr("pending")))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        assert_eq!(
            c.request_join("1", Some("coucou")).await.unwrap().status,
            "pending"
        );
        c.request_join("1", None).await.unwrap();
    }
    #[tokio::test]
    async fn list_join_requests_with_status_filter() {
        use wiremock::matchers::query_param;
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/spaces/1/join-requests"))
            .and(query_param("status", "pending"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"requests":[jr("pending")]})),
            )
            .expect(1)
            .mount(&s)
            .await;
        let v = client(&s)
            .list_join_requests("1", Some("pending"))
            .await
            .unwrap();
        assert_eq!(v.len(), 1);
    }
    #[tokio::test]
    async fn decide_join_request_patches_action() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path("/api/spaces/1/join-requests/9"))
            .and(body_json(serde_json::json!({"action":"accept"})))
            .and(header("authorization", "Bearer tok"))
            .respond_with(ResponseTemplate::new(200).set_body_json(jr("accepted")))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("PATCH"))
            .and(path("/api/spaces/1/join-requests/9"))
            .and(body_json(serde_json::json!({"action":"decline"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(jr("declined")))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        assert_eq!(
            c.decide_join_request("1", "9", JoinDecision::Accept)
                .await
                .unwrap()
                .status,
            "accepted"
        );
        assert_eq!(
            c.decide_join_request("1", "9", JoinDecision::Decline)
                .await
                .unwrap()
                .status,
            "declined"
        );
    }
    #[tokio::test]
    async fn invite_preview_encodes_code_and_retries_gets() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/spaces/invite/a3f1b2c4/preview"))
            .respond_with(ResponseTemplate::new(503))
            .up_to_n_times(1)
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("GET")).and(path("/api/spaces/invite/a3f1b2c4/preview"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!(
                {"spaceId":"1","spaceName":"S","description":null,"icon":null,"avatarColor":null,"memberCount":4,"instanceName":"I","visibility":"request"})))
            .expect(1).mount(&s).await;
        let p = client(&s).invite_preview("a3f1b2c4").await.unwrap();
        assert_eq!(
            (p.member_count, p.visibility.as_deref()),
            (4, Some("request"))
        );
        // un code contenant « / » reste un seul segment (jamais une autre route)
        let u = client(&s)
            .url_segments(&["api", "spaces", "invite", "a/b?x#y", "preview"])
            .unwrap();
        assert_eq!(u.path(), "/api/spaces/invite/a%2Fb%3Fx%23y/preview");
        assert_eq!(u.query(), None);
    }
    #[tokio::test]
    async fn invite_preview_404() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/spaces/invite/nope/preview"))
            .respond_with(
                ResponseTemplate::new(404)
                    .set_body_json(serde_json::json!({"error":"x","code":"invite_not_found"})),
            )
            .expect(1)
            .mount(&s)
            .await;
        assert!(matches!(
            client(&s).invite_preview("nope").await,
            Err(TransportError::Api { status: 404, .. })
        ));
    }
    fn ban(uid: &str) -> serde_json::Value {
        serde_json::json!({"spaceId":"1","userId":uid,"reason":"spam","bannedBy":"2","createdAt":1,
            "user":{"id":uid,"username":"x","status":"offline"},"moderator":null})
    }
    fn ok() -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(serde_json::json!({"success":true}))
    }
    fn err(status: u16, code: &str) -> ResponseTemplate {
        ResponseTemplate::new(status)
            .set_body_json(serde_json::json!({"error":"x","code":code,"statusCode":status}))
    }
    #[tokio::test]
    async fn leave_and_kick_use_the_same_route() {
        let s = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/api/spaces/1/members/7"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(ok())
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/api/spaces/1/members/8"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(ok())
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        c.remove_member("1", "7").await.unwrap(); // quitter
        c.remove_member("1", "8").await.unwrap(); // exclure
    }
    #[tokio::test]
    async fn remove_member_error_codes_are_kept() {
        let s = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/api/spaces/1/members/7"))
            .respond_with(err(400, "space_owner_cannot_leave"))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/api/spaces/1/members/8"))
            .respond_with(err(403, "role_hierarchy"))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/api/spaces/1/members/9"))
            .respond_with(err(404, "member_not_found"))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        for (uid, st, code) in [
            ("7", 400u16, "space_owner_cannot_leave"),
            ("8", 403, "role_hierarchy"),
            ("9", 404, "member_not_found"),
        ] {
            match c.remove_member("1", uid).await {
                Err(TransportError::Api {
                    status,
                    code: Some(cd),
                    ..
                }) => assert_eq!((status, cd.as_str()), (st, code)),
                other => panic!("{other:?}"),
            }
        }
    }
    #[tokio::test]
    async fn ban_posts_user_and_reason() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/spaces/1/bans"))
            .and(header("authorization", "Bearer tok"))
            .and(body_json(serde_json::json!({"userId":"8","reason":"spam"})))
            .respond_with(ok())
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/spaces/1/bans"))
            .and(body_json(serde_json::json!({"userId":"9"})))
            .respond_with(err(409, "already_banned"))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        c.ban_member("1", "8", Some("spam")).await.unwrap();
        assert!(matches!(c.ban_member("1", "9", None).await,
            Err(TransportError::Api { status: 409, code: Some(cd), .. }) if cd.as_str() == "already_banned"));
    }
    #[tokio::test]
    async fn unban_route_and_404() {
        let s = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/api/spaces/1/bans/8"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(ok())
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/api/spaces/1/bans/9"))
            .respond_with(err(404, "ban_not_found"))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        c.unban_member("1", "8").await.unwrap();
        assert!(matches!(
            c.unban_member("1", "9").await,
            Err(TransportError::Api { status: 404, .. })
        ));
    }
    #[tokio::test]
    async fn list_bans_parses_and_handles_403() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/spaces/1/bans"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!([ban("8"), ban("9")])),
            )
            .up_to_n_times(1)
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/spaces/1/bans"))
            .respond_with(err(403, "missing_permission"))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        let v = c.list_bans("1").await.unwrap();
        assert_eq!(
            (
                v.len(),
                v[0].reason.as_deref(),
                v[0].user.as_ref().map(|u| u.id.as_str())
            ),
            (2, Some("spam"), Some("8"))
        );
        assert!(matches!(
            c.list_bans("1").await,
            Err(TransportError::Api { status: 403, .. })
        ));
    }
    #[tokio::test]
    async fn membership_writes_are_not_retried_and_ids_are_encoded() {
        let s = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/api/spaces/1/members/8"))
            .respond_with(ResponseTemplate::new(503))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/spaces/1/bans"))
            .respond_with(ResponseTemplate::new(503))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        assert!(c.remove_member("1", "8").await.is_err());
        assert!(c.ban_member("1", "8", None).await.is_err());
        let u = c
            .url_segments(&["api", "spaces", "1", "members", "../x"])
            .unwrap();
        assert_eq!(u.path(), "/api/spaces/1/members/..%2Fx");
    }
    #[tokio::test]
    async fn dot_segments_are_refused_before_any_request() {
        // `members/..` serait normalisé en `/api/spaces/1` : un DELETE supprimerait l'espace.
        let s = MockServer::start().await;
        let c = client(&s);
        assert!(matches!(
            c.remove_member("1", "..").await,
            Err(TransportError::Decode(_))
        ));
        assert!(matches!(
            c.unban_member("1", ".").await,
            Err(TransportError::Decode(_))
        ));
        assert!(matches!(
            c.delete_message("..").await,
            Err(TransportError::Decode(_))
        ));
        assert!(matches!(
            c.get_space("a?b").await,
            Err(TransportError::Decode(_))
        ));
        assert!(s.received_requests().await.unwrap().is_empty());
    }
    fn role(id: &str, pos: i32) -> serde_json::Value {
        serde_json::json!({"id":id,"spaceId":"1","name":"R","color":"#fff","position":pos,"isEveryone":false,"createdAt":1})
    }
    #[tokio::test]
    async fn list_roles_comes_from_space_detail() {
        let s = MockServer::start().await;
        let mut d = space("1");
        d["roles"] = serde_json::json!([role("1", 0), role("5", 2)]);
        Mock::given(method("GET"))
            .and(path("/api/spaces/1"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(ResponseTemplate::new(200).set_body_json(d))
            .expect(1)
            .mount(&s)
            .await;
        let v = client(&s).list_roles("1").await.unwrap();
        assert_eq!(v.iter().map(|r| r.position).collect::<Vec<_>>(), [0, 2]);
        assert!(v[1].permissions.is_none());
    }
    #[tokio::test]
    async fn create_role_posts_and_reads_201() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/spaces/1/roles"))
            .and(header("authorization", "Bearer tok"))
            .and(body_json(
                serde_json::json!({"name":"Mod","color":"#ff0000","permissions":"2048"}),
            ))
            .respond_with(ResponseTemplate::new(201).set_body_json(role("5", 1)))
            .expect(1)
            .mount(&s)
            .await;
        let req = CreateRoleRequest {
            name: "Mod".into(),
            color: Some("#ff0000".into()),
            permissions: Some("2048".into()),
        };
        assert_eq!(client(&s).create_role("1", &req).await.unwrap().id, "5");
    }
    #[tokio::test]
    async fn update_role_patches_with_version_and_maps_conflict() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("PATCH")).and(path("/api/spaces/1/roles/5")).and(header("authorization", "Bearer tok"))
            .and(body_json(serde_json::json!({"name":"Chef","permissions":"4","permissionsVersion":"614b71f60107835e"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(role("5", 1))).expect(1).mount(&s).await;
        Mock::given(method("PATCH"))
            .and(path("/api/spaces/1/roles/6"))
            .respond_with(err(409, "role_permissions_conflict"))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        let req = UpdateRoleRequest {
            name: Some("Chef".into()),
            permissions: Some("4".into()),
            permissions_version: Some(bs_protocol::permissions::role_permissions_version(Some(
                "1024",
            ))),
            ..Default::default()
        };
        c.update_role("1", "5", &req).await.unwrap();
        assert!(matches!(
            c.update_role("1", "6", &req).await,
            Err(TransportError::Api { status: 409, .. })
        ));
    }
    #[tokio::test]
    async fn delete_role_route_and_everyone_refusal() {
        let s = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/api/spaces/1/roles/5"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(ok())
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/api/spaces/1/roles/1"))
            .respond_with(err(400, "everyone_role_not_deletable"))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        c.delete_role("1", "5").await.unwrap();
        assert!(matches!(
            c.delete_role("1", "1").await,
            Err(TransportError::Api { status: 400, .. })
        ));
    }
    #[tokio::test]
    async fn assign_and_unassign_role_routes() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/spaces/1/members/8/roles"))
            .and(header("authorization", "Bearer tok"))
            .and(body_json(serde_json::json!({"roleId":"5"})))
            .respond_with(ok())
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/api/spaces/1/members/8/roles/5"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(ok())
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/spaces/1/members/9/roles"))
            .respond_with(err(403, "role_hierarchy"))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        c.assign_role("1", "8", "5").await.unwrap();
        c.unassign_role("1", "8", "5").await.unwrap();
        assert!(matches!(c.assign_role("1", "9", "5").await,
            Err(TransportError::Api { status: 403, code: Some(cd), .. }) if cd.as_str() == "role_hierarchy"));
    }
    #[tokio::test]
    async fn overrides_list_put_delete() {
        use wiremock::matchers::{body_json, query_param};
        let s = MockServer::start().await;
        Mock::given(method("GET")).and(path("/api/channels/10/overrides")).and(header("authorization", "Bearer tok"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
                {"channelId":"10","targetType":"role","targetId":"5","allow":"1024","deny":"2","version":"f92e8d67b2e684ee"}])))
            .expect(1).mount(&s).await;
        Mock::given(method("PUT")).and(path("/api/channels/10/overrides")).and(header("authorization", "Bearer tok"))
            .and(body_json(serde_json::json!({"targetType":"member","targetId":"8","allow":"0","deny":"1024","version":"none"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"success":true,"version":"abc"})))
            .expect(1).mount(&s).await;
        Mock::given(method("DELETE"))
            .and(path("/api/channels/10/overrides/role/5"))
            .and(query_param("version", "v1"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(ok())
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/api/channels/10/overrides/role/6"))
            .respond_with(err(409, "overrides_conflict"))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        let list = c.list_overrides("10").await.unwrap();
        assert_eq!(
            list[0].version,
            Some(bs_protocol::permissions::override_version(Some((
                "1024", "2"
            ))))
        );
        let body = OverridePutBody {
            target_type: OverrideTarget::Member,
            target_id: "8".into(),
            allow: "0".into(),
            deny: "1024".into(),
            version: Some(bs_protocol::permissions::NO_OVERRIDE_VERSION.into()),
        };
        assert_eq!(
            c.put_override("10", &body)
                .await
                .unwrap()
                .version
                .as_deref(),
            Some("abc")
        );
        c.delete_override("10", OverrideTarget::Role, "5", Some("v1"))
            .await
            .unwrap();
        assert!(matches!(
            c.delete_override("10", OverrideTarget::Role, "6", None)
                .await,
            Err(TransportError::Api { status: 409, .. })
        ));
    }
    #[tokio::test]
    async fn override_read_denied_without_manage_roles() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/channels/10/overrides"))
            .respond_with(err(403, "missing_permission"))
            .expect(1)
            .mount(&s)
            .await;
        assert!(matches!(
            client(&s).list_overrides("10").await,
            Err(TransportError::Api { status: 403, .. })
        ));
    }
    #[tokio::test]
    async fn role_writes_are_not_retried_and_ids_checked() {
        let s = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path("/api/spaces/1/roles/5"))
            .respond_with(ResponseTemplate::new(503))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("PUT"))
            .and(path("/api/channels/10/overrides"))
            .respond_with(ResponseTemplate::new(503))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        let up = UpdateRoleRequest {
            name: Some("x".into()),
            ..Default::default()
        };
        assert!(c.update_role("1", "5", &up).await.is_err());
        let body = OverridePutBody {
            target_type: OverrideTarget::Role,
            target_id: "5".into(),
            allow: "0".into(),
            deny: "0".into(),
            version: None,
        };
        assert!(c.put_override("10", &body).await.is_err());
        assert!(matches!(
            c.delete_role("1", "..").await,
            Err(TransportError::Decode(_))
        ));
        assert!(matches!(
            c.unassign_role("1", "8", ".").await,
            Err(TransportError::Decode(_))
        ));
        assert!(matches!(
            c.delete_override("10", OverrideTarget::Role, "..", None)
                .await,
            Err(TransportError::Decode(_))
        ));
    }
    #[tokio::test]
    async fn send_message_with_attachments_posts_ids() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST")).and(path("/api/channels/10/messages")).and(header("authorization", "Bearer tok"))
            .and(body_json(serde_json::json!({"content":"","attachments":["9"]})))
            .respond_with(ResponseTemplate::new(201).set_body_json({
                let mut m = msg("8", "");
                m["attachments"] = serde_json::json!([{"id":"9","messageId":"8","filename":"9.png","originalName":"a.png","mimetype":"image/png","size":3,"createdAt":1}]);
                m
            })).expect(1).mount(&s).await;
        let m = client(&s)
            .send_message_with("10", "", &["9".to_string()])
            .await
            .unwrap();
        assert_eq!(
            (m.attachments.len(), m.attachments[0].filename.as_str()),
            (1, "9.png")
        );
    }
    #[tokio::test]
    async fn send_dm_message_with_attachments_posts_ids() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/dm/1/messages"))
            .and(body_json(
                serde_json::json!({"content":"voir","attachments":["9","10"]}),
            ))
            .respond_with(ResponseTemplate::new(201).set_body_json(dmmsg("6", "voir")))
            .expect(1)
            .mount(&s)
            .await;
        let ids = ["9".to_string(), "10".to_string()];
        assert_eq!(
            client(&s)
                .send_dm_message_with("1", "voir", &ids)
                .await
                .unwrap()
                .id,
            "6"
        );
    }

    #[tokio::test]
    async fn livekit_token_channel_and_dm() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/livekit/token"))
            .and(header("authorization", "Bearer tok"))
            .and(body_json(serde_json::json!({"channelId":"5"})))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"token":"a.b.c","url":"wss://lk"})),
            )
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/livekit/token"))
            .and(body_json(serde_json::json!({"dmChannelId":"6"})))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"token":"d.e.f","url":"wss://lk"})),
            )
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        let r = c
            .livekit_token(&LiveKitTarget::ChannelId("5".into()))
            .await
            .unwrap();
        assert_eq!((r.token.as_str(), r.url.as_str()), ("a.b.c", "wss://lk"));
        let r = c
            .livekit_token(&LiveKitTarget::DmChannelId("6".into()))
            .await
            .unwrap();
        assert_eq!(r.token, "d.e.f");
    }
    #[tokio::test]
    async fn livekit_token_errors_are_mapped_and_not_retried() {
        for (status, code) in [
            (403, "voice_connect_forbidden"),
            (403, "not_dm_member"),
            (404, "channel_not_found"),
            (503, "voice_disabled"),
            (400, "validation_failed"),
        ] {
            let s = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/api/livekit/token"))
                .respond_with(
                    ResponseTemplate::new(status)
                        .set_body_json(serde_json::json!({"error":"x","code":code})),
                )
                .expect(1)
                .mount(&s)
                .await;
            match client(&s)
                .livekit_token(&LiveKitTarget::ChannelId("5".into()))
                .await
            {
                Err(TransportError::Api {
                    status: st,
                    code: Some(c),
                    ..
                }) => {
                    assert_eq!((st, c.as_str()), (status, code));
                }
                other => panic!("{status} {code}: {other:?}"),
            }
        }
    }

    fn friend_json(id: &str) -> serde_json::Value {
        serde_json::json!({"id":id,"username":"bob","status":"online","createdAt":1,"addedAt":9})
    }
    #[tokio::test]
    async fn friends_and_requests_lists() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/social/friends"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!([friend_json("3")])),
            )
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/social/requests"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
                {"id":"9","fromId":"1","toId":"2","status":"pending","createdAt":5}])))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        let f = c.list_friends().await.unwrap();
        assert_eq!((f[0].user.id.as_str(), f[0].added_at), ("3", 9));
        assert_eq!(c.list_friend_requests().await.unwrap()[0].to_id, "2");
    }
    #[tokio::test]
    async fn send_friend_request_posts_and_returns_id() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/social/requests"))
            .and(body_json(serde_json::json!({"username":"bob@x.org"})))
            .respond_with(
                ResponseTemplate::new(201)
                    .set_body_json(serde_json::json!({"success":true,"requestId":"77"})),
            )
            .expect(1)
            .mount(&s)
            .await;
        assert_eq!(
            client(&s)
                .send_friend_request(&SendFriendRequest::username("bob@x.org"))
                .await
                .unwrap(),
            "77"
        );
    }
    #[tokio::test]
    async fn send_friend_request_errors_not_retried() {
        for (status, code) in [
            (404, "user_not_found"),
            (400, "cannot_friend_self"),
            (400, "already_friends"),
            (400, "friend_request_pending"),
            (409, "incoming_request_exists"),
        ] {
            let s = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/api/social/requests"))
                .respond_with(
                    ResponseTemplate::new(status)
                        .set_body_json(serde_json::json!({"error":"x","code":code})),
                )
                .expect(1)
                .mount(&s)
                .await;
            match client(&s)
                .send_friend_request(&SendFriendRequest::username("b"))
                .await
            {
                Err(TransportError::Api {
                    status: st,
                    code: Some(c),
                    ..
                }) => assert_eq!((st, c.as_str()), (status, code)),
                other => panic!("{code}: {other:?}"),
            }
        }
    }
    #[tokio::test]
    async fn respond_cancel_and_remove_routes() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path("/api/social/requests/9"))
            .and(body_json(serde_json::json!({"status":"accepted"})))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"success":true})),
            )
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("PATCH"))
            .and(path("/api/social/requests/8"))
            .and(body_json(serde_json::json!({"status":"declined"})))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"success":true})),
            )
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/api/social/requests/7"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"success":true})),
            )
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/api/social/friends/3"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"success":true})),
            )
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        c.respond_friend_request("9", true).await.unwrap();
        c.respond_friend_request("8", false).await.unwrap();
        c.cancel_friend_request("7").await.unwrap();
        c.remove_friend("3").await.unwrap();
    }
    #[tokio::test]
    async fn friend_route_ids_cannot_hijack_the_path() {
        let s = MockServer::start().await;
        let c = client(&s);
        assert!(c.remove_friend("..").await.is_err());
        assert!(c.cancel_friend_request("").await.is_err());
        assert!(s.received_requests().await.unwrap().is_empty());
    }
    #[tokio::test]
    async fn discover_query_and_response() {
        use wiremock::matchers::query_param;
        let s = MockServer::start().await;
        Mock::given(method("GET")).and(path("/api/social/discover"))
            .and(query_param("q", "a b")).and(query_param("limit", "10")).and(query_param("offset", "20"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"users":[
                {"id":"1","username":"a","mutualFriendCount":2,"mutualSpaceCount":0,"relationship":"none"}],"total":41})))
            .expect(1).mount(&s).await;
        let r = client(&s)
            .discover_users(Some("a b"), Some(10), Some(20))
            .await
            .unwrap();
        assert_eq!((r.total, r.users[0].mutual_friend_count), (41, 2));
    }
    #[tokio::test]
    async fn discover_without_params_has_no_query() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/social/discover"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"users":[],"total":0})),
            )
            .expect(1)
            .mount(&s)
            .await;
        client(&s).discover_users(None, None, None).await.unwrap();
        assert_eq!(s.received_requests().await.unwrap()[0].url.query(), None);
    }
    #[tokio::test]
    async fn mutuals_route_with_optional_home_id() {
        use wiremock::matchers::query_param;
        let s = MockServer::start().await;
        Mock::given(method("GET")).and(path("/api/users/5/mutuals")).and(query_param("homeUserId", "h1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "mutualFriends":[friend_json("3")],"mutualSpaces":[{"id":"1","name":"S","icon":null,"avatarColor":null}]})))
            .expect(1).mount(&s).await;
        let m = client(&s).mutuals("5", Some("h1")).await.unwrap();
        assert_eq!(
            (m.mutual_friends.len(), m.mutual_spaces[0].id.as_str()),
            (1, "1")
        );
    }

    #[tokio::test]
    async fn search_channel_sends_filters_and_parses() {
        use wiremock::matchers::query_param;
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/channels/10/search"))
            .and(header("authorization", "Bearer tok"))
            .and(query_param("q", "à voir"))
            .and(query_param("has", "image"))
            .and(query_param("offset", "25"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "results":[msg("5","à voir")],"totalCount":60})))
            .expect(1)
            .mount(&s)
            .await;
        let f = SearchFilters {
            q: Some("à voir".into()),
            has: Some(bs_protocol::HasFilter::Image),
            offset: Some(25),
            ..Default::default()
        };
        let r = client(&s).search_channel("10", &f).await.unwrap();
        assert_eq!((r.results[0].id.as_str(), r.total_count), ("5", 60));
    }
    #[tokio::test]
    async fn search_dm_route_and_forbidden() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/dm/1/search"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"results":[dmmsg("6","x")],"totalCount":1})),
            )
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/dm/2/search"))
            .respond_with(
                ResponseTemplate::new(403)
                    .set_body_json(serde_json::json!({"error":"x","code":"not_dm_member"})),
            )
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        assert_eq!(
            c.search_dm("1", &SearchFilters::text("x"))
                .await
                .unwrap()
                .results[0]
                .id,
            "6"
        );
        assert!(matches!(
            c.search_dm("2", &SearchFilters::default()).await,
            Err(TransportError::Api { status: 403, .. })
        ));
    }
    #[tokio::test]
    async fn around_routes() {
        use wiremock::matchers::query_param;
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/channels/10/messages/around"))
            .and(query_param("messageId", "5"))
            .and(query_param("limit", "20"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!([msg("4", "a"), msg("5", "b")])),
            )
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/dm/1/messages/around"))
            .and(query_param("messageId", "6"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!([dmmsg("6", "x")])),
            )
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/channels/10/messages/around"))
            .and(query_param("messageId", "999"))
            .respond_with(
                ResponseTemplate::new(404)
                    .set_body_json(serde_json::json!({"error":"x","code":"message_not_found"})),
            )
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        assert_eq!(
            c.messages_around("10", "5", Some(20)).await.unwrap().len(),
            2
        );
        assert_eq!(c.dm_messages_around("1", "6", None).await.unwrap().len(), 1);
        match c.messages_around("10", "999", None).await {
            Err(TransportError::Api {
                status: 404,
                code: Some(code),
                ..
            }) => assert_eq!(code.as_str(), "message_not_found"),
            other => panic!("{other:?}"),
        }
    }
    #[tokio::test]
    async fn search_ids_cannot_hijack_the_path() {
        let s = MockServer::start().await;
        assert!(client(&s)
            .search_channel("..", &SearchFilters::default())
            .await
            .is_err());
        assert!(client(&s).messages_around("", "5", None).await.is_err());
        assert!(s.received_requests().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn set_status_patches_me() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path("/api/users/@me"))
            .and(header("authorization", "Bearer tok"))
            .and(body_json(serde_json::json!({"status":"dnd"})))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"id":"1","username":"u","status":"dnd"})),
            )
            .expect(1)
            .mount(&s)
            .await;
        client(&s)
            .set_status(bs_protocol::ChosenStatus::Dnd)
            .await
            .unwrap();
    }
    #[tokio::test]
    async fn set_status_error_not_retried() {
        let s = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path("/api/users/@me"))
            .respond_with(ResponseTemplate::new(503))
            .expect(1)
            .mount(&s)
            .await;
        assert!(client(&s)
            .set_status(bs_protocol::ChosenStatus::Online)
            .await
            .is_err());
    }

    fn setting_json(space: &str, ch: Option<&str>) -> serde_json::Value {
        serde_json::json!({"spaceId":space,"channelId":ch,"level":"nothing","muted":false,"mutedUntil":null,"updatedAt":5})
    }
    #[tokio::test]
    async fn notification_settings_list_and_patch() {
        use bs_protocol::{MuteDuration, NotificationLevel};
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/users/@me/notification-settings"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"settings":[setting_json("1", None)]})),
            )
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("PATCH"))
            .and(path("/api/spaces/1/notification-settings"))
            .and(body_json(
                serde_json::json!({"level":"nothing","mute":"1h","suppressRoles":true}),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(setting_json("1", None)))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("PATCH"))
            .and(path("/api/channels/7/notification-settings"))
            .and(body_json(serde_json::json!({"level":null})))
            .respond_with(ResponseTemplate::new(200).set_body_json(setting_json("1", Some("7"))))
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        assert_eq!(c.list_notification_settings().await.unwrap().len(), 1);
        let body = UpdateNotificationSetting {
            level: Some(Some(NotificationLevel::Nothing)),
            mute: Some(Some(MuteDuration::OneHour)),
            suppress_roles: Some(true),
            ..Default::default()
        };
        assert_eq!(
            c.update_space_notifications("1", &body)
                .await
                .unwrap()
                .space_id,
            "1"
        );
        let clear = UpdateNotificationSetting {
            level: Some(None),
            ..Default::default()
        };
        assert_eq!(
            c.update_channel_notifications("7", &clear)
                .await
                .unwrap()
                .channel_id
                .as_deref(),
            Some("7")
        );
    }
    #[tokio::test]
    async fn notification_patch_refuses_local_misuse_without_request() {
        let s = MockServer::start().await;
        let c = client(&s);
        let sup = UpdateNotificationSetting {
            suppress_everyone: Some(true),
            ..Default::default()
        };
        assert!(c.update_channel_notifications("7", &sup).await.is_err());
        assert!(c
            .update_space_notifications("1", &UpdateNotificationSetting::default())
            .await
            .is_err());
        assert!(c.update_space_notifications("..", &sup).await.is_err());
        assert!(s.received_requests().await.unwrap().is_empty());
    }
    #[tokio::test]
    async fn notification_patch_server_validation_error_surfaces() {
        let s = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path("/api/spaces/1/notification-settings"))
            .respond_with(
                ResponseTemplate::new(400)
                    .set_body_json(serde_json::json!({"error":"x","code":"validation_failed"})),
            )
            .expect(1)
            .mount(&s)
            .await;
        let body = UpdateNotificationSetting {
            suppress_roles: Some(true),
            ..Default::default()
        };
        assert!(matches!(
            client(&s).update_space_notifications("1", &body).await,
            Err(TransportError::Api { status: 400, .. })
        ));
    }

    #[tokio::test]
    async fn federation_registry_get_and_put() {
        use wiremock::matchers::body_json;
        let s = MockServer::start().await;
        Mock::given(method("GET")).and(path("/api/users/@me/federation-registry")).and(header("authorization", "Bearer tok"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"registry":[{"origin":"https://o.example","label":"O","username":"u@n","remoteUserId":"9","status":"connected","addedAt":1,"lastConnectedAt":2,"disconnectedAt":null,"errorMessage":null}],"updatedAt":10})))
            .expect(1).mount(&s).await;
        Mock::given(method("PUT"))
            .and(path("/api/users/@me/federation-registry"))
            .and(body_json(serde_json::json!({"registry":[],"updatedAt":11})))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"ok":true,"updatedAt":11})),
            )
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        let (reg, at) = c.get_federation_registry().await.unwrap();
        assert_eq!((reg[0].origin.as_str(), at), ("https://o.example", 10));
        c.put_federation_registry(&[], 11).await.unwrap();
    }
    #[tokio::test]
    async fn federation_registry_put_conflict_is_not_retried() {
        let s = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(path("/api/users/@me/federation-registry"))
            .respond_with(
                ResponseTemplate::new(409).set_body_json(serde_json::json!({"error":"stale"})),
            )
            .expect(1)
            .mount(&s)
            .await;
        assert!(matches!(
            client(&s).put_federation_registry(&[], 1).await,
            Err(TransportError::Api { status: 409, .. })
        ));
    }
    #[tokio::test]
    async fn peering_routes() {
        use wiremock::matchers::query_param;
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/federation/peering-subscriptions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                serde_json::json!({"subscriptions":[{"id":"1","peerOrigin":"https://p.example"}]}),
            ))
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/api/federation/peering-subscriptions/1"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"success":true})),
            )
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("GET")).and(path("/api/federation/peering-notifications")).and(query_param("unread", "1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"notifications":[{"id":"2","kind":"approved","peerOrigin":"https://p.example"}]}))).expect(1).mount(&s).await;
        Mock::given(method("POST"))
            .and(path("/api/federation/peering-notifications/2/read"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"success":true})),
            )
            .expect(1)
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/federation/peering-notifications/read-all"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"success":true,"count":3})),
            )
            .expect(1)
            .mount(&s)
            .await;
        let c = client(&s);
        assert_eq!(
            c.list_peering_subscriptions().await.unwrap()[0].peer_origin,
            "https://p.example"
        );
        c.cancel_peering_subscription("1").await.unwrap();
        assert_eq!(
            c.list_peering_notifications(true).await.unwrap()[0].kind,
            "approved"
        );
        c.mark_peering_notification_read("2").await.unwrap();
        assert_eq!(c.mark_all_peering_notifications_read().await.unwrap(), 3);
        assert!(c.cancel_peering_subscription("..").await.is_err());
    }
}
