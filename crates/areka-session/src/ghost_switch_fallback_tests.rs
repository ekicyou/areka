//! 切替先を起こす・既定へ戻す・致命で終える判断の決定論テスト。
//!
//! 実ゴーストは起こさない。

use crate::ghost_seats_test_support::seat_for_test;
use crate::ghost_seats_test_support::{first_seat, session_for_test};
use areka_ghost::BasewareRoot;
use areka_kanade::{ChangeHandoff, ShioriFaultKind};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use bevy_ecs::world::World;
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;
use wintf::AppExit;

use super::*;
use crate::boot_resolve::boot_resolve_tests::count_event;
use crate::ghost_session::GhostSession;
use areka_interface::boot_context::BootContext;
use areka_interface::exit::{ExitOrigin, FirstExit};
use areka_interface::seat_current::{
    BalloonDecision, BalloonRoute, ConfigInputs, CurrentGhost, GhostDecision, GhostRoute,
};
use areka_interface::switch_in_flight::{PrevGhost, SwitchStage, SwitchTarget};

/// 根に `folders` のゴーストを組む（`ghost/<名>/ghost/master/descript.txt` だけ）。
pub(super) fn root_with(tmp: &TempPath, folders: &[&str]) -> BasewareRoot {
    for folder in folders {
        let master = tmp.child("ghost").join(folder).join("ghost").join("master");
        std::fs::create_dir_all(&master).expect("フォルダを組む");
        std::fs::write(
            master.join("descript.txt"),
            format!("charset,UTF-8\nname,{folder}\n"),
        )
        .expect("descript");
    }
    BasewareRoot::new(tmp.path().to_path_buf())
}

/// 今のゴーストを `A` とし、`target` への切替の予約（送り出しの段）と置き場（降ろすものの無い中身）と
/// 終了の受け口を据えた World。起動入力の作り口は据えない。
pub(super) fn switching_world(root: &BasewareRoot, target: &str) -> World {
    let mut world = World::new();
    world.insert_non_send(AppExit::new());
    world.insert_resource(BootContext {
        roots: areka_ghost::BasewareRoots::single(root.dir().to_path_buf()),
        roots_origin: areka_interface::boot_context::RootsOrigin::EnvVar,
        app_profile_dir: root.dir().join("profile"),
        helper_dir: root.dir().join("helper"),
        argv_session: false,
        modules: areka_interface::boot_context::ModulePolicy::Load,
        startup: CurrentGhost {
            cfg: ConfigInputs {
                ghost_root: root.ghost_dir("A"),
                balloon_root: root.balloon_dir("StayseeBalloon"),
            },
            ghost: GhostDecision {
                route: GhostRoute::Memory,
                dir: root.ghost_dir("A"),
                folder: Some("A".to_owned()),
            },
            balloon: BalloonDecision {
                route: BalloonRoute::Default,
                dir: root.balloon_dir("StayseeBalloon"),
                folder: Some("StayseeBalloon".to_owned()),
            },
        },
    });
    seat_for_test(
        &mut world,
        GhostSession::for_test(None, root.ghost_dir("A")),
    );
    world.put_first_seat_map(SwitchInFlight {
        target: SwitchTarget {
            dir: root.ghost_dir(target),
            folder: target.to_owned(),
            name: target.to_owned(),
            sakura_name: None,
        },
        prev: PrevGhost {
            dir: root.ghost_dir("A"),
            name: Some("A".to_owned()),
            sakura_name: None,
            shell_folder: String::new(),
        },
        stage: SwitchStage::SendOff,
        boot_event: None,
        copy: areka_interface::switch_in_flight::SwitchCopy::None,
    });
    world
}

/// 致命で終えた形: 終了の指示・最初の出所が「既定ゴーストへ戻せなかった」（内部の失敗）・予約なし・
/// 告知 0 件・`ghost_switch_fatal` が `error!` で 1 件。
fn assert_fatal(world: &World, events: &[CapturedEvent]) {
    let origin = world.get_resource::<FirstExit>().map(|f| f.0.clone());
    assert!(
        matches!(
            &origin,
            Some(ExitOrigin::GhostFallbackFailed(f)) if f.kind == ShioriFaultKind::Internal
        ),
        "最初の出所: {origin:?}"
    );
    assert_eq!(
        (
            world.non_send::<AppExit>().is_requested(),
            world.first_seat_map::<SwitchInFlight>().is_some(),
            count_event(events, "alert"),
        ),
        (true, false, 0),
        "(終了の指示・予約・告知): {events:?}"
    );
    let fatal: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("ghost_switch_fatal"))
        .collect();
    assert_eq!(fatal.len(), 1, "ghost_switch_fatal は 1 件: {events:?}");
    assert_eq!(fatal[0].level, tracing::Level::ERROR);
}

