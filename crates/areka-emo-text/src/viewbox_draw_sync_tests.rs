//! 文字の区画の 1 フレーム（行の範囲と集まり → 鍵の変わった行だけ記録 → 送りの節と行の節の同期）の檻。

use crate::bindings::IDWriteFactory2;
use bevy_ecs::hierarchy::{ChildOf, Children};
use bevy_ecs::name::Name;
use bevy_ecs::prelude::{Entity, World};
use dola::time::testing::{at_ms, ms};
use wintf::ecs::{Arrangement, GraphicsCore, HitTest, Visual, VisualDrawContent, Window};

use super::ViewboxExecutor;
use super::test_support::{apart, build, floats, glyph_items, layout_frame, live_diff_model_font};
use crate::actor::test_support::{
    damage_row, ecs_world, physical, read_container, render_frame, set_frame_time,
};
use crate::actor::{Margin, TextArea, TextSlotBinding};
use crate::canvas::ContentCanvas;
use crate::draw::{DWriteMetrics, ResolvedFont};
use crate::layout::{VisibleWindow, WrapPlan};
use crate::look::StyleTable;
use crate::region::{ScaleContract, TextRegion};
use crate::scroll_fade::{PushPermit, PushStep, ScrollOutFrame};
use crate::state::TextLayerConfig;
use crate::surface::TextSurface;
use crate::viewbox::{GlyphPose, LineGlyphFade, PosedGlyph, block_axis_vector};
use crate::writing::WritingMode;

const IMAGE: (u32, u32) = (60, 100);

/// 窓の子の差し込み口に区画を付け、その世界の装置で実行部を作る。
fn region(world: &mut World, size: (u32, u32)) -> (Entity, TextSurface, ViewboxExecutor) {
    region_of(world, &TextArea::flat(size, (0.0, 0.0)))
}

/// [`region`] の、文字の領域の位置と余白も渡す形。
fn region_of(world: &mut World, area: &TextArea) -> (Entity, TextSurface, ViewboxExecutor) {
    let size = area.surface_size();
    let window = world.spawn(Window::default()).id();
    let slot = world
        .spawn((
            Name::new("emo-text-layer-slot"),
            Visual::default(),
            HitTest::bounds(),
            ChildOf(window),
        ))
        .id();
    world.flush();
    let binding = TextSlotBinding::new(slot, window, 1.0, size, size);
    let surface = TextSurface::attach(world, &binding, area).expect("付ける");
    let exec = ViewboxExecutor::new(world.resource::<GraphicsCore>()).expect("実行部");
    (slot, surface, exec)
}

struct Frame<'a> {
    canvas: &'a ContentCanvas,
    window: VisibleWindow,
    font: &'a ResolvedFont,
    mode: WritingMode,
    k: f32,
}

fn draw(
    exec: &mut ViewboxExecutor,
    surface: &mut TextSurface,
    world: &mut World,
    f: &Frame,
) -> bool {
    exec.render_styled(
        f.canvas,
        &f.window,
        f.font,
        f.mode,
        &ScaleContract::new(f.k, None),
        surface,
        world,
        &StyleTable::default(),
    )
    .expect("render_styled")
}

fn line_nodes(world: &World, surface: &TextSurface) -> Vec<Entity> {
    let scroll = surface.scroll_node();
    world
        .get::<Children>(scroll)
        .map(|c| c.iter().copied().collect())
        .unwrap_or_default()
}

fn content_changed_since(
    world: &World,
    entity: Entity,
    since: bevy_ecs::change_detection::Tick,
) -> bool {
    world
        .entity(entity)
        .get_change_ticks::<VisualDrawContent>()
        .expect("行の中身")
        .is_changed(since, world.read_change_tick())
}

fn text_frame<'a>(
    canvas_window: &'a (ContentCanvas, VisibleWindow),
    font: &'a ResolvedFont,
    mode: WritingMode,
    k: f32,
) -> Frame<'a> {
    Frame {
        canvas: &canvas_window.0,
        window: canvas_window.1,
        font,
        mode,
        k,
    }
}

