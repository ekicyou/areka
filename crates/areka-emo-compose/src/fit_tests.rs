use std::path::Path;

use areka_emo_atlas::{AnimationFrame, AtlasTable, LoopCount, MemoryDecoder};
use areka_parsers::shell::parse;

use super::{ElementFits, Fit};
use crate::bind::BindSet;
use crate::error::ComposeError;
use crate::log_capture::capture_logs;
use crate::nesting::ElementKind;
use crate::pattern::PatternState;
use crate::plan::{Extent, build_extents_limited, compute_extent};
use crate::plan_test_support::{
    bake_surfaces, bound_world, insert_film, insert_stills, ops_and_extent, solid,
};
use crate::world::EmoWorld;
use crate::{ShellBounds, shell_bounds};

/// 元の 4 隅（左上・右上・左下・右下）が写る先。
fn corners(to: (u32, u32), flip: (bool, bool)) -> [(f32, f32); 4] {
    let m = Fit {
        from: (40, 20),
        to,
        flip,
    }
    .matrix();
    [(0.0, 0.0), (40.0, 0.0), (0.0, 20.0), (40.0, 20.0)].map(|p| m.map(p))
}

#[test]
fn matrix_maps_corners_to_drawn_rect() {
    assert_eq!(
        corners((80, 60), (false, false)),
        [(0.0, 0.0), (80.0, 0.0), (0.0, 60.0), (80.0, 60.0)]
    );
    assert_eq!(
        corners((10, 5), (false, false)),
        [(0.0, 0.0), (10.0, 0.0), (0.0, 5.0), (10.0, 5.0)]
    );
    assert_eq!(
        corners((80, 10), (true, false)),
        [(80.0, 0.0), (0.0, 0.0), (80.0, 10.0), (0.0, 10.0)]
    );
    assert_eq!(
        corners((20, 40), (false, true)),
        [(0.0, 40.0), (20.0, 40.0), (0.0, 0.0), (20.0, 0.0)]
    );
    assert_eq!(
        corners((40, 20), (true, true)),
        [(40.0, 20.0), (0.0, 20.0), (40.0, 0.0), (0.0, 0.0)]
    );
}

#[test]
fn shrinks_when_either_axis_gets_smaller() {
    let shrinks = |to| {
        Fit {
            from: (40, 20),
            to,
            flip: (true, true),
        }
        .shrinks()
    };
    assert!(shrinks((39, 20)));
    assert!(shrinks((40, 19)));
    assert!(shrinks((80, 10)));
    assert!(!shrinks((40, 20)));
    assert!(!shrinks((80, 60)));
}

#[test]
fn map_rect_scales_flips_and_rounds_outward() {
    let map = |to, flip, rect| {
        Fit {
            from: (40, 20),
            to,
            flip,
        }
        .map_rect(rect)
    };
    let rect = [-6, -4, 40, 25];
    assert_eq!(map((80, 60), (false, false), rect), [-12, -12, 80, 75]);
    assert_eq!(map((80, 60), (true, false), rect), [0, -12, 92, 75]);
    assert_eq!(map((80, 60), (false, true), rect), [-12, -15, 80, 72]);
    // 横は 30/40 倍（-0.75〜3.75）、縦は 10/20 倍（-0.5〜1.5）。
    assert_eq!(
        map((30, 10), (false, false), [-1, -1, 5, 3]),
        [-1, -1, 4, 2]
    );
    // 裏返すと横は 26.25〜30.75、縦は 8.5〜10.5。
    assert_eq!(map((30, 10), (true, true), [-1, -1, 5, 3]), [26, 8, 31, 11]);
    // 端の数でもあふれない。
    assert_eq!(
        map((80, 60), (true, false), [i64::MIN, 0, i64::MAX, 20]),
        [i64::MIN, 0, i64::MAX, 60]
    );
}

