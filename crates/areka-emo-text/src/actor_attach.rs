//! actor の子: 登録と再追従（装着先の解決・大きさの再追従・粗いバルーン定義の警告・
//! 潰れた描画範囲の状態の変わり目の記録）。

use areka_emo_present::TextSlotView;
use areka_parsers::balloon::BalloonModel;
use dola::cue::ActorKey;
use tracing::{debug, info, trace, warn};

use crate::choice::{MarkerFallback, marker_fallbacks};
use crate::place::PlaceKey;
use crate::region::{TextRegion, inline_axis_name};
#[cfg(doc)]
use crate::state::TextLayerState;
use crate::wrap::{TypesettingDecl, note_typesetting_declarations};
use crate::writing::{DirectionDecl, note_direction_declarations};

use super::decoration;
#[cfg(doc)]
use super::present_frame;
use super::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding};

/// 解き直しの入力（[`ResolvedBalloonText::resolve_with_background`] の引数と同じ 3 つ）。
/// 普通のバルーンの場所ごとに `TextLayerRuntime` が覚え、再追従は入力も結線も前と同じなら解き直さない。
///
/// 解き直しの引数を足したら、この欄も足す。3 つのほかを読むようになると、省いたときの答えが
/// 解き直したときの答えと食い違う。
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ResolveInputs {
    model: BalloonModel,
    image_size: (u32, u32),
    background: (u8, u8, u8),
}

impl ResolveInputs {
    /// 覚えた入力が、いま解き直すなら渡す入力と同じか（毎フレームの比べ・写しを作らない）。
    fn is(&self, model: &BalloonModel, image_size: (u32, u32), background: (u8, u8, u8)) -> bool {
        self.image_size == image_size && self.background == background && self.model == *model
    }

    /// 覚えた入力の印の縮退の値（飾りの警告の「前の値」）。
    fn marker_fallbacks(&self) -> Vec<MarkerFallback> {
        marker_fallbacks(&self.model)
    }

    /// 覚えた入力の宣言の生の値（書字方向と行の組み方の記録の「前の宣言」）。
    fn declarations(&self) -> Declarations {
        (
            DirectionDecl::of(&self.model),
            TypesettingDecl::of(&self.model),
        )
    }
}

/// 生の値で前と比べる宣言の組（書字方向・行の組み方）。
type Declarations = (DirectionDecl, TypesettingDecl);

/// 粗いバルーン定義（折返し基準が描画範囲の遠辺の外）を「装着ごとに 1 件」だけ知らせる。
///
/// 解決する側（[`TextRegion::resolve`]）でなくここで書くのは、解決が毎フレーム走った時期があるため。
/// 再追従シーム（[`TextLayerRuntime::refresh_actor_binding`]）が churn ガードの判定キーを得るのに解き直し、
/// 実機の一周走行で生ログ 30,837 行のうち 27,908 行がこの警告になって件数が意味を失った。
/// 今の再追従は入力が前と同じなら解き直さないので、解決が走るのは装着と入力の変わり目だけ。
/// 「読み込み（装着）1 回につき 1 件」という意味を持つのは actor の登録口なので、記録は本関数が担う。
///
/// 文言と 4 つの欄（`balloon`・`axis`・`wrap_threshold`・`inline_limit`）は実機走行の判定が読むので
/// 1 文字も変えない（この語を grep する）。`balloon` の欄は場所の名前で、呼び手が渡す
/// （普通のバルーンは結線が入れた名前か `スコープ{番号}のバルーン`、箱は `balloon.*`ブレスの名前）。
///
/// `previous` は当該 actor の前回の解決済み領域（未登録＝装着なら `None`）。値が新しく決まったとき
/// （初回、または前回と異なる領域）だけ 1 件書く:
///
/// - 装着（`register_actor_binding`）は必ず初回ゆえ 1 件、
/// - 値の同じ再追従は churn ガードで [`TextLayerRuntime::register_actor`] に達せず 0 件、
/// - binding だけが変わって領域が同値の再追従は、登録口に達しても 0 件、
/// - 領域の値が変わる再追従は 1 件（新しい値で）。
///
/// 箱の登録（`actor_box.rs` の `register_box`）は前の配置の入力を持たないので `None` を渡し、
/// 箱の名前ごとに 1 度だけ呼ぶ。檻は `actor_region_warn_tests.rs`。
pub(super) fn warn_coarse_wrap_threshold(
    balloon: &str,
    resolved: &ResolvedBalloonText,
    previous: Option<TextRegion>,
) {
    let region = resolved.region;
    if region.wrap_threshold() <= region.inline_limit() || previous == Some(region) {
        return;
    }
    warn!(
        balloon,
        axis = inline_axis_name(resolved.mode),
        wrap_threshold = region.wrap_threshold(),
        inline_limit = region.inline_limit(),
        "折返し基準が描画範囲の外に解決された——実効の折返し位置は描画範囲の辺になる（バルーン定義側の粗さ）"
    );
}

