//! 描く前に答える窓の大きさが、後で届く大きさと 1 px も違わないことの檻（GPU）。

use tracing::Level;

use super::test_support::{
    build_target_assets, hide_ok, make_world_with_gpu, set_window_dpi, show_ok,
    spawn_window_with_dpi,
};
use super::*;
use crate::scale::DisplayZoom;
use log_capture_kit::capture;

const T: TargetId = TargetId(0);
const FACE: u32 = 1000;
const NATIVE: (u32, u32) = (27, 13);

/// （窓の DPI, 表示倍率, タグの倍率, 答える大きさ）。
type Case = (u16, u16, (f64, f64), (u32, u32));

/// 端数の丸めと、合計の上限で下がる倍率を含む。
const CASES: [Case; 5] = [
    (144, 100, (100.0, 100.0), (41, 20)),
    (112, 100, (100.0, 100.0), (32, 15)),
    (144, 200, (100.0, 100.0), (81, 39)),
    (96, 150, (-200.0, 50.0), (81, 10)),
    (192, 100, (300.0, 100.0), (108, 26)),
];

fn shown() -> (World, EmoPresenter, Entity) {
    let mut world = make_world_with_gpu();
    let mut presenter = EmoPresenter::new();
    let window = spawn_window_with_dpi(&mut world, 96);
    let (emo_world, atlas, _) = build_target_assets(NATIVE.0, NATIVE.1, 0x71);
    presenter.attach_target(T, window, emo_world, atlas, 96);
    show_ok(&mut presenter, &mut world, T, FACE);
    presenter.take_pending_resize(T);
    presenter.take_scale_changes();
    (world, presenter, window)
}

fn change_scale(world: &mut World, presenter: &mut EmoPresenter, window: Entity, case: Case) {
    let (dpi, zoom, (x, y), _) = case;
    set_window_dpi(world, window, dpi);
    presenter.set_target_zoom(T, DisplayZoom::new(zoom).unwrap());
    presenter.set_target_tag_scale(T, TagScale::from_percent(x, y).unwrap());
}

#[test]
fn hidden_answer_equals_the_size_delivered_by_the_hidden_resize_and_by_the_show() {
    for case in CASES {
        for resize_first in [true, false] {
            let at = format!("{case:?} resize_first={resize_first}");
            let (mut world, mut presenter, window) = shown();
            hide_ok(&mut presenter, &mut world, T);
            change_scale(&mut world, &mut presenter, window, case);

            let answer = presenter.drawn_extent(&world, T);

            assert_eq!(answer, Some(case.3), "{at}");
            if resize_first {
                assert_eq!(presenter.resize_hidden(&world, T), answer, "{at}");
                show_ok(&mut presenter, &mut world, T, FACE);
            } else {
                show_ok(&mut presenter, &mut world, T, FACE);
                assert_eq!(presenter.take_pending_resize(T), answer, "{at}");
            }
            assert_eq!(presenter.target_physical_size(T), answer, "{at}");
        }
    }
}

#[test]
fn visible_answer_equals_the_size_delivered_by_the_redraw() {
    for case in CASES {
        let (mut world, mut presenter, window) = shown();
        change_scale(&mut world, &mut presenter, window, case);

        let answer = presenter.drawn_extent(&world, T);

        assert_eq!(answer, Some(case.3), "{case:?}");
        assert_eq!(presenter.refresh_scale(&mut world, T), answer, "{case:?}");
    }
}

#[test]
fn asking_keeps_the_drawn_state() {
    let (mut world, mut presenter, window) = shown();
    hide_ok(&mut presenter, &mut world, T);
    change_scale(&mut world, &mut presenter, window, CASES[4]);

    assert_eq!(presenter.drawn_extent(&world, T), Some(CASES[4].3));

    assert_eq!(presenter.target_visible(T), Some(false));
    assert_eq!(presenter.target_physical_size(T), Some(NATIVE));
    assert_eq!(presenter.applied_ratio(T), Some(ScaleRatio::ONE));
    assert_eq!(presenter.tag_scale_capped(T), None);
    assert_eq!(presenter.take_pending_resize(T), None);
    assert!(presenter.take_scale_changes().is_empty());
}

#[test]
fn missing_native_extent_or_target_answers_none_with_a_debug_record() {
    let mut world = World::new();
    let mut presenter = EmoPresenter::new();
    let window = spawn_window_with_dpi(&mut world, 144);
    let (emo_world, atlas, _) = build_target_assets(NATIVE.0, NATIVE.1, 0x71);
    presenter.attach_target(T, window, emo_world, atlas, 96);

    for (target, wants_window) in [(T, true), (TargetId(9), false)] {
        let (answer, events) = capture(|| presenter.drawn_extent(&world, target));

        assert_eq!(answer, None);
        let records: Vec<_> = events
            .iter()
            .filter(|e| e.message().contains("drawn_extent"))
            .collect();
        assert_eq!(records.len(), 1, "{target:?}: {events:?}");
        assert_eq!(records[0].level, Level::DEBUG);
        assert_eq!(
            records[0].field("target"),
            Some(format!("{target:?}").as_str())
        );
        assert_eq!(
            records[0].field("window"),
            wants_window.then(|| format!("{window:?}")).as_deref()
        );
    }
}
