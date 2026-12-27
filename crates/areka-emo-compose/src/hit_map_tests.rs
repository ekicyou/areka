use std::path::Path;

use areka_emo_atlas::SetId;
use areka_parsers::shell::{
    Collision, CollisionBounds, CollisionRegion, CollisionShape, ElementPath, parse,
};

use super::{RegionMap, placed};
use crate::budget::Budget;
use crate::hit_import::{HitRegions, regions_of};
use crate::log_capture::capture_logs;
use crate::plan_test_support::{bake_atlas, bake_gray, bound_world, coll, component_of};
use crate::world::EmoWorld;

/// 文面を面の表にし、40×20 の `b.png` を束縛する。
fn world_of(text: &str) -> EmoWorld {
    let atlas = bake_gray(&[("b.png", (40, 20))]);
    bound_world(&parse(text), &[], &atlas)
}

/// 40×20 の絵と 5 つの形を持つ面 1。
const FIVE_SHAPES: &str = "surface1\n{\nelement0,overlay,b.png,0,0\n\
     collisionex0,R,rect,1,2,3,4\ncollisionex1,E,ellipse,5,6,9,10\n\
     collisionex2,C,circle,5,6,7\ncollisionex3,P,polygon,0,0,5,6,9,1\n\
     collisionex4,G,region,m.png,255,0,0\n}\n";

fn list(world: &EmoWorld, id: u32) -> &[Collision] {
    world.hit_regions(id).expect("面の表に在る番号")
}

fn shapes(world: &EmoWorld, id: u32) -> Vec<CollisionShape> {
    list(world, id).iter().map(|c| c.shape.clone()).collect()
}

fn bounds(left: i64, top: i64, right: i64, bottom: i64) -> CollisionBounds {
    CollisionBounds {
        left,
        top,
        right,
        bottom,
    }
}

fn map(scale: (f64, f64), offset: (f64, f64)) -> RegionMap {
    RegionMap { scale, offset }
}

/// 列の `at` 番目の `region` を置く位置。
fn region_at(world: &EmoWorld, id: u32, at: usize) -> (i64, i64) {
    match &list(world, id)[at].shape {
        CollisionShape::Region(r) => (r.x, r.y),
        other => panic!("region のはず: {other:?}"),
    }
}

#[test]
fn scaled_nested_surface_scales_every_shape() {
    let w = world_of(&format!(
        "surface0\n{{\nelement1,overlay,1,100,200,--scaling,200%,300%\n}}\n{FIVE_SHAPES}"
    ));
    let got = shapes(&w, 0);
    assert_eq!(
        got[..4],
        [
            CollisionShape::Rect(bounds(102, 206, 106, 212)),
            CollisionShape::Ellipse(bounds(110, 218, 118, 230)),
            // 半径 7 の円の囲みは (-2,-1)〜(12,13)。
            CollisionShape::Ellipse(bounds(96, 197, 124, 239)),
            CollisionShape::Polygon(vec![(100, 200), (110, 218), (118, 203)]),
        ]
    );
    assert_eq!(got[4], shapes(&w, 1)[4], "region は書かれた位置のまま");
    assert_eq!(w.hit_region_maps(0), [(4, map((2.0, 3.0), (100.0, 200.0)))]);
    // 子そのものは変わらない。
    assert_eq!(shapes(&w, 1)[0], CollisionShape::Rect(bounds(1, 2, 3, 4)));
    assert!(w.hit_region_maps(1).is_empty());
}

#[test]
fn mirrored_nested_surface_mirrors_about_its_own_box() {
    let w = world_of(&format!(
        "surface0\n{{\nelement1,overlay,1,100,200,--scaling,-100%,100%\n}}\n{FIVE_SHAPES}"
    ));
    assert_eq!(
        shapes(&w, 0)[..4],
        [
            CollisionShape::Rect(bounds(137, 202, 139, 204)),
            CollisionShape::Ellipse(bounds(131, 206, 135, 210)),
            CollisionShape::Circle {
                x: 135,
                y: 206,
                radius: 7
            },
            CollisionShape::Polygon(vec![(140, 200), (135, 206), (131, 201)]),
        ]
    );
    assert_eq!(
        w.hit_region_maps(0),
        [(4, map((-1.0, 1.0), (140.0, 200.0)))]
    );
}

