//! UI 側の窓口の決定論テスト。
//!
//! 背景のスレッドは起こさない: 窓口の依頼の送出端を受信端に差し替え、頼みは窓口の頼みの送出端へ
//! 直接入れる。kanade の代わりは置き場の中身に持たせた送出端の受信端。取り出しの系は `drain` を
//! 直接呼ぶ（フレームは回さない）。どの受け取りも待たない（`try_recv`）。

use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_session::ghost_seats_test_support::seat_for_test;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use wintf::ecs::world::WakingSender;

use areka_actor::{ReplyReceiver, reply_channel};
use areka_ghost::BasewareRoot;
use areka_kanade::{CancelReason, KanadeMsg, KanadeNotice, RaiseOutcome, ShioriMethod};
use bevy_ecs::world::World;
use log_capture_kit::{CapturedEvent, capture, events_named, warns};
use temp_path_kit::TempPath;
use tracing::Level;

use super::overwrite_tests::write_archive;
use super::*;
use crate::install::procedure::InstalledRecord;
use crate::install::procedure::procedure_test_support::{ghost_nar, order_of, write_nar};
use crate::install::worker::OverwriteAnswer;
use crate::install::{InstallOrigin, SubmitVerdict, submit};
use areka_interface::switch_in_flight::{SwitchInFlight, SwitchStage};
use areka_runtime::layer_notice_drain::drain_layer_notices;
use areka_session::descript_file_test_support::write_descript;
use areka_session::exit_wait::begin_close;
use areka_session::ghost_session::GhostSession;
use areka_session::session_end::test_support::reservation;

// ---------------------------------------------------------------- 道具立て

/// 窓口を据えた World と、背景のスレッドの代わり（依頼の受信端）と、頼みの送出端。
struct Rig {
    world: World,
    orders: Receiver<InstallOrder>,
    asks: WakingSender<DeskAsk>,
}

impl Rig {
    fn new() -> Self {
        let mut world = desk_world();
        let (worker, orders) = mpsc::channel();
        let asks = with_desk(&mut world, |desk| {
            desk.worker = Some(worker);
            desk.asks_tx.clone()
        })
        .expect("窓口は据えてある");
        Rig {
            world,
            orders,
            asks,
        }
    }

    /// 置き場に kanade への送出端だけを持つゴーストを据え、その受信端を返す。
    fn put_ghost(&mut self, dir: PathBuf) -> Receiver<KanadeMsg> {
        let (tx, rx) = mpsc::channel();
        seat_for_test(&mut self.world, GhostSession::for_test(Some(tx), dir));
        rx
    }

    /// イベントの頼みを 1 件入れ、答えの受信端を返す。
    fn ask_raise(&self, id: &'static str, resend: bool) -> ReplyReceiver<RaiseOutcome> {
        let (reply, answer) = reply_channel();
        self.asks
            .send(DeskAsk::Raise {
                id,
                references: vec!["r0".to_owned(), "r1".to_owned()],
                resend,
                reply,
            })
            .expect("窓口の頼みの受信端は生きている");
        answer
    }

    fn drain(&mut self) {
        drain(&mut self.world);
        is_busy(&self.world);
    }

    /// 忙しさの印と、起こすのを待たせる印（切替先のフォルダ・頼んだ席）。
    fn marks(&self) -> (bool, Option<(String, u32)>) {
        is_busy(&self.world);
        let hold = self.world.resource::<BootHold>().0.as_ref();
        (
            areka_interface::marks::is_busy(&self.world, BUSY_INSTALL),
            hold.map(|hold| (hold.folder.clone(), hold.seat.expect("頼んだ席").get())),
        )
    }

    fn submit_one(&mut self) {
        let order = order_of(&[Path::new("C:/a.nar")]);
        assert_eq!(submit(&mut self.world, order), SubmitVerdict::Queued);
    }

    /// 起動中のゴーストへの上書きの頼みを 1 件入れ、答えの受信端を返す。
    fn ask_overwrite(&self, archive: areka_nar::NarArchive) -> ReplyReceiver<OverwriteAnswer> {
        let (reply, answer) = reply_channel();
        self.asks
            .send(DeskAsk::Overwrite {
                archive,
                target_ghost: None,
                reply,
            })
            .expect("窓口の頼みの受信端は生きている");
        answer
    }
}

/// kanade の受信端に届いた汎用の通知の入口の送出（id と Reference と GET か）を取り出し、
/// 同梱の返信端へ `outcome` を返す。届いていなければ空。
fn raised(kanade: &Receiver<KanadeMsg>, outcome: RaiseOutcome) -> Vec<(String, Vec<String>)> {
    kanade
        .try_iter()
        .map(|msg| match msg {
            KanadeMsg::RaiseEvent {
                id,
                references,
                method,
                reply,
            } => {
                assert_eq!(
                    method,
                    ShioriMethod::Get,
                    "インストールのイベントは GET で送る"
                );
                let reply = reply.expect("返信端を同梱して送る");
                let _ = reply.send(outcome);
                (id, references)
            }
            _ => panic!("汎用の通知の入口の送出だけが届く"),
        })
        .collect()
}

