//! 鍵つきの複数の鎖の適用の巡——替え玉で、鍵ごとの後押しと印を固定する。

use crate::bindings::HWND;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{Schedule, SingleThreadedExecutor};

use super::apply_zorder_chain;
use super::double::{Call, Script, with_script};
use crate::ecs::test_support::capture_under_filter;
use crate::ecs::window::{
    ChainPlan, ChainSegment, CrossEdge, CrossOwnerLink, KeepDirectlyAbove, OwnerLink, PairReleased,
    WindowHandle, ZOrderChainKey, ZOrderChainPlan,
};

const DIRECTIVES: &str =
    "info,wintf::ecs::window::zorder_chain=debug,wintf::ecs::window::zorder_pair=debug";

const A: ZOrderChainKey = ZOrderChainKey(1);
const B: ZOrderChainKey = ZOrderChainKey(2);

fn h(v: usize) -> HWND {
    crate::ecs::window::WindowHandle::from_raw(v as *mut _).hwnd()
}

fn window(world: &mut World, hwnd: usize) -> Entity {
    world.spawn(WindowHandle::new(h(hwnd))).id()
}

/// 手前から並べた窓の列と、その連続対の繋ぎ。
fn chain_of(members: &[Entity]) -> ChainPlan {
    ChainPlan {
        members: members.to_vec(),
        cross_edges: members
            .windows(2)
            .map(|w| CrossEdge {
                owned: w[0],
                owner: w[1],
                segment: ChainSegment::Group(0),
            })
            .collect(),
        absent: Vec::new(),
    }
}

/// 鎖を書き終えた後の現況（帳簿と OS の持ち主）を据える。
fn settle(world: &mut World, script: &mut Script, key: ZOrderChainKey, members: &[Entity]) {
    for pair in members.windows(2) {
        let owned_hwnd = world.get::<WindowHandle>(pair[0]).unwrap().hwnd();
        let owner_hwnd = world.get::<WindowHandle>(pair[1]).unwrap().hwnd();
        world.entity_mut(pair[0]).insert(CrossOwnerLink {
            key,
            owner: pair[1],
            owned_hwnd: WindowHandle::new(owned_hwnd),
            owner_hwnd: WindowHandle::new(owner_hwnd),
            segment: ChainSegment::Group(0),
        });
        script
            .owner_of
            .insert(owned_hwnd as usize, owner_hwnd as usize);
    }
}

/// 鎖を出し終えて落ち着いた受け口（どの印も立っていない）。
fn settled_plan(chains: &[(ZOrderChainKey, &[Entity])]) -> ZOrderChainPlan {
    let mut plan = ZOrderChainPlan::default();
    for (key, members) in chains {
        plan.publish(*key, Some(chain_of(members)));
    }
    plan.dirty = false;
    for entry in plan.chains.values_mut() {
        entry.dirty = false;
    }
    plan
}

/// 単一スレッドの実行器（記録の捕捉も台本もスレッドローカル）。
fn schedule() -> Schedule {
    let mut schedule = Schedule::default();
    schedule.set_executor(SingleThreadedExecutor::new());
    schedule.add_systems(apply_zorder_chain);
    schedule
}

fn run_once(schedule: &mut Schedule, world: &mut World, script: Script) -> (String, Script) {
    with_script(script, || {
        capture_under_filter(DIRECTIVES, || schedule.run(world))
    })
}

/// 後押しの 3 つの窓口（挿入位置の読み・後押し・実測）が名指した窓。
fn nudged_windows(calls: &[Call]) -> Vec<usize> {
    calls
        .iter()
        .flat_map(|call| match *call {
            Call::RawNext(w) | Call::MeasureFront(w) => vec![w],
            Call::Nudge(w, after) => vec![w, after],
            _ => Vec::new(),
        })
        .filter(|w| *w != 0)
        .collect()
}

fn nudges(calls: &[Call]) -> usize {
    calls
        .iter()
        .filter(|c| matches!(c, Call::Nudge(..)))
        .count()
}

fn plan_of(world: &World) -> &ZOrderChainPlan {
    world.resource::<ZOrderChainPlan>()
}

#[test]
fn rechaining_one_key_nudges_only_that_keys_windows() {
    let mut world = World::new();
    let a = [window(&mut world, 0x10), window(&mut world, 0x11)];
    let b = [window(&mut world, 0x20), window(&mut world, 0x21)];
    let mut script = Script::default();
    settle(&mut world, &mut script, A, &a);
    settle(&mut world, &mut script, B, &b);
    let mut plan = settled_plan(&[(A, &a), (B, &b)]);
    plan.publish(A, Some(chain_of(&[a[1], a[0]])));
    world.insert_resource(plan);

    let (_, used) = run_once(&mut schedule(), &mut world, script);

    assert_eq!(nudges(&used.calls), 1, "{:?}", used.calls);
    assert!(
        nudged_windows(&used.calls)
            .iter()
            .all(|w| [0x10, 0x11].contains(w)),
        "鍵 A の後押しが鍵 B の窓を名指しした: {:?}",
        used.calls
    );
    assert!(
        used.calls.iter().all(|call| match *call {
            Call::ReadOwner(w) | Call::ClearOwner(w) => w < 0x20,
            Call::SetOwner(w, o) => w < 0x20 && o < 0x20,
            _ => true,
        }),
        "鍵 A の並べ直しが鍵 B の窓に触れた: {:?}",
        used.calls
    );
}

