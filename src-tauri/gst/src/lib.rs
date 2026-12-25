//! Correctif pour WebKitGTK + webrtcbin (GStreamer 1.28) face à un SFU.
//!
//! En BUNDLE, les caps d'un pad source de webrtcbin sont construites d'après le type de
//! charge : toutes les voix Opus reçoivent l'`a-mid` et l'`a-msid` de la première ligne
//! audio. WebKit rattache alors chaque voix à la première piste (« Calling setBin twice ») :
//! les suivantes sont muettes.
//!
//! Ce module, chargé comme « tracer » GStreamer, réécrit les caps de chaque pad avec les
//! valeurs du transceiver réel de ce pad.
//!
//! Il évite aussi un interblocage : « close » attend la fin du thread de webrtcbin, qui peut
//! lui-même attendre le thread principal (réponse à un getStats en vol, WebKit utilisant
//! callOnMainThreadAndWait). La fermeture est donc exécutée sur un thread à part ; WebKit en
//! attend déjà le résultat de façon asynchrone, par la promesse.

use std::{cell::Cell, fs::OpenOptions, io::Write};

use gst::{glib, prelude::*, subclass::prelude::*};

/// Ajoute une ligne à `$BSMIDFIX_LOG` (aucun jeton ni adresse).
fn trace(line: std::fmt::Arguments) {
    let Some(path) = std::env::var_os("BSMIDFIX_LOG") else {
        return;
    };
    if let Ok(mut file) = OpenOptions::new().append(true).create(true).open(path) {
        let _ = writeln!(file, "{line}");
    }
}

/// Étiquettes de la ligne média à laquelle appartient un pad.
struct Ids {
    mid: String,
    msid: Option<String>,
}

impl Ids {
    fn of(webrtcbin: &gst::Element, pad: &gst::Pad) -> Result<Self, String> {
        let transceiver: gst_webrtc::WebRTCRTPTransceiver =
            property(pad, "transceiver").ok_or("pas de transceiver")?;
        let mid: Option<String> = property(&transceiver, "mid");
        let mline: Option<u32> = property(&transceiver, "mlineindex");
        let remote: Option<gst_webrtc::WebRTCSessionDescription> =
            property(webrtcbin, "remote-description");
        let media = remote
            .as_ref()
            .zip(mline)
            .and_then(|(remote, mline)| remote.sdp().media(mline));
        match (mid, media) {
            (Some(mid), Some(media)) => Ok(Self {
                mid,
                msid: media.attribute_val("msid").map(str::to_owned),
            }),
            (mid, _) => Err(format!(
                "ignoré (mid={mid:?}, remote={}, mline={mline:?})",
                remote.is_some()
            )),
        }
    }

    fn relabel(&self, caps: &gst::CapsRef) -> gst::Caps {
        let mut fixed = caps.to_owned();
        for structure in fixed.make_mut().iter_mut() {
            structure.set("a-mid", &self.mid);
            if let Some(msid) = &self.msid {
                structure.set("a-msid", msid);
            }
        }
        fixed
    }
}

/// Lecture tolérante : une propriété absente, nulle ou d'un autre type ne doit pas faire
/// paniquer le processus web.
fn property<T: for<'a> glib::value::FromValue<'a>>(
    object: &impl IsA<glib::Object>,
    name: &str,
) -> Option<T> {
    object.find_property(name)?;
    object.property_value(name).get().ok()
}

