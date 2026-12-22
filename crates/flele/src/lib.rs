//! BGM・ボイス・効果音・環境音の 4 系統とマスターを持つ音の再生（XAudio2）。

// 中身が空の間だけ、Cargo の「使っていない依存」の警告を止める。使うコードが入ったら消す。
use dola as _;
#[cfg(any(feature = "wav", feature = "vorbis", feature = "flac", feature = "mp3"))]
use symphonia as _;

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
