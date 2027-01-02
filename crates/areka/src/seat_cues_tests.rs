use std::path::PathBuf;

use areka_ghost::sink::BootCueSink;
use areka_interface::cue_sinks::ScriptCueSinks;
use areka_interface::layer_notice::tell;
use areka_interface::seat_ghost::seat_kanade;
use areka_kanade::{KanadeMsg, ShioriMethod};
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames, forget_seat};
use areka_runtime::consumer_ledger::test_support::carrier_cue;
use areka_runtime::layer_notice_drain::drain_layer_notices;
use areka_runtime::tray_icon_cue::{PictureField, TrayIconCue, TrayIconDirective};
use areka_session::ghost_session::{RuntimeRebuild, rebuild_runtime_in_place};
use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};
use areka_talk::{ScriptOrigin, TalkId, TalkMeta, TalkRunner};
use bevy_ecs::world::World;
use log_capture_kit::{CapturedEvent, capture, events_named, warns};

use super::*;
use crate::install::InstallOrigin;
use crate::sample_test_support::switch_rig;
use crate::update::TargetKind;

fn new_seat(world: &mut World) -> GhostSeatId {
    let names = GhostSeatNames {
        name: String::new(),
        sakura_name: String::new(),
    };
    GhostSeatIndex::allocate(world, names).0
}

/// 本体の機能を登録した World（受け口の列も受け端も本番の登録が据える）。
fn cue_world() -> World {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    crate::body_register::register_body(&mut world);
    world
}

/// 起動 1 回ぶんの受け口の全部（列はインストール・更新・通知領域のアイコン・窓を開く要求の順）。
fn all_boot_sinks(world: &World, boot: BootKey) -> [Box<dyn BootCueSink>; 4] {
    world
        .resource::<ScriptCueSinks>()
        .for_boot(boot)
        .try_into()
        .unwrap_or_else(|_| {
            panic!("受け口はインストール・更新・通知領域のアイコン・窓を開く要求の 4 つ")
        })
}

fn boot_sinks(world: &World, boot: BootKey) -> [Box<dyn BootCueSink>; 2] {
    let [install, update, ..] = all_boot_sinks(world, boot);
    [install, update]
}

fn seat_boot(world: &World, seat: GhostSeatId, boot: BootKey) {
    tell(
        world,
        LayerNotice::SeatBound {
            seat,
            boot: Some(boot),
        },
    );
}

fn emit_install(sink: &mut dyn BootCueSink, path: &str) {
    sink.emit(carrier_cue("execute", &["install", "path", path]));
}

fn emit_update(sink: &mut dyn BootCueSink) {
    sink.emit(carrier_cue("updatebymyself", &[]));
}

fn from_script(path: &str) -> RawInstallRequest {
    RawInstallRequest::Path {
        path: PathBuf::from(path),
        origin: InstallOrigin::Script,
    }
}

fn all_three() -> RawUpdateRequest {
    RawUpdateRequest::Current(vec![
        TargetKind::Ghost,
        TargetKind::Shell,
        TargetKind::Balloon,
    ])
}

fn take_install(world: &mut World) -> Vec<(GhostSeatId, RawInstallRequest)> {
    take(world)
}

fn take_update(world: &mut World) -> Vec<(GhostSeatId, RawUpdateRequest)> {
    take(world)
}

fn assert_one_drop(events: &[CapturedEvent], seat: GhostSeatId, install: &str, update: &str) {
    let dropped = events_named(events, "seat_cue_requests_dropped");
    assert_eq!(dropped.len(), 1);
    assert_eq!(dropped[0].level, tracing::Level::WARN);
    assert_eq!(dropped[0].field("seat"), Some(seat.to_string().as_str()));
    assert_eq!(dropped[0].field("install"), Some(install));
    assert_eq!(dropped[0].field("update"), Some(update));
}

