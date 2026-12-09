//! トークを続けても前のトークの物が残らないこと（残骸 0）と、長いトークの山が後に残らないこと。
//!
//! 背骨の足場で emo2 を起こし、トークは dispatcher へ直に送る。SHIORI の往復は区間に入れない
//! （偽の SHIORI は呼び出しを記録として積むので、足場の物が区間に残る）。
//!
//! 区間の境は、決まった中身の区切りのトーク（[`FENCE`]）が、トークのスレッドで `actor` の区間を
//! 作るところで止まっている時。止まっている区切りの始めの確保（dispatcher の sink の複製・
//! トークの受け口ほか）は区間の前に、区間の終わりの区切りの始めの確保は区間の中にあり、中身が
//! 同じなので打ち消し合う。区切りが前のトークと同じスレッドで止まることは、そのスレッドの
//! 後始末が終わったことを意味する。止めた後、dispatcher と kanade が手前の物を捌き終えるのを
//! 待ってから区間を開け閉めする。
//!
//! 区間に入るフレームは、トークの時刻の並びのすべて（字が進む・面の合図だけ・何も進まない）と、
//! トークの終わりを seriko と UI が捌き終えるまで。バルーンの時間切れは区間に来ない（区切りの
//! ほかのトークは時間切れなしにする＝[`NO_TIMEOUT`]）。トークの間の一時の確保は区間の中で返れば数に
//! 残らないので、`live_delta` だけを見る。
//!
//! 数える区間の前に温まりのトークを置く（区間の数え方は変えない）。バルーンに入る行の数で頭打ちに
//! なる物、bevy の実体の番号で引く表、seriko の刻みの作業の入れ物は、上限に届くまでは増える。
//! 上限に届いた後に増える物だけを残骸として数えるために、先に上限まで作らせる（[`TalkRig::warm_up`]）。

use std::any::TypeId;
use std::cell::RefCell;
use std::fmt::{self, Write as _};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread::ThreadId;
use std::time::Duration;

use alloc_count_kit::{AllocSession, AllocTally, CountSessionMarker};
use areka_actor::ActorHandle;
use areka_emo_text::actor::TextLayerRuntime;
use areka_ghost::GhostRuntime;
use areka_ghost::dispatcher::DispatcherMsg;
use areka_kanade::KanadeMsg;
use areka_placement::seat::{GhostSeatId, SeatMapForTest as _};
use areka_placement::seat_windows::seat_windows;
use areka_runtime::frame::{RuntimeWiring, frame_system};
use areka_runtime::zorder_cue::ZOrderDirective;
use areka_sakura::{ChoiceWaiting, StartTalk, TalkId};
use areka_seriko::SerikoSink;
use areka_session::ghost_seats_test_support::session_for_test_mut;
use areka_session::ghost_session::GhostSession;
use bevy_ecs::entity::EntityGeneration;
use bevy_ecs::world::World;
use dola::TimePoint;
use dola::time::testing::{at_ms, ms};
use log_capture_kit::CaptureWindowMarker;
use sample_ghost_kit::SampleRoot;
use tracing::dispatcher::DefaultGuard;
use tracing::field::{Field, Visit};
use tracing::subscriber::Interest;
use tracing::{Dispatch, Metadata, span};
use wintf::ecs::{FrameTime, SizeI, WindowPos};
use wintf::executor::JoinHandle;

use super::{
    GpuPermit, Progress, ScriptedShioriHandle, SpineHarness, pump_until_idle, shell_target,
    wait_until_paced,
};

