//! ゴースト切替の起こし方に読み直しの由来を通す兄弟テスト。
//!
//! 切替の土台（[`SwitchRig`]）の上で、読み直しの窓口・切替・kanade・偽の SHIORI を本物の経路で通す。

use areka_interface::reload_in_flight::{ReloadInFlight, ReloadOrigin, ReloadStage, ReloadTarget};
use areka_interface::seat_ghost::seat_kanade;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use areka_placement::seat_windows::SeatStateForTest as _;
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::SwitchVerdict;
use super::boot_event_tests::{self, a_rebooted, default_rebooted, request_switch_to_a};
use crate::boot_resolve::boot_resolve_tests::count_event;
use crate::ghost_session::shell_balloon_switch_session_lap_test_support::kinds;
use crate::ghost_switch_test_support::{
    FakeShiori, SwitchRig, standard_script, with_boot_default_positions,
};
use crate::reload::{ReloadRequest, ReloadVerdict, request_reload};
use areka_interface::switch_in_flight::SwitchInFlight;
use areka_runtime::reload_args::DescriptNotes;
use areka_runtime::spine::RecordedCall;

/// A の台本（`OnGhostChanged` には台本で応える＝`OnBoot` へ続かない）。
fn a_script() -> FakeShiori {
    FakeShiori::Scripted(Box::new(|| {
        standard_script(r"\0A\e")
            .get("OnGhostChanged", Ok(Some(r"\0A\e".to_owned())))
            .get("OnGhostChanging", Ok(None))
    }))
}

/// [`a_script`] の A を起こして定常に着かせる（起動記録を置く＝`OnFirstBoot` を飛ばす）。
fn running_a() -> SwitchRig {
    boot_event_tests::running_a(vec![("A", a_script())])
}

/// `target` の読み直しを台本の出どころで頼む。
fn reload(rig: &mut SwitchRig, target: ReloadTarget) -> ReloadVerdict {
    request_reload(
        &mut rig.world,
        GhostSeatId::FIRST,
        ReloadRequest {
            target,
            origin: ReloadOrigin::Script,
            notes: DescriptNotes::default(),
        },
    )
}

/// `folder` の次の起動の根を実在しない場所へ向けて、起こし直しを同期で失敗させる。
fn break_boot(rig: &mut SwitchRig, folder: &'static str) {
    use crate::ghost_session::GhostBootInputsSource;

    let original = rig
        .world
        .remove_non_send::<GhostBootInputsSource>()
        .expect("作り口が据わっている")
        .into_replaced();
    rig.world
        .insert_non_send(GhostBootInputsSource::Replaced(Box::new(
            move |cfg: &areka_interface::seat_current::ConfigInputs, origin, modules| {
                let mut inputs = original(cfg, origin, modules);
                if cfg.ghost_root.ends_with(folder) {
                    inputs.wiring.ghost_root = cfg.ghost_root.join("実在しない根");
                }
                inputs
            },
        )));
}

/// `reload_failed` の理由（記録の順）。
fn reload_reasons(events: &[CapturedEvent]) -> Vec<Option<String>> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some("reload_failed"))
        .map(|e| e.field_str("reason").map(str::to_owned))
        .collect()
}

/// ghost の読み直しは自分自身への切替の道を通り、降ろす側に `OnGhostChanging`・`OnClose` を、起こす側に
/// 台詞を求める GET を 1 つも送らず、情報の通知（`OnInitialize`・`username`・`basewareversion`）は送る。
/// 終わりの記録は `reload_done` の 1 件で、印は下りる。
///
/// # 非空虚性
/// `switch_to` が由来を上書きしないと、根が `OnGhostChanged` になって赤。`end_switch` が
/// `on_switch_end` を呼ばないと、印が残って待ちが打ち切られ赤。
#[test]
fn a_ghost_reload_reboots_with_no_boot_notice_but_with_the_information_notices() {
    let mut rig = running_a();

    let (flow, events) = capture(|| {
        let verdict = reload(&mut rig, ReloadTarget::Ghost);
        (verdict, rig.pump_talking_until(a_rebooted))
    });
    let calls = rig.calls("A");
    let exited = rig.exit_requested();
    assert!(rig.shutdown());

    assert_eq!(flow, (ReloadVerdict::Accepted, true), "{events:?}");
    assert!(!exited, "終了しない: {events:?}");
    assert_eq!(calls.len(), 2, "A を 1 回起こし直す: {calls:?}");
    let old = kinds(&calls[0]);
    for absent in ["GET OnGhostChanging", "NOTIFY OnClose", "GET OnClose"] {
        assert!(
            old.iter().all(|c| c != absent),
            "降ろす側に {absent}: {old:?}"
        );
    }
    let new = kinds(&calls[1]);
    for absent in ["GET OnBoot", "GET OnGhostChanged", "GET OnFirstBoot"] {
        assert!(
            new.iter().all(|c| c != absent),
            "起こす側に {absent}: {new:?}"
        );
    }
    let boot_prefetch = with_boot_default_positions(["GET username"]);
    assert!(
        new.iter()
            .all(|c| !c.starts_with("GET ") || boot_prefetch.contains(c)),
        "台詞を求める GET が 0 件: {new:?}"
    );
    for present in [
        "NOTIFY OnInitialize",
        "GET username",
        "NOTIFY basewareversion",
    ] {
        assert!(
            new.iter().any(|c| c == present),
            "起こす側に {present}: {new:?}"
        );
    }
    assert_eq!(count_event(&events, "reload_done"), 1, "{events:?}");
    assert_eq!(count_event(&events, "reload_failed"), 0, "{events:?}");
    assert!(ticker_closed(&events) >= 1, "単位を降ろす: {events:?}");
}

