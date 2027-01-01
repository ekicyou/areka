//! シェルとゴーストの切り替えで、新しい絵・新しい余白・頭からの値が同じフレームに揃うこと（窓は出さない・GPU の装置を使う）。
//!
//! シェルはファイルから読み、差し替えの相・本物の seriko・表示の橋渡しを通して切り替える。seriko が出した指令は
//! 1 度受け止め、テストが決めたフレームへ届ける。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use areka_actor::{ActorHandle, RetainedReceiver, RetainedSender, reply_channel, retained_channel};
use areka_emo_compose::ComposeMode;
use areka_emo_present::EmoPresenter;
use areka_emo_text::actor::TextLayerRuntime;
use areka_emo_text::state::TextLayerConfig;
use areka_interface::seat_ghost::SeatGhost;
use areka_interface::skin::{SkinCandidate, SkinKind};
use areka_kanade::TalkGap;
use areka_placement::display_scaling::DisplayScaling;
use areka_placement::follow::OffsetBase;
use areka_placement::raise_on_talk::RaiseOnTalkSetting;
use areka_placement::resolver::{Anchor, PointPx, ScopePlacement, SizePx};
use areka_placement::seat::{
    GhostSeatIndex, GhostSeatNames, in_seat_map, put_in_seat_map, take_from_seat_map,
};
use areka_placement::seat_windows::put_seat_state;
use areka_placement::source::{GhostTitles, load_balloon_author_dpi};
use areka_placement::spawn::spawn_ghost_windows;
use areka_seriko::{SerikoLoopConfig, SerikoSink, SurfaceResolver, spawn_seriko};
use dola::TimeSpan;
use dola::cue::CueSink;
use log_capture_kit::capture;
use wintf::ecs::RectI;

use super::*;
use crate::adapter::PresentBridge;
use crate::app_exit::close_windows_for_restart;
use crate::assets::build_boot_assets_with_shell;
use crate::assets::composite_tests::{Fixture, fixture, write_shell};
use crate::frame::frame_system;
use crate::frame::shared_test_support::wiring_with;
use crate::frame::shell_carry_composite_tests::{built, emote};
use crate::frame::test_support::placement_basis;
use crate::sample_test_support::emo2_balloon_root;
use crate::shell_locator::RootsShellLocator;
use crate::skin_switch::{SkinSwitchInFlight, SkinSwitchStage};
use crate::switch_assets::{SwapBuilt, SwapSlot};

#[path = "keyframe_motion_balloon_tests.rs"]
mod balloon;

#[path = "keyframe_motion_count_tests.rs"]
mod count;

/// `from` から `to` まで 4 秒で動く定義。
fn walk(name: &str, target: &str, from: i32, to: impl Display, more: &str) -> String {
    format!(
        "keyframe.{name}\n{{\ntarget,{target}\ntime,4s\neasing,linear\n{more}\n\
         frame,0%,{from}\nframe,100%,{to}\n}}\n"
    )
}

/// 面 0 の要素 1 の点 `dot` が `step`・要素 2 の白い点が `tide` で動くシェル。`tide` は全部の相手が分け合い、
/// 終わらない。サーフェス自身には、使えない回転も当たっている。
fn moving(dot: &str, step: (i32, impl Display), tide: (&str, i32, i32)) -> String {
    let (along, from, to) = tide;
    [
        &*walk("step", "translate-x", step.0, step.1, "fill-mode,forwards"),
        &walk(
            "tide",
            along,
            from,
            to,
            "iteration-count,infinite\noption,shared",
        ),
        "keyframe.turn\n{\ntarget,rotate\ntime,1s\nframe,50%,30deg\n}\n",
        "surface0\n{\nelement0,overlay,ground.png,0,0\n",
        &format!("element1,overlay,{dot}.png,0,0,--keyframe,step\n"),
        "element2,overlay,white.png,0,0,--keyframe,tide\nkeyframe,turn\n}\n",
    ]
    .concat()
}

