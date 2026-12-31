//! Son de l'appel : capture traitée, mixage des participants, sortie.
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
#[cfg(target_os = "macos")]
use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use gst::prelude::*;
use livekit::webrtc::audio_frame::AudioFrame;
use livekit::webrtc::audio_source::native::NativeAudioSource;
use livekit::webrtc::audio_source::AudioSourceOptions;
use livekit::webrtc::native::apm::AudioProcessingModule;
use nnnoiseless::DenoiseState;
use serde::Deserialize;

const RATE: i32 = 48_000;
/// 10 ms, l'unité de WebRTC et de RNNoise à 48 kHz.
const BLOCK: usize = 480;
/// Avance d'un participant avant lecture, et retard maximal avant de jeter du son.
const START: usize = 3 * BLOCK * 2;
const LIMIT: usize = 12 * BLOCK * 2;
/// macOS : délai avant de rendre les périphériques. En changeant de salon, ils restent ouverts ;
/// sinon un casque Bluetooth quitte puis reprend le mode appel, avec un saut de qualité.
#[cfg(target_os = "macos")]
const LINGER: Duration = Duration::from_secs(3);

/// Réglages de l'interface. Les périphériques sont désignés par leur nom affiché.
#[derive(Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub input: Option<String>,
    pub output: Option<String>,
    /// Sortie des partages d'écran quand elle est distincte de celle des voix.
    pub stream_output: Option<String>,
    pub separate_stream: bool,
    pub echo_cancellation: bool,
    pub noise_suppression: bool,
    pub auto_gain_control: bool,
    pub rnnoise: bool,
    pub input_gain: f32,
    pub threshold_db: f32,
    pub gating: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            input: None,
            output: None,
            stream_output: None,
            separate_stream: false,
            echo_cancellation: true,
            noise_suppression: true,
            auto_gain_control: true,
            rnnoise: false,
            input_gain: 1.0,
            threshold_db: -50.0,
            gating: false,
        }
    }
}

/// Seuil de voix : mêmes constantes que frontend/src/audio/voiceGate.ts.
#[derive(Default)]
struct Gate {
    envelope: f32,
    hold: usize,
    gain: f32,
}

impl Gate {
    /// Rend le niveau le plus fort (dBFS) et si une voix est détectée.
    fn run(&mut self, samples: &mut [f32], threshold_db: f32, gating: bool) -> (f32, bool) {
        let rate = RATE as f32;
        let smooth = 1.0 - (-1.0 / (0.010 * rate)).exp();
        let threshold = 10f32.powf(threshold_db / 10.0);
        let mut loudest = 0f32;
        for s in samples.iter_mut() {
            let x = *s / 32768.0;
            self.envelope += (x * x - self.envelope) * smooth;
            loudest = loudest.max(self.envelope);
            if self.envelope > threshold {
                self.hold = (0.300 * rate) as usize;
            } else {
                self.hold = self.hold.saturating_sub(1);
            }
            self.gain = if !gating || self.hold > 0 {
                (self.gain + 1.0 / (0.005 * rate)).min(1.0)
            } else {
                (self.gain - 1.0 / (0.050 * rate)).max(0.0)
            };
            *s *= self.gain;
        }
        (decibels(loudest), self.hold > 0)
    }
}

/// Niveau du micro depuis le dernier relevé. Les blocs font 10 ms et les relevés
/// partent toutes les 50 ms : garder seulement le dernier bloc manquerait les pics
/// de la voix, et l'indicateur resterait sous le seuil qui décide de l'envoi.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MicLevel {
    /// Niveau le plus fort (dBFS).
    db: f32,
    /// Voix détectée sur au moins un bloc.
    active: bool,
}

impl MicLevel {
    const SILENT: Self = Self {
        db: -100.0,
        active: false,
    };

    fn add(&mut self, (db, active): (f32, bool)) {
        self.db = self.db.max(db);
        self.active |= active;
    }
}

fn decibels(mean_square: f32) -> f32 {
    (10.0 * mean_square.max(1e-10).log10()).max(-100.0)
}

/// Un son distant : sa file, son volume et la sortie où il passe.
struct Voice {
    queue: VecDeque<i16>,
    playing: bool,
    gain: f32,
    applied: f32,
    stream: bool,
    loudest: f32,
}

#[derive(Default)]
struct Mixer(HashMap<String, Voice>);

