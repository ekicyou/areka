//! 窓の余白が変わったときの箱の面の切り直し（実 GPU）: 登録・送り・絵を保って面の大きさだけが変わる。

use std::sync::Arc;

use areka_emo_compose::BoxLayout;
use areka_emo_present::balloon_marker::{MarkerImage, MarkerPair};
use areka_sakura::contract::{ActorKey, CueCommand};
use bevy_ecs::change_detection::Tick;
use bevy_ecs::prelude::{DetectChanges, Entity, World};
use dola::TimePoint;
use dola::time::testing::{at_ms, ms};
use wintf::ecs::{AlphaMaskResource, Arrangement};

use super::boxes::capped_cut;
use super::test_support::{
    box_layout, box_name, capture_checked, com_world, cue, emote, fake_resolver, opaque_count,
    physical, read_container, render_frame, spawn_reserved_slot, text,
};
use super::{TextLayerRuntime, TextSlotBinding, present_frame};
use crate::place::{PlaceKey, TextPlace};
use crate::region::{ImagePx, ScaleContract};
use crate::scroll_marker::ScrollDir;
use crate::state::TextLayerConfig;

/// 面の上限で切ったことの記録の文（発行点と同じ）。
const CUT_MESSAGE: &str =
    "余白まで広げた箱の面が上限を越える——上限に収まる所で切り、残りは見えない";

/// 文字の層 1 つと、スコープごとの窓と差し込み口。
struct Boxes {
    world: World,
    rt: TextLayerRuntime,
    layout: BoxLayout,
    shells: Vec<(ActorKey, Option<(TextSlotBinding, u32)>)>,
    now: TimePoint,
}

impl Boxes {
    /// `source` のサーフェス 0 の箱 `names` へ、`actors` のそれぞれが 30 行ずつ書いて矢印まで出た所。
    fn new(source: &str, names: &[&str], actors: &[&str], scale: f32, shell: (u32, u32)) -> Boxes {
        let (mut world, window, slot) = com_world();
        let layout = box_layout(source);
        let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
        rt.set_box_layout(&mut world, layout.clone(), fake_resolver(), vec![]);
        let dot = Arc::new(MarkerImage {
            asset: Default::default(),
            width: 4,
            height: 4,
            bgra: vec![255; 64],
        });
        let pair = MarkerPair {
            up: Some(Arc::clone(&dot)),
            down: Some(dot),
        };
        let mut shells = Vec::new();
        let mut windows = vec![(window, slot)];
        for &actor in actors {
            let (window, slot) = windows
                .pop()
                .unwrap_or_else(|| spawn_reserved_slot(&mut world));
            let binding = TextSlotBinding::new(slot, window, scale, physical(shell, scale), shell);
            shells.push((ActorKey::from(actor), Some((binding, 0))));
            rt.set_balloon_markers(ActorKey::from(actor), pair.clone());
            rt.apply_cue(&emote(actor, "0"));
            for &name in names {
                let key = name.to_owned();
                rt.apply_cue(&cue(actor, ms(0), CueCommand::BalloonSurface { key }));
                for _ in 0..30 {
                    rt.apply_cue(&text(actor, "あ"));
                    rt.apply_cue(&cue(actor, ms(0), CueCommand::NewLine { ratio: 1.0 }));
                }
            }
        }
        let mut boxes = Boxes {
            world,
            rt,
            layout,
            shells,
            now: at_ms(1_000_000),
        };
        boxes.frame();
        boxes.frame();
        boxes
    }