#[test]
fn each_boot_binds_its_sinks_to_the_seat_seated_after_it() {
    let mut world = cue_world();
    let (a, b) = (new_seat(&mut world), new_seat(&mut world));
    let [mut a_install, _] = boot_sinks(&world, BootKey(1));
    seat_boot(&world, a, BootKey(1));
    let [_, mut b_update] = boot_sinks(&world, BootKey(2));
    seat_boot(&world, b, BootKey(2));

    emit_install(&mut *a_install, r"C:\a.nar");
    emit_update(&mut *b_update);

    assert_eq!(
        take_install(&mut world),
        vec![(a, from_script(r"C:\a.nar"))],
        "A の受け口の要求は A の席で汲まれる"
    );
    assert_eq!(
        take_update(&mut world),
        vec![(b, all_three())],
        "B の受け口の要求は B の席で汲まれる"
    );
    assert!(take_install(&mut world).is_empty(), "汲んだ要求は残らない");
}

/// 台本ごとの複製の全部へ配った差し替えの合図は、その起動の席にだけ 1 つずつ、届いた順に出る。
#[test]
fn tray_icon_cues_come_out_on_the_seat_of_their_boot() {
    let mut world = cue_world();
    let (a, b) = (new_seat(&mut world), new_seat(&mut world));
    let mut a_talk = all_boot_sinks(&world, BootKey(1)).map(|sink| sink.clone_box());
    seat_boot(&world, a, BootKey(1));
    let mut b_talk = all_boot_sinks(&world, BootKey(2)).map(|sink| sink.clone_box());
    seat_boot(&world, b, BootKey(2));
    let emit = |talk: &mut [Box<dyn BootCueSink>], file: &str| {
        for sink in talk {
            sink.emit(carrier_cue("set", &["tasktrayicon", file]));
        }
    };
    let cue = |file: &str| TrayIconCue {
        directive: TrayIconDirective::Set {
            picture: PictureField::File {
                written: file.to_owned(),
                numbered: false,
            },
            text: None,
        },
        runner: TalkRunner::default(),
    };

    emit(&mut a_talk, "a.png");
    assert_eq!(take::<TrayIconCue>(&mut world), [(a, cue("a.png"))]);

    emit(&mut b_talk, "b1.png");
    emit(&mut a_talk, "a1.png");
    emit(&mut b_talk, "b2.png");
    emit(&mut a_talk, "a2.png");
    assert_eq!(
        take::<TrayIconCue>(&mut world),
        [
            (a, cue("a1.png")),
            (a, cue("a2.png")),
            (b, cue("b1.png")),
            (b, cue("b2.png")),
        ]
    );
}

/// 起動の受け口の列のうちの差し替えの受け口に、ゴースト `ghost` のトークを始めさせてタグを配る。
fn emit_tray_icons(world: &World, boot: BootKey, ghost: &str, files: &[&str]) {
    let [_, _, mut sink, _] = all_boot_sinks(world, boot);
    let meta = TalkMeta {
        runner: TalkRunner {
            name: ghost.to_owned(),
            ..TalkRunner::default()
        },
        ..TalkMeta::default()
    };
    sink.begin_talk(TalkId(1), ScriptOrigin::GHOST, &meta);
    for file in files {
        sink.emit(carrier_cue("set", &["tasktrayicon", file]));
    }
}

/// 捨てた差し替えの合図の記録が、`ghost` の `files` を 1 件ずつ、この順で残している。
fn assert_tray_drops(
    events: &[CapturedEvent],
    seat: GhostSeatId,
    ghost: &str,
    reason: &str,
    files: &[&str],
) {
    let dropped = events_named(events, "tray_icon_tag_dropped");
    assert_eq!(
        dropped
            .iter()
            .map(|event| event.field_str("file"))
            .collect::<Vec<_>>(),
        files.iter().copied().map(Some).collect::<Vec<_>>()
    );
    for event in dropped {
        assert_eq!(event.level, tracing::Level::INFO);
        assert_eq!(event.field("seat"), Some(seat.to_string().as_str()));
        assert_eq!(event.field_str("ghost"), Some(ghost));
        assert_eq!(event.field_str("reason"), Some(reason));
    }
}

