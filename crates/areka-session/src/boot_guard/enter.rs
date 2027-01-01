//! 起動の入口で、見張りを取る・頼む・待つのくり返し。

use std::time::{Duration, Instant};

use super::policy::{EXCHANGE_LIMIT, Patience, Plan, RETRY_SLICE};
use super::wire::{BootAsk, encode};

/// 見張りを取ろうとした結果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Take {
    Taken,
    /// ほかの areka が持っている。
    Held,
    /// 在るが、権限の違いで開けない。
    Denied,
    /// 見張りの仕組みそのものを使えない。
    Unusable {
        call: &'static str,
        code: u32,
    },
}

/// 頼みを 1 回送った結果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Exchange {
    Accepted,
    Closing,
    /// 答えが無い。`sent` は頼みを送り終えた後か。
    Silent {
        sent: bool,
        why: SilentWhy,
    },
    Refused(RefusedWhy),
}

/// 1 つ目の areka の答えが無かった理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SilentWhy {
    /// 受け口が無い。
    NoDoor,
    /// 受け口がほかの頼みを扱っている。
    Busy,
    /// 権限の違いで受け口を開けない。
    Denied,
    TimedOut,
    /// 頼みが取り出されなかった。
    NotPicked,
    /// つながりが切れた（OS のエラーの番号）。
    Broken(u32),
}

/// 頼みが断られた理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefusedWhy {
    TooLong {
        bytes: usize,
    },
    Malformed,
    /// 版が合わない。`theirs` は読めた相手の版。
    Version {
        theirs: Option<u16>,
    },
}

/// 起動の入口が使う、OS と時計の口。
pub(crate) trait EntryPorts {
    /// 今の時刻。
    fn now(&self) -> Instant;
    /// 空くのを `wait` まで待つ。開けないとき（Denied）も `wait` だけ待ってから返す。
    fn try_take(&mut self, wait: Duration) -> Take;
    /// 頼みを 1 回送り、答えを 1 つ読む。
    fn exchange(&mut self, frame: &[u8], yield_foreground: bool, deadline: Instant) -> Exchange;
}

/// 頼みを引き渡せなかった理由（最後のやり取りの答え）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GaveUpWhy {
    Silent(SilentWhy),
    /// 上限まで「終わる途中」だった。
    StillClosing,
    Refused(RefusedWhy),
}

/// 見張りなしで起動する理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnguardedWhy {
    ReadOnly,
    /// 起動オプションが、頼まずに起動すると決めた。
    AskedByOption,
    Unusable,
    /// 頼みを引き渡せず、起動オプションのとおりに自分で起動する。
    Unanswered {
        why: GaveUpWhy,
        maybe_accepted: bool,
    },
}

/// 起動の入口の決め。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// 見張りを持って起動する。
    Guarded,
    /// 見張りなしで起動する。
    Unguarded(UnguardedWhy),
    HandedOver,
    /// 起動せずに終わる。`maybe_accepted` は、送り終えた頼みの答えを読めないままか。
    GaveUp {
        why: GaveUpWhy,
        maybe_accepted: bool,
    },
}

/// 見張りの待ちは、頼んだ長さよりこれだけ早く戻りうる。
const WAIT_ERROR: Duration = Duration::from_millis(1);

/// 見張りを取るか、頼みを渡すか、あきらめるまで、くり返す。
pub(crate) fn run(plan: Plan, ask: &BootAsk, ports: &mut impl EntryPorts) -> Verdict {
    if plan == Plan::Skip {
        return Verdict::Unguarded(UnguardedWhy::ReadOnly);
    }
    let started = ports.now();
    match ports.try_take(Duration::ZERO) {
        Take::Taken => return Verdict::Guarded,
        Take::Unusable { .. } => return Verdict::Unguarded(UnguardedWhy::Unusable),
        Take::Held | Take::Denied => {}
    }
    let Plan::TakeOrAsk {
        boot_when_unanswered,
    } = plan
    else {
        return Verdict::Unguarded(UnguardedWhy::AskedByOption);
    };
    let give_up = |why, maybe_accepted| {
        if boot_when_unanswered {
            Verdict::Unguarded(UnguardedWhy::Unanswered {
                why,
                maybe_accepted,
            })
        } else {
            Verdict::GaveUp {
                why,
                maybe_accepted,
            }
        }
    };
    let frame = match encode(ask) {
        Ok(frame) => frame,
        Err(bytes) => return give_up(GaveUpWhy::Refused(RefusedWhy::TooLong { bytes }), false),
    };
    let yield_foreground = !ask.archives.is_empty();

    let mut patience = Patience::new(started);
    let mut closing_answers = 0_u32;
    let mut maybe_accepted = false;
    loop {
        let answer = ports.exchange(&frame, yield_foreground, ports.now() + EXCHANGE_LIMIT);
        let why = match answer {
            Exchange::Accepted => return Verdict::HandedOver,
            Exchange::Refused(why) => return give_up(GaveUpWhy::Refused(why), maybe_accepted),
            Exchange::Closing => {
                patience.heard_closing(ports.now());
                closing_answers += 1;
                maybe_accepted = false;
                GaveUpWhy::StillClosing
            }
            Exchange::Silent { sent, why } => {
                // 取り出されなかった頼みは、もう列に無い。
                maybe_accepted = why != SilentWhy::NotPicked && (sent || maybe_accepted);
                GaveUpWhy::Silent(why)
            }
        };

        let deadline = patience.deadline();
        let mut wait = RETRY_SLICE.min(deadline.saturating_duration_since(ports.now()));
        loop {
            match ports.try_take(wait) {
                Take::Taken => {
                    tracing::info!(
                        event = "boot_guard_waited",
                        ms = ports.now().duration_since(started).as_millis() as u64,
                        closing_answers,
                        "[boot_guard] 待った後に見張りを取りました"
                    );
                    return Verdict::Guarded;
                }
                Take::Unusable { .. } => return Verdict::Unguarded(UnguardedWhy::Unusable),
                Take::Held | Take::Denied => {}
            }
            let left = deadline.saturating_duration_since(ports.now());
            if left >= EXCHANGE_LIMIT {
                break;
            }
            if wait <= WAIT_ERROR {
                return give_up(why, maybe_accepted);
            }
            wait = left;
        }
    }
}

#[cfg(test)]
#[path = "enter_tests.rs"]
mod tests;
