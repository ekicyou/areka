//! 字の動きの実 GPU の画素の檻: 落ち着いた後の面と、動いている途中の周りの字の画素。

#[path = "support/mod.rs"]
mod support;

#[path = "reveal_fade_pixels/mod.rs"]
mod pixels;

use areka_emo_text::reveal_fade::{REVEAL_ARG, TEXT_COMMAND};
use areka_emo_text::scroll_marker::{ScrollChange, ScrollDir};
use areka_sakura::cluster::clusters;
use areka_sakura::contract::{CueCommand, TalkCue, TimePoint};
use dola::time::testing::ms;
use wintf::ecs::color::ComposeMode;

use pixels::{Axes, Bench, GLYPH_MS, Sample, Script, cases};
use support::cue;

type Px = [u8; 4];
type Reveal = &'static [&'static str];

const NONE: Reveal = &["none"];
/// 配置には数えられるが、測る間ずっと画素に出ない現れ方（いちばん長いフェードの始まり）。
const HIDDEN: Reveal = &["fade", "4294967295"];
const HOP: Reveal = &["hop", "300"];
const FADED_SWING: Reveal = &["fade", "150", "swing", "300"];
const MOTION_MS: u32 = 300;
const STEP_MS: u32 = 25;
/// バルーンの字の大きさ（`font.height`）。
const FONT_PX: f32 = 24.0;

/// 合図 1 つ。文字の合図は 1 字ずつに分け、どの字にも現れ方の指示を差せるようにする。
struct Piece {
    at: u32,
    command: CueCommand,
    /// 字なら、動かす字か（字でない合図は `None`）。
    moving: Option<bool>,
}

#[derive(Default)]
struct Stage {
    pieces: Vec<Piece>,
    at: u32,
}

impl Stage {
    /// `write` の台本を今の時刻から、字の間隔を `tempo` 倍にして積む（0 なら全部が同じ時刻）。
    fn add(&mut self, moving: bool, tempo: f32, write: impl FnOnce(&mut Script)) {
        let mut script = Script {
            at: self.at,
            ..Script::default()
        };
        write(&mut script);
        let from = self.at;
        let paced = |at: u32| from + ((at - from) as f32 * tempo) as u32;
        for c in &script.cues {
            let start = millis(c.fire_time);
            let mut push = |after: u32, command, glyph: bool| {
                self.pieces.push(Piece {
                    at: paced(start + after),
                    command,
                    moving: glyph.then_some(moving),
                });
            };
            match &c.command {
                CueCommand::Text(text) => {
                    let total = millis(TimePoint::ZERO + c.duration);
                    let count = clusters(text).count() as u32;
                    for (i, cluster) in clusters(text).enumerate() {
                        let after = total * i as u32 / count;
                        push(after, CueCommand::Text(cluster.to_owned()), true);
                    }
                }
                command => {
                    let tag = matches!(command, CueCommand::NewLine { .. })
                        || command.as_command_carrier().is_some_and(|(name, _)| {
                            name == areka_sakura::contract::FONT_TAG_CARRIER
                        });
                    push(0, command.clone(), !tag);
                }
            }
        }
        self.at = paced(script.at);
    }

    fn newline(&mut self) {
        self.add(false, 0.0, |s| s.push(CueCommand::NewLine { ratio: 1.0 }));
    }

    /// 字ごとの現れ方を `reveal`（字の番号, 動かす字か）で決めた合図の列。
    fn cues(&self, reveal: impl Fn(usize, bool) -> Reveal) -> Vec<TalkCue> {
        let mut out = Vec::new();
        let mut glyph = 0;
        for piece in &self.pieces {
            let mut push = |command| out.push(cue("0", ms(piece.at), command, ms(0)));
            if let Some(moving) = piece.moving {
                let args = std::iter::once(&REVEAL_ARG).chain(reveal(glyph, moving));
                push(CueCommand::command_carrier(
                    TEXT_COMMAND,
                    args.map(|a| (*a).to_owned()).collect(),
                ));
                glyph += 1;
            }
            push(piece.command.clone());
        }
        out
    }
}

