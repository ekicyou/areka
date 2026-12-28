//! 大きさ・変形・不透明度・切り抜きを持つ項が、どの節のどの部品になるかを固める。

use super::*;

use areka_emo_compose::{Affine, Crop, Fit};
use windows_numerics::Matrix3x2;

const LINEAR: D2D1_INTERPOLATION_MODE = D2D1_INTERPOLATION_MODE_LINEAR;
const AVERAGE: D2D1_INTERPOLATION_MODE = D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC;
const COPY: Mix = Mix::Composite(CompositeRule::BoundedSourceCopy);
const REDUCE: Mix = Mix::Composite(CompositeRule::DestinationIn);

/// 絵 0（4×3）を横 3 倍・縦 2 倍にし、左右に裏返す。
const WIDE: Fit = Fit {
    from: (4, 3),
    to: (12, 6),
    flip: (true, false),
};
/// 絵 0（4×3）を横 2 倍・縦 3 分の 1 にする。
const FLAT: Fit = Fit {
    from: (4, 3),
    to: (8, 1),
    flip: (false, false),
};
/// 時計回りに 90 度回してから (7, -5) ずらす。
const TURN: Affine = Affine {
    m11: 0.0,
    m12: 1.0,
    m21: -1.0,
    m22: 0.0,
    dx: 7.0,
    dy: -5.0,
};
const CROP: Crop = Crop {
    left: -1.5,
    top: 0.25,
    right: 3.0,
    bottom: 2.75,
};

/// 項へ載せる値。
#[derive(Clone, Copy)]
struct Values {
    fit: Option<Fit>,
    turn: Option<Affine>,
    opacity: f32,
    crop: Option<Crop>,
}

const NONE: Values = Values {
    fit: None,
    turn: None,
    opacity: 1.0,
    crop: None,
};

/// `item` に値を載せた項。
fn with(mut item: PlanItem, v: Values) -> PlanItem {
    match &mut item {
        PlanItem::Image {
            fit,
            transform,
            opacity,
            ..
        } => (*fit, transform.turn, *opacity) = (v.fit, v.turn, v.opacity),
        PlanItem::GroupBegin {
            fit,
            transform,
            opacity,
            crop,
            ..
        } => (*fit, transform.turn, *opacity, *crop) = (v.fit, v.turn, v.opacity, v.crop),
        _ => panic!("値を持たない項"),
    }
    item
}

/// 節 1 つの部品（親は `Bed::order` の添字・根は `None`）。
#[derive(Debug, PartialEq)]
struct Node {
    parent: Option<usize>,
    offset: (f32, f32),
    /// 切り抜きの節なら、その大きさ。
    clip: Option<(f32, f32)>,
    matrix: Option<[f32; 6]>,
    /// 描く中身の重ね方と補間。
    content: Option<(MixMode, D2D1_INTERPOLATION_MODE)>,
    group: Option<VisualGroup>,
}

const NODE: Node = Node {
    parent: None,
    offset: (0.0, 0.0),
    clip: None,
    matrix: None,
    content: None,
    group: None,
};
const IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn sheet(mix: Mix, opacity: f32, sampling: Option<D2D1_INTERPOLATION_MODE>) -> Option<VisualGroup> {
    Some(VisualGroup {
        mix: mix_mode_of(mix),
        opacity,
        sampling,
    })
}

fn drawn(mix: Mix, interpolation: D2D1_INTERPOLATION_MODE) -> Option<(MixMode, i32)> {
    Some((mix_mode_of(mix), interpolation))
}

