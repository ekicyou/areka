//! スコープごとの着せ替えの名前の控えと、今の借り口（`ScopeStates` の子）。

use areka_emo_compose::{BindSet, Renumbered, SurfaceRenumber};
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
        self.surface_of(scope, Slot::Shell)
            .or_else(|| self.hidden_from.get(scope).copied())
            .and_then(|surface| self.static_binds.lenders().lent(surface))
            .map_or(LenderId::default(), |(lender, _)| lender)
    }

    /// `scope` の着ている組を `worn` に替え、操作の結果 `notes` を順に控える（同じ名前の古い控えは消す）。
    pub(crate) fn redress(
        &mut self,
        scope: &ActorKey,
        worn: BindSet,
        notes: Vec<DressNote>,
    ) -> BindApplyOutcome {
        let outcome = self.commit_bind(scope, worn);
        let kept = &mut self.dress.entry(scope.clone()).or_default().notes;
        for note in notes {
            kept.retain(|old| (&old.category, &old.part) != (&note.category, &note.part));
            kept.push(note);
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
            .retain(|_, surface| match renumber.apply(*surface) {
                Renumbered::Same => true,
                Renumbered::To(to) => {
                    *surface = to;
                    true
                }
                Renumbered::Gone => false,
            });
    }
}

#[cfg(test)]
#[path = "state_dress_tests.rs"]
mod tests;
