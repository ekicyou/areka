//! 交代モードの順番・占有・番を決める純粋な状態機械（World・窓・スレッド・時計を知らない）。

use std::collections::{BTreeMap, VecDeque};

use areka_kanade::talk::{StartKind, StartTalk, TalkId};
use areka_placement::seat::GhostSeatId;
use dola::{TimePoint, TimeSpan};

/// 占有の時間（表示中のゴーストの再生が終わってから、次のゴーストへ替えない長さ）。
pub const OCCUPANCY: TimeSpan = TimeSpan::from_millis(15_000);

/// 実行系 1 つにつき 1 つの鍵（使い回さない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GateKey(u64);

/// 交代モードの入り切り。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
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
pub enum SwitchCause {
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
pub enum Turn {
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

/// 待ち行列に並ぶ開始（1 体につき高々 1 つ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    pub key: GateKey,
    pub talk_id: TalkId,
    pub kind: StartKind,
}

/// 開始への答え。`superseded` は、この開始に置き換えられて待ち行列から消えた同じゴーストの開始。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admitted {
    /// そのまま再生する。
    Pass { superseded: Option<TalkId> },
    /// 待ち行列で待たせる。`position` は先頭を 1 と数えた場所。
    Hold {
        position: usize,
        superseded: Option<TalkId>,
    },
}

/// 鍵 1 つぶんの状態。
#[derive(Default)]
struct Slot {
    seat: Option<GhostSeatId>,
    playing: Option<TalkId>,
    rested_at: Option<TimePoint>,
    closing: bool,
}

/// 交代モードの順番・占有・番を決める状態機械。
#[derive(Default)]
pub struct Board {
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
    pub fn enroll(&mut self) -> GateKey {
        let key = GateKey(self.next_key);
        self.next_key += 1;
        self.slots.insert(key, Slot::default());
        key
    }

    /// 鍵を席へ結ぶ。
    pub fn bind(&mut self, key: GateKey, seat: GhostSeatId) {
        if let Some(slot) = self.slots.get_mut(&key) {
            slot.seat = Some(seat);
        }
    }

    /// 交代モードに入り、`displayed` の席を表示中にする。
    pub fn enter(&mut self, displayed: GateKey) {
        self.mode = Mode::On;
        self.displayed = self.seat_of(displayed);
    }

    /// 開始を通すか待たせるかを決める。
    ///
    /// 呼び手（dispatcher）は、答えに関わらず、再生中のトークと持っている古い開始を手放している。
    /// 閉じたトークの `ended` は来ないので、ここで再生中と待ち行列をそれに合わせる。
    pub fn admit(&mut self, key: GateKey, start: &StartTalk, now: TimePoint) -> Admitted {
        let shown = self.shown().is_some_and(|(shown, _)| shown == key);
        let contended = !self.queue.is_empty() || self.handover.is_some();
        let Some(slot) = self.slots.get_mut(&key) else {
            return Admitted::Pass { superseded: None };
        };
        let silent = start.script.is_empty();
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
                superseded: self.take_held(key).map(|old| old.talk_id),
            };
        }

        let held = Held {
            key,
            talk_id: start.talk_id,
            kind: start.kind,
        };
        match self.queue.iter().position(|old| old.key == key) {
            Some(i) => Admitted::Hold {
                position: i + 1,
                superseded: Some(std::mem::replace(&mut self.queue[i], held).talk_id),
            },
            None => {
                self.queue.push_back(held);
                Admitted::Hold {
                    position: self.queue.len(),
                    superseded: None,
                }
            }
        }
    }

    /// 通した・放したトークが終わった。再生中の番号と違えば何もせずに偽を返す。
    pub fn ended(&mut self, key: GateKey, talk_id: TalkId, now: TimePoint) -> bool {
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
    pub fn turn_due(&self, now: TimePoint) -> Turn {
        if self.mode != Mode::On {
            return Turn::Idle;
        }
        let Some((shown, slot)) = self.shown() else {
            return Turn::Idle;
        };
        if slot.playing.is_some() {
            return Turn::Playing;
        }
        let Some(&Held { key, talk_id, .. }) = self.queue.front() else {
            return Turn::Idle;
        };
        if let Some(end) = slot.rested_at.map(|at| at + OCCUPANCY)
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
        Turn::Switch {
            from: Some(shown),
            to: key,
            release: Some(talk_id),
            cause: SwitchCause::Queue,
        }
    }

    /// 番を確定する。返した時点で、表示中・待ち行列・再生中が書き換わっている。
    pub fn take_turn(&mut self, now: TimePoint) -> Turn {
        let turn = self.turn_due(now);
        if let Turn::Switch { to: key, .. } | Turn::PlayOwn { key, .. } = turn {
            let released = self.take_held(key).map(|held| held.talk_id);
            if let Some(slot) = self.slots.get_mut(&key) {
                slot.playing = released;
                self.displayed = slot.seat;
            }
        }
        turn
    }

    /// 表示中の席に結ばれている鍵。
    fn shown(&self) -> Option<(GateKey, &Slot)> {
        let seat = self.displayed?;
        self.slots
            .iter()
            .find(|(_, slot)| slot.seat == Some(seat))
            .map(|(key, slot)| (*key, slot))
    }

    fn seat_of(&self, key: GateKey) -> Option<GhostSeatId> {
        self.slots.get(&key)?.seat
    }

    /// その鍵の順番待ちの開始を待ち行列から外す。
    fn take_held(&mut self, key: GateKey) -> Option<Held> {
        let i = self.queue.iter().position(|held| held.key == key)?;
        self.queue.remove(i)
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
