//! 字の現れ方の実 GPU の画素の檻: 薄れている途中の字と、その周りの字の画素。

#[path = "support/mod.rs"]
mod support;

#[path = "reveal_fade_pixels/mod.rs"]
mod pixels;

use std::collections::BTreeMap;

use areka_emo_text::reveal_fade::{REVEAL_ARG, TEXT_COMMAND};
use areka_parsers::sakura::MARKER_COMMAND;
use areka_sakura::contract::CueCommand;
use wintf::ecs::color::{ComposeMode, linear_to_srgb, srgb_to_linear};

use pixels::{Axes, Bench, FADE, FADE_MS, FRAME_MS, GLYPH_MS, Script, axes, cases, differing};

const GOTHIC: &str = "MS Gothic";
const LATIN: &str = "Segoe UI";
const EMOJI: &str = "Segoe UI Emoji";
const ITALIC_JAPANESE: &str = "Yu Gothic UI";

/// 読み戻しの 1 画素（premultiplied BGRA）の並び。
fn px(bytes: &[u8]) -> &[[u8; 4]] {
    bytes.as_chunks::<4>().0
}

/// 時刻 `a` に現れた字の、フレームの時刻 `t` での不透明度（薄れている途中でなければ `None`）。
fn opacity(t: u32, a: u32) -> Option<f32> {
    (t >= a && t - a < FADE_MS).then(|| (t - a) as f32 / FADE_MS as f32)
}

/// 書体が全部この機械に在るか（無ければ名前を出して比べない）。
fn installed(what: &str, fonts: &[&str]) -> bool {
    let absent: Vec<_> = fonts
        .iter()
        .filter(|f| !support::fixture::font_is_installed(f))
        .collect();
    if !absent.is_empty() {
        eprintln!("{what}: 書体 {absent:?} がこの機械に無いので比べない");
    }
    absent.is_empty()
}

fn reveal_none(s: &mut Script) {
    s.push(CueCommand::command_carrier(
        TEXT_COMMAND,
        vec![REVEAL_ARG.to_owned(), "none".to_owned()],
    ));
}

/// 落ち着いた字が薄れ切るまで待つ。
fn settle(s: &mut Script) {
    s.at += FADE_MS + GLYPH_MS;
}

/// 下線の付いた装飾の色の区間に 3 字（字ごとに現れるので、区間の途中で不透明度の違う字が並ぶ）。
fn decorated_underline() -> Script {
    let mut s = Script::default();
    s.text("前");
    s.tag(&["color", "200", "40", "40"]);
    s.tag(&["underline", "1"]);
    s.text("飾り字");
    s.tag(&["default"]);
    s.text("後");
    s
}

/// 見本の組と、下線の付いた装飾の区間の台本を、フェードと `none` の 2 つの場面で全部のフレームまで回したもの。
struct Run {
    name: String,
    size: (u32, u32),
    /// フレームの時刻ごとの（フェードの面, `none` の面）。
    frames: BTreeMap<u32, (Vec<u8>, Vec<u8>)>,
    /// `none` の面が前のフレームから変わった時刻（字が現れた時刻）ごとの、変わった画素の印。
    appear: BTreeMap<u32, Vec<bool>>,
}

impl Run {
    fn new(name: String, axes: &Axes, font: &str, script: &Script) -> Run {
        let mut bench = Bench::with_script(axes, font, script, &[Some(FADE), Some("none")]);
        let frames: BTreeMap<_, _> = script
            .frames()
            .into_iter()
            .map(|t| {
                bench.advance(t);
                let [fade, none] = <[_; 2]>::try_from(bench.read_all()).expect("場面 2 つ");
                (t, (fade, none))
            })
            .collect();
        let mut appear = BTreeMap::new();
        let mut before: Option<&Vec<u8>> = None;
        for (&t, (_, none)) in &frames {
            let changed: Vec<bool> = match before {
                Some(b) => px(none).iter().zip(px(b)).map(|(x, y)| x != y).collect(),
                None => px(none).iter().map(|x| *x != [0; 4]).collect(),
            };
            if changed.contains(&true) {
                appear.insert(t, changed);
            }
            before = Some(none);
        }
        Run {
            name,
            size: bench.scenes[0].size(),
            frames,
            appear,
        }
    }

