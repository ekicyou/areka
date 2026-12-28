//! # segment — 分かち書き境界の計算（純粋層・budouy 消費の唯一の場所）
//!
//! `TextItem` 列を **run**（`TextItem::LineBreak`・`TextItem::CursorMove`・`TextItem::Seam` で区切られた
//! 極大 `Glyph` 列）単位で budouy によりセグメント化し、glyph 通し番号上の塊境界列 [`SegmentPlan`] へ
//! 写す。budouy への依存はこのモジュールに封じ込め、layout は [`SegmentPlan`] 値のみを
//! 消費する（budouy 非依存で判断分岐を全網羅できる）。
//!
//! **層規律**: 純粋層——`windows` 系 crate 非依存（budouy も非 windows 依存）。
//!
//! ## 計算規則
//!
//! - **run 分割規則**: `TextItem::LineBreak`・`TextItem::CursorMove`（`\_l`）・`TextItem::Seam` で区切られた
//!   各極大 `Glyph` 列を独立に budouy へかけ、run をまたいで塊を結合しない。空 run（連続する
//!   区切りの間・先頭/末尾の区切り）は塊を生まない。
//! - **書き足しの境目**（`TextItem::Seam`）: 境目で終わる run は、境目の `tail`（切った字の残り）を
//!   後ろにつないで budouy へかける。塊の形は切る前と同じになり、残った字で始まる塊の `len` は
//!   `tail` に入った分も数える。`tail` の字は通し番号を消費せず、`tail` の中で始まる塊は捨てる。
//! - **glyph index 写像**: glyph 通し番号は **全 items 中の `Glyph` のみ**を
//!   0 起点で数えた値（visible gate と同じ数え方——`LineBreak`・`CursorMove`・`Seam` は番号を消費しない）。
//!   run の文字列は各グリフ（書記素クラスタ）の文字列の連結。budouy `parse(&str) -> Vec<String>`
//!   の各チャンクのバイト長を `assign_items_to_chunks` へ渡し、各グリフを「先頭バイトが属する
//!   塊」へ入れて `(start, len)` へ写す。チャンクの境界がクラスタの途中に落ちても（例:
//!   「か゚」の結合文字の手前）クラスタは前の塊に入り割れず、空になった塊は生まないので、
//!   写像は無損失（全グリフをちょうど一度ずつ被覆）。
//! - **何で区切るか**: [`segment_plan`] は渡された `items` の全部で区切る（見えている字だけには
//!   切らない）。字は台本のタグとタグの間のひと続きごとに別の時刻に届くので、届いた字の列は
//!   台詞の途中までのことが多い。何を渡すかは呼び手が決める——再生の前に知らされた台本の全部から
//!   作った区間の全文（`lookahead.rs` の `TalkLookahead` が区間ごとに 1 度だけ区切る）と、
//!   `arrange_lines`（`actor_arrange.rs`）が全文を持たないとき・届いた字の列が全文の先頭と
//!   食い違うときに区切る届いた字の列の 2 通り。後者は字が届くたびに末尾の塊が変わりうるので、
//!   [`BreakMemo`] が前の区切りを残し、開いている run（最後の区切りの後ろ）の後ろだけを区切り
//!   直す（結果は [`segment_plan`] と同じ）。
//! - **budouy Parser のライフサイクル**: `static PARSER: OnceLock<budouy::Parser>` を
//!   モジュール内部に持ち、初回のみ `budouy::model::load_default_japanese_parser()`（infallible・
//!   vendored-models 同梱データのロードのみ＝ネットワーク/ファイル I/O なし）でロードして
//!   以後は再利用する。同一入力 → 同一境界（決定論・オフライン CI 整合）。
//!
//! ## 不変条件（Postconditions / Invariants）
//!
//! - segments は昇順・互いに素・全 `Glyph` をちょうど一度ずつ被覆・各塊は単一 run 内
//!   （境目の `tail` を数えた分の `len` は除いて見る）。
//! - budouy チャンクの連結は run の原文字列（境目の `tail` を含む）と一致（無損失）。
//! - 同一 items → 同一 plan（決定論）。

