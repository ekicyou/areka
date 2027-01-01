//! 起動オプションごとの見張りの扱い方と、待つ上限。

use std::time::{Duration, Instant};

/// `--option` の 2 語。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GuardWords {
    pub boot_unlock: bool,
    pub standalone: bool,
}

/// 起動オプションから決まる見張りの扱い。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Plan {
    /// 調べない（readonly）。
    Skip,
    /// 取れなければ、送らずに起動する。
    TakeOrBoot,
    /// 取れなければ頼む。だめだったときに自分で起動するか。
    TakeOrAsk { boot_when_unanswered: bool },
}

/// `--option` の語と頼みの有無から、見張りの扱いを決める。
pub(crate) fn plan_for(readonly: bool, words: GuardWords, has_payload: bool) -> Plan {
    if readonly {
        Plan::Skip
    } else if words.standalone || (words.boot_unlock && !has_payload) {
        Plan::TakeOrBoot
    } else {
        Plan::TakeOrAsk {
            boot_when_unanswered: words.boot_unlock,
        }
    }
}

/// 「終わる途中」と答え続ける相手を、起動から数えて待つ上限。
pub(crate) const CLOSING_LIMIT: Duration = Duration::from_secs(40);
/// 最後の答え（無ければ起動）から、答えの無い相手を待つ上限。
pub(crate) const SILENT_LIMIT: Duration = Duration::from_secs(10);
/// 1 回のやり取りの上限。
pub(crate) const EXCHANGE_LIMIT: Duration = Duration::from_secs(2);
/// 列に入れた頼みを UI が取り出すのを待つ上限。
pub(crate) const PICKUP_LIMIT: Duration = Duration::from_millis(1500);
/// 次のやり取りまで、見張りが空くのを待つ長さ。
pub(crate) const RETRY_SLICE: Duration = Duration::from_millis(200);

/// 待つ上限の計算（時計は引数）。
pub(crate) struct Patience {
    started: Instant,
    last_closing: Option<Instant>,
}

impl Patience {
    /// `started` から数え始める。
    pub fn new(started: Instant) -> Self {
        Self {
            started,
            last_closing: None,
        }
    }

    /// 「終わる途中」の答えを聞いた時刻を覚える。
    pub fn heard_closing(&mut self, now: Instant) {
        self.last_closing = Some(now);
    }

    /// 待つのをやめる時刻。
    pub fn deadline(&self) -> Instant {
        match self.last_closing {
            Some(heard) => (heard + SILENT_LIMIT).min(self.started + CLOSING_LIMIT),
            None => self.started + SILENT_LIMIT,
        }
    }
}

#[cfg(test)]
#[path = "policy_tests.rs"]
mod tests;