#[test]
fn map_point_rounds_to_the_nearest_integer_before_flipping() {
    let map = |to, flip, point| {
        Fit {
            from: (40, 20),
            to,
            flip,
        }
        .map_point(point)
    };
    let half = (20, 10);
    // 0.5・-0.5・-1.5 は大きい方へ。
    assert_eq!(map(half, (false, false), (1, -1)), (1, 0));
    assert_eq!(map(half, (false, false), (-3, 4)), (-1, 2));
    assert_eq!(map(half, (true, true), (1, -1)), (19, 10));
    // 3 分の 1 倍に近い 13/40 と 7/20。
    assert_eq!(map((13, 7), (false, false), (10, 10)), (3, 4));
    assert_eq!(map((13, 7), (true, false), (10, 9)), (10, 3));
    // 端の数でもあふれない。
    assert_eq!(
        map((80, 60), (true, false), (i64::MIN, i64::MAX)),
        (i64::MAX, i64::MAX)
    );
}

/// 文面を面の表にし、その面が指す絵を焼いて束縛する。`b.png` 10×10・`p.png` 30×20・`s.png` 4×4・
/// `film.apng` 30×20（2 コマ）。`asis` で置けるのは `p.png` だけ。
pub(super) fn world_of(text: &str) -> (EmoWorld, AtlasTable) {
    let base = Path::new("shell/master");
    let mut dec = MemoryDecoder::default();
    insert_stills(
        &mut dec,
        base,
        [("b.png", 10, 10), ("p.png", 30, 20), ("s.png", 4, 4)],
    );
    dec.insert_unmultiplied(base.join("p.png"), solid(30, 20, 9));
    let frames = [10, 11]
        .map(|c| AnimationFrame {
            image: solid(30, 20, c),
            delay_ms: 100,
        })
        .to_vec();
    insert_film(
        &mut dec,
        base.join("film.apng"),
        frames,
        LoopCount::Infinite,
    );
    let shell = parse(text);
    let mut pictures = shell.surfaces.clone();
    for surface in &mut pictures {
        surface
            .elements
            .retain(|e| e.path.as_str().parse::<u32>().is_err());
    }
    let baked = bake_surfaces(&pictures, base, &dec);
    assert!(baked.errors.is_empty(), "{:?}", baked.errors);
    let world = bound_world(&shell, &[], &baked.table);
    (world, baked.table)
}

/// (番号, element の行の列) の面を並べた文面。行は `element<n>,` の後ろ。
pub(super) fn shell(surfaces: &[(u32, &[&str])]) -> String {
    let mut text = String::new();
    for (id, rows) in surfaces {
        text += &format!("surface{id}\n{{\n");
        for (n, row) in rows.iter().enumerate() {
            text += &format!("element{n},{row}\n");
        }
        text += "}\n";
    }
    text
}

/// 表の外形（直に数えた外形と同じことも確かめる）。
fn extent(world: &EmoWorld, atlas: &AtlasTable, surface: u32) -> (u32, u32) {
    let e = world.extent(surface);
    assert_eq!(compute_extent(world, atlas, surface), e);
    (e.w, e.h)
}

/// シェルの外形の [左, 上, 右, 下]。
fn bounds(world: &EmoWorld, atlas: &AtlasTable) -> [i32; 4] {
    let ShellBounds {
        left,
        top,
        right,
        bottom,
    } = shell_bounds(world, atlas);
    [left, top, right, bottom]
}

pub(super) fn fit(from: (u32, u32), to: (u32, u32), flip: (bool, bool)) -> Option<Fit> {
    Some(Fit { from, to, flip })
}

const KEEP: (bool, bool) = (false, false);
const MIRROR: (bool, bool) = (true, false);

fn rows(world: &EmoWorld) -> usize {
    world.world().resource::<ElementFits>().0.len()
}

#[test]
fn picture_and_film_rows_count_their_drawn_size() {
    for (picture, film) in [("p.png", false), ("film.apng", true)] {
        let text = shell(&[(
            0,
            &[
                "overlay,b.png,0,0",
                &format!("overlay,{picture},5,-7,--scaling,-200%,300%"),
            ],
        )]);
        let (world, atlas) = world_of(&text);
        let kind = world.surface(0).unwrap().elements[1].kind;
        assert_eq!(matches!(kind, ElementKind::Film(_)), film, "{kind:?}");
        assert_eq!(
            world.element_fit(0, 1),
            fit((30, 20), (60, 60), MIRROR),
            "{picture}"
        );
        assert_eq!(rows(&world), 1);
        assert_eq!(extent(&world, &atlas, 0), (65, 53), "{picture}");
        assert_eq!(bounds(&world, &atlas), [0, -7, 65, 53], "{picture}");
    }
}

