//! MAKOTO/2.0 の要求の組み立てと応答の読み。純粋・決定的（記録は呼び手が出す）。

use crate::charset::{Charset, CharsetPolicy};
use crate::shiori3::parse_response_with;

/// 符号化済みの `EXECUTE` の要求。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedExecute {
    /// 要求の全文。
    pub bytes: Vec<u8>,
    /// 台詞から除いた CR・LF・NUL の数。
    pub removed: usize,
}

/// 送る文字コードで表せない文字があった（数）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unencodable(pub usize);

/// 台詞を渡す `EXECUTE MAKOTO/2.0` の要求を組み立てる。
///
/// 台詞の CR・LF・NUL は除く。表せない文字が 1 つでもあれば、要求を作らない。
pub fn build_execute(
    sender: &str,
    script: &str,
    charset: Charset,
) -> Result<EncodedExecute, Unencodable> {
    let line = script.replace(['\r', '\n', '\0'], "");
    let request = format!(
        "EXECUTE MAKOTO/2.0\r\nSender: {sender}\r\nString: {line}\r\nCharset: {}\r\n\r\n",
        charset.name()
    );
    match charset.encode(&request) {
        (bytes, 0) => Ok(EncodedExecute {
            bytes: bytes.into_owned(),
            removed: script.len() - line.len(),
        }),
        (_, unencodable) => Err(Unencodable(unencodable)),
    }
}

/// 応答 1 つから決まる翻訳の結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MakotoOutcome {
    /// 200 の `String` の値（空もある）。
    Translated(String),
    /// 204（台詞を変えない）。
    NoContent,
    /// 使えない応答。
    Unusable(UnusableReason),
}

/// 応答を使えない理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnusableReason {
    /// 1 行目が `MAKOTO/` で始まらないか、状態の番号が無い。
    NotMakoto,
    /// 200 でも 204 でもない状態の番号。
    Status(u16),
    /// 200 だが `String` が無い。
    NoString,
}

/// 応答の結果と、文字コードの交渉へ渡す事実。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MakotoReply {
    /// 翻訳の結果。
    pub outcome: MakotoOutcome,
    /// 応答の `Charset` の生の値。`NotMakoto` のときは常に `None`。
    pub charset_header: Option<String>,
    /// 復号で代わりの文字への置き換えがあったか。`NotMakoto` のときは常に偽。
    pub decode_had_errors: bool,
}

/// 応答のバイト列を読む。失敗は [`MakotoOutcome::Unusable`] で表す。
#[must_use]
pub fn parse_reply(bytes: &[u8], policy: CharsetPolicy) -> MakotoReply {
    let parsed = bytes
        .starts_with(b"MAKOTO/")
        .then(|| parse_response_with(bytes, policy, "String").ok())
        .flatten();
    let Some(parsed) = parsed else {
        return MakotoReply {
            outcome: MakotoOutcome::Unusable(UnusableReason::NotMakoto),
            charset_header: None,
            decode_had_errors: false,
        };
    };
    let outcome = match parsed.status {
        200 => read_string(bytes, policy, parsed.charset_header.as_deref()).map_or(
            MakotoOutcome::Unusable(UnusableReason::NoString),
            MakotoOutcome::Translated,
        ),
        204 => MakotoOutcome::NoContent,
        status => MakotoOutcome::Unusable(UnusableReason::Status(status)),
    };
    MakotoReply {
        outcome,
        charset_header: parsed.charset_header,
        decode_had_errors: parsed.decode_had_errors,
    }
}

/// 最後の `String` の値。`parse_response_with` の値は台詞の先頭の空白が落ちているので読み直す。
fn read_string(
    bytes: &[u8],
    policy: CharsetPolicy,
    charset_header: Option<&str>,
) -> Option<String> {
    let charset = match policy {
        CharsetPolicy::Negotiate(sent) => charset_header
            .and_then(|label| Charset::for_label(label).ok())
            .unwrap_or(sent),
        CharsetPolicy::Force(forced) => forced,
    };
    let (text, _) = charset.decode(bytes);
    text.lines()
        .skip(1)
        .filter_map(|line| line.split_once(':'))
        .filter(|(name, _)| {
            name.trim_matches([' ', '\t'])
                .eq_ignore_ascii_case("String")
        })
        .last()
        .map(|(_, value)| value.strip_prefix(' ').unwrap_or(value).to_owned())
}

#[cfg(test)]
#[path = "makoto_tests.rs"]
mod tests;
