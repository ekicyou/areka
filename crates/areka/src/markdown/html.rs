//! 説明書の中の HTML から、タグとコメントを落として間の文を残す。

const COMMENT_END: &str = "-->";

/// HTML のタグを落とす読み手。閉じていない `<script>`・`<style>`・コメントを覚えて、次の文へ持ち越す。
#[cfg_attr(not(test), expect(dead_code, reason = "塊を組む所がまだ無い"))]
#[derive(Default)]
pub(super) struct HtmlStripper {
    /// 閉じるのを待つ終わりの綴り。`-->` か、`/` から始まるタグの名前。
    waiting: Option<&'static str>,
    /// 落としたタグとコメントの数。隠した中身の中のタグは数えない。
    pub(super) dropped: usize,
}

#[cfg_attr(not(test), expect(dead_code, reason = "塊を組む所がまだ無い"))]
impl HtmlStripper {
    /// HTML の塊か文の途中のタグから、タグを落とした文を返す。
    pub(super) fn strip(&mut self, html: &str) -> String {
        let mut kept = String::new();
        let mut rest = self.text(html);
        while let Some(at) = rest.find('<') {
            kept.push_str(&rest[..at]);
            rest = &rest[at..];
            if rest.starts_with("<!--") {
                self.dropped += 1;
                self.waiting = Some(COMMENT_END);
                // The opening dashes may also be the closing ones: `<!-->` is a whole comment.
                rest = self.text(&rest[2..]);
                continue;
            }
            if !rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || "/!?".contains(c)) {
                kept.push('<');
                rest = &rest[1..];
                continue;
            }
            self.dropped += 1;
            let name = tag_name(rest);
            rest = after_tag(rest);
            if name.eq_ignore_ascii_case("br") {
                kept.push('\n');
            } else if name.eq_ignore_ascii_case("script") {
                self.waiting = Some("/script");
                rest = self.text(rest);
            } else if name.eq_ignore_ascii_case("style") {
                self.waiting = Some("/style");
                rest = self.text(rest);
            }
        }
        kept + rest
    }

    /// 普通の文を通す。閉じるのを待っている間は、終わりの綴りまでを落とす。
    pub(super) fn text<'a>(&mut self, text: &'a str) -> &'a str {
        let Some(end) = self.waiting else {
            return text;
        };
        let after = if end == COMMENT_END {
            text.split_once(COMMENT_END).map(|(_, after)| after)
        } else {
            text.match_indices("</")
                .map(|(at, _)| &text[at..])
                .find(|tag| tag_name(tag).eq_ignore_ascii_case(end))
                .map(|tag| {
                    self.dropped += 1;
                    after_tag(tag)
                })
        };
        let Some(after) = after else {
            return "";
        };
        self.waiting = None;
        after
    }

    /// 閉じるのを待って、文を隠しているか。
    pub(super) fn is_hiding(&self) -> bool {
        self.waiting.is_some()
    }
}

/// `<` から始まるタグの名前。終わりのタグなら `/` を付けたまま返す。
fn tag_name(tag: &str) -> &str {
    let name = &tag[1..];
    let ends = |c: char| c.is_ascii_whitespace() || matches!(c, '/' | '>');
    let from = usize::from(name.starts_with('/'));
    let len = name[from..].find(ends).map_or(name.len(), |at| from + at);
    &name[..len]
}

/// タグの後に続く文。`>` が無ければ空。
fn after_tag(tag: &str) -> &str {
    let mut quote = None;
    let mut after_equals = false;
    for (at, byte) in tag.bytes().enumerate() {
        match (quote, byte) {
            (Some(open), _) => {
                if byte == open {
                    quote = None;
                }
            }
            (None, b'>') => return &tag[at + 1..],
            // A stray quote, as in `class="a"">`, must not swallow the text after the tag.
            (None, b'"' | b'\'') if after_equals => {
                quote = Some(byte);
                after_equals = false;
            }
            (None, _) if byte.is_ascii_whitespace() => {}
            (None, _) => after_equals = byte == b'=',
        }
    }
    ""
}

#[cfg(test)]
#[path = "html_tests.rs"]
mod tests;
