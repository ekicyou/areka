use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use areka_emo_atlas::SetId;
use areka_parsers::package::ScopeBinds;
use areka_parsers::shell::{AliasOwner, LenderId, SortOrder, parse};

use super::{LenderFacts, LenderKey, Lenders};
use crate::lent_keys::{BulkRef, LentKeys};
use crate::surface_keys::SurfaceKeys;
use crate::world::{AssetColorSpace, EmoWorld};

const OWN: LenderId = LenderId(0);
const A: LenderId = LenderId(1);
const B: LenderId = LenderId(2);
const SURFACE_A: u32 = 1_000_000_011;
const SURFACE_B: u32 = 1_001_000_011;
const GATE_A: u32 = 3_000_000_000;
const GATE_B: u32 = 3_000_000_001;

fn facts(folder: &str, set: u32, asset_space: AssetColorSpace) -> LenderFacts {
    LenderFacts {
        key: LenderKey {
            borrower: ("home".into(), 0),
            lender: (folder.into(), 0),
        },
        set: SetId(set),
        asset_space,
        animation_sort: Some(SortOrder::Ascend),
        binds: ScopeBinds::default(),
        direct: true,
    }
}

/// 2 つの借り口が、どちらも自分の 11 番と着せ替え 10 番を貸す表。
fn two_lenders() -> Lenders {
    Lenders::new(
        "home".into(),
        vec![
            facts("a", 1, AssetColorSpace::Srgb),
            facts("b", 2, AssetColorSpace::Linear),
        ],
        BTreeMap::from([(SURFACE_A, (A, 11)), (SURFACE_B, (B, 11))]),
        BTreeMap::from([((A, 10), GATE_A), ((B, 10), GATE_B)]),
    )
}

#[test]
fn empty_table_keeps_gate_equal_to_animation() {
    let empty = Lenders::default();
    assert!(!empty.is_composite());
    for surface in [0, 11, SURFACE_A, u32::MAX] {
        for number in [0, 10, GATE_A, u32::MAX] {
            assert_eq!(empty.gate(surface, number), number);
            assert_eq!(empty.animation_of(surface, number), Some(number));
            assert_eq!(empty.animation_lender(surface, number), OWN);
        }
        assert_eq!(empty.lent(surface), None);
    }
    assert_eq!(empty.gate_of(OWN, 10), Some(10));
    assert!(empty.facts(OWN).is_none());
}

#[test]
fn lender_gate_and_animation_convert_both_ways() {
    let lenders = two_lenders();
    assert!(lenders.is_composite());
    for (surface, lender, gate, folder) in
        [(SURFACE_A, A, GATE_A, "a"), (SURFACE_B, B, GATE_B, "b")]
    {
        assert_eq!(lenders.lent(surface), Some((lender, 11)));
        assert_eq!(lenders.animation_lender(surface, 10), lender);
        assert_eq!(lenders.facts(lender).unwrap().key.lender.0, folder);
        assert_eq!(lenders.gate_of(lender, 10), Some(gate));
        assert_eq!(lenders.gate(surface, 10), gate);
        assert_eq!(lenders.animation_of(surface, gate), Some(10));
    }
    assert_eq!(lenders.lent(11), None);
    assert_eq!(lenders.gate(11, 10), 10);
    assert_eq!(lenders.animation_of(11, 10), Some(10));
    assert!(lenders.facts(OWN).is_none());
    assert!(lenders.facts(LenderId(3)).is_none());
}

#[test]
fn gate_of_another_lender_points_at_no_animation() {
    let lenders = two_lenders();
    let gates = BTreeSet::from([
        lenders.gate(11, 10),
        lenders.gate(SURFACE_A, 10),
        lenders.gate(SURFACE_B, 10),
    ]);
    assert_eq!(gates.len(), 3);
    assert_eq!(lenders.animation_of(SURFACE_A, 10), None);
    assert_eq!(lenders.animation_of(SURFACE_A, GATE_B), None);
    assert_eq!(lenders.animation_of(11, GATE_A), None);
}

/// 着せ替えの表に無い相手の番号は、同じ番号の自前の着せ替えで点かない。
#[test]
fn undeclared_lent_animation_gets_a_gate_nobody_wears() {
    let lenders = two_lenders();
    assert_eq!(lenders.gate_of(A, 20), None);
    let gate = lenders.gate(SURFACE_A, 20);
    assert_eq!(gate, u32::MAX);
    assert_eq!(lenders.animation_of(SURFACE_A, gate), None);
}

#[test]
fn composite_without_any_found_lender_is_still_composite() {
    let lenders = Lenders::new("home".into(), vec![], BTreeMap::new(), BTreeMap::new());
    assert!(lenders.is_composite());
    assert_eq!(lenders.gate(0, 10), 10);
}

#[test]
fn world_starts_with_the_empty_table_and_takes_table_and_keys_together() {
    let mut world = EmoWorld::build(&parse(""));
    world.set_asset_space(AssetColorSpace::Linear);
    assert!(!world.lenders().is_composite());
    assert_eq!(world.asset_spaces(), [AssetColorSpace::Linear]);
    assert_eq!(world.alias_snapshot(), SurfaceKeys::default());

    let lenders = Arc::new(two_lenders());
    let keys = LentKeys {
        known: BTreeSet::from([SURFACE_A]),
        shared_bulks: vec![BulkRef {
            prefix: "b/".into(),
            table: 0,
        }],
        ..LentKeys::default()
    };
    world.set_lenders(Arc::clone(&lenders), keys.clone());
    assert!(Arc::ptr_eq(world.lenders(), &lenders));
    assert_eq!(world.alias_snapshot().lent, keys);
    assert_eq!(
        world.asset_spaces(),
        [
            AssetColorSpace::Linear,
            AssetColorSpace::Srgb,
            AssetColorSpace::Linear
        ]
    );
}

#[test]
fn shared_owner_has_its_own_table() {
    let mut keys = SurfaceKeys::default();
    assert!(keys.insert(AliasOwner::Shared, "通常".into(), vec![3]));
    assert!(!keys.is_empty());
    assert_eq!(keys.shared_alias("通常"), Some(&[3][..]));
    assert_eq!(keys.character_alias(0, "通常"), None);
    assert_eq!(keys.surface_name("通常"), None);
}
