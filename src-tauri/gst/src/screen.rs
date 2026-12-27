//! Partage d'écran : la capture de WebKitGTK livre des images DMABuf (`DMA_DRM`) sans les
//! convertir. L'encodeur les refuse (« not-negotiated ») : la piste est publiée, mais aucune
//! image ne part. Les images destinées à l'envoi sont converties ici, à la sortie de la
//! source de la piste ; l'aperçu local, qui sait les afficher, n'est pas concerné.
//!
//! L'image est aussi ramenée à 1920×1080 au plus : WebKitGTK ignore la définition demandée
//! pour un écran, et un flux H.264 plus grand, encodé par le processeur au niveau 3.1
//! négocié, n'est pas décodé par les autres participants (constaté avec Firefox en 1440p).
//!
//! Un écran immobile ne produit aucune image : le serveur finirait par couper une piste
//! muette, et un nouveau spectateur attendrait. La dernière image est donc répétée. Elle est
//! retenue dès la capture, car elle peut dater de l'aperçu, avant la publication.

use std::{
    sync::{Arc, Mutex, Once, Weak},
    time::{Duration, Instant},
};

use gst::prelude::*;

use crate::trace;

/// Au-delà, la conversion est considérée en échec.
const CONVERT_TIMEOUT: gst::ClockTime = gst::ClockTime::from_seconds(1);
const REPEAT_EVERY: Duration = Duration::from_millis(500);
/// Marque les images répétées (champ `offset`, inutilisé pour ces images).
const REPEATED: u64 = 0x7065_6572_766f_7821;

/// Suite d'éléments, essayées dans l'ordre : carte graphique, puis processeur (lent, mais
/// une image linéaire reste lisible en mémoire).
const ROUTES: [&str; 2] = [
    "glupload ! glcolorconvert ! glcolorscale ! glcolorconvert ! gldownload",
    "videoconvert ! videoscale",
];
/// Nom que WebKitGTK donne à toute piste de partage (écran ou fenêtre).
const SCREEN_TITLE: &str = "Capture Screen";
const MAX_SIZE: (i32, i32) = (1920, 1080);

struct Converter {
    pipeline: gst::Pipeline,
    input: gst::Element,
    output: gst::Element,
}

impl Converter {
    fn new(route: usize, input_caps: &gst::Caps, output_caps: &gst::Caps) -> Option<Self> {
        let pipeline = gst::parse::launch(&format!(
            "appsrc name=entree format=time ! {} ! capsfilter name=format ! appsink name=sortie sync=false",
            ROUTES.get(route)?
        ))
        .ok()?
        .downcast::<gst::Pipeline>()
        .ok()?;
        let converter = Self {
            input: pipeline.by_name("entree")?,
            output: pipeline.by_name("sortie")?,
            pipeline,
        };
        let caps = if route == 0 {
            input_caps.clone()
        } else {
            linear_caps(input_caps)?
        };
        converter.input.set_property("caps", caps);
        converter
            .pipeline
            .by_name("format")?
            .set_property("caps", output_caps);
        converter.pipeline.set_state(gst::State::Playing).ok()?;
        Some(converter)
    }

    fn convert(&self, buffer: &gst::Buffer) -> Option<gst::Buffer> {
        let flow = self
            .input
            .emit_by_name::<gst::FlowReturn>("push-buffer", &[buffer]);
        if flow != gst::FlowReturn::Ok {
            return None;
        }
        self.output
            .emit_by_name::<Option<gst::Sample>>("try-pull-sample", &[&CONVERT_TIMEOUT.nseconds()])?
            .buffer_owned()
    }
}

impl Drop for Converter {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}

fn is_dmabuf(caps: &gst::CapsRef) -> bool {
    caps.features(0)
        .is_some_and(|features| features.contains("memory:DMABuf"))
}

/// Dimensions paires (exigées par l'encodeur) tenant dans `MAX_SIZE`, proportions gardées.
fn fitted((width, height): (i32, i32)) -> (i32, i32) {
    let (w, h) = (i64::from(width.max(1)), i64::from(height.max(1)));
    let (max_w, max_h) = (i64::from(MAX_SIZE.0), i64::from(MAX_SIZE.1));
    let (num, den) = if w * max_h > h * max_w {
        (max_w, w)
    } else {
        (max_h, h)
    };
    let (num, den) = if num > den { (1, 1) } else { (num, den) };
    let even = |size: i64| ((size * num / den / 2 * 2).max(2)) as i32;
    (even(w), even(h))
}

