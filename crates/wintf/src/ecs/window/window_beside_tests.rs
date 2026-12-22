//! 相手の窓の隣に置く判断の全分岐（実の窓は使わない）。

use super::BesideMove::{After, Band, Keep};
use super::BesideSide::{Back, Front};
use super::StackKind::{Ignored, OtherApp, Own, Target};
use super::*;

fn h(raw: usize) -> HWND {
    raw as HWND
}

/// 最前面の窓の列と、最前面でない窓の列（どちらも手前から奥）。番号は手前から 1, 2, 3…。
fn stack(topmost: &[StackKind], normal: &[StackKind]) -> Vec<Stacked> {
    let topmost = topmost.iter().map(|&kind| (kind, true));
    let normal = normal.iter().map(|&kind| (kind, false));
    topmost
        .chain(normal)
        .enumerate()
        .map(|(i, (kind, topmost))| Stacked {
            hwnd: h(i + 1),
            kind,
            topmost,
        })
        .collect()
}

#[test]
fn without_target_only_leftover_topmost_is_undone() {
    let leftover = stack(&[OtherApp, Own], &[Own, OtherApp]);
    assert_eq!(decide_beside(&leftover, None, false), Band(BandOp::Leave));
    assert_eq!(decide_beside(&leftover, None, true), Keep);

    let plain = stack(&[OtherApp], &[OtherApp, Own]);
    assert_eq!(decide_beside(&plain, None, false), Keep);
    assert_eq!(decide_beside(&plain, None, true), Keep);
}

#[test]
fn target_missing_from_stack_is_the_same_as_no_target() {
    for side in [Front, Back] {
        let leftover = stack(&[Own], &[OtherApp]);
        assert_eq!(
            decide_beside(&leftover, Some(side), false),
            Band(BandOp::Leave)
        );
        assert_eq!(decide_beside(&leftover, Some(side), true), Keep);
        let plain = stack(&[], &[OtherApp, Own]);
        assert_eq!(decide_beside(&plain, Some(side), false), Keep);
    }
}

#[test]
fn stay_on_top_is_kept_beside_a_normal_target() {
    for side in [Front, Back] {
        for windows in [
            stack(&[Own], &[OtherApp, Target]),
            stack(&[], &[Target, OtherApp, Own]),
        ] {
            assert_eq!(decide_beside(&windows, Some(side), true), Keep);
        }
    }
}

#[test]
fn front_of_normal_target_undoes_leftover_topmost() {
    let all = stack(&[Own, Own], &[OtherApp, Target]);
    assert_eq!(decide_beside(&all, Some(Front), false), Band(BandOp::Leave));
    let split = stack(&[Own], &[OtherApp, Target, Own]);
    assert_eq!(
        decide_beside(&split, Some(Front), false),
        Band(BandOp::Leave)
    );
}

#[test]
fn front_keeps_windows_already_before_the_target() {
    for windows in [
        stack(&[], &[Own, Own, Target]),
        stack(&[], &[Own, OtherApp, Own, OtherApp, Target]),
        stack(&[Own, OtherApp, Own, Target], &[OtherApp]),
    ] {
        assert_eq!(decide_beside(&windows, Some(Front), false), Keep);
    }
    let topmost = stack(&[Own, OtherApp, Target], &[]);
    assert_eq!(decide_beside(&topmost, Some(Front), true), Keep);
}

#[test]
fn front_goes_right_after_the_window_before_a_normal_target() {
    let all_behind = stack(&[OtherApp], &[OtherApp, OtherApp, Target, Own, Own]);
    assert_eq!(decide_beside(&all_behind, Some(Front), false), After(h(3)));
    let one_behind = stack(&[], &[OtherApp, Own, Target, OtherApp, Own]);
    assert_eq!(decide_beside(&one_behind, Some(Front), false), After(h(1)));
    let invisible_before = stack(&[], &[OtherApp, Ignored, Target, Own]);
    assert_eq!(
        decide_beside(&invisible_before, Some(Front), false),
        After(h(2))
    );
}

