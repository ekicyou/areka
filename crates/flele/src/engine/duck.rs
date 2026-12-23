//! ダッキング（ボイスが鳴っている間だけ BGM の系統を下げる）。

use super::core::Core;
use super::gain::Ramp;
use crate::types::{Bus, Ducking};

/// ダッキングの設定と、BGM の系統に掛ける割合。
pub(super) struct Duck {
    /// 次の変わり目から使う設定。
    pub(super) settings: Ducking,
    pub(super) ratio: Ramp,
    /// ボイスが鳴っている。
    voiced: bool,
}

impl Duck {
    pub(super) fn new() -> Self {
        Self {
            settings: Ducking::default(),
            ratio: Ramp::fixed(100.0),
            voiced: false,
        }
    }
}

impl Core {
    /// ボイスが鳴っているかが変わっていたら、`time` に変わったものとして、割合を動かし始める。
    pub(super) fn update_duck(&mut self, time: i64) {
        let bus = self.buses[Bus::Voice as usize].status;
        // シークで移る間は voice が無くなるので、voice の有無では決めない。
        let voiced = !bus.muted
            && bus.volume > 0.0
            && self
                .sounds
                .values()
                .any(|sound| sound.bus == Bus::Voice && sound.started && !sound.paused);
        if voiced == std::mem::replace(&mut self.duck.voiced, voiced) {
            return;
        }
        let Ducking {
            depth,
            attack,
            release,
        } = self.duck.settings;
        let (to, duration) = if voiced {
            (depth, attack)
        } else {
            (100.0, release)
        };
        self.duck.ratio = self.duck.ratio.fade_to(to, time, duration, self.now);
    }
}