#[test]
fn scaling_measures_the_clipped_picture() {
    for picture in ["p.png", "film.apng"] {
        let row = format!("overlay,{picture},1,2,--clipping,10,5,22,13,--scaling,50%,300%");
        let (world, atlas) = world_of(&shell(&[(0, &[&row])]));
        assert_eq!(
            world.element_fit(0, 0),
            fit((12, 8), (6, 24), KEEP),
            "{picture}"
        );
        assert_eq!(extent(&world, &atlas, 0), (7, 26), "{picture}");
        assert_eq!(bounds(&world, &atlas), [0, 0, 7, 26], "{picture}");
    }
}

#[test]
fn fully_faded_picture_still_counts_its_drawn_size() {
    let (world, atlas) = world_of(&shell(&[
        (0, &["overlay,p.png,0,0,--alpha,0,--scaling,200%,200%"]),
        (1, &["overlay,0,0,0,--alpha,0,--scaling,150%,200%"]),
    ]));
    assert_eq!(extent(&world, &atlas, 0), (60, 40));
    assert_eq!(world.element_fit(1, 0), fit((60, 40), (90, 80), KEEP));
    assert_eq!(extent(&world, &atlas, 1), (90, 80));
    assert_eq!(bounds(&world, &atlas), [0, 0, 90, 80]);
}

/// 面 10 は 10×10 の絵と、原点より左・上へ 6・2 出た 4×4 の絵。
const OVERFLOWING: (u32, &[&str]) = (10, &["overlay,b.png,0,0", "overlay,s.png,-6,-2"]);

#[test]
fn nested_surface_scales_the_part_left_of_and_above_its_origin() {
    let (world, atlas) = world_of(&shell(&[
        (0, &["overlay,10,0,0,--scaling,200%,300%"]),
        OVERFLOWING,
    ]));
    assert_eq!(extent(&world, &atlas, 10), (10, 10));
    assert_eq!(world.element_fit(0, 0), fit((10, 10), (20, 30), KEEP));
    assert_eq!(extent(&world, &atlas, 0), (20, 30));
    assert_eq!(bounds(&world, &atlas), [-12, -6, 20, 30]);
}

#[test]
fn mirrored_nested_surface_brings_its_left_overflow_to_the_right() {
    let (world, atlas) = world_of(&shell(&[
        (0, &["overlay,10,20,5,--scaling,-100%,100%"]),
        (1, &["overlay,10,20,5,--scaling,100%,-200%"]),
        OVERFLOWING,
    ]));
    assert_eq!(world.element_fit(0, 0), fit((10, 10), (10, 10), MIRROR));
    assert_eq!(extent(&world, &atlas, 0), (36, 15));
    assert_eq!(
        world.element_fit(1, 0),
        fit((10, 10), (10, 20), (false, true))
    );
    // 上へ 2 出た分が、2 倍になって下へ 4 出る。
    assert_eq!(extent(&world, &atlas, 1), (30, 29));
}

#[test]
fn two_levels_multiply_and_measure_the_already_scaled_child() {
    let (world, atlas) = world_of(&shell(&[
        (0, &["overlay,10,1,2,--scaling,200%,-100%"]),
        (10, &["overlay,20,3,4,--scaling,-300%,200%"]),
        (
            20,
            &["overlay,b.png,0,0,--scaling,50%,100%", "overlay,s.png,-2,0"],
        ),
    ]));
    assert_eq!(world.element_fit(20, 0), fit((10, 10), (5, 10), KEEP));
    assert_eq!(extent(&world, &atlas, 20), (5, 10));
    // 20 の横は -2〜5。裏返して 3 倍で 0〜21、位置を足して 3〜24。
    assert_eq!(world.element_fit(10, 0), fit((5, 10), (15, 20), MIRROR));
    assert_eq!(extent(&world, &atlas, 10), (24, 24));
    assert_eq!(
        world.element_fit(0, 0),
        fit((24, 24), (48, 24), (false, true))
    );
    assert_eq!(extent(&world, &atlas, 0), (49, 22));
    assert_eq!(bounds(&world, &atlas), [-2, 0, 49, 24]);
    assert_eq!(rows(&world), 3);
}

