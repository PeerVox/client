//! Prototype : tenir un appel LiveKit (micro, caméra, écran) sans WebKitGTK.
//!
//! Essai réel : peervox-media-proto https://INSTANCE
//!   demande compte, mot de passe et salon (rien n'est enregistré), utilise le micro, les
//!   haut-parleurs et la caméra du système, puis attend les commandes au clavier.
//!
//! Banc : peervox-media-proto ÉTAPES, avec LIVEKIT_URL et LIVEKIT_TOKEN
//!   SON=reel    micro et haut-parleurs du système (défaut : son généré, rien n'est joué)
//!   CAMERA="…"  source GStreamer (défaut : mire animée)
//!   PAUSE=5     secondes entre deux étapes
//!
//! CODEC=vp8, essai réel ou banc : VP8 logiciel au lieu de H.264. LiveKit refuse le H.264 à
//! Firefox sous Linux, même en réception quand il n'utilise qu'une connexion (client web).
//!
//! Commandes : micro camera ecran, précédées de « - » pour couper ; signal reco attente
use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context, Result};
use futures_util::StreamExt;
use gst::prelude::*;
use gst_video::prelude::*;
use livekit::options::{TrackPublishOptions, VideoCodec, VideoEncoding};
use livekit::prelude::*;
use livekit::webrtc::audio_source::native::NativeAudioSource;
use livekit::webrtc::audio_stream::native::NativeAudioStream;
use livekit::webrtc::desktop_capturer::{
    DesktopCaptureSourceType, DesktopCapturer, DesktopCapturerOptions,
};
use livekit::webrtc::native::yuv_helper;
use livekit::webrtc::prelude::*;
use livekit::webrtc::stats::RtcStats;
use livekit::webrtc::video_source::native::NativeVideoSource;
use livekit::webrtc::video_stream::native::NativeVideoStream;
use livekit::SimulateScenario;

/// Ce qui est reçu d'une piste distante : images ou trames, et niveau sonore maximal.
#[derive(Default)]
struct Received {
    count: AtomicU64,
    peak: AtomicU64,
    size: Mutex<(u32, u32)>,
}
type Remote = Arc<Mutex<HashMap<String, Arc<Received>>>>;

/// Une capture en cours : l'abandonner l'arrête.
struct Capture(Arc<AtomicBool>, Option<gst::Pipeline>);
impl Drop for Capture {
    fn drop(&mut self) {
        self.0.store(true, Relaxed);
        if let Some(p) = &self.1 {
            let _ = p.set_state(gst::State::Null);
        }
    }
}

/// Caméra par défaut de la session, en 720p si elle le propose.
const REAL_CAMERA: &str = "pipewiresrc ! capsfilter \
    caps=image/jpeg,width=1280,height=720;video/x-raw,width=1280,height=720;image/jpeg;video/x-raw";

fn ask(question: &str) -> Result<String> {
    print!("{question} ");
    std::io::stdout().flush()?;
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    Ok(line.trim().to_owned())
}

/// Connexion au compte et choix du salon : rend l'URL et le jeton LiveKit, gardés en mémoire.
async fn sign_in(instance: &str) -> Result<(String, String)> {
    let http = bs_transport::HttpClient::new(instance, "peervox-client/0.0.1")?;
    let username = ask("Compte :")?;
    let password = bs_protocol::Secret::new(rpassword::prompt_password("Mot de passe : ")?);
    let auth = http
        .login(&bs_protocol::LoginRequest { username, password })
        .await
        .context("connexion")?;
    let http = http.with_token(auth.token);
    let mut channels = Vec::new();
    for space in http.list_spaces().await? {
        for channel in http.list_channels(&space.id).await? {
            if channel.kind == "voice" {
                println!(
                    "  {} : {} / {}",
                    channels.len() + 1,
                    space.name,
                    channel.name
                );
                channels.push(channel.id);
            }
        }
    }
    let choice: usize = ask("Salon n° :")?.parse()?;
    let id = channels
        .get(choice.wrapping_sub(1))
        .context("numéro inconnu")?;
    let target = bs_protocol::livekit::LiveKitTarget::ChannelId(id.clone());
    let grant = http.livekit_token(&target).await.context("jeton vocal")?;
    Ok((grant.url, grant.token))
}

fn i420(width: i32, height: i32) -> VideoFrame<I420Buffer> {
    VideoFrame::new(
        VideoRotation::VideoRotation0,
        I420Buffer::new(width as u32, height as u32),
    )
}

