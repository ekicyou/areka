//! BGM・ボイス・効果音・環境音の 4 系統とマスターを持つ音の再生（XAudio2）。

// 中身が空の間だけ、Cargo の「使っていない依存」の警告を止める。使うコードが入ったら消す。
#[cfg(any(feature = "wav", feature = "vorbis", feature = "flac", feature = "mp3"))]
use symphonia as _;
use tracing as _;

mod api;
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments
)]
#[expect(
    dead_code,
    reason = "出力の実装がまだ無い。windows-bindgen は、表だけを使うコールバックにも呼ぶ側のメソッドを出す"
)]
mod bindings;
#[cfg_attr(not(test), expect(dead_code, reason = "使う出力の実装がまだ無い"))]
mod dynlib;
mod engine;
#[expect(dead_code, reason = "出力を使うエンジンと、口の実装がまだ無い")]
mod output;
#[expect(dead_code, reason = "読み手の口を使う読み手のスレッドがまだ無い")]
mod reader;
mod status;
#[expect(dead_code, reason = "読み手のスレッドとエンジンがまだ無い")]
mod stream;
mod types;

pub use status::{BusStatus, FadeStatus, Snapshot, SoundStatus};
pub use types::{
    Bus, Ducking, EndReason, Error, Fade, FadeIn, FailureKind, Looping, Notice, PlayRequest,
    Position, SeekTo, SoundId,
};

/// 時刻の「今」（100ns を 1 とする。`dola::now()` と同じ値）。
pub fn now() -> i64 {
    dola::now().as_ticks()
}
