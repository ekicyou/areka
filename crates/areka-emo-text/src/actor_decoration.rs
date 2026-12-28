//! バルーン背景色の受け口（`actor.rs` の子）。
//!
//! 無効表示の見た目の色は「背景 + 文字色 × 2 を 3 で割る」混色で導く
//! （[`crate::color::mix_disabled`] が唯一の実装点）。その `背景` を結線層が
//! ランタイムへ預ける口が本モジュールである。
//!
//! 背景付きの解決（[`ResolvedBalloonText::resolve_with_background`]）も持つ
//! （`actor.rs` の [`resolve`](ResolvedBalloonText::resolve) は背景を白にしてここへ委譲する）。
//! 2 層を純粋状態へ差し込む点は `actor.rs` の [`TextLayerRuntime::register_actor`] だけで、
//! 装着も再追従もそこへ合流する。
//!
//! 範囲外ゆえ無視した `origin` 宣言の作者向け警告（[`warn_ignored_origin`]）も持つ。
//! 書く時点は登録口のままで、置き場所だけがこの子モジュールである。

use std::rc::Rc;
use std::sync::Arc;

use areka_emo_present::balloon_marker::MarkerImage;

use areka_parsers::balloon::BalloonModel;
use dola::cue::ActorKey;
use tracing::{debug, error, warn};
use wintf::ecs::GraphicsCore;

use super::{ActorRender, ResolvedBalloonText, TextLayerRuntime};
use crate::TextLayerError;
use crate::bindings::IDWriteFactory2;
use crate::choice::{CursorFallback, ResolvedChoiceStyle};
use crate::draw::{
    DEFAULT_BALLOON_BACKGROUND, DWriteMetrics, FontCatalog, ProbeCache, ResolvedFont,
};
use crate::inline_marker::InlineMarkerLook;
use crate::look::GlyphStyles;
use crate::region::TextRegion;
use crate::reveal_fade::RevealMode;
use crate::scroll_marker::ResolvedMarkerPlacement;
use crate::state::{ActorTextState, TextLayerConfig};
use crate::surface::TextSurface;
use crate::viewbox_draw::{LayerPictures, ViewboxExecutor};
use crate::wrap::{Typesetting, WrapMode};
use crate::writing::WritingMode;

/// 描画実行部と計測器を組み、全部通ってから `attach` で供給面を付けて 1 actor 分の描画資源にする。
/// 面を付けるのを最後にするのは、組み立てが失敗したときに窓の子の entity を残さないため
/// （どれも面を要らない）。
///
/// フォント候補列の解決台帳（[`FontCatalog`]）は**ここで 1 つだけ**作り、計測器と描画器の
/// 双方へ共有で渡す。台帳が 2 つあると、同じ候補列が全滅したときの記録が二重に出る。
/// 字の幅の控え（[`ProbeCache`]）はランタイムが 1 つだけ持ち、その写しを計測器へ渡す。
/// `pictures` は、ランタイムが場所ごとに持つ絵の取っ手の写し。
///
/// `actor.rs` ではなく本ファイルに置くのは、`actor.rs` が 1 ファイル 1,000 行の見張りの
/// 間近にあるため。
#[allow(clippy::too_many_arguments)]
pub(super) fn build_actor_render(
    core: &GraphicsCore,
    attach: impl FnOnce() -> Result<TextSurface, TextLayerError>,
    font: &ResolvedFont,
    mode: WritingMode,
    config: &TextLayerConfig,
    probes: Rc<ProbeCache>,
    pictures: Rc<LayerPictures>,
    actor: &ActorKey,
) -> Result<ActorRender, TextLayerError> {
    let Some(factory) = core.dwrite_factory() else {
        error!(actor = %actor, "present_frame: dwrite_factory 不在（metrics を構築できない）");
        return Err(TextLayerError::Device {
            hresult: 0,
            context: "GraphicsCore::dwrite_factory",
        });
    };
    let factory = factory.as_interface::<IDWriteFactory2>();
    let fonts = Rc::new(FontCatalog::new(factory)?);
    let executor = ViewboxExecutor::new_shared(core, Rc::clone(&fonts), pictures)?;
    let metrics = DWriteMetrics::new_shared(factory, font, mode, config, fonts, probes)?;
    Ok(ActorRender {
        surface: attach()?,
        executor,
        metrics,
        markers: None,
        markers_failed: None,
        margin_limit_warned: false,
        frame_memo: None,
        break_memo: Default::default(),
        #[cfg(test)]
        frame_rebuilds: 0,
    })
}

