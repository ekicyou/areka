//! 帯へ入れる窓・上げる窓が、別のスレッドの出している窓（上限の窓）の下に留まることの試験。

use super::band_double::{Script, with_script};
use super::*;
use crate::ecs::window::{Beside, BesideSide, WindowBesidePlan, WindowId, ZOrderChainKey};

const TIP: isize = 0xF0;
const NEXT_TIP: isize = 0xF1;
const TOPMOST: isize = -1;
const NOTOPMOST: isize = -2;

fn h(raw: isize) -> WindowHandle {
    WindowHandle::from_raw(raw as *mut _)
}

/// 偽の画面に居るツールチップ。新しい方を先に答える。
fn tooltip_on_screen() -> Option<WindowHandle> {
    [NEXT_TIP, TIP].map(h).into_iter().find(|tip| {
        std::iter::successors(os_top(), |&hwnd| os_next(hwnd)).any(|hwnd| hwnd == tip.hwnd())
    })
}

fn world_with(raws: &[isize], ceiling: Option<BandCeiling>) -> (World, Vec<Entity>) {
    let mut world = World::new();
    if let Some(ceiling) = ceiling {
        world.insert_resource(ceiling);
    }
    let windows = raws.iter().map(|&raw| world.spawn(h(raw)).id()).collect();
    (world, windows)
}

fn screen(topmost: &[isize], normal: &[isize]) -> Script {
    Script {
        z: [topmost, normal].concat(),
        in_band: (topmost.iter().map(|&w| (w, true)))
            .chain(normal.iter().map(|&w| (w, false)))
            .collect(),
        ..Script::default()
    }
}

/// 3 枚の窓へ指令を当てた後の画面と、`warn!` の数。
fn apply(op: BandOp, script: Script) -> (Script, usize) {
    let (world, windows) = world_with(&[0x10, 0x20, 0x30], Some(BandCeiling(tooltip_on_screen)));
    let (((), events), used) = with_script(script, || {
        log_capture_kit::capture(|| apply_op(&world, op, &windows))
    });
    let warns = events.iter().filter(|e| e.level == tracing::Level::WARN);
    (used, warns.count())
}

fn positions(used: &Script) -> Vec<(isize, isize)> {
    used.writes
        .iter()
        .map(|&(w, after, _)| (w, after))
        .collect()
}

fn band_of(used: &Script) -> [Option<bool>; 3] {
    [0x10, 0x20, 0x30].map(|w| used.in_band.get(&w).copied())
}

/// 帯に入る窓も帯の中で上がる窓も、並びを保ったまま上限の窓のすぐ下に入る。上限の窓の手前へは 1 度も出ない。
#[test]
fn windows_go_right_below_the_ceiling_in_their_order() {
    for (op, script) in [
        (
            BandOp::Enter,
            screen(&[TIP, 0x99], &[0x10, 0x20, 0x77, 0x30]),
        ),
        (
            BandOp::Raise,
            screen(&[TIP, 0x99, 0x10, 0x20, 0x30], &[0x77]),
        ),
    ] {
        let (used, warns) = apply(op, script);
        assert_eq!(positions(&used), [(0x30, TIP), (0x20, TIP), (0x10, TIP)]);
        assert_eq!(used.z, [TIP, 0x10, 0x20, 0x30, 0x99, 0x77], "{op:?}");
        assert_eq!(band_of(&used), [Some(true); 3], "{op:?}");
        assert_eq!(warns, 0, "{op:?}");
    }
}

/// 上限の窓の在る無しで、自分の窓の並びと帯は変わらない。
#[test]
fn the_ceiling_changes_only_what_is_above_the_windows() {
    let own = |used: &Script| -> Vec<isize> {
        let own = used.z.iter().copied().filter(|&w| w < 0x40);
        own.collect()
    };
    for (topmost, normal) in [
        (vec![0x20, 0x10, 0x30], vec![]),
        (vec![], vec![0x30, 0x10, 0x20]),
        (vec![0x20], vec![0x30, 0x10]),
    ] {
        for op in [BandOp::Enter, BandOp::Leave, BandOp::Raise] {
            let (without, _) = apply(op, screen(&topmost, &normal));
            let with_tip = [vec![TIP], topmost.clone()].concat();
            let (with, warns) = apply(op, screen(&with_tip, &normal));
            assert_eq!(own(&with), own(&without), "{op:?} {topmost:?}");
            assert_eq!(band_of(&with), band_of(&without), "{op:?} {topmost:?}");
            assert_eq!((with.z[0], warns), (TIP, 0), "{op:?} {topmost:?}");
        }
    }
}

