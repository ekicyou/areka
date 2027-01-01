//! 時間つきの窓の指令を、台本から窓と移動の終わりの知らせまで通す檻（偽の SHIORI・注入した時刻）。

use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::SeatWindowsForTest as _;
use areka_runtime::frame::run_timed_window_phase;
use areka_runtime::spine::hold_support::HoldAt;
use dola::TimePoint;
use dola::time::testing::{at_ms, delta_ms};
use wintf::ecs::FrameTime;

use super::*;

const SEAT: GhostSeatId = GhostSeatId::FIRST;

/// dispatcher の刻みをこの時刻に据えたまま待つ。会話の起点は会話が始まった後の最初の刻みの時刻なので、
/// 合図の発火時刻もこの値になる。
const BASE_MS: i64 = 5;

fn backend(on_boot: &str) -> ScriptedShioriBackendBuilder {
    ScriptedShioriBackend::builder()
        .notify("OnInitialize", Ok(()))
        .get("OnFirstBoot", Ok(None))
        .get("OnBoot", Ok(Some(on_boot.to_string())))
        .notify("basewareversion", Ok(()))
        .notify("OnClose", Ok(()))
        .unload(Ok(ExitKind::Clean))
}

fn boot(builder: ScriptedShioriBackendBuilder) -> SpineHarness {
    let (backend, handle) = builder.build();
    let mut harness = SpineHarness::boot_scoped_lane_with(
        Box::new(move || Ok(Box::new(backend) as Box<dyn ShioriBackend>)),
        handle,
        LoopDriver::Inert,
        None,
        2,
        true,
        SeatChoices {
            seat_with_kanade: true,
            ..SeatChoices::default()
        },
    );
    let gw = harness
        .world
        .get_first_seat_windows()
        .expect("spine World には GhostWindows が挿入済み")
        .clone();
    give_fake_handles(&mut harness.world, &gw);
    harness
}

fn tick(harness: &SpineHarness, now: TimePoint) {
    harness
        .ghost
        .dispatcher()
        .send(DispatcherMsg::Tick { now })
        .expect("dispatcher は生きている");
}

/// 相 15（位置の指令の取り出し）と相 15b（時間つきの窓の相）を `now` のフレームで 1 回ずつ回す。
fn frame(harness: &mut SpineHarness, now: TimePoint) {
    run_move_drain_with(&harness.wiring, &all_shown, SEAT, &mut harness.world);
    harness.world.insert_resource(FrameTime(now));
    run_timed_window_phase(&mut harness.wiring, SEAT, &mut harness.world);
}

fn char_pos(harness: &SpineHarness, scope: usize) -> Point {
    let window = harness
        .world
        .first_seat_windows()
        .char_window(scope)
        .expect("char 窓");
    harness
        .world
        .get::<WindowPos>(window)
        .and_then(|p| p.position)
        .expect("位置がある")
}

/// `now` までに届いた scope0 の字の出る時刻。
fn glyph_times(harness: &mut SpineHarness, now: TimePoint) -> Vec<TimePoint> {
    harness.pump_text();
    harness.advance_text(now);
    harness
        .runtime
        .borrow()
        .state()
        .actor_state(&ActorKey::from("0"))
        .map(|s| s.reveal().times().to_vec())
        .unwrap_or_default()
}

fn last_call(harness: &SpineHarness) -> RecordedCall {
    harness
        .shiori_handle
        .non_status_calls()
        .last()
        .cloned()
        .expect("呼び出しがある")
}

fn references(id: &str, x: i32, y: i32, elapsed_ms: u32) -> Vec<String> {
    [id, "0", "complete"]
        .map(String::from)
        .into_iter()
        .chain([x, y, 0, 0].map(|v| v.to_string()))
        .chain([elapsed_ms.to_string()])
        .collect()
}

