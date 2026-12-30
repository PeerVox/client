//! Moteur vocal natif de PeerVox (Linux, macOS) : l'appel LiveKit (son, caméra, écran) sans WebKit.
//!
//! Lancé par l'application, il écoute sur 127.0.0.1 et écrit sur stdout `{"port":…,"key":…}`.
//! L'interface s'y connecte (`ws://127.0.0.1:port/key`), envoie des requêtes JSON
//! `{"id":1,"op":"connect",…}` et reçoit `{"id":1,"ok":…}` ou `{"id":1,"error":…}`, des
//! événements `{"ev":…}` et des images binaires (voir `video::Slot::next`).
//! Il s'arrête quand son entrée standard se ferme, donc avec l'application.
//!
//! Essais sans matériel : MICRO, SORTIE et CAMERA remplacent les périphériques par une
//! description GStreamer.
mod audio;
mod stats;
mod video;

use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use futures_util::{SinkExt, StreamExt};
use gst::prelude::*;
use livekit::options::{TrackPublishOptions, VideoCodec, VideoEncoding};
use livekit::prelude::*;
use livekit::webrtc::audio_source::RtcAudioSource;
use livekit::webrtc::audio_stream::native::NativeAudioStream;
use livekit::webrtc::video_source::RtcVideoSource;
use livekit::webrtc::video_stream::native::NativeVideoStream;
#[cfg(feature = "banc")]
use livekit::SimulateScenario;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::Message;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Op {
    Connect {
        url: String,
        token: String,
    },
    Disconnect,
    Data {
        payload: String,
        #[serde(default)]
        reliable: bool,
    },
    Subscribe {
        sid: String,
        on: bool,
    },
    Volume {
        sid: String,
        gain: f32,
    },
    Audio {
        settings: audio::Settings,
    },
    Mic {
        on: bool,
    },
    Camera {
        label: Option<String>,
        width: u32,
        height: u32,
        fps: u32,
    },
    Screen {
        width: u32,
        height: u32,
        fps: u32,
    },
    Limit {
        capture: u32,
        width: u32,
        height: u32,
        fps: u32,
    },
    Stop {
        capture: u32,
    },
    Publish {
        capture: u32,
        source: String,
        name: String,
        bitrate: u64,
        fps: f64,
    },
    /// Nouveau débit d'une vidéo publiée.
    Encoding {
        capture: u32,
        bitrate: u64,
        fps: f64,
    },
    Unpublish {
        capture: u32,
    },
    Mute {
        capture: u32,
        on: bool,
    },
    /// Demande la prochaine image d'une vidéo (`sid` distant ou `capture` locale).
    Frame {
        slot: u32,
        sid: Option<String>,
        capture: Option<u32>,
        seen: u32,
        width: u32,
        height: u32,
    },
    /// Mesures de l'appel (débits, pertes, codecs).
    Stats,
    /// Banc d'essai : coupe la connexion (`full` : tout est republié).
    #[cfg(feature = "banc")]
    Simulate {
        full: bool,
    },
    /// L'interface n'affiche plus cette case.
    Hide {
        slot: u32,
    },
}

/// Une vidéo distante abonnée.
struct Watched {
    publication: RemoteTrackPublication,
    slot: Arc<video::Slot>,
    size: (u32, u32),
    asked: Instant,
    enabled: bool,
}

#[derive(Default)]
struct Call {
    room: Option<Arc<Room>>,
    mic: Option<LocalAudioTrack>,
    /// Pistes vidéo publiées, par capture.
    published: HashMap<u32, LocalVideoTrack>,
    videos: HashMap<String, Watched>,
    /// Pistes distantes réellement reçues.
    received: HashSet<String>,
    /// Son distant : `sid` de piste → identité, pour les niveaux des voix.
    voices: HashMap<String, String>,
    /// Réception de chaque piste distante, par `sid` : le flux natif ne se termine pas avec la
    /// piste, la tâche doit être arrêtée au désabonnement.
    streams: HashMap<String, JoinHandle<()>>,
    tasks: Vec<JoinHandle<()>>,
}

struct Engine {
    out: UnboundedSender<Message>,
    audio: audio::Audio,
    call: Mutex<Call>,
    captures: Mutex<HashMap<u32, video::Capture>>,
    frames: Mutex<HashMap<u32, JoinHandle<()>>>,
    next_capture: AtomicU32,
}

