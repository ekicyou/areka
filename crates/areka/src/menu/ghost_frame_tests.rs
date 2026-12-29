//! 「ゴースト」枠の決定論テスト。
//!
//! 確かめること: 目録の並びのまま子が並び、ラベルは `name`（無ければフォルダ名）で `sakura.name`
//! ではないこと・今のゴーストだけに印が付くこと・メニューを出すたびに目録を読み直すこと・
//! 0 体でも枠が出ること・起動の文脈が無ければ無効の枠だけが出ること・子を選ぶとフォルダ名で指す
//! 「手動」の切替要求が入口を通って kanade へ届くこと・結線をやり直すと登記が新品になること。
//! 実行系は起こさない（置き場には kanade の送出端だけを持つ中身を据え、受信端で送出を数える）。
//! 本番の結線（`ghost_session::boot_wired` が `wire_menu` の直後に登記する）は
//! `ghost_session_restart_tests.rs` の 2 周の登記の一覧が確かめる。

use areka_placement::seat::SeatMapForTest as _;
use areka_session::ghost_seats_test_support::seat_for_test;
use std::sync::mpsc::{self, Receiver};

use areka_ghost::BasewareRoot;
use areka_kanade::{ChangeOrigin, KanadeMsg};
use areka_reactor::{MenuIcon, MenuPicture};
use bevy_ecs::world::World;
use log_capture_kit::capture;
use temp_path_kit::TempPath;

use super::*;
use crate::menu::captions::CaptionMap;
use crate::menu::plan::{PlanEntry, build};
use crate::menu::{MenuAction, wire_menu};
use crate::session_tests::events_named;
use areka_interface::boot_context::BootContext;
use areka_interface::switch_in_flight::SwitchInFlight;
use areka_session::ghost_session::GhostSession;
use areka_session::reload::test_support::boot_context_named;

// ---------------------------------------------------------------- 道具立て

/// 根の `ghost/<folder>/ghost/master/descript.txt` を書く。
fn put_ghost(tmp: &TempPath, folder: &str, descript: &str) {
    let master = tmp.child("ghost").join(folder).join("ghost").join("master");
    std::fs::create_dir_all(&master).expect("フォルダを組む");
    std::fs::write(master.join("descript.txt"), descript).expect("descript");
}

/// 根に 2 体: `A`（`name`＝Alice・`sakura.name`＝さくら）と `B`（`name` も `sakura.name` も無い）。
fn fixture_root(tmp: &TempPath) -> BasewareRoot {
    put_ghost(tmp, "A", "charset,UTF-8\nname,Alice\nsakura.name,さくら\n");
    put_ghost(tmp, "B", "charset,UTF-8\n");
    BasewareRoot::new(tmp.path().to_path_buf())
}

/// 今のゴーストを `current` のフォルダとする起動の文脈。
pub(crate) fn boot_context(root: &BasewareRoot, current: &str) -> BootContext {
    boot_context_named(root.dir(), root, current, "StayseeBalloon")
}

/// メニューを結線し「ゴースト」枠を登記した World と kanade の受信端。文脈は `ctx` があれば据え、
/// 置き場には kanade の送出端だけを持つ中身（今のゴーストの根）を据える。
fn wired_world(ctx: Option<BootContext>) -> (World, Receiver<KanadeMsg>) {
    let (tx, rx) = mpsc::channel();
    let mut world = World::new();
    if let Some(ctx) = ctx {
        let ghost_root = ctx.startup.cfg.ghost_root.clone();
        world.insert_resource(ctx);
        seat_for_test(
            &mut world,
            GhostSession::for_test(Some(tx.clone()), ghost_root),
        );
    }
    wire_menu(&mut world, tx);
    register(&mut world);
    (world, rx)
}

