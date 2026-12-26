//! 余白・後から当てる値・面・倍率・位置が同じフレームに変わる並びをフレームごとに読み、窓の矩形・
//! 描画面の大きさと原点・2 つのずらしが同じ余白を使うこと（窓は出さない・GPU の装置を使う）。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::mpsc::{self, Sender};

use areka_actor::{RetainedSender, retained_channel};
use areka_emo_compose::{BindSet, Look, Looks, PatternState, PicturePath};
use areka_emo_present::{EmoPresenter, OverflowMargin, PresentCommand};
use areka_emo_text::actor::TextLayerRuntime;
use areka_emo_text::state::TextLayerConfig;
use areka_placement::follow::MonitorSnapshot;
use areka_placement::seat::SeatMapForTest as _;
use areka_placement::seat_windows::SeatStateForTest as _;
use areka_placement::spawn::GhostWindows;
use areka_sakura::EasingChoice;
use bevy_ecs::hierarchy::Children;
use bevy_ecs::name::Name;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::ScheduleLabel;
use bevy_ecs::system::SystemState;
use dola::{TimePoint, TimeSpan};
use log_capture_kit::capture;
use tracing::Level;
use wintf::ecs::window::WindowInsets;
use wintf::ecs::window::insets_double::written_offset;
use wintf::ecs::window::monitor::Monitor;
use wintf::ecs::world::{
    Composition, Draw, EcsWorld, FrameCount, PostLayout, PreRenderSurface, RenderSurface,
};
use wintf::ecs::{
    DPI, GlobalArrangement, InsetsPx, RectI, SurfaceGraphics, SurfaceImage, SurfaceInsets,
    SurfaceReadback, Window, WindowPos, surface_alpha_hits,
};

use crate::assets::build_boot_assets;
use crate::frame::test_support::{
    gpu_on, placement_basis, resnap_world, spawn_resnap_windows, zero_clock,
};
use crate::frame::{RuntimeWiring, frame_system};
use crate::look_cue_args::{LookValue, ScalingDirective};
use crate::move_cue::{CueStamp, MotionSpec, PositionCue, parse_move_directive};
use crate::overflow_parity_test_support::{
    Desk, Step, margin_of, same_with_every_margin, standing_of, step,
};
use crate::sample_test_support::{emo2_balloon_root, emo2_root};
use crate::spine::GpuPermit;
use crate::talk_lifecycle::TalkLifecycleSignal;
use crate::target_map::shell_target;
use crate::zorder_cue::ZOrderDirective;

/// 1 フレームに重ねる変化。余白と値は本体（スコープ 0）へ当てる。
#[derive(Clone, Copy, Debug)]
enum Act {
    /// 基の余白の左・上・右・下に掛ける数。
    Margin([u32; 4]),
    /// 絵の全体のずれ（原寸のピクセル）。
    Look(f32, f32),
    /// 面を替える（0 か 1）。
    Face(usize),
    /// 面を替える指令を、フレームの中で取り出される線へ送る。
    SentFace(usize),
    Dpi(u16),
    /// `\![set,scaling,…]`（百分率・縦横とも）。
    Tag(u32),
    /// `\![move,--X=…]`。
    MoveTo(i32),
}
use Act::{Dpi, Face, Look as Shift, Margin, MoveTo, SentFace, Tag};

const ONE: Act = Margin([1; 4]);
const TWO: Act = Margin([2; 4]);
const ZERO: Act = Margin([0; 4]);

struct Stage {
    _gpu: GpuPermit,
    world: World,
    desk: Desk,
    windows: GhostWindows,
    shows: RetainedSender<PresentCommand>,
    cues: Sender<PositionCue>,
    faces: [u32; 2],
    base: InsetsPx,
    margin: OverflowMargin,
    look: (f32, f32),
    /// 余白と値の無いときの、立つ矩形から数えた絵の左上。鍵は（面, DPI）。
    ink: BTreeMap<(usize, u16), (i32, i32)>,
    face: usize,
    dpi: u16,
    tag: u32,
    /// 余白を 1 度も渡さない走り。
    never_passes: bool,
}

