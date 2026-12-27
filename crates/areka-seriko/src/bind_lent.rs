//! 借り口が在るときの着せ替え: 着せ替えの鍵で書き直した相手の表と、1 つの操作を自前と全部の借り口へ当てる決まり。

use std::collections::{BTreeMap, BTreeSet};

use areka_emo_compose::{BindSet, Lenders};
use areka_parsers::package::{ScopeBinds, overlay_binds};
use areka_parsers::shell::LenderId;
use dola::cue::ActorKey;

use super::{
    AppliedBind, BindChoicePolicy, BindDirective, BindNamespace, BindResolver, NamedBindResult,
};
use crate::state::{BindApplyOutcome, DressNote, ScopeStates};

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

impl BindResolver {
    /// 借り口が 1 つでも在るか。
    pub(super) fn has_lenders(&self) -> bool {
        !self.lent_elsewhere.is_empty()
    }

    /// 着せ替えの持ち主: 自前（0）と全部の借り口。
    pub(super) fn owners(&self) -> impl Iterator<Item = LenderId> + use<> {
        (0..=self.lent_elsewhere.len() as u32).map(LenderId)
    }
}

/// [`super::apply_named_bind`] の、借り口が在るとき。
pub(super) fn apply_part(
    states: &mut ScopeStates,
    resolver: &BindResolver,
    ns: BindNamespace,
    scope: &ActorKey,
    category: &str,
    part: &str,
    on: bool,
) -> NamedBindResult {
    Dressing::new(states, resolver, ns, scope, category).apply_part(states, part, on)
}

/// [`super::apply_bind_directive`] の、借り口が在るとき。
pub(super) fn apply_directive(
    states: &mut ScopeStates,
    resolver: &BindResolver,
    ns: BindNamespace,
    scope: &ActorKey,
    directive: &BindDirective,
) -> Vec<AppliedBind> {
    let (category, part, on) = match directive {
        BindDirective::Apply { category, part, on } => (category, Some(part), Some(*on)),
        BindDirective::Toggle { category, part } => (category, Some(part), None),
        BindDirective::CategoryWide { category, on } => (category, None, *on),
        BindDirective::Malformed => return Vec::new(),
    };
    let dressing = Dressing::new(states, resolver, ns, scope, category);
    let parts = match part {
        Some(part) => vec![part.clone()],
        None => dressing.all_parts(),
    };
    if parts.is_empty() {
        return vec![dressing.row(String::new(), on.unwrap_or(true), NamedBindResult::NotFound)];
    }
    if let (None, Some(on)) = (part, on) {
        return dressing.apply_category(states, parts, on);
    }
    (parts.into_iter())
        .map(|part| {
            let on = on.unwrap_or_else(|| dressing.flipped(states, &part));
            let result = dressing.apply_part(states, &part, on);
            dressing.row(part, on, result)
        })
        .collect()
}

/// 1 つの表の組へ 1 つのパーツを当てた結果。
#[derive(Clone, Copy, Default)]
struct Put {
    changed: bool,
    /// `mustselect` なので外さなかった鍵。
    kept: Option<u32>,
}

/// 1 つのスコープの 1 つのカテゴリへの操作。
struct Dressing<'a> {
    resolver: &'a BindResolver,
    ns: BindNamespace,
    scope: &'a ActorKey,
    /// 今の借り口。
    shown: LenderId,
    category: &'a str,
}

impl<'a> Dressing<'a> {
    fn new(
        states: &ScopeStates,
        resolver: &'a BindResolver,
        ns: BindNamespace,
        scope: &'a ActorKey,
        category: &'a str,
    ) -> Self {
        Self {
            resolver,
            ns,
            scope,
            shown: states.current_lender(scope),
            category,
        }
    }

    fn row(&self, part: String, on: bool, result: NamedBindResult) -> AppliedBind {
        AppliedBind {
            category: self.category.to_owned(),
            part,
            on,
            result,
        }
    }

    /// 自前（0）と全部の借り口。
    fn lenders(&self) -> Vec<LenderId> {
        self.resolver.owners().collect()
    }

    fn key(&self, lender: LenderId, part: &str) -> Option<u32> {
        self.resolver
            .resolve_in(self.ns, lender, self.category, part)
    }

    fn policy(&self, lender: LenderId) -> BindChoicePolicy {
        self.resolver.policy_in(self.ns, lender, self.category)
    }

    fn parts(&self, lender: LenderId) -> Vec<String> {
        self.resolver.parts_in(self.ns, lender, self.category)
    }

    /// カテゴリのパーツ名の全部。今の借り口の書かれた順、残りは自前から借り口の順。
    fn all_parts(&self) -> Vec<String> {
        let mut parts = self.parts(self.shown);
        for part in self.lenders().into_iter().flat_map(|l| self.parts(l)) {
            if !parts.contains(&part) {
                parts.push(part);
            }
        }
        parts
    }

    /// 記録に書く鍵（今の借り口 → 自前 → 借り口の順で最初に在るもの）。どこにも無ければ `None`。
    /// 今の借り口にも、今の面に足された分にも無ければ `debug!` を残す。
    fn find(&self, states: &ScopeStates, part: &str) -> Option<u32> {
        if let Some(key) = self.key(self.shown, part) {
            return Some(key);
        }
        let keys = || (self.lenders().into_iter()).filter_map(|lender| self.key(lender, part));
        let key = keys().next()?;
        if keys().any(|key| states.surface_carries(self.scope, key)) {
            return Some(key);
        }
        tracing::debug!(
            event = "bind_not_in_shown_surface",
            scope = %self.scope,
            category = %self.category,
            part = %part,
            "seriko: 着せ替えの名前が今の面の出どころに無い——覚えておき、名前の在る面で効かせる"
        );
        Some(key)
    }

