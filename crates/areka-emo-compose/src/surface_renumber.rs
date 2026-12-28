//! 番号の引き継ぎ: 読み直しとシェルの切り替えの前のサーフェスの番号を、後の番号へ写す表。

use std::collections::{BTreeMap, BTreeSet};

use crate::lenders::Lenders;

/// 差し替えの前の番号 1 つの行き先。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renumbered {
    /// 同じ番号のまま。
    Same,
    /// 新しい番号。
    To(u32),
    /// 無くなった。
    Gone,
}

/// 差し替えの後に出す番号の決め方。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettledSurface {
    /// 前と同じ絵の番号（番号が変わっていれば新しい番号）。
    Carried(u32),
    /// 前の絵が無いので、候補の最初に在る番号。
    FellBack(u32),
    /// 前の絵も候補も無い（出さない）。
    Hidden,
}

impl SettledSurface {
    /// 出す番号（出さないなら `None`）。
    pub fn surface(self) -> Option<u32> {
        match self {
            Self::Carried(id) | Self::FellBack(id) => Some(id),
            Self::Hidden => None,
        }
    }
}

/// 番号の引き継ぎの表。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SurfaceRenumber {
    /// 番号が変わるものだけを持つ（`None` は無くなった）。
    moved: BTreeMap<u32, Option<u32>>,
    /// 後のシェルが合成シェルか。
    to_composite: bool,
}

impl SurfaceRenumber {
    /// 前と後の借り口の表から、引き継ぎの表を作る。
    pub fn between(old: &Lenders, new: &Lenders) -> Self {
        // 合成シェルのフォルダが違えば、相手と番号が同じでも別の出どころになる。
        let after: BTreeMap<_, _> = new
            .surfaces()
            .iter()
            .filter(|_| old.home() == new.home())
            .filter_map(|(&surface, &(lender, number))| {
                Some(((&new.facts(lender)?.key, number), surface))
            })
            .collect();
        let mut moved: BTreeMap<_, _> = old
            .surfaces()
            .iter()
            .filter_map(|(&surface, &(lender, number))| {
                let to = old
                    .facts(lender)
                    .and_then(|facts| after.get(&(&facts.key, number)))
                    .copied();
                (to != Some(surface)).then_some((surface, to))
            })
            .collect();
        // 前に割り当てていない番号は自前の番号。後で割り当てた番号と重なると別の絵になる。
        for &surface in new.surfaces().keys() {
            if !old.surfaces().contains_key(&surface) {
                moved.insert(surface, None);
            }
        }
        Self {
            moved,
            to_composite: new.is_composite(),
        }
    }

    /// 差し替えの前の番号の行き先。
    pub fn apply(&self, surface: u32) -> Renumbered {
        match self.moved.get(&surface) {
            None => Renumbered::Same,
            Some(&Some(to)) => Renumbered::To(to),
            Some(None) => Renumbered::Gone,
        }
    }

    /// 差し替えの後の番号（無くなっていれば `None`）。
    pub fn carried(&self, surface: u32) -> Option<u32> {
        match self.apply(surface) {
            Renumbered::Same => Some(surface),
            Renumbered::To(to) => Some(to),
            Renumbered::Gone => None,
        }
    }

    /// 後のシェルが合成シェルでなく、変わる番号も無いか。
    pub fn is_noop(&self) -> bool {
        self.moved.is_empty() && !self.to_composite
    }

    /// 後のシェルの番号の集合 `surface_ids` が、材料の渡っていない空か（合成シェルの空は、面が 1 つも無いこと）。
    pub fn lacks_material(&self, surface_ids: &BTreeSet<u32>) -> bool {
        surface_ids.is_empty() && !self.to_composite
    }

    /// 前の番号 `current` の代わりに出す番号。同じ絵が後のシェルに在ればその番号、無ければ `candidates` の
    /// 最初に在る番号。面・字の行き先・ゴーストの読み直しの全部がこの 1 本で決める。
    pub fn settle(
        &self,
        current: u32,
        candidates: &[u32],
        exists: impl Fn(u32) -> bool,
    ) -> SettledSurface {
        if let Some(id) = self.carried(current).filter(|&id| exists(id)) {
            return SettledSurface::Carried(id);
        }
        candidates
            .iter()
            .find(|&&id| exists(id))
            .map_or(SettledSurface::Hidden, |&id| SettledSurface::FellBack(id))
    }
}

#[cfg(test)]
#[path = "surface_renumber_tests.rs"]
mod tests;
