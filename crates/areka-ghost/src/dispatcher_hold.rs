//! dispatcher が持っている開始（持つ・放す・捨てる・入れ替え）。

use areka_sakura::contract::{StartTalk, TalkId};

use crate::talk_gate::{Admission, TalkGate};

/// 開始の門と、門が持たせた開始（高々 1 つ）。
pub(crate) struct TalkHold {
    gate: Option<Box<dyn TalkGate>>,
    held: Option<StartTalk>,
    /// 最後に持った開始のゴースト（手放した後に着く古い指示の記録が使う）。
    ghost: String,
}

impl TalkHold {
    pub(crate) fn new(gate: Option<Box<dyn TalkGate>>) -> Self {
        Self {
            gate,
            held: None,
            ghost: String::new(),
        }
    }

    /// 門に問い、通した開始だけを返す。持っている古い開始は、答えに関わらず落とす。
    pub(crate) fn admit(&mut self, start: StartTalk) -> Option<StartTalk> {
        if let Some(old) = self.held.take() {
            // kanade の枠は既に新しいトークなので、古い開始の完了は送らない。
            tracing::info!(
                event = "talk_held_superseded",
                talk_id = old.talk_id.0,
                ghost = %old.meta.runner.name,
                reason = "new_start",
                new_talk_id = start.talk_id.0,
                "持っている開始を新しい開始が置き換えた"
            );
        }
        let Some(gate) = &self.gate else {
            return Some(start);
        };
        match gate.admit(&start) {
            Admission::Pass => Some(start),
            Admission::Hold => {
                tracing::info!(
                    event = "talk_start_held",
                    talk_id = start.talk_id.0,
                    ghost = %start.meta.runner.name,
                    reason = "gate",
                    "門の答えで再生の開始を持つ"
                );
                self.ghost.clone_from(&start.meta.runner.name);
                self.held = Some(start);
                None
            }
        }
    }

    /// 持っている開始を再生へ渡す（番号が違えば記録して `None`）。
    pub(crate) fn release(&mut self, talk_id: TalkId) -> Option<StartTalk> {
        let start = self.take(talk_id, "release")?;
        tracing::info!(
            event = "talk_held_released",
            talk_id = talk_id.0,
            ghost = %start.meta.runner.name,
            reason = "release",
            "持っている開始を放して再生する"
        );
        Some(start)
    }

    /// 持っている開始を捨て、捨てたかを返す（番号が違えば記録して偽）。
    pub(crate) fn discard(&mut self, talk_id: TalkId, reason: &'static str) -> bool {
        let Some(start) = self.take(talk_id, reason) else {
            return false;
        };
        record_dropped(&start, reason);
        true
    }

    /// 再生したトークの終わりを門へ伝える。
    pub(crate) fn ended(&self, talk_id: TalkId) {
        if let Some(gate) = &self.gate {
            gate.ended(talk_id);
        }
    }

    /// dispatcher の停止で、持っている開始を記録だけ残して手放す。
    pub(crate) fn close(&mut self) {
        if let Some(start) = self.held.take() {
            record_dropped(&start, "dispatcher_close");
        }
    }

    /// 番号の合う開始を取り出す。合わない指示は何もせずに記録する。
    fn take(&mut self, talk_id: TalkId, reason: &'static str) -> Option<StartTalk> {
        let held = self.held.take_if(|start| start.talk_id == talk_id);
        if held.is_none() {
            tracing::info!(
                event = "talk_held_stale",
                talk_id = talk_id.0,
                ghost = %self.ghost,
                reason,
                held_talk_id = ?self.held.as_ref().map(|start| start.talk_id.0),
                "持っていない開始への古い指示を捨てる"
            );
        }
        held
    }
}

fn record_dropped(start: &StartTalk, reason: &'static str) {
    tracing::info!(
        event = "talk_held_dropped",
        talk_id = start.talk_id.0,
        ghost = %start.meta.runner.name,
        reason,
        "持っている開始を再生せずに捨てる"
    );
}
