//! 入れ物の形式・尺度と白の倍率・色を変えない描き・8 ビットへの直し（WARP）。

use super::color::{ComposeMode, SurfaceTone, intermediate_format};
use super::composite::{SurfaceComposite, made};
use super::visual::PxRect;
use super::visual::emit_test_support::*;
use crate::bindings::D2D_RECT_F;
use crate::bindings::{E_FAIL, POINT};
use windows_numerics::Matrix3x2;

/// 半透明の緑（α 128/255・α 掛け済みで 128）を 2×2 の (1,1) に置く 4×4 の入れ物。
fn composed() -> SurfaceComposite {
    let dc = warp_dc();
    let mut comp = SurfaceComposite::new(&dc, (4, 4)).expect("入れ物");
    let list = solid(
        D2D_RECT_F {
            left: 1.0,
            top: 1.0,
            right: 3.0,
            bottom: 3.0,
        },
        [0, 255, 0, 128],
    )
    .command_list;
    comp.compose(&dc, Matrix3x2::identity(), Some(list.get()), &[])
        .expect("合成");
    comp
}

fn format_of(comp: &SurfaceComposite) -> crate::bindings::DXGI_FORMAT {
    // SAFETY: 生きている絵の形式を読むだけ。
    unsafe { comp.bitmap().GetPixelFormat() }.format
}

#[test]
fn container_is_u8_intermediate_format_by_default() {
    assert_eq!(format_of(&composed()), intermediate_format(ComposeMode::U8));
}

#[test]
fn set_tone_f16_remakes_container_and_group_work_in_f16_before_composing() {
    let mut comp = composed();
    comp.set_tone(SurfaceTone {
        mode: ComposeMode::F16,
        white_scale: 1.0,
    })
    .unwrap();
    assert_eq!(format_of(&comp), intermediate_format(ComposeMode::F16));
    assert_eq!(comp.group_work().mode(), ComposeMode::F16);
    assert_eq!(comp.generation(), 0, "作り直した入れ物はまだ合成していない");
    assert!(comp.prev_entries().is_none());
    let dc = warp_dc();
    let list = solid(
        D2D_RECT_F {
            left: 1.0,
            top: 1.0,
            right: 3.0,
            bottom: 3.0,
        },
        [0, 255, 0, 255],
    )
    .command_list;
    comp.compose(&dc, Matrix3x2::identity(), Some(list.get()), &[])
        .expect("合成");
    assert_eq!(comp.read_pixel(1, 1).unwrap(), [0, 255, 0, 255]);
    assert_eq!(comp.read_pixel(0, 0).unwrap(), CLEAR);
}

#[test]
fn set_tone_with_same_mode_keeps_container() {
    let mut comp = composed();
    let before = comp.bitmap().clone();
    comp.set_tone(SurfaceTone {
        mode: ComposeMode::U8,
        white_scale: 2.0,
    })
    .unwrap();
    assert_eq!(comp.bitmap(), &before);
    assert_eq!(comp.generation(), 1);
}

#[test]
fn reads_convert_f16_to_gamma_bytes() {
    let comp = composed();
    assert_eq!(comp.read_pixel(1, 1).unwrap(), [0, 128, 0, 128]);
    assert_eq!(comp.read_pixel(0, 0).unwrap(), CLEAR);
    let all = comp.read_all(warp_device()).unwrap();
    assert_eq!(all.len(), 4 * 4 * 4);
    for y in 0..4u32 {
        for x in 0..4u32 {
            let i = ((y * 4 + x) * 4) as usize;
            assert_eq!(all[i..i + 4], comp.read_pixel(x, y).unwrap(), "({x}, {y})");
        }
    }
}

#[test]
fn second_read_of_same_pixel_returns_cached_bytes() {
    let comp = composed();
    let first = comp.read_pixel(2, 2).unwrap();
    let reads = comp.gpu_reads();
    assert_eq!(comp.read_pixel(2, 2).unwrap(), first);
    assert_eq!(comp.gpu_reads(), reads);
}

#[test]
fn tone_defaults_to_srgb_and_follows_set_tone() {
    let mut comp = composed();
    assert_eq!(comp.tone(), SurfaceTone::default());
    let tone = SurfaceTone {
        mode: ComposeMode::F16,
        white_scale: 2.5,
    };
    comp.set_tone(tone).unwrap();
    assert_eq!(comp.tone(), tone);
}