fn millis(at: TimePoint) -> u32 {
    let ticks = at.span_since(TimePoint::ZERO).expect("起点の後").as_ticks();
    (ticks / ms(1).as_ticks()) as u32
}

/// 場面ごとの合図の列を全部積んだ台。
fn bench(axes: &Axes, font: &str, scenes: &[Vec<TalkCue>]) -> Bench {
    let mut bench = Bench::with_script(axes, font, &Script::default(), &vec![None; scenes.len()]);
    for (scene, cues) in bench.scenes.iter_mut().zip(scenes) {
        for c in cues {
            scene.rt.apply_cue(c);
        }
    }
    bench
}

/// 場面ごとの文字の領域の画素（premultiplied BGRA）。面どうしの比べは、必ずここで取り出した画素で行う。
///
/// 今の文字の面は文字の領域ちょうどなので、面の全部がそのまま文字の領域になる。
fn text_regions(bench: &Bench) -> Vec<Vec<Px>> {
    bench
        .read_all()
        .iter()
        .map(|bytes| bytes.as_chunks::<4>().0.to_vec())
        .collect()
}

/// 文字の領域の幅（物理ピクセル）。
fn region_width(bench: &Bench) -> usize {
    bench.scenes[0].size().0 as usize
}

fn differing(a: &[Px], b: &[Px]) -> Vec<usize> {
    assert_eq!(a.len(), b.len(), "文字の領域の大きさ");
    (0..a.len()).filter(|&p| a[p] != b[p]).collect()
}

fn max_step(a: Px, b: Px) -> u8 {
    (0..4).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0)
}

/// `near` の画素から縦横 `reach` 以内の画素の印。
fn grown(near: &[usize], len: usize, width: usize, reach: usize) -> Vec<bool> {
    let mut out = vec![false; len];
    let height = len / width;
    for &p in near {
        let (x, y) = (p % width, p / width);
        for y in y.saturating_sub(reach)..(y + reach + 1).min(height) {
            let row = y * width;
            out[row + x.saturating_sub(reach)..row + (x + reach + 1).min(width)].fill(true);
        }
    }
    out
}

/// 落ち着いた見本の行の次の行で、見本の字が動いて現れる台本と、読む時刻。
struct Around {
    name: &'static str,
    stage: Stage,
    /// 動く字が定位置に居る時刻。
    home: u32,
    /// どの動く字も途中の時刻。
    midway: Vec<u32>,
    settled: u32,
}

/// 1 字ずつ動いて現れる台本（前と後ろに動かない字が並ぶ）と、全部が同じ時刻に動き始める台本。
fn around(sample: Sample) -> [Around; 2] {
    // 揺れは長さの 1/4 ごとに傾きが 0 になるので、その間の時刻に読む。
    [
        ("1 字ずつ", 0.33, vec![35, 135, 285]),
        ("同じ時刻", 0.0, vec![35, 185]),
    ]
    .map(|(name, tempo, midway)| {
        let mut stage = Stage::default();
        stage.add(false, 0.0, |s| sample.write(s));
        stage.newline();
        stage.add(false, 0.0, |s| s.text("定"));
        let home = GLYPH_MS;
        stage.at = home;
        stage.add(true, tempo, |s| sample.write(s));
        stage.add(false, 0.0, |s| s.text("着"));
        assert!(
            stage.at - home < 285,
            "{sample:?}: 最初の字が落ち着く前に全部が現れる"
        );
        Around {
            name,
            home,
            midway: midway.into_iter().map(|t| home + t).collect(),
            settled: stage.at + MOTION_MS,
            stage,
        }
    })
}

/// `t` の 2 字のインクが重なる画素の印（動いている字は 1 字だけを描いた面、残りの字は残りだけを描いた面から求める）。
fn ink_overlap(axes: &Axes, font: &str, stage: &Stage, t: u32, rest: &[Px]) -> Vec<bool> {
    let glyphs: Vec<(usize, &Piece)> = stage
        .pieces
        .iter()
        .filter(|p| p.moving.is_some())
        .enumerate()
        .filter(|(_, p)| p.moving == Some(true) && p.at <= t)
        .collect();
    let scenes: Vec<_> = glyphs
        .iter()
        .map(|(only, _)| stage.cues(|glyph, _| if glyph == *only { NONE } else { HIDDEN }))
        .collect();
    let mut bench = bench(axes, font, &scenes);
    bench.advance(t);
    let mut inks = text_regions(&bench);
    inks.push(rest.to_vec());
    (0..rest.len())
        .map(|p| inks.iter().filter(|ink| ink[p] != [0; 4]).count() >= 2)
        .collect()
}

