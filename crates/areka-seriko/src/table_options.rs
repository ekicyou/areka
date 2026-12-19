//! 表の option の写し（排他の相手・`shared-index` の pattern 番号の列）。

/// 1 本の animation の option の写し。書いていない animation は既定（すべて `None`）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoopOptions {
    /// `exclusive` を書いたときの相手。
    pub exclusive: Option<ExclusiveTargets>,
    /// `shared-index` のとき、`frames` と同じ並びの pattern 番号。
    pub shared_patterns: Option<Box<[u32]>>,
}

/// 排他の相手。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExclusiveTargets {
    /// 並びなし: 同じ面の、着せ替えの animation でないすべて。
    AllButBinds,
    /// 並びに書いた animation の ID。
    Listed(Box<[u32]>),
}