use std::sync::OnceLock;

use crate::state::TextItem;

/// 1 塊（分かち書きセグメント）。glyph は全 items 中の `Glyph` 通し番号（0 起点）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    /// 塊先頭の glyph 通し番号。
    pub start: usize,
    /// 塊のグリフ数（≥ 1）。塊が書き足しの境目をまたいで切られていれば、境目の `tail` に入った
    /// 字も数える（切る前の長さ）。このとき `start + len` は次の塊の `start` を越える。
    pub len: usize,
}

/// 全 items から計算した塊境界列（run 内で連続・run を跨がない・全グリフを被覆）。
///
/// 不変条件: `segments` は昇順・全 `Glyph` を被覆・各塊は単一 run 内。境目の `tail` を数えた
/// `len` を除いて互いに素。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SegmentPlan {
    /// 塊境界列（`start` は狭義の昇順・被覆）。
    segments: Vec<Segment>,
}

impl SegmentPlan {
    /// `glyph_index` を先頭とする塊（存在すれば）。layout のゲート③が塊先頭検出に使う。
    ///
    /// 塊の先頭は狭義の昇順ゆえ、先頭が `glyph_index` に一致する塊は高々 1 個で、
    /// 先頭で二分探索できる（配置の字ごとに呼ばれる）。
    pub fn segment_starting_at(&self, glyph_index: usize) -> Option<Segment> {
        self.segments
            .binary_search_by_key(&glyph_index, |s| s.start)
            .ok()
            .map(|i| self.segments[i])
    }

    /// 全塊の昇順列（テスト・診断用）。
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// 境目の `tail` の中で始まる塊を捨てる（`next_glyph`＝境目の次のグリフの通し番号）。
    fn drop_tail_only(&mut self, next_glyph: usize) {
        let keep = self.segments.partition_point(|s| s.start < next_glyph);
        self.segments.truncate(keep);
    }

    /// 塊境界列から直接 [`SegmentPlan`] を組む（テスト専用の手組み注入口）。
    ///
    /// budouy に依存せず layout ゲート③の判断分岐（塊先決・縮退・plan 非被覆）を全網羅
    /// するため、layout.rs のテストが正準/不整合な plan を任意に構築する用途に限る。
    #[cfg(test)]
    pub(crate) fn from_segments(segments: Vec<Segment>) -> Self {
        SegmentPlan { segments }
    }
}

/// budouy 既定日本語 parser（初回のみロード・以後再利用）。
///
/// `budouy::Parser: Sync + Send` ゆえ `OnceLock` static で
/// よい（`thread_local!` への退避は不要）。`load_default_japanese_parser` は infallible。
static PARSER: OnceLock<budouy::Parser> = OnceLock::new();

/// 渡された items の全部（区間の全文、または届いた字の列——モジュール doc「何で区切るか」）から
/// run 別に分かち書き境界を計算する（純関数・決定論）。
pub fn segment_plan(items: &[TextItem]) -> SegmentPlan {
    let mut plan = SegmentPlan::default();
    let mut glyph_index: usize = 0;
    let mut run_text = String::new();
    let mut run_item_lens: Vec<usize> = Vec::new();
    let mut run_start = glyph_index;

    let flush_run =
        |segments: &mut Vec<Segment>, run_text: &str, run_item_lens: &[usize], run_start: usize| {
            segments.extend(run_segments(run_text, run_item_lens, run_start));
        };

    for item in items {
        match item {
            TextItem::Glyph { text } => {
                run_text.push_str(text);
                run_item_lens.push(text.len());
                glyph_index += 1;
            }
            TextItem::LineBreak { .. } => {
                flush_run(&mut plan.segments, &run_text, &run_item_lens, run_start);
                run_text.clear();
                run_item_lens.clear();
                run_start = glyph_index;
            }
            TextItem::CursorMove { .. } => {
                // カーソル指定も run 境界（番号は消費しない）。カーソルジャンプを跨いで塊を結合しない。
                flush_run(&mut plan.segments, &run_text, &run_item_lens, run_start);
                run_text.clear();
                run_item_lens.clear();
                run_start = glyph_index;
            }
            TextItem::Seam { tail } => {
                for (text, _) in tail.iter() {
                    run_text.push_str(text);
                    run_item_lens.push(text.len());
                }
                flush_run(&mut plan.segments, &run_text, &run_item_lens, run_start);
                plan.drop_tail_only(glyph_index);
                run_text.clear();
                run_item_lens.clear();
                run_start = glyph_index;
            }
        }
    }
    flush_run(&mut plan.segments, &run_text, &run_item_lens, run_start);

    plan
}