    /// 3 つの箱の行があふれて矢印が出た後で、2 つを手動で 2 行戻した所。`out` は右と下へはみ出し
    /// （(150,60)・100×100）、`inner` は外形に収まり、`far` は外形の右の外に在る（x は 205 から）。
    fn three() -> Boxes {
        let mut boxes = Boxes::new(
            "balloon.out\n{\nsize,100,100\n}\nballoon.inner\n{\nsize,60,40\n}\n\
             balloon.far\n{\nsize,60,40\n}\n\
             surface0\n{\nelement1,balloon,out,150,60\nelement2,balloon,inner,10,10\nelement3,balloon,far,205,10\n}\n",
            &["out", "inner", "far"],
            &["0"],
            1.0,
            (200, 120),
        );
        for name in ["out", "inner"] {
            let place = boxes.place("0", name);
            boxes.rt.scroll_manual_at(&place, ScrollDir::Older, 2);
        }
        boxes.frame();
        boxes
    }

    /// 箱 `wide`（`size`・左上 `at`）だけのもの。
    fn wide(
        size: (u32, u32),
        at: (i32, i32),
        actors: &[&str],
        scale: f32,
        shell: (u32, u32),
    ) -> Boxes {
        let source = format!(
            "balloon.wide\n{{\nsize,{},{}\n}}\nsurface0\n{{\nelement1,balloon,wide,{},{}\n}}\n",
            size.0, size.1, at.0, at.1
        );
        Boxes::new(&source, &["wide"], actors, scale, shell)
    }

    fn place(&self, actor: &str, name: &str) -> PlaceKey {
        PlaceKey {
            actor: ActorKey::from(actor),
            place: TextPlace::Box(box_name(&self.layout, 0, name)),
        }
    }

    fn frame(&mut self) {
        self.rt.sync_box_bindings(&mut self.world, &self.shells);
        self.now = self.now + ms(100);
        present_frame(&mut self.rt, &mut self.world, self.now).expect("提示");
    }

    /// 面の上限で切ったことの記録の数。面を作らなかった記録（`error!`）は 1 件も出ないこと。
    fn reveal_warns(&mut self, right: u32, bottom: u32) -> usize {
        let ((), events) = capture_checked(|| self.reveal(right, bottom));
        events.iter().filter(|e| e.message() == CUT_MESSAGE).count()
    }

    /// 余白を替えて 1 フレーム回す。
    fn reveal(&mut self, right: u32, bottom: u32) {
        self.rt
            .box_revealed
            .insert(ActorKey::from("0"), (right, bottom));
        self.world.increment_change_tick();
        self.frame();
    }

    /// 文字の面と印の面の大きさ。
    fn sizes(&self, place: &PlaceKey) -> [(u32, u32); 2] {
        let render = &self.rt.surfaces[place];
        let markers = render.markers.as_ref().expect("矢印が出ている");
        [render.surface.size(), markers.size()]
    }

    /// 登録し直すか描き直すと変わる物: 面と印の entity・面の配置と当たりを書いた時刻。
    fn marks(&self, place: &PlaceKey) -> (Entity, Entity, Tick, Tick) {
        let render = &self.rt.surfaces[place];
        let owner = render.surface.owner();
        let entity = self.world.entity(owner);
        (
            owner,
            render.markers.as_ref().expect("矢印").owner(),
            entity.get_ref::<Arrangement>().unwrap().last_changed(),
            entity
                .get_ref::<AlphaMaskResource>()
                .unwrap()
                .last_changed(),
        )
    }

    /// 描いた後の、文字の面と印の面の不透明な画素の数。
    fn inked(&mut self, place: &PlaceKey) -> [usize; 2] {
        render_frame(&mut self.world);
        let (text, markers, ..) = self.marks(place);
        let sizes = self.sizes(place);
        [(text, sizes[0]), (markers, sizes[1])].map(|(owner, (w, h))| {
            let px = read_container(&self.world, owner);
            assert_eq!(px.len(), (w * h * 4) as usize);
            opaque_count(&px)
        })
    }

    fn scrolled(&self, place: &PlaceKey) -> (bool, i32) {
        (
            self.rt.scrolls[place].is_manual(),
            self.rt.surfaces[place].executor.scroll_state().committed,
        )
    }
}