/// Éléments GStreamer du périphérique par défaut. Sous macOS, `osxaudiosrc` lit le micro sans
/// le traitement de voix du système, qui change la qualité et le volume de tout le son.
#[cfg(not(target_os = "macos"))]
pub const DEFAULTS: [&str; 3] = ["pulsesrc", "pulsesink", "pipewiresrc"];
#[cfg(target_os = "macos")]
pub const DEFAULTS: [&str; 3] = ["osxaudiosrc", "osxaudiosink", "avfvideosrc"];

/// Le micro à prendre à la place de celui du système quand ce dernier est Bluetooth : dès que
/// son micro sert, macOS passe tout le casque en mode appel, en qualité réduite. Chaque micro est
/// décrit par sa liaison (code de CoreAudio) et s'il est celui du système.
#[cfg(any(target_os = "macos", test))]
fn instead_of_bluetooth(inputs: &[(String, bool)]) -> Option<usize> {
    let bluetooth = |link: &str| matches!(link, "blue" | "blea");
    if !inputs.iter().any(|(link, main)| *main && bluetooth(link)) {
        return None;
    }
    // Le micro du Mac, sinon un micro USB.
    ["bltn", "usb "]
        .iter()
        .find_map(|wanted| inputs.iter().position(|(link, _)| link == wanted))
}

#[cfg(target_os = "macos")]
fn quiet_input() -> Option<gst::Element> {
    let monitor = gst::DeviceMonitor::new();
    monitor.add_filter(Some("Audio/Source"), None);
    monitor.start().ok()?;
    let devices: Vec<gst::Device> = monitor.devices().into_iter().collect();
    monitor.stop();
    let inputs: Vec<(String, bool)> = devices
        .iter()
        .map(|d| {
            let about = d.properties();
            let about = about.as_ref();
            (
                about
                    .and_then(|p| p.get::<String>("transport").ok())
                    .unwrap_or_default(),
                about.is_some_and(|p| p.get::<bool>("is-default").unwrap_or(false)),
            )
        })
        .collect();
    let chosen = &devices[instead_of_bluetooth(&inputs)?];
    log::warn!(
        "micro Bluetooth évité, « {} » à la place",
        chosen.display_name()
    );
    chosen.create_element(None).ok()
}

fn encoding(bitrate: u64, fps: f64) -> (u64, f64) {
    (bitrate.clamp(100_000, 50_000_000), fps.clamp(1.0, 60.0))
}

/// Un périphérique par son nom affiché, sinon celui du système.
fn device(class: &str, label: Option<&str>, test: &str, default: &str) -> Result<gst::Element> {
    if let Ok(description) = std::env::var(test) {
        return Ok(gst::parse::bin_from_description(&description, true)?.upcast());
    }
    if let Some(label) = label {
        let monitor = gst::DeviceMonitor::new();
        monitor.add_filter(Some(class), None);
        monitor.start()?;
        // Un même périphérique est annoncé par plusieurs modules (PulseAudio, PipeWire, V4L2) :
        // celui de l'élément habituel, seul réglé et essayé ici, passe d'abord.
        let mut found: Vec<gst::Element> = monitor
            .devices()
            .into_iter()
            .filter(|d| d.display_name() == label)
            .filter_map(|d| d.create_element(None).ok())
            .collect();
        monitor.stop();
        found.sort_by_key(|e| e.factory().is_none_or(|f| f.name() != default));
        if let Some(found) = found.into_iter().next() {
            log::info!("{class} : {:?}", found.factory().map(|f| f.name()));
            return Ok(found);
        }
        log::warn!("périphérique {class} introuvable, choix du système");
    }
    #[cfg(target_os = "macos")]
    if class == "Audio/Source" {
        if let Some(input) = quiet_input() {
            return Ok(input);
        }
    }
    Ok(gst::ElementFactory::make(default).build()?)
}

fn source_name(source: TrackSource) -> &'static str {
    match source {
        TrackSource::Microphone => "microphone",
        TrackSource::Camera => "camera",
        TrackSource::Screenshare => "screen_share",
        TrackSource::ScreenshareAudio => "screen_share_audio",
        _ => "unknown",
    }
}

impl Engine {
    fn send(&self, value: Value) {
        let _ = self.out.send(Message::text(value.to_string()));
    }

    fn room(&self) -> Result<Arc<Room>> {
        self.call
            .lock()
            .unwrap()
            .room
            .clone()
            .context("aucun appel")
    }

