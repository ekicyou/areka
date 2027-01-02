//! 見えない間は値も起きる時刻も答えず、戻ったときに今の時刻の値を見せるテスト。

use dola::runtime::NextChange::{At, EveryFrame, Never};

use super::values_tests::{Stage, body, time};
use super::*;
use crate::pattern::PatternState;
use Presence::{Covered, Gone, Seen};

/// `surface0` の体は 1 度だけ、腕は 10 秒の周回で動き続ける。どちらも 1 秒に 10 画素進む。
/// `animation10` は動きの無い飾り、`surface1` は動きの無い絵。
const FACES: &str = "\
surface0
{
element0,overlay,body.png,0,0,--keyframe,進む
element1,overlay,arm.png,0,0,--keyframe,進む,--iteration-count,infinite
animation10.interval,bind
animation10.pattern0,overlay,1,0,0,0
}
surface1
{
element0,overlay,arm.png,0,0
}
";

impl Stage {
    /// 別の絵に替える。表示の番号も進む。
    fn show(&mut self, surface: u32, binds: &[u32]) {
        self.plan = Some(self.scene.plan(surface, binds, &PatternState::default()));
        self.serial += 1;
    }

    /// 別の絵に替えたが、計画の無いフレームにする。
    fn show_without_plan(&mut self, surface: u32) {
        (self.plan, self.surface) = (None, surface);
        self.serial += 1;
    }

    /// `secs` 秒のフレームを、`presence` の姿で進める。体と腕の横の画素を返す。
    fn step(&mut self, secs: f64, presence: Presence) -> (Option<[f32; 2]>, NextChange) {
        self.presence = presence;
        let (looks, next) = self.at(secs);
        let shift = |looks: Looks| {
            [0, 1].map(|number| {
                let step = crate::origin::PathStep::Element { number, nth: 0 };
                let of = |path: &PicturePath| path.root == 0 && path.steps[..] == [step];
                let look = looks.iter().find(|(path, _)| of(path));
                look.map_or(0.0, |(_, look)| look.translate.0)
            })
        };
        (looks.map(shift), next)
    }

    /// 見えないフレームを進め、何も答えないことを確かめる。
    fn unseen(&mut self, secs: f64, presence: Presence) {
        assert_eq!(self.step(secs, presence), (None, Never), "{secs} 秒");
    }

    /// 見えているフレームを進め、体と腕の横の画素を確かめる。
    fn seen(&mut self, secs: f64, shift: [f32; 2]) {
        let expected = (Some(shift), EveryFrame);
        assert_eq!(self.step(secs, Seen), expected, "{secs} 秒");
    }
}

/// 0 秒に `surface0` を出し、3 秒まで進めた所。
fn started() -> Stage {
    let mut stage = Stage::new(FACES);
    stage.seen(0.0, [0.0, 0.0]);
    stage.seen(3.0, [30.0, 30.0]);
    stage
}

#[test]
fn an_erased_picture_returns_with_finite_motions_from_the_top() {
    let mut stage = started();
    let plan = stage.plan.take();
    stage.unseen(4.0, Gone);
    stage.unseen(5.0, Gone);
    // 同じ番号で戻るので、表示の番号は進まない。
    stage.plan = plan;
    stage.seen(6.0, [0.0, 60.0]);
    stage.seen(7.0, [10.0, 70.0]);
}

#[test]
fn a_covered_window_returns_with_every_motion_at_the_value_of_now() {
    let mut stage = started();
    stage.unseen(4.0, Covered);
    stage.unseen(6.0, Covered);
    let Motion::Own(body) = &stage.motions.scopes[&0].targets[0].motions[0] else {
        panic!("回数の決まった動き");
    };
    let ticked = body.sample().expect("値").rows[0][0];
    assert_eq!(ticked, 30.0, "見えない間に刻んでいる");

    stage.seen(8.0, [80.0, 80.0]);
    stage.unseen(9.0, Covered);
    // 隠れている間に終わった動きは、終わった後の姿で戻る。
    stage.seen(12.0, [0.0, 20.0]);
}

