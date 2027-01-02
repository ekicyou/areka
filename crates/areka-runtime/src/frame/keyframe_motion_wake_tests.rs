//! 動きのためにフレームを起こす時と、絵を描き直すフレーム（窓は出さない・GPU の装置を使う）。

use bevy_ecs::change_detection::DetectChanges;
use dola::TimeSpan;
use dola::runtime::NextChange;
use wintf::ecs::{Visual, VisualDrawContent, VisualGroup, VisualTransform};

use super::*;

#[path = "keyframe_motion_rest_tests.rs"]
mod rest;

/// 0.5 秒待ち、1 秒の動きを 0.3 秒空けて 2 回見せて止まる。
const PAUSING: &str = "target,translate-x\ntime,1s\neasing,linear\ndelay,500ms\n\
    iteration-count,2\niteration-delay,300ms\nfill-mode,both\nframe,0%,1\nframe,100%,3";

/// 終わらずに動き続ける。
const FLOWING: &str = "target,translate-x\ntime,2s\neasing,linear\niteration-count,infinite\n\
    frame,0%,1\nframe,100%,3";

/// `half` ミリ秒ごとに 1 px と 3 px の間を跳ぶ。
fn hopping(half: u32) -> String {
    format!(
        "target,translate-x\ntime,{}ms\neasing,step-end\niteration-count,infinite\n\
         frame,0%,1\nframe,50%,3\nframe,100%,3",
        half * 2
    )
}

fn just_before(at: TimePoint) -> TimePoint {
    TimePoint::from_ticks(at.as_ticks() - 1)
}

/// 面 0 の絵が、定義 `def` の動きをするシェル。
fn moving(def: &str) -> (EmoWorld, AtlasTable) {
    shell_with(
        &format!(
            "keyframe.m\n{{\n{def}\n}}\n\
             surface0\n{{\nelement0,overlay,body.png,0,0,--keyframe,m\n}}\n"
        ),
        CopiedBraces::default(),
    )
}

/// 面 0 を `start` に出した席。
struct Watched {
    stage: Stage,
    /// 起こした跡を今の時刻で読んでも、預けた期限が消えないだけ先の時刻。
    start: TimePoint,
}

impl Watched {
    /// `defs` の動きをするシェルを、スコープ 0 から順に装着して出す。
    fn new(defs: &[&str]) -> Self {
        let mut stage = Stage::over(moving(defs[0]));
        if let Some(def) = defs.get(1) {
            let window = stage.rig.windows.char_window(1).expect("窓");
            let (emo_world, atlas) = moving(def);
            let presenter = &mut stage.rig.wiring.presenter;
            presenter.attach_target(shell_target(1), window, emo_world, atlas, 96);
        }
        for scope in 0..defs.len() {
            stage.apply(show_on(shell_target(scope as u32), 0));
        }
        let start = dola::now() + TimeSpan::from_millis(3_600_000);
        let mut watched = Self { stage, start };
        watched.frame(watched.ms(0));
        watched
    }

    /// 始まりから `ms` の時刻。
    fn ms(&self, ms: u32) -> TimePoint {
        self.start + TimeSpan::from_millis(ms)
    }

    /// `now` のフレームを 1 つ回す。絵の節を書いたかを返す。
    fn frame(&mut self, now: TimePoint) -> bool {
        let world = &mut self.stage.rig.world;
        world.insert_resource(FrameTime(now));
        world.clear_trackers();
        self.stage.rig.frame();
        self.stage.rig.world.iter_entities().any(|node| {
            node.get_ref::<Visual>().is_some_and(|c| c.is_changed())
                || node
                    .get_ref::<VisualDrawContent>()
                    .is_some_and(|c| c.is_changed())
                || node
                    .get_ref::<VisualGroup>()
                    .is_some_and(|c| c.is_changed())
                || node
                    .get_ref::<VisualTransform>()
                    .is_some_and(|c| c.is_changed())
        })
    }

    /// `now` のフレームが起こす時が `next` か。ほかのテストも同じ跡を残しうるので、待つか起こさないことは
    /// 1 度でもそうなれば、毎フレーム起こすことは毎回そうなれば、そうだとみなす。
    fn asks(&mut self, now: TimePoint, next: NextChange) -> bool {
        let _lock = tick_wake_lock();
        let mut runs = (0..100).map(|_| {
            testing::clear();
            self.frame(now);
            let woken = testing::woken();
            match next {
                NextChange::EveryFrame => woken,
                NextChange::At(at) => {
                    let early = testing::due_by(just_before(at));
                    !woken && !early && testing::due_by(at)
                }
                NextChange::Never => !woken && !testing::due_by(TimePoint::MAX),
            }
        });
        if next == NextChange::EveryFrame {
            runs.all(|asked| asked)
        } else {
            runs.any(|asked| asked)
        }
    }

    fn at(&self, ms: u32) -> NextChange {
        NextChange::At(self.ms(ms))
    }

    fn hide(&mut self, scope: usize) {
        let window = self.stage.rig.windows.char_window(scope).expect("窓");
        self.stage.rig.world.entity_mut(window).insert(WindowHidden);
    }
}