impl Bed {
    fn nodes_of(&mut self, items: Vec<PlanItem>) -> Vec<Node> {
        self.sync(items);
        let order = self.order();
        let node = |&e: &Entity| {
            let r = self.world.entity(e);
            let parent = self.parent(e);
            Node {
                parent: order.iter().position(|&p| p == parent),
                offset: self.offset(e),
                clip: (r.get::<Visual>().expect("Visual").clip.is_some()).then(|| self.size(e)),
                matrix: r.get::<VisualTransform>().map(|t| {
                    let m: Matrix3x2 = t.to_affine();
                    [m.m11, m.m12, m.m21, m.m22, m.m31, m.m32]
                }),
                content: r
                    .get::<VisualDrawContent>()
                    .map(|c| (c.mix_mode, c.interpolation_mode)),
                group: r.get::<VisualGroup>().copied(),
            }
        };
        order.iter().map(node).collect()
    }

    fn written(&self) -> Vec<Entity> {
        self.order()
            .into_iter()
            .filter(|&e| {
                let turned = self.world.entity(e).get_ref::<VisualTransform>();
                self.touched(e) || turned.is_some_and(|t| t.is_changed())
            })
            .collect()
    }
}

fn picture(mix: Mix, v: Values) -> PlanItem {
    with(image(0, 10, 20, mix), v)
}

#[test]
fn an_opaque_picture_carries_its_matrix_and_the_leaf_that_fits_it() {
    let multiply = Mix::Blend(BlendMode::new(BlendKind::Multiply));
    let wide = [-3.0, 0.0, 0.0, 2.0, 12.0, 0.0];
    // 裏返して広げた後に回す: (x, y) → (12 - 3x, 2y) → (7 - 2y, 7 - 3x)。
    let both = [0.0, -3.0, -2.0, 0.0, 7.0, 7.0];
    for (fit, turn, matrix, draw, interpolation) in [
        (None, None, None, LeafDraw::Plain, LINEAR),
        (Some(WIDE), None, Some(wide), LeafDraw::Matrix, LINEAR),
        (
            None,
            Some(TURN),
            Some([0.0, 1.0, -1.0, 0.0, 7.0, -5.0]),
            LeafDraw::Matrix,
            LINEAR,
        ),
        (Some(WIDE), Some(TURN), Some(both), LeafDraw::Matrix, LINEAR),
        (
            Some(FLAT),
            None,
            Some([2.0, 0.0, 0.0, 1.0 / 3.0, 0.0, 0.0]),
            LeafDraw::MatrixAverage,
            AVERAGE,
        ),
    ] {
        let mut bed = Bed::new();
        let got = bed.nodes_of(vec![picture(multiply, Values { fit, turn, ..NONE })]);
        let want = Node {
            offset: (10.0, 20.0),
            matrix,
            content: drawn(multiply, interpolation),
            ..NODE
        };
        assert_eq!(got, [want]);
        let leaf = bed
            .gpu
            .toned_leaf(ElementId(0), draw, &LeafTone::AsIs.into());
        let leaf = leaf.expect("葉").clone();
        assert_eq!(bed.leaf(bed.order()[0]), leaf, "{draw:?}");
    }
}

#[test]
fn a_translucent_picture_becomes_a_sheet_of_the_plain_leaf() {
    for mix in [Mix::SOURCE_OVER, REDUCE] {
        for opacity in [0.0, 0.25] {
            for (fit, matrix, sampling) in [
                (None, None, None),
                (
                    Some(WIDE),
                    Some([-3.0, 0.0, 0.0, 2.0, 12.0, 0.0]),
                    Some(LINEAR),
                ),
                (
                    Some(FLAT),
                    Some([2.0, 0.0, 0.0, 1.0 / 3.0, 0.0, 0.0]),
                    Some(AVERAGE),
                ),
            ] {
                let mut bed = Bed::new();
                let values = Values {
                    fit,
                    opacity,
                    ..NONE
                };
                let got = bed.nodes_of(vec![picture(mix, values)]);
                let want = Node {
                    offset: (10.0, 20.0),
                    matrix,
                    content: drawn(Mix::SOURCE_OVER, LINEAR),
                    group: sheet(mix, opacity, sampling),
                    ..NODE
                };
                assert_eq!(got, [want]);
                let plain = bed.gpu.leaf(ElementId(0)).expect("葉").clone();
                assert_eq!(bed.leaf(bed.order()[0]), plain);
            }
        }
    }
}

