//! 書き足しのつなぎ目（`TextItem::Seam`）が、禁則とぶら下げの配置（`WrapPlan::Typeset`）で残った字を
//! 動かさないことの檻。
//!
//! 共通の前提は `layout_typeset_tests.rs` と同じ（全角の送り幅 10・半角 5。表の幅は全角を 1 と数える）。
//! 字の列は、本番と同じく台詞を追記の始まり（`\C`）で切って作る。

use std::sync::Arc;

use areka_sakura::cluster::cluster_count;
use dola::TimePoint;
use dola::cue::{ActorKey, CueCommand, TalkCue};
use dola::time::testing::{at_ms, ms};

use super::typeset_tests::{CHAR, MARKS, MODES, PHRASE, region, texts};
use super::{FixedMetrics, GlyphMetrics, LayoutEngine, PositionedLine, WrapPlan};
use crate::region::TextRegion;
use crate::segment::segment_plan;
use crate::state::{TextItem, TextLayerState};
use crate::typeset_plan::{TypesetPlan, TypesetRule, typeset_plan};
use crate::wrap::HangingPunctuation::{AllowEnd, None as NoHang};
use crate::wrap::LineBreakRule::{Anywhere, Loose, Normal, Strict};
use crate::wrap::{HangingPunctuation, LineBreakRule, Typesetting, WrapMode};
use crate::writing::WritingMode;

fn rule(wrap: WrapMode, line_break: LineBreakRule, hanging: HangingPunctuation) -> TypesetRule {
    TypesetRule {
        wrap,
        typesetting: Typesetting {
            line_break,
            hanging,
        },
    }
}

/// 1 字ずつ時刻をつけて届く台詞。
#[derive(Clone, Default)]
struct Talk {
    state: TextLayerState,
    /// 次の字の届く時刻（ミリ秒）。
    now: u32,
}

impl Talk {
    /// 台詞を足す（`\n` は改行）。
    fn say(&self, s: &str) -> Talk {
        let mut talk = self.clone();
        for (n, line) in s.split('\n').enumerate() {
            if n > 0 {
                talk.apply(0, CueCommand::NewLine { ratio: 1.0 });
            }
            talk.apply(
                250 * cluster_count(line) as u32,
                CueCommand::Text(line.into()),
            );
        }
        talk
    }

    fn apply(&mut self, duration: u32, command: CueCommand) {
        self.state.apply_cue(&TalkCue::scheduled(
            TimePoint::ZERO,
            ms(self.now),
            ActorKey::from("0"),
            command,
            ms(duration),
        ));
        self.now += duration;
    }

    /// 先頭の `keep` 字が現れた時点で追記を始める。
    fn cut(&self, keep: usize) -> Talk {
        let mut talk = self.clone();
        let at = self.times()[keep - 1];
        talk.state.apply_append(|_| at, |_| None);
        assert_eq!(talk.len(), keep, "残した字の数");
        talk.now = (0u32..).find(|&t| at_ms(t.into()) >= at).expect("次の時刻");
        talk
    }

    fn times(&self) -> &[TimePoint] {
        let actor = self.state.actor_state(&"0".into()).expect("字がある");
        actor.reveal().times()
    }

    fn len(&self) -> usize {
        self.times().len()
    }

    fn items(&self) -> &[TextItem] {
        let actor = self.state.actor_state(&"0".into()).expect("字がある");
        actor.items()
    }

    fn plan(&self, rule: TypesetRule) -> TypesetPlan {
        typeset_plan(self.items(), rule)
    }

    fn lines(
        &self,
        plan: &TypesetPlan,
        region: &TextRegion,
        mode: WritingMode,
    ) -> Vec<PositionedLine> {
        LayoutEngine::layout(
            self.items(),
            self.len(),
            region,
            mode,
            10.0,
            &FixedMetrics,
            WrapPlan::Typeset(plan),
        )
    }
}

/// 字ごとの、行の番号・表示する字・行内の位置。
type Place = (usize, Arc<str>, f32);

