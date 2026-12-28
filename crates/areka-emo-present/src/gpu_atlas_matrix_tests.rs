//! 行列で描く葉の画素（縁・平均・隣の絵・切り詰め・色の直し）と、葉の数を固める。

use super::tests::{assert_within_one, list_raw, warp};
use super::*;

use std::sync::Arc;

use areka_emo_atlas::{AtlasEntry, AtlasKey, AtlasPage, PictureKind, Point, Rect, SetId, Size};
use areka_emo_compose::plan::Extent;
use areka_emo_compose::{Affine, Mix};
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::World;
use log_capture_kit::capture;
use wintf::ecs::color::ComposeMode as Root;
use wintf::ecs::{
    HitTest, MixMode, Visual, VisualDrawContent, VisualTransform, render_tree_offscreen,
};
use wintf::numerics::{Aabb, Transform2D};

use crate::bindings::ID2D1Device;
use crate::display::arm_display_fault;
use crate::draw_nodes::{DrawNodes, place};

type Px = [u8; 4];

const CLEAR: Px = [0; 4];
const RED: Px = [0, 0, 255, 255];
const PAGE: (u32, u32) = (80, 48);

/// 縁まで不透明な 8×8（画素ごとに違う色・赤は使わない）。
const TILE: ElementId = ElementId(0);
/// 8 画素に 1 本の黒い縦線を引いた 64×8。
const LINES: ElementId = ElementId(1);
/// 8×8 のうち左上の 5×5 だけ不透明な絵の、切り詰めない置き方。
const CORNER_FULL: ElementId = ElementId(2);
/// [`CORNER_FULL`] を 5×5 に切り詰めた置き方。
const CORNER_TRIMMED: ElementId = ElementId(3);
/// 8×8 のうち右下の 5×5 だけ不透明な絵の、切り詰めない置き方。
const FAR_FULL: ElementId = ElementId(4);
/// [`FAR_FULL`] を 5×5 に切り詰めた置き方。
const FAR_TRIMMED: ElementId = ElementId(5);
/// 右の半分が赤い 8×8 から、赤くない左の 4×8 だけを切り抜いた絵。
const WINDOW: ElementId = ElementId(6);
/// 全部が透明な 8×8。
const EMPTY: ElementId = ElementId(7);

fn tile_pixel(x: u32, y: u32) -> Px {
    [(20 + x * 30) as u8, (20 + y * 30) as u8, 0, 255]
}

/// 絵と、そのまわりの透明な余白 1 画素のほかは全部赤い頁。
fn atlas() -> AtlasTable {
    let mut page = vec![RED; (PAGE.0 * PAGE.1) as usize];
    let mut entries = Vec::new();
    let mut put = |at: (u32, u32), size: (u32, u32), pixel: &dyn Fn(u32, u32) -> Px| {
        for y in 0..size.1 + 2 {
            for x in 0..size.0 + 2 {
                let inside = (1..=size.0).contains(&x) && (1..=size.1).contains(&y);
                page[((at.1 + y - 1) * PAGE.0 + at.0 + x - 1) as usize] =
                    if inside { pixel(x - 1, y - 1) } else { CLEAR };
            }
        }
    };
    let mut entry = |original: (u32, u32), at: (u32, u32), size: (u32, u32), trim: i32| {
        entries.push(AtlasEntry {
            original: Size {
                w: original.0,
                h: original.1,
            },
            placement: (size != (0, 0)).then_some(Placement {
                page: 0,
                uv_rect: Rect {
                    x: at.0,
                    y: at.1,
                    w: size.0,
                    h: size.1,
                },
                trim_offset: Point { x: trim, y: trim },
            }),
        });
    };
    let line = |x: u32, _| {
        if x % 8 == 3 {
            [0, 0, 0, 255]
        } else {
            [255, 255, 0, 255]
        }
    };
    put((2, 2), (8, 8), &tile_pixel);
    entry((8, 8), (2, 2), (8, 8), 0);
    put((2, 14), (64, 8), &line);
    entry((64, 8), (2, 14), (64, 8), 0);
    let corner = |x, y| {
        if x < 5 && y < 5 {
            tile_pixel(x, y)
        } else {
            CLEAR
        }
    };
    put((14, 2), (8, 8), &corner);
    entry((8, 8), (14, 2), (8, 8), 0);
    put((26, 2), (5, 5), &tile_pixel);
    entry((8, 8), (26, 2), (5, 5), 0);
    let far = |x, y| {
        if x >= 3 && y >= 3 {
            tile_pixel(x - 3, y - 3)
        } else {
            CLEAR
        }
    };
    put((36, 2), (8, 8), &far);
    entry((8, 8), (36, 2), (8, 8), 0);
    put((48, 2), (5, 5), &tile_pixel);
    entry((8, 8), (48, 2), (5, 5), 3);
    put((2, 28), (8, 8), &|x, y| {
        if x < 4 { tile_pixel(x, y) } else { RED }
    });
    entry((4, 8), (2, 28), (4, 8), 0);
    entry((8, 8), (0, 0), (0, 0), 0);
    let keys = (0..entries.len())
        .map(|i| AtlasKey {
            set: SetId(0),
            rel_path: format!("{i}.png"),
            kind: PictureKind::Normal,
        })
        .collect();
    AtlasTable::new(
        keys,
        entries,
        vec![AtlasPage {
            width: PAGE.0,
            height: PAGE.1,
            stride: PAGE.0 * 4,
            bytes: Arc::from(page.concat()),
        }],
    )
}

