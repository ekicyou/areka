//! 同時に開いておける音の数と、同時に鳴らせる効果音の数の上限。

use super::core::Core;
use crate::types::{Bus, EndReason};

/// 開いている音（読み込み中と一時停止を含む）の上限。
pub(super) const MAX_OPEN_SOUNDS: usize = 64;
/// 鳴っている効果音（ループする音を含み、読み込み中と一時停止は含まない）の上限。
const MAX_SOUNDING_EFFECTS: usize = 32;

impl Core {
    /// `bus` の音がもう 1 つ鳴り始められるようにする。上限なら、ループしない最も古い効果音を止める。
    /// 止められる音が無ければ `false`。
    pub(super) fn make_room(&mut self, bus: Bus) -> bool {
        if bus != Bus::Effect {
            return true;
        }
        // シークで移る間は voice が無くなるので、voice の有無では数えない。
        let mut sounding = self
            .sounds
            .iter()
            .filter(|(_, sound)| sound.bus == Bus::Effect && sound.started && !sound.paused);
        if sounding.clone().count() < MAX_SOUNDING_EFFECTS {
            return true;
        }
        // 番号は鳴らす命令の順なので、一覧の先頭側ほど古い。
        let Some((&oldest, sound)) = sounding.find(|(_, sound)| sound.looping.is_none()) else {
            return false;
        };
        tracing::warn!(
            sound = oldest.0,
            path = %sound.path.display(),
            "[mixer] stopped the oldest effect to stay within the limit"
        );
        self.finish(oldest, self.now, EndReason::Stopped);
        true
    }
}
