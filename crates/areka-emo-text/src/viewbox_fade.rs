//! 行の鍵の途中の字（薄れている字・動いている字）の欄と、字の番号から UTF-16 の区間への変換。

use super::LineKey;
use crate::layout::PositionedGlyph;

/// 動いている字の姿（定位置からのずれ image px・時計回りの傾き 度・傾ける中心 image px）。
/// 中心は行を記録する座標（文字の領域の左上が原点・送りの位置を含まない）で表す。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GlyphPose {
    pub offset: (f32, f32),
    pub tilt: f32,
    pub center: (f32, f32),
}

/// 動いている字 1 つ（行の中の字の番号・不透明度・姿）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PosedGlyph {
    pub glyph: u32,
    pub opacity: f32,
    pub pose: GlyphPose,
}

/// 1 行の途中の字（行の番号、薄れているだけの字の番号と不透明度、動いている字）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LineGlyphFade {
    pub line: usize,
    pub glyphs: Vec<(usize, f32)>,
    pub moving: Vec<PosedGlyph>,
}

/// 行の鍵の欄（薄れているだけの字を不透明度のビットごとにまとめた組と、番号の昇順の動いている字。組は先頭の字の番号の昇順）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LineFade {
    groups: Vec<(u32, Vec<u32>)>,
    moving: Vec<PosedGlyph>,
}

impl LineFade {
    /// 薄れているだけの字の番号と不透明度の並びと、動いている字の並びから欄を作る（どちらも空なら無し）。
    pub(crate) fn new(glyphs: &[(usize, f32)], moving: &[PosedGlyph]) -> Option<LineFade> {
        let mut sorted: Vec<(usize, u32)> = glyphs.iter().map(|&(g, o)| (g, o.to_bits())).collect();
        sorted.sort_unstable();
        sorted.dedup_by_key(|&mut (g, _)| g);
        let mut groups: Vec<(u32, Vec<u32>)> = Vec::new();
        for (glyph, bits) in sorted {
            match groups.iter_mut().find(|(b, _)| *b == bits) {
                Some((_, members)) => members.push(glyph as u32),
                None => groups.push((bits, vec![glyph as u32])),
            }
        }
        let mut moving = moving.to_vec();
        moving.sort_unstable_by_key(|g| g.glyph);
        (!groups.is_empty() || !moving.is_empty()).then_some(LineFade { groups, moving })
    }

    /// 組の並び（不透明度のビット, 字の番号の昇順）。
    pub(crate) fn groups(&self) -> &[(u32, Vec<u32>)] {
        &self.groups
    }

    /// 動いている字の並び（字の番号の昇順）。
    pub(crate) fn moving(&self) -> &[PosedGlyph] {
        &self.moving
    }

    /// 途中の字 `glyph` の不透明度（途中の字でなければ `None`）。
    pub(crate) fn opacity(&self, glyph: u32) -> Option<f32> {
        let moving = self.moving.iter().find(|g| g.glyph == glyph);
        moving.map(|g| g.opacity).or_else(|| {
            let group = self.groups.iter().find(|(_, m)| m.contains(&glyph));
            group.map(|(bits, _)| f32::from_bits(*bits))
        })
    }

    /// 見分けて焼く字の集まりの並び（組の並びの後ろに、動いている字を 1 字ずつ続ける）。
    pub(crate) fn parts(&self) -> impl Iterator<Item = &[u32]> {
        let moving = self.moving.iter().map(|g| std::slice::from_ref(&g.glyph));
        self.groups.iter().map(|(_, m)| m.as_slice()).chain(moving)
    }

    fn same_partition(&self, other: &LineFade) -> bool {
        self.groups.len() == other.groups.len()
            && self
                .groups
                .iter()
                .zip(&other.groups)
                .all(|((_, a), (_, b))| a == b)
            && self
                .moving
                .iter()
                .map(|g| g.glyph)
                .eq(other.moving.iter().map(|g| g.glyph))
    }
}

impl LineKey {
    /// 途中の字の欄を入れる。
    pub(crate) fn set_fade(&mut self, fade: Option<LineFade>) {
        self.fade = fade;
    }

    /// 途中の字の欄。
    pub(crate) fn fade(&self) -> Option<&LineFade> {
        self.fade.as_ref()
    }

    /// 行の中身・組の分け方・動いている字の番号の並びが同じか。不透明度・姿・切り抜きは見ない（同じ残りの絵と字の絵を使えるか）。
    pub(crate) fn same_pictures(&self, other: &LineKey) -> bool {
        self.same_content(other)
            && match (&self.fade, &other.fade) {
                (None, None) => true,
                (Some(a), Some(b)) => a.same_partition(b),
                _ => false,
            }
    }

    /// 行の中身（途中の字と切り抜きの欄を除いた鍵）が同じか（字の絵を使い回せるか）。
    pub(crate) fn same_content(&self, other: &LineKey) -> bool {
        let LineKey {
            index,
            content,
            effects,
            origin_bits,
            k_bits,
            pull,
            fade: _,
            clip: _,
        } = self;
        *index == other.index
            && *content == other.content
            && *effects == other.effects
            && *origin_bits == other.origin_bits
            && *k_bits == other.k_bits
            && *pull == other.pull
    }
}

/// 行の中の字 `glyph` の、行の文字列の中の UTF-16 の区間（始まり, 長さ）。
pub(crate) fn glyph_text_range(glyphs: &[PositionedGlyph], glyph: usize) -> (u32, u32) {
    let utf16 = |g: &PositionedGlyph| g.text.encode_utf16().count() as u32;
    let start = glyphs[..glyph].iter().map(utf16).sum();
    (start, utf16(&glyphs[glyph]))
}