/// 外形は `big` だけが 40×10 で、ほかは 16×2。余白は左から左・上・右・下。
/// - `own`: 赤が左、白が右へはみ出す（6, 0, 7, 0）
/// - `other`: 要素と定義の名前は `own` と同じで、緑が右、白が上へはみ出す（0, 5, 9, 0）
/// - `slim`: 白が少しだけ右へはみ出す（0, 0, 3, 0）
/// - `big`: 外形が大きく、緑が右、白が上へはみ出す（0, 5, 9, 0）
/// - `still`: 動きが無い
/// - `hop`: 青が 2 秒ごとに跳ぶ（0, 0, 7, 0）
/// - `lean`: 赤が 4 秒で 0.5em 左へ、白が右へはみ出す（0.5em, 0, 7, 0）
fn shells() -> Fixture {
    let fixture = fixture("");
    let hop = "keyframe.hop\n{\ntarget,translate-x\ntime,4s\neasing,step-end\n\
        iteration-count,infinite\nframe,0%,20\nframe,50%,22\nframe,100%,22\n}\n\
        surface0\n{\nelement0,overlay,ground.png,0,0\nelement1,overlay,blue.png,0,0,--keyframe,hop\n}\n";
    let still = "surface0\n{\nelement0,overlay,ground.png,0,0\nelement1,overlay,blue.png,0,0\n}\n";
    for (folder, text) in [
        ("own", &*moving("red", (-6, -2), ("translate-x", 18, 22))),
        ("other", &moving("green", (24, 20), ("translate-y", -5, -1))),
        ("slim", &moving("red", (8, 12), ("translate-x", 14, 18))),
        ("big", &moving("green", (48, 44), ("translate-y", -5, -1))),
        (
            "lean",
            &moving("red", (0, "-0.5em"), ("translate-x", 18, 22)),
        ),
        ("still", still),
        ("hop", hop),
    ] {
        write_shell(&fixture.ghost(), folder, text, "");
        let dir = fixture.ghost().join("shell").join(folder);
        for (name, [b, g, r, a]) in DOTS {
            let dot = image::RgbaImage::from_pixel(1, 1, image::Rgba([r, g, b, a]));
            dot.save(dir.join(format!("{name}.png"))).expect("絵を書く");
        }
        let (w, h) = if folder == "big" { (40, 10) } else { (16, 2) };
        let ground = image::RgbaImage::new(w, h);
        ground.save(dir.join("ground.png")).expect("絵を書く");
    }
    fixture
}

/// 席に据えた seriko と、その指令をフレームへ届ける線。
struct Voice {
    sink: SerikoSink,
    actor: Option<ActorHandle>,
    said: RetainedReceiver<PresentCommand>,
    frame: RetainedSender<PresentCommand>,
}

/// ゴーストの居る席を並べ、フレームを画面まで回す場。
struct Desktop {
    world: World,
    desk: Desk,
    voices: BTreeMap<GhostSeatId, Voice>,
    /// 起こした跡を今の時刻で読んでも、預けた期限が消えないだけ先の時刻。
    start: TimePoint,
    /// 最後のフレームに残った、使えない動きの記録の数。
    ignored: usize,
    fixture: Fixture,
    /// ゴーストを起こすときのバルーン。
    balloon: PathBuf,
    _gpu: GpuPermit,
}

const FIRST: GhostSeatId = GhostSeatId::FIRST;

/// スコープ 0 と 1 の窓を、作業領域の下端に `x` から並べる。
fn open_windows(world: &mut World, seat: GhostSeatId, x: i32) {
    let places = [0, 1].map(|scope: usize| {
        let (x, offset) = (x + 200 * scope as i32, PointPx { x: 100, y: -25 });
        ScopePlacement {
            scope,
            char_pos: PointPx { x, y: 1344 },
            char_size: SizePx { w: 100, h: 100 },
            balloon_pos: PointPx {
                x: x + 100,
                y: 1319,
            },
            balloon_size: SizePx { w: 100, h: 100 },
            balloon_offset: offset,
            balloon_offset_base: OffsetBase::unpinned(offset),
            balloon_limit: false,
            anchor: Anchor::Bottom,
            balloon_keyword_base: None,
        }
    });
    let titles = GhostTitles::from_scope_titles([(0, "a".into()), (1, "b".into())]);
    spawn_ghost_windows(world, seat, &places, &titles);
}