/// 1 フレームに流れたもの。
struct Seen {
    /// 流した指令の順の、窓と OS の矩形。
    landed: Vec<(Entity, RectI)>,
    /// 描く係が計画を立てた描画面の数。前と同じ絵と分かって描かなかったものも数える。
    visits: usize,
    /// そのうち、描き直した描画面の数。
    redraws: usize,
    /// 記録の行（段階・出し先・文）。余白を渡す所からフレームの終わりまで。
    lines: Vec<(Level, String, String)>,
}

impl Seen {
    fn to(&self, window: Entity) -> Vec<RectI> {
        let own = self.landed.iter().filter(|(w, _)| *w == window);
        own.map(|&(_, rect)| rect).collect()
    }
}

impl Stage {
    fn new(base: InsetsPx) -> Self {
        Self::built(base, false)
    }

    fn built(base: InsetsPx, never_passes: bool) -> Self {
        let mut world = std::mem::take(EcsWorld::new().world_mut());
        // この PC のモニタ表を外し、下の作業領域だけで置く。
        let mut monitors = world.query_filtered::<Entity, With<Monitor>>();
        for monitor in monitors.iter(&world).collect::<Vec<_>>() {
            world.despawn(monitor);
        }
        let windows = spawn_resnap_windows(&mut world);
        let monitors = resnap_world().0.remove_resource::<MonitorSnapshot>();
        world.insert_resource(monitors.expect("作業領域"));
        let gpu = gpu_on(&mut world);
        world.put_first_seat_state(placement_basis(BTreeMap::new(), 2));
        let assets = build_boot_assets(&emo2_root(), &emo2_balloon_root(), &[0, 1], 96, 96)
            .expect("emo2 の資産");
        let faces = [0, 1].map(|i| assets.shells[i].initial_surface_id);
        let (shows, show_rx) = retained_channel();
        let (cues, cue_rx) = mpsc::channel();
        world.put_first_seat_map(RuntimeWiring::new(
            EmoPresenter::new(),
            show_rx,
            cue_rx,
            mpsc::channel::<TalkLifecycleSignal>().1,
            mpsc::channel::<ZOrderDirective>().1,
            Rc::new(RefCell::new(TextLayerRuntime::new(
                TextLayerConfig::default(),
            ))),
            zero_clock(),
            assets,
        ));
        let desk = Desk::adopt(&mut world, InsetsPx::default());
        let mut stage = Self {
            _gpu: gpu,
            world,
            desk,
            windows,
            shows,
            cues,
            faces,
            base,
            margin: OverflowMargin::default(),
            look: (0.0, 0.0),
            ink: BTreeMap::new(),
            face: 0,
            dpi: 96,
            tag: 100,
            never_passes,
        };
        stage.run("装着", &[]);
        stage.show(1, 1);
        stage.run("初めの表示", &[Face(0)]);
        for (name, face, dpi) in [
            ("面 0・100%", 0, 96),
            ("面 1・100%", 1, 96),
            ("面 1・200%", 1, 192),
            ("面 0・200%", 0, 192),
            ("面 0・100% に戻す", 0, 96),
        ] {
            stage.run(name, &[Face(face), Dpi(dpi)]);
            let at = stage.ink_from_standing();
            assert!(at.0 >= 0 && at.1 >= 0, "{name}: {at:?}");
            stage.ink.insert((face, dpi), at);
        }
        stage.frame("落ち着く", &[]);
        stage
    }

    fn character(&self, scope: usize) -> Entity {
        self.windows.char_window(scope).expect("キャラクターの窓")
    }

    /// 窓の下の、シェルの描画面の持ち主。
    fn owner(&self, scope: usize) -> Entity {
        let children = self.world.get::<Children>(self.character(scope));
        children
            .into_iter()
            .flat_map(|c| c.iter())
            .find(|&e| {
                self.world
                    .get::<Name>(e)
                    .is_some_and(|n| n.as_str() == "emo-surface")
            })
            .expect("描画面の持ち主")
    }

    /// 席の表示の層へ触る（毎フレームの系と同じく、結線を取り出して戻す）。
    fn with_presenter<R>(&mut self, touch: impl FnOnce(&mut EmoPresenter, &mut World) -> R) -> R {
        let mut wiring = self
            .world
            .take_first_seat_map::<RuntimeWiring>()
            .expect("席の結線");
        let answer = touch(&mut wiring.presenter, &mut self.world);
        self.world.put_first_seat_map(wiring);
        answer
    }