/// 知らせを切替の道筋へ渡し、窓口が受けるまで回す。
fn on_notice(world: &mut World, seat: GhostSeatId, notice: KanadeNotice) {
    areka_session::ghost_switch::on_notice(world, seat, notice);
    drain_layer_notices(world);
}

// ---------------------------------------------------------------- 受付

/// 受けた依頼は待ち行列に並び、`info!(install_order_queued)` が出どころと本数つきで 1 件。
#[test]
fn submit_queues_and_logs_origin_and_count() {
    let mut rig = Rig::new();
    let two = InstallOrder {
        seat: None,
        archives: vec![PathBuf::from("C:/a.nar"), PathBuf::from("C:/b.nar")],
        origin: InstallOrigin::Script,
    };
    let (verdict, events) = capture(|| submit(&mut rig.world, two.clone()));
    assert_eq!(verdict, SubmitVerdict::Queued);
    assert_eq!(
        rig.world
            .non_send::<InstallDesk>()
            .queue
            .iter()
            .collect::<Vec<_>>(),
        vec![&two]
    );
    let queued = events_named(&events, "install_order_queued");
    assert_eq!(queued.len(), 1);
    assert_eq!(queued[0].level, Level::INFO);
    assert_eq!(queued[0].field("origin"), Some("Script"));
    assert_eq!(queued[0].field("count"), Some("2"));
}

/// 起動の依頼の出どころは、記録の `origin` 欄に `StartupArgs`・`InitialInstall` の綴りで載る。
#[test]
fn submit_logs_startup_origin_spellings() {
    for (origin, word) in [
        (InstallOrigin::StartupArgs, "StartupArgs"),
        (InstallOrigin::InitialInstall, "InitialInstall"),
    ] {
        let mut rig = Rig::new();
        let order = InstallOrder {
            seat: None,
            archives: vec![PathBuf::from("C:/a.nar")],
            origin,
        };
        let (_, events) = capture(|| submit(&mut rig.world, order));
        let queued = events_named(&events, "install_order_queued");
        assert_eq!(queued.len(), 1, "{events:?}");
        assert_eq!(queued[0].field("origin"), Some(word));
    }
}

/// 書庫 0 本・窓口なし・終了中は断って `warn!` を 1 件残し、待ち行列に積まない。
#[test]
fn submit_refuses_empty_no_desk_and_closing() {
    let mut rig = Rig::new();
    let (verdict, events) = capture(|| submit(&mut rig.world, order_of(&[])));
    assert_eq!(verdict, SubmitVerdict::Empty);
    assert_refused_once(&events, "Empty");

    let mut bare = World::new();
    let (verdict, events) = capture(|| submit(&mut bare, order_of(&[Path::new("C:/a.nar")])));
    assert_eq!(verdict, SubmitVerdict::NoDesk);
    assert_refused_once(&events, "NoDesk");

    let _ = begin_close(&mut rig.world);
    let (verdict, events) = capture(|| submit(&mut rig.world, order_of(&[Path::new("C:/a.nar")])));
    assert_eq!(verdict, SubmitVerdict::Closing);
    assert_refused_once(&events, "Closing");
    assert!(rig.world.non_send::<InstallDesk>().queue.is_empty());
    assert!(events_named(&events, "install_order_queued").is_empty());
}

fn assert_refused_once(events: &[CapturedEvent], verdict: &str) {
    assert_eq!(warns(events).len(), 1, "{events:?}");
    let refused = events_named(events, "install_order_refused");
    assert_eq!(refused.len(), 1, "{events:?}");
    assert_eq!(refused[0].field("verdict"), Some(verdict));
}

// ---------------------------------------------------------------- 待ち行列

/// 生の要求は取り出しで受付を通って依頼になり、手続きの最中に届いた 2 件は、前の依頼の
/// 終わりの知らせのたびに 1 件ずつ、届いた順に背景のスレッドへ渡る。
#[test]
fn orders_arriving_mid_procedure_reach_the_worker_in_order() {
    let mut rig = Rig::new();
    let raw = raw_sender(&rig.world);
    let send = |path: &str| {
        raw.send(RawInstallRequest::Path {
            path: PathBuf::from(path),
            origin: InstallOrigin::Script,
        })
        .expect("窓口の生の要求の受信端は生きている");
    };

    send("C:/1.nar");
    rig.drain();
    let first: Vec<InstallOrder> = rig.orders.try_iter().collect();
    assert_eq!(
        first,
        vec![InstallOrder {
            seat: None,
            archives: vec![PathBuf::from("C:/1.nar")],
            origin: InstallOrigin::Script,
        }]
    );

    send("C:/2.nar");
    send("C:/3.nar");
    rig.drain();
    rig.drain();
    assert_eq!(rig.orders.try_iter().count(), 0, "手続きの最中は渡さない");

    rig.asks.send(DeskAsk::OrderDone).unwrap();
    rig.drain();
    let second: Vec<Vec<PathBuf>> = rig.orders.try_iter().map(|o| o.archives).collect();
    assert_eq!(second, vec![vec![PathBuf::from("C:/2.nar")]]);

    rig.drain();
    assert_eq!(
        rig.orders.try_iter().count(),
        0,
        "終わりの知らせまで次は渡さない"
    );

    rig.asks.send(DeskAsk::OrderDone).unwrap();
    rig.drain();
    let third: Vec<Vec<PathBuf>> = rig.orders.try_iter().map(|o| o.archives).collect();
    assert_eq!(third, vec![vec![PathBuf::from("C:/3.nar")]]);
}

