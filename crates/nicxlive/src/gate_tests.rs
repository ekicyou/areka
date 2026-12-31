use std::panic::panic_any;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

/// 実行時を取り合う単体テストの共通の錠。[`RuntimeShare`] より先に取り、後で手放す。
///
/// Tests that emit events of nicxlive take it too: without a subscriber they can be the first to reach an event while
/// another test has one installed, and `tracing` would then keep that event switched off in every thread
/// until the next subscriber is installed.
pub(crate) fn runtime_lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

fn is_refused() -> bool {
    matches!(enter("inner"), Err(Error::Reentrant { op: "inner" }))
}

fn on_another_thread<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> R {
    thread::spawn(f).join().unwrap()
}

fn another_thread_is_refused() -> bool {
    on_another_thread(|| matches!(RuntimeShare::acquire(), Err(Error::OtherThread)))
}

/// 後始末が走った順の記録。
#[derive(Clone, Default)]
struct Ran(Rc<RefCell<Vec<u32>>>);

impl Ran {
    fn defer(&self, number: u32) {
        let ran = self.clone();
        clean_up(move || ran.push(number));
    }

    fn push(&self, number: u32) {
        assert!(is_refused(), "a clean-up runs with the mark set");
        self.0.borrow_mut().push(number);
    }

    fn numbers(&self) -> Vec<u32> {
        self.0.borrow().clone()
    }
}

#[test]
fn entries_are_refused_until_the_call_is_over() {
    let call = enter("outer").unwrap();
    assert!(is_refused());
    call.window(|| {
        assert_eq!(MARK.get(), Mark::InWindow);
        assert!(is_refused());
    });
    assert_eq!(MARK.get(), Mark::InCall);
    assert!(is_refused());
    assert!(on_another_thread(|| enter("elsewhere").is_ok()));

    drop(call);
    assert!(enter("next").is_ok());
}

#[test]
fn panic_in_a_call_or_a_window_puts_the_mark_back() {
    let ran = Ran::default();
    let result = catch_unwind(AssertUnwindSafe(|| {
        let _call = enter("call").unwrap();
        ran.defer(1);
        panic!("in the call");
    }));
    assert!(result.is_err());
    assert_eq!((MARK.get(), ran.numbers()), (Mark::Idle, vec![1]));

    let result = catch_unwind(AssertUnwindSafe(|| {
        struct Flush(Ran);
        impl Drop for Flush {
            fn drop(&mut self) {
                let in_call = MARK.get() == Mark::InCall;
                self.0.0.borrow_mut().push(if in_call { 2 } else { 0 });
            }
        }
        let call = enter("frame").unwrap();
        let _flush = Flush(ran.clone());
        call.window(|| {
            ran.defer(3);
            panic!("in the window");
        });
    }));
    assert!(result.is_err());
    assert_eq!((MARK.get(), ran.numbers()), (Mark::Idle, vec![1, 2, 3]));
}

#[test]
fn deferred_clean_ups_run_in_order_when_the_mark_returns() {
    let ran = Ran::default();
    let call = enter("frame").unwrap();
    ran.defer(1);
    call.window(|| {
        let nested = ran.clone();
        clean_up(move || {
            nested.defer(4);
            nested.push(2);
        });
    });
    ran.defer(3);
    assert_eq!(ran.numbers(), []);

    drop(call);
    assert_eq!(ran.numbers(), [1, 2, 3, 4]);
    assert_eq!(MARK.get(), Mark::Idle);

    ran.defer(5);
    assert_eq!(ran.numbers(), [1, 2, 3, 4, 5]);
    assert_eq!(MARK.get(), Mark::Idle);
}

pub(crate) struct PanicsOnDrop;

impl Drop for PanicsOnDrop {
    fn drop(&mut self) {
        panic!("the payload is dropped");
    }
}

#[test]
fn panic_in_a_clean_up_neither_escapes_nor_loses_the_others() {
    let _lock = runtime_lock();
    let ran = Ran::default();
    let defer_all = || {
        ran.defer(1);
        clean_up(|| panic!("first"));
        clean_up(|| panic_any(PanicsOnDrop));
        ran.defer(2);
    };

    let call = enter("call").unwrap();
    defer_all();
    drop(call);
    assert_eq!(ran.numbers(), [1, 2]);

    let unwound = catch_unwind(AssertUnwindSafe(|| {
        let _call = enter("call").unwrap();
        defer_all();
        panic_any("original");
    }));
    assert_eq!(unwound.unwrap_err().downcast_ref(), Some(&"original"));
    assert_eq!(ran.numbers(), [1, 2, 1, 2]);
    assert_eq!(MARK.get(), Mark::Idle);
}

#[test]
fn last_share_frees_the_runtime_for_another_thread() {
    let _lock = runtime_lock();
    let first = RuntimeShare::acquire().unwrap();
    let second = RuntimeShare::acquire().unwrap();
    assert!(another_thread_is_refused());
    drop(first);
    assert!(another_thread_is_refused());
    drop(second);

    on_another_thread(|| {
        let _share = RuntimeShare::acquire().unwrap();
        assert!(another_thread_is_refused());
    });
    assert!(RuntimeShare::acquire().is_ok());
}

// The clock of nicxlive belongs to the thread that started it, so a start from another thread throws.
#[test]
fn failed_start_leaves_no_owner() {
    let _lock = runtime_lock();
    // SAFETY: the lock keeps the other tests out of the runtime.
    assert_eq!(unsafe { nicx_runtime_init() }, NICX_OK);

    on_another_thread(|| {
        assert!(matches!(
            RuntimeShare::acquire(),
            Err(Error::Exception { op: "nicx_runtime_init", message }) if !message.is_empty()
        ));
        assert!(lock_owner().is_none());
        assert!(RuntimeShare::acquire().is_ok());
    });
}

#[test]
fn panic_under_the_lock_does_not_block_the_runtime() {
    let _lock = runtime_lock();
    let poisoned = thread::spawn(|| {
        let _owner = lock_owner();
        panic!("under the lock");
    });
    assert!(poisoned.join().is_err());
    assert!(RuntimeShare::acquire().is_ok());
}

#[test]
fn share_in_a_thread_local_is_released_when_its_thread_ends() {
    struct Holder(Option<RuntimeShare>);
    impl Drop for Holder {
        fn drop(&mut self) {
            let share = self.0.take();
            clean_up(move || {
                drop(share);
                DROPPED.fetch_add(1, Ordering::Relaxed);
            });
        }
    }
    static DROPPED: AtomicUsize = AtomicUsize::new(0);
    thread_local! {
        static HOLDER: RefCell<Holder> = const { RefCell::new(Holder(None)) };
    }

    let _lock = runtime_lock();
    on_another_thread(|| {
        // The holder is touched before the gate, so its destructor is the last one to run.
        HOLDER.with_borrow_mut(|holder| {
            let _call = enter("new").unwrap();
            holder.0 = Some(RuntimeShare::acquire().unwrap());
            clean_up(|| {});
        });
    });
    assert_eq!(DROPPED.load(Ordering::Relaxed), 1);
    assert!(RuntimeShare::acquire().is_ok());
}

#[test]
fn thread_that_leaked_its_share_stays_the_owner() {
    let _lock = runtime_lock();
    on_another_thread(|| mem::forget(RuntimeShare::acquire().unwrap()));
    assert!(matches!(RuntimeShare::acquire(), Err(Error::OtherThread)));

    *lock_owner() = None;
    stop_runtime();
}
