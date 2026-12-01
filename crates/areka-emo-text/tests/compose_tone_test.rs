//! 文字の区画・箱・矢印の描画面が、文字を焼いた合成の色空間と同じ色空間を持つことを WARP で確かめる。
//!
//! 本番の装着の道（`EmoPresenter` の表示 → `text_slot_view` → `register_actor_view`／`sync_boxes` →
//! `present_frame`）で窓を組み、窓の下の描画面の色空間と、入れ物の読み戻しの画素を見る。色は中間の段
//! （黒と白は sRGB と線形で同じ値になり、色空間の食い違いを映さない）。

#[path = "support/mod.rs"]
mod support;

use std::collections::BTreeMap;
use std::sync::Arc;

use areka_emo_compose::{AssetColorSpace, ComposeMode, EmoWorld, fold_boxes};
use areka_emo_present::balloon_marker::{MarkerImage, MarkerPair};
use areka_emo_present::{EmoPresenter, TargetId};
use areka_emo_text::actor::{
    ResolvedBalloonText, SurfaceKeyResolver, SurfaceRef, TextLayerRuntime, TextSlotBinding,
};
use areka_emo_text::place::{PlaceKey, TextPlace};
use areka_emo_text::state::{SurfaceKeyOutcome, TextLayerConfig};
use areka_parsers::balloon::{BalloonModel, parse_str};
use areka_parsers::shell::{parse, parse_boxes};
use areka_sakura::contract::{ActorKey, CueCommand};
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::Children;
use bevy_ecs::name::Name;
use bevy_ecs::prelude::World;
use dola::time::testing::ms;
use support::{
    build_target_assets, cue, make_world_with_warp, present_at, read_container, render_frame,
    show_surface,
};
use wintf::ecs::color::{ComposeMode as RootMode, linear_to_srgb};
use wintf::ecs::{DPI, SurfaceGraphics, Window};

const IMAGE: (u32, u32) = (200, 120);
const TARGET: TargetId = TargetId(0);
/// 字の色 (140,128,116) の BGRA。
const TEXT: [u8; 4] = [116, 128, 140, 255];
/// 矢印と行の中の印の絵の色の BGRA（字の色と違う中間の段）。
const ARROW: [u8; 4] = [90, 60, 180, 255];
const INLINE: [u8; 4] = [50, 170, 100, 255];

const SHELL: &str = "\
balloon.a
{
size,120,60
font.color.r,140
font.color.g,128
font.color.b,116
font.height,20
}
surface1000
{
element0,overlay,p.png,0,0
element1,balloon,a,10,20
}
";

const MODES: [(ComposeMode, RootMode); 2] = [
    (ComposeMode::U8, RootMode::U8),
    (ComposeMode::F16, RootMode::F16),
];

fn model() -> BalloonModel {
    parse_str(
        "font.color.r,140\nfont.color.g,128\nfont.color.b,116\nfont.height,20\n",
        None,
    )
}

fn image(color: [u8; 4], asset: AssetColorSpace) -> Arc<MarkerImage> {
    Arc::new(MarkerImage {
        asset,
        width: 10,
        height: 8,
        bgra: color.repeat(80),
    })
}

struct Scene {
    world: World,
    window: Entity,
    presenter: EmoPresenter,
    rt: TextLayerRuntime,
}

fn scene(mode: ComposeMode) -> Scene {
    scene_with(mode, ARROW, INLINE, AssetColorSpace::Srgb)
}

fn scene_with(mode: ComposeMode, arrow: [u8; 4], inline: [u8; 4], asset: AssetColorSpace) -> Scene {
    let mut world = make_world_with_warp();
    let window = world.spawn((DPI::from_dpi(96, 96), Window::default())).id();
    let (mut emo, atlas) = build_target_assets(IMAGE.0, IMAGE.1, 40);
    emo.set_compose_mode(mode);
    let mut presenter = EmoPresenter::new();
    presenter.attach_target(TARGET, window, emo, atlas, 96);
    show_surface(&mut presenter, &mut world, TARGET);
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let arrows = MarkerPair {
        up: Some(image(arrow, asset)),
        down: Some(image(arrow, asset)),
    };
    rt.set_balloon_markers(ActorKey::from("0"), arrows);
    rt.set_inline_marker(ActorKey::from("0"), Some(image(inline, asset)));
    Scene {
        world,
        window,
        presenter,
        rt,
    }
}

