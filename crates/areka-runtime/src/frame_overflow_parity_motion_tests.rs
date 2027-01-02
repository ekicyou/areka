//! サーフェス自身が動くシェルと止まったシェルへ同じ台本と同じドラッグを流し、立つ位置・バルーンの位置・
//! 覚えた位置・SHIORI に答える値・シェルの中の箱が同じであること（窓は出さない・GPU の装置を使う）。
//!
//! 動くシェルは余白を自分で広げる。どのフレームでも絵を読み、動きが働いていることも見る。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};

use areka_actor::{RetainedSender, retained_channel};
use areka_emo_compose::{BindSet, ComposeMode, PatternState};
use areka_emo_present::{EmoPresenter, PresentCommand};
use areka_emo_text::actor::TextLayerRuntime;
use areka_emo_text::state::TextLayerConfig;
use areka_kanade::KanadeMsg;
use areka_placement::chain_finalize::AdjacencyMark;
use areka_placement::persist::{restore_and_judge, restored_scope_marks};
use areka_placement::resolver::ScopePlacement;
use areka_placement::seat::SeatMapForTest as _;
use areka_placement::seat_windows::SeatStateForTest as _;
use areka_placement::spawn::GhostWindows;
use areka_sylphya::PersistKey;
use bevy_ecs::hierarchy::Children;
use bevy_ecs::name::Name;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::ScheduleLabel;
use dola::TimeSpan;
use dola::cue::{ActorKey, CueCommand, CueSink, TalkCue};
use dola::time::testing::at_ms;
use wintf::ecs::window::insets_double::written_offset;
use wintf::ecs::world::{
    Composition, Draw, FrameCount, PostLayout, PreRenderSurface, RenderSurface,
};
use wintf::ecs::{DPI, FrameTime, InsetsPx, RectI, Visual};

use crate::assets::build_boot_assets_with_shell;
use crate::assets::composite_tests::{Fixture, fixture, write_shell};
use crate::frame::persist_test_support::{
    PersistStore, boot_remembered, prep_placements, work_area_snapshot,
};
use crate::frame::shared_test_support::attach_kanade;
use crate::frame::test_support::{PerTargetSizes, gpu_on, placement_basis, zero_clock};
use crate::frame::{RuntimeWiring, frame_system};
use crate::move_cue::MoveCueSink;
use crate::overflow_parity_test_support::{
    Desk, Step, bare_screen_world, margin_of, standing_of, step, surface_owner, surface_pixels,
};
use crate::sample_test_support::emo2_balloon_root;
use crate::scope_scale::{ScopeScaleCells, scaling_text};
use crate::shell_locator::RootsShellLocator;
use crate::spine::GpuPermit;
use crate::target_map::{TargetWindow, shell_target};

/// 16 秒で、右へ 80 px・上へ 48 px 寄り、1.8 倍に広がり、濃さが 20% まで下がる。
const MOTIONS: &str = "\
keyframe.sway\n{\ntarget,translate\ntime,16s\neasing,linear\nframe,0%,0 0\nframe,100%,80 -48\n}\n\
keyframe.swell\n{\ntarget,scaling\ntime,16s\neasing,linear\nframe,0%,100%\nframe,100%,180%\n}\n\
keyframe.fade\n{\ntarget,alpha\ntime,16s\neasing,linear\nframe,0%,100%\nframe,100%,20%\n}\n";

/// 2 つの面の絵（外形いっぱいの 1 色）の大きさ。
const PICTURE: (u32, u32) = (200, 120);
/// 2 つのスコープの面。箱 `talk` は面 0 にだけ在る。
const FACES: [u32; 2] = [0, 10];

const SHELLS: [&str; 2] = ["still", "moving"];

