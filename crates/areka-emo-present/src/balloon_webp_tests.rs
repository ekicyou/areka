//! `.webp` の名前のバルーンの面と印を本物の読み手で読むこと。
//!
//! 検体 `tests/fixtures/webp-names/balloon/`（中身は同じフォルダの README）を [`WicDecoderArm`] で
//! [`resolve_balloon_faces`] → [`build_balloon_target_from_faces`] と焼き、印は動く WebP を
//! `arrow0.webp` として [`resolve_marker_pair`] で読む。動かない WebP は `image` で、動く WebP も
//! `image` で読むので、Windows の WebP の拡張機能の有無に依らない。

use super::*;

use std::num::NonZeroU32;

use areka_emo_atlas::{ElementId, LoopCount, WicDecoderArm};

use super::test_support::{ALPHA, TempDir};
use crate::balloon_marker::{ARROW_FAMILY, resolve_marker_pair};
use crate::shell_target::test_support::with_com_initialized;

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/webp-names/balloon")
}

/// エントリを原寸の乗算済み BGRA へ戻す（切り詰めの外は透明）。
fn full(atlas: &AtlasTable, id: ElementId) -> (u32, u32, Vec<u8>) {
    let e = atlas.entry(id);
    let (w, h) = (e.original.w, e.original.h);
    let mut out = vec![0; (w * h * 4) as usize];
    if let Some(p) = &e.placement {
        let page = atlas.page(p.page).expect("頁がある");
        for y in 0..p.uv_rect.h {
            for x in 0..p.uv_rect.w {
                let src = ((p.uv_rect.y + y) * page.stride + (p.uv_rect.x + x) * 4) as usize;
                let dst =
                    (((p.trim_offset.y as u32 + y) * w + p.trim_offset.x as u32 + x) * 4) as usize;
                out[dst..dst + 4].copy_from_slice(&page.bytes[src..src + 4]);
            }
        }
    }
    (w, h, out)
}

fn resolved(atlas: &AtlasTable, name: &str) -> ElementId {
    atlas
        .resolve(SetId(0), name)
        .unwrap_or_else(|| panic!("{name} は焼かれているはず"))
}

#[test]
fn webp_named_faces_resolve_and_bake_through_the_real_reader() {
    with_com_initialized(|| {
        let dir = fixture_dir();
        let faces = resolve_balloon_faces(&dir, 0).expect("面 0 が .webp だけでも解決できる");
        assert_eq!(
            faces
                .iter()
                .map(|f| (f.surface_id, f.file_name.as_str()))
                .collect::<Vec<_>>(),
            vec![
                (0, "balloons0.webp"),
                (1, "balloons1.webp"),
                (2, "balloons2.png"),
                (3, "balloons3.webp"),
            ]
        );

        let arm = WicDecoderArm::new().expect("WIC の工場が作れる");
        let Ok((_world, atlas)) = build_balloon_target_from_faces(
            &dir,
            &arm,
            &faces,
            UseSelfAlpha::On.into(),
            areka_emo_compose::ComposeMode::U8,
        ) else {
            panic!("面は全部焼ける");
        };

        let film = atlas
            .animation(resolved(&atlas, "balloons1.webp"))
            .expect("balloons1.webp は動く絵");
        assert_eq!(film.frames.len(), 3);
        assert_eq!(film.delays_ms, vec![100, 0, 70]);
        assert_eq!(
            film.loop_count,
            LoopCount::Finite(NonZeroU32::new(3).unwrap())
        );

        let still = resolved(&atlas, "balloons0.webp");
        assert!(
            atlas.animation(still).is_none(),
            "balloons0.webp は動かない"
        );
        let (w, h, px) = full(&atlas, still);
        assert_eq!((w, h), (8, 8));
        assert_eq!(
            px,
            full(&atlas, resolved(&atlas, "balloons2.png")).2,
            "同じ画素の PNG と同じに焼ける"
        );
        assert!(
            atlas
                .animation(resolved(&atlas, "balloons3.webp"))
                .is_none()
        );
        assert_eq!(full(&atlas, resolved(&atlas, "balloons3.webp")).2, px);
    });
}

#[test]
fn an_animated_webp_arrow_reads_as_its_first_frame() {
    with_com_initialized(|| {
        let src = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../areka-emo-atlas/src/testdata/animated/alpha.webp");
        let tmp = TempDir::new();
        std::fs::copy(&src, tmp.path().join("arrow0.webp")).expect("写せる");

        let arm = WicDecoderArm::new().expect("WIC の工場が作れる");
        let pair = resolve_marker_pair(
            &[tmp.path()],
            &ARROW_FAMILY,
            0,
            None,
            &arm,
            ALPHA,
            Default::default(),
        );
        let up = pair.up.expect("arrow0.webp を拾う");

        let faces = resolve_balloon_faces(&fixture_dir(), 0).expect("面は解決できる");
        let Ok((_world, atlas)) = build_balloon_target_from_faces(
            &fixture_dir(),
            &arm,
            &faces,
            UseSelfAlpha::On.into(),
            areka_emo_compose::ComposeMode::U8,
        ) else {
            panic!("面は全部焼ける");
        };
        let first = atlas
            .animation(resolved(&atlas, "balloons1.webp"))
            .expect("動く絵")
            .frames[0];
        assert_eq!((up.width, up.height, up.bgra.clone()), full(&atlas, first));
    });
}
