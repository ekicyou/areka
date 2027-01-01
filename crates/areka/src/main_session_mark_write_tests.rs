//! 記憶を書けないときの起動中の印と終わり方のテスト。
//!
//! `main_session_mark_tests.rs` の子モジュール。World の組み方（`world_with`）は親のものを使い、
//! `run()` の後に組むもの（[`after_run`]）と終了コードの判断（[`finish_after_run`]）を踏む。

use areka_placement::seat::SeatMapForTest as _;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex};
use areka_session::ghost_seats_test_support::seat_slot_for_test;
use areka_sylphya::{PersistFailure, PersistFailureCause, PersistKey, PersistScope};
use bevy_ecs::world::World;
use temp_path_kit::TempPath;

use super::{after_run, finish_after_run};
use crate::file_tree_test_support::{unwritable, writable};
use crate::memory_test_support::publisher_of;
use areka_interface::boot_context::BootContext;
use areka_interface::exit::{ExitOrigin, FirstExit};
use areka_interface::seat_current::GhostRoute;
use areka_session::alert::{AlertScene, WriteMoment};
use areka_session::ghost_session::{GhostSeats, GhostSession};
use areka_session::session_end::test_support::reservation;
use areka_session::session_mark::{MarkVerdict, session_mark_verdict};

/// 根 `tmp`・ゴースト A（記憶の経路）・置き場に単位 1 つ・最初の出所 `first` を組んだ World。
fn world_with(tmp: &TempPath, first: ExitOrigin) -> World {
    let ghost = super::decision(GhostRoute::Memory, Some("A"));
    let session = GhostSession::for_test(None, ghost.dir.clone());
    super::world_with(tmp, ghost, Some(session), Some(first))
}

/// 記憶を書けなかった終わり（出所 `MemoryWriteFailed`）: 途中の「記憶を書けない」
/// 告知を組み、終了コードは 1、印は消す（降ろす手順は正規の道を通り、ゴーストは落ちていない）。
#[test]
fn memory_write_failed_exit_alerts_running_and_exits_nonzero() {
    let tmp = TempPath::under_target("mark-write-failed");
    let failure = PersistFailure {
        scope: PersistScope::Ghost,
        dir: Some(tmp.child("ghost-profile")),
        keys: vec![PersistKey::BootCount],
        cause: PersistFailureCause::Io("アクセスが拒否されました。".to_owned()),
    };
    let mut world = world_with(&tmp, ExitOrigin::MemoryWriteFailed(failure.clone()));
    let after = after_run(&mut world);
    let verdict = after
        .mark
        .as_ref()
        .map(|m| session_mark_verdict(m.first.as_ref(), m.argv_session, m.logsink_fallback, true));
    let code_nonzero = finish_after_run(Ok(()), after.fault, || Ok(())).is_err();
    assert_eq!(
        (after.scene, verdict, code_nonzero),
        (
            Some(AlertScene::MemoryWrite {
                failure,
                moment: WriteMoment::Running
            }),
            Some(MarkVerdict::Clear),
            true
        ),
        "記憶を書けなかった終わりが崩れた（途中の告知・印の判定・終了コード 1）"
    );
}

// ---------------------------------------------------------------------------
// 印の 4 つの形（⑷ は areka-session の `session_mark_tests.rs`）。置き場は普通のファイルにして書けなくする。

/// 最初の出所が `MemoryWriteFailed` か。
fn first_is_write_failed(world: &World) -> bool {
    matches!(
        world.get_resource::<FirstExit>().map(|f| &f.0),
        Some(ExitOrigin::MemoryWriteFailed(_))
    )
}

/// どの席にもゴーストが居ないか（置き場 `GhostSeats` を据えていないのも空）。
fn slot_empty(world: &World) -> bool {
    match (
        world.get_non_send::<GhostSeats>(),
        world.get_resource::<GhostSeatIndex>(),
    ) {
        (Some(seats), Some(index)) => seats.in_boot_order(index).next().is_none(),
        _ => true,
    }
}

