//! 交代モードの順番・占有・番を決める純粋な状態機械（World・窓・スレッド・時計を知らない）。

use std::collections::{BTreeMap, VecDeque};

use areka_kanade::talk::{StartKind, StartTalk, TalkId, TalkSender};
use areka_placement::seat::GhostSeatId;
use dola::{TimePoint, TimeSpan};

/// 占有の時間（表示中のゴーストの再生が終わってから、次のゴーストへ替えない長さ）。
pub(crate) const OCCUPANCY: TimeSpan = TimeSpan::from_millis(15_000);

/// 実行系 1 つにつき 1 つの鍵（使い回さない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct GateKey(u64);

/// 交代モードの入り切り。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Mode {
    /// 切（どの開始も通す）。
    #[default]
    Off,
    /// 入。
    On,
    /// 全員の終了の最中（どの開始も通す・アプリが終わるまで続く）。
    Suspended {
        /// 全員の終了に入った時に交代モードが入だったか。
        was_on: bool,
    },
}

/// 表示を替えるきっかけ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SwitchCause {
    /// 待ち行列の台本の番が来た。
    Queue,
    /// ゴーストの切り替え。
    GhostSwitch,
    /// 「他のゴーストを呼ぶ」。
    GhostCall,
    /// 表示中のゴーストが居なくなった。
    Vacancy,
}

/// 進行役へ返す番。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Turn {
    /// することが無い。
    Idle,
    /// 表示中のゴーストが再生中（完了が起こす）。
    Playing,
    /// 占有の終わりを待つ。
    Until(TimePoint),
    /// 表示を替える。`release` が在ればその開始を放す。
    Switch {
        from: Option<GateKey>,
        to: GateKey,
        release: Option<TalkId>,
        cause: SwitchCause,
    },
    /// 表示中のゴースト自身の順番待ちの台本を放す。
    PlayOwn { key: GateKey, talk_id: TalkId },
}

/// 待ち行列の列（返事の列は普通の列より前に並ぶ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lane {
    /// 別のゴーストへの返事。
    Answer,
    /// ほかの台本。
    Ordinary,
}

impl Lane {
    /// 開始の送り手から列を決める。
    pub(crate) fn of(start: &StartTalk) -> Self {
        if matches!(start.meta.sender, TalkSender::Ghost(_)) {
            Lane::Answer
        } else {
            Lane::Ordinary
        }
    }
}

/// 待ち行列に並ぶ開始（1 体につき高々 1 つ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Held {
    pub(crate) key: GateKey,
    pub(crate) talk_id: TalkId,
    pub(crate) kind: StartKind,
    pub(crate) lane: Lane,
}

/// 開始への答え。`superseded` は、この開始に置き換えられて待ち行列から消えた同じゴーストの開始。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Admitted {
    /// そのまま再生する。
    Pass { superseded: Option<TalkId> },
    /// 待ち行列で待たせる。`position` は先頭を 1 と数えた場所。
    Hold {
        position: usize,
        superseded: Option<TalkId>,
    },
}

/// 待ち行列と予約から外れた物（呼び手が、捨てるか放すかして記録する）。
#[must_use = "外れた開始と予約は呼び手が記録する"]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Removed {
    /// 外れた開始（届いた順）。
    pub(crate) held: Vec<Held>,
    /// 外れた表示の切り替えの予約。
    pub(crate) handover: Option<(GateKey, SwitchCause)>,
}

/// 表示の切り替えの予約を断る理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HandoverRefusal {
    /// 交代モードが入でない（全員の終了の最中を含む）。
    ModeOff,
    /// 相手が起きていない・止まりかけ。
    TargetStopped,
    /// 相手はもう表示中。
    AlreadyDisplayed,
    /// 求めた席が表示中でない。
    NotDisplayed,
    /// 求めた席か相手に門が無い（SHIORI へ結べずに起きたゴースト）。
    NoGate,
}

/// 鍵 1 つぶんの状態。
#[derive(Default)]
struct Slot {
    seat: Option<GhostSeatId>,
    playing: Option<TalkId>,
    rested_at: Option<TimePoint>,
    closing: bool,
    /// 台本を渡したか、起動を終えた（それまでは出しても何も見えない）。
    booted: bool,
}

