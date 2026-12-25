//! 画面の外の書き出しが、外形の大きさと原点のまま、余白のある画面の内側と揃うこと（窓は出さない・GPU）。

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use areka_emo_compose::{ComposedSurface, Look};
use bevy_ecs::prelude::On;

use super::super::ShownPictureChanged;
use super::super::test_support::{hide_ok, set_window_dpi};
use super::warp_tests::{
    H, Image, MARGIN, NONE, SIDES, Stage, T, TARGETS, W, assert_near, assert_picture, values,
};
use super::*;

const OUTLINE: (u32, u32) = (0, 0);
const INSIDE: (u32, u32) = (MARGIN.left, MARGIN.top);
/// 外形の内側だけを消す絵の、消したときと消さないときの画素。
const ERASED: [u8; 4] = [0; 4];
const GROUND: [u8; 4] = [10, 160, 30, 255];

fn image(c: &ComposedSurface) -> Image {
    Image {
        w: c.width(),
        h: c.height(),
        bytes: c.bytes().to_vec(),
    }
}

fn dump(stage: &Stage) -> Image {
    let drawn = stage.presenter.compose_last_shown(T).expect("表示済み");
    let got = image(&drawn.expect("描ける"));
    assert_eq!((got.w, got.h), (W, H), "書き出しの大きさ");
    got
}

/// 控えの絵の有無と絵。
fn kept(stage: &Stage) -> Option<Image> {
    stage
        .presenter
        .last_shown(T)
        .expect("表示済み")
        .1
        .map(image)
}

fn shifted(x: f32, y: f32) -> Look {
    Look {
        translate: (x, y),
        ..Look::default()
    }
}

/// 面 2 の「下の絵を消す」絵をずらし、書き出しも画面も `want` になること。
fn assert_both(stage: &mut Stage, what: &str, (x, y): (f32, f32), want: [u8; 4]) {
    stage.look(T, 2, TARGETS[0].1, shifted(x, y));
    assert_eq!(dump(stage).at(0, 0), want, "{what} ({x}, {y})");
    let screen = stage.read(T);
    let center = screen.at(screen.w / 2, screen.h / 2);
    assert_eq!(center, want, "{what} ({x}, {y}): 画面");
}

#[test]
fn the_dump_is_the_inside_of_the_screen_with_and_without_a_margin() {
    let mut stage = Stage::new();
    stage.show(T, 0);
    for (target, steps) in TARGETS {
        for (side, translate, _) in SIDES {
            for (value, _, look) in values(steps, translate) {
                stage.look(T, 0, steps, look);
                for (m, at) in [(MARGIN, INSIDE), (NONE, OUTLINE)] {
                    stage.give(m);
                    let what = format!("{target} {value} {side} {m:?}");
                    assert_near(&what, &stage.read(T), at, &dump(&stage), 0, |_, _| 0);
                }
            }
        }
    }
}

#[test]
fn the_dump_erases_only_while_the_erasing_picture_is_within_the_margin() {
    let mut stage = Stage::new();
    stage.show(T, 2);
    // 8×6 の絵（外形の (4, 3)）が、余白の中に 1 画素だけ残るずれと、全部出るずれ。
    for ((x, y), (dx, dy)) in [
        ((-16.0, 0.0), (-1.0, 0.0)),
        ((0.0, -12.0), (0.0, -1.0)),
        ((17.0, 0.0), (1.0, 0.0)),
        ((0.0, 11.0), (0.0, 1.0)),
    ] {
        for (look, m, want) in [
            (shifted(x, y), MARGIN, ERASED),
            (shifted(x + dx, y + dy), MARGIN, GROUND),
            (shifted(x, y), NONE, GROUND),
        ] {
            stage.look(T, 2, TARGETS[0].1, look);
            stage.give(m);
            let (what, got) = (format!("{look:?} {m:?}"), dump(&stage));
            assert_eq!(got.at(0, 0), want, "{what}");
            let at = (m.left, m.top);
            assert_near(&what, &stage.read(T), at, &got, 0, |_, _| 0);
        }
    }
}

