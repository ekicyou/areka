//! descript KV → `PlacementConfig` 変換。
//!
//! 4 層カスケード・既定位置の 3 層（SHIORI・シェル・ゴースト）・scope 検出・
//! zorder/sticky 転記シーム。入力は BTreeMap×3（純粋・panic しない）。
//!
//! 依存規約（lib.rs）: areka-parsers の出力形（`kv::parse_kv` の
//! `BTreeMap<String, String>`）のみを消費し、wintf/bevy_ecs を import しない。

use std::collections::BTreeMap;

use areka_parsers::balloon::BalloonDirection;
use tracing::warn;

use crate::default_pos::{Axis, DefaultPos, Layers, cascade};

/// `seriko.alignmenttodesktop` の解釈（未使用値はシーム受理）。語は大文字小文字を区別しない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Alignment {
    /// 既定（emo2 実使用）。Y は work area 下端固定・`defaulttop` 無視。
    Bottom,
    /// `defaultleft`/`defaulttop` が有効な X/Y 初期座標になる。
    Free,
    /// `top`/`left`/`right`/未知値: 書かれたままの値を転記保持。resolver が `Anchor::from_alignment` で解釈し、
    /// `top`/`left`/`right` はその辺で最初の位置を解き、未知値は `Bottom` と同じ＋警告。
    Seam(String),
    /// お座り（最初のカンマ区切りの項目が `osuwari`）: 書かれたままの値を持つ。オプションは
    /// `osuwari_args` が読む。
    Osuwari(String),
}

/// バルーンの左右位置（暫定 offset の向きにのみ使用）。既定 `Left`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BalloonSide {
    /// バルーンをキャラ窓の左側へ（既定・emo2 scope0）。
    #[default]
    Left,
    /// バルーンをキャラ窓の右側へ（emo2 scope1）。
    Right,
    /// `none`＝自動調整。キャラ窓が画面中央より左なら右側へ、右なら左側へ。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html 「バルーンの位置情報」
    //   none「自動調整、shellのY座標が画面中央より左なら右、右なら左に表示。」（「Y」は原文のまま）
    Auto,
}

/// バルーン水平配置モード（基本位置分岐・既定 `Side`＝現行挙動）。
///
/// `windowposition.x` のキーワード語彙（`center`/`top`/`bottom`）を保持する枠。
/// 語彙の分類は `windowposition.rs` の `classify_x_vocab`、警告は取得経路（`lib.rs`）、実際の
/// 幾何は resolver が持ち、本 enum はその解決結果を scope 別に持ち回るためだけに存在する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BalloonXMode {
    /// 数値指定・未指定（現行の [`BalloonSide`] 分岐へ委譲・bit 同一）。
    #[default]
    Side,
    /// `center` / `top`: シェル中央上（バルーン下端＝シェル画像上端）。
    CenterTop,
    /// `bottom`: シェル中央下（バルーン上端＝シェル画像下端）。
    CenterBottom,
}

/// スコープ 1 つぶんのカスケード解決済み配置構成。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeConfig {
    /// 4 層カスケード解決済み（既定 `Bottom`）。
    pub alignment: Alignment,
    /// X の既定位置。同層内 `defaultx` ＞ `defaultleft`・層間 SHIORI ＞ shell ＞ ghost。
    pub default_x: Option<DefaultPos>,
    /// Y の既定位置。同層内 `defaulty` ＞ `defaulttop`・層間 SHIORI ＞ shell ＞ ghost。
    pub default_y: Option<DefaultPos>,
    /// `balloon.alignment`（`left` 既定／`right`／`none`＝自動）。暫定 offset の向き決定にのみ使用。
    pub balloon_alignment: BalloonSide,
    /// `balloon.offsetx`/`balloon.offsety`。軸ごとに決まり、書かれない軸は 0。どちらも無ければ
    /// None（emo2 は未使用＝None）。
    pub balloon_offset: Option<(i32, i32)>,
    /// `balloon_offset.x` のうち descript の `balloon.offsetx` から来た分（既定 0）。
    /// 解く時点では生値、作者の拡大率の換算の後は換算値。`windowposition.x` の分は入らない。
    pub balloon_offset_descript_x: i32,
    /// `windowposition.limit` の解決値（正典既定 `true`＝画面内へ維持する）。
    /// 供給元はバルーン定義側の取得経路であり descript KV ではない。
    /// 未収載 scope が [`ScopeConfig::default()`] で配置される既存契約により、
    /// バルーン定義が読めなかった scope でも limit は有効になる。
    pub balloon_limit: bool,
    /// `windowposition.x` のキーワード語彙の解決値（既定 [`BalloonXMode::Side`]＝
    /// 現行の左右分岐と同一挙動）。供給元は `balloon_limit` と同じ取得経路。
    pub balloon_x_mode: BalloonXMode,
    /// `balloon_alignment` が自動のとき、中央との比べより先に使う側（既定 `None`＝比べて決める）。
    /// descript からは来ず、利用者が動かしたバルーンの標準を解き直すときだけ入る。
    pub balloon_kept_side: Option<BalloonDirection>,
}

