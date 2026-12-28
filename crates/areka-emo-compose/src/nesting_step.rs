//! 入れ子の辺の決まり: 面 1 つから出る辺（①〜③）の先を、辺の種類と一緒に渡す。

use super::{NestTable, PartKey};
use crate::bind::BindSet;
use crate::pattern::{Cell, PatternState};

/// 面 1 つから出る辺の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NestEdge {
    /// ① element定義の子。
    Element,
    /// ② 有効な着せ替えの手順の描くコマの先（その段の欄にその animation のコマが無い）。
    Bind { animation: u32 },
    /// ②' `always` の経過 0 の先（その段の欄が「載っていない」。`bind+always` は着せ替えが有効なときだけ）。
    AlwaysRest { animation: u32 },
    /// ③ その段の欄のコマの先。
    Frame { animation: u32 },
}

impl NestTable {
    /// `surface` から出る辺の先を `visit(先, 辺)` へ渡す（`surface == top` なら一番上の欄を、
    /// それ以外は部品 `surface` の欄を読む）。`top` へ戻る辺は渡さない。
    ///
    /// 渡す順は ① element定義の子 → ② 有効な着せ替え（鍵が `binds` に在る）の描くコマの先（同じ animation の
    /// 番号にコマが在ればコマが置き換えるので渡さない）→ ②' `always` の経過 0 の先（その animation の欄が
    /// 「載っていない」ときだけ）→ ③ その段の欄のコマのうち描画メソッドが動くものの先。②' と ③ は、
    /// `bind` を含む組み合わせ（[`is_gated_bind`](Self::is_gated_bind)）なら鍵が `binds` に在るものだけ。
    /// 先は部品として入れる面だけ（`flatten_surface` と同じ辺）。
    /// 同じ先を何度渡してもよい（重なりの除去は呼び手が持つ）。
    pub fn edges_from(
        &self,
        surface: u32,
        top: u32,
        binds: &BindSet,
        pattern: &PatternState,
        mut visit: impl FnMut(u32, NestEdge),
    ) {
        let mut emit = |target: u32, edge: NestEdge| {
            if target != top {
                visit(target, edge);
            }
        };
        let is_top = surface == top;
        let parts = self.parts(surface);
        let key = (!is_top).then_some(PartKey::Surface(surface));
        let worn = |id: u32| binds.contains(parts.map_or(id, |p| p.gate(id)));
        // 純 `bind` のコマは無効でも数える。
        let dressed = |id: u32| !self.is_gated_bind(surface, id) || worn(id);
        if let Some(p) = parts {
            for &child in &p.children {
                emit(child, NestEdge::Element);
            }
            for &(id, target) in &p.bind_targets {
                if worn(id) && !pattern.holds(key, id) {
                    emit(target, NestEdge::Bind { animation: id });
                }
            }
            for &(id, target) in &p.always_rest {
                if pattern.cell(key, id) == Cell::Rest && dressed(id) {
                    emit(target, NestEdge::AlwaysRest { animation: id });
                }
            }
        }
        // 段の種類で読む欄だけを回す（使わない欄を全部なめない）。
        let top_frames = is_top.then(|| pattern.iter()).into_iter().flatten();
        let part_frames = (!is_top)
            .then(|| pattern.part(surface))
            .into_iter()
            .flatten();
        for (id, frame) in top_frames.chain(part_frames) {
            if frame.method.is_implemented()
                && dressed(id)
                && self.enterable.contains(&frame.surface_id)
            {
                emit(frame.surface_id, NestEdge::Frame { animation: id });
            }
        }
    }
}

#[cfg(test)]
#[path = "nesting_step_tests.rs"]
mod tests;
