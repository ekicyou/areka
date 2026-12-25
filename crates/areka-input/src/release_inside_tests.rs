//! 放した点の内外（窓と装置を作らず、配置とマスクだけで当たりを引く）。

use super::released_inside;
use crate::pointer_test_support::{drain_mouse, fake_hit, first_seat_char, world_with_wiring};
use crate::{click::on_char_pointer_released, on_char_pointer_pressed};
use areka_kanade::KanadeMsg;
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::*;
use log_capture_kit::capture;
use std::sync::mpsc::Receiver;
use wintf::ecs::pointer::{ButtonReleased, Phase, PointerState};
use wintf::ecs::widget::bitmap_source::AlphaMask;
use wintf::ecs::window::WindowInsets;
use wintf::ecs::{
    AlphaMaskResource, GlobalArrangement, HitTest, InsetsPx, PhysicalPoint, Point, Rect, SizeI,
    WindowPos,
};

const ORIGIN: (i32, i32) = (1000, -500);
const SIZE: (i32, i32) = (200, 300);
/// 4 辺とも違う幅。見せる範囲は x が −10〜230・y が −20〜340。
const MARGIN: InsetsPx = InsetsPx {
    left: 10,
    top: 20,
    right: 30,
    bottom: 40,
};

/// 立つ座標の左上と大きさから、画面の座標の配置を作る。
fn placed(at: (i32, i32), size: (u32, u32)) -> GlobalArrangement {
    let (left, top) = ((ORIGIN.0 + at.0) as f32, (ORIGIN.1 + at.1) as f32);
    GlobalArrangement {
        bounds: Rect {
            left,
            top,
            right: left + size.0 as f32,
            bottom: top + size.1 as f32,
        },
        ..Default::default()
    }
}

/// 窓の下に、立つ座標の `at` から `alpha` の濃さの絵を置く。
fn put(world: &mut World, window: Entity, at: (i32, i32), size: (u32, u32), alpha: u8) {
    let pixels = [0, 0, 0, alpha].repeat((size.0 * size.1) as usize);
    let mut mask = AlphaMaskResource::new();
    mask.set(AlphaMask::from_pbgra32(&pixels, size.0, size.1, size.0 * 4));
    world.spawn((
        placed(at, size),
        HitTest::alpha_mask(),
        mask,
        ChildOf(window),
    ));
}

/// 結線済みの World と、大きさ 200×300 のキャラ窓。
fn window_with(margin: Option<InsetsPx>) -> (World, Entity, Receiver<KanadeMsg>) {
    let (mut world, rx) = world_with_wiring(fake_hit, Box::new(|| 0));
    let window = world
        .spawn((
            first_seat_char(0),
            placed((0, 0), (SIZE.0 as u32, SIZE.1 as u32)),
            HitTest::none(),
            WindowPos {
                position: Some(Point {
                    x: ORIGIN.0,
                    y: ORIGIN.1,
                }),
                size: Some(SizeI {
                    width: SIZE.0,
                    height: SIZE.1,
                }),
                ..Default::default()
            },
        ))
        .id();
    if let Some(margin) = margin {
        world.entity_mut(window).insert(WindowInsets(margin));
    }
    (world, window, rx)
}

fn assert_inside(world: &World, window: Entity, points: &[(i64, i64)], want: bool) {
    for &(x, y) in points {
        assert_eq!(released_inside(world, window, x, y), want, "({x}, {y})");
    }
}

/// 立つ矩形の 4 隅の内側と、そのすぐ外。
const CORNERS: [(i64, i64); 4] = [(0, 0), (199, 0), (0, 299), (199, 299)];
const JUST_OUTSIDE: [(i64, i64); 4] = [(-1, 150), (100, -1), (200, 150), (100, 300)];

/// 立つ矩形の中は、絵が透明でも中。
#[test]
fn inside_the_standing_rect_needs_no_picture() {
    let (world, window, _rx) = window_with(Some(MARGIN));
    assert_inside(&world, window, &CORNERS, true);
}

/// 余白の中は、α が 0.5 以上の絵の上だけが中。絵が続いていても、見せる範囲の外は外。
#[test]
fn the_margin_counts_only_on_an_opaque_picture_and_only_inside_the_visible_range() {
    let edges = [(-10, 150), (100, -20), (229, 150), (100, 339)];
    let beyond = [(-11, 150), (100, -21), (230, 150), (100, 340)];
    for (alpha, seen) in [(0, false), (127, false), (128, true), (255, true)] {
        let (mut world, window, _rx) = window_with(Some(MARGIN));
        put(&mut world, window, (-50, -50), (300, 400), alpha);
        assert_inside(&world, window, &JUST_OUTSIDE, seen);
        assert_inside(&world, window, &edges, seen);
        assert_inside(&world, window, &beyond, false);
        assert_inside(&world, window, &CORNERS, true);
    }
}

/// 外形からはみ出した箱の上は中。箱の無い余白は外。
#[test]
fn a_box_sticking_out_of_the_outline_counts() {
    let (mut world, window, _rx) = window_with(Some(MARGIN));
    put(&mut world, window, (0, 0), (200, 300), 255);
    put(&mut world, window, (180, 100), (40, 30), 255);
    assert_inside(&world, window, &[(200, 100), (219, 129)], true);
    assert_inside(&world, window, &[(220, 110), (205, 99), (205, 130)], false);
}

/// 余白が無いか 0 なら、外へ続く絵が在っても立つ矩形だけで決まる。
#[test]
fn without_a_margin_only_the_standing_rect_decides() {
    for margin in [None, Some(InsetsPx::default())] {
        let (mut world, window, _rx) = window_with(margin);
        put(&mut world, window, (-50, -50), (300, 400), 255);
        assert_inside(&world, window, &CORNERS, true);
        assert_inside(&world, window, &JUST_OUTSIDE, false);
    }
}

/// 大きさの無い窓は中とみなし、スコープを添えて `trace!` を 1 行残す。
#[test]
fn a_window_without_size_is_inside_and_leaves_one_trace() {
    let mut world = World::new();
    let window = world.spawn(first_seat_char(1)).id();
    let (inside, events) = capture(|| released_inside(&world, window, -5, 9000));
    assert!(inside);
    let [event] = &events[..] else {
        panic!("1 行だけ: {events:?}");
    };
    assert_eq!(event.level, tracing::Level::TRACE);
    let fields = format!("{:?}", event.fields);
    assert!(fields.contains("mouse_release_no_size"), "{fields}");
    assert!(event.fields.iter().any(|(k, _)| k == "scope"), "{fields}");
}

/// 解放の受け手は、はみ出した絵の上ならクリックを送り、余白の透明な所なら送らない。
#[test]
fn the_release_handler_clicks_on_the_overflowing_picture_only() {
    let (mut world, window, rx) = window_with(Some(MARGIN));
    put(&mut world, window, (50, -20), (40, 20), 255);
    let mut click = |x, y| {
        let down = PointerState {
            left_down: true,
            ..Default::default()
        };
        on_char_pointer_pressed(&mut world, window, window, &Phase::Bubble(down));
        let up = PointerState {
            client_point: PhysicalPoint::new(x, y),
            released: ButtonReleased {
                left: true,
                ..Default::default()
            },
            ..Default::default()
        };
        on_char_pointer_released(&mut world, window, window, &Phase::Bubble(up));
        drain_mouse(&rx).len()
    };
    assert_eq!(click(60, -5), 1);
    assert_eq!(click(120, -5), 0);
}