    /// L'état complet des participants : l'interface en déduit les changements.
    fn snapshot(&self) {
        let Ok(room) = self.room() else { return };
        let received = self.call.lock().unwrap().received.clone();
        let participants: Vec<Value> = room
            .remote_participants()
            .into_iter()
            .map(|(identity, p)| {
                let tracks: Vec<Value> = p
                    .track_publications()
                    .into_values()
                    .map(|t| {
                        json!({
                            "sid": t.sid().to_string(),
                            "name": t.name(),
                            "source": source_name(t.source()),
                            "audio": t.kind() == TrackKind::Audio,
                            "muted": t.is_muted(),
                            "width": t.dimension().0,
                            "height": t.dimension().1,
                            "subscribed": received.contains(&t.sid().to_string()),
                        })
                    })
                    .collect();
                json!({"identity": identity.to_string(), "sid": p.sid().to_string(), "name": p.name(), "tracks": tracks})
            })
            .collect();
        self.send(json!({"ev": "room", "participants": participants}));
    }

    async fn handle(self: &Arc<Self>, op: Op) -> Result<Value> {
        match op {
            Op::Connect { url, token } => return self.connect(&url, &token).await,
            Op::Disconnect => self.leave().await,
            Op::Data { payload, reliable } => {
                let packet = DataPacket {
                    payload: BASE64.decode(payload)?,
                    reliable,
                    ..Default::default()
                };
                self.room()?
                    .local_participant()
                    .publish_data(packet)
                    .await?;
            }
            Op::Subscribe { sid, on } => {
                let room = self.room()?;
                let publication = room
                    .remote_participants()
                    .into_values()
                    .flat_map(|p| p.track_publications().into_values())
                    .find(|t| t.sid().to_string() == sid)
                    .context("piste inconnue")?;
                publication.set_subscribed(on);
            }
            Op::Volume { sid, gain } => self.audio.volume(&sid, gain),
            Op::Audio { settings } => {
                let engine = self.clone();
                tokio::task::spawn_blocking(move || engine.audio.configure(settings)).await??;
            }
            Op::Mic { on } => self.mic(on).await?,
            Op::Camera {
                label,
                width,
                height,
                fps,
            } => {
                let id = self.next_capture.fetch_add(1, Relaxed);
                let engine = self.clone();
                let ended = move || engine.send(json!({"ev": "ended", "capture": id}));
                let runtime = tokio::runtime::Handle::current();
                let capture = tokio::task::spawn_blocking(move || {
                    let _runtime = runtime.enter();
                    video::camera(label, width, height, fps, ended)
                })
                .await??;
                return Ok(self.keep(id, capture));
            }
            Op::Screen { width, height, fps } => {
                let id = self.next_capture.fetch_add(1, Relaxed);
                let engine = self.clone();
                let ended = move || engine.send(json!({"ev": "ended", "capture": id}));
                let capture = video::screen(width, height, fps, ended).await?;
                return Ok(self.keep(id, capture));
            }
            Op::Limit {
                capture,
                width,
                height,
                fps,
            } => {
                if let Some(c) = self.captures.lock().unwrap().get(&capture) {
                    c.limit(width, height, fps);
                }
            }
            Op::Stop { capture } => {
                self.unpublish(capture).await;
                let stopped = self.captures.lock().unwrap().remove(&capture);
                tokio::task::spawn_blocking(move || drop(stopped)).await?;
            }
            Op::Publish {
                capture,
                source,
                name,
                bitrate,
                fps,
            } => self.publish(capture, &source, &name, bitrate, fps).await?,
            Op::Encoding {
                capture,
                bitrate,
                fps,
            } => {
                let call = self.call.lock().unwrap();
                let track = call.published.get(&capture).context("vidéo non publiée")?;
                let (bitrate, fps) = encoding(bitrate, fps);
                if !track.set_encoding_limits(bitrate, fps) {
                    bail!("débit refusé");
                }
            }
            Op::Unpublish { capture } => self.unpublish(capture).await,
            Op::Mute { capture, on } => {
                let engine = self.clone();
                tokio::task::spawn_blocking(move || engine.mute(capture, on)).await??;
            }
            Op::Frame {
                slot,
                sid,
                capture,
                seen,
                width,
                height,
            } => self.frame(slot, sid, capture, seen, width, height),
            Op::Stats => return self.stats().await,
            #[cfg(feature = "banc")]
            Op::Simulate { full } => {
                let scenario = if full {
                    SimulateScenario::FullReconnect
                } else {
                    SimulateScenario::SignalReconnect
                };
                self.room()?.simulate_scenario(scenario).await?;
            }
            Op::Hide { slot } => {
                if let Some(task) = self.frames.lock().unwrap().remove(&slot) {
                    task.abort();
                }
            }
        }
        Ok(Value::Null)
    }

