//! 待機の系の全体（seriko のアクターの刻みと UI の 1 フレーム）が、温まりの後に確保しないこと。
//!
//! 背骨の足場で emo2 を起こし、台本で面を出した後、同じ待機の時間の並び（60 秒・33〜67 ms ごと）を
//! 2 回回す。1 回目で温め、2 回目のすべての刻みをそれぞれ 1 つの区間で数える。1 刻みの区間には、
//! seriko のアクターがその刻みを処理し終えるまでと、UI の役のテストのスレッドが回す 1 フレーム
//! （`frame_system`）が入る。
//!
//! トークを出したままの待機も同じ形で数える。台本の字を全部出し終えてから並びを回すので、数える
//! 2 回目は字が 1 つも進まないフレームだけになる: 話し終わってバルーンが残っている間と、字と字の間の
//! 長い待ちの間の 2 通り。台本の合図を当てるフレーム（面の切替・字の届き・トークの終わりの知らせ）は
//! 一時的な処理として温まりの並びの側に置き、数えない。

use std::any::TypeId;
use std::cell::Cell;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use alloc_count_kit::{AllocSession, AllocSite, AllocTally, CountSessionMarker};
use areka_placement::seat::{
    GhostSeatId, GhostSeatIndex, GhostSeatNames, SeatMapForTest as _, put_in_seat_map, seats_in_map,
};
use areka_placement::seat_windows::seat_windows;
use areka_runtime::frame::{RuntimeWiring, frame_system};
use areka_seriko::SerikoSink;
use areka_session::ghost_seats_test_support::session_for_test_mut;
use areka_session::ghost_session::GhostSession;
use bevy_ecs::world::World;
use dola::TimePoint;
use dola::time::testing::{at_ms, ms};
use log_capture_kit::CaptureWindowMarker;
use std::path::PathBuf;
use tracing::subscriber::Interest;
use tracing::{Dispatch, Metadata, span};
use wintf::ecs::{FrameTime, SizeI, WindowPos};

use super::{ActorKey, Progress, SpineHarness, pump_until_idle, shell_target, wait_until_paced};

const SEED: u64 = 20_261_004;
const RUN_MS: i64 = 60_000;
const SERIKO_TICK_GUARD: &str = "areka_seriko::cost";
const FRAME_COST_TARGET: &str = "areka_runtime::frame_cost";
const TALK_CLOCK_STEP_MS: u64 = 50;
const TALK_CLOCK_CAP_MS: u64 = 2_000;

/// 数える待機の形: 起動の台本と、台本の字を出し終えてから並びを回すか。
struct Scene {
    on_boot: &'static str,
    /// 出し終えるまで待つ \0 の字の数と、温まりの後に届いているはずのトークの終わりの数。
    talk: Option<(usize, u64)>,
    /// 1 回目の並びの頭の時刻（ms）。トークの合図はこれより前の時刻に付く。
    origin_ms: i64,
}

const NO_TALK: Scene = Scene {
    on_boot: r"\0\s[1000]\1\s[10]\e",
    talk: None,
    origin_ms: 0,
};

const TALK_FINISHED: Scene = Scene {
    on_boot: r"\0\s[1000]\1\s[10]\![set,balloontimeout,0]\0あいう\e",
    talk: Some((3, 1)),
    origin_ms: 10_000,
};

const TALK_WAITING: Scene = Scene {
    on_boot: r"\0\s[1000]\1\s[10]\0あいう\_w[600000]えお\e",
    talk: Some((3, 0)),
    origin_ms: 10_000,
};

fn lap(origin_ms: i64) -> Vec<TimePoint> {
    let mut now = at_ms(origin_ms);
    let mut ticks = Vec::new();
    for i in 0u64.. {
        if now > at_ms(origin_ms + RUN_MS) {
            break;
        }
        ticks.push(now);
        now = now + ms(33 + (i * 13 % 35) as u32);
    }
    ticks
}

/// seriko のアクターを刻みの頭で止める門。
///
/// seriko は刻みの頭で所要の観測の前置ガード（target `areka_seriko::cost`）を 1 度だけ引くので、
/// 受け手がそれを「刻みに着いた」印に使う。刻み N+1 の頭に着いたことは刻み N を処理し終えたことを
/// 意味する（inbox は 1 本で順に処理する）。
#[derive(Default)]
struct TickGate {
    state: Mutex<GateState>,
    moved: Condvar,
}

