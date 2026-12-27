//! `\s` の鍵を引く順・まとめ書き・輪の決定論テスト（手組みの表）。

use areka_parsers::shell::AliasOwner;

use super::*;
use crate::surface_keys::{KeyAnswer, SurfaceKeys};
use KeyAnswer::{Hide, Surface, Unresolved};

const LENT_1: u32 = 1_000_000_001;
const LENT_2: u32 = 1_000_000_002;

fn names(entries: &[(&str, u32)]) -> BTreeMap<String, Vec<u32>> {
    entries
        .iter()
        .map(|(key, id)| (key.to_string(), vec![*id]))
        .collect()
}

fn bulk(prefix: &str, table: usize) -> BulkRef {
    BulkRef {
        prefix: prefix.into(),
        table,
    }
}

fn empty_table() -> KeyTable {
    KeyTable {
        shared: BTreeMap::new(),
        aliases: BTreeMap::new(),
        names: BTreeMap::new(),
        numbers: BTreeMap::new(),
        bulks: Vec::new(),
    }
}

fn numbers(entries: &[(u32, u32)]) -> KeyTable {
    KeyTable {
        numbers: entries.iter().copied().collect(),
        ..empty_table()
    }
}

fn keys(rows: &[(AliasOwner, &str, &[u32])], lent: LentKeys) -> SurfaceKeys {
    let mut keys = SurfaceKeys::default();
    for (owner, key, ids) in rows {
        assert!(keys.insert(*owner, key.to_string(), ids.to_vec()));
    }
    keys.lent = lent;
    keys
}

/// 頭の無い表のまとめ書きだけを持つ鍵の表。
fn shared(bulks: Vec<BulkRef>, tables: Vec<KeyTable>) -> SurfaceKeys {
    let lent = LentKeys {
        shared_bulks: bulks,
        tables: tables.into(),
        ..LentKeys::default()
    };
    keys(&[], lent)
}

/// 数字の鍵 `5` に全部の段が答えを持つ表から、勝った段を 1 つずつ外していく。
#[test]
fn each_step_wins_over_all_later_steps() {
    let mut rows: Vec<(AliasOwner, &str, &[u32])> = vec![
        (AliasOwner::Shared, "5", &[1]),
        (AliasOwner::Character(0), "5", &[2]),
        (AliasOwner::SurfaceName, "5", &[3]),
    ];
    let mut lent = LentKeys {
        known: BTreeSet::from([5]),
        shared_bulks: vec![],
        scope_bulks: BTreeMap::from([(0, vec![bulk("", 0)])]),
        tables: [numbers(&[(5, LENT_1)])].into(),
    };
    for expected in [1, 2, 3] {
        assert_eq!(
            keys(&rows, lent.clone()).resolve(Some(0), "5"),
            Surface(expected)
        );
        rows.remove(0);
    }
    assert_eq!(keys(&[], lent.clone()).resolve(Some(0), "5"), Surface(5));
    lent.known.clear();
    assert_eq!(
        keys(&[], lent.clone()).resolve(Some(0), "5"),
        Surface(LENT_1)
    );
    lent.scope_bulks.clear();
    assert_eq!(keys(&[], lent).resolve(Some(0), "5"), Surface(5));
}

#[test]
fn minus_one_hides_before_every_table() {
    let lent = LentKeys {
        scope_bulks: BTreeMap::from([(0, vec![bulk("", 0)])]),
        tables: [KeyTable {
            aliases: names(&[("-1", LENT_1)]),
            ..empty_table()
        }]
        .into(),
        ..LentKeys::default()
    };
    let keys = keys(&[(AliasOwner::Shared, "-1", &[1])], lent);
    assert_eq!(keys.resolve(Some(0), "-1"), Hide);
    assert_eq!(keys.resolve(Some(0), "-01"), Hide);
}

#[test]
fn shared_alias_answers_for_every_character_by_spelling() {
    let keys = keys(
        &[
            (AliasOwner::Shared, "さくら/微笑み", &[LENT_1, 7]),
            (AliasOwner::Shared, "二度", &[8]),
            (AliasOwner::Shared, "二度", &[9]),
            (AliasOwner::Shared, "空", &[]),
            (AliasOwner::SurfaceName, "空", &[4]),
        ],
        LentKeys::default(),
    );
    for character in [Some(0), Some(1), Some(7), None] {
        assert_eq!(keys.resolve(character, "さくら/微笑み"), Surface(LENT_1));
        assert_eq!(keys.resolve(character, "二度"), Surface(9));
        assert_eq!(keys.resolve(character, "空"), Surface(4));
        assert_eq!(keys.resolve(character, "微笑み"), Unresolved);
        assert_eq!(keys.resolve(character, "さくら"), Unresolved);
    }
}