/// 範囲を持つ絵では、行列は範囲の切り抜きの節に付き、切り抜きは行列の手前の大きさを持つ。
#[test]
fn a_replacing_picture_turns_its_range_together() {
    let mut item = with(
        copy_image(0, 10, 20, WIDE.to),
        Values {
            fit: Some(WIDE),
            turn: Some(TURN),
            opacity: 0.5,
            ..NONE
        },
    );
    let clip = Node {
        offset: (10.0, 20.0),
        clip: Some((4.0, 3.0)),
        matrix: Some([0.0, -3.0, -2.0, 0.0, 7.0, 7.0]),
        ..NODE
    };
    let picture = Node {
        parent: Some(0),
        content: drawn(Mix::SOURCE_OVER, LINEAR),
        group: sheet(COPY, 0.5, Some(LINEAR)),
        ..NODE
    };
    let mut bed = Bed::new();
    assert_eq!(bed.nodes_of(vec![item.clone()]), [clip, picture]);

    let PlanItem::Image { opacity, .. } = &mut item else {
        unreachable!()
    };
    *opacity = 1.0;
    let got = bed.nodes_of(vec![item]);
    assert_eq!(got[1].content, drawn(COPY, LINEAR));
    assert_eq!(got[1].group, None);
}

#[test]
fn a_group_carries_opacity_matrix_and_sampling() {
    for (fit, turn, matrix, sampling) in [
        (None, None, None, None),
        (
            Some(WIDE),
            Some(TURN),
            Some([0.0, -3.0, -2.0, 0.0, 7.0, 7.0]),
            Some(LINEAR),
        ),
        (
            Some(FLAT),
            None,
            Some([2.0, 0.0, 0.0, 1.0 / 3.0, 0.0, 0.0]),
            Some(AVERAGE),
        ),
    ] {
        let values = Values {
            fit,
            turn,
            opacity: 0.75,
            crop: None,
        };
        let begin = with(group(10, 20, REDUCE, None), values);
        let inner = image(1, 6, 7, Mix::SOURCE_OVER);
        let got = Bed::new().nodes_of(vec![begin, inner, PlanItem::GroupEnd]);
        let outer = Node {
            offset: (10.0, 20.0),
            matrix,
            group: sheet(REDUCE, 0.75, sampling),
            ..NODE
        };
        let inner = Node {
            parent: Some(0),
            offset: (6.0, 7.0),
            content: drawn(Mix::SOURCE_OVER, LINEAR),
            ..NODE
        };
        assert_eq!(got, [outer, inner]);
    }
}

/// 切り抜きの節の左上から数えても、中の項の場所はまとめの座標のままになる。
#[test]
fn a_cropped_group_clips_inside_and_keeps_the_places_of_its_items() {
    let values = Values {
        fit: Some(WIDE),
        crop: Some(CROP),
        ..NONE
    };
    let got = Bed::new().nodes_of(vec![
        with(group(10, 20, REDUCE, None), values),
        image(0, -2, 3, Mix::SOURCE_OVER),
        fill(6, 7, 8, 9),
        group(4, 5, REDUCE, None),
        image(1, 1, 1, Mix::SOURCE_OVER),
        PlanItem::GroupEnd,
        PlanItem::GroupEnd,
        image(1, 30, 31, Mix::SOURCE_OVER),
    ]);
    let at = |parent, offset| Node {
        parent,
        offset,
        ..NODE
    };
    let content = drawn(Mix::SOURCE_OVER, LINEAR);
    let want = [
        Node {
            matrix: Some([-3.0, 0.0, 0.0, 2.0, 12.0, 0.0]),
            group: sheet(REDUCE, 1.0, Some(LINEAR)),
            ..at(None, (10.0, 20.0))
        },
        Node {
            clip: Some((4.5, 2.5)),
            matrix: Some(IDENTITY),
            ..at(Some(0), (-1.5, 0.25))
        },
        Node {
            content,
            ..at(Some(1), (-0.5, 2.75))
        },
        Node {
            content,
            ..at(Some(1), (7.5, 6.75))
        },
        Node {
            group: sheet(REDUCE, 1.0, None),
            ..at(Some(1), (5.5, 4.75))
        },
        Node {
            content,
            ..at(Some(4), (1.0, 1.0))
        },
        Node {
            content,
            ..at(None, (30.0, 31.0))
        },
    ];
    assert_eq!(got, want);
}