#[test]
fn front_raises_when_no_normal_window_is_before_a_normal_target() {
    for windows in [
        stack(&[OtherApp], &[Target, Own]),
        stack(&[Ignored], &[Own, Target, Own]),
        stack(&[], &[Target, Own]),
        stack(&[], &[Own, Target, Own]),
    ] {
        assert_eq!(
            decide_beside(&windows, Some(Front), false),
            Band(BandOp::Raise)
        );
    }
}

#[test]
fn front_of_topmost_target_enters_the_topmost_windows() {
    for stay_on_top in [false, true] {
        let after = stack(&[OtherApp, Own, Target, Own], &[OtherApp, Own]);
        assert_eq!(decide_beside(&after, Some(Front), stay_on_top), After(h(1)));
        for alone in [
            stack(&[Target], &[OtherApp, Own]),
            stack(&[Own, Target], &[Own]),
        ] {
            assert_eq!(
                decide_beside(&alone, Some(Front), stay_on_top),
                Band(BandOp::Enter)
            );
        }
    }
}

#[test]
fn back_keeps_windows_right_behind_the_target() {
    for windows in [
        stack(&[], &[OtherApp, Target, Own, Own, OtherApp]),
        stack(&[], &[Target, Ignored, Own, Ignored, Own, OtherApp]),
        stack(&[OtherApp, Target, Own, Ignored, Own], &[OtherApp]),
    ] {
        assert_eq!(decide_beside(&windows, Some(Back), false), Keep);
    }
    let topmost = stack(&[Target, Own], &[OtherApp]);
    assert_eq!(decide_beside(&topmost, Some(Back), true), Keep);
}

#[test]
fn back_returns_right_behind_the_target() {
    for windows in [
        stack(&[OtherApp], &[Target, OtherApp, Own]),
        stack(&[OtherApp], &[Target, Own, OtherApp, Own]),
        stack(&[OtherApp], &[Target, Ignored, OtherApp, Own]),
        stack(&[OtherApp, Target], &[OtherApp, Own]),
    ] {
        let target = windows.iter().find(|w| w.kind == Target).unwrap().hwnd;
        assert_eq!(decide_beside(&windows, Some(Back), false), After(target));
    }
    for windows in [
        stack(&[], &[Own, Target, OtherApp]),
        stack(&[], &[Own, Target, Own]),
        stack(&[Own], &[Target, OtherApp]),
    ] {
        assert_eq!(decide_beside(&windows, Some(Back), false), After(h(2)));
    }
    let topmost = stack(&[Own, Target], &[OtherApp]);
    assert_eq!(decide_beside(&topmost, Some(Back), true), After(h(2)));
}

#[test]
fn back_of_topmost_target_brings_every_window_into_the_topmost_windows() {
    for stay_on_top in [false, true] {
        for windows in [
            stack(&[OtherApp, Target], &[Own, Own, OtherApp]),
            stack(&[OtherApp, Target, Own], &[Own, OtherApp]),
        ] {
            assert_eq!(
                decide_beside(&windows, Some(Back), stay_on_top),
                After(h(2))
            );
        }
        let settled = stack(&[OtherApp, Target, Own, Own], &[OtherApp]);
        assert_eq!(decide_beside(&settled, Some(Back), stay_on_top), Keep);
    }
}

// ============================================================================
// 偽の OS での書き込み
// ============================================================================

use log_capture_kit::CapturedEvent;
use tracing::Level;

use crate::bindings::{SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE};
use crate::ecs::window::window_band::tests::double::{Script, with_script};
use crate::win_style::SetWindowPosFlags;

const FLAGS: SetWindowPosFlags =
    SetWindowPosFlags((SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER) as u32);
const TOPMOST: isize = -1;
const NOTOPMOST: isize = -2;

/// 自分の窓 2 枚（初めの並びは A が手前）。
const A: isize = 0x10;
const B: isize = 0x20;
const TARGET: isize = 0x50;
/// 見えるほかのアプリの窓。
const P: isize = 0x60;
const Q: isize = 0x70;

