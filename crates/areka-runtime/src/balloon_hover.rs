//! バルーンの上の滞在の集合（`BalloonHover`・席ごと・UI スレッド）。
//!
//! 可視性の相（`balloon_visibility_phase`）が読み、非表示への遷移で掃除し、入力の側（`areka_input::balloon` の移動・離脱）が書く。
//! `BalloonWiring` ごと下ろすと選択の送り口まで連れて来るため、集合だけを runtime の型にしてある。
//! 席の表（`GhostSeatMap`）に席ごとに置く。置くのは `BalloonWiring` と同じ時（本番は `areka_input::seat_route::bind_pending_input`）。

use std::collections::HashSet;

/// ポインタがバルーン窓の上に居る scope の集合。
///
/// 選択肢行の追跡（`BalloonWiring::hover`）とは**別概念の独立した軸**——こちらは「バルーンの上に
/// 居るか」だけを表す（選択肢の有無・行ヒットの有無に依存しない）。
#[derive(Debug, Default)]
pub struct BalloonHover(HashSet<usize>);

impl BalloonHover {
    /// scope のバルーン窓上にポインタが居るかを照会する。未観測の scope は偽。
    ///
    /// バルーン可視性の相が毎フレームの観測収集で読む（`balloon_visibility_phase` の `collect_observations`）。
    pub fn is_balloon_hovered(&self, scope: usize) -> bool {
        self.0.contains(&scope)
    }

    /// scope のバルーン窓上へポインタが入った（居る）ことを記録する。
    ///
    /// 選択肢行の追跡（`BalloonWiring::set_hover`）とは独立——行に当たっていなくても記録する。
    pub fn set_balloon_hover(&mut self, scope: usize) {
        self.0.insert(scope);
    }

    /// scope のバルーン滞在の記録を落とす（離脱・非表示遷移時の掃除）。
    ///
    /// 窓外離脱（`PointerLeave`）のほか、可視性コントローラが非表示遷移で呼ぶ掃除口でもある——
    /// 不可視の間は `PointerLeave` が届かず、放置すると滞在が真のまま固着して恒久抑止になる。
    /// 未記録 scope への呼出は no-op（冪等）。
    pub fn clear_balloon_hover(&mut self, scope: usize) {
        self.0.remove(&scope);
    }

    /// `keep` が偽を返すスコープの滞在の記録を落とす（窓を外したスコープの掃除）。
    pub fn retain_scopes(&mut self, keep: impl Fn(usize) -> bool) {
        self.0.retain(|scope| keep(*scope));
    }
}

#[cfg(test)]
#[path = "balloon_hover_tests.rs"]
mod tests;
