//! 鍵つきの複数の鎖の純判断——決定論的テスト

use crate::ecs::window::WindowHandle;
use crate::ecs::window::zorder_pair_test_support::fake_hwnd;
use bevy_ecs::prelude::*;

use super::{
    ChainOp, ChainPlan, CrossEdge, CrossOwnerLink, ZOrderChainKey, ZOrderChainPlan, keyed_edges,
    log_chain_contested, pair_released_by_any_chain, plan_keyed_chain_ops,
};
use crate::ecs::test_support::capture_under_filter;
use crate::ecs::window::zorder_chain_diag::{ChainSegment, DetachReason, contested_line};

const A: ZOrderChainKey = ZOrderChainKey(1);
const B: ZOrderChainKey = ZOrderChainKey(2);

fn entities(n: usize) -> Vec<Entity> {
    let mut world = World::new();
    (0..n).map(|_| world.spawn_empty().id()).collect()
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

/// 鎖の繋ぎをそのまま帳簿にした形（その鎖を書き終えた後の現況）。
fn ledger_of(key: ZOrderChainKey, plan: &ChainPlan) -> Vec<(Entity, CrossOwnerLink)> {
    plan.cross_edges
        .iter()
        .enumerate()
        .map(|(i, edge)| {
            (
                edge.owned,
                CrossOwnerLink {
                    key,
                    owner: edge.owner,
                    owned_hwnd: WindowHandle::new(fake_hwnd(0x1000 + i)),
                    owner_hwnd: WindowHandle::new(fake_hwnd(0x2000 + i)),
                    segment: edge.segment,
                },
            )
        })
        .collect()
}

fn ops_for(plan: &ZOrderChainPlan, current: &[(Entity, CrossOwnerLink)]) -> Vec<ChainOp> {
    plan_keyed_chain_ops(&keyed_edges(plan).kept, current)
}

fn detached(ops: &[ChainOp]) -> Vec<Entity> {
    ops.iter()
        .filter_map(|op| match op {
            ChainOp::Detach { owned, .. } => Some(*owned),
            ChainOp::Attach { .. } => None,
        })
        .collect()
}

#[test]
fn removing_one_key_leaves_the_other_key_in_the_table() {
    let e = entities(4);
    let mut plan = ZOrderChainPlan::default();
    plan.publish(A, Some(chain_of(&e[..2])));
    plan.publish(B, Some(chain_of(&e[2..])));
    plan.dirty = false;

    plan.publish(A, None);

    assert!(!plan.chains.contains_key(&A));
    assert_eq!(plan.chains[&B].plan, chain_of(&e[2..]));
    assert!(plan.dirty, "外した鍵の帳簿を外す巡が走らない");
}

#[test]
fn removing_a_key_that_is_not_there_changes_nothing() {
    let e = entities(2);
    let mut plan = ZOrderChainPlan::default();
    plan.publish(B, Some(chain_of(&e)));
    plan.dirty = false;

    plan.publish(A, None);

    assert!(!plan.dirty);
    assert_eq!(plan.chains.len(), 1);
}

#[test]
fn publishing_a_chain_marks_its_key_and_the_table_dirty() {
    let e = entities(2);
    let mut plan = ZOrderChainPlan::default();
    plan.publish(A, Some(chain_of(&e)));

    assert!(plan.dirty);
    assert!(plan.chains[&A].dirty);
}

#[test]
fn the_detaches_of_two_keys_do_not_remove_each_other() {
    let e = entities(6);
    let chain_a = chain_of(&e[..3]);
    let chain_b = chain_of(&e[3..]);
    let mut current = ledger_of(A, &chain_a);
    current.extend(ledger_of(B, &chain_b));

    for (gone, stays, gone_owned) in [(A, (B, &chain_b), &e[..2]), (B, (A, &chain_a), &e[3..5])] {
        let mut plan = ZOrderChainPlan::default();
        plan.publish(stays.0, Some(stays.1.clone()));
        plan.publish(gone, None);

        let ops = ops_for(&plan, &current);

        assert_eq!(
            ops,
            gone_owned
                .iter()
                .map(|&owned| ChainOp::Detach {
                    owned,
                    reason: DetachReason::Teardown,
                })
                .collect::<Vec<_>>(),
            "鍵 {gone:?} を外したら、鍵 {:?} の帳簿まで差分に入った",
            stays.0
        );
    }
}

#[test]
fn rechaining_one_key_leaves_the_other_keys_ledger_alone() {
    let e = entities(6);
    let chain_b = chain_of(&e[3..]);
    let mut current = ledger_of(A, &chain_of(&e[..3]));
    current.extend(ledger_of(B, &chain_b));

    let mut plan = ZOrderChainPlan::default();
    plan.publish(A, Some(chain_of(&[e[1], e[0], e[2]])));
    plan.publish(B, Some(chain_b));

    let ops = ops_for(&plan, &current);

    assert!(
        detached(&ops).iter().all(|owned| e[..3].contains(owned)),
        "鍵 A の並べ直しが鍵 B の繋ぎを外した: {ops:?}"
    );
    assert!(ops.iter().all(|op| match op {
        ChainOp::Attach { owned, owner } => e[..3].contains(owned) && e[..3].contains(owner),
        ChainOp::Detach { .. } => true,
    }));
    let first_attach = ops
        .iter()
        .position(|op| matches!(op, ChainOp::Attach { .. }))
        .expect("並べ直しの付けが無い");
    assert!(
        ops[first_attach..]
            .iter()
            .all(|op| matches!(op, ChainOp::Attach { .. })),
        "鍵をまたいで切り離しが全部先・付けが全部後になっていない: {ops:?}"
    );
}

#[test]
fn a_ledger_whose_key_left_the_table_is_torn_down() {
    let e = entities(4);
    let chain_b = chain_of(&e[2..]);
    let mut current = ledger_of(A, &chain_of(&e[..2]));
    current.extend(ledger_of(B, &chain_b));

    let mut plan = ZOrderChainPlan::default();
    plan.publish(B, Some(chain_b));

    assert_eq!(
        ops_for(&plan, &current),
        vec![ChainOp::Detach {
            owned: e[0],
            reason: DetachReason::Teardown,
        }]
    );
}

#[test]
fn the_pair_release_judgement_reads_every_chain() {
    let e = entities(4);
    let (balloon, peer, x, y) = (e[0], e[1], e[2], e[3]);

    let mut plan = ZOrderChainPlan::default();
    assert!(!pair_released_by_any_chain(&plan, balloon, peer));

    plan.publish(A, Some(chain_of(&[x, y])));
    assert!(!pair_released_by_any_chain(&plan, balloon, peer));

    plan.publish(B, Some(chain_of(&[balloon, x, peer])));
    assert!(
        pair_released_by_any_chain(&plan, balloon, peer),
        "小さい鍵の鎖に組が居ないだけで、大きい鍵の鎖の外しを見落とした"
    );

    plan.publish(B, Some(chain_of(&[balloon, peer, x])));
    assert!(!pair_released_by_any_chain(&plan, balloon, peer));

    plan.publish(A, Some(chain_of(&[peer, y, balloon])));
    assert!(
        pair_released_by_any_chain(&plan, balloon, peer),
        "隣り合わせの鎖が 1 本あるだけで、ほかの鎖の外しを見落とした"
    );
}

#[test]
fn the_smaller_key_takes_a_window_shared_across_chains() {
    let e = entities(5);
    let (x, shared, y, p, q) = (e[0], e[1], e[2], e[3], e[4]);
    let chain_a = chain_of(&[x, shared, y]);
    let chain_b = chain_of(&[p, shared, q]);

    for (small, large, winner_chain, loser_chain) in
        [(A, B, &chain_a, &chain_b), (A, B, &chain_b, &chain_a)]
    {
        let mut plan = ZOrderChainPlan::default();
        plan.publish(large, Some(loser_chain.clone()));
        plan.publish(small, Some(winner_chain.clone()));

        let edges = keyed_edges(&plan);

        assert_eq!(
            edges.kept,
            winner_chain
                .cross_edges
                .iter()
                .map(|edge| (small, *edge))
                .collect::<Vec<_>>(),
            "共有された窓に触れる大きい鍵の繋ぎが残った"
        );
        assert_eq!(edges.lost.len(), 2);
        for (lost, edge) in edges.lost.iter().zip(&loser_chain.cross_edges) {
            assert_eq!(lost.key, large);
            assert_eq!(lost.winner, small);
            assert_eq!(lost.window, shared);
            assert_eq!(lost.edge, *edge);
        }
    }
}

#[test]
fn chains_that_share_no_window_keep_every_edge() {
    let e = entities(4);
    let mut plan = ZOrderChainPlan::default();
    plan.publish(A, Some(chain_of(&e[..2])));
    plan.publish(B, Some(chain_of(&e[2..])));

    let edges = keyed_edges(&plan);

    assert!(edges.lost.is_empty());
    assert_eq!(
        edges.kept.iter().map(|(key, _)| *key).collect::<Vec<_>>(),
        vec![A, B]
    );
}

#[test]
fn the_contested_record_names_the_window_and_both_keys_and_leaves_from_the_chain_module() {
    let e = entities(3);
    let edge = CrossEdge {
        owned: e[0],
        owner: e[1],
        segment: ChainSegment::Group(0),
    };
    let line = contested_line(e[1], A, B, &edge);
    assert_eq!(
        line,
        format!(
            "[zorder-chain] contested window={:?} winner=1 loser=2 owned={:?} owner={:?}",
            e[1], e[0], e[1]
        )
    );

    let out = capture_under_filter("info", || log_chain_contested(e[1], A, B, &edge));
    let found: Vec<&str> = out
        .lines()
        .filter(|l| l.contains("[zorder-chain] contested"))
        .collect();
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("WARN"), "{out}");
    assert!(
        found[0].contains("wintf::ecs::window::zorder_chain")
            && !found[0].contains("wintf::ecs::window::zorder_chain_diag"),
        "{out}"
    );
}