impl Desktop {
    /// 最初の席でシェル `folder` のゴーストを起こす。面はまだ出していない。
    fn new(folder: &str) -> Self {
        Self::with_balloon(folder, shells(), emo2_balloon_root())
    }

    fn with_balloon(folder: &str, fixture: Fixture, balloon: PathBuf) -> Self {
        let (mut world, _) = screen_world();
        let gpu = gpu_on(&mut world);
        let desk = Desk::adopt(&mut world, InsetsPx::default());
        let mut desktop = Self {
            world,
            desk,
            voices: BTreeMap::new(),
            start: dola::now() + TimeSpan::from_millis(3_600_000),
            ignored: 0,
            fixture,
            balloon,
            _gpu: gpu,
        };
        desktop.seat_ghost(FIRST, folder);
        desktop
    }

    /// 面 0 を出した最初のフレーム（0 秒）まで進める。
    fn shown(folder: &str) -> Self {
        let mut desktop = Self::new(folder);
        desktop.say(FIRST, "0");
        desktop.frame(0);
        desktop
    }

    /// もう 1 つの席を作り、シェル `folder` のゴーストを起こす。
    fn another_seat(&mut self, folder: &str) -> GhostSeatId {
        let names = GhostSeatNames {
            name: "べ-ghost".into(),
            sakura_name: "べ".into(),
        };
        let (seat, entity) = GhostSeatIndex::allocate(&mut self.world, names);
        let settings = (DisplayScaling::default(), RaiseOnTalkSetting::new(true));
        self.world.entity_mut(entity).insert(settings);
        open_windows(&mut self.world, seat, 300);
        self.desk.adopt_new(&mut self.world);
        self.seat_ghost(seat, folder);
        seat
    }

    /// 窓の在る席に、起動と同じ資産・seriko・結線を据える。装着は次のフレームの相が行う。
    fn seat_ghost(&mut self, seat: GhostSeatId, folder: &str) {
        let (fixture, roots) = (&self.fixture, self.fixture.roots());
        let assets = build_boot_assets_with_shell(
            &fixture.ghost(),
            &self.balloon,
            &[0, 1],
            96,
            load_balloon_author_dpi(&self.balloon),
            Some(folder),
            &RootsShellLocator::new(move || roots),
            &fixture.defaults,
            ComposeMode::U8,
        )
        .expect("起動の資産を組める");
        let (tx, said) = retained_channel();
        let slot = SwapSlot::default();
        let animations = SerikoLoopConfig {
            shell_table: assets.loop_tables.shell.clone(),
            ..SerikoLoopConfig::disabled()
        };
        let (sink, actor) = spawn_seriko(
            SurfaceResolver::from_keys(assets.boxes.aliases.clone()),
            assets.static_binds.clone(),
            assets.bind_resolver.clone(),
            animations,
            PresentBridge::new(tx).with_swap_slot(slot.clone()),
        );
        let text = TextLayerRuntime::new(TextLayerConfig::default());
        let mut wiring = wiring_with(assets, Rc::new(RefCell::new(text)), EmoPresenter::new());
        wiring.swap_slot = std::sync::Arc::downgrade(&slot);
        let (frame, rx) = retained_channel();
        wiring.rx = rx;
        let ghost = SeatGhost::for_test(None, fixture.ghost()).with_seriko(sink.clone());
        let world = &mut self.world;
        put_in_seat_map(world, seat, ghost);
        put_seat_state(world, seat, placement_basis(BTreeMap::new(), 2));
        put_in_seat_map(world, seat, wiring);
        let voice = Voice {
            sink,
            actor: Some(actor),
            said,
            frame,
        };
        self.voices.insert(seat, voice);
    }

