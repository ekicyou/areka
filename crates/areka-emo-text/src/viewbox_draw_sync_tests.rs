//! 文字の区画の 1 フレーム（行の範囲と集まり → 鍵の変わった行だけ記録 → 送りの節と行の節の同期）の檻。

use crate::bindings::IDWriteFactory2;
use bevy_ecs::hierarchy::{ChildOf, Children};
use bevy_ecs::name::Name;
use bevy_ecs::prelude::{Entity, World};
use dola::time::testing::at_ms;
use wintf::ecs::{Arrangement, GraphicsCore, HitTest, Visual, VisualDrawContent, Window};

use super::ViewboxExecutor;
use super::test_support::{build, glyph_items, layout_frame, live_diff_model_font};
use crate::actor::test_support::{
    damage_row, ecs_world, physical, read_container, render_frame, set_frame_time,
};
use crate::actor::{TextArea, TextSlotBinding};
use crate::canvas::ContentCanvas;
use crate::draw::{DWriteMetrics, ResolvedFont};
use crate::layout::{VisibleWindow, WrapPlan};
use crate::look::StyleTable;
use crate::region::{ScaleContract, TextRegion};
use crate::state::TextLayerConfig;
use crate::surface::TextSurface;
use crate::viewbox::block_axis_vector;
use crate::writing::WritingMode;

const IMAGE: (u32, u32) = (60, 100);

/// 窓の子の差し込み口に区画を付け、その世界の装置で実行部を作る。
fn region(world: &mut World, size: (u32, u32)) -> (Entity, TextSurface, ViewboxExecutor) {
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
    let surface =
        TextSurface::attach(world, &binding, &TextArea::flat(size, (0.0, 0.0))).expect("付ける");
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
