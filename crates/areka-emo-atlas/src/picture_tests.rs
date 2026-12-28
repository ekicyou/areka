//! 絵 1 枚の読みのテスト（透け方・縮めた理由は偽の読み手、形式の見分けは本番の読み手で見る）。

use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use super::*;
use crate::decode::{AnimatedImage, AnimationFrame, AnimationInfo, DecodedImage, MemoryDecoder};
use crate::limits::Exceeded;
use crate::test_support::{animated_sample, image, pixel, with_arm};

type Px = [u8; 4];

const CLEAR: Px = [0; 4];
const K: Px = [10, 20, 30, 255];
const X: Px = [70, 80, 90, 255];
const Y: Px = [100, 110, 120, 255];
const PATH: &str = "thumbnail.pnr";

fn load(dec: &MemoryDecoder, limits: AnimationLimits, key: bool) -> Picture {
    load_picture(dec, Path::new(PATH), limits, key).expect("readable picture")
}

fn pixels(picture: &Picture) -> Vec<Vec<Px>> {
    picture
        .frames
        .iter()
        .map(|f| f.image.pbgra.as_chunks::<4>().0.to_vec())
        .collect()
}

/// 乗算しない読みだけが答える 1 枚の絵を、左上の色を抜いて読む。
fn keyed_still(has_alpha: bool, px: &[Px]) -> Vec<Vec<Px>> {
    let mut dec = MemoryDecoder::new();
    dec.insert_unmultiplied(PATH, image(px.len() as u32, 1, has_alpha, px));
    let picture = load(&dec, AnimationLimits::default(), true);
    assert_eq!(picture.frames[0].delay_ms, 0);
    assert!(picture.shrunk.is_empty());
    pixels(&picture)
}

/// 乗算した読みだけが答える 1 枚の絵を、左上の色を抜かずに読む。
fn plain_still(has_alpha: bool, px: &[Px]) -> Vec<Vec<Px>> {
    let mut dec = MemoryDecoder::new();
    let width = px.len() as u32;
    dec.insert(PATH, width, 1, width * 4, px.concat(), has_alpha);
    pixels(&load(&dec, AnimationLimits::default(), false))
}

/// 2×1 のコマの動く絵（乗算しない読み）を登録する。待ち時間は 100・0・70 ms。
fn keyed_animation(
    frames: [[Px; 2]; 3],
    first: Result<DecodedImage, String>,
    broken: Option<&str>,
) -> MemoryDecoder {
    let info = AnimationInfo {
        width: 2,
        height: 1,
        frame_count: 3,
    };
    let anim = AnimatedImage {
        frames: frames
            .iter()
            .zip([100, 0, 70])
            .map(|(px, delay_ms)| AnimationFrame {
                image: image(2, 1, false, px),
                delay_ms,
            })
            .collect(),
        loop_count: LoopCount::Finite(NonZeroU32::new(3).unwrap()),
    };
    let mut dec = MemoryDecoder::new();
    let unused = || "premultiplied read is not used here".to_string();
    dec.insert_animated(PATH, info, Err(unused()), Err(unused()));
    dec.insert_animated_unmultiplied(PATH, first, broken.map_or(Ok(anim), |e| Err(e.into())));
    dec
}

#[test]
fn keyed_picture_with_alpha_keeps_translucent_pixels() {
    let px = [CLEAR, [200, 100, 50, 128], [0, 0, 0, 255], X, CLEAR];
    assert_eq!(
        keyed_still(true, &px),
        [[CLEAR, [100, 50, 25, 128], [0, 0, 0, 255], X, CLEAR]]
    );
}

#[test]
fn keyed_picture_without_alpha_loses_the_top_left_color() {
    assert_eq!(keyed_still(false, &[K, X, K, Y]), [[CLEAR, X, CLEAR, Y]]);
}