/// Arrête le programme avant que la machine manque de mémoire. Les tampons de la carte
/// graphique échappent aux limites par processus : on surveille la mémoire disponible.
fn guard_memory() {
    const MIN_KB: u64 = 4 * 1024 * 1024;
    std::thread::spawn(|| loop {
        let available = std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|info| {
                let line = info.lines().find(|l| l.starts_with("MemAvailable:"))?;
                line.split_whitespace().nth(1)?.parse::<u64>().ok()
            });
        if available.is_some_and(|kb| kb < MIN_KB) {
            eprintln!("ARRÊT : moins de 4 Go de mémoire disponible sur la machine");
            std::process::exit(3);
        }
        std::thread::sleep(Duration::from_millis(50));
    });
}

/// webrtc-sys 0.4.2 non corrigé (voir sdk.patch) déborde au-delà de 5,37 Mpx et réserve 4 Go
/// par image. Cette limite l'évite aussi, et garde une image nette au débit choisi.
const MAX_PIXELS: i64 = 2560 * 1440;

/// Taille envoyée : proportions gardées, dimensions paires, jamais plus de MAX_PIXELS.
fn fit(w: i32, h: i32) -> (i32, i32) {
    let ratio = (MAX_PIXELS as f64 / (w as f64 * h as f64)).sqrt().min(1.0);
    let even = |n: i32| ((n as f64 * ratio) as i32 & !1).max(2);
    (even(w), even(h))
}

