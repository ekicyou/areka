//! 項目に付いた属性のうち、数え方に効く物を読む。

use super::cond::{Truth, arguments, eval};
use super::cursor::Cursor;
use super::lex::{LexFault, Token};
use crate::error::SourceReason;

/// 続けて並ぶ属性をまとめた物。`end` は最後の属性の次の番号。
#[derive(Default)]
pub(super) struct Attrs {
    pub end: usize,
    pub test: bool,
    pub resource: bool,
    pub macro_export: bool,
    pub path: Option<String>,
}

impl Attrs {
    /// `at` から並ぶ `#[…]`。
    pub fn outer(cursor: Cursor<'_, '_>, at: usize) -> Result<Self, LexFault> {
        Self::read(cursor, at, 1)
    }

    /// `at` から並ぶ `#![…]`。
    pub fn inner(cursor: Cursor<'_, '_>, at: usize) -> Result<Self, LexFault> {
        Self::read(cursor, at, 2)
    }

    fn read(cursor: Cursor<'_, '_>, start: usize, bracket: usize) -> Result<Self, LexFault> {
        let mut attrs = Self {
            end: start,
            ..Self::default()
        };
        while cursor.text(attrs.end) == "#" && cursor.text(attrs.end + bracket) == "[" {
            let open = attrs.end + bracket;
            let close = cursor.mate(open);
            attrs.meta(&cursor.tokens[open + 1..close], None)?;
            attrs.end = close + 1;
        }
        Ok(attrs)
    }

    /// `condition` は、囲む `cfg_attr` の条件の値。
    fn meta(&mut self, meta: &[Token<'_>], condition: Option<Truth>) -> Result<(), LexFault> {
        let applies = condition.unwrap_or(Truth::True);
        match meta {
            [name, equal, value] if name.text == "path" && equal.text == "=" => {
                if condition.is_some() {
                    return Err(LexFault {
                        line: name.line,
                        reason: SourceReason::PathInCfgAttr,
                    });
                }
                self.path = Some(string_value(value.text).to_owned());
            }
            [name, ..] if name.text == "macro_export" => {
                self.macro_export |= applies != Truth::False;
            }
            [name, open, inner @ .., _] if open.text == "(" => match name.text {
                "cfg" => self.test |= applies == Truth::True && eval(inner) == Truth::False,
                "derive" => {
                    let derives_resource = arguments(inner)
                        .iter()
                        .any(|path| path.last().is_some_and(|name| name.text == "Resource"));
                    self.resource |= applies != Truth::False && derives_resource;
                }
                "cfg_attr" => {
                    if let [predicate, metas @ ..] = arguments(inner).as_slice() {
                        let nested = both(applies, eval(predicate));
                        for meta in metas {
                            self.meta(meta, Some(nested))?;
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
        Ok(())
    }
}

fn both(a: Truth, b: Truth) -> Truth {
    match (a, b) {
        (Truth::False, _) | (_, Truth::False) => Truth::False,
        (Truth::True, Truth::True) => Truth::True,
        _ => Truth::Unknown,
    }
}

/// 文字列の字句の、引用符の間。
fn string_value(literal: &str) -> &str {
    let body = literal.split_once('"').map_or(literal, |(_, body)| body);
    body.rsplit_once('"').map_or(body, |(body, _)| body)
}
