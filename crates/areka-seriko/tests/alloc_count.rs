//! 公開の口で起こした seriko のアクターが、温まりの後に inbox を通る刻みで確保しないこと。
//!
//! 並びは emo2 の決定論の檻と同じ 60 秒（本番の種・33〜67ms の刻み）。1 回目は途中で `\1` を
//! 10 → 2200 と替えて温め、`\1` を 10 へ戻してから、2 回目の 60 秒の刻みを 1 つの区間で数える。
//! 区間は刻みを送り終えた後、アクターを閉じて join するまで開いておく（join が戻れば送った刻みは
//! 処理し終えている）。

#[global_allocator]
static ALLOC: alloc_count_kit::CountingAlloc = alloc_count_kit::CountingAlloc::new();

mod common;

use std::any::TypeId;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex, PoisonError};

use alloc_count_kit::{AllocSession, AllocSite, AllocTally, CountSessionMarker};
use areka_emo_compose::EmoWorld;
use areka_seriko::{
    AnimationTable, BindResolver, DefaultBinds, DisplayCommand, SerikoLoopConfig, SurfaceOutput,
    SurfaceResolver, build_static_bindset, seeded_rng, spawn_seriko,
};
use common::emote_cue;
use dola::cue::CueSink;
use dola::time::testing::{at_ms, ms};
use dola::{TimePoint, TimeSpan};
use log_capture_kit::CaptureWindowMarker;
use sample_ghost_kit::SampleRoot;
use tracing::subscriber::Interest;
use tracing::{Dispatch, Metadata, span};

const SEED: u64 = 20_261_004;
const RUN_MS: i64 = 60_000;
const SWITCH_MS: i64 = 30_000;
const KERO_FIRST: &str = "10";
const KERO_SECOND: &str = "2200";

fn step(i: u64) -> TimeSpan {
    ms(33 + (i * 13 % 35) as u32)
}

fn emo2_shell_table() -> AnimationTable {
    static EMO2: LazyLock<SampleRoot> =
        LazyLock::new(|| SampleRoot::acquire("emo2").expect("emo2 は登記済みの検体"));
    let path = EMO2.folder().join("shell/master/surfaces.txt");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("emo2 surfaces.txt を読めること: {}: {e}", path.display()));
    AnimationTable::from_world(&EmoWorld::build(&areka_parsers::shell::parse(&text)))
}

/// 数える窓の受け手を包み、本番で既定の消えている所要の観測（`areka_seriko::cost`）を消えたままにする。
///
/// 数える窓の受け手はどの線にも「点いている」と答えるので、包まないと本番では通らない観測の記録の
/// 確保まで数に入る。
struct CostChannelOff(Dispatch);

impl CostChannelOff {
    /// 今の既定（数える窓）を包んだ受け手を、呼んだスレッドの既定に据える。
    fn install() -> tracing::dispatcher::DefaultGuard {
        let inner = tracing::dispatcher::get_default(Dispatch::clone);
        tracing::dispatcher::set_default(&Dispatch::new(CostChannelOff(inner)))
    }
}

impl tracing::Subscriber for CostChannelOff {
    fn register_callsite(&self, _meta: &'static Metadata<'static>) -> Interest {
        Interest::sometimes()
    }
    fn enabled(&self, meta: &Metadata<'_>) -> bool {
        meta.target() != "areka_seriko::cost" && self.0.enabled(meta)
    }
    fn new_span(&self, attrs: &span::Attributes<'_>) -> span::Id {
        self.0.new_span(attrs)
    }
    fn record(&self, span: &span::Id, values: &span::Record<'_>) {
        self.0.record(span, values)
    }
    fn record_follows_from(&self, span: &span::Id, follows: &span::Id) {
        self.0.record_follows_from(span, follows)
    }
    fn event(&self, event: &tracing::Event<'_>) {
        self.0.event(event)
    }
    fn enter(&self, span: &span::Id) {
        self.0.enter(span)
    }
    fn exit(&self, span: &span::Id) {
        self.0.exit(span)
    }
    unsafe fn downcast_raw(&self, id: TypeId) -> Option<*const ()> {
        // 目印は大きさ 0・整列 1 の型なので、null でない `self` の番地はその正しい値を指す。
        (id == TypeId::of::<Self>()
            || id == TypeId::of::<CaptureWindowMarker>()
            || id == TypeId::of::<CountSessionMarker>())
        .then_some(self as *const Self as *const ())
    }
}

/// 出口が見た物（`Show` の数と、`\1` の面が替わった回数）。
#[derive(Default)]
struct Seen {
    shows: usize,
    kero: u32,
    kero_changes: usize,
    released: bool,
}

#[derive(Default)]
struct ExitShared {
    seen: Mutex<Seen>,
    changed: Condvar,
    /// この番目の `Show` の中で確保を 1 つ足す（0 は足さない）。
    alloc_at: AtomicUsize,
}