/// 面 2 を、面 1 が半分の幅で上下に裏返し、面 0 が 2 倍で左右に裏返し、面 3 が等倍で置く。
#[test]
fn two_levels_multiply_and_a_plain_level_only_shifts() {
    let w = world_of(
        "surface0\n{\nelement0,overlay,1,10,20,--scaling,-200%,200%\n}\n\
         surface1\n{\nelement0,overlay,2,3,4,--scaling,50%,-100%\n}\n\
         surface2\n{\nelement0,overlay,b.png,0,0\ncollision0,4,5,10,8,R\n\
         collisionex1,G,region,m.png,255,0,0\n}\n\
         surface3\n{\nelement0,overlay,0,1,2\n}\n",
    );
    for (id, rect, region) in [
        (1, (5, 16, 8, 19), map((0.5, -1.0), (3.0, 24.0))),
        (0, (40, 52, 46, 58), map((-1.0, -2.0), (50.0, 68.0))),
        (3, (41, 54, 47, 60), map((-1.0, -2.0), (51.0, 70.0))),
    ] {
        let (l, t, r, b) = rect;
        assert_eq!(list(&w, id)[0], coll(0, l, t, r, b, "R"), "面 {id}");
        assert_eq!(region_at(&w, id, 1), (0, 0), "面 {id}");
        assert_eq!(w.hit_region_maps(id), [(1, region)], "面 {id}");
    }
}

/// 等倍の段の中でずれた `region` は、ずれた位置のまま外側の写しに掛かる。
#[test]
fn region_shifted_inside_is_scaled_from_the_shifted_place() {
    let w = world_of(&format!(
        "surface0\n{{\nelement0,overlay,2,10,20,--scaling,200%,200%\n}}\n\
         surface2\n{{\nelement0,overlay,1,3,4\n}}\n{FIVE_SHAPES}"
    ));
    assert_eq!(region_at(&w, 2, 4), (3, 4));
    assert!(w.hit_region_maps(2).is_empty());
    assert_eq!(region_at(&w, 0, 4), (3, 4));
    assert_eq!(w.hit_region_maps(0), [(4, map((2.0, 2.0), (10.0, 20.0)))]);
}

const TWO_REGIONS: &str = "surface1\n{\nelement0,overlay,2,0,0,--scaling,200%,200%\n\
     collision0,0,0,1,1,A\n}\n\
     surface2\n{\nelement0,overlay,b.png,0,0\ncollisionex0,A,region,a.png,255,0,0\n\
     collision1,0,0,1,1,R\ncollisionex2,B,region,b.png,255,0,0\n}\n";

/// 名前で落とした分と、前に並ぶほかの子の分だけ、写しの番号も動く。
#[test]
fn region_maps_follow_their_region_when_the_list_moves() {
    let w = world_of(&format!(
        "surface0\n{{\nelement0,overlay,1,0,0\nelement1,overlay,1,5,0\n}}\n{TWO_REGIONS}"
    ));
    let names = |id| -> Vec<&str> { list(&w, id).iter().map(|c| c.name.as_str()).collect() };
    let scale = (2.0, 2.0);
    assert_eq!(names(1), ["R", "B", "A"]);
    assert_eq!(w.hit_region_maps(1), [(1, map(scale, (0.0, 0.0)))]);
    assert_eq!(names(0), ["R", "B", "A", "R", "B", "A"]);
    assert_eq!(
        w.hit_region_maps(0),
        [(1, map(scale, (0.0, 0.0))), (4, map(scale, (5.0, 0.0)))]
    );
}

/// 予算で列の奥を落とすと、残った `region` の写しの番号が詰まり、落とした `region` の写しは残らない。
#[test]
fn region_maps_follow_the_list_cut_by_the_budget() {
    let w = world_of(&format!(
        "surface0\n{{\nelement0,overlay,1,0,0\n}}\n{TWO_REGIONS}"
    ));
    let cut = |limit| {
        let master = w.surface(0).expect("面 0");
        let mut found = HitRegions::default();
        capture_logs(|| found = regions_of(&w, master, &mut Budget::new(limit), None));
        (found.list.len(), found.maps)
    };
    // 面 1 に入る 3・面 2 に入る 5・面 2 から渡す 3。残りが面 1 から渡せる数。
    let kept = map((2.0, 2.0), (0.0, 0.0));
    assert_eq!(cut(14), (3, vec![(1, kept)]));
    assert_eq!(cut(13), (2, vec![(0, kept)]));
    assert_eq!(cut(12), (1, vec![]));
}

/// 画像の行の大きさは、同じ面に書いた当たりにも、入れ子から持ち込む当たりにも関わらない。
#[test]
fn picture_scaling_leaves_the_regions_alone() {
    let text = |scaling: &str| {
        format!(
            "surface0\n{{\nelement0,overlay,b.png,0,0{scaling}\nelement1,overlay,1,7,8\n\
             collision0,1,2,3,4,Own\n}}\n{}",
            FIVE_SHAPES.replace("b.png,0,0", &format!("b.png,0,0{scaling}"))
        )
    };
    let (plain, scaled) = (world_of(&text("")), world_of(&text(",--scaling,-200%,50%")));
    assert!(scaled.element_fit(0, 0).is_some() && scaled.element_fit(1, 0).is_some());
    for id in [0, 1] {
        assert_eq!(list(&scaled, id), list(&plain, id), "面 {id}");
        assert!(scaled.hit_region_maps(id).is_empty(), "面 {id}");
    }
    // 入れ子を広げても、親に直接書いた当たりは動かない。
    let nested = world_of(&text("").replace("1,7,8", "1,7,8,--scaling,200%,200%"));
    assert_eq!(list(&nested, 0)[5], coll(0, 1, 2, 3, 4, "Own"));
    assert_ne!(list(&nested, 0)[0], list(&plain, 0)[0]);
}

