//! actor の子: 届いた物を列に持ち、フレームの頭で時刻の来た物を届いた順に当てる。
//!
//! UI のスレッドの受け取り（[`receive_msg`]）は当てずに列へ足し、[`TextLayerRuntime::advance`] が
//! フレームの時刻までに時刻の来た物を届いた順に当てる。時刻を持たない物（先渡し・トークの印）は、
//! 列が空なら受け取った場で当てる。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::ControlFlow;

use areka_sakura::strict::DetectionPoint;
use dola::TimePoint;
use dola::cue::{CueProbe, OriginNotice, TalkCue};
use wintf::ecs::world::TickWaker;

use crate::lookahead::{is_append_talk, route_cue};
use crate::place::PlaceKey;
use crate::sink::{TextMsg, handle_text_msg_with};

use super::TextLayerRuntime;

/// 列に持つ物 1 つ（届いた形のまま）。
#[derive(Debug)]
pub(super) enum Held {
    /// 合図（名前の形の `\b` には知らせの口が付く）。列に入れる時刻は `cue.fire_time`。
    Cue(TalkCue, Option<CueProbe>),
    /// 先渡し（時刻を持たない）。
    Upcoming(Vec<TalkCue>),
    /// 選択待ちの始まり（時刻を持たない）。
    ChoiceWaitBegan,
    /// 選択待ちの引き継ぎ（時刻を持たない）。
    ChoiceWaitKept,
    /// 引き継ぐはずだった選択待ちの終わり（時刻を持たない）。
    ChoiceWaitDropped,
    /// トークの終わり（時刻を持たない）。
    TalkEnded,
    /// 置き直しの知らせ（前の起点が在る物だけ）。列に入れる時刻は効く時刻。
    Origin(OriginNotice),
    /// パラレルの流れの `\s`。列に入れる時刻は `cue.fire_time`。
    ParallelSurface(TalkCue),
}

impl TextLayerRuntime {
    /// フレームの頭で 1 回呼ぶ。`frame_now` までに時刻の来た物を届いた順に当て、列の頭の物が
    /// 待っている時刻を返す（待っている物が無ければ `None`）。
    pub fn advance(&mut self, frame_now: TimePoint) -> Option<TimePoint> {
        if let Some(append) = &mut self.append {
            append.next_frame();
        }
        while let Some(item) = self.held.pop_due(frame_now) {
            self.apply_held(item);
        }
        self.last_frame = Some(frame_now);
        self.held.waiting_until()
    }

    /// 届いた物を列の後ろへ足す。時刻を持たない物は、列が空なら待つ相手が無いのでその場で当てる。
    fn hold(&mut self, at: Option<TimePoint>, item: Held) {
        if at.is_none() && self.held.is_empty() {
            self.apply_held(item);
        } else {
            self.held.push(at, item);
        }
    }

    fn apply_held(&mut self, item: Held) {
        match item {
            Held::Cue(cue, probe) => {
                // 箱を探すのは当てる時の状態なので、知らせも当てる時に出す。
                if let (true, Some(probe)) = (self.apply_cue(&cue), probe) {
                    probe.report(DetectionPoint::BalloonBoxMissing.finding());
                }
            }
            Held::Upcoming(upcoming) => {
                self.next_talk_choice_wait(is_append_talk(&upcoming));
                self.preview_talk(&upcoming);
            }
            Held::ChoiceWaitBegan => self.note_choice_wait_began(),
            Held::ChoiceWaitKept => self.note_choice_wait_kept(),
            Held::ChoiceWaitDropped => self.note_choice_wait_dropped(),
            Held::TalkEnded => {
                self.end_talk_choice_wait();
                self.release_talk();
            }
            Held::Origin(notice) => self.state.apply_origin_notice(&notice),
            Held::ParallelSurface(cue) => self.apply_parallel_surface(&cue),
        }
    }

    /// パラレルの流れの `\s` で字の行き先を決め直し、まだ現れていない字を新しい行き先へ移す。
    ///
    /// 主のトークの先渡しはこの `\s` を知らないので、箱の列が替わり、まだ届いていない合図が残っていれば、
    /// 残りを空回しし直す（しないと、替わった先の字が届いた分だけで折り返され、見えている字が後から動く）。
    /// 残りが無ければ全文を替えない（中断したトークの字は、届かなかった続きも含めて折り返してある）。
    /// 続きが別の場所へ移った字も、前の続きを持つ境目を置いて、前の折り返しのまま動かさない。
    fn apply_parallel_surface(&mut self, cue: &TalkCue) {
        let actor = &cue.actor;
        let place = |place| PlaceKey {
            actor: actor.clone(),
            place,
        };
        let before = self.state.current_surface(actor);
        let from = place(self.state.destination(actor));
        route_cue(&mut self.state, self.surface_resolver.as_deref(), cue);
        let after = self.state.current_surface(actor);
        let to = place(self.state.destination(actor));
        let moves = from != to && self.state.has_rest_after(&from, cue.fire_time);
        if !moves
            && (!self.lookahead.talk.has_rest()
                || self.state.boxes_on(before) == self.state.boxes_on(after))
        {
            return;
        }
        let mut old: BTreeMap<_, _> = self
            .state
            .places()
            .filter_map(|(key, arrived)| {
                let full = self.lookahead.full_text(key, arrived);
                // 全文の無い場所の字は、届いた字の全部で折り返してある。
                let full = full.or((moves && *key == from).then_some(arrived))?;
                Some((key.clone(), full.clone()))
            })
            .collect();
        if moves {
            let full = old.remove(&to);
            self.state
                .move_rest(actor, &from.place, cue.fire_time, full.as_ref());
            self.note_added_glyphs(&to);
        }
        self.rehearse_again();
        let lookahead = &self.lookahead;
        // 移した先の境目は、移した字の前に置いてある。
        if self.state.pin_arrived_runs(&old, |key, arrived| {
            lookahead
                .full_text(key, arrived)
                .filter(|_| !moves || *key != to)
        }) {
            self.rehearse_again();
        }
    }