/// 交代モードの順番・占有・番を決める状態機械。
#[derive(Default)]
pub(crate) struct Board {
    mode: Mode,
    /// 表示中の席（実行系の起こし直しで鍵が替わっても続くように、席で覚える）。
    displayed: Option<GhostSeatId>,
    slots: BTreeMap<GateKey, Slot>,
    queue: VecDeque<Held>,
    handover: Option<(GateKey, SwitchCause)>,
    next_key: u64,
}

impl Board {
    /// 実行系 1 つぶんの鍵を発行する（席に結ぶまでは隠れているゴーストとして扱う）。
    pub(crate) fn enroll(&mut self) -> GateKey {
        let key = GateKey(self.next_key);
        self.next_key += 1;
        self.slots.insert(key, Slot::default());
        key
    }

    /// 鍵を席へ結び、その席の前の鍵を退かせて外した物を返す（知らない鍵なら何もしない）。
    ///
    /// 表示中の席なら、新しい鍵がそのまま表示中を引き継ぐ。交代モードが入で、ほかに席に結ばれた
    /// ゴーストが居なければ表示中になる。
    pub(crate) fn bind(&mut self, key: GateKey, seat: GhostSeatId) -> Removed {
        let Some(slot) = self.slots.get_mut(&key) else {
            return Removed::default();
        };
        slot.seat = None;
        let removed = match self.key_at(seat) {
            Some(old) => self.retire(old),
            None => Removed::default(),
        };
        if self.mode == Mode::On
            && self.displayed.is_none()
            && self.slots.values().all(|slot| slot.seat.is_none())
        {
            self.displayed = Some(seat);
        }
        if let Some(slot) = self.slots.get_mut(&key) {
            slot.seat = Some(seat);
        }
        removed
    }

    /// 実行系が止まった鍵を退かせ、順番待ちの開始と予約を外して返す（2 度目は何もしない）。
    ///
    /// 表示中の席は動かさない（同じ席での起こし直しは、古い鍵が退いてから新しい鍵が結ばれる）。
    pub(crate) fn retire(&mut self, key: GateKey) -> Removed {
        self.slots.remove(&key);
        self.withdraw(key)
    }

    /// 席が降りた。その席の鍵を退かせ、表示中の席だったら表示中を空ける。
    ///
    /// 全員の終了の最中は、表示中だった席の答えを残す。
    pub(crate) fn vacate(&mut self, seat: GhostSeatId) -> Removed {
        let removed = match self.key_at(seat) {
            Some(key) => self.retire(key),
            None => Removed::default(),
        };
        if self.mode == Mode::On {
            self.displayed.take_if(|displayed| *displayed == seat);
        }
        removed
    }

    /// 鍵を止まりかけにし、順番待ちの開始と予約を外して返す。以後その鍵の開始はいつも通る。
    pub(crate) fn mark_closing(&mut self, key: GateKey) -> Removed {
        if let Some(slot) = self.slots.get_mut(&key) {
            slot.closing = true;
        }
        self.withdraw(key)
    }

    /// 交代モードに入り、`displayed` の席を表示中にする。
    ///
    /// 隠す側で再生中のトークを返す（呼び手が中断する）。全員の終了の最中は何もしない。
    pub(crate) fn enter(&mut self, displayed: GateKey) -> Vec<(GateKey, TalkId)> {
        if matches!(self.mode, Mode::Suspended { .. }) {
            return Vec::new();
        }
        self.mode = Mode::On;
        self.displayed = self.seat_of(displayed);
        self.slots
            .iter()
            .filter(|(key, _)| **key != displayed)
            .filter_map(|(key, slot)| Some((*key, slot.playing?)))
            .collect()
    }

    /// 誰も起きていないうちに、覚えていた交代モードで始める（最初に席へ結んだゴーストが表示中になる）。
    pub(crate) fn enter_remembered(&mut self) {
        if self.mode == Mode::Off {
            self.mode = Mode::On;
        }
    }

    /// 交代モードを切り、待っていた開始を全部返す（呼び手が届いた順に放す）。
    ///
    /// 返した開始は再生中として数える。全員の終了の最中は何もしない。
    pub(crate) fn leave(&mut self) -> Removed {
        if self.mode != Mode::On {
            return Removed::default();
        }
        self.mode = Mode::Off;
        self.displayed = None;
        let removed = self.drain();
        for held in &removed.held {
            if let Some(slot) = self.slots.get_mut(&held.key) {
                slot.playing = Some(held.talk_id);
            }
        }
        removed
    }