fn setup(mode: WritingMode, text: &str) -> (ResolvedFont, (ContentCanvas, VisibleWindow)) {
    let model = live_diff_model_font(None, Some(10));
    let font = ResolvedFont::resolve(&model);
    let region = TextRegion::resolve(&model, IMAGE, mode);
    let built = build(&glyph_items(text), &region, mode, 10.0);
    (font, built)
}

#[test]
fn scroll_only_frame_records_no_line_and_moves_the_scroll_node() {
    for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
        let mut ecs = ecs_world();
        let world = ecs.world_mut();
        let (_, mut surface, mut exec) = region(world, physical(IMAGE, 1.25));
        let (font, built) = setup(mode, "あいうえおかきくけこさしすせ");
        let first = text_frame(&built, &font, mode, 1.25);
        draw(&mut exec, &mut surface, world, &first);
        let recorded = exec.stats().line_records;
        assert!(recorded >= 2, "{mode:?}: 最初は見える行を全部記録する");

        let scrolled = Frame {
            window: VisibleWindow {
                block_offset: first.window.block_offset - 3.0,
                ..first.window
            },
            ..first
        };
        assert!(draw(&mut exec, &mut surface, world, &scrolled), "{mode:?}");
        assert_eq!(
            exec.stats().line_records,
            recorded,
            "{mode:?}: 送りだけでは行を記録しない"
        );
        let committed = exec.scroll_state().committed;
        assert_ne!(committed, 0);
        let scroll = surface.scroll_node();
        let offset = world.get::<Arrangement>(scroll).expect("配置").offset;
        let (x, y) = block_axis_vector(mode, committed);
        assert_eq!((offset.x, offset.y), (x as f32, y as f32), "{mode:?}");
    }
}

#[test]
fn unchanged_frame_writes_no_component_and_logs_no_region_damage() {
    let mut ecs = ecs_world();
    let world = ecs.world_mut();
    let (slot, mut surface, mut exec) = region(world, IMAGE);
    let mode = WritingMode::HorizontalTb;
    let (font, built) = setup(mode, "あいうえおかきくけこ");
    let frame = text_frame(&built, &font, mode, 1.0);
    assert!(draw(&mut exec, &mut surface, world, &frame));
    set_frame_time(world, at_ms(50));
    let events = render_frame(world);
    assert!(damage_row(world, &events, slot).is_some(), "最初の合成");
    let stats = exec.stats();
    assert!(stats.line_records > 0, "最初は行を記録する");
    let since = world.read_change_tick();
    world.increment_change_tick();

    assert!(
        !draw(&mut exec, &mut surface, world, &frame),
        "何も書かない"
    );
    let after = exec.stats();
    assert_eq!(
        (after.line_records, after.line_spawns, after.line_despawns),
        (stats.line_records, stats.line_spawns, stats.line_despawns)
    );
    for node in line_nodes(world, &surface) {
        assert!(
            !content_changed_since(world, node, since),
            "行の中身を書かない"
        );
    }
    let scroll = surface.scroll_node();
    assert!(
        !world
            .entity(scroll)
            .get_change_ticks::<Arrangement>()
            .expect("送りの配置")
            .is_changed(since, world.read_change_tick()),
        "送りの節を書かない"
    );
    set_frame_time(world, at_ms(100));
    let events = render_frame(world);
    assert!(
        damage_row(world, &events, slot).is_none(),
        "区画の行が出ない"
    );
}

#[test]
fn appended_glyph_records_only_the_last_line() {
    let mut ecs = ecs_world();
    let world = ecs.world_mut();
    let (_, mut surface, mut exec) = region(world, IMAGE);
    let mode = WritingMode::HorizontalTb;
    let (font, before) = setup(mode, "あいうえおかき");
    let (_, after) = setup(mode, "あいうえおかきく");
    assert_eq!(
        before.0.residents.len(),
        after.0.residents.len(),
        "同じ行に足す"
    );
    draw(
        &mut exec,
        &mut surface,
        world,
        &text_frame(&before, &font, mode, 1.0),
    );
    let recorded = exec.stats().line_records;
    let nodes = line_nodes(world, &surface);
    assert!(nodes.len() >= 2, "2 行以上");
    let since = world.read_change_tick();
    world.increment_change_tick();

    assert!(draw(
        &mut exec,
        &mut surface,
        world,
        &text_frame(&after, &font, mode, 1.0)
    ));
    assert_eq!(exec.stats().line_records, recorded + 1, "1 行だけ記録");
    assert_eq!(line_nodes(world, &surface), nodes, "節は足し消ししない");
    let (last, rest) = nodes.split_last().expect("行");
    assert!(content_changed_since(world, *last, since), "最後の行を書く");
    for node in rest {
        assert!(
            !content_changed_since(world, *node, since),
            "前の行は書かない"
        );
    }
}

