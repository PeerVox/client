//! Images : captures locales et dernière image de chaque vidéo à afficher.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context, Result};
use gst::prelude::*;
use gst_video::prelude::*;
use livekit::webrtc::desktop_capturer::{
    DesktopCaptureSourceType, DesktopCapturer, DesktopCapturerOptions,
};
use livekit::webrtc::native::yuv_helper;
use livekit::webrtc::prelude::*;
use livekit::webrtc::video_source::native::NativeVideoSource;
use livekit::webrtc::video_source::VideoResolution;
use tokio::sync::Notify;

/// webrtc-sys 0.4.2 non corrigé (voir sdk.patch) déborde au-delà de 5,37 Mpx et réserve 4 Go
/// par image. Cette limite l'évite aussi, et garde une image nette au débit choisi.
const MAX_PIXELS: f64 = 2560.0 * 1440.0;

/// Taille envoyée : proportions gardées, dimensions paires, jamais agrandie.
pub fn fit(w: i32, h: i32, max_w: u32, max_h: u32) -> (i32, i32) {
    let (fw, fh) = (w as f64, h as f64);
    let mut ratio = (MAX_PIXELS / (fw * fh)).sqrt().min(1.0);
    if max_w > 0 && max_h > 0 {
        ratio = ratio.min(max_w as f64 / fw).min(max_h as f64 / fh);
    }
    let even = |n: f64| ((n * ratio) as i32 & !1).max(2);
    (even(fw), even(fh))
}

/// La dernière image d'une vidéo. Une image non lue est remplacée : aucune file.
#[derive(Default)]
pub struct Slot {
    last: Mutex<(u32, Option<Arc<Mutex<I420Buffer>>>)>,
    ready: Notify,
    closed: AtomicBool,
}

impl Slot {
    pub fn put(&self, frame: I420Buffer) {
        let mut last = self.last.lock().unwrap();
        *last = (
            last.0.wrapping_add(1).max(1),
            Some(Arc::new(Mutex::new(frame))),
        );
        drop(last);
        self.ready.notify_waiters();
    }

    /// Plus d'images : libère les attentes.
    pub fn close(&self) {
        self.closed.store(true, Relaxed);
        self.ready.notify_waiters();
    }

    /// Attend une image autre que `seen` et la rend à la taille d'affichage demandée :
    /// en-tête (case, largeur, hauteur, numéro) puis plans Y, U, V serrés.
    /// `None` : la vidéo est terminée.
    pub async fn next(&self, slot: u32, seen: u32, max_w: u32, max_h: u32) -> Option<Vec<u8>> {
        let (number, frame) = loop {
            let ready = self.ready.notified();
            tokio::pin!(ready);
            ready.as_mut().enable();
            if self.closed.load(Relaxed) {
                return None;
            }
            if let (n, Some(frame)) = &*self.last.lock().unwrap() {
                if *n != seen {
                    break (*n, frame.clone());
                }
            }
            ready.await;
        };
        tokio::task::spawn_blocking(move || {
            let mut frame = frame.lock().unwrap();
            let (w, h) = (frame.width() as i32, frame.height() as i32);
            let size = fit(w, h, max_w, max_h);
            // Réduire coûte moins cher que transmettre, sauf pour quelques pixels.
            if (size.0 as i64 * size.1 as i64) * 5 < (w as i64 * h as i64) * 4 {
                pack(&frame.scale(size.0, size.1), slot, number)
            } else {
                pack(&frame, slot, number)
            }
        })
        .await
        .ok()
    }
}

fn pack(frame: &I420Buffer, slot: u32, number: u32) -> Vec<u8> {
    let (w, h) = (frame.width() as usize, frame.height() as usize);
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    let mut out = Vec::with_capacity(16 + w * h + 2 * cw * ch);
    for n in [slot, w as u32, h as u32, number] {
        out.extend(n.to_le_bytes());
    }
    let (sy, su, sv) = frame.strides();
    let (y, u, v) = frame.data();
    for (plane, stride, w, h) in [(y, sy, w, h), (u, su, cw, ch), (v, sv, cw, ch)] {
        for row in plane.chunks(stride as usize).take(h) {
            out.extend_from_slice(&row[..w]);
        }
    }
    out
}

