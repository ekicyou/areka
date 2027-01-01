//! 余白の有無で箱の位置と当たりを比べる（実の表示の層で提示し、本番の押下と解放を通す・窓は出さない）。

use std::collections::BTreeMap;
use std::path::Path;

use areka_emo_atlas::{
    AlphaParams, MemoryDecoder, PackConfig, SetId, SurfaceSet, UseSelfAlpha, bake,
};
use areka_emo_compose::{BindSet, BoxName, EmoWorld, PatternState, fold_boxes};
use areka_emo_present::{EmoPresenter, OverflowMargin, PresentCommand, TargetId};
use areka_emo_text::actor::{
    ChoiceHitRow, ShownBox, SurfaceKeyResolver, SurfaceRef, present_frame,
};
use areka_emo_text::state::SurfaceKeyOutcome;
use areka_parsers::shell::{parse, parse_boxes};
use areka_runtime::frame::test_support::gpu_on;
use areka_runtime::spine::GpuPermit;
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedule};
use dola::TimePoint;
use dola::cue::{CueCommand, TalkCue};
use dola::time::testing::{at_ms, ms};
use wintf::ecs::layout::systems::{
    mark_dirty_arrangement_trees, propagate_global_arrangements, sync_simple_arrangements,
};
use wintf::ecs::pointer::{ButtonReleased, Phase, PointerState};
use wintf::ecs::{
    Arrangement, DPI, LayoutScale, Offset, PointF, Size, Window, WindowPos, hit_test_in_window,
};

use super::tests::Fixture;
use super::*;
use crate::click::on_char_pointer_released;
use crate::on_char_pointer_pressed;
use crate::release_inside::released_inside;

const NATIVE: (u32, u32) = (200, 120);

/// 4 辺とも違う幅。見せる範囲は x が −40〜230・y が −20〜132。
const MARGIN: OverflowMargin = OverflowMargin {
    left: 40,
    top: 20,
    right: 30,
    bottom: 12,
};

/// 箱 l は左と上へ、箱 r は右へ、箱 b は下へ、外形（200×120）からはみ出す。
const SHELL: &str = "\
balloon.l
{
size,100,40
}
balloon.r
{
size,100,40
}
balloon.b
{
size,100,40
}
surface1000
{
element0,overlay,p.png,0,0
element1,balloon,l,-60,-10
element2,balloon,r,150,60
element3,balloon,b,20,112
}
";

pub(crate) fn shell_assets() -> (EmoWorld, areka_emo_atlas::AtlasTable) {
    let base = Path::new("shell/master");
    let surfaces = parse("surface1000\n{\nelement0,overlay,p.png,0,0\n}\n").surfaces;
    let (w, h) = NATIVE;
    let mut decoder = MemoryDecoder::new();
    let pixels = vec![0x80; (w * h * 4) as usize];
    decoder.insert(base.join("p.png"), w, h, w * 4, pixels, true);
    let set = SurfaceSet {
        appends: 0..0,
        surfaces: &surfaces,
        base_dir: base,
        alpha_params: AlphaParams {
            use_self_alpha: UseSelfAlpha::On,
        },
    };
    let baked = bake(&[set], &decoder, PackConfig::default());
    assert!(baked.errors.is_empty());
    let mut world = EmoWorld::build(&parse("surface1000\n{\nelement0,overlay,p.png,0,0\n}\n"));
    world.bind_atlas(&baked.table, SetId(0));
    (world, baked.table)
}

fn place_at(x: f32, y: f32) -> Arrangement {
    Arrangement {
        offset: Offset { x, y },
        scale: LayoutScale::default(),
        size: Size {
            width: NATIVE.0 as f32,
            height: NATIVE.1 as f32,
        },
    }
}

pub(crate) fn cue(command: CueCommand) -> TalkCue {
    TalkCue::scheduled(TimePoint::ZERO, ms(0), ActorKey::from("0"), command, ms(0))
}

/// シェルと 2 つの箱の選択肢を提示した結線。`_gpu` は World より後に捨てる。
pub(crate) struct Stage {
    pub(crate) f: Fixture,
    pub(crate) l: BoxName,
    pub(crate) r: BoxName,
    b: BoxName,
    presenter: EmoPresenter,
    _gpu: GpuPermit,
}

