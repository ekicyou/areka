//! # areka-emo-text — emo ⑥ render engine テキスト層
//!
//! sakura が発火する Balloon 向け `TalkCue`（Text/NewLine/Clear）を受け、emo-present が
//! 予約したバルーン上のスロットに文字を実際に描く層である。
//!
//! ## 層規律（一方向・レビューエラー基準）
//!
//! crate 内は次の一方向に層を分ける。逆流はレビューエラーとして扱う。
//!
//! 1. **純粋層**（[`state`]／[`place`]／[`writing`]／[`region`]／[`cursor_tag`]／[`layout`]／[`canvas`]／
//!    [`viewbox`]／[`look`]／[`color`]／[`scroll_marker`]／[`segment`]／[`wrap`]／[`choice`]／
//!    [`balloon_overrides`]／[`anchor_look`]／[`inline_marker`]／[`typeset_plan`]／`kinsoku`／`lookahead`／`underline`）——
//!    `windows` 系 crate 非依存の決定論檻。純粋層モジュールに `windows` の import が
//!    現れたらレビューエラー（本 crate のテストでも構造検証する）。
//! 2. **COM 層**（[`draw`]／[`surface`]／[`viewbox_draw`]）——DirectWrite/D2D/WUC を
//!    触る唯一の場所。UI スレッド専有。
//! 3. **結線層**（[`sink`]／[`actor`]）——sakura からの cue 受信と UI 配送・フレーム提示。
//!
//! 上の 3 つは親ファイルの名前であって、走査面ではない。親は `#[path]` で子モジュールを
//! 抱え（`layout` は `layout_line_ops`／`layout_styled`／`layout_scan` など）、子は親と同じ層に
//! 属する（`marker_surface` は印の面を作るので `windows` も触る）。層規律を実際に見張る走査面は
//! `PURE_SOURCES` と `SOURCES_OUTSIDE_THE_PURE_SCAN` の 2 つの一覧（`mod tests` 内）で、
//! その和が `src/*.rs` の実ファイル集合と一致することを
//! `every_source_file_is_either_scanned_or_explicitly_excluded` が突き合わせる。
//! `PURE_SOURCES` には結線層のうち `windows` を触らないファイルも載る。
//! 走査が禁じるのは `windows` 系 crate・crate の束縛（字 `bindings::`・`bindings_`）と `wintf::com`
//! （`use wintf::{com::…}` のまとめた形も字 `com::` で拾う）で、`wintf::ecs` の資源を取り込むのは許す。
//!
//! ## 依存方向（強制）
//!
//! `areka-parsers / areka-sakura / areka-actor → areka-emo-text ← wintf`、
//! `areka-emo-atlas → areka-emo-compose → areka-emo-present → areka-emo-text`。
//! 逆方向 import（emo-present → emo-text 等）は実装・レビューでエラーとして扱う。
//! 文字の単位（グリフ）は書記素クラスタで、切り方は `areka_sakura::cluster` だけを通す
//! （sakura の再生時間が数える文字と同じ切り方・本 crate に別の切り方を置かない）。
//!
//! ## 失敗経路のログ規律（log-first）
//!
//! 失敗は `tracing::error!`（真因文脈付き）＋ [`TextLayerError`] の `Err` 戻り値で扱う。
//! panic は用いない。縮退可能な失敗は `warn!`＋縮退継続。

pub mod actor;
pub mod anchor_look;
pub mod balloon_overrides;
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    clippy::type_complexity
)]
mod bindings;
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    clippy::type_complexity
)]
#[allow(
    dead_code,
    reason = "windows-bindgen は多重定義のメソッドを名で絞れず両方を出す"
)]
mod bindings_font_face4;
pub mod canvas;
pub mod choice;
pub mod color;
pub mod cursor_tag;
pub mod draw;
pub mod inline_marker;
mod kinsoku;
pub mod layout;
pub mod look;
mod lookahead;
pub mod place;
pub mod region;
pub mod reveal_fade;
pub mod reveal_motion;
pub(crate) mod scroll_fade;
pub mod scroll_marker;
pub mod segment;
pub mod sink;
pub mod state;
pub mod surface;
mod talk_owner;
pub mod typeset_plan;
mod underline;
pub mod viewbox;
pub mod viewbox_draw;
pub mod wrap;
pub mod writing;

