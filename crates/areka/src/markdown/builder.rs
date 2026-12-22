//! 読んだ Markdown の出来事から、塊の列を組む。

use areka_reactor::{Block, BlockBody, CellAlign, TextRun};
use pulldown_cmark::{Alignment, Event, Options, Parser, Tag, TagEnd, TextMergeStream};

use super::html::HtmlStripper;
use super::{Converted, MARK, MAX_DEPTH};

/// 支度の済んだ文を読み、塊の列にする。
#[cfg_attr(not(test), expect(dead_code, reason = "読み取りの入口がまだ無い"))]
pub(super) fn build(text: &str) -> Converted {
    let options = Options::ENABLE_TABLES | Options::ENABLE_FOOTNOTES | Options::ENABLE_TASKLISTS;
    let mut builder = Builder::default();
    for event in TextMergeStream::new(Parser::new_ext(text, options)) {
        builder.event(event);
    }
    Converted {
        blocks: builder.blocks,
        cut: Vec::new(),
        too_deep: builder.too_deep,
        html_dropped: builder.html.dropped,
    }
}

/// 組みかけの塊の列と、今いる所。
#[derive(Default)]
struct Builder {
    blocks: Vec<Block>,
    /// まだ塊にしていない文。
    runs: Vec<TextRun>,
    /// 今いる箇条書きの、次の番号。外側から順に並ぶ。
    lists: Vec<Option<u64>>,
    /// 箇条書きの項目の、まだどの塊にも付けていない記号。
    marker: String,
    /// 箇条書きと引用の入れ子の段数。上限を超えても数える。
    depth: usize,
    quotes: usize,
    heading: u8,
    /// 開いている太字・見出し・表の見出しの行の数。
    bold: usize,
    italic: usize,
    /// コードブロックか HTML の塊の、集めている中身。
    raw: Option<String>,
    aligns: Vec<CellAlign>,
    rows: Vec<Vec<Vec<Block>>>,
    html: HtmlStripper,
    too_deep: bool,
}

