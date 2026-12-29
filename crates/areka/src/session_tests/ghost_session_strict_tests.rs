//! 厳格な起動の入口と起動入力の作り口の決定論テスト。

use areka_kanade::{BootOrigin, ChangedFrom};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest;
use areka_session::ghost_seats_test_support::{ghost_for_test, seat_for_test, session_for_test};
use areka_session::ghost_session::SeatedSession;

use crate::menu::MenuWiring;
use areka_input::MouseWiring;
use areka_interface::seat_current::BalloonDecision;
use areka_interface::seat_current::ConfigInputs;
use areka_interface::seat_current::GhostDecision;
use areka_interface::seat_current::{BalloonRoute, GhostRoute};
use areka_session::ghost_session::*;
use bevy_ecs::world::World;
use log_capture_kit::capture;
use std::path::PathBuf;

/// 結線が成立しない入力（ゴーストの根もバルーンの根も実在しない）。`wire_runtime` は資産の
/// 組立で失敗し World に触れない。fallback の腕へ倒れれば LogSink の起動が試みられ、その起点
/// 不在が `warn!` で残る。
fn unwirable_inputs() -> GhostBootInputs {
    GhostBootInputs {
        wiring: areka_runtime::RuntimeInputs {
            ghost_root: PathBuf::from("ghost_session_strict_tests/無い/ghost"),
            balloon_root: PathBuf::from("ghost_session_strict_tests/無い/balloon"),
            shiori: areka_ghost::ShioriWiring::Helper {
                helper_dir: PathBuf::from("ghost_session_strict_tests/使わない/helper"),
            },
            ticker: areka_ghost::TickerMode::Disabled,
            app_profile_dir: None,
            boot_origin: BootOrigin::Plain,
            roots: None,
        },
        helper_dir: PathBuf::from("ghost_session_strict_tests/使わない/helper"),
        modules: areka_session::boot_request::ModulePolicy::Load,
    }
}

fn decisions() -> (StartupDescriptValues, GhostDecision, BalloonDecision) {
    (
        StartupDescriptValues {
            scopes: vec![0, 1],
            author_dpi: areka_placement::AuthorDpi::DEFAULT,
            zorder_raw: None,
            default_surfaces: areka_placement::DefaultSurfaces::builtin(),
        },
        GhostDecision {
            route: GhostRoute::Switched,
            dir: PathBuf::from("ghost_session_strict_tests/無い/ghost"),
            folder: None,
        },
        BalloonDecision {
            route: BalloonRoute::Argv,
            dir: PathBuf::from("ghost_session_strict_tests/無い/balloon"),
            folder: None,
        },
    )
}

/// fallback の腕（LogSink の起動）を試みた証の `event` 欄（成立の `info!`・起点不在の `warn!`・その他の失敗の `error!`）。
fn fallback_attempts(events: &[log_capture_kit::CapturedEvent]) -> usize {
    events
        .iter()
        .filter(|e| {
            matches!(
                e.field_str("event"),
                Some(
                    "fallback_boot_wired_off"
                        | "fallback_boot_origin_missing"
                        | "fallback_boot_failed"
                )
            )
        })
        .count()
}

