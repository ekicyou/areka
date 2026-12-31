//! 3〜4 人の構成の通しのテスト（面・入力・メニュー・重なり順の指令）。
//!
//! 足場（`SpineHarness`）を scope 0..N の偽の配置と emo2 のシェル・バルーンで起こし、
//! 実 sink・実 kanade・scripted SHIORI を通して、スコープ 2 の窓が scope 0・1 と同じ道を通ることを見る。

use std::cell::Cell;
use std::collections::BTreeMap;

use crate::bindings::HWND;
use areka_input::{MouseWiring, RegionSource};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use areka_placement::seat_windows::SeatWindowsForTest as _;
use areka_placement::spawn::GhostWindowMarker;
use areka_placement::sticky_group_ledger::seed_sticky_descript;
use areka_placement::zorder_group_ledger::ZOrderGroupLedger;
use areka_runtime::frame::run_zorder_drain_phase;
use bevy_ecs::schedule::Schedules;
use temp_path_kit::TempPath;
use wintf::ecs::pointer::{ButtonReleased, OnPointerReleased, Phase, PointerState};

use super::test_support::{boot_finished, opaque_count};
use super::{
    Entity, ExitKind, Point, PresentCommand, Progress, RecordedCall, ScriptedShioriBackend,
    SpineHarness, WindowPos, World, all_shown, count_level, give_fake_handles, run_move_drain_with,
    shell_target, wait_until, wait_until_paced,
};
use log_capture_kit::capture_logs;

/// スコープ 2 の窓へ当てるポインタの位置（窓 client 物理 px・窓の中）。
const AT: Point = Point { x: 30, y: 40 };

/// 起動の系列と終了の系列に、`on_boot` と、スコープ 2 の窓の入力が呼ぶ GET を全部 204 で足した台本。
fn backend_with_input(on_boot: &str) -> SpineHarness {
    let (backend, shiori_handle) = ScriptedShioriBackend::builder()
        .notify("OnInitialize", Ok(()))
        .get("OnFirstBoot", Ok(None))
        .get("OnBoot", Ok(Some(on_boot.to_string())))
        .notify("basewareversion", Ok(()))
        .get("OnMouseMove", Ok(None))
        .get("OnMouseUp", Ok(None))
        .get("OnMouseUp", Ok(None))
        .get("OnMouseClick", Ok(None))
        .get("OnMouseClick", Ok(None))
        .get("char2.popupmenu.visible", Ok(Some("1".to_string())))
        .get("configurationbutton.caption", Ok(None))
        .get("inforootbutton.caption", Ok(None))
        .get("readmebutton.caption", Ok(None))
        .get("firststaffbutton.caption", Ok(None))
        .get("closebutton.caption", Ok(None))
        .notify("OnClose", Ok(()))
        .unload(Ok(ExitKind::Clean))
        .build();
    SpineHarness::boot_scopes(backend, shiori_handle, 4)
}

/// 画面座標への写しの代役（窓は偽の HWND なので OS には聞けない）。
fn to_screen(_hwnd: HWND, x: i32, y: i32) -> Option<(i32, i32)> {
    Some((x, y))
}

/// 本番の窓の受け手と同じ道（マウスの結線・メニューの結線・移動と押下の受け手・解放の受け手）を、
/// 送り先を実 kanade にして据える。
fn wire_input(harness: &mut SpineHarness, readme_dir: &TempPath) {
    let kanade = harness.ghost.kanade().clone();
    let world = &mut harness.world;
    world.init_resource::<Schedules>();
    world.put_first_seat_map(MouseWiring::new(kanade.clone(), RegionSource::Presenter));
    let (_readme_tx, readme_rx) = std::sync::mpsc::channel();
    areka_session::readme::wire_readme(world, vec![readme_dir.child("readme.txt")], readme_rx);
    areka_session::readme::bind_pending_readme(world, GhostSeatId::FIRST);
    crate::menu::wire_first_seat_menu(world, kanade, to_screen);
    areka_input::attach_char_pointer_handlers(world, GhostSeatId::FIRST);
    crate::menu::attach_release_handlers(world, GhostSeatId::FIRST);
}

/// 窓の解放の受け手（本番で窓に付いたもの）を呼ぶ。
fn release(world: &mut World, window: Entity, released: ButtonReleased) {
    let handler = world
        .get::<OnPointerReleased>(window)
        .expect("解放の受け手が付いている")
        .0;
    handler(
        world,
        window,
        window,
        &Phase::Bubble(PointerState {
            client_point: AT,
            released,
            ..Default::default()
        }),
    );
}

fn gets<'a>(calls: &'a [RecordedCall], id: &str) -> Vec<&'a Vec<String>> {
    calls
        .iter()
        .filter_map(|c| match c {
            RecordedCall::Get {
                id: got,
                references,
            } if got == id => Some(references),
            _ => None,
        })
        .collect()
}

/// `want` 件の GET `id` が SHIORI に届くまで待つ（kanade は Tick 無しで進む＝読むだけの待ち）。
fn wait_gets(harness: &SpineHarness, id: &str, want: usize) {
    let shiori = harness.shiori_handle.clone();
    let count = || shiori.call_count();
    let what = format!("GET {id} が {want} 件");
    wait_until(&what, Progress::Count(&count), || {
        gets(&harness.shiori_handle.non_status_calls(), id).len() >= want
    })
    .unwrap_or_else(|failure| panic!("{failure}／{what}"));
}