struct Bed {
    gpu: GpuAtlas,
}

/// 描いた答え。絵のまわりに [`PAD`] 画素の余地を取る。
struct Drawn {
    size: (u32, u32),
    bytes: Vec<u8>,
}

const PAD: u32 = 3;

impl Drawn {
    /// 絵の左上からの (x, y) の画素。
    fn at(&self, x: i32, y: i32) -> Px {
        let (x, y) = (x + PAD as i32, y + PAD as i32);
        let i = (y as u32 * (self.size.0 + 2 * PAD) + x as u32) as usize * 4;
        self.bytes[i..i + 4].try_into().unwrap()
    }

    fn pixels(&self) -> impl Iterator<Item = (i32, i32, Px)> + '_ {
        let (w, h) = (self.size.0 + PAD, self.size.1 + PAD);
        (-(PAD as i32)..h as i32)
            .flat_map(move |y| (-(PAD as i32)..w as i32).map(move |x| (x, y, self.at(x, y))))
    }

    /// 絵の中は縁まで α 255、外は透明で、どこにも頁の赤が無い。
    fn assert_solid(&self, what: &str) {
        for (x, y, px) in self.pixels() {
            let inside =
                (0..self.size.0 as i32).contains(&x) && (0..self.size.1 as i32).contains(&y);
            assert_eq!(
                px[3],
                if inside { 255 } else { 0 },
                "{what} ({x},{y}): {px:?}"
            );
            assert_eq!(px[2], 0, "{what} ({x},{y}): 隣の色 {px:?}");
        }
    }
}

impl Bed {
    fn new() -> Self {
        Self {
            gpu: GpuAtlas::new(&warp(), &atlas()).expect("GpuAtlas"),
        }
    }

    /// 絵を `to` の大きさ（と反転）の行列の節で描く。描き方は項の欄からの問いで決める。
    fn fit(&mut self, element: ElementId, to: (u32, u32), flip: (bool, bool), root: Root) -> Drawn {
        let original = self.gpu.original(element);
        let fit = Fit {
            from: (original.w, original.h),
            to,
            flip,
        };
        let draw = LeafDraw::of(Some(fit), Transform::identity(), 1.0);
        self.draw(element, draw, fit.matrix(), to, root)
    }

