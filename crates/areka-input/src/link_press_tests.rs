//! 押したリンクの控えと、同じリンクかの判定のテスト。

use areka_emo_text::place::TextPlace;
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames};
use dola::cue::ActorKey;
use wintf::ecs::pointer::ButtonReleased;

use super::*;
use crate::balloon::test_support::{TWO_BOX_SHELL, anchor_row, box_name, row};

const SCOPE: u32 = 0;

fn balloon_place() -> PlaceKey {
    PlaceKey::balloon(&ActorKey::from("0"))
}

fn at(rows: &[ChoiceHitRow], x: f32, y: f32) -> Option<LinkAt> {
    link_at(GhostSeatId::FIRST, balloon_place(), true, rows, x, y)
}

/// `rows` の 1 行目の中の点で押した控え。
fn pressed(rows: &[ChoiceHitRow]) -> PressedLink {
    at(rows, 50.0, 10.0).expect("押した点にリンクが在る").key
}

fn same(candidate: &str) -> LinkRelease {
    LinkRelease::Same {
        seat: GhostSeatId::FIRST,
        scope: SCOPE,
        candidates: vec![candidate.to_owned()],
    }
}

#[test]
fn link_at_picks_the_link_a_left_click_would_select() {
    let rows = [
        row(0, 0.0, 0.0, 100.0, 20.0),
        anchor_row(1, 0.0, 0.0, 100.0, 40.0),
        anchor_row(2, 0.0, 30.0, 100.0, 40.0),
    ];
    let hit =
        |y: f32| at(&rows, 50.0, y).map(|l| (l.key.kind, l.key.ordinal, copy_candidates(&l.row)));

    assert_eq!(
        hit(10.0),
        Some((SpanKind::Choice, 0, vec!["label0".to_owned()])),
        "選択肢がアンカーに勝つ"
    );
    assert_eq!(
        hit(25.0),
        Some((SpanKind::Anchor, 1, vec!["label1".to_owned()]))
    );
    assert_eq!(
        hit(35.0),
        Some((SpanKind::Anchor, 2, vec!["label2".to_owned()])),
        "後の定義が勝つ"
    );
}

#[test]
fn link_at_is_none_without_a_hit() {
    let rows = [row(0, 0.0, 0.0, 100.0, 20.0)];
    assert!(at(&rows, 50.0, 10.0).is_some());
    assert!(at(&rows, 50.0, 30.0).is_none(), "行の外");
    assert!(
        link_at(
            GhostSeatId::FIRST,
            balloon_place(),
            false,
            &rows,
            50.0,
            10.0
        )
        .is_none(),
        "押せる範囲が無い"
    );

    let blank = |label: &str| {
        [
            ChoiceHitRow {
                label: label.to_owned(),
                ..row(1, 0.0, 0.0, 100.0, 20.0)
            },
            anchor_row(0, 0.0, 0.0, 100.0, 20.0),
        ]
    };
    for label in ["", " \u{3000}"] {
        assert_eq!(
            at(&blank(label), 50.0, 10.0).map(|l| l.key.kind),
            Some(SpanKind::Choice),
            "題が空の選択肢の下のアンカーは、左クリックで選ばれないので引かない"
        );
    }
}

#[test]
fn a_link_without_destination_or_label_is_retrieved_but_not_copyable() {
    for base in [
        row(0, 0.0, 0.0, 100.0, 20.0),
        anchor_row(0, 0.0, 0.0, 100.0, 20.0),
    ] {
        let rows = [ChoiceHitRow {
            label: String::new(),
            ..base
        }];
        let link = at(&rows, 50.0, 10.0).expect("候補が無くても引ける");
        assert_eq!(link.key.kind, rows[0].kind);
        assert_eq!(
            judge_release(&link.key.clone(), SCOPE, Some(link)),
            LinkRelease::Left,
            "コピーの側はリンクなし"
        );
    }
}

#[test]
fn releasing_on_another_line_of_the_same_link_is_same() {
    let rows = [row(0, 0.0, 0.0, 100.0, 20.0), row(0, 0.0, 20.0, 60.0, 40.0)];
    assert_eq!(
        judge_release(&pressed(&rows), SCOPE, at(&rows, 10.0, 30.0)),
        same("label0")
    );
}

