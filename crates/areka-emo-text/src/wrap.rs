//! # wrap — budoux_newline 宣言の折返しモード解釈（純粋層）
//!
//! balloon descript の `budoux_newline` 転記値（2層マージ後勝ち解決済み・生文字列）を
//! `WrapMode`（`CharByChar`／`BudouxWordWrap`）へ解決する。
//! 受理値は bool 2 値（ON＝`1`/`true`・OFF＝`0`/`false`）に閉じるが、解決結果型は将来の
//! ワードラップ戦略名（禁則強化・欧文ハイフネーション等）を variant 追加で第一級化しうる
//! enum シームとする。
//!
//! `writing.rs` の `WritingMode::resolve` と同一姿勢: 欠落/OFF は正常系（ログなし）、
//! 未知値は値を含む `warn!` ＋ OFF フォールバック（縮退継続・log-first）。
//!
//! `line_break`（禁則の強さ）と `hanging_punctuation`（句読点のぶら下げ）の生の値も、同じ姿勢で
//! [`Typesetting`] へ解決する。読めない値の警告は解決でなく `note_typesetting_declarations` が書く。
//!
//! **層規律**: 純粋層——`windows` 系 crate への依存を一切持たない（決定論檻）。

use areka_parsers::balloon::BalloonModel;

/// `budoux_newline` の ON 受理値（`1`）。
const VALUE_ON_ONE: &str = "1";
/// `budoux_newline` の ON 受理値（`true`）。
const VALUE_ON_TRUE: &str = "true";
/// `budoux_newline` の OFF 受理値（`0`）。
const VALUE_OFF_ZERO: &str = "0";
/// `budoux_newline` の OFF 受理値（`false`）。
const VALUE_OFF_FALSE: &str = "false";

/// `budoux_newline` 宣言の解決結果（折返しモード・将来の戦略名第一級化シーム）。
///
/// 受理語彙は bool 2 値だが、型は将来のワードラップ戦略名（禁則強化・欧文
/// ハイフネーション等）を variant 追加で第一級化しうる enum とする。折返し計画
/// （`WrapPlan`）への写像は layout 層の領分。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum WrapMode {
    /// 従来の文字単位折返し（既定・キー無し/`0`/`false`/未知値フォールバック）。
    #[default]
    CharByChar,
    /// budoux 分かち書き境界ワードラップ（`1`/`true`）。
    BudouxWordWrap,
}

impl WrapMode {
    /// `BalloonModel` の転記値（2層マージ後勝ち解決済み）から有効値を解釈する。
    ///
    /// - マーカー無し（`None`）／`0`／`false` → [`CharByChar`](Self::CharByChar)
    ///   （正常系につきログなし）。
    /// - `1`／`true` → [`BudouxWordWrap`](Self::BudouxWordWrap)。
    /// - 未知の値 → `warn!`（値を含む）＋ [`CharByChar`](Self::CharByChar) へ
    ///   フォールバック（縮退継続）。
    /// - 語彙は完全一致（trim は parser の kv 層で済んでいる前提）。`TRUE`／`on`／
    ///   空文字等は未知値扱い。
    pub fn resolve(model: &BalloonModel) -> WrapMode {
        match model.budoux_newline() {
            None => WrapMode::CharByChar,
            Some(VALUE_OFF_ZERO) | Some(VALUE_OFF_FALSE) => WrapMode::CharByChar,
            Some(VALUE_ON_ONE) | Some(VALUE_ON_TRUE) => WrapMode::BudouxWordWrap,
            Some(unknown) => {
                tracing::warn!(
                    value = unknown,
                    "未知の budoux_newline 値のため OFF（文字単位折返し）へフォールバックする（受理語彙: 1 / true / 0 / false）"
                );
                WrapMode::CharByChar
            }
        }
    }
}

/// 禁則の強さ（バルーンのキー `line_break`）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LineBreakRule {
    /// どこでも切る（既定）。
    #[default]
    Anywhere,
    /// ゆるい禁則。
    Loose,
    /// 普通の禁則。
    Normal,
    /// 厳しい禁則。
    Strict,
}

