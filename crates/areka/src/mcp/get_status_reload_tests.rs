//! 読み直しの間の `get_status` の決定論テスト。
//!
//! 偽の kanade を据えた席に読み直しの印を直に置き、受け口から `get_status` を送って `drain` で答えを取る。

use std::path::PathBuf;
use std::sync::mpsc;

use areka_actor::ReplySender;
use areka_ghost::BasewareRoot;
use areka_interface::reload_in_flight::{ReloadInFlight, ReloadOrigin, ReloadStage, ReloadTarget};
use areka_interface::switch_in_flight::{SwitchInFlight, WelcomeAttempt};
use areka_kanade::{ExecutionSnapshot, ExecutionStatus, TalkGap};
use areka_mcp::tools::{Pending, ToolCall, ToolRequest};
use areka_placement::seat::{GhostSeatId, SeatMapForTest as _, put_in_seat_map};
use areka_runtime::reload_args::{DescriptNotes, ScriptReload};
use areka_session::ghost_seats_test_support::seat_for_test;
use areka_session::ghost_session::GhostSession;
use areka_session::ghost_switch::SwitchEnd;
use areka_session::reload::{ReloadRequest, ReloadVerdict, on_switch_end, request_reload};
use temp_path_kit::TempPath;

use super::*;
use crate::mcp::kanade_fake_test_support::{answer, body_and_error, ghost, try_outcome};
use crate::mcp::{dispatch, drain, install};

fn plant_mark(world: &mut World) {
    world.put_first_seat_map(ReloadInFlight {
        target: ReloadTarget::Shell,
        origin: ReloadOrigin::Mcp,
        ghost: "Reloading".to_owned(),
        stage: ReloadStage::Switching {
            reserved: PathBuf::from("planted"),
        },
    });
}

fn send(world: &mut World, ghost_name: Option<&str>) -> Pending {
    let (request, pending) = ToolRequest::new(ToolCall::GetStatus(Args {
        ghost_name: ghost_name.map(str::to_owned),
    }));
    let actives = super::super::resolve::active(world);
    dispatch(world, &actives, request);
    pending
}

#[test]
fn marked_seat_answers_script_busy_without_asking_kanade() {
    let (mut world, rx) = crate::mcp::kanade_fake_test_support::rig();
    plant_mark(&mut world);
    let (request, pending) = ToolRequest::new(ToolCall::GetStatus(Args { ghost_name: None }));

    handle(
        &mut world,
        &ghost(),
        Args { ghost_name: None },
        request.reply,
    );

    assert_eq!(
        body_and_error(&answer(&pending)),
        ("scriptbusy".to_owned(), false)
    );
    assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
}

#[test]
fn mark_placed_while_waiting_answers_script_busy_on_the_next_frame() {
    let (mut world, rx) = crate::mcp::kanade_fake_test_support::rig();
    let (request, pending) = ToolRequest::new(ToolCall::GetStatus(Args { ghost_name: None }));
    handle(
        &mut world,
        &ghost(),
        Args { ghost_name: None },
        request.reply,
    );
    let _query = rx.try_recv().expect("問い合わせが届いている");
    drain(&mut world);
    assert!(try_outcome(&pending).is_none());

    plant_mark(&mut world);
    drain(&mut world);

    assert_eq!(
        body_and_error(&answer(&pending)),
        ("scriptbusy".to_owned(), false)
    );
}

#[test]
fn marked_seat_without_runtime_resolves_by_mark_name_and_by_omission() {
    for name in [Some("reloading"), None] {
        let (mut world, _rx) = crate::mcp::kanade_fake_test_support::rig();
        plant_mark(&mut world);

        let pending = send(&mut world, name);

        assert_eq!(
            body_and_error(&answer(&pending)),
            ("scriptbusy".to_owned(), false),
            "ghost_name: {name:?}"
        );
    }
}

fn script_busy() -> (String, bool) {
    ("scriptbusy".to_owned(), false)
}

fn idle() -> (String, bool) {
    (String::new(), false)
}