impl Scene {
    fn say(&mut self, command: CueCommand) {
        self.rt.apply_cue(&cue("0", ms(0), command, ms(0)));
    }

    /// 矢印が出るまであふれさせる台本。
    fn overflow(&mut self, line: &CueCommand) {
        for i in 0..10 {
            if i > 0 {
                self.say(CueCommand::NewLine { ratio: 1.0 });
            }
            self.say(line.clone());
            self.say(CueCommand::Text("■".into()));
        }
    }

    fn frame(&mut self) {
        // 矢印は押し出された行の有無が変わった次の提示で出る。
        for t in [60_000, 60_050] {
            present_at(&mut self.rt, &mut self.world, ms(t)).expect("提示");
            render_frame(&mut self.world);
        }
    }

    fn balloon(&mut self, line: &CueCommand) -> PlaceKey {
        let view = self.presenter.text_slot_view(TARGET).expect("view");
        let actor = ActorKey::from("0");
        self.rt.register_actor_view(actor.clone(), &view, &model());
        self.overflow(line);
        self.frame();
        PlaceKey::balloon(&actor)
    }

    fn shell_box(&mut self, line: &CueCommand) -> PlaceKey {
        let (layout, report) = fold_boxes(
            &parse_boxes(SHELL),
            &BTreeMap::new(),
            &EmoWorld::build(&parse(SHELL)),
        );
        assert_eq!(report.issues, vec![], "文面は誤りを持たない");
        let place = PlaceKey {
            actor: ActorKey::from("0"),
            place: TextPlace::Box(layout.placements(1000)[0].name.clone()),
        };
        let resolver: SurfaceKeyResolver = Box::new(|_, surface| match surface {
            SurfaceRef::Key(key) => key
                .parse()
                .map_or(SurfaceKeyOutcome::Unresolved, SurfaceKeyOutcome::Show),
            SurfaceRef::Id(id) => SurfaceKeyOutcome::Show(id),
        });
        self.rt
            .set_box_layout(&mut self.world, layout, resolver, vec![]);
        self.say(CueCommand::Emote { key: "1000".into() });
        self.say(CueCommand::BalloonSurface { key: "a".into() });
        self.overflow(line);
        let view = self.presenter.text_slot_view(TARGET).expect("view");
        let shells = [(ActorKey::from("0"), Some((view, 1000)))];
        self.rt.sync_boxes(&mut self.world, &shells);
        self.frame();
        place
    }

    /// 窓の下の描画面は 3 つ以上（絵・文字・矢印）あり、どれも `mode`。
    fn assert_every_surface(&self, mode: RootMode, what: &str) {
        let mut stack = vec![self.window];
        let mut modes = Vec::new();
        while let Some(e) = stack.pop() {
            if let Some(children) = self.world.get::<Children>(e) {
                stack.extend(children.iter());
            }
            if e != self.window
                && let Some(surface) = self.world.get::<SurfaceGraphics>(e)
                && surface.is_valid()
            {
                let name = self.world.get::<Name>(e).map(Name::to_string);
                modes.push((name, surface.tone().mode));
            }
        }
        assert!(modes.len() >= 3, "{what}: 描画面が足りない {modes:?}");
        assert!(
            modes.iter().all(|(_, m)| *m == mode),
            "{what}: {mode:?} でない描画面がある {modes:?}"
        );
    }

