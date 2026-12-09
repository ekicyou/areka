//! 行の鍵の薄れている途中の字の欄と、字の番号から UTF-16 の区間への変換。
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "行の記録と結線層がまだ呼ばない")
)]

use super::LineKey;
use crate::layout::PositionedGlyph;

/// 1 行の薄れている途中の字（行の番号と、行の中の字の番号・不透明度）。
#[cfg_attr(test, expect(dead_code, reason = "結線層がまだ作らない"))]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LineGlyphFade {
    pub line: usize,
    pub glyphs: Vec<(usize, f32)>,
}

/// 行の鍵の欄（不透明度のビットと、その不透明度の字の番号の組。組は先頭の字の番号の昇順）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LineFade {
    groups: Vec<(u32, Vec<u32>)>,
}

impl LineFade {
    /// 字の番号と不透明度の並びから欄を作る（空なら無し）。
    pub(crate) fn new(glyphs: &[(usize, f32)]) -> Option<LineFade> {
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
        (!groups.is_empty()).then_some(LineFade { groups })
    }

    /// 組の並び（不透明度のビット, 字の番号の昇順）。
    pub(crate) fn groups(&self) -> &[(u32, Vec<u32>)] {
        &self.groups
    }

    fn same_partition(&self, other: &LineFade) -> bool {
        self.groups.len() == other.groups.len()
            && self
                .groups
                .iter()
                .zip(&other.groups)
                .all(|((_, a), (_, b))| a == b)
    }
}

impl LineKey {
    /// 薄れている途中の字の欄を入れる。
    pub(crate) fn set_fade(&mut self, fade: Option<LineFade>) {
        self.fade = fade;
    }

    /// 薄れている途中の字の欄。
    pub(crate) fn fade(&self) -> Option<&LineFade> {
        self.fade.as_ref()
    }

    /// 不透明度を除いて同じ鍵か＝行の中身と組の分け方が同じか（同じ残りの絵と字の絵を使えるか）。
    pub(crate) fn same_pictures(&self, other: &LineKey) -> bool {
        self.same_content(other)
            && match (&self.fade, &other.fade) {
                (None, None) => true,
                (Some(a), Some(b)) => a.same_partition(b),
                _ => false,
            }
    }

    /// 行の中身（薄れている途中の字の欄を除いた鍵）が同じか（字の絵を使い回せるか）。
    pub(crate) fn same_content(&self, other: &LineKey) -> bool {
        let LineKey {
            index,
            content,
            effects,
            origin_bits,
            k_bits,
            pull,
            fade: _,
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