#[test]
fn request_present_clears_presented() {
    let mut comp = composed();
    comp.mark_presented();
    assert!(comp.presented());
    comp.request_present();
    assert!(!comp.presented());
}

#[test]
fn white_scale_does_not_change_reads() {
    let mut comp = composed();
    let before = comp.read_all(warp_device()).unwrap();
    comp.set_tone(SurfaceTone {
        mode: ComposeMode::U8,
        white_scale: 3.0,
    })
    .unwrap();
    assert_eq!(comp.read_all(warp_device()).unwrap(), before);
}

#[test]
fn copy_to_writes_scrgb_that_reads_back_as_todays_gamma_bytes() {
    let mut comp = composed();
    let offset = POINT { x: 2, y: 3 };
    let copied =
        draw_to_linear_pixels(8, 8, Matrix3x2::identity(), |dst| comp.copy_to(dst, offset));
    pixel_near(&copied, [0, 128, 0, 128], 3, 4);
    pixel_near(&copied, [0, 128, 0, 128], 4, 5);
    assert_eq!(copied.at(2, 3), CLEAR);
    assert_eq!(copied.at(0, 0), CLEAR);
    // 白の倍率 3 は色だけに掛かる（0.5 の緑が 1.5 になって 255 に切られ、α は 128 のまま）。
    comp.set_tone(SurfaceTone {
        mode: ComposeMode::U8,
        white_scale: 3.0,
    })
    .unwrap();
    let raw = draw_to_pixels(8, 8, Matrix3x2::identity(), |dst| comp.copy_to(dst, offset));
    assert_eq!(raw.at(3, 4), [0, 255, 0, 128]);
}

#[test]
fn copy_after_the_container_grows_or_changes_mode_shows_the_current_bitmap() {
    let mut comp = composed();
    let at = POINT::default();
    let first = draw_to_linear_pixels(8, 8, Matrix3x2::identity(), |dst| comp.copy_to(dst, at));
    pixel_near(&first, [0, 128, 0, 128], 1, 1);

    let dc = warp_dc();
    let before = comp.bitmap().clone();
    comp.reuse((6, 6)).unwrap();
    assert_ne!(comp.bitmap(), &before, "較正: 絵を伸ばして作り直す");
    let red = solid(rect(4.0, 4.0, 6.0, 6.0), [0, 0, 255, 255]).command_list;
    comp.compose(&dc, Matrix3x2::identity(), Some(red.get()), &[])
        .unwrap();
    let grown = draw_to_linear_pixels(8, 8, Matrix3x2::identity(), |dst| comp.copy_to(dst, at));
    pixel_near(&grown, [0, 0, 255, 255], 5, 5);
    assert_eq!(grown.at(1, 1), CLEAR, "前の絵が残った");

    comp.set_tone(SurfaceTone {
        mode: ComposeMode::F16,
        white_scale: 1.0,
    })
    .unwrap();
    comp.compose(&dc, Matrix3x2::identity(), Some(red.get()), &[])
        .unwrap();
    let f16 = draw_to_linear_pixels(8, 8, Matrix3x2::identity(), |dst| comp.copy_to(dst, at));
    pixel_near(&f16, [0, 0, 255, 255], 5, 5);
    assert_eq!(f16.at(1, 1), CLEAR);
}

#[test]
fn copy_rect_to_writes_scrgb_inside_rect() {
    let comp = composed();
    let rect = PxRect {
        left: 1,
        top: 1,
        right: 3,
        bottom: 2,
    };
    let copied = draw_to_linear_pixels(8, 8, Matrix3x2::identity(), |dst| {
        comp.copy_rect_to(dst, rect, POINT { x: 5, y: 5 })
    });
    pixel_near(&copied, [0, 128, 0, 128], 5, 5);
    pixel_near(&copied, [0, 128, 0, 128], 6, 5);
    assert_eq!(copied.at(5, 6), CLEAR);
}

#[test]
fn draw_intermediate_places_like_copy_to() {
    let comp = composed();
    let offset = POINT { x: 2, y: 3 };
    let copied =
        draw_to_linear_pixels(8, 8, Matrix3x2::identity(), |dst| comp.copy_to(dst, offset));
    let drawn = draw_to_pixels(8, 8, Matrix3x2::identity(), |dst| {
        comp.draw_intermediate(dst, offset)
    });
    for y in 0..8 {
        for x in 0..8 {
            pixel_near(&copied, drawn.at(x, y), x, y);
        }
    }
    assert_eq!(drawn.at(3, 4), [0, 128, 0, 128]);
}

