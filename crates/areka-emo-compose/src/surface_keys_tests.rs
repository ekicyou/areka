use std::collections::BTreeMap;

use areka_parsers::shell::AliasOwner;

use crate::lent_keys::{BulkRef, KeyTable, LentKeys};
use crate::surface_keys::SurfaceKeys;

#[test]
fn same_key_holds_different_ids_per_character() {
    let mut keys = SurfaceKeys::default();
    assert!(keys.insert(AliasOwner::Character(0), "通常".into(), vec![0]));
    assert!(keys.insert(AliasOwner::Character(1), "通常".into(), vec![10]));
    assert_eq!(keys.character_alias(0, "通常"), Some(&[0][..]));
    assert_eq!(keys.character_alias(1, "通常"), Some(&[10][..]));
    assert_eq!(keys.character_alias(2, "通常"), None);
}

#[test]
fn later_insert_wins_per_owner_and_keeps_order() {
    let mut keys = SurfaceKeys::default();
    keys.insert(AliasOwner::Character(0), "k".into(), vec![3, 1, 3]);
    keys.insert(AliasOwner::Character(0), "k".into(), vec![9, 2, 2]);
    keys.insert(AliasOwner::SurfaceName, "n".into(), vec![1]);
    keys.insert(AliasOwner::SurfaceName, "n".into(), vec![2]);
    assert_eq!(keys.character_alias(0, "k"), Some(&[9, 2, 2][..]));
    assert_eq!(keys.surface_name("n"), Some(&[2][..]));
    assert_eq!(keys.surface_name("k"), None);
    assert_eq!(keys.character_alias(0, "n"), None);
}

#[test]
fn from_names_map_builds_shared_names_only() {
    let map = BTreeMap::from([("a".to_string(), vec![4, 5])]);
    let keys = SurfaceKeys::from(map);
    assert_eq!(keys.surface_name("a"), Some(&[4, 5][..]));
    assert_eq!(keys.character_alias(0, "a"), None);
    assert!(!keys.is_empty());
    assert!(SurfaceKeys::default().is_empty());
}

/// 合成シェルでは、無い番号だけをそのキャラクターの別名（先頭の候補）・まとめ書きの順に直す。
#[test]
fn an_absent_initial_number_follows_the_characters_alias_then_the_bulk_rows() {
    let mut keys = SurfaceKeys::default();
    for (owner, key, ids) in [
        (AliasOwner::Character(1), "10", vec![70, 71]),
        (AliasOwner::Character(1), "0", vec![70]),
        (AliasOwner::Character(1), "13", vec![999]),
        (AliasOwner::SurfaceName, "12", vec![71]),
    ] {
        assert!(keys.insert(owner, key.into(), ids));
    }
    let written = keys.clone();
    keys.lent = LentKeys {
        known: [0, 70, 71, 80, 81].into(),
        scope_bulks: BTreeMap::from([(
            1,
            vec![BulkRef {
                prefix: String::new(),
                table: 0,
            }],
        )]),
        tables: [KeyTable {
            numbers: [(10, 80), (11, 81)].into(),
            aliases: BTreeMap::from([("14".to_owned(), vec![999])]),
            ..KeyTable::default()
        }]
        .into(),
        ..LentKeys::default()
    };

    for (character, number, want, why) in [
        (1, 0, 0, "在る番号は別名に勝つ"),
        (1, 10, 70, "別名の先頭がまとめ書きに勝つ"),
        (1, 11, 81, "まとめ書き"),
        (2, 10, 10, "ほかのキャラクターの表は引かない"),
        (1, 12, 12, "面の名前は引かない"),
        (1, 13, 13, "無い先は採らない"),
        (1, 14, 14, "まとめ書きの無い先は採らない"),
    ] {
        assert_eq!(keys.initial_surface(character, number), want, "{why}");
    }
    assert!(keys.insert(AliasOwner::Character(3), "通常".into(), vec![0]));
    keys.lent.scope_bulks.insert(4, Vec::new());
    let characters: std::collections::BTreeSet<u32> = keys.characters().collect();
    assert_eq!(characters, [1, 3, 4].into(), "別名かまとめ書きを持つ番号");
    assert_eq!(
        written.initial_surface(1, 10),
        10,
        "合成シェルでなければ直さない"
    );
}