/// 配置層へ渡す「グリフ序数→見た目」の読み口を当該 actor の状態から組む。
///
/// `default` は**装着済みバルーン定義の既定**（`resolved.font.looks.default`）を使う。
/// 純粋状態が持つ 2 層と同一の値（[`TextLayerRuntime::register_actor`] が差し込む）で、
/// 配置と描画が同じ既定を見る。
pub(super) fn glyph_styles_of<'a>(
    actor_state: &'a ActorTextState,
    resolved: &'a ResolvedBalloonText,
) -> GlyphStyles<'a> {
    GlyphStyles {
        table: actor_state.styles(),
        ids: actor_state.glyph_styles(),
        default: &resolved.font.looks.default,
    }
}

/// 範囲外ゆえ無視した `origin` 宣言を、装着 1 回につき成分 1 つ 1 件の `warn!` で知らせる。
///
/// 書く**時点**は登録口（[`TextLayerRuntime::register_actor`]）のままである。「読み込み
/// （装着）1 回につき 1 件」という意味を持つ層がそこだからで、折返しの警告と同じ扱いである。
/// 関数の置き場所だけを子モジュールにするのは、`actor.rs` が 1 ファイル 1,000 行の
/// 見張りの間近にあるため。
///
/// # 件数
///
/// `previous` は当該 actor の**前回の**解決済み領域（未登録＝装着なら `None`）。領域の値が
/// 新しく決まったとき——初回、または前回と異なる領域——だけ書く。値の同じ再追従は 0 件。
///
/// 範囲の内外の判定そのものは**ここでは引き直さない**。純粋層が
/// [`TextRegion::ignored_origin`] に載せて運んだ値を読むだけである（同じ判定式が 2 か所に
/// あると、片方だけが直って静かに食い違う）。
pub(super) fn warn_ignored_origin(
    balloon: &str,
    resolved: &ResolvedBalloonText,
    previous: Option<TextRegion>,
) {
    let region = resolved.region;
    if previous == Some(region) {
        return;
    }
    let (ignored_x, ignored_y) = region.ignored_origin();
    let (corner_x, corner_y) = region.start();
    let (left, right) = (region.left(), region.right());
    let (top, bottom) = (region.top(), region.bottom());
    for (key, ignored, range_min, range_max, corner) in [
        ("origin.x", ignored_x, left, right, corner_x),
        ("origin.y", ignored_y, top, bottom, corner_y),
    ] {
        let Some(ignored) = ignored else { continue };
        warn!(
            balloon,
            key,
            resolved = ignored,
            range_min,
            range_max,
            corner,
            "origin に指定した文字の書き始めの位置が、文字を描いてよい範囲（validrect）の外にある——指定は使わず、範囲の書き始めの角から書いた"
        );
    }
}

/// 画像の外へ解けて 0 に切った近い辺（`validrect.left`・`validrect.top`）を、値が新しく決まった
/// ときだけ辺ごとに 1 件の `warn!` で知らせる。件数の規則は [`warn_ignored_origin`] と同じ
/// （`previous` が同じ領域なら書かない）。切る前の解決値は [`TextRegion::clipped_near`] が運ぶ。
pub(super) fn warn_clipped_near_edges(
    balloon: &str,
    resolved: &ResolvedBalloonText,
    previous: Option<TextRegion>,
) {
    let region = resolved.region;
    if previous == Some(region) {
        return;
    }
    let (clipped_left, clipped_top) = region.clipped_near();
    let (image_width, image_height) = region.image_size();
    for (key, clipped) in [
        ("validrect.left", clipped_left),
        ("validrect.top", clipped_top),
    ] {
        let Some(resolved) = clipped else { continue };
        warn!(
            balloon,
            key,
            resolved,
            clipped = 0.0_f32,
            image_width,
            image_height,
            "validrect の近い辺が画像の外に解けた——画像の端（0）に切って使う"
        );
    }
}