#[test]
fn another_surface_shown_while_covered_restarts_the_finite_motions_on_return() {
    let mut stage = started();
    stage.show(1, &[]);
    stage.unseen(4.0, Covered);
    stage.show(0, &[]);
    stage.unseen(5.0, Covered);
    stage.unseen(6.0, Covered);
    stage.seen(8.0, [0.0, 80.0]);
    // 始め直すのは、戻ったフレームの 1 度だけ。
    stage.seen(9.0, [10.0, 90.0]);
    stage.unseen(9.5, Covered);
    stage.seen(11.0, [30.0, 10.0]);
}

#[test]
fn a_surface_that_returns_in_the_frame_the_window_returns_starts_from_the_top() {
    let mut stage = started();
    stage.show(1, &[]);
    stage.unseen(4.0, Covered);
    stage.show(0, &[]);
    stage.seen(5.0, [0.0, 50.0]);
}

#[test]
fn a_return_inside_one_covered_frame_is_remembered_until_the_window_returns() {
    let mut stage = started();
    stage.reappeared = true;
    stage.unseen(4.0, Covered);
    stage.unseen(5.0, Covered);
    stage.seen(6.0, [0.0, 60.0]);
    stage.seen(7.0, [10.0, 70.0]);
}

#[test]
fn dressing_while_covered_does_not_restart_the_pictures_that_stay() {
    let mut stage = started();
    stage.show(0, &[10]);
    stage.unseen(4.0, Covered);
    stage.show(0, &[]);
    stage.unseen(5.0, Covered);
    stage.seen(6.0, [60.0, 60.0]);
}

#[test]
fn erasing_and_covering_in_any_order_restarts_only_the_finite_motions() {
    let orders: [&[Presence]; 5] = [
        &[Covered, Gone],
        &[Gone, Covered],
        &[Covered, Gone, Covered],
        &[Gone, Covered, Gone],
        &[Gone],
    ];
    for order in orders {
        let mut stage = started();
        let plan = stage.plan.clone();
        for (secs, &presence) in [4.0, 5.0, 6.0].into_iter().zip(order) {
            stage.plan = plan.clone().filter(|_| presence == Covered);
            stage.unseen(secs, presence);
        }
        stage.plan = plan;
        stage.seen(8.0, [0.0, 80.0]);
    }
}

#[test]
fn a_shell_reloaded_while_unseen_starts_everything_on_return() {
    for presence in [Covered, Gone] {
        let mut stage = started();
        stage.unseen(4.0, presence);
        stage.scene = Stage::new(FACES).scene;
        stage.unseen(5.0, presence);
        stage.seen(8.0, [0.0, 0.0]);
        stage.seen(9.0, [10.0, 10.0]);
    }
}

#[test]
fn a_window_that_was_covered_from_the_first_frame_starts_when_it_is_seen() {
    let mut stage = Stage::new(FACES);
    stage.unseen(0.0, Covered);
    stage.unseen(5.0, Covered);
    stage.seen(6.0, [0.0, 0.0]);
}

#[test]
fn a_covered_window_returns_even_while_there_is_no_plan() {
    let mut stage = started();
    let plan = stage.plan.take();
    stage.unseen(4.0, Covered);
    stage.seen(5.0, [50.0, 50.0]);
    stage.unseen(6.0, Covered);
    stage.reappeared = true;
    stage.unseen(7.0, Covered);
    stage.seen(8.0, [0.0, 80.0]);
    stage.plan = plan;
    stage.seen(9.0, [10.0, 90.0]);
}

#[test]
fn an_erased_picture_never_returns_with_the_values_it_had_before() {
    let mut stage = started();
    let plan = stage.plan.take();
    stage.unseen(4.0, Gone);
    assert_eq!(stage.step(5.0, Seen), (Some([0.0, 0.0]), Never));
    stage.plan = plan;
    stage.seen(6.0, [0.0, 60.0]);
}

