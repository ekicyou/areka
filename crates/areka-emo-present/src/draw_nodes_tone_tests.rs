use super::*;

use areka_emo_atlas::ElementId;
use areka_emo_compose::plan::Extent;
use areka_emo_compose::{AssetColorSpace, ComposeMode};
use windows_numerics::Matrix3x2;
use wintf::ecs::render_tree_offscreen;

use crate::bindings::ID2D1Device;
use crate::gpu_atlas::LeafTone;
use crate::gpu_atlas::tests::{
    assert_within_one, gamma_step, list_raw, map_rgb, two_picture_atlas, warp,
};

/// 絵 1（頁の (3,1) 3×3 を原寸 5×5 の (2,0) へ）を (0,0) に、黒の塗りを (10,0) の 2×2 に。
fn plan() -> DrawPlan {
    DrawPlan {
        surface_id: 0,
        base_surface: 0,
        extent: Extent { w: 16, h: 8 },
        origins: Vec::new(),
        item_origins: Vec::new(),
        items: vec![
            PlanItem::Image {
                fit: None,
                opacity: 1.0,
                element: ElementId(1),
                transform: Transform::translate(0, 0),
                mix: Mix::SOURCE_OVER,
                range: None,
            },
            PlanItem::Fill {
                rect: IRect {
                    x: 10,
                    y: 0,
                    w: 2,
                    h: 2,
                },
            },
        ],
    }
}

struct Bed {
    world: World,
    root: Entity,
    gpu: GpuAtlas,
    nodes: DrawNodes,
}

impl Bed {
    fn new(mode: wintf::ecs::color::ComposeMode) -> Self {
        let mut world = World::new();
        let root = world
            .spawn((Visual::default(), place(0, 0, 16, 8), mode))
            .id();
        Self {
            world,
            root,
            gpu: GpuAtlas::new(&warp(), &two_picture_atlas()).expect("GpuAtlas"),
            nodes: DrawNodes::new(root),
        }
    }

    fn sync(&mut self, tone: LeafTone) -> usize {
        self.nodes
            .sync(&mut self.world, &mut self.gpu, &plan(), &tone.into())
            .expect("写し")
    }

    fn lists(&self) -> Vec<*mut std::ffi::c_void> {
        self.nodes
            .entities()
            .into_iter()
            .filter_map(|e| self.world.get::<VisualDrawContent>(e))
            .map(|c| list_raw(&c.command_list))
            .collect()
    }

    fn expected(&mut self, tone: LeafTone) -> Vec<*mut std::ffi::c_void> {
        vec![
            list_raw(
                self.gpu
                    .toned_leaf(ElementId(1), LeafDraw::Plain, &tone.into())
                    .expect("葉"),
            ),
            list_raw(self.gpu.fill((2, 2)).expect("塗り")),
        ]
    }
}

#[test]
fn sync_swaps_kept_image_leaves_when_the_tone_changes_and_keeps_fills() {
    let mut bed = Bed::new(Default::default());
    bed.sync(LeafTone::Degamma);
    let degamma = bed.expected(LeafTone::Degamma);
    assert_eq!(bed.lists(), degamma);

    for tone in [LeafTone::AsIs, LeafTone::Regamma, LeafTone::Degamma] {
        assert_eq!(
            bed.sync(tone),
            0,
            "{tone:?}: 直し方だけ替われば節は作り直さない"
        );
        assert_eq!(
            bed.lists(),
            bed.expected(tone),
            "{tone:?}: 残した節の葉を差し替える"
        );
    }
    assert_eq!(bed.lists(), degamma, "控えた列を使い回す");
    assert_eq!(
        bed.lists()[1],
        bed.expected(LeafTone::AsIs)[1],
        "塗りは直し方を通さない"
    );
}

#[test]
fn each_pair_draws_the_page_into_its_container_on_warp() {
    use wintf::ecs::color::ComposeMode as Container;
    let cases = [
        (AssetColorSpace::Srgb, ComposeMode::U8, Container::U8),
        (AssetColorSpace::Srgb, ComposeMode::F16, Container::F16),
        (AssetColorSpace::Linear, ComposeMode::U8, Container::U8),
        (AssetColorSpace::Linear, ComposeMode::F16, Container::F16),
    ];
    for (asset, mode, container) in cases {
        let mut bed = Bed::new(container);
        bed.sync(LeafTone::of(asset, mode));
        let device = bed.gpu.device().clone();
        let bytes = render_tree_offscreen(
            device.as_interface::<ID2D1Device>(),
            &mut bed.world,
            bed.root,
            (16, 8),
            Matrix3x2::identity(),
        )
        .expect("画面の外へ描く")
        .bytes;
        let mut got = Vec::new();
        let mut page = Vec::new();
        for y in 0..3u32 {
            let i = ((y * 16 + 2) * 4) as usize;
            got.extend_from_slice(&bytes[i..i + 12]);
            for x in 0..3u32 {
                page.extend_from_slice(&[((3 + x) * 40) as u8, ((1 + y) * 60) as u8, 200, 255]);
            }
        }
        let what = format!("{asset:?} {mode:?}");
        match (asset, mode) {
            (AssetColorSpace::Srgb, ComposeMode::U8) => assert_eq!(got, page, "{what}"),
            (AssetColorSpace::Srgb, ComposeMode::F16) => {
                assert_within_one(&got, &page, &what);
                let undegammaed = map_rgb(&page, gamma_step);
                assert!(
                    undegammaed
                        .iter()
                        .zip(&page)
                        .any(|(a, b)| a.abs_diff(*b) > 1),
                    "場面がガンマの外し忘れを見分ける"
                );
            }
            (AssetColorSpace::Linear, _) => {
                assert_within_one(&got, &map_rgb(&page, gamma_step), &what)
            }
        }
    }
}