    /// 全員の終了に入り、待っていた開始を全部返す（呼び手が捨てる）。以後どの開始も通す。
    pub(crate) fn suspend(&mut self) -> Removed {
        if !matches!(self.mode, Mode::Suspended { .. }) {
            self.mode = Mode::Suspended {
                was_on: self.mode == Mode::On,
            };
        }
        self.drain()
    }

    /// 起動を終えた（起動の台本を返さなかったゴーストも、ここで表示の切り替えの相手になれる）。
    pub(crate) fn booted(&mut self, key: GateKey) {
        if let Some(slot) = self.slots.get_mut(&key) {
            slot.booted = true;
        }
    }

    /// 起動の途中で、まだ台本も渡していないか（知らない鍵は偽）。
    pub(crate) fn is_booting(&self, key: GateKey) -> bool {
        self.slots.get(&key).is_some_and(|slot| !slot.booted)
    }

    /// 切り替え・「呼ぶ」による表示の切り替えを予約し、置き換えた前の予約を返す。
    ///
    /// 起動の途中の相手へは、起動の台本が届くか起動を終えるまで番が来ない。
    pub(crate) fn request_handover(
        &mut self,
        to: GateKey,
        cause: SwitchCause,
    ) -> Result<Option<(GateKey, SwitchCause)>, HandoverRefusal> {
        if self.mode != Mode::On {
            return Err(HandoverRefusal::ModeOff);
        }
        let Some(slot) = self.slots.get(&to).filter(|slot| !slot.closing) else {
            return Err(HandoverRefusal::TargetStopped);
        };
        if slot.seat.is_none() {
            return Err(HandoverRefusal::TargetStopped);
        }
        if slot.seat == self.displayed {
            return Err(HandoverRefusal::AlreadyDisplayed);
        }
        Ok(self.handover.replace((to, cause)))
    }

    /// 開始を通すか待たせるかを決める。
    ///
    /// 呼び手（dispatcher）は、答えに関わらず、再生中のトークと持っている古い開始を手放している。
    /// 閉じたトークの `ended` は来ないので、ここで再生中と待ち行列をそれに合わせる。
    pub(crate) fn admit(&mut self, key: GateKey, start: &StartTalk, now: TimePoint) -> Admitted {
        let shown = self.shown().is_some_and(|(shown, _)| shown == key);
        let contended =
            !self.queue.is_empty() || self.handover.is_some_and(|(to, _)| !self.is_booting(to));
        let Some(slot) = self.slots.get_mut(&key) else {
            return Admitted::Pass { superseded: None };
        };
        let silent = start.script.is_empty();
        slot.booted |= !silent;
        let hold = self.mode == Mode::On
            && !slot.closing
            && !silent
            && (!shown || (start.kind == StartKind::WhenIdle && contended));

        if !hold && !silent {
            slot.playing = Some(start.talk_id);
        } else if slot.playing.take().is_some() {
            slot.rested_at = Some(now);
        }
        if !hold {
            return Admitted::Pass {
                superseded: self.drop_held(key).map(|old| old.talk_id),
            };
        }

        let held = Held {
            key,
            talk_id: start.talk_id,
            kind: start.kind,
            lane: Lane::of(start),
        };
        let old = self.queue.iter().position(|old| old.key == key);
        if held.lane == Lane::Answer {
            let superseded = old
                .and_then(|i| self.queue.remove(i))
                .map(|old| old.talk_id);
            let i = self
                .queue
                .iter()
                .rposition(|other| other.lane == Lane::Answer)
                .map_or(0, |last| last + 1);
            self.queue.insert(i, held);
            return Admitted::Hold {
                position: i + 1,
                superseded,
            };
        }
        match old {
            Some(i) if self.queue[i].lane == Lane::Ordinary => Admitted::Hold {
                position: i + 1,
                superseded: Some(std::mem::replace(&mut self.queue[i], held).talk_id),
            },
            // 返事の場所を普通の台本が継ぐと、後ろの返事が占有の待ちに捕まる。
            old => {
                let superseded = old
                    .and_then(|i| self.queue.remove(i))
                    .map(|old| old.talk_id);
                self.queue.push_back(held);
                Admitted::Hold {
                    position: self.queue.len(),
                    superseded,
                }
            }
        }
    }