impl Default for ScopeConfig {
    fn default() -> Self {
        Self {
            alignment: Alignment::Bottom,
            default_x: None,
            default_y: None,
            balloon_alignment: BalloonSide::Left,
            balloon_offset: None,
            balloon_offset_descript_x: 0,
            // 正典既定 1（有効）。未指定・未収載・定義読み取り失敗のいずれも
            // この既定へ落ちる。
            balloon_limit: true,
            balloon_x_mode: BalloonXMode::Side,
            balloon_kept_side: None,
        }
    }
}

/// ghost/shell descript KV から解決した配置構成の全体（スコープ別＋シーム転記）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacementConfig {
    /// 検出済みスコープ（0 起点・`BTreeMap` で昇順）。emo2 → {0, 1}。
    pub scopes: BTreeMap<usize, ScopeConfig>,
    /// shell `seriko.zorder` の生転記。
    ///
    /// 起動では `crates/areka-session/src/ghost_session.rs` が読み出して `areka_runtime::PreparedRuntime::finish` へ渡し、
    /// `areka_runtime::frame::wiring` の `RuntimeWiring::seed_zorder_descript_base` を通って基底グループになる。
    /// シェルの切り替えでは `crates/areka-runtime/src/frame/switch.rs` が据え直す
    /// （解釈器はタグ入口と共通・`areka_runtime::frame::zorder_descript`）。
    pub zorder_raw: Option<String>,
    /// shell `seriko.sticky-window` の生転記（起動で窓の組の帳簿へ据える）。
    /// シェルの切り替えでは `crates/areka-runtime/src/frame/switch.rs` が
    /// `sticky_group_ledger::replace_sticky_descript` で descript の分を新しいシェルの値へ取り替える。
    pub sticky_window_raw: Option<String>,
}

/// KV → 構成（純粋・パニックしない・数値化不能は None＋`warn!`）。
///
/// カスケード（正典表準拠）: `alignment` は「ghost 全体 → ghost スコープ →
/// shell 全体 → shell スコープ」の後勝ち 4 層。`balloon.*` は
/// スコープ別キーのみの 2 層（shell が ghost に勝つ）。既定位置は SHIORI の層なしの
/// [`crate::default_pos::cascade`]。
///
/// 同層内の優先順位: 正典プレフィックス（`sakura.`/`kero.`）＞ 別名（`char0.`/`char1.`）、
/// 同一プレフィックス内では `alignmenttodesktop` ＞ 別綴 `alignmentondesktop`。
pub fn build_placement_config(
    ghost_kv: &BTreeMap<String, String>,
    shell_kv: &BTreeMap<String, String>,
) -> PlacementConfig {
    build_placement_config_layered(ghost_kv, shell_kv, &BTreeMap::new())
}

/// SHIORI の既定位置の写像を 3 つ目の層に受けて構成を組む。スコープの集合は descript の 2 層だけで決める。
pub fn build_placement_config_layered(
    ghost_kv: &BTreeMap<String, String>,
    shell_kv: &BTreeMap<String, String>,
    shiori_kv: &BTreeMap<String, String>,
) -> PlacementConfig {
    let layers = Layers {
        shiori: shiori_kv,
        shell: shell_kv,
        ghost: ghost_kv,
    };
    let mut scopes = BTreeMap::new();
    for scope in crate::scope_set::declared_scopes(ghost_kv, shell_kv) {
        scopes.insert(scope, resolve_scope(scope, &layers));
    }

    PlacementConfig {
        scopes,
        // シーム転記の所在は shell descript（正典表）。ghost 側同名キーは対象外。
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#seriko.zorder_2c_30b9_30b3_30fc_30d7ID_2c_30b9_30b3_30fc_30d7ID_2c...:1
        zorder_raw: shell_kv.get("seriko.zorder").cloned(),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#seriko.sticky-window_2c_30b9_30b3_30fc_30d7ID_2c_30b9_30b3_30fc_30d7ID_2c...:1
        sticky_window_raw: shell_kv.get("seriko.sticky-window").cloned(),
    }
}