/// 帯の外で上がる窓は、上限の窓の下を通って帯の外の最上へ戻る。
#[test]
fn windows_raised_outside_the_band_stay_outside() {
    let (used, warns) = apply(
        BandOp::Raise,
        screen(&[TIP, 0x99], &[0x77, 0x10, 0x20, 0x30]),
    );
    assert_eq!(
        positions(&used),
        [
            (0x30, TIP),
            (0x20, TIP),
            (0x10, TIP),
            (0x30, NOTOPMOST),
            (0x20, NOTOPMOST),
            (0x10, NOTOPMOST)
        ]
    );
    assert_eq!(used.z, [TIP, 0x99, 0x10, 0x20, 0x30, 0x77]);
    assert_eq!((band_of(&used), warns), ([Some(false); 3], 0));
}

/// 帯から出すときは上限の窓を見ない。
#[test]
fn leaving_the_band_ignores_the_ceiling() {
    let (used, _) = apply(BandOp::Leave, screen(&[TIP, 0x10, 0x20, 0x30], &[]));
    assert!(
        positions(&used)
            .iter()
            .all(|&(_, after)| after == NOTOPMOST)
    );
}

/// 上限の窓が書く途中で消えたら、残りは帯の最上へ書き、並びも保つ。
#[test]
fn a_ceiling_that_goes_away_midway_is_replaced_by_the_top_of_the_band() {
    for written in 1..=2 {
        let script = Script {
            vanishes: Some((written, TIP)),
            ..screen(&[TIP, 0x99, 0x10, 0x20, 0x30], &[])
        };
        let (used, warns) = apply(BandOp::Raise, script);
        assert_eq!(used.z, [0x10, 0x20, 0x30, 0x99], "{written}");
        assert_eq!(warns, 0, "{written}");
    }
}

/// 控えに残った消えた上限の窓を断られても、その窓を帯の最上へ書き直す。
#[test]
fn a_refused_ceiling_is_written_again_at_the_top_of_the_band() {
    let script = Script {
        refuses_neighbours: [TIP].into(),
        ..screen(&[TIP, 0x99], &[0x10, 0x20, 0x30])
    };
    let (used, warns) = apply(BandOp::Enter, script);
    assert_eq!(
        positions(&used)[..4],
        [(0x30, TIP), (0x30, TOPMOST), (0x20, TIP), (0x20, TOPMOST)]
    );
    assert_eq!(used.z, [0x10, 0x20, 0x30, TIP, 0x99]);
    assert_eq!(warns, 0);
}

/// 上限の窓が無いと読んだ後、書き込みが届く前に開いたツールチップも、すぐに手前へ戻る。
#[test]
fn a_ceiling_that_opens_between_the_read_and_the_write_ends_in_front() {
    for at in 1..=3 {
        for (op, topmost, normal) in [
            (BandOp::Enter, vec![0x99], vec![0x10, 0x20, 0x30]),
            (BandOp::Raise, vec![0x99, 0x10, 0x20, 0x30], vec![]),
        ] {
            let script = Script {
                opens: Some((at, TIP)),
                ..screen(&topmost, &normal)
            };
            let (used, warns) = apply(op, script);
            assert_eq!(used.z, [TIP, 0x10, 0x20, 0x30, 0x99], "{op:?} {at}");
            let writes = positions(&used);
            assert_eq!(writes[at], (writes[at - 1].0, TIP), "{op:?} {at}");
            assert_eq!(warns, 0, "{op:?} {at}");
        }
    }
}