/// 印が無い自分自身への切替は `OnGhostChanged` で起きる。
#[test]
fn a_switch_without_the_mark_boots_with_on_ghost_changed() {
    let mut rig = running_a();

    let (flow, events) = capture(|| {
        (
            request_switch_to_a(&mut rig, None),
            rig.pump_talking_until(a_rebooted),
        )
    });
    let calls = rig.calls("A");
    assert!(!rig.exit_requested(), "終了しない: {events:?}");
    assert!(rig.shutdown());

    assert_eq!(flow, (SwitchVerdict::Accepted, true), "{events:?}");
    assert_eq!(calls.len(), 2, "{calls:?}");
    let new = kinds(&calls[1]);
    assert!(new.iter().any(|c| c == "GET OnGhostChanged"), "{new:?}");
    assert_eq!(count_event(&events, "reload_done"), 0, "{events:?}");
}

/// 印があっても進行中の予約が他人のもの（鍵が違う）なら由来は上書きされず `OnGhostChanged` で起き、
/// 印は `reload_failed(overtaken)` を残して下りる。
#[test]
fn a_foreign_switch_under_a_reload_mark_boots_and_drops_the_mark_as_overtaken() {
    let mut rig = running_a();
    rig.world.put_first_seat_map(ReloadInFlight {
        target: ReloadTarget::Ghost,
        origin: ReloadOrigin::Script,
        ghost: "A".to_owned(),
        stage: ReloadStage::Switching {
            reserved: rig.root.dir().join("not-a"),
        },
    });

    let (flow, events) = capture(|| {
        (
            request_switch_to_a(&mut rig, None),
            rig.pump_talking_until(a_rebooted),
        )
    });
    let calls = rig.calls("A");
    assert!(!rig.exit_requested(), "終了しない: {events:?}");
    assert!(rig.shutdown());

    assert_eq!(flow, (SwitchVerdict::Accepted, true), "{events:?}");
    assert_eq!(calls.len(), 2, "{calls:?}");
    let new = kinds(&calls[1]);
    assert!(new.iter().any(|c| c == "GET OnGhostChanged"), "{new:?}");
    assert_eq!(
        reload_reasons(&events),
        [Some("overtaken".to_owned())],
        "{events:?}"
    );
}

/// shiori の読み直しに応える A の台本（`OnDestroy` の NOTIFY に応える）。
fn a_shiori_script() -> FakeShiori {
    FakeShiori::Scripted(Box::new(|| {
        standard_script(r"\0A\e").notify("OnDestroy", Ok(()))
    }))
}

/// 席の窓を閉じた回数（`close_windows_for_restart` が進める）。
fn windows_epoch(rig: &SwitchRig) -> Option<u64> {
    let seat = crate::ghost_seats_test_support::first_seat(&rig.world)?;
    areka_placement::seat_windows::seat_windows_epoch(&rig.world, seat)
}

/// 単位を降ろした印（`GhostSession::shutdown` の ① だけが残す・seriko の join と組）。
///
/// 文面で数えるので、陽性の対を ghost の読み直しのテストに置く。
fn ticker_closed(events: &[CapturedEvent]) -> usize {
    events
        .iter()
        .filter(|e| e.message().contains("loop ticker を Close"))
        .count()
}

