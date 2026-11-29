//! 運行の値のフルキーの形の表を、SET 有効群の項目と突き合わせる試験。

use std::collections::BTreeSet;

use super::{SET_EFFECTIVE, SET_EFFECTIVE_FULL_KEYS};
use crate::pull::PullShape;

const WITHOUT_CANON_SET: &[&str] = &["seriko.cursor.name", "seriko.tooltip.name"];

#[test]
fn every_canon_set_effective_item_has_a_full_key_shape() {
    let covered: BTreeSet<&str> = SET_EFFECTIVE_FULL_KEYS
        .iter()
        .map(|(item, _)| *item)
        .collect();
    for (item, _) in SET_EFFECTIVE {
        if WITHOUT_CANON_SET.contains(item) {
            assert!(!covered.contains(item), "{item} は正典に SET の定めが無い");
        } else {
            assert!(covered.contains(item), "{item} にフルキーの形が無い");
        }
    }
}

#[test]
fn every_full_key_shape_belongs_to_a_set_effective_item() {
    let items: BTreeSet<&str> = SET_EFFECTIVE.iter().map(|(k, _)| *k).collect();
    for (item, shape) in SET_EFFECTIVE_FULL_KEYS {
        assert!(
            items.contains(item),
            "{shape} の項目 {item} が SET 有効群に無い"
        );
        assert!(
            shape.starts_with("currentghost."),
            "{shape} は currentghost の下にない"
        );
    }
}

#[test]
fn full_key_shapes_are_canonical_and_unique() {
    let mut seen = BTreeSet::new();
    for (_, shape) in SET_EFFECTIVE_FULL_KEYS {
        assert!(seen.insert(*shape), "{shape} が重複");
        let sample = shape.replace("(*)", "(0)").replace("char*", "char2");
        let canonical = PullShape::parse(&sample).expect("名前として読めない");
        assert_eq!(
            canonical.as_str(),
            shape.replace("char*", "char2"),
            "{shape} は正準の形でない"
        );
    }
}