    /// 持ち主の不透明な画素がどれも `wants` のどれかの色（±1）で、どの色も 20 画素以上出ている。
    fn assert_colors(&self, owner: Entity, wants: &[[u8; 4]], what: &str) {
        let mut got: BTreeMap<[u8; 4], usize> = BTreeMap::new();
        for p in read_container(&self.world, owner).as_chunks::<4>().0 {
            if p[3] == 255 {
                *got.entry(*p).or_default() += 1;
            }
        }
        let near = |p: &[u8; 4], w: &[u8; 4]| p.iter().zip(w).all(|(a, b)| a.abs_diff(*b) <= 1);
        for want in wants {
            assert!(
                got.iter().any(|(p, n)| near(p, want) && *n >= 20),
                "{what}: {want:?} が出ない {got:?}"
            );
        }
        let stray: Vec<_> = got
            .keys()
            .filter(|p| !wants.iter().any(|w| near(p, w)))
            .collect();
        assert!(stray.is_empty(), "{what}: 外れた色 {stray:?}");
    }

    fn text_owner(&self, place: &PlaceKey) -> Entity {
        self.rt.surface_at(place).expect("文字の面").owner()
    }

    fn arrow_owner(&self) -> Entity {
        let children = self.world.get::<Children>(self.window).expect("窓の子");
        let is_marker = |e: &Entity| {
            self.world
                .get::<Name>(*e)
                .is_some_and(|n| n.as_str() == "emo-text-marker-surface")
        };
        *children.iter().find(|e| is_marker(e)).expect("印の面")
    }

    fn assert_text_and_arrow(&self, place: &PlaceKey, what: &str) {
        self.assert_colors(self.text_owner(place), &[TEXT], &format!("{what}の文字"));
        self.assert_colors(self.arrow_owner(), &[ARROW], &format!("{what}の矢印"));
    }
}

fn plain() -> CueCommand {
    CueCommand::Text("■".into())
}

#[test]
fn every_surface_under_a_balloon_window_has_the_ghost_mode() {
    for (mode, root) in MODES {
        let mut s = scene(mode);
        s.balloon(&plain());
        s.assert_every_surface(root, "バルーン");
    }
}

#[test]
fn every_surface_under_a_shell_window_with_a_box_has_the_ghost_mode() {
    for (mode, root) in MODES {
        let mut s = scene(mode);
        s.shell_box(&plain());
        s.assert_every_surface(root, "箱");
    }
}

#[test]
fn balloon_text_and_arrow_read_back_their_authored_color_in_both_modes() {
    for (mode, _) in MODES {
        let mut s = scene(mode);
        let place = s.balloon(&plain());
        s.assert_text_and_arrow(&place, &format!("{mode:?} バルーン"));
    }
}

#[test]
fn box_text_and_arrow_read_back_their_authored_color_in_both_modes() {
    for (mode, _) in MODES {
        let mut s = scene(mode);
        let place = s.shell_box(&plain());
        s.assert_text_and_arrow(&place, &format!("{mode:?} 箱"));
    }
}

#[test]
fn rebinding_the_same_slot_in_another_mode_rebuilds_text_and_arrow_in_that_mode() {
    let mut s = scene(ComposeMode::F16);
    let place = s.balloon(&plain());
    let view = s.presenter.text_slot_view(TARGET).expect("view");
    let resolved = ResolvedBalloonText::resolve(&model(), IMAGE);
    for mode in [RootMode::U8, RootMode::F16] {
        let binding = TextSlotBinding {
            compose: mode,
            ..TextSlotBinding::from_view(&view)
        };
        s.rt.register_actor(ActorKey::from("0"), binding, resolved.clone());
        s.frame();
        let surface = s.world.get::<SurfaceGraphics>(s.text_owner(&place));
        assert_eq!(surface.expect("描画面").tone().mode, mode);
        s.assert_text_and_arrow(&place, &format!("{mode:?} へ替えた後"));
    }
}

