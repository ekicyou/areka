//! コマの状態を内容で引く表。

use std::collections::HashSet;

use areka_emo_compose::PatternState;

/// 同じ中身のコマの状態に同じ共有の表を返す表。
///
/// 上限は置かない（上限を超えた所で確保が始まると待機の確保 0 が崩れる）。大きさはシェルとバルーンの
/// 定義が出しうる状態の組で決まり、表の差し替えで捨てる。
#[derive(Default)]
pub(crate) struct PatternInterner {
    states: HashSet<PatternState>,
}

impl PatternInterner {
    /// `state` と同じ中身の共有の状態を返す。在れば確保しない。無ければ `state` の表を据えて覚える。
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the tick does not look states up yet")
    )]
    pub(crate) fn intern(&mut self, state: &PatternState) -> PatternState {
        if let Some(shared) = self.states.get(state) {
            return PatternState::from_shared(shared);
        }
        self.states.insert(PatternState::from_shared(state));
        PatternState::from_shared(state)
    }

    /// 覚えている組の数。
    pub(crate) fn len(&self) -> usize {
        self.states.len()
    }

    pub(crate) fn clear(&mut self) {
        self.states.clear();
    }
}

#[cfg(test)]
#[path = "pattern_intern_tests.rs"]
mod tests;