#[derive(Default)]
struct GateState {
    arrived: u64,
    /// この番目までの刻みは通す（`None` は全部通す）。
    released: Option<u64>,
    /// この番目の刻みの頭で、seriko のスレッドで確保を 1 つ足す。
    extra_at: Option<u64>,
}

impl TickGate {
    fn lock(&self) -> MutexGuard<'_, GateState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn arrive(&self) {
        let mut state = self.lock();
        state.arrived += 1;
        let me = state.arrived;
        if state.extra_at == Some(me) {
            drop(std::hint::black_box(Box::new(0u64)));
        }
        self.moved.notify_all();
        drop(
            self.moved
                .wait_while(state, |s| s.released.is_some_and(|r| r < me))
                .unwrap_or_else(PoisonError::into_inner),
        );
    }

    fn arrived(&self) -> u64 {
        self.lock().arrived
    }

    fn hold_from_next(&self) {
        let mut state = self.lock();
        state.released = Some(state.arrived);
    }

    fn release_one(&self) {
        let mut state = self.lock();
        state.released = state.released.map(|r| r + 1);
        self.moved.notify_all();
    }

    fn wait_arrived(&self, n: u64) {
        let state = self.lock();
        drop(
            self.moved
                .wait_while(state, |s| s.arrived < n)
                .unwrap_or_else(PoisonError::into_inner),
        );
    }

    fn open(&self) {
        self.lock().released = None;
        self.moved.notify_all();
    }
}

/// 数える窓の受け手を包み、seriko の刻みの頭を門へ渡す。本番で既定の消えている観測は消えたままにする。
///
/// 数える窓の受け手はどの線にも「点いている」と答えるので、包まないと本番では通らない観測の行の
/// 組み立ての確保まで数に入る。
struct IdleChannels {
    inner: Dispatch,
    gate: Arc<TickGate>,
}

impl IdleChannels {
    fn install(gate: Arc<TickGate>) -> tracing::dispatcher::DefaultGuard {
        let inner = tracing::dispatcher::get_default(Dispatch::clone);
        let guard = tracing::dispatcher::set_default(&Dispatch::new(IdleChannels { inner, gate }));
        tracing::callsite::rebuild_interest_cache();
        guard
    }
}

impl tracing::Subscriber for IdleChannels {
    fn register_callsite(&self, _meta: &'static Metadata<'static>) -> Interest {
        Interest::sometimes()
    }
    fn enabled(&self, meta: &Metadata<'_>) -> bool {
        if meta.target() == SERIKO_TICK_GUARD {
            self.gate.arrive();
            return false;
        }
        meta.target() != FRAME_COST_TARGET && self.inner.enabled(meta)
    }
    fn new_span(&self, attrs: &span::Attributes<'_>) -> span::Id {
        self.inner.new_span(attrs)
    }
    fn record(&self, span: &span::Id, values: &span::Record<'_>) {
        self.inner.record(span, values)
    }
    fn record_follows_from(&self, span: &span::Id, follows: &span::Id) {
        self.inner.record_follows_from(span, follows)
    }
    fn event(&self, event: &tracing::Event<'_>) {
        self.inner.event(event)
    }
    fn enter(&self, span: &span::Id) {
        self.inner.enter(span)
    }
    fn exit(&self, span: &span::Id) {
        self.inner.exit(span)
    }
    unsafe fn downcast_raw(&self, id: TypeId) -> Option<*const ()> {
        // 目印は大きさ 0・整列 1 の型なので、null でない `self` の番地はその正しい値を指す。
        (id == TypeId::of::<Self>()
            || id == TypeId::of::<CaptureWindowMarker>()
            || id == TypeId::of::<CountSessionMarker>())
        .then_some(self as *const Self as *const ())
    }
}

