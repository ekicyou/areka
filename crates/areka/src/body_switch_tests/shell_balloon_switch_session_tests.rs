//! シェル・バルーンの切替とゴーストのセッション。
//!
//! 偽の SHIORI を持つゴースト A（`ghost_switch_test_support` の土台）を本番と同じ入口
//! （[`areka_session::ghost_session::boot_ghost`]）で起こし、同じ World の上でセッションの持ち物と降ろし方を判定する。

use areka_interface::skin::SkinKind;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use areka_session::ghost_seats_pair_test_support::spawn_seat_windows_for_test;
use areka_session::ghost_seats_test_support::ghost_for_test;
use std::path::PathBuf;

use crate::sample_test_support::switch_rig;
use areka_runtime::skin_switch::SkinSwitchInFlight;
use areka_runtime::spine::RecordedCall;
use areka_session::descript_file_test_support::write_descript;
use areka_session::ghost_session::GhostSession;
use areka_session::ghost_switch_test_support::{FakeShiori, copy_tree, standard_script};
use areka_session::shell_balloon_switch::test_support::absolute;
use areka_session::shell_balloon_switch::{
    SkinOrigin, SkinRequest, SkinSpec, SkinVerdict, request_skin_switch,
};
use log_capture_kit::events_named;

/// 入口の受理の記録 `skin_switch_requested` の（kind・to・origin）の列。
fn requested(
    events: &[log_capture_kit::CapturedEvent],
) -> Vec<(Option<String>, Option<String>, Option<String>)> {
    events_named(events, "skin_switch_requested")
        .into_iter()
        .map(|e| {
            let own = |k| e.field(k).map(str::to_owned);
            (own("kind"), own("to"), own("origin"))
        })
        .collect()
}

/// seriko の送り手の複製は結線ありのセッションだけが持ち（テスト用の組み立ては持たない）、
/// 持ったセッションを降ろしても seriko の join が止まらずに戻る。複製を降ろす最初の
/// 段で落とさないと、降ろす処理の seriko の join が残った送り手を待ち続けて待ちの上限で赤になる。
#[test]
fn session_holding_seriko_sink_shuts_down_within_bound() {
    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script("\\0A\\e"))),
    )]);
    rig.boot("A");
    let held = ghost_for_test(&rig.world).map(|session| session.seriko().is_some());
    let shutdown_ok = rig.shutdown();
    let for_test_held = GhostSession::for_test(None, PathBuf::from("for_test"))
        .ghost
        .seriko()
        .is_some();

    assert_eq!(
        (held, shutdown_ok, for_test_held),
        (Some(true), true, false),
        "seriko の送り手の持ち主が違うか、降ろすのが戻らない（結線ありのセッションが持つ・\
         降ろせた・テスト用の組み立ては持たない）"
    );
}

/// メニューのシェルの受理で、走っているゴーストの SHIORI に `OnShellChanging` が GET で 1 件届き、
/// Ref0＝切替先の `name`・Ref1＝今のシェル（実行系のマウントのシェル）の `name`・Ref2＝切替先の
/// 絶対パスが載る。切替先は `descript.txt` だけの 2 つ目のシェルで足りる
/// （印のイベントは資産づくりを待たずに送られる）。
#[test]
fn menu_shell_request_raises_on_shell_changing_with_the_current_shell_as_ref1() {
    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| {
            standard_script("\\0A\\e").get("OnShellChanging", Ok(None))
        })),
    )]);
    let shell = rig.root.ghost_dir("A").join("shell");
    let second = shell.join("second");
    write_descript(&second, "name,二つ目");
    let current_name = areka_ghost::catalog::list_all_shells(&rig.root.ghost_dir("A"))
        .into_iter()
        .find(|e| e.identity.folder == "master")
        .and_then(|e| e.identity.name)
        .expect("検体のシェル master に name が在る");
    rig.boot("A");
    spawn_seat_windows_for_test(&mut rig.world, GhostSeatId::FIRST, &[0, 1], "A");
    let steady = rig.wait_steady();

    let verdict = request_skin_switch(
        &mut rig.world,
        GhostSeatId::FIRST,
        SkinRequest {
            kind: SkinKind::Shell,
            target: SkinSpec::Folder("second".to_owned()),
            origin: SkinOrigin::Menu,
        },
    );
    let handle = rig.handle("A");
    let changing = || -> Vec<Vec<String>> {
        handle
            .non_status_calls()
            .into_iter()
            .filter_map(|c| match c {
                RecordedCall::Get { id, references } if id == "OnShellChanging" => Some(references),
                _ => None,
            })
            .collect()
    };
    let arrived = rig.wait_for(|| !changing().is_empty());
    let got = changing();
    let shutdown_ok = rig.shutdown();

    let want_path = absolute(&second);
    assert_eq!(
        (steady, verdict, arrived, got, shutdown_ok),
        (
            true,
            SkinVerdict::Accepted,
            true,
            vec![vec!["二つ目".to_owned(), current_name, want_path]],
            true
        ),
        "(定常, 判定, 届いたか, OnShellChanging の Reference, 降ろせた)"
    );
}