/// `replace` の切り抜きは、丸めた範囲でなく切り抜きそのものの場所で、まとめの外から切る。
#[test]
fn a_cropped_replace_is_clipped_outside_by_the_exact_rectangle() {
    let mut begin = with(
        group(10, 20, COPY, Some((1, 1))),
        Values {
            fit: Some(WIDE),
            turn: Some(TURN),
            opacity: 0.5,
            crop: Some(CROP),
        },
    );
    let PlanItem::GroupBegin { range, .. } = &mut begin else {
        unreachable!()
    };
    *range = Some(IRect {
        x: 13,
        y: 20,
        w: 15,
        h: 6,
    });
    let got = Bed::new().nodes_of(vec![
        begin,
        image(0, -2, 3, Mix::SOURCE_OVER),
        PlanItem::GroupEnd,
    ]);
    // 切り抜きの節の左上 (-1.5, 0.25) から: (x, y) → (7 - 2(y + 0.25), 7 - 3(x - 1.5))。
    let want = [
        Node {
            offset: (10.0, 20.0),
            clip: Some((4.5, 2.5)),
            matrix: Some([0.0, -3.0, -2.0, 0.0, 6.5, 11.5]),
            ..NODE
        },
        Node {
            parent: Some(0),
            offset: (1.5, -0.25),
            group: sheet(COPY, 0.5, Some(LINEAR)),
            ..NODE
        },
        Node {
            parent: Some(1),
            offset: (-2.0, 3.0),
            content: drawn(Mix::SOURCE_OVER, LINEAR),
            ..NODE
        },
    ];
    assert_eq!(got, want);
}

/// 全部の値を持つ項の列（`k` で全部の値が替わり、形は同じ）。
fn valued_items(k: u8) -> Vec<PlanItem> {
    let step = f32::from(k);
    let turn = Some(Affine {
        dx: 7.0 + step,
        ..TURN
    });
    let v = Values {
        fit: Some(Fit {
            to: (12, 6 + u32::from(k)),
            ..WIDE
        }),
        turn,
        opacity: 0.5 + step / 8.0,
        crop: None,
    };
    let cropped = Values {
        crop: Some(Crop {
            left: -1.5 - step,
            ..CROP
        }),
        ..v
    };
    vec![
        picture(REDUCE, Values { opacity: 1.0, ..v }),
        picture(REDUCE, v),
        with(copy_image(0, 10, 20, (12, 6 + u32::from(k))), v),
        with(group(10, 20, REDUCE, None), cropped),
        image(0, 1, 2, Mix::SOURCE_OVER),
        group(3, 4, REDUCE, None),
        image(1, 5, 6, Mix::SOURCE_OVER),
        PlanItem::GroupEnd,
        PlanItem::GroupEnd,
        with(group(10, 20, COPY, Some((12, 6))), cropped),
        image(0, 1, 2, Mix::SOURCE_OVER),
        PlanItem::GroupEnd,
    ]
}

#[test]
fn changing_only_values_rewrites_the_same_nodes_in_place() {
    let mut bed = Bed::new();
    bed.sync(valued_items(0));
    let before = bed.order();
    assert_eq!(before.len(), 12);
    bed.world.clear_trackers();
    bed.sync(valued_items(0));
    assert_eq!(bed.written(), Vec::<Entity>::new(), "同じ値では書かない");

    bed.sync(valued_items(1));
    assert_eq!(bed.order(), before, "実体は作り直さない");
    // 切り抜きの左上が動くと、すぐ下の項だけがそこから数え直される。
    let kept = [before[8], before[11]];
    let want: Vec<_> = before
        .iter()
        .copied()
        .filter(|e| !kept.contains(e))
        .collect();
    assert_eq!(bed.written(), want);
    let got = bed.nodes_of(valued_items(1));
    assert_eq!(
        got,
        Bed::new().nodes_of(valued_items(1)),
        "初めから写した節と同じ"
    );
}