/// 既定ゴーストが目録に無い根で既定へ戻す → 致命（終了の指示・出所・告知なし）。
#[test]
fn switch_to_default_without_default_ghost_is_fatal() {
    let tmp = TempPath::new("ghost-switch-no-default");
    let root = root_with(&tmp, &["A", "B"]);
    let mut world = switching_world(&root, "B");

    let ((), events) = capture(|| switch_to_default(&mut world, GhostSeatId::FIRST, "B"));

    assert_fatal(&world, &events);
}

/// 作り口の無い World で切替先（既定でない）を起こす → `no_context`・`boot_failed` の上で既定へ戻す
/// 経路へ入り、既定も同じ理由で起こせず致命。既定へ戻す試みはちょうど 1 回（窓を閉じるのも
/// 切替先と既定の 2 回）で、致命の理由には落ちたゴーストの名前が載る。
/// 降ろした所要 ms は置き場に居た 1 体の分だけ残る。
#[test]
fn switch_to_without_inputs_source_falls_back_to_default() {
    let tmp = TempPath::new("ghost-switch-no-source");
    let root = root_with(&tmp, &["A", "B", crate::boot_resolve::DEFAULT_GHOST_FOLDER]);
    let mut world = switching_world(&root, "B");

    let ((), events) = capture(|| {
        switch_to(
            &mut world,
            GhostSeatId::FIRST,
            ChangeHandoff { script: None },
        )
    });

    assert_eq!(
        (
            count_event(&events, "ghost_switch_down_ms"),
            count_event(&events, "ghost_switch_no_context"),
            count_event(&events, "ghost_switch_boot_failed"),
            count_event(&events, "windows_closed_for_restart"),
            count_event(&events, "ghost_switch_booted"),
            (first_seat(&world).is_some() && session_for_test(&world).is_none()),
        ),
        (1, 2, 2, 2, 0, true),
        "(降ろした ms・文脈なし・起動の失敗・窓を閉じた・起動・置き場は空): {events:?}"
    );
    assert!(
        events
            .iter()
            .filter(|e| e.field_str("event") == Some("ghost_switch_no_context"))
            .all(|e| e.level == tracing::Level::ERROR),
        "no_context は error!: {events:?}"
    );
    assert_fatal(&world, &events);
    let reason = match &world.resource::<FirstExit>().0 {
        ExitOrigin::GhostFallbackFailed(f) => f.reason.clone(),
        other => panic!("最初の出所: {other:?}"),
    };
    assert!(
        reason.contains("落ちたゴースト: B"),
        "致命の理由に落ちた名前: {reason}"
    );
}

/// 切替先が既定ゴーストで同期の失敗 → 既定へ戻す経路へ入らず（`no_context` は 1 件のまま）致命。
#[test]
fn switch_to_default_ghost_failure_is_fatal_without_retry() {
    let tmp = TempPath::new("ghost-switch-target-default");
    let root = root_with(&tmp, &["A", crate::boot_resolve::DEFAULT_GHOST_FOLDER]);
    let mut world = switching_world(&root, crate::boot_resolve::DEFAULT_GHOST_FOLDER);

    let ((), events) = capture(|| {
        switch_to(
            &mut world,
            GhostSeatId::FIRST,
            ChangeHandoff { script: None },
        )
    });

    assert_eq!(
        count_event(&events, "ghost_switch_no_context"),
        1,
        "既定へ戻す試みをしない: {events:?}"
    );
    assert_fatal(&world, &events);
}

