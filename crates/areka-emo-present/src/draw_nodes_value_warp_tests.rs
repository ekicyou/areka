//! 大きさ・変形・不透明度・切り抜きを持つ項の画素を、WARP の画面の外の描き手で固める。

use super::*;

use areka_emo_atlas::{
    AtlasEntry, AtlasKey, AtlasPage, AtlasTable, PictureKind, Placement, Point, Rect, SetId,
};
use areka_emo_compose::{Affine, Crop, Fit};
use std::sync::Arc;
use windows_numerics::Matrix3x2;
use wintf::ecs::render_tree_offscreen;

use crate::bindings::ID2D1Device;

type Px = [u8; 4];

const CLEAR: Px = [0; 4];
const BLACK: Px = [0, 0, 0, 255];
/// 描く面。左上 [`GROUND`] の大きさだけ黒で塗り、その右と下は透明のまま残す。
const CANVAS: (u32, u32) = (48, 40);
const GROUND: (u32, u32) = (44, 36);
const COPY: Mix = Mix::Composite(CompositeRule::BoundedSourceCopy);
const REDUCE: Mix = Mix::Composite(CompositeRule::DestinationIn);
/// 画素ごとに色の違う、縁まで不透明な絵の大きさ。
const TILE: (u32, u32) = (8, 6);

fn tile(x: i64, y: i64) -> Px {
    [(20 + x * 30) as u8, (20 + y * 40) as u8, 100, 255]
}

fn tile_atlas() -> AtlasTable {
    let (w, h) = (TILE.0 + 2, TILE.1 + 2);
    let bytes: Vec<u8> = (0..h as i64)
        .flat_map(|y| (0..w as i64).map(move |x| (x - 1, y - 1)))
        .flat_map(|(x, y)| {
            let inside = (0..TILE.0 as i64).contains(&x) && (0..TILE.1 as i64).contains(&y);
            if inside { tile(x, y) } else { CLEAR }
        })
        .collect();
    AtlasTable::new(
        vec![AtlasKey {
            set: SetId(0),
            rel_path: "tile.png".into(),
            kind: PictureKind::Normal,
        }],
        vec![AtlasEntry {
            original: areka_emo_atlas::Size {
                w: TILE.0,
                h: TILE.1,
            },
            placement: Some(Placement {
                page: 0,
                uv_rect: Rect {
                    x: 1,
                    y: 1,
                    w: TILE.0,
                    h: TILE.1,
                },
                trim_offset: Point { x: 0, y: 0 },
            }),
        }],
        vec![AtlasPage {
            width: w,
            height: h,
            stride: w * 4,
            bytes: Arc::from(bytes),
        }],
    )
}

struct Drawn(Vec<u8>);

impl Drawn {
    fn at(&self, x: i64, y: i64) -> Px {
        let i = (y as usize * CANVAS.0 as usize + x as usize) * 4;
        self.0[i..i + 4].try_into().unwrap()
    }

    /// 全部の画素が `want` と 1 チャネル `slack` 以内で同じ。
    fn assert_all(&self, what: &str, slack: u8, want: impl Fn(i64, i64) -> Px) {
        for (y, x) in (0..CANVAS.1 as i64).flat_map(|y| (0..CANVAS.0 as i64).map(move |x| (y, x))) {
            let (got, want) = (self.at(x, y), want(x, y));
            let near = got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= slack);
            assert!(near, "{what} ({x},{y}): {got:?} want {want:?}");
        }
    }
}

fn draw(items: Vec<PlanItem>) -> Drawn {
    let mut gpu = GpuAtlas::new(&warp(), &tile_atlas()).expect("GpuAtlas");
    let mut world = World::new();
    let root = world
        .spawn((Visual::default(), place(0, 0, CANVAS.0, CANVAS.1)))
        .id();
    let mut plan = plan(items);
    (plan.extent.w, plan.extent.h) = CANVAS;
    DrawNodes::new(root)
        .sync(&mut world, &mut gpu, &plan, &LeafTone::AsIs.into())
        .expect("写し");
    let image = render_tree_offscreen(
        gpu.device().as_interface::<ID2D1Device>(),
        &mut world,
        root,
        CANVAS,
        Matrix3x2::identity(),
    )
    .expect("画面の外へ描く");
    Drawn(image.bytes)
}

/// 黒の地の上に `items` を描く。
fn draw_on_ground(items: Vec<PlanItem>) -> Drawn {
    let mut all = vec![fill(0, 0, GROUND.0, GROUND.1)];
    all.extend(items);
    draw(all)
}

fn ground(x: i64, y: i64) -> Px {
    if x < GROUND.0 as i64 && y < GROUND.1 as i64 {
        BLACK
    } else {
        CLEAR
    }
}

fn within(x: i64, y: i64, [l, t, r, b]: [i64; 4]) -> bool {
    (l..r).contains(&x) && (t..b).contains(&y)
}

fn fit(to: (u32, u32), flip: (bool, bool)) -> Option<Fit> {
    Some(Fit {
        from: TILE,
        to,
        flip,
    })
}

