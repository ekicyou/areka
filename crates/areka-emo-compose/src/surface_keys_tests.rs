use std::collections::BTreeMap;

use areka_parsers::shell::AliasOwner;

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
