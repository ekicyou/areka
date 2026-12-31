use super::test_support::{choice_resident, glyph_resident};
use super::{LineKey, LineOverhang, PxRect, ScrollPlanner, collect_lines, line_range};
use crate::canvas::{
    ContentCanvas, GlyphRunContent, RegionTransform, Resident, ResidentContent, TextEffects,
};
use crate::layout::PositionedGlyph;
use crate::look::StyleId;
use crate::region::ScaleContract;
use crate::writing::WritingMode;

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];

fn column_resident(text: &str, dx: f32, dy: f32) -> Resident {
    let glyphs: Vec<PositionedGlyph> = text
        .chars()
        .enumerate()
        .map(|(i, ch)| PositionedGlyph {
            text: ch.to_string().into(),
            inline_pos: i as f32 * 10.0,
            advance: 10.0,
            style: StyleId::DEFAULT,
        })
        .collect();
    let n = glyphs.len() as f32;
    Resident {
        content: ResidentContent::GlyphRun(GlyphRunContent {
            glyphs: glyphs.into(),
            size: (10.0, n * 10.0),
        }),
        transform: RegionTransform::translation(dx, dy),
        effects: TextEffects::default(),
    }
}

fn canvas(residents: Vec<Resident>) -> ContentCanvas {
    ContentCanvas {
        residents,
        size: (400.0, 100.0),
    }
}

fn outward(x0: f32, y0: f32, x1: f32, y1: f32, k: f32) -> PxRect {
    PxRect {
        left: (x0 * k).floor() as i32,
        top: (y0 * k).floor() as i32,
        right: (x1 * k).ceil() as i32,
        bottom: (y1 * k).ceil() as i32,
    }
}

#[test]
fn horizontal_range_is_glyph_box_with_overhang_rounded_outward_without_guard() {
    let resident = glyph_resident("あいう", 12.3, &[]);
    let overhang = LineOverhang {
        top: 1.7,
        bottom: 3.2,
        left: 0.6,
        right: 0.0,
    };
    for k in SCALES {
        let range = line_range(&resident, k, overhang).expect("字のある行は範囲を持つ");
        assert_eq!(
            range,
            outward(-0.6, 12.3 - 1.7, 30.0, 12.3 + 10.0 + 3.2, k),
            "k={k}"
        );
    }
}

#[test]
fn vertical_range_includes_overhang_before_the_column_start() {
    // 色つきの字は列の始まりより前に墨が出る。縁から離した列（字下げ）で確かめる。
    let resident = column_resident("あ😀", 50.0, 8.0);
    let overhang = LineOverhang {
        top: 4.5,
        bottom: 0.0,
        left: 1.2,
        right: 2.4,
    };
    for k in SCALES {
        let range = line_range(&resident, k, overhang).expect("字のある列は範囲を持つ");
        assert_eq!(
            range,
            outward(50.0 - 1.2, 8.0 - 4.5, 60.0 + 2.4, 8.0 + 20.0, k),
            "k={k}"
        );
        assert!(range.top < (8.0 * k).floor() as i32, "k={k}: 列の頭の墨");
    }
}

#[test]
fn range_is_not_clipped_to_the_surface() {
    let resident = glyph_resident("あ", 95.0, &[]);
    let range = line_range(&resident, 2.0, LineOverhang::default()).unwrap();
    assert_eq!(range.bottom, 210);
}

#[test]
fn rows_without_ink_have_no_range() {
    let empty = glyph_resident("", 0.0, &[]);
    assert_eq!(line_range(&empty, 1.0, LineOverhang::default()), None);
}

#[test]
fn neighbouring_ranges_may_overlap_and_both_rows_are_collected() {
    let rows = canvas(vec![
        glyph_resident("あい", 0.0, &[]),
        glyph_resident("うえ", 12.0, &[]),
    ]);
    let overhang = LineOverhang {
        top: 0.0,
        bottom: 5.0,
        left: 0.0,
        right: 0.0,
    };
    for k in SCALES {
        let lines = collect_lines(
            &rows,
            k,
            &[overhang, overhang],
            0,
            WritingMode::HorizontalTb,
            (400, 100),
        );
        assert_eq!(lines.iter().map(|l| l.index).collect::<Vec<_>>(), [0, 1]);
        assert!(lines[0].range.bottom > lines[1].range.top, "k={k}");
    }
}

#[test]
fn collection_keeps_rows_whose_scrolled_range_meets_the_surface() {
    let rows = canvas(vec![
        glyph_resident("あ", 0.0, &[]),
        glyph_resident("い", 12.0, &[]),
        glyph_resident("う", 24.0, &[]),
        glyph_resident("", 36.0, &[]),
    ]);
    let overhangs = [LineOverhang::default(); 4];
    let indices = |committed: i32, height: u32| {
        collect_lines(
            &rows,
            1.0,
            &overhangs,
            committed,
            WritingMode::HorizontalTb,
            (400, height),
        )
        .into_iter()
        .map(|l| l.index)
        .collect::<Vec<_>>()
    };
    assert_eq!(indices(0, 100), [0, 1, 2]);
    assert_eq!(indices(-12, 100), [1, 2], "送りで上へ出た行は外れる");
    assert_eq!(indices(0, 12), [0]);
    assert_eq!(indices(0, 13), [0, 1]);
}