/// 本 crate の共通エラー型（失敗のログ規律はモジュール doc を参照）。
#[derive(Debug, thiserror::Error)]
pub enum TextLayerError {
    /// D2D/DXGI/DWrite などデバイス呼び出しの失敗
    /// （`error!`＋`Err`・当該フレームの提示を skip し次フレーム再試行）。
    #[error("device call failed: {context} (hresult={hresult:#x})")]
    Device {
        /// 失敗した COM 呼び出しの HRESULT。
        hresult: i32,
        /// 失敗箇所の文脈（呼び出し名など）。
        context: &'static str,
    },
    /// テキストスロット未接続——actor の binding 未解決
    /// （`debug!`・状態は蓄積継続・次フレーム再試行）。
    #[error("text slot not attached: {actor}")]
    SlotNotAttached {
        /// binding 未解決の actor（`ActorKey` の表示形）。
        actor: String,
    },
}

/// budouy の実 API の形を固定する検査。
///
/// - ローダ `budouy::model::load_default_japanese_parser()` は infallible で、
///   `vendored-models` 同梱データのロードのみ（ネットワーク／ファイル I/O なし）。
/// - `Parser::parse(&self, &str)` は所有 `String` のチャンク列を返す（docs.rs 表示の
///   `Vec<&str>` は誤り）。glyph-index への写像はこのチャンクのバイト長で
///   `segment::assign_items_to_chunks` が行う。
/// - `budouy::Parser` は `Sync + Send` なので `static PARSER: OnceLock<budouy::Parser>` で
///   キャッシュできる。
#[cfg(test)]
mod budouy_spike {
    /// コンパイル時 trait 証明: `Sync` なら `OnceLock<budouy::Parser>` static が組める。
    fn assert_sync<T: Sync>() {}
    /// コンパイル時 trait 証明: `Send`（アクター跨ぎ）。
    fn assert_send<T: Send>() {}

    /// budouy Parser は Sync + Send（`OnceLock` キャッシュの前提）。
    #[test]
    fn parser_is_sync_and_send() {
        assert_sync::<budouy::Parser>();
        assert_send::<budouy::Parser>();
    }

    /// vendored-models の既定日本語 parser が I/O なしでロードでき、
    /// 代表和文を無損失に 2 つ以上の塊へ分かち書きする（オフライン）。
    #[test]
    fn default_japanese_parser_segments_losslessly() {
        let parser = budouy::model::load_default_japanese_parser();

        let sentence = "今日はいい天気ですね";

        let first: Vec<String> = parser.parse(sentence);

        // 無損失: チャンクの連結は原文字列と一致（segment.rs の写像の前提）。
        let joined: String = first.concat();
        assert_eq!(joined, sentence, "チャンク連結が原文と不一致（損失あり）");

        // 代表文が実際に 2 つ以上の塊へ分かれる。
        assert!(
            first.len() >= 2,
            "代表和文が単一塊に潰れている（分かち書きが機能していない）: {first:?}"
        );

        // 各チャンクは非空（空塊を生まない前提）。
        assert!(
            first.iter().all(|c| !c.is_empty()),
            "空チャンクが含まれる: {first:?}"
        );
    }
}

#[cfg(test)]
#[global_allocator]
static ALLOC: alloc_count_kit::CountingAlloc = alloc_count_kit::CountingAlloc::new();

#[cfg(test)]
mod tests {
    use super::TextLayerError;

    /// コンパイル時 trait 検証: 共通エラー型は std::error::Error＋Send＋Sync。
    fn assert_error_traits<E: std::error::Error + Send + Sync + 'static>() {}

    #[test]
    fn text_layer_error_is_std_error_send_sync() {
        assert_error_traits::<TextLayerError>();
    }