    fn show_command(&self, scope: u32, face: usize) -> PresentCommand {
        PresentCommand::ShowSurface {
            target: shell_target(scope),
            surface_id: self.faces[face],
            binds: BindSet::default(),
            pattern: PatternState::default(),
            reply: None,
        }
    }

    fn show(&mut self, scope: u32, face: usize) {
        let command = self.show_command(scope, face);
        self.with_presenter(|presenter, world| presenter.apply(world, command));
    }

    /// 今の余白を渡す。
    fn pass(&mut self) {
        let margin = self.margin;
        self.with_presenter(|presenter, world| {
            presenter
                .set_target_overflow(world, shell_target(0), margin)
                .expect("装着済み");
        });
    }

    /// 今の値を渡す（どの面を見せていても効くように、両方の面の全体へ当てる）。
    fn pass_look(&mut self) {
        let look = Look {
            translate: self.look,
            ..Look::default()
        };
        let looks: Looks = self
            .faces
            .map(|root| {
                let steps = Vec::new();
                (PicturePath { root, steps }, look)
            })
            .into();
        self.with_presenter(|presenter, world| {
            presenter
                .set_target_looks(world, shell_target(0), &looks)
                .expect("値を当てられる");
        });
    }

    fn act(&mut self, act: Act) {
        match act {
            Margin([l, t, r, b]) => {
                let side = |px: i32, times: u32| px as u32 * times;
                self.margin = OverflowMargin {
                    left: side(self.base.left, l),
                    top: side(self.base.top, t),
                    right: side(self.base.right, r),
                    bottom: side(self.base.bottom, b),
                };
                self.pass();
            }
            Shift(x, y) => {
                self.look = (x, y);
                self.pass_look();
            }
            Face(face) => {
                self.face = face;
                self.show(0, face);
            }
            SentFace(face) => {
                self.face = face;
                let command = self.show_command(0, face);
                self.shows.send(command).expect("送れる");
            }
            Dpi(dpi) => {
                self.dpi = dpi;
                for scope in [0, 1] {
                    let windows = [
                        self.windows.char_window(scope),
                        self.windows.balloon_window(scope),
                    ];
                    for window in windows.into_iter().flatten() {
                        self.world
                            .entity_mut(window)
                            .insert(DPI::from_dpi(dpi, dpi));
                    }
                }
            }
            Tag(tag) => {
                self.tag = tag;
                let percent = LookValue::Percent(f64::from(tag));
                self.cues
                    .send(PositionCue::SetScaling {
                        directive: ScalingDirective {
                            scope: 0,
                            x: percent,
                            y: percent,
                        },
                        motion: MotionSpec {
                            duration: TimeSpan::ZERO,
                            easing: EasingChoice::Linear,
                        },
                        stamp: CueStamp {
                            fire_time: TimePoint::ZERO,
                            flow: None,
                        },
                    })
                    .expect("送れる");
            }
            MoveTo(x) => {
                let directive = parse_move_directive(0, &[format!("--X={x}")]).directive;
                self.cues
                    .send(PositionCue::instant_move(directive))
                    .expect("送れる");
            }
        }
    }

    /// 今の余白を渡し直してから `acts` をこの順に重ね、1 フレームを本番の段の順に回す。
    fn run(&mut self, name: &str, acts: &[Act]) -> Seen {
        self.world.resource_mut::<FrameCount>().0 += 1;
        let ((), events) = capture(|| {
            if !self.never_passes && self.used().is_some() {
                self.pass();
            }
            for &act in acts {
                self.act(act);
            }
            frame_system(&mut self.world);
            self.world.run_schedule(PostLayout);
            self.desk.write(&mut self.world);
            for schedule in [
                Draw.intern(),
                PreRenderSurface.intern(),
                RenderSurface.intern(),
                Composition.intern(),
            ] {
                self.world.run_schedule(schedule);
            }
        });
        let landed = self.desk.land_as(&mut self.world, name);
        self.world.clear_trackers();
        let modes: Vec<_> = events
            .iter()
            .filter(|e| e.message() == "[render_surface] damage")
            .map(|e| e.field_str("mode"))
            .collect();
        Seen {
            landed,
            visits: modes.len(),
            redraws: modes.iter().filter(|&&mode| mode != Some("skip")).count(),
            lines: events
                .iter()
                .map(|e| (e.level, e.target.to_string(), e.message().to_owned()))
                .collect(),
        }
    }

