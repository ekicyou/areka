//! スコープごとの着せ替えの名前の控えと、今の借り口（`ScopeStates` の子）。

use std::collections::BTreeMap;

use areka_emo_compose::{BindSet, Lenders, SurfaceRenumber};
use areka_parsers::shell::LenderId;
use dola::cue::ActorKey;

use super::{BindApplyOutcome, ScopeStates, Slot};

/// 名前の控え 1 件（操作したパーツか、ほかを着けて外れたパーツ）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DressNote {
    pub category: String,
    pub part: String,
    pub on: bool,
}

/// スコープ 1 つの着せ替えの全部（`worn` が `None` なら既定のまま・`notes` は操作の古い順で、同じ名前は 1 件）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScopeDress {
    pub worn: Option<BindSet>,
    pub notes: Vec<DressNote>,
}

impl ScopeStates {
    /// `scope` の今の借り口（最後に出したシェルの面の借り口。まだ何も出していなければ合成シェル自身）。
    pub fn current_lender(&self, scope: &ActorKey) -> LenderId {
        self.last_surface(scope)
            .and_then(|surface| self.static_binds.lenders().lent(surface))
            .map_or(LenderId::default(), |(lender, _)| lender)
    }

    /// 今のシェルの借り口の表。
    pub(crate) fn lenders(&self) -> &Lenders {
        self.static_binds.lenders()
    }

    /// `scope` の最後に出した面で、着せ替えの鍵 `key` が指すアニメーションを持ち主が書いているか。
    pub(crate) fn surface_carries(&self, scope: &ActorKey, key: u32) -> bool {
        (self.last_surface(scope)).is_some_and(|id| self.lenders().animation_of(id, key).is_some())
    }

    /// `scope` の着ている組を `worn` に替え、操作の結果 `notes` を順に控える（同じ名前の古い控えは消す）。
    pub(crate) fn redress(
        &mut self,
        scope: &ActorKey,
        worn: BindSet,
        notes: Vec<DressNote>,
    ) -> BindApplyOutcome {
        let noted = !notes.is_empty();
        let kept = &mut self.dress.entry(scope.clone()).or_default().notes;
        for note in notes {
            kept.retain(|old| (&old.category, &old.part) != (&note.category, &note.part));
            kept.push(note);
        }
        let outcome = self.commit_bind(scope, worn);
        // 組が替わったときは `commit_bind` が控えも写している。
        if noted && outcome == BindApplyOutcome::Unchanged {
            self.publish_worn();
        }
        outcome
    }

    /// `scope` の名前の控え（操作の古い順）。
    pub(crate) fn dress_notes(&self, scope: &ActorKey) -> &[DressNote] {
        self.dress.get(scope).map_or(&[], |dress| &dress.notes)
    }

    /// 隠れているスコープの隠れる前の面を、差し替えの後の番号へ直す（無くなった面は忘れる）。
    pub(super) fn renumber_hidden(&mut self, renumber: &SurfaceRenumber) {
        self.hidden_from
            .retain(|_, surface| match renumber.carried(*surface) {
                Some(to) => {
                    *surface = to;
                    true
                }
                None => false,
            });
    }

    /// `scope` の、最後に出したシェルの面（隠れている間も答える）。
    fn last_surface(&self, scope: &ActorKey) -> Option<u32> {
        self.surface_of(scope, Slot::Shell)
            .or_else(|| self.hidden_from.get(scope).copied())
    }

    /// 合成シェルなら、`scope` の最後に出した面を写しへ書く（借り口の無いシェルでは使い手が無い）。
    pub(super) fn publish_last_surface(&self, scope: &ActorKey) {
        if self.static_binds.lenders().is_composite()
            && let Some(surface) = self.last_surface(scope)
        {
            self.worn.note_surface(scope, surface);
        }
    }

    /// 合成シェルの、スコープごとの最後に出した面（合成シェルでなければ空）。
    pub(super) fn last_surfaces(&self) -> BTreeMap<ActorKey, u32> {
        if !self.static_binds.lenders().is_composite() {
            return BTreeMap::new();
        }
        (self.scopes.keys().chain(self.hidden_from.keys()))
            .filter_map(|scope| Some((scope.clone(), self.last_surface(scope)?)))
            .collect()
    }

    /// まだ面を出していない `scope` の、最後に出した面を `surface` にする（表示は変えない）。
    pub(crate) fn restore_last_surface(&mut self, scope: &ActorKey, surface: u32) {
        self.hidden_from.insert(scope.clone(), surface);
        self.publish_last_surface(scope);
    }
}

#[cfg(test)]
#[path = "state_dress_tests.rs"]
pub(crate) mod tests;