pub(crate) fn stage(margin: Option<OverflowMargin>) -> Stage {
    let mut f = Fixture::new().with_runtime();
    let gpu = gpu_on(&mut f.world);
    f.world.entity_mut(f.entity).insert((
        Window::default(),
        DPI::from_dpi(96, 96),
        WindowPos {
            position: Some(wintf::ecs::Point { x: 1000, y: 500 }),
            size: Some(wintf::ecs::SizeI {
                width: NATIVE.0 as i32,
                height: NATIVE.1 as i32,
            }),
            ..Default::default()
        },
        place_at(1000.0, 500.0),
    ));
    let (emo_world, atlas) = shell_assets();
    let mut presenter = EmoPresenter::new();
    presenter.attach_target(TargetId(0), f.entity, emo_world, atlas, 96);
    presenter.apply(
        &mut f.world,
        PresentCommand::ShowSurface {
            target: TargetId(0),
            surface_id: 1000,
            binds: BindSet::default(),
            pattern: PatternState::default(),
            reply: None,
        },
    );

    let boxes = EmoWorld::build(&parse(SHELL));
    let (layout, report) = fold_boxes(&parse_boxes(SHELL), &BTreeMap::new(), &boxes);
    assert_eq!(report.issues, vec![]);
    let name = |n: &str| {
        let placements = layout.placements(1000);
        let found = placements.iter().find(|p| p.name.as_str() == n);
        found.expect("文面の箱").name.clone()
    };
    let (l, r, b) = (name("l"), name("r"), name("b"));
    let resolver: SurfaceKeyResolver = Box::new(|_, surface| match surface {
        SurfaceRef::Key(key) => key
            .parse()
            .map_or(SurfaceKeyOutcome::Unresolved, SurfaceKeyOutcome::Show),
        SurfaceRef::Id(id) => SurfaceKeyOutcome::Show(id),
    });
    {
        let mut rt = f.runtime.borrow_mut();
        rt.set_box_layout(&mut f.world, layout, resolver, vec![]);
        rt.apply_cue(&cue(CueCommand::Emote { key: "1000".into() }));
        for (box_name, id) in [("l", "OnLeft"), ("r", "OnRight"), ("b", "OnBottom")] {
            rt.apply_cue(&cue(CueCommand::BalloonSurface {
                key: box_name.to_owned(),
            }));
            rt.apply_cue(&cue(CueCommand::Choice {
                id: id.into(),
                text: "あいうえおかきく".into(),
                references: Vec::new(),
            }));
        }
    }
    let mut stage = Stage {
        f,
        l,
        r,
        b,
        presenter,
        _gpu: gpu,
    };
    if let Some(margin) = margin {
        stage.give(margin);
    }
    stage.frame(10_000);
    stage
}

impl Stage {
    fn give(&mut self, margin: OverflowMargin) {
        let used = self
            .presenter
            .set_target_overflow(&mut self.f.world, TargetId(0), margin);
        assert_eq!(used.ok(), Some(margin));
    }

    /// 本番の順（箱の同期 → 文字の提示 → 配置の計算）で 1 フレーム回す。
    pub(crate) fn frame(&mut self, at: u32) {
        let view = self
            .presenter
            .text_slot_view(TargetId(0))
            .expect("表示確立");
        let world = &mut self.f.world;
        {
            let mut rt = self.f.runtime.borrow_mut();
            rt.sync_boxes(world, &[(ActorKey::from("0"), Some((view, 1000)))]);
            rt.advance(at_ms(at.into()));
            present_frame(&mut rt, world, at_ms(at.into())).expect("提示");
        }
        let mut layout_pass = Schedule::default();
        layout_pass.add_systems(
            (
                sync_simple_arrangements,
                mark_dirty_arrangement_trees,
                propagate_global_arrangements,
            )
                .chain(),
        );
        layout_pass.run(world);
    }

    /// 箱 `name` の選択肢の行の縦の中ほど。
    fn row_y(&self, name: &BoxName) -> i32 {
        let row = self.rows(name)[0].rect;
        ((row.top + row.bottom) / 2.0) as i32
    }

    pub(crate) fn rows(&self, name: &BoxName) -> Vec<ChoiceHitRow> {
        let rt = self.f.runtime.borrow();
        rt.choice_hit_rows_at(&box_place(0, name)).to_vec()
    }

    pub(crate) fn shown(&self) -> Vec<ShownBox> {
        let rt = self.f.runtime.borrow();
        rt.shown_boxes(&ActorKey::from("0")).to_vec()
    }

    /// 窓の子の箱の面の位置と大きさ。
    fn surfaces(&self) -> Vec<(f32, f32, f32, f32)> {
        let rt = self.f.runtime.borrow();
        [&self.l, &self.r, &self.b]
            .map(|name| {
                let child = rt
                    .surface_at(&box_place(0, name))
                    .and_then(|s| s.window_child())
                    .expect("箱の面");
                let a = self.f.world.get::<Arrangement>(child).expect("配置");
                (a.offset.x, a.offset.y, a.size.width, a.size.height)
            })
            .to_vec()
    }

    fn hit(&self, x: i32, y: i32) -> bool {
        let point = PointF::new(x as f32, y as f32);
        hit_test_in_window(&self.f.world, self.f.entity, point).is_some()
    }

    fn inside(&self, x: i32, y: i32) -> bool {
        released_inside(&self.f.world, self.f.entity, x.into(), y.into())
    }

