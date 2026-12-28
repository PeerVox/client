//! Deux webrtcbin reliés dans le même processus, deux voix Opus groupées : chaque pad reçu
//! doit porter l'étiquette de son propre transceiver, la fin d'une voix ne doit pas couper
//! l'autre, et « close » doit rendre la main.
//!
//! Compiler d'abord le module livré : `cargo build --release && cargo test`.
//! `BSMIDFIX_PLUGIN_DIR` désigne un autre dossier.

use std::{
    collections::HashMap,
    env,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

use gst::prelude::*;
use gst_webrtc::{WebRTCSDPType, WebRTCSessionDescription};

const TIMEOUT: Duration = Duration::from_secs(20);

fn plugin_dir() -> PathBuf {
    env::var_os("BSMIDFIX_PLUGIN_DIR").map_or_else(
        || PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/release")),
        PathBuf::from,
    )
}

fn webrtcbin(name: &str) -> gst::Element {
    gst::ElementFactory::make("webrtcbin")
        .name(name)
        .property_from_str("bundle-policy", "max-bundle")
        .build()
        .expect("webrtcbin (gst-plugins-bad et libnice requis)")
}

fn describe(peer: &gst::Element, action: &str) -> WebRTCSessionDescription {
    let promise = gst::Promise::new();
    peer.emit_by_name::<()>(action, &[&None::<gst::Structure>, &promise]);
    promise.wait();
    let field = action.trim_start_matches("create-");
    let reply = promise.get_reply().expect("réponse SDP");
    reply.get::<WebRTCSessionDescription>(field).expect("SDP")
}

fn set(peer: &gst::Element, action: &str, description: &WebRTCSessionDescription) {
    let promise = gst::Promise::new();
    peer.emit_by_name::<()>(action, &[description, &promise]);
    promise.wait();
}

/// WebKit distingue les voix par `msid` : on en donne un différent à chaque ligne.
fn with_msids(offer: &WebRTCSessionDescription) -> WebRTCSessionDescription {
    let mut text = String::new();
    let mut voice = 0;
    for line in offer.sdp().as_text().unwrap().lines() {
        if line.starts_with("a=msid:") {
            continue;
        }
        text.push_str(line);
        text.push_str("\r\n");
        if line.starts_with("a=mid:") {
            text.push_str(&format!("a=msid:flux{voice} piste{voice}\r\n"));
            voice += 1;
        }
    }
    let sdp = gst_sdp::SDPMessage::parse_buffer(text.as_bytes()).unwrap();
    WebRTCSessionDescription::new(WebRTCSDPType::Offer, sdp)
}

#[test]
fn etiquette_chaque_voix_et_ferme_sans_bloquer() {
    let log = env::temp_dir().join(format!("bsmidfix-{}.log", std::process::id()));
    env::set_var("GST_PLUGIN_PATH", plugin_dir());
    env::set_var("GST_REGISTRY", log.with_extension("registry"));
    env::set_var("GST_TRACERS", "bsmidfix");
    env::set_var("BSMIDFIX_LOG", &log);
    gst::init().unwrap();

    let pipeline = gst::Pipeline::new();
    let (sender, receiver) = (webrtcbin("emetteur"), webrtcbin("recepteur"));
    pipeline.add_many([&sender, &receiver]).unwrap();
    let mut sources = Vec::new();
    for voice in 0..2 {
        let source = gst::parse::bin_from_description(
            &format!(
                "audiotestsrc is-live=true ! opusenc ! rtpopuspay pt=96 ssrc={} ! \
                 capsfilter caps=application/x-rtp,media=audio,encoding-name=OPUS,payload=96",
                1000 + voice
            ),
            true,
        )
        .unwrap();
        pipeline.add(&source).unwrap();
        let sink = sender.request_pad_simple("sink_%u").unwrap();
        source.static_pad("src").unwrap().link(&sink).unwrap();
        sources.push(source);
    }
    for (from, to) in [(&sender, &receiver), (&receiver, &sender)] {
        let to = to.downgrade();
        from.connect("on-ice-candidate", false, move |args| {
            let line = args[1].get::<u32>().unwrap();
            let candidate = args[2].get::<String>().unwrap();
            to.upgrade()?
                .emit_by_name::<()>("add-ice-candidate", &[&line, &candidate]);
            None
        });
    }

    // Les caps sont relevées en aval, une fois le premier paquet passé : c'est ce que voit WebKit.
    let (found, voices) = mpsc::channel();
    let weak = pipeline.downgrade();
    receiver.connect_pad_added(move |_, pad| {
        let sink = gst::ElementFactory::make("fakesink").build().unwrap();
        weak.upgrade().unwrap().add(&sink).unwrap();
        sink.sync_state_with_parent().unwrap();
        let input = sink.static_pad("sink").unwrap();
        let (found, source) = (found.clone(), pad.clone());
        input.add_probe(gst::PadProbeType::BUFFER, move |input, _| {
            let mid = source
                .property::<gst_webrtc::WebRTCRTPTransceiver>("transceiver")
                .property::<String>("mid");
            let _ = found.send((mid, input.current_caps().unwrap()));
            gst::PadProbeReturn::Ok
        });
        pad.link(&input).unwrap();
    });

    pipeline.set_state(gst::State::Playing).unwrap();
    std::thread::sleep(Duration::from_millis(500)); // caps négociées avant l'offre
    let offer = with_msids(&describe(&sender, "create-offer"));
    set(&receiver, "set-remote-description", &offer);
    set(&sender, "set-local-description", &offer);
    let answer = describe(&receiver, "create-answer");
    set(&receiver, "set-local-description", &answer);
    set(&sender, "set-remote-description", &answer);

    let mut labels = HashMap::new();
    while labels.len() < 2 {
        let (mid, caps) = voices.recv_timeout(TIMEOUT).expect("deux voix attendues");
        let caps = caps.structure(0).unwrap();
        assert_eq!(caps.get::<&str>("a-mid").unwrap(), mid);
        labels.insert(mid, caps.get::<String>("a-msid").unwrap());
    }
    let mut msids: Vec<_> = labels.values().cloned().collect();
    msids.sort();
    assert_eq!(msids, ["flux0 piste0", "flux1 piste1"]);

    // Première voix coupée : la seconde doit continuer d'arriver.
    let ended = gst::event::Eos::new();
    sources[0].static_pad("src").unwrap().push_event(ended);
    std::thread::sleep(Duration::from_secs(1)); // paquets déjà en route
    while voices.try_recv().is_ok() {}
    let deadline = Instant::now() + Duration::from_secs(5);
    let alive = std::iter::from_fn(|| {
        voices
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .ok()
    })
    .any(|(mid, _)| labels[&mid] == "flux1 piste1");
    assert!(alive, "la fin d'une voix a coupé l'autre");

    // « close » n'existe que depuis GStreamer 1.28 ; WebKit ne l'utilise qu'à partir de là.
    if gst::glib::subclass::SignalId::lookup("close", receiver.type_()).is_some() {
        let (closed, wait) = mpsc::channel();
        let promise = gst::Promise::with_change_func(move |_| closed.send(()).unwrap());
        let started = Instant::now();
        receiver.emit_by_name::<()>("close", &[&Some(promise)]);
        println!("émission de close : {:?}", started.elapsed());
        wait.recv_timeout(TIMEOUT).expect("promesse de fermeture");
        assert!(std::fs::read_to_string(&log)
            .unwrap()
            .contains("fermeture différée"));
    }
    pipeline.set_state(gst::State::Null).unwrap();
    println!("{}", std::fs::read_to_string(&log).unwrap());
}
