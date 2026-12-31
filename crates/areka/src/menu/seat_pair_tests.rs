//! 2 体の World で、右クリックのメニューが開いた窓の席へ当たることの決定論テスト。

use areka_session::ghost_session::ghost_seats::take_seat_session_for_test;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};

use crate::bindings::HWND;
use areka_actor::ReplySender;
use areka_ghost::BasewareRoot;
use areka_kanade::{CloseReason, KanadeMsg, KanadeNotice, RaiseOutcome};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::seat_windows;
use areka_session::ghost_seats_pair_input_test_support::{FakeInputEnds, put_fake_input_for_test};
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_session::ghost_seats_test_support::seat_current_mut;
use bevy_ecs::prelude::{Entity, World};
use temp_path_kit::TempPath;
use wintf::ecs::pointer::{ButtonReleased, Phase, PointerState};
use wintf::ecs::{Point, WindowHandle};

use super::ghost_frame::tests::{FrameShape, shape};
use super::reset_pos_frame::poll_reset_raise;
use super::seat_pair_test_support::put_fake_menu_for_test;
use super::{Frame, ItemBody, MenuContext, MenuDesk, MenuItem, trigger, use_to_screen_for_test};
use areka_session::reload::test_support::boot_context_named;

struct Seat {
    id: GhostSeatId,
    session_kanade: Receiver<KanadeMsg>,
    menu_kanade: Receiver<KanadeMsg>,
    input: FakeInputEnds,
    _notices: mpsc::Sender<KanadeNotice>,
}

fn put_descript(dir: &Path, body: &str) {
    std::fs::create_dir_all(dir).expect("フォルダを組む");
    std::fs::write(dir.join("descript.txt"), format!("charset,UTF-8\n{body}")).expect("descript");
}

/// 根にゴースト `A`（シェル `a_shell`）と `B`（シェル `b_shell`）、バルーン `Alpha` と `Beta` を置く。
fn fixture_root(tmp: &TempPath) -> BasewareRoot {
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    for (ghost, shell) in [("A", "a_shell"), ("B", "b_shell")] {
        put_descript(&root.ghost_dir(ghost).join("ghost").join("master"), "");
        put_descript(&root.ghost_dir(ghost).join("shell").join(shell), "");
    }
    put_descript(&root.balloon_dir("Alpha"), "");
    put_descript(&root.balloon_dir("Beta"), "");
    root
}

fn seat(world: &mut World, root: &BasewareRoot, ghost: &str, balloon: &str) -> Seat {
    let (kanade, session_kanade) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: ghost.to_owned(),
            sakura_name: String::new(),
            ghost_dir: root.ghost_dir(ghost),
            kanade,
            notices,
            scopes: vec![0, 1],
        },
    );
    {
        let mut current = seat_current_mut(world, id).expect("起動の文脈から決めが付く");
        current.0.ghost.dir = root.ghost_dir(ghost);
        current.0.ghost.folder = Some(ghost.to_owned());
        current.0.balloon.folder = Some(balloon.to_owned());
    }
    let input = put_fake_input_for_test(world, id);
    let menu_kanade = put_fake_menu_for_test(world, id);
    Seat {
        id,
        session_kanade,
        menu_kanade,
        input,
        _notices: notice_tx,
    }
}

fn shifted_to_screen(_hwnd: HWND, x: i32, y: i32) -> Option<(i32, i32)> {
    Some((x + 1000, y + 2000))
}

/// 席 A と B の World。A の決めはゴースト `A`・バルーン `Alpha`、B はゴースト `B`・バルーン `Beta`。
fn two_seats(tmp: &TempPath) -> (World, Seat, Seat) {
    let root = fixture_root(tmp);
    let mut world = World::new();
    world.insert_resource(boot_context_named(tmp.path(), &root, "A", "Alpha"));
    let a = seat(&mut world, &root, "A", "Alpha");
    let b = seat(&mut world, &root, "B", "Beta");
    use_to_screen_for_test(&mut world, shifted_to_screen);
    (world, a, b)
}

