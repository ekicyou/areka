//! スコープの `windowposition` の読み・合流・語彙の解決。

use std::collections::BTreeMap;
use std::path::Path;

use areka_emo_compose::ScaleRatio;
use areka_emo_present::balloon::{
    ResolvedFace, load_scope_balloon_model, resolve_balloon_faces_quiet,
};
use areka_parsers::balloon::{BalloonModel, WindowPosition, WindowPositionRaw};
use tracing::{info, warn};

use crate::config::{BalloonXMode, PlacementConfig};
use crate::windowposition::{self, LimitVocab, XVocab, classify_limit_vocab, classify_x_vocab};

/// scope ごとに読んだバルーンの `windowposition`（数値解釈と生値の対）。読めなかった scope は
/// 載らない（見送りの `warn!` は読んだ側が出している）。
pub(crate) type ScopeWindowPositions = BTreeMap<usize, (WindowPosition, WindowPositionRaw)>;

/// バルーンの `windowposition` を scope ごとに読む（ファイルを読む）。2 層マージの記録も出す。
/// 合流は [`scale_then_merge`]。
///
/// シェルの差し替えは、これを背景のスレッドで呼んで結果を UI へ運び、UI では読む半分を通さずに
/// [`scale_then_merge`] だけを通す。
///
/// # 失敗
///
/// 系列が解決できない scope（フォルダが読めない・面 0 が無い）は `warn!` のうえ供給を見送る
/// （配置自体は基本位置で成立する）。起動の準備では、同じ事象を直前の採寸（`measure_scope_sizes`）が
/// 既に `error!`＋`Err` で弾いている。シェルの差し替えはバルーンを測り直さないので採寸の記録が無く、
/// フォルダが読めないときに scope 付きで残るのはこの `warn!` だけになる（面 0 が無いときは系列の
/// 解決が scope 付きの `error!` を別に出す）。
pub fn load_scope_windowpositions(
    balloon_root: &Path,
    scope_ids: &[usize],
) -> ScopeWindowPositions {
    load_scope_windowpositions_with(balloon_root, scope_ids, load_scope_balloon_model)
}

pub(crate) fn load_scope_windowpositions_with(
    balloon_root: &Path,
    scope_ids: &[usize],
    merge: fn(&Path, u32, &ResolvedFace) -> BalloonModel,
) -> ScopeWindowPositions {
    scope_ids
        .iter()
        .filter_map(|&scope| scope_windowposition(balloon_root, scope, merge).map(|wp| (scope, wp)))
        .collect()
}