    /// 席の 2 つのスコープに `\s[key]` を当て、次のフレームへ届ける。
    fn say(&mut self, seat: GhostSeatId, key: &str) {
        let voice = self.voices.get_mut(&seat).expect("席");
        for scope in [0, 1] {
            voice.sink.emit(emote(scope, key));
        }
        self.deliver(seat, 2);
    }

    /// seriko の次の `count` 個の指令を、次のフレームへ届ける。
    fn deliver(&mut self, seat: GhostSeatId, count: usize) {
        let voice = &self.voices[&seat];
        for _ in 0..count {
            let command = voice.said.recv_timeout(Duration::from_secs(30));
            let command = command.expect("seriko が指令を出す");
            assert!(voice.frame.send(command).is_ok());
        }
    }

    fn at(&self, secs: u32) -> TimePoint {
        self.start + TimeSpan::from_millis(secs * 1_000)
    }

    /// 始まりから `secs` 秒のフレームを、全部の席で画面まで回す。
    fn frame(&mut self, secs: u32) {
        let now = self.at(secs);
        let (world, desk) = (&mut self.world, &mut self.desk);
        world.insert_resource(FrameTime(now));
        world.resource_mut::<FrameCount>().0 += 1;
        let ((), events) = capture(|| {
            frame_system(world);
            to_screen(world, desk);
        });
        let named = events.iter().filter_map(|e| e.field_str("event"));
        self.ignored = named.filter(|&e| e == "keyframe_motion_ignored").count();
    }

    /// 台詞の切れ目に達し、シェル `folder` の資産も揃ったフレーム（`secs` 秒）。ここで seriko へ差し替えを
    /// 頼むので、画面はまだ前のシェルのまま。続く [`Self::deliver`] が 1 つのスコープずつ置き換えを届ける。
    fn ask_shell(&mut self, folder: &str, secs: u32) {
        let dir = self.fixture.ghost().join("shell").join(folder);
        let built = built(&self.fixture, folder);
        self.ask(SkinKind::Shell, &dir, built, secs);
    }

    fn ask(&mut self, kind: SkinKind, dir: &Path, built: SwapBuilt, secs: u32) {
        let folder = dir.file_name().expect("フォルダの名前");
        let (gap_tx, gap) = reply_channel();
        let reached = TalkGap::Reached {
            marked: None,
            script: None,
        };
        assert!(gap_tx.send(reached).is_ok());
        let flight = SkinSwitchInFlight {
            kind,
            target: SkinCandidate {
                dir: dir.to_owned(),
                folder: folder.to_string_lossy().into_owned(),
                name: None,
                hidden: false,
                shared: false,
            },
            stage: SkinSwitchStage::Waiting {
                gap: Some(gap),
                gap_result: None,
                build: mpsc::channel().1,
                built: Some(built),
            },
        };
        put_in_seat_map(&mut self.world, FIRST, flight);
        self.frame(secs);
        assert!(self.switching(), "差し替えを頼んだ");
    }

    fn switching(&self) -> bool {
        in_seat_map::<SkinSwitchInFlight>(&self.world, FIRST).is_some()
    }

    /// 最初の席のシェルを `folder` に替える。`secs` 秒のフレームで頼み、次の秒のフレームで 2 つのスコープが替わる。
    /// 外形の大きさは同じなので、窓の立つ矩形は動かない。
    fn switch(&mut self, folder: &str, secs: u32) {
        self.ask_shell(folder, secs);
        let before = [0, 1].map(|scope| self.standing(scope));
        self.deliver(FIRST, 2);
        self.frame(secs + 1);
        assert!(!self.switching(), "差し替えを終えた");
        assert_eq!([0, 1].map(|scope| self.standing(scope)), before);
    }

    fn window(&self, seat: GhostSeatId, scope: usize) -> Entity {
        let windows = seat_windows(&self.world, seat).expect("窓の一式");
        windows.char_window(scope).expect("窓")
    }

