//! 計画の項の出どころ（どのサーフェスのどの element定義・アニメーションが描いた項か）の表。

use crate::world::EmoWorld;

/// 計画の中の出どころの番号（[`DrawPlan::origins`](crate::DrawPlan::origins) の添字）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

#[cfg(test)]
#[path = "origin_tests.rs"]
mod tests;