/// 起動の面は [`SHORT`] の終わりの面と同じにする（1 回目の [`SHORT`] も 2 回目と同じ面の切替を通る）。
const BOOT: &str = r"\0\s[1000]\1\s[10]\e";
/// 区切りのほかのトークの頭に付ける（区切りは合図を出さないので、時間切れの数えに入らない）。
///
/// 足場はトークの待ちを実時計より速く回すので、フレームの時刻は実時計より先へ進み、トークを
/// 重ねるほど差が開く。トークの終わりの時刻は実時計なので、差が既定の時間切れ（30 秒）を超えると、
/// トークの終わった直後に時間切れが来て「箱を隠す印」が区間に残る。
const NO_TIMEOUT: &str = r"\![set,balloontimeout,0]";
const FENCE: &str = r"\e";
const SHORT: &str = r"\0\s[0]ひまやなあ。\s[1000]\1\s[10]……なに。\e";
const LONG_ROUND: &str = r"\0\s[0]ひまやなあ。\n\s[1000]\1\s[10]……なに。\n";
/// 温まりのトークの 4 倍。入れ物は倍々で伸びるので、温まりが残した容量の段に収まる長さでは、
/// トークの終わりに容量を返さない入れ物が檻から隠れる。
const LONG_ROUNDS: usize = 4 * WARM_ROUNDS;
const WARM_ROUND: &str = r"\0ひまやなあ。\n\1……なに。\n";
/// バルーンに入る行の数（emo2 では 5 行と 4 行）より多い。
const WARM_ROUNDS: usize = 16;
/// 行の節を消して作らせるトークの 1 往復（字は 1 つずつ＝トークが短く終わる）。
const CHURN_ROUND: &str = r"\0あ\n\1い\n";
/// 続けて回すと、見えている行の番号が 1 つも重ならない往復の数の組。
const CHURN_ROUNDS: [usize; 2] = [12, 6];
/// 行の節を消して作らせるトークの数の上限（1 本で行の節を 9 個消す。bevy が消した実体の番号を
/// 使い回し始めるのは 128 個たまった後＝15 本目のあたり）。
const CHURN_TALKS_MAX: usize = 48;

const WAIT: Duration = Duration::from_secs(30);

const TALK_ACTOR: &[u8] = b"sakura-talk-";
const TALK_SPAN: u64 = u64::MAX;
const SERIKO_TICK_GUARD: &str = "areka_seriko::cost";
/// 本番の既定（info）で消えている観測。
const OFF_IN_PRODUCTION: [&str; 3] = ["wintf::tick", "wintf::mem", "areka_runtime::frame_cost"];
const DISPATCHER: &str = "areka_ghost::dispatcher";
/// dispatcher が古い選択待ちの知らせを捨てる行だけが持つ欄。
const STALE_CHOICE_FIELD: &str = "choice_count";

/// 合図と行の多いトーク（字と面は [`SHORT`] と同じ物だけ・一気に出す）。
fn long_talk() -> String {
    let mut script = String::from(r"\_q");
    for _ in 0..LONG_ROUNDS {
        script.push_str(LONG_ROUND);
    }
    script.push_str(r"\_q\e");
    script
}

/// 字だけのトーク（面は変えない・一気に出す）。
fn text_talk(round: &str, rounds: usize) -> String {
    let mut script = String::from(r"\_q");
    for _ in 0..rounds {
        script.push_str(round);
    }
    script.push_str(r"\_q\e");
    script
}

/// 区間で回すトーク 1 本。
#[derive(Clone, Copy)]
enum Talk<'a> {
    /// フレームを回しながら終わりまで進める。
    Framed(&'a str),
    /// UI のフレームを回さずに終わりまで進め、出た物を UI の受け口に山に積ませてから捌く。
    Piled(&'a str),
}

#[derive(Default)]
struct Marks {
    talks_arrived: u64,
    talks_released: u64,
    hold: bool,
    talks_ended: u64,
    seriko_ticks: u64,
    stale_choices: u64,
    talk_thread: Option<ThreadId>,
    talk_thread_changes: u64,
}

/// トークのスレッドの始まりと終わり、seriko の刻みの頭、dispatcher の捨てた知らせを数える門。
///
/// `hold` の間は、トークのスレッドを `actor` の区間を作るところで止める。
#[derive(Default)]
struct TalkGate {
    marks: Mutex<Marks>,
    moved: Condvar,
}

impl TalkGate {
    fn lock(&self) -> MutexGuard<'_, Marks> {
        self.marks.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn bump(&self, f: impl FnOnce(&mut Marks)) {
        f(&mut self.lock());
        self.moved.notify_all();
    }

    fn read(&self, f: impl FnOnce(&Marks) -> u64) -> u64 {
        f(&self.lock())
    }

    fn talk_arrive(&self) {
        let mut marks = self.lock();
        marks.talks_arrived += 1;
        let me = marks.talks_arrived;
        let here = std::thread::current().id();
        if marks.talk_thread.replace(here).is_some_and(|t| t != here) {
            marks.talk_thread_changes += 1;
        }
        self.moved.notify_all();
        drop(
            self.moved
                .wait_while(marks, |m| m.hold && m.talks_released < me)
                .unwrap_or_else(PoisonError::into_inner),
        );
    }

    fn wait(&self, what: &str, until: impl Fn(&Marks) -> bool) {
        let marks = self.lock();
        let (marks, timeout) = self
            .moved
            .wait_timeout_while(marks, WAIT, |m| !until(m))
            .unwrap_or_else(PoisonError::into_inner);
        drop(marks);
        assert!(!timeout.timed_out(), "{what} が届かない");
    }
}

/// `actor` の区間の名前の頭を確保せずに読む。
#[derive(Default)]
struct ActorName {
    head: [u8; TALK_ACTOR.len()],
    len: usize,
}

impl fmt::Write for ActorName {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for b in s.bytes() {
            if self.len == self.head.len() {
                break;
            }
            self.head[self.len] = b;
            self.len += 1;
        }
        Ok(())
    }
}