/// 句読点のぶら下げ（バルーンのキー `hanging_punctuation`）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum HangingPunctuation {
    /// ぶら下げない（既定）。
    #[default]
    None,
    /// 行末の句読点を折り返し基準の外へ出す。
    AllowEnd,
}

/// 行の組み方の 2 つの設定。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Typesetting {
    /// 禁則の強さ。
    pub line_break: LineBreakRule,
    /// 句読点のぶら下げ。
    pub hanging: HangingPunctuation,
}

impl Typesetting {
    /// 2 キーの生の値を解く（小文字の完全一致・読めない値は既定・記録しない）。
    pub fn resolve(model: &BalloonModel) -> Typesetting {
        Typesetting {
            line_break: model
                .line_break_raw()
                .and_then(line_break_of)
                .unwrap_or_default(),
            hanging: model
                .hanging_punctuation_raw()
                .and_then(hanging_of)
                .unwrap_or_default(),
        }
    }

    /// どちらの設定も既定か。
    pub fn is_default(self) -> bool {
        self == Typesetting::default()
    }
}

fn line_break_of(raw: &str) -> Option<LineBreakRule> {
    match raw {
        "anywhere" => Some(LineBreakRule::Anywhere),
        "loose" => Some(LineBreakRule::Loose),
        "normal" => Some(LineBreakRule::Normal),
        "strict" => Some(LineBreakRule::Strict),
        _ => None,
    }
}

fn hanging_of(raw: &str) -> Option<HangingPunctuation> {
    match raw {
        "none" => Some(HangingPunctuation::None),
        "allow-end" => Some(HangingPunctuation::AllowEnd),
        _ => None,
    }
}

/// 行の組み方の宣言の生の値（前の装着・再追従の宣言と比べるため）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TypesettingDecl {
    line_break: Option<String>,
    hanging_punctuation: Option<String>,
}

impl TypesettingDecl {
    /// 2 層マージ済み `BalloonModel` の 2 キーの生の値を写し取る。
    pub(crate) fn of(model: &BalloonModel) -> TypesettingDecl {
        TypesettingDecl {
            line_break: model.line_break_raw().map(str::to_owned),
            hanging_punctuation: model.hanging_punctuation_raw().map(str::to_owned),
        }
    }
}

/// 読めない値を、キーごとに「前が無いか、生の値が前と違う」ときだけ 1 件知らせる。
#[cfg_attr(not(test), expect(dead_code, reason = "登録口への結線がまだ無い"))]
pub(crate) fn note_typesetting_declarations(
    model: &BalloonModel,
    previous: Option<&TypesettingDecl>,
) {
    let current = TypesettingDecl::of(model);
    if previous.is_none_or(|p| p.line_break != current.line_break)
        && let Some(value) = current.line_break.as_deref()
        && line_break_of(value).is_none()
    {
        tracing::warn!(
            value,
            "未知の line_break 値のため anywhere として扱う（受理語彙: anywhere / loose / normal / strict）"
        );
    }
    if previous.is_none_or(|p| p.hanging_punctuation != current.hanging_punctuation)
        && let Some(value) = current.hanging_punctuation.as_deref()
        && hanging_of(value).is_none()
    {
        tracing::warn!(
            value,
            "未知の hanging_punctuation 値のため none として扱う（受理語彙: none / allow-end）"
        );
    }
}

#[cfg(test)]
mod tests {

    use areka_parsers::balloon::{
        BalloonModel, Font, FontColor, Origin, ValidRect, WindowPosition, WordWrapPoint,
    };
    use log_capture_kit::count_levels;

    use super::WrapMode;

    /// テスト用 BalloonModel 生成ヘルパ（budoux_newline 以外は全成分未指定）。
    /// `budoux_newline` は `BalloonModel::new` の最終位置引数（writing_mode の次）。
    fn model(budoux_newline: Option<&str>) -> BalloonModel {
        BalloonModel::new(
            WindowPosition::new(None, None),
            Origin::new(None, None),
            WordWrapPoint::new(None, None),
            ValidRect::new(None, None, None, None),
            Font::new(None, None, FontColor::new(None, None, None)),
            None, // writing_mode
            budoux_newline.map(str::to_owned),
        )
    }