/// 4 人の構成で起動すると装着が 4 件になり、`\p[2]\s[10]` でスコープ 2 の窓に面が描かれ、
/// スコープ 2 の窓のポインタの移動・クリックの Reference3 が 2 になり、右クリックで
/// `char2.popupmenu.visible` の照会が 1 件だけ SHIORI へ届く。
#[test]
fn spine_four_scopes_draw_input_and_menu_on_scope_two() {
    let mut harness = backend_with_input(r"\0\s[0]\p[2]\s[10]\e");
    harness.attach_all();

    // ── `\p[2]\s[10]` の面の指令がスコープ 2 の表示対象へ届き、描かれる ──
    let what = "スコープ 2 の面の指令";
    let shiori = harness.shiori_handle.clone();
    let drained = Cell::new(0u64);
    let probe = || shiori.call_count() + drained.get();
    let mut shown = None;
    let mut now = 0u64;
    wait_until_paced(what, Progress::Count(&probe), || {
        now += 1;
        harness.inject_dispatcher_tick(now);
        for cmd in harness.wiring.drain_received() {
            drained.set(drained.get() + 1);
            match cmd {
                PresentCommand::ShowSurface { target, .. } if target == shell_target(2) => {
                    shown = Some(cmd);
                }
                other => harness.wiring.apply_present(&mut harness.world, other),
            }
        }
        shown.is_some()
    })
    .unwrap_or_else(|failure| panic!("{failure}／{what}"));
    let show = shown.expect("待ちの条件");
    let PresentCommand::ShowSurface { surface_id, .. } = &show else {
        unreachable!("ShowSurface だけを取った");
    };
    assert_eq!(*surface_id, 10, "`\\p[2]\\s[10]` の面");
    assert!(
        harness.wiring.read_back_target(shell_target(2)).is_err(),
        "前提: 面の指令の前のスコープ 2 は描かれていない"
    );
    let apply_logs = capture_logs(|| harness.wiring.apply_present(&mut harness.world, show));
    assert_eq!(count_level(&apply_logs, "ERROR"), 0, "{apply_logs:#?}");
    let pixels = harness
        .wiring
        .read_back_target(shell_target(2))
        .expect("面の指令の後はスコープ 2 の面がある");
    assert!(opaque_count(&pixels) > 0, "スコープ 2 の面が描かれる");

    // 起動の系列が終わって会話できる状態になってから入力を送る（照会は会話できる状態でだけ SHIORI へ行く）。
    let shiori = harness.shiori_handle.clone();
    let count = || shiori.call_count();
    wait_until(
        "起動の系列の終わり",
        Progress::Count(&count),
        || boot_finished(&harness.shiori_handle.non_status_calls()),
    )
    .unwrap_or_else(|failure| panic!("{failure}／起動の系列の終わり"));

    let gw = harness
        .world
        .get_first_seat_windows()
        .expect("足場の窓")
        .clone();
    give_fake_handles(&mut harness.world, &gw);
    let readme_dir = TempPath::new("spine-many-scope-readme");
    wire_input(&mut harness, &readme_dir);
    let window = gw.char_window(2).expect("スコープ 2 の窓");

    // ── ポインタの移動 ──
    assert!(
        areka_input::on_char_pointer_moved(
            &mut harness.world,
            window,
            window,
            &Phase::Bubble(PointerState {
                client_point: AT,
                ..Default::default()
            }),
        ),
        "移動を送った"
    );
    wait_gets(&harness, "OnMouseMove", 1);

    // ── 左クリック（押して離す） ──
    areka_input::on_char_pointer_pressed(
        &mut harness.world,
        window,
        window,
        &Phase::Bubble(PointerState {
            client_point: AT,
            left_down: true,
            ..Default::default()
        }),
    );
    release(
        &mut harness.world,
        window,
        ButtonReleased {
            left: true,
            ..Default::default()
        },
    );
    wait_gets(&harness, "OnMouseClick", 1);

    // ── 右クリック（押して離す）＝クリックの系とメニューの照会 ──
    areka_input::on_char_pointer_pressed(
        &mut harness.world,
        window,
        window,
        &Phase::Bubble(PointerState {
            client_point: AT,
            right_down: true,
            ..Default::default()
        }),
    );
    release(
        &mut harness.world,
        window,
        ButtonReleased {
            right: true,
            ..Default::default()
        },
    );
    wait_gets(&harness, "OnMouseClick", 2);
    wait_gets(&harness, "closebutton.caption", 1);

    let calls = harness.shiori_handle.non_status_calls();
    for id in ["OnMouseMove", "OnMouseUp", "OnMouseClick"] {
        let refs = gets(&calls, id);
        assert!(!refs.is_empty(), "{id} が届く: {calls:#?}");
        for r in refs {
            assert_eq!(
                r.get(3).map(String::as_str),
                Some("2"),
                "{id} の Reference3: {r:?}"
            );
        }
    }
    let ref5: Vec<_> = gets(&calls, "OnMouseClick")
        .iter()
        .map(|r| r[5].clone())
        .collect();
    assert_eq!(ref5, ["0", "1"], "左クリックと右クリックの Reference5");
    assert_eq!(
        gets(&calls, "char2.popupmenu.visible").len(),
        1,
        "右クリックの照会は char2.popupmenu.visible を 1 件: {calls:#?}"
    );
    assert!(
        gets(&calls, "kero.popupmenu.visible").is_empty()
            && gets(&calls, "sakura.popupmenu.visible").is_empty(),
        "スコープ 2 の窓は sakura・kero の名前を引かない: {calls:#?}"
    );

    harness.shutdown_bounded();
}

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
