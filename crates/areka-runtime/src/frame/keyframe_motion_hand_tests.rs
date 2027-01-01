//! 台帳の答えが、余白・値・記録の口へ届くこと（窓は出さない・GPU の装置を使う）。

use std::collections::BTreeMap;

use areka_emo_compose::keyframe::CopiedFrom;
use areka_emo_compose::{AssetColorSpace, LenderFacts, LenderKey, Lenders};
use areka_emo_present::OverflowMargin;
use areka_parsers::package::ScopeBinds;
use areka_parsers::shell::LenderId;
use wintf::ecs::GraphicsCore;
use wintf::ecs::world::tick_waker::testing;

use super::super::super::test_support::{capture_logs, count_level, gpu_on, tick_wake_lock};
use super::*;
use crate::spine::GpuPermit;

#[path = "keyframe_motion_wake_tests.rs"]
mod wake;

#[cfg(target_pointer_width = "64")]
#[path = "keyframe_motion_frames_tests.rs"]
mod frames;

/// スコープ 0 のシェル。
const BODY: TargetId = TargetId(0);

/// 2 秒で右へ 1 px から 3 px まで動いて止まる `slide` と、1em 動く `lean` と、サーフェス自身には使えない `turn`。
const DEFS: &str = "\
keyframe.slide\n{\ntarget,translate-x\ntime,2s\neasing,linear\nfill-mode,forwards\nframe,0%,1\nframe,100%,3\n}\n\
keyframe.lean\n{\ntarget,translate-x\ntime,10s\nframe,100%,1em\n}\n\
keyframe.turn\n{\ntarget,rotate\ntime,1s\nframe,50%,30deg\n}\n";

/// 面 0 の絵が `slide` で動き、面 1 の絵が `lean` で動く。
const SLIDING: &str = "\
surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,slide\n}\n\
surface1\n{\nelement0,overlay,body.png,0,0,--keyframe,lean\n}\n";

/// 面 0 の絵が動き、面 0 自身に使えない動きも当たっている。
const TURNING: &str =
    "surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,slide\nkeyframe,turn\n}\n";

/// 描ける席。装置の許可は、結線と World の後に返す。
struct Stage {
    rig: Rig,
    _gpu: GpuPermit,
}

impl Stage {
    fn new(surfaces: &str) -> Self {
        Self::over(shell_with(
            &format!("{DEFS}{surfaces}"),
            CopiedBraces::default(),
        ))
    }

    fn over(shell: (EmoWorld, AtlasTable)) -> Self {
        Self::on(resnap_world(), shell)
    }

    fn on(desk: (World, GhostWindows), (emo_world, atlas): (EmoWorld, AtlasTable)) -> Self {
        let mut rig = Rig::on(desk, &[]);
        let gpu = gpu_on(&mut rig.world);
        let window = rig.windows.char_window(0).expect("窓");
        let presenter = &mut rig.wiring.presenter;
        presenter.attach_target(BODY, window, emo_world, atlas, 96);
        Self { rig, _gpu: gpu }
    }

    fn apply(&mut self, command: PresentCommand) {
        let presenter = &mut self.rig.wiring.presenter;
        presenter.apply(&mut self.rig.world, command);
    }

    /// 指令を、次の取り出しで届く列に並べる。
    fn send(&mut self, commands: impl IntoIterator<Item = PresentCommand>) {
        let (tx, rx) = areka_actor::retained_channel();
        for command in commands {
            assert!(tx.send(command).is_ok());
        }
        self.rig.wiring.rx = rx;
    }

    /// 面の指令を 1 つのフレームで届け、`ms` の時刻で動きの相まで回す。
    fn show(&mut self, surfaces: &[u32], ms: i64) {
        self.send(surfaces.iter().copied().map(show));
        run_drain_phase(&mut self.rig.wiring, SEAT, &mut self.rig.world);
        self.at(ms);
    }

    fn at(&mut self, ms: i64) {
        self.rig.world.insert_resource(FrameTime(at_ms(ms)));
        self.rig.frame();
    }

    /// 画面に映した絵が、右へ何 px ずれているか。
    fn shift(&self) -> usize {
        self.shift_of(BODY)
    }

    fn shift_of(&self, target: TargetId) -> usize {
        let presenter = &self.rig.wiring.presenter;
        let drawn = presenter.compose_last_shown(target).expect("表示した");
        let drawn = drawn.expect("描ける");
        let row = drawn.bytes().chunks(4).take(drawn.width() as usize);
        row.take_while(|pixel| pixel[3] < 128).count()
    }

    /// 使っている右の余白。ほかの辺は 0。
    fn right(&self) -> u32 {
        self.right_of(BODY)
    }

    fn right_of(&self, target: TargetId) -> u32 {
        let used = self.rig.wiring.presenter.target_overflow(target);
        let used = used.expect("装着");
        let right = used.right;
        assert_eq!(
            used,
            OverflowMargin {
                right,
                ..Default::default()
            }
        );
        right
    }