    /// `keep` が選んだ時刻に現れた字のインクの和。
    fn ink(&self, keep: impl Fn(u32) -> bool) -> Vec<bool> {
        let len = self.frames.values().next().map_or(0, |(f, _)| f.len() / 4);
        let mut mask = vec![false; len];
        for (_, changed) in self.appear.iter().filter(|(a, _)| keep(**a)) {
            for (m, c) in mask.iter_mut().zip(changed) {
                *m |= *c;
            }
        }
        mask
    }

    /// 時刻 `a` の直前のフレームの `none` の面（最初のフレームより前は `None`＝透明）。
    fn none_before(&self, a: u32) -> Option<&[[u8; 4]]> {
        self.frames
            .range(..a)
            .next_back()
            .map(|(_, (_, none))| px(none))
    }
}

/// 見本の組（覆う書体の在るもの）と、下線の付いた装飾の区間の台本。
fn sample_runs() -> impl Iterator<Item = Run> {
    let samples = cases()
        .into_iter()
        .map(|c| (c.name(), c.axes, c.sample.font(), c.script()));
    let decorated = installed("DecoratedUnderline", &[GOTHIC])
        .then(axes)
        .unwrap_or_default()
        .into_iter()
        .map(|axes| {
            (
                format!("DecoratedUnderline/{}", axes.name()),
                axes,
                GOTHIC,
                decorated_underline(),
            )
        });
    samples
        .chain(decorated)
        .map(|(name, axes, font, script)| Run::new(name, &axes, font, &script))
}