    /// 本体が今使っている余白（原寸）。
    fn used(&mut self) -> Option<OverflowMargin> {
        self.with_presenter(|presenter, _| presenter.target_overflow(shell_target(0)))
    }

    /// [`Self::run`] の後の姿を読み、全部の窓の指令が 1 本までで、窓と描画面が同じ余白を使うことを確かめる。
    fn frame(&mut self, name: &str, acts: &[Act]) -> Seen {
        let body = self.character(0);
        let before = margin_of(&self.world, body);
        let seen = self.run(name, acts);
        for scope in [0, 1] {
            let balloon = self.windows.balloon_window(scope).expect("バルーンの窓");
            for window in [self.character(scope), balloon] {
                let to = seen.to(window);
                assert!(to.len() <= 1, "{name}: scope{scope} の指令が {to:?}");
            }
        }
        self.check(name);
        if margin_of(&self.world, body) != before {
            assert_eq!(seen.to(body).len(), 1, "{name}: 余白が変わった窓の指令");
        }
        seen
    }

    /// 描画面の持ち主の外形（余白を含まない物理ピクセルの幅と高さ）。
    fn outline(&self, scope: usize) -> [i32; 2] {
        let placed = self.world.get::<GlobalArrangement>(self.owner(scope));
        let bounds = placed.expect("配置").bounds;
        [bounds.right - bounds.left, bounds.bottom - bounds.top].map(|len| len.ceil() as i32)
    }

    fn check(&mut self, name: &str) {
        let used = self.used().expect("装着済み");
        // モニタの倍率と台本の倍率の積。9,600 が等倍。
        let k = u32::from(self.dpi) * self.tag;
        let outline = self.outline(0).map(|len| len as u32 * 9_600 / k);
        let cap = |side: u32| side.min(outline[0].max(outline[1]));
        let passed = OverflowMargin {
            left: cap(self.margin.left),
            top: cap(self.margin.top),
            right: cap(self.margin.right),
            bottom: cap(self.margin.bottom),
        };
        assert_eq!(used, passed, "{name}: 渡した余白を、外形の長い辺までで使う");
        let px = |side: u32| ((side * k * 2 + 9_600) / 19_200) as i32;
        let body = InsetsPx {
            left: px(used.left),
            top: px(used.top),
            right: px(used.right),
            bottom: px(used.bottom),
        };
        for (scope, want) in [(0, body), (1, InsetsPx::default())] {
            let (window, owner) = (self.character(scope), self.owner(scope));
            let plain = self.outline(scope);
            let world = &self.world;
            let at = format!("{name}: scope{scope}");
            // OS の窓の矩形が立つ矩形とこの余白の和であることは、`Desk` が流すたびに確かめる。
            assert_eq!(margin_of(world, window), want, "{at} の窓の余白");
            let origin = world.get::<SurfaceInsets>(owner).copied();
            assert_eq!(origin.unwrap_or_default().0, want, "{at} の描画面の原点");
            let (w, h) = world.get::<SurfaceGraphics>(owner).expect("描画面").size;
            assert_eq!(
                [w as i32, h as i32],
                [
                    plain[0] + want.left + want.right,
                    plain[1] + want.top + want.bottom
                ],
                "{at} の描画面の大きさ"
            );
            let standing = standing_of(world, window);
            let rounded = [
                plain[0] - (standing.right - standing.left),
                plain[1] - (standing.bottom - standing.top),
            ];
            assert!(
                rounded.iter().all(|d| (0..=1).contains(d)),
                "{at} の立つ矩形の大きさと外形の差 {rounded:?}"
            );
            let (left, top) = (want.left as f32, want.top as f32);
            let shift = |e| written_offset(world, e).expect("見た目");
            assert_eq!(shift(window), (left, top), "{at} の窓の根のずらし");
            assert_eq!(shift(owner), (-left, -top), "{at} の持ち主のずらし");
        }
        if self.tag == 100
            && let Some(&(x, y)) = self.ink.get(&(self.face, self.dpi))
        {
            let k = f32::from(self.dpi) / 96.0;
            let moved = (
                (x + (self.look.0 * k) as i32).max(-body.left),
                (y + (self.look.1 * k) as i32).max(-body.top),
            );
            assert_eq!(self.ink_from_standing(), moved, "{name}: 見える絵の左上");
        }
    }