/// メニューを出したときの「ゴースト」枠の項目（登記が無ければ `None`）。
fn ghost_item(world: &World) -> Option<MenuItem> {
    crate::menu::staged_menu(world)
        .registry
        .snapshot(
            world,
            &MenuContext {
                seat: areka_placement::seat::GhostSeatId::FIRST,
                scope: 0,
            },
        )
        .into_iter()
        .find_map(|(frame, item)| (frame == Frame::Ghost).then_some(item))
}

/// 枠の見出し（既定名・リソース名・有効）と子の（ラベル・有効・印）の列。
pub(crate) type FrameShape = (
    String,
    Option<&'static str>,
    bool,
    Vec<(String, bool, Option<bool>)>,
);

pub(crate) fn shape(item: &MenuItem) -> FrameShape {
    let children = match &item.body {
        ItemBody::Submenu(children) => children
            .iter()
            .map(|c| (c.label.clone(), c.enabled, c.checked))
            .collect(),
        ItemBody::Action(_) | ItemBody::Choice { .. } => {
            panic!("「ゴースト」枠は子を持つ見出しのはず")
        }
    };
    (
        item.label.clone(),
        item.caption_resource,
        item.enabled,
        children,
    )
}

/// ラベル `label` の子の動作。
fn child_action(item: &MenuItem, label: &str) -> MenuAction {
    let ItemBody::Submenu(children) = &item.body else {
        panic!("「ゴースト」枠は子を持つ見出しのはず");
    };
    let child = children
        .iter()
        .find(|c| c.label == label)
        .unwrap_or_else(|| panic!("子 {label} が無い"));
    match &child.body {
        ItemBody::Choice { action, .. } => action.clone(),
        _ => panic!("子は選ぶ行のはず"),
    }
}

// ---------------------------------------------------------------- 列挙

/// 2 体の目録で子 2 つ・目録の並び・ラベルは `name`（無ければフォルダ名・`sakura.name` ではない）・
/// 今のゴースト（`B`＝先頭でない方）だけに印。
#[test]
fn two_ghosts_listed_in_catalog_order_with_current_mark() {
    let tmp = TempPath::new("ghost-frame-two");
    let root = fixture_root(&tmp);
    let (world, _rx) = wired_world(Some(boot_context(&root, "B")));

    let item = ghost_item(&world).expect("「ゴースト」枠が登記されている");
    assert_eq!(
        shape(&item),
        (
            "ゴースト".to_owned(),
            Some("ghostrootbutton.caption"),
            true,
            vec![
                ("Alice".to_owned(), true, Some(false)),
                ("B".to_owned(), true, Some(true)),
            ],
        )
    );
}

/// メニューを出すたびに目録を読み直す: 登記の後に足したゴーストも次の表示に出る。
#[test]
fn catalog_is_read_every_time_the_menu_is_shown() {
    let tmp = TempPath::new("ghost-frame-reread");
    let root = fixture_root(&tmp);
    let (world, _rx) = wired_world(Some(boot_context(&root, "A")));
    let first = ghost_item(&world).map(|i| shape(&i).3.len());

    put_ghost(&tmp, "C", "charset,UTF-8\nname,Carol\n");
    let second = ghost_item(&world).map(|i| shape(&i).3);

    assert_eq!(
        (first, second),
        (
            Some(2),
            Some(vec![
                ("Alice".to_owned(), true, Some(true)),
                ("B".to_owned(), true, Some(false)),
                ("Carol".to_owned(), true, Some(false)),
            ])
        )
    );
}

/// 0 体でも枠は出る（子 0・選べない見出し）。
#[test]
fn empty_catalog_still_shows_the_frame() {
    let tmp = TempPath::new("ghost-frame-empty");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    let (world, _rx) = wired_world(Some(boot_context(&root, "A")));

    assert_eq!(
        ghost_item(&world).map(|i| shape(&i)),
        Some((
            "ゴースト".to_owned(),
            Some("ghostrootbutton.caption"),
            false,
            vec![]
        ))
    );
}