    /// 着脱を書かない形の着脱: 今の借り口 → 自前で見た今の着脱の反対、名前がどちらにも無ければ控えの反対、
    /// 控えも無ければ着ける。
    fn flipped(&self, states: &ScopeStates, part: &str) -> bool {
        let seen = self
            .key(self.shown, part)
            .or_else(|| self.key(LenderId::default(), part));
        let worn = match seen {
            Some(key) => states.worn_binds(self.scope).contains(key),
            None => (states.dress_notes(self.scope).iter())
                .find(|note| note.category == self.category && note.part == part)
                .is_some_and(|note| note.on),
        };
        !worn
    }

    fn apply_part(&self, states: &mut ScopeStates, part: &str, on: bool) -> NamedBindResult {
        let Some(id) = self.find(states, part) else {
            return NamedBindResult::NotFound;
        };
        let mut worn = self.worn(states);
        let mut notes = Vec::new();
        let put = self.put(&self.lenders(), part, on, &mut worn, &mut notes);
        let outcome = states.redress(self.scope, BindSet::from_ids(worn), notes);
        put.result(id, &outcome)
    }

    /// カテゴリの全部: 表ごとに、その表の書かれた順に 1 つずつ当てる（よその表には効かせない）。
    /// どの面が出ていても同じ集合になる。返す列は `parts` の順。
    fn apply_category(
        &self,
        states: &mut ScopeStates,
        parts: Vec<String>,
        on: bool,
    ) -> Vec<AppliedBind> {
        let mut worn = self.worn(states);
        let mut notes = Vec::new();
        let mut puts: BTreeMap<String, Put> = BTreeMap::new();
        for lender in self.lenders() {
            for part in self.parts(lender) {
                let put = self.put(&[lender], &part, on, &mut worn, &mut notes);
                let sum = puts.entry(part).or_default();
                sum.changed |= put.changed;
                sum.kept = sum.kept.or(put.kept);
            }
        }
        // 断られたかどうかは全部の表を見て決まる。着ていない所が足した控えを、ここで落とす。
        notes.retain(|note| !puts.get(&note.part).is_some_and(|put| put.refused()));
        let outcome = states.redress(self.scope, BindSet::from_ids(worn), notes);
        (parts.into_iter())
            .filter_map(|part| {
                let result = puts.get(&part)?.result(self.find(states, &part)?, &outcome);
                Some(self.row(part, on, result))
            })
            .collect()
    }

    fn worn(&self, states: &ScopeStates) -> BTreeSet<u32> {
        states
            .worn_binds(self.scope)
            .ids()
            .iter()
            .copied()
            .collect()
    }

    /// `targets` の表へ `part` の着脱を 1 度当て、外れた名前と `part` を `notes` に足す。
    /// `mustselect` に断られてどこも変わらなければ足さない。
    fn put(
        &self,
        targets: &[LenderId],
        part: &str,
        on: bool,
        worn: &mut BTreeSet<u32>,
        notes: &mut Vec<DressNote>,
    ) -> Put {
        let before = worn.clone();
        let mut kept = None;
        let mut replaced: BTreeSet<String> = BTreeSet::new();
        let holders = (targets.iter()).filter_map(|&l| Some((l, self.key(l, part)?)));
        for (lender, key) in holders {
            let policy = self.policy(lender);
            if on {
                if policy != BindChoicePolicy::Multiple {
                    let others = self.parts(lender).into_iter().filter(|p| p != part);
                    let others: Vec<String> = others.collect();
                    self.take_off(lender, &others, worn);
                    replaced.extend(others);
                }
                worn.insert(key);
            } else if policy == BindChoicePolicy::MustSelect && worn.contains(&key) {
                kept = kept.or(Some(key));
            } else {
                worn.remove(&key);
            }
        }
        // 名前を持つ所のうち `Default` の所は、もう外し終えている。
        for &lender in targets {
            if self.policy(lender) == BindChoicePolicy::Default {
                self.take_off(lender, &replaced, worn);
            }
        }
        let put = Put {
            changed: *worn != before,
            kept,
        };
        if !put.refused() {
            let off = replaced.into_iter().map(|part| (part, false));
            notes.extend(
                off.chain([(part.to_owned(), on)])
                    .map(|(part, on)| DressNote {
                        category: self.category.to_owned(),
                        part,
                        on,
                    }),
            );
        }
        put
    }

    fn take_off<'p>(
        &self,
        lender: LenderId,
        parts: impl IntoIterator<Item = &'p String>,
        worn: &mut BTreeSet<u32>,
    ) {
        for key in parts.into_iter().filter_map(|part| self.key(lender, part)) {
            worn.remove(&key);
        }
    }
}

impl Put {
    /// `mustselect` に断られて、どこも変わらなかったか。
    fn refused(self) -> bool {
        !self.changed && self.kept.is_some()
    }

    /// 操作の結果。`id` は名前の鍵、`outcome` は操作の全部を 1 度に書いた結果。
    fn result(self, id: u32, outcome: &BindApplyOutcome) -> NamedBindResult {
        if let (false, Some(id)) = (self.changed, self.kept) {
            return NamedBindResult::MustSelectKept { id };
        }
        let outcome = match self.changed {
            true => outcome.clone(),
            false => BindApplyOutcome::Unchanged,
        };
        NamedBindResult::Applied { id, outcome }
    }
}

#[cfg(test)]
#[path = "bind_lent_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "bind_lent_apply_tests.rs"]
mod apply_tests;