/// スコープ別キーのプレフィックス（正典, 別名）。scope0=`sakura.`（別名 `char0.`）・
/// scope1=`kero.`（別名 `char1.`）・scope n≥2=`char{n}.`（別名なし）。
pub(super) fn scope_prefixes(scope: usize) -> (String, Option<&'static str>) {
    match scope {
        0 => ("sakura.".to_owned(), Some("char0.")),
        1 => ("kero.".to_owned(), Some("char1.")),
        n => (format!("char{n}."), None),
    }
}

/// 1 つの KV（＝1 層）からスコープ別キーを探す。優先順位はプレフィックス外側
/// （正典 ＞ 別名）×サフィックス内側（`suffixes` の並び順＝正典表記 ＞ 別表記）。
pub(super) fn scoped_value<'a>(
    kv: &'a BTreeMap<String, String>,
    scope: usize,
    suffixes: &[&str],
) -> Option<&'a str> {
    let (canon, alias) = scope_prefixes(scope);
    let prefixes = [Some(canon.as_str()), alias];
    for prefix in prefixes.into_iter().flatten() {
        for suffix in suffixes {
            if let Some(v) = kv.get(&format!("{prefix}{suffix}")) {
                return Some(v);
            }
        }
    }
    None
}

/// スコープ別キーの 2 層カスケード（ghost ＜ shell・後勝ち＝shell 優先）。
fn cascade2<'a>(
    ghost_kv: &'a BTreeMap<String, String>,
    shell_kv: &'a BTreeMap<String, String>,
    scope: usize,
    suffixes: &[&str],
) -> Option<&'a str> {
    scoped_value(shell_kv, scope, suffixes).or_else(|| scoped_value(ghost_kv, scope, suffixes))
}

