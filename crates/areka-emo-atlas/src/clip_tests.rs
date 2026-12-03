use std::path::Path;

use areka_parsers::shell::{AppendTarget, ElementClip, ElementOptions};

use super::{clip_uses, view_entry};
use crate::test_support::{elem, set, surface};
use crate::{AtlasEntry, Placement, Point, Rect, Size};

fn clip(left: i64, top: i64, right: i64, bottom: i64) -> ElementClip {
    ElementClip {
        left,
        top,
        right,
        bottom,
    }
}

fn entry(w: u32, h: u32, placement: Option<(Rect, Point)>) -> AtlasEntry {
    AtlasEntry {
        original: Size { w, h },
        placement: placement.map(|(uv_rect, trim_offset)| Placement {
            page: 3,
            uv_rect,
            trim_offset,
        }),
    }
}

fn rect(x: u32, y: u32, w: u32, h: u32) -> Rect {
    Rect { x, y, w, h }
}

fn pt(x: i32, y: i32) -> Point {
    Point { x, y }
}

/// 400×400 を切り詰めずに頁の (10,20) へ置いた親。
fn untrimmed() -> AtlasEntry {
    entry(400, 400, Some((rect(10, 20, 400, 400), pt(0, 0))))
}

/// 100×100 のうち [20,80)×[30,90) だけが描かれ、頁の (5,6) へ置いた親。
fn trimmed() -> AtlasEntry {
    entry(100, 100, Some((rect(5, 6, 60, 60), pt(20, 30))))
}

fn answer(view: &AtlasEntry) -> (Size, Option<(u32, Rect, Point)>) {
    (
        view.original,
        view.placement
            .as_ref()
            .map(|p| (p.page, p.uv_rect, p.trim_offset)),
    )
}

#[test]
fn untrimmed_parent_shares_the_page_inside_the_rectangle() {
    let view = view_entry(&untrimmed(), clip(100, 50, 300, 250)).expect("overlaps");
    assert_eq!(
        answer(&view),
        (
            Size { w: 200, h: 200 },
            Some((3, rect(110, 70, 200, 200), pt(0, 0)))
        )
    );
}

#[test]
fn trimmed_parent_keeps_the_offset_of_the_drawn_part() {
    let view = view_entry(&trimmed(), clip(0, 0, 50, 50)).expect("overlaps");
    assert_eq!(
        answer(&view),
        (
            Size { w: 50, h: 50 },
            Some((3, rect(5, 6, 30, 20), pt(20, 30)))
        )
    );

    let view = view_entry(&trimmed(), clip(40, 40, 100, 100)).expect("overlaps");
    assert_eq!(
        answer(&view),
        (
            Size { w: 60, h: 60 },
            Some((3, rect(25, 16, 40, 50), pt(0, 0)))
        )
    );
}

#[test]
fn bottom_right_overhang_keeps_only_the_overlap() {
    let parent = entry(400, 400, Some((rect(0, 0, 400, 400), pt(0, 0))));
    let view = view_entry(&parent, clip(300, 300, 500, 500)).expect("overlaps");
    assert_eq!(
        answer(&view),
        (
            Size { w: 100, h: 100 },
            Some((3, rect(300, 300, 100, 100), pt(0, 0)))
        )
    );
}

#[test]
fn top_left_overhang_keeps_only_the_overlap() {
    let view = view_entry(&untrimmed(), clip(-50, -20, 100, 100)).expect("overlaps");
    assert_eq!(
        answer(&view),
        (
            Size { w: 100, h: 100 },
            Some((3, rect(10, 20, 100, 100), pt(0, 0)))
        )
    );

    let view = view_entry(&trimmed(), clip(-10, -10, 50, 50)).expect("overlaps");
    assert_eq!(
        answer(&view),
        (
            Size { w: 50, h: 50 },
            Some((3, rect(5, 6, 30, 20), pt(20, 30)))
        )
    );
}

#[test]
fn rectangle_outside_the_image_makes_no_entry() {
    for outside in [
        clip(400, 0, 500, 100),
        clip(0, 400, 100, 500),
        clip(-100, 0, 0, 100),
        clip(0, -100, 100, 0),
    ] {
        assert!(view_entry(&untrimmed(), outside).is_none(), "{outside:?}");
    }
}

#[test]
fn overlap_with_no_drawn_pixel_is_a_transparent_entry() {
    let view = view_entry(&trimmed(), clip(0, 0, 10, 10)).expect("overlaps the image");
    assert_eq!(answer(&view), (Size { w: 10, h: 10 }, None));

    let blank = entry(40, 30, None);
    let view = view_entry(&blank, clip(10, 10, 100, 100)).expect("overlaps the image");
    assert_eq!(answer(&view), (Size { w: 30, h: 20 }, None));
}

fn clipped(layer: u32, path: &str, options: &str) -> areka_parsers::shell::Element {
    let mut e = elem(layer, path);
    e.options = ElementOptions::new(options.to_string());
    e
}

#[test]
fn uses_list_every_nonempty_rectangle_with_its_heading() {
    let mut two = surface(
        0,
        vec![
            clipped(0, "a.png", "--clipping,1,2,3,4"),
            clipped(1, "b.png", ""),
            clipped(2, "c.png", "--clipping,5,5,5,9"),
        ],
    );
    two.targets.push(AppendTarget::Single(1));
    let mut forms = surface(7, vec![clipped(4, "a.png", "--clipping,0,0,9,9")]);
    forms.targets = vec![
        AppendTarget::Range { start: 3, end: 5 },
        AppendTarget::Exclude(4),
        AppendTarget::ExcludeRange { start: 8, end: 9 },
    ];
    let shell = [two];
    let balloon = [forms];
    let sets = [
        set(&shell, Path::new("shell")),
        set(&balloon, Path::new("balloon")),
    ];

    let uses: Vec<_> = clip_uses(&sets)
        .into_iter()
        .map(|u| (u.set, u.rel_path, u.clip, u.heading, u.element))
        .collect();
    assert_eq!(
        uses,
        vec![
            (0, "a.png", clip(1, 2, 3, 4), "surface0,1".to_string(), 0),
            (
                1,
                "a.png",
                clip(0, 0, 9, 9),
                "surface3-5,!4,!8-9".to_string(),
                4
            ),
        ]
    );
}
