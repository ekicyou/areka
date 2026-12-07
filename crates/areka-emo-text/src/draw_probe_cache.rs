//! # draw_probe_cache — 字の幅の控えの型（測りの条件・番号・重みの定数・台詞の段の入れ物）
//!
//! 字の幅の控えは 2 段で、台詞をまたいで残す字は全部の場所で 1 つの表へ、台詞の寿命の字は
//! 場所ごとの表（[`TalkProbes`]）へ置く。両方を 1 つのバイトの重みで数え、上限は
//! [`PROBE_CACHE_CAP_BYTES`] の 1 つ。値は測りの条件（[`ProbeCond`]）と字だけで決まる。
//!
//! 重みは「上限の下でその件が実際に占めうる最大のバイト」（std の `HashMap` の枠の詰まりの
//! 下限 7/16 と、Windows の既定のヒープの 16 バイト刻み・塊ごとの 16 バイトの頭書きを見込む）。
//!
//! 上限に届いたら、台詞の番号が進んだ古い台詞の段 → 残す段 → 入れようとしている場所の台詞の段の
//! 成功、の順に表を丸ごと手放す（表の並びに頼らないので、同じ使い方なら同じ字が残る）。
//!
//! **層規律**: COM 層の子——UI スレッド専有。測る処理は持たず、入れ物と重みの帳簿だけを置く。

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use tracing::{debug, info};

use super::{FontCatalog, FontFace};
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

    #[cfg(test)]
    fn successes(&self) -> usize {
        self.by_key
            .values()
            .flat_map(HashMap::values)
            .filter(|probe| probe.is_some())
            .count()
    }

    /// 全部を器ごと手放し、手放した重みを返す。
    pub(super) fn reset(&mut self) -> usize {
        let freed = self.weight;
        *self = TalkProbes::default();
        freed
    }
}

/// 条件の表の 1 つの席（`cond` が `None` なら空いた番号）。
pub(super) struct CondSlot {
    cond: Option<ProbeCond>,
    owners: u32,
    charged: bool,
}

/// 台詞の段の 1 つの席（台帳の写しと、表の件が属する台詞の番号）。
struct TalkSlot {
    fonts: Rc<FontCatalog>,
    epoch: u64,
    probes: TalkProbes,
}

/// 字の幅の控え（全部の文字の場所で 1 つ・UI スレッド専有）。
pub(crate) struct ProbeCache {
    cap: usize,
    weight: Cell<usize>,
    kept: RefCell<HashMap<(CondId, char), GlyphProbe>>,
    conds: RefCell<Vec<CondSlot>>,
    talks: RefCell<Vec<Option<TalkSlot>>>,
    reached: Cell<bool>,
    probes: Cell<u64>,
    logged: Cell<u64>,
    overflows: Cell<u64>,
    peak: Cell<usize>,
}

impl ProbeCache {
    /// 本番の上限（[`PROBE_CACHE_CAP_BYTES`]）の控え。
    pub(crate) fn new() -> ProbeCache {
        ProbeCache::with_cap(PROBE_CACHE_CAP_BYTES)
    }

    /// 上限 `cap` バイトの控え（本番は [`ProbeCache::new`] を通す）。
    pub(super) fn with_cap(cap: usize) -> ProbeCache {
        ProbeCache {
            cap,
            weight: Cell::new(0),
            kept: RefCell::new(HashMap::new()),
            conds: RefCell::new(Vec::new()),
            talks: RefCell::new(Vec::new()),
            reached: Cell::new(false),
            probes: Cell::new(0),
            logged: Cell::new(0),
            overflows: Cell::new(0),
            peak: Cell::new(0),
        }
    }

    /// 計測器が生まれたときに条件を引き（無ければ足す・重みはまだ足さない）、持ち主を 1 増やす。
    pub(super) fn enter(&self, cond: ProbeCond) -> CondId {
        let mut conds = self.conds.borrow_mut();
        let index = match conds.iter().position(|s| s.cond.as_ref() == Some(&cond)) {
            Some(i) => i,
            None => {
                let slot = CondSlot {
                    cond: Some(cond),
                    owners: 0,
                    charged: false,
                };
                match conds.iter().position(|s| s.cond.is_none()) {
                    Some(i) => {
                        conds[i] = slot;
                        i
                    }
                    None => {
                        conds.push(slot);
                        conds.len() - 1
                    }
                }
            }
        };
        conds[index].owners += 1;
        CondId(index as u32)
    }

