//! テストのバイナリの中だけで、印を付けたスレッドの確保と解放を区間ごとに数える仕掛け。
//!
//! テストのバイナリが 1 度だけ割り当て器を宣言する（lib のテストは `lib.rs` に
//! `#[cfg(test)]` 付きで、専用のバイナリは入口のファイルに）。
//!
//! ```text
//! #[global_allocator]
//! static ALLOC: alloc_count_kit::CountingAlloc = alloc_count_kit::CountingAlloc::new();
//! ```
//!
//! [`AllocSession::begin`] は呼んだスレッドに印を付け、その既定の受け手を数える窓の受け手にする。
//! 区間の後に起こした `areka-actor` のアクターはこの受け手を引き継ぎ、`actor` の区間を作った時に
//! 印が付く。[`AllocSession::window`] が開いている間、今の区間の持ち主の印のあるスレッドの
//! Rust の確保（`GlobalAlloc` を通る物）だけを数える。外の部品が OS のヒープを直に呼ぶ確保は数の外。
//! 本番の `[dependencies]` には置かない（`[dev-dependencies]` からだけ引く）。

use std::alloc::{GlobalAlloc, Layout, System};
use std::any::TypeId;
use std::backtrace::Backtrace;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use log_capture_kit::CaptureWindowMarker;

/// 区間の持ち主の受け手だけが答える目印（大きさ 0）。
pub type CountSessionMarker = [(); 0x616C_6C63];

static OPEN: AtomicBool = AtomicBool::new(false);
static GENERATION: AtomicU64 = AtomicU64::new(0);
static NEXT_GENERATION: AtomicU64 = AtomicU64::new(0);
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static REALLOCS: AtomicU64 = AtomicU64::new(0);
static FREES: AtomicU64 = AtomicU64::new(0);
static BYTES_ALLOCATED: AtomicU64 = AtomicU64::new(0);
static BYTES_FREED: AtomicU64 = AtomicU64::new(0);
static SITE_BUDGET: AtomicUsize = AtomicUsize::new(0);
static SITES: Mutex<Vec<AllocSite>> = Mutex::new(Vec::new());
static SESSION_LOCK: Mutex<()> = Mutex::new(());

thread_local! {
    static MARK: Cell<u64> = const { Cell::new(0) };
    static IN_KIT: Cell<bool> = const { Cell::new(false) };
}

fn counted() -> bool {
    OPEN.load(Ordering::Acquire)
        && MARK.with(Cell::get) == GENERATION.load(Ordering::Acquire)
        && !IN_KIT.with(Cell::get)
}

fn on_alloc(size: usize) {
    if counted() {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES_ALLOCATED.fetch_add(size as u64, Ordering::Relaxed);
        take_site(size);
    }
}

fn on_free(size: usize) {
    if counted() {
        FREES.fetch_add(1, Ordering::Relaxed);
        BYTES_FREED.fetch_add(size as u64, Ordering::Relaxed);
    }
}

fn on_realloc(old: usize, new: usize) {
    if counted() {
        REALLOCS.fetch_add(1, Ordering::Relaxed);
        if new >= old {
            BYTES_ALLOCATED.fetch_add((new - old) as u64, Ordering::Relaxed);
        } else {
            BYTES_FREED.fetch_add((old - new) as u64, Ordering::Relaxed);
        }
        take_site(new);
    }
}

fn take_site(size: usize) {
    if SITE_BUDGET
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1))
        .is_err()
    {
        return;
    }
    IN_KIT.set(true);
    let site = AllocSite {
        size,
        thread: std::thread::current()
            .name()
            .unwrap_or("<unnamed>")
            .to_owned(),
        backtrace: Backtrace::force_capture().to_string(),
    };
    SITES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(site);
    IN_KIT.set(false);
}

/// テストのバイナリが 1 行で宣言する割り当て器。
///
/// 確保の結果（番地・失敗）は変えずに [`System`] へ渡し、区間が開いていて今の区間の持ち主の
/// 印のあるスレッドの時だけ数える。
#[derive(Debug, Default)]
pub struct CountingAlloc;

impl CountingAlloc {
    /// 割り当て器を作る（`static` の初期化に使う）。
    pub const fn new() -> Self {
        Self
    }
}

// SAFETY: 確保・解放・再確保はすべて同じ引数のまま `System` へ渡し、その結果をそのまま返す。
// 数える側は確保をせず（場所の採取は `IN_KIT` の印の下で `System` へ渡るだけ）、番地にも触らない。
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: 呼び手が `GlobalAlloc::alloc` の約束（大きさ 0 でない `layout`）を守っている。
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            on_alloc(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: 呼び手が `GlobalAlloc::alloc_zeroed` の約束を守っている。
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            on_alloc(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        on_free(layout.size());
        // SAFETY: `ptr` はこの割り当て器（＝`System`）が同じ `layout` で返した番地。
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: `ptr` はこの割り当て器（＝`System`）が `layout` で返した番地で、
        // 呼び手が `GlobalAlloc::realloc` の約束（`new_size` の条件）を守っている。
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };
        if !new_ptr.is_null() {
            on_realloc(layout.size(), new_size);
        }
        new_ptr
    }
}

/// 区間の持ち主の既定の受け手。出来事は全部捨て、自分が既定のスレッドで区間が作られた時にそのスレッドへ印を付ける。
struct CountWindow {
    generation: u64,
}