/// 降ろした直後の記憶: 前のゴーストを降ろし終えた直後に名簿を 1 回だけ書き
/// 最後のゴースト＝既定・印＝切替先にし、既定への戻しと致命はそれに触れない（印は切替先のまま）。
/// argv で始まったプロセスでは名簿が App の範囲に触れず、前から在った印はそのまま残る。
#[test]
fn switch_to_records_drop_once_and_fallback_keeps_it() {
    let run = |argv_session: bool| {
        let tmp = TempPath::new("ghost-switch-drop-record");
        let root = root_with(&tmp, &["A", "B", crate::boot_resolve::DEFAULT_GHOST_FOLDER]);
        let mut world = switching_world(&root, "B");
        let profile = world.resource::<BootContext>().app_profile_dir.clone();
        if argv_session {
            world.resource_mut::<BootContext>().argv_session = true;
            world.remove_resource::<crate::seat_roster::SeatRoster>();
            std::fs::remove_dir_all(&profile).expect("据えたときの記憶を消す");
        }
        crate::boot_resolve::seed_session_mark(&profile, "A").expect("前から在る印を書く");

        let ((), events) = capture(|| {
            switch_to(
                &mut world,
                GhostSeatId::FIRST,
                ChangeHandoff { script: None },
            )
        });

        (
            count_event(&events, "roster_written"),
            crate::boot_resolve::read_last_ghost(&profile),
            crate::boot_resolve::read_session_mark(&profile),
        )
    };
    let default = Some(crate::boot_resolve::DEFAULT_GHOST_FOLDER.to_owned());
    assert_eq!(
        [run(false), run(true)],
        [
            (1, default, Some("B".to_owned())),
            (0, None, Some("A".to_owned())),
        ],
        "(降ろした直後の記録の件数・最後のゴースト・印) を ふつう・argv の順に"
    );
}

/// `switching_world` に起動入力の作り口（呼ばれない）と、`folders` のゴーストが動いているほかの席を足す。
fn with_other_seats(world: &mut World, root: &BasewareRoot, folders: &[&str]) -> Vec<GhostSeatId> {
    use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
    world.insert_non_send(crate::ghost_session::GhostBootInputsSource::Replaced(
        Box::new(|_, _, _| panic!("窓を開く前に断るので起動入力は作らない")),
    ));
    folders
        .iter()
        .map(|folder| {
            let (kanade, _kanade_rx) = std::sync::mpsc::channel();
            let (_notice_tx, notices) = std::sync::mpsc::channel();
            add_seat_for_test(
                world,
                SeatFixture {
                    name: (*folder).to_owned(),
                    sakura_name: String::new(),
                    ghost_dir: root.ghost_dir(folder),
                    kanade,
                    notices,
                    scopes: vec![0],
                },
            )
        })
        .collect()
}

/// 起こす時点の二重の断り（`ghost_switch_boot_refused`）の (席・ゴースト・ほかの席・理由・warn か)。
fn boot_refusals(events: &[CapturedEvent]) -> Vec<(String, String, String, String, bool)> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some("ghost_switch_boot_refused"))
        .map(|e| {
            (
                e.field("seat").unwrap_or_default().to_owned(),
                e.field("ghost").unwrap_or_default().to_owned(),
                e.field("other_seat").unwrap_or_default().to_owned(),
                e.field_str("reason").unwrap_or_default().to_owned(),
                e.level == tracing::Level::WARN,
            )
        })
        .collect()
}

/// 切替先が起こす時点でほかの席で動いていれば、窓を開かずに断って既定へ 1 回戻す（既定は起こす段へ進む）。
#[test]
fn switch_target_running_elsewhere_at_boot_falls_back_to_default_once() {
    let tmp = TempPath::new("ghost-switch-target-elsewhere");
    let root = root_with(&tmp, &["A", "B", crate::boot_resolve::DEFAULT_GHOST_FOLDER]);
    let mut world = switching_world(&root, "B");
    let others = with_other_seats(&mut world, &root, &["B"]);

    let ((), events) = capture(|| {
        switch_to(
            &mut world,
            GhostSeatId::FIRST,
            ChangeHandoff { script: None },
        )
    });

    let tried: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("ghost_switch_boot_failed"))
        .map(|e| e.field("ghost").unwrap_or_default().to_owned())
        .collect();
    assert_eq!(
        (
            boot_refusals(&events),
            tried,
            count_event(&events, "ghost_switch_default_elsewhere"),
        ),
        (
            vec![(
                GhostSeatId::FIRST.to_string(),
                "B".to_owned(),
                others[0].to_string(),
                "running_in_other_seat".to_owned(),
                true,
            )],
            vec![crate::boot_resolve::DEFAULT_GHOST_FOLDER.to_owned()],
            0,
        ),
        "(断りの記録・起こせなかったゴーストの順・既定がほかに居る): {events:?}"
    );
}