#[test]
fn inline_marker_image_reads_back_its_authored_color_in_both_modes() {
    for (mode, _) in MODES {
        let mut s = scene(mode);
        let marker = CueCommand::command_carrier("*", vec![]);
        let place = s.balloon(&marker);
        let what = format!("{mode:?} 行の中の印");
        s.assert_colors(s.text_owner(&place), &[TEXT, INLINE], &what);
    }
}

/// α 掛けの線形の画素に sRGB のガンマをかけた α 掛けの画素。
fn regamma([b, g, r, a]: [u8; 4]) -> [u8; 4] {
    let alpha = f32::from(a) / 255.0;
    let step = |v: u8| (linear_to_srgb(f32::from(v) / 255.0 / alpha) * alpha * 255.0).round() as u8;
    [step(b), step(g), step(r), a]
}

fn assert_arrow_pixels(s: &Scene, want: [u8; 4], what: &str) {
    let bytes = read_container(&s.world, s.arrow_owner());
    let inked: Vec<_> = (bytes.as_chunks::<4>().0.iter())
        .filter(|p| p[3] != 0)
        .collect();
    assert!(inked.len() >= 80, "{what}: 矢印が出ない");
    let far: Vec<_> = inked
        .iter()
        .filter(|p| p.iter().zip(&want).any(|(a, b)| a.abs_diff(*b) > 1))
        .collect();
    assert!(far.is_empty(), "{what}: {want:?} から外れた画素 {far:?}");
}

/// 素材の色空間と合成の色空間の 4 つの組で、矢印（不透明と α 128）と行の中の印が LeafTone の答えになる。
/// srgb・u8 はバイトで同じ。
#[test]
fn marker_images_follow_their_asset_space_in_every_pair() {
    const HALF: [u8; 4] = [40, 60, 90, 128];
    for (mode, _) in MODES {
        for asset in [AssetColorSpace::Srgb, AssetColorSpace::Linear] {
            let want = |c| match asset {
                AssetColorSpace::Srgb => c,
                AssetColorSpace::Linear => regamma(c),
            };
            for arrow in [ARROW, HALF] {
                let what = format!("{asset:?} {mode:?} {arrow:?}");
                let mut s = scene_with(mode, arrow, INLINE, asset);
                let marker = CueCommand::command_carrier("*", vec![]);
                let place = s.balloon(&marker);
                assert_arrow_pixels(&s, want(arrow), &what);
                s.assert_colors(s.text_owner(&place), &[TEXT, want(INLINE)], &what);
                if (asset, mode) == (AssetColorSpace::Srgb, ComposeMode::U8) {
                    let bytes = read_container(&s.world, s.arrow_owner());
                    let inked = (bytes.as_chunks::<4>().0.iter()).filter(|p| p[3] != 0);
                    assert!(inked.copied().all(|p| p == arrow), "{what}: バイトで同じ");
                }
                let mut s = scene_with(mode, arrow, INLINE, asset);
                s.shell_box(&plain());
                assert_arrow_pixels(&s, want(arrow), &format!("箱 {what}"));
            }
        }
    }
}

/// 色つきの字形（単色の字と混ざる行）の不透明な画素は、`F16` でも `U8` と 1 段以内。
#[test]
fn opaque_color_glyph_pixels_are_the_same_in_both_modes() {
    let [u8_px, f16_px] = MODES.map(|(mode, _)| {
        let mut s = scene(mode);
        let place = s.balloon(&CueCommand::Text("😀あ🍎".into()));
        let bytes = read_container(&s.world, s.text_owner(&place));
        bytes.as_chunks::<4>().0.to_vec()
    });
    let opaque = |p: &[u8; 4]| p[3] == 255;
    let colored = u8_px.iter().filter(|p| opaque(p) && **p != TEXT).count();
    assert!(colored > 200, "色つきの画素が在る: {colored}");
    for (u, f) in u8_px.iter().zip(&f16_px) {
        let near = u.iter().zip(f).all(|(a, b)| a.abs_diff(*b) <= 1);
        assert!(near || !opaque(u) || !opaque(f), "U8 {u:?} F16 {f:?}");
    }
}