/// shiori の読み直し: 窓は閉じられず（席の閉じた回数は不変）、単位は降ろされない
/// （seriko・loop ticker は同じもの）。古い SHIORI は `OnDestroy(reload)` の後に unload され、`OnClose`・
/// `OnGhostChanging` を受けない。新しい SHIORI は `OnInitialize(reload)` で起き、台詞を求める GET は 0。
/// 終わりの記録は `reload_done` の 1 件。
///
/// # 非空虚性
/// `switch_to` が分かれ目を通らないと窓が閉じられ（epoch が進み）、単位の ticker が Close されて赤。
#[test]
fn a_shiori_reload_keeps_the_windows_and_rebuilds_only_the_runtime() {
    let mut rig = boot_event_tests::running_a(vec![("A", a_shiori_script())]);
    let epoch = windows_epoch(&rig);

    let (flow, events) = capture(|| {
        let verdict = reload(&mut rig, ReloadTarget::Shiori);
        (verdict, rig.pump_talking_until(a_rebooted))
    });
    let calls = rig.calls("A");
    let exited = rig.exit_requested();
    let epoch_after = windows_epoch(&rig);
    assert!(
        rig.shutdown(),
        "残った単位を降ろせる（seriko の join が戻る）"
    );

    assert_eq!(flow, (ReloadVerdict::Accepted, true), "{events:?}");
    assert!(!exited, "終了しない: {events:?}");
    assert_eq!(epoch_after, epoch, "窓は閉じられない: {events:?}");
    assert_eq!(ticker_closed(&events), 0, "単位は降ろされない: {events:?}");
    assert_eq!(calls.len(), 2, "SHIORI を 1 回 load し直す: {calls:?}");
    let old = &calls[0];
    let destroy = old.iter().position(|c| {
        matches!(c, RecordedCall::Notify { id, references } if id == "OnDestroy"
            && references.first().map(String::as_str) == Some("reload"))
    });
    let unload = old.iter().position(|c| matches!(c, RecordedCall::Unload));
    assert!(
        matches!((destroy, unload), (Some(d), Some(u)) if d < u),
        "古い SHIORI は OnDestroy(reload) の後に unload: {old:?}"
    );
    let old = kinds(old);
    for absent in ["GET OnGhostChanging", "NOTIFY OnClose", "GET OnClose"] {
        assert!(
            old.iter().all(|c| c != absent),
            "古い側に {absent}: {old:?}"
        );
    }
    let new = &calls[1];
    assert!(
        new.iter().any(|c| matches!(
            c,
            RecordedCall::Notify { id, references } if id == "OnInitialize"
                && references.first().map(String::as_str) == Some("reload")
        )),
        "新しい SHIORI は OnInitialize(Ref0=reload): {new:?}"
    );
    let new = kinds(new);
    let boot_prefetch = with_boot_default_positions(["GET username"]);
    assert!(
        new.iter()
            .all(|c| !c.starts_with("GET ") || boot_prefetch.contains(c)),
        "台詞を求める GET が 0 件: {new:?}"
    );
    assert_eq!(count_event(&events, "reload_done"), 1, "{events:?}");
    assert_eq!(count_event(&events, "reload_failed"), 0, "{events:?}");
}

/// shiori の読み直しは窓の組の帳簿と吸着の出どころを残す:
/// 台本の組の入った帳簿と、台本で向きを変えた印の付いた `AnchorSource` が、読み直しの後も同じ値のまま。
///
/// # 非空虚性
/// 読み直しが `close_windows_for_restart` を通ると帳簿が外れて赤。
#[test]
fn a_shiori_reload_keeps_the_sticky_ledger_and_anchor_source() {
    use areka_placement::follow::AnchorSource;
    use areka_placement::resolver::Anchor;
    use areka_placement::sticky_group_ledger::{
        StickyGroupLedger, apply_set_sticky, seed_sticky_descript,
    };

    let mut rig = boot_event_tests::running_a(vec![("A", a_shiori_script())]);
    seed_sticky_descript(&mut rig.world, GhostSeatId::FIRST, None);
    assert!(apply_set_sticky(
        &mut rig.world,
        GhostSeatId::FIRST,
        &["0".to_owned(), "1".to_owned()]
    ));
    let ledger = rig
        .world
        .first_seat_state::<StickyGroupLedger>()
        .unwrap()
        .clone();
    let source = AnchorSource {
        descript: Anchor::Bottom,
        by_script: true,
    };
    let window = rig.world.spawn(source).id();

    let (flow, events) = capture(|| {
        let verdict = reload(&mut rig, ReloadTarget::Shiori);
        (verdict, rig.pump_talking_until(a_rebooted))
    });
    let ledger_after = rig.world.first_seat_state::<StickyGroupLedger>().cloned();
    let source_after = rig.world.get::<AnchorSource>(window).copied();
    assert!(
        rig.shutdown(),
        "残った単位を降ろせる（seriko の join が戻る）"
    );

    assert_eq!(flow, (ReloadVerdict::Accepted, true), "{events:?}");
    assert_eq!(
        (ledger_after, source_after),
        (Some(ledger), Some(source)),
        "shiori の読み直しで帳簿か吸着の出どころが変わった: {events:?}"
    );
}

