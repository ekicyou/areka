//! パラレルの流れと席（ゴーストを降ろす時・交代モードで隠れている間）を、台本から表示の状態まで通す檻。

use std::sync::atomic::AtomicBool;

use areka_ghost::Admission;
use areka_kanade::KanadeMsg;
use areka_kanade::host_post::{HostPost, PostOptions};
use areka_kanade::talk::{StartTalk, TalkId};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::{SeatWindowsForTest as _, seat_windows};
use areka_placement::spawn::GhostWindowMarker;
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_session::ghost_seats_pair_wiring_test_support::put_fake_wiring_for_test;
use areka_session::ghost_swap;
use bevy_ecs::prelude::With;
use wintf::ecs::{WindowHidden, WindowPos};

use super::append_script_test_support::{START_MS, ScriptRig, events_of};
use super::parallel_script_tests::Stage;
use super::parallel_window_tests::{char_x, look_moves, shiori_of_moves};
use super::*;

const SEAT: GhostSeatId = GhostSeatId::FIRST;

const FAREWELL: &str = r"\0ABCDEFGHIJKLMNOPQRSTUVWXYZ\-";

/// `Tag` つきの 1 本: 終了の挨拶の途中（2000）で 2101 へ替え、その 5000 ミリ秒後に 2102 へ替える。
const TAGGED: &str = r"\![parallel]\s[2100]\_w[1000]\s[2101]\_w[5000]\s[2102]";
/// 時間つきの移動の終わりを待つ 1 本。
const WAITING: &str =
    r"\![parallel]\![move,--X=200,--base=global,--time=4000,--event=OnDone]\s[1000]";
/// スコープ 1 の面がまだ来ていないので、並べ直しが預かられる 1 本。
const HELD: &str = r"\![parallel]\![execute,resetwindowpos]\_w[9000]\s[1000]";

/// 流れを走らせたまま終了の挨拶を最後まで流し、SHIORI を降ろし終えた所まで進める。挨拶の間も流れは進む。
fn play_until_unloaded(flows: &[&str], shown_tx: mpsc::Sender<(String, u32)>) -> Stage {
    let choices = SeatChoices {
        scope_naming: true,
        shown_tx: Some(shown_tx),
        ..SeatChoices::default()
    };
    let rig = ScriptRig::boot_with_choices(choices, |shiori| {
        shiori_of_moves(shiori)
            .get("OnHostComplete", Ok(None))
            .get("OnCloseAll", Ok(None))
            .get("OnClose", Ok(Some(FAREWELL.to_owned())))
    });
    let mut stage = Stage::reading(rig, look_moves);
    let kanade = stage.rig.harness().ghost.kanade().clone();
    let post = HostPost::Send {
        script: TAGGED.to_owned(),
        options: PostOptions::default(),
        tag: Some("t7".to_owned()),
    };
    kanade
        .send(KanadeMsg::HostPost(post))
        .expect("kanade に届く");
    stage.expect(START_MS, "2100@2238 -@1049 ");
    for flow in flows {
        stage.send(START_MS, flow);
        stage.settle();
    }
    kanade
        .send(KanadeMsg::CloseRequest {
            reason: CloseReason::UserAll { scope: 0 },
        })
        .expect("kanade に届く");
    stage.expect(START_MS, "2100@2238 -@1049 A");
    stage.expect(1_999, "2100@1729 -@1049 ABCDEFGHIJKLMNOPQRST");
    stage.expect(2_000, "2101@1729 -@1049 ABCDEFGHIJKLMNOPQRSTU");
    stage.expect(3_000, "2101@1219 -@1049 ABCDEFGHIJKLMNOPQRSTUVWXYZ");
    stage.rig.until("降ろす往復", |h| {
        h.shiori_handle
            .non_status_calls()
            .contains(&RecordedCall::Unload)
    });
    let get = |id: &str, references: &[&str]| RecordedCall::Get {
        id: id.to_owned(),
        references: references.iter().map(|&r| r.to_owned()).collect(),
    };
    assert_eq!(
        events_of(stage.rig.harness()),
        [
            get("OnHostComplete", &["SEND", "interrupted"]),
            get("OnCloseAll", &["user", "0", "0"]),
            get("OnClose", &["user", "0", "0"]),
            RecordedCall::Unload,
        ]
    );
    stage
}

