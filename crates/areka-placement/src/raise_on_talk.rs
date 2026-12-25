//! 席の「話すときに手前に出る」の設定と、その値の読み書き。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use areka_sylphya::{Kvs, PersistKey, PersistScope, WriteOutcome};
use bevy_ecs::prelude::*;
use tracing::{error, warn};

use crate::display_scaling::parse_balloon_sync;
use crate::seat::{GhostSeatId, seat_ghost_name};
use crate::seat_windows::seat_state;

/// 席の「話すときに手前に出る」の値（席の entity の Component）。
#[derive(Component, Clone, Debug)]
pub struct RaiseOnTalkSetting(Arc<AtomicBool>);

impl RaiseOnTalkSetting {
    /// 値を 1 つ持つ設定を作る。複製は同じ値を指す。
    pub fn new(on: bool) -> Self {
        RaiseOnTalkSetting(Arc::new(AtomicBool::new(on)))
    }

    /// 入か。
    pub fn is_on(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// 読んだ記憶の並びから決める。無ければ入。読めない値は警告を残して入。
pub(crate) fn raise_on_talk_from_entries(entries: &[(PersistKey, String)], ghost: &str) -> bool {
    let Some((_, value)) = entries.iter().find(|(k, _)| *k == PersistKey::RaiseOnTalk) else {
        return true;
    };
    parse_balloon_sync(value).unwrap_or_else(|| {
        warn!(
            target: "areka::placement::raise_on_talk",
            event = "raise_on_talk_unusable",
            ghost,
            value = value.as_str(),
            "覚えた「話すときに手前に出る」の値が読めないので入とする"
        );
        true
    })
}

/// 席の値。席に無ければ error を残して入の値を返す。
pub fn seat_raise_on_talk(world: &World, seat: GhostSeatId) -> RaiseOnTalkSetting {
    seat_state::<RaiseOnTalkSetting>(world, seat)
        .cloned()
        .unwrap_or_else(|| {
            error!(
                target: "areka::placement::raise_on_talk",
                event = "raise_on_talk_missing",
                seat = seat.get(),
                ghost = seat_ghost_name(world, seat),
                "席に「話すときに手前に出る」の設定が無いので入とする"
            );
            RaiseOnTalkSetting::new(true)
        })
}

/// ゴーストの層へ書き、書けたときだけ席の値を変える。置き場の書きを待つので UI スレッドの外で呼ぶ。
pub fn write_raise_on_talk(kvs: &Kvs, setting: &RaiseOnTalkSetting, on: bool) -> WriteOutcome {
    let key = PersistKey::RaiseOnTalk.to_canonical_key();
    let outcome = kvs.put(PersistScope::Ghost, &[(&key, &on.to_string())]);
    if outcome == WriteOutcome::Written {
        setting.0.store(on, Ordering::Relaxed);
    }
    outcome
}

#[cfg(test)]
#[path = "raise_on_talk_tests.rs"]
mod tests;
