//! 動く字のずれ・傾き・置く順・区切りの境の画素のテスト。

use std::sync::Arc;

use dola::time::TimeSpan;
use windows_numerics::{Matrix3x2, Vector2};
use wintf::ecs::color::ComposeMode;
use wintf::ecs::types::ColorF;
use wintf::numerics::RectF;

use super::ViewboxExecutor;
use super::fade_tests::{record_row, replay_at};
use super::test_support::{
    Rig, build, draw_offscreen_in, geo_model, glyph_items, live_diff_model_font,
};
use crate::bindings::ID2D1DeviceContext;
use crate::canvas::{ContentCanvas, ResidentContent};
use crate::draw::ResolvedFont;
use crate::layout::VisibleWindow;
use crate::look::{StyleId, StyleTable};
use crate::region::TextRegion;
use crate::reveal_motion::{Motion, MotionKind, pose};
use crate::viewbox::{GlyphPose, PosedGlyph};
use crate::writing::WritingMode;

const HORIZONTAL: WritingMode = WritingMode::HorizontalTb;
/// 書き始めが区画の左上でも行が区画に入る縦書き。
const VERTICAL: WritingMode = WritingMode::VerticalLr;
/// 的の大きさと、行の座標の原点を的のどこへ写すか。
const SIZE: (u32, u32) = (260, 260);
const PAD: f32 = 60.0;

type Row = (ContentCanvas, VisibleWindow);

/// 1 行の描き手（定位置の字だけの絵と、姿つきの記録を、同じ割れ方の行から取る）。
struct Line<'a> {
    exec: ViewboxExecutor,
    font: &'a ResolvedFont,
    styles: &'a StyleTable,
    row: &'a Row,
    mode: WritingMode,
    k: f32,
    at: (f32, f32),
}

