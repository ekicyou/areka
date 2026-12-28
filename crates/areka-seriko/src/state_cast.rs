//! スコープに居る人の名札と、名前ごとのしまった着せ替え（`ScopeStates` の子）。

use std::collections::{BTreeMap, BTreeSet};

use dola::cue::ActorKey;

use super::{BindApplyOutcome, ScopeDress, ScopeStates};

/// 名札と、しまった着せ替え。
#[derive(Default)]
pub(super) struct Cast {
    /// 鍵が無い＝名札が付いたことの無い場所。`Some(名前)`＝居る。`None`＝空いた場所。鍵は減らさない。
    seats: BTreeMap<ActorKey, Option<String>>,
    /// 名前ごとのしまった着せ替え（居る人の名前は無い）。
    stowed: BTreeMap<String, ScopeDress>,
}

impl ScopeStates {
    /// `who` を `scope` に登場させて名札を付け替え、着せ替えを替えるならその中身を返す（まだ着せない）。
    #[cfg_attr(not(test), expect(dead_code))]
    pub(crate) fn enter(&mut self, who: &str, scope: &ActorKey) -> Option<ScopeDress> {
        let from = self.seat_of(who);
        if from.as_ref() == Some(scope) {
            return None;
        }
        if let Some(from) = from {
            self.vacate(&from, "enter");
        }
        self.vacate(scope, "enter");
        let (outcome, dress) = match self.cast.stowed.remove(who) {
            Some(dress) => ("restored", Some(dress)),
            None if self.cast.seats.contains_key(scope) => ("initial", Some(ScopeDress::default())),
            None => ("as_is", None),
        };
        self.cast.seats.insert(scope.clone(), Some(who.to_owned()));
        record("enter", who, scope, outcome);
        dress
    }

    /// `who` を居るスコープから退場させる。居なければ何も変えない。
    #[cfg_attr(not(test), expect(dead_code))]
    pub(crate) fn leave(&mut self, who: &str) {
        if let Some(scope) = self.seat_of(who) {
            self.vacate(&scope, "leave");
        }
    }

    /// 居る人を全員退場させる。
    #[cfg_attr(not(test), expect(dead_code))]
    pub(crate) fn leave_all(&mut self) {
        let scopes: Vec<_> = self.cast.seats.keys().cloned().collect();
        for scope in &scopes {
            self.vacate(scope, "leave");
        }
    }

    /// `scope` の着せ替えを丸ごと `dress` に替える。
    #[cfg_attr(not(test), expect(dead_code))]
    pub(crate) fn replace_dress(
        &mut self,
        scope: &ActorKey,
        dress: ScopeDress,
    ) -> BindApplyOutcome {
        let worn = self.worn_binds(scope).clone();
        let before = self.current_binds(scope).clone();
        self.dress.insert(scope.clone(), dress);
        self.recompute_visible(scope);
        self.publish_worn();
        if worn == *self.worn_binds(scope) {
            return BindApplyOutcome::Unchanged;
        }
        self.show_visible(scope, &before, true)
    }

    /// しまった着せ替えを全員分捨てる。名札と空いた場所の印は残す。
    pub(crate) fn discard_stowed(&mut self) {
        let count = std::mem::take(&mut self.cast.stowed).len();
        if count > 0 {
            tracing::info!(
                name = "actor",
                verb = "discard",
                count,
                dress = "discarded",
                "seriko: しまった着せ替えを捨てた"
            );
        }
    }

    /// `keep` に無いスコープに居る人を、着せ替えをしまって外す（そのスコープの着せ替えを捨てる前に呼ぶ）。
    pub(super) fn vacate_lost(&mut self, keep: &BTreeSet<ActorKey>) {
        let scopes: Vec<_> = self.cast.seats.keys().cloned().collect();
        for scope in scopes.iter().filter(|scope| !keep.contains(*scope)) {
            self.vacate(scope, "scope_lost");
        }
    }

    fn seat_of(&self, who: &str) -> Option<ActorKey> {
        (self.cast.seats.iter())
            .find(|(_, seated)| seated.as_deref() == Some(who))
            .map(|(scope, _)| scope.clone())
    }

    /// `scope` に居る人が在れば、着せ替えをその名前でしまい、空いた場所にする（`scope` の着せ替えは替えない）。
    fn vacate(&mut self, scope: &ActorKey, verb: &str) {
        let Some(who) = self.cast.seats.get_mut(scope).and_then(Option::take) else {
            return;
        };
        let dress = ScopeDress {
            // 既定はスコープごとに違う。`None` のまま持つと、移った先の既定に化ける。
            worn: Some(self.worn_binds(scope).clone()),
            notes: self.dress_notes(scope).to_vec(),
        };
        record(verb, &who, scope, "stowed");
        self.cast.stowed.insert(who, dress);
    }
}

fn record(verb: &str, who: &str, scope: &ActorKey, dress: &str) {
    tracing::info!(
        name = "actor",
        verb,
        who = ?who,
        scope = %scope,
        dress,
        "seriko: 名札を替えた"
    );
}