fn places(lines: &[PositionedLine]) -> Vec<Place> {
    let numbered = lines.iter().enumerate();
    numbered
        .flat_map(|(n, l)| {
            l.glyphs
                .iter()
                .map(move |g| (n, g.text.clone(), g.inline_pos))
        })
        .collect()
}

/// `(残った字, 切られた字, 足した字, 折り返し基準, 絶対上限, 設定, 行)`。
type Case<'a> = (
    &'a str,
    &'a str,
    &'a str,
    i32,
    i32,
    TypesetRule,
    &'a [&'a str],
);

#[test]
fn text_added_after_a_seam_starts_at_the_seam() {
    let char_wrap = |hanging| rule(CHAR, Normal, hanging);
    let phrase = rule(PHRASE, Normal, NoHang);
    let cases: &[Case] = &[
        (
            "あいうす",
            "。",
            "です",
            4,
            4,
            char_wrap(NoHang),
            &["あいう", "すです"],
        ),
        (
            "あいうえ",
            "",
            "。だ",
            4,
            5,
            char_wrap(AllowEnd),
            &["あいうえ。", "だ"],
        ),
        (
            "あいうえ",
            "",
            "」だ",
            4,
            5,
            char_wrap(AllowEnd),
            &["あいうえ", "」だ"],
        ),
        (
            "あいう。",
            "",
            "。え",
            3,
            4,
            char_wrap(AllowEnd),
            &["あいう。", "。え"],
        ),
        (
            "値は12",
            "3",
            "456円",
            4,
            4,
            char_wrap(NoHang),
            &["値は12", "456円"],
        ),
        (
            "イイジャン！",
            "‥‥ええと、",
            "はい",
            9,
            9,
            phrase,
            &["イイジャン！はい"],
        ),
        (
            "あいう",
            "",
            " そうだね。",
            5,
            5,
            phrase,
            &["あいう ", "そうだね。"],
        ),
        ("ab", "", " い", 1, 1, char_wrap(NoHang), &["ab", "い"]),
        // 足した英数字の並びは、つなぎ目の後ろの切れ目でさらに分かれる。
        (
            "値は12",
            "",
            "3456 円、です",
            4,
            4,
            char_wrap(NoHang),
            &["値は12", "3456 ", "円、です"],
        ),
        // 頭の空白の後の改行しない空白は、次の字とまとまって送られる。
        (
            "あいう",
            "",
            " \u{A0}そう",
            5,
            5,
            phrase,
            &["あいう ", "\u{A0}そう"],
        ),
        (
            "あいう",
            "",
            " \u{2060}そう",
            5,
            5,
            char_wrap(NoHang),
            &["あいう ", "\u{2060}そう"],
        ),
    ];
    for &(kept, rest, added, soft, hard, rule, expected) in cases {
        let whole = Talk::default().say(&format!("{kept}{rest}"));
        let cut = whole.cut(cluster_count(kept));
        let more = cut.say(added);
        for mode in MODES {
            let region = region(mode, soft * 10, hard * 10);
            let lines = |t: &Talk| t.lines(&t.plan(rule), &region, mode);
            assert_eq!(
                texts(&lines(&more)),
                expected,
                "{kept}|{rest}|{added} {mode:?}"
            );
            let before = places(&lines(&whole));
            assert!(before.starts_with(&places(&lines(&cut))), "{kept}|{rest}");
            assert!(places(&lines(&more)).starts_with(&before[..cut.len()]));
        }
    }
}

/// 残った字の位置を決める道筋が、全数の中に出た数。
#[derive(Default, Debug)]
struct Seen {
    /// 残った最後の字がぶら下げた句読点。
    hung: usize,
    /// 残った最後の字が表示しない空白。
    dropped: usize,
    /// 残った最後の字の文節の境が、切られた字の中へ移っている。
    moved: usize,
    /// つなぎ目が切った単位が 1 行に入らない。
    long: usize,
}

fn width_of(items: &[TextItem], from: usize, len: usize) -> f32 {
    glyphs_from(items, from)
        .take(len)
        .map(|g| FixedMetrics.advance(g, 10.0))
        .sum()
}