#[test]
fn the_kept_picture_is_not_answered_while_a_margin_is_in_use() {
    let mut stage = Stage::new();
    // 消す絵が、外形の左の外で余白の中に在る。
    stage.show(T, 5);
    let bare = kept(&stage).expect("余白 0 では控えを答える");
    assert_eq!(bare.at(0, 0), GROUND);
    assert_picture("余白 0", &dump(&stage), &bare, 0);

    stage.give(MARGIN);
    assert!(kept(&stage).is_none(), "余白を鍵に持たない控え");
    let wide = dump(&stage);
    assert_eq!(wide.at(0, 0), ERASED);
    assert_near("画面", &stage.read(T), INSIDE, &wide, 0, |_, _| 0);

    stage.give(NONE);
    assert_picture("0 へ戻す", &kept(&stage).expect("控え"), &bare, 0);
    assert_picture("0 へ戻す", &dump(&stage), &bare, 0);
}

#[test]
fn the_dump_uses_the_margin_after_the_limit() {
    let mut stage = Stage::new();
    stage.show(T, 2);
    let asked = OverflowMargin { left: 100, ..NONE };
    let used = stage
        .presenter
        .set_target_overflow(&mut stage.world, T, asked);
    assert_eq!(used.unwrap(), OverflowMargin { left: W, ..NONE });
    for (x, want) in [(-27.0, ERASED), (-28.0, GROUND)] {
        stage.look(T, 2, TARGETS[0].1, shifted(x, 0.0));
        let got = dump(&stage);
        assert_eq!(got.at(0, 0), want, "{x}");
        assert_near("画面", &stage.read(T), (W, 0), &got, 0, |_, _| 0);
    }
}

#[test]
fn the_dump_takes_the_margin_in_the_direction_of_the_picture_when_mirrored_or_scaled() {
    let mut stage = Stage::new();
    for (dpi, percent) in [(96, -100.0), (192, 100.0), (192, -100.0)] {
        set_window_dpi(&mut stage.world, stage.windows[0], dpi);
        let tag = TagScale::from_percent(percent, 100.0).unwrap();
        stage.presenter.set_target_tag_scale(T, tag);
        stage.show(T, 2);
        stage.give(MARGIN);
        // 左右の余白は 5 と 6。入れ替えると左の外の答えが変わる。
        for (x, want) in [
            (-16.0, ERASED),
            (-17.0, GROUND),
            (17.0, ERASED),
            (18.0, GROUND),
        ] {
            assert_both(&mut stage, &format!("{dpi} {percent}"), (x, 0.0), want);
        }
    }
}

#[test]
fn the_dump_takes_the_margin_after_rounding_to_the_screen_pixels() {
    const ONE: OverflowMargin = OverflowMargin {
        left: 1,
        top: 1,
        right: 1,
        bottom: 1,
    };
    let mut stage = Stage::new();
    // 端の 2 点は、余白の中に残る最後のずれと、全部出る最初のずれ（左・上・右・下）。
    for (dpi, percent, m, x_edges, y_edges) in [
        (
            120,
            100.0,
            MARGIN,
            [-16.0, -17.0, 18.0, 19.0],
            [-12.0, -13.0, 12.0, 13.0],
        ),
        (
            120,
            -100.0,
            MARGIN,
            [-16.0, -17.0, 18.0, 19.0],
            [-12.0, -13.0, 12.0, 13.0],
        ),
        (
            144,
            100.0,
            MARGIN,
            [-17.0, -18.0, 17.0, 18.0],
            [-12.0, -13.0, 12.0, 13.0],
        ),
        (
            144,
            100.0,
            ONE,
            [-13.0, -14.0, 13.0, 14.0],
            [-10.0, -11.0, 10.0, 11.0],
        ),
        // 1 × 1.25 は 1 画素へ切り捨てられ、原寸では 0.8 しか見せない。
        (
            120,
            100.0,
            ONE,
            [-12.75, -12.875, 12.75, 12.875],
            [-9.75, -9.875, 9.75, 9.875],
        ),
    ] {
        set_window_dpi(&mut stage.world, stage.windows[0], dpi);
        let tag = TagScale::from_percent(percent, 100.0).unwrap();
        stage.presenter.set_target_tag_scale(T, tag);
        stage.show(T, 2);
        stage.give(m);
        let what = format!("{dpi} {percent} {m:?}");
        for (i, want) in [ERASED, GROUND, ERASED, GROUND].into_iter().enumerate() {
            assert_both(&mut stage, &what, (x_edges[i], 0.0), want);
            assert_both(&mut stage, &what, (0.0, y_edges[i]), want);
        }
    }
}