/// 走っているゴーストのメニューの `frame` 枠の子の（ラベル・印）の列と、ラベル `pick` の子の動作。
fn menu_children(
    world: &bevy_ecs::world::World,
    frame: crate::menu::Frame,
    pick: &str,
) -> (Vec<(String, Option<bool>)>, Option<crate::menu::MenuAction>) {
    use crate::menu::{ItemBody, MenuContext, MenuWiring};
    let seat =
        areka_session::ghost_seats_test_support::first_seat(world).expect("席が据わっている");
    let items = areka_placement::seat::in_seat_map::<MenuWiring>(world, seat)
        .expect("席のメニューの結線")
        .registry
        .snapshot(world, &MenuContext { seat, scope: 0 });
    let Some(ItemBody::Submenu(children)) = items
        .into_iter()
        .find_map(|(f, item)| (f == frame).then_some(item.body))
    else {
        return (Vec::new(), None);
    };
    let action = children
        .iter()
        .find(|c| c.label == pick)
        .and_then(|c| match &c.body {
            ItemBody::Action(action) | ItemBody::Choice { action, .. } => Some(action.clone()),
            ItemBody::Submenu(_) => None,
        });
    let shape = children.into_iter().map(|c| (c.label, c.checked)).collect();
    (shape, action)
}

/// 最上位の `dress` を着ている間に、ゴーストの中へ同じフォルダ名のシェルが入っても、着ていない方を今の
/// シェルとして扱わない: メニューの印はどれにも付かず、`OnShellChanging` の Ref1 は着ているシェルの `name`。
#[test]
fn worn_shared_shell_is_not_confused_with_a_same_named_ghost_shell() {
    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| {
            standard_script("\\0A\\e").get("OnShellChanging", Ok(None))
        })),
    )]);
    rig.plant_boot_record("A");
    let inner = rig.root.ghost_dir("A").join("shell");
    let worn = rig.root.shell_store().join("dress");
    copy_tree(&inner.join("master"), &worn, None);
    write_descript(&worn, "name,最上位のドレス");
    write_descript(&inner.join("second"), "name,二つ目");
    crate::shared_shell_users::memory_tests::remember_shell(&rig, "A", "dress");
    rig.boot("A");
    spawn_seat_windows_for_test(&mut rig.world, GhostSeatId::FIRST, &[0, 1], "A");
    let steady = rig.wait_steady();
    let mounted = ghost_for_test(&rig.world)
        .and_then(|s| s.current_shell_dir())
        .map(std::path::Path::to_path_buf);
    let marks = |rig: &areka_session::ghost_switch_test_support::SwitchRig| -> Vec<String> {
        menu_children(&rig.world, crate::menu::Frame::Shell, "")
            .0
            .into_iter()
            .filter_map(|(label, mark)| (mark == Some(true)).then_some(label))
            .collect()
    };
    let before = marks(&rig);
    write_descript(&inner.join("dress"), "name,中のドレス");
    let after = marks(&rig);

    let verdict = request_skin_switch(
        &mut rig.world,
        GhostSeatId::FIRST,
        SkinRequest {
            kind: SkinKind::Shell,
            target: SkinSpec::Folder("second".to_owned()),
            origin: SkinOrigin::Menu,
        },
    );
    let handle = rig.handle("A");
    let ref1 = || {
        handle.non_status_calls().into_iter().find_map(|c| match c {
            RecordedCall::Get { id, references } if id == "OnShellChanging" => {
                Some(references[1].clone())
            }
            _ => None,
        })
    };
    rig.wait_for(|| ref1().is_some());
    let ref1 = ref1();
    let shutdown_ok = rig.shutdown();

    assert_eq!(
        (steady, mounted, before, after, verdict, ref1, shutdown_ok),
        (
            true,
            Some(worn),
            vec!["最上位のドレス".to_owned()],
            Vec::new(),
            SkinVerdict::Accepted,
            Some("最上位のドレス".to_owned()),
            true
        ),
        "(定常, 着ているフォルダ, 入る前の印, 入った後の印, 判定, Ref1, 降ろせた)"
    );
}

