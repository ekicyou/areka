//! Rust のソースを字句に分ける読み手。

use crate::error::SourceReason;

/// 字句の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Ident,
    Literal,
    Lifetime,
    Punct,
}

/// 字句 1 つ。`mate` は `()`・`[]`・`{}` の相手の番号で、ほかの字句では自分の番号。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token<'a> {
    pub kind: TokenKind,
    pub text: &'a str,
    pub line: u32,
    pub mate: u32,
}

/// ソースを読めない所の行と理由。
#[derive(Debug)]
pub struct LexFault {
    pub line: u32,
    pub reason: SourceReason,
}

/// ソースを字句に分ける。コメントは捨て、文字列・文字・数は 1 つの `Literal` にする。
pub fn lex(text: &str) -> Result<Vec<Token<'_>>, LexFault> {
    let mut tokens: Vec<Token<'_>> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut line = 1;
    let mut rest = &text[shebang_len(text)..];
    while let Some(first) = rest.chars().next() {
        let Some((kind, len)) = scan(rest, first) else {
            return Err(LexFault {
                line,
                reason: SourceReason::UnclosedLiteral,
            });
        };
        let (piece, after) = rest.split_at(len);
        if let Some(kind) = kind {
            let index = tokens.len();
            let mut mate = index;
            match piece {
                "(" | "[" | "{" => open.push(index),
                ")" | "]" | "}" => {
                    mate = open
                        .pop()
                        .filter(|&opener| closer_of(tokens[opener].text) == piece)
                        .ok_or(LexFault {
                            line,
                            reason: SourceReason::Unbalanced,
                        })?;
                    tokens[mate].mate = index as u32;
                }
                _ => {}
            }
            let text = match kind {
                TokenKind::Ident => piece.strip_prefix("r#").unwrap_or(piece),
                _ => piece,
            };
            tokens.push(Token {
                kind,
                text,
                line,
                mate: mate as u32,
            });
        }
        line += piece.bytes().filter(|&b| b == b'\n').count() as u32;
        rest = after;
    }
    match open.last() {
        Some(&opener) => Err(LexFault {
            line: tokens[opener].line,
            reason: SourceReason::Unbalanced,
        }),
        None => Ok(tokens),
    }
}

fn closer_of(opener: &str) -> &'static str {
    match opener {
        "(" => ")",
        "[" => "]",
        _ => "}",
    }
}

fn shebang_len(text: &str) -> usize {
    match text.strip_prefix("#!") {
        Some(after) if !after.trim_start().starts_with('[') => line_len(text),
        _ => 0,
    }
}

/// 先頭の 1 つの種類とバイト数。空白とコメントの種類は `None`。閉じない物は全体が `None`。
fn scan(rest: &str, first: char) -> Option<(Option<TokenKind>, usize)> {
    if first.is_whitespace() {
        return Some((None, rest.len() - rest.trim_start().len()));
    }
    if rest.starts_with("//") {
        return Some((None, line_len(rest)));
    }
    if rest.starts_with("/*") {
        return Some((None, block_comment_len(rest)?));
    }
    let (kind, len) = match first {
        '0'..='9' => (TokenKind::Literal, number_len(rest)),
        '"' => (TokenKind::Literal, string_len(rest)?),
        '\'' => char_or_lifetime(rest)?,
        _ if is_ident_start(first) => word(rest)?,
        _ if ["::", "->", "=>"].iter().any(|p| rest.starts_with(p)) => (TokenKind::Punct, 2),
        _ => (TokenKind::Punct, first.len_utf8()),
    };
    Some((Some(kind), len))
}

fn line_len(text: &str) -> usize {
    text.find('\n').unwrap_or(text.len())
}