impl tracing::Subscriber for CountWindow {
    fn enabled(&self, _meta: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _attrs: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        MARK.set(self.generation);
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _span: &tracing::span::Id, _values: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _span: &tracing::span::Id, _follows: &tracing::span::Id) {}
    fn event(&self, _event: &tracing::Event<'_>) {}
    fn enter(&self, _span: &tracing::span::Id) {}
    fn exit(&self, _span: &tracing::span::Id) {}
    unsafe fn downcast_raw(&self, id: TypeId) -> Option<*const ()> {
        let live = self.generation == GENERATION.load(Ordering::Acquire);
        let marker =
            id == TypeId::of::<CaptureWindowMarker>() || id == TypeId::of::<CountSessionMarker>();
        // 目印は大きさ 0・整列 1 の型なので、null でない `self` の番地はその正しい値を指す。
        (id == TypeId::of::<Self>() || (live && marker)).then_some(self as *const Self as *const ())
    }
}

/// 区間の持ち主。1 つのテストのバイナリで同時に 1 つ。
pub struct AllocSession {
    _default: tracing::dispatcher::DefaultGuard,
    _lock: MutexGuard<'static, ()>,
}

impl AllocSession {
    /// 錠を取り、呼んだスレッドに印を付け、数える窓の受け手をそのスレッドの既定に据える。
    ///
    /// # Panics
    ///
    /// バイナリが [`CountingAlloc`] を `#[global_allocator]` に宣言していないと、較正の確保が
    /// 1 と数えられないので panic する。
    pub fn begin() -> AllocSession {
        let lock = SESSION_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        log_capture_kit::ensure_interest_probes();
        let generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
        GENERATION.store(generation, Ordering::Release);
        MARK.set(generation);
        let default =
            tracing::dispatcher::set_default(&tracing::Dispatch::new(CountWindow { generation }));
        // 受け手を据える前に `never` が焼けた発行点（`actor` の区間ほか）を解く。
        tracing::callsite::rebuild_interest_cache();
        let session = AllocSession {
            _default: default,
            _lock: lock,
        };
        let (_, calibration) = session.window(|| drop(std::hint::black_box(Box::new(0u64))));
        assert_eq!(
            calibration.allocs, 1,
            "較正の確保を数えられない: このテストのバイナリは \
             #[global_allocator] に alloc_count_kit::CountingAlloc を宣言していない"
        );
        session
    }

    /// 区間を開いて `body` を回し、閉じて数を返す。区間は入れ子にしない。
    pub fn window<R>(&self, body: impl FnOnce() -> R) -> (R, AllocTally) {
        let (out, tally, _) = self.window_with_sites(0, body);
        (out, tally)
    }

    /// 数に加えて、初めの `max_sites` 個の確保の場所（大きさ・スレッドの名前・呼び出しの経路）を採る。
    pub fn window_with_sites<R>(
        &self,
        max_sites: usize,
        body: impl FnOnce() -> R,
    ) -> (R, AllocTally, Vec<AllocSite>) {
        assert!(!OPEN.load(Ordering::Acquire), "区間は入れ子にしない");
        SITES.lock().unwrap_or_else(PoisonError::into_inner).clear();
        for counter in [&ALLOCS, &REALLOCS, &FREES, &BYTES_ALLOCATED, &BYTES_FREED] {
            counter.store(0, Ordering::Relaxed);
        }
        SITE_BUDGET.store(max_sites, Ordering::Relaxed);
        let out = {
            let _close = CloseOnDrop;
            OPEN.store(true, Ordering::SeqCst);
            body()
        };
        let tally = AllocTally {
            allocs: ALLOCS.load(Ordering::SeqCst),
            reallocs: REALLOCS.load(Ordering::SeqCst),
            frees: FREES.load(Ordering::SeqCst),
            bytes_allocated: BYTES_ALLOCATED.load(Ordering::SeqCst),
            bytes_freed: BYTES_FREED.load(Ordering::SeqCst),
        };
        let sites = std::mem::take(&mut *SITES.lock().unwrap_or_else(PoisonError::into_inner));
        (out, tally, sites)
    }
}

impl Drop for AllocSession {
    fn drop(&mut self) {
        GENERATION.store(0, Ordering::Release);
        MARK.set(0);
    }
}

/// `body` が panic で抜けても区間を閉じる番。
struct CloseOnDrop;

impl Drop for CloseOnDrop {
    fn drop(&mut self) {
        OPEN.store(false, Ordering::SeqCst);
        SITE_BUDGET.store(0, Ordering::Relaxed);
    }
}

/// 1 つの区間で数えた確保と解放の回数と大きさ。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AllocTally {
    pub allocs: u64,
    pub reallocs: u64,
    pub frees: u64,
    pub bytes_allocated: u64,
    pub bytes_freed: u64,
}

impl AllocTally {
    /// 区間の終わりに生きている量の増え（確保した大きさ − 解放した大きさ）。
    pub fn live_delta(&self) -> i64 {
        self.bytes_allocated as i64 - self.bytes_freed as i64
    }
}

/// 区間の中の 1 つの確保の場所。
#[derive(Debug)]
pub struct AllocSite {
    pub size: usize,
    pub thread: String,
    pub backtrace: String,
}

#[cfg(test)]
mod tests {
    #[test]
    #[should_panic(expected = "global_allocator")]
    fn begin_panics_in_a_binary_without_the_counting_allocator() {
        let _session = super::AllocSession::begin();
    }
}