/// 切替先も既定もほかの席で動いていれば、既定を起こさずに席を降ろす（アプリは終えない）。
#[test]
fn switch_target_and_default_running_elsewhere_take_the_seat_down() {
    let tmp = TempPath::new("ghost-switch-both-elsewhere");
    let default = crate::boot_resolve::DEFAULT_GHOST_FOLDER;
    let root = root_with(&tmp, &["A", "B", default]);
    let mut world = switching_world(&root, "B");
    with_other_seats(&mut world, &root, &["B", default]);

    let ((), events) = capture(|| {
        switch_to(
            &mut world,
            GhostSeatId::FIRST,
            ChangeHandoff { script: None },
        )
    });

    assert_eq!(
        (
            boot_refusals(&events).len(),
            count_event(&events, "ghost_switch_default_elsewhere"),
            count_event(&events, "ghost_switch_booted"),
            world
                .resource::<areka_placement::seat::GhostSeatIndex>()
                .entity(GhostSeatId::FIRST)
                .is_some(),
            world.non_send::<AppExit>().is_requested(),
        ),
        (1, 1, 0, false, false),
        "(断り・既定がほかに居る・起動・A の席が残る・終了の指示): {events:?}"
    );
}

/// 入れ先を守る World で既定へ戻す（同梱の既定ゴーストは入れ先にだけ在り、書ける根は入れ先の外）。`blocked` なら写しを失敗させる。
/// 返すのは（World・記録・写し先・入れ先の木が変わらなかったか）。
fn fall_back_sealed(
    tmp: &TempPath,
    user_tmp: &TempPath,
    blocked: bool,
    readonly: bool,
) -> (World, Vec<CapturedEvent>, std::path::PathBuf, bool) {
    use crate::readonly::tests::tree;
    let default = crate::boot_resolve::DEFAULT_GHOST_FOLDER;
    let root = root_with(tmp, &["A", "B", default]);
    let install = tmp.child("ghost");
    let user = user_tmp.child("user");
    std::fs::create_dir_all(&user).unwrap();
    if blocked {
        std::fs::write(user.join("ghost"), "x").unwrap();
    }
    let mut world = switching_world(&root, "B");
    world.resource_mut::<BootContext>().roots = areka_ghost::BasewareRoots::new(vec![
        BasewareRoot::user_root(user.clone(), false),
        root.clone(),
    ]);
    world.insert_resource(crate::package::InstallSide::Sealed {
        dir: root.dir().to_path_buf(),
    });
    if readonly {
        world.insert_resource(crate::readonly::ReadOnlyRun);
    }
    let before = tree(&install);
    let ((), events) = capture(|| switch_to_default(&mut world, GhostSeatId::FIRST, "B"));
    let kept = tree(&install) == before;
    (world, events, user.join("ghost").join(default), kept)
}

fn boot_dirs(events: &[CapturedEvent]) -> Vec<String> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some("ghost_switch_boot_failed"))
        .map(|e| e.field("dir").unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn a_refused_copy_of_the_default_ghost_is_fatal_without_booting_it() {
    let tmp = TempPath::under_target("ghost-switch-default-refused");
    let user = TempPath::under_target("ghost-switch-default-refused-user");
    let (world, events, _, kept) = fall_back_sealed(&tmp, &user, true, false);

    assert_eq!(boot_dirs(&events), Vec::<String>::new(), "{events:?}");
    assert_eq!(count_event(&events, "user_data_copy_failed"), 1);
    assert_eq!(count_event(&events, "install_folder_refused"), 1);
    assert!(kept, "入れ先の木は変わらない");
    assert_fatal(&world, &events);
    let ExitOrigin::GhostFallbackFailed(fault) = &world.resource::<FirstExit>().0 else {
        panic!("既定へ戻せなかった終わりになる");
    };
    assert!(fault.reason.contains("を起こせなかった"), "{fault:?}");
}

/// 起動入力の作り口が無いので起こす試みは倒れ、その `dir` が起こそうとしたフォルダを答える。
#[test]
fn the_default_ghost_boots_from_the_copy_when_sealed_and_from_the_original_when_readonly() {
    let tmp = TempPath::under_target("ghost-switch-default-copied");
    let user = TempPath::under_target("ghost-switch-default-copied-user");
    let (_, events, copied, kept) = fall_back_sealed(&tmp, &user, false, false);
    assert_eq!(boot_dirs(&events), [copied.display().to_string()]);
    assert!(kept);

    let tmp = TempPath::under_target("ghost-switch-default-readonly");
    let user = TempPath::under_target("ghost-switch-default-readonly-user");
    let (_, events, copied, kept) = fall_back_sealed(&tmp, &user, false, true);
    let bundled = tmp
        .child("ghost")
        .join(crate::boot_resolve::DEFAULT_GHOST_FOLDER);
    assert_eq!(boot_dirs(&events), [bundled.display().to_string()]);
    assert!(!copied.exists() && kept, "写しは 1 つもできない");
    assert_eq!(count_event(&events, "install_folder_refused"), 0);
}
