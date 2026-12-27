//! 本文の綴りの、字ごとの終わりを返す純粋関数。

use super::decode::decode_char_code;
use super::lexer::{Token, lex_spanned};
use super::model::Instruction;

/// 本文の命令（`Instruction::Text`）の綴りを読み直し、出る字（スカラー値）ごとに、
/// その字の綴りの終わりをバイトの位置で返す。
///
/// `spelling` は、`parse_noted` が返した `Text` の `span` で台本を切り出した物。列の長さは
/// `Text` の字の数と同じで、値は増えていき、最後の値は `spelling.len()` になる。
pub fn text_char_ends(spelling: &str) -> Vec<usize> {
    let mut ends = Vec::new();
    let mut tokens = lex_spanned(spelling).into_iter().peekable();
    while let Some((token, span)) = tokens.next() {
        match token {
            Token::Text(_) => {
                let mut chars = spelling[span.clone()].char_indices();
                while let Some((_, c)) = chars.next() {
                    if c == '\\' {
                        chars.next();
                    }
                    ends.push(span.start + chars.offset());
                }
            }
            Token::Tag { word, args } => {
                let mut end = span.end;
                if let Instruction::Text(_) = decode_char_code(&word, &args, &mut tokens, &mut end)
                {
                    ends.push(end);
                }
            }
            // 本文の綴りには現れない。
            _ => {}
        }
    }
    ends
}