/// 席の鍵を当て直すと、汲んでいない差し替えの合図だけを 1 件ずつ記録し、ほかの席の合図は残る。
#[test]
fn rebinding_a_seat_records_each_unread_tray_icon_cue() {
    for next in [Some(BootKey(3)), None] {
        let mut world = cue_world();
        let (a, b) = (new_seat(&mut world), new_seat(&mut world));
        seat_boot(&world, a, BootKey(1));
        emit_tray_icons(&world, BootKey(1), "taken", &["taken.png"]);
        assert_eq!(take::<TrayIconCue>(&mut world).len(), 1);
        seat_boot(&world, b, BootKey(2));
        emit_tray_icons(&world, BootKey(1), "hana", &["a.png", "", "--reset"]);
        emit_tray_icons(&world, BootKey(2), "yuki", &["b.png"]);

        tell(
            &world,
            LayerNotice::SeatBound {
                seat: a,
                boot: next,
            },
        );
        let (taken, events) = capture(|| take::<TrayIconCue>(&mut world));

        assert_tray_drops(&events, a, "hana", "rebound", &["a.png", "", "--reset"]);
        assert!(events_named(&events, "seat_cue_requests_dropped").is_empty());
        assert_eq!(taken.iter().map(|(seat, _)| *seat).collect::<Vec<_>>(), [b]);
    }
}

#[test]
fn forgetting_a_seat_records_each_unread_tray_icon_cue() {
    let mut world = cue_world();
    let a = new_seat(&mut world);
    seat_boot(&world, a, BootKey(1));
    emit_tray_icons(&world, BootKey(1), "hana", &["a.png", "--reset"]);

    let ((), events) = capture(|| forget_seat(&mut world, a));

    assert_tray_drops(&events, a, "hana", "seat_closed", &["a.png", "--reset"]);
    assert!(take::<TrayIconCue>(&mut world).is_empty());
}

/// 当てる側が記録する 2 つの訳。
#[test]
fn a_cue_with_nobody_to_apply_it_to_is_recorded() {
    let seat = GhostSeatId::FIRST;
    let cue = TrayIconCue {
        directive: TrayIconDirective::Reset,
        runner: TalkRunner {
            name: "hana".to_owned(),
            ..TalkRunner::default()
        },
    };
    for (reason, written) in [
        (DropReason::GhostGone, "ghost_gone"),
        (DropReason::Exiting, "exiting"),
    ] {
        let ((), events) = capture(|| record_dropped(seat, &cue, reason));
        assert_tray_drops(&events, seat, "hana", written, &["--reset"]);
    }
}

#[test]
fn a_forgotten_seat_has_no_inbox() {
    let mut world = cue_world();
    let a = new_seat(&mut world);
    seat_boot(&world, a, BootKey(1));
    assert!(install_sender(&mut world, a).is_some());

    forget(&mut world, a);

    assert!(install_sender(&mut world, a).is_none());
}

/// A の起動の鍵を当て直しても、B の受け口の要求は B の席で汲まれる。
#[test]
fn rebinding_a_leaves_b_requests_on_b() {
    let mut world = cue_world();
    let (a, b) = (new_seat(&mut world), new_seat(&mut world));
    seat_boot(&world, a, BootKey(1));
    let [mut b_install, _] = boot_sinks(&world, BootKey(2));
    seat_boot(&world, b, BootKey(2));
    emit_install(&mut *b_install, r"C:\b.nar");

    seat_boot(&world, a, BootKey(3));

    assert_eq!(
        take_install(&mut world),
        vec![(b, from_script(r"C:\b.nar"))]
    );
}