    /// 合図の列の終わり: トークの持ち主の欄を捨て、トークで伸びた文字の作業の入れ物を待機の大きさへ戻す。
    ///
    /// 同じフレームの提示が最後の字を描いて入れ物をまた伸ばすので、その提示の終わりにもう 1 度戻す
    /// （`talk_released`）。
    pub(super) fn release_talk(&mut self) {
        self.lookahead.talk.end();
        if self.held.is_empty() {
            self.held = Default::default();
        }
        self.shrink_talk_work();
        self.talk_released = true;
    }

    /// トークで伸びた文字の作業の入れ物を待機の大きさへ戻す。
    pub(super) fn shrink_talk_work(&mut self) {
        self.lookahead.talk.record = Default::default();
        for render in self.surfaces.values_mut() {
            render.executor.shrink_talk_work();
        }
    }
}

/// UI のスレッドの受け取りの口（[`super::spawn_emo_text`] の取り出しが呼ぶ）。終了の決まりは
/// [`handle_text_msg_with`] のまま。足した後（その場で当てた時は当てた後）に次の tick を起こす。
/// 文字の層が借用中なら `Err` を返し（基盤が `error!`＋継続）、その物は失われる。
pub(super) fn receive_msg(
    runtime: &RefCell<TextLayerRuntime>,
    msg: TextMsg,
) -> Result<ControlFlow<()>, String> {
    handle_text_msg_with(
        msg,
        |cue, probe| hold(runtime, Some(cue.fire_time), Held::Cue(cue, probe)),
        |upcoming| hold(runtime, None, Held::Upcoming(upcoming)),
        |mark| match mark {
            TextMsg::ChoiceWaitBegan => hold(runtime, None, Held::ChoiceWaitBegan),
            TextMsg::Origin(notice) => {
                hold(runtime, Some(notice.effective_at), Held::Origin(notice))
            }
            TextMsg::ParallelSurface(cue) => {
                hold(runtime, Some(cue.fire_time), Held::ParallelSurface(cue))
            }
            TextMsg::ChoiceWaitKept => hold(runtime, None, Held::ChoiceWaitKept),
            TextMsg::ChoiceWaitDropped => hold(runtime, None, Held::ChoiceWaitDropped),
            TextMsg::TalkEnded => hold(runtime, None, Held::TalkEnded),
            other => Err(format!(
                "トークの印でない伝言を印の口で受け取った（{other:?}）"
            )),
        },
    )
}

fn hold(
    runtime: &RefCell<TextLayerRuntime>,
    at: Option<TimePoint>,
    item: Held,
) -> Result<(), String> {
    let Ok(mut rt) = runtime.try_borrow_mut() else {
        return Err(match item {
            Held::Cue(cue, _) | Held::ParallelSurface(cue) => format!(
                "TextLayerRuntime が借用中のため cue を受け取れない（actor={}, fire_time={}）——当該 cue は失われる",
                cue.actor, cue.fire_time
            ),
            Held::Upcoming(upcoming) => format!(
                "TextLayerRuntime が借用中のため先渡しを受け取れない（cues={}）——そのトークは先渡し無し",
                upcoming.len()
            ),
            Held::Origin(notice) => format!(
                "TextLayerRuntime が借用中のため置き直しの知らせを受け取れない（effective_at={}）——字の時刻は動かない",
                notice.effective_at
            ),
            mark => format!("TextLayerRuntime が借用中のためトークの印を受け取れない（{mark:?}）"),
        });
    };
    rt.hold(at, item);
    drop(rt);
    // 足した後に立てる（先に立てると、足す前にフレームが回って旗だけが倒れる）。
    TickWaker::new().wake();
    Ok(())
}

#[cfg(test)]
#[path = "actor_held_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "actor_parallel_tests.rs"]
mod parallel_tests;

#[cfg(test)]
#[path = "actor_parallel_split_tests.rs"]
mod parallel_split_tests;

#[cfg(test)]
#[path = "actor_parallel_split_anchor_tests.rs"]
mod parallel_split_anchor_tests;
