//! 台本を順に流し、注入した 1 つの時刻で本番のフレームと入力を回す足場。
//!
//! 時刻は [`ScriptRig`] が持つ 1 つだけで、再生の刻み・フレーム・トークの受け口の時計の 3 つが同じ値を読む。
//! 待ちの間は時刻を止め、届いた事を確かめてから次の時刻へ跳ぶ。だから、トークの起点（始まった後の最初の
//! 刻み）もトークの終わりも、足場が決めた時刻になる。

use std::sync::atomic::AtomicI64;

use areka_emo_text::state::{SpanKind, TextItem};
use areka_kanade::KanadeMsg;
use areka_kanade::sstp::SstpSendOutcome;
use areka_placement::seat::{GhostSeatId, SeatMapForTest as _};
use areka_placement::seat_windows::SeatWindowsForTest as _;
use areka_placement::zorder_group_ledger::{GroupSource, GroupWindowKind};
use areka_runtime::frame::wiring::test_support::{zorder_ledger, zorder_ledger_mut};
use areka_runtime::frame::{frame_system, run_zorder_drain_phase};
use areka_runtime::user_break_cue::NoUserBreakCueSink;
use areka_runtime::window_state_cue::WindowStateCueSink;
use bevy_ecs::schedule::Schedules;
use dola::TimePoint;
use dola::cue::{CueSink, TalkCue};
use dola::time::testing::at_ms;
use wintf::ecs::pointer::{DoubleClick, PointerState, dispatch_pointer_events};
use wintf::ecs::{FrameTime, Input, PhysicalPoint};

use super::test_support::boot_finished;
use super::*;

const SEAT: GhostSeatId = GhostSeatId::FIRST;
/// 最初の台本の起点。
pub(super) const START_MS: i64 = 1_000;

/// 台本を順に流し、注入した 1 つの時刻で本番の [`frame_system`] を回す足場。
pub(super) struct ScriptRig {
    /// フレームの間だけ結線を席へ預けるので `Option` で持つ。
    harness: Option<SpineHarness>,
    clock_ms: Arc<AtomicI64>,
    /// トークが選択肢の待ちに入った回数。
    waits_began: Arc<AtomicUsize>,
}

/// 選択肢の待ちの始まりを数える受け口。トークは、待ちに入った知らせを配送へ送り終えた後に呼ぶ。
#[derive(Clone)]
struct WaitCounter(Arc<AtomicUsize>);

impl CueSink for WaitCounter {
    fn emit(&mut self, _cue: TalkCue) {}