/// 汲まれていない要求を持つ席を据え直すと、捨てた数が記録に残る。
#[test]
fn rebinding_a_seat_with_unread_requests_logs_what_it_drops() {
    let mut world = cue_world();
    let a = new_seat(&mut world);
    let [mut a_install, mut a_update] = boot_sinks(&world, BootKey(1));
    seat_boot(&world, a, BootKey(1));
    emit_install(&mut *a_install, r"C:\a.nar");
    emit_update(&mut *a_update);

    seat_boot(&world, a, BootKey(2));
    let ((), events) = capture(|| drain_layer_notices(&mut world));

    assert_one_drop(&events, a, "1", "1");
    assert!(
        take_install(&mut world).is_empty(),
        "古い要求は新しい鍵の席へ移らない"
    );
    assert!(take_update(&mut world).is_empty());
}

/// 席を据える前の要求は取り出されずに残り、据えた後の最初の取り出しで、据えた後の要求より先に届いた順で渡る。
#[test]
fn requests_before_the_seat_is_bound_wait_and_come_out_in_order() {
    let mut world = cue_world();
    let a = new_seat(&mut world);
    let [mut install, mut update] = boot_sinks(&world, BootKey(1));
    emit_install(&mut *install, r"C:\1.nar");
    emit_install(&mut *install, r"C:\2.nar");
    emit_update(&mut *update);

    let (before, events) = capture(|| (take_install(&mut world), take_update(&mut world)));
    assert_eq!(before, (vec![], vec![]));
    assert_eq!(warns(&events), Vec::<Option<&str>>::new());

    emit_install(&mut *install, r"C:\3.nar");
    seat_boot(&world, a, BootKey(1));

    assert_eq!(
        take_install(&mut world),
        [r"C:\1.nar", r"C:\2.nar", r"C:\3.nar"].map(|path| (a, from_script(path)))
    );
    assert_eq!(take_update(&mut world), vec![(a, all_three())]);
}

/// 1 回の取り出しは、届いた順が入り混じっていても、席の順・席の中は届いた順に並ぶ。
#[test]
fn one_take_is_in_seat_order_then_arrival_order() {
    let mut world = cue_world();
    let (a, b) = (new_seat(&mut world), new_seat(&mut world));
    // 席の順と鍵の順を逆にする。
    seat_boot(&world, b, BootKey(1));
    seat_boot(&world, a, BootKey(2));
    let [mut a_install, _] = boot_sinks(&world, BootKey(2));
    let [mut b_install, _] = boot_sinks(&world, BootKey(1));
    emit_install(&mut *b_install, r"C:\b1.nar");
    emit_install(&mut *a_install, r"C:\a1.nar");
    emit_install(&mut *b_install, r"C:\b2.nar");
    emit_install(&mut *a_install, r"C:\a2.nar");

    assert_eq!(
        take_install(&mut world),
        vec![
            (a, from_script(r"C:\a1.nar")),
            (a, from_script(r"C:\a2.nar")),
            (b, from_script(r"C:\b1.nar")),
            (b, from_script(r"C:\b2.nar")),
        ]
    );
}

/// 台本ごとの複製（複製の複製も）は、受け口の起動の鍵を引き継ぐ。
#[test]
fn copies_for_each_talk_keep_the_boot_key() {
    let mut world = cue_world();
    let a = new_seat(&mut world);
    let [install, update] = boot_sinks(&world, BootKey(1));
    seat_boot(&world, a, BootKey(1));

    emit_install(&mut *install.clone_box().clone_box(), r"C:\a.nar");
    emit_update(&mut *update.clone_box().clone_box());

    assert_eq!(
        take_install(&mut world),
        vec![(a, from_script(r"C:\a.nar"))]
    );
    assert_eq!(take_update(&mut world), vec![(a, all_three())]);
}