    fn draw(
        &mut self,
        element: ElementId,
        draw: LeafDraw,
        m: Affine,
        size: (u32, u32),
        root: Root,
    ) -> Drawn {
        let tone = LeafTone::of_root(AssetColorSpace::Srgb, root);
        let original = self.gpu.original(element);
        let command_list = self
            .gpu
            .toned_leaf(element, draw, &tone.into())
            .expect("葉")
            .clone();
        let canvas = (size.0 + 2 * PAD, size.1 + 2 * PAD);
        let mut world = World::new();
        let top = world
            .spawn((Visual::default(), place(0, 0, canvas.0, canvas.1), root))
            .id();
        let matrix = Matrix3x2 {
            m11: m.m11,
            m12: m.m12,
            m21: m.m21,
            m22: m.m22,
            m31: m.dx,
            m32: m.dy,
        };
        world.spawn((
            Visual::default(),
            VisualDrawContent {
                local_aabb: Aabb::new(0.0, 0.0, original.w as f32, original.h as f32),
                command_list,
                interpolation_mode: draw.interpolation(),
                mix_mode: MixMode::default(),
            },
            VisualTransform(Transform2D {
                mat: matrix,
                ..Transform2D::default()
            }),
            place(PAD.into(), PAD.into(), original.w, original.h),
            HitTest::none(),
            ChildOf(top),
        ));
        let image = render_tree_offscreen(
            self.gpu.device().as_interface::<ID2D1Device>(),
            &mut world,
            top,
            canvas,
            Matrix3x2::identity(),
        )
        .expect("画面の外へ描く");
        Drawn {
            size,
            bytes: image.bytes,
        }
    }
}

const NO_FLIP: (bool, bool) = (false, false);

fn turned(turn: Option<Affine>) -> Transform {
    let mut transform = Transform::identity();
    transform.turn = turn;
    transform
}

/// 原点を中心に `angle` ラジアン回す写し。
fn rotation(angle: f32) -> Affine {
    let (sin, cos) = angle.sin_cos();
    Affine {
        m11: cos,
        m12: sin,
        m21: -sin,
        m22: cos,
        dx: 0.0,
        dy: 0.0,
    }
}

#[test]
fn enlarged_and_shrunk_edges_stay_opaque_without_neighbour_colour() {
    let mut bed = Bed::new();
    for root in [Root::U8, Root::F16] {
        for (element, sizes) in [
            (
                TILE,
                vec![(16, 16), (12, 12), (4, 4), (1, 1), (16, 4), (13, 5)],
            ),
            (LINES, vec![(128, 16), (8, 1), (33, 4)]),
            (WINDOW, vec![(8, 16), (6, 12), (2, 4), (1, 1)]),
        ] {
            for to in sizes {
                bed.fit(element, to, NO_FLIP, root)
                    .assert_solid(&format!("{element:?} {to:?} {root:?}"));
            }
        }
    }
}

#[test]
fn doubling_interpolates_linearly_between_pixel_centres() {
    let drawn = Bed::new().fit(TILE, (16, 16), NO_FLIP, Root::U8);
    let want = |i: i32| {
        let source = ((i as f32 + 0.5) / 2.0 - 0.5).clamp(0.0, 7.0);
        (20.0 + source * 30.0).round() as i32
    };
    for y in 0..16 {
        for x in 0..16 {
            let px = drawn.at(x, y);
            let near = |got: u8, want: i32| (i32::from(got) - want).abs() <= 1;
            assert!(
                near(px[0], want(x)) && near(px[1], want(y)),
                "({x},{y}): {px:?}"
            );
        }
    }
}

#[test]
fn shrinking_to_one_eighth_averages_the_thin_lines() {
    let mut bed = Bed::new();
    for (root, range) in [(Root::U8, 219..=228), (Root::F16, 236..=244)] {
        let drawn = bed.fit(LINES, (8, 1), NO_FLIP, root);
        for x in 0..8 {
            let px = drawn.at(x, 0);
            assert!(
                range.contains(&px[0]) && range.contains(&px[1]),
                "{root:?} {x}: {px:?}"
            );
        }
    }
}

#[test]
fn flipping_at_the_original_size_only_reorders_the_pixels() {
    let mut bed = Bed::new();
    for flip in [(true, false), (false, true), (true, true)] {
        let drawn = bed.fit(TILE, (8, 8), flip, Root::U8);
        drawn.assert_solid(&format!("{flip:?}"));
        for y in 0..8 {
            for x in 0..8 {
                let from = |v: u32, back: bool| if back { 7 - v } else { v };
                assert_eq!(
                    drawn.at(x as i32, y as i32),
                    tile_pixel(from(x, flip.0), from(y, flip.1)),
                    "{flip:?} ({x},{y})"
                );
            }
        }
    }
}

