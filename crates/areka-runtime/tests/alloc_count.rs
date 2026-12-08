//! 刻みを送るスレッド・seriko のアクター・コマの提示の通り道を実時間の 16ms の格子で回し、
//! 温まりの後の区間で刻みを送るスレッドとアクターが確保しないこと。
//!
//! 温まりは emo2 の決定論の檻と同じ 60 秒の並び（本番の種・33〜67ms の刻み・途中で `\1` を
//! 10 → 2200）を、今より前の時刻で直に注入して回す。その後に本番と同じ刻みのスレッドを起こし、
//! 区間はコマが 1 つ以上届き、刻みが決めた数だけ送られた後、刻みのスレッドと seriko を閉じて join
//! するまで開いておく（join が戻れば送った刻みは処理し終えている）。

#[global_allocator]
static ALLOC: alloc_count_kit::CountingAlloc = alloc_count_kit::CountingAlloc::new();

use std::any::TypeId;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Condvar, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use alloc_count_kit::{AllocSession, AllocSite, AllocTally, CountSessionMarker};
use areka_actor::RetainedReceiver;
use areka_emo_compose::EmoWorld;
use areka_emo_present::{PresentCommand, TargetId};
use areka_ghost::ticker::{LoopTickerConfig, Tick, spawn_loop_ticker};
use areka_runtime::adapter::PresentBridge;
use areka_runtime::target_map::shell_target;
use areka_sakura::{ActorKey, CueCommand, CueSink, TalkCue};
use areka_seriko::{
    AnimationTable, BindResolver, DefaultBinds, DisplayCommand, SerikoLoopConfig, SerikoSink,
    SurfaceOutput, SurfaceResolver, build_static_bindset, seeded_rng, spawn_seriko,
};
use dola::time::testing::ms;
use dola::{TimePoint, TimeSpan};
use log_capture_kit::CaptureWindowMarker;
use sample_ghost_kit::SampleRoot;
use tracing::subscriber::Interest;
use tracing::{Dispatch, Metadata, span};

const SEED: u64 = 20_261_004;
const RUN_MS: u32 = 60_000;
const SWITCH_MS: u32 = 30_000;
/// 区間の中で送られる刻みの最小の数（約 2 秒）。
const COUNTED_TICKS: usize = 120;
/// コマが届かないまま区間を延ばす刻みの上限（約 48 秒）。
const MAX_TICKS: usize = 3_000;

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