/// (x, y) → (dx - y, dy + x)。
fn quarter(dx: f32, dy: f32) -> Transform {
    let mut transform = Transform::translate(9, 4);
    transform.turn = Some(Affine {
        m11: 0.0,
        m12: 1.0,
        m21: -1.0,
        m22: 0.0,
        dx,
        dy,
    });
    transform
}

fn copied(fit: Option<Fit>, transform: Transform, opacity: f32) -> PlanItem {
    let (x, y) = transform.offset();
    let (w, h) = fit.map_or(TILE, |fit| fit.to);
    PlanItem::Image {
        element: ElementId(0),
        fit,
        transform,
        opacity,
        mix: COPY,
        range: Some(IRect { x, y, w, h }),
    }
}

fn scaled(v: u8, opacity: f32) -> u8 {
    (f32::from(v) * opacity).round() as u8
}

/// 裏返して 90 度回した `replace` は、行列も不透明度も 1 度だけ効き、回した先の場所だけを置き換える。
#[test]
fn a_turned_replace_moves_its_whole_area_and_leaves_the_rest() {
    for opacity in [1.0, 0.5, 0.0] {
        let item = copied(fit(TILE, (true, false)), quarter(20.0, 3.0), opacity);
        // 面の画素 (x, y) は、裏返した絵の (y - 7, 28 - x)、元の絵の (14 - y, 28 - x)。
        let area = [29 - 6, 7, 29, 7 + 8];
        draw_on_ground(vec![item]).assert_all(&format!("{opacity}"), 1, |x, y| {
            if within(x, y, area) {
                tile(14 - y, 28 - x).map(|v| scaled(v, opacity))
            } else {
                ground(x, y)
            }
        });
    }
}

/// 広げた `replace` は縁まで不透明なまま、広げた先の場所だけを置き換える。
#[test]
fn a_widened_replace_covers_exactly_the_widened_area() {
    let to = (24, 18);
    for opacity in [1.0, 0.5] {
        let item = copied(fit(to, (false, true)), Transform::translate(5, 3), opacity);
        let got = draw_on_ground(vec![item]);
        for y in 0..CANVAS.1 as i64 {
            for x in 0..CANVAS.0 as i64 {
                let px = got.at(x, y);
                if within(x, y, [5, 3, 29, 21]) {
                    assert_eq!(px[3], scaled(255, opacity), "({x},{y})");
                } else {
                    assert_eq!(px, ground(x, y), "({x},{y})");
                }
            }
        }
        // 3 倍にした画素の真ん中は、元の画素の色のまま。
        for (x, y) in [(0, 0), (7, 0), (3, 4), (7, 5)] {
            let want = tile(x, 5 - y).map(|v| scaled(v, opacity));
            let px = got.at(5 + 3 * x + 1, 3 + 3 * y + 1);
            assert!(
                px.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 1),
                "{px:?} {want:?}"
            );
        }
    }
}

/// 切り抜いた絵のまとめ。`range` は計画と同じに、写した先を外向きに丸めた場所を持つ。
fn cropped(fit: Option<Fit>, mix: Mix, range: Option<IRect>, crop: Crop) -> [PlanItem; 3] {
    [
        PlanItem::GroupBegin {
            fit,
            transform: Transform::translate(9, 4),
            opacity: 1.0,
            mix,
            range,
            crop: Some(crop),
        },
        image(0, 0, 0, Mix::SOURCE_OVER),
        PlanItem::GroupEnd,
    ]
}

/// 端数の切り抜きを広げた `replace` は、丸めた範囲の余りの帯を消さない。
#[test]
fn a_cropped_replace_erases_no_band_outside_the_crop() {
    let crop = Crop {
        left: 1.25,
        top: 1.0,
        right: 5.25,
        bottom: 4.5,
    };
    let range = Some(IRect {
        x: 9 + 4,
        y: 4 + 2,
        w: 20,
        h: 8,
    });
    let items = cropped(fit((32, 12), (false, false)), COPY, range, crop);
    let got = draw_on_ground(items.to_vec());
    let area = [9 + 5, 4 + 2, 9 + 21, 4 + 9];
    for y in 0..CANVAS.1 as i64 {
        for x in 0..CANVAS.0 as i64 {
            let px = got.at(x, y);
            if within(x, y, area) {
                assert_eq!((px[2], px[3]), (100, 255), "({x},{y}): 絵の画素");
            } else {
                assert_eq!(px, ground(x, y), "({x},{y}): 切り抜きの外");
            }
        }
    }
}

/// 切り抜きは絵の外へ出ても負でも、項の場所を動かさない。
#[test]
fn a_crop_reaching_outside_keeps_the_picture_in_place() {
    let crop = Crop {
        left: -3.0,
        top: 2.0,
        right: 5.0,
        bottom: 30.0,
    };
    let kept = [9, 4 + 2, 9 + 5, 4 + 6];
    let picture = |x: i64, y: i64| within(x, y, kept).then(|| tile(x - 9, y - 4));
    let over = draw_on_ground(cropped(None, Mix::SOURCE_OVER, None, crop).to_vec());
    over.assert_all("普通の重ね", 0, |x, y| {
        picture(x, y).unwrap_or(ground(x, y))
    });
    let reduce = draw_on_ground(cropped(None, REDUCE, None, crop).to_vec());
    reduce.assert_all("reduce", 0, |x, y| picture(x, y).map_or(CLEAR, |_| BLACK));
}