/// 最前面の窓の列と、最前面でない窓の列（手前から奥）の画面。
fn screen(topmost: &[isize], normal: &[isize]) -> Script {
    Script {
        z: [topmost, normal].concat(),
        in_band: topmost
            .iter()
            .map(|&w| (w, true))
            .chain(normal.iter().map(|&w| (w, false)))
            .collect(),
        other_apps: [P, Q].into(),
        ..Script::default()
    }
}

/// 自分の窓を並びと逆の順に渡して 1 回直し、結果の記録まで済ませる。
fn put(
    side: Option<BesideSide>,
    stay_on_top: bool,
    script: Script,
) -> (BesideOutcome, Vec<CapturedEvent>, Script) {
    let mut world = World::new();
    let windows = [B, A]
        .map(|raw| {
            let entity = world.spawn(WindowHandle::new(h(raw as usize))).id();
            if stay_on_top {
                world.entity_mut(entity).insert(StayOnTop);
            }
            entity
        })
        .to_vec();
    let beside = Beside {
        windows,
        target: side.map(|side| (WindowId(TARGET), side)),
    };
    let ((outcome, events), used) = with_script(script, || {
        log_capture_kit::capture(|| {
            let outcome = put_beside(&world, ZOrderChainKey(7), &beside);
            outcome.warn(ZOrderChainKey(7), &beside);
            outcome
        })
    });
    // どの場合も、書くのは自分の窓だけで、位置・大きさ・入力先を変えない。
    for &(window, _, flags) in &used.writes {
        assert!([A, B].contains(&window), "{:?}", used.writes);
        assert_eq!(flags, FLAGS);
    }
    (outcome, events, used)
}

fn writes(used: &Script) -> Vec<(isize, isize)> {
    used.writes.iter().map(|w| (w.0, w.1)).collect()
}

fn lines<'a>(events: &'a [CapturedEvent], level: Level, event: &str) -> Vec<&'a CapturedEvent> {
    events
        .iter()
        .filter(|e| e.level == level && e.field_str("event") == Some(event))
        .collect()
}

/// `window_beside_applied` の書き方と窓の数、`_failed` の行数、`_unsettled` の行数。
fn log(events: &[CapturedEvent]) -> (Vec<(String, String)>, usize, usize) {
    let applied = lines(events, Level::DEBUG, "window_beside_applied")
        .iter()
        .map(|e| {
            let field = |name| e.field(name).unwrap().to_owned();
            (field("how"), field("count"))
        })
        .collect();
    (
        applied,
        lines(events, Level::WARN, "window_beside_failed").len(),
        lines(events, Level::WARN, "window_beside_unsettled").len(),
    )
}

fn how(how: BesideMove, count: usize) -> (String, String) {
    (format!("{how:?}"), count.to_string())
}

#[test]
fn front_writes_from_back_to_front_right_after_the_window_before_the_target() {
    let (outcome, events, used) = put(Some(Front), false, screen(&[], &[P, TARGET, Q, A, B]));
    assert_eq!(writes(&used), [(B, P), (A, P)]);
    assert_eq!(used.z, [P, A, B, TARGET, Q]);
    assert!(outcome.refused.is_none() && outcome.unsettled.is_none());
    assert_eq!(log(&events), (vec![how(After(h(P as usize)), 2)], 0, 0));
    let line = lines(&events, Level::DEBUG, "window_beside_applied")[0];
    assert_eq!(line.field("key"), Some("7"));
    assert_eq!(line.field("side"), Some("Some(Front)"));
    assert_eq!(line.field_str("hwnd"), Some("0x50"));
}

#[test]
fn back_writes_from_back_to_front_right_after_the_target() {
    let (outcome, events, used) = put(Some(Back), false, screen(&[], &[A, TARGET, P, B]));
    assert_eq!(writes(&used), [(B, TARGET), (A, TARGET)]);
    assert_eq!(used.z, [TARGET, A, B, P]);
    assert!(outcome.unsettled.is_none());
    assert_eq!(
        log(&events),
        (vec![how(After(h(TARGET as usize)), 2)], 0, 0)
    );
}