fn size(caps: &gst::CapsRef) -> Option<(i32, i32)> {
    let source = caps.structure(0)?;
    Some((source.get("width").ok()?, source.get("height").ok()?))
}

/// Même cadence, en mémoire ordinaire.
fn plain_caps(caps: &gst::CapsRef, format: &str, (width, height): (i32, i32)) -> Option<gst::Caps> {
    let source = caps.structure(0)?;
    let mut plain = gst::Structure::builder("video/x-raw")
        .field("format", format)
        .field("width", width)
        .field("height", height)
        .build();
    for field in ["framerate", "max-framerate", "interlace-mode"] {
        if let Ok(value) = source.value(field) {
            plain.set_value(field, value.clone());
        }
    }
    Some(gst::Caps::builder_full().structure(plain).build())
}

fn encoder_caps(caps: &gst::CapsRef) -> Option<gst::Caps> {
    plain_caps(caps, "I420", fitted(size(caps)?))
}

/// Le contenu d'un DMABuf linéaire, décrit comme de la mémoire ordinaire.
fn linear_caps(caps: &gst::CapsRef) -> Option<gst::Caps> {
    match caps.structure(0)?.get::<&str>("drm-format").ok()? {
        "AR24" => plain_caps(caps, "BGRA", size(caps)?),
        "XR24" => plain_caps(caps, "BGRx", size(caps)?),
        _ => None,
    }
}

/// Dernière image d'une capture d'écran en cours, libérée avec sa source.
type Captured = Mutex<Option<gst::Sample>>;
static CAPTURE: Mutex<Weak<Captured>> = Mutex::new(Weak::new());

#[derive(Default)]
struct Share {
    /// Caps d'entrée et de sortie, tant que la source livre des DMABuf.
    caps: Option<(gst::Caps, gst::Caps)>,
    route: usize,
    converter: Option<Converter>,
    last: Option<(gst::Buffer, Instant)>,
    /// L'image de la capture a déjà été fournie à cette piste.
    seeded: bool,
}

impl Share {
    fn convert(&mut self, buffer: &gst::Buffer) -> Option<gst::Buffer> {
        let (input, output) = self.caps.as_ref()?;
        while self.route < ROUTES.len() {
            if self.converter.is_none() {
                self.converter = Converter::new(self.route, input, output);
            }
            if let Some(converted) = self.converter.as_ref().and_then(|c| c.convert(buffer)) {
                return Some(converted);
            }
            trace(format_args!(
                "écran : conversion impossible par « {} »",
                ROUTES[self.route]
            ));
            self.converter = None;
            self.route += 1;
        }
        None
    }

    /// L'image à renvoyer si l'écran n'a pas bougé depuis `REPEAT_EVERY`.
    fn repeat(&mut self) -> Option<gst::Buffer> {
        let (last, since) = self.last.as_mut()?;
        let elapsed = since.elapsed();
        if elapsed < REPEAT_EVERY {
            return None;
        }
        let mut copy = last.copy();
        let buffer = copy.make_mut();
        let pts = buffer.pts()? + gst::ClockTime::try_from(elapsed).ok()?;
        buffer.set_pts(pts);
        buffer.set_offset(REPEATED);
        *last = copy.clone();
        *since = Instant::now();
        Some(copy)
    }
}

/// Vrai pour la source d'une piste envoyée, et non pour celle d'un aperçu.
fn is_outgoing(element: &gst::Element) -> bool {
    std::iter::successors(element.parent(), |object| object.parent())
        .any(|parent| parent.name().starts_with("outgoing-video-source"))
}

/// Vrai si la piste envoyée est bien un partage : l'écran ne doit jamais partir à la place
/// d'une caméra.
fn is_screen(source: &gst::Element) -> bool {
    source
        .parent()
        .and_downcast::<gst::Element>()
        .and_then(|stream| stream.src_pads().first()?.peer()?.stream()?.tags())
        .is_some_and(|tags| {
            tags.get::<gst::tags::Title>()
                .is_some_and(|t| t.get() == SCREEN_TITLE)
        })
}

