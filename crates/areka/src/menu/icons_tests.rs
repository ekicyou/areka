//! 本物の登記から作った計画で、図形の割り当てと図形の文字列の書式を確かめる決定論テスト。

use std::sync::mpsc;

use areka_ghost::BasewareRoot;
use areka_placement::seat::GhostSeatId;
use areka_reactor::MenuIcon;
use areka_session::ghost_seats_test_support::seat_for_test;
use areka_session::ghost_session::GhostSession;
use areka_session::ghost_swap;
use areka_session::reload::test_support::boot_context_named;
use bevy_ecs::world::World;
use temp_path_kit::TempPath;

use crate::menu::captions::CaptionMap;
use crate::menu::plan::{PlanEntry, build};
use crate::menu::{
    MenuContext, balloon_frame, close_all_frame, ghost_frame, ghost_swap_frame, install_frame,
    os_notification_frame, reset_balloon_pos_frame, reset_pos_frame, roots_frame, shell_frame,
    staged_menu, start_menu_frame, update_frame, wire_menu,
};

/// 固定の項目と見出しの既定名。
const FIXED: [&str; 22] = [
    "ゴースト",
    "他のゴーストを呼ぶ",
    "交代モード",
    "シェル",
    "バルーン",
    "位置を戻す",
    "シェル位置初期化",
    "バルーン位置初期化",
    "ネットワーク更新",
    "インストール…",
    "置き場",
    "置き場を追加…",
    "置き場を先頭へ",
    "置き場を外す",
    "通知を受け取る",
    "スタートメニューに登録",
    "設定…",
    "情報",
    "説明書",
    "バージョン情報",
    "終了",
    "すべて終了",
];

/// 検体のシェルとバルーンの名前。
const SHELL: &str = "検体のシェル";
const BALLOON: &str = "検体のバルーン";

/// ゴースト 1 体（シェルとバルーン 1 つずつ）を置いた根で、本番と同じ枠を全部登記して作った計画の 1 段目。
fn entries(swap_on: bool) -> Vec<PlanEntry> {
    let tmp = TempPath::new("menu-icons");
    let master = tmp.child("ghost").join("A").join("ghost").join("master");
    std::fs::create_dir_all(&master).expect("フォルダを組む");
    std::fs::write(master.join("descript.txt"), "charset,UTF-8\n").expect("descript");
    for (dir, name) in [("ghost/A/shell/master", SHELL), ("balloon/kaku", BALLOON)] {
        let dir = tmp.child(dir);
        std::fs::create_dir_all(&dir).expect("フォルダを組む");
        let descript = format!("charset,UTF-8\nname,{name}\n");
        std::fs::write(dir.join("descript.txt"), descript).expect("descript");
    }
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    let ctx = boot_context_named(root.dir(), &root, "A", "StayseeBalloon");

    let (tx, _rx) = mpsc::channel();
    let mut world = World::new();
    let ghost_root = ctx.startup.cfg.ghost_root.clone();
    world.insert_resource(ctx);
    seat_for_test(
        &mut world,
        GhostSession::for_test(Some(tx.clone()), ghost_root),
    );
    wire_menu(&mut world, tx);
    ghost_frame::register(&mut world);
    ghost_swap_frame::register(&mut world);
    shell_frame::register(&mut world);
    balloon_frame::register(&mut world);
    install_frame::register(&mut world);
    roots_frame::register(&mut world);
    update_frame::register(&mut world);
    reset_pos_frame::register(&mut world);
    reset_balloon_pos_frame::register(&mut world);
    close_all_frame::register(&mut world);
    os_notification_frame::register(&mut world);
    start_menu_frame::register(&mut world, false);
    if swap_on {
        ghost_swap::install(&mut world);
        ghost_swap::enter_for_test(&mut world, GhostSeatId::FIRST);
    }

    let snapshot = staged_menu(&world).registry.snapshot(
        &world,
        &MenuContext {
            seat: GhostSeatId::FIRST,
            scope: 0,
        },
    );
    build(snapshot, &CaptionMap::default()).entries
}