#[test]
fn lost_present_keeps_presented_false_until_next_copy() {
    let mut comp = composed();
    comp.lose_present(&windows_core::Error::from(E_FAIL));
    comp.mark_presented();
    assert!(!comp.presented());
    draw_to_pixels(8, 8, Matrix3x2::identity(), |dst| {
        comp.copy_to(dst, POINT::default())
    });
    assert!(comp.presented());
}

#[test]
fn dropped_present_chain_is_made_again_by_the_next_copy() {
    let comp = composed();
    let at = POINT::default();
    let first = draw_to_linear_pixels(8, 8, Matrix3x2::identity(), |dst| comp.copy_to(dst, at));
    assert!(comp.has_present_chain(), "較正: 写した後は効果の列を控える");

    comp.drop_present_chain();
    assert!(!comp.has_present_chain());
    assert!(
        !comp.present_lost(),
        "捨てるだけでは写しを失った印を立てない"
    );
    let again = draw_to_linear_pixels(8, 8, Matrix3x2::identity(), |dst| comp.copy_to(dst, at));
    assert!(comp.has_present_chain());
    for y in 0..8 {
        for x in 0..8 {
            pixel_near(&again, first.at(x, y), x, y);
        }
    }

    comp.lose_present(&windows_core::Error::from(E_FAIL));
    assert!(!comp.has_present_chain(), "写しを失った道でも捨てる");
}

#[test]
fn lost_present_wakes_the_next_frame() {
    let _guard = crate::ecs::world::TICK_WAKE_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let comp = composed();
    let flag = crate::ecs::world::tick_wake::GRAPHICS.bits();
    let _ = crate::ecs::world::tick_wake::take(dola::now());
    comp.lose_present(&windows_core::Error::from(E_FAIL));
    let woke = crate::ecs::world::tick_wake::take(dola::now()).bits;
    assert_eq!(
        woke & flag,
        flag,
        "写しを失ったら GRAPHICS を立てるべき: {woke:#x}"
    );
}

#[test]
fn repeated_copies_make_no_effect_or_color_context_after_warm_up() {
    let mut comp = composed();
    let dc = warp_dc();
    let list = solid(rect(0.0, 0.0, 3.0, 3.0), [255, 0, 0, 255]).command_list;
    let copy = |comp: &SurfaceComposite, i: usize| {
        let mut got = made::Made::default();
        draw_to_linear_pixels(8, 8, Matrix3x2::identity(), |dst| {
            (got, ()) = made::during(|| match i % 2 {
                0 => comp.copy_to(dst, POINT::default()),
                _ => comp.copy_rect_to(dst, px(1, 1, 3, 3), POINT { x: 2, y: 2 }),
            });
        });
        got
    };
    assert_eq!(
        copy(&comp, 0),
        made::Made {
            effects: 2,
            color_contexts: 2,
            ..Default::default()
        },
        "較正: 温めの写しで U8 の効果の列（色の変換と白の倍率・色の文脈 2 つ）を作る"
    );
    let mut steady = made::Made::default();
    for i in 0..12 {
        let white_scale = [1.0, 1.5, 0.75][i % 3];
        comp.set_tone(SurfaceTone {
            mode: ComposeMode::U8,
            white_scale,
        })
        .unwrap();
        comp.request_present();
        let (m, ()) = made::during(|| {
            comp.reuse([(4, 4), (3, 2)][i % 2]).unwrap();
            comp.compose(&dc, Matrix3x2::identity(), Some(list.get()), &[])
                .unwrap();
        });
        assert_eq!(m, made::Made::default(), "{i}: 大きさの内の使い回しと合成");
        let m = copy(&comp, i);
        steady.effects += m.effects;
        steady.color_contexts += m.color_contexts;
        steady.bitmaps += m.bitmaps;
    }
    assert!(!comp.present_lost());
    assert_eq!(steady, made::Made::default(), "温めの後の写しは作らない");
    comp.set_tone(SurfaceTone {
        mode: ComposeMode::F16,
        white_scale: 1.0,
    })
    .unwrap();
    assert_eq!(
        copy(&comp, 0),
        made::Made {
            effects: 1,
            ..Default::default()
        },
        "較正: 色空間を替えた後の写しは F16 の列（白の倍率だけ）を作り直す"
    );
}
