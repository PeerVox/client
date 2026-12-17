//! Pipeline audio : capture → encodage Opus → envoi, réception → décodage → volume → lecture.
//! Les E/S sont des traits : la capture et la lecture matérielles (cpal) et le transport des
//! paquets (LiveKit) s'y branchent. Les périphériques choisis (`DeviceState`) sont portés par
//! le pipeline pour être transmis aux backends d'E/S.
use crate::codec::{CodecError, OpusDecoder, OpusEncoder, FRAME_SAMPLES};
use crate::device::DeviceState;

/// Source PCM : une trame de [`FRAME_SAMPLES`] échantillons, `None` si rien n'est disponible.
pub trait AudioSource {
    fn read_frame(&mut self) -> Option<Vec<i16>>;
}
/// Destination PCM (haut-parleur).
pub trait AudioSink {
    fn play(&mut self, pcm: &[i16]);
}
/// Envoi d'un paquet Opus vers le réseau.
pub trait PacketSink {
    fn send(&mut self, packet: &[u8]) -> Result<(), String>;
}

#[derive(Debug, thiserror::Error)]
pub enum PipelineError {
    #[error(transparent)]
    Codec(#[from] CodecError),
    #[error("envoi : {0}")]
    Send(String),
}

/// Volume de sortie en pourcent, 0–200 (100 = inchangé), comme `outputVolume` upstream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume(u16);
impl Volume {
    pub const MAX: u16 = 200;
    /// Borné à 0–200.
    pub fn new(percent: u16) -> Self {
        Self(percent.min(Self::MAX))
    }
    pub fn percent(self) -> u16 {
        self.0
    }
    /// Applique le gain avec saturation (pas de débordement au-dessus de 100 %).
    pub fn apply(self, pcm: &mut [i16]) {
        if self.0 == 100 {
            return;
        }
        for s in pcm {
            let v = i32::from(*s) * i32::from(self.0) / 100;
            *s = v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        }
    }
}
impl Default for Volume {
    fn default() -> Self {
        Self(100)
    }
}

pub struct AudioPipeline<S: AudioSource, P: PacketSink, K: AudioSink> {
    source: S,
    packets: P,
    sink: K,
    encoder: OpusEncoder,
    decoder: OpusDecoder,
    volume: Volume,
    muted: bool,
    devices: DeviceState,
}
impl<S: AudioSource, P: PacketSink, K: AudioSink> AudioPipeline<S, P, K> {
    pub fn new(
        source: S,
        packets: P,
        sink: K,
        devices: DeviceState,
    ) -> Result<Self, PipelineError> {
        Ok(Self {
            source,
            packets,
            sink,
            encoder: OpusEncoder::new()?,
            decoder: OpusDecoder::new()?,
            volume: Volume::default(),
            muted: false,
            devices,
        })
    }
    /// Périphériques sélectionnés, à utiliser pour ouvrir capture et lecture.
    pub fn devices(&self) -> &DeviceState {
        &self.devices
    }
    pub fn set_volume(&mut self, percent: u16) {
        self.volume = Volume::new(percent);
    }
    pub fn get_volume(&self) -> u16 {
        self.volume.percent()
    }
    /// Micro coupé : les trames sont lues (pour vider le tampon) mais rien n'est envoyé.
    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }
    /// Une itération de capture : `Ok(true)` si un paquet a été envoyé.
    pub fn capture_step(&mut self) -> Result<bool, PipelineError> {
        let Some(frame) = self.source.read_frame() else {
            return Ok(false);
        };
        if self.muted {
            return Ok(false);
        }
        let pkt = self.encoder.encode(&frame)?;
        self.packets.send(&pkt).map_err(PipelineError::Send)?;
        Ok(true)
    }
    /// Paquet reçu : décodage, volume, lecture.
    pub fn receive(&mut self, packet: &[u8]) -> Result<(), PipelineError> {
        let pcm = self.decoder.decode(packet)?;
        self.play(pcm);
        Ok(())
    }
    /// Paquet manquant : lecture d'une trame de dissimulation.
    pub fn receive_lost(&mut self) -> Result<(), PipelineError> {
        let pcm = self.decoder.conceal_loss()?;
        self.play(pcm);
        Ok(())
    }
    fn play(&mut self, mut pcm: Vec<i16>) {
        debug_assert!(pcm.len() <= FRAME_SAMPLES);
        self.volume.apply(&mut pcm);
        self.sink.play(&pcm);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, collections::VecDeque, rc::Rc};

