//! 借り口が在るときの着せ替えの表（着せ替えの鍵で書き直した、相手の表の写し）。

use areka_emo_compose::Lenders;
use areka_parsers::package::{ScopeBinds, overlay_binds};
use areka_parsers::shell::LenderId;

/// `own` を自前の表に持つスコープの、借り口ごとの着せ替えの表（借り口 1 番から順）。番号はどれも着せ替えの鍵。
/// 直に借りた相手には、先に `own` の同じ名前の値を重ねる。
pub(super) fn lent_tables(lenders: &Lenders, own: &ScopeBinds) -> Vec<ScopeBinds> {
    (1..)
        .map(LenderId)
        .map_while(|lender| Some((lender, lenders.facts(lender)?)))
        .map(|(lender, facts)| {
            let binds = match facts.direct {
                true => overlay_binds(&facts.binds, own),
                false => facts.binds.clone(),
            };
            let key = |id| lenders.gate_of(lender, id);
            ScopeBinds {
                default_on: binds.default_on.into_iter().filter_map(key).collect(),
                names: (binds.names.into_iter())
                    .filter_map(|mut name| {
                        name.id = key(name.id)?;
                        Some(name)
                    })
                    .collect(),
                hover: (binds.hover.into_iter())
                    .filter_map(|(id, name)| Some((key(id)?, name)))
                    .collect(),
                ..binds
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "bind_lent_tests.rs"]
mod tests;