impl Mixer {
    fn push(&mut self, sid: &str, samples: &[i16]) {
        let Some(voice) = self.0.get_mut(sid) else {
            return;
        };
        let energy: f32 = samples
            .iter()
            .map(|s| (*s as f32 / 32768.0).powi(2))
            .sum::<f32>()
            / samples.len().max(1) as f32;
        voice.loudest = voice.loudest.max(energy);
        voice.queue.extend(samples);
        if voice.queue.len() > LIMIT {
            voice.queue.drain(..voice.queue.len() - START);
        }
    }

    /// 10 ms stéréo des sons retenus par `keep`.
    fn mix(&mut self, keep: impl Fn(bool) -> bool) -> [i16; BLOCK * 2] {
        let mut sum = [0f32; BLOCK * 2];
        for voice in self.0.values_mut().filter(|v| keep(v.stream)) {
            voice.playing = voice.queue.len() >= if voice.playing { BLOCK * 2 } else { START };
            if !voice.playing {
                continue;
            }
            let step = (voice.gain - voice.applied) / (BLOCK * 2) as f32;
            for (out, s) in sum.iter_mut().zip(voice.queue.drain(..BLOCK * 2)) {
                voice.applied += step;
                *out += s as f32 * voice.applied;
            }
            voice.applied = voice.gain;
        }
        sum.map(|s| s.clamp(-32768.0, 32767.0) as i16)
    }
}

struct Shared {
    settings: Mutex<Settings>,
    apm: Mutex<Option<AudioProcessingModule>>,
    mixer: Mutex<Mixer>,
    /// Volumes demandés, gardés quand une reconnexion rend la même piste.
    gains: Mutex<HashMap<String, f32>>,
    /// Niveau du micro depuis le dernier relevé.
    mic: Mutex<MicLevel>,
}

pub struct Audio {
    shared: Arc<Shared>,
    source: NativeAudioSource,
    pipelines: Arc<Mutex<Open>>,
}

/// Les périphériques ouverts.
#[derive(Default)]
struct Open {
    all: Vec<(&'static str, gst::Pipeline)>,
    /// Change à chaque début et fin d'appel : une fermeture différée périmée est ignorée.
    #[cfg(target_os = "macos")]
    call: u64,
}

impl Open {
    fn close(&mut self) {
        for (_, pipeline) in self.all.drain(..) {
            let _ = pipeline.set_state(gst::State::Null);
        }
    }
}

fn processing(s: &Settings) -> Option<AudioProcessingModule> {
    let any = s.echo_cancellation || s.noise_suppression || s.auto_gain_control;
    any.then(|| {
        AudioProcessingModule::new(
            s.echo_cancellation,
            s.auto_gain_control,
            true,
            s.noise_suppression,
        )
    })
}

impl Audio {
    pub fn new() -> Self {
        let settings = Settings::default();
        Self {
            shared: Arc::new(Shared {
                apm: Mutex::new(processing(&settings)),
                settings: Mutex::new(settings),
                mixer: Mutex::default(),
                gains: Mutex::default(),
                mic: Mutex::new(MicLevel::SILENT),
            }),
            // File à 0 : chaque bloc de 10 ms part aussitôt.
            source: NativeAudioSource::new(AudioSourceOptions::default(), RATE as u32, 1, 0),
            pipelines: Arc::default(),
        }
    }

    pub fn source(&self) -> NativeAudioSource {
        self.source.clone()
    }

    pub fn add(&self, sid: &str, stream: bool) {
        let known = self.shared.gains.lock().unwrap().get(sid).copied();
        self.shared.mixer.lock().unwrap().0.insert(
            sid.to_owned(),
            // Muet jusqu'au premier réglage de volume : jamais de son non demandé.
            Voice {
                queue: VecDeque::new(),
                playing: false,
                gain: known.unwrap_or(0.0),
                applied: 0.0,
                stream,
                loudest: 0.0,
            },
        );
    }

    pub fn remove(&self, sid: &str) {
        self.shared.mixer.lock().unwrap().0.remove(sid);
    }

    pub fn push(&self, sid: &str, samples: &[i16]) {
        self.shared.mixer.lock().unwrap().push(sid, samples);
    }

    pub fn volume(&self, sid: &str, gain: f32) {
        let gain = gain.clamp(0.0, 8.0);
        self.shared
            .gains
            .lock()
            .unwrap()
            .insert(sid.to_owned(), gain);
        if let Some(voice) = self.shared.mixer.lock().unwrap().0.get_mut(sid) {
            voice.gain = gain;
        }
    }