    fn window(&self) -> Entity {
        self.rig.windows.char_window(0).expect("窓")
    }
}

fn show(surface_id: u32) -> PresentCommand {
    show_on(BODY, surface_id)
}

fn show_on(target: TargetId, surface_id: u32) -> PresentCommand {
    PresentCommand::ShowSurface {
        target,
        surface_id,
        binds: BindSet::default(),
        pattern: PatternState::default(),
        reply: None,
    }
}

#[test]
fn the_picture_moves_as_the_frames_go_on_from_the_frame_it_appears() {
    let mut stage = Stage::new(SLIDING);
    stage.show(&[0], 0);
    let mut shifts = vec![stage.shift()];
    for ms in [1_000, 2_000, 5_000] {
        stage.at(ms);
        shifts.push(stage.shift());
    }
    assert_eq!(shifts, [1, 2, 3, 3]);
}

#[test]
fn a_picture_that_came_back_within_one_frame_starts_over() {
    let mut stage = Stage::new(SLIDING);
    stage.show(&[0], 0);
    stage.at(2_000);
    assert_eq!(stage.shift(), 3);
    stage.show(&[1, 0], 2_000);
    assert_eq!(stage.shift(), 1);
}

/// 余白は外形の長い辺（6 px）までに収まる。
#[test]
fn the_margin_is_ready_before_the_picture_appears_and_grows_while_it_is_covered() {
    let mut stage = Stage::new(&SLIDING.replace("lean", "slide"));
    stage.at(0);
    stage.apply(show(0));
    assert_eq!(stage.right(), 3);

    let mut stage = Stage::new(SLIDING);
    stage.rig.define_balloon("font.height,4");
    stage.show(&[0], 0);
    assert_eq!(stage.right(), 4);
    let window = stage.window();
    stage.rig.world.entity_mut(window).insert(WindowHidden);
    stage.rig.define_balloon("font.height,5");
    stage.at(100);
    assert_eq!(stage.right(), 5);
}

#[test]
fn a_margin_without_an_end_is_cut_to_the_limit_and_the_motion_goes_on() {
    let skew = "keyframe.fall\n{\ntarget,skew-x\ntime,1s\nframe,0%,0deg\nframe,100%,180deg\n}\n";
    let mut stage = Stage::new(&format!(
        "{skew}{}",
        SLIDING.replace("--keyframe,lean", "--keyframe,fall")
    ));
    stage.show(&[0], 0);
    let used = stage.rig.wiring.presenter.target_overflow(BODY);
    let used = used.expect("装着");
    assert_eq!((used.left, used.right), (6, 6));
    stage.at(1_000);
    assert_eq!(stage.shift(), 2);
}

#[test]
fn no_value_is_handed_while_the_window_is_covered() {
    let mut stage = Stage::new(SLIDING);
    stage.show(&[0], 0);
    let window = stage.window();
    stage.rig.world.entity_mut(window).insert(WindowHidden);
    for ms in [1_000, 2_000] {
        stage.at(ms);
        assert_eq!(stage.shift(), 1);
    }
    stage.rig.world.entity_mut(window).remove::<WindowHidden>();
    stage.at(2_000);
    assert_eq!(stage.shift(), 3);
}

#[test]
fn a_surface_changed_and_returned_while_covered_starts_over() {
    let mut stage = Stage::new(SLIDING);
    stage.show(&[0], 0);
    let window = stage.window();
    stage.rig.world.entity_mut(window).insert(WindowHidden);
    stage.show(&[1], 1_000);
    stage.show(&[0], 2_000);
    stage.rig.world.entity_mut(window).remove::<WindowHidden>();
    stage.at(3_000);
    assert_eq!(stage.shift(), 1);
}

/// 消えている間に口へ置いた値は、次に出した絵に映る。相を回さずに出して、置かれていないことを見る。
#[test]
fn no_value_is_handed_while_the_surface_is_gone() {
    let mut stage = Stage::new(SLIDING);
    stage.show(&[0], 0);
    stage.apply(PresentCommand::Hide {
        target: BODY,
        reply: None,
    });
    for ms in [1_000, 2_000] {
        stage.at(ms);
    }
    stage.apply(show(0));
    assert_eq!(stage.shift(), 1);
}

#[test]
fn a_value_that_could_not_be_drawn_is_handed_again_in_the_next_frame() {
    let mut stage = Stage::new(SLIDING);
    stage.show(&[0], 0);
    let core = stage.rig.world.remove_resource::<GraphicsCore>();
    stage.at(3_000);
    stage.rig.world.insert_resource(core.expect("装置"));
    assert_eq!(stage.shift(), 1);
    stage.at(3_000);
    assert_eq!(stage.shift(), 3);
}