    async fn stats(&self) -> Result<Value> {
        let room = self.room()?;
        let mut tracks: HashMap<String, Value> = room
            .remote_participants()
            .into_values()
            .flat_map(|p| p.track_publications().into_values())
            .filter_map(|p| {
                Some((
                    p.track()?.rtc_track().id(),
                    json!({"sid": p.sid().to_string()}),
                ))
            })
            .collect();
        {
            let call = self.call.lock().unwrap();
            let videos = call.published.iter();
            tracks.extend(videos.map(|(id, t)| (t.rtc_track().id(), json!({"capture": id}))));
            tracks.extend(
                call.mic
                    .iter()
                    .map(|t| (t.rtc_track().id(), json!({"mic": true}))),
            );
        }
        let found = tokio::time::timeout(Duration::from_secs(2), room.get_stats()).await??;
        Ok(json!([
            stats::reports(&found.publisher_stats, &tracks),
            stats::reports(&found.subscriber_stats, &tracks),
        ]))
    }

    fn mute(&self, id: u32, on: bool) -> Result<()> {
        let track = self.call.lock().unwrap().published.get(&id).cloned();
        let track = track.context("vidéo non publiée")?;
        if on {
            track.mute();
        }
        if let Some(capture) = self.captures.lock().unwrap().get(&id) {
            capture.pause(on)?;
        }
        if !on {
            track.unmute();
        }
        Ok(())
    }

    fn keep(&self, id: u32, capture: video::Capture) -> Value {
        let (w, h) = capture.size;
        self.captures.lock().unwrap().insert(id, capture);
        json!({"capture": id, "width": w, "height": h})
    }

    async fn connect(self: &Arc<Self>, url: &str, token: &str) -> Result<Value> {
        self.leave().await;
        let mut options = RoomOptions::default();
        options.auto_subscribe = false;
        options.single_peer_connection = false;
        options.dynacast = true;
        let (room, mut events) = Room::connect(url, token, options).await?;
        let room = Arc::new(room);
        let local = room.local_participant();
        let identity = local.identity().to_string();
        let reply =
            json!({"identity": identity, "sid": local.sid().to_string(), "name": room.name()});
        self.call.lock().unwrap().room = Some(room);
        let engine = self.clone();
        let audio = tokio::task::spawn_blocking(move || engine.audio.start()).await?;
        if let Err(e) = audio {
            log::error!("son : {e:#}");
            self.send(json!({"ev": "audio_error", "message": format!("{e:#}")}));
        }
        let engine = self.clone();
        let listen = tokio::spawn(async move {
            while let Some(event) = events.recv().await {
                engine.event(event);
            }
        });
        let engine = self.clone();
        let tick = tokio::spawn(async move {
            let mut every = tokio::time::interval(Duration::from_millis(50));
            let mut n = 0u64;
            loop {
                n += 1;
                every.tick().await;
                engine.tick();
                if n.is_multiple_of(40) {
                    let engine = engine.clone();
                    let _ = tokio::task::spawn_blocking(move || engine.audio.repair()).await;
                }
            }
        });
        self.call.lock().unwrap().tasks.extend([listen, tick]);
        self.snapshot();
        Ok(reply)
    }

    async fn leave(&self) {
        let call = std::mem::take(&mut *self.call.lock().unwrap());
        for task in call.tasks.iter().chain(call.streams.values()) {
            task.abort();
        }
        for (_, task) in self.frames.lock().unwrap().drain() {
            task.abort();
        }
        self.audio.stop();
        if let Some(room) = call.room {
            let _ = tokio::time::timeout(Duration::from_secs(3), room.close()).await;
        }
        self.captures.lock().unwrap().clear();
    }

    /// Niveaux des voix, et pause des vidéos que l'interface n'affiche plus.
    fn tick(&self) {
        let ((level, active), voices) = self.audio.levels();
        let mut call = self.call.lock().unwrap();
        let remote: HashMap<&String, f32> = voices
            .iter()
            .filter_map(|(sid, db)| call.voices.get(sid).map(|identity| (identity, *db)))
            .collect();
        self.send(json!({"ev": "levels", "mic": level, "active": active, "remote": remote}));
        for watched in call.videos.values_mut() {
            if watched.enabled && watched.asked.elapsed() > Duration::from_secs(8) {
                watched.enabled = false;
                watched.publication.set_enabled(false);
            }
        }
    }