#[test]
fn nothing_is_written_when_the_order_is_already_right() {
    for (side, stay_on_top, script) in [
        (Some(Front), false, screen(&[], &[A, P, B, TARGET])),
        (Some(Back), false, screen(&[], &[TARGET, 0x99, A, B, P])),
        (Some(Back), true, screen(&[A, B], &[TARGET])),
        (None, false, screen(&[P], &[A, B])),
    ] {
        let (outcome, events, used) = put(side, stay_on_top, script);
        assert!(used.writes.is_empty(), "{:?}", used.writes);
        assert!(outcome.refused.is_none() && outcome.unsettled.is_none());
        assert_eq!(log(&events), (vec![], 0, 0));
    }
}

#[test]
fn a_topmost_target_takes_the_windows_into_the_topmost_windows() {
    let (outcome, events, used) = put(Some(Front), false, screen(&[TARGET], &[A, B]));
    assert_eq!(writes(&used), [(B, TOPMOST), (A, TOPMOST)]);
    assert_eq!(used.z, [A, B, TARGET]);
    assert!(outcome.unsettled.is_none());
    assert_eq!(log(&events), (vec![how(Band(BandOp::Enter), 2)], 0, 0));

    let (outcome, _, used) = put(Some(Back), false, screen(&[TARGET, Q], &[P, A, B]));
    assert_eq!(writes(&used), [(B, TARGET), (A, TARGET)]);
    assert_eq!(used.z, [TARGET, A, B, Q, P]);
    assert!(used.in_band[&A] && used.in_band[&B]);
    assert!(outcome.unsettled.is_none());
}

#[test]
fn leftover_topmost_windows_return_even_when_the_target_is_gone() {
    for side in [None, Some(Front), Some(Back)] {
        let (outcome, events, used) = put(side, false, screen(&[A, B, Q], &[P]));
        assert_eq!(writes(&used), [(B, NOTOPMOST), (A, NOTOPMOST)]);
        assert_eq!(used.z, [Q, A, B, P]);
        assert!(outcome.unsettled.is_none());
        assert_eq!(log(&events), (vec![how(Band(BandOp::Leave), 2)], 0, 0));
    }
    let (_, _, used) = put(None, true, screen(&[A, B, Q], &[P]));
    assert!(used.writes.is_empty());
}

/// 帯を出るだけでは相手の奥に居た窓が残るので、測り直した答えをもう 1 回だけ書く。
#[test]
fn a_return_from_topmost_is_followed_by_one_more_write() {
    let (outcome, events, used) = put(Some(Front), false, screen(&[A], &[P, TARGET, B]));
    let p = P as usize;
    assert_eq!(
        writes(&used),
        [(B, NOTOPMOST), (A, NOTOPMOST), (B, P), (A, P)]
    );
    assert_eq!(used.z, [P, A, B, TARGET]);
    assert!(outcome.unsettled.is_none());
    assert_eq!(
        log(&events),
        (vec![how(Band(BandOp::Leave), 2), how(After(h(p)), 2)], 0, 0)
    );
}

#[test]
fn a_refused_front_switches_every_window_to_the_band_on_the_spot() {
    let script = Script {
        refuses_neighbours: [P].into(),
        ..screen(&[], &[P, TARGET, A, B])
    };
    let (outcome, events, used) = put(Some(Front), false, script);
    assert_eq!(
        writes(&used),
        [
            (B, P),
            (B, TOPMOST),
            (A, TOPMOST),
            (B, NOTOPMOST),
            (A, NOTOPMOST)
        ]
    );
    assert_eq!(used.z, [A, B, P, TARGET]);
    assert!(outcome.refused.is_some() && outcome.unsettled.is_none());
    assert_eq!(log(&events), (vec![how(Band(BandOp::Raise), 2)], 1, 0));
    let line = lines(&events, Level::WARN, "window_beside_failed")[0];
    assert_eq!(line.field_str("after"), Some("0x60"));
    assert_eq!(line.field_str("code"), Some("0x80070578"));

    let script = Script {
        refuses_neighbours: [P].into(),
        ..screen(&[P, TARGET], &[A, B])
    };
    let (outcome, events, used) = put(Some(Front), false, script);
    assert_eq!(writes(&used), [(B, P), (B, TOPMOST), (A, TOPMOST)]);
    assert!(outcome.unsettled.is_none());
    assert_eq!(log(&events), (vec![how(Band(BandOp::Enter), 2)], 1, 0));
}

