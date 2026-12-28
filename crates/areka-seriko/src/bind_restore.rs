//! ゴーストの読み直しをまたぐ着せ替え: 既定との差を持ち主ごとの名前へ直し、新しいシェルの表で同じ持ち主だけへ当てる。

use std::collections::BTreeSet;

use areka_emo_compose::{BindSet, LenderKey, Lenders};
use areka_parsers::shell::LenderId;
use dola::cue::ActorKey;

use super::{BindChoicePolicy, BindNamespace, BindResolver, DefaultBinds, scope_namespace};
use crate::output::DisplayCommand;
use crate::state::{BindApplyOutcome, DressNote, ScopeStates};

/// 読み直しの前の既定との差 1 件（`lender` が `None` なら自前）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DressCarry {
    pub lender: Option<LenderKey>,
    pub category: String,
    pub part: String,
    pub on: bool,
}

impl BindResolver {
    /// `scope` の着ている組 `worn` と既定 `defaults` の差を名前へ直す（着けた分が先・どちらも番号の昇順）。
    pub fn dress_diff(
        &self,
        defaults: &DefaultBinds,
        scope: &ActorKey,
        worn: &BindSet,
    ) -> Vec<DressCarry> {
        let Some(ns) = scope_namespace(scope) else {
            return Vec::new();
        };
        let base = defaults.for_scope(scope);
        let only_in = |a: &BindSet, b: &BindSet, on| -> Vec<(u32, bool)> {
            let ids = a.ids().iter().filter(|id| !b.contains(**id));
            ids.map(|id| (*id, on)).collect()
        };
        (only_in(worn, base, true).into_iter())
            .chain(only_in(base, worn, false))
            .filter_map(|(id, on)| {
                let (lender, (category, part)) = (self.owners())
                    .find_map(|lender| Some((lender, self.name_in(ns, lender, id)?)))?;
                Some(DressCarry {
                    lender: (defaults.lenders().facts(lender)).map(|facts| facts.key.clone()),
                    category: category.to_owned(),
                    part: part.to_owned(),
                    on,
                })
            })
            .collect()
    }

    /// `carry` の指すパーツの鍵（同じ持ち主か名前が無ければ `None`）。`lenders` はこの表を組んだ借り口の表。
    pub fn carried_key(
        &self,
        lenders: &Lenders,
        scope: &ActorKey,
        carry: &DressCarry,
    ) -> Option<u32> {
        let ns = scope_namespace(scope)?;
        self.carried_place(ns, lenders, carry).map(|(_, key)| key)
    }

    fn carried_place(
        &self,
        ns: BindNamespace,
        lenders: &Lenders,
        carry: &DressCarry,
    ) -> Option<(LenderId, u32)> {
        let lender = (self.owners()).find(|lender| {
            lenders.facts(*lender).map(|facts| &facts.key) == carry.lender.as_ref()
        })?;
        let key = self.resolve_in(ns, lender, &carry.category, &carry.part)?;
        Some((lender, key))
    }
}

/// `carried` を、書かれた持ち主だけに順に当て、今の表に名前の在る控え `notes` を戻す。着ける・外すの決まりは
/// [`super::apply_named_bind`] と同じ。面を出し直す指令を返す。
pub(crate) fn restore_dress(
    states: &mut ScopeStates,
    resolver: &BindResolver,
    scope: &ActorKey,
    carried: &[DressCarry],
    mut notes: Vec<DressNote>,
) -> Option<DisplayCommand> {
    let ns = scope_namespace(scope)?;
    let mut worn: BTreeSet<u32> = states.worn_binds(scope).ids().iter().copied().collect();
    for carry in carried {
        let Some((lender, key)) = resolver.carried_place(ns, states.lenders(), carry) else {
            tracing::warn!(scope = %scope, ?carry, "seriko: 戻す着せ替えの名前が無いので読み飛ばす");
            continue;
        };
        let policy = resolver.policy_in(ns, lender, &carry.category);
        if carry.on {
            if policy != BindChoicePolicy::Multiple {
                for part in resolver.parts_in(ns, lender, &carry.category) {
                    if let Some(other) = resolver.resolve_in(ns, lender, &carry.category, &part) {
                        worn.remove(&other);
                    }
                }
            }
            worn.insert(key);
        } else if policy == BindChoicePolicy::MustSelect && worn.contains(&key) {
            tracing::warn!(
                scope = %scope,
                category = %carry.category,
                part = %carry.part,
                id = key,
                "seriko: 戻す着せ替えのカテゴリが mustselect になったので外さない"
            );
        } else {
            worn.remove(&key);
        }
    }
    // 借り口の無いシェルは控えを持たない。
    notes.retain(|note| {
        let named = |lender| resolver.resolve_in(ns, lender, &note.category, &note.part);
        resolver.has_lenders() && resolver.owners().any(|lender| named(lender).is_some())
    });
    match states.redress(scope, BindSet::from_ids(worn), notes) {
        BindApplyOutcome::Changed(command) => Some(command),
        BindApplyOutcome::StateOnly | BindApplyOutcome::Unchanged => None,
    }
}

#[cfg(test)]
#[path = "bind_restore_tests.rs"]
mod tests;