fn blank(w: i32, h: i32) -> VideoFrame<I420Buffer> {
    VideoFrame::new(
        VideoRotation::VideoRotation0,
        I420Buffer::new(w as u32, h as u32),
    )
}

/// Une capture en cours, publiée ou non : l'abandonner l'arrête.
pub struct Capture {
    pub source: NativeVideoSource,
    pub slot: Arc<Slot>,
    pub size: (i32, i32),
    limits: Arc<Limits>,
    camera: Option<Camera>,
}

/// Une caméra en service, et de quoi la rouvrir après une pause.
struct Camera {
    open: Box<dyn Fn() -> Result<gst::Pipeline> + Send + Sync>,
    running: Mutex<Option<gst::Pipeline>>,
}

impl Camera {
    fn close(&self) {
        if let Some(pipeline) = self.running.lock().unwrap().take() {
            let _ = pipeline.set_state(gst::State::Null);
        }
    }
}

struct Limits {
    width: AtomicU32,
    height: AtomicU32,
    fps: AtomicU32,
    stop: AtomicBool,
}

impl Capture {
    pub fn limit(&self, width: u32, height: u32, fps: u32) {
        self.limits.width.store(width, Relaxed);
        self.limits.height.store(height, Relaxed);
        self.limits.fps.store(fps.clamp(1, 60), Relaxed);
    }

    /// Caméra en pause : le matériel est rendu, son voyant s'éteint.
    pub fn pause(&self, on: bool) -> Result<()> {
        let Some(camera) = &self.camera else {
            return Ok(());
        };
        camera.close();
        if !on {
            *camera.running.lock().unwrap() = Some((camera.open)()?);
        }
        Ok(())
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.limits.stop.store(true, Relaxed);
        self.slot.close();
        if let Some(camera) = &self.camera {
            camera.close();
        }
    }
}

/// Rend la caméra à sa première image ; `ended` est appelé si elle disparaît ensuite.
pub fn camera(
    label: Option<String>,
    width: u32,
    height: u32,
    fps: u32,
    ended: impl Fn() + Send + Sync + 'static,
) -> Result<Capture> {
    let (width, height, fps) = (
        width.clamp(160, 1920),
        height.clamp(120, 1080),
        fps.clamp(5, 60),
    );
    let source = NativeVideoSource::new(VideoResolution { width, height }, false);
    let slot = Arc::new(Slot::default());
    let (video, preview, start) = (source.clone(), slot.clone(), Instant::now());
    let ended = Arc::new(ended);
    let open = Box::new(move || {
        let (video, preview, ended) = (video.clone(), preview.clone(), ended.clone());
        let show = move |mut frame: VideoFrame<I420Buffer>| {
            frame.timestamp_us = start.elapsed().as_micros() as i64;
            video.capture_frame(&frame);
            preview.put(frame.buffer);
        };
        open_camera(label.as_deref(), (width, height, fps), show, move || {
            ended()
        })
    });
    let running = Mutex::new(Some(open()?));
    Ok(Capture {
        source,
        slot,
        size: (width as i32, height as i32),
        limits: Arc::new(Limits {
            width: 0.into(),
            height: 0.into(),
            fps: fps.into(),
            stop: false.into(),
        }),
        camera: Some(Camera { open, running }),
    })
}