fn shells() -> Fixture {
    let fixture = fixture("");
    for (folder, own) in SHELLS.into_iter().zip(["", "keyframe,sway,swell,fade\n"]) {
        let text = format!(
            "{MOTIONS}balloon.talk\n{{\nsize,100,40\n}}\n\
             surface0\n{{\nelement0,overlay,body.png,0,0\nelement1,balloon,talk,30,20\n{own}}}\n\
             surface10\n{{\nelement0,overlay,body.png,0,0\n{own}}}\n"
        );
        write_shell(&fixture.ghost(), folder, &text, "");
        let path = fixture.ghost().join("shell").join(folder).join("body.png");
        let body = image::RgbaImage::from_pixel(PICTURE.0, PICTURE.1, image::Rgba([255; 4]));
        body.save(path).expect("絵を書く");
    }
    fixture
}

/// 立つ矩形の左上から数えた、シェルの絵の左・上・右・下と、絵の濃さ（0〜255）。
type Picture = ([f64; 4], f64);

/// 大きさ `standing` の窓で、動き始めて `secs` 秒の絵。動きの中心は足元。
fn moved_picture(standing: RectI, secs: f64) -> Picture {
    let (w, h) = (
        f64::from(standing.right - standing.left),
        f64::from(standing.bottom - standing.top),
    );
    let grown = 1.0 + 0.05 * secs;
    let dx = 5.0 * secs * w / f64::from(PICTURE.0);
    let dy = -3.0 * secs * h / f64::from(PICTURE.1);
    let sides = [
        w / 2.0 * (1.0 - grown) + dx,
        h * (1.0 - grown) + dy,
        w / 2.0 * (1.0 + grown) + dx,
        h + dy,
    ];
    (sides, 255.0 * (1.0 - 0.05 * secs))
}

/// シェルの中の箱の、見え方の全部。
#[derive(Clone, Debug, PartialEq)]
struct BoxLook {
    /// 立つ矩形の左上から数えた、字の面の左上。
    at: (f32, f32),
    visible: bool,
    opacity: f32,
    width: usize,
    pixels: Vec<u8>,
    /// 文字の層が答える箱の四角。
    answered: String,
}

/// 席のゴースト。
struct Ghost {
    moving: bool,
    world: World,
    desk: Desk,
    windows: GhostWindows,
    shows: RetainedSender<PresentCommand>,
    script: MoveCueSink,
    heard: Receiver<KanadeMsg>,
    text: Rc<RefCell<TextLayerRuntime>>,
    scales: ScopeScaleCells,
    _gpu: GpuPermit,
}

impl Ghost {
    /// シェル `folder` のゴーストを `placements` に立て、0 秒のフレームで 2 体を出す。
    fn boot(
        fixture: &Fixture,
        folder: &str,
        store: &PersistStore,
        placements: &[ScopePlacement],
        marks: &BTreeMap<usize, Option<AdjacencyMark>>,
    ) -> Self {
        let mut world = bare_screen_world();
        world.insert_resource(work_area_snapshot());
        store.wire(&mut world);
        let heard = attach_kanade(&mut world);
        let not_shown = PerTargetSizes::new([(0, None), (1, None)]);
        let windows = boot_remembered(&mut world, placements, marks, &not_shown);
        let gpu = gpu_on(&mut world);
        world.put_first_seat_state(placement_basis(BTreeMap::new(), 2));
        let roots = fixture.roots();
        let assets = build_boot_assets_with_shell(
            &fixture.ghost(),
            &emo2_balloon_root(),
            &[0, 1],
            96,
            96,
            Some(folder),
            &RootsShellLocator::new(move || roots),
            &fixture.defaults,
            ComposeMode::U8,
        )
        .expect("起動の資産を組める");
        let (shows, show_rx) = retained_channel();
        let (cues, cue_rx) = mpsc::channel();
        let text = Rc::new(RefCell::new(TextLayerRuntime::new(
            TextLayerConfig::default(),
        )));
        let wiring = RuntimeWiring::new(
            EmoPresenter::new(),
            show_rx,
            cue_rx,
            mpsc::channel().1,
            mpsc::channel().1,
            Rc::clone(&text),
            zero_clock(),
            assets,
        );
        let scales = wiring.property_tables().scope_scale;
        world.put_first_seat_map(wiring);
        let desk = Desk::adopt(&mut world, InsetsPx::default());
        let mut ghost = Self {
            moving: folder == "moving",
            world,
            desk,
            windows,
            shows,
            script: MoveCueSink::new(cues, zero_clock()),
            heard,
            text,
            scales,
            _gpu: gpu,
        };
        ghost.run(0, "装着");
        for (scope, surface_id) in FACES.into_iter().enumerate() {
            ghost.present(PresentCommand::ShowSurface {
                target: shell_target(scope as u32),
                surface_id,
                binds: BindSet::default(),
                pattern: PatternState::default(),
                reply: None,
            });
        }
        ghost.frame(0, "初めの表示");
        ghost
    }

