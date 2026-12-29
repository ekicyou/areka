//! `app_exit` の決定論テスト。

use super::*;
use areka_interface::exit::{fault_of, write_failure_of};
use areka_kanade::KanadeStopCause;
use areka_placement::seat::SeatMapForTest;
use wintf::AppExit;

/// **OS の閉鎖要求（ゴースト窓）**: 送り口付きの World でスコープ 1 の
/// キャラ窓へ受け手を呼ぶと、メニューの「終了」と同じ `CloseReason::User { scope: 1 }` の
/// 終了要求が kanade へちょうど 1 件届き、窓は消えない（閉じるのは終了の握手の完了後）。
/// 対照アーム: 送り口の無い World（kanade 未結線の起動）では窓を閉じて終了を指示する。
///
/// 当たり判定は受け手が読まないので代役で足りる。
#[test]
fn ghost_os_close_sends_close_request_with_the_window_scope() {
    use areka_input::{MouseWiring, RegionSource};
    use areka_kanade::{CloseReason, KanadeMsg};
    use areka_placement::spawn::CharWindowMarker;
    use areka_runtime::hit_region::HitRegion;
    use std::sync::mpsc;

    fn no_hit(scope: u32, _x: i64, _y: i64) -> HitRegion {
        HitRegion {
            scope,
            region: None,
            surface_point: (0, 0),
        }
    }

    let (tx, rx) = mpsc::channel::<KanadeMsg>();
    let mut world = World::new();
    world.put_first_seat_map(MouseWiring::new(tx, RegionSource::Mock(no_hit)));
    world.insert_non_send(AppExit::new());
    let window = world
        .spawn((
            GhostWindowMarker {
                seat: areka_placement::seat::GhostSeatId::FIRST,
            },
            CharWindowMarker { scope: 1 },
        ))
        .id();

    on_ghost_os_close(&mut world, window);

    match rx.try_recv().expect("終了要求が 1 件届く") {
        KanadeMsg::CloseRequest {
            reason: CloseReason::User { scope },
        } => assert_eq!(scope, 1, "窓のスコープがそのまま載る"),
        _ => panic!("CloseRequest{{User}} を期待"),
    }
    assert!(rx.try_recv().is_err(), "終了要求はちょうど 1 件");
    assert!(
        world.get_entity(window).is_ok(),
        "窓は消さない（閉じるのは終了の握手の完了後）"
    );

    assert!(
        !world.non_send::<AppExit>().is_requested(),
        "結線済みでは受け手は終了を指示しない（指示は終了系列の完了後）"
    );

    // 対照アーム: 送り口の無い World（kanade 未結線の起動）では、別れの台詞を
    // 流す相手がいないので全窓を閉じて終了を指示する——標準の道具で閉じられるアプリのまま。
    let mut bare = World::new();
    bare.insert_non_send(AppExit::new());
    let window = bare
        .spawn((
            GhostWindowMarker {
                seat: areka_placement::seat::GhostSeatId::FIRST,
            },
            CharWindowMarker { scope: 1 },
        ))
        .id();
    on_ghost_os_close(&mut bare, window);
    assert!(bare.get_entity(window).is_err(), "未結線では窓を閉じる");
    assert!(
        bare.non_send::<AppExit>().is_requested(),
        "未結線では終了を指示する"
    );
}

fn connect_failed() -> areka_kanade::ShioriFault {
    areka_kanade::ShioriFault {
        kind: areka_kanade::ShioriFaultKind::ConnectFailed,
        reason: "helper に接続できない".to_string(),
    }
}

/// **判定の表**: 失敗の中身を返すのは「kanade の停止で原因が
/// Fault」と「既定ゴーストへ戻せなかった」の
/// 2 行だけ。他の停止原因 4 値・強制退避・smoke の自動終了・OS の閉鎖要求・OS のセッションの
/// 終了の 8 行は何も返さない（告知なし・終了コード 0）。
#[test]
fn fault_of_returns_the_fault_only_for_fault_origins() {
    let fault = connect_failed();
    let rows: [(ExitOrigin, Option<&areka_kanade::ShioriFault>); 10] = [
        (ExitOrigin::KanadeStopped(KanadeStopCause::Quit), None),
        (ExitOrigin::KanadeStopped(KanadeStopCause::Forced), None),
        (
            ExitOrigin::KanadeStopped(KanadeStopCause::CloseSilent),
            None,
        ),
        (
            ExitOrigin::KanadeStopped(KanadeStopCause::DeadlineExceeded),
            None,
        ),
        (
            ExitOrigin::KanadeStopped(KanadeStopCause::Fault(fault.clone())),
            Some(&fault),
        ),
        (ExitOrigin::Escape, None),
        (ExitOrigin::Smoke, None),
        (ExitOrigin::OsClose, None),
        (ExitOrigin::GhostFallbackFailed(fault.clone()), Some(&fault)),
        (ExitOrigin::SessionEnd, None),
    ];
    for (origin, expected) in &rows {
        assert_eq!(fault_of(origin), *expected, "出所 {origin:?} の判定");
    }
}

