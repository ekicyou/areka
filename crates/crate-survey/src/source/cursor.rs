//! 字句の並びの上を、かっこの中を飛ばしながら進む。

use super::lex::{Token, TokenKind};

/// 公開の範囲。`Restricted` は `pub(crate)` など、かっこの付いた物。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vis {
    Private,
    Restricted,
    Public,
}

/// ファイル 1 つの字句。並びの外の番号は空の字句として読む。
#[derive(Clone, Copy)]
pub(crate) struct Cursor<'t, 'a> {
    pub tokens: &'t [Token<'a>],
}

impl<'a> Cursor<'_, 'a> {
    pub fn text(&self, at: usize) -> &'a str {
        self.tokens.get(at).map_or("", |token| token.text)
    }

    pub fn line(&self, at: usize) -> u32 {
        self.tokens.get(at).map_or(0, |token| token.line)
    }

    pub fn is_ident(&self, at: usize) -> bool {
        self.is(at, TokenKind::Ident)
    }

    fn is(&self, at: usize, kind: TokenKind) -> bool {
        self.tokens.get(at).is_some_and(|token| token.kind == kind)
    }

    /// 開きかっこの相手。ほかの字句では自分の番号。
    pub fn mate(&self, at: usize) -> usize {
        self.tokens.get(at).map_or(at, |token| token.mate as usize)
    }

    /// 次の字句。開きかっこなら、閉じた所の次。
    pub fn next(&self, at: usize) -> usize {
        self.mate(at).max(at) + 1
    }

    /// 今のかっこの組か、ファイルの終わり。
    fn is_end(&self, at: usize) -> bool {
        at >= self.tokens.len() || self.mate(at) < at
    }

    /// `<` に合う `>` の次。`<` が演算なら `None`。
    pub fn angles_end(&self, open: usize) -> Option<usize> {
        let mut depth = 0;
        let mut at = open;
        while !self.is_end(at) && self.text(at) != ";" {
            match self.text(at) {
                "<" => depth += 1,
                ">" => depth -= 1,
                _ => {}
            }
            at = self.next(at);
            if depth == 0 {
                return Some(at);
            }
        }
        None
    }

    /// 次の字句。山かっこの組も飛ばす。
    pub fn next_in_type(&self, at: usize) -> usize {
        let angles = (self.text(at) == "<").then(|| self.angles_end(at));
        angles.flatten().unwrap_or_else(|| self.next(at))
    }

    /// `at` から始まる型か型の引数の終わり（区切りの字句の番号）。
    pub fn type_end(&self, mut at: usize) -> usize {
        while !self.is_end(at) && !matches!(self.text(at), "," | ";" | ">") {
            at = self.next_in_type(at);
        }
        at
    }

    /// 公開の範囲と、その次の番号。
    pub fn visibility(&self, at: usize) -> (Vis, usize) {
        if self.text(at) != "pub" {
            return (Vis::Private, at);
        }
        // `struct S(pub (A, B));` のかっこは型なので、中身で見分ける。
        let restricted = self.text(at + 1) == "("
            && match self.text(at + 2) {
                "in" => true,
                "crate" | "self" | "super" => self.text(at + 3) == ")",
                _ => false,
            };
        if restricted {
            (Vis::Restricted, self.next(at + 1))
        } else {
            (Vis::Public, at + 1)
        }
    }

    /// `const`・`unsafe`・`extern "C"` などを飛ばした、項目の種類を決める字句。
    pub fn item_keyword(&self, mut at: usize) -> usize {
        loop {
            let next = if self.text(at) == "extern" && self.is(at + 1, TokenKind::Literal) {
                at + 2
            } else {
                at + 1
            };
            let modifies = matches!(
                self.text(at),
                "async" | "auto" | "const" | "extern" | "safe" | "unsafe"
            ) && matches!(
                self.text(next),
                "async" | "auto" | "extern" | "fn" | "impl" | "static" | "trait" | "unsafe"
            );
            if !modifies {
                return at;
            }
            at = next;
        }
    }

    pub fn is_use(&self, at: usize) -> bool {
        // `impl Trait + use<'a>` は文ではない。
        self.text(at) == "use"
            && (self.is_ident(at + 1) || matches!(self.text(at + 1), "::" | "{" | "*"))
    }

    /// `at` がマクロの呼び出しか `macro_rules! x` の名前なら、中身の開きかっこ。
    pub fn macro_open(&self, at: usize) -> Option<usize> {
        if self.text(at + 1) != "!" || !self.is_ident(at) || starts_operand(self.text(at)) {
            return None;
        }
        let open = at + 2 + usize::from(self.is_ident(at + 2));
        matches!(self.text(open), "(" | "[" | "{").then_some(open)
    }

    /// 属性の付く物（項目・文・フィールド・`match` の腕など）の終わりの次。`at` は属性の次。
    pub fn extent_end(&self, at: usize) -> usize {
        let at = self.item_keyword(self.visibility(at).1);
        // `r#type: T` のような名前は、字句では予約語と見分けられない。
        if self.is_ident(at) && self.text(at + 1) == ":" {
            return self.expression_end(at);
        }
        match self.text(at) {
            "use" | "static" | "type" | "let" => self.semicolon_end(at),
            "const" if self.text(at + 1) != "{" => self.semicolon_end(at),
            "fn" | "struct" | "enum" | "trait" | "impl" | "mod" | "extern" => self.body_end(at),
            "union" if self.is_ident(at + 1) => self.body_end(at),
            "{" | "if" | "match" | "for" | "while" | "loop" | "unsafe" | "async" | "const" => {
                self.block_end(at)
            }
            _ if self.is(at, TokenKind::Lifetime) => self.block_end(at),
            _ => self.expression_end(at),
        }
    }

    fn semicolon_end(&self, mut at: usize) -> usize {
        while !self.is_end(at) {
            if self.text(at) == ";" {
                return at + 1;
            }
            at = self.next(at);
        }
        at
    }

    fn body_end(&self, mut at: usize) -> usize {
        while !self.is_end(at) {
            if matches!(self.text(at), ";" | "{") {
                return self.next(at);
            }
            at = self.next_in_type(at);
        }
        at
    }

    fn block_end(&self, mut at: usize) -> usize {
        while !self.is_end(at) {
            let after = self.next(at);
            match self.text(at) {
                "," | ";" => return after,
                // `if let S { x } = y { … }` の 1 つ目の組は、本体ではなく模様である。
                "{" if !matches!(self.text(after), "else" | "." | "?" | "=" | "|" | "in") => {
                    return after;
                }
                _ => at = after,
            }
        }
        at
    }

    fn expression_end(&self, mut at: usize) -> usize {
        while !self.is_end(at) {
            match self.text(at) {
                "," | ";" => return at + 1,
                "=>" => return self.extent_end(at + 1),
                _ => {}
            }
            at = match self.macro_open(at) {
                Some(open) if self.text(open) == "{" => {
                    let after = self.next(open);
                    if !matches!(self.text(after), "." | "?") {
                        return after;
                    }
                    after
                }
                _ => self.next_in_type(at),
            };
        }
        at
    }
}

/// 次に新しい式か型が始まる予約語。後の `!` は否定、`::` は道の先頭になる。
pub(super) fn starts_operand(word: &str) -> bool {
    matches!(
        word,
        "as" | "break"
            | "dyn"
            | "else"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "match"
            | "mut"
            | "return"
            | "where"
            | "while"
    )
}