    fn present(&self, command: PresentCommand) {
        assert!(self.shows.send(command).is_ok());
    }

    /// 台本の `\![tokens]` を、`secs` 秒に `scope` が実行する。次のフレームで届く。
    fn tag(&mut self, scope: usize, secs: u32, tokens: &str) {
        let (name, rest) = tokens.split_once(',').expect("命令と引数");
        let tokens = rest.split(',').map(String::from).collect();
        self.script
            .emit(cue(scope, secs, CueCommand::command_carrier(name, tokens)));
    }

    /// `scope` が、今の面の上で `text` を話す。
    fn speak(&self, scope: usize, secs: u32, text: &str) {
        let key = FACES[scope].to_string();
        let mut layer = self.text.borrow_mut();
        layer.apply_cue(&cue(scope, secs, CueCommand::Emote { key }));
        layer.apply_cue(&cue(scope, secs, CueCommand::Text(text.into())));
    }

    /// `secs` 秒のフレームを画面まで回し、`name` で控え、2 体の絵が動きのとおりに見えることを確かめる。
    fn frame(&mut self, secs: u32, name: &str) {
        self.run(secs, name);
        for scope in [0, 1] {
            let window = self.body(scope);
            let standing = standing_of(&self.world, window);
            let moved_for = if self.moving { f64::from(secs) } else { 0.0 };
            let want = moved_picture(standing, moved_for);
            let got = self.picture(window);
            let near = |(a, b): (&f64, &f64)| (a - b).abs() <= 1.5;
            assert!(
                got.0.iter().zip(&want.0).all(near) && near((&got.1, &want.1)),
                "{name}: scope{scope} の絵 {got:?} が {want:?} でない"
            );
            assert_eq!(
                margin_of(&self.world, window) != InsetsPx::default(),
                self.moving,
                "{name}: 動くシェルだけが窓を広げる"
            );
        }
    }

    fn run(&mut self, secs: u32, name: &str) {
        let world = &mut self.world;
        world.insert_resource(FrameTime(at_ms(i64::from(secs) * 1_000)));
        world.resource_mut::<FrameCount>().0 += 1;
        frame_system(world);
        world.run_schedule(PostLayout);
        self.desk.settle(world, name);
        for schedule in [
            Draw.intern(),
            PreRenderSurface.intern(),
            RenderSurface.intern(),
            Composition.intern(),
        ] {
            world.run_schedule(schedule);
        }
        world.clear_trackers();
        let answers = self.answers();
        self.desk.note_remembered(answers);
    }

    fn body(&self, scope: usize) -> Entity {
        self.windows.char_window(scope).expect("キャラクターの窓")
    }

    fn balloon(&self, scope: usize) -> Entity {
        self.windows.balloon_window(scope).expect("バルーンの窓")
    }

