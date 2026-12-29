//! 合成シェルで起きるとき、窓の大きさの測りと表示の読みが、起動の根の並びで同じ相手を見つけること。

use areka_emo_present::presenter::NativeExtent;
use areka_interface::reload_in_flight::{ReloadInFlight, ReloadOrigin, ReloadTarget};
use areka_placement::seat::{GhostSeatId, SeatMapForTest as _};
use areka_placement::seat_windows::seat_windows;
use areka_runtime::reload_args::DescriptNotes;
use log_capture_kit::capture;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::boot_scopes_tests::boot_scopes;
use super::boot_shell_tests::{add_hidden_shell_from, remember_shell, rig_a};
use super::prepare_ghost_windows;
use crate::boot_resolve::boot_resolve_tests::count_event;
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use crate::reload::{ReloadRequest, ReloadVerdict, request_reload};
use areka_interface::switch_in_flight::SwitchInFlight;

/// 最上位の相手 `lender` から借りる `combo` を持ち、`boot_folder` のシェルで起きるゴースト A。
fn combo_rig(boot_folder: &str, with_context: bool) -> SwitchRig {
    let mut rig = rig_a();
    add_combo(&rig, boot_folder);
    if with_context {
        let context = crate::ghost_switch_test_support::boot_context(&rig.root, "A");
        rig.world.insert_resource(context);
    }
    rig
}

fn add_combo(rig: &SwitchRig, boot_folder: &str) {
    let ghost_dir = rig.root.ghost_dir("A");
    let master = ghost_dir.join("shell").join("master");
    // 相手は根の最上位の `shell/` にだけ在る。
    add_hidden_shell_from(&master, rig.root.dir(), "lender", "Lender");
    let combo = ghost_dir.join("shell").join("combo");
    std::fs::create_dir_all(&combo).unwrap();
    std::fs::write(combo.join("descript.txt"), "charset,UTF-8\nname,Combo\n").unwrap();
    std::fs::write(
        combo.join("surfaces.txt"),
        "charset,UTF-8\nsakura.surface.alias\n{\n0,[lender:0]\n}\nkero.surface.alias\n{\n10,[lender:10]\n}\n",
    )
    .unwrap();
    remember_shell(&ghost_dir, boot_folder);
}

/// 起動した席の、キャラクターの窓の倍率を掛ける前の大きさ（スコープ 0・1）。
fn booted_sizes(boot_folder: &str, with_context: bool) -> [NativeExtent; 2] {
    let mut rig = combo_rig(boot_folder, with_context);
    boot_scopes(&mut rig);

    let seat = areka_placement::test_support::ensure_first_seat(&mut rig.world);
    let windows = seat_windows(&rig.world, seat).expect("席の窓");
    [0, 1].map(|scope| {
        let window = windows.char_window(scope).expect("キャラクターの窓");
        *rig.world.get::<NativeExtent>(window).expect("元の大きさ")
    })
}

#[test]
fn a_composite_shell_boots_with_the_sizes_of_the_shell_it_borrows_from() {
    let alone = booted_sizes("master", true);
    assert_ne!(alone[0], alone[1], "見本の 2 つの面は大きさが違う");
    assert_eq!(booted_sizes("combo", true), alone);
}

#[test]
fn without_the_boot_context_a_composite_shell_still_boots() {
    assert_eq!(
        booted_sizes("combo", false),
        [NativeExtent { w: 200, h: 200 }; 2]
    );
}

/// 表示の読みも測りと同じ根の並びで相手を探す（記録を出すのは表示の読みだけ）。
#[test]
fn the_display_of_a_composite_shell_finds_the_lender_the_measure_found() {
    let mut rig = combo_rig("combo", true);
    let cfg = rig.cfg("A");
    let ((), events) = capture(|| {
        let _prepared = prepare_ghost_windows(&mut rig.world, &cfg).expect("配置の準備は通る");
        rig.boot("A");
    });
    assert!(rig.shutdown());
    assert_eq!(
        [
            "shell_lender_loaded",
            "shell_lender_missing",
            "composite_scope_without_surface"
        ]
        .map(|event| count_event(&events, event)),
        [1, 0, 0]
    );
}

/// 動いている間に相手を消しても何も読み直さず、`\![reload,ghost]` で探し直す。相手が無くても起き直る。
#[test]
fn a_ghost_reload_searches_the_lender_again() {
    let script = || {
        standard_script("\\0A\\e")
            .get("OnUpdateComplete", Ok(None))
            .notify("OnDestroy", Ok(()))
    };
    let mut rig = SwitchRig::new(vec![("A", FakeShiori::Scripted(Box::new(script)))]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.plant_boot_record("A");
    add_combo(&rig, "combo");
    let context = crate::ghost_switch_test_support::boot_context(&rig.root, "A");
    rig.world.insert_resource(context);
    let lent = |events: &[log_capture_kit::CapturedEvent]| {
        ["shell_lender_loaded", "shell_lender_missing"].map(|event| count_event(events, event))
    };
    let ((), events) = capture(|| rig.boot("A"));
    assert_eq!(lent(&events), [1, 0]);

    let lender = rig.root.dir().join("shell").join("lender");
    std::fs::remove_dir_all(lender).unwrap();
    let (steady, events) = capture(|| rig.wait_steady());
    assert_eq!((steady, lent(&events)), (true, [0, 0]));

    let request = ReloadRequest {
        target: ReloadTarget::Ghost,
        origin: ReloadOrigin::Script,
        notes: DescriptNotes::default(),
    };
    let (rebooted, events) = capture(|| {
        let verdict = request_reload(&mut rig.world, GhostSeatId::FIRST, request);
        assert_eq!(verdict, ReloadVerdict::Accepted);
        rig.pump_talking_until(|rig| {
            rig.calls("A").len() == 2
                && rig.world.first_seat_map::<SwitchInFlight>().is_none()
                && rig.world.first_seat_map::<ReloadInFlight>().is_none()
        })
    });
    assert!(rebooted && !rig.exit_requested());
    assert!(rig.shutdown());
    assert_eq!(lent(&events), [0, 1]);
    assert_eq!(count_event(&events, "reload_done"), 1);
}
