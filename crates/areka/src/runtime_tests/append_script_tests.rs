//! 書き足しの台本（`\C`）を、SHIORI の返事と外からの台本から、本番のフレームの表示の状態まで通す檻。
//!
//! 時刻は [`ScriptRig`] が持つ 1 つだけで、再生の刻み・フレーム・トークの受け口の時計の 3 つが同じ値を読む。
//! 待ちの間は時刻を止め、届いた事を確かめてから次の時刻へ跳ぶ。だから、トークの起点（始まった後の最初の
//! 刻み）もトークの終わりも、足場が決めた時刻になる。

use std::sync::atomic::AtomicI64;

use areka_emo_text::state::TextItem;
use areka_kanade::KanadeMsg;
use areka_kanade::sstp::SstpSendOutcome;
use areka_placement::seat::{GhostSeatId, SeatMapForTest as _};
use areka_placement::seat_windows::SeatWindowsForTest as _;
use areka_placement::zorder_group_ledger::{GroupSource, GroupWindowKind};
use areka_runtime::balloon_visibility::configured_timeout;
use areka_runtime::frame::window_state::test_support::on;
use areka_runtime::frame::wiring::test_support::{window_state, zorder_ledger, zorder_ledger_mut};
use areka_runtime::frame::{frame_system, run_zorder_drain_phase};
use areka_runtime::window_state_cue::WindowStateCueSink;
use dola::TimePoint;
use dola::time::testing::{at_ms, delta_ms, ms};
use wintf::ecs::FrameTime;

use super::test_support::boot_finished;
use super::*;

const SEAT: GhostSeatId = GhostSeatId::FIRST;
/// 最初の台本の起点。
const START_MS: i64 = 1_000;

/// 台本を順に流し、注入した 1 つの時刻で本番の [`frame_system`] を回す足場。
struct ScriptRig {
    /// フレームの間だけ結線を席へ預けるので `Option` で持つ。
    harness: Option<SpineHarness>,
    clock_ms: Arc<AtomicI64>,
}

impl ScriptRig {
    /// 起動で何も話さないゴーストを起こす。`shiori` は起動と終了のほかの返事を足す。
    fn boot(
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
        let mut harness = SpineHarness::boot_scoped_lane_with(
            Box::new(move || Ok(Box::new(backend) as Box<dyn ShioriBackend>)),
            handle,
            LoopDriver::Inert,
            None,
            2,
            true,
            SeatChoices {
                seat_with_kanade: true,
                clock: Some(TalkClock::new(Arc::new(move || {
                    at_ms(read.load(Ordering::SeqCst))
                }))),
                extra_sinks: vec![Box::new(WindowStateCueSink::new(window_state_tx))],
                ..SeatChoices::default()
            },
        );
        harness.wiring.attach_window_state_rx(window_state_rx);
        let windows = harness.world.first_seat_windows().clone();
        give_fake_handles(&mut harness.world, &windows);
        for monitor in areka_runtime::frame::test_support::s2_monitors(96) {
            harness.world.spawn(monitor);
        }
        harness.attach_all();
        let mut rig = Self {
            harness: Some(harness),
            clock_ms,
        };
        rig.until("起動の系列", |h| {
            boot_finished(&h.shiori_handle.non_status_calls())
        });
        rig
    }

    fn harness(&self) -> &SpineHarness {
        self.harness.as_ref().expect("フレームの外では足場が在る")
    }

    fn now(&self) -> i64 {
        self.clock_ms.load(Ordering::SeqCst)
    }

    /// 今の時刻で、再生を 1 回刻み、フレームを 1 回回す。
    fn step(&mut self) {
        let now = self.now();
        let mut h = self.harness.take().expect("フレームの外では足場が在る");
        h.inject_dispatcher_tick(now as u64);
        h.pump_text();
        // 重なりの線は足場が持つので、結線の帳簿へは相を直に呼んで当てる。
        run_zorder_drain_phase(
            &h.zorder_rx,
            zorder_ledger_mut(&mut h.wiring),
            SEAT,
            &mut h.world,
        );
        h.world.insert_resource(FrameTime(at_ms(now)));
        h.world.put_first_seat_map(h.wiring);
        frame_system(&mut h.world);
        h.wiring = h
            .world
            .take_first_seat_map::<RuntimeWiring>()
            .expect("frame_system は結線を席へ戻す");
        h.world.clear_trackers();
        self.harness = Some(h);
    }