/// 起こしたゴーストのメニューの「シェル」枠は、今のシェル（実行系のマウントの末尾＝`master`）に
/// 印を付ける。2 つ目を選ぶと、フォルダ名で指した出どころ＝メニューの要求 1 件を入口が受理し
/// （`OnShellChanging` が届く）、切替の印が 2 つ目を指す。
#[test]
fn menu_shell_frame_marks_the_mounted_shell_and_selecting_requests_a_switch() {
    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| {
            standard_script("\\0A\\e").get("OnShellChanging", Ok(None))
        })),
    )]);
    let second = rig.root.ghost_dir("A").join("shell").join("second");
    write_descript(&second, "name,二つ目");
    let master_name = areka_ghost::catalog::list_shells(&rig.root.ghost_dir("A"))
        .into_iter()
        .find(|e| e.identity.folder == "master")
        .and_then(|e| e.identity.name)
        .expect("検体のシェル master に name が在る");
    rig.boot("A");
    spawn_seat_windows_for_test(&mut rig.world, GhostSeatId::FIRST, &[0, 1], "A");
    let steady = rig.wait_steady();

    let (children, action) = menu_children(&rig.world, crate::menu::Frame::Shell, "二つ目");
    let action = action.expect("「二つ目」の子が在る");
    let ((), events) = log_capture_kit::capture(|| {
        action(
            &mut rig.world,
            &crate::menu::MenuContext {
                seat: areka_placement::seat::GhostSeatId::FIRST,
                scope: 0,
            },
        )
    });
    let requested = requested(&events);
    let in_flight = rig
        .world
        .first_seat_map::<SkinSwitchInFlight>()
        .map(|f| (f.kind, f.target.folder.clone()));
    let handle = rig.handle("A");
    let arrived = rig.wait_for(|| {
        handle
            .non_status_calls()
            .iter()
            .any(|c| matches!(c, RecordedCall::Get { id, .. } if id == "OnShellChanging"))
    });
    let shutdown_ok = rig.shutdown();

    assert_eq!(
        (steady, children, requested, in_flight, arrived, shutdown_ok),
        (
            true,
            vec![
                (master_name, Some(true)),
                ("二つ目".to_owned(), Some(false))
            ],
            vec![(
                Some("Shell".to_owned()),
                Some("second".to_owned()),
                Some("Menu".to_owned())
            )],
            Some((SkinKind::Shell, "second".to_owned())),
            true,
            true
        ),
        "(定常, 子の（ラベル・印）, 入口の受理の記録, 切替の印, OnShellChanging が届いたか, 降ろせた) \
         {events:?}"
    );
}

/// 起こしたゴーストのメニューの「バルーン」枠は、今のバルーン（起動の文脈）に印を付ける。
/// 2 つ目を選ぶと、フォルダ名で指した出どころ＝メニューの要求 1 件を入口が受理し、切替の印が
/// 2 つ目を指す。
#[test]
fn menu_balloon_frame_marks_the_current_balloon_and_selecting_requests_a_switch() {
    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script("\\0A\\e"))),
    )]);
    let second = rig.root.balloon_dir("second");
    write_descript(&second, "name,二つ目");
    let current_label = areka_ghost::catalog_roots::list_balloons(
        &areka_ghost::catalog_roots::BasewareRoots::single(rig.root.dir().to_path_buf()),
    )
    .into_iter()
    .find(|e| e.identity.folder == areka_session::ghost_switch_test_support::BALLOON)
    .map(|e| e.identity.name.unwrap_or(e.identity.folder))
    .expect("検体のバルーンが根に在る");
    rig.boot("A");
    spawn_seat_windows_for_test(&mut rig.world, GhostSeatId::FIRST, &[0, 1], "A");
    let steady = rig.wait_steady();

    let (children, action) = menu_children(&rig.world, crate::menu::Frame::Balloon, "二つ目");
    let action = action.expect("「二つ目」の子が在る");
    let ((), events) = log_capture_kit::capture(|| {
        action(
            &mut rig.world,
            &crate::menu::MenuContext {
                seat: areka_placement::seat::GhostSeatId::FIRST,
                scope: 0,
            },
        )
    });
    let requested = requested(&events);
    let in_flight = rig
        .world
        .first_seat_map::<SkinSwitchInFlight>()
        .map(|f| (f.kind, f.target.folder.clone()));
    let shutdown_ok = rig.shutdown();

    assert_eq!(
        (steady, children, requested, in_flight, shutdown_ok),
        (
            true,
            vec![
                (current_label, Some(true)),
                ("二つ目".to_owned(), Some(false))
            ],
            vec![(
                Some("Balloon".to_owned()),
                Some("second".to_owned()),
                Some("Menu".to_owned())
            )],
            Some((SkinKind::Balloon, "second".to_owned())),
            true
        ),
        "(定常, 子の（ラベル・印）, 入口の受理の記録, 切替の印, 降ろせた) {events:?}"
    );
}
