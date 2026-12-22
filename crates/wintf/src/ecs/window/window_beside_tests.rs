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
