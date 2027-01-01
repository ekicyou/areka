//! BGM・ボイス・効果音・環境音の 4 系統とマスターを持つ音の再生（XAudio2）。
#![doc = include_str!("../README.md")]

mod api;
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments
)]
mod bindings;
#[allow(non_snake_case)]
#[allow(
    dead_code,
    reason = "windows-bindgen は、関数の表だけを使うコールバックにも呼ぶ側のメソッドを出す"
)]
mod bindings_uncalled;
#[cfg(feature = "wma")]
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments
)]
mod bindings_wma;
mod com;
mod dsp;
mod dynlib;
mod effects;
mod engine;
mod output;
mod reader;
mod status;
mod stream;
mod tags;
mod types;

pub use api::{Mixer, Reply};
pub use effects::{Effects, Loudness, Muffle, Placement, Reverb, ReverbPreset};
pub use reader::OpenError;
pub use status::{BusStatus, FadeStatus, Snapshot, SoundStatus};
pub use tags::read_tags;
pub use types::{
    Artwork, Bus, Ducking, EndReason, Error, Fade, FadeIn, FailureKind, Looping, Notice,
    PlayRequest, Position, SeekTo, SoundId, Tags,
};

/// 時刻の「今」（100ns を 1 とする。`dola::now()` と同じ値）。
pub fn now() -> i64 {
    dola::now().as_ticks()
}