/// 通し番号 `from` の字から、つなぎ目で切られた残りの字まで。
fn glyphs_from(items: &[TextItem], from: usize) -> impl Iterator<Item = &str> {
    let mut serial = 0;
    let at = items.iter().position(|item| {
        let glyph = matches!(item, TextItem::Glyph { .. });
        serial += usize::from(glyph);
        glyph && serial == from + 1
    });
    let mut out: Vec<&str> = Vec::new();
    for item in &items[at.expect("字がある")..] {
        match item {
            TextItem::Glyph { text } => out.push(text),
            TextItem::Seam { tail } => {
                out.extend(tail.iter().map(|(text, _)| &**text));
                break;
            }
            TextItem::LineBreak { .. } | TextItem::CursorMove { .. } => break,
        }
    }
    out.into_iter()
}

const TALKS: [&str; 9] = [
    "あいうす。」です、",
    "イイジャン！‥‥ええと、",
    "今日は well-known な「本」です。",
    "値は12,345円‥です",
    "あ。。。。い",
    "ああ  い 」う",
    " そうだね。\n。うん、",
    "「「え？」」と、（笑）",
    "abc de  fghijk,l",
];

const ADDED: [&str; 4] = ["。だ", "」と 言う", "67 い", "  \u{A0}そう。"];

const WIDTHS: [i32; 6] = [10, 15, 25, 40, 50, 90];

/// 残る `keep` 字の最後の文節で、BudouX の境が切られる字の中へ移ったか無くなったか。
fn boundary_moved_into_the_cut(whole: &Talk, plan: &TypesetPlan, keep: usize) -> bool {
    let last = (0..keep).rev().find_map(|n| plan.phrase_at(n));
    last.is_some_and(|p| {
        let raw = segment_plan(whole.items());
        p.start + p.body > keep
            && raw
                .segments()
                .iter()
                .any(|s| p.start < s.start && s.start <= keep)
    })
}

/// 台詞・切る位置・足す字・2 つ目の切る位置・幅・ぶら下げ・書字方向の組を全部回し、つなぎ目より前の
/// 字の行と行内の位置が、切る前と同じことを確かめる。
fn assert_nothing_moves(wrap: WrapMode, line_break: LineBreakRule) -> Seen {
    let mut seen = Seen::default();
    for hanging in [NoHang, AllowEnd] {
        let rule = rule(wrap, line_break, hanging);
        let planned = |talk: Talk| {
            let plan = talk.plan(rule);
            (talk, plan)
        };
        // 折り返し基準と絶対上限の差。差が無ければ、ぶら下げは起きない。
        let margins: &[i32] = match hanging {
            NoHang => &[0],
            AllowEnd => &[5, 10],
        };
        for s in TALKS {
            let (whole, whole_plan) = planned(Talk::default().say(s));
            for keep in 1..=whole.len() {
                let cut = planned(whole.cut(keep));
                let once = ADDED.map(|added| planned(cut.0.say(added)));
                // 書き足しの途中（終わりを含む）でもう 1 度切って足した列。
                let twice = once.each_ref().map(|(more, _)| -> Vec<_> {
                    (keep + 1..=more.len())
                        .map(|keep| (keep, planned(more.cut(keep).say("、だ"))))
                        .collect()
                });
                seen.moved += usize::from(boundary_moved_into_the_cut(&whole, &whole_plan, keep));
                let unit = (0..keep).rev().find_map(|n| whole_plan.unit_at(n));
                let unit = unit.expect("どの字も単位に入る");
                for soft in WIDTHS {
                    seen.long += usize::from(
                        unit.start + unit.body > keep
                            && width_of(whole.items(), unit.start, unit.body) > soft as f32,
                    );
                    for (&margin, mode) in margins.iter().flat_map(|m| MODES.map(|mode| (m, mode)))
                    {
                        let region = region(mode, soft, soft + margin);
                        let at = |talk: &Talk, plan| places(&talk.lines(plan, &region, mode));
                        let assert_kept = |after: &[Place], before: &[Place], talk: &Talk| {
                            assert_eq!(after.len(), talk.len(), "{s:?} 字が欠けない");
                            assert_eq!(
                                after[..before.len()],
                                *before,
                                "{:?} 基準 {soft} 上限 {} {mode:?} {rule:?}",
                                talk.items(),
                                soft + margin
                            );
                        };
                        let before = &at(&whole, &whole_plan)[..keep];
                        let (_, text, pos) = &before[keep - 1];
                        seen.dropped += usize::from(text.is_empty());
                        seen.hung += usize::from(
                            *pos > 0.0
                                && text.chars().any(|c| MARKS.contains(c))
                                && pos + FixedMetrics.advance(text, 10.0) > soft as f32,
                        );
                        assert_kept(&at(&cut.0, &cut.1), before, &cut.0);
                        for ((more, plan), twice) in once.iter().zip(&twice) {
                            let after = at(more, plan);
                            assert_kept(&after, before, more);
                            for (keep, (last, plan)) in twice {
                                assert_kept(&at(last, plan), &after[..*keep], last);
                            }
                        }
                    }
                }
            }
        }
    }
    seen
}

