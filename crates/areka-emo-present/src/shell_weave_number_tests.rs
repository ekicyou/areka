//! 借りた番号と着せ替えの鍵の割り当ての決定論テスト。

use super::*;

fn set(values: &[u32]) -> BTreeSet<u32> {
    values.iter().copied().collect()
}

fn taking(surfaces: &[u32]) -> Taken {
    Taken {
        surfaces: set(surfaces),
        ..Taken::default()
    }
}

fn dressing(dresses: &[u32]) -> Taken {
    Taken {
        dresses: set(dresses),
        ..Taken::default()
    }
}

/// （借り口, 相手での番号, 割り当てた値）の並び。
fn rows(map: &BTreeMap<(LenderId, u32), u32>) -> Vec<(u32, u32, u32)> {
    map.iter().map(|(&(l, n), &to)| (l.0, n, to)).collect()
}

fn numbers(lenders: &[Taken], forbidden: &[u32]) -> Vec<(u32, u32, u32)> {
    let numbered = assign(lenders, &set(forbidden), &set(&[]));
    assert!(numbered.unfit.is_empty());
    rows(&numbered.numbers)
}

#[test]
fn a_number_is_the_place_of_the_lender_and_the_number_in_it() {
    let lenders = [taking(&[0, 11]), taking(&[11]), taking(&[11, 999_999])];
    assert_eq!(
        numbers(&lenders, &[]),
        [
            (1, 0, 1_000_000_000),
            (1, 11, 1_000_000_011),
            (2, 11, 1_001_000_011),
            (3, 11, 1_002_000_011),
            (3, 999_999, 1_002_999_999),
        ]
    );
    assert_eq!(
        assign(&lenders, &set(&[]), &set(&[])),
        assign(&lenders, &set(&[]), &set(&[]))
    );
}

#[test]
fn lenders_after_one_another_do_not_move_the_earlier_numbers() {
    // 見つからない相手は空の席を持つので、後ろの番号は変わらない。
    let full = numbers(&[taking(&[1]), taking(&[2]), taking(&[3])], &[]);
    let added = numbers(
        &[taking(&[1]), taking(&[2]), taking(&[3]), taking(&[1])],
        &[],
    );
    assert_eq!(added[..3], full[..]);
    let gone = numbers(&[taking(&[1]), Taken::default(), taking(&[3])], &[]);
    assert_eq!(gone, [full[0], full[2]]);
}

#[test]
fn what_cannot_take_its_own_place_is_packed_from_two_billion_in_order() {
    let lenders = [taking(&[5, 6, 1_000_000]), taking(&[1_000_000])];
    let forbidden = [1_000_000_005, 2_000_000_000, 2_000_000_002];
    assert_eq!(
        numbers(&lenders, &forbidden),
        [
            (1, 5, 2_000_000_001),
            (1, 6, 1_000_000_006),
            (1, 1_000_000, 2_000_000_003),
            (2, 1_000_000, 2_000_000_004),
        ]
    );
}

#[test]
fn the_thousand_and_first_lender_is_packed() {
    let lenders: Vec<_> = (0..1001).map(|_| taking(&[1])).collect();
    let all = numbers(&lenders, &[]);
    assert_eq!(all[999], (1000, 1, 1_999_000_001));
    assert_eq!(all[1000], (1001, 1, 2_000_000_000));
}

#[test]
fn what_does_not_fit_under_the_signed_maximum_is_left_out() {
    assert_eq!(SPILL, 2_000_000_000..=2_147_483_647);
    // 全部の空きは埋められないので、同じ手順を狭い空きで回す。
    let lenders = [taking(&[1_000_000, 1_000_001, 1_000_002]), taking(&[7])];
    let numbered = assign_within(
        &lenders,
        &set(&[]),
        &set(&[]),
        2_147_483_646..=2_147_483_647,
        MAX_BORROWED,
    );
    assert_eq!(
        rows(&numbered.numbers),
        [
            (1, 1_000_000, 2_147_483_646),
            (1, 1_000_001, 2_147_483_647),
            (2, 7, 1_001_000_007),
        ]
    );
    assert_eq!(numbered.unfit, [(LenderId(1), 1_000_002)]);
}

#[test]
fn what_is_past_the_limit_is_left_out_and_the_earlier_ones_keep_their_numbers() {
    let lenders = [taking(&[1, 2]), taking(&[3, 4]), taking(&[5])];
    let all = assign(&lenders, &set(&[]), &set(&[]));
    let cut = assign_within(&lenders, &set(&[]), &set(&[]), SPILL, 3);
    assert_eq!(rows(&cut.numbers), rows(&all.numbers)[..3]);
    assert_eq!(cut.unfit, [(LenderId(2), 4), (LenderId(3), 5)]);
    let exact = assign_within(&lenders, &set(&[]), &set(&[]), SPILL, 5);
    assert_eq!(exact, all);
}

#[test]
fn every_lender_gets_its_own_keys_past_the_own_dress_numbers() {
    let lenders = [dressing(&[9, 2]), Taken::default(), dressing(&[2])];
    let own = set(&[2, 3_000_000_001, u32::MAX]);
    let numbered = assign(&lenders, &set(&[]), &own);
    assert_eq!(
        rows(&numbered.gates),
        [
            (1, 2, 3_000_000_000),
            (1, 9, 3_000_000_002),
            (3, 2, 3_000_000_003),
        ]
    );
}
