//! 基準位置の差し替えの型と正典の既定。

use wintf::ecs::SizeI;

use super::resolver::PointPx;

/// basepos（基準位置）解決の型シーム。
///
/// 実導出は [`CanonDefaultBasepos`]（正典既定＝x=サーフェス幅÷2・y=下端）のみ。宣言
/// `point.basepos` を差す別実装を差し込むための差替点として型だけを用意してある
/// （doc/COMPAT_ARCHITECTURE.md の対応表に登記）。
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