impl TextLayerRuntime {
    /// 描画範囲の潰れを場所の記憶と突き合わせ、状態の変わり目に 1 回だけ記録する。
    /// 呼び手は登録口——普通のバルーンの
    /// [`register_actor`](Self::register_actor)（装着・再追従が合流する）と箱の `register_box`。
    ///
    /// - 潰れに入った（記憶に無く、いま潰れている）: `warn!` 1 回。どのバルーンのどの値かが
    ///   読めるよう、場所の名前と validrect の 4 辺と画像の大きさを載せる。
    /// - 戻った（記憶に在り、いま幅・高さとも正）: `info!` 1 回（幅と高さ）。
    /// - それ以外（潰れたまま・正のまま）: 記録しない。
    ///
    /// 記憶（`collapsed_regions`）は登録を外しても箱の束を差し替えても消さないので、隠す・出す・
    /// 付け直しは「潰れたまま」に当たり記録が増えない。名前の欄は粗い定義の警告と同じ。
    pub(super) fn note_region_collapse(
        &mut self,
        place: &PlaceKey,
        label: &str,
        resolved: &ResolvedBalloonText,
    ) {
        let region = resolved.region;
        if region.is_collapsed() {
            if self.collapsed_regions.insert(place.clone()) {
                warn!(
                    balloon = label,
                    left = region.left(),
                    top = region.top(),
                    right = region.right(),
                    bottom = region.bottom(),
                    image_size = ?region.image_size(),
                    "文字の描画範囲が潰れている（幅か高さが 0 以下）——このバルーンの文字は描かない"
                );
            }
        } else if self.collapsed_regions.remove(place) {
            info!(
                balloon = label,
                width = region.right() - region.left(),
                height = region.bottom() - region.top(),
                "文字の描画範囲が戻った——次のフレームから文字を描く"
            );
        }
    }

    /// actor と装着先（予約スロット）＋layout 入力の対応を登録する（結線側の口。
    /// `ActorKey → TargetId` の対応は結線側が所有し、`TextSlotView` の読み値から
    /// [`TextSlotBinding::new`]／[`ResolvedBalloonText::resolve`] で組んで渡す）。
    ///
    /// 未解決のまま蓄積していた actor は次の [`present_frame`] で再試行され装着される。
    ///
    /// 粗いバルーン定義の警告（`warn_coarse_wrap_threshold`）・範囲外ゆえ無視した `origin` 宣言の警告・
    /// 描画範囲の潰れの記録（`note_region_collapse`）は、「読み込み（装着）1 回につき 1 件」という意味を
    /// 持つ層であるここが書く。`origin` の警告の本体だけは `actor_decoration.rs` に置く。
    ///
    /// 書字方向と行の組み方の宣言の警告、書字方向の矛盾併記の記録は書かない。本口は解決済みの値を受け取る試験の口なので、
    /// 記録は解決させた側（装着・再追従が通る `remember_inputs`、箱の表の受け取り）が持つ。
    pub fn register_actor(
        &mut self,
        actor: ActorKey,
        binding: TextSlotBinding,
        resolved: ResolvedBalloonText,
    ) {
        debug!(actor = %actor, slot = ?binding.slot, "actor の装着先（予約スロット）を登録した");
        // 前回の解決済み領域（未登録＝装着なら None＝「値が新しく決まった」側）と突き合わせる。
        let place = PlaceKey::balloon(&actor);
        // 呼び手が入力を知らない直の道なので、記憶を消して不変条件を保つ（入力を知っている
        // 装着と再追従は、この後に記憶を入れ直す）。
        self.resolve_inputs.remove(&place);
        let previous = self.layout_input.get(&place).map(|it| it.region);
        let label = self.balloon_label_of(&actor);
        warn_coarse_wrap_threshold(&label, &resolved, previous);
        decoration::warn_ignored_origin(&label, &resolved, previous);
        decoration::warn_clipped_near_edges(&label, &resolved, previous);
        self.note_region_collapse(&place, &label, &resolved);
        // 2 層（既定・無効表示。選択肢の文字の色とアンカーの色を含む）を純粋状態へ差し込む唯一の点。
        // 装着も再追従もここへ合流するので、`\f[default]`／`\f[disable]` の戻し先は
        // 常に「今装着されているバルーン定義」で解決した値になる。
        self.state
            .set_look_layers(&actor, resolved.font.looks.clone());
        // 既定の見た目が変わった＝空回しの出発点が変わったので、区間の全文を求め直す。
        self.rehearse_again();
        self.expected.remove(&actor);
        self.routing.insert(place.clone(), binding);
        self.layout_input.insert(place, resolved);
    }

