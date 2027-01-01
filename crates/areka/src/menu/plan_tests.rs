//! 計画の組み立て（[`build`]）の決定論テスト。
//!
//! 確かめること: 未登記の枠が出ないこと・区切り線の位置・サブメニューの子の順と
//! チェック位置・無効の写し・識別子の一意性と逆引き・アクセラレータ記法 `&` の 2 系統。
//! 17 枠が全部在るときの並びとまとめの見出しは、表のテスト（`layout_tests.rs`）が確かめる。
//!
//! 期待値はすべて書き下した値で、[`build`] 自身から導かない。

use std::rc::Rc;

use bevy_ecs::prelude::*;

use super::*;
use crate::menu::MenuContext;

/// 選ばれた項目が自分の名札を残す場所。逆引きの取り違えはここに出る順序で見分ける。
#[derive(Resource, Default)]
struct Trace(Vec<&'static str>);

/// 動作を持つ葉。選ばれると `tag` を [`Trace`] へ積む。
fn leaf(label: &str, tag: &'static str) -> MenuItem {
    MenuItem {
        icon: None,
        label: label.to_string(),
        caption_resource: None,
        enabled: true,
        checked: None,
        body: ItemBody::Action(Rc::new(move |world: &mut World, _| {
            world.resource_mut::<Trace>().0.push(tag);
        })),
    }
}

/// 子項目を持つ見出し。
fn submenu(label: &str, children: Vec<MenuItem>) -> MenuItem {
    MenuItem {
        icon: None,
        label: label.to_string(),
        caption_resource: None,
        enabled: true,
        checked: None,
        body: ItemBody::Submenu(children),
    }
}

/// 期待値側の「有効でチェックの無い項目」。
fn plain(id: u32, label: &str) -> PlanEntry {
    PlanEntry::Item {
        icon: None,
        id,
        label: label.to_string(),
        enabled: true,
        checked: false,
    }
}

/// 文言だけを 1 件持つ表。
fn captions_with(id: &'static str, caption: &str) -> CaptionMap {
    let mut map = CaptionMap::default();
    map.insert(id, caption.to_string());
    map
}

/// 動作を 1 回行って、残った名札を返す。
fn run(plan: &MenuPlan, id: u32) -> (Frame, Vec<&'static str>) {
    let (frame, action) = plan.action(id).expect("選べる項目には動作がある");
    let mut world = World::new();
    world.init_resource::<Trace>();
    action(
        &mut world,
        &MenuContext {
            seat: areka_placement::seat::GhostSeatId::FIRST,
            scope: 0,
        },
    );
    let trace = world.resource::<Trace>().0.clone();
    (frame.expect("登記の項目には枠がある"), trace)
}

/// 探すフォルダを引けるのは選べる「選ぶ行」だけ（印の有無は問わない）。選んだときの動作は葉と同じに引ける。
/// 先頭に項目を足しても表は変わらない。
#[test]
fn only_selectable_choices_have_thumbnail_dirs() {
    let choice = |tag: &'static str, enabled, checked| {
        let item = leaf(tag, tag);
        let ItemBody::Action(action) = item.body else {
            panic!("葉のはず");
        };
        MenuItem {
            enabled,
            checked: Some(checked),
            body: ItemBody::Choice {
                action,
                thumbnail_dirs: vec![PathBuf::from(tag), PathBuf::from("next")],
            },
            ..item
        }
    };
    let children = vec![
        choice("plain", true, false),
        choice("marked", true, true),
        choice("grey", false, true),
        leaf("動作だけ", "action"),
    ];
    let plan = build(
        vec![(Frame::Ghost, submenu("ゴースト", children))],
        &CaptionMap::default(),
    )
    .with_leading_item("案内".into(), Frame::Info, guide_action());

    let dirs = |tag: &str| vec![PathBuf::from(tag), PathBuf::from("next")];
    assert_eq!(
        plan.thumbnail_dirs,
        HashMap::from([(1, dirs("plain")), (2, dirs("marked"))])
    );
    assert_eq!(run(&plan, 2), (Frame::Ghost, vec!["marked"]));
    assert_eq!(plan.item_count(), 5);
}

