//! 写しの作業用の絵（WARP）。入れ物に 1 枚だけ持ち、写す範囲が収まる間は作り直さず、
//! 収まらないときだけ縦横の最大へ伸ばす。合成の色空間が変わると捨てる。

use super::color::{ComposeMode, SurfaceTone, intermediate_format};
use super::composite::{SurfaceComposite, made};
use super::composite_damage_tests::partial;
use super::damage::RegionShift;
use super::visual::emit_test_support::*;
use super::visual::*;
use crate::bindings::*;
use windows_numerics::Matrix3x2;

fn work_size(comp: &SurfaceComposite) -> Option<(u32, u32)> {
    // SAFETY: 生きている絵の大きさを読むだけ。
    comp.shift_work()
        .map(|w| unsafe { w.GetPixelSize() })
        .map(|s| (s.width, s.height))
}

fn shift_once(dc: &ID2D1DeviceContext, comp: &mut SurfaceComposite, src: PxRect) {
    let shift = RegionShift {
        src,
        dst: (src.left as u32 + 1, src.top as u32 + 1),
    };
    comp.compose_partial(
        dc,
        Matrix3x2::identity(),
        None,
        &[],
        &[],
        &partial(vec![], vec![shift]),
    )
    .unwrap();
}

#[test]
fn work_bitmap_is_made_only_when_the_copy_does_not_fit() {
    let dc = warp_dc();
    let mut comp = SurfaceComposite::new(&dc, (32, 32)).unwrap();
    comp.compose(&dc, Matrix3x2::identity(), None, &[]).unwrap();
    assert_eq!(work_size(&comp), None, "写しの前は作業用の絵を持たない");
    // 前の絵を持ったまま比べる（番地の使い回しで同じに見えない）。
    let mut made: Vec<ID2D1Bitmap1> = Vec::new();
    let mut cap = (0, 0);
    for src in [
        px(0, 0, 10, 10),
        px(2, 2, 7, 7),
        px(0, 0, 10, 10),
        px(0, 0, 12, 4),
        px(4, 4, 8, 14),
        px(1, 1, 5, 5),
        px(0, 0, 6, 16),
        px(0, 0, 12, 16),
    ] {
        let size = ((src.right - src.left) as u32, (src.bottom - src.top) as u32);
        let grows = size.0 > cap.0 || size.1 > cap.1;
        cap = (size.0.max(cap.0), size.1.max(cap.1));
        shift_once(&dc, &mut comp, src);
        let work = comp
            .shift_work()
            .expect("写しの後は作業用の絵を持つ")
            .clone();
        assert_eq!(work_size(&comp), Some(cap), "{src:?} の後の大きさ");
        let remade = made.last() != Some(&work);
        assert_eq!(remade, grows, "{src:?} で作業用の絵を作ったか");
        if remade {
            made.push(work);
        }
    }
    assert_eq!(made.len(), 3, "較正: 伸びた回だけ作る");
}

#[test]
fn work_bitmap_is_dropped_when_the_compose_mode_changes() {
    let dc = warp_dc();
    let mut comp = SurfaceComposite::new(&dc, (32, 32)).unwrap();
    comp.compose(&dc, Matrix3x2::identity(), None, &[]).unwrap();
    shift_once(&dc, &mut comp, px(0, 0, 8, 8));
    assert!(comp.shift_work().is_some());
    comp.set_tone(SurfaceTone::default()).unwrap();
    assert!(comp.shift_work().is_some(), "同じ色空間なら持ち続ける");
    comp.set_tone(SurfaceTone {
        mode: ComposeMode::F16,
        ..SurfaceTone::default()
    })
    .unwrap();
    assert_eq!(work_size(&comp), None, "色空間が変わったら捨てる");
    comp.compose(&dc, Matrix3x2::identity(), None, &[]).unwrap();
    shift_once(&dc, &mut comp, px(0, 0, 8, 8));
    // SAFETY: 生きている絵の形式を読むだけ。
    let format = unsafe { comp.shift_work().unwrap().GetPixelFormat() }.format;
    assert_eq!(
        format,
        intermediate_format(ComposeMode::F16),
        "新しい色空間の形式で作る"
    );
}

#[test]
fn smaller_copy_through_a_grown_work_bitmap_moves_only_its_range() {
    const SIDE: u32 = 32;
    let dc = warp_dc();
    let mut comp = SurfaceComposite::new(&dc, (SIDE, SIDE)).unwrap();
    let red = solid(rect(0.0, 0.0, 32.0, 32.0), [0, 0, 255, 255]).command_list;
    comp.compose(&dc, Matrix3x2::identity(), Some(red.get()), &[])
        .unwrap();
    // 作業用の絵を 20×20 に伸ばし、赤で埋める。
    shift_once(&dc, &mut comp, px(0, 0, 20, 20));
    assert_eq!(work_size(&comp), Some((20, 20)));

    let green = solid(rect(2.0, 2.0, 6.0, 6.0), [0, 255, 0, 255]).command_list;
    comp.compose(&dc, Matrix3x2::identity(), Some(green.get()), &[])
        .unwrap();
    let before = comp.read_all(warp_device()).unwrap();
    let shift = RegionShift {
        src: px(2, 2, 6, 6),
        dst: (8, 8),
    };
    let plan = partial(vec![], vec![shift]);
    comp.compose_partial(&dc, Matrix3x2::identity(), None, &[], &[], &plan)
        .unwrap();
    assert_eq!(
        work_size(&comp),
        Some((20, 20)),
        "較正: 作業用の絵は大きいまま"
    );
    let after = comp.read_all(warp_device()).unwrap();

    let at = |x: u32, y: u32| ((y * SIDE + x) * 4) as usize;
    let mut want = before.clone();
    for y in 0..4 {
        for x in 0..4 {
            let (from, to) = (at(2 + x, 2 + y), at(8 + x, 8 + y));
            want.copy_within(from..from + 4, to);
        }
    }
    assert_ne!(want, before, "較正: 写した先が変わる");
    for y in 0..SIDE {
        for x in 0..SIDE {
            let i = at(x, y);
            assert_eq!(after[i..i + 4], want[i..i + 4], "({x}, {y})");
        }
    }
}

#[test]
fn repeated_copies_within_the_grown_work_bitmap_make_no_bitmap_after_warm_up() {
    let dc = warp_dc();
    let mut comp = SurfaceComposite::new(&dc, (32, 32)).unwrap();
    comp.compose(&dc, Matrix3x2::identity(), None, &[]).unwrap();
    let bitmaps = |n| made::Made {
        bitmaps: n,
        ..Default::default()
    };
    let (warm, ()) = made::during(|| shift_once(&dc, &mut comp, px(0, 0, 16, 16)));
    assert_eq!(warm, bitmaps(1), "較正: 温めの写しで作業用の絵を 1 枚作る");
    let sources = [
        px(0, 0, 16, 16),
        px(3, 1, 9, 14),
        px(0, 0, 16, 2),
        px(5, 5, 6, 6),
        px(2, 0, 4, 16),
    ];
    let (steady, ()) = made::during(|| {
        for _ in 0..10 {
            for src in sources {
                shift_once(&dc, &mut comp, src);
            }
        }
    });
    assert_eq!(steady, bitmaps(0), "温めの後の写しは作らない");
    let (grow, ()) = made::during(|| shift_once(&dc, &mut comp, px(0, 0, 17, 16)));
    assert_eq!(grow, bitmaps(1), "較正: 収まらない写しは 1 枚作る");
}