    /// 利用者に見える本体の絵の左上（立つ矩形の左上から）。窓・根・持ち主・描画面の画素を足して求める。
    fn ink_from_standing(&mut self) -> (i32, i32) {
        let (window, owner) = (self.character(0), self.owner(0));
        let mut state = SystemState::<SurfaceReadback>::new(&mut self.world);
        let image = state
            .get(&self.world)
            .expect("SurfaceReadback")
            .read_all(owner);
        let SurfaceImage::Pixels { width, bytes, .. } = image else {
            panic!("描画面が読めない");
        };
        let row = width as usize * 4;
        // 200% の補間が縁の外へ薄くにじむ画素は数えない。
        let inked = |p: &[u8; 4]| p[3] >= 128;
        let top = bytes
            .chunks_exact(row)
            .position(|line| line.as_chunks::<4>().0.iter().any(inked));
        let left = bytes
            .chunks_exact(row)
            .filter_map(|line| line.as_chunks::<4>().0.iter().position(inked))
            .min();
        let (left, top) = left.zip(top).expect("絵がある");
        let widened = margin_of(&self.world, window);
        let shift = |e| written_offset(&self.world, e).expect("見た目");
        let (root, own) = (shift(window), shift(owner));
        (
            left as i32 - widened.left + (root.0 + own.0) as i32,
            top as i32 - widened.top + (root.1 + own.1) as i32,
        )
    }

    /// 同じ余白を渡すだけのフレーム。指令も描き直しも起きない。
    fn idle(&mut self, name: &str) {
        let seen = self.frame(name, &[]);
        assert!(seen.landed.is_empty(), "{name}: {:?}", seen.landed);
        assert_eq!(seen.visits, 0, "{name}: 描き直し");
    }

    fn finish(self) -> Vec<Step> {
        self.desk.finish()
    }
}

/// 移動を重ねたフレームの立つ矩形の左が、指令の値（作業領域の左から・モニタの倍率を掛ける）であること。
fn stands_where_it_was_sent<'a>(
    steps: &[Step],
    frames: impl IntoIterator<Item = (&'a str, &'a [Act])>,
) {
    let world = resnap_world().0;
    let left = world.resource::<MonitorSnapshot>().work_areas[0].left;
    let (mut dpi, mut moves) = (96, 0);
    for (name, acts) in frames {
        for act in acts {
            if let Dpi(next) = act {
                dpi = i32::from(*next);
            }
        }
        for act in acts {
            if let MoveTo(x) = act {
                let at = step(steps, name).character(0).left;
                assert_eq!(at, left + x * dpi / 96, "{name}");
                moves += 1;
            }
        }
    }
    assert!(moves > 0, "前提: 移動がある");
}

/// 余白・値・面・倍率・移動の 5 つを、当てる順を替えて同じフレームに重ねる。
#[test]
fn five_changes_in_one_frame_use_one_margin_in_any_order() {
    let frames: Vec<(String, Vec<Act>)> = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
        [0, 1, 3],
        [3, 1, 0],
    ]
    .iter()
    .enumerate()
    .map(|(i, order)| {
        let margin = [ONE, TWO, Margin([0, 1, 2, 0]), ZERO, Margin([2, 0, 1, 3])][i % 5];
        let face = (i + 1) % 2;
        let shift = Shift(-8.0 - i as f32, 3.0 * i as f32 - 10.0);
        let presented = [margin, shift, Face(face), SentFace(face)];
        let mut acts: Vec<Act> = order.iter().map(|&a| presented[a]).collect();
        acts.insert(i % 4, Dpi([192, 96, 192, 192, 96][i % 5]));
        acts.insert(i * 3 % 5, MoveTo(600 + 40 * i as i32));
        (format!("{i}: {acts:?}"), acts)
    })
    .collect();
    let steps = same_with_every_margin(|base| {
        let mut stage = Stage::new(base);
        for (name, acts) in &frames {
            stage.frame(name, acts);
            stage.idle(&format!("{name} の次"));
        }
        stage.finish()
    });
    let named = frames.iter().map(|(name, acts)| (name.as_str(), &acts[..]));
    stands_where_it_was_sent(&steps, named);
}

