//! 再生の開始の門（開始を通すか持つかを dispatcher が外へ問う口）。

use areka_sakura::contract::{StartTalk, TalkId};

/// 再生の開始の門の答え。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admission {
    /// そのまま再生する。
    Pass,
    /// dispatcher が持つ（`ReleaseHeld` か `DropHeld` を待つ）。
    Hold,
}

/// 再生の開始の門（dispatcher のスレッドから呼ばれる）。
pub trait TalkGate: Send {
    /// 開始を通すか持つかを決める。
    fn admit(&self, start: &StartTalk) -> Admission;
    /// 通した開始・放した開始のトークが終わった（古いトークの遅れた完了では呼ばれない）。
    fn ended(&self, talk_id: TalkId);
}
