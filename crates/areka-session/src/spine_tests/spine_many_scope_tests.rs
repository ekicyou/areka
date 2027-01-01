//! 3 人の構成の通しのテスト（sticky-window と重なり順の指令）。
//!
//! 足場（`SpineHarness`）を scope 0..3 の偽の配置と emo2 のシェル・バルーンで起こし、
//! 実 sink・実 kanade・scripted SHIORI を通して、スコープ 2 を指す指令が受け付けられることを見る。

use std::collections::BTreeMap;

use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::SeatWindowsForTest as _;
use areka_placement::spawn::GhostWindowMarker;
use areka_placement::sticky_group_ledger::seed_sticky_descript;
use areka_placement::zorder_group_ledger::ZOrderGroupLedger;
use areka_runtime::frame::run_zorder_drain_phase;

use super::{
    Entity, Point, Progress, SpineHarness, WindowPos, World, all_shown, count_level,
    give_fake_handles, run_move_drain_with, wait_until_paced,
};
use log_capture_kit::capture_logs;

/// 席の全窓の位置。
fn window_positions(world: &mut World) -> BTreeMap<Entity, Option<Point>> {
    world
        .query::<(Entity, &GhostWindowMarker, &WindowPos)>()
        .iter(world)
        .map(|(e, _, pos)| (e, pos.position))
        .collect()
}

/// 3 人の構成で `\![set,sticky-window,2,0]` と `\![set,zorder,2,0]` を流すと、どちらも受け付けられ、
/// panic も ERROR も無く、どの窓の位置も変わらない。
#[test]
fn spine_three_scopes_sticky_and_zorder_on_scope_two_keep_every_window_in_place() {
    let (backend, shiori_handle) =
        SpineHarness::standard_backend(r"\![set,sticky-window,2,0]\![set,zorder,2,0]\e");
    let mut harness = SpineHarness::boot_scopes(backend, shiori_handle, 3);
    harness.attach_all();
    let gw = harness
        .world
        .get_first_seat_windows()
        .expect("足場の窓")
        .clone();
    give_fake_handles(&mut harness.world, &gw);
    // 本番は窓を作る閉包が据える席の sticky の帳簿（足場は窓を直に作るので、ここで据える）。
    seed_sticky_descript(&mut harness.world, GhostSeatId::FIRST, None);
    let before = window_positions(&mut harness.world);
    assert_eq!(before.len(), 6, "前提: 3 人分のキャラクターとバルーンの窓");

    let mut ledger = ZOrderGroupLedger::default();
    let shiori = harness.shiori_handle.clone();
    let probe = || shiori.call_count();
    let mut now = 0u64;
    let what = "sticky と zorder の指令の取り出し";
    let logs = capture_logs(|| {
        wait_until_paced(what, Progress::Count(&probe), || {
            now += 1;
            harness.inject_dispatcher_tick(now);
            run_move_drain_with(
                &harness.wiring,
                &all_shown,
                GhostSeatId::FIRST,
                &mut harness.world,
            );
            run_zorder_drain_phase(
                &harness.zorder_rx,
                &mut ledger,
                GhostSeatId::FIRST,
                &mut harness.world,
            );
            !ledger.groups().is_empty()
        })
        .unwrap_or_else(|failure| panic!("{failure}／{what}"));
        // sticky は zorder より先に送られるが、同じ巡の移動の取り出しの後に届きうるので 1 回足す。
        run_move_drain_with(
            &harness.wiring,
            &all_shown,
            GhostSeatId::FIRST,
            &mut harness.world,
        );
    });

    let sticky: Vec<_> = logs
        .iter()
        .filter(|l| l.contains("\"sticky_groups\""))
        .collect();
    assert!(
        sticky.iter().any(|l| l.contains("members: {0, 2}")),
        "sticky-window の組（2 と 0）が受け付けられる: {logs:#?}"
    );
    assert!(
        !logs.iter().any(|l| l.contains("rejected")),
        "どちらの指令も断られない: {logs:#?}"
    );
    assert_eq!(count_level(&logs, "ERROR"), 0, "{logs:#?}");
    assert_eq!(
        window_positions(&mut harness.world),
        before,
        "どの窓の位置も変わらない"
    );

    harness.shutdown_bounded();
}