    /// 時刻 `at` へ跳び、フレームを 1 回回す。
    fn step_at(&mut self, at: i64) {
        assert!(at >= self.now(), "前提: 時刻は戻らない");
        self.clock_ms.store(at, Ordering::SeqCst);
        self.step();
    }

    /// 今の時刻のまま、`done` が真になるまで回す。
    #[track_caller]
    fn until(&mut self, what: &str, done: impl Fn(&SpineHarness) -> bool) {
        let shiori = self.harness().shiori_handle.clone();
        let sent = Arc::clone(&self.harness().sent_by_seriko);
        let progress = || shiori.call_count() + sent.load(Ordering::Relaxed) as u64;
        wait_until_paced(what, Progress::Count(&progress), || {
            self.step();
            done(self.harness())
        })
        .unwrap_or_else(|failure| panic!("{failure}／{what}"));
    }

    /// 時刻 `at` へ跳び、`count` 本目のトークの終わりが表示の側へ届くまで回す。
    #[track_caller]
    fn until_talk_ends(&mut self, count: u64, at: i64) {
        self.step_at(at);
        self.until("トークの終わり", |h| h.wiring.talk_ends >= count);
        assert_eq!(self.harness().wiring.talk_ends, count, "トークの終わりの数");
    }

    /// 外からの台本を今の時刻に流す（再生が始まるのは次の刻み）。起動の手順の途中なら、済むまで送り直す。
    #[track_caller]
    fn send_script(&self, script: &str) {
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
    fn line(&self) -> (String, Vec<TimePoint>) {
        line_of(self.harness())
    }

    /// scope 0 の、今の時刻までに現れた字の数。
    fn revealed(&self) -> usize {
        self.harness()
            .runtime
            .borrow()
            .state()
            .visible_glyphs(&ActorKey::from("0"), at_ms(self.now()))
    }

    fn balloon_shown(&self) -> Option<bool> {
        self.harness()
            .wiring
            .presenter
            .target_visible(balloon_target(0))
    }

    /// 台本の `\![set,zorder]` で載った組（窓を `s0`・`b0` の形で書く）。
    fn script_zorder(&self) -> Vec<Vec<String>> {
        script_zorder_of(self.harness())
    }

    fn shutdown(self) {
        self.harness
            .expect("フレームの外では足場が在る")
            .shutdown_bounded();
    }
}

fn line_of(h: &SpineHarness) -> (String, Vec<TimePoint>) {
    let runtime = h.runtime.borrow();
    let Some(state) = runtime.state().actor_state(&ActorKey::from("0")) else {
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

fn script_zorder_of(h: &SpineHarness) -> Vec<Vec<String>> {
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

fn char_position(h: &SpineHarness, scope: usize) -> Point {
    let window = h
        .world
        .first_seat_windows()
        .char_window(scope)
        .expect("キャラ窓");
    h.world
        .get::<WindowPos>(window)
        .and_then(|pos| pos.position)
        .expect("位置が在る")
}

fn shown_surface(h: &SpineHarness, scope: u32) -> Option<u32> {
    h.wiring.presenter.current_surface_id(shell_target(scope))
}

/// 台詞の後に、ぱすたが窓の位置と重なりを直す台本を流すと、その指令が全部実行され、台詞は、その台本の
/// 終わりから台詞の指定した待ち時間の直前まで出ていて、ちょうどで隠れる。
///
/// 台詞は、常に手前をオンにし、別の順の重なりの組を載せておく。重なりを戻す指令が抜けると、同じ窓を
/// 押さえる 2 つ目の組は断られるので、組が入れ替わった事が 2 つの指令の証拠になる。emo2 では相方の面 10 は
/// 別名で 2110 か 2210 を指し、キャラ窓は画面の下にそろうので、移動は横の位置だけに現れる。
#[test]
fn pasta_restack_script_runs_every_command_and_keeps_the_line_until_its_timeout() {
    const WAIT_MS: i64 = 3_000;
    const EVENT: &str = "OnPastaShellScale";
    let mut rig = ScriptRig::boot(|shiori| shiori.get(EVENT, Ok(None)));
    rig.send_script(concat!(
        r"\0\s[0]\1\s[2100]\0\![set,balloontimeout,3000]\![set,windowstate,stayontop]",
        r"\![set,zorder,s1,b1,s0]あいうえお\e",
    ));
    assert_ne!(ms(WAIT_MS as u32), configured_timeout(), "前提");
    rig.until("台詞と、台詞の指令", |h| {
        line_of(h).0 == "あいうえお"
            && shown_surface(h, 0) == Some(0)
            && shown_surface(h, 1) == Some(2100)
            && on(window_state(&h.wiring))
            && script_zorder_of(h).len() == 1
    });
    let first_order = rig.script_zorder();
    assert_ne!(
        char_position(rig.harness(), 1).x,
        char_position(rig.harness(), 0).x,
        "前提: 2 人の窓は別の所に在る"
    );
    rig.until_talk_ends(1, START_MS + 1_000);
    let line = rig.line();
    assert_eq!((rig.revealed(), rig.balloon_shown()), (5, Some(true)));

    // 台詞の待ち時間の半ばに流す（台詞の終わりから数え続けると、下の「直前」より前に隠れる）。
    let restack_ms = START_MS + 2_500;
    rig.step_at(restack_ms);
    rig.send_script(concat!(
        r"\C\1\s[10]\![move,--X=0,--Y=0,--time=0,--base=0,--base-offset=left.top,",
        r"--move-offset=left.top,--option=ignore-sticky-window]\0\![reset,zorder]",
        r"\![set,zorder,s0,b0,s1]\![set,windowstate,!stayontop]",
        r"\![get,property,OnPastaShellScale,currentghost.scope(0).scaling,",
        r"currentghost.scope(0).currentmonitor.dpi]\e",
    ));
    rig.until_talk_ends(2, restack_ms);
    rig.until("重ね直しの指令", |h| {
        matches!(shown_surface(h, 1), Some(2110 | 2210))
            && char_position(h, 1).x == char_position(h, 0).x
            && script_zorder_of(h) != first_order
            && !on(window_state(&h.wiring))
            && h.shiori_handle.non_status_calls().iter().any(
                |c| matches!(c, RecordedCall::Get { id, references } if id == EVENT && references.len() == 2),
            )
    });
    let order = rig.script_zorder();
    assert_eq!(order.len(), 1, "{order:?}");
    assert_eq!(
        order[0].iter().filter(|w| *w != "b1").collect::<Vec<_>>(),
        ["s0", "b0", "s1"],
        "書いた順（`b1` は書かれていないので補われる）"
    );

    for at in [restack_ms, restack_ms + WAIT_MS - 1] {
        rig.step_at(at);
        assert_eq!(rig.balloon_shown(), Some(true), "{at}");
        assert_eq!((rig.line(), rig.revealed()), (line.clone(), 5), "{at}");
    }
    rig.step_at(restack_ms + WAIT_MS);
    assert_eq!(rig.balloon_shown(), Some(false), "ちょうどで隠れる");

    rig.shutdown();
}

/// 台詞の 5 字目まで現れた所で `\CXX` を流すと、現れた 5 字と `XX` だけが残る。前の字は時刻が変わらず、
/// 残りの字は、元の台詞が終わる時刻を過ぎても出てこない。
#[test]
fn append_during_a_line_keeps_only_the_revealed_glyphs_and_the_added_ones() {
    let mut rig = ScriptRig::boot(|shiori| shiori);
    rig.send_script(r"\0\s[0]ABCDEFGHIJ\e");
    rig.until("台詞の字", |h| line_of(h).0 == "ABCDEFGHIJ");
    let (_, before) = rig.line();
    assert_eq!(
        before[9] - before[4],
        delta_ms(250),
        "前提: 字の間隔は 50 ms"
    );

    let cut_ms = START_MS + (before[4] - at_ms(START_MS)).as_ticks() / 10_000 + 20;
    rig.step_at(cut_ms);
    assert_eq!((rig.revealed(), rig.balloon_shown()), (5, Some(true)));
    assert_eq!(rig.harness().wiring.talk_ends, 0, "前提: 台詞は再生の途中");

    rig.send_script(r"\CXX\e");
    rig.until("足した字", |h| line_of(h).0.ends_with("XX"));
    let (text, times) = rig.line();
    assert_eq!(text, "ABCDEXX");
    assert_eq!(times[..5], before[..5], "現れた字は現れ直さない");
    assert!(
        times[5] >= at_ms(cut_ms) && times[6] - times[5] == delta_ms(50),
        "足した字は追記の始まりから 1 字ずつ: {times:?}"
    );
    assert_eq!(rig.balloon_shown(), Some(true), "追記の始まりで隠れない");

    rig.until_talk_ends(2, cut_ms + 1_000);
    assert_eq!(rig.line(), (text, times));
    assert_eq!((rig.revealed(), rig.balloon_shown()), (7, Some(true)));

    rig.shutdown();
}