#[test]
fn removing_one_keys_chain_nudges_the_pair_it_re_knots_by_itself() {
    let mut world = World::new();
    let peer = window(&mut world, 0x12);
    let balloon = world
        .spawn((
            WindowHandle::new(h(0x10)),
            KeepDirectlyAbove { peer },
            PairReleased,
        ))
        .id();
    let a = [balloon, window(&mut world, 0x11), peer];
    let b = [window(&mut world, 0x20), window(&mut world, 0x21)];
    let mut script = Script::default();
    settle(&mut world, &mut script, A, &a);
    settle(&mut world, &mut script, B, &b);
    let mut plan = settled_plan(&[(A, &a), (B, &b)]);
    plan.publish(A, None);
    world.insert_resource(plan);

    let (out, used) = run_once(&mut schedule(), &mut world, script);

    assert!(
        used.calls.contains(&Call::SetOwner(0x10, 0x12)),
        "組を結び直していない: {:?}",
        used.calls
    );
    assert_eq!(
        out.matches("[zorder-chain] pair-restored").count(),
        1,
        "{out}"
    );
    assert_eq!(
        nudges(&used.calls),
        1,
        "結び直した組の後押しがちょうど 1 回でない: {:?}",
        used.calls
    );
    let named = nudged_windows(&used.calls);
    assert!(
        named.contains(&0x12) && named.iter().all(|w| [0x10, 0x12].contains(w)),
        "結び直した組でない窓を後押しした: {:?}",
        used.calls
    );
    assert!(world.get::<OwnerLink>(balloon).is_some());
    assert!(world.get::<PairReleased>(balloon).is_none());
}

#[test]
fn a_pair_released_by_one_key_is_not_restored_when_another_key_moves() {
    for (holder, mover) in [(A, B), (B, A)] {
        let mut world = World::new();
        let peer = window(&mut world, 0x12);
        let balloon = world
            .spawn((
                WindowHandle::new(h(0x10)),
                KeepDirectlyAbove { peer },
                PairReleased,
            ))
            .id();
        let held = [balloon, window(&mut world, 0x11), peer];
        let moved = [window(&mut world, 0x20), window(&mut world, 0x21)];
        let mut script = Script::default();
        settle(&mut world, &mut script, holder, &held);
        settle(&mut world, &mut script, mover, &moved);
        let mut plan = settled_plan(&[(holder, &held), (mover, &moved)]);
        plan.publish(mover, Some(chain_of(&[moved[1], moved[0]])));
        world.insert_resource(plan);

        let (out, used) = run_once(&mut schedule(), &mut world, script);

        assert!(
            used.calls.iter().all(|call| match *call {
                Call::ReadOwner(w) | Call::ClearOwner(w) | Call::SetOwner(w, _) => w >= 0x20,
                _ => true,
            }),
            "鍵 {mover:?} の巡が鍵 {holder:?} の外した組に触れた: {:?}",
            used.calls
        );
        assert!(!out.contains("[zorder-chain] pair-restored"), "{out}");
        assert!(world.get::<PairReleased>(balloon).is_some());
        assert!(world.get::<OwnerLink>(balloon).is_none());
        assert!(
            nudged_windows(&used.calls).iter().all(|w| *w >= 0x20),
            "動いていない鍵 {holder:?} を後押しした: {:?}",
            used.calls
        );
    }
}

#[test]
fn a_handle_wait_keeps_only_its_own_keys_mark_and_record() {
    let mut world = World::new();
    let a = [window(&mut world, 0x10), world.spawn_empty().id()];
    let b = [window(&mut world, 0x20), window(&mut world, 0x21)];
    let mut plan = ZOrderChainPlan::default();
    plan.publish(A, Some(chain_of(&a)));
    plan.publish(B, Some(chain_of(&b)));
    world.insert_resource(plan);
    let mut schedule = schedule();

    let (out, _) = run_once(&mut schedule, &mut world, Script::default());

    assert_eq!(out.matches("reason=HandleMissing").count(), 1, "{out}");
    let plan = plan_of(&world);
    assert!(plan.chains[&A].dirty && plan.chains[&A].carry_announced);
    assert!(
        !plan.chains[&B].dirty && !plan.chains[&B].carry_announced,
        "書き終えた鍵 B の印まで持ち越した"
    );
    assert!(plan.dirty, "全体の印が鍵ごとの印の論理和になっていない");

    let late = world.spawn_empty().id();
    world
        .resource_mut::<ZOrderChainPlan>()
        .publish(B, Some(chain_of(&[b[0], b[1], late])));
    let mut script = Script::default();
    settle(&mut world, &mut script, B, &b);

    let (out, used) = run_once(&mut schedule, &mut world, script);

    assert_eq!(
        out.matches("reason=HandleMissing").count(),
        1,
        "鍵 A の待ちが鍵 B の新しい待ちの記録を消した、または鍵 A の待ちを繰り返し記録した: {out}"
    );
    assert!(used.calls.is_empty(), "{:?}", used.calls);
    let plan = plan_of(&world);
    assert!(plan.chains[&A].dirty && plan.chains[&B].dirty && plan.dirty);

    world.entity_mut(a[1]).insert(WindowHandle::new(h(0x11)));
    world.entity_mut(late).insert(WindowHandle::new(h(0x22)));
    let (_, used) = run_once(&mut schedule, &mut world, Script::default());

    assert!(used.calls.contains(&Call::SetOwner(0x10, 0x11)));
    assert!(used.calls.contains(&Call::SetOwner(0x21, 0x22)));
    let plan = plan_of(&world);
    assert!(!plan.dirty && plan.chains.values().all(|e| !e.dirty && !e.carry_announced));
}