fn camera(start: Instant, real: bool) -> Result<(RtcVideoSource, Capture)> {
    let source = std::env::var("CAMERA").unwrap_or_else(|_| {
        if real { REAL_CAMERA } else { "videotestsrc is-live=true pattern=smpte ! video/x-raw,width=1280,height=720,framerate=30/1" }.into()
    });
    let pipeline = gst::parse::launch(&format!(
        "{source} ! decodebin ! videoconvertscale ! videorate ! \
         video/x-raw,format=I420,width=1280,height=720,framerate=30/1 ! \
         appsink name=sortie max-buffers=1 drop=true sync=false"
    ))?
    .downcast::<gst::Pipeline>()
    .map_err(|_| anyhow!("pipeline caméra"))?;
    let sink = pipeline.by_name("sortie").context("appsink")?;
    let sink = sink
        .downcast::<gst_app::AppSink>()
        .map_err(|_| anyhow!("appsink"))?;
    let video = NativeVideoSource::new(
        VideoResolution {
            width: 1280,
            height: 720,
        },
        false,
    );
    let out = video.clone();
    sink.set_callbacks(
        gst_app::AppSinkCallbacks::builder()
            .new_sample(move |sink| {
                let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                let info = sample
                    .caps()
                    .and_then(|c| gst_video::VideoInfo::from_caps(c).ok())
                    .ok_or(gst::FlowError::NotNegotiated)?;
                let buffer = sample.buffer().ok_or(gst::FlowError::Error)?;
                let input = gst_video::VideoFrameRef::from_buffer_ref_readable(buffer, &info)
                    .map_err(|_| gst::FlowError::Error)?;
                let mut frame = i420(info.width() as i32, info.height() as i32);
                let (sy, su, sv) = frame.buffer.strides();
                let (y, u, v) = frame.buffer.data_mut();
                for (plane, (dst, stride)) in [(y, sy), (u, su), (v, sv)].into_iter().enumerate() {
                    let from = input.plane_stride()[plane] as usize;
                    let data = input
                        .plane_data(plane as u32)
                        .map_err(|_| gst::FlowError::Error)?;
                    let width = from.min(stride as usize);
                    for (d, s) in dst.chunks_mut(stride as usize).zip(data.chunks(from)) {
                        let n = width.min(d.len()).min(s.len());
                        d[..n].copy_from_slice(&s[..n]);
                    }
                }
                frame.timestamp_us = start.elapsed().as_micros() as i64;
                out.capture_frame(&frame);
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
    pipeline.set_state(gst::State::Playing).context("caméra")?;
    Ok((
        RtcVideoSource::Native(video),
        Capture(Arc::default(), Some(pipeline)),
    ))
}

/// Ouvre le sélecteur du portail et rend la source à la première image.
async fn screen(start: Instant) -> Result<(RtcVideoSource, Capture)> {
    let stop = Arc::new(AtomicBool::new(false));
    let (ready, first) = tokio::sync::oneshot::channel();
    let flag = stop.clone();
    let runtime = tokio::runtime::Handle::current();
    std::thread::spawn(move || {
        let _runtime = runtime.enter(); // NativeVideoSource lance une tâche tokio
        let mut options = DesktopCapturerOptions::new(DesktopCaptureSourceType::Generic);
        options.set_include_cursor(true);
        let Some(mut capturer) = DesktopCapturer::new(options) else {
            let _ = ready.send(Err(anyhow!("capture d'écran indisponible")));
            return;
        };
        let mut ready = Some(ready);
        let mut source: Option<NativeVideoSource> = None;
        capturer.start_capture(None, move |result| match result {
            Ok(shot) => {
                let (w, h) = (shot.width() & !1, shot.height() & !1);
                let mut frame = i420(w, h);
                let (sy, su, sv) = frame.buffer.strides();
                let (y, u, v) = frame.buffer.data_mut();
                yuv_helper::argb_to_i420(shot.data(), shot.stride(), y, sy, u, su, v, sv, w, h);
                let (w, h) = fit(w, h);
                if (w, h) != (frame.buffer.width() as i32, frame.buffer.height() as i32) {
                    frame.buffer = frame.buffer.scale(w, h);
                }
                frame.timestamp_us = start.elapsed().as_micros() as i64;
                let video = source.get_or_insert_with(|| {
                    NativeVideoSource::new(
                        VideoResolution {
                            width: w as u32,
                            height: h as u32,
                        },
                        true,
                    )
                });
                video.capture_frame(&frame);
                if let Some(ready) = ready.take() {
                    let _ = ready.send(Ok((video.clone(), w, h)));
                }
            }
            // « Temporary » : pas encore d'image, l'utilisateur choisit.
            Err(e) if format!("{e:?}") == "Permanent" => {
                if let Some(ready) = ready.take() {
                    let _ = ready.send(Err(anyhow!("choix annulé ou capture refusée")));
                }
            }
            Err(_) => {}
        });
        while !flag.load(Relaxed) {
            let t = Instant::now();
            capturer.capture_frame();
            std::thread::sleep(Duration::from_millis(16).saturating_sub(t.elapsed()));
        }
    });
    let capture = Capture(stop, None);
    let (video, w, h) = first.await.map_err(|_| anyhow!("capture interrompue"))??;
    println!("  écran : première image, envoyée en {w}x{h}");
    Ok((RtcVideoSource::Native(video), capture))
}

/// Son généré : 440 Hz, faible.
fn tone() -> (RtcAudioSource, Capture) {
    let source = NativeAudioSource::new(AudioSourceOptions::default(), 48_000, 1, 100);
    let out = source.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    tokio::spawn(async move {
        let mut n = 0u32;
        while !flag.load(Relaxed) {
            let mut frame = AudioFrame::new(48_000, 1, 480);
            for s in frame.data.to_mut() {
                *s = ((n as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin() * 3000.0) as i16;
                n = (n + 1) % 48_000;
            }
            if out.capture_frame(&frame).await.is_err() {
                break;
            }
        }
    });
    (RtcAudioSource::Native(source), Capture(stop, None))
}

fn listen(track: RemoteTrack, key: String, remote: &Remote) {
    let seen = Arc::new(Received::default());
    remote.lock().unwrap().insert(key, seen.clone());
    match track {
        RemoteTrack::Audio(t) => tokio::spawn(async move {
            let mut frames = NativeAudioStream::new(t.rtc_track(), 48_000, 1);
            while let Some(f) = frames.next().await {
                let peak = f
                    .data
                    .iter()
                    .map(|s| s.unsigned_abs() as u64)
                    .max()
                    .unwrap_or(0);
                seen.count.fetch_add(1, Relaxed);
                seen.peak.fetch_max(peak, Relaxed);
            }
        }),
        RemoteTrack::Video(t) => tokio::spawn(async move {
            let mut frames = NativeVideoStream::new(t.rtc_track());
            while let Some(f) = frames.next().await {
                seen.count.fetch_add(1, Relaxed);
                *seen.size.lock().unwrap() = (f.buffer.width(), f.buffer.height());
            }
        }),
    };
}

type Published = HashMap<&'static str, (LocalTrack, Capture)>;

async fn status(room: &Room, label: &str, published: &Published, remote: &Remote) {
    let mut out = Vec::new();
    for (name, (track, _)) in published {
        let stats = match track {
            LocalTrack::Audio(t) => t.get_stats().await,
            LocalTrack::Video(t) => t.get_stats().await,
        };
        for s in stats.unwrap_or_default() {
            if let RtcStats::OutboundRtp(o) = s {
                out.push(format!(
                    "{name} {} Ko {} img {}x{} {}",
                    o.sent.bytes_sent / 1000,
                    o.outbound.frames_encoded,
                    o.outbound.frame_width,
                    o.outbound.frame_height,
                    o.outbound.encoder_implementation
                ));
            }
        }
    }
    out.sort();
    let mut heard: Vec<_> = remote
        .lock()
        .unwrap()
        .iter()
        .map(|(k, r)| {
            let (w, h) = *r.size.lock().unwrap();
            let (n, peak) = (r.count.swap(0, Relaxed), r.peak.swap(0, Relaxed));
            if w > 0 {
                format!("{k} {n} img {w}x{h}")
            } else {
                format!("{k} {n} trames crête {peak}")
            }
        })
        .collect();
    heard.sort();
    println!(
        "[{label}] {:?} | ENVOI {} | REÇU {}",
        room.connection_state(),
        out.join(" ; "),
        heard.join(" ; ")
    );
}

#[tokio::main]
async fn main() -> Result<()> {
    env_logger::init();
    gst::init()?;
    guard_memory();
    // reqwest et livekit activent chacun un fournisseur : rustls refuse de choisir (wss://).
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| anyhow!("rustls"))?;
    let var = |n: &str| std::env::var(n).with_context(|| format!("{n} manquant"));
    let arg = std::env::args()
        .nth(1)
        .context("instance https://… ou étapes")?;
    let real = arg.starts_with("http");
    let (url, token) = if real {
        sign_in(&arg).await?
    } else {
        (var("LIVEKIT_URL")?, var("LIVEKIT_TOKEN")?)
    };
    let pause = Duration::from_secs(
        std::env::var("PAUSE")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(5),
    );
    let start = Instant::now();
    // À créer avant la connexion : c'est lui qui joue le son des autres.
    let platform = if real || std::env::var("SON").as_deref() == Ok("reel") {
        let audio = PlatformAudio::new().map_err(|e| anyhow!("audio système : {e}"))?;
        audio
            .recording_devices()
            .for_each(|d| println!("  micro : {}", d.name));
        audio
            .playout_devices()
            .for_each(|d| println!("  sortie : {}", d.name));
        Some(audio)
    } else {
        None
    };
    let mut options = RoomOptions::default();
    options.single_peer_connection = false;
    options.dynacast = true;
    let (room, mut events) = Room::connect(&url, &token, options).await?;
    println!("connecté en {} ms", start.elapsed().as_millis());
    let remote = Remote::default();
    let (seen, t0) = (remote.clone(), start);
    tokio::spawn(async move {
        while let Some(event) = events.recv().await {
            let at = t0.elapsed().as_secs_f32();
            match event {
                RoomEvent::TrackSubscribed {
                    track,
                    publication,
                    participant,
                } => {
                    let key = format!(
                        "{}:{:?}",
                        &participant.sid().to_string()[..6],
                        publication.source()
                    );
                    println!("  {at:.1}s abonné {key}");
                    listen(track, key, &seen);
                }
                RoomEvent::TrackUnsubscribed {
                    publication,
                    participant,
                    ..
                } => {
                    seen.lock().unwrap().remove(&format!(
                        "{}:{:?}",
                        &participant.sid().to_string()[..6],
                        publication.source()
                    ));
                }
                RoomEvent::Reconnecting => println!("  {at:.1}s RECONNEXION"),
                RoomEvent::Reconnected => println!("  {at:.1}s reconnecté"),
                RoomEvent::Disconnected { reason } => println!("  {at:.1}s DÉCONNECTÉ {reason:?}"),
                _ => {}
            }
        }
    });

    let mut published = Published::new();
    let local = room.local_participant();
    let (send, mut steps) = tokio::sync::mpsc::unbounded_channel::<String>();
    if real {
        println!("Commandes : micro  camera  -camera  ecran  -ecran  signal  reco  fin");
        send.send("micro".into())?;
        std::thread::spawn(move || {
            for line in std::io::stdin().lines().map_while(Result::ok) {
                if line.trim() == "fin" || send.send(line.trim().to_owned()).is_err() {
                    break;
                }
            }
        });
    } else {
        arg.split(',')
            .try_for_each(|s| send.send(s.trim().to_owned()))?;
        drop(send);
    }
    loop {
        // En essai réel, un relevé toutes les 5 s tant que rien n'est tapé.
        let step = match tokio::time::timeout(Duration::from_secs(5), steps.recv()).await {
            Ok(Some(step)) if step.is_empty() => continue,
            Ok(Some(step)) => step,
            Ok(None) => break,
            Err(_) => {
                status(&room, "relevé", &published, &remote).await;
                continue;
            }
        };
        let step = step.as_str();
        let t = Instant::now();
        let result: Result<()> = async {
            let codec = if std::env::var("CODEC").is_ok_and(|c| c == "vp8") {
                VideoCodec::VP8
            } else {
                VideoCodec::H264
            };
            let video = |codec, bitrate, fps, source| TrackPublishOptions {
                source,
                video_codec: codec,
                simulcast: false,
                video_encoding: Some(VideoEncoding {
                    max_bitrate: bitrate,
                    max_framerate: fps,
                }),
                ..Default::default()
            };
            let (name, track, capture, options) = match step {
                name if published.contains_key(name) => return Err(anyhow!("déjà actif")),
                "micro" => {
                    let (source, capture) = match &platform {
                        Some(p) => (p.rtc_source(), Capture(Arc::default(), None)),
                        None => tone(),
                    };
                    let track =
                        LocalTrack::Audio(LocalAudioTrack::create_audio_track("micro", source));
                    (
                        "micro",
                        track,
                        capture,
                        TrackPublishOptions {
                            source: TrackSource::Microphone,
                            ..Default::default()
                        },
                    )
                }
                "camera" => {
                    let (source, capture) = camera(start, real)?;
                    let track =
                        LocalTrack::Video(LocalVideoTrack::create_video_track("camera", source));
                    (
                        "camera",
                        track,
                        capture,
                        video(codec, 2_000_000, 30.0, TrackSource::Camera),
                    )
                }
                "ecran" => {
                    let (source, capture) = screen(start).await?;
                    let track =
                        LocalTrack::Video(LocalVideoTrack::create_video_track("screen", source));
                    (
                        "ecran",
                        track,
                        capture,
                        video(codec, 6_000_000, 60.0, TrackSource::Screenshare),
                    )
                }
                "-camera" | "-ecran" | "-micro" => {
                    let name = &step[1..];
                    let (track, _capture) = published.remove(name).context("rien à couper")?;
                    let sid = track.sid();
                    local.unpublish_track(&sid).await?;
                    return Ok(());
                }
                "signal" => {
                    return Ok(room
                        .simulate_scenario(SimulateScenario::SignalReconnect)
                        .await?)
                }
                "reco" => {
                    return Ok(room
                        .simulate_scenario(SimulateScenario::FullReconnect)
                        .await?)
                }
                "attente" => return Ok(()),
                other => return Err(anyhow!("étape inconnue {other}")),
            };
            local.publish_track(track.clone(), options).await?;
            published.insert(name, (track, capture));
            Ok(())
        }
        .await;
        match result {
            Ok(()) => println!("{step} : fait en {} ms", t.elapsed().as_millis()),
            Err(e) => println!("{step} : ÉCHEC {e:#}"),
        }
        if real {
            continue;
        }
        tokio::time::sleep(pause).await;
        status(&room, step, &published, &remote).await;
    }
    published.clear();
    room.close().await?;
    println!("FIN");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{fit, MAX_PIXELS};

    #[test]
    fn encoder_size_stays_below_the_overflow() {
        assert_eq!(fit(1920, 1080), (1920, 1080));
        assert_eq!(fit(2560, 1440), (2560, 1440));
        assert_eq!(fit(3840, 2160), (2560, 1440));
        assert_eq!(fit(2160, 3840), (1440, 2560));
        for (w, h) in [
            (5120, 1440),
            (5120, 2880),
            (7680, 4320),
            (3441, 1441),
            (30000, 2),
        ] {
            let (a, b) = fit(w, h);
            assert!(a as i64 * b as i64 <= MAX_PIXELS && a % 2 == 0 && b % 2 == 0);
            assert!((a as i64 * b as i64 * 400) < i32::MAX as i64);
        }
    }
}
