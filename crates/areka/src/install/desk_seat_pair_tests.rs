use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

use areka_actor::{ReplyReceiver, reply_channel};
use areka_kanade::{KanadeMsg, KanadeNotice, RaiseOutcome};
use areka_placement::seat::{GhostSeatId, forget_seat};
use areka_placement::seat_windows::seat_windows;
use bevy_ecs::world::World;
use log_capture_kit::{capture, events_named};
use temp_path_kit::TempPath;
use wintf::ecs::world::WakingSender;

use super::*;
use crate::file_drop::{ON_FILE_DROP2, on_ghost_files_dropped};
use areka_interface::reload_in_flight::ReloadInFlight;
use areka_interface::switch_in_flight::SwitchInFlight;
use areka_placement::seat::take_from_seat_map;
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_session::ghost_session::GhostSession;
use areka_session::ghost_session::ghost_seats::store_session_for_test;
use areka_session::reload::test_support::{plant_ghost_switch, plant_reload};

struct Seat {
    id: GhostSeatId,
    kanade: Receiver<KanadeMsg>,
    _notices: Sender<KanadeNotice>,
}

fn seat(world: &mut World, name: &str) -> Seat {
    let (kanade, kanade_rx) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: name.to_string(),
            sakura_name: String::new(),
            ghost_dir: PathBuf::from(format!("ghost/{name}")),
            kanade,
            notices,
            scopes: vec![0],
        },
    );
    Seat {
        id,
        kanade: kanade_rx,
        _notices: notice_tx,
    }
}

fn event_ids(kanade: &Receiver<KanadeMsg>) -> Vec<String> {
    kanade
        .try_iter()
        .filter_map(|msg| match msg {
            KanadeMsg::RaiseEvent { id, .. } => Some(id),
            _ => None,
        })
        .collect()
}

fn ask_raise(asks: &WakingSender<DeskAsk>) -> ReplyReceiver<RaiseOutcome> {
    let (reply, answer) = reply_channel();
    asks.send(DeskAsk::Raise {
        id: "OnInstallComplete",
        references: Vec::new(),
        resend: false,
        reply,
    })
    .expect("窓口の頼みの受信端は生きている");
    answer
}

#[test]
fn a_drop_on_b_reaches_only_b_and_a_result_for_a_gone_seat_is_logged_and_dropped() {
    let dir = TempPath::new("install-seat-pair");
    let png = dir.path().join("a.png");
    std::fs::write(&png, b"png").expect("ファイルを置ける");
    let nar = dir.path().join("ghost.nar");
    sample_ghost_kit::NarBuilder::new()
        .file(
            "install.txt",
            b"charset,UTF-8\r\ntype,ghost\r\ndirectory,x\r\n",
        )
        .done()
        .write_to(&nar)
        .expect("書庫を置ける");
    let mut world = desk_world();
    let (worker, orders) = mpsc::channel();
    let asks = with_desk(&mut world, |desk| {
        desk.worker = Some(worker);
        desk.asks_tx.clone()
    })
    .expect("窓口は据えてある");
    let a = seat(&mut world, "a");
    let b = seat(&mut world, "b");
    let b_window = seat_windows(&world, b.id)
        .and_then(|windows| windows.char_window(0))
        .expect("B のスコープ 0 のキャラ窓");

    on_ghost_files_dropped(&mut world, b_window, vec![png, nar]);
    assert_eq!(
        (event_ids(&a.kanade), event_ids(&b.kanade)),
        (Vec::<String>::new(), vec![ON_FILE_DROP2.to_owned()]),
        "B の窓へのドロップのイベントは B にだけ届く"
    );
    drain(&mut world);
    let handed: Vec<_> = orders.try_iter().map(|order| order.seat).collect();
    assert_eq!(
        handed,
        vec![Some(b.id)],
        "インストールの注文は B の席を持つ"
    );

    let _answer = ask_raise(&asks);
    drain(&mut world);
    assert_eq!(
        (event_ids(&a.kanade), event_ids(&b.kanade)),
        (Vec::<String>::new(), vec!["OnInstallComplete".to_owned()]),
        "インストールの結果は注文の席 B にだけ届く"
    );

    forget_seat(&mut world, b.id);
    let answer = ask_raise(&asks);
    let ((), events) = capture(|| drain(&mut world));
    let gone = events_named(&events, "install_event_seat_gone");
    assert_eq!(gone.len(), 1, "降りた席への結果を記録する: {events:?}");
    assert_eq!(gone[0].field("seat"), Some(b.id.to_string().as_str()));
    assert_eq!(
        gone[0].field_str("ghost"),
        Some("b"),
        "注文の宛先のゴーストで辿れる"
    );
    assert!(
        event_ids(&a.kanade).is_empty() && event_ids(&b.kanade).is_empty(),
        "降りた席への結果はどこへも送らない"
    );
    assert!(answer.recv().is_err(), "捨てた結果の返事は閉じる");
    assert!(
        world.non_send::<InstallDesk>().held.is_none(),
        "捨てた結果は残らない"
    );
}

