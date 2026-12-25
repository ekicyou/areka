//! この道具の失敗の型。

/// この道具の失敗。文は英語で、パスは非 ASCII を含みうるので出す側が `to_ascii` を通す。
#[derive(Debug, thiserror::Error)]
pub enum SurveyError {
    /// `cargo metadata` の失敗。
    #[error("cargo metadata failed: {detail}")]
    Metadata { detail: String },
    /// 読めないソース（全部）。
    #[error("{}", one_per_line(.0))]
    Sources(Vec<SourceFault>),
    /// 通常の内部依存の輪。
    #[error("dependency cycle among crates: {}", .crates.join(", "))]
    DependencyCycle { crates: Vec<String> },
    /// 前の値のファイルの誤り。
    #[error("cannot use baseline {path}: {reason}")]
    Baseline { path: String, reason: String },
    /// 許す値の表の誤り（全部）。
    #[error("invalid limits table {path}:\n{}", .faults.join("\n"))]
    Limits { path: String, faults: Vec<String> },
    /// 細部のファイルを書けない。
    #[error("cannot write {path}: {reason}")]
    Write { path: String, reason: String },
    /// 標準出力に書けない。
    #[error("cannot write to standard output: {reason}")]
    Stdout { reason: String },
}

/// 読めないソース 1 件。
#[derive(Debug)]
pub struct SourceFault {
    pub path: String,
    pub line: Option<u32>,
    pub reason: SourceReason,
}

impl std::fmt::Display for SourceFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.path)?;
        if let Some(line) = self.line {
            write!(f, ":{line}")?;
        }
        write!(f, ": {}", self.reason)
    }
}

/// ソースを読めない理由。
#[derive(Debug, thiserror::Error)]
pub enum SourceReason {
    /// ファイルを開けない・読めない。
    #[error("cannot read: {0}")]
    Unreadable(String),
    /// UTF-8 でない。
    #[error("not valid UTF-8")]
    NotUtf8,
    /// かっこの対が合わない。
    #[error("unbalanced brackets")]
    Unbalanced,
    /// 閉じない文字列かコメント。
    #[error("unclosed literal or comment")]
    UnclosedLiteral,
    /// `mod` の指すファイルが無い。
    #[error("file not found for module {0}")]
    ModuleNotFound(String),
    /// `cfg_attr` の中の `path`。
    #[error("path inside cfg_attr is not supported")]
    PathInCfgAttr,
}

fn one_per_line(faults: &[SourceFault]) -> String {
    let lines: Vec<String> = faults.iter().map(ToString::to_string).collect();
    lines.join("\n")
}

#[cfg(test)]
#[path = "error_tests.rs"]
mod tests;
