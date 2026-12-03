//! 自分を指す辺・輪・輪の外・無い先・素朴なたどりとの突き合わせ・開く面の数・小さな積みでの長い輪。

use std::collections::{BTreeMap, BTreeSet};

use super::{WORK, cycle_classes};

fn table(rows: &[(u32, &[u32])]) -> BTreeMap<u32, Vec<u32>> {
    rows.iter().map(|&(k, v)| (k, v.to_vec())).collect()
}

/// 予算なしで `from` から `to` へ着けるか（突き合わせの基準）。
fn reach(edges: &BTreeMap<u32, Vec<u32>>, from: u32, to: u32) -> bool {
    let mut seen = BTreeSet::from([from]);
    let mut stack = vec![from];
    while let Some(s) = stack.pop() {
        if s == to {
            return true;
        }
        for &n in edges.get(&s).into_iter().flatten() {
            if seen.insert(n) {
                stack.push(n);
            }
        }
    }
    false
}

/// `cycle_classes` 1 回の（開いた面, なめた辺）。
fn work_of(edges: &BTreeMap<u32, Vec<u32>>) -> (usize, usize) {
    WORK.with(|w| w.set((0, 0)));
    let _ = cycle_classes(edges);
    WORK.with(|w| w.get())
}

#[test]
fn self_edge_closes() {
    let c = cycle_classes(&table(&[(0, &[0]), (1, &[])]));
    assert!(c.closes(0, 0));
    assert!(!c.closes(1, 0));
}

#[test]
fn two_surface_ring_closes_both_ways() {
    let c = cycle_classes(&table(&[(0, &[1]), (1, &[0])]));
    assert!(c.closes(0, 1));
    assert!(c.closes(1, 0));
}

#[test]
fn surface_outside_the_ring_does_not_close() {
    let c = cycle_classes(&table(&[(0, &[1]), (1, &[2]), (2, &[1]), (3, &[0, 2])]));
    assert!(!c.closes(0, 1));
    assert!(!c.closes(3, 0));
    assert!(!c.closes(3, 2));
    assert!(c.closes(1, 2));
    assert!(c.closes(2, 1));
}

#[test]
fn missing_target_is_a_dead_end() {
    let c = cycle_classes(&table(&[(0, &[5]), (1, &[5, 1])]));
    assert!(!c.closes(0, 5));
    assert!(!c.closes(1, 5));
    assert!(c.closes(1, 1));
    assert!(!c.closes(9, 0), "表に無い親は偽");
}

#[test]
fn closes_matches_plain_reachability() {
    let mut seed: u32 = 1;
    let mut next = |m: u32| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 16) % m
    };
    for _ in 0..200 {
        let n = 1 + next(12);
        let edges: BTreeMap<u32, Vec<u32>> = (0..n)
            .map(|k| (k, (0..next(4)).map(|_| next(n + 2)).collect()))
            .collect();
        let c = cycle_classes(&edges);
        for (&parent, to) in &edges {
            for &child in to {
                assert_eq!(
                    c.closes(parent, child),
                    reach(&edges, child, parent),
                    "{edges:?} の {parent} → {child}"
                );
            }
        }
    }
}

#[test]
fn opens_each_surface_once_and_scans_each_edge_once() {
    let edges = table(&[
        (0, &[1, 7]),
        (1, &[0, 2]),
        (2, &[2]),
        (3, &[1, 9]),
        (4, &[]),
    ]);
    let surfaces: BTreeSet<u32> = edges
        .iter()
        .flat_map(|(&k, v)| std::iter::once(k).chain(v.iter().copied()))
        .collect();
    let edge_count: usize = edges.values().map(Vec::len).sum();
    assert_eq!(work_of(&edges), (surfaces.len(), edge_count));
}

/// 面 0 … `last` が次の面を指し、`ring` なら面 `last` が面 0 へ戻る。
fn chain(last: u32, ring: bool) -> BTreeMap<u32, Vec<u32>> {
    (0..=last)
        .map(|k| {
            let to = if k < last {
                vec![k + 1]
            } else if ring {
                vec![0]
            } else {
                vec![]
            };
            (k, to)
        })
        .collect()
}

#[test]
fn long_ring_and_chain_run_on_a_small_stack_in_linear_work() {
    const LAST: u32 = 9_999;
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn_scoped(s, || {
                let ring = chain(LAST, true);
                let c = cycle_classes(&ring);
                assert!(c.closes(LAST, 0));
                assert!(c.closes(0, 1));
                assert_eq!(work_of(&ring), (10_000, 10_000));

                let line = chain(LAST, false);
                let c = cycle_classes(&line);
                assert!(!c.closes(0, 1));
                assert!(!c.closes(LAST - 1, LAST));
                assert_eq!(work_of(&line), (10_000, 9_999));
            })
            .expect("スレッドを起こせる")
            .join()
            .expect("再帰しないので小さな積みであふれない");
    });
}
