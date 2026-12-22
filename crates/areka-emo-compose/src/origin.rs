//! 計画の項の出どころ（どのサーフェスのどの element定義・アニメーションが描いた項か）の表。

use crate::draw_plan::DrawPlan;
use crate::world::EmoWorld;

/// 計画の中の出どころの番号（[`DrawPlan::origins`](crate::DrawPlan::origins) の添字）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct OriginId(pub(crate) u32);

/// 出どころ 1 つ。親をたどると根のサーフェスに着く。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Origin {
    /// 置いた側（根のサーフェスだけ `None`）。差し込まれたアニメーションの親は、差し込んだアニメーション。
    pub parent: Option<OriginId>,
    /// 種類。
    pub kind: OriginKind,
}

/// 出どころの種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OriginKind {
    /// 置かれたサーフェス。
    Surface {
        /// 面の番号。
        id: u32,
        /// 着せ替えの手順が置いた面は手順の中の位置（0 始まり）。ほかは 0。
        nth: u32,
        /// 根の原点からの位置。
        at: (i64, i64),
        /// 外形の大きさ。
        size: (u32, u32),
    },
    /// element定義の行（ファイル名の慣習で置いた土台の絵は element0 の 1 行目）。
    Element {
        /// element番号。
        number: u32,
        /// 同じ番号の行の中の何行目か（0 始まり・描かない行も数える）。
        nth: u32,
    },
    /// アニメーション。
    Animation {
        /// animation の番号。
        id: u32,
    },
}

/// 対象（element 1 枚・アニメーションのまとまり・サーフェス全体）。根のサーフェスからの道筋で指す。
///
/// 段が無ければ根のサーフェスの全体、最後の段が [`PathStep::Surface`] なら部品として置かれた面の全体。
/// 差し込まれたアニメーションの道筋に差し込んだ側は書かないので、単独で描くときと同じ道筋になる。
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PicturePath {
    /// 描く面（根のサーフェス）の番号。
    pub root: u32,
    /// 根から対象までの段。
    pub steps: Vec<PathStep>,
}

/// 道筋の 1 段。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PathStep {
    /// 面の中の element定義の行。
    Element {
        /// element番号。
        number: u32,
        /// 同じ番号の行の中の何行目か（0 始まり・描かない行も数える）。
        nth: u32,
    },
    /// 面の中のアニメーション（animation の番号）。
    Animation(u32),
    /// 直前の段が置いたサーフェス。
    Surface {
        /// 面の番号。
        id: u32,
        /// 着せ替えの手順が置いた面は、手順の列の中の位置（番号の順に並べて使えない行を除いた 0 始まりの
        /// 番号・`insert` と `import` の手順も数える）。同じ面の何度目かではない。ほかが置いた面は 0。
        nth: u32,
    },
}

impl Origin {
    /// 置いた側からの道筋の段（根は `None`）。
    pub(crate) fn step(&self) -> Option<PathStep> {
        self.parent?;
        Some(match self.kind {
            OriginKind::Surface { id, nth, .. } => PathStep::Surface { id, nth },
            OriginKind::Element { number, nth } => PathStep::Element { number, nth },
            OriginKind::Animation { id } => PathStep::Animation(id),
        })
    }
}

impl OriginKind {
    /// 面 `id` を根の原点から `at` に置いた出どころ。
    pub(crate) fn surface(world: &EmoWorld, id: u32, nth: u32, at: (i64, i64)) -> OriginKind {
        let extent = world.extent(id);
        OriginKind::Surface {
            id,
            nth,
            at,
            size: (extent.w, extent.h),
        }
    }
}

impl OriginId {
    /// 表 `table` の終わりへ出どころを足し、その番号を返す。
    pub(crate) fn push(
        table: &mut Vec<Origin>,
        parent: Option<OriginId>,
        kind: OriginKind,
    ) -> OriginId {
        let id = OriginId(table.len() as u32);
        table.push(Origin { parent, kind });
        id
    }

    /// 置いた側の番号（根は自分）。
    pub(crate) fn parent(self, table: &[Origin]) -> OriginId {
        let origin = table.get(self.0 as usize);
        origin.and_then(|o| o.parent).unwrap_or(self)
    }
}

/// 描いている対象と道筋の行き来。自分も下の出どころも項を 1 つも持たない出どころは「描いていない」とみなす。
impl DrawPlan {
    /// この計画が描いている対象の全部（置いた側が先）。
    pub fn pictures(&self) -> impl Iterator<Item = PicturePath> + '_ {
        self.drawn()
            .into_iter()
            .enumerate()
            .filter(|&(_, drawn)| drawn)
            .map(|(i, _)| self.path_of(OriginId(i as u32)))
    }

    /// 出どころ `origin` の道筋。描いていない出どころの道筋も答えるが、[`DrawPlan::find`] では引けない。
    ///
    /// # Panics
    ///
    /// `origin` がこの計画の番号の範囲に無いとき。
    pub fn path_of(&self, origin: OriginId) -> PicturePath {
        let mut steps: Vec<_> = self.steps_up(origin).collect();
        steps.reverse();
        PicturePath {
            root: self.surface_id,
            steps,
        }
    }

    /// 道筋 `path` の指す出どころ。面に無い対象と、描いていない対象は `None`。
    pub fn find(&self, path: &PicturePath) -> Option<OriginId> {
        if path.root != self.surface_id {
            return None;
        }
        // 1 つの段が同じ animation を積むのは 1 度だけなので、同じ道筋の出どころは 2 つ無い。
        let id = (0..self.origins.len() as u32)
            .map(OriginId)
            .find(|&id| self.steps_up(id).eq(path.steps.iter().rev().copied()))?;
        self.drawn()[id.0 as usize].then_some(id)
    }

    /// 出どころごと（`origins` の添字）の、描いているか。
    fn drawn(&self) -> Vec<bool> {
        let mut drawn = vec![false; self.origins.len()];
        for &item in &self.item_origins {
            let mut next = Some(item);
            while let Some(id) = next
                && !std::mem::replace(&mut drawn[id.0 as usize], true)
            {
                next = self.origins[id.0 as usize].parent;
            }
        }
        drawn
    }

    /// `origin` から根へ向かう段（根と、差し込んだ側のアニメーションは除く）。
    fn steps_up(&self, origin: OriginId) -> impl Iterator<Item = PathStep> + '_ {
        let mut from_animation = false;
        std::iter::successors(Some(self.origins[origin.0 as usize]), |o| {
            o.parent.map(|p| self.origins[p.0 as usize])
        })
        .filter_map(move |o| {
            let is_animation = matches!(o.kind, OriginKind::Animation { .. });
            let inserter = std::mem::replace(&mut from_animation, is_animation) && is_animation;
            if inserter { None } else { o.step() }
        })
    }
}

#[cfg(test)]
#[path = "origin_tests.rs"]
mod tests;