/// 余白とほかの 1 つか 2 つの変化を重ね、余白が広がる・縮む・0 に戻るフレームを続けて読む。
#[test]
fn the_margin_grows_shrinks_and_returns_to_zero_together_with_another_change() {
    let frames: [(&str, &[Act]); 17] = [
        ("広がる＋値", &[ONE, Shift(-20.0, -15.0)]),
        ("値＋もっと広がる", &[Shift(-60.0, -40.0), TWO]),
        ("縮む＋移動", &[MoveTo(700), ONE]),
        ("左と上だけ 0＋面", &[Margin([0, 0, 1, 1]), Face(1)]),
        ("面＋左と上だけ", &[Face(0), Margin([1, 1, 0, 0])]),
        ("倍率＋同じ余白", &[Dpi(192)]),
        ("0 に戻る＋倍率", &[ZERO, Dpi(96)]),
        ("倍率 125%＋広がる", &[Dpi(120), Margin([1, 2, 3, 1])]),
        ("移動＋同じ余白", &[MoveTo(520)]),
        ("倍率＋0 に戻る＋移動", &[Dpi(192), ZERO, MoveTo(640)]),
        ("線の面＋広がる", &[SentFace(1), ONE]),
        ("縮む＋値を外す", &[Margin([0, 1, 0, 1]), Shift(0.0, 0.0)]),
        ("台本の倍率＋縮む", &[Tag(50), Margin([1, 0, 1, 1])]),
        ("台本の倍率＋同じ余白", &[Tag(125)]),
        ("台本の倍率＋広がる＋面", &[TWO, Tag(100), Face(0)]),
        ("上限を越える余白＋移動", &[Margin([100; 4]), MoveTo(560)]),
        ("0 に戻る＋面＋倍率", &[ZERO, Face(0), Dpi(96)]),
    ];
    let steps = same_with_every_margin(|base| {
        let mut stage = Stage::new(base);
        for (name, acts) in frames {
            stage.frame(name, acts);
        }
        stage.idle("落ち着いた後");
        assert_eq!(
            margin_of(&stage.world, stage.character(0)),
            InsetsPx::default()
        );
        stage.finish()
    });
    stands_where_it_was_sent(&steps, frames);
}

/// 見えている間に余白だけが変わるとき、絵と立つ矩形は画面の上で動かず、窓の指令も描き直しも 1 つずつ。
#[test]
fn a_change_of_the_margin_alone_keeps_the_picture_in_place() {
    let steps = same_with_every_margin(|base| {
        let mut stage = Stage::new(base);
        let body = stage.character(0);
        for (i, sides) in [
            [1, 1, 1, 1],
            [2, 1, 1, 1],
            [1, 2, 1, 1],
            [1, 1, 0, 3],
            [3, 0, 0, 1],
            [0, 0, 0, 0],
            [0, 0, 2, 2],
            [2, 2, 0, 0],
            [0, 0, 0, 0],
        ]
        .into_iter()
        .enumerate()
        {
            let name = format!("余白だけ {i}: {sides:?}");
            let before = margin_of(&stage.world, body);
            let seen = stage.frame(&name, &[Margin(sides)]);
            let changed = usize::from(margin_of(&stage.world, body) != before);
            assert_eq!(changed, usize::from(base != InsetsPx::default()), "{name}");
            assert_eq!(seen.landed.len(), changed, "{name}: 指令");
            assert_eq!(seen.redraws, changed, "{name}: 描き直し");
            stage.idle(&format!("{name} の次"));
        }
        stage.finish()
    });
    let stood = step(&steps, "落ち着く").character(0);
    for after in steps.iter().skip_while(|s| s.name != "落ち着く") {
        assert_eq!(after.character(0), stood, "{}", after.name);
    }
}

/// 同じ余白を渡し続ける間、指令と描き直しは余白でない変化の分だけ起きる。
#[test]
fn the_same_margin_adds_no_command_and_no_redraw() {
    same_with_every_margin(|base| {
        let mut stage = Stage::new(base);
        let body = stage.character(0);
        stage.frame("広げる", &[ONE]);
        for i in 0..5 {
            stage.idle(&format!("同じ余白 {i}"));
        }
        for x in [700, 620, 541] {
            let seen = stage.frame(&format!("{x} へ移動"), &[ONE, MoveTo(x)]);
            assert_eq!(seen.to(body).len(), 1, "移動の指令");
            assert_eq!(seen.redraws, 0, "絵は窓と一緒に動き、描き直さない");
        }
        for x in [-10.0, -20.0] {
            let seen = stage.frame(&format!("値 {x}"), &[Shift(x, 0.0), ONE]);
            assert!(seen.landed.is_empty(), "値だけでは窓を書かない");
            assert_eq!(seen.redraws, 1, "値の描き直し");
        }
        stage.idle("終わり");
        stage.finish()
    });
}