/// 厳格な入口: 結線が成立しなければ `Err` を返し、fallback の骨格を起こさない。
///
/// 対照として同じ入力を通常の入口（[`boot_ghost`]）へ通すと fallback の腕へ倒れ、
/// LogSink の起動を試みた記録が 1 件残る——厳格な入口ではそれが 0 件で、結線ありの腕が挿す
/// 窓ごとの状態（マウス・メニュー）も World に無い。判定は集めてから 1 回。
#[test]
fn strict_boot_returns_err_without_falling_back() {
    let (descript, ghost, balloon) = decisions();

    let mut strict_world = World::new();
    crate::menu::register_notices(&mut strict_world);
    let (strict, strict_events) = capture(|| {
        boot_ghost_strict(
            &mut strict_world,
            GhostSeatId::FIRST,
            unwirable_inputs(),
            &descript,
            &ghost,
            &balloon,
        )
    });
    areka_runtime::layer_notice_drain::drain_layer_notices(&mut strict_world);
    let strict_is_err = matches!(strict, Err(BootWiringFailed));
    let strict_state = (
        strict_world.first_seat_map::<MouseWiring>().is_some(),
        strict_world.contains_non_send::<crate::menu::PendingSeatMenu>()
            || strict_world.first_seat_map::<MenuWiring>().is_some(),
    );

    let mut lenient_world = World::new();
    let (lenient, lenient_events) = capture(|| {
        boot_ghost(
            &mut lenient_world,
            unwirable_inputs(),
            &descript,
            &ghost,
            &balloon,
        )
    });
    let lenient_has_runtime = lenient.ghost.kanade().is_some();
    // 置き場（NonSend）へ置いて読み返す。実行系が無くても起動に渡した根は読める。
    seat_for_test(&mut lenient_world, lenient);
    let slot_dir = ghost_for_test(&lenient_world).map(|s| s.ghost_dir().to_path_buf());

    assert_eq!(
        (
            strict_is_err,
            fallback_attempts(&strict_events),
            strict_state,
            fallback_attempts(&lenient_events),
            lenient_has_runtime,
            slot_dir,
        ),
        (
            true,
            0,
            (false, false),
            1,
            false,
            Some(PathBuf::from("ghost_session_strict_tests/無い/ghost")),
        ),
        "厳格な入口が失敗を返さない／fallback へ倒れた（厳格の Err・厳格の fallback の記録・\
         厳格の窓ごとの状態 (マウス, メニュー)・対照の fallback の記録・対照の実行系・置き場の根）: \
         strict={strict_events:?} lenient={lenient_events:?}"
    );
}

/// 作り口（[`GhostBootInputsSource`]）に渡した由来が、起動の結線の入力（`RuntimeInputs`）へ
/// そのまま載る。本番の組み立て（[`GhostBootInputs::production`]）を閉じた作り口で、
/// 3 つの由来をそれぞれ通す。
#[test]
fn origin_given_to_source_reaches_wiring_inputs() {
    let helper_dir = PathBuf::from("ghost_session_strict_tests/使わない/helper");
    let source = GhostBootInputsSource(Box::new(move |cfg, origin| {
        // 置き場は `None`（本物の環境で置き場を決めない）。
        GhostBootInputs::production(
            cfg,
            helper_dir.clone(),
            origin,
            None,
            areka_session::boot_request::ModulePolicy::Load,
        )
    }));
    let cfg = ConfigInputs {
        ghost_root: PathBuf::from("ghost_session_strict_tests/ghost/B"),
        balloon_root: PathBuf::from("ghost_session_strict_tests/balloon/b"),
    };
    let origins = vec![
        BootOrigin::Plain,
        BootOrigin::ChangedFrom(ChangedFrom {
            sakura_name: "さくら".to_owned(),
            script: "\\0またね\\e".to_owned(),
            name: "A".to_owned(),
            dir: "C:/root/ghost/A".to_owned(),
        }),
        BootOrigin::Halted {
            ghost_name: "A".to_owned(),
        },
    ];

    let carried: Vec<BootOrigin> = origins
        .iter()
        .map(|origin| (source.0)(&cfg, origin.clone()).wiring.boot_origin)
        .collect();

    assert_eq!(carried, origins, "作り口に渡した由来が結線の入力へ載らない");
}