#[test]
fn assigned_number_returns_to_itself_for_every_character() {
    let lent = LentKeys {
        known: BTreeSet::from([0, LENT_1]),
        scope_bulks: BTreeMap::from([(0, vec![bulk("", 0)]), (1, vec![bulk("", 0)])]),
        tables: [numbers(&[(0, LENT_2), (LENT_1, LENT_2)])].into(),
        ..LentKeys::default()
    };
    let keys = keys(&[], lent);
    for character in [Some(0), Some(1), Some(2), None] {
        assert_eq!(
            keys.resolve(character, &LENT_1.to_string()),
            Surface(LENT_1)
        );
    }
}

#[test]
fn number_found_nowhere_answers_as_without_bulks() {
    let keys = keys(
        &[],
        LentKeys {
            known: BTreeSet::from([0]),
            scope_bulks: BTreeMap::from([(0, vec![bulk("", 0)])]),
            tables: [numbers(&[(5, LENT_1)])].into(),
            ..LentKeys::default()
        },
    );
    assert_eq!(keys.resolve(Some(0), "9"), Surface(9));
    assert_eq!(keys.resolve(Some(0), "-2"), Unresolved);
    assert_eq!(keys.resolve(Some(0), "4294967296"), Unresolved);
    assert_eq!(keys.resolve(Some(0), "無い"), Unresolved);
    // スコープのまとめ書きは、ほかのキャラクターには効かない。
    assert_eq!(keys.resolve(Some(1), "5"), Surface(5));
    assert_eq!(keys.resolve(None, "5"), Surface(5));
}

#[test]
fn bulk_rows_are_tried_shared_first_then_in_written_order() {
    let lent = LentKeys {
        shared_bulks: vec![bulk("a/", 0), bulk("a/", 1), bulk("a/b", 2)],
        scope_bulks: BTreeMap::from([(0, vec![bulk("a/", 3), bulk("", 4)])]),
        tables: [
            KeyTable {
                names: names(&[("b1", 10)]),
                ..empty_table()
            },
            KeyTable {
                names: names(&[("b1", 11), ("b2", 12)]),
                ..empty_table()
            },
            numbers(&[(1, 21), (2, 22), (3, 23)]),
            KeyTable {
                names: names(&[("b1", 31), ("b2", 32), ("b3", 33), ("b4", 34)]),
                ..empty_table()
            },
            KeyTable {
                names: names(&[("a/b4", 44), ("a/b5", 45)]),
                ..empty_table()
            },
        ]
        .into(),
        ..LentKeys::default()
    };
    let keys = keys(&[], lent);
    for (key, id) in [
        ("a/b1", 10),
        ("a/b2", 12),
        ("a/b3", 23),
        ("a/b4", 34),
        ("a/b5", 45),
    ] {
        assert_eq!(keys.resolve(Some(0), key), Surface(id), "{key}");
    }
    assert_eq!(keys.resolve(Some(1), "a/b4"), Unresolved);
}

/// 相手の表の中でも、勝った段を 1 つずつ外して順を見る。
#[test]
fn lender_table_uses_the_same_order() {
    let mut table = KeyTable {
        shared: names(&[("5", 1)]),
        aliases: names(&[("5", 2)]),
        names: names(&[("5", 3)]),
        numbers: BTreeMap::from([(5, 4)]),
        bulks: vec![bulk("", 1)],
    };
    let answer = |table: &KeyTable| {
        shared(vec![bulk("m/", 0)], vec![table.clone(), numbers(&[(5, 6)])]).resolve(Some(0), "m/5")
    };
    assert_eq!(answer(&table), Surface(1));
    table.shared = BTreeMap::from([("5".into(), vec![])]);
    assert_eq!(answer(&table), Surface(2));
    table.aliases.clear();
    assert_eq!(answer(&table), Surface(3));
    table.names.clear();
    assert_eq!(answer(&table), Surface(4));
    table.numbers.clear();
    assert_eq!(answer(&table), Surface(6));
    table.bulks.clear();
    assert_eq!(answer(&table), Unresolved);
}