    fn standing(&self, scope: usize) -> RectI {
        standing_of(&self.world, self.window(FIRST, scope))
    }

    /// 画面の点と、窓の余白（左・上・右・下）。
    fn seen(&mut self, seat: GhostSeatId, scope: usize) -> (Vec<String>, [i32; 4]) {
        let window = self.window(seat, scope);
        let margin = margin_of(&self.world, window);
        let sides = [margin.left, margin.top, margin.right, margin.bottom];
        (dots_of(&mut self.world, window), sides)
    }

    /// 最初の席のスコープ 0 の姿。
    fn body(&mut self) -> (Vec<String>, [i32; 4]) {
        self.seen(FIRST, 0)
    }

    /// `seat` の動きの相が、`secs` 秒のフレームで `next` に起こすか。ほかのテストも同じ跡を残しうるので、
    /// 待つか起こさないことは 1 度でもそうなれば、毎フレーム起こすことは毎回そうなれば、そうだとみなす。
    fn wakes(&mut self, seat: GhostSeatId, secs: u32, next: NextChange) -> bool {
        let _lock = tick_wake_lock();
        self.world.insert_resource(FrameTime(self.at(secs)));
        let mut wiring: RuntimeWiring = take_from_seat_map(&mut self.world, seat).expect("結線");
        let mut runs = (0..100).map(|_| {
            testing::clear();
            run_keyframe_motion_phase(&mut wiring, seat, &mut self.world, None);
            let woken = testing::woken();
            match next {
                NextChange::EveryFrame => woken,
                NextChange::At(at) => {
                    let before = TimePoint::from_ticks(at.as_ticks() - 1);
                    !woken && !testing::due_by(before) && testing::due_by(at)
                }
                NextChange::Never => !woken && !testing::due_by(TimePoint::MAX),
            }
        });
        let asked = if next == NextChange::EveryFrame {
            runs.all(|asked| asked)
        } else {
            runs.any(|asked| asked)
        };
        put_in_seat_map(&mut self.world, seat, wiring);
        asked
    }

    /// 席の seriko を止める。
    fn silence(&mut self, seat: GhostSeatId) {
        if let Some(mut voice) = self.voices.remove(&seat) {
            let _ = voice.sink.close();
            let _ = voice.actor.take().map(ActorHandle::join);
        }
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        for seat in self.voices.keys().copied().collect::<Vec<_>>() {
            self.silence(seat);
        }
    }
}

const OWN: [i32; 4] = [6, 0, 7, 0];
const OTHER: [i32; 4] = [0, 5, 9, 0];
const SLIM: [i32; 4] = [0, 0, 3, 0];
const HOP: [i32; 4] = [0, 0, 7, 0];

fn dots<const N: usize>(dots: [&str; N], margin: [i32; 4]) -> (Vec<String>, [i32; 4]) {
    (dots.map(str::to_owned).into(), margin)
}

#[test]
fn another_shell_appears_together_with_its_own_margin_and_first_values() {
    let mut desktop = Desktop::shown("own");
    assert_eq!(desktop.body(), dots(["red@-6", "white@18"], OWN));
    desktop.frame(1);
    assert_eq!(desktop.body(), dots(["red@-5", "white@19"], OWN));

    desktop.ask_shell("other", 2);
    assert_eq!(desktop.body(), dots(["red@-4", "white@20"], OWN));
    desktop.deliver(FIRST, 2);
    desktop.frame(3);
    assert_eq!(desktop.body(), dots(["white@0,-5", "green@24"], OTHER));
    desktop.frame(4);
    assert_eq!(desktop.body(), dots(["white@0,-4", "green@23"], OTHER));
}