/// 2 つ目からの行は子の答えを覚えから引く。行ごとの値を取り違えず、覚えた答えも変わらない。
#[test]
fn rows_placing_the_same_child_keep_their_own_values() {
    let (world, atlas) = world_of(&shell(&[
        (
            0,
            &[
                "overlay,10,0,0,--scaling,50%,50%",
                "overlay,10,-40,0,--scaling,-200%,100%",
                "overlay,10,0,30",
            ],
        ),
        (
            1,
            &["overlay,b.png,0,0", "overlay,10,0,0,--scaling,400%,100%"],
        ),
        OVERFLOWING,
    ]));
    assert_eq!(world.element_fit(0, 0), fit((10, 10), (5, 5), KEEP));
    assert_eq!(world.element_fit(0, 1), fit((10, 10), (20, 10), MIRROR));
    assert_eq!(world.element_fit(0, 2), None);
    assert_eq!(world.element_fit(1, 1), fit((10, 10), (40, 10), KEEP));
    assert_eq!(world.element_fit(1, 0), None);
    assert_eq!(rows(&world), 3);
    assert_eq!(extent(&world, &atlas, 0), (10, 40));
    assert_eq!(extent(&world, &atlas, 1), (40, 10));
    // 左の端: 0 の 2 行目は -40、1 の 2 行目は -24。
    assert_eq!(bounds(&world, &atlas), [-40, -2, 40, 40]);
}

/// 着せ替え・表情のコマの先の面でも、その面の行の値で数える（コマ自身に行の値は無い）。
#[test]
fn surfaces_reached_through_patterns_use_their_rows() {
    let text = "surface0\n{\nelement0,overlay,b.png,0,0,--scaling,300%,100%\n\
                animation0.interval,bind\nanimation0.pattern0,overlay,10,0,50,0\n\
                animation1.interval,never\nanimation1.pattern0,overlay,10,0,-90,0\n}\n\
                surface10\n{\nelement0,overlay,b.png,0,0,--scaling,200%,400%\n}\n";
    let (world, atlas) = world_of(text);
    assert_eq!(extent(&world, &atlas, 0), (70, 40));
    assert_eq!(bounds(&world, &atlas), [-90, 0, 70, 40]);
}

#[test]
fn child_without_width_or_height_is_not_scaled() {
    let (world, atlas) = world_of(&shell(&[
        (
            0,
            &[
                "overlay,10,0,0,--scaling,300%,300%",
                "overlay,99,0,0,--scaling,300%,300%",
            ],
        ),
        (10, &["overlay,b.png,-50,0"]),
    ]));
    assert_eq!(extent(&world, &atlas, 10), (0, 10));
    assert_eq!(rows(&world), 0);
    assert_eq!(extent(&world, &atlas, 0), (0, 10));
    assert_eq!(bounds(&world, &atlas), [-50, 0, 0, 10]);
}

#[test]
fn rows_that_change_nothing_leave_the_table_empty() {
    let plain: &[(u32, &[&str])] = &[
        (
            0,
            &["overlay,b.png,0,0,--alpha,128", "overlay,10,3,4,--alpha,9"],
        ),
        (10, &["overlay,p.png,0,0", "overlay,film.apng,1,1"]),
    ];
    let unchanged: &[(u32, &[&str])] = &[
        (
            0,
            &[
                "overlay,b.png,0,0,--scaling,100%,100%",
                "overlay,10,3,4,--scaling,50,max",
            ],
        ),
        (
            10,
            &[
                "overlay,p.png,0,0,--scaling,30,20",
                "overlay,film.apng,1,1,--scaling,abc,1",
            ],
        ),
    ];
    for surfaces in [plain, unchanged] {
        let (world, atlas) = world_of(&shell(surfaces));
        assert_eq!(rows(&world), 0, "{surfaces:?}");
        assert_eq!(extent(&world, &atlas, 0), (34, 25));
    }
}