/// scope ごとの表示位置指定（`windowposition` 数値指定）を初期既定位置の調整量へ変換し
/// `cfg.scopes[scope].balloon_offset` へ合流させる。
///
/// 供給元を増やすだけの層で、`resolver.rs` の配置式 P1〜P5 は変えず、P5 が既に
/// 加算している `balloon_offset.unwrap_or((0, 0))` の入力が増える。ゆえに恒等式
/// `balloon_offset ≡ balloon_pos − char_pos` も、キャラ窓の基準原点も、位置の保存・復元の
/// 基準（`persist.rs`・永続値優先）も変わらない。
///
/// `k` はバルーン軸の表示スケール（`MeasureScaling::balloon`）。`windowposition` は
/// バルーン作者の空間で書かれた値なので、シェル軸の k を掛けてはならない（2 軸独立）。
/// 大きさの丸めは既存権威 `ScaleRatio::scale_len` へ委譲される。
///
/// # 語彙の解決
///
/// 同じ 2 層マージ済み定義から生値（[`WindowPositionRaw`]）も取り出し、[`classify_limit_vocab`]／
/// [`classify_x_vocab`] の分類結果を `ScopeConfig.balloon_limit`／`balloon_x_mode` へ反映する。
/// 分類器は警告を持たない。不正値の警告は scope 文脈を持つ本層の所有で、
/// 警告の無い縮退経路を 1 本も残さない。
///
/// # 観測
///
/// scope ごとに `info!` で scope・wp 生値・バルーンの左右・変換後の調整量（物理 px）と、
/// 解決済みの limit 値・水平配置モードの実値を記録する。
/// x 方向の符号規約は SSP 実測と突合して確定済みで、確定形は「左右で反転しない素の画面座標オフセット」
/// （`windowposition.rs` の `to_screen_adjust`「符号規約」節）。`balloon_side` は調整量の計算には
/// 効かないが、基本位置（Left＝`char_x − balloon_w`／Right＝`char_x + char_w`）がどちらだったかを
/// 実機ログだけで再構成できるよう記録し続ける。
///
/// 純関数（ファイルは読まない。読むのは [`load_scope_windowpositions`]）。
pub(crate) fn merge_scope_windowpositions(
    cfg: &mut PlacementConfig,
    windowpositions: &ScopeWindowPositions,
    scope_ids: &[usize],
    k: ScaleRatio,
) {
    for &scope in scope_ids {
        // 語彙の解決値（limit／x_mode）の合流先も同じ `ScopeConfig` なので、可変で 1 度だけ引く。
        // 未収載 scope には合流先が無いので、ここで供給を見送る判定も兼ねる。
        let Some(sc) = cfg.scopes.get_mut(&scope) else {
            warn!(
                scope,
                "placement: 配置表に無い scope の windowposition 供給要求を無視した"
            );
            continue;
        };
        // バルーンの左右は配置構成の解決済み値（`balloon.alignment`・cascade 済み）。
        // 調整量の計算には効かない（符号は置き側に依らない）が、観測の記録項目。
        let side = sc.balloon_alignment;
        let Some((wp, wp_raw)) = windowpositions.get(&scope) else {
            // 定義を読めなかった scope は `ScopeConfig` の正典既定（limit=1・`Side`）のまま。
            // 見送りの warn は `scope_windowposition` が出している。
            continue;
        };
        let wp = *wp;
        let (balloon_limit, x_mode, wp_x) = resolve_windowposition_vocab(scope, wp_raw, wp.x());
        let wp_y = wp.y();
        // limit も x も「その scope が採用した面の 2 層マージ結果」という同一単位で解決される。
        sc.balloon_limit = balloon_limit;
        sc.balloon_x_mode = x_mode;
        // キーワード指定のとき `wp_x` は `None` なので、`to_screen_adjust(None, wp_y)` がそのまま `(0, dy)` を供給する。
        let adjust = windowposition::to_screen_adjust(wp_x, wp_y, k);
        // 数値指定なし（`adjust=None`）でも 1 行出す。「読んだが指定が無かった」ことと
        // 「そもそも読めなかった」ことを `adjusted` で区別できる。
        // `limit`／`x_mode` は縮退後の解決済みの値。
        let (adjust_dx, adjust_dy) = adjust.unwrap_or((0, 0));
        info!(
            scope,
            windowposition_x = ?wp_x,
            windowposition_y = ?wp_y,
            balloon_side = ?side,
            adjust_dx,
            adjust_dy,
            adjusted = adjust.is_some(),
            k = k.as_f32(),
            limit = balloon_limit,
            x_mode = ?x_mode,
            "placement: windowposition を初期既定位置の調整量へ変換した（scope 別・要件 3.2/7.6）"
        );
        windowposition::apply_windowposition(sc, adjust);
    }
}