    /// 統合配線の一点口: `TextSlotView`（`ActorKey → TargetId` 対応の解決結果・対応の所有は結線側）と
    /// 2 層マージ済み balloon model から、binding（[`TextSlotBinding::from_view`]）と layout 入力
    /// （[`ResolvedBalloonText::resolve`]・入力は必ず binding の `image_size`＝image px）を導出して
    /// [`register_actor`](Self::register_actor) へ登録する。物理 px を領域解決へ渡す誤配線をこの口で防ぐ。
    ///
    /// `text_slot_view` は初回 `ShowSurface` 前は `None` を返すため、呼び手は表示確立後に
    /// 本口で登録する（未登録の間に届いた cue は蓄積され、登録後の次フレームで装着・描画される）。
    pub fn register_actor_view(
        &mut self,
        actor: ActorKey,
        view: &TextSlotView,
        model: &BalloonModel,
    ) {
        self.register_actor_binding(actor, TextSlotBinding::from_view(view), model);
    }

    /// binding 直渡しの装着側。view からの読み取りは [`TextSlotBinding::from_view`] で完結し、以降の導出
    /// （`binding.image_size` を入力とする `resolve_stamped` と、`register_actor` へ登録する
    /// `finish_registration`）は装着でも再追従でも同一（第 2 の構築流儀を作らない）。
    ///
    /// 再追従側（[`refresh_actor_binding`](Self::refresh_actor_binding)）は判定キーに解決済み領域を含むので
    /// `resolve_stamped` を判定前に 1 回だけ自分で呼び、その値のまま `finish_registration` へ合流する。
    pub(super) fn register_actor_binding(
        &mut self,
        actor: ActorKey,
        binding: TextSlotBinding,
        model: &BalloonModel,
    ) {
        let background = self.background_of(&actor);
        let resolved = self.resolve_stamped(&actor, model, binding.image_size, background);
        // 装着（切り替えを含む）は前の宣言を渡さない＝必ず 1 回目として記録する。
        self.finish_registration(&actor, binding, model, background, resolved, None);
    }

    /// 登録の後半（装着と再追従の作り直しで同じ）: 前の飾りの縮退を取り → 登録し → 入力を覚える。
    fn finish_registration(
        &mut self,
        actor: &ActorKey,
        binding: TextSlotBinding,
        model: &BalloonModel,
        background: (u8, u8, u8),
        resolved: ResolvedBalloonText,
        previous_declarations: Option<Declarations>,
    ) {
        let place = PlaceKey::balloon(actor);
        // 飾りの警告の前の値は、記憶を消す直の登録口より前に取り出す。
        let previous = self.marker_fallbacks_at(&place);
        self.register_actor(actor.clone(), binding, resolved);
        self.remember_inputs(
            actor,
            place,
            model,
            binding.image_size,
            background,
            previous,
            previous_declarations,
        );
    }

    /// 場所の記憶の入力から取り出した飾りの縮退の値（記憶が無ければ `None`）。
    fn marker_fallbacks_at(&self, place: &PlaceKey) -> Option<Vec<MarkerFallback>> {
        self.resolve_inputs
            .get(place)
            .map(ResolveInputs::marker_fallbacks)
    }

    /// 場所の記憶の入力から取り出した宣言の生の値（記憶が無ければ `None`）。
    fn declarations_at(&self, place: &PlaceKey) -> Option<Declarations> {
        self.resolve_inputs
            .get(place)
            .map(ResolveInputs::declarations)
    }

