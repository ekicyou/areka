//! 記憶の置き場ごとに areka を 1 つにする見張りと、2 つ目からの頼みの受け口。

pub(crate) mod door;
pub mod enter;
#[doc(hidden)]
pub mod facts;
pub mod inbox;
pub(crate) mod name;
pub mod policy;
pub(crate) mod win32;
pub mod wire;

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use areka_actor::{ActorHandle, spawn_actor};

pub use self::name::settle;

use self::door::serve_clients;
use self::enter::{EntryPorts, Exchange, Take, UnguardedWhy, Verdict};
use self::inbox::Inbox;
use self::policy::{GuardWords, Plan, plan_for};
use self::win32::{GuardMutex, Identity, OsFailure, PipeEnd, StopSignal};
use self::wire::BootAsk;

/// 受け口を作り直し続ける長さ。落ちた areka のパイプを、OS が片付け終えるまで。
const OPEN_LIMIT: Duration = Duration::from_secs(2);
/// 受け口を作り直す間隔。
const OPEN_PAUSE: Duration = Duration::from_millis(50);
/// 受け口のスレッドの終わりを待つ上限。
const STOP_LIMIT: Duration = Duration::from_secs(1);

/// 取れた見張り。取ったスレッドで持ち、終わりに [`BootGuard::release`] で放す。
pub struct BootGuard {
    inbox: Arc<Inbox>,
    me: Identity,
    pipe: String,
    // 放さずに落とすときも、受け口がミューテックスより先に閉じる並び。
    door: Option<DoorThread>,
    mutex: GuardMutex,
}

impl BootGuard {
    /// 受け口のスレッドを起こす。開けなければ記録を残し、見張りは持ち続ける。
    pub fn open_door(&mut self) {
        let stop = match StopSignal::new() {
            Ok(stop) => stop,
            Err(failure) => return door_unavailable(&self.pipe, failure),
        };
        let (pipe, me) = (self.pipe.clone(), self.me.clone());
        let (inbox, stopped) = (self.inbox.clone(), stop.clone());
        let (ending, ended) = mpsc::channel::<()>();
        let (_, thread) = spawn_actor::<(), _>("boot-door", move |_| {
            // パイプを閉じた後に落ちて、終わりを知らせる。
            let _ending = ending;
            run_door(&pipe, &me, &stopped, &inbox);
        });
        self.door = Some(DoorThread {
            stop,
            ended,
            thread: Some(thread),
        });
    }

    /// 届いた頼みの箱。
    pub fn inbox(&self) -> &Arc<Inbox> {
        &self.inbox
    }

    /// 箱を閉じ切り、受け口を止め、見張りを放す。残っていた頼みを返す（呼び手が記録する）。
    #[must_use]
    pub fn release(self) -> Vec<BootAsk> {
        let left = self.inbox.shut();
        // 逆にすると、次の areka が見張りを取っても受け口を作れない。
        drop(self.door);
        drop(self.mutex);
        left
    }
}

/// 受け口のスレッド。落とすと、止めて終わりを待つ。
struct DoorThread {
    stop: StopSignal,
    /// スレッドの終わりで切れる。
    ended: Receiver<()>,
    thread: Option<ActorHandle>,
}

impl Drop for DoorThread {
    fn drop(&mut self) {
        self.stop.raise();
        if self.ended.recv_timeout(STOP_LIMIT) == Err(RecvTimeoutError::Timeout) {
            tracing::warn!(
                event = "boot_door_stop_timeout",
                "[boot_guard] 受け口の終わりを待ちきれません（切り離して先へ進みます）"
            );
        } else if let Some(thread) = self.thread.take() {
            // panic は `join` が記録する。
            let _ = thread.join();
        }
    }
}

/// 受け口を作り、止める合図が来るまで頼みを受ける。
fn run_door(pipe: &str, me: &Identity, stop: &StopSignal, inbox: &Inbox) {
    let give_up = Instant::now() + OPEN_LIMIT;
    let mut door = loop {
        match PipeEnd::open_door(pipe, me, stop.clone()) {
            Ok(door) => break door,
            Err(failure) if Instant::now() >= give_up => return door_unavailable(pipe, failure),
            Err(_) if stop.wait(OPEN_PAUSE) => return,
            Err(_) => {}
        }
    };
    serve_clients(&mut door, inbox);
}