/// `stage` の `frame` が、次のフレームを頼んだか。ほかのテストも同じ旗を立てうるので、1 度でも立たなければ頼んでいない。
fn always_wakes(stage: &mut Stage, frame: impl Fn(&mut Stage)) -> bool {
    let _lock = tick_wake_lock();
    (0..100).all(|_| {
        testing::clear();
        frame(stage);
        testing::woken()
    })
}

fn forget_the_plan(stage: &mut Stage) {
    stage.apply(PresentCommand::InvalidateCache {
        target: BODY,
        reply: None,
    });
}

/// 値は 100 ms ごとに跳ぶだけなので、頼むのは計画が戻ったためである。
#[test]
fn a_frame_drawn_without_a_plan_asks_for_one_more() {
    let hop = "keyframe.slide\n{\ntarget,translate-x\ntime,200ms\neasing,step-end\niteration-count,infinite\nframe,0%,1\nframe,50%,3\nframe,100%,3\n}\n";
    let body = "surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,slide\n}\n";
    let mut stage = Stage::over(shell_with(&format!("{hop}{body}"), CopiedBraces::default()));
    stage.show(&[0], 0);
    let next = std::cell::Cell::new(0);
    let wakes = always_wakes(&mut stage, |stage| {
        forget_the_plan(stage);
        next.set(next.get() + 100);
        stage.at(next.get());
    });
    assert!(wakes);
}

/// 値が画面と同じなら口は描かず、計画も戻らない。描けなかったときも戻らない。ここで頼むと、毎フレーム回り続ける。
#[test]
fn a_frame_that_did_not_bring_the_plan_back_does_not_ask_for_one_more() {
    let mut stage = Stage::new(SLIDING);
    stage.show(&[0], 0);
    stage.at(3_000);
    forget_the_plan(&mut stage);
    assert!(!always_wakes(&mut stage, |stage| stage.at(3_000)), "同じ値");

    let mut stage = Stage::new(SLIDING);
    stage.show(&[0], 0);
    forget_the_plan(&mut stage);
    let core = stage.rig.world.remove_resource::<GraphicsCore>();
    assert!(!always_wakes(&mut stage, |stage| stage.at(1_000)), "失敗");
    stage.rig.world.insert_resource(core.expect("装置"));
    assert_eq!(stage.shift(), 1);
}

/// 使えない動きの記録の行。
fn ignored(logs: &[String]) -> Vec<&String> {
    let told = logs.iter();
    told.filter(|line| line.contains("keyframe_motion_ignored"))
        .collect()
}

/// `stage` を 3 フレーム回す間の記録。間に面を出し直す。
fn told(stage: &mut Stage) -> Vec<String> {
    capture_logs(|| {
        stage.show(&[0], 0);
        stage.at(1_000);
        stage.show(&[0], 2_000);
    })
}

#[test]
fn a_motion_that_cannot_be_used_is_warned_once_and_the_one_beside_goes_on() {
    let mut stage = Stage::new(TURNING);
    let logs = told(&mut stage);
    let [line] = ignored(&logs)[..] else {
        panic!("{logs:#?}");
    };
    let message = "サーフェス 0 のサーフェス自身の動き `turn` は`rotate` がこの相手では使えない値";
    assert!(line.contains("level=WARN"), "{line}");
    assert!(line.contains(message), "{line}");
    assert_eq!(count_level(&logs, "WARN"), 1, "{logs:#?}");
    assert_eq!(stage.shift(), 3);
}

#[test]
fn a_motion_written_by_a_lender_is_noted_as_debug_with_its_folder_and_number() {
    let lent = CopiedFrom {
        shell: SetId(1),
        at: 0,
    };
    let copied = CopiedBraces {
        surfaces: BTreeMap::from([(0, lent)]),
        ..Default::default()
    };
    let (mut emo_world, atlas) = shell_with(&format!("{DEFS}{TURNING}"), copied);
    let friend = LenderFacts {
        key: LenderKey {
            borrower: ("home".into(), 0),
            lender: ("friend".into(), 0),
        },
        set: SetId(1),
        asset_space: AssetColorSpace::default(),
        animation_sort: None,
        binds: ScopeBinds::default(),
        direct: true,
    };
    let surfaces = BTreeMap::from([(0, (LenderId(1), 11))]);
    let lenders = Lenders::new("home".into(), vec![friend], surfaces, BTreeMap::new());
    emo_world.set_lenders(Arc::new(lenders), Default::default());

    let logs = told(&mut Stage::over((emo_world, atlas)));
    let [line] = ignored(&logs)[..] else {
        panic!("{logs:#?}");
    };
    assert!(line.contains("level=DEBUG"), "{line}");
    let message = "借りた `friend` のサーフェス 11 のサーフェス自身の動き `turn`";
    assert!(line.contains(message), "{line}");
    assert_eq!(count_level(&logs, "WARN"), 0, "{logs:#?}");
}