/// 切り抜く前の絵へ戻した項（原点より左上に置く）でも、見える画素は面の同じ場所に出る。
#[test]
fn a_crop_beyond_the_clipped_view_shows_the_original_picture() {
    let crop = Crop {
        left: -2.0,
        top: -1.0,
        right: 3.0,
        bottom: 2.0,
    };
    let [begin, _, end] = cropped(None, Mix::SOURCE_OVER, None, crop);
    let inner = image(0, -3, -2, Mix::SOURCE_OVER);
    draw_on_ground(vec![begin, inner, end]).assert_all("戻した絵", 0, |x, y| {
        if within(x, y, [9 - 2, 4 - 1, 9 + 3, 4 + 2]) {
            tile(x - 9 + 3, y - 4 + 2)
        } else {
            ground(x, y)
        }
    });
}

fn begin(fit: Option<Fit>, mix: Mix, opacity: f32, range: Option<IRect>) -> PlanItem {
    PlanItem::GroupBegin {
        fit,
        transform: Transform::translate(9, 4),
        opacity,
        mix,
        range,
        crop: None,
    }
}

/// 何も描かない `reduce` は下を全部消す。中が空でも、中の絵が見えなくても、自分が見えなくても同じ。
#[test]
fn a_reduce_that_draws_nothing_still_erases_everything_below() {
    let hidden = |mix| with_opacity(image(0, 2, 1, mix), 0.0);
    let small = fit((2, 2), (false, false));
    let cases = [
        vec![hidden(REDUCE)],
        vec![begin(None, REDUCE, 1.0, None), PlanItem::GroupEnd],
        vec![begin(small, REDUCE, 0.5, None), PlanItem::GroupEnd],
        vec![
            begin(None, REDUCE, 1.0, None),
            hidden(Mix::SOURCE_OVER),
            PlanItem::GroupEnd,
        ],
        vec![
            begin(None, REDUCE, 0.0, None),
            image(0, 2, 1, Mix::SOURCE_OVER),
            PlanItem::GroupEnd,
        ],
        vec![
            begin(None, REDUCE, 1.0, None),
            begin(None, Mix::SOURCE_OVER, 1.0, None),
            PlanItem::GroupEnd,
            PlanItem::GroupEnd,
        ],
    ];
    for items in cases {
        let what = format!("{items:?}");
        draw_on_ground(items).assert_all(&what, 0, |_, _| CLEAR);
    }
}

fn with_opacity(mut item: PlanItem, value: f32) -> PlanItem {
    if let PlanItem::Image { opacity, .. } = &mut item {
        *opacity = value;
    }
    item
}

/// 範囲より中身の小さい（または空の）`replace` のまとめは、広げ・縮めた範囲の全部だけを置き換える。
#[test]
fn a_replacing_group_clears_its_whole_scaled_range() {
    for (from, to) in [((8, 6), (24, 18)), ((24, 18), (8, 6)), ((12, 9), (12, 9))] {
        let fit = (from != to).then_some(Fit {
            from,
            to,
            flip: (false, false),
        });
        let range = IRect {
            x: 9,
            y: 4,
            w: to.0,
            h: to.1,
        };
        for inner in [
            None,
            Some(with_opacity(image(0, 2, 1, Mix::SOURCE_OVER), 0.0)),
        ] {
            let mut items = vec![begin(fit, COPY, 1.0, Some(range))];
            items.extend(inner);
            items.push(PlanItem::GroupEnd);
            let what = format!("{items:?}");
            let area = [9, 4, 9 + to.0 as i64, 4 + to.1 as i64];
            draw_on_ground(items).assert_all(&what, 0, |x, y| {
                if within(x, y, area) {
                    CLEAR
                } else {
                    ground(x, y)
                }
            });
        }
    }
}

/// まとめの不透明度と行列は、中の絵の分と 1 度ずつ掛け合わさる。
#[test]
fn a_group_multiplies_its_opacity_and_matrix_with_its_picture_once() {
    let inner = PlanItem::Image {
        element: ElementId(0),
        fit: fit(TILE, (false, true)),
        transform: Transform::translate(1, 2),
        opacity: 0.5,
        mix: Mix::SOURCE_OVER,
        range: None,
    };
    let outer = PlanItem::GroupBegin {
        fit: None,
        transform: quarter(20.0, 3.0),
        opacity: 0.5,
        mix: Mix::SOURCE_OVER,
        range: None,
        crop: None,
    };
    // まとめの (u, v) = (y - 7, 28 - x)、絵の (u - 1, 5 - (v - 2))。
    draw(vec![outer, inner, PlanItem::GroupEnd]).assert_all("まとめ", 1, |x, y| {
        let (u, v) = (y - 7 - 1, 28 - x - 2);
        if within(u, v, [0, 0, 8, 6]) {
            tile(u, 5 - v).map(|c| scaled(c, 0.25))
        } else {
            CLEAR
        }
    });
}