    /// Niveaux depuis le dernier appel : le micro, puis chaque son distant.
    pub fn levels(&self) -> ((f32, bool), Vec<(String, f32)>) {
        let mic = std::mem::replace(&mut *self.shared.mic.lock().unwrap(), MicLevel::SILENT);
        let mic = (mic.db, mic.active);
        let mut mixer = self.shared.mixer.lock().unwrap();
        let voices = mixer
            .0
            .iter_mut()
            .map(|(sid, v)| (sid.clone(), decibels(std::mem::take(&mut v.loudest))))
            .collect();
        (mic, voices)
    }

    /// Applique les réglages ; ne rouvre que les périphériques qui changent.
    pub fn configure(&self, next: Settings) -> Result<()> {
        let previous = std::mem::replace(&mut *self.shared.settings.lock().unwrap(), next.clone());
        if (
            previous.echo_cancellation,
            previous.noise_suppression,
            previous.auto_gain_control,
        ) != (
            next.echo_cancellation,
            next.noise_suppression,
            next.auto_gain_control,
        ) {
            *self.shared.apm.lock().unwrap() = processing(&next);
        }
        let running = !self.pipelines.lock().unwrap().all.is_empty();
        if !running {
            return Ok(());
        }
        if previous.input != next.input {
            self.open_input()?;
        }
        if previous.output != next.output || previous.separate_stream != next.separate_stream {
            self.open_output(false)?;
        }
        if (previous.stream_output, previous.separate_stream)
            != (next.stream_output, next.separate_stream)
        {
            self.open_output(true)?;
        }
        Ok(())
    }

    /// Ouvre les sorties d'un appel, puis le micro. Un micro absent n'empêche pas d'écouter.
    pub fn start(&self) -> Result<()> {
        #[cfg(target_os = "macos")]
        {
            let mut open = self.pipelines.lock().unwrap();
            open.call += 1;
            // Encore ouverts depuis le salon précédent, réglages déjà appliqués.
            let ready = |wanted| open.all.iter().any(|(name, _)| *name == wanted);
            if ready("micro") && ready("sortie") {
                return Ok(());
            }
        }
        self.open_output(false)?;
        self.open_output(true)?;
        self.open_input()
    }

    /// Rouvre un périphérique tombé en panne (serveur de son relancé, micro débranché).
    pub fn repair(&self) {
        let broken: Vec<&'static str> = self
            .pipelines
            .lock()
            .unwrap()
            .all
            .iter()
            .filter(|(_, p)| {
                p.bus()
                    .and_then(|b| b.pop_filtered(&[gst::MessageType::Error, gst::MessageType::Eos]))
                    .is_some()
            })
            .map(|(name, _)| *name)
            .collect();
        for name in broken {
            log::warn!("son interrompu ({name}), reprise");
            let again = match name {
                "micro" => self.open_input(),
                "partages" => self.open_output(true),
                _ => self.open_output(false),
            };
            if let Err(e) = again {
                log::error!("reprise du son ({name}) : {e:#}");
            }
        }
    }

    pub fn stop(&self) {
        #[cfg(not(target_os = "macos"))]
        self.pipelines.lock().unwrap().close();
        #[cfg(target_os = "macos")]
        {
            let mut open = self.pipelines.lock().unwrap();
            open.call += 1;
            let (call, later) = (open.call, self.pipelines.clone());
            std::thread::spawn(move || {
                std::thread::sleep(LINGER);
                let mut open = later.lock().unwrap();
                if open.call == call {
                    open.close();
                }
            });
        }
        self.shared.mixer.lock().unwrap().0.clear();
        self.shared.gains.lock().unwrap().clear();
        *self.shared.mic.lock().unwrap() = MicLevel::SILENT;
    }

    fn replace(&self, name: &'static str, pipeline: Option<gst::Pipeline>) -> Result<()> {
        let all = &mut self.pipelines.lock().unwrap().all;
        if let Some(i) = all.iter().position(|(n, _)| *n == name) {
            let _ = all.swap_remove(i).1.set_state(gst::State::Null);
        }
        if let Some(pipeline) = pipeline {
            if let Err(e) = pipeline.set_state(gst::State::Playing) {
                let _ = pipeline.set_state(gst::State::Null);
                return Err(e).context(name);
            }
            all.push((name, pipeline));
        }
        Ok(())
    }