impl ExitShared {
    fn lock(&self) -> std::sync::MutexGuard<'_, Seen> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait_until(&self, done: impl Fn(&Seen) -> bool) {
        let seen = self.lock();
        drop(
            self.changed
                .wait_while(seen, |s| !done(s))
                .unwrap_or_else(PoisonError::into_inner),
        );
    }

    fn release(&self) {
        self.lock().released = true;
        self.changed.notify_all();
    }
}

/// 試験の足場の出口。最初の 1 件で止まり、離されるまでアクターを待たせる
/// （その間に送った物が inbox に積まれ、受け口の容量が 1 回分の並びより大きく育つ）。
struct Exit(Arc<ExitShared>);

impl SurfaceOutput for Exit {
    fn send(&mut self, command: DisplayCommand) {
        let DisplayCommand::Show {
            scope, surface_id, ..
        } = &command
        else {
            return;
        };
        let mut seen = self.0.lock();
        seen.shows += 1;
        if seen.shows == self.0.alloc_at.load(Ordering::Relaxed) {
            drop(std::hint::black_box(Box::new(0u64)));
        }
        if scope.as_str() == "1" && *surface_id != seen.kero {
            seen.kero = *surface_id;
            seen.kero_changes += 1;
        }
        self.0.changed.notify_all();
        drop(
            self.0
                .changed
                .wait_while(seen, |s| !s.released)
                .unwrap_or_else(PoisonError::into_inner),
        );
    }
}

fn lap(origin_ms: i64) -> impl Iterator<Item = TimePoint> {
    let mut now = at_ms(origin_ms);
    let mut i = 0;
    std::iter::from_fn(move || {
        let tick = now;
        now = now + step(i);
        i += 1;
        (tick <= at_ms(origin_ms + RUN_MS)).then_some(tick)
    })
}

/// 2 回目の並びの刻みを 1 つの区間で数える。`extra_at` は区間の中の何番目の `Show` で確保を足すか。
fn counted_second_lap(extra_at: Option<usize>) -> (AllocTally, Vec<AllocSite>, usize) {
    let session = AllocSession::begin();
    let _cost_off = CostChannelOff::install();
    let shared = Arc::new(ExitShared::default());
    let config = SerikoLoopConfig {
        shell_table: emo2_shell_table(),
        balloon_tables: BTreeMap::new(),
        rng: seeded_rng(SEED),
        pick_rng: seeded_rng(0),
        wait_rng: seeded_rng(0),
        text_routing: areka_seriko::TextRouting::default(),
        naming_defaults: Default::default(),
    };
    let binds = build_static_bindset(&[1100, 1207, 1302, 1400, 1500, 1800]);
    let (mut sink, actor) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        DefaultBinds::uniform(binds),
        BindResolver::empty(),
        config,
        Exit(Arc::clone(&shared)),
    );

    sink.emit(emote_cue(ms(0), "0", "1000"));
    sink.emit(emote_cue(ms(0), "1", KERO_FIRST));
    let mut switched = false;
    for now in lap(0) {
        if !switched && now > at_ms(SWITCH_MS) {
            sink.emit(emote_cue(ms(0), "1", KERO_SECOND));
            switched = true;
        }
        sink.send_tick(now);
    }
    sink.emit(emote_cue(ms(0), "1", KERO_FIRST));
    shared.release();
    // `\1` は 10 → 2200 → 10 の 3 度替わる。3 度目が見えれば 1 回目の並びは処理し終えている。
    shared.wait_until(|s| s.kero_changes == 3);

    let shows_before = shared.lock().shows;
    if let Some(n) = extra_at {
        shared.alloc_at.store(shows_before + n, Ordering::Relaxed);
    }
    let origin = RUN_MS + 1_000;
    let ((), tally, sites) = session.window_with_sites(3, || {
        for now in lap(origin) {
            sink.send_tick(now);
        }
        sink.close().expect("Close を送れること");
        actor.join().expect("Close で正常終了する");
    });
    let shows_in_lap = shared.lock().shows - shows_before;
    (tally, sites, shows_in_lap)
}

#[test]
fn ticks_through_the_seriko_inbox_allocate_nothing_after_warm_up() {
    let (tally, sites, shows) = counted_second_lap(None);
    assert!(shows > 0, "2 回目の並びでコマが進む");
    assert_eq!(tally.allocs, 0, "{tally:?}{sites:#?}");
    assert_eq!(tally.reallocs, 0, "{tally:?}{sites:#?}");
}

#[test]
fn one_allocation_in_the_exit_on_the_actor_thread_turns_the_cage_red() {
    let (tally, sites, shows) = counted_second_lap(Some(2));
    assert!(shows >= 2);
    assert_eq!(tally.allocs, 1, "{tally:?}{sites:#?}");
    assert_eq!(tally.reallocs, 0, "{tally:?}{sites:#?}");
}
