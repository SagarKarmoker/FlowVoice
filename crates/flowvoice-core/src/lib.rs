//! FlowVoice core: on-device dictation for English + Bengali.
//!
//! Layers, bottom up:
//! - [`store`]: where the tinyasr model files live, and how to fetch them from Hugging Face
//!   ([`download`] is the effect that actually runs `curl` and `gzip`).
//! - [`audio`]: WAV decoding and microphone capture (16 kHz mono f32).
//! - [`text`]: turns tinyasr [`tinyasr::Event`]s into committed + live text.
//! - [`engine`]: loads one model pack per language, picks the spoken language with `tinylid`, and runs a
//!   [`Dictation`] (live) or whole-file transcription.

pub mod audio;
pub mod download;
pub mod engine;
pub mod store;
pub mod text;

pub use audio::SAMPLE_RATE;
pub use engine::{Dictation, Engine, Snapshot};
pub use store::{Lang, Store};
pub use text::Transcript;