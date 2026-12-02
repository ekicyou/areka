//! 読み手の口の動く絵の 3 メソッドの単体テスト。
//!
//! 本番の既定の実装（見出しは無し・読むのは失敗）と、焼きが頼る偽の読み手 `MemoryDecoder` の
//! 約束（見出しと中身を照らし合わせず登録どおりに返す・未登録は既定と同じ失敗）だけを確かめる。
use super::*;
use crate::table::LoopCount;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

fn image(width: u32, fill: u8) -> DecodedImage {
    DecodedImage {
        width,
        height: 1,
        stride: width * 4,
        bgra: vec![fill; (width * 4) as usize],
        has_alpha: true,
    }
}

fn info(frame_count: u32) -> AnimationInfo {
    AnimationInfo {
        width: 2,
        height: 1,
        frame_count,
    }
}

fn animated() -> AnimatedImage {
    AnimatedImage {
        frames: vec![
            AnimationFrame {
                image: image(2, 10),
                delay_ms: 333,
            },
            AnimationFrame {
                image: image(2, 20),
                delay_ms: 0,
            },
        ],
        loop_count: LoopCount::Finite(NonZeroU32::new(2).unwrap()),
    }
}

fn expect_decode_err<T: std::fmt::Debug>(r: Result<T, DecodeError>, want_path: &Path) -> String {
    match r {
        Err(DecodeError::Decode { path, source }) => {
            assert_eq!(path, want_path);
            source
        }
        other => panic!("expected Decode, got {other:?}"),
    }
}

/// 静止画しか読まない読み手（既存の 2 メソッドだけを実装）。
struct StillOnly;

impl ElementDecoder for StillOnly {
    fn decode(&self, path: &Path) -> Result<DecodedImage, DecodeError> {
        Err(DecodeError::NotFound {
            path: path.to_path_buf(),
        })
    }
}

/// 既定の実装: 見出しは無し・全コマも 1 枚目も読めない（`Decode` の失敗・パス付き）。
#[test]
fn default_methods_say_not_animated_and_fail_to_read() {
    let p = Path::new("shell/a.png");
    let d = StillOnly;
    assert_eq!(d.probe_animation(p), None);
    expect_decode_err(d.decode_frames(p, info(2)), p);
    expect_decode_err(d.decode_first_frame(p, info(2)), p);
}

/// 登録の無いパスでは、偽の読み手も既定と同じに答える。
#[test]
fn memory_unregistered_path_is_not_animated() {
    let p = Path::new("shell/none.png");
    let d = MemoryDecoder::new();
    assert_eq!(d.probe_animation(p), None);
    expect_decode_err(d.decode_frames(p, info(2)), p);
    expect_decode_err(d.decode_first_frame(p, info(2)), p);
}

/// 見出しと中身は別々: 見出しが 2,000 枚と言っても、全コマの答えは登録したもの。
#[test]
fn memory_header_and_contents_are_independent() {
    let p = PathBuf::from("shell/huge.png");
    let mut d = MemoryDecoder::new();
    d.insert_animated(p.clone(), info(2000), Ok(image(2, 10)), Ok(animated()));

    assert_eq!(d.probe_animation(&p).map(|i| i.frame_count), Some(2000));
    assert_eq!(d.decode_frames(&p, info(2000)).unwrap().frames.len(), 2);
}

/// 乗算しない動く絵の答えは別に登録したものを返し、未登録なら「乗算しない読みを持たない」の失敗。
#[test]
fn unmultiplied_animation_answers_only_what_was_registered() {
    let path = PathBuf::from("shell/anim.png");
    let mut dec = MemoryDecoder::new();
    dec.insert_animated(&path, info(2), Ok(image(2, 10)), Ok(animated()));
    for err in [
        dec.decode_frames_unmultiplied(&path, info(2)).map(|_| ()),
        dec.decode_first_frame_unmultiplied(&path, info(2))
            .map(|_| ()),
    ] {
        match err {
            Err(DecodeError::Decode { source, .. }) => {
                assert_eq!(source, "this decoder has no non-premultiplied read")
            }
            other => panic!("{other:?}"),
        }
    }
    dec.insert_animated_unmultiplied(&path, Ok(image(2, 30)), Ok(animated()));
    let first = dec.decode_first_frame_unmultiplied(&path, info(2)).unwrap();
    assert_eq!(first.bgra, image(2, 30).bgra);
    let frames = dec.decode_frames_unmultiplied(&path, info(2)).unwrap();
    assert_eq!(frames.frames.len(), 2);
}

/// 動く GIF の問い: 登録したパスだけ true・既定の読み手は false。
#[test]
fn probe_animated_gif_reflects_registration() {
    let gif = Path::new("shell/anim.gif");
    let mut dec = MemoryDecoder::new();
    assert!(!dec.probe_animated_gif(gif));
    dec.insert_animated_gif(gif);
    assert!(dec.probe_animated_gif(gif));
    assert!(!dec.probe_animated_gif(Path::new("shell/still.gif")));
}