impl<'a> Line<'a> {
    fn new(
        rig: &mut Rig,
        font: &'a ResolvedFont,
        styles: &'a StyleTable,
        row: &'a Row,
        mode: WritingMode,
        k: f32,
    ) -> Line<'a> {
        Line {
            exec: ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗"),
            font,
            styles,
            row,
            mode,
            k,
            at: (PAD, PAD),
        }
    }

    fn count(&self) -> usize {
        match &self.row.0.residents[0].content {
            ResidentContent::GlyphRun(run) => run.glyphs.len(),
            _ => unreachable!("字だけの行"),
        }
    }

    fn draw(&mut self, fades: Vec<(usize, f32)>, moving: Vec<PosedGlyph>) -> Vec<u8> {
        let recorded = record_row(
            &mut self.exec,
            self.font,
            self.styles,
            self.row,
            self.mode,
            self.k,
            fades,
            moving,
        );
        replay_at(&self.exec, SIZE, ComposeMode::U8, &recorded.list, self.at)
    }

    /// 動いている字 `moving` を置かない画素（`fades` は薄れているだけの字）。
    fn without(&mut self, fades: &[(usize, f32)], moving: &[PosedGlyph]) -> Vec<u8> {
        let hidden = moving.iter().map(|g| hide(g.glyph as usize));
        self.draw(fades.iter().copied().chain(hidden).collect(), Vec::new())
    }

    /// 定位置の字 `glyph` だけの画素（字の枠を使わない、薄れの組の道で置く）。
    fn alone(&mut self, glyph: u32, moving: &[PosedGlyph]) -> Vec<u8> {
        let fades = (0..self.count())
            .map(|i| match i as u32 {
                n if n == glyph => (i, 1.0),
                n if moving.iter().any(|g| g.glyph == n) => hide(i),
                _ => (i, -1.0),
            })
            .collect();
        self.draw(fades, Vec::new())
    }

    /// 記録と別に組んだ期待の画素: 動かない字の上へ、定位置の字の絵を姿のとおり動かして番号の順に重ねる。
    fn expected(&mut self, fades: &[(usize, f32)], moving: &[PosedGlyph]) -> Vec<[f32; 4]> {
        let mut canvas = floats(&self.without(fades, moving));
        for g in moving {
            let home = floats(&self.alone(g.glyph, moving));
            assert!(home.iter().any(|p| p[3] > 0.0), "前提: 字にインクがある");
            self.lay(&mut canvas, &home, g);
        }
        canvas
    }

    fn lay(&self, canvas: &mut [[f32; 4]], home: &[[f32; 4]], g: &PosedGlyph) {
        let at = |x: i32, y: i32| {
            let inside = x >= 0 && y >= 0 && x < SIZE.0 as i32 && y < SIZE.1 as i32;
            if inside {
                home[(y as u32 * SIZE.0 + x as u32) as usize]
            } else {
                [0.0; 4]
            }
        };
        let (dx, dy) = (g.pose.offset.0 * self.k, g.pose.offset.1 * self.k);
        let cx = g.pose.center.0 * self.k + self.at.0;
        let cy = g.pose.center.1 * self.k + self.at.1;
        let turn = (g.pose.tilt as f64).to_radians();
        for y in 0..SIZE.1 as i32 {
            for x in 0..SIZE.0 as i32 {
                let source = if g.pose.tilt == 0.0 {
                    at(x - dx.round() as i32, y - dy.round() as i32)
                } else {
                    let px = (x as f32 + 0.5 - cx - dx) as f64;
                    let py = (y as f32 + 0.5 - cy - dy) as f64;
                    let sx = px * turn.cos() + py * turn.sin() + cx as f64 - 0.5;
                    let sy = py * turn.cos() - px * turn.sin() + cy as f64 - 0.5;
                    let (left, top) = (sx.floor(), sy.floor());
                    let (fx, fy) = ((sx - left) as f32, (sy - top) as f32);
                    let (left, top) = (left as i32, top as i32);
                    let corners = [
                        (at(left, top), (1.0 - fx) * (1.0 - fy)),
                        (at(left + 1, top), fx * (1.0 - fy)),
                        (at(left, top + 1), (1.0 - fx) * fy),
                        (at(left + 1, top + 1), fx * fy),
                    ];
                    std::array::from_fn(|c| corners.iter().map(|(p, w)| p[c] * w).sum())
                };
                let under = &mut canvas[(y as u32 * SIZE.0 + x as u32) as usize];
                let cover = source[3] / 255.0 * g.opacity;
                for (u, s) in under.iter_mut().zip(source) {
                    *u = s * g.opacity + *u * (1.0 - cover);
                }
            }
        }
    }

    /// 記録が期待から `slack` 階調より離れた画素の数と、離れの最大。
    fn miss(&mut self, fades: &[(usize, f32)], moving: &[PosedGlyph], slack: f32) -> (usize, f32) {
        let want = self.expected(fades, moving);
        let got = floats(&self.draw(fades.to_vec(), moving.to_vec()));
        assert!(got.iter().any(|p| p[3] > 0.0), "前提: 画素が在る");
        apart(&want, &got, slack)
    }
}

/// 置かれない不透明度（字ごとに別の組になる）。
fn hide(glyph: usize) -> (usize, f32) {
    (glyph, -2.0 - glyph as f32)
}

fn floats(bytes: &[u8]) -> Vec<[f32; 4]> {
    let pixels = bytes.as_chunks::<4>().0.iter();
    pixels.map(|p| p.map(f32::from)).collect()
}

fn apart(want: &[[f32; 4]], got: &[[f32; 4]], slack: f32) -> (usize, f32) {
    let off = want.iter().zip(got).map(|(a, b)| {
        let each = a.iter().zip(b).map(|(a, b)| (a - b).abs());
        each.fold(0.0f32, f32::max)
    });
    off.fold((0, 0.0), |(n, most), d| {
        (n + usize::from(d > slack), most.max(d))
    })
}

fn font_of(name: Option<&str>, px: u32) -> ResolvedFont {
    ResolvedFont::resolve(&live_diff_model_font(name, Some(px)))
}

fn row_of(text: &str, mode: WritingMode, px: u32) -> Row {
    let long = text.chars().count() as u32 * px + px;
    let image = match mode {
        HORIZONTAL => (long, px * 2),
        _ => (px * 2, long),
    };
    let region = TextRegion::resolve(&geo_model(Some(px)), image, mode);
    build(&glyph_items(text), &region, mode, px as f32)
}

