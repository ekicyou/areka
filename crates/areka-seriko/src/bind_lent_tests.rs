//! 借り口を含む着せ替えの表と既定の檻。
//!
//! 借り口は 3 つ（甲・乙＝直に借りた相手、丙＝相手の相手）。どの表も自前と同じ番号 10・11・12 を使い、
//! 鍵は甲が 1010〜・乙が 2010〜・丙が 3010〜。

use std::collections::BTreeMap;
use std::sync::Arc;

use areka_emo_compose::{
    AssetColorSpace, BindSet, EmoWorld, LenderFacts, LenderKey, Lenders, SetId,
};
use areka_parsers::package::{BindGroupDefaults, ScopeBinds};
use areka_parsers::shell::LenderId;
use dola::cue::ActorKey;
use dola::time::testing::at_ms;

use super::super::tests::groups_of;
use super::super::{BindChoicePolicy, BindNamespace, BindResolver, DefaultBinds, ScopeNames};
use crate::state::ScopeStates;
use crate::test_support::{capture_logs, count};
use crate::{AnimationTable, SurfaceTarget};

const A: LenderId = LenderId(1);
const B: LenderId = LenderId(2);
const C: LenderId = LenderId(3);

/// 相手の表。服は赤（10）と青（11）で赤を初めから着る。帽子（12）は `mustselect` で初めは着ない。
const LENT: &str = "charset,UTF-8\r\n\
    sakura.bindgroup10.name,服,赤\r\nsakura.bindgroup10.default,1\r\n\
    sakura.bindgroup11.name,服,青\r\nsakura.bindgroup12.name,帽子,麦わら\r\n\
    sakura.bindoption0.group,帽子,mustselect\r\nsakura.bindgroup12.hover,頭\r\n";

/// 自前の表。sakura は服の赤を着ず、青を着て、服を複数着けられる。kero は帽子だけを書く。
const OWN: &str = "charset,UTF-8\r\n\
    sakura.bindgroup12.name,服,赤\r\nsakura.bindgroup10.name,服,青\r\n\
    sakura.bindgroup10.default,1\r\nsakura.bindoption0.group,服,multiple\r\n\
    sakura.bindgroup11.name,小物,鈴\r\nsakura.bindgroup11.hover,腰\r\n\
    kero.bindgroup12.name,帽子,麦わら\r\nkero.bindgroup12.default,1\r\n";

fn table(shell: &str) -> ScopeBinds {
    groups_of(shell).remove(&0).expect("sakura の表が在る")
}

/// どれも `LENT` を持つ 3 つの借り口。
fn lenders() -> Arc<Lenders> {
    let facts = |(name, direct): (&str, bool)| LenderFacts {
        key: LenderKey {
            borrower: ("home".into(), 0),
            lender: (name.into(), 0),
        },
        set: SetId(1),
        asset_space: AssetColorSpace::default(),
        animation_sort: None,
        binds: table(LENT),
        direct,
    };
    let gates = [A, B, C]
        .into_iter()
        .flat_map(|lender| [10, 11, 12].map(|dress| ((lender, dress), lender.0 * 1000 + dress)));
    Arc::new(Lenders::new(
        "home".into(),
        [("甲", true), ("乙", true), ("丙", false)]
            .map(facts)
            .into(),
        [(100, (A, 0)), (200, (B, 0)), (300, (C, 0))].into(),
        gates.collect(),
    ))
}

fn worn(binds: &DefaultBinds, scope: &str) -> Vec<u32> {
    binds.for_scope(&ActorKey::from(scope)).ids().to_vec()
}

/// 空の借り口の表では、自前の番号だけの組・名前・hover になる。
#[test]
fn an_empty_lender_table_gives_the_own_values_only() {
    let groups = groups_of(OWN);
    let hover = groups[&0].hover.clone();
    let today = DefaultBinds {
        by_scope: [(0, BindSet::from_ids([10])), (1, BindSet::from_ids([12]))].into(),
        fallback: BindSet::default(),
        hover: [(0, hover)].into(),
        lent_hover: BTreeMap::new(),
        lenders: Arc::default(),
    };
    assert_eq!(DefaultBinds::with_lenders(&groups, Arc::default()), today);
    assert_eq!(DefaultBinds::from_groups(&groups), today);

    let today = BindResolver {
        sakura: ScopeNames::read(&groups[&0]),
        kero: ScopeNames::read(&groups[&1]),
        ..BindResolver::default()
    };
    let read = BindResolver::with_lenders(&groups, Arc::default());
    assert_eq!(read.sakura, today.sakura);
    assert_eq!(read.kero, today.kero);
    assert_eq!(read, BindResolver::from_groups(&groups));
    assert_eq!(read.resolve_in(BindNamespace::Sakura, A, "服", "赤"), None);
}