    fn event(self: &Arc<Self>, event: RoomEvent) {
        match event {
            RoomEvent::TrackSubscribed {
                track,
                publication,
                participant,
            } => {
                self.receive(track, publication, participant.identity().to_string());
            }
            RoomEvent::TrackUnsubscribed { publication, .. }
            | RoomEvent::TrackUnpublished { publication, .. } => {
                let sid = publication.sid().to_string();
                self.audio.remove(&sid);
                let mut call = self.call.lock().unwrap();
                call.received.remove(&sid);
                call.voices.remove(&sid);
                if let Some(task) = call.streams.remove(&sid) {
                    task.abort();
                }
                if let Some(watched) = call.videos.remove(&sid) {
                    watched.slot.close();
                }
            }
            RoomEvent::TrackSubscriptionFailed { error, .. } => {
                log::warn!("abonnement refusé : {error}");
            }
            RoomEvent::DataReceived {
                payload,
                participant,
                ..
            } => {
                self.send(json!({
                    "ev": "data",
                    "identity": participant.map(|p| p.identity().to_string()),
                    "payload": BASE64.encode(payload.as_ref()),
                }));
                return;
            }
            RoomEvent::ConnectionQualityChanged {
                quality,
                participant,
            } => {
                self.send(json!({
                    "ev": "quality",
                    "identity": participant.identity().to_string(),
                    "quality": format!("{quality:?}").to_lowercase(),
                }));
                return;
            }
            RoomEvent::Reconnecting => self.send(json!({"ev": "state", "state": "reconnecting"})),
            RoomEvent::Reconnected => {
                self.snapshot();
                self.send(json!({"ev": "state", "state": "connected"}));
                return;
            }
            RoomEvent::Disconnected { reason } => {
                self.send(json!({"ev": "disconnected", "reason": reason as i32}));
                let engine = self.clone();
                // À part : `leave` arrête la tâche qui exécute cette fonction.
                tokio::spawn(async move { engine.leave().await });
                return;
            }
            RoomEvent::ActiveSpeakersChanged { .. } => return,
            _ => {}
        }
        self.snapshot();
    }

    fn receive(
        self: &Arc<Self>,
        track: RemoteTrack,
        publication: RemoteTrackPublication,
        identity: String,
    ) {
        let sid = publication.sid().to_string();
        let engine = self.clone();
        self.call.lock().unwrap().received.insert(sid.clone());
        match track {
            RemoteTrack::Audio(track) => {
                let stream = publication.source() == TrackSource::ScreenshareAudio;
                self.audio.add(&sid, stream);
                let mut call = self.call.lock().unwrap();
                if !stream {
                    call.voices.insert(sid.clone(), identity);
                }
                let key = sid.clone();
                let task = tokio::spawn(async move {
                    let mut frames = NativeAudioStream::new(track.rtc_track(), 48_000, 2);
                    while let Some(frame) = frames.next().await {
                        engine.audio.push(&sid, &frame.data);
                    }
                });
                if let Some(previous) = call.streams.insert(key, task) {
                    previous.abort();
                }
            }
            RemoteTrack::Video(track) => {
                let slot = Arc::new(video::Slot::default());
                let watched = Watched {
                    publication,
                    slot: slot.clone(),
                    size: (0, 0),
                    asked: Instant::now(),
                    enabled: true,
                };
                let mut call = self.call.lock().unwrap();
                if let Some(previous) = call.videos.insert(sid.clone(), watched) {
                    previous.slot.close();
                }
                let task = tokio::spawn(async move {
                    let mut frames = NativeVideoStream::new(track.rtc_track());
                    while let Some(frame) = frames.next().await {
                        slot.put(frame.buffer.to_i420());
                    }
                });
                if let Some(previous) = call.streams.insert(sid, task) {
                    previous.abort();
                }
            }
        }
    }