/// 1 つの run を budouy で区切り、塊の列にする（字の無い run は塊を生まない）。
fn run_segments(run_text: &str, run_item_lens: &[usize], run_start: usize) -> Vec<Segment> {
    if run_text.is_empty() {
        return Vec::new();
    }
    let parser = PARSER.get_or_init(budouy::model::load_default_japanese_parser);
    #[cfg(test)]
    SEGMENTED_CHARS.with(|c| c.set(c.get() + run_text.chars().count()));
    let chunk_byte_lens: Vec<usize> = parser.parse(run_text).iter().map(String::len).collect();
    // 前提（塊の連結＝run の文字列）は debug_assert だけで確かめる。作り直しのたびに
    // 走るので、崩れても記録は出さず最後の塊へまとめる。
    debug_assert_eq!(chunk_byte_lens.iter().sum::<usize>(), run_text.len());
    assign_items_to_chunks(&chunk_byte_lens, run_item_lens, run_start)
}

/// ひと続きの字（1 要素が 1 つの見た目の字）の、各塊の先頭の字の位置（昇順・空でなければ 0 で始まる）。
pub(crate) fn run_starts(clusters: &[&str]) -> Vec<usize> {
    let item_lens: Vec<usize> = clusters.iter().map(|c| c.len()).collect();
    run_segments(&clusters.concat(), &item_lens, 0)
        .iter()
        .map(|s| s.start)
        .collect()
}

/// run の各アイテムを「先頭バイトが属する塊」へ割り当て、空でない塊を序数の列にする（純粋・budouy 非依存）。
/// `chunk_byte_lens`: budouy の各塊のバイト長（連結が run の文字列と一致する前提）。
/// `item_byte_lens`: run の各アイテムの文字列のバイト長（序数順）。
///
/// 塊の末尾がアイテムの途中に落ちたら、そのアイテムは前の塊に入る（境界を後ろへ寄せる）。
/// どのアイテムも始まらない塊は `Segment` を生まない。塊の合計を超える位置のアイテム
/// （前提が崩れたときだけ）は最後の塊へ入れる（記録は出さない）。
fn assign_items_to_chunks(
    chunk_byte_lens: &[usize],
    item_byte_lens: &[usize],
    run_start: usize,
) -> Vec<Segment> {
    let last_chunk = chunk_byte_lens.len().saturating_sub(1);
    let mut segments: Vec<Segment> = Vec::new();
    let mut chunk = 0usize;
    let mut chunk_end = chunk_byte_lens.first().copied().unwrap_or(0);
    let mut segment_chunk: Option<usize> = None;
    let mut item_start = 0usize;

    for (i, &item_len) in item_byte_lens.iter().enumerate() {
        while item_start >= chunk_end && chunk < last_chunk {
            chunk += 1;
            chunk_end += chunk_byte_lens[chunk];
        }
        match segments.last_mut() {
            Some(seg) if segment_chunk == Some(chunk) => seg.len += 1,
            _ => {
                segments.push(Segment {
                    start: run_start + i,
                    len: 1,
                });
                segment_chunk = Some(chunk);
            }
        }
        item_start += item_len;
    }
    segments
}

