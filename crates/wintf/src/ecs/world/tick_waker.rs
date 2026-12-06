//! 背景のスレッドから次の tick を起こす公開の口（手形と、送ると起こす送り口）。
//!
//! tick の門が有効だと、旗の立たない画面更新では tick を省く。アプリが自分のスレッドで
//! 作った結果を UI スレッドの係が汲むなら、届けたことを門に知らせないと結果は次の心拍まで
//! 汲まれない。その知らせの口がここで、アプリは起床の旗（`tick_wake`）に直に触らない。
//!
//! 門が無効でも呼んでよい（回す回が変わらないだけ）。どのスレッドからでも、何度でも
//! 呼べる（何度呼んでも次の 1 回を起こすだけ）。

use std::sync::mpsc;
use std::time::Duration;

use dola::TimePoint;

use super::tick_wake;

/// 次の tick を起こす手形（複製でき、どのスレッドからでも使える）。
///
/// wintf に依存しない部品へは、`move || waker.wake()` の閉包として渡せる。
#[derive(Clone, Copy, Debug, Default)]
pub struct TickWaker {
    _private: (),
}

impl TickWaker {
    /// 手形を作る。
    pub const fn new() -> Self {
        Self { _private: () }
    }

    /// 次の画面更新で tick を回させる。
    pub fn wake(&self) {
        tick_wake::mark(tick_wake::APP);
    }

    /// 今から `after` 経った後の最初の画面更新で tick を回させる（返事の打ち切りなど）。
    ///
    /// 預かるのは全体で最も早い 1 つなので、遅い時刻を後から預けても早い方は消えない。
    pub fn wake_after(&self, after: Duration) {
        tick_wake::arm_after(after);
    }

    /// 時刻 `at`（`dola::now()` の物差し）の後の最初の画面更新で tick を回させる。
    ///
    /// 預かるのは全体で最も早い 1 つなので、遅い時刻を後から預けても早い方は消えない。
    pub fn wake_at(&self, at: TimePoint) {
        tick_wake::arm_deadline(at);
    }
}

/// 送るたびに次の tick を起こす送り口（`std::sync::mpsc::Sender` の包み）。
pub struct WakingSender<T> {
    inner: mpsc::Sender<T>,
    waker: TickWaker,
}

impl<T> WakingSender<T> {
    /// 送り口を包む。
    pub fn new(inner: mpsc::Sender<T>) -> Self {
        Self {
            inner,
            waker: TickWaker::new(),
        }
    }

    /// 値を送り、次の tick を起こす（受け手が居ないときは起こさずに値を返す）。
    pub fn send(&self, value: T) -> Result<(), mpsc::SendError<T>> {
        self.inner.send(value)?;
        // 送った後に立てる。先に立てると、回った tick が値の届く前に汲み終える。
        self.waker.wake();
        Ok(())
    }
}

impl<T> Clone for WakingSender<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            waker: self.waker,
        }
    }
}

impl<T> std::fmt::Debug for WakingSender<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WakingSender").finish_non_exhaustive()
    }
}

/// 送ると次の tick を起こす通り道を作る（`std::sync::mpsc::channel` と同じ形）。
pub fn waking_channel<T>() -> (WakingSender<T>, mpsc::Receiver<T>) {
    let (tx, rx) = mpsc::channel();
    (WakingSender::new(tx), rx)
}

/// アプリのテストが、公開の口で起こしたかを確かめる口（本番の経路では呼ばない）。
///
/// 起こした跡はプロセスで 1 つなので、読むテストは同じ錠で互いを待たせること。
/// 送るだけのテスト（`WakingSender`・返信端）は錠を取らない。錠の外で立った跡は「起きた」の
/// 検査を偽の緑にしうるが、「起きていない」は主張しないので偽の赤にはならない。直しが効いて
/// いることは、直しを外して赤になるのを確かめて押さえる。
/// 機能 `test-support` でだけ組む（本番の利用者に旗の掃除と錠を見せない）。
#[cfg(any(test, feature = "test-support"))]
pub mod testing {
    use dola::TimePoint;

    use super::tick_wake;

    /// 起こした跡を読むテストが互いを待たせる錠（落ちたテストの毒化は無視する）。
    pub fn lock() -> std::sync::MutexGuard<'static, ()> {
        super::super::TICK_WAKE_TEST_LOCK
            .lock()
            .unwrap_or_else(|p| p.into_inner())
    }

    /// 立っている旗と預かった期限をすべて倒す。
    pub fn clear() {
        let _ = tick_wake::take(TimePoint::MAX);
    }

    /// 公開の口で起こされていたかを読み、旗を倒す。
    pub fn woken() -> bool {
        tick_wake::take(dola::now()).bits & tick_wake::APP.bits() != 0
    }

    /// 時刻 `at` で預かった期限が来ているかを読み、来ていれば期限を倒す（旗も倒す）。
    pub fn due_by(at: TimePoint) -> bool {
        tick_wake::take(at).deadline_due
    }
}

#[cfg(test)]
#[path = "tick_waker_tests.rs"]
mod tests;