/// Image de la capture, datée de maintenant (WebKit date les siennes sur l'horloge système).
fn captured_now() -> Option<gst::Sample> {
    let capture = CAPTURE.lock().unwrap().upgrade()?;
    let sample = capture.lock().unwrap().clone()?;
    let mut buffer = sample.buffer()?.copy();
    buffer.make_mut().set_pts(gst::SystemClock::obtain().time());
    Some(
        gst::Sample::builder()
            .caps(&sample.caps_owned()?)
            .buffer(&buffer)
            .build(),
    )
}

/// Entretient une piste envoyée tant qu'elle existe.
fn keep_alive(source: &gst::glib::WeakRef<gst::Element>, share: &Mutex<Share>) {
    loop {
        std::thread::sleep(REPEAT_EVERY / 2);
        let Some(source) = source.upgrade() else {
            return;
        };
        let mut state = share.lock().unwrap();
        let repeated = state.repeat();
        let seed = state.last.is_none() && !state.seeded;
        drop(state);
        if let Some(buffer) = repeated {
            // Refusée si la source s'arrête : la répétition reprendra à l'image suivante.
            let flow = source.emit_by_name::<gst::FlowReturn>("push-buffer", &[&buffer]);
            if flow != gst::FlowReturn::Ok {
                share.lock().unwrap().last = None;
            }
        } else if seed && is_screen(&source) {
            if let Some(sample) = captured_now() {
                trace(format_args!("écran : image de l'aperçu reprise"));
                let flow = source.emit_by_name::<gst::FlowReturn>("push-sample", &[&sample]);
                share.lock().unwrap().seeded = flow == gst::FlowReturn::Ok;
            }
        }
    }
}

/// À appeler à la création de chaque `pipewiresrc` : retient la dernière image d'un écran.
pub fn watch_capture(source: &gst::Element) {
    let Some(pad) = source.static_pad("src") else {
        return;
    };
    let capture = Arc::new(Captured::default());
    pad.add_probe(gst::PadProbeType::BUFFER, move |pad, info| {
        // WebKit nomme la source après sa création ; une caméra PipeWire porte un autre nom.
        let screen = pad
            .parent()
            .is_some_and(|source| source.name().contains("capturer_pipewiresrc"));
        if let (true, Some(gst::PadProbeData::Buffer(buffer))) = (screen, &info.data) {
            *capture.lock().unwrap() = pad
                .current_caps()
                .filter(|caps| is_dmabuf(caps))
                .map(|caps| gst::Sample::builder().caps(&caps).buffer(buffer).build());
            *CAPTURE.lock().unwrap() = Arc::downgrade(&capture);
        }
        gst::PadProbeReturn::Ok
    });
}

/// À appeler à la création de chaque `appsrc`.
pub fn watch_track(source: &gst::Element) {
    if !source.name().starts_with("capture-videosrc") {
        return;
    }
    let Some(pad) = source.static_pad("src") else {
        return;
    };
    let share = Arc::new(Mutex::new(Share::default()));
    let (weak, started) = (source.downgrade(), Once::new());
    pad.add_probe(
        gst::PadProbeType::BUFFER
            | gst::PadProbeType::EVENT_DOWNSTREAM
            | gst::PadProbeType::EVENT_FLUSH,
        move |_, info| match &mut info.data {
            Some(gst::PadProbeData::Event(event)) => {
                on_event(&weak, &share, &started, event);
                gst::PadProbeReturn::Ok
            }
            Some(gst::PadProbeData::Buffer(buffer)) => on_buffer(&share, buffer),
            _ => gst::PadProbeReturn::Ok,
        },
    );
}

