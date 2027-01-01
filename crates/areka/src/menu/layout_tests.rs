//! 並びの表（[`SECTIONS`]）と計画の組み立て（[`build`]）を合わせた決定論テスト。
//!
//! 確かめること: 18 枠が全部在るときの並び・一部の枠が無いときの区切り線とまとめの見出し・
//! まとめの見出しの選べる選べない・まとめた項目の枠と動作・問い合わせる名前。
//!
//! 期待値はすべて書き下した値で、[`SECTIONS`]・[`Frame::ALL`]・[`build`] から導かない。

use std::rc::Rc;

use bevy_ecs::prelude::*;

use super::*;
use crate::menu::captions::{self, CaptionMap};
use crate::menu::plan::{MenuPlan, PlanEntry, build};
use crate::menu::{ItemBody, MenuContext, MenuItem};

/// 選ばれた項目の名札を残す場所。
#[derive(Resource, Default)]
struct Trace(Vec<&'static str>);

fn item(label: &str, resource: Option<&'static str>, body: ItemBody) -> MenuItem {
    MenuItem {
        icon: None,
        label: label.to_string(),
        caption_resource: resource,
        enabled: true,
        checked: None,
        body,
    }
}

/// 選ぶと `tag` を [`Trace`] へ積む動作。
fn act(tag: &'static str) -> ItemBody {
    ItemBody::Action(Rc::new(move |world: &mut World, _| {
        world.get_resource_or_init::<Trace>().0.push(tag);
    }))
}

/// 名札が名前と同じ、リソース名の無い子。
fn child(label: &'static str) -> MenuItem {
    item(label, None, act(label))
}

/// 18 枠すべての登記の写し（登記の添字の順）。名前とリソース名は本番の枠と同じ。
pub(in crate::menu) fn full_snapshot() -> Vec<(Frame, MenuItem)> {
    let list = |children| ItemBody::Submenu(children);
    [
        (Frame::Ghost, list(vec![child("さくら")])),
        (Frame::CallGhost, list(vec![child("うにゅう")])),
        (Frame::GhostSwap, act("ghost_swap")),
        (Frame::Shell, list(vec![child("夏服")])),
        (Frame::Balloon, list(vec![child("丸い枠")])),
        (Frame::ResetPosition, act("reset_position")),
        (Frame::ResetBalloonPosition, act("reset_balloon")),
        (Frame::Update, act("update")),
        (Frame::Install, act("install")),
        (Frame::RootAdd, act("root_add")),
        (Frame::RootFront, list(vec![child("D:/front")])),
        (Frame::RootRemove, list(vec![child("D:/remove")])),
        (Frame::OsNotification, act("os_notification")),
        (Frame::StartMenu, act("start_menu")),
        (Frame::Settings, act("settings")),
        (
            Frame::Info,
            list(vec![
                item("説明書", Some("readmebutton.caption"), act("readme")),
                item(
                    "バージョン情報",
                    Some("firststaffbutton.caption"),
                    act("version"),
                ),
            ]),
        ),
        (Frame::Close, act("close")),
        (Frame::CloseAll, act("close_all")),
    ]
    .into_iter()
    .map(|(frame, body)| {
        let label = captions::default_label(frame);
        (frame, item(label, captions::resource_for(frame), body))
    })
    .collect()
}

/// [`full_snapshot`] から作ったメニューの姿。項目は「番号 名前」、見出しは「名前 ▸」、子は字下げ。
pub(in crate::menu) const FULL_OUTLINE: [&str; 32] = [
    "ゴースト ▸",
    "  1 さくら",
    "他のゴーストを呼ぶ ▸",
    "  2 うにゅう",
    "3 交代モード",
    "──",
    "シェル ▸",
    "  4 夏服",
    "バルーン ▸",
    "  5 丸い枠",
    "位置を戻す ▸",
    "  6 シェル位置初期化",
    "  7 バルーン位置初期化",
    "──",
    "8 ネットワーク更新",
    "9 インストール…",
    "置き場 ▸",
    "  10 置き場を追加…",
    "  置き場を先頭へ ▸",
    "    11 D:/front",
    "  置き場を外す ▸",
    "    12 D:/remove",
    "──",
    "13 通知を受け取る",
    "14 スタートメニューに登録",
    "15 設定…",
    "情報 ▸",
    "  16 説明書",
    "  17 バージョン情報",
    "──",
    "18 終了",
    "19 すべて終了",
];

/// 計画の姿。選べない行には「（灰色）」を付ける。
fn outline(entries: &[PlanEntry]) -> Vec<String> {
    fn walk(entries: &[PlanEntry], indent: &str, out: &mut Vec<String>) {
        let grey = |enabled: bool| if enabled { "" } else { "（灰色）" };
        for entry in entries {
            match entry {
                PlanEntry::Item {
                    id, label, enabled, ..
                } => out.push(format!("{indent}{id} {label}{}", grey(*enabled))),
                PlanEntry::Submenu {
                    label,
                    enabled,
                    children,
                    ..
                } => {
                    out.push(format!("{indent}{label} ▸{}", grey(*enabled)));
                    walk(children, &format!("{indent}  "), out);
                }
                PlanEntry::Separator => out.push(format!("{indent}──")),
            }
        }
    }
    let mut out = Vec::new();
    walk(entries, "", &mut out);
    out
}

/// 挙げた枠だけを残した計画。
fn plan_of(frames: &[Frame]) -> MenuPlan {
    let mut snapshot = full_snapshot();
    snapshot.retain(|(frame, _)| frames.contains(frame));
    build(snapshot, &CaptionMap::default())
}

/// 挙げた枠を選べなくした、全部の枠の計画。
fn plan_disabling(frames: &[Frame]) -> MenuPlan {
    let mut snapshot = full_snapshot();
    for (frame, item) in &mut snapshot {
        item.enabled = !frames.contains(frame);
    }
    build(snapshot, &CaptionMap::default())
}

/// 1 段目の行（子を除く）から、名前の合う見出しの選べる選べないを読む。
fn heading_enabled(plan: &MenuPlan, name: &str) -> bool {
    plan.entries
        .iter()
        .find_map(|entry| match entry {
            PlanEntry::Submenu { label, enabled, .. } if label == name => Some(*enabled),
            _ => None,
        })
        .unwrap_or_else(|| panic!("見出し「{name}」が無い: {:?}", outline(&plan.entries)))
}

#[test]
fn every_frame_is_placed_exactly_once() {
    let mut placed: Vec<usize> = SECTIONS
        .iter()
        .flat_map(|section| section.iter())
        .flat_map(|row| match row {
            Row::Frame(frame) => std::slice::from_ref(frame),
            Row::Group(group) => group.frames,
        })
        .map(|frame| *frame as usize)
        .collect();
    placed.sort_unstable();
    assert_eq!(placed, (0..18).collect::<Vec<_>>());
    assert_eq!(Frame::ALL.len(), 18);
}

#[test]
fn all_eighteen_frames_make_fifteen_rows_and_four_separators() {
    let plan = build(full_snapshot(), &CaptionMap::default());

    assert_eq!(outline(&plan.entries), FULL_OUTLINE);
    let separators = plan
        .entries
        .iter()
        .filter(|e| **e == PlanEntry::Separator)
        .count();
    assert_eq!((plan.entries.len() - separators, separators), (15, 4));
    assert_eq!(plan.item_count(), 19);
}

/// 「スタートメニューに登録」の枠が無ければ、行も区切り線も番号もその枠が無いときの姿になる。
#[test]
fn without_the_start_menu_frame_the_outline_has_no_trace_of_it() {
    let mut snapshot = full_snapshot();
    snapshot.retain(|(frame, _)| *frame != Frame::StartMenu);

    let plan = build(snapshot, &CaptionMap::default());

    assert_eq!(
        outline(&plan.entries),
        [
            "ゴースト ▸",
            "  1 さくら",
            "他のゴーストを呼ぶ ▸",
            "  2 うにゅう",
            "3 交代モード",
            "──",
            "シェル ▸",
            "  4 夏服",
            "バルーン ▸",
            "  5 丸い枠",
            "位置を戻す ▸",
            "  6 シェル位置初期化",
            "  7 バルーン位置初期化",
            "──",
            "8 ネットワーク更新",
            "9 インストール…",
            "置き場 ▸",
            "  10 置き場を追加…",
            "  置き場を先頭へ ▸",
            "    11 D:/front",
            "  置き場を外す ▸",
            "    12 D:/remove",
            "──",
            "13 通知を受け取る",
            "14 設定…",
            "情報 ▸",
            "  15 説明書",
            "  16 バージョン情報",
            "──",
            "17 終了",
            "18 すべて終了",
        ]
    );
}

#[test]
fn the_order_of_the_snapshot_does_not_matter() {
    let mut snapshot = full_snapshot();
    snapshot.reverse();

    let plan = build(snapshot, &CaptionMap::default());

    assert_eq!(outline(&plan.entries), FULL_OUTLINE);
}

/// まとまりが丸ごと無い所は、間でも先頭でも末尾でも区切り線を増やさない。
#[test]
fn missing_sections_leave_no_stray_separator() {
    assert_eq!(
        outline(&plan_of(&[Frame::GhostSwap, Frame::Settings, Frame::Close]).entries),
        ["1 交代モード", "──", "2 設定…", "──", "3 終了"],
        "間の 2 つが無い"
    );
    assert_eq!(
        outline(&plan_of(&[Frame::Update, Frame::Settings]).entries),
        ["1 ネットワーク更新", "──", "2 設定…"],
        "先頭と末尾が無い"
    );
    assert_eq!(
        outline(&plan_of(&[Frame::CloseAll]).entries),
        ["1 すべて終了"]
    );
    assert!(plan_of(&[]).entries.is_empty());
}

#[test]
fn a_group_shows_only_its_registered_children_and_vanishes_without_any() {
    assert_eq!(
        outline(
            &plan_of(&[
                Frame::GhostSwap,
                Frame::ResetBalloonPosition,
                Frame::Install,
                Frame::RootRemove,
                Frame::Close,
            ])
            .entries
        ),
        [
            "1 交代モード",
            "──",
            "位置を戻す ▸",
            "  2 バルーン位置初期化",
            "──",
            "3 インストール…",
            "置き場 ▸",
            "  置き場を外す ▸",
            "    4 D:/remove",
            "──",
            "5 終了",
        ],
        "子が 1 つだけでも見出しの下に置く"
    );
    assert_eq!(
        outline(&plan_of(&[Frame::Shell, Frame::Update, Frame::Install]).entries),
        [
            "シェル ▸",
            "  1 夏服",
            "──",
            "2 ネットワーク更新",
            "3 インストール…",
        ],
        "子の無いまとめの見出しは出ない"
    );
}

/// 選べない子が混じっていても見出しは選べ、全部が選べないときだけ見出しも選べない。
#[test]
fn a_group_is_disabled_only_when_every_child_is_disabled() {
    let some = plan_disabling(&[Frame::ResetPosition, Frame::RootAdd, Frame::RootFront]);
    assert!(heading_enabled(&some, "位置を戻す"));
    assert!(heading_enabled(&some, "置き場"), "選べる子の見出しが 1 つ");

    let positions = plan_disabling(&[Frame::ResetPosition, Frame::ResetBalloonPosition]);
    assert!(!heading_enabled(&positions, "位置を戻す"));
    assert!(heading_enabled(&positions, "置き場"));

    let roots = plan_disabling(&[Frame::RootAdd, Frame::RootFront, Frame::RootRemove]);
    assert!(heading_enabled(&roots, "位置を戻す"));
    assert!(!heading_enabled(&roots, "置き場"));
}

/// 供給関数が選べない見出しとして返した空の一覧は、1 段目でもまとめの見出しの下でもそのまま残る。
#[test]
fn empty_lists_stay_as_disabled_headings() {
    let lists = [
        Frame::Ghost,
        Frame::CallGhost,
        Frame::Shell,
        Frame::Balloon,
        Frame::RootFront,
        Frame::RootRemove,
    ];
    let mut snapshot = full_snapshot();
    snapshot.retain(|(frame, _)| lists.contains(frame));
    for (_, item) in &mut snapshot {
        item.enabled = false;
        item.body = ItemBody::Submenu(Vec::new());
    }

    let plan = build(snapshot, &CaptionMap::default());

    assert_eq!(
        outline(&plan.entries),
        [
            "ゴースト ▸（灰色）",
            "他のゴーストを呼ぶ ▸（灰色）",
            "──",
            "シェル ▸（灰色）",
            "バルーン ▸（灰色）",
            "──",
            "置き場 ▸（灰色）",
            "  置き場を先頭へ ▸（灰色）",
            "  置き場を外す ▸（灰色）",
        ]
    );
}

/// まとめの見出しの下へ移した 5 つの枠の項目は、元の枠と元の動作に結び付いたままである。
#[test]
fn grouped_items_keep_their_frame_and_action() {
    let plan = build(full_snapshot(), &CaptionMap::default());
    let chosen: Vec<(u32, Frame, Vec<&str>)> = [6, 7, 10, 11, 12]
        .into_iter()
        .map(|id| {
            let (frame, action) = plan.action(id).expect("選べる項目");
            let mut world = World::new();
            action(
                &mut world,
                &MenuContext {
                    seat: areka_placement::seat::GhostSeatId::FIRST,
                    scope: 0,
                },
            );
            (
                id,
                frame.expect("登記の項目には枠がある"),
                world.resource::<Trace>().0.clone(),
            )
        })
        .collect();

    assert_eq!(
        chosen,
        [
            (6, Frame::ResetPosition, vec!["reset_position"]),
            (7, Frame::ResetBalloonPosition, vec!["reset_balloon"]),
            (10, Frame::RootAdd, vec!["root_add"]),
            (11, Frame::RootFront, vec!["D:/front"]),
            (12, Frame::RootRemove, vec!["D:/remove"]),
        ]
    );
}

/// 案内の項目は全部の枠が在っても先頭で、その下の行は番号も含めて変わらない。
#[test]
fn the_guide_goes_above_the_first_section() {
    let plan = build(full_snapshot(), &CaptionMap::default()).with_leading_item(
        "案内".into(),
        Frame::Info,
        Rc::new(|_, _| {}),
    );

    assert_eq!(
        outline(&plan.entries),
        [&["20 案内", "──"][..], &FULL_OUTLINE[..]].concat()
    );
}

/// まとめの見出しの名前は問い合わせず、問い合わせた名前の全部に返事があっても変わらない。
/// 見出しの下へ移した項目は、返った文言を使う。
#[test]
fn group_labels_are_never_asked_nor_replaced() {
    let ids = captions::query_ids(&full_snapshot(), None);
    let names: Vec<&str> = ids.iter().map(|id| id.as_str()).collect();
    assert_eq!(
        names,
        [
            "ghostrootbutton.caption",
            "callghostrootbutton.caption",
            "shellrootbutton.caption",
            "balloonrootbutton.caption",
            "switchmovetodefaultpositionbutton.caption",
            "resetballoonpositionbutton.caption",
            "updatebuttoncaption",
            "updatebutton.caption",
            "ghostinstallbutton.caption",
            "configurationbutton.caption",
            "inforootbutton.caption",
            "readmebutton.caption",
            "firststaffbutton.caption",
            "closebutton.caption",
            "quitbutton.caption",
        ]
    );

    let mut answers = CaptionMap::default();
    for id in [
        "switchmovetodefaultpositionbutton.caption",
        "resetballoonpositionbutton.caption",
        "updatebutton.caption",
    ] {
        answers.insert(id, format!("返事 {id}"));
    }
    let plan = build(full_snapshot(), &answers);
    assert_eq!(
        outline(&plan.entries)[10..17],
        [
            "位置を戻す ▸",
            "  6 返事 switchmovetodefaultpositionbutton.caption",
            "  7 返事 resetballoonpositionbutton.caption",
            "──",
            "8 返事 updatebutton.caption",
            "9 インストール…",
            "置き場 ▸",
        ]
    );
}