/// 循環の中では、入った根によって子の答えが違う。行の値は最初に求めた 1 つに決まり（元の大きさのまま、
/// という答えも）、後の根もそれで数える。
#[test]
fn a_row_inside_a_cycle_keeps_its_first_value() {
    let run = |scaling: &str| {
        let row = format!("overlay,3,0,0,--scaling,{scaling}");
        let (world, _) = world_of(&shell(&[
            (1, &["overlay,b.png,0,0", "overlay,2,0,0"]),
            (2, &[&row]),
            (3, &["overlay,b.png,0,0", "overlay,1,30,0"]),
        ]));
        let e = world.extent(2);
        (world.element_fit(2, 0), (e.w, e.h))
    };
    // 根 1 から入ると 3 は 10×10、根 2 から入ると 40×10。
    assert_eq!(run("200%,200%"), (fit((10, 10), (20, 20), KEEP), (80, 20)));
    assert_eq!(run("20,max"), (None, (40, 10)));
}

/// 予算が尽きた根の、途中で切れた子の答えは、ほかの根が最後まで数えた行の値を決めない（根の順によらない）。
#[test]
fn a_child_cut_by_the_budget_does_not_decide_the_row() {
    // 予算 7 では面 `over` だけが、7 に入る手前で尽きる。
    for over in [0, 9] {
        let (world, atlas) = world_of(&shell(&[
            (over, &["overlay,4,0,0"]),
            (4, &["overlay,5,0,0,--scaling,100%,300%"]),
            (5, &["overlay,6,0,0,--scaling,-200%,200%"]),
            (6, &["overlay,b.png,0,0", "overlay,7,30,0"]),
            (7, &["overlay,b.png,0,0"]),
        ]));
        let at = |budget| {
            let (extents, fits) = build_extents_limited(&world, &atlas, budget);
            [4, 5, 6].map(|id| {
                let e = extents.0[&id];
                ((e.w, e.h), fits.0.get(&(id, 0)).copied())
            })
        };
        let six = ((40, 10), None);
        let five = ((80, 20), fit((40, 10), (80, 20), MIRROR));
        let four = ((80, 60), fit((80, 20), (80, 60), KEEP));
        assert_eq!(at(100), [four, five, six], "{over}");
        assert_eq!(at(7), [four, five, six], "{over}");
        // 予算 6 では根 4 も尽きる。最後まで数えた答えが来ない行は切れた答えのままで、外形とも合う。
        let cut = ((20, 60), fit((20, 20), (20, 60), KEEP));
        assert_eq!(at(6), [cut, five, six], "{over}");
    }
}

#[test]
fn scaled_picture_over_the_limit_fails_like_a_large_one() {
    let failed = |row: &str| {
        let (world, atlas) = world_of(&shell(&[(0, &[row])]));
        let mut result = None;
        let logs = capture_logs(|| {
            let (binds, pattern) = (BindSet::default(), PatternState::default());
            result = Some(ops_and_extent(&world, &atlas, 0, &binds, &pattern).1);
        });
        (result.unwrap(), logs.matches("level=ERROR").count())
    };
    let too_large = Err(ComposeError::ExtentTooLarge {
        surface: 0,
        w: 16_390,
        h: 10,
    });
    assert_eq!(failed("overlay,b.png,16380,0"), (too_large, 1));
    let scaled = Err(ComposeError::ExtentTooLarge {
        surface: 0,
        w: 16_400,
        h: 10,
    });
    assert_eq!(
        failed("overlay,b.png,16300,0,--scaling,1000%,100%"),
        (scaled, 1)
    );
    assert_eq!(
        failed("overlay,b.png,16300,0"),
        (Ok(Extent { w: 16_310, h: 10 }), 0)
    );
}