/// 選択肢の飾りの縮退（`cursor.blendmethod` の ROP 系・`cursor.style` の下線系）と、正典の 4 つの
/// どれでもない `cursor.style`（既定の square で描く）を、置き場ごとに値が決まったときだけ `warn!` で
/// 知らせる。
///
/// 警告を純粋な解決（[`ResolvedChoiceStyle::resolve`]）の中で出すと解き直しのたびに出るので、
/// ここで出す。
///
/// # 件数
///
/// `previous` は当該の置き場の**前の**解き直しの入力から取り出した値（無ければ `None`）。成分
/// ごとに「新しい値が在り、前と違う」ときだけ 1 件書く。装着は 1 件、値の同じ再追従は 0 件、
/// 値の変わる再追従は変わった成分だけ 1 件。普通のバルーンの呼び手は、記憶を消す直の登録口
/// （[`TextLayerRuntime::register_actor`]）を呼ぶ**前に** `previous` を取り出す。直の登録口の
/// 後の最初の再追従は「前は無い」になりもう 1 件出るが、本番の結線は直の登録口を使わない。
pub(super) fn warn_cursor_fallback(
    balloon: &str,
    now: &CursorFallback,
    previous: Option<&CursorFallback>,
) {
    if let Some(blendmethod) = now.blendmethod.as_deref()
        && previous.is_none_or(|p| p.blendmethod.as_deref() != Some(blendmethod))
    {
        warn!(
            balloon,
            blendmethod, "cursor.blendmethod ROP 系は M1 未対応: none 扱い（色ベース描画）へ縮退"
        );
    }
    if let Some(style) = now.underline_style.as_deref()
        && previous.is_none_or(|p| p.underline_style.as_deref() != Some(style))
    {
        warn!(
            balloon,
            style, "cursor.style underline 系は M1 未対応: SquareFill へ縮退"
        );
    }
    if let Some(style) = now.unknown_style.as_deref()
        && previous.is_none_or(|p| p.unknown_style.as_deref() != Some(style))
    {
        warn!(
            balloon,
            style,
            "cursor.style が正典の値（square・underline・square+underline・none）のどれでもない: 既定の square で描く"
        );
    }
}

impl ResolvedBalloonText {
    /// [`resolve`](Self::resolve) にバルーンの**背景色**（面 0 の原点画素・sRGB 非
    /// premultiplied）を与えた形。
    ///
    /// 背景色は無効表示の見た目の色を導くためだけに使う（混色の式は
    /// [`crate::color::mix_disabled`] が唯一の実装点）。背景を知らない呼び手は
    /// [`resolve`](Self::resolve) を使い、[`DEFAULT_BALLOON_BACKGROUND`]（白）が採られる。
    ///
    /// 装着（[`TextLayerRuntime::register_actor_binding`]）と再追従
    /// （[`TextLayerRuntime::refresh_actor_binding`]）はどちらもこの口を
    /// `background_of(actor)` 付きで通る——churn ガードの比較が同じ導出で揃うため、
    /// 背景が変わらない限り再追従は作り直しを起こさない。
    pub fn resolve_with_background(
        model: &BalloonModel,
        image_size: (u32, u32),
        background: (u8, u8, u8),
    ) -> ResolvedBalloonText {
        let mode = WritingMode::resolve(model);
        let font = ResolvedFont::resolve_with_background(model, background);
        // hover の強調スタイルはここで一度だけ解決し、下流は読むだけにする。
        let choice_style = ResolvedChoiceStyle::resolve(Some(model.cursor()), font.color);
        ResolvedBalloonText {
            mode,
            region: TextRegion::resolve(model, image_size, mode),
            font: Arc::new(font),
            wrap: WrapMode::resolve(model),
            typesetting: Typesetting::resolve(model),
            choice_style,
            markers: ResolvedMarkerPlacement::resolve(model.arrow_keys(), image_size),
            reveal: RevealMode::resolve(model),
            scroll_out: crate::scroll_fade::resolve_scroll_out(model),
        }
    }
}

impl TextLayerRuntime {
    /// バルーン背景の原点画素（sRGB・非 premultiplied）を actor ごとに覚える。
    ///
    /// 装着（[`register_actor_view`](Self::register_actor_view)）の**前**に呼ぶ——装着の
    /// 時点で覚えている値が 2 層の無効表示の色に焼かれるため、後から入れても既に装着済みの
    /// スコープには効かない（次の再追従で効く）。
    pub fn set_balloon_background(&mut self, actor: ActorKey, background: (u8, u8, u8)) {
        debug!(
            actor = %actor,
            background = ?background,
            "バルーン背景色を受け取った（無効表示の色の混色に使う）"
        );
        self.balloon_background.insert(actor, background);
    }