    fn frame(
        self: &Arc<Self>,
        slot: u32,
        sid: Option<String>,
        capture: Option<u32>,
        seen: u32,
        width: u32,
        height: u32,
    ) {
        let frames = if let Some(id) = capture {
            self.captures
                .lock()
                .unwrap()
                .get(&id)
                .map(|c| c.slot.clone())
        } else if let Some(sid) = sid {
            let mut call = self.call.lock().unwrap();
            call.videos.get_mut(&sid).map(|watched| {
                watched.asked = Instant::now();
                if !watched.enabled {
                    watched.enabled = true;
                    watched.publication.set_enabled(true);
                }
                // Le serveur choisit la qualité d'après la taille affichée.
                let far = |a: u32, b: u32| a.abs_diff(b) * 5 > b.max(1);
                if width > 0 && (far(width, watched.size.0) || far(height, watched.size.1)) {
                    watched.size = (width, height);
                    watched
                        .publication
                        .update_video_dimensions(TrackDimension(width, height));
                }
                watched.slot.clone()
            })
        } else {
            None
        };
        let Some(frames) = frames else {
            self.send(json!({"ev": "gone", "slot": slot}));
            return;
        };
        let out = self.out.clone();
        let task = tokio::spawn(async move {
            let _ = out.send(match frames.next(slot, seen, width, height).await {
                Some(frame) => Message::binary(frame),
                None => Message::text(json!({"ev": "gone", "slot": slot}).to_string()),
            });
        });
        if let Some(previous) = self.frames.lock().unwrap().insert(slot, task) {
            previous.abort();
        }
    }

    async fn mic(&self, on: bool) -> Result<()> {
        let known = self.call.lock().unwrap().mic.clone();
        if let Some(track) = known {
            if on {
                track.unmute()
            } else {
                track.mute()
            }
            return Ok(());
        }
        if !on {
            return Ok(());
        }
        let source = RtcAudioSource::Native(self.audio.source());
        let track = LocalAudioTrack::create_audio_track("microphone", source);
        let options = TrackPublishOptions {
            source: TrackSource::Microphone,
            ..Default::default()
        };
        let room = self.room()?;
        self.call.lock().unwrap().mic = Some(track.clone());
        let published = room
            .local_participant()
            .publish_track(LocalTrack::Audio(track), options)
            .await;
        if published.is_err() {
            self.call.lock().unwrap().mic = None;
        }
        published?;
        Ok(())
    }

    async fn publish(
        &self,
        id: u32,
        source: &str,
        name: &str,
        bitrate: u64,
        fps: f64,
    ) -> Result<()> {
        let room = self.room()?;
        let video = self
            .captures
            .lock()
            .unwrap()
            .get(&id)
            .map(|c| c.source.clone())
            .context("capture terminée")?;
        let source = match source {
            "camera" => TrackSource::Camera,
            "screen_share" => TrackSource::Screenshare,
            other => bail!("source inconnue : {other}"),
        };
        let (bitrate, fps) = encoding(bitrate, fps);
        let track = LocalVideoTrack::create_video_track(name, RtcVideoSource::Native(video));
        let options = TrackPublishOptions {
            source,
            // LiveKit refuse le H.264 aux Firefox sous Linux, même en réception avec une seule
            // connexion (client web), et ce SDK n'a pas de codec de secours : VP8 convient à tous.
            video_codec: VideoCodec::VP8,
            simulcast: false,
            video_encoding: Some(VideoEncoding {
                max_bitrate: bitrate,
                max_framerate: fps,
            }),
            ..Default::default()
        };
        room.local_participant()
            .publish_track(LocalTrack::Video(track.clone()), options)
            .await?;
        self.call.lock().unwrap().published.insert(id, track);
        Ok(())
    }

    async fn unpublish(&self, id: u32) {
        let track = self.call.lock().unwrap().published.remove(&id);
        if let (Some(track), Ok(room)) = (track, self.room()) {
            if let Err(e) = room.local_participant().unpublish_track(&track.sid()).await {
                log::warn!("retrait de la vidéo : {e}");
            }
        }
    }
}

async fn answer(engine: Arc<Engine>, id: u64, op: Op) {
    let result = engine.handle(op).await;
    if id > 0 {
        engine.send(match result {
            Ok(value) => json!({"id": id, "ok": value}),
            Err(e) => json!({"id": id, "error": format!("{e:#}")}),
        });
    }
}