/// 書く途中で控えに載った窓が、もう書いた窓より奥に居ても、自分の窓の並びは崩れない。
#[test]
fn a_ceiling_told_midway_from_behind_the_written_windows_keeps_the_order() {
    thread_local! {
        static READS: Cell<usize> = const { Cell::new(0) };
    }
    fn told_at_the_third_window() -> Option<WindowHandle> {
        // 上限の窓が無い間は、1 枚につき書く前と後の 2 回読む。
        READS.set(READS.get() + 1);
        (READS.get() > 4).then(|| h(TIP))
    }
    let ceiling = BandCeiling(told_at_the_third_window);
    let (world, windows) = world_with(&[0x10, 0x20, 0x30], Some(ceiling));
    let script = screen(&[0x99, 0x10, 0x20, 0x30, TIP], &[]);
    let ((), used) = with_script(script, || apply_op(&world, BandOp::Raise, &windows));
    assert_eq!(used.z, [0x99, TIP, 0x10, 0x20, 0x30]);
}

/// 前のツールチップが消えたのと入れ替わりに開いた次のものも隠さない。
#[test]
fn the_next_ceiling_takes_over_from_the_one_that_was_refused() {
    let script = Script {
        opens: Some((1, NEXT_TIP)),
        refuses_neighbours: [TIP].into(),
        ..screen(&[TIP, 0x99, 0x10, 0x20, 0x30], &[])
    };
    let (used, warns) = apply(BandOp::Raise, script);
    assert!(positions(&used).iter().all(|&(_, after)| after != TOPMOST));
    assert_eq!(used.z, [NEXT_TIP, 0x10, 0x20, 0x30, TIP, 0x99]);
    assert_eq!(warns, 0);
}

/// 控えに載ったが、まだ最前面になっていない窓の下には入れない（入れると帯の印を失う）。
#[test]
fn a_ceiling_outside_the_band_is_not_used() {
    let (used, warns) = apply(
        BandOp::Raise,
        screen(&[0x99, 0x10, 0x20, 0x30], &[TIP, 0x77]),
    );
    assert!(positions(&used).iter().all(|&(_, after)| after == TOPMOST));
    assert_eq!((band_of(&used), warns), ([Some(true); 3], 0));
}

/// 上限の窓が書く窓の 1 枚なら使わない。
#[test]
fn a_ceiling_among_the_written_windows_is_not_used() {
    let own = BandCeiling(|| Some(h(0x20)));
    let (world, windows) = world_with(&[0x10, 0x20], Some(own));
    let ((), used) = with_script(screen(&[0x99, 0x10, 0x20], &[]), || {
        apply_op(&world, BandOp::Raise, &windows)
    });
    assert_eq!(positions(&used), [(0x20, TOPMOST), (0x10, TOPMOST)]);
}

/// 控えに残った番号を別のアプリの最前面の窓が使い回していたら、その下に留まらない。
#[test]
fn a_ceiling_of_another_process_is_not_used() {
    for op in [BandOp::Enter, BandOp::Raise] {
        let script = Script {
            other_apps: [TIP].into(),
            ..screen(&[TIP, 0x10, 0x20, 0x30], &[])
        };
        let (used, warns) = apply(op, script);
        assert_eq!(used.z, [0x10, 0x20, 0x30, TIP], "{op:?}");
        assert_eq!(warns, 0, "{op:?}");
    }
}

const TARGET: isize = 0x50;
const APP: isize = 0x98;

/// 窓 0x10 を相手の `side` へ置く項目を 1 つ持つ World。
fn world_beside(side: BesideSide) -> World {
    let (mut world, windows) = world_with(&[0x10], Some(BandCeiling(tooltip_on_screen)));
    let mut plan = WindowBesidePlan::default();
    let target = Some((WindowId(TARGET), side));
    plan.publish(ZOrderChainKey(1), Beside { windows, target });
    world.insert_resource(plan);
    world
}

/// 項目を 1 巡確かめた後の画面と、`warn!` の数。
fn round(world: &mut World, script: Script) -> (Script, usize) {
    let script = Script {
        other_apps: [APP].into(),
        ..script
    };
    let (((), events), used) = with_script(script, || {
        log_capture_kit::capture(|| super::super::window_beside::apply_window_beside(world))
    });
    let warns = events.iter().filter(|e| e.level == tracing::Level::WARN);
    (used, warns.count())
}