/// 実行系を降ろすときと同じ伝言で配送を止め、止まるまで待つ。
fn stop_dispatcher(rig: &ScriptRig) {
    let dispatcher = rig.harness().ghost.dispatcher();
    dispatcher
        .send(DispatcherMsg::Close)
        .expect("配送は生きている");
    let now = dola::time::testing::at_ms(100_000);
    wait_until("配送の停止", Progress::Unknown, || {
        dispatcher.send(DispatcherMsg::Tick { now }).is_err()
    })
    .unwrap_or_else(|failure| panic!("{failure}"));
}

/// 降ろすと、待ちの途中の流れも、移動の終わりを待つ流れも止まり、残りのサーフェスは出ない。もう始まっていた移動は
/// 終わりまで動く。
#[test]
fn unloading_stops_the_flows_and_drops_the_rest() {
    let (shown_tx, shown_rx) = mpsc::channel();
    let mut stage = play_until_unloaded(&[WAITING], shown_tx);
    let shown = |id| ("0".to_owned(), id);
    assert_eq!(
        shown_rx.try_iter().collect::<Vec<_>>(),
        [shown(2100), shown(2101)]
    );
    stop_dispatcher(&stage.rig);

    for (at, x) in [(4_000, 710), (5_000, 200), (7_000, 200), (100_000, 200)] {
        stage.rig.frame_at(at);
        assert_eq!(
            look_moves(stage.rig.harness(), at),
            format!("2101@{x} -@1049 ABCDEFGHIJKLMNOPQRSTUVWXYZ")
        );
    }
    assert_eq!(shown_rx.try_iter().collect::<Vec<_>>(), []);
    stage.rig.shutdown();
}

/// 終了で窓を閉じた後は、流れが残した預かり（並べ直し）も移動も当たらず、警告も出ない。
#[test]
fn nothing_held_by_a_flow_is_applied_after_the_windows_are_closed() {
    let (shown_tx, shown_rx) = mpsc::channel();
    let mut played = None;
    let logs = capture_logs(|| {
        played = Some(play_until_unloaded(&[WAITING, HELD], shown_tx));
    });
    let mut stage = played.expect("降ろし終えた");
    let held = logs
        .iter()
        .filter(|line| line.contains("reset_window_pos_held"));
    assert_eq!(held.count(), 1, "前提: 並べ直しは預かられた");
    let world = &mut stage.rig.harness_mut().world;
    assert!(areka_session::ghost_quit::run_ghost_quit_phase(world));
    let _ = shown_rx.try_iter().count();

    let logs = capture_logs(|| {
        stage.rig.frame_at(3_000);
        stop_dispatcher(&stage.rig);
        for at in [3_000, 5_000, 7_000, 100_000] {
            stage.rig.frame_at(at);
        }
    });
    let alarms: Vec<_> = logs
        .iter()
        .filter(|line| line.contains("level=WARN") || line.contains("level=ERROR"))
        .collect();
    assert_eq!(alarms, Vec::<&String>::new());
    assert_eq!(shown_rx.try_iter().collect::<Vec<_>>(), []);
    let world = &mut stage.rig.harness_mut().world;
    let mut windows = world.query_filtered::<Entity, With<GhostWindowMarker>>();
    assert_eq!(windows.iter(world).count(), 0);
    stage.rig.shutdown();
}

/// 隠れている間の開始を持つ門（交代モードの門の代わり）。持った番号を覚える。
struct SwapGate {
    hidden: Arc<AtomicBool>,
    held: mpsc::Sender<TalkId>,
}

impl TalkGate for SwapGate {
    fn admit(&self, start: &StartTalk) -> Admission {
        if !self.hidden.load(Ordering::SeqCst) {
            return Admission::Pass;
        }
        self.held.send(start.talk_id).expect("テストが受ける");
        Admission::Hold
    }

    fn ended(&self, _talk_id: TalkId) {}
}

/// 3 つのスコープのサーフェスと、スコープ 0 の窓の x と字と、席の窓のうち隠れている数。
fn look_hidden(h: &SpineHarness, at: i64) -> String {
    let surfaces = [0, 1, 2].map(|scope| {
        let surface = h.wiring.presenter.current_surface_id(shell_target(scope));
        surface.map_or("-".to_owned(), |id| id.to_string())
    });
    let windows = h.world.first_seat_windows();
    let all: Vec<_> = windows
        .scopes()
        .flat_map(|scope| [windows.char_window(scope), windows.balloon_window(scope)])
        .map(|window| window.expect("窓"))
        .collect();
    let hidden = all
        .iter()
        .filter(|&&window| h.world.entity(window).contains::<WindowHidden>())
        .count();
    let moves = look_moves(h, at);
    let text = moves.rsplit(' ').next().expect("空でない");
    format!(
        "{} {} {text} hidden:{hidden}/{}",
        surfaces.join(","),
        char_x(h, 0),
        all.len()
    )
}