/// 窓口が無ければ、配る送出端は受信端の無い送出端（送ると失敗する）。
#[test]
fn raw_sender_without_desk_has_no_receiver() {
    let world = World::new();
    let raw = raw_sender(&world);
    assert!(
        raw.send(RawInstallRequest::Path {
            path: PathBuf::from("C:/a.nar"),
            origin: InstallOrigin::Menu,
        })
        .is_err()
    );
}

// ---------------------------------------------------------------- 送出の保留

/// 切替の予約が在る間は送らず、予約が下りた tick に送る。送り先は送る時点の置き場のゴースト
/// （予約の間に置き場が替わったら、替わった後のゴーストへ）。返事は kanade から直接届く。
#[test]
fn raise_waits_for_the_switch_and_goes_to_the_ghost_at_send_time() {
    let mut rig = Rig::new();
    let old_kanade = rig.put_ghost("ghost/A".into());
    rig.world
        .put_first_seat_map(reservation(SwitchStage::SendOff));

    let answer = rig.ask_raise("OnInstallBegin", false);
    rig.drain();
    rig.drain();
    assert!(
        raised(&old_kanade, RaiseOutcome::Script).is_empty(),
        "予約の間は送らない"
    );
    assert!(
        matches!(answer.try_recv(), Ok(None)),
        "頼みは手元に置く（返信端は生きている）"
    );

    let new_kanade = rig.put_ghost("ghost/B".into());
    rig.world.take_first_seat_map::<SwitchInFlight>();
    rig.drain();
    assert!(raised(&old_kanade, RaiseOutcome::Script).is_empty());
    assert_eq!(
        raised(&new_kanade, RaiseOutcome::Script),
        vec![(
            "OnInstallBegin".to_owned(),
            vec!["r0".to_owned(), "r1".to_owned()]
        )]
    );
    assert!(matches!(answer.try_recv(), Ok(Some(RaiseOutcome::Script))));

    rig.drain();
    assert!(
        raised(&new_kanade, RaiseOutcome::Script).is_empty(),
        "送るのは 1 回だけ"
    );
}

/// 置き場にゴーストが居ない間は送らず、居るようになった tick に送る。
#[test]
fn raise_waits_for_a_ghost_in_the_slot() {
    let mut rig = Rig::new();
    let _answer = rig.ask_raise("OnInstallBegin", false);
    rig.drain();
    let kanade = rig.put_ghost("ghost/A".into());
    rig.drain();
    assert_eq!(raised(&kanade, RaiseOutcome::NoReply).len(), 1);
}

/// 送り直しの頼みは、前に送った後に定常到達が届くまで送らない（定常到達の回数で比べる）。
#[test]
fn resend_waits_for_a_steady_arrival_after_the_last_send() {
    let mut rig = Rig::new();
    let kanade = rig.put_ghost("ghost/A".into());

    let _first = rig.ask_raise("OnInstallBegin", false);
    rig.drain();
    assert_eq!(raised(&kanade, RaiseOutcome::NotSteady).len(), 1);

    let again = rig.ask_raise("OnInstallBegin", true);
    rig.drain();
    rig.drain();
    assert!(
        raised(&kanade, RaiseOutcome::Script).is_empty(),
        "定常到達の前は送らない"
    );

    on_steady(&mut rig.world);
    rig.drain();
    assert_eq!(raised(&kanade, RaiseOutcome::Script).len(), 1);
    assert!(matches!(again.try_recv(), Ok(Some(RaiseOutcome::Script))));
}

/// 前に送った後・送り直しの頼みが届く前に定常到達が届いていれば、直ちに送り直す。定常到達は
/// 切替の道筋の通知の受け手（`ghost_switch::on_notice`）から窓口へ届く。
#[test]
fn resend_goes_at_once_when_steady_arrived_since_the_last_send() {
    let mut rig = Rig::new();
    crate::desk_notices::register(&mut rig.world);
    let kanade = rig.put_ghost("ghost/A".into());

    let _first = rig.ask_raise("OnInstallBegin", false);
    rig.drain();
    assert_eq!(raised(&kanade, RaiseOutcome::NotSteady).len(), 1);

    on_notice(&mut rig.world, GhostSeatId::FIRST, KanadeNotice::Steady);
    let _again = rig.ask_raise("OnInstallBegin", true);
    rig.drain();
    assert_eq!(raised(&kanade, RaiseOutcome::Script).len(), 1);
}

// ---------------------------------------------------------------- 素性・上書き・記録