/// 台本で \0 と \1 の面を出し、実 presenter へ当て終えるまで回す。最後に入れた talk の時刻を返す。
fn show_boot_surfaces(harness: &mut SpineHarness) -> u64 {
    let shiori = harness.shiori_handle.clone();
    let received = std::cell::Cell::new(0u64);
    let probe = || shiori.call_count() + received.get();
    let mut now = 0u64;
    wait_until_paced(
        "OnBoot の \\0 と \\1 の面",
        Progress::Count(&probe),
        || {
            now += 1;
            harness.inject_dispatcher_tick(now);
            for cmd in harness.wiring.drain_received() {
                received.set(received.get() + 1);
                harness.wiring.apply_present(&mut harness.world, cmd);
            }
            let presenter = harness.wiring.presenter();
            presenter.current_surface_id(shell_target(0)).is_some()
                && presenter.current_surface_id(shell_target(1)).is_some()
        },
    )
    .unwrap_or_else(|failure| panic!("{failure}"));
    now
}

/// talk の時刻を頭打ちまで進め、\0 に `glyphs` 字が出るまで台本の合図を当てる。
fn speak(harness: &mut SpineHarness, mut now: u64, glyphs: usize) {
    let actor = ActorKey::from("0");
    let shiori = harness.shiori_handle.clone();
    let received = Cell::new(0u64);
    let probe = || shiori.call_count() + received.get();
    wait_until_paced("\\0 の台本の字", Progress::Count(&probe), || {
        now = (now + TALK_CLOCK_STEP_MS).min(TALK_CLOCK_CAP_MS);
        harness.inject_dispatcher_tick(now);
        for cmd in harness.wiring.drain_received() {
            received.set(received.get() + 1);
            harness.wiring.apply_present(&mut harness.world, cmd);
        }
        harness.pump_text();
        let at = at_ms(now as i64);
        harness.present_text(at);
        now == TALK_CLOCK_CAP_MS
            && harness
                .runtime
                .borrow()
                .balloon_shown_glyphs(&actor, None, at)
                == glyphs
    })
    .unwrap_or_else(|failure| panic!("{failure}"));
}

/// 待機の 1 刻み: seriko に刻みを処理させ、次の刻みの頭で止まるのを待ってから UI の 1 フレームを回す。
///
/// フレームの終わりの `clear_trackers` は本番の 1 巡（wintf の `try_tick_world`）の終わりと同じ。
fn idle_tick(world: &mut World, gate: &TickGate, now: TimePoint, base: u64) {
    gate.release_one();
    gate.wait_arrived(base + 1);
    world.resource_mut::<FrameTime>().0 = now;
    frame_system(world);
    world.clear_trackers();
}

/// 本番の待機と同じ形の World にする: モニターの表と、seriko の送り手を持つ席のゴースト。
fn seat_like_production(world: &mut World, wiring: RuntimeWiring, sink: SerikoSink) {
    land_char_windows(world, &wiring);
    world.put_first_seat_map(wiring);
    world.insert_resource(FrameTime(at_ms(0)));
    for monitor in areka_runtime::frame::test_support::s2_monitors(96) {
        world.spawn(monitor);
    }
    let session = session_for_test_mut(world).expect("足場は最初の席にゴーストを据える");
    let seated = std::mem::replace(session, GhostSession::for_test(None, PathBuf::new()));
    *session = seated.with_seriko_sink(sink);
}

/// キャラ窓の大きさを、表示している面の実表示寸にする。
///
/// 本番は窓の書き込みを OS が当てて大きさが実表示寸に着地するが、足場には OS の窓が無く、着地しないまま
/// 毎フレーム窓の大きさの当て直しの腕へ入る。
fn land_char_windows(world: &mut World, wiring: &RuntimeWiring) {
    let windows = seat_windows(world, GhostSeatId::FIRST)
        .expect("足場は最初の席に窓を据える")
        .clone();
    let mut landed = 0;
    for scope in windows.scopes() {
        let shown = wiring
            .presenter()
            .target_physical_size(shell_target(scope as u32));
        let (Some((w, h)), Some(window)) = (shown, windows.char_window(scope)) else {
            continue;
        };
        let mut pos = world
            .get_mut::<WindowPos>(window)
            .expect("キャラ窓は WindowPos を持つ");
        pos.size = Some(SizeI::new(w as i32, h as i32));
        landed += 1;
    }
    assert_eq!(landed, 2, "スコープ 0 と 1 のキャラ窓が面を表示している");
}