impl Visit for ActorName {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == "actor" {
            let _ = write!(self, "{value:?}");
        }
    }
}

fn is_talk_actor(attrs: &span::Attributes<'_>) -> bool {
    if attrs.metadata().name() != "actor" {
        return false;
    }
    let mut name = ActorName::default();
    attrs.record(&mut name);
    name.head == TALK_ACTOR
}

/// 数える窓の受け手を包み、門へ印を渡す。本番で既定の消えている観測は消えたままにする。
struct TalkChannels {
    inner: Dispatch,
    gate: Arc<TalkGate>,
}

impl TalkChannels {
    fn install(gate: Arc<TalkGate>) -> DefaultGuard {
        let inner = tracing::dispatcher::get_default(Dispatch::clone);
        let guard = tracing::dispatcher::set_default(&Dispatch::new(TalkChannels { inner, gate }));
        tracing::callsite::rebuild_interest_cache();
        guard
    }
}

impl tracing::Subscriber for TalkChannels {
    fn register_callsite(&self, _meta: &'static Metadata<'static>) -> Interest {
        Interest::sometimes()
    }
    fn enabled(&self, meta: &Metadata<'_>) -> bool {
        if meta.target() == SERIKO_TICK_GUARD {
            self.gate.bump(|m| m.seriko_ticks += 1);
            return false;
        }
        if meta.module_path() == Some(DISPATCHER)
            && meta.fields().field(STALE_CHOICE_FIELD).is_some()
        {
            self.gate.bump(|m| m.stale_choices += 1);
        }
        !OFF_IN_PRODUCTION.contains(&meta.target()) && self.inner.enabled(meta)
    }
    fn new_span(&self, attrs: &span::Attributes<'_>) -> span::Id {
        let id = self.inner.new_span(attrs);
        if is_talk_actor(attrs) {
            self.gate.talk_arrive();
            return span::Id::from_u64(TALK_SPAN);
        }
        id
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
        self.inner.exit(span);
        if span.into_u64() == TALK_SPAN {
            self.gate.bump(|m| m.talks_ended += 1);
        }
    }
    unsafe fn downcast_raw(&self, id: TypeId) -> Option<*const ()> {
        // 目印は大きさ 0・整列 1 の型なので、null でない `self` の番地はその正しい値を指す。
        (id == TypeId::of::<Self>()
            || id == TypeId::of::<CaptureWindowMarker>()
            || id == TypeId::of::<CountSessionMarker>())
        .then_some(self as *const Self as *const ())
    }
}

/// 台本で \0 と \1 の面を出し、実 presenter へ当て終えるまで回す。
fn show_boot_surfaces(harness: &mut SpineHarness) {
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
}

/// 本番と同じ形の World にする: モニターの表と、seriko の送り手を持つ席のゴースト。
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

/// キャラ窓の大きさを、表示している面の実表示寸にする（足場には大きさを着地させる OS の窓が無い）。
fn land_char_windows(world: &mut World, wiring: &RuntimeWiring) {
    let windows = seat_windows(world, GhostSeatId::FIRST)
        .expect("足場は最初の席に窓を据える")
        .clone();
    for scope in windows.scopes() {
        let shown = wiring
            .presenter()
            .target_physical_size(shell_target(scope as u32));
        let (Some((w, h)), Some(window)) = (shown, windows.char_window(scope)) else {
            continue;
        };
        world
            .get_mut::<WindowPos>(window)
            .expect("キャラ窓は WindowPos を持つ")
            .size = Some(SizeI::new(w as i32, h as i32));
    }
}