/// 今のゴーストの素性: 根・場所・フォルダ名・名前（実行系が無ければフォルダ名）を答え、descript の
/// `sakura.name`・`install.accept` は読まない（背景のスレッドが場所から読む）。起動の文脈か置き場の
/// ゴーストが無ければ None。
#[test]
fn facts_describe_the_running_ghost() {
    let tmp = TempPath::new("desk-facts");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    write_descript(
        &root.ghost_dir("A").join("ghost").join("master"),
        "name,Alice\r\nsakura.name,さくら\r\ninstall.accept,甲, 乙",
    );

    let mut rig = Rig::new();
    let ask_facts = |rig: &mut Rig| {
        let (reply, answer) = reply_channel();
        rig.asks.send(DeskAsk::Facts { reply }).unwrap();
        rig.drain();
        answer.try_recv().expect("直ちに答える")
    };
    assert_eq!(ask_facts(&mut rig), Some(None), "文脈もゴーストも無い");

    rig.world
        .insert_resource(areka_session::reload::test_support::boot_context(
            root.dir(),
            &root,
        ));
    rig.put_ghost(root.ghost_dir("A"));
    assert_eq!(
        ask_facts(&mut rig),
        Some(Some(GhostFacts {
            roots: areka_ghost::BasewareRoots::single(tmp.path().to_path_buf()),
            dir: root.ghost_dir("A"),
            folder: Some("A".to_owned()),
            running_dir: Some(root.ghost_dir("A")),
            name: "A".to_owned(),
            sakura_name: None,
            install_accept: Vec::new(),
        }))
    );
}

/// 起動の文脈もゴーストも無いときの上書きの頼みは、切替の入口が断る（`NoContext`）ので書庫を返す。
/// 起動の文脈もゴーストも無くても、入れた後の記録の頼みには答える（中身は `desk_record_tests.rs`）。
#[test]
fn overwrite_returns_the_archive_and_record_answers() {
    let tmp = TempPath::new("desk-overwrite");
    let path = write_nar(&tmp, "newbie.nar", ghost_nar("newbie", &[]));
    let archive = areka_nar::NarArchive::open(&path).unwrap();

    let mut rig = Rig::new();
    let answer = rig.ask_overwrite(archive);
    let (record_reply, recorded) = reply_channel();
    rig.asks
        .send(DeskAsk::Record {
            installed: crate::install::worker::carry_record(
                None,
                None,
                InstalledRecord {
                    kind: areka_nar::InstallKind::Ghost,
                    object_name: "あたらしい".to_owned(),
                    folder: "newbie".to_owned(),
                    ghost_folder: Some("newbie".to_owned()),
                },
            ),
            reply: record_reply,
        })
        .unwrap();
    rig.drain();
    match answer.try_recv() {
        Ok(Some(OverwriteAnswer::NotRunning(back))) => {
            assert_eq!(back.manifest().directory, "newbie")
        }
        _ => panic!("書庫が返る"),
    }
    assert!(matches!(recorded.try_recv(), Ok(Some(()))));
}

/// 目録に載るゴースト（`descript.txt` の `name` はフォルダ名）を 1 体置いた根。
pub(super) fn root_with_ghost(tmp: &TempPath, folder: &str) -> BasewareRoot {
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    write_descript(
        &root.ghost_dir(folder).join("ghost").join("master"),
        &format!("name,{folder}"),
    );
    root
}

/// `directory,<folder>` の `ghost` の書庫。
pub(super) fn ghost_archive(tmp: &TempPath, folder: &str) -> areka_nar::NarArchive {
    areka_nar::NarArchive::open(&write_archive(tmp, folder, &[])).unwrap()
}

/// kanade の受信端に届いた切替の要求（切替先の名前・知らせを送るか・出どころの綴り）を取り出す。
fn change_requests(kanade: &Receiver<KanadeMsg>) -> Vec<(String, bool, &'static str)> {
    kanade
        .try_iter()
        .map(|msg| match msg {
            KanadeMsg::ChangeGhost(req) => {
                (req.target.name, req.raise_event, req.origin.as_ref_str())
            }
            _ => panic!("切替の要求だけが届く"),
        })
        .collect()
}