#[test]
fn another_surface_shown_without_a_plan_still_restarts_the_first_one() {
    for presence in [Seen, Covered] {
        let mut stage = started();
        stage.show_without_plan(1);
        stage.step(4.0, presence);
        stage.show(0, &[]);
        stage.seen(5.0, [0.0, 50.0]);
        stage.seen(6.0, [10.0, 60.0]);
    }
}

#[test]
fn dressing_without_a_plan_does_not_restart_however_often_it_changes() {
    for presence in [Seen, Covered] {
        let mut stage = started();
        for secs in [4.0, 5.0] {
            stage.show_without_plan(0);
            stage.step(secs, presence);
        }
        stage.show(0, &[10]);
        stage.seen(6.0, [60.0, 60.0]);
    }
}

#[test]
fn a_restart_in_a_frame_without_a_plan_is_not_repeated_when_the_plan_arrives() {
    let mut stage = started();
    stage.show(1, &[]);
    stage.unseen(4.0, Covered);
    stage.show_without_plan(0);
    stage.seen(5.0, [0.0, 50.0]);
    stage.show(0, &[]);
    stage.serial -= 1;
    stage.seen(6.0, [10.0, 60.0]);
}

#[test]
fn values_of_the_previous_surface_go_on_until_the_plan_of_the_new_one_arrives() {
    let mut stage = Stage::new(&format!(
        "{FACES}surface2\n{{\nelement0,overlay,body.png,0,0,--keyframe,進む\n}}\n"
    ));
    stage.seen(0.0, [0.0, 0.0]);
    stage.show_without_plan(2);
    let seed = stage.motions.seed;
    // 道筋の頭が違うので、前のサーフェスの値は今の絵に当たらない。
    stage.seen(3.0, [30.0, 30.0]);
    assert_eq!(stage.motions.seed, seed, "計画の無いフレームで始めている");

    stage.show(2, &[]);
    stage.serial -= 1;
    stage.at(4.0);
    assert_eq!(stage.motions.seed, seed + 1);
    let looks = stage.at(6.0).0.expect("値");
    let shifts: Vec<_> = looks
        .iter()
        .map(|(path, look)| (path.root, look.translate.0))
        .collect();
    assert_eq!(shifts, [(2, 20.0)]);
}

#[test]
fn a_picture_taken_off_and_put_back_while_covered_goes_on() {
    let mut stage = Stage::new(
        "surface0\n{\nelement0,overlay,body.png,0,0\nanimation10.interval,bind\n\
         animation10.pattern0,overlay,1,0,0,0\nanimation10.keyframe,進む\n}\n\
         surface1\n{\nelement0,overlay,arm.png,0,0\n}\n",
    );
    stage.show(0, &[10]);
    stage.at(0.0);
    stage.show(0, &[]);
    stage.unseen(1.0, Covered);
    stage.show(0, &[10]);
    stage.unseen(2.0, Covered);
    stage.presence = Seen;
    let looks = stage.at(3.0).0.expect("値");
    let shifts: Vec<_> = looks.values().map(|look| look.translate.0).collect();
    assert_eq!(shifts, [30.0]);
}

#[test]
fn values_are_handed_over_on_return_even_when_they_are_the_same() {
    let held = (body(0.0, 40.0), At(time(5.0)));
    for presence in [Covered, Gone] {
        let mut stage = Stage::picture(",--keyframe,止まって跳ぶ,--iteration-count,infinite");
        assert_eq!(stage.at(0.0), held);
        assert_eq!(stage.at(1.0), (None, held.1));
        stage.motions.looks_failed(0);
        stage.unseen(2.0, presence);
        stage.presence = Seen;
        assert_eq!(stage.at(3.0), held);
        assert_eq!(stage.at(3.5), (None, held.1));

        stage.unseen(3.6, presence);
        stage.em = 10.0;
        stage.unseen(3.8, presence);
        stage.presence = Seen;
        assert_eq!(stage.at(4.0), (body(0.0, 20.0), held.1));
        assert_eq!(stage.at(4.5), (None, held.1));
    }
}
