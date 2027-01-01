//! 切替の終わりと定常到達の知らせを、本物の 2 つの窓口が受ける順のテスト。

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use areka_actor::reply_channel;
use areka_interface::exit::FirstExit;
use areka_interface::layer_notice::{LayerNotice, LayerNoticeDrain, LayerNoticeOrder, subscribe};
use areka_interface::switch_in_flight::{SwitchInFlight, SwitchStage, WelcomeAttempt};
use areka_kanade::{KanadeMsg, KanadeNotice};
use areka_placement::seat::{GhostSeatId, in_seat_map, put_in_seat_map, take_from_seat_map};
use areka_runtime::layer_notice_drain::drain_layer_notices;
use areka_session::exit_wait::begin_close;
use areka_session::ghost_quit::run_ghost_quit_phase;
use areka_session::ghost_seats_pair_test_support::{
    SeatFixture, add_seat_for_test, tell_others_on_arrival_for_test,
};
use areka_session::ghost_switch::on_notice;
use areka_session::session_end::test_support::end_session;
use bevy_ecs::prelude::{IntoScheduleConfigs, World};
use bevy_ecs::schedule::Schedules;
use log_capture_kit::capture;
use temp_path_kit::TempPath;
use wintf::AppExit;

use super::tests::{ghost_archive, root_with_ghost};
use super::*;
use crate::install::procedure::procedure_test_support::order_of;
use crate::install::submit;
use crate::update;
use areka_session::session_end::test_support::reservation;

/// 席と、偽の kanade の受信端と、運行の通知の送出端。
struct Seat {
    id: GhostSeatId,
    kanade: Receiver<KanadeMsg>,
    notices: mpsc::Sender<KanadeNotice>,
}

impl Seat {
    fn new(world: &mut World, name: &str, ghost_dir: PathBuf) -> Self {
        let (kanade_tx, kanade) = mpsc::channel();
        let (notices, notice_rx) = mpsc::channel();
        let fixture = SeatFixture {
            name: name.to_owned(),
            sakura_name: String::new(),
            ghost_dir,
            kanade: kanade_tx,
            notices: notice_rx,
            scopes: vec![0],
        };
        Seat {
            id: add_seat_for_test(world, fixture),
            kanade,
            notices,
        }
    }

    fn notify(&self, notice: KanadeNotice) {
        self.notices.send(notice).expect("席の受信端は生きている");
    }

    /// kanade へ届いた依頼の名前。
    fn sent(&self) -> Vec<String> {
        self.kanade
            .try_iter()
            .map(|msg| match msg {
                KanadeMsg::RaiseEvent { id, .. } => id,
                KanadeMsg::ChangeGhost(req) => format!("change:{}", req.target.name),
                KanadeMsg::ResourceQuery { .. } => "homeurl".to_owned(),
                _ => "other".to_owned(),
            })
            .collect()
    }
}

/// 2 つの窓口と、その受け手を据えた World。
fn desks_world() -> World {
    let mut world = desk_world();
    update::register(&mut world);
    crate::desk_notices::register(&mut world);
    world
}

