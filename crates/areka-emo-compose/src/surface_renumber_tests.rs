use std::collections::BTreeMap;

use areka_emo_atlas::SetId;
use areka_parsers::package::ScopeBinds;
use areka_parsers::shell::LenderId;

use super::{Renumbered, SettledSurface, SurfaceRenumber};
use crate::lenders::{LenderFacts, LenderKey, Lenders};
use crate::world::AssetColorSpace;

/// 借り口 1 つ: 借りる側のフォルダ・相手のフォルダと側・（割り当てた番号, 相手での番号）の並び。
type Lent<'a> = (&'a str, &'a str, u32, &'a [(u32, u32)]);

fn table(home: &str, lenders: &[Lent]) -> Lenders {
    let mut facts = Vec::new();
    let mut surfaces = BTreeMap::new();
    for (index, &(borrower, lender, side, numbers)) in lenders.iter().enumerate() {
        let id = index as u32 + 1;
        facts.push(LenderFacts {
            key: LenderKey {
                borrower: (borrower.into(), 0),
                lender: (lender.into(), side),
            },
            set: SetId(id),
            asset_space: AssetColorSpace::Srgb,
            animation_sort: None,
            binds: ScopeBinds::default(),
            direct: borrower == home,
        });
        for &(assigned, number) in numbers {
            surfaces.insert(assigned, (LenderId(id), number));
        }
    }
    Lenders::new(home.into(), facts, surfaces, BTreeMap::new())
}

fn answers<const N: usize>(old: &Lenders, new: &Lenders, numbers: [u32; N]) -> [Renumbered; N] {
    let renumber = SurfaceRenumber::between(old, new);
    numbers.map(|number| renumber.apply(number))
}

use Renumbered::{Gone, Same, To};

#[test]
fn unchanged_table_keeps_every_number() {
    let old = table("home", &[("home", "a", 0, &[(100, 1), (101, 2)])]);
    assert_eq!(answers(&old, &old, [100, 101, 7]), [Same; 3]);
}

#[test]
fn added_lender_keeps_the_others() {
    let old = table("home", &[("home", "a", 0, &[(100, 1)])]);
    let new = table(
        "home",
        &[("home", "a", 0, &[(100, 1)]), ("home", "b", 0, &[(200, 1)])],
    );
    assert_eq!(answers(&old, &new, [100, 7]), [Same, Same]);
}

#[test]
fn removed_lender_loses_its_numbers() {
    let old = table(
        "home",
        &[("home", "a", 0, &[(100, 1)]), ("home", "b", 0, &[(200, 1)])],
    );
    let new = table("home", &[("home", "a", 0, &[(100, 1)])]);
    assert_eq!(answers(&old, &new, [100, 200, 7]), [Same, Gone, Same]);
}

#[test]
fn grown_numbers_follow_the_same_lender_surface() {
    let old = table("home", &[("home", "a", 0, &[(100, 1), (101, 3)])]);
    let new = table("home", &[("home", "a", 0, &[(100, 1), (101, 2), (102, 3)])]);
    assert_eq!(answers(&old, &new, [100, 101]), [Same, To(102)]);
}

#[test]
fn reordered_lenders_are_followed_by_key_not_by_position() {
    let old = table(
        "home",
        &[("home", "a", 0, &[(100, 1)]), ("home", "b", 0, &[(200, 1)])],
    );
    let new = table(
        "home",
        &[("home", "b", 0, &[(100, 1)]), ("home", "a", 0, &[(200, 1)])],
    );
    assert_eq!(answers(&old, &new, [100, 200]), [To(200), To(100)]);
}

#[test]
fn another_side_or_borrower_is_another_lender() {
    let old = table(
        "home",
        &[("home", "a", 0, &[(100, 1)]), ("mid", "c", 0, &[(200, 1)])],
    );
    let new = table(
        "home",
        &[
            ("home", "a", 1, &[(100, 1)]),
            ("other", "c", 0, &[(200, 1)]),
        ],
    );
    assert_eq!(answers(&old, &new, [100, 200]), [Gone, Gone]);
}

