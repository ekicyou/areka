//! 描画の木の足場（区画の持ち主の下の行の節を wintf の段で描き、記録の行と入れ物を読む）と、画素の比べの共通の形。

use dola::time::testing::at_ms;
use wintf::ecs::GraphicsCore;
use wintf::ecs::color::ComposeMode;

use super::nodes::RecordedLine;
use super::test_support::{
    Rig, build, differs, filled, geo_model, glyph_items, same_colr_pixels, same_pixels, switches,
};
use crate::actor::test_support::{damage_row, field, read_container, render_frame, set_frame_time};
use crate::region::TextRegion;
use crate::viewbox::{LineKey, LineSpec, PxRect};
use crate::writing::WritingMode;

const SIZE: (u32, u32) = (32, 24);
const FILL: PxRect = PxRect {
    left: 4,
    top: 6,
    right: 20,
    bottom: 14,
};
const RED_BGRA: [u8; 4] = [0, 0, 255, 255];

#[test]
fn one_line_node_is_logged_and_read_back_from_the_container() {
    let mut rig = Rig::new();
    let mut region = rig.region("rig-region", SIZE, 1.0);
    let mode = WritingMode::HorizontalTb;
    let text_region = TextRegion::resolve(&geo_model(Some(10)), SIZE, mode);
    let (canvas, _) = build(&glyph_items("あ"), &text_region, mode, 10.0);
    let line = LineSpec {
        index: 0,
        key: LineKey::new(0, &canvas.residents[0], 1.0),
        range: FILL,
    };
    let list = filled(rig.tree_world().resource::<GraphicsCore>(), FILL);
    let world = rig.tree_world();
    region
        .nodes
        .sync(world, (0, 0), &[line], &mut |_| {
            Ok(RecordedLine {
                list: list.clone(),
                content: FILL,
                range_independent: true,
                holds: Vec::new(),
            })
        })
        .expect("行の節の同期");

    set_frame_time(world, at_ms(50));
    let events = render_frame(world);
    let row = damage_row(world, &events, region.owner).expect("区画の持ち主の記録の行");
    assert_eq!(row.field_str("mode"), Some("full"), "{row:?}");
    assert_eq!(field(row, "surface_area"), (SIZE.0 * SIZE.1) as u64);

    let px = read_container(world, region.owner);
    assert_eq!(px.len(), (SIZE.0 * SIZE.1 * 4) as usize);
    for (i, p) in px.as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = ((i as u32 % SIZE.0) as i32, (i as u32 / SIZE.0) as i32);
        let inside = (FILL.left..FILL.right).contains(&x) && (FILL.top..FILL.bottom).contains(&y);
        if inside {
            assert_eq!(*p, RED_BGRA, "({x}, {y}) は塗りの中");
        } else {
            assert_eq!(p[3], 0, "({x}, {y}) は塗りの外");
        }
    }

    set_frame_time(world, at_ms(100));
    let events = render_frame(world);
    assert!(
        damage_row(world, &events, region.owner).is_none(),
        "変化の無いフレームは区画の持ち主の行を出さない"
    );
}

/// `check` が失敗したときの文（失敗しなければ、それを告げて失敗する）。
fn failure(check: impl FnOnce()) -> String {
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(check));
    let payload = caught.expect_err("失敗するはずの比べが通った");
    *payload.downcast::<String>().expect("失敗の文")
}

/// [`odd_once`] の絵の寸。
const PAIR: (u32, u32) = (2, 1);

/// 2 画素のうち 1 画素が、`odd` 回目（1 から数える）の描きだけ違う組。
fn odd_once(mode: ComposeMode, odd: usize) -> impl FnMut() -> [Vec<u8>; 2] {
    let bytes = match mode {
        ComposeMode::U8 => 8,
        ComposeMode::F16 => 16,
    };
    let mut drawn = 0;
    move || {
        drawn += 1;
        let (want, mut got) = (vec![7; bytes], vec![7; bytes]);
        got[bytes - 1] += u8::from(drawn == odd);
        [want, got]
    }
}