/// 上限の窓の手前へ出る直しは、上限の窓が消えるまで待つ。待つ間は書かず、警告もしない。
#[test]
fn a_move_that_would_land_in_front_of_the_ceiling_waits_until_it_is_gone() {
    use BesideSide::{Back, Front};
    let without_tip = |of: &[isize]| -> Vec<isize> {
        let rest = of.iter().copied().filter(|&w| w != TIP);
        rest.collect()
    };
    for (side, topmost, normal, settled) in [
        (Front, vec![TARGET, TIP, 0x10], vec![], vec![0x10, TARGET]),
        (
            Front,
            vec![0x99, TARGET, TIP, 0x10],
            vec![],
            vec![0x99, 0x10, TARGET],
        ),
        (
            Back,
            vec![TARGET, TIP, APP, 0x10],
            vec![],
            vec![TARGET, 0x10, APP],
        ),
        (Back, vec![TARGET, TIP], vec![0x10], vec![TARGET, 0x10]),
    ] {
        let mut world = world_beside(side);
        for _ in 0..2 {
            let (used, warns) = round(&mut world, screen(&topmost, &normal));
            assert_eq!((positions(&used), warns), (vec![], 0), "{topmost:x?}");
        }
        let (used, warns) = round(&mut world, screen(&without_tip(&topmost), &normal));
        assert_eq!((&used.z, warns), (&settled, 0), "{topmost:x?}");
        assert!(used.in_band[&0x10], "{topmost:x?}");
    }
}

/// 上限の窓のすぐ下か、それより奥へ入る直しは待たない。
#[test]
fn a_move_that_stays_below_the_ceiling_is_written_at_once() {
    use BesideSide::{Back, Front};
    for (side, topmost, after) in [
        (Front, vec![TIP, TARGET, 0x10], TIP),
        (Front, vec![TIP, 0x99, TARGET, 0x10], 0x99),
        (Back, vec![TIP, TARGET, APP, 0x10], TARGET),
    ] {
        let (used, warns) = round(&mut world_beside(side), screen(&topmost, &[]));
        assert_eq!(positions(&used), [(0x10, after)], "{topmost:x?}");
        assert_eq!((used.z[0], warns), (TIP, 0), "{topmost:x?}");
    }
}

/// 書いた後に初めて上限の窓が知らされても、警告せずに消えるまで待つ。
#[test]
fn a_ceiling_told_only_after_the_write_also_makes_the_move_wait() {
    thread_local! {
        static READS: Cell<usize> = const { Cell::new(0) };
    }
    fn told_at_the_second_read() -> Option<WindowHandle> {
        READS.set(READS.get() + 1);
        (READS.get() > 1).then(|| h(TIP))
    }
    let mut world = world_beside(BesideSide::Front);
    world.insert_resource(BandCeiling(told_at_the_second_read));
    let stack = || screen(&[0x99, TARGET, TIP, 0x10], &[]);
    let script = Script {
        stuck: [0x10].into(),
        ..stack()
    };
    let (used, warns) = round(&mut world, script);
    assert_eq!((positions(&used), warns), (vec![(0x10, 0x99)], 0));
    let (used, warns) = round(&mut world, stack());
    assert_eq!((positions(&used), warns), (vec![], 0));
    world.remove_resource::<BandCeiling>();
    let (used, _) = round(&mut world, screen(&[0x99, TARGET, 0x10], &[]));
    assert_eq!(used.z, [0x99, 0x10, TARGET]);
}

/// 初めから帯に入って生まれた窓は、上限の窓の下へ入れ直す。上限の窓が無ければ書かない。
#[test]
fn a_window_born_in_the_band_goes_below_the_ceiling() {
    for (topmost, after) in [
        (vec![0x10, TIP], vec![(0x10, TIP)]),
        (vec![0x10, 0x99], vec![]),
    ] {
        let mut world = World::new();
        world.insert_resource(BandCeiling(tooltip_on_screen));
        world.spawn((h(0x10), StayOnTop));
        let ((), used) = with_script(screen(&topmost, &[]), || apply_window_band(&mut world));
        assert_eq!(positions(&used), after);
    }
}
