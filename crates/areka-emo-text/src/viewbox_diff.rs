//! 行の範囲と行の集まりの判定（`viewbox.rs` の子・純粋層）。

use super::fade::LineFade;
use super::{LineOverhang, block_axis_vector};
use crate::canvas::{ContentCanvas, Resident, ResidentContent, TextEffects};
use crate::writing::WritingMode;

/// 行の範囲（送りを含まない区画の座標・整数の物理ピクセル・面で切らない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PxRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PxRect {
    pub(crate) fn translate(self, dx: i32, dy: i32) -> PxRect {
        PxRect {
            left: self.left.saturating_add(dx),
            top: self.top.saturating_add(dy),
            right: self.right.saturating_add(dx),
            bottom: self.bottom.saturating_add(dy),
        }
    }

    pub(crate) fn meets(&self, surface_size: (u32, u32)) -> bool {
        let (w, h) = (surface_size.0 as i64, surface_size.1 as i64);
        (self.left as i64) < w && self.right > 0 && (self.top as i64) < h && self.bottom > 0
    }
}

/// 行の記録の鍵（同じ鍵なら同じ命令の列になる）。
///
/// 字・書式・行の中の印・ホバーと帯・装飾は住人の中身ごと比べ、原点と k はビットで比べる。
/// 書体や印の見た目など住人の外の入力が変わったときは、覚えた鍵を呼び手が全部忘れる。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LineKey {
    pub(super) index: usize,
    pub(super) content: ResidentContent,
    pub(super) effects: TextEffects,
    pub(super) origin_bits: (u32, u32),
    pub(super) k_bits: u32,
    /// 下線を面の内側へ寄せうる行の、その回の面の範囲（寄せの答えが変われば記録し直す）。
    pub(super) pull: Option<(u32, u32)>,
    /// 途中の字（操作は `viewbox_fade.rs`）。
    pub(super) fade: Option<LineFade>,
    /// 落ち着いた字を切り抜く矩形（行の範囲の座標）。
    pub(super) clip: Option<PxRect>,
}

impl LineKey {
    pub(crate) fn new(index: usize, resident: &Resident, k: f32) -> LineKey {
        let (dx, dy) = resident.transform.offset();
        LineKey {
            index,
            content: resident.content.clone(),
            effects: resident.effects,
            origin_bits: (dx.to_bits(), dy.to_bits()),
            k_bits: k.to_bits(),
            pull: None,
            fade: None,
            clip: None,
        }
    }

    /// 下線の寄せの答え（[`crate::underline::pull_window`]）を鍵に入れる。
    pub(crate) fn set_pull(&mut self, pull: Option<(u32, u32)>) {
        self.pull = pull;
    }

    /// 落ち着いた字を切り抜く矩形を鍵に入れる。
    #[cfg_attr(not(test), expect(dead_code))]
    pub(crate) fn set_clip(&mut self, clip: Option<PxRect>) {
        self.clip = clip;
    }
}

/// 区画に置く 1 行（行の番号・記録の鍵・範囲）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LineSpec {
    pub index: usize,
    pub key: LineKey,
    pub range: PxRect,
}

/// 行の範囲＝字の箱 ∪ 測ったはみ出し（下線・帯の広げを合わせた値）を ×k して外向きに丸めた矩形。
///
/// 守りの余白を足さず、面でも行の帯でも切らない（隣の行との重なりは許す）。字を持たない住人は `None`。
pub(crate) fn line_range(resident: &Resident, k: f32, overhang: LineOverhang) -> Option<PxRect> {
    let run = match &resident.content {
        ResidentContent::GlyphRun(run) => run,
        ResidentContent::Choice(choice) => &choice.run,
        ResidentContent::Image(_) | ResidentContent::Surface(_) => return None,
    };
    if run.glyphs.is_empty() {
        return None;
    }
    let (dx, dy) = resident.transform.offset();
    let (w, h) = run.size;
    let range = PxRect {
        left: ((dx - overhang.left) * k).floor() as i32,
        top: ((dy - overhang.top) * k).floor() as i32,
        right: ((dx + w + overhang.right) * k).ceil() as i32,
        bottom: ((dy + h + overhang.bottom) * k).ceil() as i32,
    };
    (range.right > range.left && range.bottom > range.top).then_some(range)
}

/// 送りの位置 `committed` で範囲が区画の描画面と交わる行を、行の番号の昇順に集める（純粋）。
///
/// `overhangs` は住人と 1:1（足りない行は 0）。
pub(crate) fn collect_lines(
    canvas: &ContentCanvas,
    k: f32,
    overhangs: &[LineOverhang],
    committed: i32,
    mode: WritingMode,
    surface_size: (u32, u32),
) -> Vec<LineSpec> {
    let (sx, sy) = block_axis_vector(mode, committed);
    canvas
        .residents
        .iter()
        .enumerate()
        .filter_map(|(index, resident)| {
            let overhang = overhangs.get(index).copied().unwrap_or_default();
            let range = line_range(resident, k, overhang)?;
            range
                .translate(sx, sy)
                .meets(surface_size)
                .then(|| LineSpec {
                    index,
                    key: LineKey::new(index, resident, k),
                    range,
                })
        })
        .collect()
}
