//! 公開 facade（parse・parse_all・parse_files）— 1 回の字句分けから 8 つの結果と崩れを返す純粋関数。
//!
//! デコード済みの surfaces.txt 文字列を 1 回だけ字句に分け（`lexer::lex_with_lines`）、閉じたブレスの列を
//! 画像の読み手（`decode::decode_token` → `Shell`）・箱・描けない行・cursorブレス・tooltipブレス・キーフレームのブレスの転記へ 1 本の輪で渡し、
//! 字句の段の崩れと読みで飛ばした記述子（`decode::Reading`）を登場順の `ShellIssue` へ集める。
//! 文面が複数なら、字句の状態・行の番号・新旧の書式の判定は文面ごと、ほかの列と範囲の幅の合計は通しで 1 つ。
//! 状態も I/O も持たず、記録も出さない（記録は読み込む側・依存方向 `model ← lexer ← decode ← parse`）。
//!
//! 契約:
//! - 空入力 → 空 `Shell`（surfaces/appends/aliases すべて空）。
//! - `Result` を返さない（常に `Shell` を返す・subset 外/不正入力は部分認識で吸収）。
//! - 同一入力 → 同一出力の純粋・決定的関数（副作用なし・host 非依存）。
//! - パニックしない（局所吸収・全域継続）。

use super::boxes::{BoxDefinition, transcribe_block};
use super::cursor::{CursorBrace, cursor_brace};
use super::decode::{Reading, decode_token, empty_shell};
use super::keyframe_lines::{KeyframeBlock, KeyframeText, keyframe_block, keyframe_brace};
use super::lender::LentText;
use super::lexer::{Token, lex_with_lines};
use super::model::{Shell, ShellIssue, SortOrder};
use super::tooltip::{TooltipBrace, tooltip_brace};
use super::undrawn::{ElementLine, undrawn_lines};

/// 1 回の読みの結果（`parse_all`・`parse_files`）。4 つの公開の読み手はこの射影。`I` は崩れ 1 件の形。
#[derive(Clone, Debug, PartialEq)]
pub struct ShellText<I = ShellIssue> {
    /// 画像の読み手の結果（`parse` と同じ）。
    pub shell: Shell,
    /// 箱に関わるブレスの転記（`parse_boxes` と同じ）。
    pub boxes: Vec<BoxDefinition>,
    /// 描けない element定義の行（`parse_undrawn_elements` と同じ）。
    pub undrawn: Vec<ElementLine>,
    /// 画像の element定義の行（原文のまま・見出しは展開しない・登場順）。
    pub image_elements: Vec<ElementLine>,
    /// cursorブレスの転記（`parse_cursor_braces` と同じ）。
    pub cursor_braces: Vec<CursorBrace>,
    /// tooltipブレスの転記（行は原文のまま・登場順）。
    pub tooltip_braces: Vec<TooltipBrace>,
    /// キーフレームのブレスと、サーフェスのブレスの参照・名前の行の転記（行の番号と原文つき・登場順）。
    pub keyframes: KeyframeText,
    /// 読みで飛ばした・区切り直した崩れ（登場順・使わない `animation-sort` は最後）。記録は読み込む側が出す。
    pub issues: Vec<I>,
    /// ほかのシェルから借りる書き方（断った書き方を含む）。記録は読み込む側が出す。
    pub lent: LentText,
}

/// 崩れと、それが在った文面の番号（渡した順・0 始まり）。
#[derive(Clone, Debug, PartialEq)]
pub struct FileIssue {
    pub file: usize,
    pub issue: ShellIssue,
}

/// デコード済み surfaces.txt 文字列を 1 回だけ字句に分け、8 つの結果と崩れを返す純粋関数（失敗しない）。
///
/// 文面 1 つの `parse_files` から、崩れの番号を外したもの。
pub fn parse_all(input: &str) -> ShellText {
    let text = parse_files([input]);
    ShellText {
        shell: text.shell,
        boxes: text.boxes,
        undrawn: text.undrawn,
        image_elements: text.image_elements,
        cursor_braces: text.cursor_braces,
        tooltip_braces: text.tooltip_braces,
        keyframes: text.keyframes,
        issues: text.issues.into_iter().map(|found| found.issue).collect(),
        lent: text.lent,
    }
}