/// 字 `glyph` の送りの真ん中を中心にした、ずれと傾き。
fn posed(row: &Row, mode: WritingMode, glyph: u32, offset: (f32, f32), tilt: f32) -> PosedGlyph {
    let ResidentContent::GlyphRun(run) = &row.0.residents[0].content else {
        unreachable!("字だけの行");
    };
    let g = &run.glyphs[glyph as usize];
    let inline = g.inline_pos + g.advance / 2.0;
    let center = match mode {
        HORIZONTAL => (inline, run.size.1 / 2.0),
        _ => (run.size.0 / 2.0, inline),
    };
    PosedGlyph {
        glyph,
        opacity: 1.0,
        pose: GlyphPose {
            offset,
            tilt,
            center,
        },
    }
}

/// 重なりの丸めだけが違ってよい、ずれだけの字の離れ（階調）。
const SHIFTED_SLACK: f32 = 1.0;
/// 傾いた字で許す離れ（階調）。装置の補間の重みは 8 ビットで、期待の元の絵は 8 ビットの読み戻しである。
const TILTED_SLACK: f32 = 4.0;

/// 横と縦のずれと傾きを同時に持つ字は、定位置の字の絵を中心のまわりに回してからずらした画素になり、
/// ずれだけの字は整数の物理ピクセルだけ動く。
#[test]
#[ignore = "real GPU"]
fn a_moving_glyph_lands_where_its_offset_and_tilt_put_it() {
    const PX: u32 = 24;
    let mut rig = Rig::new();
    let font = font_of(None, PX);
    let styles = StyleTable::default();
    let motion = Motion {
        kind: MotionKind::Probe,
        length: TimeSpan::from_millis(1000),
    };
    let mut failed = Vec::new();
    for mode in [HORIZONTAL, VERTICAL] {
        let row = row_of("永国あ", mode, PX);
        for k in [1.0, 1.25] {
            let mut line = Line::new(&mut rig, &font, &styles, &row, mode, k);
            let mut check = |what: String, glyph: PosedGlyph, slack: f32| {
                let (wrong, most) = line.miss(&[], &[glyph], slack);
                println!("{mode:?} k={k} {what}: {wrong} 画素・最大 {most}");
                if wrong != 0 {
                    failed.push(format!(
                        "{mode:?} k={k} {what}: {wrong} 画素が違う（最大 {most}）"
                    ));
                }
            };
            for ms in [60, 125, 300, 430, 640, 875] {
                let p = pose(motion, TimeSpan::from_millis(ms));
                assert!(p.dx != 0.0 && p.dy != 0.0 && p.tilt != 0.0, "前提: {ms}ms");
                let offset = (p.dx * PX as f32, p.dy * PX as f32);
                let whole = posed(&row, mode, 1, offset, p.tilt);
                check(format!("{ms}ms"), whole, TILTED_SLACK);
                let shifted = posed(&row, mode, 1, offset, 0.0);
                check(format!("{ms}ms のずれだけ"), shifted, SHIFTED_SLACK);
            }
            check("定位置".into(), posed(&row, mode, 1, (0.0, 0.0), 0.0), 0.0);
            let mut faint = posed(&row, mode, 1, (5.3, -3.4), 20.0);
            faint.opacity = 0.5;
            check("薄れながら".into(), faint, TILTED_SLACK);
            rig.keep(line.exec);
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// 字ごとに色の違う「国国国国」の行と、その見た目の表。
fn colored(mode: WritingMode, px: u32, font: &ResolvedFont) -> (Row, StyleTable) {
    let mut row = row_of("国国国国", mode, px);
    let mut styles = StyleTable::default();
    let default = &font.looks.default;
    let mut ids = vec![StyleId::DEFAULT];
    for color in [(20, 160, 60), (200, 30, 30), (30, 60, 210)] {
        let mut look = default.clone();
        look.color = color;
        ids.push(styles.intern(&look, default));
    }
    let ResidentContent::GlyphRun(run) = &mut row.0.residents[0].content else {
        unreachable!("字だけの行");
    };
    for (glyph, id) in Arc::make_mut(&mut run.glyphs).iter_mut().zip(ids) {
        glyph.style = id;
    }
    (row, styles)
}

/// 同じ行の中では、落ち着いた字 → 薄れているだけの字 → 動いている字（番号の順）の順に手前へ重なる。
#[test]
#[ignore = "real GPU"]
fn moving_glyphs_are_in_front_of_the_rest_of_their_line_in_glyph_order() {
    const PX: u32 = 24;
    let mut rig = Rig::new();
    let font = font_of(None, PX);
    let mut failed = Vec::new();
    for mode in [HORIZONTAL, VERTICAL] {
        let (row, styles) = colored(mode, PX, &font);
        let along = |v: f32| match mode {
            HORIZONTAL => (v, 2.0),
            _ => (2.0, v),
        };
        // 2 番は 0 番（落ち着いた字）と 1 番（薄れているだけの字）に、3 番は 2 番に重なる。
        let moving = [
            posed(&row, mode, 2, along(-36.0), 0.0),
            posed(&row, mode, 3, along(-55.0), 0.0),
        ];
        let fades = [(1, 0.5)];
        let mut line = Line::new(&mut rig, &font, &styles, &row, mode, 1.0);
        let want = line.expected(&fades, &moving);
        let swapped = line.expected(&fades, &[moving[1], moving[0]]);
        assert!(
            apart(&want, &swapped, 8.0).0 > 20,
            "前提: 番号の順で画素が変わる"
        );
        let (wrong, most) = line.miss(&fades, &moving, SHIFTED_SLACK);
        println!("{mode:?}: {wrong} 画素・最大 {most}");
        if wrong != 0 {
            failed.push(format!("{mode:?}: {wrong} 画素が違う（最大 {most}）"));
        }
        rig.keep(line.exec);
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// 隣の字へ大きくはみ出す書体で 3 枚以上の絵に分かれた字も、どの字のインクも欠けずに動く。
#[test]
#[ignore = "real GPU"]
fn glyphs_of_every_shared_picture_move_with_all_of_their_ink() {
    const PX: u32 = 32;
    let mut rig = Rig::new();
    let styles = StyleTable::default();
    let font = font_of(Some("Gabriola"), PX);
    let mut failed = Vec::new();
    for mode in [HORIZONTAL, VERTICAL] {
        let row = row_of("Qfgjyf", mode, PX);
        for k in [1.0, 1.25] {
            let mut line = Line::new(&mut rig, &font, &styles, &row, mode, k);
            let all = |pose: fn(u32) -> ((f32, f32), f32)| -> Vec<PosedGlyph> {
                let of = |i| {
                    let (offset, tilt) = pose(i);
                    posed(&row, mode, i, offset, tilt)
                };
                (0..6).map(of).collect()
            };
            let shifted = all(|i| ((i as f32 * 3.0 - 7.0, 4.0 - i as f32 * 2.0), 0.0));
            let tilted = all(|i| ((i as f32 * 3.0 - 7.0, 2.0), i as f32 * 9.0 - 22.0));
            let before = line.exec.fade_bakes().1;
            line.draw(Vec::new(), shifted.clone());
            let pictures = line.exec.fade_bakes().1 - before;
            assert!(pictures >= 3, "前提: {mode:?} k={k} の絵は {pictures} 枚");
            // 期待は 1 字重ねるごとに 8 ビットへ丸めていないので、重なった字の数だけ余す。
            for (what, moving, slack) in [("ずれ", shifted, 3.0), ("傾き", tilted, 6.0)] {
                let (wrong, most) = line.miss(&[], &moving, slack);
                println!("{mode:?} k={k} {what} 絵 {pictures} 枚: {wrong} 画素・最大 {most}");
                if wrong != 0 {
                    failed.push(format!(
                        "{mode:?} k={k} {what}: {wrong} 画素が違う（最大 {most}）"
                    ));
                }
            }
            rig.keep(line.exec);
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// 装置の絵の最大の寸を越える行で、区切りをまたぐ字は、ずれても傾いても境で欠けも二重にもならない（半透明の字は、二重に置いた境が濃くなる）。
/// 次に描くものの縁のなめらかさは、記録の前と変わらない。
#[test]
#[ignore = "real GPU"]
fn a_glyph_across_two_tiles_moves_without_a_seam() {
    const PX: u32 = 24;
    let mut rig = Rig::new();
    let font = font_of(None, PX);
    let styles = StyleTable::default();
    let mut failed = Vec::new();
    for mode in [HORIZONTAL, VERTICAL] {
        let exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
        // SAFETY: 生きている DC の値を読むだけ。
        let max = unsafe {
            exec.dc
                .as_interface::<ID2D1DeviceContext>()
                .GetMaximumBitmapSize()
        };
        rig.keep(exec);
        let crossing = max / PX;
        let row = row_of(&"■".repeat(crossing as usize + 1), mode, PX);
        let mut line = Line::new(&mut rig, &font, &styles, &row, mode, 1.0);
        let home = posed(&row, mode, crossing, (0.0, 0.0), 0.0);
        let middle = match mode {
            HORIZONTAL => home.pose.center.0,
            _ => home.pose.center.1,
        };
        let seam = max as f32;
        assert!(
            (middle - seam).abs() < PX as f32 / 2.0 - 4.0,
            "前提: 境 {seam} が字（中心 {middle}）の内側"
        );
        let far = (PAD * 2.0 - middle).round();
        line.at = match mode {
            HORIZONTAL => (far, PAD),
            _ => (PAD, far),
        };
        let smooth = slanted_box(&line.exec);
        for (offset, tilt, opacity) in [
            ((0.0, 0.0), 0.0, 1.0),
            ((7.3, -5.6), 0.0, 1.0),
            ((0.0, 0.0), 30.0, 1.0),
            ((3.2, -4.7), -12.5, 1.0),
            ((-6.1, 8.4), 45.0, 1.0),
            ((2.4, -3.1), 20.0, 0.5),
        ] {
            let mut glyph = posed(&row, mode, crossing, offset, tilt);
            glyph.opacity = opacity;
            let slack = if tilt == 0.0 {
                SHIFTED_SLACK
            } else {
                TILTED_SLACK
            };
            let (wrong, most) = line.miss(&[], &[glyph], slack);
            let what = format!("{mode:?} {offset:?} {tilt} 度 濃さ {opacity}");
            println!("{what}: {wrong} 画素・最大 {most}");
            if wrong != 0 {
                failed.push(format!("{what}: {wrong} 画素が違う（最大 {most}）"));
            }
        }
        assert!(
            smooth.iter().any(|b| *b != 0 && *b != 255),
            "前提: 斜めの縁に途中の濃さが出る"
        );
        assert_eq!(slanted_box(&line.exec), smooth, "縁のなめらかさを戻す");
        rig.keep(line.exec);
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// 描き手の DC の今の設定のまま塗った斜めの矩形。
fn slanted_box(exec: &ViewboxExecutor) -> Vec<u8> {
    let white = ColorF {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    let dc = exec.dc.clone();
    let brush = dc.create_solid_color_brush(&white).expect("筆");
    let size = (40, 40);
    draw_offscreen_in(dc.as_interface(), size, ComposeMode::U8, || {
        let center = Vector2 { x: 20.0, y: 20.0 };
        dc.set_transform(&Matrix3x2::rotation_around(20.0, center));
        let rect = RectF {
            left: 10.0,
            top: 10.0,
            right: 30.0,
            bottom: 30.0,
        };
        dc.fill_rectangle(&rect, &brush);
    })
}

/// 傾いた字が 1 つでも在る記録は、描く範囲に依らない宣言を持たない。記録の後の DC の変形は恒等。
#[test]
fn only_a_tilted_glyph_drops_the_range_independent_declaration() {
    const PX: u32 = 24;
    let mut rig = Rig::new();
    let font = font_of(None, PX);
    let styles = StyleTable::default();
    let row = row_of("あいう", HORIZONTAL, PX);
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let at = |glyph, offset, tilt| posed(&row, HORIZONTAL, glyph, offset, tilt);
    for (what, moving, want) in [
        ("定位置", vec![at(0, (0.0, 0.0), 0.0)], true),
        (
            "ずれだけ",
            vec![at(0, (3.0, -4.0), 0.0), at(2, (1.5, 0.0), 0.0)],
            true,
        ),
        (
            "1 つが傾く",
            vec![at(0, (3.0, -4.0), 0.0), at(2, (0.0, 0.0), -0.5)],
            false,
        ),
    ] {
        let recorded = record_row(
            &mut exec,
            &font,
            &styles,
            &row,
            HORIZONTAL,
            1.25,
            Vec::new(),
            moving,
        );
        assert_eq!(recorded.range_independent, want, "{what}");
        let mut now = Matrix3x2::translation(1.0, 1.0);
        // SAFETY: 生きている DC の変換を局所の値へ写すだけ。
        unsafe {
            exec.dc
                .as_interface::<ID2D1DeviceContext>()
                .GetTransform(&mut now)
        };
        assert_eq!(now, Matrix3x2::identity(), "{what}: 変形を戻す");
    }
    rig.keep(exec);
}