/// 項目の列から作った計画は、渡した順に 1 からの識別子で並び、枠を持たず、自分の動作を引ける。
#[test]
fn listed_items_keep_their_order_and_have_no_frame() {
    let item = |label: &str, tag: &'static str| -> (String, MenuAction) {
        let action = Rc::new(move |world: &mut World, _: &MenuContext| {
            world.resource_mut::<Trace>().0.push(tag)
        });
        (label.to_owned(), action)
    };
    let plan = MenuPlan::from_items(vec![
        item("コピー: b", "b"),
        item("コピー: a", "a"),
        item("コピー: x && y", "c"),
    ]);

    assert_eq!(
        plan.entries,
        [
            plain(1, "コピー: b"),
            plain(2, "コピー: a"),
            plain(3, "コピー: x && y"),
        ]
    );
    assert_eq!(plan.item_count(), 3);
    assert!(plan.thumbnail_dirs.is_empty());
    let mut world = World::new();
    world.init_resource::<Trace>();
    let ctx = MenuContext {
        seat: areka_placement::seat::GhostSeatId::FIRST,
        scope: 0,
    };
    for id in 1..=3 {
        let (frame, action) = plan.action(id).expect("選べる項目");
        assert_eq!(frame, None, "{id}");
        action(&mut world, &ctx);
    }
    assert_eq!(world.resource::<Trace>().0, ["b", "a", "c"]);
    assert!(plan.action(0).is_none());
    assert!(plan.action(4).is_none());
}

/// 説明書・終了の 2 枠だけのとき: 説明書・区切り・終了。
#[test]
fn readme_and_close_only_are_separated_by_one_line() {
    let snapshot = vec![
        (Frame::Info, leaf("説明書", "readme")),
        (Frame::Close, leaf("終了", "close")),
    ];

    let plan = build(snapshot, &CaptionMap::default());

    assert_eq!(
        plan.entries,
        vec![plain(1, "説明書"), PlanEntry::Separator, plain(2, "終了")]
    );
}

/// 間のまとまりが空でも区切り線は重ならない。
/// 「ゴースト」と「終了」の間はまとまりが 3 つ飛ぶが、入る区切りは 1 本。
#[test]
fn empty_sections_in_between_do_not_double_the_separator() {
    let snapshot = vec![
        (Frame::Ghost, leaf("ゴースト", "ghost")),
        (Frame::Close, leaf("終了", "close")),
    ];

    let plan = build(snapshot, &CaptionMap::default());

    assert_eq!(
        plan.entries,
        vec![plain(1, "ゴースト"), PlanEntry::Separator, plain(2, "終了")]
    );
}

/// 同じまとまりの中には区切り線を入れない。登記の無い枠（ここでは「他のゴーストを呼ぶ」）は現れない。
#[test]
fn frames_in_the_same_section_have_no_separator_and_unregistered_frames_are_absent() {
    let snapshot = vec![
        (Frame::Ghost, leaf("ゴースト", "ghost")),
        (Frame::GhostSwap, leaf("交代モード", "ghost_swap")),
    ];

    let plan = build(snapshot, &CaptionMap::default());

    assert_eq!(
        plan.entries,
        vec![plain(1, "ゴースト"), plain(2, "交代モード")]
    );
}

/// 何も登記されていなければ計画は空（区切り線だけが残ることは無い）。
#[test]
fn empty_snapshot_makes_an_empty_plan() {
    let plan = build(Vec::new(), &CaptionMap::default());

    assert_eq!(plan.entries, vec![]);
    assert_eq!(plan.item_count(), 0);
}

/// サブメニューは見出し＋子項目の列になり、子は登記された順に並び、チェックは
/// 「現在」と示された子だけに付く。見出しは識別子を持たない。
#[test]
fn submenu_keeps_child_order_and_marks_only_the_checked_child() {
    let mut current = leaf("さくら", "sakura");
    current.checked = Some(true);
    let mut other = leaf("うにゅう", "unyu");
    other.checked = Some(false);
    let snapshot = vec![(
        Frame::Ghost,
        submenu("ゴースト", vec![leaf("先", "first"), current, other]),
    )];

    let plan = build(snapshot, &CaptionMap::default());

    assert_eq!(
        plan.entries,
        vec![PlanEntry::Submenu {
            icon: None,
            label: "ゴースト".to_string(),
            enabled: true,
            children: vec![
                plain(1, "先"),
                PlanEntry::Item {
                    icon: None,
                    id: 2,
                    label: "さくら".to_string(),
                    enabled: true,
                    checked: true,
                },
                plain(3, "うにゅう"),
            ],
        }]
    );
    assert_eq!(plan.item_count(), 3, "見出しは選べる項目に数えない");
}