#[test]
fn size_or_scale_change_records_every_line_again() {
    let mut ecs = ecs_world();
    let world = ecs.world_mut();
    let (_, mut surface, mut exec) = region(world, IMAGE);
    let mode = WritingMode::HorizontalTb;
    let (font, built) = setup(mode, "あいうえおかきくけこ");
    let frame = text_frame(&built, &font, mode, 1.0);
    draw(&mut exec, &mut surface, world, &frame);
    let lines = line_nodes(world, &surface).len() as u64;
    assert!(lines >= 2);
    let recorded = exec.stats().line_records;

    surface.set_area(
        world,
        &TextArea::flat((IMAGE.0 + 8, IMAGE.1 + 8), (0.0, 0.0)),
    );
    assert!(draw(&mut exec, &mut surface, world, &frame));
    assert_eq!(exec.stats().line_records, recorded + lines, "寸の変化");

    let scaled = Frame { k: 1.25, ..frame };
    assert!(draw(&mut exec, &mut surface, world, &scaled));
    assert_eq!(
        exec.stats().line_records,
        recorded + lines * 2,
        "拡大率の変化"
    );
}

#[test]
fn scrolled_underlined_region_matches_a_fresh_full_draw() {
    let mut ecs = ecs_world();
    let world = ecs.world_mut();
    let size = (200, 99);
    let mode = WritingMode::HorizontalTb;
    let model = live_diff_model_font(Some("Yu Gothic UI"), Some(48));
    let mut font = ResolvedFont::resolve(&model);
    font.looks.default.underline = true;
    let region_px = TextRegion::resolve(&model, size, mode);
    let factory = world
        .resource::<GraphicsCore>()
        .dwrite_factory()
        .expect("dwrite")
        .clone();
    let metrics = DWriteMetrics::new(
        factory.as_interface::<IDWriteFactory2>(),
        &font,
        mode,
        &TextLayerConfig::default(),
    )
    .expect("DWriteMetrics");
    let items = glyph_items("あいうえおかきくけこさしすせそたちつ");
    let frame_at = |visible: usize| {
        let (lines, canvas, window) = layout_frame(
            &items,
            visible,
            &region_px,
            mode,
            48.0,
            &metrics,
            WrapPlan::CharByChar,
        );
        (lines.len(), (canvas, window))
    };
    // 2 行目を埋めきった回から、3 行目の最初の字で送る回へ（2 行目の鍵は変わらない）。
    let visible = (1..=items.len())
        .find(|&n| frame_at(n).0 == 3)
        .expect("3 行になる字の数");
    let (two, before) = frame_at(visible - 1);
    let (_, after) = frame_at(visible);
    assert_eq!(two, 2, "2 行から始める");
    assert!(after.1.block_offset != 0.0, "3 行目で送る");

    let (scrolled_slot, mut scrolled, mut exec) = region(world, size);
    draw(
        &mut exec,
        &mut scrolled,
        world,
        &text_frame(&before, &font, mode, 1.0),
    );
    set_frame_time(world, at_ms(50));
    render_frame(world);
    draw(
        &mut exec,
        &mut scrolled,
        world,
        &text_frame(&after, &font, mode, 1.0),
    );
    let (fresh_slot, mut fresh, mut fresh_exec) = region(world, size);
    draw(
        &mut fresh_exec,
        &mut fresh,
        world,
        &text_frame(&after, &font, mode, 1.0),
    );
    set_frame_time(world, at_ms(100));
    render_frame(world);

    let a = read_container(world, scrolled_slot);
    let b = read_container(world, fresh_slot);
    let rows: Vec<usize> = (0..size.1 as usize)
        .filter(|y| {
            let r = y * size.0 as usize * 4..(y + 1) * size.0 as usize * 4;
            a[r.clone()] != b[r]
        })
        .collect();
    assert!(
        rows.is_empty(),
        "送った区画と新しく描いた区画の食い違う行: {rows:?}"
    );
}

