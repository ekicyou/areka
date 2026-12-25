//! 字句の並びから、モジュールの中身（宣言・`use`・名前）を取り出す。

use std::collections::BTreeSet;
use std::ops::Range;

use super::attrs::Attrs;
use super::cursor::{Cursor, starts_operand};
use super::lex::{LexFault, Token, TokenKind};
use super::use_tree;

pub use super::cursor::Vis;
pub use super::use_tree::UseItem;

/// モジュール 1 つの中身。型の範囲は、ファイルの字句の番号で持つ。
#[derive(Debug, Default)]
pub struct ModBody {
    /// `#![cfg]` か外側の条件で、中身の全体がテスト。
    pub test: bool,
    pub decls: Vec<Decl>,
    pub uses: Vec<UseItem>,
    pub mods: Vec<ModDecl>,
    pub externs: Vec<ExternCrate>,
    pub structs: Vec<StructDecl>,
    pub aliases: Vec<TypeAlias>,
    /// 本番の `impl … Resource for <道>` の道。
    pub resource_impls: Vec<Vec<String>>,
    /// 項目の位置のマクロと `macro_rules!` の中身に出る名前。
    pub macro_names: BTreeSet<String>,
    /// 道の先頭に出る内部依存の名前。同じ名前と区分は 1 つにまとめる。
    pub heads: Vec<NameHead>,
}

/// 宣言の種類。道の途中と先頭になれるのは `Type` だけ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclKind {
    /// 構造体・列挙型・共用体・トレイト・型の別名。
    Type,
    /// 関数・定数・静的変数。
    Value,
    /// `macro_rules!`。`Public` は `#[macro_export]` 付きで、クレートの根の宣言になる。
    Macro,
}

/// モジュールの直下の宣言 1 つ。`mod` は [`ModDecl`] に置く。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decl {
    pub name: String,
    pub kind: DeclKind,
    pub vis: Vis,
    pub test: bool,
}

/// `mod` の宣言。`body` が無ければ、中身は別のファイルに在る。
#[derive(Debug)]
pub struct ModDecl {
    pub name: String,
    pub vis: Vis,
    pub line: u32,
    pub test: bool,
    /// `#[path = "…"]` の値。
    pub path: Option<String>,
    pub body: Option<ModBody>,
}

/// `extern crate name as alias;`。自分のクレートの `name` は `self`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternCrate {
    pub name: String,
    pub alias: Option<String>,
}

/// 構造体の宣言。`resource` は `Resource` を導出している。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructDecl {
    pub name: String,
    pub line: u32,
    pub test: bool,
    pub resource: bool,
    pub fields: Vec<FieldDecl>,
}

/// フィールド 1 つ。名前の無いフィールドの名前は `0` からの番号。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDecl {
    pub name: String,
    pub ty: Range<usize>,
    pub test: bool,
}

/// 型の別名。`params` は型と定数の引数の名前で、ライフタイムは除く。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeAlias {
    pub name: String,
    pub params: Vec<String>,
    pub ty: Range<usize>,
    pub line: u32,
    pub test: bool,
}

/// 道の先頭に出る内部依存の名前。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameHead {
    pub name: String,
    pub test: bool,
}