/// 「切替を頼んだ」のまま切替が中止された（予約が下りた）ら「預かった」へ戻し、その tick では
/// 頼み直さず、次の定常到達で頼み直す。頼みはどれも同じ
/// フォルダの名指し・知らせなし・出どころ「自動」。背景のスレッドは答えを待ち続ける（捨てない）。
#[test]
fn a_cancelled_overwrite_switch_goes_back_to_held_and_retries_on_the_next_steady() {
    let tmp = TempPath::new("desk-overwrite-cancelled");
    let root = root_with_ghost(&tmp, "A");
    let mut rig = Rig::new();
    crate::desk_notices::register(&mut rig.world);
    rig.world
        .insert_resource(areka_session::reload::test_support::boot_context(
            root.dir(),
            &root,
        ));
    let kanade = rig.put_ghost(root.ghost_dir("A"));
    let answer = rig.ask_overwrite(ghost_archive(&tmp, "A"));
    let same = ("A".to_owned(), false, "automatic");

    let ((), events) = capture(|| {
        rig.drain();
        assert_eq!(change_requests(&kanade), vec![same.clone()], "切替を頼む");
        on_notice(
            &mut rig.world,
            GhostSeatId::FIRST,
            KanadeNotice::ChangeCancelled {
                reason: CancelReason::Rejected,
            },
        );
        rig.drain();
        rig.drain();
        assert!(
            change_requests(&kanade).is_empty(),
            "中止の後の tick では頼み直さない"
        );
        on_notice(&mut rig.world, GhostSeatId::FIRST, KanadeNotice::Steady);
        assert_eq!(
            change_requests(&kanade),
            vec![same.clone()],
            "次の定常到達で頼み直す"
        );
        // 中止と定常到達が tick を挟まずに届いても、定常到達で戻して頼み直す。
        on_notice(
            &mut rig.world,
            GhostSeatId::FIRST,
            KanadeNotice::ChangeCancelled {
                reason: CancelReason::Rejected,
            },
        );
        on_notice(&mut rig.world, GhostSeatId::FIRST, KanadeNotice::Steady);
        assert_eq!(change_requests(&kanade), vec![same.clone()]);
    });
    assert!(
        matches!(answer.try_recv(), Ok(None)),
        "背景のスレッドは答えを待つ（書庫は窓口が持ち続ける）"
    );
    assert_eq!(
        events_named(&events, "install_overwrite_requeued").len(),
        2,
        "{events:?}"
    );
    let requested = events_named(&events, "ghost_switch_requested");
    assert_eq!(requested.len(), 3, "{events:?}");
    for event in requested {
        assert_eq!(event.field_str("origin"), Some("automatic"), "{event:?}");
        assert_eq!(event.field("raise_event"), Some("false"), "{event:?}");
    }
}

/// 別の切替の最中に預かった書庫（`Busy`）は、その予約が下りた tick に頼み直す。ただし終了が指示された
/// 後は頼み直さない（終了の指示が無くなれば頼み直す＝止めていたのは終了の指示だけ）。
#[test]
fn a_busy_overwrite_is_not_retried_after_the_exit_was_instructed() {
    let tmp = TempPath::new("desk-overwrite-busy-exit");
    let root = root_with_ghost(&tmp, "A");
    let mut rig = Rig::new();
    rig.world
        .insert_resource(areka_session::reload::test_support::boot_context(
            root.dir(),
            &root,
        ));
    let kanade = rig.put_ghost(root.ghost_dir("A"));
    rig.world
        .put_first_seat_map(reservation(SwitchStage::SendOff));
    let _answer = rig.ask_overwrite(ghost_archive(&tmp, "A"));
    rig.drain();
    assert!(change_requests(&kanade).is_empty(), "予約の間は頼まない");

    rig.world.take_first_seat_map::<SwitchInFlight>();
    rig.world.insert_resource(areka_interface::exit::FirstExit(
        areka_interface::exit::ExitOrigin::Escape,
    ));
    rig.drain();
    assert!(
        change_requests(&kanade).is_empty(),
        "終了の指示の後は頼まない"
    );

    rig.world
        .remove_resource::<areka_interface::exit::FirstExit>();
    rig.drain();
    assert_eq!(
        change_requests(&kanade),
        vec![("A".to_owned(), false, "automatic")]
    );
}

/// 切替の入口が `NotFound`（起動中のゴーストのフォルダが目録に無い）・`NoContext`（送り先の
/// ゴーストが居ない・起動の文脈が無い）と判定したら、`warn!(install_overwrite_unavailable)` を
/// 判定つきで 1 件残し、書庫を背景のスレッドへ返す（切替は頼まない・手続きは止まらない）。
#[test]
fn an_unavailable_switch_returns_the_archive_with_one_warning() {
    let cases = [
        ("NotFound", "not-found", false, true, true),
        ("NoContext", "no-ghost", true, false, true),
        ("NoContext", "no-context", true, true, false),
    ];
    for (verdict, label, listed, ghost, context) in cases {
        let tmp = TempPath::new(&format!("desk-overwrite-{label}"));
        let root = match listed {
            true => root_with_ghost(&tmp, "A"),
            false => BasewareRoot::new(tmp.path().to_path_buf()),
        };
        let mut rig = Rig::new();
        if context {
            rig.world
                .insert_resource(areka_session::reload::test_support::boot_context(
                    root.dir(),
                    &root,
                ));
        }
        let kanade = ghost.then(|| rig.put_ghost(root.ghost_dir("A")));
        let answer = rig.ask_overwrite(ghost_archive(&tmp, "A"));

        let ((), events) = capture(|| rig.drain());
        match answer.try_recv() {
            Ok(Some(OverwriteAnswer::NotRunning(back))) => {
                assert_eq!(back.manifest().directory, "A", "{verdict}")
            }
            _ => panic!("{label}: 書庫が返る"),
        }
        let warned = events_named(&events, "install_overwrite_unavailable");
        assert_eq!(warned.len(), 1, "{label}: {events:?}");
        assert_eq!(warned[0].level, Level::WARN, "{verdict}");
        assert_eq!(warned[0].field("verdict"), Some(verdict), "{events:?}");
        assert!(
            events_named(&events, "ghost_switch_requested").is_empty(),
            "{verdict}: {events:?}"
        );
        if let Some(kanade) = kanade {
            assert!(change_requests(&kanade).is_empty(), "{verdict}");
        }
    }
}