/// 待つ `\![move]` に `--event=` を書くと、窓は途中の位置を通って行き先へ着き、NOTIFY が送られ、
/// 続きの字は知らせの処理が済んでから出る。
#[test]
fn a_waiting_move_with_an_event_lets_the_rest_follow_the_notice() {
    let mut harness = boot(
        backend(r"\0\![move,--X=200,--base=global,--time=1000,--event=OnDone]あ\e")
            .hold_at(HoldAt::Notify("OnDone")),
    );
    let start = char_pos(&harness, 0);
    let shiori = harness.shiori_handle.clone();
    let calls = || shiori.call_count();

    wait_until_paced(
        "時間つきの移動の途中",
        Progress::Count(&calls),
        || {
            tick(&harness, at_ms(BASE_MS));
            frame(&mut harness, at_ms(BASE_MS + 500));
            char_pos(&harness, 0) != start
        },
    )
    .unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(
        char_pos(&harness, 0),
        Point {
            x: start.x + (200 - start.x) / 2,
            y: start.y
        },
        "発火時刻から 500ms で半分"
    );

    frame(&mut harness, at_ms(BASE_MS + 1000));
    assert_eq!(char_pos(&harness, 0), Point { x: 200, y: start.y });
    wait_until("OnDone の NOTIFY", Progress::Unknown, || shiori.holding())
        .unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(
        last_call(&harness),
        RecordedCall::Notify {
            id: "OnDone".into(),
            references: references("OnDone", 200, start.y, 1000),
        }
    );

    // 区切りの台本の時刻を越えて刻んでも、知らせの処理の間は続きの字が出ない。
    let late = at_ms(BASE_MS + 3000);
    for ms in (BASE_MS + 1000..=BASE_MS + 3000).step_by(100) {
        tick(&harness, at_ms(ms));
    }
    settle_bounded(|| {
        assert_eq!(
            glyph_times(&mut harness, late),
            vec![],
            "知らせの処理の前に字が出た"
        );
        0
    });

    // kanade は処理が済んだ時の時計（`dola::now`）で区切りを解くので、続きもその時計の時刻に来る。
    let notice_done_after = dola::now();
    shiori.release();
    let mut times = Vec::new();
    wait_until_paced(
        "知らせの後の続きの字",
        Progress::Count(&calls),
        || {
            let now = dola::now();
            tick(&harness, now);
            times = glyph_times(&mut harness, now);
            !times.is_empty()
        },
    )
    .unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(times.len(), 1);
    assert!(
        times[0] >= notice_done_after,
        "続きの字は知らせの処理の後: {:?} < {notice_done_after:?}",
        times[0]
    );

    harness.shutdown_bounded();
}

/// `\![moveasync]` の `--event=` は着いた時に GET で送られ、応答の台本が再生される。
#[test]
fn an_async_move_event_plays_the_get_response() {
    let mut harness = boot(
        backend(r"\0\![moveasync,--X=200,--base=global,--time=300,--event=OnMoved]\e").get(
            "OnMoved",
            Ok(Some(r"\0\![move,--X=10,--Y=20,--base=global]\e".into())),
        ),
    );
    let start = char_pos(&harness, 0);
    let shiori = harness.shiori_handle.clone();
    let calls = || shiori.call_count();

    wait_until_paced(
        "非同期の移動の着き",
        Progress::Count(&calls),
        || {
            tick(&harness, at_ms(BASE_MS));
            frame(&mut harness, at_ms(BASE_MS + 300));
            char_pos(&harness, 0) != start
        },
    )
    .unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(char_pos(&harness, 0), Point { x: 200, y: start.y });

    wait_until_paced("応答の台本の移動", Progress::Count(&calls), || {
        tick(&harness, at_ms(BASE_MS));
        frame(&mut harness, at_ms(BASE_MS + 300));
        char_pos(&harness, 0) == Point { x: 10, y: 20 }
    })
    .unwrap_or_else(|failure| panic!("{failure}"));
    assert!(
        shiori.non_status_calls().contains(&RecordedCall::Get {
            id: "OnMoved".into(),
            references: references("OnMoved", 200, start.y, 300),
        }),
        "{:?}",
        shiori.non_status_calls()
    );

    harness.shutdown_bounded();
}

/// `--wait` つきの時間つきの `\![set,alpha]`・`\![set,scaling]` の後ろの字は、その長さだけ後に出る。
#[test]
fn waiting_looks_delay_the_next_text_by_their_length() {
    let mut harness = boot(backend(
        r"\0あ\![set,alpha,50,--time=700,--wait]い\![set,scaling,150,--time=400,--wait]う\![set,alpha,100]え\e",
    ));
    let shiori = harness.shiori_handle.clone();
    let calls = || shiori.call_count();
    let mut now = BASE_MS;
    let mut times = Vec::new();

    wait_until_paced("4 つの字", Progress::Count(&calls), || {
        tick(&harness, at_ms(now));
        frame(&mut harness, at_ms(now));
        times = glyph_times(&mut harness, at_ms(now));
        now += 10;
        times.len() == 4
    })
    .unwrap_or_else(|failure| panic!("{failure}"));

    let gap = |i: usize| times[i + 1] - times[i];
    assert_eq!(gap(0) - gap(2), delta_ms(700), "{times:?}");
    assert_eq!(gap(1) - gap(2), delta_ms(400), "{times:?}");

    harness.shutdown_bounded();
}
