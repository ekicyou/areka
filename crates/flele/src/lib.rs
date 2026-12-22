//! BGM・ボイス・効果音・環境音の 4 系統とマスターを持つ音の再生（XAudio2）。

// 中身が空の間だけ、Cargo の「使っていない依存」の警告を止める。使うコードが入ったら消す。
use dola as _;
#[cfg(any(feature = "wav", feature = "vorbis", feature = "flac", feature = "mp3"))]
use symphonia as _;
use tracing as _;