#[test]
fn matrix_leaf_is_toned_like_the_plain_leaf() {
    let mut bed = Bed::new();
    let still = rotation(0.0);
    let plain = bed.draw(TILE, LeafDraw::Plain, still, (8, 8), Root::F16);
    for draw in [LeafDraw::Matrix, LeafDraw::MatrixAverage] {
        let got = bed.draw(TILE, draw, still, (8, 8), Root::F16);
        assert_within_one(&got.bytes, &plain.bytes, &format!("{draw:?}"));
    }
    let px = plain.at(4, 4);
    assert!(px[0].abs_diff(tile_pixel(4, 4)[0]) <= 2, "元の色: {px:?}");
}

#[test]
fn trimmed_pictures_enlarge_like_the_untrimmed_ones() {
    let mut bed = Bed::new();
    for (trimmed, full) in [(CORNER_TRIMMED, CORNER_FULL), (FAR_TRIMMED, FAR_FULL)] {
        for root in [Root::U8, Root::F16] {
            for to in [(16, 16), (24, 24), (12, 20)] {
                let got = bed.fit(trimmed, to, NO_FLIP, root);
                let want = bed.fit(full, to, NO_FLIP, root);
                let what = format!("{trimmed:?} {to:?} {root:?}");
                assert_within_one(&got.bytes, &want.bytes, &what);
                assert!(got.pixels().all(|(_, _, px)| px[2] == 0), "{what}: 隣の色");
                assert!(got.pixels().any(|(_, _, px)| px[3] == 255), "{what}");
            }
        }
        let small = bed.fit(trimmed, (4, 4), NO_FLIP, Root::U8);
        assert!(
            small.pixels().all(|(_, _, px)| px[2] == 0),
            "{trimmed:?}: 縮めても隣の色は無い"
        );
        let (clear, solid) = if trimmed == CORNER_TRIMMED {
            ((3, 3), (0, 0))
        } else {
            ((0, 0), (3, 3))
        };
        assert!(small.at(clear.0, clear.1)[3] <= 8, "切り詰めた側は透明");
        assert_eq!(small.at(solid.0, solid.1)[3], 255, "縁まで在る側は不透明");
    }
}

#[test]
fn rotated_leaf_is_solid_inside_and_clear_outside() {
    let (sin, cos) = 30f32.to_radians().sin_cos();
    // 8×8 の真ん中を (8, 8) に置いて回す。
    let turn = Affine {
        dx: 8.0 - 4.0 * cos + 4.0 * sin,
        dy: 8.0 - 4.0 * sin - 4.0 * cos,
        ..rotation(30f32.to_radians())
    };
    let draw = LeafDraw::of(None, turned(Some(turn)), 1.0);
    let drawn = Bed::new().draw(TILE, draw, turn, (16, 16), Root::U8);
    let mut solid = 0;
    for (x, y, px) in drawn.pixels() {
        let (dx, dy) = (x as f32 + 0.5 - 8.0, y as f32 + 0.5 - 8.0);
        let (u, v) = (dx * cos + dy * sin, dy * cos - dx * sin);
        let reach = u.abs().max(v.abs());
        assert_eq!(px[2], 0, "({x},{y}): 隣の色 {px:?}");
        if reach < 3.25 {
            assert_eq!(px[3], 255, "({x},{y})");
            solid += 1;
        } else if reach > 5.0 {
            assert_eq!(px, CLEAR, "({x},{y})");
        }
    }
    assert!(solid > 30, "内側を見ている: {solid}");
}

#[test]
fn fully_transparent_picture_draws_nothing() {
    let drawn = Bed::new().fit(EMPTY, (16, 16), NO_FLIP, Root::U8);
    assert!(drawn.pixels().all(|(_, _, px)| px == CLEAR));
}