/// ⑴ 起動の時点（由来 `Plain`）・⑵ 前回の印が残る起動（由来 `Halted`）で印を書けない
/// → `boot_first_ghost` が App・起動中の印の失敗を返し、ゴーストを起こさない（置き場が空）。
/// 作り口は据えていないので、起こしに進めば panic で赤になる。
#[test]
fn boot_mark_unwritable_does_not_boot_for_plain_and_halted() {
    let origins = [
        areka_kanade::BootOrigin::Plain,
        areka_kanade::BootOrigin::Halted {
            ghost_name: "落ちたゴースト".to_owned(),
        },
    ];
    for origin in origins {
        let tmp = TempPath::under_target("mark-write-boot");
        let mut world = world_with(&tmp, ExitOrigin::Escape);
        seat_slot_for_test(&mut world, None);
        let (cfg, ghost, balloon, app) = {
            let ctx = world.resource::<BootContext>();
            (
                ctx.startup.cfg.clone(),
                ctx.startup.ghost.clone(),
                ctx.startup.balloon.clone(),
                ctx.app_profile_dir.clone(),
            )
        };
        unwritable(&app);
        let descript = areka_session::ghost_session::StartupDescriptValues {
            scopes: vec![0, 1],
            author_dpi: areka_placement::AuthorDpi::DEFAULT,
            zorder_raw: None,
            default_surfaces: areka_placement::DefaultSurfaces::builtin(),
        };
        let label = format!("{origin:?}");
        let boot = super::boot_first_ghost(&mut world, &cfg, origin, &descript, &ghost, &balloon);
        let failure = boot.expect_err(&format!("{label}: 印を書けない起動は失敗を返す"));
        assert_eq!(
            (
                failure.scope,
                failure.keys.contains(&PersistKey::LastRunning),
                slot_empty(&world)
            ),
            (PersistScope::App, true, true),
            "{label}: (スコープ・起動中の印の key・置き場が空)"
        );
    }
}

/// ⑶ 定常の名簿の書き込みが失敗 → その場で最初の出所が `MemoryWriteFailed`・予約が無い／
/// 切替の降ろした直後に書けない → 切替先を起こさず同じ。
#[test]
fn switch_marks_unwritable_end_with_write_failed_and_no_reservation() {
    use crate::sample_test_support::switch_rig;
    use areka_interface::switch_in_flight::{SwitchInFlight, SwitchStage, WelcomeAttempt};
    use areka_session::ghost_switch::{on_notice, switch_to};
    use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};

    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script("\\0A\\e"))),
    )]);
    rig.wire_app_memory();
    rig.boot("A");
    let app = rig.app_dir();
    let publisher = publisher_of(&rig.world);
    publisher.barrier().expect("起動の書き込みが済む");

    // 定常の名簿の書き込みは UI スレッドから直に書くので、汲み出しを待たずに終わる。
    unwritable(&app);
    rig.world
        .put_first_seat_map(reservation(SwitchStage::Welcoming {
            attempt: WelcomeAttempt::Target,
        }));
    on_notice(
        &mut rig.world,
        GhostSeatId::FIRST,
        areka_kanade::KanadeNotice::Steady,
    );
    publisher.barrier().expect("記憶の書き手は生きている");
    let before_drain = first_is_write_failed(&rig.world);
    rig.world.run_schedule(wintf::ecs::Update);
    assert_eq!(
        (
            before_drain,
            first_is_write_failed(&rig.world),
            rig.world.first_seat_map::<SwitchInFlight>().is_some()
        ),
        (true, true, false),
        "定常の印: (汲み出しの前の出所・汲み出しの後の出所・予約)"
    );

    // 降ろした直後（直）: 書ける置き場で降ろしてから書けなくする。
    writable(&app);
    assert!(rig.shutdown(), "A を降ろせる");
    rig.world.remove_resource::<FirstExit>();
    unwritable(&app);
    rig.world
        .put_first_seat_map(reservation(SwitchStage::SendOff));
    switch_to(
        &mut rig.world,
        GhostSeatId::FIRST,
        areka_kanade::ChangeHandoff { script: None },
    );
    assert_eq!(
        (
            first_is_write_failed(&rig.world),
            rig.world.first_seat_map::<SwitchInFlight>().is_some(),
            slot_empty(&rig.world)
        ),
        (true, false, true),
        "降ろした直後: (出所・予約・置き場が空＝切替先を起こさない)"
    );
}