/// shiori の読み直しは文字の層を作り直さず、押したアンカーの飛び先を忘れない。ghost の読み直しは層ごと
/// 作り直し、忘れる。
#[test]
fn a_shiori_reload_keeps_the_text_layer_and_its_visited_anchors_but_a_ghost_reload_does_not() {
    let text_layer = |rig: &SwitchRig| {
        let wiring = rig
            .world
            .first_seat_map::<areka_runtime::frame::RuntimeWiring>()
            .expect("文字の層の結線");
        std::rc::Rc::clone(wiring.runtime())
    };
    for (target, script, kept) in [
        (ReloadTarget::Shiori, a_shiori_script(), true),
        (ReloadTarget::Ghost, a_script(), false),
    ] {
        let mut rig = boot_event_tests::running_a(vec![("A", script)]);
        let before = text_layer(&rig);
        before.borrow_mut().mark_anchor_visited("x", &[]);

        let (flow, events) = capture(|| {
            let verdict = reload(&mut rig, target.clone());
            (verdict, rig.pump_talking_until(a_rebooted))
        });
        let after = text_layer(&rig);
        let same = std::rc::Rc::ptr_eq(&before, &after);
        let visited = after.borrow().anchor_visited("x", &[]);
        assert!(rig.shutdown());

        assert_eq!(flow, (ReloadVerdict::Accepted, true), "{events:?}");
        assert_eq!((same, visited), (kept, kept), "{target:?}: {events:?}");
    }
}

/// 組み直しの失敗: 新しい SHIORI を起こせなければ既定のゴーストへ戻り、印は
/// `reload_failed(fell_back_to_default)` を残して下りる。
///
/// A の 2 回目の起動の根を実在しない場所へ向けて、組み直しを同期で失敗させる。
///
/// # 非空虚性
/// `BootFailed` を既定へ戻さないと、既定が起きずに待ちが打ち切られ赤。
#[test]
fn a_failed_shiori_rebuild_falls_back_to_the_default_ghost() {
    use crate::boot_resolve::DEFAULT_GHOST_FOLDER;

    let mut rig = boot_event_tests::running_a(vec![
        ("A", a_shiori_script()),
        (
            DEFAULT_GHOST_FOLDER,
            FakeShiori::Scripted(Box::new(|| standard_script(r"\0emo2\e"))),
        ),
    ]);
    break_boot(&mut rig, "A");

    let (flow, events) = capture(|| {
        let verdict = reload(&mut rig, ReloadTarget::Shiori);
        (verdict, rig.pump_talking_until(default_rebooted))
    });
    let exited = rig.exit_requested();
    assert!(rig.shutdown());

    assert_eq!(flow, (ReloadVerdict::Accepted, true), "{events:?}");
    assert!(!exited, "既定へ戻って続く: {events:?}");
    assert_eq!(
        reload_reasons(&events),
        [Some("fell_back_to_default".to_owned())],
        "{events:?}"
    );
}

/// 呼ばれて起動の台詞を終えていない席の組み直しの失敗: 既定へ戻さず席を降ろし、呼べなかったと 1 本だけ記録する。
#[test]
fn a_failed_shiori_rebuild_of_a_called_seat_still_booting_does_not_fall_back() {
    use crate::boot_resolve::DEFAULT_GHOST_FOLDER;
    use crate::seat_arrival::ArrivalPending;

    let mut rig = boot_event_tests::running_a(vec![
        ("A", a_shiori_script()),
        (
            DEFAULT_GHOST_FOLDER,
            FakeShiori::Scripted(Box::new(|| standard_script(r"\0emo2\e"))),
        ),
    ]);
    // 最初の起動の台詞の終わりの知らせに控えを使わせないよう、捨て札の控えが使い切られるまで回す。
    areka_placement::seat::put_in_seat_map(
        &mut rig.world,
        GhostSeatId::FIRST,
        ArrivalPending::Changed {
            prev: crate::seat_arrival::GhostFace {
                sakura_name: String::new(),
                name: String::new(),
                shell_folder: String::new(),
            },
            script: None,
        },
    );
    assert!(rig.pump_talking_until(|rig| {
        areka_placement::seat::in_seat_map::<ArrivalPending>(&rig.world, GhostSeatId::FIRST)
            .is_none()
    }));
    areka_placement::seat::put_in_seat_map(
        &mut rig.world,
        GhostSeatId::FIRST,
        ArrivalPending::Called {
            caller: GhostSeatId::FIRST,
            caller_folder: "caller".into(),
        },
    );
    break_boot(&mut rig, "A");

    let (flow, events) = capture(|| {
        let verdict = reload(&mut rig, ReloadTarget::Shiori);
        (verdict, rig.pump_talking_until(SwitchRig::exit_requested))
    });
    let default_loads = rig.calls(DEFAULT_GHOST_FOLDER).len();
    assert!(rig.shutdown());

    assert_eq!(flow, (ReloadVerdict::Accepted, true), "{events:?}");
    assert_eq!(default_loads, 0, "既定を起こさない: {events:?}");
    assert_eq!(
        (
            count_event(&events, "ghost_switch_default_skipped_call_booting"),
            count_event(&events, "ghost_call_failed"),
        ),
        (1, 1),
        "{events:?}"
    );
}