/// 起動の文脈が無ければ無効の枠だけが出る。
#[test]
fn without_boot_context_only_a_disabled_frame_is_shown() {
    let (world, _rx) = wired_world(None);

    assert_eq!(
        ghost_item(&world).map(|i| shape(&i)),
        Some((
            "ゴースト".to_owned(),
            Some("ghostrootbutton.caption"),
            false,
            vec![]
        ))
    );
}

/// 子の絵は、descript に `icon` の在るゴーストの行にだけ、そのゴーストのフォルダを元に付く。
#[test]
fn only_children_whose_descript_has_icon_get_a_picture() {
    let tmp = TempPath::new("ghost-frame-picture");
    let root = fixture_root(&tmp);
    put_ghost(&tmp, "A", "charset,UTF-8\nname,Alice\nicon,face.ico\n");
    let (world, _rx) = wired_world(Some(boot_context(&root, "B")));

    assert_eq!(
        pictures(&ghost_item(&world).expect("枠")),
        [
            ("Alice".to_owned(), Some(picture(&root, "A", "face.ico"))),
            ("B".to_owned(), None),
        ]
    );
}

/// 印の付いた今のゴーストも含めて、探すフォルダ（最上位、`ghost/master/` の順）を引ける。
#[test]
fn every_child_including_the_current_has_folders_to_search() {
    let tmp = TempPath::new("ghost-frame-thumbnail");
    let root = fixture_root(&tmp);
    let (world, _rx) = wired_world(Some(boot_context(&root, "B")));
    let dirs = |folder: &str| {
        let top = root.ghost_dir(folder);
        Some(vec![top.clone(), top.join("ghost").join("master")])
    };

    assert_eq!(
        searched_dirs(ghost_item(&world).expect("枠")),
        [("Alice".to_owned(), dirs("A")), ("B".to_owned(), dirs("B")),]
    );
}

/// 枠の項目を計画にしたときの、子の（ラベル・サムネイルを探すフォルダ）の列。
pub(crate) fn searched_dirs(item: MenuItem) -> Vec<(String, Option<Vec<PathBuf>>)> {
    // 並びの表は枠の種類で中身を見分けないので、どの一覧も「ゴースト」枠として計画にする。
    let plan = build(vec![(Frame::Ghost, item)], &CaptionMap::default());
    let [PlanEntry::Submenu { children, .. }] = plan.entries.as_slice() else {
        panic!("子を持つ見出しが 1 つのはず: {:?}", plan.entries);
    };
    children
        .iter()
        .map(|child| match child {
            PlanEntry::Item { id, label, .. } => {
                (label.clone(), plan.thumbnail_dirs.get(id).cloned())
            }
            _ => panic!("子は葉のはず: {child:?}"),
        })
        .collect()
}

pub(crate) fn picture(root: &BasewareRoot, folder: &str, file: &str) -> MenuIcon {
    MenuIcon::Picture(MenuPicture {
        dir: root.ghost_dir(folder),
        file: file.to_owned(),
    })
}

/// 子の（ラベル・絵）の列。
pub(crate) fn pictures(item: &MenuItem) -> Vec<(String, Option<MenuIcon>)> {
    let ItemBody::Submenu(children) = &item.body else {
        panic!("子を持つ見出しのはず");
    };
    children
        .iter()
        .map(|c| (c.label.clone(), c.icon.clone()))
        .collect()
}

// ---------------------------------------------------------------- 選択