    /// resolve を共有のログ捕捉窓の中で実行し、（解決結果, WARN 件数）を返す。
    ///
    /// 件数の集計は硬化機構の唯一の定義元 `log-capture-kit` の [`count_levels`] に委ねる。
    fn resolve_counting_warns(budoux_newline: Option<&str>) -> (WrapMode, usize) {
        let (mode, counts) = count_levels(|| WrapMode::resolve(&model(budoux_newline)));
        (mode, counts.warn)
    }

    // ── 1/true → ON（分かち書きワードラップ）・warn なし ──

    #[test]
    fn one_resolves_to_budoux_word_wrap() {
        let (mode, warns) = resolve_counting_warns(Some("1"));
        assert_eq!(mode, WrapMode::BudouxWordWrap);
        assert_eq!(warns, 0, "`1` は warn なしで ON 受理される");
    }

    #[test]
    fn true_resolves_to_budoux_word_wrap() {
        let (mode, warns) = resolve_counting_warns(Some("true"));
        assert_eq!(mode, WrapMode::BudouxWordWrap);
        assert_eq!(warns, 0, "`true` は warn なしで ON 受理される");
    }

    // ── 欠落/0/false → OFF（文字単位折返し・正常系・ログなし） ──

    #[test]
    fn missing_marker_defaults_to_char_by_char() {
        let (mode, warns) = resolve_counting_warns(None);
        assert_eq!(mode, WrapMode::CharByChar);
        // 未指定は正常系（既存ゴースト無害）——warn は記録しない。
        assert_eq!(warns, 0);
    }

    #[test]
    fn zero_resolves_to_char_by_char_without_warn() {
        let (mode, warns) = resolve_counting_warns(Some("0"));
        assert_eq!(mode, WrapMode::CharByChar);
        assert_eq!(warns, 0, "`0` は明示 OFF・正常系につき warn なし");
    }

    #[test]
    fn false_resolves_to_char_by_char_without_warn() {
        let (mode, warns) = resolve_counting_warns(Some("false"));
        assert_eq!(mode, WrapMode::CharByChar);
        assert_eq!(warns, 0, "`false` は明示 OFF・正常系につき warn なし");
    }

    // ── 受理語彙以外 → warn ログ 1 回＋OFF フォールバック ──

    /// 完全一致のみ受理（trim は kv 層済み）——大文字形・別綴り・空白・空文字は未知値扱い。
    #[test]
    fn unknown_values_fall_back_to_char_by_char_with_single_warn() {
        for value in ["TRUE", "on", "2", " 1", ""] {
            let (mode, warns) = resolve_counting_warns(Some(value));
            assert_eq!(
                mode,
                WrapMode::CharByChar,
                "value {value:?} は OFF（文字単位折返し）へフォールバックする"
            );
            assert_eq!(warns, 1, "value {value:?} はちょうど 1 回 warn を記録する");
        }
    }

    // ── 型の Default・決定論 ──

    /// 型の Default も文字単位折返し（`#[default]` と一致）。
    #[test]
    fn wrap_mode_default_is_char_by_char() {
        assert_eq!(WrapMode::default(), WrapMode::CharByChar);
    }

    // ── 2層マージ後の転記値を読むだけ（マージ済み単一値で解決） ──

    /// 2層マージは balloon-parse 側で解決済み——本層は `parse` が転記した後勝ち単一値を
    /// 読むだけで、画像別上書きの結果がそのまま有効値になる。
    #[test]
    fn resolves_from_two_layer_merged_transcription() {
        use areka_parsers::balloon::parse;
        use std::collections::BTreeMap;

        let descript: BTreeMap<String, String> =
            [("budoux_newline".to_owned(), "0".to_owned())].into();
        let image: BTreeMap<String, String> =
            [("budoux_newline".to_owned(), "1".to_owned())].into();
        let merged = parse(&descript, Some(&image));
        assert_eq!(WrapMode::resolve(&merged), WrapMode::BudouxWordWrap);
    }
}