/// 確保の場所を、仕掛けと標準の部品を除いた呼び出しの頭 3 つで 1 行にする。
fn site_line(site: &AllocSite) -> String {
    let frames: Vec<&str> = site
        .backtrace
        .lines()
        .filter_map(|line| line.trim_start().split_once(": ").map(|(_, f)| f))
        .filter(|f| {
            ![
                "std::",
                "alloc",
                "core::",
                "areka::_",
                "hashbrown",
                "bevy_ecs",
            ]
            .iter()
            .any(|p| f.starts_with(p))
        })
        .take(3)
        .collect();
    format!("{} B {}: {}", site.size, site.thread, frames.join(" <- "))
}

struct IdleRun {
    ticks: Vec<AllocTally>,
    first_sites: Vec<String>,
    sent_in_counted_lap: usize,
}

/// 2 回目の並びの各刻みを数える。`extra_at` は 2 回目の何番目の刻みで seriko に確保を足すか。
fn counted_idle_run(scene: &Scene, extra_at: Option<usize>) -> IdleRun {
    let session = AllocSession::begin();
    let gate = Arc::new(TickGate::default());
    let _channels = IdleChannels::install(Arc::clone(&gate));
    let mut harness = SpineHarness::boot_live(
        scene.on_boot,
        areka_seriko::seeded_rng(SEED),
        areka_seriko::seeded_rng(0),
    );
    harness.attach_all();
    let talk_now = show_boot_surfaces(&mut harness);
    if let Some((glyphs, _)) = scene.talk {
        speak(&mut harness, talk_now, glyphs);
    }

    let SpineHarness {
        mut world,
        wiring,
        runtime,
        ghost,
        seriko,
        shiori_handle,
        text_pump,
        tick_sink,
        sent_by_seriko,
        scope_count,
        zorder_rx,
        sample,
        gpu,
    } = harness;
    seat_like_production(&mut world, wiring, tick_sink.clone());

    let warm = lap(scene.origin_ms);
    let counted = lap(scene.origin_ms + RUN_MS + 1_000);
    let frames: Vec<TimePoint> = warm.iter().chain(&counted).copied().collect();
    let after_last = frames[frames.len() - 1] + ms(33);
    let next_ticks = frames[1..]
        .iter()
        .copied()
        .chain(std::iter::once(after_last));
    let mut ticks = Vec::with_capacity(frames.len() - warm.len());
    let mut first_sites = Vec::new();
    let mut sent_before = 0;

    gate.hold_from_next();
    let mut arrived = gate.arrived();
    tick_sink.send_tick(frames[0]);
    gate.wait_arrived(arrived + 1);
    arrived += 1;
    for (i, (now, next)) in frames.iter().copied().zip(next_ticks).enumerate() {
        match i.checked_sub(warm.len()) {
            None => {
                tick_sink.send_tick(next);
                idle_tick(&mut world, &gate, now, arrived);
                pump_until_idle();
            }
            Some(k) => {
                if k == 0 {
                    sent_before = sent_by_seriko.load(Ordering::Relaxed);
                    if let Some((_, talk_ends)) = scene.talk {
                        let wiring = world
                            .first_seat_map::<RuntimeWiring>()
                            .expect("frame_system は結線を席へ戻す");
                        assert_eq!(
                            wiring.talk_ends, talk_ends,
                            "温まりの後のトークの終わりの数"
                        );
                    }
                }
                if extra_at == Some(k) {
                    gate.lock().extra_at = Some(arrived + 1);
                }
                let budget = if first_sites.is_empty() { 32 } else { 0 };
                let ((), tally, sites) = session.window_with_sites(budget, || {
                    tick_sink.send_tick(next);
                    idle_tick(&mut world, &gate, now, arrived);
                });
                if first_sites.is_empty() && !sites.is_empty() {
                    first_sites = sites.iter().map(site_line).collect();
                    first_sites.insert(0, format!("{k} 番目の刻みの初めの確保:"));
                }
                ticks.push(tally);
            }
        }
        arrived += 1;
    }
    let sent_in_counted_lap = sent_by_seriko.load(Ordering::Relaxed) - sent_before;
    gate.open();

    if let Some(session) = session_for_test_mut(&mut world) {
        drop(std::mem::replace(
            session,
            GhostSession::for_test(None, PathBuf::new()),
        ));
    }
    let wiring = world
        .take_first_seat_map::<RuntimeWiring>()
        .expect("frame_system は結線を席へ戻す");
    SpineHarness {
        world,
        wiring,
        runtime,
        ghost,
        seriko,
        shiori_handle,
        text_pump,
        tick_sink,
        sent_by_seriko,
        scope_count,
        zorder_rx,
        sample,
        gpu,
    }
    .shutdown_bounded();
    IdleRun {
        ticks,
        first_sites,
        sent_in_counted_lap,
    }
}