/// Une chaîne neuve à chaque ouverture : `decodebin` ne se relie qu'une fois.
fn open_camera(
    label: Option<&str>,
    (width, height, fps): (u32, u32, u32),
    show: impl Fn(VideoFrame<I420Buffer>) + Send + 'static,
    ended: impl Fn() + Send + Sync + 'static,
) -> Result<gst::Pipeline> {
    let source = crate::device("Video/Source", label, "CAMERA", crate::DEFAULTS[2])?;
    let wanted = format!("width={width},height={height}");
    let rest = gst::parse::bin_from_description(
        &format!(
            "capsfilter name=entree caps=\"image/jpeg,{wanted};video/x-raw,{wanted};image/jpeg;video/x-raw\" ! \
             decodebin ! videoconvertscale add-borders=true ! videorate ! \
             video/x-raw,format=I420,{wanted},framerate={fps}/1,pixel-aspect-ratio=1/1,colorimetry=bt601 ! \
             appsink name=sortie max-buffers=1 drop=true sync=false"
        ),
        false,
    )?;
    // decodebin se relie plus tard : l'entrée libre trouvée d'office ne serait pas la bonne.
    let input = rest.by_name("entree").and_then(|e| e.static_pad("sink"));
    rest.add_pad(&gst::GhostPad::with_target(&input.context("entrée")?)?)?;
    let sink = rest.by_name("sortie").context("appsink")?;
    let sink = sink
        .downcast::<gst_app::AppSink>()
        .map_err(|_| anyhow!("appsink"))?;
    let (first, ready) = std::sync::mpsc::sync_channel(1);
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
                let mut frame = blank(info.width() as i32, info.height() as i32);
                let (sy, su, sv) = frame.buffer.strides();
                let (y, u, v) = frame.buffer.data_mut();
                for (plane, (dst, stride)) in [(y, sy), (u, su), (v, sv)].into_iter().enumerate() {
                    let from = input.plane_stride()[plane] as usize;
                    let data = input
                        .plane_data(plane as u32)
                        .map_err(|_| gst::FlowError::Error)?;
                    for (d, s) in dst.chunks_mut(stride as usize).zip(data.chunks(from)) {
                        let n = d.len().min(s.len());
                        d[..n].copy_from_slice(&s[..n]);
                    }
                }
                show(frame);
                let _ = first.try_send(());
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
    let pipeline = gst::Pipeline::new();
    pipeline.add(&source)?;
    pipeline.add(&rest)?;
    source.link(&rest)?;
    let started = pipeline.set_state(gst::State::Playing);
    // La première image prouve que la caméra est libre ; sinon l'erreur dit pourquoi.
    let deadline = Instant::now() + Duration::from_secs(6);
    while ready.recv_timeout(Duration::from_millis(100)).is_err() {
        let failure = pipeline
            .bus()
            .and_then(|b| b.pop_filtered(&[gst::MessageType::Error]))
            .map(|m| match m.view() {
                gst::MessageView::Error(e) => e.error().to_string(),
                _ => String::new(),
            });
        if failure.is_none() && started.is_ok() && Instant::now() < deadline {
            continue;
        }
        let _ = pipeline.set_state(gst::State::Null);
        return Err(anyhow!(
            "caméra indisponible : {}",
            failure.unwrap_or_else(|| "aucune image".into())
        ));
    }
    if let Some(bus) = pipeline.bus() {
        bus.set_sync_handler(move |_, message| {
            match message.view() {
                gst::MessageView::Error(e) => {
                    log::warn!("caméra : {} ({:?})", e.error(), e.debug());
                    ended();
                }
                gst::MessageView::Eos(_) => ended(),
                _ => {}
            }
            gst::BusSyncReply::Drop
        });
    }
    Ok(pipeline)
}

