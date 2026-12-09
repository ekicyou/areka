//! 旧 SERIKO 1.x の書式（`Ninterval`・`NpatternM`・`Noption`）の見分けと写し、新旧の行と版の宣言の控え。
//!
//! 旧書式かどうかはキーの形だけで決め、`version` の宣言は見ない。写した値は新しい書式の同じ中身と
//! 区別できない `Pattern` になる（ウェイトは 10 ミリ秒単位から換算）。

use super::decode::{Reading, field_i64, field_string, pattern_target};
use super::model::{DeclaredVersion, DrawMethod, Pattern, ShellIssue, SourceLine};
use super::pattern_wait::{WaitScale, read_wait};
use super::pattern_word::{PatternWord, pattern_word};

/// 旧書式のキーの 3 形。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LegacyKey {
    Interval { id: u32 },
    Pattern { id: u32, index: u32 },
    Option { id: u32 },
}

/// キーが数字で始まらなければ `None`（旧書式の候補でない）。数字で始まり 3 形のどれでもなければ `Some(Err(()))`。
pub(super) fn classify(key: &str) -> Option<Result<LegacyKey, ()>> {
    if !key.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let (number, rest) = key.split_at(key.find(|c: char| !c.is_ascii_digit()).unwrap_or(key.len()));
    let Ok(id) = number.parse::<u32>() else {
        return Some(Err(()));
    };
    Some(match rest {
        "interval" => Ok(LegacyKey::Interval { id }),
        "option" => Ok(LegacyKey::Option { id }),
        _ => rest
            .strip_prefix("pattern")
            .filter(|m| !m.is_empty() && m.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|m| m.parse::<u32>().ok())
            .map(|index| LegacyKey::Pattern { id, index })
            .ok_or(()),
    })
}

/// 旧書式の pattern定義 `NpatternM,ID,WAIT,METHOD,X,Y` を、新しい書式で書いた同じ中身の `Pattern` にする。
///
/// 呼び出しの 7 語は X の位置（欄 4）を相手の欄にし、座標は持たない（0）。
pub(super) fn pattern(index: u32, fields: &[String], reading: &mut Reading) -> Pattern {
    let method = field_string(fields, 3);
    let wait = read_wait(fields, 2, WaitScale::TenMillis, reading);
    match pattern_word(&method) {
        PatternWord::Start
        | PatternWord::Stop
        | PatternWord::AlternativeStart
        | PatternWord::AlternativeStop
        | PatternWord::ParallelStart
        | PatternWord::ParallelStop
        | PatternWord::Insert => {
            let (target, _) = pattern_target(fields, 4);
            Pattern {
                index,
                method: DrawMethod::new(method),
                surface_id: target.parse::<i64>().unwrap_or(0),
                target,
                wait,
                x: 0,
                y: 0,
            }
        }
        PatternWord::Draw | PatternWord::Move | PatternWord::Import => Pattern {
            index,
            method: DrawMethod::new(method),
            surface_id: field_i64(fields, 1),
            target: field_string(fields, 1),
            wait,
            x: field_i64(fields, 4),
            y: field_i64(fields, 5),
        },
    }
}

/// 1 回の読み込みの間の、最初に読めた旧書式・新しい書式の行と `version` の宣言（後の行が勝つ）。
#[derive(Default)]
pub(super) struct FormatSeen {
    legacy: Option<SourceLine>,
    modern: Option<SourceLine>,
    version: DeclaredVersion,
    unreadable_version: Option<String>,
}

impl FormatSeen {
    pub(super) fn saw_legacy(&mut self, heading: &str, fields: &[String]) {
        self.legacy
            .get_or_insert_with(|| source_line(heading, fields));
    }

    pub(super) fn saw_modern(&mut self, heading: &str, fields: &[String]) {
        self.modern
            .get_or_insert_with(|| source_line(heading, fields));
    }

    /// descript の `version,値` の行。0・1 以外は 0 として読み、原文を控える。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#version_2c_2a:1
    pub(super) fn declare(&mut self, fields: &[String]) {
        (self.version, self.unreadable_version) = match fields.get(1).map(|v| v.trim()) {
            Some("0") => (DeclaredVersion::Legacy, None),
            Some("1") => (DeclaredVersion::Modern, None),
            _ => (DeclaredVersion::Legacy, Some(fields.join(","))),
        };
    }

    /// 輪の後に 1 回: 読めない宣言 1 件・混在 1 件・食い違い 1 件まで。
    pub(super) fn finish(&self, issues: &mut Vec<ShellIssue>) {
        if let Some(text) = &self.unreadable_version {
            issues.push(ShellIssue::VersionUnreadable { text: text.clone() });
        }
        let declared = self.version;
        match (&self.legacy, &self.modern) {
            (Some(legacy), Some(modern)) => issues.push(ShellIssue::MixedFormats {
                declared,
                legacy: legacy.clone(),
                modern: modern.clone(),
            }),
            (Some(legacy), None) if declared == DeclaredVersion::Modern => {
                issues.push(ShellIssue::VersionMismatch {
                    declared,
                    line: legacy.clone(),
                })
            }
            (None, Some(modern)) if declared != DeclaredVersion::Modern => {
                issues.push(ShellIssue::VersionMismatch {
                    declared,
                    line: modern.clone(),
                })
            }
            _ => {}
        }
    }
}

fn source_line(heading: &str, fields: &[String]) -> SourceLine {
    SourceLine {
        heading: heading.to_string(),
        text: fields.join(","),
    }
}