fn on_event(
    source: &gst::glib::WeakRef<gst::Element>,
    share: &Arc<Mutex<Share>>,
    started: &Once,
    event: &mut gst::Event,
) {
    let outgoing = || source.upgrade().is_some_and(|source| is_outgoing(&source));
    match event.view() {
        gst::EventView::StreamStart(_) if outgoing() => started.call_once(|| {
            let (source, share) = (source.clone(), Arc::clone(share));
            let _ = std::thread::Builder::new()
                .name("pv-ecran-fixe".into())
                .spawn(move || keep_alive(&source, &share));
        }),
        gst::EventView::Caps(caps) => {
            let caps = caps.caps_owned();
            let output = (is_dmabuf(&caps) && outgoing())
                .then(|| encoder_caps(&caps))
                .flatten();
            let mut share = share.lock().unwrap();
            *share = Share {
                seeded: true,
                ..Share::default()
            };
            if let Some(output) = output {
                trace(format_args!("écran : {caps} converti en {output}"));
                *event = gst::event::Caps::builder(&output)
                    .seqnum(event.seqnum())
                    .build();
                share.caps = Some((caps, output));
            }
        }
        // WebKit vide la source quand une piste en pause reprend : repartir de l'image actuelle.
        gst::EventView::FlushStart(_) => {
            let mut share = share.lock().unwrap();
            share.last = None;
            share.seeded = false;
        }
        gst::EventView::Eos(_) => share.lock().unwrap().last = None,
        _ => {}
    }
}

fn on_buffer(share: &Mutex<Share>, buffer: &mut gst::Buffer) -> gst::PadProbeReturn {
    let mut state = share.lock().unwrap();
    if state.caps.is_none() || buffer.offset() == REPEATED {
        return gst::PadProbeReturn::Ok;
    }
    let Some(converted) = state.convert(buffer) else {
        return gst::PadProbeReturn::Drop;
    };
    state.last = Some((converted.clone(), Instant::now()));
    *buffer = converted;
    gst::PadProbeReturn::Ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tient_en_1080p_sans_deformer() {
        assert_eq!(fitted((2560, 1440)), (1920, 1080));
        assert_eq!(fitted((3440, 1440)), (1920, 802));
        assert_eq!(fitted((1440, 2560)), (606, 1080));
        assert_eq!(fitted((1281, 721)), (1280, 720));
        assert_eq!(fitted((1920, 1080)), (1920, 1080));
    }

    /// Voie de secours sans carte graphique : dimensions, format et date de l'image rendue.
    #[test]
    fn convertit_par_le_processeur() {
        gst::init().unwrap();
        let input = gst::Caps::builder("video/x-raw")
            .features(["memory:DMABuf"])
            .field("format", "DMA_DRM")
            .field("drm-format", "AR24")
            .field("width", 2560)
            .field("height", 1440)
            .field("framerate", gst::Fraction::new(0, 1))
            .build();
        assert!(is_dmabuf(&input));
        let output = encoder_caps(&input).unwrap();
        assert!(!is_dmabuf(&output));

        let mut buffer = gst::Buffer::from_mut_slice(vec![0xff_u8; 2560 * 1440 * 4]);
        let date = gst::ClockTime::from_seconds(7);
        buffer.make_mut().set_pts(date);
        let mut share = Share {
            caps: Some((input, output)),
            route: 1,
            ..Share::default()
        };
        let converted = share.convert(&buffer).expect("image convertie");
        assert_eq!(converted.size(), 1920 * 1080 * 3 / 2);
        assert_eq!(converted.pts(), Some(date));
        assert!(
            converted.map_readable().unwrap()[0] > 200,
            "le blanc doit rester clair"
        );
    }

    #[test]
    fn repete_une_image_fixe_en_avancant_sa_date() {
        gst::init().unwrap();
        let mut buffer = gst::Buffer::with_size(4).unwrap();
        buffer.make_mut().set_pts(gst::ClockTime::from_seconds(7));
        let mut share = Share {
            last: Some((buffer.clone(), Instant::now())),
            ..Share::default()
        };
        assert!(share.repeat().is_none(), "l'écran vient de bouger");
        share.last = Some((buffer, Instant::now() - REPEAT_EVERY));
        let repeated = share.repeat().expect("image répétée");
        assert!(repeated.pts() >= Some(gst::ClockTime::from_mseconds(7500)));
        assert_eq!(repeated.offset(), REPEATED);
        assert!(share.repeat().is_none());
    }
}