/// 動く字が現れた時刻の面は動きなしの面と、途中の面は動く字を描いた所の外でその字の無い同じ配置の面と、
/// 落ち着いた面は動きなしの面と、バイトで一致する。フェードと組んだ動きも同じ。
///
/// `F16` では、別々の絵に焼いた 2 字のインクが重なる画素だけ、重ねる色空間の違いで動きなしと違ってよい。
#[test]
#[ignore = "real GPU"]
fn moving_glyphs_leave_every_other_pixel_alone() {
    let mut red = Vec::new();
    let runs = cases()
        .into_iter()
        .flat_map(|case| around(case.sample).map(|run| (case, run)));
    for (case, run) in runs {
        let Around {
            name: order,
            stage,
            home,
            midway,
            settled,
        } = run;
        let name = format!("{} {order}", case.name());
        let font = case.sample.font();
        let pair = |settled: Reveal, moving: Reveal| {
            stage.cues(|_, is_moving| if is_moving { moving } else { settled })
        };
        let mut scenes = vec![pair(NONE, NONE), pair(NONE, HIDDEN)];
        let motions = [HOP, FADED_SWING];
        for motion in motions {
            scenes.extend([pair(NONE, motion), pair(HIDDEN, motion)]);
        }
        let mut bench = bench(&case.axes, font, &scenes);
        let reach = (0.3 * FONT_PX * case.axes.scale).ceil() as usize + 1;
        for t in std::iter::once(home).chain(midway).chain([settled]) {
            bench.advance(t);
            let regions = text_regions(&bench);
            let (plain, absent) = (&regions[0], &regions[1]);
            let ink = differing(plain, absent);
            let near = grown(&ink, plain.len(), region_width(&bench), reach);
            for (motion, pair) in motions.iter().zip(regions[2..].chunks(2)) {
                let (seen, alone) = (&pair[0], &pair[1]);
                let what = format!("{name} {motion:?} t={t}ms");
                if t == settled {
                    let n = differing(seen, plain).len();
                    if n != 0 {
                        red.push(format!("{what}: 落ち着いた後に違う画素 {n}"));
                    }
                    continue;
                }
                if alone
                    .iter()
                    .zip(&near)
                    .any(|(px, near)| *px != [0; 4] && !near)
                {
                    red.push(format!("{what}: 動きの届かない所に字が在る"));
                }
                let drawn = alone.iter().filter(|px| **px != [0; 4]).count();
                // 跳ねは字を運ぶだけなので、定位置に描き残しが無ければ画素は増えない（重なりのほどける分だけ余す）。
                if *motion == HOP && drawn * 4 > ink.len() * 5 {
                    red.push(format!(
                        "{what}: 動く字の画素 {drawn} が定位置のインク {} より多い",
                        ink.len()
                    ));
                }
                let outside: Vec<usize> = differing(seen, absent)
                    .into_iter()
                    .filter(|&p| alone[p] == [0; 4])
                    .collect();
                if !outside.is_empty() {
                    let step = outside.iter().map(|&p| max_step(seen[p], absent[p])).max();
                    red.push(format!(
                        "{what}: 動く字の外で違う画素 {}（最大 {step:?} 階調）",
                        outside.len()
                    ));
                }
                let at_home = t == home;
                if !at_home && differing(seen, plain).is_empty() {
                    red.push(format!("{what}: 途中なのに動きなしと同じ"));
                }
                if at_home && *motion == HOP {
                    let over = differing(seen, plain);
                    if over.is_empty() {
                        continue;
                    }
                    let step = over.iter().map(|&p| max_step(seen[p], plain[p])).max();
                    let overlap = if case.axes.compose == ComposeMode::F16 {
                        ink_overlap(&case.axes, font, &stage, t, absent)
                    } else {
                        vec![false; plain.len()]
                    };
                    let stray = over.iter().filter(|&&p| !overlap[p]).count();
                    eprintln!(
                        "{what}: 除いた画素 {}（最大 {step:?} 階調）・2 字のインクが重なる画素 {}",
                        over.len() - stray,
                        overlap.iter().filter(|o| **o).count()
                    );
                    if stray != 0 {
                        red.push(format!(
                            "{what}: 現れた時刻に違う画素 {stray}（最大 {step:?} 階調）"
                        ));
                    }
                }
            }
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

/// フェードと動きは、同じ時刻に始まってそれぞれの長さで終わる。面は「動きだけの面 × フェードの不透明度」と
/// 1 階調（と丸めの分）以内で、両方が終われば動きなしの面とバイトで一致する。
#[test]
#[ignore = "real GPU"]
fn a_fade_and_a_motion_each_follow_their_own_length() {
    const PAIRS: [(Reveal, Reveal, u32); 2] = [
        (&["fade", "150", "swing", "300"], &["swing", "300"], 150),
        (&["fade", "300", "hop", "150"], &["hop", "150"], 300),
    ];
    let font = Sample::Emoji.font();
    let mut stage = Stage {
        at: GLYPH_MS,
        ..Stage::default()
    };
    // 動いてもインクが重ならないように、字の間を空ける。
    stage.add(true, 0.0, |s| s.text("あ\u{3000}\u{1f600}"));
    let mut red = Vec::new();
    for axes in cases()
        .into_iter()
        .filter(|c| c.sample == Sample::Emoji)
        .map(|c| c.axes)
    {
        let mut scenes = vec![stage.cues(|_, _| NONE)];
        for (both, motion, _) in PAIRS {
            scenes.extend([stage.cues(|_, _| both), stage.cues(|_, _| motion)]);
        }
        let mut bench = bench(&axes, font, &scenes);
        for elapsed in [35, 110, 185, 260, 300] {
            bench.advance(GLYPH_MS + elapsed);
            let regions = text_regions(&bench);
            for ((both, _, fade), pair) in PAIRS.iter().zip(regions[1..].chunks(2)) {
                let what = format!("{} {both:?} 経過 {elapsed}ms", axes.name());
                let opacity = (elapsed as f32 / *fade as f32).min(1.0);
                // `U8` は動きだけの面も 8 ビットへ丸めてあるので、式が不透明度 × 半階調だけ動きうる。
                let limit = 1.0 + opacity / 2.0 + 1e-3;
                let over = pair[0]
                    .iter()
                    .zip(&pair[1])
                    .filter(|(both, motion)| {
                        (0..4).any(|c| (both[c] as f32 - opacity * motion[c] as f32).abs() > limit)
                    })
                    .count();
                if over != 0 {
                    red.push(format!("{what}: 不透明度 {opacity} の式と違う画素 {over}"));
                }
                if elapsed == 300 && pair[0] != regions[0] {
                    red.push(format!("{what}: 両方が終わっても動きなしと違う"));
                }
            }
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

/// 文節の伸びで行の末尾の字が移り、その後に色つきの字・飾り・選択肢・印を含む行で送りの起きる台本と、
/// 2 行目より後の始まる時刻。
fn relocating() -> (Stage, u32) {
    let mut stage = Stage::default();
    stage.add(true, 1.0, |s| {
        s.text("今日はとてもいい天気でありがとうございました。")
    });
    let next = stage.at;
    for sample in [
        Sample::Emoji,
        Sample::Decorated,
        Sample::ChoiceUnderline,
        Sample::Marker,
        Sample::Emoji,
        Sample::JapaneseMono,
    ] {
        stage.newline();
        stage.add(true, 1.0, |s| sample.write(s));
    }
    (stage, next)
}

/// 折り返しの置き直し・自動の送り・手動の送りで動いている途中の字が移っても、面は、同じ台本を同じ時刻で
/// 新しく付けた区画の最初の合成とバイトで一致する。全部が落ち着けば、動きなしの面とも一致する。
#[test]
#[ignore = "real GPU"]
fn relocated_glyphs_keep_the_clock_and_settle_like_a_fresh_composite() {
    let mut red = Vec::new();
    let wrapped = cases()
        .into_iter()
        .filter(|c| c.sample == Sample::Emoji)
        .map(|c| Axes {
            word_wrap: true,
            ..c.axes
        });
    let font = Sample::Emoji.font();
    for axes in wrapped {
        let (stage, next) = relocating();
        let pattern = |glyph: usize, _: bool| {
            if glyph.is_multiple_of(2) {
                HOP
            } else {
                FADED_SWING
            }
        };
        let cues = [stage.cues(pattern), stage.cues(|_, _| NONE)];
        let mut history = bench(&axes, font, &[Vec::new(), Vec::new()]);
        let mut fed = [0; 2];
        let mut fresh_matches = |history: &Bench, t: u32, manual: bool, what: &str| {
            let due: Vec<TalkCue> = cues[0]
                .iter()
                .filter(|c| millis(c.fire_time) <= t)
                .cloned()
                .collect();
            let mut fresh = bench(&axes, font, &[due]);
            fresh.advance(t);
            if manual {
                scroll(&mut fresh, ScrollDir::Older);
                fresh.advance(t);
            }
            let n = differing(&text_regions(history)[0], &text_regions(&fresh)[0]).len();
            if n != 0 {
                red.push(format!("{} {what} t={t}ms: 違う画素 {n}", axes.name()));
            }
        };
        let end = (stage.at + MOTION_MS).next_multiple_of(STEP_MS);
        let mut before: Option<Vec<Px>> = None;
        let (mut rewrapped, mut scrolled) = (None, None);
        for t in (0..=end).step_by(STEP_MS as usize) {
            for ((scene, cues), fed) in history.scenes.iter_mut().zip(&cues).zip(&mut fed) {
                while let Some(c) = cues.get(*fed).filter(|c| millis(c.fire_time) <= t) {
                    scene.rt.apply_cue(c);
                    *fed += 1;
                }
            }
            history.advance(t);
            let hidden = {
                let scene = &history.scenes[0];
                scene.rt.has_hidden_lines_at(&scene.place)
            };
            if rewrapped.is_none() && t < next {
                let plain = text_regions(&history).pop().expect("動きなしの面");
                let left = |b: &Vec<Px>| b.iter().zip(&plain).any(|(b, p)| b[3] != 0 && p[3] == 0);
                if before.as_ref().is_some_and(left) {
                    rewrapped = Some(t);
                    fresh_matches(&history, t, false, "折り返しの置き直し");
                }
                before = Some(plain);
            }
            if scrolled.is_none() && hidden {
                scrolled = Some(t);
                fresh_matches(&history, t, false, "自動の送り");
                scroll(&mut history, ScrollDir::Older);
                history.advance(t);
                fresh_matches(&history, t, true, "手動の送り");
                scroll(&mut history, ScrollDir::Newer);
            }
            if scrolled.is_some_and(|s| t == s + 3 * STEP_MS) {
                fresh_matches(&history, t, false, "手動の送りから戻った後");
            }
        }
        fresh_matches(&history, end, false, "落ち着いた後");
        let regions = text_regions(&history);
        let n = differing(&regions[0], &regions[1]).len();
        if n != 0 {
            red.push(format!(
                "{}: 落ち着いた後に動きなしと違う画素 {n}",
                axes.name()
            ));
        }
        if rewrapped.is_none() || scrolled.is_none() {
            red.push(format!(
                "{}: 前提の置き直し {rewrapped:?}・送り {scrolled:?} が起きていない",
                axes.name()
            ));
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

/// 全部の場面を矢印で 1 行送る。
fn scroll(bench: &mut Bench, dir: ScrollDir) {
    for scene in &mut bench.scenes {
        let change = scene.rt.scroll_manual_at(&scene.place, dir, 1);
        assert_ne!(change, ScrollChange::Unchanged, "{dir:?} へ送れる");
    }
}
