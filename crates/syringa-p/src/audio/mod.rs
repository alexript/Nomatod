//! FM synthesis, musical scores, bounded mixing, effects, and native audio output.
//!
//! [`FmSynth`] and [`Sequencer`] render offline into caller-provided sample buffers.
//! [`AudioOutput`] owns a native stream and accepts lock-free commands from the game
//! thread. Music is described by generator instructions rather than recorded assets.
//!
//! ```
//! use syringa_p::audio::{FmPatch, FmSynth};
//!
//! let mut synth = FmSynth::new(4, 48_000);
//! let note = synth.note_on(FmPatch::bell(), 440.0, 0.5);
//! let mut samples = [0.0; 128];
//! synth.render(&mut samples);
//! assert!(samples.iter().any(|sample| *sample != 0.0));
//! synth.note_off(note);
//! ```

pub mod analysis;
pub mod comparison;
pub mod coverage;
mod effects;
mod fm;
mod mixer;
mod output;
pub mod pcm_stream;
pub mod recording;
pub mod report;
pub mod resources;
mod score;
mod sequencer;
pub mod spectrogram;
pub mod stutter_sim;
mod synth;
pub mod telemetry;
pub mod viz;
pub mod worker;

pub use analysis::*;
pub use effects::*;
pub use fm::*;
pub use mixer::*;
pub use output::*;
pub use recording::*;
pub use score::*;
pub use sequencer::*;
pub use spectrogram::*;
pub use synth::*;
pub use telemetry::*;
pub use viz::*;
pub use worker::*;