/// 起動中の 1 体（`ghost()`）を宛先の一覧に置いて `get_status` を受け口の振り分けへ渡す。
fn ask_active(world: &mut World) -> Pending {
    let (request, pending) = ToolRequest::new(ToolCall::GetStatus(Args { ghost_name: None }));
    dispatch(world, &[ghost()], request);
    pending
}

/// 受信端の問い合わせの返信端（問い合わせより前に届いた別の知らせは読み捨てる）。
fn take_query(rx: &mpsc::Receiver<KanadeMsg>) -> ReplySender<StatusQueryReply> {
    rx.try_iter()
        .find_map(|msg| match msg {
            KanadeMsg::StatusQuery { reply } => Some(reply),
            _ => None,
        })
        .expect("問い合わせが届いている")
}

fn idle_reply() -> StatusQueryReply {
    StatusQueryReply {
        status: ExecutionStatus::derive(&ExecutionSnapshot::INACTIVE),
        script_busy: false,
    }
}

/// 問い合わせに空の返事を返して 1 フレーム回した後の答え。
fn answered_idle(world: &mut World, rx: &mpsc::Receiver<KanadeMsg>) -> (String, bool) {
    let pending = ask_active(world);
    take_query(rx)
        .send(idle_reply())
        .expect("返信端は生きている");
    drain(world);
    body_and_error(&answer(&pending))
}

struct ContextRig {
    world: World,
    kanade: mpsc::Receiver<KanadeMsg>,
    _temp: TempPath,
}

/// 起動の文脈と本体の口の束を据えてから偽の kanade の席を置いた World（窓口が要求を受け付ける）。
fn context_rig(label: &str) -> ContextRig {
    let temp = TempPath::new(label);
    let root = BasewareRoot::new(temp.path().to_path_buf());
    let mut world = World::new();
    let (_inbox_tx, inbox_rx) = mpsc::channel();
    install(&mut world, inbox_rx);
    world.insert_resource(areka_session::reload::test_support::boot_context(
        temp.path(),
        &root,
    ));
    world.insert_resource(crate::BODY_SYSTEMS);
    let (tx, kanade) = mpsc::channel();
    seat_for_test(&mut world, GhostSession::for_test(Some(tx), ghost().root));
    ContextRig {
        world,
        kanade,
        _temp: temp,
    }
}

fn mcp_request(target: ReloadTarget) -> ReloadRequest {
    ReloadRequest {
        target,
        origin: ReloadOrigin::Mcp,
        notes: DescriptNotes::default(),
    }
}

/// shiori の読み直しを受け付けさせ、kanade へ届いた台詞の切れ目の待ちの返信端を返す。
fn start_shiori(rig: &mut ContextRig) -> ReplySender<TalkGap> {
    assert_eq!(
        request_reload(
            &mut rig.world,
            GhostSeatId::FIRST,
            mcp_request(ReloadTarget::Shiori)
        ),
        ReloadVerdict::Accepted
    );
    rig.kanade
        .try_iter()
        .find_map(|msg| match msg {
            KanadeMsg::AwaitTalkGap { reply, .. } => Some(reply),
            _ => None,
        })
        .expect("台詞の切れ目の待ちが届いている")
}

#[test]
fn marked_seat_with_a_closed_sender_still_answers_script_busy() {
    let (mut world, rx) = crate::mcp::kanade_fake_test_support::rig();
    drop(rx);
    plant_mark(&mut world);

    let pending = ask_active(&mut world);

    assert_eq!(body_and_error(&answer(&pending)), script_busy());
}

#[test]
fn polling_a_marked_seat_answers_every_frame_without_waiting() {
    let (mut world, rx) = crate::mcp::kanade_fake_test_support::rig();
    let (request, in_flight) = ToolRequest::new(ToolCall::GetStatus(Args { ghost_name: None }));
    dispatch(&mut world, &[ghost()], request);
    let _unanswered = take_query(&rx);
    plant_mark(&mut world);

    for frame in 0..100 {
        let pending = ask_active(&mut world);
        assert_eq!(
            try_outcome(&pending).map(|o| body_and_error(&o)),
            Some(script_busy()),
            "{frame} フレーム目は問うたその場で答える"
        );
        drain(&mut world);
    }

    assert_eq!(body_and_error(&answer(&in_flight)), script_busy());
    assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
}