/// 2 つの窓口の様子と、kanade へ送った依頼。
#[derive(Debug, PartialEq)]
struct Observed {
    /// 預かった書庫の宛先と段。
    overwrite: Option<(String, &'static str)>,
    install_busy: bool,
    update_busy: bool,
    can_update: bool,
    switching: bool,
    sent: Vec<String>,
}

/// 後に起きた席の、更新の読み直しの切替の最中に、同じゴーストへ入れる書庫を預かった World で、`arrive`（先に起きた席・切替の席）を
/// 行ってから見る。
fn after(arrive: fn(&mut World, &Seat, &Seat)) -> Observed {
    let tmp = TempPath::new("desk-notice-order");
    let root = root_with_ghost(&tmp, "A");
    let mut world = desks_world();
    world.insert_resource(areka_session::reload::test_support::boot_context(
        root.dir(),
        &root,
    ));
    let other = Seat::new(&mut world, "B", root.ghost_dir("B"));
    let seat = Seat::new(&mut world, "A", root.ghost_dir("A"));
    update::desk::set_order_seat_for_test(&mut world, seat.id);
    with_desk(&mut world, |desk| desk.order_seat = Some(seat.id));

    let tail = vec![
        ("OnUpdateComplete", Vec::new()),
        ("OnUpdateResult", Vec::new()),
    ];
    update::desk::ask_reload_for_test(&world, root.ghost_dir("A"), tail);
    update::desk::drain(&mut world);
    let (reply, _answer) = reply_channel();
    let asks = world.non_send::<InstallDesk>().asks_tx.clone();
    asks.send(DeskAsk::Overwrite {
        archive: ghost_archive(&tmp, "A"),
        target_ghost: None,
        reply,
    })
    .expect("窓口の頼みの受信端は生きている");
    drain(&mut world);
    assert!(update::desk::is_busy(&world) && is_busy(&world));
    assert_eq!(seat.sent(), ["change:A"], "読み直しの切替の要求だけ");
    let welcoming = reservation(SwitchStage::Welcoming {
        attempt: WelcomeAttempt::Target,
    });
    put_in_seat_map(&mut world, seat.id, welcoming);

    arrive(&mut world, &other, &seat);

    Observed {
        install_busy: is_busy(&world),
        update_busy: update::desk::is_busy(&world),
        can_update: update::desk::can_update(&world, seat.id),
        switching: in_seat_map::<SwitchInFlight>(&world, seat.id).is_some(),
        sent: seat.sent(),
        overwrite: with_desk(&mut world, overwrite::discard).flatten(),
    }
}

/// 更新の読み直しの切替が終わった刻みに、待っていた書庫の切替を頼むときの順。知らせで渡しても、切替を
/// 終えた所から窓口を「更新の切替の終わり → インストールの定常 → 更新の定常」の順に直接呼んだときと、
/// 窓口の段・忙しさ・送る依頼が同じになる。
///
/// 後送りのイベントが切替の要求より後になると、切替を受けた kanade がそのイベントを捨てる。
#[test]
fn the_notices_leave_both_desks_as_the_direct_calls_did() {
    let direct = after(|world, _, seat| {
        take_from_seat_map::<SwitchInFlight>(world, seat.id);
        update::desk::on_switch_end(world, true);
        on_steady(world);
        update::desk::on_steady(world);
    });
    assert_eq!(
        direct,
        Observed {
            overwrite: Some(("A".to_owned(), "requested")),
            install_busy: true,
            update_busy: false,
            can_update: false,
            switching: true,
            sent: ["OnUpdateResult", "change:A", "homeurl"]
                .map(str::to_owned)
                .to_vec(),
        }
    );

    let told = after(|world, _, seat| {
        on_notice(world, seat.id, KanadeNotice::Steady);
        drain_layer_notices(world);
    });
    assert_eq!(told, direct);
}

/// 同じ巡で、ほかの席の定常到達が切替の終わりより先に届いていても、後送りのイベントは切替の要求より先に送る。
#[test]
fn an_earlier_steady_of_another_seat_does_not_put_the_switch_before_the_tail() {
    let mut told = after(|world, other, seat| {
        seat.notify(KanadeNotice::Steady);
        other.notify(KanadeNotice::Steady);
        run_ghost_quit_phase(world);
        drain_layer_notices(world);
    });
    told.sent.retain(|sent| sent != "homeurl");
    assert_eq!(told.sent, ["OnUpdateResult", "change:A"]);
}

/// 同じ巡に定常到達と起動の台詞の終わりが届いても、ほかのゴーストには `homeurl` の照会が先に、起きた知らせが後に届く。
#[test]
fn another_ghost_is_asked_for_its_homeurl_before_it_hears_of_the_boot() {
    let mut world = desks_world();
    let other = Seat::new(&mut world, "B", "ghost/B".into());
    let booted = Seat::new(&mut world, "A", "ghost/A".into());
    tell_others_on_arrival_for_test(&mut world, booted.id);
    booted.notify(KanadeNotice::Steady);
    booted.notify(KanadeNotice::BootTalkEnded { script: None });

    run_ghost_quit_phase(&mut world);
    drain_layer_notices(&mut world);

    assert_eq!(other.sent(), ["homeurl", "OnOtherGhostBooted"]);
}

/// OS のセッションの終了の手続きの終わる相で届いた定常到達は、終了を指示する前・ゴーストを降ろす前に、2 つの窓口へ渡る。
#[test]
fn a_steady_in_the_session_end_reaches_the_desks_before_the_ghost_goes_down() {
    struct Seen(Receiver<LayerNotice>, Vec<(u64, bool, bool)>);

    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.insert_non_send(AppExit::new());
    areka_session::ghost_session::register_systems(&mut world);
    crate::body_register::register_body(&mut world);
    let inbox = subscribe(&mut world);
    world.insert_non_send(Seen(inbox, Vec::new()));
    world.resource_mut::<Schedules>().add_systems(
        LayerNoticeDrain,
        (|world: &mut World| {
            let steady = world
                .non_send::<Seen>()
                .0
                .try_iter()
                .filter(|notice| matches!(notice, LayerNotice::SeatSteady { .. }))
                .count();
            if steady > 0 {
                let seen = (
                    world.non_send::<InstallDesk>().steady_count,
                    seat_kanade(world, GhostSeatId::FIRST).is_some(),
                    world.contains_resource::<FirstExit>(),
                );
                world.non_send_mut::<Seen>().1.push(seen);
            }
        })
        .after(LayerNoticeOrder::Body),
    );
    let seat = Seat::new(&mut world, "Alpha", "ghost/Alpha".into());
    assert_eq!(seat.id, GhostSeatId::FIRST);
    seat.notify(KanadeNotice::Steady);

    end_session(&mut world, Duration::from_secs(60));

    assert_eq!(
        world.non_send::<Seen>().1,
        [(1, true, false)],
        "(インストールの窓口が受けた定常到達, ゴーストが席に居る, 終了を指示した)"
    );
    assert!(
        seat_kanade(&world, seat.id).is_none(),
        "手続きの後は降りている"
    );
}

/// 終了の始まりは、機能を登録した順によらず、`begin_close` が戻る前にインストール → 更新の順で 1 回だけ窓口を空にする。
#[test]
fn the_exit_start_empties_the_install_desk_then_the_update_desk_once() {
    let install = crate::install::register as fn(&mut World);
    for registers in [[install, update::register], [update::register, install]] {
        let mut world = World::new();
        world.init_resource::<Schedules>();
        for register in registers {
            register(&mut world);
        }
        let _seat = Seat::new(&mut world, "A", "ghost/A".into());
        with_desk(&mut world, |desk| desk.busy = true);
        submit(&mut world, order_of(&[Path::new("C:/a.nar")]));
        update::desk::on_steady(&mut world);

        let (_, events) = capture(|| {
            let _ = begin_close(&mut world);
            let _ = begin_close(&mut world);
        });
        let discarded: Vec<_> = events.iter().filter_map(|e| e.field_str("event")).collect();
        assert_eq!(
            discarded,
            ["install_pending_discarded", "update_query_discarded"]
        );
    }
}