/// 待つ間・間の間・終わった後は、待つ終わりまで起こさず、描き直さない。
#[test]
fn a_motion_sleeps_through_its_delay_its_pause_and_after_its_end() {
    let _every = draw_every_change();
    let mut watched = Watched::new(&[PAUSING]);
    let (first, second) = (watched.at(500), watched.at(1_800));
    use NextChange::{EveryFrame, Never};
    for (ms, drawn, shift, next) in [
        (100, false, 1, first),
        (499, false, 1, first),
        (1_000, true, 2, EveryFrame),
        (1_500, true, 3, second),
        (1_600, false, 3, second),
        (1_799, false, 3, second),
        (1_800, true, 1, EveryFrame),
        (2_300, true, 2, EveryFrame),
        (2_800, true, 3, Never),
        (2_816, false, 3, Never),
        (90_000, false, 3, Never),
    ] {
        let now = watched.ms(ms);
        assert_eq!(watched.frame(now), drawn, "{ms} ms の描き直し");
        assert_eq!(watched.stage.shift(), shift, "{ms} ms の絵");
        assert!(watched.asks(now, next), "{ms} ms の後は {next:?}");
    }
}

/// 跳ぶ時刻の 1 刻み前のフレームは、もう 1 度その時刻を頼む。起きるのが遅れて何周も過ぎていても、
/// 描くのは今の値の 1 度だけである。
#[test]
fn a_stepping_motion_sleeps_until_the_first_frame_at_or_after_each_jump() {
    let hop = hopping(500);
    let mut watched = Watched::new(&[&hop]);
    for (now, drawn, shift, next) in [
        (watched.ms(250), false, 1, 500),
        (just_before(watched.ms(500)), false, 1, 500),
        (watched.ms(500), true, 3, 1_000),
        (watched.ms(1_007), true, 1, 1_500),
        (watched.ms(1_020), false, 1, 1_500),
        (watched.ms(10_600), true, 3, 11_000),
    ] {
        assert_eq!(watched.frame(now), drawn, "{now} の描き直し");
        assert_eq!(watched.stage.shift(), shift, "{now} の絵");
        assert!(!watched.frame(now), "{now} で 2 度は描かない");
        let next = watched.at(next);
        assert!(watched.asks(now, next), "{now} の後は {next:?}");
    }
}

#[test]
fn the_earliest_change_among_the_scopes_in_sight_wakes_the_seat() {
    let _every = draw_every_change();
    let (slow, quick) = (&*hopping(500), &*hopping(300));
    for (defs, next) in [
        ([slow, quick], Some(300)),
        ([quick, slow], Some(300)),
        ([slow, FLOWING], None),
        ([FLOWING, slow], None),
    ] {
        let mut watched = Watched::new(&defs);
        let next = next.map_or(NextChange::EveryFrame, |ms| watched.at(ms));
        assert!(watched.asks(watched.ms(100), next), "{defs:?}");
    }
}

#[test]
fn a_scope_out_of_sight_wakes_nothing() {
    let slow = hopping(500);
    let mut watched = Watched::new(&[&slow, FLOWING]);
    watched.hide(1);
    let next = watched.at(500);
    assert!(watched.asks(watched.ms(100), next), "隠れた窓");
    watched.hide(0);
    assert!(watched.asks(watched.ms(100), NextChange::Never), "全部");

    let mut watched = Watched::new(&[&slow, FLOWING]);
    watched.stage.apply(PresentCommand::Hide {
        target: shell_target(1),
        reply: None,
    });
    let next = watched.at(500);
    assert!(watched.asks(watched.ms(100), next), "消えた面");
}

/// 描けない間に起こし続けると、直るまで毎フレーム失敗する。
#[test]
fn a_scope_that_could_not_be_drawn_wakes_nothing() {
    let _every = draw_every_change();
    let slow = hopping(500);
    let mut watched = Watched::new(&[FLOWING, &slow]);
    let core = watched.stage.rig.world.remove_resource::<GraphicsCore>();
    let next = watched.at(500);
    assert!(watched.asks(watched.ms(100), next));
    watched.stage.rig.world.insert_resource(core.expect("装置"));
    let now = watched.ms(1_000);
    assert!(watched.asks(now, NextChange::EveryFrame));
    assert_eq!(watched.stage.shift(), 2);
}

#[test]
fn a_seat_without_a_motion_wakes_nothing() {
    for still in STILL {
        let mut watched = Watched::new(&[FLOWING]);
        let window = watched.stage.window();
        let (emo_world, atlas) = shell(still);
        let presenter = &mut watched.stage.rig.wiring.presenter;
        presenter.attach_target(BODY, window, emo_world, atlas, 96);
        watched.stage.apply(show(0));
        let now = watched.ms(100);
        assert!(watched.asks(now, NextChange::Never), "{still:?}");
        assert!(!watched.frame(now), "{still:?}");
    }
}

#[test]
fn every_scope_gets_its_own_margin_and_value_in_the_same_frame() {
    let further = FLOWING.replace("frame,100%,3", "frame,100%,5");
    let mut watched = Watched::new(&[FLOWING, &further]);
    let seen = |stage: &Stage| {
        [0, 1]
            .map(shell_target)
            .map(|target| (stage.right_of(target), stage.shift_of(target)))
    };
    assert_eq!(seen(&watched.stage), [(3, 1), (5, 1)]);
    watched.frame(watched.ms(1_000));
    assert_eq!(seen(&watched.stage), [(3, 2), (5, 3)]);
}