fn char_window(world: &mut World, seat: GhostSeatId) -> Entity {
    let window = seat_windows(world, seat)
        .expect("席に窓の正本がある")
        .char_window(0)
        .expect("スコープ 0 のキャラ窓");
    world
        .entity_mut(window)
        .insert(WindowHandle::from_raw(0x1234 as *mut std::ffi::c_void));
    window
}

fn right_click(world: &mut World, window: Entity) {
    let state = PointerState {
        client_point: Point { x: 30, y: 40 },
        released: ButtonReleased {
            right: true,
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(trigger::on_char_pointer_released(
        world,
        window,
        window,
        &Phase::Bubble(state)
    ));
}

/// 開いた窓の席と、右クリックの時点で取った枠の写し（返事待ちから取り出す）。
fn opened(world: &mut World) -> (GhostSeatId, Vec<(Frame, MenuItem)>) {
    let pending = world
        .non_send_mut::<MenuDesk>()
        .pending
        .take()
        .expect("返事待ちが 1 件");
    (pending.request.seat, pending.snapshot)
}

fn frame_shape(snapshot: &[(Frame, MenuItem)], frame: Frame) -> FrameShape {
    shape(
        &snapshot
            .iter()
            .find(|(f, _)| *f == frame)
            .unwrap_or_else(|| panic!("{frame:?} の枠"))
            .1,
    )
}

fn leaf(snapshot: &[(Frame, MenuItem)], frame: Frame) -> super::MenuAction {
    match &snapshot
        .iter()
        .find(|(f, _)| *f == frame)
        .expect("葉")
        .1
        .body
    {
        ItemBody::Action(action) => action.clone(),
        ItemBody::Submenu(_) | ItemBody::Choice { .. } => panic!("{frame:?} は葉のはず"),
    }
}

/// B の窓のメニューは、照会を B の kanade へだけ送り、印は B のゴースト・シェルの目録・バルーンを指す。
#[test]
fn the_menu_opened_on_b_marks_b_and_queries_b_only() {
    let tmp = TempPath::under_target("menu-seat-pair-marks");
    let (mut world, a, b) = two_seats(&tmp);
    let window = char_window(&mut world, b.id);

    right_click(&mut world, window);
    let (seat, snapshot) = opened(&mut world);

    assert_eq!(seat, b.id);
    assert!(
        matches!(
            b.menu_kanade.try_recv(),
            Ok(KanadeMsg::ResourceQuery { .. })
        ),
        "照会は B の kanade へ"
    );
    assert!(
        a.menu_kanade.try_recv().is_err(),
        "A の kanade へは送らない"
    );
    assert_eq!(
        frame_shape(&snapshot, Frame::Ghost).3,
        vec![
            ("A".to_owned(), true, Some(false)),
            ("B".to_owned(), true, Some(true)),
        ]
    );
    assert_eq!(
        frame_shape(&snapshot, Frame::Shell).3,
        vec![("b_shell".to_owned(), true, Some(false))],
        "シェルの目録は B のゴーストのもの（実行系の無い席には今のシェルの印は無い）"
    );
    assert_eq!(
        frame_shape(&snapshot, Frame::Balloon).3,
        vec![
            ("Alpha".to_owned(), true, Some(false)),
            ("Beta".to_owned(), true, Some(true)),
        ]
    );
}

/// B の窓のメニューで選んだ「終了」と「シェル位置初期化」は B の送り口へだけ届く。
#[test]
fn items_chosen_on_b_act_on_b_only() {
    let tmp = TempPath::under_target("menu-seat-pair-actions");
    let (mut world, a, b) = two_seats(&tmp);
    let window = char_window(&mut world, b.id);
    right_click(&mut world, window);
    let (seat, snapshot) = opened(&mut world);
    let ctx = MenuContext { seat, scope: 0 };

    leaf(&snapshot, Frame::Close)(&mut world, &ctx);
    leaf(&snapshot, Frame::ResetPosition)(&mut world, &ctx);

    assert!(
        matches!(
            b.input.kanade.try_recv(),
            Ok(KanadeMsg::CloseRequest {
                reason: CloseReason::User { scope: 0 }
            })
        ),
        "終了は B の入力の送り口へ"
    );
    assert!(a.input.kanade.try_recv().is_err(), "A へは終了を送らない");
    let raised: Vec<_> = b
        .session_kanade
        .try_iter()
        .filter_map(|m| match m {
            KanadeMsg::RaiseEvent { id, .. } => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(raised, vec!["OnResetWindowPos".to_owned()]);
    assert!(
        a.session_kanade.try_iter().next().is_none(),
        "A へは位置初期化を送らない"
    );
}

/// 2 体のとき B の窓のメニューには「終了」と「すべて終了」がどちらも選べる形で出て、
/// 「すべて終了」は起きた順に A・B の両方へ全体の終了を送る。
#[test]
fn with_two_ghosts_both_close_items_show_and_close_all_reaches_both() {
    let tmp = TempPath::under_target("menu-seat-pair-close-all");
    let (mut world, a, b) = two_seats(&tmp);
    let window = char_window(&mut world, b.id);
    right_click(&mut world, window);
    let (seat, snapshot) = opened(&mut world);
    let enabled = |frame: Frame| {
        snapshot
            .iter()
            .find(|(f, _)| *f == frame)
            .map(|(_, item)| item.enabled)
    };
    let shown = (enabled(Frame::Close), enabled(Frame::CloseAll));

    leaf(&snapshot, Frame::CloseAll)(&mut world, &MenuContext { seat, scope: 0 });

    let all_to = |s: &Seat| {
        let sent: Vec<KanadeMsg> = s.input.kanade.try_iter().collect();
        matches!(
            sent.as_slice(),
            [KanadeMsg::CloseRequest {
                reason: CloseReason::UserAll { scope: 0 }
            }]
        )
    };
    assert_eq!(
        (shown, all_to(&a), all_to(&b)),
        ((Some(true), Some(true)), true, true),
        "出た項目（終了・すべて終了）・A と B へ全体の終了がちょうど 1 件ずつ"
    );
}

/// 席のキャラ窓でメニューを開き、「シェル位置初期化」の葉を返す。
fn reset_item_on(world: &mut World, seat: GhostSeatId) -> MenuItem {
    let window = char_window(world, seat);
    right_click(world, window);
    let (_, snapshot) = opened(world);
    snapshot
        .into_iter()
        .find(|(f, _)| *f == Frame::ResetPosition)
        .expect("「シェル位置初期化」の枠")
        .1
}

fn choose_reset(world: &mut World, seat: GhostSeatId) {
    let ItemBody::Action(action) = reset_item_on(world, seat).body else {
        panic!("葉のはず");
    };
    action(world, &MenuContext { seat, scope: 0 });
}

/// 席の会話へ送られた `OnResetWindowPos` の答えの送り手。
fn reset_reply(seat: &Seat) -> ReplySender<RaiseOutcome> {
    match seat.session_kanade.try_recv() {
        Ok(KanadeMsg::RaiseEvent {
            id,
            reply: Some(reply),
            ..
        }) if id == "OnResetWindowPos" => reply,
        _ => panic!("OnResetWindowPos が答えの受け手つきで届く"),
    }
}

/// 「シェル位置初期化」の答え待ちは席ごと: A が待つ間も B は選べ、A の答えは B の待ちを外さない。
#[test]
fn waiting_for_reset_on_a_greys_only_a() {
    let tmp = TempPath::under_target("menu-seat-pair-reset-wait");
    let (mut world, a, b) = two_seats(&tmp);

    choose_reset(&mut world, a.id);
    let a_reply = reset_reply(&a);
    assert!(!reset_item_on(&mut world, a.id).enabled, "A は答え待ち");
    assert!(
        reset_item_on(&mut world, b.id).enabled,
        "A の答え待ちで B は灰色にならない"
    );

    choose_reset(&mut world, b.id);
    let _b_reply = reset_reply(&b);
    a_reply
        .send(RaiseOutcome::Script)
        .expect("受け手は生きている");
    poll_reset_raise(&mut world);

    assert!(reset_item_on(&mut world, a.id).enabled, "A の待ちが外れる");
    assert!(!reset_item_on(&mut world, b.id).enabled, "B はまだ待つ");
}

fn rig_booted(rig: &areka_session::ghost_switch_test_support::SwitchRig, folder: &str) -> bool {
    rig.calls(folder).last().is_some_and(|calls| {
        calls.iter().any(|c| {
            matches!(c, areka_runtime::spine::RecordedCall::Notify { id, .. } if id == "basewareversion")
        })
    })
}

/// 席のセッションを取り出して有界に降ろす（降りたか）。
fn rig_shut_down(
    rig: &mut areka_session::ghost_switch_test_support::SwitchRig,
    seat: GhostSeatId,
) -> bool {
    let Some(session) = take_seat_session_for_test(&mut rig.world, seat) else {
        return true;
    };
    let (session, _wiring) = session.into_sendable_for_test();
    let (tx, rx) = mpsc::channel();
    let probe = rig.progress_probe();
    areka_runtime::spine::run_bounded_watching(
        "席のゴーストを降ろす",
        areka_runtime::spine::Progress::Count(&probe),
        move || {
            let _ = tx.send(
                session
                    .into_inner()
                    .shutdown(CloseReason::User { scope: 0 })
                    .is_ok(),
            );
        },
    );
    rx.recv().unwrap_or(false)
}

/// 実際に起こした 2 体で、B の窓のメニューから選んだシェルの切り替えは B の席で始まり、A の席には印を立てない。
#[test]
fn a_shell_chosen_on_b_menu_starts_the_switch_on_b() {
    use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};
    let script = |on_boot: &'static str| {
        FakeShiori::Scripted(Box::new(move || {
            standard_script(on_boot).get("OnShellChanging", Ok(None))
        }))
    };
    let mut rig = crate::sample_test_support::switch_rig(vec![
        ("A", script(r"\0A\e")),
        ("B", script(r"\0B\e")),
    ]);
    rig.world
        .insert_resource(wintf::ecs::widget::bitmap_source::WintfTaskPool::new());
    rig.world
        .resource_mut::<bevy_ecs::schedule::Schedules>()
        .add_systems(
            wintf::ecs::Input,
            wintf::ecs::widget::bitmap_source::systems::drain_task_pool_commands,
        );
    rig.boot("A");
    assert!(rig.pump_until(|rig| rig_booted(rig, "A")), "A が起きない");
    let a = areka_session::ghost_seats_test_support::first_seat(&rig.world).expect("A の席");
    let b_dir = rig.root.ghost_dir("B");
    let b = areka_session::ghost_seat_extra::boot_extra_seat(
        &mut rig.world,
        &b_dir,
        areka_session::ghost_session::GhostSeatOrigin::TestEntry,
    )
    .expect("B を起こす");
    assert!(rig.pump_until(|rig| rig_booted(rig, "B")), "B が起きない");
    assert!(
        rig.pump_input_until(|rig| seat_windows(&rig.world, b).is_some()),
        "B の窓が据わらない"
    );
    let _menu_a = put_fake_menu_for_test(&mut rig.world, a);
    let _menu_b = put_fake_menu_for_test(&mut rig.world, b);
    use_to_screen_for_test(&mut rig.world, shifted_to_screen);

    let window = char_window(&mut rig.world, b);
    right_click(&mut rig.world, window);
    let (seat, snapshot) = opened(&mut rig.world);
    let shell = &snapshot
        .iter()
        .find(|(f, _)| *f == Frame::Shell)
        .expect("「シェル」の枠")
        .1;
    let ItemBody::Submenu(children) = &shell.body else {
        panic!("「シェル」枠は子を持つ見出しのはず");
    };
    let ItemBody::Choice { action: choose, .. } = &children.first().expect("シェルの子").body
    else {
        panic!("シェルの子は葉のはず");
    };
    choose(&mut rig.world, &MenuContext { seat, scope: 0 });

    let switching = |world: &World, seat: GhostSeatId| {
        areka_placement::seat::in_seat_map::<areka_runtime::skin_switch::SkinSwitchInFlight>(
            world, seat,
        )
        .is_some()
    };
    let observed = (seat, switching(&rig.world, a), switching(&rig.world, b));
    let down = (rig_shut_down(&mut rig, b), rig_shut_down(&mut rig, a));

    assert_eq!(
        (observed, down),
        ((b, false, true), (true, true)),
        "メニューの席・A の印・B の印・降りたか（B・A）"
    );
}