#[test]
fn a_shell_of_another_size_brings_its_size_margin_and_values_in_one_frame() {
    let mut desktop = Desktop::shown("own");
    let rect = |left, top, right, bottom| RectI {
        left,
        top,
        right,
        bottom,
    };
    desktop.ask_shell("big", 1);
    assert_eq!(desktop.body(), dots(["red@-5", "white@19"], OWN));
    assert_eq!(desktop.standing(0), rect(1692, 1442, 1708, 1444));
    desktop.deliver(FIRST, 2);
    // 下端と横の中心を保ったまま、外形が広がる。
    for (secs, seen) in [
        (2, ["white@0,-5", "green@48"]),
        (3, ["white@0,-4", "green@47"]),
    ] {
        desktop.frame(secs);
        assert_eq!(desktop.body(), dots(seen, OTHER));
        assert_eq!(desktop.standing(0), rect(1680, 1434, 1720, 1444));
    }
}

#[test]
fn a_narrower_margin_arrives_in_the_frame_of_the_new_picture() {
    let mut desktop = Desktop::shown("own");
    desktop.switch("slim", 1);
    assert_eq!(desktop.body(), dots(["red@8", "white@14"], SLIM));
    desktop.frame(3);
    assert_eq!(desktop.body(), dots(["red@9", "white@15"], SLIM));
    desktop.switch("own", 4);
    assert_eq!(desktop.body(), dots(["red@-6", "white@18"], OWN));
    desktop.frame(6);
    assert_eq!(desktop.body(), dots(["red@-5", "white@19"], OWN));
}

#[test]
fn a_shell_without_a_motion_leaves_no_margin_no_value_and_no_wake() {
    let _every = draw_every_change();
    let mut desktop = Desktop::shown("own");
    assert!(desktop.wakes(FIRST, 0, NextChange::EveryFrame));
    desktop.switch("still", 1);
    for secs in [2, 3] {
        assert_eq!(desktop.body(), dots(["blue@0"], [0; 4]), "{secs} 秒");
        assert!(desktop.wakes(FIRST, secs, NextChange::Never), "{secs} 秒");
        desktop.frame(secs + 1);
    }
    desktop.switch("own", 5);
    assert_eq!(desktop.body(), dots(["red@-6", "white@18"], OWN));
    desktop.frame(7);
    assert_eq!(desktop.body(), dots(["red@-5", "white@19"], OWN));
    assert!(desktop.wakes(FIRST, 7, NextChange::EveryFrame));
}

#[test]
fn a_shell_read_again_starts_over_and_tells_its_unusable_motion_once_more() {
    let mut desktop = Desktop::shown("own");
    assert_eq!(desktop.ignored, 1);
    desktop.frame(1);
    assert_eq!(desktop.ignored, 0);

    desktop.ask_shell("own", 2);
    assert_eq!(desktop.body(), dots(["red@-4", "white@20"], OWN));
    assert_eq!(desktop.ignored, 0);
    desktop.deliver(FIRST, 2);
    desktop.frame(3);
    assert_eq!(desktop.body(), dots(["red@-6", "white@18"], OWN));
    assert_eq!(desktop.ignored, 1);
    desktop.frame(4);
    assert_eq!(desktop.body(), dots(["red@-5", "white@19"], OWN));
    assert_eq!(desktop.ignored, 0);
}

#[test]
fn both_scopes_replaced_in_one_frame_start_over_together() {
    let mut desktop = Desktop::shown("own");
    desktop.switch("other", 1);
    for scope in [0, 1] {
        let first = dots(["white@0,-5", "green@24"], OTHER);
        assert_eq!(desktop.seen(FIRST, scope), first, "スコープ {scope}");
    }
    assert_eq!(desktop.ignored, 1);
}