    /// SHIORI に答える矩形・大きさ・倍率と、窓の濃さと、このフレームに SHIORI へ送った知らせ。
    fn answers(&self) -> Vec<String> {
        let mut answers = Vec::new();
        for scope in [0, 1] {
            let windows = [
                (TargetWindow::Shell, self.body(scope)),
                (TargetWindow::Balloon, self.balloon(scope)),
            ];
            for (kind, window) in windows {
                let RectI {
                    left,
                    top,
                    right,
                    bottom,
                } = self.desk.seen_frame(window);
                let scope = scope as u32;
                let ratio = self.scales.ratio(scope, kind);
                let scaling = ratio.map(|k| scaling_text(k, self.scales.tag(scope, kind)));
                let opacity = self.world.get::<Visual>(window).map(|v| v.opacity);
                answers.push(format!(
                    "scope{scope} {kind:?} rect={left},{top},{right},{bottom} scaling={scaling:?} \
                     dpi={:?} opacity={opacity:?}",
                    self.scales.dpi(scope, kind)
                ));
            }
        }
        answers.extend(self.heard.try_iter().filter_map(|message| match message {
            KanadeMsg::MoveFinished(f) => Some(format!("{:?}", f.notice)),
            KanadeMsg::RaiseEvent { id, references, .. } => Some(format!("{id} {references:?}")),
            _ => None,
        }));
        answers
    }

    /// 窓の中の実体 `child` の左上の、立つ矩形の左上からの位置。
    fn offset_in_standing(&self, window: Entity, child: Entity) -> (f32, f32) {
        let margin = margin_of(&self.world, window);
        let [root, own] = [window, child].map(|e| written_offset(&self.world, e).expect("見た目"));
        (
            root.0 + own.0 - margin.left as f32,
            root.1 + own.1 - margin.top as f32,
        )
    }

    fn picture(&mut self, window: Entity) -> Picture {
        let owner = surface_owner(&self.world, window);
        let at = self.offset_in_standing(window, owner);
        let (width, bytes) = surface_pixels(&mut self.world, owner);
        let density = bytes.chunks(4).map(|p| p[3]).max().expect("画素");
        // 縁の補間でにじんだ画素は数えない。
        let inked = bytes
            .chunks(4)
            .enumerate()
            .filter(|(_, p)| p[3] > density / 2);
        let (mut low, mut high) = ((usize::MAX, usize::MAX), (0, 0));
        for (x, y) in inked.map(|(i, _)| (i % width, i / width)) {
            low = (low.0.min(x), low.1.min(y));
            high = (high.0.max(x + 1), high.1.max(y + 1));
        }
        let along = |px: usize, from: f32| px as f64 + f64::from(from);
        let sides = [
            along(low.0, at.0),
            along(low.1, at.1),
            along(high.0, at.0),
            along(high.1, at.1),
        ];
        (sides, f64::from(density))
    }

    /// 控えた姿の列。World と装置の許可はここで手放す。
    fn finish(self) -> Vec<Step> {
        self.desk.finish()
    }

    /// スコープ 0 のシェルの中の箱。
    fn text_box(&mut self) -> BoxLook {
        let window = self.body(0);
        let children = self.world.get::<Children>(window).expect("窓の子");
        let named = |&e: &Entity| {
            let name = self.world.get::<Name>(e);
            name.is_some_and(|n| n.as_str() == "emo-text-box-surface:talk")
        };
        let surface = children.iter().find(named).expect("箱の字の面");
        let visual = self.world.get::<Visual>(surface).expect("見た目");
        let (visible, opacity) = (visual.is_visible, visual.opacity);
        let (width, pixels) = surface_pixels(&mut self.world, surface);
        let text = self.text.borrow();
        BoxLook {
            at: self.offset_in_standing(window, surface),
            visible,
            opacity,
            width,
            pixels,
            answered: format!("{:?}", text.shown_boxes(&ActorKey::from("0"))),
        }
    }
}

fn cue(scope: usize, secs: u32, command: CueCommand) -> TalkCue {
    TalkCue::scheduled(
        at_ms(i64::from(secs) * 1_000),
        TimeSpan::ZERO,
        ActorKey::from(scope.to_string()),
        command,
        TimeSpan::ZERO,
    )
}

