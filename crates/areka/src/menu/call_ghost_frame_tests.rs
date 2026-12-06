//! 「他のゴーストを呼ぶ」枠の決定論テスト。
//!
//! 確かめること: 子は「ゴースト」枠と同じ名前と順で並ぶこと・どこかの席で動いているゴーストは印つきで
//! 灰色になること・見出しはリソース `callghostrootbutton.caption`（引けなければ既定名）で出ること・
//! 子を選ぶとフォルダ名で指す「手動」で `OnGhostCalling` を送る呼び出しが入口を通ること・
//! 起動の文脈が無ければ選べない見出しだけが出ること。

use areka_session::ghost_seats_test_support::seat_for_test;
use std::sync::mpsc::{self, Receiver};

use areka_ghost::BasewareRoot;
use areka_kanade::KanadeMsg;
use bevy_ecs::world::World;
use log_capture_kit::capture;
use temp_path_kit::TempPath;

use crate::menu::captions::CaptionMap;
use crate::menu::ghost_frame::tests::{boot_context, shape};
use crate::menu::plan::{PlanEntry, build};
use crate::menu::{Frame, ItemBody, MenuAction, MenuContext, MenuItem, wire_menu};
use areka_session::boot_config::BootContext;
use areka_session::ghost_session::GhostSession;

fn put_ghost(tmp: &TempPath, folder: &str, descript: &str) {
    let master = tmp.child("ghost").join(folder).join("ghost").join("master");
    std::fs::create_dir_all(&master).expect("フォルダを組む");
    std::fs::write(master.join("descript.txt"), descript).expect("descript");
}

/// 根に 3 体: `A`（`name`＝Alice・`sakura.name`＝さくら）・`B`（`name` 無し）・`C`（`name`＝Carol）。
fn fixture_root(tmp: &TempPath) -> BasewareRoot {
    put_ghost(tmp, "A", "charset,UTF-8\nname,Alice\nsakura.name,さくら\n");
    put_ghost(tmp, "B", "charset,UTF-8\n");
    put_ghost(tmp, "C", "charset,UTF-8\nname,Carol\n");
    BasewareRoot::new(tmp.path().to_path_buf())
}

/// 「ゴースト」枠の登記（「他のゴーストを呼ぶ」枠もここから登記される）を済ませた World。
/// 文脈があれば今のゴーストの席を 1 つ据える。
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
    crate::menu::ghost_frame::register(&mut world);
    (world, rx)
}

fn menu() -> MenuContext {
    MenuContext {
        seat: areka_placement::seat::GhostSeatId::FIRST,
        scope: 0,
    }
}

fn item_of(world: &World, wanted: Frame) -> Option<MenuItem> {
    crate::menu::staged_menu(world)
        .registry
        .snapshot(world, &menu())
        .into_iter()
        .find_map(|(frame, item)| (frame == wanted).then_some(item))
}

fn child_action(item: &MenuItem, label: &str) -> MenuAction {
    let ItemBody::Submenu(children) = &item.body else {
        panic!("「他のゴーストを呼ぶ」枠は子を持つ見出しのはず");
    };
    let child = children
        .iter()
        .find(|c| c.label == label)
        .unwrap_or_else(|| panic!("子 {label} が無い"));
    match &child.body {
        ItemBody::Action(action) => action.clone(),
        ItemBody::Submenu(_) => panic!("子は葉のはず"),
    }
}

/// 子は「ゴースト」枠と同じ名前と順。動いている `A`（今の席）だけが印つきで灰色、ほかは選べる。
#[test]
fn children_share_the_ghost_list_and_running_ghost_is_checked_and_grey() {
    let tmp = TempPath::new("call-ghost-frame-list");
    let root = fixture_root(&tmp);
    let (world, _rx) = wired_world(Some(boot_context(&root, "A")));

    let item = item_of(&world, Frame::CallGhost).expect("「他のゴーストを呼ぶ」枠が登記されている");
    let ghost = item_of(&world, Frame::Ghost).expect("「ゴースト」枠");
    let names =
        |item: &MenuItem| -> Vec<String> { shape(item).3.into_iter().map(|c| c.0).collect() };
    assert_eq!(
        names(&item),
        names(&ghost),
        "名前と順は「ゴースト」枠と同じ"
    );
    assert_eq!(
        shape(&item),
        (
            "他のゴーストを呼ぶ".to_owned(),
            Some("callghostrootbutton.caption"),
            true,
            vec![
                ("Alice".to_owned(), false, Some(true)),
                ("B".to_owned(), true, Some(false)),
                ("Carol".to_owned(), true, Some(false)),
            ],
        )
    );
}