/// 先の行の相手が、その先のまとめ書きで見つけた答えは、後の行より勝つ。
#[test]
fn earlier_row_wins_through_its_own_bulk_rows() {
    let through = KeyTable {
        bulks: vec![bulk("x", 2)],
        ..empty_table()
    };
    let keys = shared(
        vec![bulk("m/", 0), bulk("m/", 1)],
        vec![
            through,
            KeyTable {
                names: names(&[("x1", 11)]),
                ..empty_table()
            },
            numbers(&[(1, 10)]),
        ],
    );
    assert_eq!(keys.resolve(None, "m/x1"), Surface(10));
}

#[test]
fn rows_inside_a_lender_table_are_tried_in_written_order() {
    let table = KeyTable {
        bulks: vec![bulk("n/", 1), bulk("n/", 2)],
        ..empty_table()
    };
    let keys = shared(
        vec![bulk("m/", 0)],
        vec![table, numbers(&[(1, 10)]), numbers(&[(1, 11), (2, 12)])],
    );
    assert_eq!(keys.resolve(None, "m/n/1"), Surface(10));
    assert_eq!(keys.resolve(None, "m/n/2"), Surface(12));
}

#[test]
fn rest_of_minus_one_is_nothing_at_every_depth() {
    let table = KeyTable {
        shared: names(&[("-1", LENT_1), ("-01", LENT_1)]),
        bulks: vec![bulk("n/", 0)],
        ..empty_table()
    };
    let keys = shared(vec![bulk("m/", 0)], vec![table]);
    for key in ["m/-1", "m/-01", "m/n/-1"] {
        assert_eq!(keys.resolve(Some(0), key), Unresolved, "{key}");
    }
}

#[test]
fn number_absent_from_the_lender_is_not_found() {
    let keys = shared(vec![bulk("m/", 0)], vec![numbers(&[(1, LENT_1)])]);
    assert_eq!(keys.resolve(None, "m/1"), Surface(LENT_1));
    assert_eq!(keys.resolve(None, &format!("m/{LENT_1}")), Unresolved);
    // 番号の読み方も、単体のときと同じ。
    assert_eq!(keys.resolve(None, "m/01"), Surface(LENT_1));
    assert_eq!(keys.resolve(None, "m/"), Unresolved);
}

/// 残りの字が変わらない輪: 戻る参照だけが消え、輪の外の行は引ける。
#[test]
fn cycle_without_shrinking_refuses_only_the_returning_reference() {
    let first = KeyTable {
        bulks: vec![bulk("", 1)],
        ..empty_table()
    };
    let second = KeyTable {
        bulks: vec![bulk("", 0), bulk("", 1), bulk("", 2)],
        ..empty_table()
    };
    let keys = shared(
        vec![bulk("m/", 0)],
        vec![first, second, numbers(&[(1, LENT_1)])],
    );
    assert_eq!(keys.resolve(None, "m/1"), Surface(LENT_1));
    assert_eq!(keys.resolve(None, "m/2"), Unresolved);
}

/// 残りの字が短くなる輪: 同じ表へ戻っても、残りの字が違えば引く。
#[test]
fn cycle_that_shrinks_the_key_is_followed_to_the_end() {
    let table = KeyTable {
        numbers: BTreeMap::from([(1, LENT_1)]),
        bulks: vec![bulk("a", 0)],
        ..empty_table()
    };
    let keys = shared(vec![bulk("m/", 0)], vec![table]);
    assert_eq!(keys.resolve(None, "m/aaa1"), Surface(LENT_1));
    assert_eq!(keys.resolve(None, "m/aaa2"), Unresolved);
    let long = format!("m/{}1", "a".repeat(100_000));
    assert_eq!(keys.resolve(None, &long), Surface(LENT_1));
}

/// 互いを全部指し合う表でも、道の数だけ引き直さない。
#[test]
fn fully_connected_tables_finish() {
    let count = 40;
    let table = KeyTable {
        bulks: (0..count).map(|n| bulk("", n)).collect(),
        ..empty_table()
    };
    let keys = shared(vec![bulk("m/", 0)], vec![table; count]);
    assert_eq!(keys.resolve(None, "m/1"), Unresolved);
}
