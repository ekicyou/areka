//! 正規化 Surface 定義の公開形: `SurfaceMaster` / `NormalizedElement` / `Transform`。
//!
//! 下流（seriko・collision-geometry）が再パース・再展開なしに消費できる正規化定義を提供する。
//! element（レイヤ・画像パス・座標）に加え collisions・animations を保持する（`animation-sort` は
//! シェル全体の値として [`crate::EmoWorld::animation_sort`] が持つ）。element の置き方は `Transform`
//! （整数の位置と、後から当てた変形）で表現する。

use crate::look::Affine;
use crate::method::ComposeMethod;
use crate::nesting::ElementKind;
use bevy_ecs::component::Component;

/// element の置き方。整数の位置と、後から当てた変形。項の座標 p は `p·turn ＋ 位置` に置かれる。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    /// 後から当てた変形（合成の計画の段では `None`）。
    pub turn: Option<Affine>,
    /// 平行移動 X。
    tx: i64,
    /// 平行移動 Y。
    ty: i64,
}

impl Transform {
    /// 恒等変換（平行移動なし＝`translate(0, 0)`）。
    pub fn identity() -> Self {
        Transform::translate(0, 0)
    }

    /// X,Y 平行移動（転記 x,y）。
    pub fn translate(x: i64, y: i64) -> Self {
        Transform {
            turn: None,
            tx: x,
            ty: y,
        }
    }

    /// 純平行移動（後から当てた変形が無い）か。
    pub fn is_translation(&self) -> bool {
        self.turn.is_none()
    }

    /// 平行移動成分 `(x, y)`。
    pub fn offset(&self) -> (i64, i64) {
        (self.tx, self.ty)
    }
}

impl Default for Transform {
    fn default() -> Self {
        Transform::identity()
    }
}

/// 正規化 Surface 定義（公開形・collisions/animations 保持・下流はこれを唯一の正とする）。
///
/// `elements` は layer 昇順・同 layer は登場順（下流が保つ前提）。`animations` は転記層の
/// [`Animation`] を interval/pattern ごとそのまま保持し、seriko が再利用する。
///
/// [`Animation`]: areka_parsers::shell::Animation
///
/// `EmoWorld` の per-ghost `bevy_ecs` World では surface 1件＝entity 1件の component として
/// 常駐する。`surface(id)` は本型を `&SurfaceMaster` として直接返す。
#[derive(Debug, Clone, PartialEq, Component)]
pub struct SurfaceMaster {
    /// surface id。
    pub id: u32,
    /// layer 昇順・同 layer は登場順の正規化 element 群。
    pub elements: Vec<NormalizedElement>,
    /// 当たり判定領域（転記のまま）。
    ///
    /// 順序不変条件: **登場順**。追記と 2 つ目の波括弧の行は末尾へ足す（波括弧だけは同じ collision番号の
    /// 前の行を除いてから・畳み込みの `add_lines`）。
    /// 画家則（後定義が手前）はこの順序に意味論を載せる（提示の層が ID の描き先を後ろから塗って
    /// 最前面を決める）ため、この順序は挙動上の意味を持つ。
    pub collisions: Vec<areka_parsers::shell::Collision>,
    /// SERIKO animation 群（interval/pattern を転記のまま保持）。
    pub animations: Vec<areka_parsers::shell::Animation>,
}

/// 正規化 element（レイヤ・画像パス・置き方・合成メソッド）。
#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedElement {
    /// 合成レイヤ（昇順が下から上）。
    pub layer: u32,
    /// 画像パス（atlas resolve キー・デバッグ）。
    pub path: areka_parsers::shell::ElementPath,
    /// 転記 x,y の位置。
    pub transform: Transform,
    /// 合成メソッド。今は常に [`Overlay`]（転記契約による）。
    ///
    /// [`Overlay`]: crate::method::ComposeMethod::Overlay
    pub method: ComposeMethod,
    /// 置くもの（画像か、サーフェスの番号か）。`path` から [`element_kind`] で読み分けた結果。
    ///
    /// [`element_kind`]: crate::nesting::element_kind
    pub kind: ElementKind,
    /// `--clipping` の矩形（画像の element定義だけ・入れ子の面と土台の絵は `None`）。
    pub clip: Option<areka_parsers::shell::ElementClip>,
    /// `--alpha` の値（書かれていなければ `None`・土台の絵は `None`）。
    pub alpha: Option<u8>,
    /// オプションの並びの原文（土台の絵は空）。描く大きさは元画像の大きさが分かってから読む。
    pub options: areka_parsers::shell::ElementOptions,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `translate` は平行移動成分を保持し、純平行移動と判定される。
    #[test]
    fn translate_offset_and_is_translation() {
        let t = Transform::translate(3, -4);
        assert_eq!(t.offset(), (3, -4));
        assert!(t.is_translation());
    }

    /// 恒等変換の平行移動成分は (0, 0)。
    #[test]
    fn identity_has_zero_offset() {
        let t = Transform::identity();
        assert_eq!(t.offset(), (0, 0));
        assert!(t.is_translation());
        assert_eq!(t, Transform::default());
    }
}