#[test]
fn key_is_compared_before_premultiplying() {
    let top_left = [200, 100, 50, 2];
    let same_after_premultiply = [210, 100, 50, 2];
    let same_color_other_alpha = [200, 100, 50, 255];
    assert_eq!(
        keyed_still(
            true,
            &[top_left, same_after_premultiply, same_color_other_alpha]
        ),
        [[CLEAR, [2, 1, 0, 2], same_color_other_alpha]]
    );
}

#[test]
fn row_padding_does_not_shift_the_pixels() {
    let mut dec = MemoryDecoder::new();
    let half = [200, 100, 50, 128];
    let bgra = [&K[..], &half, &[9; 2], &half, &K, &[9; 2]].concat();
    dec.insert_unmultiplied(
        PATH,
        DecodedImage {
            width: 2,
            height: 2,
            stride: 10,
            bgra,
            has_alpha: true,
        },
    );
    let picture = load(&dec, AnimationLimits::default(), true);
    let img = &picture.frames[0].image;
    let at = |x, y| pixel(&img.pbgra, img.stride, x, y);
    let want = [100, 50, 25, 128];
    assert_eq!(
        [at(0, 0), at(1, 0), at(0, 1), at(1, 1)],
        [CLEAR, want, want, CLEAR]
    );
}

#[test]
fn plain_picture_keeps_its_alpha_or_becomes_opaque() {
    let translucent = [100, 50, 25, 128];
    assert_eq!(
        plain_still(true, &[K, translucent, CLEAR]),
        [[K, translucent, CLEAR]]
    );
    assert_eq!(plain_still(false, &[K, [70, 80, 90, 0], K]), [[K, X, K]]);
}

#[test]
fn animation_loses_the_first_frame_color_from_every_frame() {
    let dec = keyed_animation([[K, X], [Y, K], [K, Y]], Err("not used".into()), None);
    let picture = load(&dec, AnimationLimits::default(), true);
    assert_eq!(pixels(&picture), [[CLEAR, X], [Y, CLEAR], [CLEAR, Y]]);
    let delays: Vec<u32> = picture.frames.iter().map(|f| f.delay_ms).collect();
    assert_eq!(delays, [100, 0, 70]);
    assert_eq!(
        picture.loop_count,
        LoopCount::Finite(NonZeroU32::new(3).unwrap())
    );
    assert!(picture.shrunk.is_empty());
}

#[test]
fn over_limit_animation_becomes_its_first_frame_with_the_reason() {
    let dec = keyed_animation([[K, X]; 3], Ok(image(2, 1, false, &[K, X])), None);
    let default = AnimationLimits::default();
    for (limits, want, name) in [
        (
            AnimationLimits {
                max_frames: 2,
                ..default
            },
            Exceeded::Frames,
            "frames",
        ),
        (
            AnimationLimits {
                max_total_pixels: 5,
                ..default
            },
            Exceeded::TotalPixels,
            "total_pixels",
        ),
    ] {
        let picture = load(&dec, limits, true);
        assert_eq!(pixels(&picture), [[CLEAR, X]]);
        match picture.shrunk.as_slice() {
            [reason @ Shrunk::OverLimit(exceeded)] => {
                assert_eq!(*exceeded, want);
                assert!(reason.to_string().contains(name), "{reason}");
            }
            other => panic!("{other:?}"),
        }
    }
    let exact = AnimationLimits {
        max_total_pixels: 6,
        ..default
    };
    assert_eq!(load(&dec, exact, true).frames.len(), 3);
}