fn emote(sink: &mut SerikoSink, scope: &str, key: &str) {
    sink.emit(TalkCue::scheduled(
        TimePoint::ZERO,
        TimeSpan::ZERO,
        ActorKey::from(scope),
        CueCommand::Emote { key: key.into() },
        TimeSpan::ZERO,
    ));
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

#[derive(Default)]
struct ExitShared {
    sent: AtomicUsize,
    /// この番目の送りの中で確保を 1 つ足す（0 は足さない）。
    alloc_at: AtomicUsize,
    released: Mutex<bool>,
    release: Condvar,
}

/// 試験の足場の出口（本番の `PresentBridge` へ渡す）。最初の 1 件で止まり、離されるまでアクターを
/// 待たせる（その間に送った物が inbox に積まれ、受け口の容量が 1 回分の並びより大きく育つ）。
struct Exit {
    bridge: PresentBridge,
    shared: Arc<ExitShared>,
}

impl SurfaceOutput for Exit {
    fn send(&mut self, command: DisplayCommand) {
        let n = self.shared.sent.fetch_add(1, Ordering::Relaxed) + 1;
        if n == self.shared.alloc_at.load(Ordering::Relaxed) {
            drop(std::hint::black_box(Box::new(0u64)));
        }
        let released = self
            .shared
            .released
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        drop(
            self.shared
                .release
                .wait_while(released, |r| !*r)
                .unwrap_or_else(PoisonError::into_inner),
        );
        self.bridge.send(command);
    }
}

/// `\1` の面が替わった回数を数えながら、届いた指令を取り出して捨てる。
struct Kero {
    target: TargetId,
    surface: u32,
    changes: usize,
}

impl Kero {
    fn take(&mut self, cmd: PresentCommand) {
        if let PresentCommand::ShowSurface {
            target, surface_id, ..
        } = &cmd
            && *target == self.target
            && *surface_id != self.surface
        {
            self.surface = *surface_id;
            self.changes += 1;
        }
    }

    fn wait_changes(&mut self, rx: &RetainedReceiver<PresentCommand>, changes: usize) {
        while self.changes < changes {
            let cmd = rx.recv().expect("seriko が生きている");
            self.take(cmd);
        }
    }
}

struct Counted {
    tally: AllocTally,
    sites: Vec<AllocSite>,
    ticks: usize,
    frames: usize,
}

fn counted_ticks(extra_at: Option<usize>) -> Counted {
    let session = AllocSession::begin();
    let _cost_off = CostChannelOff::install();

    let (present_tx, present_rx) = areka_actor::retained_channel::<PresentCommand>();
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
    let (mut sink, seriko) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        DefaultBinds::uniform(binds),
        BindResolver::empty(),
        config,
        Exit {
            bridge: PresentBridge::new(present_tx.clone()),
            shared: Arc::clone(&shared),
        },
    );

    emote(&mut sink, "0", "1000");
    emote(&mut sink, "1", "10");
    let origin = dola::now() - TimeSpan::from_millis(RUN_MS + 2_000);
    let mut now = origin;
    let mut switched = false;
    let mut i = 0;
    while now <= origin + TimeSpan::from_millis(RUN_MS) {
        if !switched && now > origin + TimeSpan::from_millis(SWITCH_MS) {
            emote(&mut sink, "1", "2200");
            switched = true;
        }
        sink.send_tick(now);
        now = now + step(i);
        i += 1;
    }
    emote(&mut sink, "1", "10");
    for _ in 0..1024 {
        present_tx
            .send(PresentCommand::Hide {
                target: shell_target(9),
                reply: None,
            })
            .expect("受信端は生きている");
    }
    drop(present_tx);
    for _ in 0..1024 {
        drop(present_rx.try_recv().expect("積んだ指令が在る"));
    }
    *shared
        .released
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = true;
    shared.release.notify_all();
    let mut kero = Kero {
        target: shell_target(1),
        surface: 0,
        changes: 0,
    };
    // `\1` は 10 → 2200 → 10 の 3 度替わる。3 度目が届けば温まりの並びは処理し終えている。
    kero.wait_changes(&present_rx, 3);

    let delivered = Arc::new(AtomicUsize::new(0));
    let (ticker_stop, ticker) = {
        let tick_sink = sink.clone();
        let delivered = Arc::clone(&delivered);
        spawn_loop_ticker(
            LoopTickerConfig::default(),
            Box::new(move |tick: Tick| {
                tick_sink.send_tick(tick.now);
                delivered.fetch_add(1, Ordering::Relaxed);
            }),
        )
    };
    let take_frames = |kero: &mut Kero| -> usize {
        match present_rx.recv_timeout(Duration::from_millis(16)) {
            Ok(cmd) => {
                kero.take(cmd);
                1
            }
            Err(RecvTimeoutError::Timeout) => 0,
            Err(RecvTimeoutError::Disconnected) => panic!("seriko が先に止まった"),
        }
    };
    while delivered.load(Ordering::Relaxed) < 30 {
        take_frames(&mut kero);
    }

    if let Some(n) = extra_at {
        shared
            .alloc_at
            .store(shared.sent.load(Ordering::Relaxed) + n, Ordering::Relaxed);
    }
    let start = delivered.load(Ordering::Relaxed);
    let ((ticks, frames), tally, sites) = session.window_with_sites(3, || {
        let mut frames = 0;
        loop {
            frames += take_frames(&mut kero);
            let ticks = delivered.load(Ordering::Relaxed) - start;
            if (ticks >= COUNTED_TICKS && frames > 0) || ticks >= MAX_TICKS {
                break;
            }
        }
        drop(ticker_stop);
        ticker.join().expect("刻みのスレッドが正常に終わる");
        sink.close().expect("Close を送れること");
        seriko.join().expect("Close で正常終了する");
        while let Ok(cmd) = present_rx.try_recv() {
            frames += 1;
            kero.take(cmd);
        }
        (delivered.load(Ordering::Relaxed) - start, frames)
    });
    Counted {
        tally,
        sites,
        ticks,
        frames,
    }
}

#[test]
fn the_tick_path_through_seriko_to_the_present_queue_allocates_nothing_after_warm_up() {
    let c = counted_ticks(None);
    assert!(c.ticks >= COUNTED_TICKS, "刻みが送られる: {}", c.ticks);
    assert!(c.frames > 0, "区間の中でコマが届く");
    let Counted { tally, sites, .. } = c;
    assert_eq!(tally.allocs, 0, "{tally:?}{sites:#?}");
    assert_eq!(tally.reallocs, 0, "{tally:?}{sites:#?}");
}

#[test]
fn one_allocation_in_the_exit_on_the_actor_thread_turns_the_cage_red() {
    let c = counted_ticks(Some(1));
    assert!(c.frames > 0);
    let Counted { tally, sites, .. } = c;
    assert_eq!(tally.allocs, 1, "{tally:?}{sites:#?}");
    assert_eq!(tally.reallocs, 0, "{tally:?}{sites:#?}");
}