    fn open_input(&self) -> Result<()> {
        let label = self.shared.settings.lock().unwrap().input.clone();
        let source = crate::device(
            "Audio/Source",
            label.as_deref(),
            "MICRO",
            crate::DEFAULTS[0],
        )?;
        // Tampon court : sans cela, PulseAudio livre le micro par paquets de 200 ms.
        for (key, value) in [("buffer-time", 60_000i64), ("latency-time", 10_000i64)] {
            if source.has_property(key) {
                source.set_property(key, value);
            }
        }
        let rest = gst::parse::bin_from_description(
            "audioconvert ! audioresample ! audio/x-raw,format=S16LE,layout=interleaved,channels=1,rate=48000 ! \
             appsink name=sortie max-buffers=20 drop=true sync=false",
            true,
        )?;
        let sink = rest.by_name("sortie").context("appsink")?;
        let sink = sink
            .downcast::<gst_app::AppSink>()
            .map_err(|_| anyhow!("appsink"))?;
        let (shared, out) = (self.shared.clone(), self.source.clone());
        let mut pending: Vec<i16> = Vec::new();
        let mut denoise = DenoiseState::new();
        let mut gate = Gate::default();
        sink.set_callbacks(
            gst_app::AppSinkCallbacks::builder()
                .new_sample(move |sink| {
                    let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                    let map = sample
                        .buffer()
                        .and_then(|b| b.map_readable().ok())
                        .ok_or(gst::FlowError::Error)?;
                    pending.extend(
                        map.as_chunks::<2>()
                            .0
                            .iter()
                            .map(|b| i16::from_le_bytes(*b)),
                    );
                    // Thread de streaming cadencé par le micro, 100 blocs par seconde : blocs sur
                    // la pile, sans allocation (pas d'attente sur l'allocateur, pas de gigue).
                    for chunk in pending.as_chunks::<BLOCK>().0 {
                        let mut block = *chunk;
                        // Seuls les réglages utiles : cloner `Settings` copierait aussi les noms
                        // des périphériques.
                        let (rnnoise, input_gain, threshold_db, gating) = {
                            let s = shared.settings.lock().unwrap();
                            (s.rnnoise, s.input_gain, s.threshold_db, s.gating)
                        };
                        if let Some(apm) = shared.apm.lock().unwrap().as_mut() {
                            // Estimation de départ ; l'anti-écho affine lui-même ce délai.
                            let _ = apm.set_stream_delay_ms(80);
                            let _ = apm.process_stream(&mut block, RATE, 1);
                        }
                        let mut wave = block.map(|s| s as f32);
                        if rnnoise {
                            let mut clean = [0f32; BLOCK];
                            denoise.process_frame(&mut clean, &wave);
                            wave = clean;
                        }
                        wave.iter_mut().for_each(|s| *s *= input_gain);
                        let level = gate.run(&mut wave, threshold_db, gating);
                        shared.mic.lock().unwrap().add(level);
                        let samples = wave.map(|s| s.clamp(-32768.0, 32767.0) as i16);
                        let frame = AudioFrame {
                            data: (&samples[..]).into(),
                            sample_rate: RATE as u32,
                            num_channels: 1,
                            samples_per_channel: BLOCK as u32,
                        };
                        let _ = futures_util::FutureExt::now_or_never(out.capture_frame(&frame));
                    }
                    let used = pending.len() / BLOCK * BLOCK;
                    pending.drain(..used);
                    Ok(gst::FlowSuccess::Ok)
                })
                .build(),
        );
        self.replace("micro", Some(join(source, rest)?))
    }