/// 「無効」は葉にもサブメニューの見出しにも子項目にもそのまま写る。
#[test]
fn disabled_is_copied_for_leaf_header_and_child() {
    let mut readme = leaf("説明書", "readme");
    readme.enabled = false;
    let mut child = leaf("配布元", "origin");
    child.enabled = false;
    let mut header = submenu("ゴースト", vec![child]);
    header.enabled = false;
    let snapshot = vec![(Frame::Ghost, header), (Frame::Info, readme)];

    let plan = build(snapshot, &CaptionMap::default());

    assert_eq!(
        plan.entries,
        vec![
            PlanEntry::Submenu {
                icon: None,
                label: "ゴースト".to_string(),
                enabled: false,
                children: vec![PlanEntry::Item {
                    icon: None,
                    id: 1,
                    label: "配布元".to_string(),
                    enabled: false,
                    checked: false,
                }],
            },
            PlanEntry::Separator,
            PlanEntry::Item {
                icon: None,
                id: 2,
                label: "説明書".to_string(),
                enabled: false,
                checked: false,
            },
        ]
    );
}

/// 識別子は 1 から深さ優先の出現順に払い出され、重複しない。逆引きは項目ごとに違う動作を
/// 返す（同じ動作を配り回していないことを、World に残る名札で見分ける）。
#[test]
fn ids_are_unique_depth_first_and_map_back_to_each_own_action() {
    let snapshot = vec![
        (
            Frame::Ghost,
            submenu(
                "ゴースト",
                vec![leaf("さくら", "sakura"), leaf("うにゅう", "unyu")],
            ),
        ),
        (Frame::Shell, leaf("シェル", "shell")),
        (Frame::Close, leaf("終了", "close")),
    ];

    let plan = build(snapshot, &CaptionMap::default());

    assert_eq!(plan.item_count(), 4);
    assert_eq!(run(&plan, 1), (Frame::Ghost, vec!["sakura"]));
    assert_eq!(run(&plan, 2), (Frame::Ghost, vec!["unyu"]));
    assert_eq!(run(&plan, 3), (Frame::Shell, vec!["shell"]));
    assert_eq!(run(&plan, 4), (Frame::Close, vec!["close"]));
    assert!(plan.action(0).is_none(), "0 は識別子として払い出さない");
    assert!(plan.action(5).is_none(), "払い出していない識別子は引けない");
    assert!(plan.action(u32::MAX).is_none());
}

/// リソース由来の文言は素通し（`&` はアクセラレータ記法のまま）、登記者由来の既定名は
/// `&` を `&&` へ写す。表に無い／空のリソース名は既定名へ落ちる。
#[test]
fn ampersand_passes_through_from_resource_but_is_escaped_in_registered_labels() {
    let mut from_resource = leaf("説明書", "readme");
    from_resource.caption_resource = Some("readmebutton.caption");
    let mut missing_resource = leaf("R&D", "rd");
    missing_resource.caption_resource = Some("updatebutton.caption");
    let snapshot = vec![
        (Frame::Ghost, leaf("R&D", "rd")),
        (Frame::Update, missing_resource),
        (Frame::Info, from_resource),
    ];

    let plan = build(
        snapshot,
        &captions_with("readmebutton.caption", "取扱説明書(&R)"),
    );

    assert_eq!(
        plan.entries,
        vec![
            plain(1, "R&&D"),
            PlanEntry::Separator,
            plain(2, "R&&D"),
            PlanEntry::Separator,
            plain(3, "取扱説明書(&R)"),
        ]
    );
}

/// 文言の決め方は子項目にも同じように効く。
#[test]
fn caption_rule_applies_to_children_too() {
    let mut named = leaf("既定", "named");
    named.caption_resource = Some("ghostrootbutton.caption");
    let snapshot = vec![(
        Frame::Ghost,
        submenu("ゴースト", vec![named, leaf("A&B", "ab")]),
    )];

    let plan = build(
        snapshot,
        &captions_with("ghostrootbutton.caption", "現在の私(&G)"),
    );

    assert_eq!(
        plan.entries,
        vec![PlanEntry::Submenu {
            icon: None,
            label: "ゴースト".to_string(),
            enabled: true,
            children: vec![plain(1, "現在の私(&G)"), plain(2, "A&&B")],
        }]
    );
}

