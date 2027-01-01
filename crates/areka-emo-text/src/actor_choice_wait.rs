//! actor の子: 選択肢の待ちの状態（次の追記の台本へ引き継ぐ間も含む）と、選択肢を済みにする口・押したアンカーの飛び先を覚える口。

use dola::cue::ActorKey;
use tracing::debug;

use super::{TextLayerRuntime, is_settled_ordinal};
use crate::place::PlaceKey;

/// 選択肢の待ちの状態。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ChoiceWait {
    /// 待っていない（押下を受けない）。
    #[default]
    Closed,
    /// 今のトークが選択待ちに入った。
    Open,
    /// 待ちを次の追記の台本へ引き継いだ（その先渡しがまだ届いていない）。
    Kept,
    /// 引き継いだ追記の台本を再生している。
    Appending,
    /// 選ばれた。`carried` は、待ちを引き継いだ先の先渡しがまだ届いていない
    /// （＝次に来るトークの終わりは前のトークの物）。
    Spent { carried: bool },
}

impl TextLayerRuntime {
    /// 押下の口: ふつうの待ちなら押した場所、引き継いだ待ちなら全部の場所の選択肢を済みにし、
    /// 当たり行の写しと強調から済んだ選択肢をその場で外す（提示を待たない・`Clear` と同じ原子性）。
    /// 待っていない間は何もしない（kanade が捨てる押下なので、押し直せるまま残す）。
    pub fn settle_choices_at(&mut self, place: &PlaceKey) {
        match self.choice_wait {
            ChoiceWait::Closed => {
                debug!(actor = %place.actor, "選択待ちの前の押下——選択肢を済みにしない（押し直せるまま）");
            }
            ChoiceWait::Open => {
                self.choice_wait = ChoiceWait::Spent { carried: false };
                self.settle_place(place);
            }
            ChoiceWait::Spent { .. } => self.settle_place(place),
            // 追記の字が続く間はトークの終わりが来ないので、ほかの場所もここで済みにする。
            ChoiceWait::Kept | ChoiceWait::Appending => {
                self.choice_wait = ChoiceWait::Spent {
                    carried: self.choice_wait == ChoiceWait::Kept,
                };
                self.settle_all_choices();
            }
        }
    }

    /// 押したアンカーの飛び先を覚える（新しいときだけ `debug!` を残す）。
    pub fn mark_anchor_visited(&mut self, id: &str, references: &[String]) {
        if self.visited_anchors.insert(id, references) {
            debug!(id = %id, references = ?references, "押した飛び先を覚えた");
        }
    }

    /// 飛び先を覚えているか。
    pub fn anchor_visited(&self, id: &str, references: &[String]) -> bool {
        self.visited_anchors.contains(id, references)
    }

    /// 選択待ちの始まり。押下と行き違って後から着いたなら、選ばれた後のまま。
    pub(super) fn note_choice_wait_began(&mut self) {
        if !matches!(self.choice_wait, ChoiceWait::Spent { .. }) {
            self.choice_wait = ChoiceWait::Open;
        }
    }

    /// 待ちを次の追記の台本へ引き継ぐ。押下と行き違ったなら、引き継がずに全部を済みにする。
    pub(super) fn note_choice_wait_kept(&mut self) {
        match self.choice_wait {
            ChoiceWait::Closed => {}
            ChoiceWait::Open | ChoiceWait::Kept | ChoiceWait::Appending => {
                self.choice_wait = ChoiceWait::Kept;
            }
            ChoiceWait::Spent { .. } => {
                self.choice_wait = ChoiceWait::Spent { carried: true };
                self.settle_all_choices();
            }
        }
    }

    /// 引き継ぐはずだった待ちの終わり。待ちが無いときにも届くので、そのときは何も変えない。
    pub(super) fn note_choice_wait_dropped(&mut self) {
        if self.choice_wait != ChoiceWait::Closed {
            self.close_choice_wait();
        }
    }

    /// トークの終わり。引き継ぎの途中なら前のトークの終わりなので、待ちを閉じない。
    pub(super) fn end_talk_choice_wait(&mut self) {
        if !matches!(
            self.choice_wait,
            ChoiceWait::Kept | ChoiceWait::Spent { carried: true }
        ) {
            self.close_choice_wait();
        }
    }

    /// 次のトークの先渡し。引き継いだ待ちは、追記の台本（`append`）のときだけ続く。
    pub(super) fn next_talk_choice_wait(&mut self, append: bool) {
        match self.choice_wait {
            ChoiceWait::Kept | ChoiceWait::Appending if append => {
                self.choice_wait = ChoiceWait::Appending;
            }
            ChoiceWait::Spent { .. } if append => {
                self.choice_wait = ChoiceWait::Spent { carried: false };
            }
            _ => self.close_choice_wait(),
        }
    }

    /// 選ばれた後に届いた選択肢を、着いたときに済みにする。
    pub(super) fn settle_late_choice(&mut self, place: &PlaceKey) {
        if matches!(self.choice_wait, ChoiceWait::Spent { .. }) {
            self.settle_place(place);
        }
    }

    /// `\c` の後: 選択の待ちはスコープごとに外れるので、ほかの行き先に残る選択肢も済みにする。
    pub(super) fn settle_scope_choices(&mut self, actor: &ActorKey) {
        let places: Vec<PlaceKey> = self
            .state
            .places()
            .filter(|(key, _)| key.actor == *actor)
            .map(|(key, _)| key.clone())
            .collect();
        for place in &places {
            self.settle_place(place);
        }
    }

    fn close_choice_wait(&mut self) {
        self.choice_wait = ChoiceWait::Closed;
        self.settle_all_choices();
    }

    fn settle_place(&mut self, place: &PlaceKey) {
        if self.state.settle_choices_at(place) {
            self.drop_settled_choices(place);
        }
    }

    /// 全部の場所の選択肢を済みにし、写しと強調を揃える。
    fn settle_all_choices(&mut self) {
        self.state.settle_all_choices();
        let places: Vec<PlaceKey> = self.state.places().map(|(key, _)| key.clone()).collect();
        for place in &places {
            self.drop_settled_choices(place);
        }
    }

    /// 場所の当たり行の写しから済んだ選択肢の行を外し（アンカーの行は残る）、済んだ選択肢を指す
    /// 強調を `None` にする。
    fn drop_settled_choices(&mut self, place: &PlaceKey) {
        let Some(state) = self.state.place_state(place) else {
            return;
        };
        if let Some(rows) = self.choice_snapshot.get_mut(place) {
            rows.retain(|row| !is_settled_ordinal(state, row.ordinal));
        }
        if let Some(hover) = self.choice_hover.get_mut(place)
            && hover.is_some_and(|ordinal| is_settled_ordinal(state, ordinal))
        {
            *hover = None;
        }
    }
}

#[cfg(test)]
#[path = "actor_choice_wait_tests.rs"]
mod tests;