/// 見出しはリソースが引ければその文字列、引けなければ既定名「他のゴーストを呼ぶ」。
/// 枠は「ゴースト」の直後で、間に区切り線は入らない。
#[test]
fn caption_uses_the_resource_or_the_default_and_sits_right_after_ghost() {
    let tmp = TempPath::new("call-ghost-frame-caption");
    let root = fixture_root(&tmp);
    let (world, _rx) = wired_world(Some(boot_context(&root, "A")));
    let labels = |captions: &CaptionMap| -> Vec<String> {
        let snapshot = crate::menu::staged_menu(&world)
            .registry
            .snapshot(&world, &menu());
        build(snapshot, captions)
            .entries
            .into_iter()
            .map(|e| match e {
                PlanEntry::Item { label, .. } | PlanEntry::Submenu { label, .. } => label,
                PlanEntry::Separator => "---".to_owned(),
            })
            .collect()
    };

    let mut captions = CaptionMap::default();
    captions.insert("callghostrootbutton.caption", "相方を呼ぶ".to_owned());
    assert_eq!(
        (labels(&CaptionMap::default()), labels(&captions)),
        (
            vec![
                "ゴースト".to_owned(),
                "他のゴーストを呼ぶ".to_owned(),
                "---".to_owned(),
                "説明書".to_owned(),
                "---".to_owned(),
                "終了".to_owned(),
            ],
            vec![
                "ゴースト".to_owned(),
                "相方を呼ぶ".to_owned(),
                "---".to_owned(),
                "説明書".to_owned(),
                "---".to_owned(),
                "終了".to_owned(),
            ],
        )
    );
}

/// 起動の文脈が無ければ選べない見出しだけ。
#[test]
fn without_boot_context_only_a_disabled_frame_is_shown() {
    let (world, _rx) = wired_world(None);

    assert_eq!(
        item_of(&world, Frame::CallGhost).map(|i| shape(&i)),
        Some((
            "他のゴーストを呼ぶ".to_owned(),
            Some("callghostrootbutton.caption"),
            false,
            vec![]
        ))
    );
}

/// 子を選ぶと、メニューを出した席から「手動」で `OnGhostCalling` を送る呼び出しが入口を通る
/// （Ref1＝`manual`・Ref2＝呼ばれる側の名前）。今のゴーストは切り替えない。
#[test]
fn selecting_a_child_requests_a_manual_call_through_the_entrance() {
    let tmp = TempPath::new("call-ghost-frame-select");
    let root = fixture_root(&tmp);
    let (mut world, rx) = wired_world(Some(boot_context(&root, "A")));
    let action = child_action(&item_of(&world, Frame::CallGhost).expect("枠"), "Carol");

    let ((), events) = capture(|| action(&mut world, &menu()));

    let sent: Vec<_> = rx
        .try_iter()
        .map(|m| match m {
            KanadeMsg::AwaitTalkGap {
                raise: Some(raise), ..
            } => (
                raise.id,
                raise.references[1].clone(),
                raise.references[2].clone(),
            ),
            _ => panic!("呼び出しの台詞の切れ目の待ち以外が送られた"),
        })
        .collect();
    let selected: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("menu_call_ghost_selected"))
        .collect();
    assert_eq!(
        (sent, selected.len()),
        (
            vec![(
                "OnGhostCalling".to_owned(),
                "manual".to_owned(),
                "Carol".to_owned()
            )],
            1
        ),
        "{events:?}"
    );
}