    /// 解き直しの入力を場所の記憶へ入れ直す。装着・再追従の作り直しは `register_actor` の後、
    /// 再追従の中の段は解いた値が `layout_input` に等しいと確かめた後に呼ぶ（不変条件を保つ）。
    ///
    /// 印の縮退の値は `previous`（入れ直す前の記憶の値・呼び手が `register_actor` の前に
    /// 取り出す）と比べて警告し（`warn_marker_fallback`）、書字方向と行の組み方の宣言も
    /// `previous_declarations` と生の値で比べて記録する（`note_direction_declarations`・
    /// `note_typesetting_declarations`）。
    #[expect(
        clippy::too_many_arguments,
        reason = "前の値 2 つは記憶を消す直の登録口より前に呼び手が取り出す"
    )]
    fn remember_inputs(
        &mut self,
        actor: &ActorKey,
        place: PlaceKey,
        model: &BalloonModel,
        image_size: (u32, u32),
        background: (u8, u8, u8),
        previous: Option<Vec<MarkerFallback>>,
        previous_declarations: Option<Declarations>,
    ) {
        decoration::warn_marker_fallback(
            &self.balloon_label_of(actor),
            &marker_fallbacks(model),
            previous.as_deref(),
        );
        note_direction_declarations(model, previous_declarations.as_ref().map(|it| &it.0));
        note_typesetting_declarations(model, previous_declarations.as_ref().map(|it| &it.1));
        let inputs = ResolveInputs {
            model: model.clone(),
            image_size,
            background,
        };
        self.resolve_inputs.insert(place, inputs);
    }

    /// balloon target の再追従シーム（適用 k・面実寸・文字描画領域の変化に追従する）。
    ///
    /// 窓 DPI 変化で emo-present の適用 k が変わったとき、あるいは同じ k のままバルーン面の実寸や
    /// 当該 scope の `validrect` が変わったとき、結線側（`areka` の `runtime::frame` の DPI フェーズ）が
    /// 新しい [`TextSlotView`] を携えて呼ぶ。view から binding を再構築し（[`register_actor_view`](Self::register_actor_view)
    /// と同一の導出）、当該 actor の `ActorRender`（供給面・描画実行部・実測 metrics）を破棄する。
    /// 次の [`present_frame`] の初回解決分岐が新 k の物理寸（`ceil(validrect 寸 × k)`／`validrect 原点 × k`）で
    /// 再生成し、旧寸供給面は再利用しない。
    ///
    /// # リビール状態は保存される（`Clear`/`ClearAll` と別物）
    ///
    /// 破棄するのは描画資源だけで、純粋状態（[`TextLayerState`]——typewriter 進行・確定行）には触れない
    /// （[`register_actor`](Self::register_actor) は `routing`＋`layout_input` しか上書きしない）。
    /// 確定行 TextLayout キャッシュは `ActorRender` に宿るため、次フレームは保存済み状態から全再描画される。
    ///
    /// # 戻り値（churn ガード）
    ///
    /// 再追従を行ったとき `true`、行わなかったとき `false`。判定キー（binding 全体と、`model`×`image_size`
    /// から解き直した [`ResolvedBalloonText`]）がすべて同値なら no-op で `false`: 毎フレームの再結線・
    /// 再生成を禁じる。k が同値でも面実寸や文字描画領域が違えば再構築する。未登録 actor も `false`
    /// （装着は `register_actor_view` の領分で、本口は第 2 の装着経路にならない）。
    ///
    /// 判定は 3 段:
    ///
    /// - **上の段**: binding も解き直しの入力（[`ResolveInputs`]）も記憶と同じ → 解き直さずに
    ///   `false`。解き直しの中の記録（領域の `debug!`・作者向けの警告）は出ない。
    /// - **中の段**: 入力は変わったが、解き直した値が binding ともども今と同じ → 記憶だけを
    ///   新しい入力へ替えて `false`（次のフレームから上の段で止まる）。
    /// - **下の段**: 値が違う → 今の作り直し（`register_actor` の後に記憶を入れ直す）。
    ///
    /// 上の段の答えが解き直した場合と同じなのは、不変条件「場所の記憶が在れば、その入力から
    /// 解いた値が `layout_input` に等しい」による（直の登録口 `register_actor` が記憶を消し、
    /// 装着と再追従が入れ直す）。記憶の無い場所は今と同じく解き直して比べる。
    pub fn refresh_actor_scale(
        &mut self,
        actor: &ActorKey,
        view: &TextSlotView,
        model: &BalloonModel,
    ) -> bool {
        self.refresh_actor_binding(actor, TextSlotBinding::from_view(view), model)
    }

    /// [`refresh_actor_scale`](Self::refresh_actor_scale) の内側（binding 直渡し・判断分岐の本体）。
    /// `TextSlotView` は emo-present の私有フィールド型で in-crate の檻から構築できないため、
    /// 判断分岐をこの層で檻に入れられるよう分けてある。
    pub(super) fn refresh_actor_binding(
        &mut self,
        actor: &ActorKey,
        binding: TextSlotBinding,
        model: &BalloonModel,
    ) -> bool {
        let place = PlaceKey::balloon(actor);
        let Some(&current) = self.routing.get(&place) else {
            // 未装着 actor——再構築すべき binding が無い。失敗ではなく「対象なし」の静穏 skip。
            debug!(
                actor = %actor,
                k = binding.scale,
                "文字層の再追従: 未登録 actor のため何もしない（装着は register_actor_view の領分）"
            );
            return false;
        };
        let (k_old, k_new) = (current.scale, binding.scale);
        let background = self.background_of(actor);
        // 上の段: 入力も結線も前と同じ——解き直さない（不変条件により答えは解き直した場合と同じ）。
        if current == binding
            && self
                .resolve_inputs
                .get(&place)
                .is_some_and(|it| it.is(model, binding.image_size, background))
            // 印の見た目は解き直しの入力でなく解いた後に押す値なので、今の値と直に比べる。
            && self
                .layout_input
                .get(&place)
                .is_some_and(|it| it.font.inline_marker == self.inline_marker_of(actor))
        {
            return trace_unchanged(actor, k_new);
        }
        // 判定キー＝binding 全体と、その image 原寸で model から解き直した文字描画領域の連言。
        // k の同値のみで省略すると、同 k のまま面実寸や scope 別 `validrect` が変わったときに
        // 旧寸の文字層が残る。k は双方とも ScaleContract 正規化済みの同一表現なので、
        // `PartialEq` の厳密一致でよい。再解決は純関数なので判定前に 1 回だけ行い、
        // 再構築側でもその値を使う。
        let resolved = self.resolve_stamped(actor, model, binding.image_size, background);
        if current == binding && self.layout_input.get(&place) == Some(&resolved) {
            // 中の段: 解いた値が今と同じ——記憶だけを新しい入力へ替える（不変条件は保たれる）。
            let previous = self.marker_fallbacks_at(&place);
            let previous_declarations = self.declarations_at(&place);
            self.remember_inputs(
                actor,
                place,
                model,
                binding.image_size,
                background,
                previous,
                previous_declarations,
            );
            return trace_unchanged(actor, k_new);
        }

        // 装着と同一の導出（`resolve_stamped` → `finish_registration`）で再構築する。
        // 純粋状態には触れない＝リビール進行・確定行は保存される。
        let collapsed = resolved.region.is_collapsed();
        // 前の宣言は、記憶を消す直の登録口（`finish_registration` の中）より前に取り出す。
        let previous_declarations = self.declarations_at(&place);
        self.finish_registration(
            actor,
            binding,
            model,
            background,
            resolved,
            previous_declarations,
        );
        // 描画資源だけを破棄する。次 present_frame の初回解決分岐が新しい k・面実寸で再生成する。
        // 新しい領域が潰れているときは捨てずに残す: World を持つ提示が同じフレームの下流で
        // 差し込み口から外す（ここで捨てると前の字の絵が差し込み口に残る）。
        if collapsed {
            info!(
                actor = %actor,
                k_old,
                k_new,
                image_size = ?binding.image_size,
                surface_size = ?binding.surface_size,
                "文字層の再追従: binding と文字描画領域を再構築した——描画範囲が潰れているので描画資源は残し、同じフレームの提示が外す（戻るまで再生成しない・リビール状態は保存）"
            );
            return true;
        }
        // 差し込み口の絵と窓の子は World を持つ次の提示の頭で外す（ここで落とすだけだと前の字が残る）。
        if let Some(render) = self.surfaces.remove(&place) {
            self.retired_renders.push(render);
        }
        info!(
            actor = %actor,
            k_old,
            k_new,
            image_size = ?binding.image_size,
            surface_size = ?binding.surface_size,
            "文字層の再追従: binding と文字描画領域を再構築し描画資源を破棄した（次フレームで新しい物理寸へ再生成・リビール状態は保存）"
        );
        true
    }
}

/// 再追従の上の段と中の段の記録（作り直さない・常に `false` を返す）。
fn trace_unchanged(actor: &ActorKey, k: f32) -> bool {
    trace!(
        actor = %actor,
        k,
        "文字層の再追従: 適用 k・面実寸・文字描画領域がいずれも同値のため再結線・再生成を行わない（churn ガード・R4.5）"
    );
    false
}
