//! スコープごとの今の借り口（`ScopeStates` の子）。

use areka_emo_compose::{Renumbered, SurfaceRenumber};
use areka_parsers::shell::LenderId;
use dola::cue::ActorKey;

use super::{ScopeStates, Slot};

impl ScopeStates {
    /// `scope` の今の借り口（最後に出したシェルの面の借り口。まだ何も出していなければ合成シェル自身）。
    pub fn current_lender(&self, scope: &ActorKey) -> LenderId {
        self.surface_of(scope, Slot::Shell)
            .or_else(|| self.hidden_from.get(scope).copied())
            .and_then(|surface| self.static_binds.lenders().lent(surface))
            .map_or(LenderId::default(), |(lender, _)| lender)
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
