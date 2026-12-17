//! Appels DM : état local des appels connus et construction des événements client.
//! Le serveur est l'autorité (WS uniquement : `dm_call_start|accept|reject|end`, aucune route
//! REST). Un appel est désigné par l'ID du DM ou, s'il est fédéré sans DM local, par
//! `federatedCallId` (`dmCallEventIsOurs`, voice.md).
use bs_protocol::{ClientEvent, Snowflake};
use std::sync::{Arc, RwLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallState {
    Ringing,
    Active,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DmCall {
    pub dm_id: Option<Snowflake>,
    pub federated_id: Option<String>,
    pub caller_id: Snowflake,
    pub caller_name: String,
    pub state: CallState,
    /// `true` : appel lancé par cet utilisateur.
    pub outgoing: bool,
}

#[derive(Clone, Default)]
pub struct DmCallStore(Arc<RwLock<Vec<DmCall>>>);

fn matches(c: &DmCall, dm: Option<Snowflake>, fed: Option<&str>) -> bool {
    (dm.is_some() && c.dm_id == dm) || (fed.is_some() && c.federated_id.as_deref() == fed)
}

impl DmCallStore {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn clear(&self) {
        self.0.write().unwrap().clear();
    }
    pub fn list(&self) -> Vec<DmCall> {
        self.0.read().unwrap().clone()
    }
    pub fn find(&self, dm: Option<Snowflake>, fed: Option<&str>) -> Option<DmCall> {
        self.0
            .read()
            .unwrap()
            .iter()
            .find(|c| matches(c, dm, fed))
            .cloned()
    }
    /// Ajoute ou remplace l'appel désigné par le même DM / ID fédéré.
    pub fn upsert(&self, call: DmCall) {
        let mut g = self.0.write().unwrap();
        match g
            .iter_mut()
            .find(|c| matches(c, call.dm_id, call.federated_id.as_deref()))
        {
            Some(c) => {
                // Un ID absent de l'événement ne doit pas effacer celui déjà connu.
                let (d, f) = (
                    c.dm_id.or(call.dm_id),
                    c.federated_id.clone().or(call.federated_id.clone()),
                );
                *c = call;
                c.dm_id = d;
                c.federated_id = f;
            }
            None => g.push(call),
        }
    }
    /// Enregistre l'appel que cet utilisateur vient de lancer : le serveur n'envoie aucun écho
    /// à l'appelant avant `dm_call_accepted`.
    pub fn begin_outgoing(&self, dm: Snowflake, me: Snowflake, my_name: &str) {
        self.upsert(DmCall {
            dm_id: Some(dm),
            federated_id: None,
            caller_id: me,
            caller_name: my_name.to_owned(),
            state: CallState::Ringing,
            outgoing: true,
        });
    }
    /// `ringing → active` ; sans effet si l'appel est inconnu. `true` si un appel a changé.
    pub fn activate(&self, dm: Option<Snowflake>, fed: Option<&str>) -> bool {
        let mut g = self.0.write().unwrap();
        match g.iter_mut().find(|c| matches(c, dm, fed)) {
            Some(c) if c.state != CallState::Active => {
                c.state = CallState::Active;
                true
            }
            _ => false,
        }
    }
    pub fn remove(&self, dm: Option<Snowflake>, fed: Option<&str>) -> bool {
        let mut g = self.0.write().unwrap();
        let n = g.len();
        g.retain(|c| !matches(c, dm, fed));
        g.len() != n
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallError {
    /// Appel inconnu localement.
    UnknownCall,
    /// Accepter/refuser un appel que l'on a soi-même lancé.
    OwnCall,
    /// Accepter/refuser un appel déjà actif (rejoindre = `accept`, refuser n'a plus de sens).
    NotRinging,
    /// Un appel est déjà en cours dans ce DM.
    AlreadyInCall,
}

/// `dm_call_start`. Refusé localement si le DM a déjà un appel connu ; le serveur gère le cas
/// « appel en cours » en rejoignant l'appel d'un membre absent, donc `AlreadyInCall` n'est
/// qu'un garde-fou de confort pour ne pas sonner deux fois.
pub fn start_event(calls: &DmCallStore, dm: Snowflake) -> Result<ClientEvent, CallError> {
    if calls.find(Some(dm), None).is_some() {
        return Err(CallError::AlreadyInCall);
    }
    Ok(ClientEvent::DmCallStart {
        dm_channel_id: dm.to_string(),
    })
}

fn ids(c: &DmCall) -> (Option<String>, Option<String>) {
    (c.dm_id.map(|d| d.to_string()), c.federated_id.clone())
}

/// `dm_call_accept` : répond à une sonnerie, ou rejoint un appel actif (retardataire).
pub fn accept_event(
    calls: &DmCallStore,
    dm: Option<Snowflake>,
    fed: Option<&str>,
) -> Result<ClientEvent, CallError> {
    let c = calls.find(dm, fed).ok_or(CallError::UnknownCall)?;
    if c.outgoing {
        return Err(CallError::OwnCall);
    }
    let (dm_channel_id, federated_call_id) = ids(&c);
    Ok(ClientEvent::DmCallAccept {
        dm_channel_id,
        federated_call_id,
    })
}

/// `dm_call_reject` : seulement pour un appel entrant qui sonne (le serveur ignore le reste).
pub fn reject_event(
    calls: &DmCallStore,
    dm: Option<Snowflake>,
    fed: Option<&str>,
) -> Result<ClientEvent, CallError> {
    let c = calls.find(dm, fed).ok_or(CallError::UnknownCall)?;
    if c.outgoing {
        return Err(CallError::OwnCall);
    }
    if c.state != CallState::Ringing {
        return Err(CallError::NotRinging);
    }
    let (dm_channel_id, federated_call_id) = ids(&c);
    Ok(ClientEvent::DmCallReject {
        dm_channel_id,
        federated_call_id,
    })
}

/// `dm_call_end` : raccrocher (ou annuler un appel sortant qui sonne).
pub fn end_event(
    calls: &DmCallStore,
    dm: Option<Snowflake>,
    fed: Option<&str>,
) -> Result<ClientEvent, CallError> {
    let c = calls.find(dm, fed).ok_or(CallError::UnknownCall)?;
    let (dm_channel_id, federated_call_id) = ids(&c);
    Ok(ClientEvent::DmCallEnd {
        dm_channel_id,
        federated_call_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(n: u64) -> Snowflake {
        Snowflake::parse(&n.to_string()).unwrap()
    }
    fn call(dm: Option<u64>, fed: Option<&str>, outgoing: bool, state: CallState) -> DmCall {
        DmCall {
            dm_id: dm.map(s),
            federated_id: fed.map(Into::into),
            caller_id: s(7),
            caller_name: "alice".into(),
            state,
            outgoing,
        }
    }

    #[test]
    fn start_builds_event_and_refuses_duplicates() {
        let st = DmCallStore::new();
        assert!(
            matches!(start_event(&st, s(3)), Ok(ClientEvent::DmCallStart { dm_channel_id }) if dm_channel_id == "3")
        );
        st.upsert(call(Some(3), None, true, CallState::Ringing));
        assert_eq!(
            start_event(&st, s(3)).unwrap_err(),
            CallError::AlreadyInCall
        );
        assert!(start_event(&st, s(4)).is_ok());
    }
    #[test]
    fn accept_and_reject_incoming() {
        let st = DmCallStore::new();
        st.upsert(call(Some(3), None, false, CallState::Ringing));
        assert!(matches!(
            accept_event(&st, Some(s(3)), None),
            Ok(ClientEvent::DmCallAccept { dm_channel_id: Some(d), federated_call_id: None }) if d == "3"
        ));
        assert!(matches!(
            reject_event(&st, Some(s(3)), None),
            Ok(ClientEvent::DmCallReject { .. })
        ));
        assert_eq!(
            accept_event(&st, Some(s(9)), None).unwrap_err(),
            CallError::UnknownCall
        );
    }
    #[test]
    fn own_call_cannot_be_accepted_or_rejected_but_can_be_ended() {
        let st = DmCallStore::new();
        st.upsert(call(Some(3), None, true, CallState::Ringing));
        assert_eq!(
            accept_event(&st, Some(s(3)), None).unwrap_err(),
            CallError::OwnCall
        );
        assert_eq!(
            reject_event(&st, Some(s(3)), None).unwrap_err(),
            CallError::OwnCall
        );
        assert!(matches!(
            end_event(&st, Some(s(3)), None),
            Ok(ClientEvent::DmCallEnd { .. })
        ));
    }
    #[test]
    fn active_call_can_be_joined_but_not_rejected() {
        let st = DmCallStore::new();
        st.upsert(call(Some(3), None, false, CallState::Active));
        assert!(accept_event(&st, Some(s(3)), None).is_ok());
        assert_eq!(
            reject_event(&st, Some(s(3)), None).unwrap_err(),
            CallError::NotRinging
        );
    }
    #[test]
    fn federated_call_without_local_dm_sends_null_dm_id() {
        let st = DmCallStore::new();
        st.upsert(call(None, Some("f1"), false, CallState::Ringing));
        let j = serde_json::to_string(&accept_event(&st, None, Some("f1")).unwrap()).unwrap();
        assert_eq!(
            j,
            r#"{"type":"dm_call_accept","dmChannelId":null,"federatedCallId":"f1"}"#
        );
    }
    #[test]
    fn lookup_by_either_id_and_upsert_keeps_known_ids() {
        let st = DmCallStore::new();
        st.upsert(call(Some(3), Some("f1"), false, CallState::Ringing));
        assert!(st.find(None, Some("f1")).is_some());
        assert!(st.find(Some(s(3)), None).is_some());
        st.upsert(call(None, Some("f1"), false, CallState::Active));
        let c = st.find(Some(s(3)), None).unwrap();
        assert_eq!((c.state, c.dm_id), (CallState::Active, Some(s(3))));
        assert_eq!(st.list().len(), 1);
    }
    #[test]
    fn activate_and_remove() {
        let st = DmCallStore::new();
        st.upsert(call(Some(3), None, false, CallState::Ringing));
        assert!(st.activate(Some(s(3)), None));
        assert!(!st.activate(Some(s(3)), None), "déjà actif");
        assert!(!st.activate(Some(s(9)), None));
        assert!(st.remove(Some(s(3)), None));
        assert!(!st.remove(Some(s(3)), None));
    }
}