#[test]
fn a_picture_that_is_odd_once_fails_only_the_checks_without_a_redraw() {
    for mode in [ComposeMode::U8, ComposeMode::F16] {
        let [want, got] = odd_once(mode, 1)();
        let red = failure(|| same_pixels("見本", PAIR, mode, &want, &got));
        assert!(red.contains("見本: 違う画素 1"), "{red}");
        same_pixels("見本", PAIR, mode, &want, &want);

        same_colr_pixels("見本", PAIR, mode, odd_once(mode, 1));
        for odd in 1..=3 {
            let red = failure(|| differs("見本", PAIR, mode, odd_once(mode, odd)));
            assert!(red.contains("見本"), "{red}");
        }

        let always = || [want.clone(), got.clone()];
        let red = failure(|| same_colr_pixels("見本", PAIR, mode, always));
        assert!(red.contains("見本: 3 回とも"), "{red}");
        differs("見本", PAIR, mode, always);
    }
}

#[test]
fn f16_pixels_already_turned_into_8_bits_are_refused() {
    let bgra8 = vec![7; 8];
    let red = failure(|| same_pixels("見本", PAIR, ComposeMode::F16, &bgra8, &bgra8));
    assert!(red.contains("F16 の生の画素の長さ"), "{red}");
}

/// 値が `edges` のどれかに着くたびに替わる絵。
fn stepped(edges: &[f32], at: f32) -> Vec<u8> {
    vec![edges.iter().filter(|e| at >= **e).count() as u8]
}

#[test]
fn switches_are_the_first_values_of_each_new_picture() {
    // 2 つ目と 3 つ目は同じ刻みに在る。
    let edges = [10.125, 10.4, 10.401, 10.9];
    let found = switches(10.0, 1.0, |at| stepped(&edges, at));
    assert_eq!(found, edges);
}

#[test]
fn the_search_fails_at_the_position_of_a_picture_that_is_odd_once() {
    let edges = [10.4, 10.401];
    let mut calls = 0;
    switches(10.0, 1.0, |at| {
        calls += 1;
        stepped(&edges, at)
    });
    // 始まり・刻みの終わり・二分の途中（最初の切り替わりは 26 番目の刻み）・最後の描き。
    for odd in [1, 2, 3, 60, calls] {
        let (mut drawn, mut odd_at) = (0, 0.0);
        let red = failure(|| {
            switches(10.0, 1.0, |at| {
                drawn += 1;
                if drawn == odd {
                    odd_at = at;
                    return vec![99];
                }
                stepped(&edges, at)
            });
        });
        assert!(red.contains(&format!("位置 {odd_at:?}:")), "{odd}: {red}");
        assert!(drawn <= odd + 1, "見つけた所で止まる");
    }
}

#[test]
fn the_search_ends_when_the_picture_at_the_end_of_a_step_does_not_come_back() {
    // 刻みの始まりの 2 回の次の 2 回＝最初の刻みの終わりの確かめだけが、そろって違う。
    let mut drawn = 0;
    let found = switches(10.0, 1.0, |at| {
        drawn += 1;
        match drawn {
            3 | 4 => vec![99],
            _ => stepped(&[10.5], at),
        }
    });
    assert_eq!(found, [10.0 + 1.0 / 64.0, 10.5]);
}

#[test]
fn the_search_fails_when_a_step_never_settles_or_nothing_switches() {
    let red = failure(|| {
        switches(10.0, 1.0, |at| at.to_bits().to_le_bytes().to_vec());
    });
    assert!(
        red.contains("位置 10.0") && red.contains("8 回より多い"),
        "{red}"
    );
    let red = failure(|| {
        switches(10.0, 1.0, |_| vec![0]);
    });
    assert!(red.contains("切り替わりが無い"), "{red}");
}
