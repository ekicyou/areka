//! 合成シェルで起きるとき、窓の大きさの測りが起動の根の並びで相手を見つけること。

use areka_emo_present::presenter::NativeExtent;
use areka_placement::seat_windows::seat_windows;

use super::boot_scopes_tests::boot_scopes;
use super::boot_shell_tests::{add_hidden_shell_from, remember_shell, rig_a};

/// 起動した席の、キャラクターの窓の倍率を掛ける前の大きさ（スコープ 0・1）。
fn booted_sizes(boot_folder: &str, with_context: bool) -> [NativeExtent; 2] {
    let mut rig = rig_a();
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
    if with_context {
        let context = crate::ghost_switch_test_support::boot_context(&rig.root, "A");
        rig.world.insert_resource(context);
    }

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