/// 動くシェルと止まったシェルで `play` を回し、どの操作の後も同じ姿であることを確かめて、その列を返す。
fn same_with_a_motion(play: impl Fn(&Fixture, &str) -> Vec<Step>) -> Vec<Step> {
    let fixture = shells();
    let [still, moving] = SHELLS.map(|folder| play(&fixture, folder));
    assert_eq!(moving.len(), still.len(), "操作の数");
    for (got, want) in moving.iter().zip(&still) {
        assert_eq!(got, want, "操作 {}", want.name);
    }
    still
}

fn size(at: RectI) -> (i32, i32) {
    (at.right - at.left, at.bottom - at.top)
}

fn corner(at: RectI) -> (i32, i32) {
    (at.left, at.top)
}

#[test]
fn script_tags_and_a_surface_shift_do_the_same_to_a_moving_character() {
    let steps = same_with_a_motion(|fixture, folder| {
        let store = PersistStore::fake();
        let mut ghost = Ghost::boot(
            fixture,
            folder,
            &store,
            &prep_placements(),
            &BTreeMap::new(),
        );
        ghost.speak(1, 0, "あ");
        ghost.frame(1, "バルーンを出す");
        for scope in [0, 1] {
            ghost.tag(scope, 2, "set,alignmenttodesktop,free");
        }
        ghost.tag(0, 2, "move,--X=700,--Y=500");
        ghost.frame(2, "移動");
        ghost.tag(0, 3, "set,scaling,150");
        ghost.frame(3, "倍率");
        ghost.tag(
            1,
            4,
            "move,--X=10,--Y=-20,--base=0,--base-offset=right.bottom,--move-offset=left.bottom",
        );
        ghost.frame(4, "相方の大きさが基準の移動");
        ghost.tag(0, 5, "set,alpha,40");
        ghost.frame(5, "濃さ");
        ghost.tag(
            0,
            6,
            "moveasync,--X=900,--Y=620,--time=2000,--event=OnArrived",
        );
        ghost.frame(7, "時間つきの移動の途中");
        ghost.frame(8, "時間つきの移動の終わり");
        ghost.present(PresentCommand::MoveShift {
            target: shell_target(0),
            x: -37,
            y: 11,
        });
        ghost.frame(9, "面の move");
        ghost.tag(0, 10, "set,scaling,100,50,2000");
        ghost.frame(11, "時間つきの倍率の途中");
        ghost.frame(12, "時間つきの倍率の終わり");
        for scope in [0, 1] {
            for window in [ghost.body(scope), ghost.balloon(scope)] {
                let dpi = DPI::from_dpi(192, 192);
                ghost.world.entity_mut(window).insert(dpi);
            }
        }
        ghost.frame(13, "モニタの倍率 200%");
        ghost.finish()
    });
    let body = |name: &str| step(&steps, name).character(0);
    let told = |name: &str, what: &str| {
        let answers = &step(&steps, name).remembered;
        assert!(
            answers.iter().any(|a| a.contains(what)),
            "{name}: {answers:?}"
        );
    };
    assert_eq!(corner(body("移動")), (700, 500));
    assert_eq!(size(body("移動")), (200, 120));
    assert_eq!(size(body("倍率")), (300, 180));
    told(
        "倍率",
        "scope0 Shell rect=650,440,950,620 scaling=Some(\"150,150\")",
    );
    let partner = step(&steps, "相方の大きさが基準の移動").character(1);
    assert_eq!((partner.left, partner.bottom), (960, 600));
    told("濃さ", "opacity=Some(0.4)");
    assert_eq!(corner(body("時間つきの移動の途中")), (775, 530));
    assert_eq!(corner(body("時間つきの移動の終わり")), (900, 620));
    told("時間つきの移動の終わり", "position: Some((900, 620))");
    assert_ne!(
        corner(body("面の move")),
        corner(body("時間つきの移動の終わり"))
    );
    assert_eq!(size(body("時間つきの倍率の終わり")), (200, 60));
    assert_eq!(size(body("モニタの倍率 200%")), (400, 120));
    told("モニタの倍率 200%", "OnShellScaling");
}

