//! 基準位置の差し替えの型と正典の既定。

use wintf::ecs::SizeI;

use super::resolver::PointPx;

/// basepos（基準位置）解決の型シーム。
///
/// 実導出は [`CanonDefaultBasepos`]（正典既定＝x=サーフェス幅÷2・y=下端）のみ。宣言
/// `point.basepos` を差す別実装を差し込むための差替点として型だけを用意してある
/// （doc/compat-architecture.md の対応表に登記）。
///
/// 入力は窓寸法（物理 px・`WindowPos.size` 由来）のみ。論理 px 系（BoxStyle）を経由しないことで
/// 二重スケールを型で構造的に防ぐ。
// TODO: 宣言された `point.basepos` を差す resolver を足す。
pub trait BaseposResolver {
    /// 窓寸法（物理 px）に対する basepos（窓左上原点相対・物理 px）を返す。
    fn basepos(&self, window_size: SizeI) -> PointPx;
}

/// 正典既定の basepos（x=サーフェス幅÷2・y=下端＝height）。
///
/// emo2 は `point.basepos` を宣言せず、この既定がそのまま適用される。y の「下端」は
/// 窓左上原点からの相対＝サーフェス高さ（`height`）そのもの。奇数幅は整数除算で切り捨てる。
pub struct CanonDefaultBasepos;

impl BaseposResolver for CanonDefaultBasepos {
    fn basepos(&self, window_size: SizeI) -> PointPx {
        PointPx {
            x: window_size.width / 2,
            y: window_size.height,
        }
    }
}

/// 大きさの変わりの前と後で、横の倍率が負か（負の間は基準位置を窓の中で左右に写す）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MirrorX {
    /// 変わる前の横の倍率が負か。
    pub before: bool,
    /// 変わった後の横の倍率が負か。
    pub after: bool,
}

/// 窓の大きさが変わってもシェル原点（左上＋基準位置）を画面の同じ点に留める、新しい左上を返す。
///
/// 横が負の間は基準位置の横を `幅 − x` に写す（裏返った絵の足元を原点の上に保つ）。縦は写さない
/// （写すと下に吸着した窓が作業領域の下へ落ちる）。整数のまま原点から引くので、何度続けても原点はずれない。
pub fn top_left_keeping_origin<R: BaseposResolver>(
    resolver: &R,
    top_left: PointPx,
    before: SizeI,
    after: SizeI,
    mirror: MirrorX,
) -> PointPx {
    let base = |size: SizeI, mirrored: bool| {
        let p = resolver.basepos(size);
        match mirrored {
            true => PointPx {
                x: size.width.saturating_sub(p.x),
                y: p.y,
            },
            false => p,
        }
    };
    let from = base(before, mirror.before);
    let to = base(after, mirror.after);
    PointPx {
        x: top_left.x.saturating_add(from.x).saturating_sub(to.x),
        y: top_left.y.saturating_add(from.y).saturating_sub(to.y),
    }
}

#[cfg(test)]
#[path = "basepos_tests.rs"]
mod tests;