/// 起動を済ませ、区切りのトークを止めた足場（結線は席にある）。
struct TalkRig {
    world: World,
    runtime: Rc<RefCell<TextLayerRuntime>>,
    ghost: GhostRuntime,
    seriko: ActorHandle,
    shiori_handle: ScriptedShioriHandle,
    text_pump: JoinHandle<()>,
    tick_sink: SerikoSink,
    sent_by_seriko: Arc<AtomicUsize>,
    scope_count: usize,
    zorder_rx: mpsc::Receiver<ZOrderDirective>,
    sample: SampleRoot,
    gpu: GpuPermit,
    gate: Arc<TalkGate>,
    now: TimePoint,
    /// seriko へ送る刻みの時刻。刻みごとに 1 秒以上進めて、どの刻みも抽選の境を越えさせる
    /// （越えない刻みは面を見ずに戻るので、越えるかどうかが実時計で変わると数が揺れる）。
    seriko_now: TimePoint,
    next_talk: u64,
    frames: u64,
}

impl TalkRig {
    fn boot(talk_lane: bool, gate: Arc<TalkGate>) -> TalkRig {
        let mut harness = SpineHarness::boot_talk_lane(BOOT, talk_lane);
        harness.attach_all();
        show_boot_surfaces(&mut harness);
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
        let mut rig = TalkRig {
            world,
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
            gate,
            now: dola::now(),
            seriko_now: dola::now(),
            next_talk: 1_000_000,
            frames: 0,
        };
        rig.hold_fence();
        rig
    }

    /// 時刻を実時計に遅れないように進める（バルーンの知らせは実時計の時刻を持ち、フレームの時刻が
    /// それに届くまで預けられる）。
    fn advance(&mut self) {
        self.now = (self.now + ms(1)).max(dola::now());
    }

    fn frame(&mut self) {
        pump_until_idle();
        while self.zorder_rx.try_recv().is_ok() {}
        let world = &mut self.world;
        world.resource_mut::<FrameTime>().0 = self.now;
        frame_system(world);
        world.clear_trackers();
        self.frames += 1;
    }

    fn start(&mut self, script: impl Into<String>) {
        self.next_talk += 1;
        self.ghost
            .dispatcher()
            .send(DispatcherMsg::Start(StartTalk::new(
                TalkId(self.next_talk),
                script,
            )))
            .expect("dispatcher は生きている");
    }

    /// トークを始め、終わりまで時刻を進め、終わりを seriko と UI が捌き終えるまで回す。
    ///
    /// seriko は inbox を届いた順に捌くので、終わりの後の刻みを捌いた時にはトークの指令を出し終えている
    /// （[`Talk::Piled`] の山は、その後の最初のフレームが一度に取る）。
    fn play(&mut self, talk: Talk<'_>) {
        let (script, framed) = match talk {
            Talk::Framed(script) => (script, true),
            Talk::Piled(script) => (script, false),
        };
        let ended = self.gate.read(|m| m.talks_ended);
        self.start(format!("{NO_TIMEOUT}{script}"));
        let gate = Arc::clone(&self.gate);
        // 長いトーク 1 本は止まりの打ち切りの長さに近いので、トークの間も進む数（seriko の指令）を足す。
        let sent = Arc::clone(&self.sent_by_seriko);
        let progress =
            || gate.read(|m| m.talks_ended + m.talks_arrived) + sent.load(Ordering::Relaxed) as u64;
        wait_until_paced("トークの終わり", Progress::Count(&progress), || {
            self.ghost
                .dispatcher()
                .send(DispatcherMsg::Tick { now: self.now })
                .expect("dispatcher は生きている");
            if framed {
                self.frame();
            }
            self.advance();
            self.gate.read(|m| m.talks_ended) > ended
        })
        .unwrap_or_else(|failure| panic!("{failure}"));
        let ticks = self.gate.read(|m| m.seriko_ticks);
        self.seriko_now = self.now.max(self.seriko_now + ms(1000));
        self.tick_sink.send_tick(self.seriko_now);
        self.gate.wait("seriko のトークの終わりの後の刻み", |m| {
            m.seriko_ticks > ticks
        });
        for _ in 0..2 {
            self.frame();
            self.advance();
        }
    }

