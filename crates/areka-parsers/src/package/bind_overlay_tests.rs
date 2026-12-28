use super::{ScopeBinds, overlay_binds};
use crate::package::BindGroupName;
use crate::shell::CollisionName;

fn binds(
    names: &[(u32, &str, &str)],
    default_on: &[u32],
    mustselect: &[&str],
    multiple: &[&str],
) -> ScopeBinds {
    let owned = |list: &[&str]| list.iter().map(|s| s.to_string()).collect();
    ScopeBinds {
        default_on: default_on.to_vec(),
        names: (names.iter().enumerate())
            .map(|(line, &(id, category, part))| BindGroupName {
                id,
                category: category.into(),
                part: part.into(),
                thumbnail: None,
                line: line + 1,
            })
            .collect(),
        mustselect: owned(mustselect),
        multiple: owned(multiple),
        ..ScopeBinds::default()
    }
}

#[test]
fn upper_default_wins_for_the_same_part() {
    let base = binds(
        &[(1, "服", "制服"), (2, "服", "私服"), (3, "頭", "帽子")],
        &[1, 3, 9],
        &[],
        &[],
    );
    let over = binds(&[(70, "服", "制服"), (71, "服", "私服")], &[71], &[], &[]);
    // 制服は外れ、私服は着く。上の表に無い帽子と、名前の無い 9 はそのまま。
    assert_eq!(overlay_binds(&base, &over).default_on, [3, 9, 2]);
}

#[test]
fn upper_options_win_only_for_categories_with_a_shared_part() {
    let base = binds(
        &[(1, "服", "制服"), (2, "頭", "帽子"), (3, "手", "本")],
        &[],
        &["服", "手"],
        &["頭"],
    );
    // 「手」は両方に在るが、同じパーツが無い。
    let over = binds(
        &[(5, "服", "制服"), (6, "頭", "帽子"), (7, "手", "傘")],
        &[],
        &["頭"],
        &["服", "手"],
    );
    let out = overlay_binds(&base, &over);
    assert_eq!(out.mustselect, ["手", "頭"]);
    assert_eq!(out.multiple, ["服"]);
}

#[test]
fn numbers_hover_and_the_set_of_names_stay_from_the_base() {
    let mut base = binds(&[(1, "服", "制服")], &[], &[], &[]);
    base.hover.insert(1, CollisionName::new("胸".into()));
    let mut over = binds(&[(8, "服", "制服"), (9, "服", "水着")], &[8, 9], &[], &[]);
    over.mustselect.push("靴".into());
    over.hover.insert(1, CollisionName::new("頭".into()));
    over.hover.insert(8, CollisionName::new("手".into()));
    let expected = ScopeBinds {
        default_on: vec![1],
        ..base.clone()
    };
    assert_eq!(overlay_binds(&base, &over), expected);
}

/// 同じパーツ名の番号が 2 つあるときは、名前で引ける後の行の番号だけが既定を持つ。
#[test]
fn a_part_with_two_numbers_is_decided_by_the_later_row() {
    let base = binds(&[(4, "服", "制服"), (2, "服", "制服")], &[4], &[], &[]);
    let on = binds(&[(7, "服", "制服"), (6, "服", "制服")], &[6], &[], &[]);
    let off = binds(&[(7, "服", "制服"), (6, "服", "制服")], &[7], &[], &[]);
    assert_eq!(overlay_binds(&base, &on).default_on, [2]);
    assert!(overlay_binds(&base, &off).default_on.is_empty());
}