    /// 行の中の印の絵を actor ごとに覚える（`None` は既定の丸へ戻す）。
    ///
    /// 値を覚えるだけで、今の場所の値（`layout_input`）には押し直さない
    /// （[`set_balloon_background`](Self::set_balloon_background) と同じ形）。次の再追従が、解いて
    /// 押した値と `layout_input` の違いに気づいて組み直す。
    pub fn set_inline_marker(&mut self, actor: ActorKey, image: Option<Arc<MarkerImage>>) {
        debug!(
            actor = %actor,
            image = ?image.as_ref().map(|i| (i.width, i.height)),
            "行の中の印の絵を受け取った（無ければ既定の丸）"
        );
        let previous = match image {
            Some(image) => self.inline_marker.insert(actor.clone(), image),
            None => self.inline_marker.remove(&actor),
        };
        // 箱は登録の時にしか押さないので、変わった actor を次の箱の同期へ知らせる。
        let changed = match (&previous, self.inline_marker.get(&actor)) {
            (Some(old), Some(new)) => !Arc::ptr_eq(old, new),
            (None, None) => false,
            _ => true,
        };
        if changed {
            self.inline_marker_changed.insert(actor);
        }
    }

    /// 覚えている印の見た目（未設定は既定の丸）。
    pub(super) fn inline_marker_of(&self, actor: &ActorKey) -> InlineMarkerLook {
        self.inline_marker
            .get(actor)
            .map_or(InlineMarkerLook::Dot, |image| {
                InlineMarkerLook::Image(Arc::clone(image))
            })
    }

    /// 背景付きで解き、解いた直後の値へその actor の印の見た目を押す（装着・再追従・箱の解決の 3 か所）。
    pub(super) fn resolve_stamped(
        &self,
        actor: &ActorKey,
        model: &BalloonModel,
        image_size: (u32, u32),
        background: (u8, u8, u8),
    ) -> ResolvedBalloonText {
        self.stamped(
            actor,
            ResolvedBalloonText::resolve_with_background(model, image_size, background),
        )
    }

    /// 解いた値へその actor の印の見た目を押す（`resolve_stamped` と箱の登録の覚えの複製）。
    pub(super) fn stamped(
        &self,
        actor: &ActorKey,
        mut resolved: ResolvedBalloonText,
    ) -> ResolvedBalloonText {
        Arc::make_mut(&mut resolved.font).inline_marker = self.inline_marker_of(actor);
        resolved
    }

    /// 普通のバルーンの名前（バルーンのフォルダ名）を actor ごとに覚える（結線が入れる）。
    /// 折り返しの基準と無視した書き出し位置の 2 つの警告の名前の欄に出る。後から入れても
    /// 既に出した警告は書き直さない（次に値が新しく決まった登録から効く）。
    pub fn set_balloon_label(&mut self, actor: &ActorKey, label: String) {
        debug!(actor = %actor, label = label.as_str(), "普通のバルーンの名前を受け取った（警告の名前の欄に出す）");
        self.balloon_label.insert(actor.clone(), label);
    }

    /// 普通のバルーンの警告の名前の欄（入れた名前・未設定は `スコープ{番号}のバルーン`）。
    pub(super) fn balloon_label_of(&self, actor: &ActorKey) -> String {
        self.balloon_label
            .get(actor)
            .cloned()
            .unwrap_or_else(|| format!("スコープ{actor}のバルーン"))
    }

    /// 覚えている背景色（未設定は [`DEFAULT_BALLOON_BACKGROUND`]＝白）。
    ///
    /// 装着と再追従が**同じ値**を読むことで、churn ガードの比較（解決済み
    /// [`ResolvedBalloonText`](super::ResolvedBalloonText) の同値判定）が背景の側で
    /// 揺れなくなる——背景が変わらない限り再追従は作り直しを起こさない。
    pub(super) fn background_of(&self, actor: &ActorKey) -> (u8, u8, u8) {
        self.balloon_background
            .get(actor)
            .copied()
            .unwrap_or(DEFAULT_BALLOON_BACKGROUND)
    }
}