/// 薄れている途中の字のインクの外は、どのフレームでも `none` の面とバイトで一致する。
#[test]
#[ignore = "real GPU"]
fn outside_the_fading_ink_the_surface_matches_the_instant_surface() {
    let mut red = Vec::new();
    for run in sample_runs() {
        let mut faded = false;
        for (&t, (fade, none)) in &run.frames {
            let ink = run.ink(|a| opacity(t, a).is_some());
            let mut outside = 0;
            for ((f, n), inside) in px(fade).iter().zip(px(none)).zip(&ink) {
                match (inside, f == n) {
                    (false, false) => outside += 1,
                    (true, false) => faded = true,
                    _ => {}
                }
            }
            if outside != 0 {
                red.push(format!(
                    "{} t={t}ms: インクの外で違う画素 {outside}",
                    run.name
                ));
                break;
            }
        }
        if !faded {
            red.push(format!(
                "{}: 薄れている字の画素がどのフレームでも違わない",
                run.name
            ));
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

/// 斜体の和文の台本と、はみ出しを確かめる字の組。
struct Italic {
    name: &'static str,
    build: fn() -> Script,
    /// 現れた時刻の並びの中の、薄れている字の番号。
    fading: usize,
    /// はみ出す字と、そのインクが入る字の番号。
    overhang: (usize, usize),
}

fn italics() -> [Italic; 2] {
    [
        Italic {
            // 薄れている「う」が、いきなり現れて落ち着いた「え」へはみ出す。
            name: "FadingOverhangs",
            build: || {
                let mut s = Script::default();
                s.tag(&["italic", "1"]);
                s.text("あい");
                settle(&mut s);
                s.text("う");
                reveal_none(&mut s);
                s.text("え");
                s
            },
            fading: 2,
            overhang: (2, 3),
        },
        Italic {
            // 落ち着いた「う」が、次に現れて薄れている「え」へはみ出す。
            name: "SettledOverhangs",
            build: || {
                let mut s = Script::default();
                s.tag(&["italic", "1"]);
                s.text("う");
                settle(&mut s);
                s.text("え");
                s
            },
            fading: 1,
            overhang: (0, 1),
        },
    ]
}

/// `ink` のうち、`span` のインクの行の中の向きの広がり（両端を含む）に入る画素の数。
fn into_span(ink: &[bool], span: &[bool], (w, _): (u32, u32), vertical: bool) -> usize {
    let inline = |i: usize| {
        if vertical {
            i / w as usize
        } else {
            i % w as usize
        }
    };
    let along: Vec<usize> = (0..span.len()).filter(|&i| span[i]).map(inline).collect();
    let (Some(&lo), Some(&hi)) = (along.iter().min(), along.iter().max()) else {
        return 0;
    };
    (0..ink.len())
        .filter(|&i| ink[i] && (lo..=hi).contains(&inline(i)))
        .count()
}

/// 斜体の和文で、薄れている字のインクが隣の字の箱へ入っていても隣の字の画素は変わらず、
/// 落ち着いた字のはみ出したインクは次の字が現れても下がらない。
///
/// 字の箱は、その字のインクの行の中の向きの広がりで見る。横書きでは、はみ出しが 1 画素以上在ることを
/// 前提として確かめる（ＭＳ ゴシックの斜体ははみ出さないので、書体が替わると空振りするため）。
#[test]
#[ignore = "real GPU"]
fn italic_neighbours_keep_their_pixels_while_a_glyph_fades() {
    if !installed("ItalicJapanese", &[ITALIC_JAPANESE]) {
        return;
    }
    let mut red = Vec::new();
    for italic in italics() {
        for axes in axes() {
            let name = format!("{}/{}", italic.name, axes.name());
            let run = Run::new(name.clone(), &axes, ITALIC_JAPANESE, &(italic.build)());
            let times: Vec<u32> = run.appear.keys().copied().collect();
            let inks: Vec<Vec<bool>> = times.iter().map(|&a| run.ink(|b| b == a)).collect();
            let (from, into) = italic.overhang;
            let (Some(ink), Some(into_ink), Some(from_ink)) =
                (inks.get(italic.fading), inks.get(into), inks.get(from))
            else {
                red.push(format!("{name}: 字の現れた時刻が足りない {times:?}"));
                continue;
            };
            let out: Vec<bool> = if from == italic.fading {
                from_ink.clone()
            } else {
                from_ink.iter().zip(ink).map(|(f, i)| *f && !*i).collect()
            };
            let overhang = into_span(&out, into_ink, run.size, axes.vertical);
            if !axes.vertical && overhang == 0 {
                red.push(format!("{name}: 前提のはみ出しが無い"));
                continue;
            }
            let fading = times[italic.fading];
            for (&t, (fade, none)) in run.frames.range(fading..fading + FADE_MS) {
                let outside = px(fade)
                    .iter()
                    .zip(px(none))
                    .zip(ink)
                    .filter(|((f, n), inside)| !**inside && f != n)
                    .count();
                if outside != 0 {
                    red.push(format!(
                        "{name} t={t}ms: 薄れている字のインクの外で違う画素 {outside}"
                    ));
                    break;
                }
            }
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

/// `limit` 階調を超えて違う最初の成分（フェードの面の値, 式の値）。
fn beyond(got: [u8; 4], want: impl Fn(usize) -> f32, limit: f32) -> Option<(u8, f32)> {
    (0..4)
        .map(|c| (got[c], want(c)))
        .find(|(g, w)| (*g as f32 - w).abs() > limit + 1e-3)
}

fn beyond_one_level(got: [u8; 4], want: impl Fn(usize) -> f32) -> Option<(u8, f32)> {
    beyond(got, want, 1.0)
}

/// 重ねの式「落ち着いた側 + 不透明度 × (答え − 落ち着いた側)」を読み戻しの 8 ビットの値で返す。
///
/// `F16` は線形の光で重ね、読み戻しでガンマをかけて 8 ビットへ直す（wintf の `to_bgra8`）ので、
/// 式も線形へ戻して組み、同じ直し方で 8 ビットの値へ戻す。
fn overlay(rest: [u8; 4], full: [u8; 4], o: f32, compose: ComposeMode) -> [f32; 4] {
    let lerp = |r: f32, f: f32| r + o * (f - r);
    match compose {
        ComposeMode::U8 => std::array::from_fn(|c| lerp(rest[c] as f32, full[c] as f32)),
        ComposeMode::F16 => {
            let linear = |px: [u8; 4]| -> [f32; 4] {
                let a = px[3] as f32 / 255.0;
                std::array::from_fn(|c| match c {
                    3 => a,
                    _ if a <= 0.0 => 0.0,
                    _ => srgb_to_linear((px[c] as f32 / 255.0 / a).clamp(0.0, 1.0)) * a,
                })
            };
            let (r, f) = (linear(rest), linear(full));
            let mixed: [f32; 4] = std::array::from_fn(|c| lerp(r[c], f[c]));
            let a = mixed[3];
            std::array::from_fn(|c| match c {
                3 => a * 255.0,
                _ if a <= 0.0 => 0.0,
                _ => linear_to_srgb((mixed[c] / a).clamp(0.0, 1.0)) * a * 255.0,
            })
        }
    }
}

/// 薄れている字だけが覆う画素（前に何のインクも無く、ほかの薄れている字のインクも無い画素）は、
/// `none` の面 × その字の不透明度と 1 階調以内。違う不透明度の字が同じフレームに並ぶ見本を含む。
#[test]
#[ignore = "real GPU"]
fn pixels_only_the_fading_glyph_covers_are_the_instant_pixels_times_its_opacity() {
    let mut red = Vec::new();
    for run in sample_runs() {
        let mut checked = 0;
        let mut several = false;
        'frames: for (&t, (fade, none)) in &run.frames {
            let fading: Vec<(u32, f32)> = run
                .appear
                .keys()
                .filter_map(|&a| opacity(t, a).map(|o| (a, o)))
                .collect();
            let mut groups = 0;
            for &(a, o) in &fading {
                let before = run.none_before(a);
                // 字が足されると行の基線が動くことがある（絵文字の書体の代わり）ので、その字が不透明度 0 で
                // 現れたフレームに既にインクの在った画素は、ほかの字が動いて来た画素として外す。
                let arrived = px(&run.frames[&a].0);
                let mut here = 0;
                for (p, (f, n)) in px(fade).iter().zip(px(none)).enumerate() {
                    let alone = run.appear[&a][p]
                        && !fading.iter().any(|&(b, _)| b != a && run.appear[&b][p])
                        && before.is_none_or(|b| b[p] == [0; 4])
                        && arrived[p] == [0; 4];
                    if !alone {
                        continue;
                    }
                    if let Some((got, want)) = beyond_one_level(*f, |c| o * n[c] as f32) {
                        red.push(format!(
                            "{} t={t}ms 画素 {p}: 不透明度 {o} で {got}・none × 不透明度 {want}",
                            run.name
                        ));
                        break 'frames;
                    }
                    here += 1;
                }
                checked += here;
                groups += usize::from(here > 0);
            }
            several |= groups >= 2;
        }
        if checked == 0 {
            red.push(format!("{}: 薄れている字だけが覆う画素が無い", run.name));
        } else if run.appear.len() >= 2 && !several {
            red.push(format!(
                "{}: 違う不透明度の字が並ぶフレームを比べていない",
                run.name
            ));
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

/// 1 字（または 1 つの選択肢・印）だけが薄れている台本。前の字は落ち着いており、後ろの字は同じ時刻に
/// いきなり現れる（薄れている字が見分けの筆で前後の区間から割れる）。
struct Lone {
    name: &'static str,
    fonts: &'static [&'static str],
    build: fn() -> Script,
    /// 落ち着いたインクと同じ画素を分け合う所が在るはず。
    shares: bool,
}

fn lone(s: &mut Script, fading: CueCommand, after: &str) {
    s.push(fading);
    reveal_none(s);
    s.push(CueCommand::Text(after.to_owned()));
    s.at += GLYPH_MS;
}

fn lones() -> [Lone; 6] {
    [
        Lone {
            name: "ItalicJapanese",
            fonts: &[ITALIC_JAPANESE],
            build: || {
                let mut s = Script::default();
                s.tag(&["italic", "1"]);
                s.text("あい");
                settle(&mut s);
                lone(&mut s, CueCommand::Text("う".into()), "え");
                s
            },
            shares: false,
        },
        Lone {
            // 斜体の `j` の左へ伸びる尾が、落ち着いた `a` の下線と画素を分け合う。
            name: "UnderlinedItalicLatin",
            fonts: &[LATIN],
            build: || {
                let mut s = Script::default();
                s.tag(&["italic", "1"]);
                s.tag(&["underline", "1"]);
                s.text("a");
                settle(&mut s);
                lone(&mut s, CueCommand::Text("j".into()), "a");
                s
            },
            shares: true,
        },
        Lone {
            name: "Emoji",
            fonts: &[GOTHIC, EMOJI],
            build: || {
                let mut s = Script::default();
                s.text("あ");
                settle(&mut s);
                lone(&mut s, CueCommand::Text("\u{1f600}".into()), "い");
                s
            },
            shares: false,
        },
        Lone {
            name: "ChoiceUnderline",
            fonts: &[GOTHIC],
            build: || {
                let mut s = Script::default();
                s.text("選ぶ");
                s.tag(&["underline", "1"]);
                settle(&mut s);
                let choice = CueCommand::Choice {
                    id: "choice".to_owned(),
                    text: "はい".to_owned(),
                    references: Vec::new(),
                };
                lone(&mut s, choice, "で");
                s
            },
            shares: false,
        },
        Lone {
            name: "Marker",
            fonts: &[GOTHIC],
            build: || {
                let mut s = Script::default();
                s.text("印");
                settle(&mut s);
                lone(
                    &mut s,
                    CueCommand::command_carrier(MARKER_COMMAND, Vec::new()),
                    "の後",
                );
                s
            },
            shares: false,
        },
        Lone {
            // 下線の付いた装飾の色の区間の途中の字だけが薄れ、区間の中の継ぎ目が両側に在る。
            name: "DecorationRange",
            fonts: &[GOTHIC],
            build: || {
                let mut s = Script::default();
                s.text("前");
                s.tag(&["color", "200", "40", "40"]);
                s.tag(&["underline", "1"]);
                s.text("飾");
                settle(&mut s);
                lone(&mut s, CueCommand::Text("り".into()), "字");
                s
            },
            shares: false,
        },
    ]
}

/// 1 字だけが薄れている間、面のどの画素も重ねの式と 1 階調以内。
///
/// 落ち着いた側（残りの絵）は、その字が現れたフレーム（不透明度 0）のフェードの面で、全部描いた答えは
/// 同じフレームの `none` の面。premultiplied の重ね「落ち着いた側の上に字の側 × 不透明度」は、
/// 「落ち着いた側 + 不透明度 × (全部描いた答え − 落ち着いた側)」に等しいので、字の絵だけを取り出さずに
/// 比べられる。字だけが覆う画素では「`none` の面 × 不透明度」になる。
#[test]
#[ignore = "real GPU"]
fn a_lone_fading_glyph_follows_the_overlay_formula_on_every_pixel() {
    let mut red = Vec::new();
    for lone in lones() {
        if !installed(lone.name, lone.fonts) {
            continue;
        }
        let mut shared_total = 0;
        for axes in axes() {
            let name = format!("{}/{}", lone.name, axes.name());
            let run = Run::new(name.clone(), &axes, lone.fonts[0], &(lone.build)());
            let Some(&a) = run.appear.keys().next_back() else {
                red.push(format!("{name}: 字が現れない"));
                continue;
            };
            let (rest, full) = &run.frames[&a];
            let (rest, full) = (px(rest), px(full));
            let ink = rest.iter().zip(full).filter(|(r, f)| r != f).count();
            shared_total += rest
                .iter()
                .zip(full)
                .filter(|(r, f)| r != f && **r != [0; 4])
                .count();
            if ink == 0 {
                red.push(format!(
                    "{name}: 現れたフレームで薄れている字のインクが無い"
                ));
                continue;
            }
            'frames: for (&t, (fade, none)) in run.frames.range(a..) {
                let Some(o) = opacity(t, a) else {
                    continue;
                };
                if px(none) != full {
                    red.push(format!(
                        "{name} t={t}ms: 薄れている間に none の面が変わった"
                    ));
                    break;
                }
                for (p, f) in px(fade).iter().enumerate() {
                    let want = overlay(rest[p], full[p], o, axes.compose);
                    // 落ち着いたインクと分け合う画素では、8 ビットへ丸めて読んだ落ち着いた側と答えから式を組むので、
                    // `U8` の字の絵の 8 ビットの丸めと合わせて、不透明度 × 半階調だけ式が動きうる。
                    let slack = if rest[p] == [0; 4] { 0.0 } else { o / 2.0 };
                    if let Some((got, want)) = beyond(*f, |c| want[c], 1.0 + slack) {
                        red.push(format!(
                            "{name} t={t}ms 画素 {p}: 不透明度 {o} で {got}・重ねの式 {want}（落ち着いた側 {:?}・答え {:?}）",
                            rest[p], full[p]
                        ));
                        break 'frames;
                    }
                }
            }
        }
        if lone.shares && shared_total == 0 {
            red.push(format!(
                "{}: 落ち着いたインクと分け合う画素がどの組にも無い",
                lone.name
            ));
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

/// 送りの要る長さの字をまとめて出して落ち着かせ、その後に字ごとに薄れる字を足して 2 回送る台本と、
/// 薄れる字の足し始めの時刻。
fn scrolling() -> (Script, u32) {
    let mut s = Script::default();
    s.burst(&"あいうえおかきくけこ".repeat(8));
    settle(&mut s);
    let start = s.at;
    s.text("送りの要る長い行。送りの");
    (s, start)
}

/// 送りと範囲だけの描き直しを挟んだ薄れている途中の面が、同じ台本・同じ時刻で新しく付けた区画の
/// 最初の合成とバイトで一致する。
#[test]
#[ignore = "real GPU"]
fn after_scrolling_mid_fade_the_surface_matches_a_fresh_first_composite() {
    if !installed("Scrolling", &[GOTHIC]) {
        return;
    }
    let mut red = Vec::new();
    for axes in axes() {
        let (script, start) = scrolling();
        let checkpoints: Vec<u32> = (start + 4 * FRAME_MS..script.settled_ms())
            .step_by(8 * FRAME_MS as usize)
            .collect();
        let mut history = Bench::with_script(&axes, GOTHIC, &script, &[Some(FADE)]);
        let mut at_start = None;
        for t in script.frames() {
            history.advance(t);
            if t == start {
                at_start = history.read_all().pop();
            }
            if checkpoints.contains(&t) {
                let seen = history.read_all().pop().expect("場面 1 つ");
                let mut fresh = Bench::with_script(&axes, GOTHIC, &script, &[Some(FADE)]);
                fresh.advance(t);
                let answer = fresh.read_all().pop().expect("場面 1 つ");
                let n = differing(&seen, &answer);
                if n != 0 {
                    red.push(format!("{} t={t}ms: 違う画素 {n}", axes.name()));
                }
            }
        }
        let at_start = at_start.expect("足し始めのフレーム");
        let end = history.read_all().pop().expect("場面 1 つ");
        let moved = px(&at_start)
            .iter()
            .zip(px(&end))
            .filter(|(s, e)| **s != [0; 4] && s != e)
            .count();
        if moved == 0 {
            red.push(format!(
                "{}: 薄れる字を足す間に送りが起きていない",
                axes.name()
            ));
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}
