//! 表の切り抜いた絵の索引の単体テスト。
//!
//! 手組みの小さな表で、親と矩形から切り抜いた絵を引けること、動く絵の切り抜いた絵の
//! 全コマが「切り抜いた絵」と答えることを確かめる。ファイルにも検体にも依存しない。
use super::*;
use areka_parsers::shell::ElementClip;
use std::num::NonZeroU32;

fn key(rel_path: &str) -> AtlasKey {
    AtlasKey {
        set: SetId(0),
        rel_path: rel_path.into(),
        kind: PictureKind::Normal,
    }
}

fn entry(w: u32) -> AtlasEntry {
    AtlasEntry {
        original: Size { w, h: 1 },
        placement: None,
    }
}

fn clip(left: i64, top: i64, right: i64, bottom: i64) -> ElementClip {
    ElementClip {
        left,
        top,
        right,
        bottom,
    }
}

/// 0 番＝親（静止画）・1 番＝切り抜いた絵・2, 3, 4 番＝動く切り抜いた絵の 0, 1, 2 番のコマ（3, 4 は後ろに足したコマ）。
fn clipped_table() -> AtlasTable {
    let anim = Animation {
        frames: vec![ElementId(2), ElementId(3), ElementId(4)],
        delays_ms: vec![10, 20, 30],
        loop_count: LoopCount::Finite(NonZeroU32::new(2).unwrap()),
    };
    AtlasTable::with_frames(
        vec![
            key("parent.png"),
            key("parent.png"),
            key("anim.png"),
            key("anim.png"),
            key("anim.png"),
        ],
        vec![entry(10), entry(5), entry(6), entry(6), entry(6)],
        vec![],
        vec![(ElementId(2), anim)],
    )
    .with_clips(vec![
        ((ElementId(0), clip(1, 2, 3, 4)), ElementId(1)),
        ((ElementId(0), clip(0, 0, 9, 9)), ElementId(2)),
    ])
}

#[test]
fn clipped_returns_view_for_parent_and_rect() {
    let t = clipped_table();
    assert_eq!(
        t.clipped(ElementId(0), clip(1, 2, 3, 4)),
        Some(ElementId(1))
    );
    assert_eq!(
        t.clipped(ElementId(0), clip(0, 0, 9, 9)),
        Some(ElementId(2))
    );
}

#[test]
fn clipped_is_none_for_unknown_combinations() {
    let t = clipped_table();
    assert_eq!(t.clipped(ElementId(0), clip(1, 2, 3, 5)), None);
    assert_eq!(t.clipped(ElementId(1), clip(1, 2, 3, 4)), None);
}

#[test]
fn animation_frames_of_clipped_view_are_clipped_views() {
    let t = clipped_table();
    for id in [1, 2, 3, 4] {
        assert!(t.is_clipped_view(ElementId(id)), "id {id}");
    }
    assert!(!t.is_clipped_view(ElementId(0)));
}

#[test]
fn unclipped_returns_the_same_frame_and_the_corner_inside_the_picture() {
    let film = |frames: [u32; 3]| Animation {
        frames: frames.map(ElementId).to_vec(),
        delays_ms: vec![10, 20, 30],
        loop_count: LoopCount::Infinite,
    };
    let t = AtlasTable::with_frames(
        vec![key("a.png"); 12],
        vec![entry(10); 12],
        vec![],
        vec![
            (ElementId(1), film([1, 4, 2])),
            (ElementId(7), film([7, 9, 8])),
        ],
    )
    .with_clips(vec![
        ((ElementId(0), clip(3, 2, 9, 9)), ElementId(5)),
        ((ElementId(0), clip(-4, 1, 9, 9)), ElementId(6)),
        ((ElementId(3), clip(2, -5, 9, 9)), ElementId(10)),
        ((ElementId(1), clip(4, 6, 9, 9)), ElementId(7)),
    ]);
    let table = [
        (5, 0, (3, 2)),
        (6, 0, (0, 1)),
        (10, 3, (2, 0)),
        (7, 1, (4, 6)),
        (9, 4, (4, 6)),
        (8, 2, (4, 6)),
    ];
    for (view, original, corner) in table {
        let answer = t.unclipped(ElementId(view));
        assert_eq!(answer, Some((ElementId(original), corner)), "id {view}");
    }
    for id in [0, 1, 2, 3, 4, 11] {
        assert_eq!(t.unclipped(ElementId(id)), None, "id {id}");
    }
}

#[test]
fn table_without_clips_answers_as_before() {
    let t = AtlasTable::new(vec![key("a.png")], vec![entry(1)], vec![]);
    assert_eq!(t.clipped(ElementId(0), clip(0, 0, 1, 1)), None);
    assert!(!t.is_clipped_view(ElementId(0)));
    assert_eq!(t.unclipped(ElementId(0)), None);
    let c = t.clone();
    assert!(!c.is_clipped_view(ElementId(0)));
}

#[test]
#[should_panic(expected = "outside the table")]
fn view_outside_table_panics() {
    let _ = AtlasTable::new(vec![key("a.png")], vec![entry(1)], vec![])
        .with_clips(vec![((ElementId(0), clip(0, 0, 1, 1)), ElementId(5))]);
}