/// 4 つの禁則の値を並べて回し、値ごとの数を返す。
fn assert_nothing_moves_in_any_rule(wrap: WrapMode) -> [Seen; 4] {
    std::thread::scope(|scope| {
        [Anywhere, Loose, Normal, Strict]
            .map(|line_break| scope.spawn(move || assert_nothing_moves(wrap, line_break)))
            .map(|run| run.join().expect("残った字が動いた"))
    })
}

#[test]
fn glyphs_before_a_seam_never_move() {
    let runs = assert_nothing_moves_in_any_rule(CHAR);
    assert!(runs.iter().all(|n| n.hung >= 50), "{runs:?}");
    let ruled = &runs[1..];
    assert!(
        ruled.iter().all(|n| n.dropped >= 100 && n.long >= 200),
        "{runs:?}"
    );
}

#[test]
fn glyphs_before_a_seam_never_move_in_phrase_wrap() {
    let runs = assert_nothing_moves_in_any_rule(PHRASE);
    assert!(runs.iter().all(|n| n.hung >= 50), "{runs:?}");
    let ruled = &runs[1..];
    assert!(
        ruled
            .iter()
            .all(|n| n.dropped >= 100 && n.long >= 200 && n.moved >= 10),
        "{runs:?}"
    );
}

#[test]
fn a_phrase_that_fits_a_line_is_never_split_by_a_seam() {
    let mut fitting = 0;
    for line_break in [Loose, Normal, Strict] {
        let rule = rule(PHRASE, line_break, NoHang);
        for (s, added) in TALKS.iter().flat_map(|s| {
            [
                " そうだね。",
                "  \u{A0}そう",
                " \u{2060}「はい」",
                " well-known だ。",
                "そうだね。",
            ]
            .map(|added| (s, added))
        }) {
            let whole = Talk::default().say(s);
            for keep in 1..=whole.len() {
                let more = whole.cut(keep).say(added);
                let plan = more.plan(rule);
                let spaces = added.chars().take_while(|&c| c == ' ').count();
                assert!(
                    plan.phrase_at(keep + spaces).is_some(),
                    "文節は頭の空白の後から始まる: {:?}",
                    more.items()
                );
                for (soft, mode) in WIDTHS.iter().flat_map(|&w| MODES.map(|mode| (w, mode))) {
                    let at = places(&more.lines(&plan, &region(mode, soft, soft), mode));
                    let phrases = (0..more.len()).filter_map(|n| plan.phrase_at(n));
                    for p in phrases {
                        if width_of(more.items(), p.start, p.body) > soft as f32 {
                            continue;
                        }
                        fitting += 1;
                        // つなぎ目で切られた文節は、残った字だけを見る。
                        let end = p.start + p.body;
                        let end = if p.start < keep { end.min(keep) } else { end };
                        assert!(
                            at[p.start..end].iter().all(|g| g.0 == at[p.start].0),
                            "{p:?} 幅 {soft} {mode:?} {line_break:?} {:?}",
                            more.items()
                        );
                    }
                }
            }
        }
    }
    assert!(fitting > 10_000, "1 行に収まる文節が少ない: {fitting}");
}