/// LogSink へ倒れた旗: 旗が立つのは fallback の腕だけで、倒れた先の
/// 起動の成否を問わない。結線ありの腕（切替の経路と同じ `boot_wired`）とテスト用の組み立ては偽。
///
/// 倒れた先が成功する形は、ゴーストの根は本物・バルーンの根だけが無い入力で作る（結線は資産の
/// 組立で失敗し、LogSink の起動は mount が通るので成功する。SHIORI は使わない helper の経路で
/// 接続に失敗し、kanade は非同期に止まる）。このとき LogSink の腕の実行系の記憶の書き手は、結線の
/// 入力の App スコープの置き場へ「最後に使ったゴースト」を書かない（App の範囲は席の名簿が書く）。
/// 書き込みは降ろすときに反映されるので、降ろした後に読む。
///
/// # 非空虚性
/// fallback の腕で旗を立てないと 1・2 番目が偽で赤。起動の直後の記憶が App の範囲を書くと、結線の
/// 入力の置き場の読み返しが `Some` で赤。
#[test]
fn logsink_arm_sets_fallback_flag_and_uses_wiring_app_dir() {
    use crate::sample_test_support::switch_rig;
    use areka_session::boot_resolve::read_last_ghost;
    use areka_session::ghost_switch_test_support::{BALLOON, FakeShiori};

    let (descript, ghost, balloon) = decisions();

    // 倒れた先も失敗する形（根がどちらも無い）。
    let mut failed_world = World::new();
    let failed = boot_ghost(
        &mut failed_world,
        unwirable_inputs(),
        &descript,
        &ghost,
        &balloon,
    );
    let failed_flag = (
        failed.seated.logsink_fallback(),
        failed.ghost.runtime().is_some(),
    );

    // 倒れた先が成功する形（バルーンの根だけが無い）。
    let mut rig = switch_rig(vec![("A", FakeShiori::ConnectFail)]);
    let app = rig.root.dir().join("fallback-app-profile");
    let ghost_a = GhostDecision {
        route: GhostRoute::Memory,
        dir: rig.root.ghost_dir("A"),
        folder: Some("A".to_owned()),
    };
    let balloon_missing = BalloonDecision {
        route: BalloonRoute::Companion,
        dir: rig.root.dir().join("balloon").join("無い"),
        folder: Some(BALLOON.to_owned()),
    };
    let inputs = GhostBootInputs {
        wiring: areka_runtime::RuntimeInputs {
            ghost_root: ghost_a.dir.clone(),
            balloon_root: balloon_missing.dir.clone(),
            shiori: areka_ghost::ShioriWiring::Helper {
                helper_dir: PathBuf::from("ghost_session_strict_tests/使わない/helper"),
            },
            ticker: areka_ghost::TickerMode::Disabled,
            app_profile_dir: Some(app.clone()),
            boot_origin: BootOrigin::Plain,
            roots: None,
        },
        helper_dir: PathBuf::from("ghost_session_strict_tests/使わない/helper"),
        modules: areka_session::boot_request::ModulePolicy::Load,
    };
    let fallen = boot_ghost(
        &mut rig.world,
        inputs,
        &descript,
        &ghost_a,
        &balloon_missing,
    );
    let fallen_flag = (
        fallen.seated.logsink_fallback(),
        fallen.ghost.runtime().is_some(),
    );
    seat_for_test(&mut rig.world, fallen);
    let down = rig.shutdown();

    // 結線ありの腕（切替と同じ経路・同じ土台で起こし直す）とテスト用の組み立て。
    rig.boot("A");
    let wired_flag = session_for_test(&rig.world).map(SeatedSession::logsink_fallback);
    let wired_down = rig.shutdown();
    let for_test = GhostSession::for_test(None, PathBuf::from("ghost_session_strict_tests/ghost"))
        .seated
        .logsink_fallback();

    assert_eq!(
        (
            failed_flag,
            fallen_flag,
            down,
            read_last_ghost(&app),
            wired_flag,
            wired_down,
            for_test,
        ),
        (
            (true, false),
            (true, true),
            true,
            None,
            Some(false),
            true,
            false,
        ),
        "LogSink へ倒れた旗か倒れた先の App スコープの置き場が崩れた（倒れた先も失敗 (旗, 実行系)・\
         倒れた先は成功 (旗, 実行系)・降ろせた・結線の入力の置き場の最後のゴースト・結線ありの旗・\
         降ろせた・テスト用の組み立ての旗）"
    );
}
