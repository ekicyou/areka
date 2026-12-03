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

// ---- 焼く段 ----

const BASE: &str = "shell/master";
const NO_OVERLAP: &str =
    "bake: surfaces.txt の element定義の --clipping の矩形が画像と重ならないので描きません";

fn opaque(w: u32, h: u32) -> crate::test_support::ImageSpec {
    let bgra = (0..w * h).flat_map(|i| [i as u8, 1, 2, 255]).collect();
    (w, h, w * 4, bgra, true)
}

fn decoder() -> crate::MemoryDecoder {
    use crate::test_support::{image, register, transparent_2x2};
    let base = Path::new(BASE);
    let mut dec = crate::MemoryDecoder::new();
    register(&mut dec, base, "a.png", opaque(4, 4));
    register(&mut dec, base, "b.png", opaque(4, 4));
    register(&mut dec, base, "clear.png", transparent_2x2());
    let (w, h, _, bgra, _) = opaque(4, 4);
    let pixels: Vec<[u8; 4]> = bgra.chunks(4).map(|p| p.try_into().unwrap()).collect();
    dec.insert_unmultiplied(base.join("a.png"), image(w, h, true, &pixels));
    let frame = |v: u8| crate::AnimationFrame {
        image: image(2, 2, true, &[[v, v, v, 255]; 4]),
        delay_ms: 50,
    };
    dec.insert_animated(
        base.join("anim.png"),
        crate::AnimationInfo {
            width: 2,
            height: 2,
            frame_count: 2,
        },
        Err("first frame is not used here".into()),
        Ok(crate::AnimatedImage {
            frames: vec![frame(10), frame(20)],
            loop_count: crate::LoopCount::Infinite,
        }),
    );
    dec
}

fn asis_clipped(layer: u32, path: &str, options: &str) -> areka_parsers::shell::Element {
    let mut e = clipped(layer, path, options);
    e.method = areka_parsers::shell::DrawMethod::new("asis".to_string());
    e
}

fn bake_with(
    surfaces: &[areka_parsers::shell::Surface],
    entry: fn(
        &[crate::SurfaceSet<'_>],
        &crate::MemoryDecoder,
        crate::PackConfig,
    ) -> crate::BakeResult,
) -> (crate::BakeResult, String) {
    let base = Path::new(BASE);
    let dec = decoder();
    let sets = [set(surfaces, base)];
    crate::log_capture::capture_logs(|| entry(&sets, &dec, crate::PackConfig::default()))
}

#[test]
fn clipped_views_follow_the_frames_shared_per_picture_and_rectangle() {
    use crate::{ElementId, PictureKind, SetId};
    let shell = [
        surface(
            0,
            vec![
                clipped(0, "a.png", "--clipping,0,0,2,2"),
                clipped(1, "b.png", "--clipping,1,1,3,3"),
                elem(2, "anim.png"),
                asis_clipped(3, "a.png", "--clipping,0,0,2,2"),
            ],
        ),
        surface(
            1,
            vec![
                clipped(0, "a.png", "--clipping,0,0,2,2"),
                clipped(1, "a.png", "--clipping,2,2,4,4"),
            ],
        ),
    ];
    let (result, _) = bake_with(&shell, crate::bake);
    let table = &result.table;
    let a = table.resolve(SetId(0), "a.png").unwrap();
    let anim = table.resolve(SetId(0), "anim.png").unwrap();
    let b = table.resolve(SetId(0), "b.png").unwrap();
    let a_asis = table.resolve_asis(SetId(0), "a.png").unwrap();
    assert_eq!(
        [a, anim, b, a_asis],
        [ElementId(0), ElementId(1), ElementId(2), ElementId(3)]
    );
    assert_eq!(table.animation(anim).unwrap().frames, [anim, ElementId(4)]);

    let expected = [
        (a, clip(0, 0, 2, 2), 5),
        (a, clip(2, 2, 4, 4), 6),
        (b, clip(1, 1, 3, 3), 7),
        (a_asis, clip(0, 0, 2, 2), 8),
        (a_asis, clip(2, 2, 4, 4), 9),
    ];
    assert_eq!(table.len(), 10);
    for (parent, rect, id) in expected {
        let view = ElementId(id);
        assert_eq!(
            table.clipped(parent, rect),
            Some(view),
            "{parent:?} {rect:?}"
        );
        assert!(table.is_clipped_view(view));
        assert_eq!(table.key(view), table.key(parent));
        assert_eq!(
            answer(table.entry(view)),
            answer(&view_entry(table.entry(parent), rect).unwrap())
        );
    }
    assert_eq!(table.key(ElementId(8)).kind, PictureKind::Asis);
    assert!(!table.is_clipped_view(ElementId(4)));
    assert_eq!(table.resolve(SetId(0), "a.png"), Some(a));
}

#[test]
fn no_overlapping_use_leaves_the_table_as_without_clipping() {
    let plain = [surface(0, vec![elem(0, "a.png"), elem(1, "anim.png")])];
    let outside = [surface(
        0,
        vec![
            clipped(0, "a.png", "--clipping,10,10,20,20"),
            clipped(1, "anim.png", "--clipping,5,5,1,1"),
            clipped(2, "missing.png", "--clipping,0,0,1,1"),
        ],
    )];
    let (plain, _) = bake_with(&plain, crate::bake);
    let (outside, _) = bake_with(&outside, crate::bake);
    assert_eq!(
        crate::test_support::dump(&outside.table),
        crate::test_support::dump(&plain.table)
    );
}

#[test]
fn each_use_outside_the_image_warns_once_on_loads_that_record() {
    use crate::test_support::CLEAR_WARN;
    let shell = [
        surface(
            0,
            vec![
                clipped(0, "a.png", "--clipping,10,10,20,20"),
                clipped(1, "a.png", "--clipping,0,0,2,2"),
                elem(2, "clear.png"),
                clipped(3, "missing.png", "--clipping,10,10,20,20"),
            ],
        ),
        surface(5, vec![clipped(7, "a.png", "--clipping,10,10,20,20")]),
    ];
    let (_, out) = bake_with(&shell, crate::bake);
    let lines: Vec<&str> = out.lines().filter(|l| l.contains(NO_OVERLAP)).collect();
    assert_eq!(lines.len(), 2, "{out}");
    for (line, heading, element) in [(lines[0], "surface0", 0), (lines[1], "surface5", 7)] {
        assert!(
            line.starts_with("level=WARN target=areka_emo_atlas"),
            "{line}"
        );
        for field in [
            format!("dir={}", Path::new(BASE).display()),
            format!("heading=\"{heading}\""),
            format!("element={element}"),
            "clip=ElementClip { left: 10, top: 10, right: 20, bottom: 20 }".to_string(),
            "image_w=4".to_string(),
            "image_h=4".to_string(),
        ] {
            assert!(line.contains(&field), "{field} in {line}");
        }
    }
    assert_eq!(
        out.lines().filter(|l| l.contains(CLEAR_WARN)).count(),
        1,
        "{out}"
    );

    let (_, quiet) = bake_with(&shell, crate::bake_quiet);
    assert_eq!(
        quiet.lines().filter(|l| l.contains(NO_OVERLAP)).count(),
        0,
        "{quiet}"
    );
}