/// 同じ鍵の知らせが重ねて届いても、届いている要求も、持ち出した送り口も失わない。
#[test]
fn the_same_key_told_twice_drops_nothing() {
    let mut world = cue_world();
    let a = new_seat(&mut world);
    let [mut install, _] = boot_sinks(&world, BootKey(1));
    seat_boot(&world, a, BootKey(1));
    let menu = install_sender(&mut world, a).expect("席の送り口");
    emit_install(&mut *install, r"C:\a.nar");

    seat_boot(&world, a, BootKey(1));
    let (taken, events) = capture(|| take_install(&mut world));

    assert_eq!(taken, vec![(a, from_script(r"C:\a.nar"))]);
    assert_eq!(warns(&events), Vec::<Option<&str>>::new());
    assert!(menu.send(from_script(r"C:\b.nar")).is_ok());
}

/// 席を据えずに終わった起動の要求は、次の起動が席に据わったときに記録なしで捨て、どの席にも当てない。
#[test]
fn requests_of_a_boot_that_never_got_a_seat_are_dropped_silently() {
    let mut world = cue_world();
    let a = new_seat(&mut world);
    let [mut failed, _] = boot_sinks(&world, BootKey(1));
    emit_install(&mut *failed, r"C:\failed.nar");
    let [mut booted, _] = boot_sinks(&world, BootKey(2));
    emit_install(&mut *booted, r"C:\booted.nar");

    seat_boot(&world, a, BootKey(2));
    let (taken, events) = capture(|| take_install(&mut world));

    assert_eq!(taken, vec![(a, from_script(r"C:\booted.nar"))]);
    assert_eq!(warns(&events), Vec::<Option<&str>>::new());
    assert!(
        world
            .non_send::<BootInbox<RawInstallRequest>>()
            .waiting
            .is_empty()
    );
}

/// 据え直した席と忘れた席の、前の起動の受け口とメニューの送り口は送れなくなり、今までと同じ警告を残す。
#[test]
fn senders_of_a_replaced_or_forgotten_boot_fail_and_warn() {
    type End = fn(&mut World, GhostSeatId);
    let ends: [End; 2] = [
        |world, seat| {
            seat_boot(world, seat, BootKey(2));
            drain_layer_notices(world);
        },
        forget_seat,
    ];
    for end in ends {
        let mut world = cue_world();
        let a = new_seat(&mut world);
        let [mut install, mut update] = boot_sinks(&world, BootKey(1));
        seat_boot(&world, a, BootKey(1));
        let menu = install_sender(&mut world, a).expect("席の送り口");

        end(&mut world, a);

        let ((), events) = capture(|| {
            emit_install(&mut *install, r"C:\late.nar");
            emit_update(&mut *update);
        });
        assert_eq!(
            warns(&events),
            [
                Some("install_cue_send_failed"),
                Some("update_cue_send_failed")
            ]
        );
        assert!(matches!(
            menu.send(from_script(r"C:\menu.nar")),
            Err(Unsent::Closed(_))
        ));
        assert!(take_install(&mut world).is_empty());
        assert!(take_update(&mut world).is_empty());
    }
}

/// 席を据えた知らせを読む前に席を忘れても、消えた席は戻らない。
#[test]
fn a_seat_forgotten_before_its_notice_is_read_stays_gone() {
    let mut world = cue_world();
    let a = new_seat(&mut world);
    let [mut install, _] = boot_sinks(&world, BootKey(1));
    emit_install(&mut *install, r"C:\a.nar");
    seat_boot(&world, a, BootKey(1));

    forget_seat(&mut world, a);
    drain_layer_notices(&mut world);

    assert!(install_sender(&mut world, a).is_none());
    assert!(take_install(&mut world).is_empty());
}

/// 実行系の無いゴーストを据え直した席は鍵を失い、前の起動の要求は数を記録して捨てる。
#[test]
fn a_seat_reseated_without_a_runtime_loses_its_key() {
    let mut world = cue_world();
    let a = new_seat(&mut world);
    let [mut install, _] = boot_sinks(&world, BootKey(1));
    seat_boot(&world, a, BootKey(1));
    emit_install(&mut *install, r"C:\a.nar");

    tell(
        &world,
        LayerNotice::SeatBound {
            seat: a,
            boot: None,
        },
    );
    let (taken, events) = capture(|| take_install(&mut world));

    assert!(taken.is_empty());
    assert_one_drop(&events, a, "1", "0");
    assert!(install_sender(&mut world, a).is_none());
}