    fn choice_wait_began(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

impl ScriptRig {
    /// 起動で何も話さないゴーストを起こす。`shiori` は起動と終了のほかの返事を足す。
    pub(super) fn boot(
        shiori: impl FnOnce(ScriptedShioriBackendBuilder) -> ScriptedShioriBackendBuilder,
    ) -> Self {
        Self::boot_with_flows(true, shiori)
    }

    /// [`Self::boot`] と同じ。`flows` が偽なら、パラレルの流れの受け手を据えない。
    pub(super) fn boot_with_flows(
        flows: bool,
        shiori: impl FnOnce(ScriptedShioriBackendBuilder) -> ScriptedShioriBackendBuilder,
    ) -> Self {
        let choices = SeatChoices {
            no_parallel_sinks: !flows,
            ..SeatChoices::default()
        };
        Self::boot_with_choices(choices, shiori)
    }

    /// [`Self::boot`] と同じ。`choices` のうち、時計・合図の線・足す受け口は足場が決める。
    pub(super) fn boot_with_choices(
        choices: SeatChoices,
        shiori: impl FnOnce(ScriptedShioriBackendBuilder) -> ScriptedShioriBackendBuilder,
    ) -> Self {
        let (backend, handle) = shiori(
            ScriptedShioriBackend::builder()
                .notify("OnInitialize", Ok(()))
                .get("OnFirstBoot", Ok(None))
                .get("OnBoot", Ok(None))
                .notify("basewareversion", Ok(()))
                .notify("OnClose", Ok(()))
                .unload(Ok(ExitKind::Clean)),
        )
        .build();
        let clock_ms = Arc::new(AtomicI64::new(START_MS));
        let read = Arc::clone(&clock_ms);
        let (window_state_tx, window_state_rx) = mpsc::channel();
        let (lifecycle_tx, lifecycle_rx) = mpsc::channel();
        let (no_user_break_tx, no_user_break_rx) = mpsc::channel();
        let waits_began = Arc::new(AtomicUsize::new(0));
        let clock = TalkClock::new(Arc::new(move || at_ms(read.load(Ordering::SeqCst))));
        let mut harness = SpineHarness::boot_scoped_lane_with(
            Box::new(move || Ok(Box::new(backend) as Box<dyn ShioriBackend>)),
            handle,
            LoopDriver::Inert,
            None,
            2,
            true,
            SeatChoices {
                seat_with_kanade: true,
                clock: Some(clock.clone()),
                lifecycle: Some((lifecycle_tx.clone(), lifecycle_rx)),
                window_state_tx: Some(window_state_tx.clone()),
                extra_sinks: vec![
                    Box::new(WindowStateCueSink::new(window_state_tx)),
                    Box::new(NoUserBreakCueSink::new(no_user_break_tx)),
                    Box::new(WaitCounter(Arc::clone(&waits_began))),
                ],
                ..choices
            },
        );
        harness.wiring.attach_window_state_rx(window_state_rx);
        let windows = harness.world.first_seat_windows().clone();
        give_fake_handles(&mut harness.world, &windows);
        for monitor in areka_runtime::frame::test_support::s2_monitors(96) {
            harness.world.spawn(monitor);
        }
        harness.attach_all();
        // バルーンの窓の入力を、本番と同じ口で据える。
        let world = &mut harness.world;
        world.init_resource::<Schedules>();
        areka_input::user_break::register_user_break_drain(world);
        areka_input::choice_drain::register_choice_drain(world);
        world
            .resource_mut::<Schedules>()
            .add_systems(Input, dispatch_pointer_events);
        areka_input::balloon::wire_balloon_choice(world);
        areka_input::choice_drain::wire_choice_drain(world, harness.ghost.dispatcher().clone());
        areka_input::user_break::wire_user_break(
            world,
            no_user_break_rx,
            lifecycle_tx,
            harness.ghost.kanade().clone(),
            clock,
        );
        areka_input::seat_route::bind_pending_input(world, SEAT);
        areka_input::balloon::attach_balloon_pointer_handlers(world, SEAT);
        let mut rig = Self {
            harness: Some(harness),
            clock_ms,
            waits_began,
        };
        rig.until("起動の系列", |h| {
            boot_finished(&h.shiori_handle.non_status_calls())
        });
        rig
    }

    pub(super) fn harness(&self) -> &SpineHarness {
        self.harness.as_ref().expect("フレームの外では足場が在る")
    }

    pub(super) fn harness_mut(&mut self) -> &mut SpineHarness {
        self.harness.as_mut().expect("フレームの外では足場が在る")
    }

    pub(super) fn now(&self) -> i64 {
        self.clock_ms.load(Ordering::SeqCst)
    }

    /// 今の時刻で、再生を 1 回刻み、フレームを 1 回回す。
    pub(super) fn step(&mut self) {
        self.harness().inject_dispatcher_tick(self.now() as u64);
        self.frame();
    }

    /// 再生を刻まずに、今の時刻でフレームを 1 回回す。
    ///
    /// トークの終わりは文字の層の線へ先に、表示の線（`talk_ends`）へ後に積まれるが、フレームは文字の層を
    /// 先に汲む。表示の側の終わりを見た後に 1 回回せば、文字の層の終わりも必ず届いている。
    pub(super) fn frame(&mut self) {
        let now = self.now();
        let h = self.harness.as_mut().expect("フレームの外では足場が在る");
        h.pump_text();
        // 重なりの線は足場が持つので、結線の帳簿へは相を直に呼んで当てる。
        run_zorder_drain_phase(
            &h.zorder_rx,
            zorder_ledger_mut(&mut h.wiring),
            SEAT,
            &mut h.world,
        );
        h.world.insert_resource(FrameTime(at_ms(now)));
        self.with_seated_wiring(frame_system);
        let h = self.harness.as_mut().expect("フレームの外では足場が在る");
        h.world.clear_trackers();
    }

    /// 結線を席へ預けて `run` を回し、戻す。
    fn with_seated_wiring(&mut self, run: impl FnOnce(&mut World)) {
        let mut h = self.harness.take().expect("フレームの外では足場が在る");
        h.world.put_first_seat_map(h.wiring);
        run(&mut h.world);
        h.wiring = h
            .world
            .take_first_seat_map::<RuntimeWiring>()
            .expect("結線は席に残る");
        self.harness = Some(h);
    }

    /// scope のバルーンの窓の点（窓の中の物理の画素）を左ボタンで押す。
    ///
    /// 窓の手続きが置くのと同じ [`PointerState`] を窓に置き、本番の入力の段を 1 回回す。押下の配り・
    /// 当たりの照合・選択の送り出し・選択肢を済みにする所まで、どれも本番の物が動く。
    pub(super) fn press(&mut self, scope: usize, (x, y): (i32, i32), double_click: DoubleClick) {
        let h = self.harness.as_mut().expect("フレームの外では足場が在る");
        let window = h
            .world
            .first_seat_windows()
            .balloon_window(scope)
            .expect("バルーンの窓");
        h.world.entity_mut(window).insert(PointerState {
            client_point: PhysicalPoint::new(x, y),
            left_down: true,
            double_click,
            ..Default::default()
        });
        self.with_seated_wiring(|world| {
            world.run_schedule(Input);
            world.entity_mut(window).remove::<PointerState>();
        });
    }

    /// 押せる範囲の行（選択肢とアンカー）の、scope・種類・ID・中心。
    fn rows(&self) -> Vec<(usize, SpanKind, String, (i32, i32))> {
        let runtime = self.harness().runtime.borrow();
        (0..2)
            .flat_map(|scope: usize| {
                runtime
                    .choice_hit_rows(&ActorKey::from(scope.to_string()))
                    .iter()
                    .map(move |row| {
                        let center = (
                            ((row.rect.left + row.rect.right) / 2.0) as i32,
                            ((row.rect.top + row.rect.bottom) / 2.0) as i32,
                        );
                        (scope, row.kind, row.id.clone(), center)
                    })
            })
            .collect()
    }

    /// 押せば選択になる選択肢の ID（scope の順）。
    pub(super) fn selectable(&self) -> Vec<String> {
        let rows = self.rows().into_iter();
        let ids: Vec<String> = rows
            .filter_map(|(_, kind, id, _)| (kind == SpanKind::Choice).then_some(id))
            .collect();
        let live = (0..2).any(|scope: usize| {
            let actor = ActorKey::from(scope.to_string());
            self.harness().runtime.borrow().choice_active(&actor)
        });
        assert_eq!(
            live,
            !ids.is_empty(),
            "済みの境目と当たりの行が合う: {ids:?}"
        );
        ids
    }

    /// ID が `id` の行の scope と中心。
    #[track_caller]
    pub(super) fn row_at(&self, id: &str) -> (usize, (i32, i32)) {
        let rows = self.rows();
        let row = rows.iter().find(|(_, _, row, _)| row == id);
        let (scope, _, _, center) =
            row.unwrap_or_else(|| panic!("前提: {id} の行が在る: {rows:?}"));
        (*scope, *center)
    }

    /// kanade へ、時刻 `at` での期限の知らせを送り、扱い終わるまで待つ。
    ///
    /// kanade は SHIORI の返事をその場で待つので、返った時には、時間切れなら `OnChoiceTimeout` も済んでいる。
    pub(super) fn choice_timer(&self, at: i64) {
        self.harness()
            .ghost
            .kanade()
            .send(KanadeMsg::ChoiceTimeoutDue { now: at_ms(at) })
            .expect("kanade は生きている");
        status_of(self.harness());
    }

    pub(super) fn waits_began(&self) -> usize {
        self.waits_began.load(Ordering::SeqCst)
    }

    /// 時刻 `at` へ跳び、フレームを 1 回回す。
    pub(super) fn step_at(&mut self, at: i64) {
        assert!(at >= self.now(), "前提: 時刻は戻らない");
        self.clock_ms.store(at, Ordering::SeqCst);
        self.step();
    }

    /// 再生を刻まずに、時刻 `at` へ跳んでフレームを 1 回回す（配送が止まった後にも使える）。
    pub(super) fn frame_at(&mut self, at: i64) {
        self.clock_ms.store(at, Ordering::SeqCst);
        self.frame();
    }

    /// 今の時刻のまま、`done` が真になるまで回す。
    #[track_caller]
    pub(super) fn until(&mut self, what: &str, done: impl Fn(&SpineHarness) -> bool) {
        self.until_by(Self::step, what, done);
    }

    /// 選択肢の待ちの始まりが `count` 回になるまで回す。
    #[track_caller]
    pub(super) fn until_waits(&mut self, count: usize) {
        let began = Arc::clone(&self.waits_began);
        self.until("選択肢の待ちの始まり", |_| {
            began.load(Ordering::SeqCst) >= count
        });
    }

    /// 再生を刻まずに、`done` が真になるまでフレームだけを回す。
    #[track_caller]
    pub(super) fn until_unticked(&mut self, what: &str, done: impl Fn(&SpineHarness) -> bool) {
        self.until_by(Self::frame, what, done);
    }

    #[track_caller]
    fn until_by(&mut self, turn: fn(&mut Self), what: &str, done: impl Fn(&SpineHarness) -> bool) {
        let shiori = self.harness().shiori_handle.clone();
        let sent = Arc::clone(&self.harness().sent_by_seriko);
        let progress = || shiori.call_count() + sent.load(Ordering::Relaxed) as u64;
        wait_until_paced(what, Progress::Count(&progress), || {
            turn(self);
            done(self.harness())
        })
        .unwrap_or_else(|failure| panic!("{failure}／{what}"));
    }

    /// 時刻 `at` へ跳び、`count` 本目のトークの終わりが表示の側へ届くまで回す。
    #[track_caller]
    pub(super) fn until_talk_ends(&mut self, count: u64, at: i64) {
        self.step_at(at);
        self.until("トークの終わり", |h| h.wiring.talk_ends >= count);
        self.frame();
        assert_eq!(self.harness().wiring.talk_ends, count, "トークの終わりの数");
    }

    /// 外からの台本を今の時刻に流す（再生が始まるのは次の刻み）。起動の手順の途中なら、済むまで送り直す。
    #[track_caller]
    pub(super) fn send_script(&self, script: &str) {
        let harness = self.harness();
        let calls = || harness.shiori_handle.call_count();
        wait_until_paced(
            "外からの台本の受け付け",
            Progress::Count(&calls),
            || {
                let (reply, answer) = areka_actor::reply_channel();
                harness
                    .ghost
                    .kanade()
                    .send(KanadeMsg::SstpSend {
                        script: script.to_string(),
                        strict: None,
                        reply,
                    })
                    .expect("kanade は生きている");
                match answer.recv().expect("kanade は返事をする") {
                    SstpSendOutcome::Accepted => true,
                    SstpSendOutcome::NotAccepted => false,
                    SstpSendOutcome::Failed => panic!("kanade が止まった: {script}"),
                }
            },
        )
        .unwrap_or_else(|failure| panic!("{failure}／{script}"));
    }

    /// scope 0 の普通のバルーンの字と、字の現れる時刻。
    pub(super) fn line(&self) -> (String, Vec<TimePoint>) {
        line_of(self.harness())
    }

    /// scope 0 の、今の時刻までに現れた字の数。
    pub(super) fn revealed(&self) -> usize {
        self.harness()
            .runtime
            .borrow()
            .state()
            .visible_glyphs(&ActorKey::from("0"), at_ms(self.now()))
    }

    pub(super) fn balloon_shown(&self) -> Option<bool> {
        self.harness()
            .wiring
            .presenter
            .target_visible(balloon_target(0))
    }

    /// 台本の `\![set,zorder]` で載った組（窓を `s0`・`b0` の形で書く）。
    pub(super) fn script_zorder(&self) -> Vec<Vec<String>> {
        script_zorder_of(self.harness())
    }

    pub(super) fn shutdown(self) {
        self.harness
            .expect("フレームの外では足場が在る")
            .shutdown_bounded();
    }
}

pub(super) fn line_of(h: &SpineHarness) -> (String, Vec<TimePoint>) {
    line_in(h, "0")
}

/// `scope` の普通のバルーンの字と、字の現れる時刻。
pub(super) fn line_in(h: &SpineHarness, scope: &str) -> (String, Vec<TimePoint>) {
    let runtime = h.runtime.borrow();
    let Some(state) = runtime.state().actor_state(&ActorKey::from(scope)) else {
        return Default::default();
    };
    let text = state
        .items()
        .iter()
        .filter_map(|item| match item {
            TextItem::Glyph { text } => Some(&**text),
            _ => None,
        })
        .collect();
    (text, state.reveal().times().to_vec())
}

pub(super) fn script_zorder_of(h: &SpineHarness) -> Vec<Vec<String>> {
    zorder_ledger(&h.wiring)
        .groups()
        .iter()
        .filter(|group| group.source == GroupSource::Tag)
        .map(|group| {
            group
                .members
                .iter()
                .map(|m| {
                    let kind = match m.kind {
                        GroupWindowKind::Char => 's',
                        GroupWindowKind::Balloon => 'b',
                    };
                    format!("{kind}{}", m.scope)
                })
                .collect()
        })
        .collect()
}

/// 今の実行の状態（SHIORI へ送る `Status` と同じ語の列）。
pub(super) fn status_of(h: &SpineHarness) -> String {
    let (reply, answer) = areka_actor::reply_channel();
    h.ghost
        .kanade()
        .send(KanadeMsg::StatusQuery { reply })
        .expect("kanade は生きている");
    answer.recv().expect("kanade は返事をする").render()
}

/// 起動の系列の後に SHIORI が受けた呼び出し（回数の決まらない照会は除く）。
pub(super) fn events_of(h: &SpineHarness) -> Vec<RecordedCall> {
    let mut calls = h.shiori_handle.non_status_calls().into_iter();
    calls
        .by_ref()
        .find(|call| boot_finished(std::slice::from_ref(call)))
        .expect("起動の系列は済んでいる");
    calls
        .filter(|call| {
            !matches!(call, RecordedCall::Get { id, .. } if id == "OnTranslate" || id == HOMEURL_RESOURCE)
        })
        .collect()
}