/// `WindowPos` に変化の印が付いたフレームでは余白の指令がほかと合流しない。1 つの束で流れる指令の全部が
/// 新しい余白を使い、最後の 2 本は同じ矩形を書く。先の移動だけの指令は、束の中では大きさが前のままである。
#[test]
fn a_marked_window_position_and_a_new_margin_write_one_rectangle() {
    let mut stage = Stage::new(InsetsPx {
        left: 137,
        top: 211,
        right: 53,
        bottom: 89,
    });
    let body = stage.character(0);
    for (i, margin) in [ONE, TWO, ZERO].into_iter().enumerate() {
        stage
            .world
            .get_mut::<WindowPos>(body)
            .expect("WindowPos")
            .set_changed();
        let name = format!("印と余白 {i}");
        let seen = stage.run(&name, &[margin, MoveTo(600 + i as i32 * 50)]);
        stage.check(&name);
        let to = seen.to(body);
        let [.., marked, last] = to[..] else {
            panic!("{name}: 印の指令と余白の指令が在るはず: {to:?}");
        };
        assert_eq!(marked, last, "{name}: {to:?}");
        let origin = |rect: &RectI| (rect.left, rect.top);
        assert!(
            to.iter().all(|rect| origin(rect) == origin(&last)),
            "{name}: 先の移動だけの指令も新しい余白で書く: {to:?}"
        );
    }
}

/// 描画面の大きさ・持ち主のずらし・画素。
type Drawn = ([u32; 2], Option<(f32, f32)>, Option<Vec<u8>>);

/// 利用者とほかの係から見える全部。窓と描画面は実体の順。
#[derive(Debug, PartialEq)]
struct Picture {
    /// 窓の立つ矩形と根のずらし。
    windows: Vec<(RectI, Option<(f32, f32)>)>,
    surfaces: Vec<Drawn>,
    /// 本体と相方の当たる画素（外形の外側 32 px まで尋ねる）。
    hits: [Vec<(i32, i32)>; 2],
}

/// 窓の余白の部品と描画面の余白の部品（付いていなければ `None`）。
type Components = (Vec<Option<InsetsPx>>, Vec<Option<InsetsPx>>);

impl Stage {
    fn picture(&mut self) -> (Picture, Components) {
        let mut windows: Vec<Entity> = self
            .world
            .query_filtered::<Entity, With<Window>>()
            .iter(&self.world)
            .collect();
        windows.sort();
        let mut surfaces: Vec<Entity> = self
            .world
            .query_filtered::<Entity, With<SurfaceGraphics>>()
            .iter(&self.world)
            .collect();
        surfaces.sort();
        let mut state = SystemState::<SurfaceReadback>::new(&mut self.world);
        let readback = state.get(&self.world).expect("SurfaceReadback");
        let world = &self.world;
        let pixels = surfaces
            .iter()
            .map(|&e| {
                let size = world.get::<SurfaceGraphics>(e).expect("描画面").size;
                let bytes = match readback.read_all(e) {
                    SurfaceImage::Pixels { bytes, .. } => Some(bytes),
                    _ => None,
                };
                ([size.0, size.1], written_offset(world, e), bytes)
            })
            .collect();
        let hits = [0, 1].map(|scope| {
            let owner = self.owner(scope);
            let [w, h] = self.outline(scope);
            (-32..h + 32)
                .step_by(16)
                .flat_map(|y| (-32..w + 32).step_by(16).map(move |x| (x, y)))
                .filter(|&(x, y)| surface_alpha_hits(world, owner, x, y))
                .collect::<Vec<_>>()
        });
        assert!(!hits[0].is_empty(), "前提: 当たる画素がある");
        let picture = Picture {
            windows: windows
                .iter()
                .map(|&w| (standing_of(world, w), written_offset(world, w)))
                .collect(),
            surfaces: pixels,
            hits,
        };
        let components = (
            windows
                .iter()
                .map(|&w| world.get::<WindowInsets>(w).map(|i| i.0))
                .collect(),
            surfaces
                .iter()
                .map(|&e| world.get::<SurfaceInsets>(e).map(|i| i.0))
                .collect(),
        );
        (picture, components)
    }
}