#[test]
fn an_erasing_picture_exactly_on_the_edge_gives_the_same_answer_as_the_screen() {
    let mut stage = Stage::new();
    for dpi in [106, 120, 144, 168] {
        set_window_dpi(&mut stage.world, stage.windows[0], dpi);
        stage.show(T, 2);
        stage.give(MARGIN);
        let scale = f32::from(dpi) / 96.0;
        let native = |side: u32| (side as f32 * scale).round() / scale;
        for (x, y) in [
            (-12.0 - native(MARGIN.left), 0.0),
            (12.0 + native(MARGIN.right), 0.0),
            (0.0, -9.0 - native(MARGIN.top)),
            (0.0, 9.0 + native(MARGIN.bottom)),
        ] {
            for shift in [
                (x, y),
                (x.next_up(), y.next_up()),
                (x.next_down(), y.next_down()),
            ] {
                stage.look(T, 2, TARGETS[0].1, shifted(shift.0, shift.1));
                let screen = stage.read(T);
                let want = screen.at(screen.w / 2, screen.h / 2);
                assert_eq!(dump(&stage).at(0, 0), want, "{dpi} {shift:?}");
            }
        }
    }
}

#[test]
fn the_dump_of_a_hidden_target_keeps_the_scale_last_drawn() {
    let mut stage = Stage::new();
    stage.show(T, 2);
    stage.give(MARGIN);
    // 100% では余白の外、125% では余白の中。
    stage.look(T, 2, TARGETS[0].1, shifted(18.0, 0.0));
    hide_ok(&mut stage.presenter, &mut stage.world, T);
    set_window_dpi(&mut stage.world, stage.windows[0], 120);
    let resized = stage.presenter.resize_hidden(&stage.world, T);
    assert_eq!(resized, Some((20, 15)));
    assert_eq!(dump(&stage).at(0, 0), GROUND);
    stage.show(T, 2);
    assert_eq!(dump(&stage).at(0, 0), ERASED);
}

#[test]
fn a_picture_kept_while_a_margin_is_in_use_does_not_carry_the_margin() {
    let mut stage = Stage::new();
    stage.show(T, 5);
    stage.give(MARGIN);
    stage.presenter.read_back(T).expect("控えを作る");
    stage.give(NONE);
    assert_eq!(kept(&stage).expect("控え").at(0, 0), GROUND);
}

#[test]
fn the_other_pictures_and_the_notices_do_not_change_with_the_margin() {
    let mut stage = Stage::new();
    stage.show(T, 5);
    let pictures = |stage: &Stage| {
        let p = &stage.presenter;
        [
            p.compose_last_shown_within(T, (8, 8)),
            p.compose_last_shown_within(T, (W, H)),
            p.compose_alone(T, 5),
        ]
        .map(|drawn| image(&drawn.expect("装着済み").expect("描ける")))
    };
    let before = pictures(&stage);
    assert_eq!((before[0].w, before[0].h), (8, 6));
    assert_eq!(before[0].at(0, 0), GROUND);

    let notices = Arc::new(AtomicUsize::new(0));
    let seen = notices.clone();
    stage.world.add_observer(move |_: On<ShownPictureChanged>| {
        seen.fetch_add(1, Ordering::Relaxed);
    });
    for m in [MARGIN, OverflowMargin { left: 9, ..NONE }, NONE] {
        stage.give(m);
        stage.read(T);
        assert!(pictures(&stage) == before, "{m:?}");
    }
    assert_eq!(notices.load(Ordering::Relaxed), 0);
    stage.show(T, 0);
    assert_eq!(
        notices.load(Ordering::Relaxed),
        1,
        "較正: 面の替わりは知らせる"
    );
}