/// 「切替を頼んだ」の段でも、切替の予約の切替先が預かった宛先と違う（その間に利用者や台本が頼んだ
/// 別のゴーストへの切替）なら、`switch_to` は全窓を閉じた後も待たせず、窓口は答えずに `debug!(install_overwrite_skipped)` を
/// 残す（背景のスレッドは待ったまま）。切替先が預かった宛先なら（ASCII の大文字小文字は無視）、自分では
/// 展開せずに「降ろした」と宛先の並び・起動中のゴーストの場所を背景のスレッドへ返す。
#[test]
fn run_between_answers_down_only_on_the_switch_to_the_held_destination() {
    let tmp = TempPath::new("desk-overwrite-between");
    let root = root_with_ghost(&tmp, "A");
    let marker = root.ghost_dir("A").join("ghost/master/overwritten.txt");
    let switched_to = |folder: &str| {
        let mut rig = Rig::new();
        rig.world.insert_non_send(wintf::AppExit::new());
        rig.world
            .insert_resource(areka_session::reload::test_support::boot_context(
                root.dir(),
                &root,
            ));
        let kanade = rig.put_ghost(root.ghost_dir("A"));
        let answer = rig.ask_overwrite(ghost_archive(&tmp, "A"));
        rig.drain();
        assert_eq!(
            change_requests(&kanade),
            vec![("A".to_owned(), false, "automatic")],
            "「切替を頼んだ」へ進む"
        );
        rig.world
            .first_seat_map_mut::<SwitchInFlight>()
            .expect("席の表に在る")
            .target
            .folder = folder.to_owned();
        let ((), events) = capture(|| {
            areka_session::ghost_switch::switch_to(
                &mut rig.world,
                GhostSeatId::FIRST,
                areka_kanade::ChangeHandoff { script: None },
            )
        });
        (rig, answer, events)
    };

    let (_rig, answer, other) = switched_to("B");
    assert_eq!(
        events_named(&other, "install_overwrite_skipped").len(),
        1,
        "{other:?}"
    );
    assert!(
        matches!(answer.try_recv(), Ok(None)),
        "背景のスレッドは待ったまま"
    );

    let (_rig, answer, ours) = switched_to("a");
    assert!(
        events_named(&ours, "install_overwrite_done").is_empty(),
        "{ours:?}"
    );
    assert!(
        events_named(&ours, "install_overwrite_skipped").is_empty()
            && events_named(&ours, "ghost_switch_no_context").is_empty(),
        "見送らず、起こさない: {ours:?}"
    );
    match answer.try_recv() {
        Ok(Some(OverwriteAnswer::Down {
            archive,
            roots,
            running,
        })) => {
            assert_eq!(archive.manifest().directory, "A");
            assert_eq!(
                roots,
                areka_ghost::BasewareRoots::single(root.dir().to_path_buf())
            );
            assert_eq!(running, Some(root.ghost_dir("A")));
        }
        _ => panic!("「降ろした」を返す"),
    }
    assert!(!marker.exists(), "窓口は展開しない");
}

/// 待たせた切替の知らせを受けても「降ろした」を返せなければ（預かった書庫が無い・起動の文脈が無い・背景の
/// スレッドが答えを待っていない）、待たせた切替の続きを頼む。返せたら頼まない。
#[test]
fn a_held_switch_that_cannot_be_answered_is_resumed() {
    let tmp = TempPath::new("desk-overwrite-unanswered");
    let root = root_with_ghost(&tmp, "A");
    let mut got = Vec::new();
    for (asked, context, waiting) in [
        (true, true, true),
        (false, true, true),
        (true, false, true),
        (true, true, false),
    ] {
        let mut rig = Rig::new();
        rig.world
            .insert_resource(areka_session::reload::test_support::boot_context(
                root.dir(),
                &root,
            ));
        let _kanade = rig.put_ghost(root.ghost_dir("A"));
        let mut answer = asked.then(|| rig.ask_overwrite(ghost_archive(&tmp, "A")));
        rig.drain();
        if !context {
            rig.world.remove_resource::<BootContext>();
        }
        if !waiting {
            answer = None;
        }
        let ((), events) = capture(|| {
            areka_interface::layer_notice::tell(
                &rig.world,
                areka_interface::layer_notice::LayerNotice::SwitchBootHeld {
                    seat: GhostSeatId::FIRST,
                },
            );
            drain_layer_notices(&mut rig.world);
        });
        let down = answer.is_some_and(|answer| {
            matches!(answer.try_recv(), Ok(Some(OverwriteAnswer::Down { .. })))
        });
        got.push((
            down,
            events_named(&events, "ghost_switch_no_hold").len(),
            events_named(&events, "install_overwrite_skipped").len(),
        ));
    }
    assert_eq!(
        got,
        [(true, 0, 0), (false, 1, 0), (false, 1, 1), (false, 1, 0)],
        "(降ろしたと返した, 続きを頼んだ, 見送りの記録) が (返せる・書庫が無い・文脈が無い・待っていない) の順で違う"
    );
}

