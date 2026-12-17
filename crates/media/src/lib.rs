//! Média temps réel (M3) : rooms LiveKit pour salons vocaux et appels DM.
//! Le jeton est émis par le serveur (`POST /api/livekit/token`) ; le client ne le génère jamais.
pub mod client;
pub mod codec;
pub mod device;
pub mod error;
pub mod pipeline;
pub mod room;
#[cfg(feature = "sdk")]
pub mod sdk;
pub mod session;

pub use client::{BoxFut, LiveKitClient, RoomConnector};
pub use codec::{CodecError, OpusDecoder, OpusEncoder, CHANNELS, FRAME_SAMPLES, SAMPLE_RATE};
pub use device::{DeviceBackend, DeviceError, DeviceInfo, DeviceKind, DeviceManager, DeviceState};
pub use error::LiveKitError;
pub use pipeline::{AudioPipeline, AudioSink, AudioSource, PacketSink, PipelineError, Volume};
pub use room::{DmCallRoom, VoiceRoom};
pub use session::{ActiveRoom, TokenSource, VoiceSession};