#[test]
fn scale_change_on_the_same_executor_gathers_strokes_again() {
    let mut ecs = ecs_world();
    let world = ecs.world_mut();
    let mode = WritingMode::HorizontalTb;
    let model = live_diff_model_font(Some("Yu Gothic UI"), Some(48));
    let mut font = ResolvedFont::resolve(&model);
    font.looks.default.underline = true;
    let size = (200, 99);
    let built = build(
        &glyph_items("あいうえおか"),
        &TextRegion::resolve(&model, size, mode),
        mode,
        48.0,
    );
    let rows = built.0.residents.len();
    let (_, mut surface, mut exec) = region(world, physical(size, 1.25));
    draw(
        &mut exec,
        &mut surface,
        world,
        &text_frame(&built, &font, mode, 1.0),
    );
    let created = exec.stats().line_layout_creations;
    draw(
        &mut exec,
        &mut surface,
        world,
        &text_frame(&built, &font, mode, 1.25),
    );
    let (_, mut fresh, mut fresh_exec) = region(world, physical(size, 1.25));
    draw(
        &mut fresh_exec,
        &mut fresh,
        world,
        &text_frame(&built, &font, mode, 1.25),
    );

    assert_eq!(
        exec.stats().line_layout_creations,
        created + rows as u64,
        "拡大率が変われば行を組み直す"
    );
    for index in 0..rows {
        assert!(!fresh_exec.line_store.strokes(index).is_empty(), "下線の行");
        assert_eq!(
            exec.line_store.strokes(index),
            fresh_exec.line_store.strokes(index),
            "行 {index} の下線は今の拡大率で集めたもの"
        );
    }
}

const MARGIN: Margin = Margin {
    left: 10,
    top: 12,
    right: 14,
    bottom: 60,
};

/// 行の節ごとの中身の範囲（左, 上, 右, 下）。
fn contents(world: &World, surface: &TextSurface) -> Vec<[i32; 4]> {
    line_nodes(world, surface)
        .into_iter()
        .map(|node| {
            let r = world
                .get::<VisualDrawContent>(node)
                .expect("行の中身")
                .local_aabb
                .0;
            [r.left, r.top, r.right, r.bottom].map(|v| v as i32)
        })
        .collect()
}

/// 余白つきの面の行は、文字の領域の縁をまたぐ所だけ中身の範囲が切れ、送りで記録し直すのは切れ方の変わる行だけ。
/// 余白の無い面の行は、縁をまたいでも切れず、送りだけでは記録しない。描く行の集まりは同じ。
#[test]
fn a_margined_region_records_again_only_the_lines_crossing_its_edge() {
    for (mode, size, step) in [
        (WritingMode::HorizontalTb, (60, 25), -3.0),
        (WritingMode::VerticalRl, (60, 100), 3.0),
    ] {
        for k in [1.0, 1.25] {
            let mut ecs = ecs_world();
            let world = ecs.world_mut();
            let size = physical(size, k);
            let (_, mut flat, mut flat_exec) = region(world, size);
            let area = TextArea {
                margin: MARGIN,
                ..TextArea::flat(size, (10.5, 12.25))
            };
            let (_, mut wide, mut wide_exec) = region_of(world, &area);
            let (font, built) = setup(mode, &"あいうえおか".repeat(5));
            let home = text_frame(&built, &font, mode, k);
            let whole = |[l, t, r, b]: [i32; 4], (x, y): (i32, i32)| {
                [
                    l.max(-x),
                    t.max(-y),
                    r.min(size.0 as i32 - x),
                    b.min(size.1 as i32 - y),
                ]
            };
            let mut last: Vec<[i32; 4]> = Vec::new();
            let mut again = 0;
            for (turn, steps) in [0.0, 1.0, 2.0, 2.0, 0.0].into_iter().enumerate() {
                let frame = Frame {
                    window: VisibleWindow {
                        block_offset: home.window.block_offset + step * steps,
                        ..home.window
                    },
                    ..home
                };
                draw(&mut flat_exec, &mut flat, world, &frame);
                let before = wide_exec.stats().line_records;
                draw(&mut wide_exec, &mut wide, world, &frame);
                let at = format!("{mode:?} k={k} {turn} 回目");
                let full = contents(world, &flat);
                let cut = contents(world, &wide);
                let scroll = block_axis_vector(mode, wide_exec.scroll_state().committed);
                let want: Vec<_> = full.iter().map(|r| whole(*r, scroll)).collect();
                assert_eq!(cut, want, "{at}: 文字の領域の縁で切れる");
                let changed = want
                    .iter()
                    .enumerate()
                    .filter(|(i, r)| last.get(*i) != Some(*r))
                    .count() as u64;
                let recorded = wide_exec.stats().line_records - before;
                assert_eq!(recorded, changed, "{at}: 切れ方の変わった行だけ");
                if turn > 0 {
                    assert!(
                        recorded < want.len() as u64,
                        "{at}: 縁から離れた行は記録しない"
                    );
                    again += recorded;
                    assert_eq!(
                        flat_exec.stats().line_records,
                        full.len() as u64,
                        "{at}: 余白が無ければ送りで記録しない"
                    );
                }
                last = want;
            }
            assert!(again > 0, "前提: {mode:?} k={k} で縁をまたぐ行が在る");
        }
    }
}