/// 値を 1 つだけ付けた・外した項は、形が違えば作り直され、どちらも初めから写した節と同じになる。
#[test]
fn a_value_coming_and_going_leaves_no_trace() {
    let full = Values {
        fit: Some(WIDE),
        turn: Some(TURN),
        opacity: 0.5,
        crop: Some(CROP),
    };
    let one = [
        Values {
            fit: Some(WIDE),
            ..NONE
        },
        Values {
            turn: Some(TURN),
            ..NONE
        },
        Values {
            opacity: 0.5,
            ..NONE
        },
        Values {
            crop: Some(CROP),
            ..NONE
        },
        full,
    ];
    let bases: [fn() -> PlanItem; 4] = [
        || image(0, 10, 20, REDUCE),
        || copy_image(0, 10, 20, (4, 3)),
        || group(10, 20, REDUCE, None),
        || group(10, 20, COPY, Some((4, 3))),
    ];
    for base in bases {
        for v in one {
            let items = |v| {
                let mut items = vec![with(base(), v)];
                if matches!(items[0], PlanItem::GroupBegin { .. }) {
                    items.extend([image(0, 1, 2, REDUCE), PlanItem::GroupEnd]);
                }
                items.push(image(1, 0, 0, Mix::SOURCE_OVER));
                items
            };
            let mut bed = Bed::new();
            bed.sync(items(NONE));
            for v in [v, NONE] {
                let got = bed.nodes_of(items(v));
                assert_eq!(got, Bed::new().nodes_of(items(v)));
            }
        }
    }
}

/// 中の項が無くなった・戻った・外形が替わったまとめも、初めから写した節と同じになる。
#[test]
fn a_group_that_empties_and_refills_leaves_no_trace() {
    let full = vec![
        group(10, 20, REDUCE, None),
        image(0, 1, 2, Mix::SOURCE_OVER),
        PlanItem::GroupEnd,
    ];
    let empty = vec![full[0].clone(), PlanItem::GroupEnd];
    let mut bed = Bed::new();
    for items in [&full, &empty, &full] {
        let got = bed.nodes_of(items.clone());
        assert_eq!(got, Bed::new().nodes_of(items.clone()));
        assert_eq!(got[0].content.is_some(), items.len() == 2);
    }

    let mut wider = plan(empty.clone());
    wider.extent = Extent { w: 90, h: 70 };
    bed.sync(empty);
    bed.nodes
        .sync(&mut bed.world, &mut bed.gpu, &wider, &LeafTone::AsIs.into())
        .expect("写し");
    let content = bed.world.get::<VisualDrawContent>(bed.order()[0]);
    let area = content.expect("範囲だけの中身").local_aabb;
    assert_eq!(area, Aabb::new(0.0, 0.0, 90.0, 70.0));
}

/// 中の項の無いまとめの範囲は、`replace` の範囲・大きさの直しの元の大きさ・面の外形の順に決まる。
#[test]
fn an_empty_group_covers_the_area_it_stands_for() {
    let fitted = Values {
        fit: Some(FLAT),
        ..NONE
    };
    for (begin, (w, h)) in [
        (group(-20, 0, COPY, Some((100, 90))), (100.0, 90.0)),
        (with(group(1, 2, REDUCE, None), fitted), (4.0, 3.0)),
        (group(1, 2, REDUCE, None), (32.0, 32.0)),
    ] {
        let mut bed = Bed::new();
        bed.sync(vec![begin.clone(), PlanItem::GroupEnd]);
        let node = bed.nodes.slots[0].node.expect("まとめの節");
        let content = bed.world.get::<VisualDrawContent>(node);
        let area = content.expect("範囲だけの中身").local_aabb;
        assert_eq!(area, Aabb::new(0.0, 0.0, w, h), "{begin:?}");
    }
}