/// Sert une connexion de l'interface ; la suivante repart de zéro.
async fn serve(stream: tokio::net::TcpStream, key: &str) -> Result<()> {
    stream.set_nodelay(true)?;
    let path = format!("/{key}");
    #[allow(clippy::result_large_err)] // signature imposée par tungstenite
    let check = |request: &Request, response: Response| {
        if request.uri().path() == path {
            Ok(response)
        } else {
            let mut refused = ErrorResponse::new(None);
            *refused.status_mut() = tokio_tungstenite::tungstenite::http::StatusCode::FORBIDDEN;
            Err(refused)
        }
    };
    let socket = tokio_tungstenite::accept_hdr_async(stream, check).await?;
    let (mut write, mut read) = socket.split();
    let (out, mut queue) = tokio::sync::mpsc::unbounded_channel::<Message>();
    let writer = tokio::spawn(async move {
        while let Some(message) = queue.recv().await {
            if write.send(message).await.is_err() {
                break;
            }
        }
    });
    let engine = Arc::new(Engine {
        out,
        audio: audio::Audio::new(),
        call: Mutex::default(),
        captures: Mutex::default(),
        frames: Mutex::default(),
        next_capture: 1.into(),
    });
    let (orders, mut todo) = tokio::sync::mpsc::unbounded_channel::<(u64, Op)>();
    let ordered = engine.clone();
    let worker = tokio::spawn(async move {
        while let Some((id, op)) = todo.recv().await {
            answer(ordered.clone(), id, op).await;
        }
    });
    while let Some(Ok(message)) = read.next().await {
        let Message::Text(text) = message else {
            continue;
        };
        #[derive(Deserialize)]
        struct Asked {
            #[serde(default)]
            id: u64,
            #[serde(flatten)]
            op: Op,
        }
        let asked: Asked = match serde_json::from_str(&text) {
            Ok(asked) => asked,
            // Le texte peut contenir un jeton : jamais dans le journal.
            Err(_) => {
                log::error!("requête illisible");
                continue;
            }
        };
        match asked.op {
            // Une image n'attend rien ; ouvrir une caméra ou choisir un écran peut durer.
            Op::Frame { .. }
            | Op::Hide { .. }
            | Op::Camera { .. }
            | Op::Screen { .. }
            | Op::Stats => {
                tokio::spawn(answer(engine.clone(), asked.id, asked.op));
            }
            // Le reste dans l'ordre : quitter pendant une connexion doit passer après elle.
            op => {
                let _ = orders.send((asked.id, op));
            }
        }
    }
    drop(orders);
    worker.abort();
    engine.leave().await;
    writer.abort();
    Ok(())
}

/// Mémoire (Kio) prise par un client graphique hors de sa carte, d'après son `fdinfo`, avec son
/// identifiant : plusieurs descripteurs peuvent désigner le même client.
#[cfg(any(target_os = "linux", test))]
fn graphics_memory(fdinfo: &str) -> Option<(String, u64)> {
    let mut client = None;
    let mut device = "";
    let mut total = 0;
    for line in fdinfo.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key {
            "drm-client-id" => client = Some(value),
            "drm-pdev" => device = value,
            _ => {
                let Some(region) = key.strip_prefix("drm-resident-") else {
                    continue;
                };
                if region == "gtt" || region == "cpu" || region.starts_with("system") {
                    let mut parts = value.split_whitespace();
                    let size: u64 = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
                    total += match parts.next() {
                        Some("KiB") => size,
                        Some("MiB") => size * 1024,
                        _ => size / 1024,
                    };
                }
            }
        }
    }
    Some((format!("{device}/{}", client?), total))
}

/// Le moteur ne s'arrête que s'il est en cause. Quand d'autres programmes remplissent la
/// mémoire, son arrêt ne libère presque rien et l'appel retombe dans la WebView, qui consomme
/// davantage. Sous 256 Mo il s'arrête toujours : tous les pilotes graphiques ne disent pas
/// ce qu'ils réservent.
#[cfg(any(target_os = "linux", test))]
fn must_stop(available_kb: u64, own_kb: impl FnOnce() -> u64) -> bool {
    const LOW: u64 = 1024 * 1024;
    const CRITICAL: u64 = 256 * 1024;
    const RUNAWAY: u64 = 2 * 1024 * 1024;
    available_kb < CRITICAL || (available_kb < LOW && own_kb() > RUNAWAY)
}

/// Valeur (Kio) d'une ligne de `/proc/meminfo` ou `/proc/self/status`.
#[cfg(target_os = "linux")]
fn proc_kb(path: &str, key: &str) -> Option<u64> {
    let text = std::fs::read_to_string(path).ok()?;
    let line = text.lines().find(|l| l.starts_with(key))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

/// Mémoire vive du moteur, tampons de la carte graphique compris.
#[cfg(target_os = "linux")]
fn own_memory() -> u64 {
    let graphics: std::collections::HashMap<String, u64> = std::fs::read_dir("/proc/self/fdinfo")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| graphics_memory(&std::fs::read_to_string(entry.path()).ok()?))
        .collect();
    proc_kb("/proc/self/status", "VmRSS:").unwrap_or(0) + graphics.values().sum::<u64>()
}