/// 計画の全部の行（名前と絵）。
fn rows() -> Vec<(String, Option<MenuIcon>)> {
    let mut rows = Vec::new();
    walk(&entries(false), &mut rows);
    rows
}

fn walk(entries: &[PlanEntry], rows: &mut Vec<(String, Option<MenuIcon>)>) {
    for entry in entries {
        match entry {
            PlanEntry::Item { label, icon, .. } => rows.push((label.clone(), icon.clone())),
            PlanEntry::Submenu {
                label,
                icon,
                children,
                ..
            } => {
                rows.push((label.clone(), icon.clone()));
                walk(children, rows);
            }
            PlanEntry::Separator => {}
        }
    }
}

fn glyph(label: &str, icon: &Option<MenuIcon>) -> &'static str {
    match icon {
        Some(MenuIcon::Glyph(d)) => d,
        other => panic!("「{label}」に図形が無い: {other:?}"),
    }
}

#[test]
fn every_fixed_row_has_its_own_glyph_and_list_children_have_none() {
    let (fixed, listed): (Vec<_>, Vec<_>) = rows()
        .into_iter()
        .partition(|(label, _)| FIXED.contains(&label.as_str()));

    let mut labels: Vec<&str> = fixed.iter().map(|(label, _)| label.as_str()).collect();
    labels.sort_unstable();
    let mut expected = FIXED;
    expected.sort_unstable();
    assert_eq!(labels, expected);

    let mut glyphs: Vec<&str> = fixed.iter().map(|(l, i)| glyph(l, i)).collect();
    glyphs.sort_unstable();
    glyphs.dedup();
    assert_eq!(glyphs.len(), 22, "同じ図形を 2 つの行に当てている");

    // ゴースト（2 枠）・シェル・バルーン・置き場（2 枠）の子が 1 つずつ在る。
    let names: Vec<&str> = listed.iter().map(|(label, _)| label.as_str()).collect();
    assert!(
        names.contains(&SHELL) && names.contains(&BALLOON),
        "{names:?}"
    );
    assert_eq!(listed.len(), 6, "{names:?}");
    for (label, icon) in listed {
        assert_eq!(icon, None, "一覧の中の項目「{label}」");
    }
}

#[test]
fn glyphs_use_only_move_line_curve_close_within_16() {
    let mut checked = 0;
    for (label, icon) in rows() {
        if !FIXED.contains(&label.as_str()) {
            continue;
        }
        let d = glyph(&label, &icon);
        assert!(d.starts_with('M'), "「{label}」: {d}");
        for part in d.split(['M', 'L', 'C', 'Z', 'z', ' ']) {
            if part.is_empty() {
                continue;
            }
            let value: f32 = part
                .parse()
                .unwrap_or_else(|_| panic!("「{label}」の {part:?} は数でない"));
            assert!((0.0..=16.0).contains(&value), "「{label}」の座標 {value}");
        }
        checked += 1;
    }
    assert_eq!(checked, 22);
}

/// 図形の行には、描く側がチェックの印の型を使わない。1 段目の全部が図形の行なら、左端がずれない。
#[test]
fn every_first_level_row_keeps_its_glyph_while_the_swap_mode_is_checked() {
    let mut checked_rows = Vec::new();
    let mut count = 0;
    for entry in entries(true) {
        let (label, icon, checked) = match entry {
            PlanEntry::Item {
                label,
                icon,
                checked,
                ..
            } => (label, icon, checked),
            PlanEntry::Submenu { label, icon, .. } => (label, icon, false),
            PlanEntry::Separator => continue,
        };
        glyph(&label, &icon);
        count += 1;
        if checked {
            checked_rows.push(label);
        }
    }
    assert_eq!(count, 15);
    assert_eq!(checked_rows, ["交代モード"]);
}