fn assert_every_tick_allocates_nothing(scene: &Scene) {
    let run = counted_idle_run(scene, None);
    assert!(run.sent_in_counted_lap > 0, "2 回目の並びでコマが進む");
    let sites = run.first_sites.join("\n");
    for (k, tally) in run.ticks.iter().enumerate() {
        assert_eq!(tally.allocs, 0, "{k} 番目の刻み: {tally:?}\n{sites}");
        assert_eq!(tally.reallocs, 0, "{k} 番目の刻み: {tally:?}\n{sites}");
    }
}

#[test]
fn every_idle_tick_of_the_whole_system_allocates_nothing_after_warm_up() {
    assert_every_tick_allocates_nothing(&NO_TALK);
}

#[test]
fn every_tick_with_the_finished_talk_still_shown_allocates_nothing_after_warm_up() {
    assert_every_tick_allocates_nothing(&TALK_FINISHED);
}

#[test]
fn every_tick_in_a_wait_between_characters_allocates_nothing_after_warm_up() {
    assert_every_tick_allocates_nothing(&TALK_WAITING);
}

#[test]
fn one_allocation_in_one_tick_with_the_talk_shown_turns_the_cage_red() {
    let run = counted_idle_run(&TALK_FINISHED, Some(5));
    let sites = run.first_sites.join("\n");
    for (k, tally) in run.ticks.iter().enumerate() {
        assert_eq!(
            tally.allocs,
            u64::from(k == 5),
            "{k} 番目の刻み: {tally:?}\n{sites}"
        );
        assert_eq!(tally.reallocs, 0, "{k} 番目の刻み: {tally:?}\n{sites}");
    }
}

#[test]
fn one_allocation_on_the_seriko_thread_in_one_tick_turns_the_cage_red() {
    let run = counted_idle_run(&NO_TALK, Some(5));
    let sites = run.first_sites.join("\n");
    for (k, tally) in run.ticks.iter().enumerate() {
        assert_eq!(
            tally.allocs,
            u64::from(k == 5),
            "{k} 番目の刻み: {tally:?}\n{sites}"
        );
        assert_eq!(tally.reallocs, 0, "{k} 番目の刻み: {tally:?}\n{sites}");
    }
}

struct SeatMark;

/// `seats` 席を据えた World で `seats_in_map` を回し、(確保の数, 読めた席の並び) を返す。
fn seats_in_map_allocs(session: &AllocSession, seats: usize) -> (u64, Vec<GhostSeatId>) {
    let mut world = World::new();
    let mut want = Vec::with_capacity(seats);
    for i in 0..seats {
        let names = GhostSeatNames {
            name: format!("g{i}"),
            sakura_name: String::new(),
        };
        let (seat, _) = GhostSeatIndex::allocate(&mut world, names);
        put_in_seat_map(&mut world, seat, SeatMark);
        want.push(seat);
    }
    let mut got = Vec::with_capacity(seats);
    let (empty, tally) = session.window(|| {
        got.extend(seats_in_map::<SeatMark>(&world));
        seats_in_map::<SeatMark>(&world).is_empty()
    });
    assert_eq!(got, want, "{seats} 席: 起きた順に全部読める");
    assert_eq!(empty, seats == 0, "{seats} 席");
    assert_eq!(tally.reallocs, 0, "{seats} 席: {tally:?}");
    (tally.allocs, got)
}

#[test]
fn listing_up_to_eight_seats_allocates_nothing() {
    let session = AllocSession::begin();
    for seats in 0..=8 {
        assert_eq!(seats_in_map_allocs(&session, seats).0, 0, "{seats} 席");
    }
}

#[test]
fn listing_a_ninth_seat_allocates_and_turns_the_seat_cage_red() {
    let session = AllocSession::begin();
    assert_eq!(seats_in_map_allocs(&session, 9).0, 2, "席の表を 2 回読む");
    assert_eq!(seats_in_map_allocs(&session, 11).1.len(), 11);
}