fn memory_write_failed() -> areka_sylphya::PersistFailure {
    areka_sylphya::PersistFailure {
        scope: areka_sylphya::PersistScope::App,
        dir: None,
        keys: vec![areka_sylphya::PersistKey::LastRunning],
        cause: areka_sylphya::PersistFailureCause::NoRoot,
    }
}

/// **記憶の書き込みの失敗**: 記憶を書けなかった出所は SHIORI の告知を選ばず
/// （`fault_of` は `None`）、`write_failure_of` だけが中身を返す。他の 10 行は `None`。
#[test]
fn write_failure_of_returns_the_failure_only_for_memory_write_failed() {
    let failure = memory_write_failed();
    let origin = ExitOrigin::MemoryWriteFailed(failure.clone());
    assert_eq!(write_failure_of(&origin), Some(&failure));
    assert_eq!(fault_of(&origin), None);
    let fault = connect_failed();
    let others = [
        ExitOrigin::KanadeStopped(KanadeStopCause::Quit),
        ExitOrigin::KanadeStopped(KanadeStopCause::Forced),
        ExitOrigin::KanadeStopped(KanadeStopCause::CloseSilent),
        ExitOrigin::KanadeStopped(KanadeStopCause::DeadlineExceeded),
        ExitOrigin::KanadeStopped(KanadeStopCause::Fault(fault.clone())),
        ExitOrigin::Escape,
        ExitOrigin::Smoke,
        ExitOrigin::OsClose,
        ExitOrigin::GhostFallbackFailed(fault),
        ExitOrigin::SessionEnd,
    ];
    for origin in &others {
        assert_eq!(write_failure_of(origin), None, "出所 {origin:?} の判定");
    }
}

/// HWND が付いたゴースト窓へ、OS の閉鎖要求の
/// 受け手と並べて OS のセッションの終了の受け手も差す（系は増やさない）。印の無い窓には差さない。
#[test]
fn attach_os_close_request_puts_both_receivers_on_ghost_windows() {
    use bevy_ecs::system::RunSystemOnce;
    use wintf::ecs::window::OnSessionEnd;

    let mut world = World::new();
    let handle = || WindowHandle::from_raw(0x5e55 as *mut _);
    let ghost = world
        .spawn((
            GhostWindowMarker {
                seat: areka_placement::seat::GhostSeatId::FIRST,
            },
            handle(),
        ))
        .id();
    let plain = world.spawn(handle()).id();
    world
        .run_system_once(attach_os_close_request)
        .expect("系を 1 回回せる");

    let receivers = |e: Entity| {
        (
            world.get::<OnCloseRequest>(e).is_some_and(|c| {
                std::ptr::fn_addr_eq(c.0, on_ghost_os_close as fn(&mut World, Entity))
            }),
            world.get::<OnSessionEnd>(e).is_some_and(|c| {
                std::ptr::fn_addr_eq(
                    c.0,
                    crate::session_end::on_os_session_end as fn(&mut World, Entity),
                )
            }),
        )
    };
    assert_eq!(
        (receivers(ghost), receivers(plain)),
        ((true, true), (false, false)),
        "ゴースト窓に 2 つの受け手が差さらない（閉鎖要求・セッションの終了）／印の無い窓に差さった"
    );
}

/// ゴースト窓とタスクバー用の窓の閉鎖要求の受け手は、途中で戻る道でも、送った知らせを受け手へ渡してから戻る。
#[test]
fn both_close_receivers_drain_the_notices_before_returning() {
    use areka_interface::layer_notice::{LayerNotice, tell, unsettled};
    use areka_placement::seat::GhostSeatId;

    let mut world = World::new();
    world.insert_non_send(AppExit::new());
    crate::session_notices::register_notice_receiver(&mut world);
    let unmarked = world.spawn_empty().id();
    let handlers: [fn(&mut World, Entity); 2] = [on_ghost_os_close, on_taskbar_close];

    let left = handlers.map(|close| {
        tell(
            &world,
            LayerNotice::SeatSteady {
                seat: GhostSeatId::FIRST,
            },
        );
        assert!(unsettled(&world).is_some());
        close(&mut world, unmarked);
        unsettled(&world)
    });

    assert_eq!(left, [None, None], "(ゴースト窓, タスクバー用の窓)");
}