/// 鍵を受けていない受け口が自分宛の指令を受けると、`error!` を 1 件残して送らない。
#[test]
fn a_sink_without_a_key_logs_an_error_and_sends_nothing() {
    let mut world = cue_world();
    let mut install = crate::install::install_cue::InstallCueSink::with_readonly(
        world.non_send::<BootInbox<RawInstallRequest>>().tx.clone(),
        false,
    );

    let ((), events) = capture(|| {
        dola::cue::CueSink::emit(
            &mut install,
            carrier_cue("execute", &["install", "path", r"C:\a.nar"]),
        );
    });

    let errors = events_named(&events, "seat_cue_no_boot_key");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].level, tracing::Level::ERROR);
    assert_eq!(events.len(), 1, "影響の記録も残さない: {events:?}");
    assert!(take_install(&mut world).is_empty());
}

/// 本物の起動を通す。`OnBoot` の台本の要求は、起こした席の注文として窓口に 1 件だけ積まれる。実行系を組み直した席の要求も
/// 同じ席へ届き、組み直す前の送り口は送れなくなる。
#[test]
fn a_boot_script_request_reaches_the_desk_once_across_a_runtime_rebuild() {
    use crate::install::desk::insert_busy_desk_for_test;
    use crate::install::{InstallOrder, queued_orders};

    const PATH: &str = r"C:\areka-seat-cues-test\a.nar";
    let script = || {
        FakeShiori::Scripted(Box::new(|| {
            standard_script(&format!(r"\0\![execute,install,path,{PATH}]\e"))
        }))
    };
    let mut rig = switch_rig(vec![("A", script()), ("B", script())]);
    // 背景のスレッドへ渡さず、待ち行列に残して読む。
    insert_busy_desk_for_test(&mut rig.world);
    rig.plant_boot_record("A");
    let seat = GhostSeatId::FIRST;
    let order = InstallOrder {
        archives: vec![PathBuf::from(PATH)],
        origin: InstallOrigin::Script,
        seat: Some(seat),
    };

    rig.boot("A");
    let first = rig.pump_talking_until(|rig| !queued_orders(&rig.world).is_empty());
    let after_boot = queued_orders(&rig.world);
    let menu = install_sender(&mut rig.world, seat).expect("席の送り口");
    let rebuilt = rebuild_runtime_in_place(&mut rig.world, seat, "A");
    drain_layer_notices(&mut rig.world);
    let old_menu = menu.send(from_script(PATH)).is_ok();
    // SHIORI だけの読み直しは起動の台本を流さないので、同じ台本を返す出来事を送る。
    let steady = rig.wait_steady();
    seat_kanade(&rig.world, seat)
        .expect("席の kanade")
        .send(KanadeMsg::RaiseEvent {
            id: "OnBoot".to_owned(),
            references: Vec::new(),
            method: ShioriMethod::Get,
            reply: None,
        })
        .expect("kanade の受信端は生きている");
    let second = rig.pump_talking_until(|rig| queued_orders(&rig.world).len() > 1);
    let after_rebuild = queued_orders(&rig.world);
    let down = rig.shutdown();

    assert!(matches!(rebuilt, RuntimeRebuild::Rebuilt), "{rebuilt:?}");
    assert!(steady, "組み直した実行系が定常に着く");
    assert_eq!(
        (first, after_boot, old_menu, second, after_rebuild, down),
        (
            true,
            vec![order.clone()],
            false,
            true,
            vec![order.clone(), order],
            true
        ),
        "(届いた・起動の後の注文・組み直す前の送り口で送れた・組み直した後も届いた・その後の注文・降ろせた)"
    );
}