#[test]
fn leaf_draw_follows_the_item_fields() {
    let fit = |to| {
        Some(Fit {
            from: (8, 8),
            to,
            flip: NO_FLIP,
        })
    };
    let still = Transform::translate(3, 4);
    // 半分に縮める変形でも、平均にするのは静的な大きさだけ。
    let halved = turned(Some(Affine {
        m11: 0.5,
        m12: 0.0,
        m21: 0.0,
        m22: 0.5,
        dx: 0.0,
        dy: 0.0,
    }));
    for (size, transform, opacity, want) in [
        (None, still, 1.0, LeafDraw::Plain),
        (fit((16, 16)), still, 1.0, LeafDraw::Matrix),
        (fit((16, 7)), still, 1.0, LeafDraw::MatrixAverage),
        (None, halved, 1.0, LeafDraw::Matrix),
        (fit((16, 16)), halved, 1.0, LeafDraw::Matrix),
        (fit((4, 4)), halved, 1.0, LeafDraw::MatrixAverage),
        (fit((4, 4)), halved, 0.5, LeafDraw::Plain),
        (fit((16, 16)), still, 0.0, LeafDraw::Plain),
    ] {
        assert_eq!(
            LeafDraw::of(size, transform, opacity),
            want,
            "{size:?} {transform:?} {opacity}"
        );
    }
}

/// 大きさ・角度・不透明度の違う同じ絵を並べた計画。
fn many_sizes() -> DrawPlan {
    let mut items = Vec::new();
    for to in [8, 1, 3, 4, 12, 16, 40] {
        for turn in [None, Some(0.3f32), Some(1.2)] {
            for opacity in [1.0, 0.5] {
                items.push(PlanItem::Image {
                    element: TILE,
                    fit: (to != 8).then_some(Fit {
                        from: (8, 8),
                        to: (to, to),
                        flip: NO_FLIP,
                    }),
                    transform: turned(turn.map(rotation)),
                    opacity,
                    mix: Mix::SOURCE_OVER,
                    range: None,
                });
            }
        }
    }
    DrawPlan {
        surface_id: 0,
        base_surface: 0,
        extent: Extent { w: 40, h: 40 },
        origins: Vec::new(),
        item_origins: Vec::new(),
        items,
    }
}

#[test]
fn one_picture_records_at_most_three_leaves_and_nodes_use_the_prepared_ones() {
    let mut gpu = GpuAtlas::new(&warp(), &atlas()).expect("GpuAtlas");
    let plan = many_sizes();
    gpu.prepare(&plan, &LeafTone::AsIs.into(), None)
        .expect("用意");
    assert_eq!(gpu.recordings(), 3);
    assert_eq!(gpu.uploads(), 1, "絵を足さない");

    let mut world = World::new();
    let root = world
        .spawn((Visual::default(), place(0, 0, 40, 40), Root::U8))
        .id();
    let mut nodes = DrawNodes::new(root);
    nodes
        .sync(&mut world, &mut gpu, &plan, &LeafTone::AsIs.into())
        .expect("写し");
    assert_eq!(gpu.recordings(), 3, "写す段は用意した葉だけを使う");
    let shown: Vec<_> = nodes
        .entities()
        .into_iter()
        .map(|e| {
            let content = world.get::<VisualDrawContent>(e).expect("描く中身");
            list_raw(&content.command_list)
        })
        .collect();
    let want: Vec<_> = plan
        .items
        .iter()
        .map(|item| {
            let PlanItem::Image {
                fit,
                transform,
                opacity,
                ..
            } = *item
            else {
                panic!("絵だけの計画");
            };
            let draw = LeafDraw::of(fit, transform, opacity);
            list_raw(
                gpu.toned_leaf(TILE, draw, &LeafTone::AsIs.into())
                    .expect("葉"),
            )
        })
        .collect();
    assert_eq!(shown, want);
}

#[test]
fn failing_to_record_a_matrix_leaf_is_one_error_and_can_be_retried() {
    let mut gpu = GpuAtlas::new(&warp(), &atlas()).expect("GpuAtlas");
    let mut leaf = || {
        gpu.toned_leaf(TILE, LeafDraw::Matrix, &LeafTone::AsIs.into())
            .map(|_| ())
    };
    let (result, events) = capture(|| {
        let _armed = arm_display_fault(DisplayFault::EndDraw);
        leaf()
    });
    assert!(
        matches!(result, Err(PresentError::Device { .. })),
        "{result:?}"
    );
    let errors = events
        .iter()
        .filter(|e| e.level == tracing::Level::ERROR)
        .count();
    assert_eq!(errors, 1);
    leaf().expect("失敗した葉は控えない");
}