    struct Src(VecDeque<Vec<i16>>);
    impl AudioSource for Src {
        fn read_frame(&mut self) -> Option<Vec<i16>> {
            self.0.pop_front()
        }
    }
    #[derive(Clone, Default)]
    struct Net(Rc<RefCell<Vec<Vec<u8>>>>, bool);
    impl PacketSink for Net {
        fn send(&mut self, p: &[u8]) -> Result<(), String> {
            if self.1 {
                return Err("réseau coupé".into());
            }
            self.0.borrow_mut().push(p.to_vec());
            Ok(())
        }
    }
    #[derive(Clone, Default)]
    struct Spk(Rc<RefCell<Vec<Vec<i16>>>>);
    impl AudioSink for Spk {
        fn play(&mut self, pcm: &[i16]) {
            self.0.borrow_mut().push(pcm.to_vec());
        }
    }
    fn tone(amp: f32) -> Vec<i16> {
        (0..FRAME_SAMPLES)
            .map(|i| ((i as f32 * 0.05).sin() * amp) as i16)
            .collect()
    }
    fn peak(p: &[i16]) -> i32 {
        p.iter().map(|&s| i32::from(s).abs()).max().unwrap()
    }
    fn pipe(frames: Vec<Vec<i16>>, net: Net, spk: Spk) -> AudioPipeline<Src, Net, Spk> {
        AudioPipeline::new(Src(frames.into()), net, spk, DeviceState::default()).unwrap()
    }

    #[test]
    fn volume_clamps_scales_and_saturates() {
        assert_eq!(Volume::new(500).percent(), 200);
        assert_eq!(Volume::default().percent(), 100);
        let mut a = [1000i16, -1000, 30000, -30000];
        Volume::new(50).apply(&mut a);
        assert_eq!(a, [500, -500, 15000, -15000]);
        let mut b = [20000i16, -20000];
        Volume::new(200).apply(&mut b);
        assert_eq!(b, [i16::MAX, i16::MIN]);
        let mut z = [5i16];
        Volume::new(0).apply(&mut z);
        assert_eq!(z, [0]);
    }
    #[test]
    fn set_and_get_volume() {
        let mut p = pipe(vec![], Net::default(), Spk::default());
        assert_eq!(p.get_volume(), 100);
        p.set_volume(150);
        assert_eq!(p.get_volume(), 150);
        p.set_volume(999);
        assert_eq!(p.get_volume(), 200);
    }
    #[test]
    fn capture_encodes_and_sends() {
        let net = Net::default();
        let mut p = pipe(vec![tone(8000.0)], net.clone(), Spk::default());
        assert!(p.capture_step().unwrap());
        assert!(!p.capture_step().unwrap(), "plus de trame");
        assert_eq!(net.0.borrow().len(), 1);
    }
    #[test]
    fn muted_sends_nothing_but_drains_source() {
        let net = Net::default();
        let mut p = pipe(
            vec![tone(8000.0), tone(8000.0)],
            net.clone(),
            Spk::default(),
        );
        p.set_muted(true);
        assert!(!p.capture_step().unwrap());
        p.set_muted(false);
        assert!(p.capture_step().unwrap());
        assert_eq!(net.0.borrow().len(), 1);
    }
    #[test]
    fn loopback_capture_to_playback_with_volume() {
        let (net, spk) = (Net::default(), Spk::default());
        let mut p = pipe(vec![tone(8000.0); 6], net.clone(), spk.clone());
        p.set_volume(50);
        while p.capture_step().unwrap() {}
        let packets = net.0.borrow().clone();
        assert_eq!(packets.len(), 6);
        for pk in &packets {
            p.receive(pk).unwrap();
        }
        let out = spk.0.borrow();
        assert_eq!(out.len(), 6);
        let (full, half) = (peak(&tone(8000.0)), peak(&out[5]));
        assert!(
            half > full / 4 && half < full * 3 / 4,
            "≈50 % : {half} vs {full}"
        );
    }
    #[test]
    fn lost_packet_plays_concealment_frame() {
        let spk = Spk::default();
        let mut p = pipe(vec![tone(8000.0)], Net::default(), spk.clone());
        p.capture_step().unwrap();
        p.receive_lost().unwrap();
        assert_eq!(spk.0.borrow()[0].len(), FRAME_SAMPLES);
    }
    #[test]
    fn send_failure_and_bad_frame_surface_as_errors() {
        let mut p = pipe(
            vec![tone(1.0)],
            Net(Default::default(), true),
            Spk::default(),
        );
        assert!(matches!(p.capture_step(), Err(PipelineError::Send(_))));
        let mut p = pipe(vec![vec![0; 10]], Net::default(), Spk::default());
        assert!(matches!(
            p.capture_step(),
            Err(PipelineError::Codec(CodecError::BadFrameSize(10)))
        ));
    }
    #[test]
    fn carries_selected_devices() {
        let d = DeviceState {
            microphone_id: Some("m1".into()),
            ..Default::default()
        };
        let p =
            AudioPipeline::new(Src(VecDeque::new()), Net::default(), Spk::default(), d).unwrap();
        assert_eq!(p.devices().microphone_id.as_deref(), Some("m1"));
    }
}