#[test]
fn other_seats_mark_does_not_reach_the_target_answer() {
    use areka_kanade::KanadeNotice;
    use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};

    let mut world = World::new();
    let (_inbox_tx, inbox_rx) = mpsc::channel();
    install(&mut world, inbox_rx);
    let mut actives = Vec::new();
    let mut kanades = Vec::new();
    for (name, root) in [
        ("Pasta", r"C:\areka\ghost\pasta"),
        ("Emily", r"C:\areka\ghost\emily4"),
    ] {
        let (kanade, kanade_rx) = mpsc::channel();
        let (_notice_tx, notices) = mpsc::channel::<KanadeNotice>();
        let seat = add_seat_for_test(
            &mut world,
            SeatFixture {
                name: name.to_owned(),
                sakura_name: String::new(),
                ghost_dir: PathBuf::from(root),
                kanade,
                notices,
                scopes: vec![0],
            },
        );
        actives.push(super::super::resolve::ActiveGhost {
            seat,
            name: Some(name.to_owned()),
            sakura_name: None,
            root: PathBuf::from(root),
        });
        kanades.push(kanade_rx);
    }
    put_in_seat_map(
        &mut world,
        actives[1].seat,
        ReloadInFlight {
            target: ReloadTarget::Shiori,
            origin: ReloadOrigin::Mcp,
            ghost: "Emily".to_owned(),
            stage: ReloadStage::Switching {
                reserved: PathBuf::from("planted"),
            },
        },
    );

    let (request, pending) = ToolRequest::new(ToolCall::GetStatus(Args {
        ghost_name: Some("Pasta".to_owned()),
    }));
    dispatch(&mut world, &actives, request);
    take_query(&kanades[0])
        .send(idle_reply())
        .expect("返信端は生きている");
    drain(&mut world);

    assert_eq!(body_and_error(&answer(&pending)), idle());
    assert!(kanades[1].try_recv().is_err());
}

#[test]
fn lowered_mark_answers_from_kanade() {
    let (mut world, rx) = crate::mcp::kanade_fake_test_support::rig();
    plant_mark(&mut world);
    assert_eq!(
        body_and_error(&answer(&ask_active(&mut world))),
        script_busy()
    );

    world.take_first_seat_map::<ReloadInFlight>();

    assert_eq!(answered_idle(&mut world, &rx), idle());
}

#[test]
fn no_script_busy_after_the_desk_ends_in_success() {
    let mut rig = context_rig("areka-mcp-status-reload-done");
    assert_eq!(
        request_reload(
            &mut rig.world,
            GhostSeatId::FIRST,
            mcp_request(ReloadTarget::Ghost)
        ),
        ReloadVerdict::Accepted
    );
    assert_eq!(
        body_and_error(&answer(&ask_active(&mut rig.world))),
        script_busy()
    );

    on_switch_end(
        &mut rig.world,
        GhostSeatId::FIRST,
        SwitchEnd::Steady {
            attempt: WelcomeAttempt::Target,
        },
    );
    rig.world.take_first_seat_map::<SwitchInFlight>();

    assert_eq!(answered_idle(&mut rig.world, &rig.kanade), idle());
}

#[test]
fn no_script_busy_after_the_desk_ends_in_failure() {
    let mut rig = context_rig("areka-mcp-status-reload-failed");
    let gap = start_shiori(&mut rig);
    assert_eq!(
        body_and_error(&answer(&ask_active(&mut rig.world))),
        script_busy()
    );

    gap.send(TalkGap::CancelledByUser)
        .expect("受け手は印にある");
    areka_session::reload::drain(&mut rig.world);
    assert!(rig.world.first_seat_map::<ReloadInFlight>().is_none());

    assert_eq!(answered_idle(&mut rig.world, &rig.kanade), idle());
}

#[test]
fn refused_request_raises_no_script_busy() {
    let (mut world, rx) = crate::mcp::kanade_fake_test_support::rig();

    assert!(matches!(
        request_reload(
            &mut world,
            GhostSeatId::FIRST,
            mcp_request(ReloadTarget::Shiori)
        ),
        ReloadVerdict::Refused(_)
    ));

    assert_eq!(answered_idle(&mut world, &rx), idle());
}