/// 束縛の前に外した列は、広げた入れ子の行が在るシェルでだけ組み直されて戻る。
#[test]
fn only_a_shell_with_a_sized_nested_row_is_rebuilt() {
    let atlas = bake_gray(&[("b.png", (40, 20))]);
    for (nested, picture, rebuilt) in [
        ("", "", false),
        ("", ",--scaling,200%,200%", false),
        (",--scaling,100%,100%", "", false),
        (",--scaling,200%,200%", "", true),
    ] {
        let shell = format!(
            "surface0\n{{\nelement0,overlay,b.png,0,0{picture}\nelement1,overlay,1,0,0{nested}\n}}\n\
             {FIVE_SHAPES}"
        );
        let mut w = EmoWorld::build(&parse(&shell));
        let entity = w.world().resource::<crate::SurfaceIndex>().0[&0];
        let removed = w.world_mut().entity_mut(entity).take::<HitRegions>();
        assert!(removed.is_some(), "初めの組み立てで付いている");
        w.bind_atlas(&atlas, SetId(0));
        let found = component_of::<HitRegions>(w.world(), 0).is_some();
        assert_eq!(found, rebuilt, "入れ子 {nested:?}・画像 {picture:?}");
    }
}

/// 予算の尽きるシェルを組み直しても、記録は初めの組み立ての 1 行だけ。
#[test]
fn rebuilding_does_not_log_again() {
    const N: u32 = 300;
    let mut text = String::from("surface0\n{\n");
    for p in 0..N {
        text += &format!("element{p},overlay,1,0,0,--scaling,200%,200%\n");
    }
    text += "}\nsurface1\n{\nelement0,overlay,b.png,0,0\n";
    for c in 0..N {
        text += &format!("collision{c},0,0,5,5,R{c}\n");
    }
    text += "}\n";
    let atlas = bake_atlas(Path::new("shell/master"), &["b.png"]);
    let mut world = None;
    let built = capture_logs(|| world = Some(EmoWorld::build(&parse(&text))));
    let mut world = world.expect("組める");
    assert_eq!(built.matches("walk=\"hit_import\"").count(), 1, "{built}");
    let before = list(&world, 0).len();
    let bound = capture_logs(|| world.bind_atlas(&atlas, SetId(0)));
    assert_eq!(bound.matches("walk=\"hit_import\"").count(), 0, "{bound}");
    assert_eq!(list(&world, 0)[0], coll(0, 0, 0, 10, 10, "R0"));
    assert_eq!(list(&world, 0).len(), before, "落とす数は初めと同じ");
}

/// 形ごとの持ち込みのずらし: 全形が飽和の足し算で、腕は変わらない。
#[test]
fn plain_level_moves_every_shape_saturating() {
    let shifted = |shape, dx, dy| {
        let (shape, map) = placed(shape, None, None, (dx, dy));
        assert_eq!(map, None);
        shape
    };
    let b = CollisionBounds {
        left: 1,
        top: 2,
        right: i64::MAX,
        bottom: 4,
    };
    let moved = CollisionBounds {
        left: 11,
        top: 22,
        right: i64::MAX,
        bottom: 24,
    };
    assert_eq!(
        shifted(CollisionShape::Rect(b), 10, 20),
        CollisionShape::Rect(moved)
    );
    assert_eq!(
        shifted(CollisionShape::Ellipse(b), 10, 20),
        CollisionShape::Ellipse(moved)
    );
    assert_eq!(
        shifted(
            CollisionShape::Circle {
                x: 1,
                y: i64::MIN,
                radius: 7
            },
            10,
            -20
        ),
        CollisionShape::Circle {
            x: 11,
            y: i64::MIN,
            radius: 7
        }
    );
    assert_eq!(
        shifted(CollisionShape::Polygon(vec![(0, 0), (5, 6)]), 1, 2),
        CollisionShape::Polygon(vec![(1, 2), (6, 8)])
    );
    let r = CollisionRegion {
        file: ElementPath::new("a.png".into()),
        red: 1,
        green: 2,
        blue: 3,
        invert: true,
        x: 0,
        y: 0,
    };
    assert_eq!(
        shifted(CollisionShape::Region(r.clone()), 3, 4),
        CollisionShape::Region(CollisionRegion { x: 3, y: 4, ..r })
    );
}