fn on_pad_added(webrtcbin: &gst::Element, pad: &gst::Pad) {
    if pad.direction() != gst::PadDirection::Src {
        return;
    }
    let ids = match Ids::of(webrtcbin, pad) {
        Ok(ids) => ids,
        Err(reason) => return trace(format_args!("{}: {reason}", pad.name())),
    };

    let (caps, how) = match pad.current_caps() {
        Some(caps) => (caps, "current"),
        None => (pad.query_caps(None), "query"),
    };
    match caps.structure(0) {
        Some(first) if !caps.is_any() => {
            let text = |field| first.get::<&str>(field).unwrap_or("(absent)");
            trace(format_args!(
                "{}: {}/{} ssrc={} caps={how} a-mid {} -> {}, msid {}",
                pad.name(),
                text("media"),
                text("encoding-name"),
                first.get::<u32>("ssrc").unwrap_or(0),
                text("a-mid"),
                ids.mid,
                ids.msid.as_deref().unwrap_or("(absent)"),
            ));
            let _ = pad.store_sticky_event(&gst::event::Caps::new(&ids.relabel(&caps)));
        }
        _ => trace(format_args!(
            "{}: caps indisponibles, mid {}",
            pad.name(),
            ids.mid
        )),
    }

    // Les caps repoussées plus tard sur le pad sont réécrites elles aussi.
    pad.add_probe(gst::PadProbeType::EVENT_DOWNSTREAM, move |_, info| {
        if let Some(gst::PadProbeData::Event(event)) = &mut info.data {
            let fixed = match event.view() {
                gst::EventView::Caps(caps) => Some(ids.relabel(caps.caps())),
                _ => None,
            };
            if let Some(fixed) = fixed {
                *event = gst::event::Caps::builder(&fixed)
                    .seqnum(event.seqnum())
                    .build();
            }
        }
        gst::PadProbeReturn::Ok
    });
}

thread_local! {
    /// Posé sur le thread de fermeture, pour laisser passer sa propre émission.
    static IN_CLOSER: Cell<bool> = const { Cell::new(false) };
}

/// « close » est RUN_LAST : ce gestionnaire passe avant celui de webrtcbin.
fn on_close(webrtcbin: &gst::Element, promise: Option<gst::Promise>) {
    if IN_CLOSER.get() {
        return;
    }
    let target = webrtcbin.clone();
    let closer = std::thread::Builder::new()
        .name("bs-webrtc-close".into())
        .spawn(move || {
            IN_CLOSER.set(true);
            target.emit_by_name::<()>("close", &[&promise]);
        });
    // Sans thread disponible, la fermeture suit son cours normal.
    if closer.is_ok() {
        webrtcbin.stop_signal_emission_by_name("close");
        trace(format_args!("fermeture différée"));
    }
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct MidFix;

    #[glib::object_subclass]
    impl ObjectSubclass for MidFix {
        const NAME: &'static str = "BsMidFix";
        type Type = super::MidFix;
        type ParentType = gst::Tracer;
    }

    impl ObjectImpl for MidFix {
        fn constructed(&self) {
            self.parent_constructed();
            self.register_hook(TracerHook::ElementNew);
        }
    }

    impl GstObjectImpl for MidFix {}

    impl TracerImpl for MidFix {
        /// Branché à la création de webrtcbin, donc avant le gestionnaire de WebKit.
        fn element_new(&self, _ts: u64, element: &gst::Element) {
            if element.type_().name() != "GstWebRTCBin" {
                return;
            }
            trace(format_args!("webrtcbin surveillé"));
            element.connect_pad_added(on_pad_added);
            if glib::subclass::SignalId::lookup("close", element.type_()).is_some() {
                element.connect("close", false, |args| {
                    let webrtcbin = args.first()?.get::<gst::Element>().ok()?;
                    let promise = args.get(1)?.get::<Option<gst::Promise>>().ok()?;
                    on_close(&webrtcbin, promise);
                    None
                });
            }
        }
    }
}

glib::wrapper! {
    pub struct MidFix(ObjectSubclass<imp::MidFix>)
        @extends gst::Tracer, gst::Object;
}

fn plugin_init(plugin: &gst::Plugin) -> Result<(), glib::BoolError> {
    gst::Tracer::register(Some(plugin), "bsmidfix", MidFix::static_type())
}

gst::plugin_define!(
    bsmidfix,
    env!("CARGO_PKG_DESCRIPTION"),
    plugin_init,
    env!("CARGO_PKG_VERSION"),
    "AGPL",
    "peervox",
    "peervox",
    "https://github.com/PeerVox/client"
);