/// 席を持たない注文の宛先は交代モードの入り切りで替わるが、頼んだ後に替わっても、頼んだ席の切替の
/// 途中で「降ろした」と答える。
#[test]
fn toggling_the_ghost_swap_does_not_lose_the_overwrite_in_progress() {
    let tmp = TempPath::new("desk-overwrite-ghost-swap");
    let root = root_with_ghost(&tmp, "A");
    let mut rig = Rig::new();
    rig.world
        .insert_resource(areka_session::reload::test_support::boot_context(
            root.dir(),
            &root,
        ));
    let _kanade = rig.put_ghost(root.ghost_dir("A"));
    let answer = rig.ask_overwrite(ghost_archive(&tmp, "A"));
    rig.drain();

    let (kanade, _kanade_b) = mpsc::channel();
    let (_notices_b, notices) = mpsc::channel();
    let b = add_seat_for_test(
        &mut rig.world,
        SeatFixture {
            name: "B".to_owned(),
            sakura_name: String::new(),
            ghost_dir: PathBuf::from("ghost/B"),
            kanade,
            notices,
            scopes: vec![0],
        },
    );
    areka_session::ghost_swap::install(&mut rig.world);
    areka_session::ghost_swap::enter_for_test(&mut rig.world, b);
    assert_eq!(order_seat(&rig.world), Some(b), "注文の宛先は B へ替わった");
    rig.drain();
    run_overwrite_between(&mut rig.world, GhostSeatId::FIRST);

    match answer.try_recv() {
        Ok(Some(OverwriteAnswer::Down { running, .. })) => {
            assert_eq!(running, Some(root.ghost_dir("A")));
        }
        _ => panic!("「降ろした」を返す"),
    }
}

/// 窓口が忙しいか: 実行中・待ち行列・預かった上書きのどれかで真、どれも無ければ偽。
#[test]
fn is_busy_while_running_queued_or_holding_an_overwrite() {
    assert!(!is_busy(&World::new()), "窓口が無ければ偽");
    let mut rig = Rig::new();
    assert!(!is_busy(&rig.world), "どれも無ければ偽");

    with_desk(&mut rig.world, |desk| desk.busy = true);
    assert!(is_busy(&rig.world), "実行中");
    with_desk(&mut rig.world, |desk| desk.busy = false);

    with_desk(&mut rig.world, |desk| {
        desk.queue.push_back(order_of(&[Path::new("C:/a.nar")]))
    });
    assert!(is_busy(&rig.world), "待ち行列");
    with_desk(&mut rig.world, |desk| desk.queue.clear());
    assert!(!is_busy(&rig.world));

    let tmp = TempPath::new("desk-is-busy-overwrite");
    let root = root_with_ghost(&tmp, "A");
    rig.world
        .insert_resource(areka_session::reload::test_support::boot_context(
            root.dir(),
            &root,
        ));
    let _kanade = rig.put_ghost(root.ghost_dir("A"));
    let _answer = rig.ask_overwrite(ghost_archive(&tmp, "A"));
    rig.drain();
    let desk = rig.world.non_send::<InstallDesk>();
    assert!(!desk.busy && desk.queue.is_empty() && desk.overwrite.is_some());
    assert!(is_busy(&rig.world), "預かった上書き");
}