    /// 区切りのトークを始めてスレッドで止め、dispatcher と kanade が手前の物を捌き終えるのを待つ。
    fn hold_fence(&mut self) {
        let arrived = self.gate.read(|m| m.talks_arrived);
        self.gate.bump(|m| m.hold = true);
        self.start(FENCE);
        self.gate.wait("区切りのトークのスレッド", |m| {
            m.talks_arrived > arrived
        });

        let stale = self.gate.read(|m| m.stale_choices);
        self.ghost
            .dispatcher()
            .send(DispatcherMsg::ChoiceWaiting(ChoiceWaiting {
                talk_id: TalkId(0),
                choice_ids: Vec::new(),
                display_end: at_ms(0),
                timeout_directive: None,
            }))
            .expect("dispatcher は生きている");
        self.gate.wait("dispatcher が捨てた古い選択待ち", |m| {
            m.stale_choices > stale
        });

        let (reply, answer) = areka_actor::reply_channel();
        self.ghost
            .kanade()
            .send(KanadeMsg::StatusQuery { reply })
            .expect("kanade は生きている");
        // kanade が返信端を落とすまで受け口を持つ。先に受け口を捨てると、受け口の通り道は kanade の
        // スレッドで返信端と共に解放され、それが区間の閉じた後か次の区間に入るかで数が揺れる。
        let mut answered = false;
        wait_until_paced(
            "kanade の状態の答えと返信端の解放",
            Progress::Unknown,
            || match answer.try_recv() {
                Ok(Some(_)) => {
                    answered = true;
                    false
                }
                Ok(None) => false,
                Err(_) => true,
            },
        )
        .unwrap_or_else(|failure| panic!("{failure}"));
        assert!(answered, "kanade の状態の答え");
    }

    fn release_fence(&mut self) {
        let ended = self.gate.read(|m| m.talks_ended);
        self.gate.bump(|m| {
            m.hold = false;
            m.talks_released = m.talks_arrived;
        });
        self.gate.wait("区切りのトークの終わり", |m| {
            m.talks_ended > ended
        });
    }

