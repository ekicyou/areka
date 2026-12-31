//! nicxlive の実行時の持ち主と、呼び直しの見張り（RuntimeGate）。

use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::mem::{self, ManuallyDrop};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::null_mut;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};

use nicxlive_sys::{
    NICX_OK, NicxResult, nicx_runtime_init, nicx_runtime_term, nicx_set_log_callback,
};

use crate::error::{Error, Result, check};
use crate::log::{TARGET, relay};

/// 実行時の持ち主。
///
/// If its thread ends with leaked renderers, it stays the owner for the rest of the process:
/// thread ids are not reused, and no other thread may end the runtime for it.
struct Owner {
    thread: ThreadId,
    renderers: usize,
}

static OWNER: Mutex<Option<Owner>> = Mutex::new(None);

fn lock_owner() -> MutexGuard<'static, Option<Owner>> {
    OWNER.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 生きている Renderer 1 つ分の、実行時の持ち分。最後の 1 つを手放すと実行時が終わる。
///
/// Take it and drop it inside a [`Call`].
pub(crate) struct RuntimeShare {
    _not_send: PhantomData<*const ()>,
}

impl RuntimeShare {
    #[cfg_attr(not(test), expect(dead_code, reason = "no caller yet"))]
    pub(crate) fn acquire() -> Result<Self> {
        let thread = thread::current().id();
        let mut owner = lock_owner();
        match owner.as_mut() {
            Some(current) if current.thread != thread => return Err(Error::OtherThread),
            Some(current) => current.renderers += 1,
            None => {
                let (op, result) = start_runtime();
                if result == NICX_OK {
                    *owner = Some(Owner {
                        thread,
                        renderers: 1,
                    });
                } else {
                    // A success leaves the last error text of the failed start as it is.
                    stop_runtime();
                }
                drop(owner);
                check(op, result)?;
            }
        }
        Ok(Self {
            _not_send: PhantomData,
        })
    }
}

impl Drop for RuntimeShare {
    fn drop(&mut self) {
        let mut owner = lock_owner();
        let Some(current) = owner.as_mut() else {
            return;
        };
        current.renderers -= 1;
        if current.renderers > 0 {
            return;
        }
        let results = stop_runtime();
        *owner = None;
        drop(owner);
        contain(|| {
            for (op, result) in results {
                let _ = check(op, result);
            }
        });
    }
}

// The two functions below run under the lock of `OWNER`, so they must not reach a `tracing` subscriber:
// the log callback is set after the start and removed before the end, and `check` waits for the unlock.

fn start_runtime() -> (&'static str, NicxResult) {
    // SAFETY: there is no owner and the lock is held, so no other thread is in nicxlive.
    let started = unsafe { nicx_runtime_init() };
    if started != NICX_OK {
        return ("nicx_runtime_init", started);
    }
    // SAFETY: as above; `relay` ignores the user data, does not unwind and does not call the shim.
    let set = unsafe { nicx_set_log_callback(Some(relay), null_mut()) };
    ("nicx_set_log_callback", set)
}

fn stop_runtime() -> [(&'static str, NicxResult); 2] {
    // SAFETY: no renderer is left and the lock is held, so nothing else is in nicxlive or uses its handles.
    unsafe {
        [
            (
                "nicx_set_log_callback",
                nicx_set_log_callback(None, null_mut()),
            ),
            ("nicx_runtime_term", nicx_runtime_term()),
        ]
    }
}

/// このスレッドが今していること。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mark {
    /// 何もしていない。
    Idle,
    /// 呼び出しの中。
    InCall,
    /// 命令の窓の中。
    InWindow,
}

type CleanUp = Box<dyn FnOnce()>;

// Neither has a destructor, so a renderer that is dropped by a destructor of another thread local still reaches them.
thread_local! {
    static MARK: Cell<Mark> = const { Cell::new(Mark::Idle) };
    static DEFERRED: ManuallyDrop<RefCell<Vec<CleanUp>>> =
        const { ManuallyDrop::new(RefCell::new(Vec::new())) };
}

/// nicxlive を呼ぶ操作の入口。印が `Idle` でなければ `Error::Reentrant` を返す。
///
/// Hold the result until the operation is over, [`check`] included: the clean-ups that run when it is
/// dropped can replace the last error text.
pub(crate) fn enter(op: &'static str) -> Result<Call> {
    if MARK.get() != Mark::Idle {
        return Err(Error::Reentrant { op });
    }
    MARK.set(Mark::InCall);
    Ok(Call {
        _not_send: PhantomData,
    })
}

/// 呼び出しの中の印。手放すと、後回しの後始末を済ませてから `Idle` に戻す。
pub(crate) struct Call {
    _not_send: PhantomData<*const ()>,
}

impl Call {
    /// 利用者の関数を、命令の窓の中の印で呼ぶ。戻るか panic すると、呼び出しの中の印に戻る。
    #[cfg_attr(not(test), expect(dead_code, reason = "no caller yet"))]
    pub(crate) fn window<R>(&self, f: impl FnOnce() -> R) -> R {
        struct Close;
        impl Drop for Close {
            fn drop(&mut self) {
                MARK.set(Mark::InCall);
            }
        }
        MARK.set(Mark::InWindow);
        let _close = Close;
        f()
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        loop {
            let clean_ups = DEFERRED.with(|deferred| deferred.take());
            if clean_ups.is_empty() {
                break;
            }
            for clean_up in clean_ups {
                contain(clean_up);
            }
        }
        MARK.set(Mark::Idle);
    }
}

/// 手放された値の後始末を実行する。印が `Idle` でなければ、`Idle` に戻る所まで後回しにする。
///
/// A panic of `work` does not leave this function or the [`Call`] that runs it later.
#[cfg_attr(not(test), expect(dead_code, reason = "no caller yet"))]
pub(crate) fn clean_up(work: impl FnOnce() + 'static) {
    DEFERRED.with(|deferred| deferred.borrow_mut().push(Box::new(work)));
    // On `Err`, the call that holds the mark runs the work.
    drop(enter("clean up"));
}

/// 後始末の panic を外へ出さない。巻き戻しの途中で外へ出ると、プロセスが止まるため。
fn contain(work: impl FnOnce()) {
    if panics(work) {
        panics(|| tracing::error!(target: TARGET, "a clean-up panicked"));
    }
}

fn panics(work: impl FnOnce()) -> bool {
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(()) => false,
        Err(payload) => {
            // Dropping the payload could panic again.
            mem::forget(payload);
            true
        }
    }
}

#[cfg(test)]
#[path = "gate_tests.rs"]
pub(crate) mod tests;
