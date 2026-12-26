//! 実行系の外から sylphya へ書く仕事を数え、終了のとき、記憶を閉じる前に上限つきで済むのを待つ部品。

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// 残りの書きを待つ上限。切り替えでは UI スレッドが待つので長くしない。
pub(crate) const OUTSIDE_WRITES_LIMIT: Duration = Duration::from_secs(3);

/// まだ済んでいない外からの書きの数。
#[derive(Clone, Default)]
pub(crate) struct OutsideWrites(Arc<Shared>);

#[derive(Default)]
struct Shared {
    pending: Mutex<usize>,
    done: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, usize> {
        self.pending.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// 外からの書き 1 件の札。書く仕事が持ち、落とすと済んだことになる。
#[must_use = "落とすと書きが済んだことになる"]
pub struct OutsideWriteTicket(Arc<Shared>);

impl Drop for OutsideWriteTicket {
    fn drop(&mut self) {
        *self.0.lock() -= 1;
        self.0.done.notify_all();
    }
}

impl OutsideWrites {
    pub(crate) fn ticket(&self) -> OutsideWriteTicket {
        *self.0.lock() += 1;
        OutsideWriteTicket(self.0.clone())
    }

    /// 札が全部落ちるのを `limit` まで待ち、残った数を返す。
    pub(crate) fn wait(&self, limit: Duration) -> usize {
        let deadline = Instant::now() + limit;
        let mut pending = self.0.lock();
        while *pending > 0 {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            pending = self
                .0
                .done
                .wait_timeout(pending, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
        *pending
    }
}

#[cfg(test)]
#[path = "outside_writes_tests.rs"]
mod tests;