#[test]
fn collection_on_vertical_rows_follows_the_block_axis() {
    let rows = canvas(vec![
        column_resident("あ", 380.0, 0.0),
        column_resident("い", 368.0, 0.0),
    ]);
    let overhangs = [LineOverhang::default(); 2];
    let indices = |committed: i32| {
        collect_lines(
            &rows,
            1.0,
            &overhangs,
            committed,
            WritingMode::VerticalRl,
            (400, 100),
        )
        .into_iter()
        .map(|l| l.index)
        .collect::<Vec<_>>()
    };
    assert_eq!(indices(0), [0, 1]);
    assert_eq!(indices(20), [1], "右へ送られた列は外れる");
}

#[test]
fn committed_is_whole_pixel_at_every_scale() {
    let planner = ScrollPlanner::default();
    let range = line_range(
        &glyph_resident("あ", 36.0, &[]),
        1.0,
        LineOverhang::default(),
    )
    .unwrap();
    for k in SCALES {
        let contract = ScaleContract::new(k);
        for n in 0..8 {
            let state = planner.resolve_position(-12.3 * n as f32, &contract);
            assert!(
                (state.committed as f32 - state.pos).abs() <= 0.5,
                "k={k} n={n}"
            );
            let shifted = range.translate(0, state.committed);
            assert_eq!(shifted.top - range.top, state.committed);
            assert_eq!(shifted.bottom - range.bottom, state.committed);
        }
    }
}

#[test]
fn same_input_gives_the_same_key_and_each_input_changes_it() {
    let base = choice_resident("はい", 12.0, &[], None);
    let key = LineKey::new(3, &base, 1.5);
    assert_eq!(key, LineKey::new(3, &base, 1.5));
    assert_ne!(key, LineKey::new(4, &base, 1.5), "行の番号");
    assert_ne!(key, LineKey::new(3, &base, 2.0), "k");
    let hovered = choice_resident("はい", 12.0, &[], Some((105, 25, 25)));
    assert_ne!(key, LineKey::new(3, &hovered, 1.5), "ホバー");
    let moved = choice_resident("はい", 24.0, &[], None);
    assert_ne!(key, LineKey::new(3, &moved, 1.5), "原点");
    let restyled = choice_resident("はい", 12.0, &[1, 0], None);
    assert_ne!(key, LineKey::new(3, &restyled, 1.5), "書式");
    let marked = choice_resident("は\u{FFFC}", 12.0, &[], None);
    assert_ne!(key, LineKey::new(3, &marked, 1.5), "行の中の印");
}

/// 切り抜きは、送りで置いた行が文字の領域の 4 辺からはみ出す分だけを落とす。丸ごと入る行は持たない。
#[test]
fn a_line_is_cut_only_where_its_scrolled_range_leaves_the_region() {
    let rows = canvas(vec![glyph_resident("あいう", 12.0, &[])]);
    let overhang = LineOverhang {
        top: 1.0,
        bottom: 2.0,
        left: 3.0,
        right: 4.0,
    };
    // 行の範囲は (-3, 11)〜(34, 24)。
    let rect = |left, top, right, bottom| PxRect {
        left,
        top,
        right,
        bottom,
    };
    for (what, region, scroll, want) in [
        ("左", (40, 40), (0, 0), Some(rect(0, 11, 34, 24))),
        ("丸ごと入る", (40, 40), (3, 0), None),
        ("右", (36, 40), (3, 0), Some(rect(-3, 11, 33, 24))),
        ("上", (40, 40), (3, -15), Some(rect(-3, 15, 34, 24))),
        (
            "上をさらに送る",
            (40, 40),
            (3, -20),
            Some(rect(-3, 20, 34, 24)),
        ),
        ("下", (40, 20), (3, 0), Some(rect(-3, 11, 34, 20))),
        ("横へ送る", (40, 40), (-7, 0), Some(rect(7, 11, 34, 24))),
        ("3 辺", (20, 10), (0, -13), Some(rect(0, 13, 20, 23))),
    ] {
        let mode = WritingMode::HorizontalTb;
        let mut line = collect_lines(&rows, 1.0, &[overhang], 0, mode, (400, 100)).swap_remove(0);
        line.cut_to(region, scroll);
        assert_eq!(line.key.clip, want, "{what}");
        assert_eq!(line.settled_range(), want.unwrap_or(line.range), "{what}");
    }
}