#[test]
fn a_box_is_cut_again_as_the_margin_grows_shrinks_and_returns_to_zero() {
    let mut rig = Boxes::three();
    let (out, inner) = (rig.place("0", "out"), rig.place("0", "inner"));
    assert_eq!(rig.sizes(&out), [(50, 60); 2]);
    let owners = |rig: &Boxes| {
        let marks = rig.marks(&out);
        (marks.0, marks.1)
    };
    let owner = owners(&rig);
    let cut = rig.inked(&out);
    let mut inked = Vec::new();
    let scrolled = rig.scrolled(&out);
    assert!(scrolled.0, "前提: 手動の位置にいる");
    let inner_marks = rig.marks(&inner);
    let inner_scrolled = rig.scrolled(&inner);
    for (reveal, size) in [
        ((30, 12), (80, 72)),
        // 余白が箱より広くても、面は箱の大きさまで。
        ((500, 500), (100, 100)),
        ((30, 0), (80, 60)),
        ((0, 12), (50, 72)),
        ((0, 0), (50, 60)),
    ] {
        rig.reveal(reveal.0, reveal.1);
        assert_eq!(rig.sizes(&out), [size; 2], "余白 {reveal:?}");
        assert_eq!(owners(&rig), owner, "登録し直さない");
        assert_eq!(rig.scrolled(&out), scrolled);
        assert_eq!(rig.marks(&inner), inner_marks, "収まる箱は触らない");
        assert_eq!(rig.scrolled(&inner), inner_scrolled);
        inked.push(rig.inked(&out));
    }
    let (whole, last) = (inked[1], inked[4]);
    assert!(whole[0] > cut[0], "下の行が見える: {cut:?} {inked:?}");
    assert_eq!(whole[1], 32, "4×4 の矢印が 2 つとも見える: {inked:?}");
    assert_eq!(last, cut, "0 に戻すと初めと同じ絵");
}

#[test]
fn the_same_margin_or_one_past_the_box_changes_nothing() {
    let mut rig = Boxes::three();
    let out = rig.place("0", "out");
    let cut = rig.marks(&out);
    rig.reveal(500, 500);
    let marks = rig.marks(&out);
    assert_ne!(marks, cut, "較正: 切る端が変われば書いた時刻が変わる");
    for reveal in [(500, 500), (300, 400)] {
        rig.reveal(reveal.0, reveal.1);
        assert_eq!(rig.marks(&out), marks, "余白 {reveal:?}");
    }
}

#[test]
fn a_box_wholly_past_the_outline_appears_only_while_the_margin_reaches_it() {
    let mut rig = Boxes::three();
    let far = rig.place("0", "far");
    for (right, width) in [(0, None), (5, None), (30, Some(25)), (0, None)] {
        rig.reveal(right, 0);
        let shown = rig.rt.surfaces.get(&far).map(|r| r.surface.size());
        assert_eq!(shown, width.map(|w| (w, 40)), "余白 {right}");
    }
}

/// 倍率 2.8 で原寸へ切り上げた余白は、上限 16384 の面から 2px はみ出す。
#[test]
fn rounding_past_the_surface_limit_keeps_a_whole_wide_box_visible() {
    let mut rig = Boxes::wide((6000, 100), (0, 60), &["0"], 2.8, (3000, 120));
    let wide = rig.place("0", "wide");
    let cut = rig.sizes(&wide);
    assert_eq!(cut, [(8400, 168); 2]);
    // 窓の幅は 16383px。
    assert_eq!(rig.reveal_warns(2852, 0), 0, "見える所は失わない");
    assert_eq!(rig.sizes(&wide), [(16_384, 168); 2], "窓の右端まで覆う");
    let marks = rig.marks(&wide);
    rig.reveal(2852, 0);
    assert_eq!(rig.marks(&wide), marks, "同じ余白では触らない");
    rig.reveal(2851, 0);
    assert_eq!(rig.sizes(&wide), [(16_383, 168); 2]);
    rig.reveal(0, 0);
    assert_eq!(rig.sizes(&wide), cut);
}

