//! ゴーストへ運ぶ見出し（`X-MCP-PassThru-*` など）の組と、その検査、組つきのイベント。

use areka_shiori_client::pass_thru::{MCP_PASS_THRU, has_prefix};

use crate::request_origin::RequestOrigin;
use crate::sstp::{LINE_BREAKERS, validate_notify};

/// 1 つの経路の頭と、検査を通った組。[`Self::new`] だけが作る（欄は公開しない）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassThru {
    prefix: &'static str,
    headers: Vec<(String, String)>,
}

/// 組を断る理由（名前は渡された綴りのまま）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairError {
    /// 名前が空、または空白・`:`・制御文字・ASCII の外の文字を含む。
    UnusableName(String),
    /// 名前が、付けるはずの頭で始まっている。
    HasPrefix(String),
    /// 大文字と小文字の違いを除いて同じ名前が在る（先の名前・後の名前）。
    Duplicate(String, String),
    /// この名前の値に CR・LF・NUL が在る。
    LineBreak(String),
}

impl PassThru {
    /// 名前の後半と値の組を渡された順に検査し、名前に頭を付ける。最初の誤りを返し、値は書き換えない。
    pub fn new(prefix: &'static str, pairs: Vec<(String, String)>) -> Result<Self, PairError> {
        let mut headers: Vec<(String, String)> = Vec::with_capacity(pairs.len());
        for (name, value) in pairs {
            if name.is_empty() || !name.bytes().all(|b| b.is_ascii_graphic() && b != b':') {
                return Err(PairError::UnusableName(name));
            }
            if has_prefix(&name, prefix) {
                return Err(PairError::HasPrefix(name));
            }
            let earlier = headers
                .iter()
                .map(|(full, _)| &full[prefix.len()..])
                .find(|earlier| earlier.eq_ignore_ascii_case(&name));
            if let Some(earlier) = earlier {
                return Err(PairError::Duplicate(earlier.to_owned(), name));
            }
            if value.contains(LINE_BREAKERS) {
                return Err(PairError::LineBreak(name));
            }
            headers.push((format!("{prefix}{name}"), value));
        }
        Ok(Self { prefix, headers })
    }

    /// MCP の経路の頭で [`Self::new`] を呼ぶ。
    pub fn mcp(pairs: Vec<(String, String)>) -> Result<Self, PairError> {
        Self::new(MCP_PASS_THRU, pairs)
    }

    /// この組の経路の頭。
    #[must_use]
    pub fn prefix(&self) -> &'static str {
        self.prefix
    }

    /// 要求に書く名前の全体と値（渡された順）。
    #[must_use]
    pub fn headers(&self) -> &[(String, String)] {
        &self.headers
    }
}

/// 組つきのイベントの名前・出どころ・組（[`crate::msg::EventId::PassThru`] の中身）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassThruId {
    pub name: String,
    pub origin: RequestOrigin,
    pub pass_thru: PassThru,
}

impl PassThruId {
    /// 送出の檻が使う最後の守り: 名前が空でなく、名前・Reference・組のどれにも行を切る字が無い。
    pub(crate) fn is_sendable(&self, references: &[String]) -> bool {
        validate_notify(&self.name, references).is_ok()
            && !self
                .pass_thru
                .headers
                .iter()
                .any(|(name, value)| name.contains(LINE_BREAKERS) || value.contains(LINE_BREAKERS))
    }
}

/// 組つきの往復の応答から読んだ事実。SHIORI の回り役が書き、kanade の殻が取り出す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnswerFacts {
    /// 応答が読めた。`status` は応答の番号（SHIORI4 の負の状態ではその負の数）、`headers` は
    /// 要求と同じ経路の見出し（現れた順）。
    Answered {
        status: i32,
        headers: Vec<(String, String)>,
        is_error: bool,
    },
    /// 応答の状態の番号が読めない。
    Unreadable,
}

#[cfg(test)]
#[path = "pass_thru_tests.rs"]
mod tests;
