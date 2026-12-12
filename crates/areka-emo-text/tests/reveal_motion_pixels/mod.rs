//! 字の動きの実 GPU の画素の檻の共有の部品（1 字ずつ動かせる台本の台と、文字の領域の画素の読み）。

// テストのファイルごとに使う部品が違い、使わない部品が dead_code になるため。
#![allow(dead_code)]

use std::ops::Range;

use areka_emo_text::actor::Margin;
use areka_emo_text::reveal_fade::{REVEAL_ARG, TEXT_COMMAND};
use areka_emo_text::surface::TextSurface;
use areka_sakura::cluster::clusters;
use areka_sakura::contract::{CueCommand, TalkCue, TimePoint};
use dola::time::testing::ms;

use crate::pixels::{Axes, Bench, Scene, Script};
use crate::support::cue;

pub type Px = [u8; 4];
pub type Reveal = &'static [&'static str];

pub const NONE: Reveal = &["none"];
/// 配置には数えられるが、測る間ずっと画素に出ない現れ方（いちばん長いフェードの始まり）。
pub const HIDDEN: Reveal = &["fade", "4294967295"];
pub const HOP: Reveal = &["hop", "300"];
pub const FADED_SWING: Reveal = &["fade", "150", "swing", "300"];
pub const MOTION_MS: u32 = 300;
pub const STEP_MS: u32 = 25;
/// バルーンの字の大きさ（`font.height`）。
pub const FONT_PX: f32 = 24.0;

/// 合図 1 つ。文字の合図は 1 字ずつに分け、どの字にも現れ方の指示を差せるようにする。
pub struct Piece {
    pub at: u32,
    pub command: CueCommand,
    /// 字なら、動かす字か（字でない合図は `None`）。
    pub moving: Option<bool>,
}

#[derive(Default)]
pub struct Stage {
    pub pieces: Vec<Piece>,
    pub at: u32,
}

impl Stage {
    /// `write` の台本を今の時刻から、字の間隔を `tempo` 倍にして積む（0 なら全部が同じ時刻）。
    pub fn add(&mut self, moving: bool, tempo: f32, write: impl FnOnce(&mut Script)) {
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
                    let tag = matches!(
                        command,
                        CueCommand::NewLine { .. } | CueCommand::Cursor { .. }
                    ) || command
                        .as_command_carrier()
                        .is_some_and(|(name, _)| name == areka_sakura::contract::FONT_TAG_CARRIER);
                    push(0, command.clone(), !tag);
                }
            }
        }
        self.at = paced(script.at);
    }

    pub fn newline(&mut self) {
        self.add(false, 0.0, |s| s.push(CueCommand::NewLine { ratio: 1.0 }));
    }

    /// 字ごとの現れ方を `reveal`（字の番号, 動かす字か）で決めた合図の列。
    pub fn cues(&self, reveal: impl Fn(usize, bool) -> Reveal) -> Vec<TalkCue> {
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

pub fn millis(at: TimePoint) -> u32 {
    let ticks = at.span_since(TimePoint::ZERO).expect("起点の後").as_ticks();
    (ticks / ms(1).as_ticks()) as u32
}

/// 場面ごとの合図の列を全部積んだ台。
pub fn bench(axes: &Axes, font: &str, scenes: &[Vec<TalkCue>]) -> Bench {
    let keyed: Vec<_> = scenes.iter().map(|cues| (None, cues.as_slice())).collect();
    bench_with(axes, font, &keyed)
}

/// 現れ方のキーの値と合図の列を、場面ごとに決めた台。
pub fn bench_with(axes: &Axes, font: &str, scenes: &[(Option<&str>, &[TalkCue])]) -> Bench {
    let keys: Vec<_> = scenes.iter().map(|(key, _)| *key).collect();
    let mut bench = Bench::with_script(axes, font, &Script::default(), &keys);
    for (scene, (_, cues)) in bench.scenes.iter_mut().zip(scenes) {
        for c in *cues {
            scene.rt.apply_cue(c);
        }
    }
    bench
}

/// 文字の面 1 枚の画素（premultiplied BGRA）と、文字の領域の外の余白。
pub struct Sheet {
    pub pixels: Vec<Px>,
    pub size: (usize, usize),
    pub margin: Margin,
}

impl Sheet {
    fn columns(&self) -> Range<usize> {
        self.margin.left as usize..self.size.0 - self.margin.right as usize
    }

    fn rows(&self) -> Range<usize> {
        self.margin.top as usize..self.size.1 - self.margin.bottom as usize
    }

    /// 番号 `p` の画素が文字の領域の中か。
    pub fn in_region(&self, p: usize) -> bool {
        self.columns().contains(&(p % self.size.0)) && self.rows().contains(&(p / self.size.0))
    }

    /// 余白を除いた文字の領域の画素。
    pub fn region(&self) -> Vec<Px> {
        self.rows()
            .flat_map(|y| &self.pixels[y * self.size.0..][self.columns()])
            .copied()
            .collect()
    }
}

/// 場面ごとの面の、余白を含む全部の画素。
pub fn sheets(bench: &Bench) -> Vec<Sheet> {
    let read = bench.scenes.iter().zip(bench.read_all());
    read.map(|(scene, bytes)| {
        let (w, h) = scene.size();
        Sheet {
            pixels: bytes.as_chunks::<4>().0.to_vec(),
            size: (w as usize, h as usize),
            margin: surface(scene).margin(),
        }
    })
    .collect()
}

/// 場面ごとの文字の領域の画素。動く字の在る場面の面だけが文字の領域の外に余白を持つので、面どうしの比べは
/// 余白を除いたこの画素で行う。
pub fn text_regions(bench: &Bench) -> Vec<Vec<Px>> {
    sheets(bench).iter().map(Sheet::region).collect()
}

/// 文字の領域の幅（物理ピクセル）。
pub fn region_width(bench: &Bench) -> usize {
    let scene = &bench.scenes[0];
    let margin = surface(scene).margin();
    (scene.size().0 - margin.left - margin.right) as usize
}

fn surface(scene: &Scene) -> &TextSurface {
    scene.rt.surface_at(&scene.place).expect("文字の面")
}

pub fn differing(a: &[Px], b: &[Px]) -> Vec<usize> {
    assert_eq!(a.len(), b.len(), "文字の領域の大きさ");
    (0..a.len()).filter(|&p| a[p] != b[p]).collect()
}

pub fn max_step(a: Px, b: Px) -> u8 {
    (0..4).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0)
}

/// `near` の画素から縦横 `reach` 以内の画素の印。
pub fn grown(near: &[usize], len: usize, width: usize, reach: usize) -> Vec<bool> {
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