#[test]
fn a_box_starting_left_of_the_window_is_cut_at_the_side_limit_and_warned_once() {
    let mut rig = Boxes::wide((20_000, 100), (-100, 0), &["0"], 1.0, (10_000, 120));
    let wide = rig.place("0", "wide");
    let cut = rig.sizes(&wide);
    assert_eq!(cut, [(10_100, 100); 2]);
    assert_eq!(rig.reveal_warns(6284, 0), 0, "ちょうど上限");
    assert_eq!(rig.sizes(&wide), [(16_384, 100); 2]);
    assert_eq!(rig.reveal_warns(6285, 0), 1, "1px でも見える所を失えば残す");
    assert_eq!(rig.sizes(&wide), [(16_384, 100); 2]);
    assert_eq!(rig.reveal_warns(6300, 0), 0, "切れたままなら繰り返さない");
    assert_eq!(rig.reveal_warns(0, 0), 0);
    assert_eq!(rig.sizes(&wide), cut);
    assert_eq!(rig.reveal_warns(6300, 0), 1, "収まった後にまた切れたら残す");
}

#[test]
fn the_area_limit_widens_the_width_first_and_then_the_height() {
    let mut rig = Boxes::wide((9000, 9000), (-100, -100), &["0"], 1.0, (7000, 4000));
    let wide = rig.place("0", "wide");
    let size = |rig: &Boxes| rig.rt.surfaces[&wide].surface.size();
    assert_eq!(size(&rig), (7100, 4100));
    assert_eq!(rig.reveal_warns(1000, 190), 1);
    assert_eq!(size(&rig), (8100, 4142), "8100×4143 は 2^25 を越える");
    assert_eq!(rig.reveal_warns(0, 0), 0);
    assert_eq!(size(&rig), (7100, 4100));
}

#[test]
fn a_margin_of_one_actor_leaves_the_box_of_another_untouched() {
    let mut rig = Boxes::wide((6000, 100), (0, 0), &["0", "1"], 2.8, (3000, 120));
    let (first, second) = (rig.place("0", "wide"), rig.place("1", "wide"));
    let (sizes, marks) = (rig.sizes(&second), rig.marks(&second));
    assert_eq!(rig.sizes(&first), sizes);
    for (right, width) in [(100, 8680), (2852, 16_384), (0, 8400)] {
        rig.reveal(right, 0);
        assert_eq!(rig.sizes(&first), [(width, 280); 2], "余白 {right}");
        assert_eq!(rig.sizes(&second), sizes);
        assert_eq!(rig.marks(&second), marks);
    }
}

/// 文字の面は、書き出しの左を切り捨てた幅と、そこから切る端までを切り上げた幅の和になる。
#[test]
fn a_capped_cut_stays_within_the_limit_from_any_left_edge() {
    for k in [1.0, 1.25, 1.75, 2.0, 2.8] {
        let contract = ScaleContract::new(k);
        let ((right, _), lost) = capped_cut((100.0, 10.0), (20_000.0, 10.0), &contract);
        assert!(lost);
        assert_eq!(contract.physical_extent(ImagePx(right)), 16_384);
        for left in 0..100 {
            let near = contract.to_physical(ImagePx(left as f32)).0.floor() as u32;
            let rest = contract.physical_extent(ImagePx(right - left as f32));
            assert!(near + rest <= 16_384, "倍率 {k}・左 {left}");
        }
    }
}

#[test]
fn a_box_already_over_the_limit_without_a_margin_keeps_its_cut() {
    let base = (17_000.0, 10.0);
    let (cut, lost) = capped_cut(base, (17_500.0, 20.0), &ScaleContract::new(1.0));
    assert_eq!(cut, base);
    assert!(!lost);
}