#[test]
fn a_url_install_asked_by_b_becomes_an_order_on_b() {
    const URL: &str = "https://example.com/files/b.nar";
    static ONLINE: areka_kanade::online::OnlineCounter = areka_kanade::online::OnlineCounter::new();
    let dir = TempPath::new("install-seat-pair-url");
    let mut world = desk_world();
    set_fetch_tools_for_test(
        &mut world,
        FetchTools {
            dir: dir.child("download"),
            make: crate::install::fetch_url_test_support::FakeFetch::new()
                .serve(URL, b"b")
                .maker(),
            online: &ONLINE,
        },
    );
    with_desk(&mut world, |desk| desk.busy = true);
    let _a = seat(&mut world, "a");
    let b = seat(&mut world, "b");

    let (b_script, _) = crate::seat_cues::test_support::put_fake_cues_for_test(&mut world, b.id);
    b_script
        .send(RawInstallRequest::Url(URL.to_owned()))
        .expect("B の席の受け端は生きている");
    areka_runtime::spine::wait_until(
        "取得した書庫が依頼になる",
        areka_runtime::spine::Progress::Unknown,
        || {
            drain(&mut world);
            !crate::install::queued_orders(&world).is_empty()
        },
    )
    .expect("依頼が積まれる");

    let seats: Vec<_> = crate::install::queued_orders(&world)
        .iter()
        .map(|order| order.seat)
        .collect();
    assert_eq!(seats, vec![Some(b.id)], "取得した書庫の注文は B の席を持つ");
}

/// 注文の席に、実行部の無いゴーストが居る窓口。
fn desk_with_a_ghost_without_shiori() -> (World, GhostSeatId, ReplyReceiver<RaiseOutcome>) {
    let mut world = desk_world();
    let (_orders, asks) = fake_worker_for_test(&mut world);
    let a = seat(&mut world, "a");
    store_session_for_test(
        &mut world,
        a.id,
        GhostSession::for_test(None, "ghost/a".into()),
    );
    let answer = ask_raise(&asks);
    (world, a.id, answer)
}

/// 送る相手が現れないイベントは捨てて返事を閉じる（背景のスレッドが待ち続けない）。
#[test]
fn an_event_for_a_ghost_without_shiori_is_dropped_with_one_warning() {
    let (mut world, seat, answer) = desk_with_a_ghost_without_shiori();
    let ((), events) = capture(|| drain(&mut world));
    assert!(answer.try_recv().is_err(), "返事は閉じる");
    assert!(world.non_send::<InstallDesk>().held.is_none());
    let warned = events_named(&events, "install_event_no_kanade");
    assert_eq!(warned.len(), 1, "{events:?}");
    assert_eq!(warned[0].level, tracing::Level::WARN);
    assert_eq!(warned[0].field("seat"), Some(seat.to_string().as_str()));
    assert!(warned[0].field("id").unwrap().contains("OnInstallComplete"));
}

/// 切り替えか読み直しの途中は待ち、終わって実行部が在れば送る。
#[test]
fn an_event_waits_while_the_ghost_is_switching_or_reloading() {
    type Plant = fn(&mut World);
    type Lift = fn(&mut World, GhostSeatId);
    let passing: [(Plant, Lift); 2] = [
        (plant_ghost_switch, |world, seat| {
            take_from_seat_map::<SwitchInFlight>(world, seat).expect("途中の印");
        }),
        (plant_reload, |world, seat| {
            take_from_seat_map::<ReloadInFlight>(world, seat).expect("途中の印");
        }),
    ];
    for (plant, lift) in passing {
        let (mut world, seat, answer) = desk_with_a_ghost_without_shiori();
        plant(&mut world);
        drain(&mut world);
        drain(&mut world);
        assert!(matches!(answer.try_recv(), Ok(None)), "途中は待つ");

        let (kanade, sent) = mpsc::channel();
        let session = GhostSession::for_test(Some(kanade), "ghost/a".into());
        store_session_for_test(&mut world, seat, session);
        lift(&mut world, seat);
        drain(&mut world);
        assert_eq!(event_ids(&sent), ["OnInstallComplete"]);
    }
}
