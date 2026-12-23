//! BGM・ボイス・効果音・環境音の 4 系統とマスターを持つ音の再生（XAudio2）。

mod api;
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments
)]
mod bindings;
#[allow(non_snake_case, non_camel_case_types, clippy::upper_case_acronyms)]
#[allow(
    dead_code,
    reason = "windows-bindgen は、関数の表だけを使うコールバックにも呼ぶ側のメソッドを出す"
)]
mod bindings_uncalled;
mod dynlib;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "エンジンを動かすスレッドがまだ無い")
)]
mod engine;
#[expect(dead_code, reason = "出力を使うエンジンと、口の実装がまだ無い")]
mod output;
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