/// 既定は自前と全部の借り口の和。直に借りた相手だけが、そのスコープの自前の同じ名前の値に従う。
/// 自前の表に無いスコープは、相手の値のまま。
#[test]
fn defaults_join_every_lender_and_the_own_value_wins_for_direct_ones() {
    let binds = DefaultBinds::with_lenders(&groups_of(OWN), lenders());
    // 甲と乙は赤を脱いで青を着る。丙は自分の既定の赤のまま。
    assert_eq!(worn(&binds, "0"), [10, 1011, 2011, 3010]);
    // kero は帽子だけを決める。服は相手の既定のまま。
    assert_eq!(worn(&binds, "1"), [12, 1010, 1012, 2010, 2012, 3010]);
    for scope in ["2", "9"] {
        assert_eq!(worn(&binds, scope), [1010, 2010, 3010], "{scope}");
    }
    let only_lent = DefaultBinds::with_lenders(&BindGroupDefaults::new(), lenders());
    assert_eq!(worn(&only_lent, "0"), [1010, 2010, 3010]);
}

/// 名前は借り口ごとに自分の鍵へ解け、`mustselect`・`multiple` も直に借りた相手だけが自前の値に従う。
#[test]
fn names_and_policies_are_kept_per_lender() {
    use BindChoicePolicy::{Default, Multiple, MustSelect};
    let r = BindResolver::with_lenders(&groups_of(OWN), lenders());
    let own = LenderId::default();
    let (sakura, kero) = (BindNamespace::Sakura, BindNamespace::Kero);
    for (lender, red, bell) in [
        (own, Some(12), Some(11)),
        (A, Some(1010), None),
        (B, Some(2010), None),
        (C, Some(3010), None),
        (LenderId(4), None, None),
    ] {
        assert_eq!(r.resolve_in(sakura, lender, "服", "赤"), red, "{lender:?}");
        assert_eq!(r.resolve_in(sakura, lender, "小物", "鈴"), bell);
    }
    assert_eq!(r.resolve(sakura, "服", "赤"), Some(12));
    for (ns, lender, clothes, hat) in [
        (sakura, own, Multiple, Default),
        (sakura, A, Multiple, MustSelect),
        (sakura, C, Default, MustSelect),
        (kero, A, Default, Default),
        (kero, C, Default, MustSelect),
        (BindNamespace::Char(5), A, Default, MustSelect),
    ] {
        assert_eq!(r.policy_in(ns, lender, "服"), clothes, "{ns:?} {lender:?}");
        assert_eq!(r.policy_in(ns, lender, "帽子"), hat, "{ns:?} {lender:?}");
    }
    let absent = r.resolve_in(BindNamespace::Char(5), B, "服", "青");
    assert_eq!(absent, Some(2011), "自前の表に無いスコープ");
}

/// 相手の hover は相手の鍵を点け、同じ番号の自前の着せ替えを点けない。自前の hover も相手を点けない。
#[test]
fn a_lent_hover_lights_the_keys_of_the_lenders() {
    let binds = DefaultBinds::with_lenders(&groups_of(OWN), lenders());
    for (scope, region, lit) in [
        ("0", "頭", vec![1012, 2012, 3012]),
        ("7", "頭", vec![1012, 2012, 3012]),
        ("0", "腰", vec![11]),
        ("7", "腰", vec![]),
        ("0", "足", vec![]),
    ] {
        let key = ActorKey::from(scope);
        assert_eq!(
            binds.hover_groups(&key, region).collect::<Vec<_>>(),
            lit,
            "{scope} {region}"
        );
    }

    let scope = ActorKey::from("0");
    let mut states = ScopeStates::new(binds);
    states.apply(&scope, SurfaceTarget::Show(100));
    states.set_hover(&scope, Some("頭"), at_ms(0));
    let shown = states.current_binds(&scope);
    assert!(shown.contains(1012) && !shown.contains(12), "{shown:?}");
    states.set_hover(&scope, None, at_ms(1));
    assert!(!states.current_binds(&scope).contains(1012));
}

/// 使っていない相手の hover は、起動の検査で警告しない。自前の hover は今と同じに警告する。
#[test]
fn the_start_check_looks_at_own_hover_keys_only() {
    let world = EmoWorld::build(&areka_parsers::shell::parse("surface0\n{\n}\n"));
    let table = AnimationTable::from_world(&world);
    let binds = DefaultBinds::with_lenders(&groups_of(OWN), lenders());
    let logs = capture_logs(|| table.check_hover_keys(&binds));
    for event in [
        "hover_region_unknown",
        "hover_bindgroup_without_bind_animation",
    ] {
        assert_eq!(count(&logs, event), 1, "{logs:#?}");
    }
    assert_eq!(count(&logs, "group=11"), 2, "{logs:#?}");
}