/// `windowposition` の語彙（limit／x）を解決し、不正値を scope 文脈つきの警告を出したうえで
/// 正典既定へ縮退させる。
///
/// 戻り値は `(limit 解決値, 水平配置モード, 調整量計算へ渡す数値 x)`。
///
/// - limit: `0`/`1` は受理・未指定は正典既定 `true`・それ以外は warn（scope・生値）→ `true`。
/// - x: 数値・未指定は `Side` ＋ 生値を見ない。
///   キーワードは対応する [`BalloonXMode`]（数値 x は存在しないので `None`）。
///   それ以外は warn（scope・生値）→ 未指定扱い（`Side`・`None`）。
///
/// 警告を出さずに縮退する腕は 1 本も無い。`Invalid` の 2 腕がどちらも warn を通ることが
/// 本関数の存在理由（分類器側は scope を知らないので警告を持てない）。
fn resolve_windowposition_vocab(
    scope: usize,
    wp_raw: &WindowPositionRaw,
    x_num: Option<i32>,
) -> (bool, BalloonXMode, Option<i32>) {
    let balloon_limit = match classify_limit_vocab(wp_raw.limit_raw()) {
        LimitVocab::Value(v) => v,
        LimitVocab::Invalid => {
            warn!(
                scope,
                limit_raw = ?wp_raw.limit_raw(),
                "placement: windowposition.limit が 0/1 以外——正典既定 1（画面内へ維持）へ縮退する（要件 1.3）"
            );
            true
        }
    };
    let (x_mode, wp_x) = match classify_x_vocab(x_num, wp_raw.x_raw()) {
        // 数値・未指定は生値を一切見ない。
        XVocab::Numeric(x) => (BalloonXMode::Side, x),
        // キーワード指定は基本位置を変える（幾何は resolver P5 の所有）。数値 x は存在しない。
        XVocab::Keyword(mode) => (mode, None),
        XVocab::Invalid => {
            warn!(
                scope,
                x_raw = ?wp_raw.x_raw(),
                "placement: windowposition.x が数値でもキーワード（center/top/bottom）でもない\
                 ——未指定（調整量なし）へ縮退する（要件 4.6）"
            );
            (BalloonXMode::Side, None)
        }
    };
    (balloon_limit, x_mode, wp_x)
}

/// 当該 scope のバルーン定義（2 層マージ済み）から `windowposition` の
/// 数値解釈と生値の対を取り出す。
///
/// 生値（[`WindowPositionRaw`]）を同じ 1 回の解決から一緒に返すのは、数値と生値が
/// 同じ面・同じマージ結果に由来することを構造で保証するため（別々に読むと
/// 面の選択がずれて「数値は面 0・生値は別の面」という食い違いを作り得る）。
///
/// 系列解決も 2 層マージも権威（`areka-emo-present` の `resolve_balloon_faces_quiet` と、呼び手が選んだ
/// 2 層マージの入口 `merge`＝`load_scope_balloon_model` か記録を出さない `load_scope_balloon_model_quiet`）
/// の消費のみで行う。採寸・起動時資産構築と同じ規則で同じ面を
/// 見ることが、実機でしか現れない「採寸した枠と表示される枠が違う」欠陥を封じる唯一の手段。
/// 接頭辞連鎖も上書きファイル名の導出も本層は持たない。
///
/// 取得できないときは `warn!` のうえ `None`（呼び手が当該 scope の供給を見送る）。
fn scope_windowposition(
    balloon_root: &Path,
    scope: usize,
    merge: fn(&Path, u32, &ResolvedFace) -> BalloonModel,
) -> Option<(WindowPosition, WindowPositionRaw)> {
    // 権威の scope 通貨は u32（placement の通貨は usize）。表現できない scope を無言で
    // 切り詰めると別 scope の系列を採ってしまうので、変換失敗は供給の見送りとして報告する。
    let scope_key = match u32::try_from(scope) {
        Ok(scope_key) => scope_key,
        Err(_) => {
            warn!(
                scope,
                "placement: scope 番号が u32 に収まらない（windowposition の供給を見送る）"
            );
            return None;
        }
    };
    let faces = match resolve_balloon_faces_quiet(balloon_root, scope_key) {
        Ok(faces) => faces,
        Err(err) => {
            warn!(
                balloon_root = %balloon_root.display(),
                scope,
                error = %err,
                "placement: バルーン系列の解決に失敗（windowposition の供給を見送る）"
            );
            return None;
        }
    };
    // 定義の上書き層は採用した面 0 に対応するもの。面 0 の必在は権威側の
    // 単一施行点が保証するのでここで再判定はしないが、空列を無言で通さない。
    let Some(face0) = faces.iter().find(|face| face.surface_id == 0) else {
        warn!(
            balloon_root = %balloon_root.display(),
            scope,
            "placement: 解決結果に面 0 が無い（windowposition の供給を見送る）"
        );
        return None;
    };
    let model = merge(balloon_root, scope_key, face0);
    Some((model.windowposition(), model.windowposition_raw().clone()))
}