/// 窓口の操作を 1 つ進めるたびに、印が窓口の忙しさと同じになる。起こすのを待たせる印は、切替を頼んでいる間
/// だけ宛先と頼んだ席を持つ（受け付ける・渡す・終える・背景のスレッドが倒れる・居ない・席が降りる・書庫を
/// 預かってから起こし直すまで・切替が中止される・展開の最中に倒れる・書庫を返す・終了が始まる・頼んだ席が消える）。
#[test]
fn the_mark_follows_every_step_of_the_desk() {
    const IDLE: (bool, Option<(&str, u32)>) = (false, None);
    const BUSY: (bool, Option<(&str, u32)>) = (true, None);
    const REQUESTED: (bool, Option<(&str, u32)>) = (true, Some(("A", 1)));
    let tmp = TempPath::new("desk-mark-steps");
    let root = root_with_ghost(&tmp, "A");
    let mut rig = Rig::new();
    rig.world
        .insert_resource(areka_session::reload::test_support::boot_context(
            root.dir(),
            &root,
        ));
    let _kanade = rig.put_ghost(root.ghost_dir("A"));
    let seat = GhostSeatId::FIRST;
    let mut steps = vec![("据えた", rig.marks(), IDLE)];

    for (ask, what) in [
        (DeskAsk::OrderDone, "終えた"),
        (DeskAsk::WorkerPanicked, "倒れた"),
    ] {
        let (worker, _orders) = mpsc::channel();
        with_desk(&mut rig.world, |desk| desk.worker = Some(worker));
        rig.submit_one();
        steps.push(("受け付けた", rig.marks(), BUSY));
        rig.drain();
        assert!(rig.world.non_send::<InstallDesk>().queue.is_empty());
        steps.push(("渡した", rig.marks(), BUSY));
        answer(&mut rig.world, ask);
        steps.push((what, rig.marks(), IDLE));
    }

    let (gone, _) = mpsc::channel();
    with_desk(&mut rig.world, |desk| desk.worker = Some(gone));
    rig.submit_one();
    rig.drain();
    steps.push(("背景のスレッドが居ない", rig.marks(), IDLE));

    let mut order = order_of(&[Path::new("C:/a.nar")]);
    order.seat = Some(seat);
    assert_eq!(submit(&mut rig.world, order), SubmitVerdict::Queued);
    steps.push(("席の依頼を受け付けた", rig.marks(), BUSY));
    crate::install::seat_gone::forget_install_seat(&mut rig.world, seat);
    steps.push(("席が降りた", rig.marks(), IDLE));

    let down = rig.ask_overwrite(ghost_archive(&tmp, "A"));
    rig.drain();
    steps.push(("書庫を預かって切替を頼んだ", rig.marks(), REQUESTED));
    run_overwrite_between(&mut rig.world, seat);
    assert!(matches!(
        down.try_recv(),
        Ok(Some(OverwriteAnswer::Down { .. }))
    ));
    steps.push(("降ろしたと返した", rig.marks(), BUSY));
    areka_placement::seat::take_from_seat_map::<SwitchInFlight>(&mut rig.world, seat);
    let (reply, _done) = reply_channel();
    answer(&mut rig.world, DeskAsk::Extracted { reply });
    steps.push(("展開し終えた", rig.marks(), BUSY));
    on_steady(&mut rig.world);
    steps.push(("定常に入った", rig.marks(), IDLE));

    drop(rig.ask_overwrite(ghost_archive(&tmp, "A")));
    rig.drain();
    steps.push(("また預かった", rig.marks(), REQUESTED));
    run_overwrite_between(&mut rig.world, seat);
    steps.push(("降ろしたと返せなかった", rig.marks(), IDLE));
    areka_placement::seat::take_from_seat_map::<SwitchInFlight>(&mut rig.world, seat);

    let down = rig.ask_overwrite(ghost_archive(&tmp, "A"));
    rig.drain();
    steps.push(("中止の前", rig.marks(), REQUESTED));
    areka_placement::seat::take_from_seat_map::<SwitchInFlight>(&mut rig.world, seat);
    rig.drain();
    steps.push(("切替が中止された", rig.marks(), BUSY));
    on_steady(&mut rig.world);
    steps.push(("定常で頼み直した", rig.marks(), REQUESTED));
    run_overwrite_between(&mut rig.world, seat);
    assert!(matches!(
        down.try_recv(),
        Ok(Some(OverwriteAnswer::Down { .. }))
    ));
    steps.push(("また降ろしたと返した", rig.marks(), BUSY));
    answer(&mut rig.world, DeskAsk::WorkerPanicked);
    steps.push(("展開の最中に倒れた", rig.marks(), IDLE));
    areka_placement::seat::take_from_seat_map::<SwitchInFlight>(&mut rig.world, seat);

    let _returned = rig.ask_overwrite(ghost_archive(&tmp, "B"));
    rig.drain();
    steps.push(("起動中でない宛先の書庫を返した", rig.marks(), IDLE));

    let _answer = rig.ask_overwrite(ghost_archive(&tmp, "A"));
    rig.drain();
    rig.submit_one();
    steps.push(("終了の前", rig.marks(), REQUESTED));
    let _ = begin_close(&mut rig.world);
    steps.push(("終了が始まった", rig.marks(), IDLE));

    let mut rig = Rig::new();
    rig.world
        .insert_resource(areka_session::reload::test_support::boot_context(
            root.dir(),
            &root,
        ));
    let _kanade = rig.put_ghost(root.ghost_dir("A"));
    let _answer = rig.ask_overwrite(ghost_archive(&tmp, "A"));
    rig.drain();
    steps.push(("席が消える前", rig.marks(), REQUESTED));
    areka_placement::seat::take_from_seat_map::<SwitchInFlight>(&mut rig.world, seat);
    areka_placement::seat::forget_seat(&mut rig.world, seat);
    rig.drain();
    steps.push(("頼んだ席が消えた", rig.marks(), BUSY));

    for (step, (busy, hold), want) in steps {
        let hold = hold.as_ref().map(|(folder, seat)| (folder.as_str(), *seat));
        assert_eq!(
            (busy, hold),
            want,
            "{step}: (忙しい, (待たせる切替先, 頼んだ席))"
        );
    }
}

/// 終了の後始末での窓口の片付け。
#[path = "desk_exit_tests.rs"]
mod exit_tests;