/// 1 スコープぶんの構成を KV から解決する。
fn resolve_scope(scope: usize, layers: &Layers<'_>) -> ScopeConfig {
    let (ghost_kv, shell_kv) = (layers.ghost, layers.shell);
    // alignmenttodesktop の綴り（正典 ＞ 別綴 alignmentondesktop）
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#seriko.alignmenttodesktop_2c_4f4d_7f6e_60c5_5831:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#sakura.seriko.alignmenttodesktop_2c_4f4d_7f6e_60c5_5831:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#kero.seriko.alignmenttodesktop_2c_4f4d_7f6e_60c5_5831:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#char_2a.seriko.alignmenttodesktop_2c_4f4d_7f6e_60c5_5831:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#seriko.alignmenttodesktop_2c_4f4d_7f6e_60c5_5831:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#sakura.seriko.alignmenttodesktop_2c_4f4d_7f6e_60c5_5831:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#kero.seriko.alignmenttodesktop_2c_4f4d_7f6e_60c5_5831:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#char_2a.seriko.alignmenttodesktop_2c_4f4d_7f6e_60c5_5831:1
    const ALIGN_SUFFIXES: [&str; 2] = ["seriko.alignmenttodesktop", "seriko.alignmentondesktop"];
    fn global_align(kv: &BTreeMap<String, String>) -> Option<&String> {
        ALIGN_SUFFIXES.iter().find_map(|k| kv.get(*k))
    }

    // 4 層カスケード: 後勝ち＝強い層から順に探す（shell scope > shell 全体 > ghost scope > ghost 全体）
    let alignment_raw = scoped_value(shell_kv, scope, &ALIGN_SUFFIXES)
        .or_else(|| global_align(shell_kv).map(String::as_str))
        .or_else(|| scoped_value(ghost_kv, scope, &ALIGN_SUFFIXES))
        .or_else(|| global_align(ghost_kv).map(String::as_str));
    // 値は大文字小文字を区別しない（台本の `\![set,alignmenttodesktop]` と同じ決まり）。
    // `Seam` には書かれたままの値を残す（未知アンカーの警告がそれを載せる）。
    let alignment = match alignment_raw.map(|raw| (raw, raw.to_ascii_lowercase())) {
        None => Alignment::Bottom,
        Some((_, word)) if word == "bottom" => Alignment::Bottom,
        Some((_, word)) if word == "free" => Alignment::Free,
        Some((raw, word)) if word.split(',').next().map(str::trim) == Some("osuwari") => {
            Alignment::Osuwari(raw.to_owned())
        }
        Some((raw, _)) => Alignment::Seam(raw.to_owned()),
    };

    let default_x = cascade(layers, scope, Axis::X);
    let default_y = cascade(layers, scope, Axis::Y);

    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#sakura.balloon.alignment_2c_4f4d_7f6e_60c5_5831:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#kero.balloon.alignment_2c_4f4d_7f6e_60c5_5831:1
    // 値は大文字小文字を区別しない（`alignmenttodesktop` と同じ決まり）。
    let balloon_alignment_raw = cascade2(ghost_kv, shell_kv, scope, &["balloon.alignment"]);
    let balloon_alignment = match balloon_alignment_raw.map(|raw| (raw, raw.to_ascii_lowercase())) {
        None => BalloonSide::Left,
        Some((_, word)) if word == "left" => BalloonSide::Left,
        Some((_, word)) if word == "right" => BalloonSide::Right,
        Some((_, word)) if word == "none" => BalloonSide::Auto,
        Some((other, _)) => {
            warn!(
                scope,
                value = other,
                "balloon.alignment の未知値（既定 left として続行）"
            );
            BalloonSide::Left
        }
    };

    // X と Y は別々に決まる。片方だけなら書かれない軸は 0（標準の位置）。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#sakura.balloon.offsetx_2c_5ea7_6a19:1
    // 「X座標とY座標はそれぞれ独立に決まる。」
    let offset_x = parse_i32(
        cascade2(ghost_kv, shell_kv, scope, &["balloon.offsetx"]),
        "balloon.offsetx",
        scope,
    );
    let offset_y = parse_i32(
        cascade2(ghost_kv, shell_kv, scope, &["balloon.offsety"]),
        "balloon.offsety",
        scope,
    );
    let balloon_offset = (offset_x.is_some() || offset_y.is_some())
        .then(|| (offset_x.unwrap_or(0), offset_y.unwrap_or(0)));

    // `windowposition` 族は descript KV ではなくバルーン定義側の語彙で、実供給は `lib.rs` の
    // `load_scope_windowpositions` → `scale_then_merge` が持つ。ここは正典既定を置くだけ。
    //
    // 既定値は [`ScopeConfig::default`] から読み、`..` 省略記法を使わず全フィールドを列挙する
    // （欄が増えたときここがコンパイルエラーになり、供給元の追随漏れが隠れない）。
    let canonical = ScopeConfig::default();
    ScopeConfig {
        alignment,
        default_x,
        default_y,
        balloon_alignment,
        balloon_offset,
        balloon_offset_descript_x: offset_x.unwrap_or(0),
        balloon_limit: canonical.balloon_limit,
        balloon_x_mode: canonical.balloon_x_mode,
        balloon_kept_side: canonical.balloon_kept_side,
    }
}

/// 数値スロットの解釈。数値化不能は panic せず `warn!`＋None（log-first・純粋維持）。
fn parse_i32(raw: Option<&str>, key: &str, scope: usize) -> Option<i32> {
    let raw = raw?;
    match raw.parse::<i32>() {
        Ok(v) => Some(v),
        Err(_) => {
            warn!(
                scope,
                key,
                value = raw,
                "配置キーの数値化に失敗（None として続行）"
            );
            None
        }
    }
}