/// 席の窓のスコープ・位置・大きさ・隠れているか。
fn look_seat(world: &World, seat: GhostSeatId) -> String {
    let windows = seat_windows(world, seat).expect("窓");
    let scope = |scope| {
        let places = [windows.char_window(scope), windows.balloon_window(scope)].map(|window| {
            let window = world.entity(window.expect("窓"));
            let place = window.get::<WindowPos>().map(|p| (p.position, p.size));
            (place, window.contains::<WindowHidden>())
        });
        format!("{scope}: {places:?}")
    };
    windows.scopes().map(scope).collect::<Vec<_>>().join(" / ")
}

/// 交代モードで隠れている席でも、流れは待たされずに当たる（面を替え、まだ出ていない窓を足し、窓を動かす）。
/// 足した窓も含めて、どのフレームでも全部の窓が隠れたまま。待っている主のトークは捨てられない。席が戻ると、流れが
/// 残した状態で全部の窓が出る。ほかの席の窓と kanade には何も届かない。
#[test]
fn a_flow_of_a_hidden_seat_applies_while_every_window_stays_hidden() {
    let hidden = Arc::new(AtomicBool::new(false));
    let (held, held_rx) = mpsc::channel();
    let choices = SeatChoices {
        scope_naming: true,
        gate: Some(Box::new(SwapGate {
            hidden: Arc::clone(&hidden),
            held,
        })),
        ..SeatChoices::default()
    };
    let mut stage = Stage::reading(
        ScriptRig::boot_with_choices(choices, |shiori| shiori),
        look_hidden,
    );
    stage.send(START_MS, r"\![parallel]\s[2100]");
    stage.expect(START_MS, "2100,-,- 2238  hidden:0/4");

    let world = &mut stage.rig.harness_mut().world;
    let (kanade, other_kanade) = mpsc::channel();
    let (_notices_tx, notices) = mpsc::channel();
    let shown_seat = add_seat_for_test(
        world,
        SeatFixture {
            name: "displayed".to_owned(),
            sakura_name: "displayed".to_owned(),
            ghost_dir: Default::default(),
            kanade,
            notices,
            scopes: vec![0],
        },
    );
    let _ends = put_fake_wiring_for_test(world, shown_seat);
    // 偽の取っ手が無いと、窓への書き込みがどれも断られ、届いても見えない。
    let shown_windows = seat_windows(world, shown_seat).expect("窓").clone();
    give_fake_handles(world, &shown_windows);
    ghost_swap::install(world);
    ghost_swap::enter_for_test(world, shown_seat);
    ghost_swap::toggle(world, shown_seat);
    assert!(ghost_swap::toggle(world, shown_seat), "交代モードに入る");
    hidden.store(true, Ordering::SeqCst);
    stage.seen.clear();

    stage.send(1_100, r"\0\s[2102]ABC\e");
    stage.expect(1_100, "2100,-,- 2238  hidden:4/4");
    let waiting = held_rx.try_recv().expect("主のトークは門で待つ");
    let other = look_seat(&stage.rig.harness().world, shown_seat);
    let _ = other_kanade.try_iter().count();
    stage.send(
        1_200,
        r"\![parallel]\s[2101]\![move,--X=200,--base=global]\_w[100]\p[2]\s[2100]\_w[100]\p[1]\s[2100]",
    );
    stage.expect(1_200, "2101,-,- 200  hidden:4/4");
    stage.expect(1_300, "2101,-,2100 200  hidden:6/6");
    stage.expect(1_400, "2101,2100,2100 200  hidden:6/6");
    stage.assert_always("窓が隠れたまま", |state| {
        state.ends_with("hidden:4/4") || state.ends_with("hidden:6/6")
    });
    assert_eq!(look_seat(&stage.rig.harness().world, shown_seat), other);
    assert_eq!(other_kanade.try_iter().count(), 0);

    hidden.store(false, Ordering::SeqCst);
    let world = &mut stage.rig.harness_mut().world;
    ghost_swap::toggle(world, SEAT);
    stage.expect(1_500, "2101,2100,2100 200  hidden:0/6");
    stage
        .rig
        .harness()
        .ghost
        .dispatcher()
        .send(DispatcherMsg::ReleaseHeld { talk_id: waiting })
        .expect("配送は生きている");
    stage.expect(1_600, "2102,2100,2100 200 A hidden:0/6");
    stage.rig.shutdown();
}