#[test]
fn another_composite_shell_drops_every_assigned_number() {
    let old = table("home", &[("home", "a", 0, &[(100, 1), (101, 2)])]);
    let new = table("next", &[("next", "a", 0, &[(100, 1), (101, 2)])]);
    assert_eq!(answers(&old, &new, [100, 101, 7]), [Gone, Gone, Same]);
}

#[test]
fn shared_nested_lender_does_not_cross_composite_shells() {
    let old = table("home", &[("mid", "leaf", 0, &[(100, 1)])]);
    let new = table("next", &[("mid", "leaf", 0, &[(100, 1)])]);
    assert_eq!(answers(&old, &new, [100]), [Gone]);
}

#[test]
fn ordinary_shells_keep_every_number() {
    let empty = Lenders::default();
    assert_eq!(answers(&empty, &empty, [0, 100, u32::MAX]), [Same; 3]);
}

#[test]
fn ordinary_to_composite_drops_only_colliding_own_numbers() {
    let new = table("home", &[("home", "a", 0, &[(100, 1)])]);
    assert_eq!(answers(&Lenders::default(), &new, [100, 7]), [Gone, Same]);
}

#[test]
fn composite_to_ordinary_drops_only_assigned_numbers() {
    let old = table("home", &[("home", "a", 0, &[(100, 1)])]);
    assert_eq!(answers(&old, &Lenders::default(), [100, 7]), [Gone, Same]);
}

#[test]
fn own_number_taken_by_a_new_assignment_is_gone() {
    let old = table("home", &[("home", "a", 0, &[(100, 1)])]);
    let new = table("home", &[("home", "a", 0, &[(100, 1), (7, 2)])]);
    assert_eq!(answers(&old, &new, [100, 7, 8]), [Same, Gone, Same]);
}

/// 引き継ぎは 1 度だけ辿る（番号が 100 → 101 → 102 とずれても、1 つ先で止まる）。
#[test]
fn settling_prefers_the_same_picture_then_the_first_existing_candidate() {
    let old = table("home", &[("home", "a", 0, &[(100, 1), (101, 3), (103, 9)])]);
    let new = table("home", &[("home", "a", 0, &[(101, 1), (102, 3)])]);
    let renumber = SurfaceRenumber::between(&old, &new);
    let settle = |current, candidates: &[u32]| {
        renumber.settle(current, candidates, |id| [0, 7, 101, 102].contains(&id))
    };
    let got = [
        settle(100, &[0]),
        settle(101, &[0]),
        settle(103, &[5, 7, 0]),
        settle(9, &[0]),
        settle(9, &[5]),
    ];
    use SettledSurface::{Carried, FellBack, Hidden};
    assert_eq!(
        got,
        [Carried(101), Carried(102), FellBack(7), FellBack(0), Hidden]
    );
}

/// 別のシェルでは、前の番号が切り替え先に在っても引き継がない。
#[test]
fn settling_in_another_shell_ignores_an_existing_assigned_number() {
    let old = table("home", &[("home", "a", 0, &[(100, 1)])]);
    let away = table("away", &[("away", "a", 0, &[(100, 1)])]);
    let settled = SurfaceRenumber::between(&old, &away).settle(100, &[0], |_| true);
    assert_eq!(settled, SettledSurface::FellBack(0));
}

/// 空の番号の集合は、合成シェルなら「面が 1 つも無い」、そうでなければ「材料が渡っていない」。
#[test]
fn an_empty_set_means_no_surface_only_for_a_composite_shell() {
    let composite = table("home", &[]);
    let ordinary = Lenders::default();
    let answers = [
        (&composite, &composite),
        (&composite, &ordinary),
        (&ordinary, &ordinary),
    ]
    .map(|(old, new)| {
        let renumber = SurfaceRenumber::between(old, new);
        (renumber.lacks_material(&[].into()), renumber.is_noop())
    });
    assert_eq!(answers, [(false, false), (true, true), (true, true)]);
}