    #[test]
    fn device_error_displays_context_and_hresult() {
        let err = TextLayerError::Device {
            hresult: 0x8007000Eu32 as i32, // E_OUTOFMEMORY
            context: "CreateSwapChainForComposition",
        };
        assert_eq!(
            err.to_string(),
            "device call failed: CreateSwapChainForComposition (hresult=0x8007000e)"
        );
    }

    #[test]
    fn slot_not_attached_error_displays_actor() {
        let err = TextLayerError::SlotNotAttached {
            actor: "0".to_string(),
        };
        assert_eq!(err.to_string(), "text slot not attached: 0");
    }

    /// 純粋層モジュールの走査面。[`pure_layer_modules_have_no_windows_imports`] と
    /// [`every_source_file_is_either_scanned_or_explicitly_excluded`] が共有する。
    const PURE_SOURCES: &[(&str, &str)] = &[
        ("reveal_fade.rs", include_str!("reveal_fade.rs")),
        ("reveal_motion.rs", include_str!("reveal_motion.rs")),
        (
            "reveal_motion_tests.rs",
            include_str!("reveal_motion_tests.rs"),
        ),
        ("actor_margin.rs", include_str!("actor_margin.rs")),
        (
            "actor_margin_tests.rs",
            include_str!("actor_margin_tests.rs"),
        ),
        (
            "actor_reveal_motion_tests.rs",
            include_str!("actor_reveal_motion_tests.rs"),
        ),
        ("reveal_fade_tests.rs", include_str!("reveal_fade_tests.rs")),
        ("state_reveal_fade.rs", include_str!("state_reveal_fade.rs")),
        (
            "state_reveal_fade_tests.rs",
            include_str!("state_reveal_fade_tests.rs"),
        ),
        ("actor_fade.rs", include_str!("actor_fade.rs")),
        ("actor_fade_tests.rs", include_str!("actor_fade_tests.rs")),
        ("viewbox_fade.rs", include_str!("viewbox_fade.rs")),
        (
            "viewbox_fade_tests.rs",
            include_str!("viewbox_fade_tests.rs"),
        ),
        ("actor_append.rs", include_str!("actor_append.rs")),
        ("actor_attach.rs", include_str!("actor_attach.rs")),
        ("actor_choice_wait.rs", include_str!("actor_choice_wait.rs")),
        (
            "actor_choice_wait_tests.rs",
            include_str!("actor_choice_wait_tests.rs"),
        ),
        ("actor_forget.rs", include_str!("actor_forget.rs")),
        ("actor_present.rs", include_str!("actor_present.rs")),
        ("actor_arrange.rs", include_str!("actor_arrange.rs")),
        ("actor_held.rs", include_str!("actor_held.rs")),
        ("actor_held_tests.rs", include_str!("actor_held_tests.rs")),
        (
            "actor_parallel_tests.rs",
            include_str!("actor_parallel_tests.rs"),
        ),
        (
            "actor_parallel_split_tests.rs",
            include_str!("actor_parallel_split_tests.rs"),
        ),
        (
            "actor_parallel_split_anchor_tests.rs",
            include_str!("actor_parallel_split_anchor_tests.rs"),
        ),
        (
            "sink_parallel_tests.rs",
            include_str!("sink_parallel_tests.rs"),
        ),
        (
            "actor_frame_memo_tests.rs",
            include_str!("actor_frame_memo_tests.rs"),
        ),
        (
            "actor_frame_gate_tests.rs",
            include_str!("actor_frame_gate_tests.rs"),
        ),
        ("actor_frame_whole.rs", include_str!("actor_frame_whole.rs")),
        (
            "actor_present_alloc_tests.rs",
            include_str!("actor_present_alloc_tests.rs"),
        ),
        (
            "actor_surface_limit_tests.rs",
            include_str!("actor_surface_limit_tests.rs"),
        ),
        ("balloon_overrides.rs", include_str!("balloon_overrides.rs")),
        (
            "balloon_overrides_tests.rs",
            include_str!("balloon_overrides_tests.rs"),
        ),
        ("anchor_look.rs", include_str!("anchor_look.rs")),
        ("anchor_look_tests.rs", include_str!("anchor_look_tests.rs")),
        (
            "anchor_look_paint_tests.rs",
            include_str!("anchor_look_paint_tests.rs"),
        ),
        ("choice.rs", include_str!("choice.rs")),
        ("cursor_tag.rs", include_str!("cursor_tag.rs")),
        (
            "cursor_tag_resolve_tests.rs",
            include_str!("cursor_tag_resolve_tests.rs"),
        ),
        (
            "cursor_tag_test_support.rs",
            include_str!("cursor_tag_test_support.rs"),
        ),
        ("cursor_tag_tests.rs", include_str!("cursor_tag_tests.rs")),
        ("place.rs", include_str!("place.rs")),
        ("state.rs", include_str!("state.rs")),
        (
            "state_cursor_coord_parse_tests.rs",
            include_str!("state_cursor_coord_parse_tests.rs"),
        ),
        ("writing.rs", include_str!("writing.rs")),
        (
            "writing_decision_tests.rs",
            include_str!("writing_decision_tests.rs"),
        ),
        ("region.rs", include_str!("region.rs")),
        ("region_tests.rs", include_str!("region_tests.rs")),
        (
            "region_vertical_canon_tests.rs",
            include_str!("region_vertical_canon_tests.rs"),
        ),
        (
            "region_inline_limit_tests.rs",
            include_str!("region_inline_limit_tests.rs"),
        ),
        ("segment.rs", include_str!("segment.rs")),
        (
            "segment_grow_tests.rs",
            include_str!("segment_grow_tests.rs"),
        ),
        (
            "segment_seam_tests.rs",
            include_str!("segment_seam_tests.rs"),
        ),
        ("layout.rs", include_str!("layout.rs")),
        (
            "layout_cluster_tests.rs",
            include_str!("layout_cluster_tests.rs"),
        ),
        (
            "layout_cursor_center_origin_tests.rs",
            include_str!("layout_cursor_center_origin_tests.rs"),
        ),
        (
            "layout_cursor_order_tests.rs",
            include_str!("layout_cursor_order_tests.rs"),
        ),
        (
            "layout_cursor_overflow_tests.rs",
            include_str!("layout_cursor_overflow_tests.rs"),
        ),
        (
            "layout_cursor_tests.rs",
            include_str!("layout_cursor_tests.rs"),
        ),
        (
            "layout_cursor_vertical_canon_tests.rs",
            include_str!("layout_cursor_vertical_canon_tests.rs"),
        ),
        (
            "layout_cursor_vertical_tests.rs",
            include_str!("layout_cursor_vertical_tests.rs"),
        ),
        (
            "layout_cursor_wiring_tests.rs",
            include_str!("layout_cursor_wiring_tests.rs"),
        ),
        (
            "layout_hard_limit_tests.rs",
            include_str!("layout_hard_limit_tests.rs"),
        ),
        ("canvas.rs", include_str!("canvas.rs")),
        ("viewbox.rs", include_str!("viewbox.rs")),
        ("viewbox_diff.rs", include_str!("viewbox_diff.rs")),
        ("wrap.rs", include_str!("wrap.rs")),
        ("kinsoku.rs", include_str!("kinsoku.rs")),
        ("kinsoku_tests.rs", include_str!("kinsoku_tests.rs")),
        ("typeset_plan.rs", include_str!("typeset_plan.rs")),
        (
            "typeset_plan_tests.rs",
            include_str!("typeset_plan_tests.rs"),
        ),
        // 装飾・先渡し・行の組み立て・描画の計画の純粋モジュールとその兄弟テスト／支援
        // （`draw_metrics.rs`／`draw_line_store.rs` は COM 層なので載せない）。
        ("color.rs", include_str!("color.rs")),
        ("color_tests.rs", include_str!("color_tests.rs")),
        ("look.rs", include_str!("look.rs")),
        ("look_tests.rs", include_str!("look_tests.rs")),
        ("lookahead.rs", include_str!("lookahead.rs")),
        ("lookahead_tests.rs", include_str!("lookahead_tests.rs")),
        (
            "look_font_tag_tests.rs",
            include_str!("look_font_tag_tests.rs"),
        ),
        (
            "look_font_tag_value_tests.rs",
            include_str!("look_font_tag_value_tests.rs"),
        ),
        ("state_decoration.rs", include_str!("state_decoration.rs")),
        (
            "state_decoration_tests.rs",
            include_str!("state_decoration_tests.rs"),
        ),
        (
            "state_decoration_reset_tests.rs",
            include_str!("state_decoration_reset_tests.rs"),
        ),
        (
            "state_decoration_incremental_tests.rs",
            include_str!("state_decoration_incremental_tests.rs"),
        ),
        ("layout_line_ops.rs", include_str!("layout_line_ops.rs")),
        ("layout_scan.rs", include_str!("layout_scan.rs")),
        ("layout_scan_glyph.rs", include_str!("layout_scan_glyph.rs")),
        (
            "layout_scan_typeset.rs",
            include_str!("layout_scan_typeset.rs"),
        ),
        ("layout_styled.rs", include_str!("layout_styled.rs")),
        (
            "layout_styled_tests.rs",
            include_str!("layout_styled_tests.rs"),
        ),
        (
            "viewbox_axis_tests.rs",
            include_str!("viewbox_axis_tests.rs"),
        ),
        (
            "viewbox_line_range_tests.rs",
            include_str!("viewbox_line_range_tests.rs"),
        ),
        (
            "viewbox_plan_commit_tests.rs",
            include_str!("viewbox_plan_commit_tests.rs"),
        ),
        (
            "viewbox_test_support.rs",
            include_str!("viewbox_test_support.rs"),
        ),
        // 純粋層モジュールの兄弟テスト／支援で、`windows` を触らないもの。
        // いずれも `windows` 参照 0 件——除外一覧に置いておく理由が無い。
        ("layout_seam_tests.rs", include_str!("layout_seam_tests.rs")),
        (
            "layout_segmented_tests.rs",
            include_str!("layout_segmented_tests.rs"),
        ),
        (
            "layout_test_support.rs",
            include_str!("layout_test_support.rs"),
        ),
        (
            "layout_typeset_hang_tests.rs",
            include_str!("layout_typeset_hang_tests.rs"),
        ),
        (
            "layout_typeset_seam_tests.rs",
            include_str!("layout_typeset_seam_tests.rs"),
        ),
        (
            "layout_typeset_tests.rs",
            include_str!("layout_typeset_tests.rs"),
        ),
        (
            "layout_visible_window_tests.rs",
            include_str!("layout_visible_window_tests.rs"),
        ),
        ("layout_wrap_tests.rs", include_str!("layout_wrap_tests.rs")),
        ("choice_tests.rs", include_str!("choice_tests.rs")),
        (
            "choice_style_resolve_tests.rs",
            include_str!("choice_style_resolve_tests.rs"),
        ),
        (
            "choice_decorate_tests.rs",
            include_str!("choice_decorate_tests.rs"),
        ),
        (
            "choice_glyph_cells_tests.rs",
            include_str!("choice_glyph_cells_tests.rs"),
        ),
        (
            "choice_test_support.rs",
            include_str!("choice_test_support.rs"),
        ),
        (
            "state_cue_apply_tests.rs",
            include_str!("state_cue_apply_tests.rs"),
        ),
        (
            "state_reveal_tests.rs",
            include_str!("state_reveal_tests.rs"),
        ),
        (
            "state_cluster_tests.rs",
            include_str!("state_cluster_tests.rs"),
        ),
        (
            "state_clear_count_tests.rs",
            include_str!("state_clear_count_tests.rs"),
        ),
        ("state_route.rs", include_str!("state_route.rs")),
        ("state_route_tests.rs", include_str!("state_route_tests.rs")),
        ("state_place_tests.rs", include_str!("state_place_tests.rs")),
        (
            "state_decoration_carry_tests.rs",
            include_str!("state_decoration_carry_tests.rs"),
        ),
        (
            "state_test_support.rs",
            include_str!("state_test_support.rs"),
        ),
        // アンカーの範囲（記録とその檻）。
        ("state_anchor.rs", include_str!("state_anchor.rs")),
        (
            "state_anchor_tests.rs",
            include_str!("state_anchor_tests.rs"),
        ),
        // 流れの `\s` で、まだ現れていない字を移す所。
        ("state_reroute.rs", include_str!("state_reroute.rs")),
        // 追記の始まりの適用とその檻。
        ("state_append.rs", include_str!("state_append.rs")),
        (
            "state_append_tests.rs",
            include_str!("state_append_tests.rs"),
        ),
        // 印の目印の字を積む檻（純粋）。
        (
            "state_marker_tests.rs",
            include_str!("state_marker_tests.rs"),
        ),
        (
            "choice_anchor_tests.rs",
            include_str!("choice_anchor_tests.rs"),
        ),
        // 下線の幾何（純粋）。
        ("underline.rs", include_str!("underline.rs")),
        // 行の中の印の目印の字と形の計算（純粋）。
        ("inline_marker.rs", include_str!("inline_marker.rs")),
        (
            "inline_marker_tests.rs",
            include_str!("inline_marker_tests.rs"),
        ),
        ("underline_tests.rs", include_str!("underline_tests.rs")),
        // 手動の位置と送りの規則（純粋）。
        ("scroll_marker.rs", include_str!("scroll_marker.rs")),
        (
            "scroll_marker_tests.rs",
            include_str!("scroll_marker_tests.rs"),
        ),
        // 手動の送りの公開の口。
        ("actor_scroll.rs", include_str!("actor_scroll.rs")),
        ("talk_owner.rs", include_str!("talk_owner.rs")),
        (
            "actor_scroll_tests.rs",
            include_str!("actor_scroll_tests.rs"),
        ),
        ("scroll_fade.rs", include_str!("scroll_fade.rs")),
        ("scroll_fade_tests.rs", include_str!("scroll_fade_tests.rs")),
        ("actor_scroll_fade.rs", include_str!("actor_scroll_fade.rs")),
        (
            "actor_scroll_fade_tests.rs",
            include_str!("actor_scroll_fade_tests.rs"),
        ),
        (
            "actor_scroll_fade_wake_tests.rs",
            include_str!("actor_scroll_fade_wake_tests.rs"),
        ),
        (
            "actor_scroll_fade_manual_tests.rs",
            include_str!("actor_scroll_fade_manual_tests.rs"),
        ),
        (
            "viewbox_draw_scroll_fade.rs",
            include_str!("viewbox_draw_scroll_fade.rs"),
        ),
        (
            "viewbox_draw_scroll_fade_tests.rs",
            include_str!("viewbox_draw_scroll_fade_tests.rs"),
        ),
    ];
    /// 純粋層の走査面へ載せないファイルの明示（COM 層・結線層のモジュールとその兄弟テスト／支援）。
    /// 「純粋層でない」の宣言ではなく「この検査では走査しない」の明示で、
    /// [`every_source_file_is_either_scanned_or_explicitly_excluded`] が和を実ファイル集合と
    /// 突き合わせるので、新設ファイルはどちらかの一覧への編集が必ず要る。
    const SOURCES_OUTSIDE_THE_PURE_SCAN: &[&str] = &[
        "viewbox_draw_fade.rs",
        "viewbox_draw_fade_tests.rs",
        "viewbox_draw_pose.rs",
        "viewbox_draw_pose_tests.rs",
        "viewbox_draw_pose_place_tests.rs",
        "actor_reveal_motion_margin_tests.rs",
        "actor_reveal_motion_range_tests.rs",
        "viewbox_draw_glyphs_split_tests.rs",
        "actor.rs",
        "actor_anchor_marker_pixels_tests.rs",
        "actor_anchor_marker_tests.rs",
        "actor_append_hidden_tests.rs",
        "actor_append_tests.rs",
        "actor_box.rs",
        "actor_box_present_tests.rs",
        "actor_box_margin_tests.rs",
        "actor_box_sync_tests.rs",
        "actor_box_tree_tests.rs",
        "actor_box_tests.rs",
        "actor_choice_contract_tests.rs",
        "actor_choice_marker_tests.rs",
        "actor_choice_settle_tests.rs",
        "actor_clear_atomicity_tests.rs",
        "actor_decoration.rs",
        "actor_decoration_frame_tests.rs",
        "actor_decoration_tests.rs",
        "actor_forget_tests.rs",
        "actor_inline_marker_tests.rs",
        "actor_lookahead_shapes_tests.rs",
        "actor_lookahead_tests.rs",
        "actor_openings_tests.rs",
        "actor_region_collapse_present_tests.rs",
        "actor_region_collapse_tests.rs",
        "actor_region_warn_tests.rs",
        "actor_route_tests.rs",
        "actor_runtime_frame_tests.rs",
        "actor_scale_refresh_tests.rs",
        "actor_scroll_present_tests.rs",
        "actor_scroll_retain_tests.rs",
        "actor_test_support.rs",
        "actor_tests.rs",
        "actor_underline_present_tests.rs",
        "actor_writing_warn_tests.rs",
        "actor_typeset_warn_tests.rs",
        "actor_typeset_tests.rs",
        "actor_typeset_choice_tests.rs",
        "bindings.rs",
        "bindings_font_face4.rs",
        "draw.rs",
        "draw_catalog.rs",
        "draw_catalog_tests.rs",
        "draw_format_metrics_tests.rs",
        "draw_line_store.rs",
        "draw_line_store_tests.rs",
        "draw_probe_invariant_tests.rs",
        "draw_metrics.rs",
        "draw_metrics_styled_tests.rs",
        "draw_probe_cache.rs",
        "draw_test_support.rs",
        "marker_surface.rs",
        "marker_surface_tests.rs",
        "sink.rs",
        "sink_probe_tests.rs",
        "sink_talk_end_tests.rs",
        "surface.rs",
        "surface_hit_cells_tests.rs",
        "surface_tests.rs",
        "surface_window_child.rs",
        "surface_window_child_tests.rs",
        "viewbox_draw.rs",
        "viewbox_draw_choice_hover_tests.rs",
        "viewbox_draw_color_emoji_tests.rs",
        "viewbox_draw_decoration.rs",
        "viewbox_draw_decoration_face_tests.rs",
        "viewbox_draw_decoration_tests.rs",
        "viewbox_draw_frame_render_tests.rs",
        "viewbox_draw_incremental_tests.rs",
        "viewbox_draw_inline_marker_tests.rs",
        "viewbox_draw_line_gap_band_tests.rs",
        "viewbox_draw_marker_underline_tests.rs",
        "viewbox_draw_glyphs.rs",
        "viewbox_draw_glyphs_tests.rs",
        "viewbox_draw_nodes.rs",
        "viewbox_draw_nodes_tests.rs",
        "viewbox_draw_nodes_scroll_fade_tests.rs",
        "viewbox_draw_record.rs",
        "viewbox_draw_record_tests.rs",
        "viewbox_draw_render.rs",
        "viewbox_draw_rig_tests.rs",
        "viewbox_draw_sync_tests.rs",
        "viewbox_draw_test_support.rs",
        "viewbox_draw_underline.rs",
        "viewbox_draw_underline_tests.rs",
        "viewbox_draw_vertical_band_readback_tests.rs",
        "viewbox_draw_vertical_band_scroll_tests.rs",
        "viewbox_draw_pictures.rs",
        "viewbox_draw_glyph_reuse.rs",
        "viewbox_draw_pictures_tests.rs",
        "viewbox_draw_glyph_bake_tests.rs",
        "viewbox_draw_glyph_ink_tests.rs",
        "viewbox_draw_glyph_place_tests.rs",
        "viewbox_draw_glyph_reuse_tests.rs",
        "viewbox_draw_reuse_pixels_tests.rs",
        "viewbox_draw_reuse_rows_tests.rs",
        "viewbox_draw_reuse_runs_tests.rs",
        "viewbox_draw_reuse_limit_tests.rs",
        "viewbox_draw_picture_life_tests.rs",
        "viewbox_draw_reuse_art_tests.rs",
        "actor_picture_count_tests.rs",
        "actor_talk_boundary_tests.rs",
        "actor_repeat_talk_tests.rs",
    ];