fn door_unavailable(pipe: &str, failure: OsFailure) {
    tracing::error!(
        event = "boot_door_unavailable",
        call = failure.call,
        code = failure.code,
        pipe,
        "[boot_guard] 受け口を開けません（2 つ目の areka からの頼みは受け取れません）"
    );
}

/// 起動の入口で 1 回呼び、見張りを取るか、動いている areka へ頼むかを決める。
pub fn enter(
    readonly: bool,
    words: GuardWords,
    profile_dir: &Path,
    ask: &BootAsk,
) -> (Verdict, Option<BootGuard>) {
    let has_payload = ask.ghost.is_some() || !ask.archives.is_empty();
    let plan = plan_for(readonly, words, has_payload);
    if plan == Plan::Skip {
        checked("skipped", profile_dir);
        return (Verdict::Unguarded(UnguardedWhy::ReadOnly), None);
    }
    enter_as(win32::identity(), plan, profile_dir, ask)
}

fn enter_as(
    me: Result<Identity, OsFailure>,
    plan: Plan,
    profile_dir: &Path,
    ask: &BootAsk,
) -> (Verdict, Option<BootGuard>) {
    let (verdict, guard) = match me {
        Ok(me) => {
            let names = name::guard_names(&me.sid, me.session_id, &name::settle(profile_dir));
            let mut ports = OsPorts {
                mutex: GuardMutex::new(&names.mutex),
                pipe: &names.pipe,
                profile_dir,
                checked: false,
            };
            let verdict = enter::run(plan, ask, &mut ports);
            let mutex = ports.mutex;
            let guard = (verdict == Verdict::Guarded).then(|| BootGuard {
                inbox: Arc::default(),
                me,
                pipe: names.pipe,
                door: None,
                mutex,
            });
            (verdict, guard)
        }
        Err(OsFailure { call, code }) => {
            checked("unusable", profile_dir);
            unusable(call, code);
            (Verdict::Unguarded(UnguardedWhy::Unusable), None)
        }
    };
    if let Verdict::Unguarded(why) = verdict {
        shared_profile(why, profile_dir);
    }
    (verdict, guard)
}

/// 本物の見張りと受け口。見張りを最初に確かめた結果と、使えない理由を記録する。
struct OsPorts<'a> {
    mutex: GuardMutex,
    pipe: &'a str,
    profile_dir: &'a Path,
    /// 確かめた結果を、もう記録したか。
    checked: bool,
}

impl EntryPorts for OsPorts<'_> {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn try_take(&mut self, wait: Duration) -> Take {
        let take = self.mutex.try_take(wait);
        if !std::mem::replace(&mut self.checked, true) {
            let result = match take {
                Take::Taken => "taken",
                Take::Held | Take::Denied => "running",
                Take::Unusable { .. } => "unusable",
            };
            checked(result, self.profile_dir);
        }
        if let Take::Unusable { call, code } = take {
            unusable(call, code);
        }
        take
    }

    fn exchange(&mut self, frame: &[u8], yield_foreground: bool, deadline: Instant) -> Exchange {
        win32::exchange(self.pipe, frame, yield_foreground, deadline)
    }
}

fn checked(result: &str, profile_dir: &Path) {
    tracing::info!(
        event = "boot_guard_checked",
        result,
        profile = %profile_dir.display(),
        "[boot_guard] 記憶の置き場の見張りを確かめました"
    );
}

fn unusable(call: &str, code: u32) {
    tracing::error!(
        event = "boot_guard_unusable",
        call,
        code,
        "[boot_guard] 見張りを使えません（見張りなしで起動します）"
    );
}

fn shared_profile(why: UnguardedWhy, profile_dir: &Path) {
    let (reason, maybe_accepted) = match why {
        UnguardedWhy::Unanswered {
            why,
            maybe_accepted,
        } => (format!("{why:?}"), maybe_accepted),
        why => (format!("{why:?}"), false),
    };
    tracing::warn!(
        event = "boot_guard_shared_profile",
        reason,
        maybe_accepted,
        profile = %profile_dir.display(),
        "[boot_guard] 見張りなしで起動します（ほかの areka と同じ記憶を書き合うことがあります）"
    );
}

#[cfg(test)]
#[path = "boot_guard_tests.rs"]
mod tests;