    /// 通した・放したトークが終わった。再生中の番号と違えば何もせずに偽を返す。
    pub(crate) fn ended(&mut self, key: GateKey, talk_id: TalkId, now: TimePoint) -> bool {
        let Some(slot) = self
            .slots
            .get_mut(&key)
            .filter(|slot| slot.playing == Some(talk_id))
        else {
            return false;
        };
        slot.playing = None;
        slot.rested_at = Some(now);
        true
    }

    /// 番が来ているか（読むだけ）。
    pub(crate) fn turn_due(&self, now: TimePoint) -> Turn {
        if self.mode != Mode::On {
            return Turn::Idle;
        }
        let Some((shown, slot)) = self.shown() else {
            return Turn::Idle;
        };
        if slot.playing.is_some() {
            return Turn::Playing;
        }
        if slot.closing {
            return Turn::Idle;
        }
        if let Some((to, cause)) = self.handover {
            // 起動の途中の相手は出しても見えないので、替えずに待つ。待ち行列にも追い越させない。
            return if self.is_booting(to) {
                Turn::Idle
            } else {
                self.switch(Some(shown), to, cause)
            };
        }
        let Some(&Held {
            key, talk_id, lane, ..
        }) = self.queue.front()
        else {
            return Turn::Idle;
        };
        if lane == Lane::Ordinary
            && let Some(end) = slot.rested_at.map(|at| at + OCCUPANCY)
            && now < end
        {
            return Turn::Until(end);
        }
        if key == shown {
            return Turn::PlayOwn { key, talk_id };
        }
        if self.seat_of(key).is_none() {
            // 起動の途中の持ち主。席に結ばれるまで出せる窓が無く、後ろの台本にも追い越させない。
            return Turn::Idle;
        }
        self.switch(Some(shown), key, SwitchCause::Queue)
    }

    /// 番を確定する。返した時点で、表示中・待ち行列・再生中が書き換わっている。
    pub(crate) fn take_turn(&mut self, now: TimePoint) -> Turn {
        let turn = self.turn_due(now);
        self.commit(turn, now);
        turn
    }

    /// 表示中が居なければ次の 1 体を選んで表示中にする。
    ///
    /// 予約の相手・待ち行列の先頭の持ち主・`boot_order`（起きた順）の先頭の順に選ぶ。予約の相手が起動の
    /// 途中なら、起動を終えたゴーストを後ろの 2 つの順で選び、台本を放さず、予約を残す（相手は起動の後に
    /// 出る）。ほかに出せるゴーストが居なければ、相手を出す。
    pub(crate) fn fill_vacancy(
        &mut self,
        boot_order: impl IntoIterator<Item = GateKey>,
        now: TimePoint,
    ) -> Turn {
        if self.mode != Mode::On || self.displayed.is_some() {
            return Turn::Idle;
        }
        let seated = |key: &GateKey| self.seat_of(*key).is_some();
        let ready = |key: &GateKey| seated(key) && !self.is_booting(*key);
        let fill = |to| Turn::Switch {
            from: None,
            to,
            release: None,
            cause: SwitchCause::Vacancy,
        };
        let head = self.queue.front().map(|held| held.key);
        let mut boot_order = boot_order.into_iter();
        let turn = match self.handover {
            Some((to, cause)) if self.is_booting(to) => head
                .filter(ready)
                .or_else(|| boot_order.find(ready))
                .map_or_else(|| self.switch(None, to, cause), fill),
            Some((to, cause)) => self.switch(None, to, cause),
            None => match head.filter(seated) {
                Some(head) => self.switch(None, head, SwitchCause::Vacancy),
                None => boot_order.find(seated).map_or(Turn::Idle, fill),
            },
        };
        self.commit(turn, now);
        turn
    }

    /// その鍵の順番待ちの開始を待ち行列から外して返す。
    pub(crate) fn drop_held(&mut self, key: GateKey) -> Option<Held> {
        let i = self.queue.iter().position(|held| held.key == key)?;
        self.queue.remove(i)
    }