#[cfg(test)]
thread_local! {
    /// 区切りにかけた字の数（`budouy` に渡した `char` の数・伸ばしと `segment_plan` の両方で足す）。
    pub(crate) static SEGMENTED_CHARS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// 届いた字の区切りの覚え: 鍵は（書き直した回数, 項目の数）。書き直した回数（消した回数と、追記の
/// 始まりで切った回数の和）が同じ間、項目は後ろへ足されるだけなので、閉じた run の区切りは
/// そのまま残し、開いている run だけを後ろから区切り直す。返す計画はいつも `segment_plan(items)` と同じ。
#[derive(Default)]
pub(crate) struct BreakMemo {
    /// 覚えた区切りの（書き直した回数, 項目の数）。まだ区切っていなければ `None`。
    key: Option<(u64, usize)>,
    /// 全部の run の塊（閉じた run と開いている run）。
    plan: SegmentPlan,
    /// 開いている run（最後の改行・`\_l`・境目の後ろ）。
    open: OpenRun,
    /// 区切りを計算した回数（伸ばしも 1 回・試験だけの数）。
    #[cfg(test)]
    pub(crate) runs: u32,
}

/// 開いている run の状態（`BreakMemo` の中だけ）。
#[derive(Default)]
struct OpenRun {
    /// run の頭のグリフ通し番号（全 items の Glyph だけを数えた番号）。
    start: usize,
    /// run の字（`budouy` に渡す単位＝`char`）。
    chars: Vec<char>,
    /// run の各グリフの頭の字の位置（`chars` の添字・昇順）。
    glyph_heads: Vec<usize>,
    /// run の境目（字の位置・昇順・`budouy` の答え）。
    boundaries: Vec<usize>,
    /// 前に決めたときの `chars` の長さ（決め直す所の頭の目安）。
    settled: usize,
    /// 前に決めたときのグリフの数。
    settled_glyphs: usize,
}

impl OpenRun {
    fn starting_at(start: usize) -> Self {
        OpenRun {
            start,
            ..OpenRun::default()
        }
    }

    fn push(&mut self, text: &str) {
        self.glyph_heads.push(self.chars.len());
        self.chars.extend(text.chars());
    }

    /// run の次のグリフの通し番号。
    fn next_glyph(&self) -> usize {
        self.start + self.glyph_heads.len()
    }
}

impl BreakMemo {
    /// 鍵が前と同じなら覚えた区切り、項目が増えたなら後ろだけ伸ばした区切り、
    /// 書き直した回数が変わったか項目が減ったなら作り直した区切りを返す。
    pub(crate) fn plan(&mut self, rewrites: u64, items: &[TextItem]) -> &SegmentPlan {
        let key = (rewrites, items.len());
        let from = match self.key {
            Some(k) if k == key => return &self.plan,
            Some((r, n)) if r == rewrites && n < items.len() => n,
            _ => {
                self.plan = SegmentPlan::default();
                self.open = OpenRun::default();
                0
            }
        };
        #[cfg(test)]
        {
            self.runs += 1;
        }
        for item in &items[from..] {
            match item {
                TextItem::Glyph { text } => self.open.push(text),
                TextItem::LineBreak { .. } | TextItem::CursorMove { .. } => {
                    self.settle();
                    self.open = OpenRun::starting_at(self.open.next_glyph());
                }
                TextItem::Seam { tail } => {
                    let next = self.open.next_glyph();
                    for (text, _) in tail.iter() {
                        self.open.push(text);
                    }
                    self.settle();
                    self.plan.drop_tail_only(next);
                    self.open = OpenRun::starting_at(next);
                }
            }
        }
        self.settle();
        self.key = Some(key);
        &self.plan
    }

    /// 開いている run を決め直す。
    ///
    /// 字 `i` の前の境目は `budouy` 0.2.2 では `chars[i-3..i+3)` だけで決まるので、後ろへ字が
    /// 足されて変わりうるのは前の長さ `L` の 2 字前から後ろだけ。そこへ左の文脈 3 字をつけて渡す。
    fn settle(&mut self) {
        let open = &mut self.open;
        let (l, l2) = (open.settled, open.chars.len());
        let g = open.glyph_heads.len();
        if l == l2 && g == open.settled_glyphs {
            return;
        }
        // 字の無い run は塊を作らない（`segment_plan` の空 run と同じ）。
        if l2 == 0 {
            open.settled_glyphs = g;
            return;
        }
        // 決め直す境目の頭 p と左の文脈の頭 s。
        let p = l.saturating_sub(2).max(1);
        let s = p.saturating_sub(3);
        if l2 != l {
            let keep = open.boundaries.partition_point(|&b| b < p);
            open.boundaries.truncate(keep);
            let text: String = open.chars[s..].iter().collect();
            #[cfg(test)]
            SEGMENTED_CHARS.with(|c| c.set(c.get() + (l2 - s)));
            let parser = PARSER.get_or_init(budouy::model::load_default_japanese_parser);
            open.boundaries.extend(
                parser
                    .parse_boundaries(&text)
                    .into_iter()
                    .map(|b| b + s)
                    .filter(|&b| b >= p),
            );
        }
        // 決め直す最初のグリフ j0（L = 0 なら塊はまだ無い）。
        let j0 = if l == 0 {
            0
        } else {
            open.glyph_heads.partition_point(|&h| h < p)
        };
        let segments = &mut self.plan.segments;
        if j0 >= 1 {
            let cut = open.start + j0;
            let keep = segments.partition_point(|seg| seg.start < cut);
            segments.truncate(keep);
            if let Some(last) = segments.last_mut() {
                last.len = cut - last.start;
            }
        }
        // グリフの頭の字の間（前のグリフの頭, このグリフの頭］に境目があれば新しい塊。
        for j in j0..g {
            let head = open.glyph_heads[j];
            let split = j == 0 || {
                let prev = open.glyph_heads[j - 1];
                let at = open.boundaries.partition_point(|&b| b <= prev);
                open.boundaries.get(at).is_some_and(|&b| b <= head)
            };
            match segments.last_mut() {
                Some(seg) if !split => seg.len += 1,
                _ => segments.push(Segment {
                    start: open.start + j,
                    len: 1,
                }),
            }
        }
        open.settled = l2;
        open.settled_glyphs = g;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 文字列を `TextItem::Glyph` 列へ（run 構築ヘルパ・クラスタの定義点で切る）。
    fn glyphs(s: &str) -> Vec<TextItem> {
        areka_sakura::cluster::clusters(s)
            .map(TextItem::glyph)
            .collect()
    }

    /// 明示改行マーカー（ratio は境界計算に無関係——LineBreak であることだけが効く）。
    fn br() -> TextItem {
        TextItem::LineBreak { ratio: 1.0 }
    }

    /// plan の各塊が被覆するグリフ列（run 別ではなく全 items 通し番号上のクラスタ列）を復元する。
    /// items 中の Glyph のみを通し番号順に並べた列を、各 Segment の [start, start+len) で切り出す。
    fn glyph_chars(items: &[TextItem]) -> Vec<&str> {
        items
            .iter()
            .filter_map(|it| match it {
                TextItem::Glyph { text } => Some(&**text),
                TextItem::LineBreak { .. }
                | TextItem::CursorMove { .. }
                | TextItem::Seam { .. } => None,
            })
            .collect()
    }

    // ── run 分割（LineBreak をまたいで塊を結合しない） ──

    #[test]
    fn segments_never_span_a_line_break() {
        let mut items = glyphs("今日はいい天気");
        items.push(br());
        items.extend(glyphs("明日も晴れ"));

        // run1 は glyph 通し番号 0..7、run2 は 7..12（LineBreak は番号を消費しない）。
        let run1_end = 7; // "今日はいい天気" は 7 char
        let plan = segment_plan(&items);

        for seg in plan.segments() {
            let seg_end = seg.start + seg.len;
            let wholly_in_run1 = seg_end <= run1_end;
            let wholly_in_run2 = seg.start >= run1_end;
            assert!(
                wholly_in_run1 || wholly_in_run2,
                "塊 {seg:?} が run 境界 {run1_end} をまたいでいる"
            );
        }
        assert!(
            plan.segment_starting_at(run1_end).is_some(),
            "run2 の先頭 glyph {run1_end} を先頭とする塊が無い（run 境界がハードカットでない）"
        );
    }

    // ── 被覆・無損失（昇順・互いに素・全グリフをちょうど一度） ──

    #[test]
    fn single_run_segments_cover_all_glyphs_losslessly() {
        let items = glyphs("今日はいい天気ですね");
        let all = glyph_chars(&items);
        let n = all.len();
        let plan = segment_plan(&items);

        let mut expected_start = 0usize;
        for seg in plan.segments() {
            assert_eq!(seg.start, expected_start, "隙間/重複がある: {seg:?}");
            assert!(seg.len >= 1, "空塊がある: {seg:?}");
            expected_start += seg.len;
        }
        assert_eq!(
            expected_start, n,
            "全グリフを被覆していない（末尾に到達しない）"
        );

        let mut reconstructed: Vec<&str> = Vec::new();
        for seg in plan.segments() {
            reconstructed.extend_from_slice(&all[seg.start..seg.start + seg.len]);
        }
        assert_eq!(
            reconstructed, all,
            "塊 range からの復元が原文と不一致（損失あり）"
        );
    }

    // ── glyph 通し番号は LineBreak を数えない ──

    #[test]
    fn glyph_index_ignores_line_break() {
        // [G, G, LineBreak, G]: run2 の先頭 glyph 通し番号は 2（LineBreak は消費しない・3 でない）。
        let items = vec![
            TextItem::glyph("a"),
            TextItem::glyph("b"),
            br(),
            TextItem::glyph("c"),
        ];
        let plan = segment_plan(&items);

        let seg = plan
            .segment_starting_at(2)
            .expect("run2 の先頭 glyph 通し番号は 2 のはず（LineBreak を数えない）");
        assert_eq!(seg, Segment { start: 2, len: 1 });
        assert!(plan.segment_starting_at(3).is_none());
    }

    /// `CursorMove` も run の区切り——`[字, 字, CursorMove, 字]` の 3 字目（番号 2）から
    /// 塊が始め直される（`\_l` をまたいで塊を結ばない・番号は消費しない）。
    #[test]
    fn cursor_move_restarts_the_run() {
        let items = vec![
            TextItem::glyph("a"),
            TextItem::glyph("b"),
            TextItem::CursorMove {
                x: crate::state::CursorCoord::Omitted,
                y: crate::state::CursorCoord::Omitted,
            },
            TextItem::glyph("c"),
        ];
        let plan = segment_plan(&items);
        assert_eq!(
            plan.segment_starting_at(2),
            Some(Segment { start: 2, len: 1 })
        );
        assert!(plan.segment_starting_at(3).is_none());
    }

    /// 塊が数千の全文でも、塊の頭の探し（二分探索）は全部の番号で端から探したのと同じ。
    #[test]
    fn segment_starting_at_matches_linear_search_on_thousands_of_segments() {
        let mut items = Vec::new();
        for k in 0..400 {
            items.extend(glyphs("今日はいい天気ですね。明日も晴れるといいな"));
            if k % 7 == 6 {
                items.push(br());
            }
        }
        let plan = segment_plan(&items);
        assert!(plan.segments().len() > 2000, "{}", plan.segments().len());
        let n = glyph_chars(&items).len();
        for i in 0..=n {
            let linear = plan.segments().iter().copied().find(|s| s.start == i);
            assert_eq!(plan.segment_starting_at(i), linear, "番号 {i}");
        }
    }

    // ── 空入力・LineBreak のみ・先頭/末尾/連続 LineBreak → 空 run は塊を生まない ──

    #[test]
    fn empty_items_yield_empty_plan() {
        let plan = segment_plan(&[]);
        assert!(plan.segments().is_empty());
        assert_eq!(plan, SegmentPlan::default());
    }

    #[test]
    fn only_line_breaks_yield_empty_plan() {
        let items = vec![br(), br(), br()];
        let plan = segment_plan(&items);
        assert!(
            plan.segments().is_empty(),
            "LineBreak のみ（空 run のみ）は塊を生まない: {:?}",
            plan.segments()
        );
    }

    #[test]
    fn leading_trailing_and_consecutive_line_breaks_produce_no_empty_segments() {
        // 先頭 LineBreak・連続 LineBreak・末尾 LineBreak を含む: 空 run は塊を生まず、
        // 実グリフ run のみが塊化される。通し番号は LineBreak を数えない。
        let mut items = vec![br()]; // 先頭 LineBreak（空 run）
        items.extend(glyphs("あい")); // run: glyph 0..2
        items.push(br());
        items.push(br()); // 連続 LineBreak（間の run は空）
        items.extend(glyphs("うえお")); // run: glyph 2..5
        items.push(br()); // 末尾 LineBreak（後続 run は空）

        let plan = segment_plan(&items);
        // 空塊なし・全塊 len>=1・被覆は 0..5。
        let mut expected_start = 0usize;
        for seg in plan.segments() {
            assert_eq!(seg.start, expected_start);
            assert!(seg.len >= 1);
            expected_start += seg.len;
        }
        assert_eq!(expected_start, 5, "実グリフ 5 個を過不足なく被覆");
        // 最初の実 run は glyph 0 起点、2 番目の実 run は glyph 2 起点（LineBreak を数えない）。
        assert!(plan.segment_starting_at(0).is_some());
        assert!(plan.segment_starting_at(2).is_some());
    }

    // ── ASCII/記号混在 run の受理（panic しない） ──

    #[test]
    fn ascii_and_symbol_mixed_run_is_accepted() {
        let items = glyphs("Hello, world! 今日は。");
        let all = glyph_chars(&items);
        let n = all.len();
        let plan = segment_plan(&items);

        // panic せず、被覆は保たれる。
        let mut expected_start = 0usize;
        for seg in plan.segments() {
            assert_eq!(
                seg.start, expected_start,
                "混在 run でも隙間/重複なし: {seg:?}"
            );
            assert!(seg.len >= 1);
            expected_start += seg.len;
        }
        assert_eq!(expected_start, n, "混在 run でも全グリフ被覆");
    }

    // ── 代表和文の実境界ピン（vendored モデルの回帰檻） ──

    /// 代表和文が >=2 塊へ分かれ、`segment_plan` の境界が budouy の実際の分割
    /// （チャンク長）と一致することをピンする。
    #[test]
    fn representative_japanese_boundaries_match_budouy_chunks() {
        let sentence = "今日はいい天気ですね";
        let items = glyphs(sentence);
        let plan = segment_plan(&items);

        // 期待境界を budouy の生 API から直接算出（実装と独立に同じ真実源を引く）。
        let parser = budouy::model::load_default_japanese_parser();
        let chunks: Vec<String> = parser.parse(sentence);
        assert!(
            chunks.len() >= 2,
            "代表和文が単一塊に潰れている（分かち書きが機能していない）: {chunks:?}"
        );

        let mut expected: Vec<Segment> = Vec::new();
        let mut start = 0usize;
        for chunk in &chunks {
            let len = chunk.chars().count();
            expected.push(Segment { start, len });
            start += len;
        }
        assert_eq!(
            plan.segments(),
            expected.as_slice(),
            "segment_plan の境界が budouy の実チャンク境界と不一致"
        );
    }

    // ── 塊をクラスタの序数へ写す規則（budouy 無し・手組みの数で全分岐） ──

    /// 塊の末尾とアイテムの末尾が一致する: 塊ごとにそのまま 1 つの Segment になる。
    #[test]
    fn assign_chunk_ends_on_item_boundaries() {
        let segs = assign_items_to_chunks(&[3, 6], &[3, 3, 3], 10);
        assert_eq!(
            segs,
            vec![Segment { start: 10, len: 1 }, Segment { start: 11, len: 2 }]
        );
    }

    /// 塊の末尾がアイテムの途中に落ちる: そのアイテムは前の塊へ入り、次の塊が短くなる。
    #[test]
    fn assign_chunk_end_inside_an_item_moves_the_item_to_the_earlier_chunk() {
        // 塊 [0,2) [2,6)・アイテム [0,3) [3,6): 境界 2 はアイテム 0 の途中。
        let segs = assign_items_to_chunks(&[2, 4], &[3, 3], 0);
        assert_eq!(
            segs,
            vec![Segment { start: 0, len: 1 }, Segment { start: 1, len: 1 }]
        );
    }

    /// 塊が丸ごと 1 つのアイテムの中に入る: 数が 0 の塊は Segment を生まない。
    #[test]
    fn assign_chunk_inside_an_item_yields_no_empty_segment() {
        // 塊 [0,1) [1,2) [2,6)・アイテム [0,3) [3,6): 真ん中の塊にはどのアイテムも始まらない。
        let segs = assign_items_to_chunks(&[1, 1, 4], &[3, 3], 0);
        assert_eq!(
            segs,
            vec![Segment { start: 0, len: 1 }, Segment { start: 1, len: 1 }]
        );
    }

    /// 塊の合計を超える位置のアイテム（前提が崩れたときだけ）は最後の塊へ入る。
    #[test]
    fn assign_items_past_the_last_chunk_join_the_last_chunk() {
        let segs = assign_items_to_chunks(&[3, 3], &[3, 3, 3, 3], 5);
        assert_eq!(
            segs,
            vec![Segment { start: 5, len: 1 }, Segment { start: 6, len: 3 }]
        );
        // 塊が 1 つも無くても、アイテムを落とさず 1 つの塊にまとめる。
        let segs = assign_items_to_chunks(&[], &[3, 3], 0);
        assert_eq!(segs, vec![Segment { start: 0, len: 2 }]);
    }

    /// budouy の実物が結合文字 U+309A の手前で切る「か゚き゚く゚の話」でも、
    /// クラスタを割らずに塊の数を `[1, 2, 1, 1]`（合計 5＝クラスタ数）へ写す。
    #[test]
    fn budouy_chunk_boundary_inside_a_cluster_keeps_the_cluster_whole() {
        let sentence = "か\u{309A}き\u{309A}く\u{309A}の話";
        // 前提: budouy の塊の境界がクラスタの途中に落ちる例であること。
        let parser = budouy::model::load_default_japanese_parser();
        assert_eq!(
            parser.parse(sentence),
            vec!["か", "\u{309A}き\u{309A}く", "\u{309A}の", "話"],
            "budouy の塊が調査時と変わった"
        );

        let items = glyphs(sentence);
        assert_eq!(items.len(), 5, "クラスタは 5 つ");
        let lens: Vec<usize> = segment_plan(&items)
            .segments()
            .iter()
            .map(|seg| seg.len)
            .collect();
        assert_eq!(lens, vec![1, 2, 1, 1]);
    }
    // ── 目印の字（U+FFFC）の前後の改行の候補 ──

    /// budouy は目印の字の直後に塊の境を置かない（印は後ろの字と同じ塊に入る）ので、分かち書きの
    /// 折り返しでは印と選択肢の頭の字が別の行に分かれない。境は印の前には置かれうる
    /// （「どうする？」｜「￼は」｜「い」）。塊が 1 行より長いときの字単位の縮退と validrect の
    /// 無条件の折り返しは、この塊に依らない（別の行に分かれうる）。
    #[test]
    fn budouy_never_breaks_right_after_the_marker_glyph() {
        let m = crate::inline_marker::MARKER_GLYPH;
        let pinned = glyphs(&format!("どうする？{m}はい"));
        assert_eq!(
            segment_plan(&pinned).segments(),
            [
                Segment { start: 0, len: 5 },
                Segment { start: 5, len: 2 },
                Segment { start: 7, len: 1 },
            ]
        );
        for s in [
            format!("{m}はい"),
            format!("{m}はい{m}いいえ"),
            format!("{m}{m}はい"),
            format!("今日は{m}いい天気ですね"),
            format!("{m}Yes"),
            format!("{m}選択肢その一"),
            format!("天気{m}晴れ"),
        ] {
            let items = glyphs(&s);
            let plan = segment_plan(&items);
            for (i, g) in glyph_chars(&items).iter().enumerate() {
                if *g == m && i + 1 < items.len() {
                    assert!(
                        plan.segment_starting_at(i + 1).is_none(),
                        "{s:?}: 印の直後（{}）に塊の境がある: {:?}",
                        i + 1,
                        plan.segments()
                    );
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "segment_grow_tests.rs"]
mod grow_tests;

#[cfg(test)]
#[path = "segment_seam_tests.rs"]
mod seam_tests;