/// デコード済みの文面を渡した順に読み、1 つのシェルにまとめる純粋関数（失敗しない）。
pub fn parse_files<'a>(texts: impl IntoIterator<Item = &'a str>) -> ShellText<FileIssue> {
    let mut shell = empty_shell();
    // 画像の側の読み（崩れは返す）と、同じ上限で見出しを読む箱の側の読み（崩れは捨てる＝記録は 1 回）。
    let mut reading = Reading::with_lent();
    let mut box_reading = Reading::default();
    let mut boxes = Vec::new();
    let mut undrawn = Vec::new();
    let mut image_elements = Vec::new();
    let mut cursor_braces = Vec::new();
    let mut tooltip_braces = Vec::new();
    let mut keyframes = KeyframeText::default();
    let mut issues = Vec::new();
    // `animation-sort` を書いた文面の番号と、その効く順が `ascend` か（空・知らない値は `descend`）。
    let mut sorts = Vec::new();
    for (file, input) in texts.into_iter().enumerate() {
        reading.file = file;
        let (tokens, brace_lines) = lex_with_lines(input);
        let mut brace_lines = brace_lines.iter();
        for token in &tokens {
            let (surfaces, appends) = (shell.surfaces.len(), shell.appends.len());
            decode_token(&mut shell, token, &mut reading);
            match token {
                Token::Brace { header, body } => {
                    boxes.extend(transcribe_block(header, body, &mut box_reading));
                    undrawn_lines(header, body, &mut undrawn, &mut image_elements);
                    cursor_braces.extend(cursor_brace(header, body));
                    if let Some(lines) = brace_lines.next() {
                        tooltip_braces.extend(tooltip_brace(header, lines));
                        keyframes.braces.extend(keyframe_brace(header, lines, file));
                        let (in_surfaces, in_appends) = (
                            shell.surfaces.len() > surfaces,
                            shell.appends.len() > appends,
                        );
                        if in_surfaces || in_appends {
                            let block = keyframe_block(header, body, lines, file, &mut keyframes);
                            if block != KeyframeBlock::default() {
                                if in_surfaces {
                                    keyframes.surfaces.insert(surfaces, block);
                                } else {
                                    keyframes.appends.insert(appends, block);
                                }
                            }
                        }
                    }
                }
                Token::TopLevel(_) => {}
                Token::Unclosed { heading, line } => {
                    reading.issues.push(ShellIssue::UnclosedAtEnd {
                        heading: heading.clone(),
                        line: *line,
                    })
                }
                Token::Reopened { heading, line } => {
                    reading.issues.push(ShellIssue::ClosedByNextBrace {
                        heading: heading.clone(),
                        line: *line,
                    })
                }
                Token::Stray { line } => {
                    reading.issues.push(ShellIssue::StrayBrace { line: *line })
                }
            }
        }
        if let Some(order) = &reading.animation_sort {
            sorts.push((file, *order == Some(SortOrder::Ascend)));
        }
        reading.finish();
        let found = reading.issues.drain(..);
        issues.extend(found.map(|issue| FileIssue { file, issue }));
    }
    let ascend = shell.animation_sort == Some(SortOrder::Ascend);
    let unused = sorts.into_iter().filter(|(_, order)| *order != ascend);
    issues.extend(unused.map(|(file, _)| FileIssue {
        file,
        issue: ShellIssue::OverriddenAnimationSort,
    }));
    ShellText {
        shell,
        boxes,
        undrawn,
        image_elements,
        cursor_braces,
        tooltip_braces,
        keyframes,
        issues,
        lent: reading.lent.unwrap_or_default(),
    }
}

/// デコード済み surfaces.txt 文字列を値まで正規化した `Shell` モデルへ変換する純粋関数。
///
/// `Result` を返さず常に `Shell` を返す。`parse_all` の射影。
/// `input` はデコード済み（charset 適用後の）文字列。空入力で空 `Shell`。
pub fn parse(input: &str) -> Shell {
    parse_all(input).shell
}