fn block_comment_len(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0;
    let mut at = 0;
    loop {
        match bytes.get(at..at + 2)? {
            b"/*" => {
                depth += 1;
                at += 2;
            }
            b"*/" => {
                depth -= 1;
                at += 2;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => at += 1,
        }
    }
}

// 正しいソースでは、文字列とコメントの外の非 ASCII の字は名前か空白だけなので、Unicode の表を持たない。
fn is_ident_continue(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || (!c.is_ascii() && !c.is_whitespace())
}

fn is_ident_start(c: char) -> bool {
    is_ident_continue(c) && !c.is_ascii_digit()
}

fn ident_len(text: &str) -> usize {
    // 字ごとに閉包を呼ぶ `find` は最適化しない組み立てで遅いので、ASCII の間はバイトで進む。
    let bytes = text.as_bytes();
    let mut ascii = 0;
    while ascii < bytes.len() && (bytes[ascii].is_ascii_alphanumeric() || bytes[ascii] == b'_') {
        ascii += 1;
    }
    text[ascii..]
        .find(|c| !is_ident_continue(c))
        .map_or(text.len(), |more| ascii + more)
}

/// 名前のバイト数。`r#name` は接頭辞も含める。
fn maybe_raw_ident_len(text: &str) -> usize {
    match text.strip_prefix("r#") {
        Some(name) if name.starts_with(is_ident_start) => 2 + ident_len(name),
        _ => ident_len(text),
    }
}

fn word(text: &str) -> Option<(TokenKind, usize)> {
    let len = ident_len(text);
    let after = &text[len..];
    let literal = match &text[..len] {
        "r" | "br" | "cr" if after.trim_start_matches('#').starts_with('"') => {
            raw_string_len(after)?
        }
        "b" | "c" if after.starts_with('"') => string_len(after)?,
        "b" if after.starts_with('\'') => char_len(after)?,
        _ => return Some((TokenKind::Ident, maybe_raw_ident_len(text))),
    };
    Some((TokenKind::Literal, len + literal))
}

fn char_or_lifetime(text: &str) -> Option<(TokenKind, usize)> {
    if let Some(len) = char_len(text) {
        return Some((TokenKind::Literal, len));
    }
    let name = &text[1..];
    name.starts_with(is_ident_start)
        .then(|| (TokenKind::Lifetime, 1 + maybe_raw_ident_len(name)))
}

/// `'` で始まる文字のバイト数。文字として閉じていなければ `None`。
fn char_len(text: &str) -> Option<usize> {
    let mut chars = text.char_indices().skip(1);
    match chars.next()?.1 {
        '\\' => {
            chars.next()?;
            let (end, last) = chars.find(|&(_, c)| matches!(c, '\'' | '\n'))?;
            (last == '\'').then_some(end + 1)
        }
        '\'' | '\n' => None,
        _ => match chars.next()? {
            (end, '\'') => Some(end + 1),
            _ => None,
        },
    }
}

fn string_len(text: &str) -> Option<usize> {
    let mut chars = text.char_indices().skip(1);
    loop {
        match chars.next()? {
            (_, '\\') => {
                chars.next()?;
            }
            (end, '"') => return Some(end + 1),
            _ => {}
        }
    }
}

fn raw_string_len(text: &str) -> Option<usize> {
    let hashes = text.find('"')?;
    let close = format!("\"{}", &text[..hashes]);
    let body = hashes + 1;
    Some(body + text[body..].find(&close)? + close.len())
}

fn number_len(text: &str) -> usize {
    let bytes = text.as_bytes();
    let digits = |from: usize| {
        let more = bytes[from..].iter();
        from + more
            .take_while(|b| b.is_ascii_digit() || **b == b'_')
            .count()
    };
    let mut len = digits(0);
    let has_radix = matches!(bytes, [b'0', b'x' | b'o' | b'b', ..]);
    if !has_radix {
        // `0..10` と `1.max(2)` の点は小数点ではない。
        if let Some(fraction) = text[len..].strip_prefix('.')
            && !fraction.starts_with(|c| c == '.' || is_ident_start(c))
        {
            len = digits(len + 1);
        }
        // 符号の無い指数は、下の接尾辞と一緒に読む。
        if let [b'e' | b'E', b'+' | b'-', b'0'..=b'9' | b'_', ..] = bytes[len..] {
            len += 2;
        }
    }
    len + ident_len(&text[len..])
}

#[cfg(test)]
#[path = "lex_tests.rs"]
mod tests;
