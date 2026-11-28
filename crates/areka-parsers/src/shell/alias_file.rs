//! alias.txt の読み手 — 文面からキャラクターの別名のブレスだけを読み、シェルの先頭へ差し込む。

use super::decode::{Reading, alias_owner, decode_token, empty_shell};
use super::lexer::{Token, lex};
use super::model::{DefRef, Shell, ShellIssue, SurfaceAlias};

/// alias.txt の読みの結果。
#[derive(Clone, Debug, PartialEq)]
pub struct AliasFile {
    /// キャラクターの別名（書いた順・同じ鍵も全部）。
    pub aliases: Vec<SurfaceAlias>,
    /// 崩れ（登場順）。記録は読み込む側が出す。
    pub issues: Vec<ShellIssue>,
}

/// デコード済みの alias.txt の文面から別名のブレスだけを読む（失敗しない・決定論）。
pub fn parse_alias_file(input: &str) -> AliasFile {
    let mut shell = empty_shell();
    let mut reading = Reading::default();
    for token in &lex(input) {
        match token {
            Token::Brace { header, .. } => {
                let head = header.first().map(String::as_str).unwrap_or("");
                if alias_owner(head).is_some() {
                    decode_token(&mut shell, token, &mut reading);
                }
            }
            Token::TopLevel(_) => {}
            Token::Unclosed { heading, line } => reading.issues.push(ShellIssue::UnclosedAtEnd {
                heading: heading.clone(),
                line: *line,
            }),
            Token::Reopened { heading, line } => {
                reading.issues.push(ShellIssue::ClosedByNextBrace {
                    heading: heading.clone(),
                    line: *line,
                })
            }
            Token::Stray { line } => reading.issues.push(ShellIssue::StrayBrace { line: *line }),
        }
    }
    AliasFile {
        aliases: shell.aliases,
        issues: reading.issues,
    }
}

impl Shell {
    /// `aliases` を今の別名と定義の前へ差し込む（後勝ちの畳みで今の定義が勝つ）。
    pub fn prepend_aliases(&mut self, aliases: Vec<SurfaceAlias>) {
        let n = aliases.len();
        if n == 0 {
            return;
        }
        for def in &mut self.definitions {
            if let DefRef::Alias(i) = def {
                *i += n;
            }
        }
        self.definitions.splice(0..0, (0..n).map(DefRef::Alias));
        self.aliases.splice(0..0, aliases);
    }
}
