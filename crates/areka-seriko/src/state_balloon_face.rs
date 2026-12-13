//! バルーンの面の頼まれ方の控えと、在る面の集まりからの面の選び直し。

use std::collections::{BTreeMap, BTreeSet};

use areka_sakura::ActorKey;

use super::{ScopeState, ScopeStates};
use crate::shell_fallback::{SurfaceKeep, decide};

/// 1 スコープの `\b[番号]` の頼まれ方の控え。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BalloonAsk {
    /// 頼んだ面（最後の `\b[番号]`。バルーンに在るかを問わない）。
    pub(super) requested: u32,
    /// 前の面（最後に選ばれた面。在る面の集まりを知っているスコープでは、その中に在る）。
    pub(super) selected: u32,
}

/// 頼んだ面の代わりを選んだ 1 スコープ分。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BalloonFaceFallback {
    /// スコープ。
    pub(crate) scope: ActorKey,
    /// 集まりに無かった、頼んだ面。
    pub(crate) missing: u32,
    /// 代わりに選んだ面。
    pub(crate) to: u32,
}

#[cfg_attr(not(test), expect(dead_code))]
impl ScopeStates {
    /// 届いた集まりで前の面を選び直し（頼んだ面 → 前の面 → 面 0）、集まりを丸ごと入れ替える。
    ///
    /// 届かなかったスコープは「まだ知らない」に戻り、控えは変わらない。今の面は変えない。戻り値は
    /// 頼んだ面の代わりを選んだスコープだけ（昇順）。
    pub(crate) fn install_balloon_faces(
        &mut self,
        faces: BTreeMap<ActorKey, BTreeSet<u32>>,
    ) -> Vec<BalloonFaceFallback> {
        let mut fallbacks = Vec::new();
        for (scope, ask) in &mut self.balloon_asks {
            let Some(ids) = faces.get(scope) else {
                continue;
            };
            match decide(ask.requested, &[ask.selected, 0], ids) {
                SurfaceKeep::Keep => ask.selected = ask.requested,
                SurfaceKeep::FallBack(to) => {
                    ask.selected = to;
                    fallbacks.push(BalloonFaceFallback {
                        scope: scope.clone(),
                        missing: ask.requested,
                        to,
                    });
                }
                // 面 0 の無いバルーンは読み込みの段で断られるので、ここへは来ない。
                SurfaceKeep::Hide => {}
            }
        }
        self.balloon_faces = faces;
        fallbacks
    }

    /// バルーンの切り替え: [`install_balloon_faces`](Self::install_balloon_faces) の上で、控えの在る
    /// スコープの今の面を、`Hidden` でなければ選んだ面にする。戻り値は同じ（`Hidden` のスコープも載る）。
    pub(crate) fn rebase_balloon_faces(
        &mut self,
        faces: BTreeMap<ActorKey, BTreeSet<u32>>,
    ) -> Vec<BalloonFaceFallback> {
        let fallbacks = self.install_balloon_faces(faces);
        for (scope, ask) in &self.balloon_asks {
            if self.balloon.get(scope) != Some(&ScopeState::Hidden) {
                self.balloon
                    .insert(scope.clone(), ScopeState::Shown(ask.selected));
            }
        }
        self.touch_stage();
        fallbacks
    }

    /// 今のバルーンに `id` が無ければ、頼んだ番号だけを覚えて真を返す。在る・まだ知らないスコープなら
    /// 何もせず偽を返す。
    pub(crate) fn refuse_missing_balloon(&mut self, scope: &ActorKey, id: u32) -> bool {
        if (self.balloon_faces.get(scope)).is_none_or(|ids| ids.contains(&id)) {
            return false;
        }
        self.balloon_asks
            .entry(scope.clone())
            .or_insert(BalloonAsk {
                requested: id,
                selected: 0,
            })
            .requested = id;
        true
    }

    /// 差し替えの合図に載せる面＝前の面（控えが無ければ 0）。
    pub(crate) fn selected_balloon_face(&self, scope: &ActorKey) -> u32 {
        self.balloon_asks.get(scope).map_or(0, |ask| ask.selected)
    }
}

#[cfg(test)]
#[path = "state_balloon_face_tests.rs"]
mod tests;