/// 1 行目に薄れているだけの字（0 番）と、`offset`・`tilt` の姿の動いている字（1 番）を置く。
fn first_line_in_progress(offset: (f32, f32), tilt: f32) -> Vec<LineGlyphFade> {
    let pose = GlyphPose {
        offset,
        tilt,
        center: (15.0, 5.0),
    };
    vec![LineGlyphFade {
        line: 0,
        glyphs: vec![(0, 0.5)],
        moving: vec![PosedGlyph {
            glyph: 1,
            opacity: 1.0,
            pose,
        }],
    }]
}

/// 縁をまたぐ行の中身の範囲は、定位置の字だけなら切り抜きのまま、姿の付いた字の届く所だけ外へ広がる。
#[test]
fn only_a_posed_glyph_widens_the_drawn_range_of_a_cut_line() {
    let mode = WritingMode::HorizontalTb;
    let mut ecs = ecs_world();
    let world = ecs.world_mut();
    let area = TextArea {
        margin: MARGIN,
        ..TextArea::flat(IMAGE, (10.0, 12.0))
    };
    let (_, mut surface, mut exec) = region_of(world, &area);
    let (font, mut built) = setup(mode, "あいうえおかきくけこ");
    built.1.block_offset -= 4.0;
    let frame = text_frame(&built, &font, mode, 1.0);
    let mut first = |offset, tilt| {
        exec.set_line_fades(first_line_in_progress(offset, tilt));
        draw(&mut exec, &mut surface, world, &frame);
        contents(world, &surface)[0]
    };
    assert_eq!(first((0.0, 0.0), 0.0), [0, 4, 60, 10], "定位置");
    assert_eq!(first((0.0, -3.0), 0.0), [0, -4, 60, 10], "上へずれる");
    assert!(first((0.0, 0.0), 30.0)[1] < 0, "傾く");
    assert_eq!(first((0.0, 0.0), 0.0), [0, 4, 60, 10], "定位置へ戻る");
}

/// 余白つきの面の画素 `whole` から取り出した文字の領域の画素と、その外の見える画素の数。
fn text_region(whole: &[u8], area: &TextArea) -> (Vec<u8>, usize) {
    let Margin { left, top, .. } = area.margin;
    let (w, size) = (area.surface_size().0, area.region_size);
    let (rows, columns) = (top..top + size.1, left..left + size.0);
    let (mut cut, mut outside) = (Vec::new(), 0);
    for (i, px) in whole.as_chunks::<4>().0.iter().enumerate() {
        if rows.contains(&(i as u32 / w)) && columns.contains(&(i as u32 % w)) {
            cut.extend_from_slice(px);
        } else if px[3] != 0 {
            outside += 1;
        }
    }
    (cut, outside)
}

