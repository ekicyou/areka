//! 着せ替えの一覧の値: スコープの今の借り口の表と、自前のそのスコープの表を 1 本にまとめる。

use std::collections::BTreeSet;

use areka_parsers::shell::LenderId;
use dola::cue::ActorKey;

use crate::{BindChoicePolicy, BindResolver, ScopeStates, scope_namespace};

/// 着せ替えの一覧の 1 件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DressItem {
    pub category: String,
    pub part: String,
    pub policy: BindChoicePolicy,
    pub worn: bool,
}

/// `scope` の着せ替えの一覧を返す（今の借り口の書かれた順、続けて自前の残り。同じ名前は 1 件）。
pub fn dress_list(
    resolver: &BindResolver,
    states: &ScopeStates,
    scope: &ActorKey,
) -> Vec<DressItem> {
    let Some(ns) = scope_namespace(scope) else {
        return Vec::new();
    };
    let worn = states.worn_binds(scope);
    let mut listed = BTreeSet::new();
    // 今の借り口が自前のときは同じ表を 2 度見るが、同じ名前は落ちる。
    [states.current_lender(scope), LenderId::default()]
        .into_iter()
        .flat_map(|lender| {
            let names = resolver.written_in(ns, lender);
            names.map(move |name| (lender, name))
        })
        .filter(|&(_, name)| listed.insert(name))
        .filter_map(|(lender, (category, part))| {
            let key = resolver.resolve_in(ns, lender, category, part)?;
            Some(DressItem {
                category: category.to_owned(),
                part: part.to_owned(),
                policy: resolver.policy_in(ns, lender, category),
                worn: worn.contains(key),
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "bind_list_tests.rs"]
mod tests;
