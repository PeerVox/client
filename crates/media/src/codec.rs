//! Opus : PCM 16 bits mono 48 kHz, trames de 20 ms (parole, `Application::Voip`).
use opus::{Application, Channels, Decoder, Encoder};

pub const SAMPLE_RATE: u32 = 48_000;
pub const CHANNELS: usize = 1;
/// 20 ms à 48 kHz.
pub const FRAME_SAMPLES: usize = 960;
/// Taille maximale recommandée d'un paquet Opus.
const MAX_PACKET: usize = 1275;

#[derive(Debug, thiserror::Error)]
pub enum CodecError {
    #[error("trame de {0} échantillons au lieu de {FRAME_SAMPLES}")]
    BadFrameSize(usize),
    #[error("opus : {0}")]
    Opus(String),
}
impl From<opus::Error> for CodecError {
    fn from(e: opus::Error) -> Self {
        Self::Opus(e.to_string())
    }
}

pub struct OpusEncoder(Encoder);
impl OpusEncoder {
    pub fn new() -> Result<Self, CodecError> {
        Ok(Self(Encoder::new(
            SAMPLE_RATE,
            Channels::Mono,
            Application::Voip,
        )?))
    }
    /// Encode exactement une trame de [`FRAME_SAMPLES`] échantillons.
    pub fn encode(&mut self, pcm: &[i16]) -> Result<Vec<u8>, CodecError> {
        if pcm.len() != FRAME_SAMPLES {
            return Err(CodecError::BadFrameSize(pcm.len()));
        }
        Ok(self.0.encode_vec(pcm, MAX_PACKET)?)
    }
}

pub struct OpusDecoder(Decoder);
impl OpusDecoder {
    pub fn new() -> Result<Self, CodecError> {
        Ok(Self(Decoder::new(SAMPLE_RATE, Channels::Mono)?))
    }
    /// Décode un paquet en une trame PCM.
    pub fn decode(&mut self, packet: &[u8]) -> Result<Vec<i16>, CodecError> {
        let mut out = vec![0i16; FRAME_SAMPLES];
        let n = self.0.decode(packet, &mut out, false)?;
        out.truncate(n);
        Ok(out)
    }
    /// Paquet perdu : l'Opus génère une trame de dissimulation (PLC).
    pub fn conceal_loss(&mut self) -> Result<Vec<i16>, CodecError> {
        self.decode(&[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sine(freq: f32, offset: usize) -> Vec<i16> {
        (0..FRAME_SAMPLES)
            .map(|i| {
                let t = (offset + i) as f32 / SAMPLE_RATE as f32;
                ((t * freq * std::f32::consts::TAU).sin() * 8000.0) as i16
            })
            .collect()
    }
    fn energy(p: &[i16]) -> f64 {
        p.iter().map(|&s| (s as f64).powi(2)).sum::<f64>() / p.len() as f64
    }
    #[test]
    fn roundtrip_preserves_a_tone() {
        let (mut e, mut d) = (OpusEncoder::new().unwrap(), OpusDecoder::new().unwrap());
        let mut last = vec![];
        for k in 0..10 {
            let pkt = e.encode(&sine(440.0, k * FRAME_SAMPLES)).unwrap();
            assert!(
                !pkt.is_empty() && pkt.len() < FRAME_SAMPLES * 2,
                "compressé"
            );
            last = d.decode(&pkt).unwrap();
            assert_eq!(last.len(), FRAME_SAMPLES);
        }
        // Après quelques trames de convergence l'énergie est proche de l'original (±50 %).
        let (a, b) = (energy(&sine(440.0, 0)), energy(&last));
        assert!(b > a * 0.5 && b < a * 1.5, "énergie {b} vs {a}");
    }
    #[test]
    fn silence_roundtrips_to_near_silence() {
        let (mut e, mut d) = (OpusEncoder::new().unwrap(), OpusDecoder::new().unwrap());
        let out = d
            .decode(&e.encode(&vec![0; FRAME_SAMPLES]).unwrap())
            .unwrap();
        assert!(energy(&out) < 1.0);
    }
    #[test]
    fn wrong_frame_size_is_refused() {
        let mut e = OpusEncoder::new().unwrap();
        assert!(matches!(
            e.encode(&[0; 100]),
            Err(CodecError::BadFrameSize(100))
        ));
    }
    #[test]
    fn loss_is_concealed() {
        let mut d = OpusDecoder::new().unwrap();
        assert_eq!(d.conceal_loss().unwrap().len(), FRAME_SAMPLES);
    }
}
