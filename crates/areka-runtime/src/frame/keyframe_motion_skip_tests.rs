//! 見た目が変わらない時刻を飛ばしたときに、描画面を描き直す回数（窓は出さない・GPU の装置を使う）。

use dola::TimeDelta;

use super::*;

/// 画面の更新の間隔（およそ 120 Hz）。
const REFRESH: i64 = 83_333;
/// 1 秒の更新の回数。
const SECOND: i64 = 120;

/// 測る検体の呼吸と同じ動き。幅 382・高さ 547 のサーフェス自身が、足元を中心に 4 秒で 4% 伸び縮みする。
const BREATH: &str = "\
keyframe.breath\n{\ntarget,scaling-y\ntime,4s\niteration-count,infinite\neasing,ease-in-out\n\
frame,0%,0.98\nframe,25%,1\nframe,75%,0.96\nframe,100%,0.98\n}\n\
surface0\n{\nkeyframe,breath\nelement0,overlay,body.png,0,0\n}\n\
surface8\n{\nelement0,overlay,p50.png,0,0\n}\n";

impl Desktop {
    /// スコープ 0 が呼吸し、スコープ 1 が動かない席を、最初のフレームまで進める。
    fn breathing() -> Self {
        let fixture = fixture("");
        write_shell(&fixture.ghost(), "breath", BREATH, "");
        let body = fixture
            .ghost()
            .join("shell")
            .join("breath")
            .join("body.png");
        let skin = image::Rgba([246, 211, 188, 255]);
        let saved = image::RgbaImage::from_pixel(382, 547, skin).save(body);
        saved.expect("絵を書ける");
        let mut desktop = Self::with_balloon("breath", fixture, emo2_balloon_root());
        desktop.pose(FIRST, [0, 8]);
        assert!(desktop.refresh(0), "最初の絵");
        desktop
    }

    /// 画面の更新 `frame` のフレームを回し、スコープ 0 のキャラクターを描き直したかを返す。
    fn refresh(&mut self, frame: i64) -> bool {
        let now = self.start + TimeDelta::from_ticks(frame * REFRESH);
        self.world.insert_resource(FrameTime(now));
        self.world.resource_mut::<FrameCount>().0 += 1;
        let drawn = self.traced_now().0.drawn;
        drawn.iter().any(|name| name == BODIES[0])
    }

    /// 更新 `frames` のうち、起こされた更新だけフレームを回す。（回したフレームの数, 描き直した数）を返す。
    /// 起こした跡はほかのテストも残しうるので、回したフレームの数は多めに出ることがある。
    fn rest_through(&mut self, frames: std::ops::Range<i64>) -> (usize, usize) {
        let (mut woken, mut frames_run, mut drawn) = (true, 0, 0);
        for frame in frames {
            let now = self.start + TimeDelta::from_ticks(frame * REFRESH);
            if !testing::due_by(now) && !woken {
                continue;
            }
            testing::clear();
            frames_run += 1;
            drawn += usize::from(self.refresh(frame));
            woken = testing::woken();
        }
        (frames_run, drawn)
    }
}

/// 値が変わるたびに描くと、1 秒に 120 回描く。1/4 画素より動いたときだけ描くと、4 秒で 147 回（1 秒に 37 回ほど）に
/// なる。フレームは、描く更新のほかに、1/4 画素離れたかを確かめるだけの更新でも回る（このテストだけを走らせると
/// 159 回）。ほかのテストが起こした跡で 20 回ほど増えることがあるので、描いた回数の 1.5 倍までを通す。
#[test]
fn a_breathing_character_is_drawn_about_a_third_as_often() {
    let mut every = {
        let _every = draw_every_change();
        Desktop::breathing()
    };
    let drawn = (1..=SECOND).filter(|&frame| every.refresh(frame)).count();
    assert_eq!(drawn, SECOND as usize);

    let _lock = tick_wake_lock();
    let mut desktop = Desktop::breathing();
    let (frames, drawn) = desktop.rest_through(1..4 * SECOND + 1);
    assert_eq!(drawn, 147);
    assert!(frames * 2 <= drawn * 3, "{frames} フレーム");
}