#[cfg(test)]
mod typesetting_tests {
    use areka_parsers::balloon::{BalloonModel, parse_str};
    use log_capture_kit::{capture, count_levels};
    use tracing::Level;

    use super::{
        HangingPunctuation, LineBreakRule, Typesetting, TypesettingDecl,
        note_typesetting_declarations,
    };

    fn model(line_break: Option<&str>, hanging: Option<&str>) -> BalloonModel {
        parse_str("", None)
            .with_line_break_raw(line_break.map(str::to_owned))
            .with_hanging_punctuation_raw(hanging.map(str::to_owned))
    }

    fn resolve(line_break: Option<&str>, hanging: Option<&str>) -> Typesetting {
        let model = model(line_break, hanging);
        let (got, counts) = count_levels(|| Typesetting::resolve(&model));
        assert_eq!(counts.warn, 0, "解決は記録しない");
        got
    }

    /// 捕捉窓の中の WARN の（欄 `value`）の並び。
    fn noted(current: &BalloonModel, previous: Option<&BalloonModel>) -> Vec<String> {
        let previous = previous.map(TypesettingDecl::of);
        let (_, events) = capture(|| note_typesetting_declarations(current, previous.as_ref()));
        events
            .iter()
            .filter(|e| e.level == Level::WARN)
            .map(|e| e.field_str("value").expect("欄 value").to_owned())
            .collect()
    }

    #[test]
    fn accepted_values_resolve() {
        for (raw, rule) in [
            ("anywhere", LineBreakRule::Anywhere),
            ("loose", LineBreakRule::Loose),
            ("normal", LineBreakRule::Normal),
            ("strict", LineBreakRule::Strict),
        ] {
            assert_eq!(resolve(Some(raw), None).line_break, rule, "{raw}");
        }
        for (raw, hanging) in [
            ("none", HangingPunctuation::None),
            ("allow-end", HangingPunctuation::AllowEnd),
        ] {
            assert_eq!(resolve(None, Some(raw)).hanging, hanging, "{raw}");
        }
    }

    #[test]
    fn unwritten_and_unreadable_values_are_default() {
        assert!(resolve(None, None).is_default());
        for raw in ["Strict", "NORMAL", "", "auto", "first", "first allow-end"] {
            assert_eq!(
                resolve(Some(raw), Some(raw)),
                Typesetting::default(),
                "{raw}"
            );
        }
        for raw in ["Allow-End", "last", "force-end", "first,allow-end"] {
            assert_eq!(
                resolve(None, Some(raw)).hanging,
                HangingPunctuation::None,
                "{raw}"
            );
        }
    }

    #[test]
    fn either_key_leaves_the_default() {
        assert!(resolve(Some("anywhere"), Some("none")).is_default());
        assert!(!resolve(Some("loose"), None).is_default());
        assert!(!resolve(None, Some("allow-end")).is_default());
    }

    #[test]
    fn unreadable_values_warn_once_per_key_with_the_raw_value() {
        let broken = model(Some("auto"), Some("first allow-end"));
        assert_eq!(noted(&broken, None), ["auto", "first allow-end"]);
        assert_eq!(noted(&broken, Some(&broken)), [""; 0], "同じ値なら 0 件");
        let changed = model(Some(""), Some("first allow-end"));
        assert_eq!(noted(&changed, Some(&broken)), [""], "変わったキーだけ");
        assert_eq!(noted(&model(None, Some("First")), Some(&broken)), ["First"]);
    }

    #[test]
    fn unwritten_and_accepted_values_do_not_warn() {
        let broken = model(Some("auto"), Some("first"));
        for current in [model(None, None), model(Some("strict"), Some("allow-end"))] {
            assert_eq!(noted(&current, None), [""; 0]);
            assert_eq!(noted(&current, Some(&broken)), [""; 0]);
        }
    }
}