/// Ouvre le sélecteur du portail (Linux) ou capte l'écran principal (macOS) ; rend la capture à la première image.
/// `ended` est appelé si le bureau met fin au partage.
pub async fn screen(
    width: u32,
    height: u32,
    fps: u32,
    ended: impl FnOnce() + Send + 'static,
) -> Result<Capture> {
    let limits = Arc::new(Limits {
        width: width.into(),
        height: height.into(),
        fps: fps.clamp(1, 60).into(),
        stop: false.into(),
    });
    let slot = Arc::new(Slot::default());
    let (ready, first) = tokio::sync::oneshot::channel::<Result<(NativeVideoSource, i32, i32)>>();
    let (shared, preview) = (limits.clone(), slot.clone());
    let runtime = tokio::runtime::Handle::current();
    std::thread::spawn(move || {
        let _runtime = runtime.enter(); // NativeVideoSource lance une tâche tokio

        // macOS : le sélecteur du système exige une application à fenêtres, ce que ce programme
        // n'est pas ; l'écran principal est partagé.
        #[cfg(target_os = "macos")]
        let mut options = {
            let mut options = DesktopCapturerOptions::new(DesktopCaptureSourceType::Screen);
            options.set_sck_system_picker(false);
            options
        };
        #[cfg(not(target_os = "macos"))]
        let mut options = DesktopCapturerOptions::new(DesktopCaptureSourceType::Generic);
        options.set_include_cursor(true);
        let Some(mut capturer) = DesktopCapturer::new(options) else {
            let _ = ready.send(Err(anyhow!("capture d'écran indisponible")));
            return;
        };
        let over = Arc::new(AtomicBool::new(false));
        let (failed, limits, start) = (over.clone(), shared.clone(), Instant::now());
        let mut ready = Some(ready);
        let mut source: Option<NativeVideoSource> = None;
        #[cfg(target_os = "macos")]
        let chosen = capturer.get_source_list().into_iter().next();
        #[cfg(not(target_os = "macos"))]
        let chosen = None;
        capturer.start_capture(chosen, move |result| match result {
            Ok(shot) => {
                let (w, h) = (shot.width() & !1, shot.height() & !1);
                if w < 2 || h < 2 {
                    return;
                }
                let mut frame = blank(w, h);
                let (sy, su, sv) = frame.buffer.strides();
                let (y, u, v) = frame.buffer.data_mut();
                yuv_helper::argb_to_i420(shot.data(), shot.stride(), y, sy, u, su, v, sv, w, h);
                let size = fit(
                    w,
                    h,
                    limits.width.load(Relaxed),
                    limits.height.load(Relaxed),
                );
                if size != (w, h) {
                    frame.buffer = frame.buffer.scale(size.0, size.1);
                }
                frame.timestamp_us = start.elapsed().as_micros() as i64;
                let video = source.get_or_insert_with(|| {
                    NativeVideoSource::new(
                        VideoResolution {
                            width: size.0 as u32,
                            height: size.1 as u32,
                        },
                        true,
                    )
                });
                video.capture_frame(&frame);
                preview.put(frame.buffer);
                if let Some(ready) = ready.take() {
                    let _ = ready.send(Ok((video.clone(), size.0, size.1)));
                }
            }
            // « Temporary » : pas encore d'image, l'utilisateur choisit.
            Err(e) if format!("{e:?}") == "Permanent" => {
                if let Some(ready) = ready.take() {
                    let _ = ready.send(Err(anyhow!("annulé")));
                }
                failed.store(true, Relaxed);
            }
            Err(_) => {}
        });
        while !shared.stop.load(Relaxed) && !over.load(Relaxed) {
            let t = Instant::now();
            capturer.capture_frame();
            let period = Duration::from_micros(1_000_000 / shared.fps.load(Relaxed) as u64);
            std::thread::sleep(period.saturating_sub(t.elapsed()));
        }
        if !shared.stop.load(Relaxed) {
            ended();
        }
    });
    let (source, w, h) = first.await.map_err(|_| anyhow!("capture interrompue"))??;
    Ok(Capture {
        source,
        slot,
        size: (w, h),
        limits,
        camera: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sent_size_stays_below_the_encoder_overflow() {
        assert_eq!(fit(1920, 1080, 0, 0), (1920, 1080));
        assert_eq!(fit(3840, 2160, 0, 0), (2560, 1440));
        assert_eq!(fit(3840, 2160, 1920, 1080), (1920, 1080));
        assert_eq!(fit(1280, 720, 1920, 1080), (1280, 720));
        for (w, h) in [(5120, 1440), (7680, 4320), (3441, 1441), (30000, 2)] {
            let (a, b) = fit(w, h, 0, 0);
            assert!((a as i64 * b as i64 * 400) < i32::MAX as i64 && a % 2 == 0 && b % 2 == 0);
        }
    }

    #[tokio::test]
    async fn a_slot_gives_only_its_newest_frame() {
        let slot = Slot::default();
        slot.put(I420Buffer::new(64, 32));
        slot.put(I420Buffer::new(64, 32));
        let frame = slot.next(7, 0, 0, 0).await.unwrap();
        assert_eq!(frame.len(), 16 + 64 * 32 * 3 / 2);
        assert_eq!(
            frame[..16],
            [7, 0, 0, 0, 64, 0, 0, 0, 32, 0, 0, 0, 2, 0, 0, 0]
        );
        let wait = tokio::time::timeout(Duration::from_millis(20), slot.next(7, 2, 0, 0));
        assert!(wait.await.is_err());
        slot.close();
        assert!(slot.next(7, 2, 0, 0).await.is_none());
    }
}
