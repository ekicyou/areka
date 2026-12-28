//! 着せ替えの表を 2 つ重ね、同じカテゴリ名とパーツ名には上の表の値を使う。

use std::collections::BTreeSet;

use super::model::ScopeBinds;

/// 着せ替えの表 `base` に `over` を重ねた写しを返す。
///
/// `over` に同じ (カテゴリ, パーツ) が在れば、そのパーツの `default` と、そのカテゴリの
/// `mustselect`・`multiple` を `over` の値にする。番号と `hover` は `base` のままで、
/// `over` にだけ在る名前は足さない。同じ (カテゴリ, パーツ) の番号が表の中に複数あれば、
/// 後の行の番号がそのパーツを代表する。
pub fn overlay_binds(base: &ScopeBinds, over: &ScopeBinds) -> ScopeBinds {
    let mut out = base.clone();
    let mut decided = BTreeSet::new();
    // 後の行から見て、各パーツの最初の番号にだけ既定を付ける。
    for name in base.names.iter().rev() {
        let (category, part) = (&name.category, &name.part);
        let Some(upper) = (over.names.iter()).rfind(|n| n.category == *category && n.part == *part)
        else {
            continue;
        };
        out.default_on.retain(|id| *id != name.id);
        if decided.insert((category, part)) && over.default_on.contains(&upper.id) {
            out.default_on.push(name.id);
        }
        set_member(
            &mut out.mustselect,
            category,
            over.mustselect.contains(category),
        );
        set_member(
            &mut out.multiple,
            category,
            over.multiple.contains(category),
        );
    }
    out
}

fn set_member(list: &mut Vec<String>, category: &String, member: bool) {
    list.retain(|c| c != category);
    if member {
        list.push(category.clone());
    }
}

#[cfg(test)]
#[path = "bind_overlay_tests.rs"]
mod tests;