/// 空の文言は表に入らないので既定名に落ちる（照会側の写しと同じ扱い）。
#[test]
fn empty_caption_is_not_stored_and_falls_back_to_the_registered_label() {
    let mut item = leaf("説明書", "readme");
    item.caption_resource = Some("readmebutton.caption");

    let plan = build(
        vec![(Frame::Info, item)],
        &captions_with("readmebutton.caption", ""),
    );

    assert_eq!(plan.entries, vec![plain(1, "説明書")]);
}

/// 同じ入力からは同じ計画ができる（決定論）。
#[test]
fn build_is_deterministic() {
    let make = || {
        vec![
            (
                Frame::Ghost,
                submenu("ゴースト", vec![leaf("さくら", "sakura")]),
            ),
            (Frame::Info, leaf("説明書", "readme")),
            (Frame::Close, leaf("終了", "close")),
        ]
    };

    let first = build(make(), &CaptionMap::default());
    let second = build(make(), &CaptionMap::default());

    assert_eq!(first.entries, second.entries);
    assert_eq!(first.item_count(), second.item_count());
}

/// `&` の写しは単体でも確かめる（連続した `&` も 1 つずつ倍にする）。
#[test]
fn escape_ampersand_doubles_every_ampersand() {
    assert_eq!(escape_ampersand("ネットワーク更新"), "ネットワーク更新");
    assert_eq!(escape_ampersand("R&D"), "R&&D");
    assert_eq!(escape_ampersand("A&B&C"), "A&&B&&C");
    assert_eq!(escape_ampersand("&&"), "&&&&");
    assert_eq!(escape_ampersand(""), "");
}

fn leading_fixture() -> MenuPlan {
    build(
        vec![
            (
                Frame::Ghost,
                submenu(
                    "ゴースト",
                    vec![leaf("さくら", "sakura"), leaf("うにゅう", "unyu")],
                ),
            ),
            (Frame::GhostSwap, leaf("交代モード", "ghost_swap")),
            (Frame::Close, leaf("終了", "close")),
        ],
        &CaptionMap::default(),
    )
}

fn guide_action() -> MenuAction {
    Rc::new(|world: &mut World, _| world.resource_mut::<Trace>().0.push("guide"))
}

/// 先頭に足した項目と区切り線が並び、足した項目は枠と動作を引ける。
#[test]
fn leading_item_is_first_followed_by_one_separator() {
    let plan = leading_fixture().with_leading_item("案内...".into(), Frame::Info, guide_action());

    assert_eq!(plan.entries[0], plain(5, "案内..."));
    assert_eq!(plan.entries[1], PlanEntry::Separator);
    assert_eq!(plan.entries.len(), 4 + 2);
    assert_eq!(plan.item_count(), 5);
    assert_eq!(run(&plan, 5), (Frame::Info, vec!["guide"]));
}

/// 足す項目の識別子は、サブメニューの子を含む最大の識別子＋1。
#[test]
fn leading_item_id_is_one_past_the_largest_including_submenu_children() {
    let plan = build(
        vec![
            (
                Frame::Ghost,
                submenu(
                    "ゴースト",
                    vec![leaf("a", "a"), leaf("b", "b"), leaf("c", "c")],
                ),
            ),
            (Frame::GhostSwap, leaf("交代モード", "ghost_swap")),
            (Frame::Close, leaf("終了", "close")),
        ],
        &CaptionMap::default(),
    );
    assert_eq!(plan.entries.len(), 4, "最大の識別子 5 と違う数");
    let plan = plan.with_leading_item("案内".into(), Frame::Info, guide_action());
    let PlanEntry::Item { id, .. } = &plan.entries[0] else {
        panic!("先頭は項目");
    };
    assert_eq!(*id, 6);

    let empty = build(Vec::new(), &CaptionMap::default()).with_leading_item(
        "案内".into(),
        Frame::Info,
        guide_action(),
    );
    assert_eq!(empty.entries[0], plain(1, "案内"));
}

/// ほかの要素の順・識別子・動作の引き当ては足す前と同じ。
#[test]
fn leading_item_leaves_the_other_entries_untouched() {
    let before = leading_fixture();
    let after = leading_fixture().with_leading_item("案内".into(), Frame::Info, guide_action());

    assert_eq!(after.entries[2..], before.entries[..]);
    assert_eq!(run(&after, 1), (Frame::Ghost, vec!["sakura"]));
    assert_eq!(run(&after, 2), (Frame::Ghost, vec!["unyu"]));
    assert_eq!(run(&after, 3), (Frame::GhostSwap, vec!["ghost_swap"]));
    assert_eq!(run(&after, 4), (Frame::Close, vec!["close"]));
}
