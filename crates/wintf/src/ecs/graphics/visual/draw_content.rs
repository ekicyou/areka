use crate::numerics::*;
use bevy_ecs::prelude::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;

/// 描く中身 1 つの混ぜ方。重ね方とブレンドを同時には持てない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixMode {
    /// `DrawImage` の重ね方（13 種）。既定は `SOURCE_OVER`。
    Composite(D2D1_COMPOSITE_MODE),
    /// `ID2D1DeviceContext6::BlendImage` のブレンド（26 種・`MULTIPLY`〜`DIVISION`）。
    Blend(D2D1_BLEND_MODE),
    /// 下の画素とこのブレンドで混ぜた答えを、下の画素へ `SOURCE_ATOP` で閉じる。
    /// 合成の後の α は下の画素のまま。描く時点の下の画素（同じ層の中で先に描いた画素）を読む。
    BlendAtop(D2D1_BLEND_MODE),
}

impl Default for MixMode {
    fn default() -> Self {
        Self::Composite(D2D1_COMPOSITE_MODE_SOURCE_OVER)
    }
}

/// 描画面を持たない節の描く中身（閉じた命令の列・局所の外接矩形〔96 DPI の DIP〕・補間・混ぜ方）。
///
/// 持てば節になり、世界の行列（`WorldVisual`）と見た目の版（`VisualVersion`）を必ず連れてくる。
///
/// 重ね方（`MixMode::Composite`）が `SOURCE_OVER` でないとき、D2D の `DrawImage` は絵を今の軸に沿う
/// 切り抜きまで透明で広げてから合成する（`DESTINATION_IN` などは絵の外の画素にも効く）。
/// wintf は D2D の値をそのまま通す。ブレンド（`MixMode::Blend`）は絵の外の画素を変えない。
///
/// 切り抜き（矩形・角丸・図形）の内側では、重ね方とブレンドは切り抜きの形に依らず切り抜きが無いときと
/// 同じく下の画素に効き、切り抜きの外側は変わらない。不透明度の層の内側では、同じ層の中で先に描いた
/// 画素に効き、層の外の下の画素は層を重ねるときの不透明度でだけ変わる。
#[derive(Component, Clone, Debug, PartialEq)]
#[require(super::WorldVisual, super::VisualVersion)]
pub struct VisualDrawContent {
    pub local_aabb: Aabb,
    pub command_list: ID2D1CommandList,
    pub interpolation_mode: D2D1_INTERPOLATION_MODE,
    pub mix_mode: MixMode,
}

// SAFETY: VisualDrawContent は `ID2D1CommandList` を持つ。
// 作る: World を持つスレッド（UI スレッドが持つ World へは areka-emo-present の `draw_nodes`・areka-emo-text の
// `marker_surface`／`viewbox_draw_nodes` が UI スレッドで入れる。`single_threaded_schedules` が 13 本のスケジュールを UI スレッドに
// 固定する。`render_tree_offscreen` に渡す使い捨ての World へは、それを組んだスレッドで入れる）。使う: 同じスレッドの係だけ
// （PreRenderSurface の `update_draw_trees` が命令の列を複製して描画の木へ写す。使い捨ての World では `render_tree_offscreen` の中）。
// 捨てる: 同じスレッド（GraphicsSetup の `invalidate_dependent_components` が commands で外すか、World と一緒に落ちる）。
// 健全な理由: 命令の列は MULTI_THREADED の工場（`create_d2d_factory`）の `CreateDevice` で作った装置の資源で、D2D が工場の中で
// 呼び出しを直列化するので、どのスレッドから同時に呼んでもよい。別の装置で作った命令の列を入れる道は型で閉じられないので、
// 「`GraphicsCore` の装置で作り、閉じてから入れる」を使い手の約束とする。
unsafe impl Send for VisualDrawContent {}
// SAFETY: 共有の参照 `&VisualDrawContent` を持つのは World を持つスレッドの係だけ（上と同じ）で、MULTI_THREADED の工場が直列化するので同時の読みも安全。
unsafe impl Sync for VisualDrawContent {}

impl VisualDrawContent {
    /// 事前に計算済みの `local_aabb` を用いて `VisualDrawContent` を構築する。
    ///
    /// # 引数
    /// - `local_aabb`: コンテンツがローカル座標で占める AABB。
    ///   **論理単位（96DPI）** で与えること。DPI に依存した値を
    ///   入れると、モニタ跨ぎや DPI 変更時に内在プロパティとしての不変性が
    ///   崩れるため注意。`local_aabb` の外へはみ出す中身は、間引きと差分の描き直しで欠ける。
    /// - `command_list`: このコンテンツの描画コマンド列。呼び出し側で
    ///   [`ID2D1CommandList::Close`] 済みであることを想定する。
    /// - `interpolation_mode`: 描画時の補間モード。D2D は命令の列を描くときこの値を使わず中の命令の補間が
    ///   効く（WARP で測った・2026-11-14）。wintf はにじみの余白と、外の変形（物理の行列）で縮める
    ///   `HIGH_QUALITY_CUBIC` の規則にだけ使う。中身の中で縮める絵はこの値を見ずに描く矩形を件ごと
    ///   閉じる規則で扱う（WARP で全部の答えと一致を確かめた）ので、この値を変えても扱いは変わらない。
    /// - `composite_mode`: 描画時の合成モード（`MixMode::Composite` に包む）。
    #[inline]
    pub fn new_ex(
        local_aabb: Aabb,
        command_list: ID2D1CommandList,
        interpolation_mode: D2D1_INTERPOLATION_MODE,
        composite_mode: D2D1_COMPOSITE_MODE,
    ) -> Self {
        Self {
            local_aabb,
            command_list,
            interpolation_mode,
            mix_mode: MixMode::Composite(composite_mode),
        }
    }

    /// 混ぜ方をブレンド `blend_mode` にして構築する（引数は `new_ex` と同じ約束）。
    #[inline]
    pub fn new_blend(
        local_aabb: Aabb,
        command_list: ID2D1CommandList,
        interpolation_mode: D2D1_INTERPOLATION_MODE,
        blend_mode: D2D1_BLEND_MODE,
    ) -> Self {
        Self {
            local_aabb,
            command_list,
            interpolation_mode,
            mix_mode: MixMode::Blend(blend_mode),
        }
    }

    #[inline]
    pub fn new(local_aabb: Aabb, command_list: ID2D1CommandList) -> Self {
        Self::new_ex(
            local_aabb,
            command_list,
            D2D1_INTERPOLATION_MODE_LINEAR,
            D2D1_COMPOSITE_MODE_SOURCE_OVER,
        )
    }
}

/// 描く中身の命令の列を 1:1 で再生した画素が、どの画素でも描く範囲（軸に沿う整数の矩形の切り抜き）に依らないという宣言。
///
/// 付けるのは中身の持ち主で、同じ中身を途中で切って描いた答えと全部描いた答えがバイトで一致すると
/// 確かめた中身にだけ付ける。絵を変形して描く命令を含む中身には付けない。wintf は、この節の件を
/// 1:1（線形の部分が恒等・平行移動が物理ピクセルの整数）・`SOURCE_OVER` で置いた回だけ、範囲だけの
/// 描き直しの描く矩形をこの件の範囲まで広げず、描く矩形で切って描く。ほかの回の扱いは付けないときと同じ。
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrawRangeIndependent;
