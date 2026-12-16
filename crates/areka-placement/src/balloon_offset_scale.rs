//! バルーンのずらし（`balloon.offsetx/y`）の作者倍率の換算と、`windowposition` 合流との順。

use areka_emo_compose::ScaleRatio;
use tracing::warn;

use crate::config::PlacementConfig;
use crate::follow;
use crate::measure::MeasureScaling;
use crate::scope_windowposition::{ScopeWindowPositions, merge_scope_windowpositions};

/// 供給時の飽和を記録する語。
///
/// 語彙は綴りごと契約で、実機ログの grep と決定論テストが同じ定数を参照する
/// （`balloon_limit.rs` の `*_TAG` と同じ流儀）。
pub(crate) const BALLOON_OFFSET_SATURATED_TAG: &str = "[balloon-offset] Saturated";

/// `descript` の `balloon.offsetx`／`offsety`（作者空間の生値）を、合流欄の空間である
/// 物理 px へその場で置き換える。
///
/// # 呼び出し位置
///
/// [`scale_then_merge`] が `windowposition` の合流（[`merge_scope_windowpositions`]）の直前に
/// 呼ぶ。合流欄 `ScopeConfig.balloon_offset` は加算欄で、`windowposition` 由来の調整量は既に
/// バルーン軸の k を掛けた物理 px として合流する。本ステップが先に走ることで、加算の
/// 時点で両辺が同じ空間に揃う。逆順にすると windowposition の調整量にもシェル軸の k が
/// 掛かって二重換算になる。
///
/// # 換算軸
///
/// `k` はシェル軸（`MeasureScaling::shell`）。`balloon.offsetx`／`offsety` は
/// ゴースト／シェルの `descript.txt` の語彙＝シェル作者の空間で書かれた値だから。
/// 割り当ての一覧は契約の定義元 `follow/offset_space.rs` のモジュール doc が持つ。
///
/// # 受理規約は変えない
///
/// どの軸を採るか（軸ごとに決まり、書かれない軸は 0）は `config.rs` の `resolve_scope` が持ち、
/// 本ステップは触らない。`None`（どちらの軸も未宣言）はそのまま `None` で通す
/// （非該当であって縮退ではないので記録もしない）。
///
/// # 拡大率 1
///
/// `k` が恒等なら [`follow::scale_author_offset`] は生値を素通しする（丸め権威
/// `ScaleRatio::scale_len` の恒等素通し）。
/// `i32::MIN` も素通しになる（`windowposition` 由来の調整量も同じ。檻
/// `supply_identity_passes_through_the_whole_range` が固定）。
///
/// # 飽和と縮退
///
/// `i32` 域を超えた軸は回り込ませず飽和値（`±i32::MAX`）を採り、scope・軸・生値・
/// 飽和後の値を [`BALLOON_OFFSET_SATURATED_TAG`] の `warn!` で記録する。
/// `k` そのものを解決できない場合は既存の単一縮退点（[`build_measure_scaling`] の
/// `error!`＋恒等縮退）が記録済みなので、重複した警告を新設しない。
pub(crate) fn apply_author_balloon_offset_scale(
    cfg: &mut PlacementConfig,
    scope_ids: &[usize],
    k: ScaleRatio,
) {
    for &scope in scope_ids {
        let Some(sc) = cfg.scopes.get_mut(&scope) else {
            // `scope_ids` は `cfg.scopes` の鍵から作られるため到達しない。それでも
            // 無言で飛ばさない。
            warn!(
                scope,
                "placement: 配置表に無い scope の作者オフセット換算要求を無視した"
            );
            continue;
        };
        // どちらの軸も未宣言なら `None`（受理規約は `config.rs` の所有）。
        // 非該当であって縮退ではないので記録しない。
        let Some(raw) = sc.balloon_offset else {
            continue;
        };
        let (x, y) = follow::scale_author_offset(raw, k);
        warn_if_saturated(scope, "x", raw.0, x);
        warn_if_saturated(scope, "y", raw.1, y);
        sc.balloon_offset = Some((x.value, y.value));
        sc.balloon_offset_descript_x = x.value;
    }
}

/// 飽和した軸を 1 本ぶん記録する（scope・軸・生値・飽和後の値）。
fn warn_if_saturated(scope: usize, axis: &'static str, raw: i32, scaled: follow::ScaledAxis) {
    if !scaled.saturated {
        return;
    }
    warn!(
        scope,
        axis,
        raw,
        saturated_value = scaled.value,
        "{BALLOON_OFFSET_SATURATED_TAG} descript のバルーンオフセットの換算が i32 域を超えた\
         ——回り込ませず飽和値を採る（要件 2.5）"
    );
}

/// 作者の空間のバルーンのずらしをそのスコープのシェル軸で物理 px へ換算し（[`apply_author_balloon_offset_scale`]）、
/// 続けてそのスコープのバルーン軸でバルーンの `windowposition` を合流する（[`merge_scope_windowpositions`]）。起動の準備と
/// `reseed` の `resolve_standard_scopes` の 2 か所が呼ぶ（後者はシェルの切り替え・面の `windowposition`
/// の置き直し・バルーン位置初期化が通る。順の決まりを書く所はここだけ）。
///
/// 順を入れ替えると `windowposition` の調整量にもシェル軸の k が掛かって二重に換算される
/// （合流欄 `ScopeConfig.balloon_offset` は加算欄で、加算の時点で両辺が物理 px でなければならない）。
pub(crate) fn scale_then_merge(
    cfg: &mut PlacementConfig,
    windowpositions: &ScopeWindowPositions,
    scope_ids: &[usize],
    scaling: &dyn Fn(usize) -> MeasureScaling,
) {
    for &scope in scope_ids {
        apply_author_balloon_offset_scale(cfg, &[scope], scaling(scope).shell);
    }
    for &scope in scope_ids {
        merge_scope_windowpositions(cfg, windowpositions, &[scope], scaling(scope).balloon);
    }
}
