//! 起動の入口で、見張りを取る・頼む・待つのくり返し。

use std::time::{Duration, Instant};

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