    /// 止めた区切りから次の区切りまでを 1 つの区間で数える。`keep` は区間の中で区間の外へ持ち越す物。
    fn counted(
        &mut self,
        session: &AllocSession,
        talks: &[Talk<'_>],
        keep: Option<&mut Option<Box<[u8; 40]>>>,
    ) -> AllocTally {
        let calls = self.shiori_handle.call_count();
        let ((), tally) = session.window(|| {
            self.release_fence();
            for talk in talks {
                self.play(*talk);
            }
            if let Some(keep) = keep {
                *keep = Some(Box::new([0; 40]));
            }
            self.hold_fence();
        });
        assert_eq!(
            self.shiori_handle.call_count(),
            calls,
            "区間の中で SHIORI を呼ばない"
        );
        assert_eq!(
            self.gate.read(|m| m.talk_thread_changes),
            0,
            "トークはみな同じスレッドに乗る"
        );
        tally
    }

    /// バルーンに入る行の数で頭打ちになる物と、bevy の実体の番号で引く表を、上限まで先に作らせる。
    ///
    /// 初めの 2 本は、バルーンに入る行の数より多く [`long_talk`] より少ない行のトーク（2 本目で、矢印の
    /// 節を消して作り直す道も通る）。
    ///
    /// 行の節と矢印の節は出入りのたびに消して作る。bevy は消した実体の番号を 128 個たまるまで使い回さない
    /// （bevy_ecs 0.19.1 の `entity/remote_allocator.rs` の `Allocator::free`）ので、それまでは作るたびに
    /// 新しい番号を取り、番号で引く表（実体の表・疎な表）が伸びる。使い回しが始まれば止まる（上限のある
    /// 控え）。始まったことは、試しに作った実体の番号が使い回しの物であることで確かめる。
    ///
    /// 消して作らせるトークは山に積み、前のトークと行の番号が重ならない行を出す。捌く最初のフレームが、
    /// 両方のバルーンの見えている行の節を一度に消す（消した部品の数がいちばん多いフレーム）。bevy は
    /// 消した部品の知らせを 2 つの入れ物へフレームごとに交互に積むので、そのフレームを偶数番目と
    /// 奇数番目に交互に置いて、2 つとも先に伸ばす。
    fn warm_up(&mut self, session: &AllocSession) {
        let warm = text_talk(WARM_ROUND, WARM_ROUNDS);
        self.counted(session, &[Talk::Framed(&warm), Talk::Framed(&warm)], None);
        let churn = CHURN_ROUNDS.map(|rounds| text_talk(CHURN_ROUND, rounds));
        let mut reusing = 0;
        for talk in 0.. {
            if reusing >= 2 && talk % 2 == 0 {
                break;
            }
            assert!(
                talk < CHURN_TALKS_MAX,
                "bevy が消した実体の番号を使い回し始めない"
            );
            while self.frames % 2 != (talk % 2) as u64 {
                self.frame();
                self.advance();
            }
            self.counted(session, &[Talk::Piled(&churn[talk % 2])], None);
            reusing = if self.entity_indices_are_reused() {
                reusing + 1
            } else {
                0
            };
        }
    }

    /// 試しに作った実体が、消した実体の番号を使い回した物か。
    fn entity_indices_are_reused(&mut self) -> bool {
        let probe = self.world.spawn_empty().id();
        self.world.despawn(probe);
        probe.generation() != EntityGeneration::FIRST
    }

    fn shutdown(self) {
        self.gate.bump(|m| {
            m.hold = false;
            m.talks_released = m.talks_arrived;
        });
        let TalkRig {
            mut world,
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
            ..
        } = self;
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
    }
}

/// 数える区間の持ち主と受け手を据えてから起動する（アクターが受け手を引き継ぐ）。
fn rig(talk_lane: bool) -> (AllocSession, DefaultGuard, TalkRig) {
    let session = AllocSession::begin();
    let gate = Arc::new(TalkGate::default());
    let channels = TalkChannels::install(Arc::clone(&gate));
    let rig = TalkRig::boot(talk_lane, gate);
    (session, channels, rig)
}

fn residue(keep: Option<&mut Option<Box<[u8; 40]>>>) -> AllocTally {
    let (session, _channels, mut rig) = rig(true);
    rig.warm_up(&session);
    rig.counted(&session, &[Talk::Framed(SHORT)], None);
    let tally = rig.counted(&session, &[Talk::Framed(SHORT)], keep);
    rig.shutdown();
    tally
}

#[test]
fn a_second_identical_talk_leaves_no_live_bytes() {
    let tally = residue(None);
    assert_eq!(tally.live_delta(), 0, "{tally:?}");
}

#[test]
fn one_allocation_carried_out_of_the_second_talk_turns_the_residue_cage_red() {
    let mut kept = None;
    let tally = residue(Some(&mut kept));
    assert_eq!(tally.live_delta(), 40, "{tally:?}");
}

/// 短い → 短いと、長い → 短いを同じ温まりの後に回し、それぞれの区間の生きている量を返す。
/// 長いトークは、山に積む形とフレームごとに捌く形の 2 通りを続けて回す。
fn after_short_and_after_long(talk_lane: bool) -> (AllocTally, AllocTally) {
    let (session, _channels, mut rig) = rig(talk_lane);
    let long = long_talk();
    rig.warm_up(&session);
    let short = Talk::Framed(SHORT);
    rig.counted(&session, &[short], None);
    rig.counted(&session, &[short], None);
    let short_short = rig.counted(&session, &[short, short], None);
    let long_short = rig.counted(
        &session,
        &[Talk::Piled(&long), Talk::Framed(&long), short],
        None,
    );
    rig.shutdown();
    (short_short, long_short)
}

#[test]
fn a_long_talk_leaves_nothing_beyond_a_short_one() {
    let (short_short, long_short) = after_short_and_after_long(true);
    assert_eq!(
        long_short.live_delta(),
        short_short.live_delta(),
        "長い → 短い {long_short:?}\n短い → 短い {short_short:?}"
    );
}

#[test]
fn talk_commands_kept_on_the_steady_lane_turn_the_high_water_cage_red() {
    let (short_short, long_short) = after_short_and_after_long(false);
    assert!(
        long_short.live_delta() > short_short.live_delta(),
        "長い → 短い {long_short:?}\n短い → 短い {short_short:?}"
    );
}