#[cfg(target_os = "linux")]
/// Arrête le programme s'il s'emballe, avant que la machine manque de mémoire. Les tampons de
/// la carte graphique échappent aux limites par processus : on surveille la mémoire disponible.
fn guard_memory() {
    std::thread::spawn(|| {
        // `own_memory` lit un fichier par descripteur ouvert : sous 1 Go disponible, elle serait
        // relue 10 fois par seconde, au moment où la machine peine déjà. Une seconde suffit pour
        // l'emballement ; le seuil critique, lui, reste vérifié à chaque tour.
        let mut own: Option<(Instant, u64)> = None;
        loop {
            if let Some(available) = proc_kb("/proc/meminfo", "MemAvailable:") {
                let measured = || match own {
                    Some((at, kb)) if at.elapsed() < Duration::from_secs(1) => kb,
                    _ => {
                        let kb = own_memory();
                        own = Some((Instant::now(), kb));
                        kb
                    }
                };
                if must_stop(available, measured) {
                    eprintln!(
                        "moteur vocal arrêté : {} Mo de mémoire disponible, {} Mo pris par le moteur",
                        available / 1024,
                        own_memory() / 1024
                    );
                    std::process::exit(3);
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });
}

#[tokio::main]
async fn main() -> Result<()> {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("warn,libwebrtc=off"),
    )
    .init();
    gst::init()?;
    #[cfg(target_os = "linux")]
    guard_memory();
    // reqwest et livekit activent chacun un fournisseur : rustls refuse de choisir (wss://).
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| anyhow!("rustls"))?;
    let mut random = [0u8; 24];
    getrandom::fill(&mut random).map_err(|e| anyhow!("aléa : {e}"))?;
    let key: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    println!(
        "{}",
        json!({"port": listener.local_addr()?.port(), "key": key})
    );
    std::io::stdout().flush()?;
    // Arrêt quand l'application ferme stdin. Lancé après l'annonce du port : avec un stdin
    // déjà fermé, l'arrêt pouvait gagner la course et le port n'était jamais écrit.
    std::thread::spawn(|| {
        let _ = std::io::stdin().read_to_end(&mut Vec::new());
        std::process::exit(0);
    });
    loop {
        let (stream, _) = listener.accept().await?;
        let key = key.clone();
        tokio::spawn(async move {
            if let Err(e) = serve(stream, &key).await {
                log::warn!("interface : {e:#}");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_runaway_engine_stops_when_memory_is_low() {
        const MB: u64 = 1024;
        assert!(!must_stop(5000 * MB, || panic!("inutile")));
        assert!(!must_stop(900 * MB, || 600 * MB));
        assert!(must_stop(900 * MB, || 4000 * MB));
        assert!(must_stop(200 * MB, || 0));
    }

    #[test]
    fn graphics_memory_counts_what_is_taken_from_the_machine() {
        let amd = "pos:\t0\ndrm-driver:\tamdgpu\ndrm-client-id:\t218\ndrm-pdev:\t0000:03:00.0\n\
                   drm-total-gtt:\t99 KiB\ndrm-resident-gtt:\t36500 KiB\ndrm-resident-vram:\t49576 KiB\n";
        assert_eq!(
            graphics_memory(amd),
            Some(("0000:03:00.0/218".into(), 36500))
        );
        let intel = "drm-client-id: 7\ndrm-resident-system0: 3 MiB\n";
        assert_eq!(graphics_memory(intel), Some(("/7".into(), 3072)));
        assert_eq!(graphics_memory("pos: 0\nflags: 02\n"), None);
    }

    #[test]
    fn a_bluetooth_microphone_is_only_replaced_when_it_is_the_main_one() {
        let inputs = |all: &[(&str, bool)]| -> Vec<(String, bool)> {
            all.iter().map(|(l, m)| (l.to_string(), *m)).collect()
        };
        let pick = |all: &[(&str, bool)]| instead_of_bluetooth(&inputs(all));
        assert_eq!(
            pick(&[("blue", true), ("usb ", false), ("bltn", false)]),
            Some(2)
        );
        assert_eq!(
            pick(&[("blea", true), ("virt", false), ("usb ", false)]),
            Some(2)
        );
        assert_eq!(pick(&[("blue", true), ("virt", false)]), None);
        assert_eq!(pick(&[("blue", false), ("bltn", true)]), None);
        assert_eq!(pick(&[("usb ", true), ("bltn", false)]), None);
        assert_eq!(pick(&[]), None);
    }
}