/// 子を選ぶと、フォルダ名で指し `OnGhostChanging` を送る「手動」の要求が入口を通って kanade へ
/// 届き、切替の予約が立つ。
#[test]
fn selecting_a_child_sends_a_manual_request_through_the_entrance() {
    let tmp = TempPath::new("ghost-frame-select");
    let root = fixture_root(&tmp);
    let (mut world, rx) = wired_world(Some(boot_context(&root, "A")));
    let action = child_action(&ghost_item(&world).expect("枠"), "B");

    let ((), events) = capture(|| {
        action(
            &mut world,
            &MenuContext {
                seat: areka_placement::seat::GhostSeatId::FIRST,
                scope: 0,
            },
        )
    });

    let sent: Vec<_> = rx
        .try_iter()
        .map(|m| match m {
            KanadeMsg::ChangeGhost(req) => (req.target.name, req.origin, req.raise_event),
            _ => panic!("切替の要求以外が送られた"),
        })
        .collect();
    let reserved = world
        .first_seat_map::<SwitchInFlight>()
        .map(|r| r.target.folder.clone());
    assert_eq!(
        (sent, reserved),
        (
            vec![("B".to_owned(), ChangeOrigin::Manual, true)],
            Some("B".to_owned())
        ),
        "{events:?}"
    );
}

// ---------------------------------------------------------------- 登記のやり直し

/// 結線をやり直すと登記は新品: 1 周目の余分な登記は消え、「ゴースト」枠と「他のゴーストを呼ぶ」枠は
/// 置き換えの記録なしに登記し直される。
#[test]
fn rewiring_gives_a_fresh_registration_with_the_ghost_frame() {
    let tmp = TempPath::new("ghost-frame-rewire");
    let root = fixture_root(&tmp);
    let (mut world, _rx) = wired_world(Some(boot_context(&root, "A")));
    crate::menu::register(
        &mut world,
        Frame::Shell,
        Rc::new(|_: &World, _: &MenuContext| MenuItem {
            icon: None,
            label: "1 周目の余分な登記".to_owned(),
            caption_resource: None,
            enabled: true,
            checked: None,
            body: ItemBody::Action(Rc::new(|_: &mut World, _: &MenuContext| {})),
        }),
    );

    let (tx2, _rx2) = mpsc::channel();
    let ((), events) = capture(|| {
        wire_menu(&mut world, tx2);
        register(&mut world);
    });

    let replaced = events_named(&events, "menu_registration_replaced").len();
    assert_eq!(
        (
            crate::menu::staged_menu(&world)
                .registry
                .registered_frames(),
            replaced,
            ghost_item(&world).map(|i| shape(&i).3.len()),
        ),
        (
            vec![
                Frame::Ghost,
                Frame::CallGhost,
                Frame::Settings,
                Frame::Info,
                Frame::Close
            ],
            0,
            Some(2)
        ),
        "{events:?}"
    );
}

// ---------------------------------------------------------------- 根の和

/// 2 つの根の和: 両方の根のゴーストが隠れ（先の根と同じフォルダ名の後ろの根の 1 体）を除いて
/// フォルダ名のバイト順に並び、今のゴースト（後ろの根の `a`）と同じフォルダ名として先の根の `A` に
/// 印が付く。
#[test]
fn union_of_two_roots_lists_both_and_marks_same_folder_name() {
    let first = TempPath::under_target("ghost-frame-union-first");
    let second = TempPath::under_target("ghost-frame-union-second");
    put_ghost(&first, "C", "charset,UTF-8\n");
    put_ghost(&first, "A", "charset,UTF-8\n");
    put_ghost(&second, "a", "charset,UTF-8\n");
    put_ghost(&second, "B", "charset,UTF-8\n");
    let second_root = BasewareRoot::new(second.path().to_path_buf());
    let mut ctx = boot_context(&second_root, "a");
    ctx.roots = areka_ghost::BasewareRoots::new(vec![
        BasewareRoot::new(first.path().to_path_buf()),
        second_root,
    ]);
    let (world, _rx) = wired_world(Some(ctx));

    assert_eq!(
        ghost_item(&world).map(|i| shape(&i).3),
        Some(vec![
            ("A".to_owned(), true, Some(true)),
            ("B".to_owned(), true, Some(false)),
            ("C".to_owned(), true, Some(false)),
        ])
    );
}