#[test]
fn broken_later_frame_leaves_the_first_frame_with_the_reason() {
    let dec = keyed_animation(
        [[K, X]; 3],
        Ok(image(2, 1, false, &[K, X])),
        Some("frame 1 is broken"),
    );
    let picture = load(&dec, AnimationLimits::default(), true);
    assert_eq!(pixels(&picture), [[CLEAR, X]]);
    match picture.shrunk.as_slice() {
        [reason @ Shrunk::Unreadable(_)] => {
            assert!(reason.to_string().contains("frame 1 is broken"), "{reason}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn unreadable_first_frame_falls_back_to_the_still_read_with_both_reasons() {
    let mut dec = keyed_animation([[K, X]; 3], Err("no first".into()), Some("no frames"));
    dec.insert_unmultiplied(PATH, image(2, 1, false, &[K, Y]));
    let picture = load(&dec, AnimationLimits::default(), true);
    assert_eq!(pixels(&picture), [[CLEAR, Y]]);
    match picture.shrunk.as_slice() {
        [
            Shrunk::Unreadable(_),
            reason @ Shrunk::FirstFrameUnreadable(_),
        ] => {
            assert!(reason.to_string().contains("no first"), "{reason}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn unreadable_picture_is_an_error_with_path_and_reason() {
    let mut dec = MemoryDecoder::new();
    dec.insert_corrupt(PATH, "broken header");
    for key in [false, true] {
        match load_picture(&dec, Path::new(PATH), AnimationLimits::default(), key) {
            Err(DecodeError::Decode { path, source }) => {
                assert_eq!(path, Path::new(PATH));
                assert_eq!(source, "broken header");
            }
            other => panic!("{other:?}"),
        }
    }
}

/// `source` を `thumbnail.png` という名前に写し、本番の読み手で読む。
fn load_as_png(case: &str, source: &Path) -> Picture {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../target/emo_atlas_picture_test_{}_{case}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("thumbnail.png");
    std::fs::copy(source, &path).unwrap();
    let mut answer = None;
    with_arm(|arm| answer = Some(load_picture(arm, &path, AnimationLimits::default(), false)));
    let _ = std::fs::remove_dir_all(&dir);
    answer.unwrap().expect(case)
}

/// 0 番のコマの寸法と左上の画素。
fn first(picture: &Picture) -> ((u32, u32), Px) {
    let img = &picture.frames.first().expect("a frame").image;
    ((img.width, img.height), pixel(&img.pbgra, img.stride, 0, 0))
}

#[test]
fn png_name_does_not_hide_a_jpeg() {
    let jpeg = crate::sample_test_support::emo2_root().join("thumbnail.jpg");
    assert!(std::fs::read(&jpeg).unwrap().starts_with(&[0xFF, 0xD8]));
    let picture = load_as_png("jpeg", &jpeg);
    assert_eq!(picture.frames.len(), 1);
    assert_eq!(first(&picture).0, (450, 600));
    assert!(pixels(&picture)[0].iter().all(|px| px[3] == 255));
}

#[test]
fn png_name_does_not_hide_an_animation() {
    const RED: Px = [0, 0, 255, 255];
    for (case, sample, delays, plays) in [
        ("apng", "basic.apng", vec![333, 0, 70, 1], 2),
        ("webp", "alpha.webp", vec![100, 0, 70], 3),
    ] {
        let picture = load_as_png(case, &animated_sample(sample));
        let got: Vec<u32> = picture.frames.iter().map(|f| f.delay_ms).collect();
        assert_eq!(got, delays, "{case}");
        assert_eq!(
            picture.loop_count,
            LoopCount::Finite(NonZeroU32::new(plays).unwrap()),
            "{case}"
        );
        assert_eq!(first(&picture), ((8, 8), RED), "{case}");
    }
}

#[test]
fn animated_gif_is_its_first_frame_only() {
    let picture = load_as_png("gif", &animated_sample("two_frames.gif"));
    assert_eq!(picture.frames.len(), 1);
    assert_eq!(first(&picture), ((2, 2), [0, 0, 255, 255]));
    assert!(picture.shrunk.is_empty());
}

#[test]
fn truncated_animation_file_gives_its_first_frame_and_the_reason() {
    let picture = load_as_png("truncated", &animated_sample("truncated.apng"));
    assert_eq!(picture.frames.len(), 1);
    assert_eq!(first(&picture), ((8, 8), [0, 0, 255, 255]));
    assert!(matches!(picture.shrunk.as_slice(), [Shrunk::Unreadable(_)]));
}