    /// `stream` : la sortie propre aux partages d'écran, si elle est distincte.
    fn open_output(&self, stream: bool) -> Result<()> {
        let name = if stream { "partages" } else { "sortie" };
        let settings = self.shared.settings.lock().unwrap().clone();
        let separate = settings.separate_stream;
        if stream && !separate {
            return self.replace(name, None);
        }
        let label = if stream {
            settings.stream_output
        } else {
            settings.output
        };
        let sink = crate::device("Audio/Sink", label.as_deref(), "SORTIE", crate::DEFAULTS[1])?;
        for (key, value) in [("buffer-time", 60_000i64), ("latency-time", 10_000i64)] {
            if sink.has_property(key) {
                sink.set_property(key, value);
            }
        }
        let bin = gst::parse::bin_from_description(
            "appsrc name=entree format=time max-bytes=3840 caps=audio/x-raw,format=S16LE,layout=interleaved,channels=2,rate=48000 ! \
             audioconvert ! audioresample",
            true,
        )?;
        let source = bin.by_name("entree").context("appsrc")?;
        let source = source
            .downcast::<gst_app::AppSrc>()
            .map_err(|_| anyhow!("appsrc"))?;
        let shared = self.shared.clone();
        let mut blocks = 0u64;
        source.set_callbacks(
            gst_app::AppSrcCallbacks::builder()
                .need_data(move |source, _| {
                    let keep = |of_stream: bool| !separate || of_stream == stream;
                    let mixed = shared.mixer.lock().unwrap().mix(keep);
                    if !stream {
                        if let Some(apm) = shared.apm.lock().unwrap().as_mut() {
                            // La référence de l'anti-écho est une copie : la sortie reste intacte.
                            let mut reference = mixed;
                            let _ = apm.process_reverse_stream(&mut reference, RATE, 2);
                        }
                    }
                    // Taille connue d'avance : une allocation au lieu d'une dizaine (flat_map).
                    let mut bytes = Vec::with_capacity(mixed.len() * 2);
                    for sample in mixed {
                        bytes.extend_from_slice(&sample.to_le_bytes());
                    }
                    let mut buffer = gst::Buffer::from_mut_slice(bytes);
                    if let Some(b) = buffer.get_mut() {
                        b.set_pts(gst::ClockTime::from_mseconds(blocks * 10));
                        b.set_duration(gst::ClockTime::from_mseconds(10));
                    }
                    blocks += 1;
                    let _ = source.push_buffer(buffer);
                })
                .build(),
        );
        self.replace(name, Some(join(bin.upcast(), sink)?))
    }
}

fn join(first: gst::Element, second: impl IsA<gst::Element>) -> Result<gst::Pipeline> {
    let pipeline = gst::Pipeline::new();
    pipeline.add(&first)?;
    pipeline.add(&second)?;
    first.link(&second)?;
    Ok(pipeline)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(gain: f32, stream: bool) -> Voice {
        Voice {
            queue: VecDeque::new(),
            playing: false,
            gain,
            applied: gain,
            stream,
            loudest: 0.0,
        }
    }

    #[test]
    fn mix_applies_volume_and_keeps_buses_apart() {
        let mut mixer = Mixer::default();
        mixer.0.insert("a".into(), voice(0.5, false));
        mixer.0.insert("b".into(), voice(1.0, true));
        for _ in 0..3 {
            mixer.push("a", &[1000; BLOCK * 2]);
            mixer.push("b", &[200; BLOCK * 2]);
        }
        assert_eq!(mixer.mix(|stream| !stream)[0], 500);
        assert_eq!(mixer.mix(|_| true)[0], 700);
    }

    #[test]
    fn mix_waits_for_a_head_start_and_drops_old_sound() {
        let mut mixer = Mixer::default();
        mixer.0.insert("a".into(), voice(1.0, false));
        mixer.push("a", &[1000; BLOCK * 2]);
        assert_eq!(mixer.mix(|_| true)[0], 0);
        for _ in 0..50 {
            mixer.push("a", &[1000; BLOCK * 2]);
        }
        assert!(mixer.0["a"].queue.len() <= LIMIT);
    }

    #[test]
    fn mix_saturates_instead_of_wrapping() {
        let mut mixer = Mixer::default();
        mixer.0.insert("a".into(), voice(4.0, false));
        for _ in 0..3 {
            mixer.push("a", &[30000; BLOCK * 2]);
        }
        assert_eq!(mixer.mix(|_| true)[0], i16::MAX);
    }

    #[test]
    fn mic_level_keeps_the_loudest_block_since_the_last_report() {
        let mut mic = MicLevel::SILENT;
        mic.add((-30.0, true));
        mic.add((-70.0, false));
        assert_eq!(
            mic,
            MicLevel {
                db: -30.0,
                active: true
            }
        );
    }

    #[test]
    fn gate_mutes_silence_and_opens_on_voice() {
        let mut gate = Gate::default();
        let mut quiet = vec![5.0; 48_000];
        let (_, active) = gate.run(&mut quiet, -50.0, true);
        assert!(!active && quiet[47_999] == 0.0);
        let mut loud = vec![8000.0; 4800];
        let (level, active) = gate.run(&mut loud, -50.0, true);
        assert!(active && loud[4799] == 8000.0 && (level + 12.2).abs() < 0.5);
        let mut open = vec![5.0; 480];
        Gate {
            gain: 1.0,
            ..Gate::default()
        }
        .run(&mut open, -50.0, false);
        assert_eq!(open[0], 5.0);
    }
}