    /// [`PURE_SOURCES`] のソースに `windows` 系 crate と `wintf::com` への依存
    /// （import／パス参照）が一切無いことを検証する（`wintf::ecs` の資源は許す）。
    #[test]
    fn pure_layer_modules_have_no_windows_imports() {
        // 走査面が痩せても述語は緑のままなので、母数を固定して「黙って減る」経路を塞ぐ。
        assert_eq!(PURE_SOURCES.len(), 139, "走査する純粋層モジュールの母数");
        const FORBIDDEN: &[&str] = &[
            "use windows",
            "windows::",
            "windows_core",
            "windows_numerics",
            "extern crate windows",
            "wintf::com",
            // `use wintf::{com::.., ecs::..};` のまとめた import は `wintf::com` の字にならない。
            "com::",
            // Windows の名前は crate の束縛（`bindings`・`bindings_<名>`）から入る。
            "bindings::",
            "bindings_",
        ];
        for (name, src) in PURE_SOURCES {
            for pat in FORBIDDEN {
                assert!(
                    !src.contains(pat),
                    "純粋層モジュール {name} に windows 依存が混入している（パターン: {pat}）"
                );
            }
        }
    }
    /// 新設ファイルが走査面から黙って外れないよう、`src/*.rs` の実ファイル集合を実行時に読み、
    /// [`PURE_SOURCES`] と [`SOURCES_OUTSIDE_THE_PURE_SCAN`] の和と突き合わせる
    /// （母数固定は「黙って減る」しか塞げない）。
    #[test]
    fn every_source_file_is_either_scanned_or_explicitly_excluded() {
        use std::collections::BTreeSet;

        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let actual: BTreeSet<String> = std::fs::read_dir(&dir)
            .expect("src ディレクトリが読めない")
            .map(|entry| {
                entry
                    .expect("src の項目が読めない")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .filter(|name| name.ends_with(".rs") && name != "lib.rs")
            .collect();
        // 空振り防止: 実ファイルが 0 件だと以下の包含判定はどちらも恒真になる。
        assert!(
            actual.len() > 50,
            "src/*.rs の実ファイルが {} 件しか読めていない——検査が空振りしている",
            actual.len()
        );

        let scanned: BTreeSet<&str> = PURE_SOURCES.iter().map(|(name, _)| *name).collect();
        let excluded: BTreeSet<&str> = SOURCES_OUTSIDE_THE_PURE_SCAN.iter().copied().collect();
        let both: Vec<&str> = scanned.intersection(&excluded).copied().collect();
        assert!(
            both.is_empty(),
            "同じファイルを走査面と除外の両方に置いている: {both:?}"
        );

        let listed: BTreeSet<&str> = scanned.union(&excluded).copied().collect();
        let unlisted: Vec<&str> = actual
            .iter()
            .map(String::as_str)
            .filter(|name| !listed.contains(name))
            .collect();
        assert!(
            unlisted.is_empty(),
            "src/ に在るのにどちらの一覧にも載っていない: {unlisted:?}——\
             純粋層なら PURE_SOURCES へ、そうでなければ SOURCES_OUTSIDE_THE_PURE_SCAN へ足す"
        );
        let vanished: Vec<&str> = listed
            .iter()
            .copied()
            .filter(|name| !actual.contains(*name))
            .collect();
        assert!(
            vanished.is_empty(),
            "一覧に在るのに src/ から消えている: {vanished:?}"
        );
    }
}
