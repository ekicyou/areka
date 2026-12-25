//! 書込直前のバルーンの位置を作業領域の内へ補正する関門（窓の印の席の窓の正本でキャラ窓を引く）。

use bevy_ecs::prelude::*;
use tracing::{info, warn};
use wintf::ecs::WindowPos;

use super::window_move::window_rect_of;
use super::{
    BALLOON_LIMIT_CLAMP_TAG, BALLOON_LIMIT_PUSHED_HOW, BALLOON_LIMIT_RUNTIME_CONTEXT,
    BALLOON_LIMIT_UNRESOLVED_TAG, BalloonLimit, BalloonWindowMarker, PlacementRoute, PointPx,
    SizePx, limit_correction, limit_work_area_in,
};
use crate::balloon_lock::balloon_dragged;
use crate::seat_windows::seat_windows;
use crate::spawn::GhostWindowMarker;

/// 書込直前の位置を `windowposition.limit=1` のバルーン窓に限って作業領域内へ補正する。
///
/// # 発動条件はデータ駆動であって route ではない
///
/// 対象 entity が [`BalloonLimit`]`(true)` を持つときだけ補正する。持たない窓
/// （キャラ窓は spawn で**構造的に**付与されない）と `false` の窓は
/// 最初の `match` で即座に `proposed` を返す——読み出しも警告も一切増えないので、
/// 従来経路と bit 同一である。route を見ないので、`PlacementRoute` は
/// 観測語彙のままであり、将来 ECS 経路に書込口が増えても自動で被覆される。
///
/// # 利用者がドラッグ中のバルーンは補正しない
///
/// ドラッグ中（[`balloon_dragged`]）の窓への書込は `proposed` のまま通す。離したときの
/// 追従の値と記憶は窓の位置から決まるので、ここで引き戻すと引き戻した位置が残る。
/// 離した後の表示位置は、離したときの補正が自分で内へ戻す。
///
/// # 判定矩形
///
/// 判定するのは「書き込もうとする位置 × 書き込もうとする寸」である。`size` が
/// `Some` ならその寸（位置据え置きのリサイズ＝[`resize_window_keep_position`] は
/// これで被覆される）、`None` なら対象の現 `WindowPos.size`。**位置が動かず寸だけが
/// 変わる書込**も、これで内包判定に掛かる。
///
/// # 基準領域は台本の値の有無で選ぶ
///
/// [`BalloonWindowMarker::scope`] → [`GhostWindows`](crate::spawn::GhostWindows)（scope→窓 entity の正本）→
/// キャラ窓 entity → その `WindowPos` 矩形を組み、[`limit_work_area_in`] へ渡す。
/// 台本の値の無いスコープはキャラ窓の帰属モニタで見る。バルーン窓自身の帰属で引かないのは、
/// はみ出したバルーンが隣モニタへ帰属して基準が振動するのを避けるためで、正典
/// 「シェルが居る画面の中に維持する」の素直な読みでもある。台本の値のあるスコープだけは
/// 書き込もうとする矩形の帰属モニタで見る（本体と別の画面にバルーンを置けるように）。
///
/// # 可視性状態を**入力に持たない**
///
/// 本関門が読むのは上記と台本の値（`BalloonLimit`／`BalloonWindowMarker`／`GhostWindows`／
/// キャラ窓 `WindowPos`／`MonitorSnapshot`／対象 `WindowPos.size`／`ScriptBalloonPlacement`）と
/// ドラッグ中かどうか（`WindowDragging`／`DragConfig`／`WindowDragContextResource`）
/// だけで、可視性を表す状態は**ひとつも含まない**（そもそもバルーンの可視性は
/// `areka_runtime::balloon_visibility` が表示層で所有し、placement の World には無い）。
/// ゆえに非表示中の書込も可視中とまったく同一に補正され、「次に可視となった時点で
/// 補正済み」が全書込の被覆から導かれる。檻
/// `runtime_gate_result_is_identical_for_hidden_and_visible_balloons` が、World 上で
/// 可視性に最も近い表現（`WindowStyle` の `WS_VISIBLE`）を落としても結果が
/// bit 同一であることで固定する。
///
/// # 位置だけを触る
///
/// 戻り値は位置のみ。`size`・可視性・Z 順（`KeepDirectlyAbove`）へは一切触れない
/// ——呼出側が受け取った `size` はそのまま書かれる。
///
/// # 縮退（log-first）
///
/// 上記の解決がどこかで途切れたら [`BALLOON_LIMIT_UNRESOLVED_TAG`] の `warn!` を
/// 残して `proposed` を素通しする。**書込自体は阻害しない**——架空の作業領域を
/// 発明しないこと（`work_area_for_window` と同方針）と、補正できないことを理由に
/// 窓の位置更新を落とさないことの両立である。無ログの縮退経路は作らない。
///
/// 補正が発火したときだけ [`BALLOON_LIMIT_CLAMP_TAG`] の `info!` を出す。`limit_correction` が
/// `None` のときはログも位置の書換も起こさない。
pub(super) fn apply_balloon_limit_gate(
    world: &World,
    window: Entity,
    proposed: PointPx,
    size: Option<SizePx>,
    route: Option<PlacementRoute>,
) -> PointPx {
    // limit 無効・Component 非保持は 1 bit も触らず戻る。
    if !matches!(world.get::<BalloonLimit>(window), Some(BalloonLimit(true))) {
        return proposed;
    }
    if balloon_dragged(world, window) {
        return proposed;
    }

    // 判定寸: 明示寸（`Some`）が優先。`None` は対象の現寸。未確定表現は
    // `Option::None` **だけではない**——`WindowPos::default()` は
    // `CW_USEDEFAULT`（`i32::MIN` センチネル）を寸に持つため、正値フィルタで
    // 一緒に落とす（`guard_balloon_position` と同型のガード）。
    let target_size = size
        .or_else(|| {
            world
                .get::<WindowPos>(window)
                .and_then(|wp| wp.size)
                .map(|s| SizePx {
                    w: s.width,
                    h: s.height,
                })
        })
        .filter(|s| s.w > 0 && s.h > 0);
    let Some(target_size) = target_size else {
        warn!(
            entity = ?window,
            context = BALLOON_LIMIT_RUNTIME_CONTEXT,
            route = ?route,
            ?proposed,
            "{BALLOON_LIMIT_UNRESOLVED_TAG} 対象バルーンの寸が未確定（窓生成前／CW_USEDEFAULT センチネル）のため内包判定できない → 補正せず書込は続行"
        );
        return proposed;
    };

    let Some(scope) = world.get::<BalloonWindowMarker>(window).map(|m| m.scope) else {
        warn!(
            entity = ?window,
            context = BALLOON_LIMIT_RUNTIME_CONTEXT,
            route = ?route,
            ?proposed,
            "{BALLOON_LIMIT_UNRESOLVED_TAG} 対象窓に BalloonWindowMarker が無く scope を特定できない → 補正せず書込は続行"
        );
        return proposed;
    };

    let char_window = world
        .get::<GhostWindowMarker>(window)
        .and_then(|m| seat_windows(world, m.seat))
        .and_then(|gw| gw.char_window(scope));
    let Some(char_window) = char_window else {
        warn!(
            entity = ?window,
            scope,
            context = BALLOON_LIMIT_RUNTIME_CONTEXT,
            route = ?route,
            ?proposed,
            "{BALLOON_LIMIT_UNRESOLVED_TAG} GhostWindows 未挿入または当該 scope のキャラ窓が無く基準モニタを決められない → 補正せず書込は続行"
        );
        return proposed;
    };

    let Some(char_rect) = window_rect_of(world, char_window) else {
        warn!(
            entity = ?window,
            scope,
            char_window = ?char_window,
            context = BALLOON_LIMIT_RUNTIME_CONTEXT,
            route = ?route,
            ?proposed,
            "{BALLOON_LIMIT_UNRESOLVED_TAG} キャラ窓の位置または寸が未確定で矩形を組めない → 補正せず書込は続行"
        );
        return proposed;
    };

    let Some((area, monitor, script)) =
        limit_work_area_in(world, char_window, char_rect, proposed, target_size)
    else {
        warn!(
            entity = ?window,
            scope,
            context = BALLOON_LIMIT_RUNTIME_CONTEXT,
            route = ?route,
            ?proposed,
            ?char_rect,
            "{BALLOON_LIMIT_UNRESOLVED_TAG} MonitorSnapshot 未挿入またはモニタ 0 台のためキャラ窓の作業領域を決められない → 補正せず書込は続行"
        );
        return proposed;
    };

    let Some(corrected) = limit_correction(proposed, target_size, area) else {
        return proposed;
    };

    info!(
        scope,
        context = BALLOON_LIMIT_RUNTIME_CONTEXT,
        how = BALLOON_LIMIT_PUSHED_HOW,
        entity = ?window,
        route = ?route,
        from = ?proposed,
        to = ?corrected,
        balloon_size = ?target_size,
        work_area = ?area,
        monitor = monitor.as_str(),
        script,
        "{BALLOON_LIMIT_CLAMP_TAG} runtime 関門: バルーン窓の書込位置を作業領域内へ補正した（寸・可視性・Z 順には触れない）"
    );
    corrected
}