    /// 計測器を捨てるときに持ち主を 1 減らす。字を持たない条件はすぐ空け、字を持つ条件は
    /// 上限で残す段を空けるまで残す（その字は上限の内に数え続ける）。
    pub(super) fn leave(&self, id: CondId) {
        let mut conds = self.conds.borrow_mut();
        let slot = &mut conds[id.0 as usize];
        slot.owners -= 1;
        if slot.owners == 0 && !slot.charged {
            slot.cond = None;
        }
    }

    /// 残す段を引く（書き込みなし）。
    pub(super) fn kept(&self, id: CondId, ch: char) -> Option<GlyphProbe> {
        self.kept.borrow().get(&(id, ch)).copied()
    }

    /// 残す段へ入れる（引いて無かった字だけ）。条件の最初の字なら条件の重みも一緒に通す。
    /// 断られたら入れない。
    pub(super) fn keep(&self, id: CondId, ch: char, probe: GlyphProbe, own: TalkId) {
        let need = |cache: &ProbeCache| {
            let conds = cache.conds.borrow();
            let slot = &conds[id.0 as usize];
            match (&slot.cond, slot.charged) {
                (Some(cond), false) => KEPT_ENTRY_BYTES + cond.bytes(),
                _ => KEPT_ENTRY_BYTES,
            }
        };
        if !self.admit_exact(need, own) {
            return;
        }
        self.conds.borrow_mut()[id.0 as usize].charged = true;
        let previous = self.kept.borrow_mut().insert((id, ch), probe);
        debug_assert!(previous.is_none(), "残す段の同じ字を 2 度入れた");
    }

    /// `need` の重みを足せるようにして足す。空けたことで `need` が変わった（条件の重みや台詞の段の
    /// 鍵の重みが要るようになった）ら、足した分を返して数え直す（2 度目の空けでは変わらない）。
    fn admit_exact(&self, need: impl Fn(&ProbeCache) -> usize, own: TalkId) -> bool {
        loop {
            let bytes = need(self);
            if !self.admit(bytes, own) {
                return false;
            }
            if need(self) == bytes {
                return true;
            }
            self.weight.set(self.weight.get() - bytes);
        }
    }

    /// `bytes` を足せるようにする。足せたら帳簿に足して true。上限を超えるなら、古い台詞の段を
    /// 全部 → 残す段を丸ごと → `own` の台詞の段の成功、の順に空け、なお足りなければ断る。
    pub(super) fn admit(&self, bytes: usize, own: TalkId) -> bool {
        let fits = |cache: &ProbeCache| cache.weight.get() + bytes <= cache.cap;
        if !fits(self) {
            if !self.reached.replace(true) {
                info!(
                    cap = self.cap,
                    weight = self.weight.get(),
                    kept = self.kept.borrow().len(),
                    conds = self.live_conds(),
                    "字の幅の控えが上限に届いた——成功した字を捨てて、要るときに測り直す"
                );
            }
            self.overflows.set(self.overflows.get() + 1);
            self.drop_stale_talks();
            if !fits(self) {
                self.drop_kept();
            }
            if !fits(self) {
                let freed = self.with_talk(own, |t| t.probes.drop_successes());
                self.release(freed);
            }
            if !fits(self) {
                return false;
            }
        }
        self.weight.set(self.weight.get() + bytes);
        self.peak.set(self.peak.get().max(self.weight.get()));
        true
    }

    fn release(&self, bytes: usize) {
        self.weight.set(self.weight.get() - bytes);
    }

    fn live_conds(&self) -> usize {
        self.conds
            .borrow()
            .iter()
            .filter(|s| s.cond.is_some())
            .count()
    }

    fn drop_stale_talks(&self) {
        let mut freed = 0;
        for slot in self.talks.borrow_mut().iter_mut().flatten() {
            let epoch = slot.fonts.talk_epoch();
            if slot.epoch != epoch {
                freed += slot.probes.reset();
                slot.epoch = epoch;
            }
        }
        self.release(freed);
    }

    fn drop_kept(&self) {
        let mut freed = std::mem::take(&mut *self.kept.borrow_mut()).len() * KEPT_ENTRY_BYTES;
        for slot in self.conds.borrow_mut().iter_mut() {
            if slot.charged {
                slot.charged = false;
                freed += slot.cond.as_ref().map_or(0, ProbeCond::bytes);
                if slot.owners == 0 {
                    slot.cond = None;
                }
            }
        }
        self.release(freed);
    }

    fn with_talk<R>(&self, own: TalkId, f: impl FnOnce(&mut TalkSlot) -> R) -> R {
        let mut talks = self.talks.borrow_mut();
        f(talks[own.0 as usize]
            .as_mut()
            .expect("台詞の段の席は計測器が持つあいだ埋まっている"))
    }

