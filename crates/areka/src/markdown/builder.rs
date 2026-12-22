//! 読んだ Markdown の出来事から、塊の列を組む。

use std::ops::Range;
use std::path::Path;

use areka_reactor::{Block, BlockBody, BlockImage, CellAlign, TextRun};
use pulldown_cmark::{Alignment, Event, Options, Parser, Tag, TagEnd, TextMergeStream};

use super::html::HtmlStripper;
use super::images::{self, TabImages};
use super::links::{self, Destination};
use super::{Converted, MARK, MAX_DEPTH};

/// 支度の済んだ文を読み、塊の列にする。`folder` は画像の相対パスの基準。
#[cfg_attr(not(test), expect(dead_code, reason = "読み取りの入口がまだ無い"))]
pub(super) fn build(text: &str, folder: &Path) -> Converted {
    let options = Options::ENABLE_TABLES | Options::ENABLE_FOOTNOTES | Options::ENABLE_TASKLISTS;
    let mut images = TabImages::new(folder);
    let mut builder = Builder::default();
    for event in TextMergeStream::new(Parser::new_ext(text, options)) {
        builder.event(event, &mut images);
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
    text: String,
    /// 文の中で字の形が替わる位置と、そこからの太字・斜体。
    styles: Vec<(usize, (bool, bool))>,
    /// まだ塊にしていない押せるリンク。書かれた順に並ぶ。
    links: Vec<PlacedLink>,
    /// 文のうち、そのままの URL を探し終えた長さ。
    searched: usize,
    /// 最後に足した字が `<br>` の改行か。
    after_br: bool,
    /// 今いるリンク。
    link: Option<OpenLink>,
    /// 今いる画像。文は代わりの文字へ集める。
    image: Option<OpenImage>,
    /// 今いる箇条書きの、次の番号。外側から順に並ぶ。
    lists: Vec<Option<u64>>,
    /// 箇条書きの項目の、まだどの塊にも付けていない記号。
    marker: String,
    /// 箇条書きと引用の入れ子の段数。上限を超えても数える。
    depth: usize,
    quotes: usize,
    heading: u8,
    /// 今いる見出しの最初の塊の番号。
    heading_from: usize,
    /// 開いている太字・見出し・表の見出しの行の数。
    bold: usize,
    italic: usize,
    /// コードブロックか HTML の塊の、集めている中身。
    raw: Option<String>,
    aligns: Vec<CellAlign>,
    rows: Vec<Vec<Vec<Block>>>,
    /// 今いるマスの中の塊。
    cell: Option<Vec<Block>>,
    html: HtmlStripper,
    too_deep: bool,
}

/// 文の下に並べる、押せるリンク。
struct PlacedLink {
    /// 溜めた文の中の、リンクの字の範囲。
    range: Range<usize>,
    text: String,
    url: String,
}

/// 読んでいる途中のリンク。
struct OpenLink {
    destination: Destination,
    /// 溜めた文の中の、リンクの字の始まり。
    start: usize,
    /// 途中の画像までに書かれた字と、画像の代わりの文字。
    words: String,
    has_image: bool,
}

/// 読んでいる途中の画像。
struct OpenImage {
    source: String,
    alt: String,
    /// 代わりの文字の中で開いている画像の数。
    nested: usize,
}

impl Builder {
    fn event(&mut self, event: Event, images: &mut TabImages) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag, images),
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
                if text == "\n" {
                    self.after_br = true;
                }
            }
            Event::FootnoteReference(name) => self.add_visible(&format!("[^{}]", clean(&name))),
            Event::SoftBreak | Event::HardBreak => {
                if !std::mem::take(&mut self.after_br) {
                    self.add_visible("\n");
                }
            }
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
                self.heading_from = self.blocks.len();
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
            Tag::TableCell => self.cell = Some(Vec::new()),
            Tag::Link {
                link_type,
                dest_url,
                ..
            } if self.image.is_none() => {
                self.find_urls();
                let destination = if self.html.is_hiding() {
                    Destination::TextOnly
                } else {
                    links::sort(link_type, &clean(&dest_url))
                };
                self.link = Some(OpenLink {
                    destination,
                    start: self.text.len(),
                    words: String::new(),
                    has_image: false,
                });
            }
            Tag::Image { dest_url, .. } => self.start_image(&dest_url),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd, images: &mut TabImages) {
        match tag {
            TagEnd::Emphasis => self.italic -= 1,
            TagEnd::Strong => self.bold -= 1,
            TagEnd::Paragraph | TagEnd::FootnoteDefinition => self.flush(),
            TagEnd::Heading(_) => {
                self.flush();
                let blocks = &mut self.blocks[self.heading_from..];
                if blocks.iter().any(|b| matches!(b.body, BlockBody::Text(_))) {
                    for block in blocks {
                        if matches!(block.body, BlockBody::Link { .. }) {
                            block.heading = 0;
                        }
                    }
                }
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
                self.flush();
                let cell = self.cell.take().unwrap_or_default();
                if let Some(row) = self.rows.last_mut() {
                    row.push(cell);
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
            TagEnd::Link if self.image.is_none() => self.end_link(),
            TagEnd::Image => self.end_image(images),
            _ => {}
        }
    }

    /// リンクの字を読み終えた。押せるリンクは控え、相対パスは行き先を文に足す。
    fn end_link(&mut self) {
        let Some(link) = self.link.take() else {
            return;
        };
        let text = &self.text[link.start..];
        let words = link.words + text;
        match link.destination {
            Destination::Open(url) => {
                self.links.push(PlacedLink {
                    range: link.start..self.text.len(),
                    text: links::label(&words, &url),
                    url,
                });
                // The link belongs right below its picture, not below the text that follows.
                if link.has_image {
                    self.searched = self.text.len();
                    self.flush();
                }
            }
            Destination::Shown(path) => {
                let label = links::label(&words, &path);
                // Adding only what is missing keeps the bold and the line breaks of the words.
                match label.strip_prefix(&text.trim().replace('\n', " ")) {
                    Some(missing) => self.add_run(missing),
                    None => {
                        self.text.truncate(link.start);
                        while self.styles.pop_if(|(at, _)| *at >= link.start).is_some() {}
                        self.add_run(&label);
                    }
                }
            }
            Destination::TextOnly => {}
        }
        self.searched = self.text.len();
    }

    fn start_image(&mut self, source: &str) {
        if let Some(image) = &mut self.image {
            image.nested += 1;
            return;
        }
        if self.html.is_hiding() {
            return;
        }
        if let Some(link) = &mut self.link {
            link.words.push_str(&self.text[link.start..]);
            link.start = 0;
            link.has_image = true;
        }
        self.flush();
        self.image = Some(OpenImage {
            source: clean(source),
            alt: String::new(),
            nested: 0,
        });
    }

    /// 代わりの文字を読み終えた。画像か、出せないことを伝える文を置く。
    fn end_image(&mut self, images: &mut TabImages) {
        if let Some(image) = &mut self.image
            && image.nested > 0
        {
            image.nested -= 1;
            return;
        }
        let Some(OpenImage { source, alt, .. }) = self.image.take() else {
            return;
        };
        self.after_br = false;
        let alt = alt.replace('\n', " ");
        let alt = alt.trim();
        if let Some(link) = &mut self.link {
            link.words.push_str(alt);
        }
        let last_part = || source.rsplit(['/', '\\']).find(|part| !part.is_empty());
        let name = match alt {
            "" => last_part().unwrap_or_default(),
            _ => alt,
        };
        let fallback = format!("{}（画像を表示できません）", images::head(name));
        match images.load(&source) {
            Ok(image) => self.push(BlockBody::Image(BlockImage {
                bytes: image.bytes,
                width: image.width,
                name: name.to_owned(),
                fallback,
                source,
            })),
            Err(_) => {
                self.add_run(&fallback);
                self.searched = self.text.len();
                self.flush();
            }
        }
    }

    /// 入れ子を 1 段深くする。
    fn nest(&mut self) {
        self.depth += 1;
        self.too_deep |= self.depth > usize::from(MAX_DEPTH);
    }

    /// 行内コードなど、HTML の読み手を通らず、URL も探さない文を足す。隠している間は足さない。
    fn add_visible(&mut self, text: &str) {
        if !self.html.is_hiding() {
            self.find_urls();
            self.add_run(text);
            self.searched = self.text.len();
        }
    }

    /// 今の字の形で文を足す。画像の中なら、代わりの文字へ足す。
    fn add_run(&mut self, text: &str) {
        self.after_br &= text.is_empty();
        if let Some(image) = &mut self.image {
            image.alt.push_str(text);
            return;
        }
        let style = (self.bold > 0, self.italic > 0);
        if !text.is_empty() && self.styles.last().is_none_or(|(_, last)| *last != style) {
            self.styles.push((self.text.len(), style));
        }
        self.text.push_str(text);
    }

    /// 前に探した所の後ろから、そのままの URL を探す。リンクの字の中では探さない。
    fn find_urls(&mut self) {
        let from = self.searched;
        if self.link.is_none() {
            for found in links::bare_urls(&self.text[from..]) {
                let range = from + found.start..from + found.end;
                let url = self.text[range.clone()].to_owned();
                self.links.push(PlacedLink {
                    range,
                    text: url.clone(),
                    url,
                });
            }
        }
        self.searched = self.text.len();
    }

    /// 溜めた文と押せるリンクを塊にする。終わりに続くリンクの字と、前と後ろに残る空白は落とす。
    fn flush(&mut self) {
        self.find_urls();
        let text = std::mem::take(&mut self.text);
        let styles = std::mem::take(&mut self.styles);
        let links = std::mem::take(&mut self.links);
        self.searched = 0;
        self.after_br = false;

        let mut end = text.trim_ascii_end().len();
        for link in links.iter().rev() {
            let after = text.get(link.range.end..end).unwrap_or_default();
            if !after.trim().is_empty() {
                break;
            }
            // Full-width blanks count as the author's text only where no link was taken out.
            end = text[..link.range.start.min(end)].trim_end().len();
        }
        let kept = &text[..end];
        let start = kept.len() - kept.trim_ascii_start().len();
        let ends = styles.iter().skip(1).map(|(at, _)| *at);
        let runs: Vec<_> = styles
            .iter()
            .zip(ends.chain([text.len()]))
            .filter_map(|(&(at, (bold, italic)), next)| {
                let text = kept.get(at.max(start)..next.min(kept.len()))?;
                (!text.is_empty()).then(|| TextRun {
                    text: text.to_owned(),
                    bold,
                    italic,
                })
            })
            .collect();
        if !runs.is_empty() {
            self.push(BlockBody::Text(runs));
        }
        for PlacedLink { text, url, .. } in links {
            self.push(BlockBody::Link { text, url });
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

    /// 今いる所に塊を足す。マスの中なら、段も記号も付けずにマスへ足す。
    fn push(&mut self, body: BlockBody) {
        if let Some(cell) = &mut self.cell {
            cell.push(Block {
                depth: 0,
                quoted: false,
                heading: 0,
                marker: String::new(),
                body,
            });
            return;
        }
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
