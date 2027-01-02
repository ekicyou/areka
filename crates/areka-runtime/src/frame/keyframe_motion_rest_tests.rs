//! 見た目が変わらない時刻を飛ばす相の、起きる時刻と、描き直しに渡す値（窓は出さない・GPU の装置を使う）。

use areka_emo_present::DisplayZoom;
use bevy_ecs::change_detection::DetectChangesMut;
use dola::TimeDelta;

use super::*;

/// 画面の更新の間隔（およそ 120 Hz）。
const REFRESH: i64 = 83_333;

impl Watched {
    /// 始まりから、画面の更新 `count` 回と `ticks` だけ後の時刻。
    fn after(&self, count: i64, ticks: i64) -> TimePoint {
        self.start + TimeDelta::from_ticks(count * REFRESH + ticks)
    }

    /// 画面に映した絵の画素。
    fn picture(&self) -> Vec<u8> {
        let presenter = &self.stage.rig.wiring.presenter;
        let drawn = presenter.compose_last_shown(BODY).expect("表示した");
        drawn.expect("描ける").bytes().to_vec()
    }

    fn zoom(&mut self, percent: u16) {
        let rig = &mut self.stage.rig;
        let zoom = DisplayZoom::new(percent).expect("倍率");
        assert!(rig.wiring.presenter.set_target_zoom(BODY, zoom));
        rig.wiring.presenter.refresh_scale(&mut rig.world, BODY);
    }
}

/// 同じ動きの、値が変わるたびに描く席。
fn drawing_every_change() -> Watched {
    let _every = draw_every_change();
    Watched::new(&[FLOWING])
}

/// 1 秒に 1 px 進む絵は、最初の絵から 1/4 px 離れる手前で、最後に値を確かめた時刻まで起こさない。2 倍に拡大した
/// 絵は物理画素で 2 倍動くので、半分の長さで起きる。
///
/// 値を確かめる時刻は、更新が来る見込みの時刻より、間隔の 1/8 だけ後ろに在る。1/4 px 離れるのは更新 30 の
/// すぐ後なので、確かめてあるのは更新 29 の後までで、更新 30 は起こして、離れていないのを見てから次で描く。
#[test]
fn a_slow_motion_rests_until_the_picture_moves_a_quarter_of_a_physical_pixel() {
    let checked = REFRESH / 8 + 1;
    let mut watched = Watched::new(&[FLOWING]);
    let (second, rested) = (watched.after(1, 0), watched.after(29, checked));
    assert!(watched.asks(second, NextChange::At(rested)));
    assert!(!watched.frame(watched.after(29, 0)), "まだ起きる時刻でない");
    assert!(!watched.frame(watched.after(30, 0)), "まだ離れていない");
    assert!(watched.frame(watched.after(31, 0)));
    assert_eq!(watched.picture(), {
        let mut every = drawing_every_change();
        every.frame(every.after(31, 0));
        every.picture()
    });

    let mut watched = Watched::new(&[FLOWING]);
    watched.zoom(200);
    // 倍率が替わった更新 1 で描き直すので、そこから 1/8 px 離れるのは更新 16 のすぐ後になる。
    let (second, rested) = (watched.after(1, 0), watched.after(15, checked));
    assert!(watched.asks(second, NextChange::At(rested)));
}

/// 休んでいる間に、値を渡さないのに絵が描き直されるフレームが来た。
#[test]
fn a_picture_drawn_again_while_resting_takes_the_value_of_that_time() {
    type Redraw = fn(&mut Watched);
    let device: Redraw = |watched| {
        let world = &mut watched.stage.rig.world;
        world.resource_mut::<GraphicsCore>().set_changed();
    };
    let zoomed: Redraw = |watched| watched.zoom(200);
    let hidden: Redraw = |watched| {
        watched.hide(0);
        assert!(!watched.frame(watched.after(9, 0)));
        let window = watched.stage.window();
        let world = &mut watched.stage.rig.world;
        world.entity_mut(window).remove::<WindowHidden>();
    };
    for (name, redraw) in [("装置", device), ("倍率", zoomed), ("隠す", hidden)] {
        let mut watched = Watched::new(&[FLOWING]);
        watched.frame(watched.after(1, 0));
        assert!(!watched.frame(watched.after(8, 0)), "{name}: 休んでいる");
        redraw(&mut watched);
        assert!(watched.frame(watched.after(10, 0)), "{name}");

        let mut every = drawing_every_change();
        redraw(&mut every);
        every.frame(every.after(10, 0));
        assert_eq!(watched.picture(), every.picture(), "{name}");
    }
}