#[test]
fn a_moving_character_is_remembered_and_comes_back_to_the_same_place() {
    let steps = same_with_a_motion(|fixture, folder| {
        let store = PersistStore::fake();
        let saved = || {
            let mut saved: Vec<(PersistKey, String)> = store.load().into_iter().collect();
            saved.sort_by_key(|(key, _)| format!("{key:?}"));
            saved
        };
        let mut ghost = Ghost::boot(
            fixture,
            folder,
            &store,
            &prep_placements(),
            &BTreeMap::new(),
        );
        ghost.frame(3, "動かす前");
        let (body, partner, balloon) = (ghost.body(0), ghost.body(1), ghost.balloon(0));
        for (window, by) in [
            (body, (-133, -90)),
            (partner, (-317, -70)),
            (balloon, (-45, -37)),
        ] {
            ghost.desk.drag(&mut ghost.world, window, by);
        }
        ghost.frame(7, "動かした後");
        let entries = saved();
        let remembered = entries
            .iter()
            .map(|(key, value)| format!("{key:?}={value}"));
        ghost.desk.note_remembered(remembered.collect());
        let mut steps = ghost.finish();

        let (placements, clamped) =
            restore_and_judge(prep_placements(), &entries, &work_area_snapshot());
        assert!(!clamped, "前提: 作業領域の中に戻る");
        let marks = restored_scope_marks(&entries, &placements);
        let mut ghost = Ghost::boot(fixture, folder, &store, &placements, &marks);
        ghost.frame(5, "次の起動");
        assert_eq!(saved(), entries, "次の起動で書き換えない");
        steps.extend(ghost.finish());
        steps
    });
    let (before, after) = (step(&steps, "動かす前"), step(&steps, "動かした後"));
    assert_eq!(after.character(0).left, before.character(0).left - 133);
    assert_eq!(after.character(1).left, before.character(1).left - 317);
    assert_eq!(after.balloon(0).top, before.balloon(0).top - 37);
    assert!(!after.remembered.is_empty(), "前提: 位置を覚えた");
    let back = step(&steps, "次の起動");
    for scope in [0, 1] {
        assert_eq!(back.character(scope), after.character(scope));
        assert_eq!(back.balloon(scope), after.balloon(scope));
    }
}

#[test]
fn a_text_box_in_the_shell_keeps_its_place_and_density_while_the_surface_moves() {
    let fixture = shells();
    let [still, moving] = SHELLS.map(|folder| {
        let store = PersistStore::fake();
        let mut ghost = Ghost::boot(
            &fixture,
            folder,
            &store,
            &prep_placements(),
            &BTreeMap::new(),
        );
        ghost.speak(0, 0, "あいう");
        let mut looks = Vec::new();
        for secs in [1, 4, 8, 12] {
            ghost.frame(secs, "話した後");
            looks.push(ghost.text_box());
        }
        ghost.tag(0, 13, "set,scaling,150");
        ghost.tag(0, 13, "set,alpha,40");
        ghost.frame(14, "台本の倍率と濃さ");
        looks.push(ghost.text_box());
        looks
    });
    let [first, .., scaled] = &still[..] else {
        panic!("前提: 2 つ以上のフレーム");
    };
    assert!(
        first.pixels.chunks(4).any(|p| p[3] == 255),
        "前提: 字が在る"
    );
    assert!(first.visible && !first.answered.contains("[]"));
    assert_ne!(scaled.at, first.at, "前提: 台本の倍率では動く");
    for (i, (got, want)) in moving.iter().zip(&still).enumerate() {
        assert!(got.pixels == want.pixels, "{i}: 箱の字の画素");
        let plain = |look: &BoxLook| BoxLook {
            pixels: Vec::new(),
            ..look.clone()
        };
        assert_eq!(plain(got), plain(want), "{i}");
    }
}