/// 普通に重ねる空のまとめは、無くても画素が同じなので、層を足す中身を持たない。
#[test]
fn an_empty_group_drawn_over_adds_no_content() {
    let got = Bed::new().nodes_of(vec![
        fill(0, 0, 8, 9),
        group(1, 2, Mix::SOURCE_OVER, None),
        PlanItem::GroupEnd,
    ]);
    let contents: Vec<_> = got.iter().map(|n| n.content.is_some()).collect();
    assert_eq!(contents, [true, false]);
}

/// 消すまとめは、空のまとめだけを中に持つときも、自分が範囲だけの中身を持つ。
#[test]
fn an_erasing_group_of_empty_groups_carries_the_content_itself() {
    let got = Bed::new().nodes_of(vec![
        fill(0, 0, 8, 9),
        group(1, 2, REDUCE, None),
        group(0, 0, Mix::SOURCE_OVER, None),
        PlanItem::GroupEnd,
        PlanItem::GroupEnd,
    ]);
    let contents: Vec<_> = got.iter().map(|n| n.content.is_some()).collect();
    assert_eq!(contents, [true, true, false]);
}

/// 描く項を持つか・閉じた後か・空のまとめだけかを、段の深さに関わらず見分ける。
#[test]
fn hollow_groups_look_through_empty_groups_only() {
    let over = || group(0, 0, Mix::SOURCE_OVER, None);
    let erase = || group(0, 0, REDUCE, None);
    let picture = || image(0, 0, 0, Mix::SOURCE_OVER);
    let end = PlanItem::GroupEnd;
    let hollow = |items: Vec<PlanItem>| -> Vec<usize> {
        let mut found: Vec<_> = hollow_groups(&plan(items)).collect();
        found.reverse();
        found
    };
    for (items, want) in [
        (vec![erase(), end.clone(), picture()], vec![0]),
        (vec![over(), erase(), end.clone(), end.clone()], vec![1]),
        (
            vec![erase(), over(), picture(), end.clone(), end.clone()],
            vec![],
        ),
        (
            vec![erase(), fill(0, 0, 1, 1), erase(), end.clone(), end.clone()],
            vec![2],
        ),
        (
            vec![erase(), erase(), end.clone(), picture(), end.clone()],
            vec![1],
        ),
    ] {
        assert_eq!(hollow(items.clone()), want, "{items:?}");
    }

    let deep = 100_000;
    let mut items = vec![erase(); deep];
    items.extend(vec![end; deep]);
    assert_eq!(hollow(items), (0..deep).collect::<Vec<_>>());
}

/// 値の無い計画では、行列・補間・不透明度のどの部品も増えない。
#[test]
fn a_plan_without_values_adds_no_part() {
    let got = Bed::new().nodes_of(mixed_items());
    assert_eq!(got.len(), 9);
    for node in got {
        assert_eq!(node.matrix, node.clip.map(|_| IDENTITY));
        if let Some(group) = node.group {
            assert_eq!(group, VisualGroup::new(group.mix));
            assert_eq!(node.content, None);
        }
    }
}

/// 用意の段が済んでいれば、写す段は葉を 1 つも記録しない。
#[test]
fn every_leaf_of_a_valued_plan_is_prepared_before_the_nodes() {
    let mut items = valued_items(0);
    items.extend([group(0, 0, REDUCE, None), PlanItem::GroupEnd]);
    let mut bed = Bed::new();
    let prepared = bed
        .gpu
        .prepare(&plan(items.clone()), &LeafTone::AsIs.into(), None);
    prepared.expect("用意");
    let _armed = crate::display::arm_display_fault(crate::display::DisplayFault::EndDraw);
    bed.sync(items);
}