    /// 計測器が生まれたときに台詞の段の席を 1 つ取る（台帳の写しと今の台詞の番号を持つ）。
    pub(super) fn join_talk(&self, fonts: Rc<FontCatalog>) -> TalkId {
        let slot = TalkSlot {
            epoch: fonts.talk_epoch(),
            fonts,
            probes: TalkProbes::default(),
        };
        let mut talks = self.talks.borrow_mut();
        let index = match talks.iter().position(Option::is_none) {
            Some(i) => {
                talks[i] = Some(slot);
                i
            }
            None => {
                talks.push(Some(slot));
                talks.len() - 1
            }
        };
        TalkId(index as u32)
    }

    /// 台詞の段を引く。外の `None`＝未測定、内の `None`＝測れなかった。
    pub(super) fn talk_get(
        &self,
        own: TalkId,
        key: &FontKey,
        text: &str,
    ) -> Option<Option<GlyphProbe>> {
        self.with_talk(own, |t| t.probes.get(key, text))
    }

    /// この台詞のあいだ測らない見た目か。
    pub(super) fn talk_suppressed(&self, own: TalkId, key: &FontKey) -> bool {
        self.with_talk(own, |t| t.probes.is_suppressed(key))
    }

    /// 台詞の段へ入れる（引いて無かった字だけ）。断られた失敗はその見た目を測らない側へ回す。
    pub(super) fn talk_insert(
        &self,
        own: TalkId,
        key: &FontKey,
        text: &str,
        probe: Option<GlyphProbe>,
    ) {
        let admitted = self.admit_exact(
            |cache| cache.with_talk(own, |t| t.probes.insert_bytes(key, text)),
            own,
        );
        self.with_talk(own, |t| t.probes.insert(admitted, key, text, probe));
    }

    /// 台詞の切れ目: 席の表を器ごと手放して重みを返し、席の台詞の番号を今の番号にする。
    pub(super) fn reset_talk(&self, own: TalkId) {
        let freed = self.with_talk(own, |t| {
            t.epoch = t.fonts.talk_epoch();
            t.probes.reset()
        });
        self.release(freed);
        // Drop で出しても本番の終わりの run.log には残らないので、台詞の切れ目で出す。
        if self.probes.get() > self.logged.replace(self.probes.get()) {
            debug!(
                probes = self.probes.get(),
                overflows = self.overflows.get(),
                peak = self.peak.get(),
                cap = self.cap,
                "字の幅の控えの累計"
            );
        }
    }

    /// 計測器を捨てるとき: 席の表を手放して重みを返し、席を空ける。
    pub(super) fn leave_talk(&self, own: TalkId) {
        let slot = self.talks.borrow_mut()[own.0 as usize]
            .take()
            .expect("台詞の段の席は計測器が持つあいだ埋まっている");
        self.release(slot.probes.weight());
    }

    /// 字を 1 回測ったことを数える（上限で捨てた字の測り直しも含む）。
    pub(super) fn note_probe(&self) {
        self.probes.set(self.probes.get() + 1);
    }

    #[cfg(test)]
    pub(crate) fn weight(&self) -> usize {
        self.weight.get()
    }

    #[cfg(test)]
    pub(crate) fn probes(&self) -> u64 {
        self.probes.get()
    }

    #[cfg(test)]
    pub(crate) fn cap(&self) -> usize {
        self.cap
    }

    /// 残す段の条件 `id` の件と、`own` の台詞の段の成功の件の数。
    #[cfg(test)]
    pub(super) fn cached_successes(&self, id: CondId, own: TalkId) -> usize {
        let kept = self.kept.borrow().keys().filter(|(c, _)| *c == id).count();
        kept + self.with_talk(own, |t| t.probes.successes())
    }

    /// 帳簿を通さず表から数え直した重み（残す段の件 ＋ 字を持つ条件 ＋ 全部の席の台詞の段）。
    #[cfg(test)]
    pub(crate) fn recount(&self) -> usize {
        let kept = self.kept.borrow().len() * KEPT_ENTRY_BYTES;
        let conds: usize = self
            .conds
            .borrow()
            .iter()
            .filter(|s| s.charged)
            .filter_map(|s| s.cond.as_ref().map(ProbeCond::bytes))
            .sum();
        let talks: usize = self
            .talks
            .borrow()
            .iter()
            .flatten()
            .map(|s| s.probes.weight())
            .sum();
        kept + conds + talks
    }
}