#[test]
fn releasing_off_the_link_or_on_a_different_link_is_left() {
    let rows = [
        row(0, 0.0, 0.0, 100.0, 20.0),
        row(1, 0.0, 20.0, 100.0, 40.0),
    ];
    let key = pressed(&rows);
    let judge = |released| judge_release(&key, SCOPE, released);
    assert_eq!(
        judge(at(&rows, 50.0, 30.0)),
        LinkRelease::Left,
        "別のリンク"
    );
    assert_eq!(
        judge(at(&rows, 50.0, 50.0)),
        LinkRelease::Left,
        "リンクの外"
    );

    let base = row(0, 0.0, 0.0, 100.0, 20.0);
    for (what, other) in [
        (
            "ID だけが違う",
            ChoiceHitRow {
                id: "other".to_owned(),
                ..base.clone()
            },
        ),
        (
            "引数だけが違う",
            ChoiceHitRow {
                references: vec!["r".to_owned()],
                ..base.clone()
            },
        ),
        (
            "種類だけが違う",
            ChoiceHitRow {
                kind: SpanKind::Anchor,
                ..base.clone()
            },
        ),
        (
            "通し番号だけが違う",
            ChoiceHitRow {
                ordinal: 1,
                ..base.clone()
            },
        ),
    ] {
        assert_eq!(judge(at(&[other], 50.0, 10.0)), LinkRelease::Left, "{what}");
    }
}

#[test]
fn the_same_row_in_another_place_or_seat_is_left() {
    let rows = [row(0, 0.0, 0.0, 100.0, 20.0)];
    let key = pressed(&rows);
    let mut world = World::new();
    let names = GhostSeatNames {
        name: "G".to_owned(),
        sakura_name: String::new(),
    };
    let (first, _) = GhostSeatIndex::allocate(&mut world, names.clone());
    let (second, _) = GhostSeatIndex::allocate(&mut world, names);
    let judge =
        |seat, place| judge_release(&key, SCOPE, link_at(seat, place, true, &rows, 50.0, 10.0));

    assert_eq!(judge(first, balloon_place()), same("label0"));
    assert_eq!(judge(second, balloon_place()), LinkRelease::Left, "別の席");
    assert_eq!(
        judge(first, PlaceKey::balloon(&ActorKey::from("1"))),
        LinkRelease::Left,
        "別のスコープ"
    );
    assert_eq!(
        judge(
            first,
            PlaceKey {
                actor: ActorKey::from("0"),
                place: TextPlace::Box(box_name(TWO_BOX_SHELL, "a")),
            }
        ),
        LinkRelease::Left,
        "同じスコープの箱"
    );
}

#[test]
fn a_grown_label_is_the_same_link_and_copies_the_label_at_release() {
    let before = [row(0, 0.0, 0.0, 100.0, 20.0)];
    let after = [ChoiceHitRow {
        label: "label0 の続き".to_owned(),
        ..before[0].clone()
    }];
    assert_eq!(
        judge_release(&pressed(&before), SCOPE, at(&after, 50.0, 10.0)),
        same("label0 の続き")
    );
}

#[test]
fn only_the_next_right_press_forgets_the_pressed_link() {
    let mut world = World::new();
    world.insert_resource(pressed(&[row(0, 0.0, 0.0, 100.0, 20.0)]));

    for other in [
        PointerState::default(),
        PointerState {
            left_down: true,
            ..Default::default()
        },
        PointerState {
            released: ButtonReleased {
                right: true,
                ..Default::default()
            },
            ..Default::default()
        },
    ] {
        forget_on_right_press(&mut world, &other);
        assert!(world.contains_resource::<PressedLink>());
    }

    let right = PointerState {
        right_down: true,
        ..Default::default()
    };
    forget_on_right_press(&mut world, &right);
    assert!(!world.contains_resource::<PressedLink>());
    forget_on_right_press(&mut world, &right);
    assert!(
        !world.contains_resource::<PressedLink>(),
        "控えが無くてもよい"
    );
}

#[test]
fn a_release_without_a_pressed_link_or_of_another_button_is_no_link() {
    let mut world = World::new();
    let window = world.spawn_empty().id();
    let released = |right, left| PointerState {
        released: ButtonReleased {
            right,
            left,
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(
        take_link_release(&mut world, window, &released(true, false)),
        LinkRelease::NoLink,
        "控えが無い"
    );

    press_link_for_test(&mut world);
    let before = world.resource::<PressedLink>().clone();
    for other in [released(false, true), released(false, false)] {
        assert_eq!(
            take_link_release(&mut world, window, &other),
            LinkRelease::NoLink
        );
        assert_eq!(world.get_resource::<PressedLink>(), Some(&before));
    }

    let right = released(true, false);
    assert_eq!(
        take_link_release(&mut world, window, &right),
        LinkRelease::Left,
        "バルーンでもキャラクターでもない窓"
    );
    assert_eq!(
        take_link_release(&mut world, window, &right),
        LinkRelease::NoLink,
        "控えは取り出し済み"
    );
}