impl Builder {
    fn event(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => {
                let text = clean(&text);
                let text = self.html.text(&text);
                match &mut self.raw {
                    Some(raw) => raw.push_str(text),
                    None => self.add_run(text),
                }
            }
            Event::Code(code) => self.add_visible(&clean(&code)),
            Event::Html(line) => self.raw.get_or_insert_default().push_str(&line),
            Event::InlineHtml(tag) => {
                let text = self.html.strip(&clean(&tag));
                self.add_run(&text);
            }
            Event::FootnoteReference(name) => self.add_visible(&format!("[^{}]", clean(&name))),
            Event::SoftBreak | Event::HardBreak => self.add_visible("\n"),
            Event::Rule => {
                self.flush();
                if !self.html.is_hiding() {
                    self.push(BlockBody::Rule);
                }
            }
            Event::TaskListMarker(checked) => {
                if !self.html.is_hiding() {
                    self.marker = if checked { "☑" } else { "☐" }.to_owned();
                }
            }
            // Math needs an option that is not enabled.
            Event::InlineMath(_) | Event::DisplayMath(_) => {}
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Emphasis => self.italic += 1,
            Tag::Strong => self.bold += 1,
            Tag::Heading { level, .. } => {
                self.flush();
                self.heading = level as u8;
                self.bold += 1;
            }
            Tag::BlockQuote(_) => {
                self.flush();
                self.quotes += 1;
                self.nest();
            }
            Tag::List(first) => {
                self.flush();
                // One block carries one marker, so the outer item shows its own on a line above.
                self.flush_marker();
                self.lists.push(first);
                self.nest();
            }
            Tag::Item => {
                let number = self.lists.last_mut().and_then(Option::as_mut);
                let marker = number.map_or("•".to_owned(), |number| {
                    *number += 1;
                    format!("{}.", *number - 1)
                });
                if !self.html.is_hiding() {
                    self.marker = marker;
                }
            }
            Tag::CodeBlock(_) | Tag::HtmlBlock => {
                self.flush();
                self.raw = Some(String::new());
            }
            Tag::FootnoteDefinition(name) => {
                self.flush();
                self.add_visible(&format!("[^{}]: ", clean(&name)));
            }
            Tag::Table(aligns) => {
                self.flush();
                self.aligns = aligns.into_iter().map(cell_align).collect();
            }
            Tag::TableHead => {
                self.bold += 1;
                self.rows.push(Vec::new());
            }
            Tag::TableRow => self.rows.push(Vec::new()),
            // Links and images leave only their words in the text here.
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Emphasis => self.italic -= 1,
            TagEnd::Strong => self.bold -= 1,
            TagEnd::Paragraph | TagEnd::FootnoteDefinition => self.flush(),
            TagEnd::Heading(_) => {
                self.flush();
                self.heading = 0;
                self.bold -= 1;
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                self.quotes -= 1;
                self.depth -= 1;
            }
            TagEnd::List(_) => {
                self.lists.pop();
                self.depth -= 1;
            }
            TagEnd::Item => {
                self.flush();
                self.flush_marker();
            }
            TagEnd::CodeBlock => {
                let code = self.raw.take().unwrap_or_default();
                if !is_blank(&code) {
                    let code = code.strip_suffix('\n').unwrap_or(&code).to_owned();
                    self.push(BlockBody::Code(code));
                }
            }
            TagEnd::HtmlBlock => {
                let html = clean(&self.raw.take().unwrap_or_default());
                let text = self.html.strip(&html);
                let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
                let text = lines.collect::<Vec<_>>().join("\n");
                self.add_run(&text);
                self.flush();
            }
            TagEnd::TableCell => {
                let cell = self.take_text().map(|runs| Block {
                    depth: 0,
                    quoted: false,
                    heading: 0,
                    marker: String::new(),
                    body: BlockBody::Text(runs),
                });
                if let Some(row) = self.rows.last_mut() {
                    row.push(cell.into_iter().collect());
                }
            }
            TagEnd::TableHead => self.bold -= 1,
            TagEnd::TableRow => {
                let is_empty = |row: &mut Vec<Vec<Block>>| row.iter().all(Vec::is_empty);
                if self.html.is_hiding() {
                    self.rows.pop_if(is_empty);
                }
            }
            TagEnd::Table => {
                let (aligns, rows) = (
                    std::mem::take(&mut self.aligns),
                    std::mem::take(&mut self.rows),
                );
                if rows.iter().flatten().any(|cell| !cell.is_empty()) {
                    self.push(BlockBody::Table { aligns, rows });
                }
            }
            _ => {}
        }
    }

    /// 入れ子を 1 段深くする。
    fn nest(&mut self) {
        self.depth += 1;
        self.too_deep |= self.depth > usize::from(MAX_DEPTH);
    }

    /// HTML の読み手を通らない文を足す。隠している間は足さない。
    fn add_visible(&mut self, text: &str) {
        if !self.html.is_hiding() {
            self.add_run(text);
        }
    }

    /// 今の字の形で文を足す。
    fn add_run(&mut self, text: &str) {
        let (bold, italic) = (self.bold > 0, self.italic > 0);
        match self.runs.last_mut() {
            _ if text.is_empty() => {}
            Some(run) if (run.bold, run.italic) == (bold, italic) => run.text.push_str(text),
            _ => self.runs.push(TextRun {
                text: text.to_owned(),
                bold,
                italic,
            }),
        }
    }

    /// 溜めた文を取り出す。タグを落とした後の、前と後ろに残る空白は落とす。
    fn take_text(&mut self) -> Option<Vec<TextRun>> {
        let mut runs = std::mem::take(&mut self.runs);
        let has_text = |run: &TextRun| !is_blank(&run.text);
        let first = runs.iter().position(has_text)?;
        runs.truncate(runs.iter().rposition(has_text)? + 1);
        runs.drain(..first);
        if let Some(run) = runs.last_mut() {
            run.text.truncate(run.text.trim_ascii_end().len());
        }
        if let Some(run) = runs.first_mut() {
            run.text = run.text.trim_ascii_start().to_owned();
        }
        Some(runs)
    }

    /// 溜めた文を 1 つの塊にする。
    fn flush(&mut self) {
        if let Some(runs) = self.take_text() {
            self.push(BlockBody::Text(runs));
        }
    }

    /// どの塊にも付かなかった項目の記号を、文の無い塊で出す。
    fn flush_marker(&mut self) {
        if self.html.is_hiding() {
            self.marker.clear();
        } else if !self.marker.is_empty() {
            self.push(BlockBody::Text(Vec::new()));
        }
    }

    fn push(&mut self, body: BlockBody) {
        self.blocks.push(Block {
            depth: self.depth.min(usize::from(MAX_DEPTH)) as u8,
            quoted: self.quotes > 0,
            heading: self.heading,
            marker: std::mem::take(&mut self.marker),
            body,
        });
    }
}

/// 印を取り除き、改行を `\n` にそろえる。
fn clean(text: &str) -> String {
    text.replace(MARK, "")
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

/// 空白だけか。全角の空白は、作者の書いた字なので空白に数えない。
fn is_blank(text: &str) -> bool {
    text.trim_ascii().is_empty()
}

fn cell_align(written: Alignment) -> CellAlign {
    match written {
        Alignment::None | Alignment::Left => CellAlign::Left,
        Alignment::Center => CellAlign::Center,
        Alignment::Right => CellAlign::Right,
    }
}

#[cfg(test)]
#[path = "builder_tests.rs"]
mod tests;
