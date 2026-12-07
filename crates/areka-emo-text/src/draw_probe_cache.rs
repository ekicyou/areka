//! # draw_probe_cache — 字の幅の控えの型（測りの条件・番号・重みの定数・台詞の段の入れ物）
//!
//! 字の幅の控えは 2 段で、台詞をまたいで残す字は全部の場所で 1 つの表へ、台詞の寿命の字は
//! 場所ごとの表（[`TalkProbes`]）へ置く。両方を 1 つのバイトの重みで数え、上限は
//! [`PROBE_CACHE_CAP_BYTES`] の 1 つ。値は測りの条件（[`ProbeCond`]）と字だけで決まる。
//!
//! 重みは「上限の下でその件が実際に占めうる最大のバイト」（std の `HashMap` の枠の詰まりの
//! 下限 7/16 と、Windows の既定のヒープの 16 バイト刻み・塊ごとの 16 バイトの頭書きを見込む）。
//!
//! **層規律**: COM 層の子——UI スレッド専有。測る処理は持たず、入れ物と重みの定数だけを置く。

// 控えの持ち主と引き・入れの口がまだ無いあいだ、型と定数は未使用になる。
#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::Arc;

use super::FontFace;
use crate::layout::GlyphInk;
use crate::look::FontKey;
use crate::writing::WritingMode;

/// 控えの上限（重みの合計・4 MiB）。
pub(super) const PROBE_CACHE_CAP_BYTES: usize = 4 * 1024 * 1024;

/// 台詞をまたいで残す表の 1 件の重み。
pub(super) const KEPT_ENTRY_BYTES: usize = 64;

/// 台詞の段の 1 つの見た目（鍵）の重み。
pub(super) const TALK_KEY_BYTES: usize = 512;

const fn round_up_16(n: usize) -> usize {
    (n + 15) & !15
}

/// 台詞の段の 1 件の重み（`text_len` は字の綴りのバイト数）。
pub(super) const fn talk_entry_bytes(text_len: usize) -> usize {
    112 + round_up_16(16 + text_len)
}

/// 測りの条件 1 つの重み（`family_len` は家族名のバイト数）。
pub(super) const fn cond_bytes(family_len: usize) -> usize {
    144 + round_up_16(family_len)
}

/// 字 1 つの probe layout から読んだ値（控えの 1 件）。
#[derive(Clone, Copy)]
pub(super) struct GlyphProbe {
    pub(super) advance: f32,
    pub(super) ink: GlyphInk,
}

/// 字の綴り→値（`None`＝測れなかった）。
pub(super) type ProbesByText = HashMap<Arc<str>, Option<GlyphProbe>>;

/// 台詞をまたいで残す表の測りの条件の番号。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct CondId(pub(super) u32);

/// 台詞の段の席の番号。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct TalkId(pub(super) u32);

/// 字の値を決める書式の入力そのもの（場所の間で値を共有する鍵）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct ProbeCond {
    pub(super) family: String,
    pub(super) weight: i32,
    pub(super) style: i32,
    pub(super) stretch: i32,
    pub(super) height_bits: u32,
    pub(super) mode: WritingMode,
}

impl ProbeCond {
    /// 束縛書式へ渡すのと同じ顔・太字・斜体・大きさ・書字方向から作る。
    pub(super) fn new(
        face: &FontFace,
        bold: bool,
        italic: bool,
        height: f32,
        mode: WritingMode,
    ) -> ProbeCond {
        // FontFace に欄が増えたら、ここが書き足し忘れのコンパイルエラーになる。
        let FontFace {
            family,
            weight: _,
            stretch,
            style: _,
        } = face;
        ProbeCond {
            family: family.clone(),
            weight: face.weight_with(bold).0,
            style: face.style_with(italic).0,
            stretch: stretch.0,
            height_bits: height.to_bits(),
            mode,
        }
    }

    /// 条件の重み。
    pub(super) fn bytes(&self) -> usize {
        cond_bytes(self.family.len())
    }
}

/// 場所ごとの台詞の寿命の字（既定でない見た目・クラスタ・失敗）と、この台詞のあいだ測らない見た目。
#[derive(Default)]
pub(super) struct TalkProbes {
    by_key: HashMap<FontKey, ProbesByText>,
    suppressed: Vec<FontKey>,
    weight: usize,
}

impl TalkProbes {
    /// 自分の重み（鍵と件の重みの和）。
    pub(super) fn weight(&self) -> usize {
        self.weight
    }

    /// 引く。外の `None`＝未測定、内の `None`＝測れなかった。
    pub(super) fn get(&self, key: &FontKey, text: &str) -> Option<Option<GlyphProbe>> {
        self.by_key.get(key)?.get(text).copied()
    }

    /// この台詞のあいだ測らない見た目か。
    pub(super) fn is_suppressed(&self, key: &FontKey) -> bool {
        self.suppressed.contains(key)
    }

    /// `insert` が足す重み（新しい鍵なら鍵の分も）。
    pub(super) fn insert_bytes(&self, key: &FontKey, text: &str) -> usize {
        let key_bytes = if self.by_key.contains_key(key) {
            0
        } else {
            TALK_KEY_BYTES
        };
        key_bytes + talk_entry_bytes(text.len())
    }

    /// 入れる（引いて無かった字だけ）。`admitted` が偽なら、失敗はその見た目を測らない側へ移し、
    /// 成功は覚えずに捨てる。
    pub(super) fn insert(
        &mut self,
        admitted: bool,
        key: &FontKey,
        text: &str,
        probe: Option<GlyphProbe>,
    ) {
        if admitted {
            self.weight += self.insert_bytes(key, text);
            self.by_key
                .entry(key.clone())
                .or_default()
                .insert(Arc::from(text), probe);
        } else if probe.is_none() && !self.is_suppressed(key) {
            self.suppressed.push(key.clone());
        }
    }

    /// 成功の件だけを器ごと手放し、手放した重みを返す（失敗と測らない見た目は残す）。
    pub(super) fn drop_successes(&mut self) -> usize {
        let before = self.weight;
        let mut kept: HashMap<FontKey, ProbesByText> = HashMap::new();
        let mut weight = 0;
        for (key, texts) in self.by_key.drain() {
            let failures: ProbesByText = texts.into_iter().filter(|(_, p)| p.is_none()).collect();
            if failures.is_empty() {
                continue;
            }
            weight += TALK_KEY_BYTES
                + failures
                    .keys()
                    .map(|text| talk_entry_bytes(text.len()))
                    .sum::<usize>();
            kept.insert(key, failures);
        }
        self.by_key = kept;
        self.weight = weight;
        before - weight
    }

    /// 全部を器ごと手放し、手放した重みを返す。
    pub(super) fn reset(&mut self) -> usize {
        let freed = self.weight;
        *self = TalkProbes::default();
        freed
    }
}
