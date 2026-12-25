//! Connecteur réel basé sur le crate `livekit` 0.15 (feature `sdk`).
//! NON VÉRIFIÉ par compilation dans cet environnement : le build de `webrtc-sys` exige clang.
use crate::{
    client::{BoxFut, RoomConnector},
    error::LiveKitError,
};
use livekit::{Room, RoomOptions};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct SdkConnector {
    room: Arc<Mutex<Option<Room>>>,
}
impl RoomConnector for SdkConnector {
    fn connect(&mut self, url: &str, token: &str) -> BoxFut<Result<(), LiveKitError>> {
        let (url, token, slot) = (url.to_owned(), token.to_owned(), self.room.clone());
        Box::pin(async move {
            // Le flux d'événements de la room est ignoré en 3.1 (pipeline audio : étapes suivantes).
            let (room, _events) = Room::connect(&url, &token, RoomOptions::default())
                .await
                .map_err(|e| LiveKitError::Connect(e.to_string()))?;
            *slot.lock().unwrap() = Some(room);
            Ok(())
        })
    }
    fn disconnect(&mut self) -> BoxFut<Result<(), LiveKitError>> {
        let room = self.room.lock().unwrap().take();
        Box::pin(async move {
            match room {
                Some(r) => r
                    .close()
                    .await
                    .map_err(|e| LiveKitError::Disconnect(e.to_string())),
                None => Ok(()),
            }
        })
    }
}