/// 呼ばれて起動の台詞を終えていない既定の席が最後の席で組み直しに失敗: 呼べなかったと記録し、
/// アプリを終える前に名簿から外す（起動中の印に残らない）。
#[test]
fn a_failed_shiori_rebuild_of_the_last_called_default_seat_leaves_the_roster() {
    use crate::boot_resolve::DEFAULT_GHOST_FOLDER;
    use crate::seat_arrival::ArrivalPending;

    let mut rig = SwitchRig::new(vec![(DEFAULT_GHOST_FOLDER, a_shiori_script())]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.plant_boot_record(DEFAULT_GHOST_FOLDER);
    rig.boot(DEFAULT_GHOST_FOLDER);
    assert!(rig.wait_steady(), "既定が定常に着く");
    // 最初の起動の台詞の終わりの知らせに控えを使わせないよう、捨て札の控えが使い切られるまで回す。
    areka_placement::seat::put_in_seat_map(
        &mut rig.world,
        GhostSeatId::FIRST,
        ArrivalPending::Changed {
            prev: crate::seat_arrival::GhostFace {
                sakura_name: String::new(),
                name: String::new(),
                shell_folder: String::new(),
            },
            script: None,
        },
    );
    assert!(rig.pump_talking_until(|rig| {
        areka_placement::seat::in_seat_map::<ArrivalPending>(&rig.world, GhostSeatId::FIRST)
            .is_none()
    }));
    areka_placement::seat::put_in_seat_map(
        &mut rig.world,
        GhostSeatId::FIRST,
        ArrivalPending::Called {
            caller: GhostSeatId::FIRST,
            caller_folder: "caller".into(),
        },
    );
    break_boot(&mut rig, DEFAULT_GHOST_FOLDER);
    let profile = rig.app_dir();

    let (flow, events) = capture(|| {
        let verdict = reload(&mut rig, ReloadTarget::Shiori);
        (verdict, rig.pump_talking_until(SwitchRig::exit_requested))
    });
    let mark = crate::boot_resolve::read_session_mark(&profile);
    assert!(rig.shutdown());

    assert_eq!(flow, (ReloadVerdict::Accepted, true), "{events:?}");
    assert_eq!(
        (
            count_event(&events, "ghost_switch_fatal"),
            count_event(&events, "ghost_call_failed"),
        ),
        (1, 1),
        "{events:?}"
    );
    assert_eq!(mark, None, "起動中の印に残らない: {events:?}");
}

/// 組み直しの失敗・切替先が既定: 既定のゴーストの新しい SHIORI を起こせなければ、既定へ
/// 戻す試みをせずに致命で終わる（`ghost_switch_fatal` の 1 件・組み直しの後に起こす試みが無い）。
///
/// # 非空虚性
/// 既定の判定を外して `switch_to_default` へ渡すと、既定へ戻した記録 `fell_back_to_default` が残り
/// （または 2 度目の試みの致命が数に乗り）赤。
#[test]
fn a_failed_shiori_rebuild_of_the_default_ghost_is_fatal() {
    use crate::boot_resolve::DEFAULT_GHOST_FOLDER;

    let mut rig = SwitchRig::new(vec![(DEFAULT_GHOST_FOLDER, a_shiori_script())]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.plant_boot_record(DEFAULT_GHOST_FOLDER);
    rig.boot(DEFAULT_GHOST_FOLDER);
    assert!(rig.wait_steady(), "既定が定常に着く");
    break_boot(&mut rig, DEFAULT_GHOST_FOLDER);

    let (flow, events) = capture(|| {
        let verdict = reload(&mut rig, ReloadTarget::Shiori);
        (verdict, rig.pump_talking_until(SwitchRig::exit_requested))
    });
    let loads = rig.calls(DEFAULT_GHOST_FOLDER).len();
    let in_flight = (
        rig.world.first_seat_map::<SwitchInFlight>().is_some(),
        rig.world.first_seat_map::<ReloadInFlight>().is_some(),
    );
    assert!(rig.shutdown());

    assert_eq!(flow, (ReloadVerdict::Accepted, true), "{events:?}");
    // 作り口は入力を作るたびに偽の SHIORI を 1 つ組む: 最初の起動と組み直しの 2 回（既定へ戻す 3 回目が無い）。
    assert_eq!(loads, 2, "既定へ戻す 2 度目の試みが無い: {events:?}");
    assert_eq!(in_flight, (false, false), "予約と印は下りる: {events:?}");
    assert_eq!(count_event(&events, "ghost_switch_fatal"), 1, "{events:?}");
    assert!(
        reload_reasons(&events)
            .iter()
            .all(|r| r.as_deref() != Some("fell_back_to_default")),
        "既定へ戻す試みをしない: {events:?}"
    );
}

/// 組み直しの降ろした直後の記憶を書けない:
/// 予約と印を下ろし、最初の出所が `MemoryWriteFailed` で終了が指示され、窓は閉じられない。
///
/// アプリの記憶の置き場の位置に普通のファイルを置いて書けなくする（足場は実行系へ置き場を渡さない
/// ＝古い実行系の降ろしの記憶はそこへ届かないので、書けない記録は組み直しの 1 回だけ）。
///
/// # 非空虚性
/// `WriteFailed` で予約を下ろさないと予約と印が残って赤。致命へ渡さないと終了が指示されず、待ちが
/// 打ち切られて赤。
#[test]
fn a_shiori_rebuild_that_cannot_write_the_drop_memory_is_fatal() {
    use areka_interface::exit::{ExitOrigin, FirstExit};

    let mut rig = boot_event_tests::running_a(vec![("A", a_shiori_script())]);
    let profile = rig.app_dir();
    if profile.is_dir() {
        std::fs::remove_dir_all(&profile).expect("置き場のフォルダを外す");
    }
    std::fs::write(&profile, "x").expect("置き場の位置にファイルを置く");

    let (flow, events) = capture(|| {
        let verdict = reload(&mut rig, ReloadTarget::Shiori);
        (verdict, rig.pump_talking_until(SwitchRig::exit_requested))
    });
    let origin = rig.world.get_resource::<FirstExit>().map(|f| f.0.clone());
    let in_flight = (
        rig.world.first_seat_map::<SwitchInFlight>().is_some(),
        rig.world.first_seat_map::<ReloadInFlight>().is_some(),
    );
    assert!(rig.shutdown());

    assert_eq!(flow, (ReloadVerdict::Accepted, true), "{events:?}");
    assert!(
        matches!(origin, Some(ExitOrigin::MemoryWriteFailed(_))),
        "最初の出所: {origin:?}"
    );
    assert_eq!(in_flight, (false, false), "予約と印は下りる: {events:?}");
    assert_eq!(
        (
            count_event(&events, "roster_write_failed"),
            count_event(&events, "windows_closed_for_restart"),
            count_event(&events, "ghost_switch_fatal"),
        ),
        (1, 0, 0),
        "(書けない記録・窓を閉じた・切替の致命): {events:?}"
    );
}

/// 新しい結線が読み直しの前の面の控えを持つか（`RuntimeWiring` が無ければ `None`）。
fn carry_handed_over(rig: &SwitchRig) -> Option<bool> {
    rig.world
        .first_seat_map::<areka_runtime::frame::RuntimeWiring>()
        .map(|w| w.shell_carry.is_some())
}

/// 控えを取った記録（取れた・取れなかった）の件数。
fn carry_records(events: &[CapturedEvent]) -> usize {
    count_event(events, "reload_shell_captured")
        + count_event(events, "reload_shell_carry_unavailable")
}

/// ghost の読み直しは窓を閉じる前に表示中の面を控え、起こし直した新しい結線へ渡す。
/// 窓口を通さない自分自身への切替は控えない（最初の `\s` まで面を出さない）。
///
/// # 非空虚性
/// `switch_to` が控えを取らない・渡さないと、読み直しの側が `Some(false)` で赤。読み直しでない切替でも
/// 控えると、切替の側が `Some(true)` で赤。
#[test]
fn a_ghost_reload_hands_the_shown_surfaces_to_the_new_windows_but_a_switch_does_not() {
    let mut rig = running_a();
    let (flow, events) = capture(|| {
        let verdict = reload(&mut rig, ReloadTarget::Ghost);
        (verdict, rig.pump_talking_until(a_rebooted))
    });
    let reloaded = carry_handed_over(&rig);
    assert!(rig.shutdown());
    assert_eq!(flow, (ReloadVerdict::Accepted, true), "{events:?}");
    assert_eq!(reloaded, Some(true), "{events:?}");
    // 窓の生えない土台では窓の一覧が無いので、控えは空（`reload_shell_carry_unavailable`）になる。
    assert_eq!(carry_records(&events), 1, "{events:?}");

    let mut rig = running_a();
    let (flow, events) = capture(|| {
        (
            request_switch_to_a(&mut rig, None),
            rig.pump_talking_until(a_rebooted),
        )
    });
    let switched = carry_handed_over(&rig);
    assert!(rig.shutdown());
    assert_eq!(flow, (SwitchVerdict::Accepted, true), "{events:?}");
    assert_eq!(switched, Some(false), "{events:?}");
    assert_eq!(carry_records(&events), 0, "{events:?}");
}

/// ghost の読み直しで起こし直しに失敗し既定のゴーストへ戻ったときは、控えを既定のゴーストの窓へ渡さない
/// （控えは読み直したゴーストの面と着せ替えで、別のゴーストの窓には効かせない）。
///
/// # 非空虚性
/// `hand_over` を `boot_into` の成否より前（または `switch_to_default` の後）に呼ぶと、既定のゴーストの
/// 結線が控えを持って `Some(true)` で赤。
#[test]
fn a_failed_ghost_reload_hands_no_carry_to_the_default_ghost() {
    use crate::boot_resolve::DEFAULT_GHOST_FOLDER;

    let mut rig = boot_event_tests::running_a(vec![
        ("A", a_script()),
        (
            DEFAULT_GHOST_FOLDER,
            FakeShiori::Scripted(Box::new(|| standard_script(r"\0emo2\e"))),
        ),
    ]);
    break_boot(&mut rig, "A");

    let (flow, events) = capture(|| {
        let verdict = reload(&mut rig, ReloadTarget::Ghost);
        (verdict, rig.pump_talking_until(default_rebooted))
    });
    let exited = rig.exit_requested();
    let carried = carry_handed_over(&rig);
    assert!(rig.shutdown());

    assert_eq!(flow, (ReloadVerdict::Accepted, true), "{events:?}");
    assert!(!exited, "既定へ戻って続く: {events:?}");
    assert_eq!(
        carry_records(&events),
        1,
        "読み直しの前に控えは取る: {events:?}"
    );
    assert_eq!(
        carried,
        Some(false),
        "既定のゴーストの結線は控えを持たない: {events:?}"
    );
    assert_eq!(
        reload_reasons(&events),
        [Some("fell_back_to_default".to_owned())],
        "{events:?}"
    );
}

/// ゴーストの中のバルーン（`<A>\balloon\inner`）を使っているときのゴーストの読み直し（自分への切替）は、
/// 記憶の段から同じ `<A>\balloon\inner` を出す。
///
/// # 非空虚性
/// 自分への切替の候補にゴーストの中が入らないと記憶が当たらず、根の同梱（`emo2-kakukaku`）へ落ちて赤。
#[test]
fn a_ghost_reload_keeps_the_ghost_inner_balloon_through_the_memory() {
    let mut rig = SwitchRig::new(vec![("A", a_script())]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    let inner = rig.add_ghost_balloon_copy("A", "inner", "Aの中のバルーン");
    rig.plant_last_balloon("A", "inner");
    rig.boot_with_balloon(
        "A",
        areka_interface::seat_current::BalloonDecision {
            route: areka_interface::seat_current::BalloonRoute::Memory,
            dir: inner.clone(),
            folder: Some("inner".to_owned()),
        },
    );
    assert!(rig.wait_steady(), "A が定常に着く");

    let (flow, events) = capture(|| {
        let verdict = reload(&mut rig, ReloadTarget::Ghost);
        (verdict, rig.pump_talking_until(a_rebooted))
    });
    let balloon = crate::ghost_seats_test_support::current_for_test(&rig.world)
        .expect("席の決め")
        .balloon
        .clone();
    assert!(rig.shutdown());

    assert_eq!(flow, (ReloadVerdict::Accepted, true), "{events:?}");
    assert_eq!(
        (balloon.route, balloon.folder.as_deref(), balloon.dir),
        (
            areka_interface::seat_current::BalloonRoute::Memory,
            Some("inner"),
            inner
        ),
        "{events:?}"
    );
    assert_eq!(
        count_event(&events, "last_balloon_not_found"),
        0,
        "{events:?}"
    );
}

/// 置き場のゴーストの kanade への送り口。
fn kanade_of(rig: &SwitchRig) -> std::sync::mpsc::Sender<areka_kanade::KanadeMsg> {
    seat_kanade(&rig.world, GhostSeatId::FIRST)
        .cloned()
        .expect("置き場のゴーストは kanade を持つ")
}

/// shiori の読み直しとゴーストの切替は kanade アクターを作り直す: 前の kanade の受け箱は閉じ、
/// 新しい kanade は受け取る。運行表の状態はアクターの中にあるので、前の SHIORI の列や完了の帳簿は
/// 新しい SHIORI へ引き継がれない。
#[test]
fn a_shiori_reload_and_a_ghost_switch_each_spawn_a_fresh_kanade() {
    let mut rig = boot_event_tests::running_a(vec![("A", a_shiori_script())]);
    let first = kanade_of(&rig);
    let (flow, events) = capture(|| {
        let verdict = reload(&mut rig, ReloadTarget::Shiori);
        (verdict, rig.pump_talking_until(a_rebooted))
    });
    assert_eq!(flow, (ReloadVerdict::Accepted, true), "{events:?}");
    let reloaded = kanade_of(&rig);
    let after_reload = (
        first.send(areka_kanade::KanadeMsg::Boot).is_err(),
        reloaded.send(areka_kanade::KanadeMsg::Boot).is_ok(),
    );
    assert!(rig.shutdown());
    assert_eq!(after_reload, (true, true), "{events:?}");

    let mut rig = running_a();
    let first = kanade_of(&rig);
    let (flow, events) = capture(|| {
        (
            request_switch_to_a(&mut rig, None),
            rig.pump_talking_until(a_rebooted),
        )
    });
    assert_eq!(flow, (SwitchVerdict::Accepted, true), "{events:?}");
    let switched = kanade_of(&rig);
    let after_switch = (
        first.send(areka_kanade::KanadeMsg::Boot).is_err(),
        switched.send(areka_kanade::KanadeMsg::Boot).is_ok(),
    );
    assert!(rig.shutdown());
    assert_eq!(after_switch, (true, true), "{events:?}");
}

/// 起動で `\![set,otherghosttalk,true]` を喋り、shiori の読み直しとゴーストの切替に応える A の台本。
fn a_notice_script() -> FakeShiori {
    FakeShiori::Scripted(Box::new(|| {
        standard_script(r"\0\![set,otherghosttalk,true]A\e")
            .notify("OnDestroy", Ok(()))
            .get("OnGhostChanged", Ok(Some(r"\0A\e".to_owned())))
            .get("OnGhostChanging", Ok(None))
    }))
}

/// 席の他のゴーストとの線の項目の知らせの値（項目が無ければ `None`）。
fn other_ghost_notice(rig: &SwitchRig) -> Option<areka_runtime::other_ghost_cue::TalkNoticeMode> {
    let seat = crate::ghost_seats_test_support::first_seat(&rig.world)?;
    areka_placement::seat::in_seat_map::<crate::other_ghost_line::OtherGhostLink>(
        &rig.world, seat,
    )?;
    Some(crate::other_ghost_line::notice_mode(&rig.world, seat))
}

/// 起動の台本が立てた知らせの値は起動の線を通って席の項目に届き、shiori の読み直しとゴーストの切替は
/// 項目を値が切の新しいものに作り直す。
///
/// # 非空虚性
/// 起動の受け口の並びに線の受け口が無いと起動の後の値が `After` にならず赤。読み直し・切替で項目を
/// 作り直さないと値が `After` のまま残って赤。
#[test]
fn a_shiori_reload_and_a_ghost_switch_each_rebuild_the_other_ghost_link_with_the_notice_off() {
    use areka_runtime::other_ghost_cue::TalkNoticeMode;

    let mut rig = boot_event_tests::running_a(vec![("A", a_notice_script())]);
    let booted =
        rig.pump_talking_until(|rig| other_ghost_notice(rig) == Some(TalkNoticeMode::After));
    let (flow, events) = capture(|| {
        let verdict = reload(&mut rig, ReloadTarget::Shiori);
        (verdict, rig.pump_talking_until(a_rebooted))
    });
    let reloaded = other_ghost_notice(&rig);
    assert!(rig.shutdown());
    assert_eq!(flow, (ReloadVerdict::Accepted, true), "{events:?}");
    assert!(booted, "起動の台本が値を立てる");
    assert_eq!(reloaded, Some(TalkNoticeMode::Off), "{events:?}");

    let mut rig = boot_event_tests::running_a(vec![("A", a_notice_script())]);
    let booted =
        rig.pump_talking_until(|rig| other_ghost_notice(rig) == Some(TalkNoticeMode::After));
    let (flow, events) = capture(|| {
        (
            request_switch_to_a(&mut rig, None),
            rig.pump_talking_until(a_rebooted),
        )
    });
    let switched = other_ghost_notice(&rig);
    assert!(rig.shutdown());
    assert_eq!(flow, (SwitchVerdict::Accepted, true), "{events:?}");
    assert!(booted, "起動の台本が値を立てる");
    assert_eq!(switched, Some(TalkNoticeMode::Off), "{events:?}");
}

/// 起動の文脈の SHIORI の読み方の指定が、切替の起動入力へ届く。
#[test]
fn a_switch_boots_with_the_module_policy_of_the_boot_context() {
    use areka_interface::boot_context::{BootContext, ModulePolicy};
    let mut rig = running_a();
    let seen = rig.record_modules();
    rig.world.resource_mut::<BootContext>().modules = ModulePolicy::Skip;

    let verdict = request_switch_to_a(&mut rig, None);
    let rebooted = rig.pump_talking_until(a_rebooted);
    let down = rig.shutdown();

    assert_eq!(
        (verdict, rebooted, down),
        (SwitchVerdict::Accepted, true, true)
    );
    assert_eq!(*seen.borrow(), [ModulePolicy::Skip]);
}
