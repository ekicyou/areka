//! シェルの差し替えの戻り先。
//!
//! 今の面が新しいシェルに無いスコープを、descript の既定の面 → 組み込みの既定の面 → 出さない、の
//! 順に書き換える材料と 1 スコープ分の純粋な決め方。候補の並びは areka が組んで素の `u32` の列で
//! 渡す（seriko は areka を知らない）。書き換えは [`crate::ScopeStates::fall_back_shell_surfaces`]。

use std::collections::{BTreeMap, BTreeSet};

use areka_emo_compose::{SettledSurface, SurfaceRenumber};
use dola::cue::ActorKey;

/// シェルの差し替えで、今の面が新しいシェルに無いときの戻り先。
#[derive(Debug, Clone, Default)]
pub struct ShellSurfaceFallback {
    /// 新しいシェルの面の表に在る番号。
    pub surface_ids: BTreeSet<u32>,
    /// スコープごとの戻り先の候補の並び（前から試す）。載っていないスコープは候補なし。
    pub candidates: BTreeMap<ActorKey, Vec<u32>>,
    /// 前のシェルからの番号の引き継ぎ。
    pub renumber: SurfaceRenumber,
}

impl ShellSurfaceFallback {
    /// `scope` の戻り先の候補の並び。
    pub(crate) fn candidates_of(&self, scope: &ActorKey) -> &[u32] {
        self.candidates.get(scope).map_or(&[], Vec::as_slice)
    }

    /// 番号の集合の材料が無いか（[`SurfaceRenumber::lacks_material`]）。
    pub(crate) fn lacks_material(&self) -> bool {
        self.renumber.lacks_material(&self.surface_ids)
    }

    /// `scope` の今の番号 `current` の代わりに出す番号。
    pub(crate) fn settle(&self, scope: &ActorKey, current: u32) -> SettledSurface {
        self.renumber
            .settle(current, self.candidates_of(scope), |id| {
                self.surface_ids.contains(&id)
            })
    }
}

/// 書き換えたスコープ 1 つぶんの結果（記録の材料）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellFallbackOutcome {
    /// 同じ絵の番号が `from` から `to` へ変わった。
    Renumbered { scope: ActorKey, from: u32, to: u32 },
    /// 今の面が無く、候補の `to` へ替えた。
    FellBack {
        scope: ActorKey,
        missing: u32,
        to: u32,
    },
    /// 今の面も候補も無く、出さない（`Hidden`）。
    Hidden {
        scope: ActorKey,
        missing: u32,
        tried: Vec<u32>,
    },
}

/// 1 スコープ分の答え。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SurfaceKeep {
    /// 今の面が在る（替えない）。
    Keep,
    /// 候補のこの面へ替える。
    FallBack(u32),
    /// 今の面も候補も無い（シェルでは出さない）。
    Hide,
}

/// バルーンの面の選び直しの 1 スコープ分の決め方（純粋）: 今の面が在れば `Keep`、無ければ候補の最初に在る面、
/// どれも無ければ `Hide`（今の面＝頼んだ面、候補＝前の面 → 面 0。`Hide` でも隠さず前の面のまま）。
pub fn decide(current: u32, candidates: &[u32], surface_ids: &BTreeSet<u32>) -> SurfaceKeep {
    let exists = |id| surface_ids.contains(&id);
    match SurfaceRenumber::default().settle(current, candidates, exists) {
        SettledSurface::Carried(_) => SurfaceKeep::Keep,
        SettledSurface::FellBack(to) => SurfaceKeep::FallBack(to),
        SettledSurface::Hidden => SurfaceKeep::Hide,
    }
}

#[cfg(test)]
#[path = "shell_fallback_tests.rs"]
mod tests;