    /// その鍵の順番待ちの開始。
    pub(crate) fn held_by(&self, key: GateKey) -> Option<Held> {
        self.queue.iter().find(|held| held.key == key).copied()
    }

    /// 待ち行列の開始（届いた順）。
    pub(crate) fn waiting(&self) -> Vec<Held> {
        self.queue.iter().copied().collect()
    }

    /// 交代モードの入り切り。
    pub(crate) fn mode(&self) -> Mode {
        self.mode
    }

    /// 表示中の席（入の間と、入から全員の終了に入った後だけ在る）。
    pub(crate) fn displayed_seat(&self) -> Option<GhostSeatId> {
        self.displayed
    }

    /// その席の窓を隠すか。
    pub(crate) fn is_hidden(&self, seat: GhostSeatId) -> bool {
        matches!(self.mode, Mode::On | Mode::Suspended { was_on: true })
            && self.displayed != Some(seat)
    }

    /// その席が止まりかけか。
    pub(crate) fn is_closing(&self, seat: GhostSeatId) -> bool {
        self.slots
            .values()
            .any(|slot| slot.seat == Some(seat) && slot.closing)
    }

    /// 席に結ばれている鍵。
    pub(crate) fn key_at(&self, seat: GhostSeatId) -> Option<GateKey> {
        self.slots
            .iter()
            .find(|(_, slot)| slot.seat == Some(seat))
            .map(|(key, _)| *key)
    }

    /// 鍵が結ばれている席。
    pub(crate) fn seat_of(&self, key: GateKey) -> Option<GhostSeatId> {
        self.slots.get(&key)?.seat
    }

    /// 表示中の席に結ばれている鍵。
    fn shown(&self) -> Option<(GateKey, &Slot)> {
        let key = self.key_at(self.displayed?)?;
        Some((key, self.slots.get(&key)?))
    }

    /// `to` へ替える番（`to` が台本を待たせていれば一緒に放す）。
    fn switch(&self, from: Option<GateKey>, to: GateKey, cause: SwitchCause) -> Turn {
        Turn::Switch {
            from,
            to,
            release: self.held_by(to).map(|held| held.talk_id),
            cause,
        }
    }

    /// 番を状態へ書く。
    fn commit(&mut self, turn: Turn, now: TimePoint) {
        let (key, release, reserved) = match turn {
            Turn::Switch {
                to, release, cause, ..
            } => (to, release, cause != SwitchCause::Vacancy),
            Turn::PlayOwn { key, talk_id } => (key, Some(talk_id), false),
            Turn::Idle | Turn::Playing | Turn::Until(_) => return,
        };
        // 予約は、その相手を出した時に済む（起動の途中の相手の代わりに別のゴーストを出した時は残す）。
        self.handover.take_if(|(to, _)| *to == key);
        if release.is_some() {
            self.drop_held(key);
        }
        let Some(slot) = self.slots.get_mut(&key) else {
            return;
        };
        self.displayed = slot.seat;
        if release.is_some() {
            slot.playing = release;
        } else if reserved {
            // 台本の無い予約の相手が、待ち行列の先頭に直ちに替えられて一瞬で消えないようにする。
            slot.rested_at = Some(now);
        }
    }

    /// その鍵の順番待ちの開始と、その鍵への予約を外す。
    fn withdraw(&mut self, key: GateKey) -> Removed {
        Removed {
            held: self.drop_held(key).into_iter().collect(),
            handover: self.handover.take_if(|(to, _)| *to == key),
        }
    }

    /// 待ち行列と予約を空にする。
    fn drain(&mut self) -> Removed {
        Removed {
            held: self.queue.drain(..).collect(),
            handover: self.handover.take(),
        }
    }
}

#[cfg(test)]
#[path = "board_test_support.rs"]
mod test_support;

#[cfg(test)]
#[path = "board_order_tests.rs"]
mod order_tests;

#[cfg(test)]
#[path = "board_occupancy_tests.rs"]
mod occupancy_tests;

#[cfg(test)]
#[path = "board_mode_tests.rs"]
mod mode_tests;

#[cfg(test)]
#[path = "board_seat_tests.rs"]
mod seat_tests;

#[cfg(test)]
#[path = "board_handover_tests.rs"]
mod handover_tests;

#[cfg(test)]
#[path = "board_answer_tests.rs"]
mod answer_tests;
