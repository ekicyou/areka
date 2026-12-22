//! actor の子: 追記の始まり（`\C` の合図）を、画面に見せた字と先読みにそろえて当てる。

use std::collections::{BTreeMap, BTreeSet};

use areka_sakura::contract::{ActorKey, TimePoint};
use tracing::debug;

use super::TextLayerRuntime;
use crate::place::PlaceKey;

/// 隠れたスコープの印。
#[derive(Clone, Copy, Debug)]
pub(super) struct HiddenScope {
    /// 隠した時刻（最後に進めたフレームの時刻・まだ進めていなければ `None`）。
    pub(super) at: Option<TimePoint>,
    /// 追記の始まりを受けたか（受けた後に字が足されたら、印を下ろす）。
    pub(super) appended: bool,
}

impl TextLayerRuntime {
    /// 追記の始まり（発火時刻 `at`）を当て、当てた後の状態から区間の全文を作り直す。
    ///
    /// 合図は発火時刻より後のフレームで届くことがあるので、見せ終えた字を先に `at` へ合わせる。
    /// 隠れたスコープは、隠した時刻までに見せた字だけを残す。
    /// 境目の残りは、今の配置が使っている区間の全文から取る（使っていない場所は届いた字から）。
    pub(super) fn begin_append(&mut self, at: TimePoint) {
        for hidden in self.hidden_boxes.values_mut() {
            hidden.appended = true;
        }
        self.appended_now = Some(BTreeSet::new());
        let hidden_at = |actor: &ActorKey| self.hidden_boxes.get(actor).and_then(|h| h.at);
        self.state
            .fit_to_seen(at, |actor| hidden_at(actor).or(self.last_frame));
        let full: BTreeMap<_, _> = self
            .state
            .places()
            .filter_map(|(key, arrived)| {
                Some((key.clone(), self.lookahead.full_text(key, arrived)?))
            })
            .collect();
        self.state.apply_append(
            |actor| hidden_at(actor).map_or(at, |hidden| hidden.min(at)),
            |key| full.get(key).copied(),
        );
        self.rehearse_again();
    }

    /// 今のフレームで当てた追記の台本が、利用者の中断で止まった。続く [`Self::hide_boxes`] は、
    /// その追記の字も隠す（呼ばなければ、中断の後に始まった追記とみなして字を出しておく）。
    pub fn close_append(&mut self) {
        self.appended_now = None;
    }

    /// 場所が持つ字の数（まだ現れていない字も）。
    pub(super) fn glyphs_at(&self, place: &PlaceKey) -> usize {
        self.state
            .place_state(place)
            .map_or(0, |state| state.reveal().times().len())
    }

    /// スコープに字が足された。追記を受けた隠れたスコープなら、隠す印を下ろす。
    pub(super) fn note_added_glyphs(&mut self, actor: &ActorKey) {
        if let Some(added) = &mut self.appended_now {
            added.insert(actor.clone());
        }
        if self.hidden_boxes.get(actor).is_some_and(|h| h.appended) {
            self.hidden_boxes.remove(actor);
            debug!(actor = %actor, "追記で字が足されたので、箱を隠す印を下ろした");
        }
    }
}

#[cfg(test)]
#[path = "actor_append_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "actor_append_hidden_tests.rs"]
mod hidden_tests;