#[test]
fn script_reload_waiting_in_the_receiver_covers_an_idle_reply() {
    let mut rig = context_rig("areka-mcp-status-script-gap");
    let (tx, reload_rx) = mpsc::channel();
    areka_runtime::reload_cue::wire_reload_rx(&mut rig.world, GhostSeatId::FIRST, reload_rx);
    let pending = ask_active(&mut rig.world);
    let query = take_query(&rig.kanade);

    tx.send(ScriptReload {
        target: ReloadTarget::Shiori,
        notes: DescriptNotes::default(),
    })
    .expect("受信端は生きている");
    query.send(idle_reply()).expect("返信端は生きている");
    drain(&mut rig.world);

    assert_eq!(body_and_error(&answer(&pending)), script_busy());
    assert!(rig.world.first_seat_map::<ReloadInFlight>().is_some());
}

#[test]
fn cover_does_not_advance_the_mark_waiting_for_the_gap() {
    let mut rig = context_rig("areka-mcp-status-gap-stays");
    let gap = start_shiori(&mut rig);
    gap.send(TalkGap::Reached {
        marked: None,
        script: None,
    })
    .expect("受け手は印にある");

    let pending = ask_active(&mut rig.world);
    drain(&mut rig.world);

    assert_eq!(body_and_error(&answer(&pending)), script_busy());
    assert!(matches!(
        rig.world
            .first_seat_map::<ReloadInFlight>()
            .map(|f| &f.stage),
        Some(ReloadStage::AwaitingDestroy { .. })
    ));
    assert!(rig.world.first_seat_map::<SwitchInFlight>().is_none());

    areka_session::reload::drain(&mut rig.world);
    assert!(matches!(
        rig.world
            .first_seat_map::<ReloadInFlight>()
            .map(|f| &f.stage),
        Some(ReloadStage::Switching { .. })
    ));
}

#[test]
fn raise_event_after_the_mark_is_lowered_reaches_the_current_kanade() {
    let (mut world, old) = crate::mcp::kanade_fake_test_support::rig();
    plant_mark(&mut world);
    let (tx, current) = mpsc::channel();
    seat_for_test(&mut world, GhostSession::for_test(Some(tx), ghost().root));
    world.take_first_seat_map::<ReloadInFlight>();

    let (request, _pending) =
        ToolRequest::new(ToolCall::RaiseEvent(areka_mcp::tools::raise_event::Args {
            event: "OnTest".to_owned(),
            references: Vec::new(),
            ghost_name: None,
            strict: None,
        }));
    dispatch(&mut world, &[ghost()], request);

    assert!(matches!(
        current.try_recv(),
        Ok(KanadeMsg::SstpNotify { event, .. }) if event == "OnTest"
    ));
    assert!(old.try_recv().is_err());
}

#[test]
fn currentghost_status_has_no_script_busy_while_the_seat_is_reloading() {
    use crate::sample_test_support::switch_rig;
    use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};

    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
    )]);
    rig.boot("A");
    assert!(rig.wait_steady(), "A が定常に着く");
    let active = super::super::resolve::active(&rig.world)
        .into_iter()
        .next()
        .expect("起動中のゴーストがある");
    plant_mark(&mut rig.world);

    let (status, status_pending) = ToolRequest::new(ToolCall::GetStatus(Args { ghost_name: None }));
    dispatch(&mut rig.world, std::slice::from_ref(&active), status);
    let args = areka_mcp::tools::get_property::Args {
        property_name: "currentghost.status".to_owned(),
        ghost_name: None,
    };
    let (property, property_pending) = ToolRequest::new(ToolCall::GetProperty(args));
    dispatch(&mut rig.world, std::slice::from_ref(&active), property);
    rig.world.take_first_seat_map::<ReloadInFlight>();
    let down = rig.shutdown();

    assert_eq!(
        (
            body_and_error(&answer(&status_pending)),
            try_outcome(&property_pending),
            down,
        ),
        (
            script_busy(),
            Some(outcome::ng("Cannot find such property name.")),
            true,
        )
    );
}