#[cfg(test)]
#[path = "config_limit_tests.rs"]
mod limit_tests;

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::default_pos::{DefaultCoord, Mark};
    use crate::test_support::kv;

    fn base(v: i32) -> Option<DefaultPos> {
        Some(DefaultPos {
            mark: Mark::BasePoint,
            coord: DefaultCoord::Screen(v),
        })
    }

    fn edge(v: i32) -> Option<DefaultPos> {
        Some(DefaultPos {
            mark: Mark::Edge,
            coord: DefaultCoord::Screen(v),
        })
    }

    /// scope0 のみ（信号なし）の空 KV ペア。
    fn empty() -> BTreeMap<String, String> {
        BTreeMap::new()
    }

    // ------------------------------------------------------------------
    // 4 層カスケード（ghost 全体＜ghost scope＜shell 全体＜shell scope）
    // ------------------------------------------------------------------

    /// `alignment` の 4 層カスケードを、各層の存在有無 2^4=16 全パターンで固定する。
    /// 層マーカーには未知値（→ `Alignment::Seam`）を使い、勝者の層をそのまま観測する。
    /// 全層欠落時は既定 `Bottom`。
    #[test]
    fn alignment_four_layer_cascade_all_patterns() {
        for mask in 0u32..16 {
            let mut ghost = BTreeMap::new();
            let mut shell = BTreeMap::new();
            if mask & 1 != 0 {
                // 第 1 層（最弱）: ghost 全体
                ghost.insert("seriko.alignmenttodesktop".into(), "L1".into());
            }
            if mask & 2 != 0 {
                // 第 2 層: ghost スコープ別
                ghost.insert("sakura.seriko.alignmenttodesktop".into(), "L2".into());
            }
            if mask & 4 != 0 {
                // 第 3 層: shell 全体
                shell.insert("seriko.alignmenttodesktop".into(), "L3".into());
            }
            if mask & 8 != 0 {
                // 第 4 層（最強）: shell スコープ別
                shell.insert("sakura.seriko.alignmenttodesktop".into(), "L4".into());
            }

            let cfg = build_placement_config(&ghost, &shell);
            let expected = if mask & 8 != 0 {
                Alignment::Seam("L4".into())
            } else if mask & 4 != 0 {
                Alignment::Seam("L3".into())
            } else if mask & 2 != 0 {
                Alignment::Seam("L2".into())
            } else if mask & 1 != 0 {
                Alignment::Seam("L1".into())
            } else {
                Alignment::Bottom
            };
            assert_eq!(
                cfg.scopes[&0].alignment, expected,
                "mask={mask:04b} で勝者層が不一致"
            );
        }
    }

    /// 実値（`bottom`/`free`）でも後勝ちが成立する（shell スコープ別が最強）。
    #[test]
    fn alignment_real_values_later_layer_wins() {
        // ghost 全体 free ＜ shell スコープ別 bottom → Bottom
        let ghost = kv(&[("seriko.alignmenttodesktop", "free")]);
        let shell = kv(&[("sakura.seriko.alignmenttodesktop", "bottom")]);
        let cfg = build_placement_config(&ghost, &shell);
        assert_eq!(cfg.scopes[&0].alignment, Alignment::Bottom);

        // ghost スコープ別 bottom ＜ shell 全体 free → Free
        let ghost = kv(&[("sakura.seriko.alignmenttodesktop", "bottom")]);
        let shell = kv(&[("seriko.alignmenttodesktop", "free")]);
        let cfg = build_placement_config(&ghost, &shell);
        assert_eq!(cfg.scopes[&0].alignment, Alignment::Free);
    }

    /// `default_x` はスコープ別キーのみの 2 層カスケード（ghost ＜ shell）。
    /// 存在有無 2^2=4 全パターン。
    #[test]
    fn default_x_two_layer_cascade_all_patterns() {
        for mask in 0u32..4 {
            let mut ghost = BTreeMap::new();
            let mut shell = BTreeMap::new();
            if mask & 1 != 0 {
                ghost.insert("sakura.defaultx".into(), "10".into());
            }
            if mask & 2 != 0 {
                shell.insert("sakura.defaultx".into(), "20".into());
            }
            let cfg = build_placement_config(&ghost, &shell);
            let expected = if mask & 2 != 0 {
                base(20)
            } else if mask & 1 != 0 {
                base(10)
            } else {
                None
            };
            assert_eq!(cfg.scopes[&0].default_x, expected, "mask={mask:02b}");
        }
    }

    /// `balloon.alignment` も 2 層カスケード（shell が ghost に勝つ）。
    #[test]
    fn balloon_alignment_two_layer_cascade() {
        let ghost = kv(&[("sakura.balloon.alignment", "left")]);
        let shell = kv(&[("sakura.balloon.alignment", "right")]);
        let cfg = build_placement_config(&ghost, &shell);
        assert_eq!(cfg.scopes[&0].balloon_alignment, BalloonSide::Right);

        // ghost 側のみでも拾う（既定の Left と違う値で、ghost の層を読まない形を赤にする）
        let ghost_only = kv(&[("sakura.balloon.alignment", "right")]);
        let cfg = build_placement_config(&ghost_only, &empty());
        assert_eq!(cfg.scopes[&0].balloon_alignment, BalloonSide::Right);

        // 未指定は既定 Left
        let cfg = build_placement_config(&empty(), &empty());
        assert_eq!(cfg.scopes[&0].balloon_alignment, BalloonSide::Left);

        // 正典の 3 値目 `none`（自動調整）は未知値へ落ちない
        let cfg = build_placement_config(&empty(), &kv(&[("kero.balloon.alignment", "none")]));
        assert_eq!(cfg.scopes[&1].balloon_alignment, BalloonSide::Auto);
    }

    /// `balloon.alignment` の値は大文字小文字を区別しない（`Right`・`NONE`・`LEFT`）。
    /// 知らない値の警告は書かれたままの値を載せる。
    #[test]
    fn balloon_alignment_ignores_case() {
        for (raw, expected) in [
            ("Right", BalloonSide::Right),
            ("NONE", BalloonSide::Auto),
            ("LEFT", BalloonSide::Left),
        ] {
            let shell = kv(&[("sakura.balloon.alignment", raw)]);
            let (cfg, events) =
                log_capture_kit::capture(|| build_placement_config(&empty(), &shell));
            assert_eq!(cfg.scopes[&0].balloon_alignment, expected, "{raw}");
            assert!(events.is_empty(), "{raw}: {events:?}");
        }
        let shell = kv(&[("sakura.balloon.alignment", "Center")]);
        let (_, events) = log_capture_kit::capture(|| build_placement_config(&empty(), &shell));
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0].field("value"), Some(r#""Center""#));
    }

    // ------------------------------------------------------------------
    // 両表記寛容（defaultx⇔defaultleft／defaulty⇔defaulttop）と優先順位
    // ------------------------------------------------------------------

    /// `defaultleft` 単独は X スロットへ、`defaulttop` 単独は Y スロットへ受理する。
    #[test]
    fn variant_notation_alone_is_accepted() {
        let shell = kv(&[("sakura.defaultleft", "42"), ("sakura.defaulttop", "24")]);
        let cfg = build_placement_config(&empty(), &shell);
        assert_eq!(cfg.scopes[&0].default_x, edge(42));
        assert_eq!(cfg.scopes[&0].default_y, edge(24));
    }

    /// 同層競合時は `defaultx` が `defaultleft` に勝つ。
    #[test]
    fn defaultx_wins_over_defaultleft_same_layer() {
        let shell = kv(&[("sakura.defaultx", "1"), ("sakura.defaultleft", "2")]);
        let cfg = build_placement_config(&empty(), &shell);
        assert_eq!(cfg.scopes[&0].default_x, base(1));
    }

    /// 同層競合時は `defaulty` が `defaulttop` に勝つ。
    #[test]
    fn defaulty_wins_over_defaulttop_same_layer() {
        let shell = kv(&[("sakura.defaulty", "3"), ("sakura.defaulttop", "4")]);
        let cfg = build_placement_config(&empty(), &shell);
        assert_eq!(cfg.scopes[&0].default_y, base(3));
    }

    /// 層が違えば表記より層が勝つ（shell の `defaultleft` ＞ ghost の `defaultx`）。
    #[test]
    fn layer_beats_notation() {
        let ghost = kv(&[("sakura.defaultx", "5")]);
        let shell = kv(&[("sakura.defaultleft", "7")]);
        let cfg = build_placement_config(&ghost, &shell);
        assert_eq!(cfg.scopes[&0].default_x, edge(7));
    }

    /// 別綴 `alignmentondesktop` を寛容受理し、同層に正典綴があれば正典側が勝つ。
    #[test]
    fn alignmentondesktop_spelling_variant() {
        let shell = kv(&[("seriko.alignmentondesktop", "free")]);
        let cfg = build_placement_config(&empty(), &shell);
        assert_eq!(cfg.scopes[&0].alignment, Alignment::Free);

        let shell = kv(&[
            ("seriko.alignmenttodesktop", "bottom"),
            ("seriko.alignmentondesktop", "free"),
        ]);
        let cfg = build_placement_config(&empty(), &shell);
        assert_eq!(cfg.scopes[&0].alignment, Alignment::Bottom);
    }

    /// `char0.`/`char1.` は `sakura.`/`kero.` の de-facto 別名として同スロットへ
    /// 寛容受理し、正典キーと衝突時は正典側が優先される。
    #[test]
    fn char0_char1_prefix_aliases() {
        // char0.defaultx 単独 → scope0 の X へ
        let shell = kv(&[("char0.defaultx", "11"), ("kero.defaultx", "0")]);
        let cfg = build_placement_config(&empty(), &shell);
        assert_eq!(cfg.scopes[&0].default_x, base(11));

        // 正典 sakura.defaultx が char0.defaultx に勝つ
        let shell = kv(&[
            ("sakura.defaultx", "1"),
            ("char0.defaultx", "9"),
            ("kero.defaultx", "0"),
        ]);
        let cfg = build_placement_config(&empty(), &shell);
        assert_eq!(cfg.scopes[&0].default_x, base(1));

        // char1.defaulty は scope1（kero）の Y スロットへ（kero.* で scope1 検出済み）
        let shell = kv(&[("kero.defaultx", "0"), ("char1.defaulty", "13")]);
        let cfg = build_placement_config(&empty(), &shell);
        assert_eq!(cfg.scopes[&1].default_y, base(13));

        // 正典 kero.defaulty が char1.defaulty に勝つ
        let shell = kv(&[("kero.defaulty", "2"), ("char1.defaulty", "8")]);
        let cfg = build_placement_config(&empty(), &shell);
        assert_eq!(cfg.scopes[&1].default_y, base(2));
    }

    /// 読めない値（未知の `balloon.alignment`・数値でない `defaultx`／`defaulty`）は
    /// パニックせず、1 つにつき `warn!` を 1 件ずつ出し、値は既定（Left・None）になる。
    #[test]
    fn unreadable_values_warn_once_each_and_fall_back() {
        let shell = kv(&[
            ("sakura.balloon.alignment", "center"),
            ("sakura.defaultx", "abc"),
            ("sakura.defaulty", "12.5"),
        ]);
        let (cfg, events) = log_capture_kit::capture(|| build_placement_config(&empty(), &shell));
        assert_eq!(cfg.scopes[&0].balloon_alignment, BalloonSide::Left);
        assert_eq!(cfg.scopes[&0].default_x, None);
        assert_eq!(cfg.scopes[&0].default_y, None);
        let count = |needle: &str| {
            events
                .iter()
                .filter(|e| e.message().contains(needle))
                .count()
        };
        assert_eq!(count("balloon.alignment の未知値"), 1, "{events:?}");
        assert_eq!(count("既定位置の値を読めない"), 2, "{events:?}");
    }

    // ------------------------------------------------------------------
    // スコープ検出シグナル
    // ------------------------------------------------------------------

    /// 信号なしでは scope0 のみ常設。
    #[test]
    fn no_signal_yields_scope0_only() {
        let cfg = build_placement_config(&empty(), &empty());
        assert_eq!(cfg.scopes.keys().copied().collect::<Vec<_>>(), vec![0]);
    }

    /// ghost `kero.name` で scope1 が生える。
    #[test]
    fn ghost_kero_name_adds_scope1() {
        let ghost = kv(&[("kero.name", "エモ")]);
        let cfg = build_placement_config(&ghost, &empty());
        assert_eq!(cfg.scopes.keys().copied().collect::<Vec<_>>(), vec![0, 1]);
    }

    /// shell の `kero.` 接頭キー存在でも scope1 が生える。
    #[test]
    fn shell_kero_prefix_adds_scope1() {
        let shell = kv(&[("kero.balloon.alignment", "right")]);
        let cfg = build_placement_config(&empty(), &shell);
        assert_eq!(cfg.scopes.keys().copied().collect::<Vec<_>>(), vec![0, 1]);
    }

    /// `char{n}.`（n≥2）キーは ghost/shell どちら側でも scope n を足し、その段の値を読む。
    #[test]
    fn char_n_prefix_adds_scope_n() {
        let ghost = kv(&[("kero.name", "エモ"), ("char2.name", "三人目")]);
        let shell = kv(&[("char3.defaultx", "7")]);
        let cfg = build_placement_config(&ghost, &shell);
        assert_eq!(
            cfg.scopes.keys().copied().collect::<Vec<_>>(),
            vec![0, 1, 2, 3]
        );
        assert_eq!(cfg.scopes[&3].default_x, base(7));
    }

    /// `charset` キーは `char{n}.` 検出に誤マッチしない。
    /// `char0.`/`char1.`（別名）はスコープ検出シグナルではない（kero 信号のみ）。
    #[test]
    fn detection_rejects_non_signals() {
        let shell = kv(&[("charset", "UTF-8"), ("char1.defaultx", "0")]);
        let cfg = build_placement_config(&empty(), &shell);
        assert_eq!(cfg.scopes.keys().copied().collect::<Vec<_>>(), vec![0]);
    }

    // ------------------------------------------------------------------
    // emo2 実測 KV 固定（正典表検証行の檻）
    // ------------------------------------------------------------------

    /// emo2 実測 descript 相当の入力（`parse_kv` 実出力形）から
    /// `{0: bottom/defaultx 0/balloon left, 1: bottom/defaultx 0/balloon right}` を得る。
    /// あわせてデモ由来の固定座標定数（(400,200)/(335,0) 等）が構成のどの数値
    /// スロットにも現れないことを固定する（本モジュールは KV の純粋転記であり、
    /// 入力に無い数値は出力に出現し得ない）。
    #[test]
    fn emo2_actual_kv_pins_canonical_result() {
        // emo2 ghost/master/descript.txt の配置関連部分（実測・配置系キーなし＋kero.name）
        let ghost_kv = areka_parsers::kv::parse_kv(
            "charset,UTF-8\n\
             type,ghost\n\
             name,えも？？\n\
             sakura.name,むらさき\n\
             kero.name,エモ\n\
             shiori,pasta.dll\n",
        );
        // emo2 shell/master/descript.txt の配置関連部分（実測）
        let shell_kv = areka_parsers::kv::parse_kv(
            "charset,UTF-8\n\
             type,shell\n\
             name,「コンフィズリー」＆「City-Pop'n」\n\
             seriko.use_self_alpha,1\n\
             seriko.alignmenttodesktop,bottom\n\
             sakura.defaultx,0\n\
             kero.defaultx,0\n\
             sakura.balloon.alignment,left\n\
             kero.balloon.alignment,right\n\
             sakura.bindgroup1100.name,腕,伸び\n\
             sakura.menu,auto\n",
        );

        let cfg = build_placement_config(&ghost_kv, &shell_kv);

        assert_eq!(cfg.scopes.keys().copied().collect::<Vec<_>>(), vec![0, 1]);

        let s0 = &cfg.scopes[&0];
        assert_eq!(s0.alignment, Alignment::Bottom);
        assert_eq!(s0.default_x, base(0));
        assert_eq!(s0.default_y, None);
        assert_eq!(s0.balloon_alignment, BalloonSide::Left);
        assert_eq!(s0.balloon_offset, None);

        let s1 = &cfg.scopes[&1];
        assert_eq!(s1.alignment, Alignment::Bottom);
        assert_eq!(s1.default_x, base(0));
        assert_eq!(s1.default_y, None);
        assert_eq!(s1.balloon_alignment, BalloonSide::Right);
        assert_eq!(s1.balloon_offset, None);
    }

    // ------------------------------------------------------------------
    // zorder/sticky の raw 転記シーム
    // ------------------------------------------------------------------

    /// shell の `seriko.zorder`／`seriko.sticky-window` を
    /// 生文字列のまま転記する（解釈は転記の先が行う）。値中のカンマも保持。
    #[test]
    fn seam_fields_raw_transcription() {
        let shell_kv = areka_parsers::kv::parse_kv(
            "seriko.zorder,1,0\n\
             seriko.sticky-window,0,1\n",
        );
        let cfg = build_placement_config(&empty(), &shell_kv);
        assert_eq!(cfg.zorder_raw.as_deref(), Some("1,0"));
        assert_eq!(cfg.sticky_window_raw.as_deref(), Some("0,1"));
    }

    /// 未指定なら None。ghost 側の同名キーは転記対象でない（所在は shell descript）。
    #[test]
    fn seam_fields_absent_and_shell_only() {
        let ghost = kv(&[("seriko.zorder", "1"), ("seriko.sticky-window", "0,1")]);
        let cfg = build_placement_config(&ghost, &empty());
        assert_eq!(cfg.zorder_raw, None);
        assert_eq!(cfg.sticky_window_raw, None);
    }

    /// `balloon.offsetx`／`offsety` は軸ごとに決まる。片方だけなら書かれた軸を使い、
    /// 書かれない軸は 0（標準の位置）。どちらも無ければ None。
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#sakura.balloon.offsetx_2c_5ea7_6a19:1
    /// 「X座標とY座標はそれぞれ独立に決まる。」
    #[test]
    fn balloon_offset_axes_are_independent() {
        let offset = |pairs: &[(&str, &str)]| {
            build_placement_config(&empty(), &kv(pairs)).scopes[&0].balloon_offset
        };
        assert_eq!(
            offset(&[
                ("sakura.balloon.offsetx", "30"),
                ("sakura.balloon.offsety", "-5"),
            ]),
            Some((30, -5))
        );
        assert_eq!(offset(&[("sakura.balloon.offsetx", "30")]), Some((30, 0)));
        assert_eq!(offset(&[("sakura.balloon.offsety", "-5")]), Some((0, -5)));
        assert_eq!(offset(&[("sakura.defaultx", "1")]), None);
    }
}
