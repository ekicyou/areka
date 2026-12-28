use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use areka_emo_atlas::SetId;
use areka_parsers::package::ScopeBinds;
use areka_parsers::shell::{AliasOwner, LenderId, SortOrder, parse};

use super::{LenderFacts, LenderKey, Lenders};
use crate::lent_keys::{BulkRef, LentKeys};
use crate::surface_keys::{KeyAnswer, SurfaceKeys};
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
fn an_animation_added_to_a_borrowed_surface_belongs_to_the_composite_shell() {
    let lenders = two_lenders().with_writers(BTreeMap::from([((SURFACE_A, 20), OWN)]));
    assert_eq!(lenders.animation_lender(SURFACE_A, 20), OWN);
    assert_eq!(lenders.gate(SURFACE_A, 20), 20);
    assert_eq!(lenders.animation_of(SURFACE_A, 20), Some(20));
    // 相手のアニメーションと、ほかのサーフェスの同じ番号は変わらない。
    assert_eq!(lenders.animation_lender(SURFACE_A, 10), A);
    assert_eq!(lenders.animation_lender(SURFACE_B, 20), B);
    assert_eq!(lenders.lent(SURFACE_A), Some((A, 11)));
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
    assert_eq!(keys.character_alias(0, "通常"), None);
    assert_eq!(keys.surface_name("通常"), None);
    for character in [None, Some(0), Some(1)] {
        let answer = keys.resolve(character, "通常");
        assert_eq!(answer, KeyAnswer::Surface(3), "{character:?}");
    }
    // ほかの表に同じ鍵が在っても、上書きせずに先に引かれる。
    assert!(keys.insert(AliasOwner::Character(0), "通常".into(), vec![4]));
    assert!(keys.insert(AliasOwner::SurfaceName, "通常".into(), vec![5]));
    assert_eq!(keys.resolve(Some(0), "通常"), KeyAnswer::Surface(3));
}

/// 借りた面の上限の記録は `debug!` で、自前の面の「初めの 1 度」の `error!` を使い切らない。
#[test]
fn limits_reached_by_a_lent_surface_are_debug_and_leave_the_own_error() {
    use crate::hit_import::attach_hit_regions_limited;
    use crate::log_capture::capture_logs;
    use crate::plan::build_extents_limited;
    use crate::world::Records;

    // 7 番は `a` の 1 番、9 番は自前。どちらも当たり判定 2 つの 10 番を置く。
    let places = |id: u32| format!("surface{id}\n{{\nelement0,overlay,10,0,0\n}}\n");
    let text =
        places(7) + &places(9) + "surface10\n{\ncollision0,0,0,1,1,A\ncollision1,0,0,1,1,B\n}\n";
    let lenders = Arc::new(Lenders::new(
        "home".into(),
        vec![facts("a", 1, AssetColorSpace::Srgb)],
        BTreeMap::from([(7, (A, 1))]),
        BTreeMap::new(),
    ));
    let mut world = EmoWorld::build(&parse(&text));
    world.set_lenders(lenders, LentKeys::default());
    let atlas = areka_emo_atlas::AtlasTable::new(Vec::new(), Vec::new(), Vec::new());
    world.bind_atlas(&atlas, SetId(0));

    let regions = capture_logs(|| attach_hit_regions_limited(&mut world, Records::Emit, 1));
    let extents = capture_logs(|| {
        build_extents_limited(&world, &atlas, 1);
    });
    for (logs, lent, own) in [
        (
            &regions,
            "lender=\"a\" side=0 surface_id=1 ",
            "surface_id=9 ",
        ),
        (&extents, "lender=\"a\" side=0 root=1 ", "root=9 "),
    ] {
        let lines: Vec<&str> = logs.lines().collect();
        assert_eq!(lines.len(), 2, "{logs}");
        assert!(
            lines[0].starts_with("level=DEBUG") && lines[0].contains(lent),
            "{logs}"
        );
        assert!(
            lines[1].starts_with("level=ERROR") && lines[1].contains(own),
            "{logs}"
        );
    }
    let quiet = capture_logs(|| attach_hit_regions_limited(&mut world, Records::Quiet, 1));
    assert_eq!(quiet, "");
}