/// 1 枚目だけが移って並びが入れ替わった後でも、初めの並びで帯の書き方に替える。
#[test]
fn front_keeps_the_original_inner_order_when_the_insert_position_vanishes_midway() {
    let script = Script {
        vanishes: Some((1, P)),
        ..screen(&[], &[P, TARGET, A, B])
    };
    let (outcome, _, used) = put(Some(Front), false, script);
    assert_eq!(writes(&used)[..3], [(B, P), (A, P), (B, TOPMOST)]);
    assert_eq!(used.z, [A, B, TARGET]);
    assert!(outcome.refused.is_some() && outcome.unsettled.is_none());
}

#[test]
fn back_keeps_the_inner_order_when_the_target_vanishes_midway() {
    let script = Script {
        vanishes: Some((1, TARGET)),
        ..screen(&[], &[TARGET, P, A, B])
    };
    let (outcome, events, used) = put(Some(Back), false, script);
    assert_eq!(writes(&used), [(B, TARGET), (A, TARGET), (B, A)]);
    assert_eq!(used.z, [P, A, B]);
    assert!(outcome.refused.is_some());
    assert_eq!(log(&events), (vec![], 1, 0));
}

#[test]
fn a_refused_back_changes_nothing_and_stays_unsettled() {
    for script in [
        screen(&[], &[A, B, TARGET]),
        screen(&[A, B, TARGET], &[P]),
        screen(&[TARGET], &[P, A, B]),
    ] {
        let z = script.z.clone();
        let script = Script {
            refuses_neighbours: [TARGET].into(),
            ..script
        };
        let (outcome, events, used) = put(Some(Back), false, script);
        assert_eq!(writes(&used), [(B, TARGET)]);
        assert_eq!(used.z, z);
        assert!(outcome.refused.is_some());
        assert_eq!(outcome.unsettled, Some(After(h(TARGET as usize))));
        assert_eq!(log(&events), (vec![], 1, 0));
    }
}

#[test]
fn a_refused_back_still_returns_leftover_topmost_windows_once() {
    let script = Script {
        refuses_neighbours: [TARGET].into(),
        ..screen(&[A, B], &[P, TARGET])
    };
    let (outcome, events, used) = put(Some(Back), false, script);
    assert_eq!(writes(&used), [(B, TARGET), (B, NOTOPMOST), (A, NOTOPMOST)]);
    assert_eq!(used.z, [A, B, P, TARGET]);
    assert_eq!(outcome.unsettled, Some(After(h(TARGET as usize))));
    assert_eq!(log(&events), (vec![how(Band(BandOp::Leave), 2)], 1, 0));
}

#[test]
fn an_order_that_still_differs_is_reported_and_not_rewritten() {
    let script = Script {
        stuck: [A, B].into(),
        ..screen(&[], &[P, TARGET, A, B])
    };
    let (outcome, events, used) = put(Some(Front), false, script);
    assert_eq!(writes(&used), [(B, P), (A, P)]);
    let p = P as usize;
    assert_eq!(outcome.unsettled, Some(After(h(p))));
    assert_eq!(log(&events), (vec![how(After(h(p)), 2)], 0, 1));
    let line = lines(&events, Level::WARN, "window_beside_unsettled")[0];
    assert_eq!(line.field("key"), Some("7"));
    assert_eq!(line.field_str("hwnd"), Some("0x50"));
}

/// 並びに見つからない自分の窓は、帯と同じくいちばん奥として先に書く。
#[test]
fn a_window_without_a_rank_is_written_first() {
    let (_, events, used) = put(Some(Front), false, screen(&[], &[P, TARGET, B]));
    assert_eq!(writes(&used), [(A, P), (B, P)]);
    assert!(
        events
            .iter()
            .any(|e| e.level == Level::WARN && e.message().contains("rank not measured"))
    );
}
