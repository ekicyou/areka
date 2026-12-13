//! 隠れている組の要求を落とすことと、出した後に重なりの直しを頼み直すことのテスト。

use crate::bindings::HWND;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{Schedule, SingleThreadedExecutor};
use windows_core::w;

use super::{IssuedPairFix, apply_zorder_pair_maintenance};
use crate::api::{get_window_below, is_window_visible};
use crate::ecs::test_support::capture_under_filter;
use crate::ecs::window::zorder_pair::{ExpectedOrder, InsertSpec};
use crate::ecs::window::zorder_pair_test_support::{
    CAPTURE_DIRECTIVES, FIX_TAG, SET_WINDOW_POS_TAG, SKIP_TAG, Trio, VERIFY_FAILED_TAG,
    assert_line_count, create_test_child, create_test_parent, declare_pair, destroy_test_window,
    insert_after, issue_control_command, lines_with, maintain_schedule, request_reassert,
    spawn_window,
};
use crate::ecs::window::{
    ReassertZOrder, WindowHandle, WindowHidden, apply_window_hidden, flush_window_pos_commands,
};

/// 組を宣言し、(バルーン, キャラ) を返す。
fn pair(world: &mut World, balloon: HWND, character: HWND) -> (Entity, Entity) {
    let character = spawn_window(world, character);
    let balloon = spawn_window(world, balloon);
    declare_pair(world, balloon, character);
    (balloon, character)
}

/// 本番と同じ順（印の反映 → 維持）の 1 巡。流しは [`tick`] が巡の後に行う。
fn visibility_then_maintain() -> Schedule {
    let mut schedule = Schedule::default();
    schedule.set_executor(SingleThreadedExecutor::new());
    schedule.add_systems((apply_window_hidden, apply_zorder_pair_maintenance).chain());
    schedule
}

fn tick(schedule: &mut Schedule, world: &mut World) {
    schedule.run(world);
    flush_window_pos_commands();
}

/// 組のどちらが隠れていても、未適用・検証待ちのどちらの要求も、指令も照合も無しに 1 件の見送りで落ちる。
#[test]
fn a_request_on_a_pair_with_a_hidden_window_is_dropped_once() {
    let trio = Trio::create(w!("wintf-zorder-maintain-hidden"));
    for hide_balloon in [true, false] {
        for pending in [false, true] {
            let mut world = World::new();
            let (balloon, character) = pair(&mut world, trio.balloon, trio.character);
            world
                .entity_mut(if hide_balloon { balloon } else { character })
                .insert(WindowHidden);
            if pending {
                world.entity_mut(balloon).insert((
                    ReassertZOrder {
                        pending_verify: Some(ExpectedOrder {
                            above: WindowHandle::new(trio.balloon),
                            below: WindowHandle::new(trio.character),
                        }),
                    },
                    IssuedPairFix {
                        insert_after: InsertSpec::After(trio.intruder),
                    },
                ));
            } else {
                request_reassert(&mut world, balloon);
            }

            let mut schedule = maintain_schedule();
            let out = capture_under_filter(CAPTURE_DIRECTIVES, || {
                tick(&mut schedule, &mut world);
                tick(&mut schedule, &mut world);
                issue_control_command(trio.balloon);
            });

            let case = format!("hide_balloon={hide_balloon} pending={pending}");
            assert_line_count(&out, SKIP_TAG, 1, &case);
            assert!(out.contains("reason=Hidden"), "{case}\n{out}");
            assert_line_count(&out, VERIFY_FAILED_TAG, 0, &case);
            assert_line_count(&out, FIX_TAG, 0, &case);
            assert_line_count(&out, SET_WINDOW_POS_TAG, 1, &case);
            assert!(world.get::<ReassertZOrder>(balloon).is_none(), "{case}");
            assert!(world.get::<IssuedPairFix>(balloon).is_none(), "{case}");
        }
    }
}

/// 組の 2 枚が別々の巡に出ても、揃って出た後に頼みが入り、バルーンがキャラのすぐ手前へ戻る。
#[test]
fn a_pair_shown_one_window_at_a_time_is_fixed_after_both_are_shown() {
    let trio = Trio::create(w!("wintf-zorder-maintain-hidden"));
    let mut world = World::new();
    let (balloon, character) = pair(&mut world, trio.balloon, trio.character);
    for window in [balloon, character] {
        world.entity_mut(window).insert(WindowHidden);
    }
    let mut schedule = visibility_then_maintain();
    tick(&mut schedule, &mut world);
    assert!(!is_window_visible(trio.balloon) && !is_window_visible(trio.character));

    let out = capture_under_filter(CAPTURE_DIRECTIVES, || {
        for window in [balloon, character] {
            world.entity_mut(window).remove::<WindowHidden>();
            for _ in 0..4 {
                tick(&mut schedule, &mut world);
            }
        }
    });

    let hidden: Vec<_> = lines_with(&out, SKIP_TAG);
    assert_eq!(hidden.len(), 1, "片方だけ出た巡の 1 件\n{out}");
    assert!(hidden[0].contains("reason=Hidden"), "{out}");
    assert_line_count(&out, FIX_TAG, 1, "揃った後の是正");
    assert_line_count(&out, VERIFY_FAILED_TAG, 0, "照合は一致する");
    assert_line_count(&out, SET_WINDOW_POS_TAG, 3, "出す 2 本と是正 1 本");
    assert_eq!(
        get_window_below(trio.balloon).unwrap(),
        Some(trio.character)
    );
    assert!(world.get::<ReassertZOrder>(balloon).is_none());
}

/// 並びの正しい 2 組を一度に出しても、出る前の並びを測って崩さない（窓が見えてから判断する）。
#[test]
fn pairs_shown_together_are_judged_only_after_they_are_visible() {
    let parent = create_test_parent(w!("wintf-zorder-maintain-hidden"));
    let windows = [
        create_test_child(parent, w!("balloon0")),
        create_test_child(parent, w!("character0")),
        create_test_child(parent, w!("balloon1")),
        create_test_child(parent, w!("character1")),
    ];
    for i in 1..windows.len() {
        insert_after(windows[i], windows[i - 1]);
    }
    let mut world = World::new();
    let (b0, c0) = pair(&mut world, windows[0], windows[1]);
    let (b1, c1) = pair(&mut world, windows[2], windows[3]);
    for window in [b0, c0, b1, c1] {
        world.entity_mut(window).insert(WindowHidden);
    }
    let mut schedule = visibility_then_maintain();
    tick(&mut schedule, &mut world);

    for window in [b0, c0, b1, c1] {
        world.entity_mut(window).remove::<WindowHidden>();
    }
    let out = capture_under_filter(CAPTURE_DIRECTIVES, || {
        for _ in 0..4 {
            tick(&mut schedule, &mut world);
        }
    });
    let order: Vec<_> = windows
        .iter()
        .map(|w| get_window_below(*w).unwrap())
        .collect();
    destroy_test_window(parent);

    let skips = lines_with(&out, SKIP_TAG);
    assert_eq!(skips.len(), 2, "組ごとに頼みが 1 回ずつ\n{out}");
    assert!(
        skips.iter().all(|l| l.contains("reason=AlreadyAdjacent")),
        "{out}"
    );
    assert_line_count(&out, SET_WINDOW_POS_TAG, 4, "出す 4 本だけ");
    assert_line_count(&out, VERIFY_FAILED_TAG, 0, "崩さない");
    assert_eq!(
        order,
        [Some(windows[1]), Some(windows[2]), Some(windows[3]), None]
    );
}
