//! 番号の引き継ぎ: 読み直しとシェルの切り替えの前のサーフェスの番号を、後の番号へ写す表。

use std::collections::BTreeMap;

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

/// 番号の引き継ぎの表。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SurfaceRenumber {
    /// 番号が変わるものだけを持つ（`None` は無くなった）。
    moved: BTreeMap<u32, Option<u32>>,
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
        Self { moved }
    }

    /// 差し替えの前の番号の行き先。
    pub fn apply(&self, surface: u32) -> Renumbered {
        match self.moved.get(&surface) {
            None => Renumbered::Same,
            Some(&Some(to)) => Renumbered::To(to),
            Some(None) => Renumbered::Gone,
        }
    }
}

#[cfg(test)]
#[path = "surface_renumber_tests.rs"]
mod tests;
