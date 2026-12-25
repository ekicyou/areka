//! actor の子: 追記の始まり（`\C` の合図）を、画面に見せた字と先読みにそろえて当てる。

use std::collections::{BTreeMap, BTreeSet};

use areka_sakura::contract::{ActorKey, TimePoint};
use tracing::debug;

use super::TextLayerRuntime;
use crate::place::{PlaceKey, TextPlace};

/// 隠れたスコープの印。
#[derive(Clone, Copy, Debug)]
pub(super) struct HiddenScope {
    /// 隠した時刻（最後に進めたフレームの時刻・まだ進めていなければ `None`）。
    pub(super) at: Option<TimePoint>,
    /// 追記の始まりを受けたか（受けた後に字が足されたら、印を下ろす）。
    pub(super) appended: bool,
}

/// 最後に始まった追記（次の全消しまで）。
#[derive(Debug)]
pub(super) struct CurrentAppend {
    /// 追記の始まりの合図の発火時刻。
    at: TimePoint,
    /// 今のフレームで始まったか。
    pub(super) begun_now: bool,
    /// 今のフレームで字の足された場所。
    pub(super) added: BTreeSet<PlaceKey>,
}

impl CurrentAppend {
    pub(super) fn next_frame(&mut self) {
        self.begun_now = false;
        self.added.clear();
    }
}

/// 今のフレームでスコープに足された、追記の字（[`TextLayerRuntime::added_append_text`]）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AddedAppendText {
    /// 追記の始まりの合図の発火時刻。
    pub append_at: TimePoint,
    /// 箱（シェル内バルーン）に足されたか。
    pub in_box: bool,
}

/// 台本の頭と追記の始まりを当てた回数（減らない）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TalkOpenings {
    /// 台本の頭（`ClearAll`）を当てた回数。
    pub heads: u64,
    /// 追記の始まりの合図を当てた回数。
    pub appends: u64,
}

impl TextLayerRuntime {
    /// 台本の頭と追記の始まりを当てた回数。
    pub fn talk_openings(&self) -> TalkOpenings {
        self.openings
    }

    /// 追記の始まり（発火時刻 `at`）を当て、当てた後の状態から区間の全文を作り直す。
    ///
    /// 合図は発火時刻より後のフレームで届くことがあるので、見せ終えた字を先に `at` へ合わせる。
    /// 隠れたスコープは、隠した時刻までに見せた字だけを残す。
    /// 境目の残りは、今の配置が使っている区間の全文から取る（使っていない場所は届いた字から）。
    pub(super) fn begin_append(&mut self, at: TimePoint) {
        if Some(at) > self.closed_until {
            for hidden in self.hidden_boxes.values_mut() {
                hidden.appended = true;
            }
            self.append = Some(CurrentAppend {
                at,
                begun_now: true,
                added: BTreeSet::new(),
            });
        }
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

    /// `started_at` に始まったトークが、利用者の中断で止まった。そのトークまでの追記の字は、もう届いて
    /// いても後から届いても、隠れたスコープを出直させず、続く [`Self::hide_boxes`] で隠れる
    /// （後に始まった追記の字は出しておく）。同じ中断について何度呼んでもよい。
    pub fn close_append(&mut self, started_at: TimePoint) {
        self.closed_until = Some(started_at);
        if self
            .append
            .as_ref()
            .is_some_and(|append| append.at > started_at)
        {
            return;
        }
        self.append = None;
        for hidden in self.hidden_boxes.values_mut() {
            hidden.appended = false;
        }
    }

    /// 今のフレームでスコープに足された追記の字（足されていなければ `None`）。
    pub fn added_append_text(&self, actor: &ActorKey) -> Option<AddedAppendText> {
        let append = self.append.as_ref()?;
        let places = || append.added.iter().filter(|key| key.actor == *actor);
        places().next()?;
        Some(AddedAppendText {
            append_at: append.at,
            in_box: places().any(|key| key.place != TextPlace::Balloon),
        })
    }

    /// 場所が持つ字の数（まだ現れていない字も）。
    pub(super) fn glyphs_at(&self, place: &PlaceKey) -> usize {
        self.state
            .place_state(place)
            .map_or(0, |state| state.reveal().times().len())
    }

    /// 場所に字が足された。追記を受けた隠れたスコープなら、隠す印を下ろす。
    pub(super) fn note_added_glyphs(&mut self, place: &PlaceKey) {
        if let Some(append) = &mut self.append {
            append.added.insert(place.clone());
        }
        let actor = &place.actor;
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

#[cfg(test)]
#[path = "actor_openings_tests.rs"]
mod openings_tests;