/// seriko は置き換えを 1 つのスコープずつ送るので、取り出しが間に入ると 2 つのフレームに分かれる。
#[test]
fn scopes_replaced_in_consecutive_frames_each_start_over_in_their_own_frame() {
    for (folder, [early, next]) in [
        (
            "other",
            [["white@0,-5", "green@24"], ["white@0,-4", "green@23"]],
        ),
        ("own", [["red@-6", "white@18"], ["red@-5", "white@19"]]),
    ] {
        let margin = if folder == "own" { OWN } else { OTHER };
        let mut desktop = Desktop::shown("own");
        desktop.ask_shell(folder, 1);
        desktop.deliver(FIRST, 1);
        desktop.frame(2);
        assert!(desktop.switching(), "{folder}: もう片方を待つ");
        assert_eq!(desktop.body(), dots(early, margin), "{folder}");
        let old = dots(["red@-4", "white@20"], OWN);
        assert_eq!(desktop.seen(FIRST, 1), old, "{folder}");
        assert_eq!(desktop.ignored, 1, "{folder}");

        desktop.deliver(FIRST, 1);
        desktop.frame(3);
        assert!(!desktop.switching(), "{folder}: 終えた");
        assert_eq!(desktop.body(), dots(next, margin), "{folder}");
        assert_eq!(desktop.seen(FIRST, 1), dots(early, margin), "{folder}");
        assert_eq!(desktop.ignored, 0, "{folder}");
    }
}

/// もう片方の席は `own` か `hop` で動き続ける。`own` は、切り替える席の前のシェルとも後のシェルとも同じ定義を持つ。
#[test]
fn a_switch_in_one_seat_changes_nothing_in_the_other_seat() {
    let _every = draw_every_change();
    let mut desktop = Desktop::shown("own");
    let same = desktop.another_seat("own");
    desktop.say(same, "0");
    desktop.frame(1);
    assert_eq!(desktop.seen(same, 0), dots(["red@-6", "white@18"], OWN));
    desktop.switch("own", 2);
    assert_eq!(desktop.body(), dots(["red@-6", "white@18"], OWN));
    assert_eq!(desktop.seen(same, 0), dots(["red@-4", "white@20"], OWN));
    assert_eq!(desktop.ignored, 1, "切り替えた席の分だけ");
    desktop.switch("still", 4);
    assert_eq!(desktop.body(), dots(["blue@0"], [0; 4]));
    assert_eq!(desktop.seen(same, 0), dots(["red@-2", "white@18"], OWN));
    assert!(desktop.wakes(same, 5, NextChange::EveryFrame));

    let mut desktop = Desktop::shown("own");
    let hop = desktop.another_seat("hop");
    desktop.say(hop, "0");
    desktop.frame(1);
    assert_eq!(desktop.seen(hop, 0), dots(["blue@20"], HOP));
    let jump = NextChange::At(desktop.at(3));
    assert!(desktop.wakes(hop, 1, jump));
    desktop.switch("still", 1);
    assert_eq!(desktop.seen(hop, 0), dots(["blue@20"], HOP));
    assert!(desktop.wakes(hop, 2, jump));
    assert!(desktop.wakes(FIRST, 2, NextChange::Never));
    desktop.frame(3);
    assert_eq!(desktop.seen(hop, 0), dots(["blue@22"], HOP));
}

/// 窓を閉じる口は本番と同じ物で、起こし直す側は、同じ席に窓・資産・seriko・結線を据え直すところから始める。
#[test]
fn another_ghost_in_the_same_seat_starts_over_and_leaves_the_other_seat_alone() {
    let mut desktop = Desktop::shown("own");
    let other = desktop.another_seat("own");
    desktop.say(other, "0");
    desktop.frame(1);

    desktop.silence(FIRST);
    let _closed = close_windows_for_restart(&mut desktop.world, FIRST);
    open_windows(&mut desktop.world, FIRST, 900);
    desktop.desk.adopt_new(&mut desktop.world);
    desktop.seat_ghost(FIRST, "own");
    desktop.frame(2);
    assert_eq!(desktop.seen(other, 0), dots(["red@-5", "white@19"], OWN));
    desktop.say(FIRST, "0");
    desktop.frame(3);
    assert_eq!(desktop.body(), dots(["red@-6", "white@18"], OWN));
    assert_eq!(desktop.seen(other, 0), dots(["red@-4", "white@20"], OWN));
    assert_eq!(desktop.ignored, 1, "起こし直したゴーストの分だけ");
}