/// ファイル 1 つの中身を取り出す。`code_names` は内部依存のソースの中での名前。
pub fn extract(tokens: &[Token<'_>], code_names: &BTreeSet<String>) -> Result<ModBody, LexFault> {
    let reader = Reader {
        cursor: Cursor { tokens },
        code_names,
    };
    reader.module(0..tokens.len(), false)
}

struct Reader<'t, 'a> {
    cursor: Cursor<'t, 'a>,
    code_names: &'t BTreeSet<String>,
}

impl Reader<'_, '_> {
    fn module(&self, range: Range<usize>, test: bool) -> Result<ModBody, LexFault> {
        let mut body = ModBody::default();
        body.test = self.items(range, test, &mut body)?;
        Ok(body)
    }

    /// 並びの項目を全部 `body` へ足し、`#![cfg]` を合わせた区分を返す。
    fn items(&self, range: Range<usize>, test: bool, body: &mut ModBody) -> Result<bool, LexFault> {
        let attrs = Attrs::inner(self.cursor, range.start)?;
        let test = test || attrs.test;
        let mut at = attrs.end;
        while at < range.end {
            at = match self.cursor.text(at) {
                ";" => at + 1,
                _ => self.item(at, test, body)?,
            };
        }
        Ok(test)
    }

    /// `start` から始まる項目を読み、その次の番号を返す。
    fn item(&self, start: usize, test: bool, body: &mut ModBody) -> Result<usize, LexFault> {
        let cursor = self.cursor;
        let attrs = Attrs::outer(cursor, start)?;
        let test = test || attrs.test;
        let (vis, at) = cursor.visibility(attrs.end);
        let keyword = cursor.item_keyword(at);
        let end = cursor.extent_end(attrs.end);
        let mut declare = |name: usize, kind, vis| {
            body.decls.push(Decl {
                name: self.name(name),
                kind,
                vis,
                test,
            });
        };
        match cursor.text(keyword) {
            "use" if cursor.is_use(keyword) => {
                self.code(start..attrs.end, test, body)?;
                self.uses(keyword, vis, test, false, body);
                return Ok(end);
            }
            "mod" => {
                self.code(start..keyword, test, body)?;
                let open = keyword + 2;
                let inner = if cursor.text(open) == "{" {
                    Some(self.module(open + 1..cursor.mate(open), test)?)
                } else {
                    None
                };
                body.mods.push(ModDecl {
                    name: self.name(keyword + 1),
                    vis,
                    line: cursor.line(keyword + 1),
                    test: inner.as_ref().map_or(test, |inner| inner.test),
                    path: attrs.path,
                    body: inner,
                });
                return Ok(end);
            }
            "extern" if cursor.text(keyword + 1) == "crate" => {
                let alias = cursor.text(keyword + 3) == "as";
                body.externs.push(ExternCrate {
                    name: self.name(keyword + 2),
                    alias: alias.then(|| self.name(keyword + 4)),
                });
            }
            "extern" => {
                let abi = usize::from(cursor.text(keyword + 1) != "{");
                let open = (keyword + 1 + abi).min(end);
                self.code(start..open, test, body)?;
                self.items(open + 1..cursor.mate(open), test, body)?;
                return Ok(end);
            }
            "struct" => {
                declare(keyword + 1, DeclKind::Type, vis);
                body.structs.push(StructDecl {
                    name: self.name(keyword + 1),
                    line: cursor.line(keyword + 1),
                    test,
                    resource: attrs.resource,
                    fields: self.fields(keyword + 2, test)?,
                });
            }
            "enum" | "trait" => declare(keyword + 1, DeclKind::Type, vis),
            "union" if cursor.is_ident(keyword + 1) => declare(keyword + 1, DeclKind::Type, vis),
            "type" => {
                declare(keyword + 1, DeclKind::Type, vis);
                body.aliases.extend(self.alias(keyword + 1, end, test));
            }
            "fn" => declare(keyword + 1, DeclKind::Value, vis),
            "const" | "static" => {
                let name = keyword + 1 + usize::from(cursor.text(keyword + 1) == "mut");
                if cursor.text(name) != "_" {
                    declare(name, DeclKind::Value, vis);
                }
            }
            "impl" if !test => body.resource_impls.extend(self.resource_impl(keyword + 1)),
            _ => {
                let name = self.last_of_path(keyword);
                if let Some(open) = cursor.macro_open(name) {
                    if cursor.text(name) == "macro_rules" {
                        let vis = if attrs.macro_export {
                            Vis::Public
                        } else {
                            Vis::Private
                        };
                        declare(name + 2, DeclKind::Macro, vis);
                    }
                    self.macro_names(open, &mut body.macro_names);
                }
            }
        }
        self.code(start..end, test, body)?;
        Ok(end)
    }

    fn name(&self, at: usize) -> String {
        self.cursor.text(at).to_owned()
    }

    /// `at` から始まる道の、最後の名前の番号。
    fn last_of_path(&self, mut at: usize) -> usize {
        at += usize::from(self.cursor.text(at) == "::");
        while self.cursor.text(at + 1) == "::" && self.cursor.is_ident(at + 2) {
            at += 2;
        }
        at
    }

    fn macro_names(&self, open: usize, names: &mut BTreeSet<String>) {
        for token in &self.cursor.tokens[open..self.cursor.mate(open)] {
            if token.kind == TokenKind::Ident && !names.contains(token.text) {
                names.insert(token.text.to_owned());
            }
        }
    }

    /// `at` は構造体の名前の次。
    fn fields(&self, at: usize, test: bool) -> Result<Vec<FieldDecl>, LexFault> {
        let cursor = self.cursor;
        let mut open = self.after_generics(at);
        let unnamed = cursor.text(open) == "(";
        while !unnamed && !matches!(cursor.text(open), "{" | ";" | "") {
            open = cursor.next_in_type(open);
        }
        let close = cursor.mate(open);
        let mut fields = Vec::new();
        let mut at = open + 1;
        while at < close {
            let attrs = Attrs::outer(cursor, at)?;
            let (_, start) = cursor.visibility(attrs.end);
            let (name, ty) = if unnamed {
                (fields.len().to_string(), start)
            } else {
                (self.name(start), start + 2)
            };
            let end = cursor.type_end(ty);
            fields.push(FieldDecl {
                name,
                ty: ty..end,
                test: test || attrs.test,
            });
            at = end + 1;
        }
        Ok(fields)
    }

    fn after_generics(&self, at: usize) -> usize {
        match self.cursor.text(at) {
            "<" => self.cursor.next_in_type(at),
            _ => at,
        }
    }

    /// `name` は別名の名前、`end` は `;` の次。
    fn alias(&self, name: usize, end: usize, test: bool) -> Option<TypeAlias> {
        let cursor = self.cursor;
        let generics = self.after_generics(name + 1);
        let mut params = Vec::new();
        let mut at = name + 2;
        while at < generics {
            let param = at + usize::from(cursor.text(at) == "const");
            if cursor.is_ident(param) {
                params.push(self.name(param));
            }
            at = cursor.type_end(at) + 1;
        }
        let mut equal = generics;
        while equal < end && cursor.text(equal) != "=" {
            equal = cursor.next_in_type(equal);
        }
        (equal < end).then(|| TypeAlias {
            name: self.name(name),
            params,
            ty: equal + 1..end - 1,
            line: cursor.line(name),
            test,
        })
    }

    /// `impl … Resource for <道>` の道。`at` は `impl` の次。
    fn resource_impl(&self, at: usize) -> Option<Vec<String>> {
        let cursor = self.cursor;
        let mut at = self.after_generics(at);
        if cursor.text(at) == "!" {
            return None;
        }
        at = self.last_of_path(at);
        if cursor.text(at) != "Resource" || cursor.text(at + 1) != "for" {
            return None;
        }
        at += 2 + usize::from(cursor.text(at + 2) == "::");
        let last = self.last_of_path(at);
        let path = (at..=last).step_by(2).map(|name| self.name(name));
        cursor.is_ident(at).then(|| path.collect())
    }

    /// `keyword` の `use` を読み、内部依存を指す先頭の名前も足す。
    fn uses(&self, keyword: usize, vis: Vis, test: bool, in_block: bool, body: &mut ModBody) {
        let before = body.uses.len();
        let prefix = UseItem {
            vis,
            absolute: false,
            segments: Vec::new(),
            glob: false,
            alias: None,
            line: 0,
            test,
            in_block,
        };
        use_tree::read(self.cursor, keyword + 1, prefix, &mut body.uses);
        for item in &body.uses[before..] {
            if let Some(first) = item.segments.first() {
                self.head(first, test, &mut body.heads);
            }
        }
    }

    fn head(&self, name: &str, test: bool, heads: &mut Vec<NameHead>) {
        let known = |head: &NameHead| head.name == name && head.test == test;
        if self.code_names.contains(name) && !heads.iter().any(known) {
            heads.push(NameHead {
                name: name.to_owned(),
                test,
            });
        }
    }

    /// 項目の中（属性・型・式・ブロック）から、`use` と道の先頭の名前を拾う。
    fn code(&self, range: Range<usize>, test: bool, body: &mut ModBody) -> Result<(), LexFault> {
        let cursor = self.cursor;
        let mut test_until = if test { range.end } else { range.start };
        let mut macro_until = range.start;
        for at in range {
            match cursor.tokens[at].kind {
                TokenKind::Punct if cursor.text(at) == "#" => {
                    let attrs = Attrs::outer(cursor, at)?;
                    if attrs.test {
                        test_until = test_until.max(cursor.extent_end(attrs.end));
                    }
                }
                TokenKind::Ident => {
                    let test = at < test_until;
                    if at >= macro_until && cursor.is_use(at) {
                        self.uses(at, Vis::Private, test, true, body);
                    } else if self.is_head(at) {
                        self.head(cursor.text(at), test, &mut body.heads);
                    }
                    if let Some(open) = cursor.macro_open(at) {
                        macro_until = macro_until.max(cursor.mate(open));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// 道の先頭か `extern crate` の名前。`use` の先頭は [`Self::uses`] が拾う。
    fn is_head(&self, at: usize) -> bool {
        let before = |back: usize| at.checked_sub(back).map_or("", |at| self.cursor.text(at));
        if before(1) == "crate" && before(2) == "extern" {
            return true;
        }
        self.cursor.text(at + 1) == "::"
            && match before(1) {
                "::" => {
                    let continues = at >= 2 && self.cursor.is_ident(at - 2) || before(2) == ">";
                    !continues || starts_operand(before(2))
                }
                // `0..name::MAX` の点は、フィールドの点ではない。
                "." => before(2) == ".",
                _ => true,
            }
    }
}

#[cfg(test)]
#[path = "items_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "items_block_tests.rs"]
mod block_tests;

#[cfg(test)]
#[path = "items_cfg_tests.rs"]
mod cfg_tests;

#[cfg(test)]
#[path = "items_head_tests.rs"]
mod head_tests;