/// 走りごとに違う時刻と偽の取っ手を伏せた記録の文。
fn masked(line: &str) -> String {
    let field = |f: &str| {
        let kept = ["t_us=", "hwnd="]
            .into_iter()
            .find(|key| f.starts_with(key));
        kept.map_or_else(|| f.to_owned(), str::to_owned)
    };
    line.split(' ').map(field).collect::<Vec<_>>().join(" ")
}

/// 余白を渡さない走り・0 を渡し続ける走り・広げてから 0 へ戻した走りは、どれも余白の前と同じ姿で、
/// その後の同じ操作で同じ指令・描き直し・記録になる。
#[test]
fn never_passed_passed_zero_and_back_to_zero_look_and_behave_the_same() {
    let base = InsetsPx {
        left: 137,
        top: 211,
        right: 53,
        bottom: 89,
    };
    let [never, zero, back] =
        [(true, false), (false, false), (false, true)].map(|(never_passes, widens)| {
            let mut stage = Stage::built(base, never_passes);
            // 足場が窓に置く 0 の部品を外し、本番と同じく部品の無い所から始める。
            for scope in [0, 1] {
                let window = stage.character(scope);
                stage.world.entity_mut(window).remove::<WindowInsets>();
            }
            let before = stage.picture();
            if widens {
                stage.frame("広げる", &[ONE]);
                let wide = stage.picture().0;
                assert_ne!(wide, before.0, "較正: 広げると姿が変わる");
                assert_eq!(wide.windows.len(), before.0.windows.len());
                assert_eq!(wide.surfaces.len(), before.0.surfaces.len());
                stage.frame("戻す", &[ZERO]);
                assert_eq!(stage.picture().0, before.0, "余白の前と同じ");
            } else {
                // 広げて戻す走りと同じ枚数のフレームを回し、記録のフレーム番号をそろえる。
                stage.frame("何もしない", &[]);
                stage.frame("何もしない 2", &[]);
                assert_eq!(stage.picture(), before);
            }
            stage.frame("落ち着く 2", &[]);
            let played: Vec<_> = [
                &[][..],
                &[Face(1)],
                &[Shift(-12.0, -7.0)],
                &[MoveTo(700)],
                &[Face(0), Dpi(192)],
                &[],
            ]
            .iter()
            .enumerate()
            .map(|(i, acts)| {
                let seen = stage.run(&format!("同じ操作 {i}"), acts);
                let rects: Vec<RectI> = seen.landed.iter().map(|&(_, rect)| rect).collect();
                let lines: Vec<_> = seen
                    .lines
                    .into_iter()
                    // 所要の報告は実時間 1 秒ごとに出るので、比べる区間に入るかは速さ次第で決まる。
                    .filter(|(_, target, _)| target != "areka_runtime::frame_cost")
                    .map(|(level, target, message)| (level, target, masked(&message)))
                    .collect();
                (rects, seen.visits, seen.redraws, lines)
            })
            .collect();
            (before, played, stage.picture())
        });
    let (before, played, after) = never;
    let none = |side: &Components| side.0.iter().chain(&side.1).all(Option::is_none);
    assert!(none(&before.1), "渡さない走りに部品は無い");
    assert!(none(&after.1), "操作の後も部品は無い");
    assert!(
        played.iter().any(|p| !p.3.is_empty()),
        "較正: 記録を読めている"
    );
    assert_eq!(zero.0, before, "0 を渡しても部品は付かない");
    assert_eq!(zero.1, played);
    assert_eq!(zero.2, after);
    assert_eq!(back.0.0, before.0);
    assert_eq!(back.1, played);
    assert_eq!(back.2.0, after.0);
    // 戻した走りにだけ、0 を書いた本体の部品が残る。
    let written = |side: &[Option<InsetsPx>]| side.iter().flatten().copied().collect::<Vec<_>>();
    assert_eq!(written(&back.2.1.0), [InsetsPx::default()]);
    assert_eq!(written(&back.2.1.1), [InsetsPx::default()]);
}