/// 余白つきの面の文字の領域は、縁をまたぐ行（落ち着いた字・薄れているだけの字・定位置の動いている字・下線）まで、余白の無い面と
/// バイトで同じで、その外には何も出ない。姿の付いた字だけが外へ出る。
#[test]
#[ignore = "real GPU"]
fn a_margined_region_matches_a_flat_one_and_shows_nothing_outside_it() {
    let model = live_diff_model_font(Some("Yu Gothic UI"), Some(24));
    let mut font = ResolvedFont::resolve(&model);
    font.looks.default.underline = true;
    let mut failed = Vec::new();
    for mode in [WritingMode::HorizontalTb, WritingMode::VerticalLr] {
        for k in [1.0, 1.25] {
            let image = match mode {
                WritingMode::HorizontalTb => (100, 66),
                _ => (66, 100),
            };
            let size = physical(image, k);
            let text = glyph_items("国いう国おか国くけ国しす");
            let mut built = build(&text, &TextRegion::resolve(&model, image, mode), mode, 24.0);
            built.1.block_offset = -9.0;
            let frame = text_frame(&built, &font, mode, k);
            // 内へずれる字は、定位置では領域の外に在る分まで見える。
            for (leaves, offset) in [
                (false, (0.0, 0.0)),
                (true, (-12.0, -12.0)),
                (false, (12.0, 12.0)),
            ] {
                let mut ecs = ecs_world();
                let world = ecs.world_mut();
                let flat = TextArea::flat(size, (10.5, 12.25));
                let area = TextArea {
                    margin: MARGIN,
                    ..flat
                };
                let mut shoot = |area: &TextArea| {
                    let (_, mut surface, mut exec) = region_of(world, area);
                    exec.set_line_fades(first_line_in_progress(offset, 0.0));
                    draw(&mut exec, &mut surface, world, &frame);
                    (surface, exec)
                };
                let (flat, wide) = (shoot(&flat), shoot(&area));
                set_frame_time(world, at_ms(50));
                render_frame(world);
                let inside = read_container(world, flat.0.owner());
                let whole = read_container(world, wide.0.owner());
                let (cut, outside) = text_region(&whole, &area);
                assert!(inside.iter().any(|b| *b != 0), "前提: 画素が在る");
                let what = format!("{mode:?} k={k} ずれ {offset:?}");
                println!("{what}: 外の画素 {outside}");
                let (wrong, _) = apart(&floats(&inside), &floats(&cut), 0.0);
                if wrong != 0 {
                    failed.push(format!("{what}: 領域の中の {wrong} 画素が違う"));
                }
                if (outside > 0) != leaves {
                    failed.push(format!("{what}: 外の画素が {outside}"));
                }
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// 送り 0 から、`steps` の 2 つの位置へ 1 回のコマで進んで、先頭の 3 行を押し出す入力。
fn pushed_by_two_steps(mode: WritingMode, size: (u32, u32), steps: [i32; 2]) -> ScrollOutFrame {
    let step = |ordinal, committed| PushStep {
        ordinal,
        at: at_ms(50),
        committed,
    };
    ScrollOutFrame {
        frame_now: at_ms(50),
        mode,
        size,
        drop_all: false,
        push: Some(PushPermit {
            first_visible_line: 3,
            before: 0,
            steps: vec![step(20, steps[0]), step(21, steps[1])],
            length: ms(300),
        }),
    }
}

/// 1 回のコマの後の段で押し出された行は、余白つきの面では置かれる位置の切り抜きで記録し直す。動いている字は描いたときの
/// 姿のままで、絵を焼き直さない。余白の無い面では記録し直さない。
#[test]
fn lines_pushed_at_a_later_step_keep_their_pose_when_they_are_cut_again() {
    let mode = WritingMode::HorizontalTb;
    let size = (60, 29);
    let (font, mut built) = setup(mode, &"あいうえおか".repeat(5));
    let flat = TextArea::flat(size, (10.0, 12.0));
    let wide = TextArea {
        margin: MARGIN,
        ..flat
    };
    for (area, third, again) in [(flat, [0, 24, 60, 34], 0), (wide, [0, 24, 60, 29], 2)] {
        let mut ecs = ecs_world();
        let world = ecs.world_mut();
        let (_, mut surface, mut exec) = region_of(world, &area);
        built.1 = VisibleWindow {
            first_visible_line: 0,
            block_offset: 0.0,
        };
        exec.set_line_fades(first_line_in_progress((0.0, -3.0), 0.0));
        draw(
            &mut exec,
            &mut surface,
            world,
            &text_frame(&built, &font, mode, 1.0),
        );
        let (first, second) = ([0, -4, 60, 10], [0, 12, 60, 22]);
        assert_eq!(contents(world, &surface), [first, second, third], "送り 0");
        let before = (exec.stats().line_records, exec.fade_bakes());

        built.1.first_visible_line = 3;
        built.1.block_offset = -36.0;
        exec.set_line_fades(first_line_in_progress((0.0, -20.0), 0.0));
        surface
            .lines_mut()
            .set_scroll_out(pushed_by_two_steps(mode, size, [-5, -36]));
        draw(
            &mut exec,
            &mut surface,
            world,
            &text_frame(&built, &font, mode, 1.0),
        );
        let whole = [0, 24, 60, 34];
        assert_eq!(
            contents(world, &surface)[..3],
            [first, second, whole],
            "{again}"
        );
        assert_eq!(
            exec.stats().line_records - before.0,
            2 + again,
            "新しい 2 行のほか"
        );
        assert_eq!(exec.fade_bakes(), before.1, "字の絵を焼き直さない");
    }
}

/// 1 回のコマの後の段で押し出された行の画素は、余白つきの面でも余白の無い面とバイトで同じで、外には何も出ない。
/// 下線は最後に描いたときに寄せた所のまま、同じコマで替わった字は描かない。
#[test]
#[ignore = "real GPU"]
fn lines_pushed_at_a_later_step_match_a_flat_region_and_stay_inside_it() {
    let model = live_diff_model_font(Some("Yu Gothic UI"), Some(24));
    let mut font = ResolvedFont::resolve(&model);
    font.looks.default.underline = true;
    let mut failed = Vec::new();
    for mode in [WritingMode::HorizontalTb, WritingMode::VerticalLr] {
        for (k, fading) in [(1.0, false), (1.0, true), (1.25, false), (1.25, true)] {
            let image = match mode {
                WritingMode::HorizontalTb => (100, 66),
                _ => (66, 100),
            };
            let size = physical(image, k);
            let region = TextRegion::resolve(&model, image, mode);
            let lay = |text: &str, first_visible_line, block_offset| {
                let mut built = build(&glyph_items(text), &region, mode, 24.0);
                built.1 = VisibleWindow {
                    first_visible_line,
                    block_offset,
                };
                built
            };
            let drawn = lay("国いう国おか国くけ国しす", 0, 0.0);
            let pushed = lay("日いう日おか日くけ日しす", 3, -200.0);
            let steps = [(-20.0 * k) as i32, (-200.0 * k) as i32];
            let mut ecs = ecs_world();
            let world = ecs.world_mut();
            let flat = TextArea::flat(size, (10.5, 12.25));
            let area = TextArea {
                margin: MARGIN,
                ..flat
            };
            let mut shoot = |area: &TextArea| {
                let (_, mut surface, mut exec) = region_of(world, area);
                if fading {
                    exec.set_line_fades(first_line_in_progress((0.0, 0.0), 0.0));
                }
                draw(
                    &mut exec,
                    &mut surface,
                    world,
                    &text_frame(&drawn, &font, mode, k),
                );
                surface
                    .lines_mut()
                    .set_scroll_out(pushed_by_two_steps(mode, size, steps));
                draw(
                    &mut exec,
                    &mut surface,
                    world,
                    &text_frame(&pushed, &font, mode, k),
                );
                assert_eq!(line_nodes(world, &surface).len(), 3, "前提: 3 行とも薄れる");
                (surface, exec)
            };
            let (flat, wide) = (shoot(&flat), shoot(&area));
            set_frame_time(world, at_ms(50));
            render_frame(world);
            let inside = read_container(world, flat.0.owner());
            let (cut, outside) = text_region(&read_container(world, wide.0.owner()), &area);
            assert!(inside.iter().any(|b| *b != 0), "前提: 画素が在る");
            let (wrong, worst) = apart(&floats(&inside), &floats(&cut), 0.0);
            let what = format!("{mode:?} k={k} 途中の字 {fading}");
            println!("{what}: 違う画素 {wrong}（{worst}）・外の画素 {outside}");
            if wrong != 0 || outside != 0 {
                failed.push(what);
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}