    /// 本番の押下と解放を通し、送られた選択の id を返す。
    fn click(&mut self, x: i32, y: i32) -> Vec<String> {
        let at = wintf::ecs::PhysicalPoint::new(x, y);
        let down = PointerState {
            client_point: at,
            left_down: true,
            ..Default::default()
        };
        let up = PointerState {
            client_point: at,
            released: ButtonReleased {
                left: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let (world, entity) = (&mut self.f.world, self.f.entity);
        on_char_pointer_pressed(world, entity, entity, &Phase::Bubble(down));
        on_char_pointer_released(world, entity, entity, &Phase::Bubble(up));
        self.f.selections().into_iter().map(|s| s.id).collect()
    }
}

/// 箱の面・箱の四角・選択肢の行・外形の中の当たりは、余白の有無で変わらない。
#[test]
fn a_margin_moves_neither_the_box_text_nor_its_choices() {
    let mut plain = stage(None);
    let mut wide = stage(Some(MARGIN));
    // 位置は同じで、はみ出した面だけが見せる範囲まで伸びる。
    let expected = |r_width, b_height| {
        [
            (-60.0, -10.0, 100.0, 40.0),
            (150.0, 60.0, r_width, 40.0),
            (20.0, 112.0, 100.0, b_height),
        ]
    };
    assert_eq!(plain.surfaces(), expected(50.0, 8.0));
    assert_eq!(wide.surfaces(), expected(80.0, 20.0));
    assert_eq!(plain.shown(), wide.shown());
    assert_eq!(plain.shown().len(), 3);
    for name in [plain.l.clone(), plain.r.clone(), plain.b.clone()] {
        assert!(!plain.rows(&name).is_empty());
        assert_eq!(plain.rows(&name), wide.rows(&name));
    }
    for y in 0..NATIVE.1 as i32 {
        for x in 0..NATIVE.0 as i32 {
            assert_eq!(plain.hit(x, y), wide.hit(x, y), "({x}, {y})");
        }
    }
    assert!(plain.hit(10, 1), "前提: 外形の中の字");
    assert_eq!(plain.click(10, 1), ["OnLeft"]);
    assert_eq!(wide.click(10, 1), ["OnLeft"]);
}

/// 左と上へはみ出した選択肢は、余白の内側で当たって選べる。見せる範囲の外と余白の無い窓では中でない。
#[test]
fn a_choice_sticking_out_left_and_top_is_selectable_inside_the_margin_only() {
    let mut wide = stage(Some(MARGIN));
    let (margin_point, beyond) = ((-20, -5), (-50, -5));
    assert!(wide.hit(margin_point.0, margin_point.1));
    assert!(wide.inside(margin_point.0, margin_point.1));
    assert_eq!(wide.click(margin_point.0, margin_point.1), ["OnLeft"]);
    // 字はそこにも在るが、窓は広がっていない。
    assert!(wide.hit(beyond.0, beyond.1));
    assert!(!wide.inside(beyond.0, beyond.1));

    let plain = stage(None);
    assert!(!plain.inside(margin_point.0, margin_point.1));
}

/// 右へはみ出した選択肢も、余白の内側で当たって選べる。余白の端より先は当たらない。
#[test]
fn a_choice_sticking_out_right_is_selectable_inside_the_margin() {
    let mut wide = stage(Some(MARGIN));
    let r = wide.r.clone();
    let row = wide.rows(&r)[0].rect;
    assert!(row.left < 210.0 && row.right > 235.0, "前提: {row:?}");
    let y = wide.row_y(&r);
    assert!(wide.hit(229, y));
    assert!(!wide.hit(231, y));
    assert!(wide.inside(210, y));
    assert_eq!(wide.click(210, y), ["OnRight"]);
    assert!(!stage(None).hit(210, y));
}

/// 下へはみ出した選択肢も、余白の内側で当たって選べる。
#[test]
fn a_choice_sticking_out_below_is_selectable_inside_the_margin() {
    let mut wide = stage(Some(MARGIN));
    let row = wide.rows(&wide.b.clone())[0].rect;
    assert!((row.top..row.bottom).contains(&122.0), "前提: {row:?}");
    assert!(wide.hit(30, 122));
    assert!(wide.inside(30, 122));
    assert_eq!(wide.click(30, 122), ["OnBottom"]);
    assert!(!stage(None).hit(30, 122));
}

/// 見えている間に余白が変わると、同じフレームで面と当たりが切り直される。
#[test]
fn a_margin_changed_while_a_box_is_shown_recuts_it_in_the_same_frame() {
    let mut s = stage(None);
    let y = s.row_y(&s.r.clone());
    let half = OverflowMargin {
        right: 15,
        ..MARGIN
    };
    let mut at = 10_000;
    for (margin, width) in [
        (MARGIN, 80.0),
        (half, 65.0),
        (OverflowMargin::default(), 50.0),
    ] {
        s.give(margin);
        at += 100;
        s.frame(at);
        assert_eq!(s.surfaces()[1], (150.0, 60.0, width, 40.0), "{margin:?}");
        let end = 150 + width as i32;
        assert!(s.hit(end - 1, y), "{margin:?}");
        assert!(!s.hit(end + 1, y), "{margin:?}");
    }
}
