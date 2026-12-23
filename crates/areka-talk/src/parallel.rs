//! パラレルの流れの識別と、台本の先頭の印の判定。

use crate::TalkId;

/// 印の `\!` の名前。
pub const PARALLEL_COMMAND: &str = "parallel";

/// 台本がパラレルの 1 本か。最初の文字から `\![parallel]` で始まるかだけを見る（純粋）。
pub fn is_parallel_script(script: &str) -> bool {
    script.starts_with(r"\![parallel]")
}

/// パラレルの流れの識別。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ParallelId {
    /// パラレルの 1 本。番号は kanade がトークと同じ数え手から取る。
    Script(TalkId),
    /// 主のトーク `talk` の `index` 番目（1 から）のパラレルの区間。
    Section { talk: TalkId, index: u32 },
}

/// 合図を運んだ流れ（主のトークか、パラレルの流れ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FlowId {
    /// 主のトーク。
    Main(TalkId),
    /// パラレルの流れ。
    Parallel(ParallelId),
}

impl FlowId {
    /// 主のトークならその番号。
    pub fn main_talk(self) -> Option<TalkId> {
        match self {
            Self::Main(talk_id) => Some(talk_id),
            Self::Parallel(_) => None,
        }
    }

    /// パラレルの流れならその識別。
    pub fn parallel(self) -> Option<ParallelId> {
        match self {
            Self::Main(_) => None,
            Self::Parallel(id) => Some(id),
        }
    }
}

/// パラレルの 1 本の流れの終わり（再生 → dispatcher → kanade）。区間では送らない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParallelDone {
    /// 終わったパラレルの 1 本の番号。
    pub talk_id: TalkId,
    /// 終わり方。
    pub reason: ParallelEndReason,
}

/// パラレルの 1 本の終わり方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParallelEndReason {
    /// 末尾か `\e` まで再生した。
    Ended,
    /// 途中で止めた。
    Stopped,
}

#[cfg(test)]
#[path = "parallel_tests.rs"]
mod tests;
