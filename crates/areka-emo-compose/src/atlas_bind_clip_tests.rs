use std::path::Path;

use areka_emo_atlas::{AtlasTable, DecodedImage, ElementId, MemoryDecoder, SetId};
use areka_parsers::shell::{ElementClip, parse};

use crate::bind::BindSet;
use crate::draw_plan::{IRect, PlanItem};
use crate::pattern::PatternState;
use crate::plan::Extent;
use crate::plan_test_support::{bake_surfaces, bound_world, opaque_wxh, plan_images, plan_of};
use crate::world::EmoWorld;

const CLIP: ElementClip = ElementClip {
    left: 100,
    top: 100,
    right: 300,
    bottom: 300,
};

struct Scene {
    world: EmoWorld,
    atlas: AtlasTable,
}

impl Scene {
    /// `big.png` は 400×400・`a.png` は 2×2（どちらも不透明）。
    fn new(text: &str) -> Scene {
        let shell = parse(text);
        let base = Path::new("shell/master");
        let mut dec = MemoryDecoder::new();
        for (rel, size) in [("big.png", 400), ("a.png", 2)] {
            let (width, height, stride, bgra, has_alpha) = opaque_wxh(size, size, 10, 20, 30);
            let image = DecodedImage {
                width,
                height,
                stride,
                bgra,
                has_alpha,
            };
            dec.insert_unmultiplied(base.join(rel), image.clone());
            dec.insert(base.join(rel), width, height, stride, image.bgra, has_alpha);
        }
        let baked = bake_surfaces(&shell.surfaces, base, &dec);
        assert!(baked.errors.is_empty(), "{:?}", baked.errors);
        let world = bound_world(&shell, &[], &baked.table);
        Scene {
            world,
            atlas: baked.table,
        }
    }

    fn id(&self, rel: &str) -> ElementId {
        self.atlas.resolve(SetId(0), rel).expect(rel)
    }

    fn view(&self, clip: ElementClip) -> ElementId {
        self.atlas
            .clipped(self.id("big.png"), clip)
            .expect("切り抜いた絵が焼いてある")
    }

    fn items(&self, surface: u32) -> Vec<PlanItem> {
        self.plan(surface).items
    }

    fn plan(&self, surface: u32) -> crate::draw_plan::DrawPlan {
        plan_of(
            &self.world,
            &self.atlas,
            surface,
            &BindSet::default(),
            &PatternState::default(),
        )
        .expect("計画を組める")
    }
}

#[test]
fn clipped_row_binds_the_clipped_view_at_the_shifted_position() {
    let s = Scene::new(
        "charset,UTF-8\nsurface0\n{\n\
         element0,overlay,big.png,0,0,--clipping,100,100,300,300\n\
         element1,overlay,big.png,10,20,--clipping,-50,-30,100,100\n\
         }\n",
    );
    let negative = ElementClip {
        left: -50,
        top: -30,
        right: 100,
        bottom: 100,
    };
    let images: Vec<(ElementId, (i64, i64))> = plan_images(&s.plan(0))
        .into_iter()
        .map(|(id, t)| (id, t.offset()))
        .collect();
    assert_eq!(
        images,
        [(s.view(CLIP), (0, 0)), (s.view(negative), (60, 50))]
    );
    assert!(s.atlas.is_clipped_view(s.view(CLIP)));
}

#[test]
fn outline_of_a_clipped_400_picture_is_the_clipped_size() {
    let s = Scene::new(
        "charset,UTF-8\nsurface0\n{\n\
         element0,overlay,big.png,0,0,--clipping,100,100,300,300\n\
         }\n",
    );
    assert_eq!(s.plan(0).extent, Extent { w: 200, h: 200 });
}

#[test]
fn non_overlapping_and_empty_rows_are_not_drawn_nor_counted_in_the_outline() {
    let s = Scene::new(
        "charset,UTF-8\nsurface0\n{\n\
         element0,overlay,a.png,0,0\n\
         element1,overlay,big.png,0,0,--clipping,500,500,600,600\n\
         element2,overlay,big.png,0,0,--clipping,300,300,100,100\n\
         }\n",
    );
    let plan = s.plan(0);
    assert_eq!(plan.extent, Extent { w: 2, h: 2 });
    let drawn: Vec<ElementId> = plan_images(&plan).into_iter().map(|(id, _)| id).collect();
    assert_eq!(drawn, [s.id("a.png")]);
}

#[test]
fn replace_range_is_the_position_and_the_intersection_size() {
    let s = Scene::new(
        "charset,UTF-8\nsurface0\n{\n\
         element0,overlay,a.png,0,0\n\
         element1,replace,big.png,10,20,--clipping,300,350,500,500\n\
         }\n",
    );
    let clip = ElementClip {
        left: 300,
        top: 350,
        right: 500,
        bottom: 500,
    };
    match &s.items(0)[1] {
        PlanItem::Image { element, range, .. } => {
            assert_eq!(*element, s.view(clip));
            assert_eq!(
                *range,
                Some(IRect {
                    x: 10,
                    y: 20,
                    w: 100,
                    h: 50
                })
            );
        }
        other => panic!("絵の項のはず: {other:?}"),
    }
}

#[test]
fn asis_row_draws_the_asis_clipped_view() {
    let s = Scene::new(
        "charset,UTF-8\nsurface0\n{\n\
         element0,asis,big.png,0,0,--clipping,100,100,300,300\n\
         }\n",
    );
    let asis_parent = s.atlas.resolve_asis(SetId(0), "big.png").expect("asis");
    let asis_view = s
        .atlas
        .clipped(asis_parent, CLIP)
        .expect("asis 用の切り抜いた絵");
    assert_ne!(asis_view, s.view(CLIP));
    let drawn: Vec<ElementId> = plan_images(&s.plan(0))
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    assert_eq!(drawn, [asis_view]);
}

#[test]
fn element_order_and_collisions_do_not_depend_on_the_rect() {
    let text = |opt: &str| {
        format!(
            "charset,UTF-8\nsurface0\n{{\n\
             collision0,0,0,50,50,Head\n\
             element0,overlay,a.png,0,0\n\
             element1,overlay,big.png,0,0{opt}\n\
             element2,overlay,a.png,1,1\n\
             }}\n"
        )
    };
    let plain = Scene::new(&text(""));
    let clipped = Scene::new(&text(",--clipping,100,100,300,300"));
    let order = |s: &Scene| -> Vec<ElementId> {
        plan_images(&s.plan(0))
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    };
    assert_eq!(
        order(&plain),
        [plain.id("a.png"), plain.id("big.png"), plain.id("a.png")]
    );
    assert_eq!(
        order(&clipped),
        [clipped.id("a.png"), clipped.view(CLIP), clipped.id("a.png")]
    );
    let collisions = |s: &Scene| s.world.surface(0).expect("面 0").collisions.clone();
    assert_eq!(collisions(&plain), collisions(&clipped));
    assert_eq!(collisions(&clipped).len(), 1);
}
