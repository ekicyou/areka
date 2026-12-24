//! 字の絵の置き場（COM 層）。

use std::cell::{RefCell, RefMut};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use bevy_ecs::world::World;
use windows_core::Interface;
use wintf::ecs::color::ComposeMode;

use crate::bindings::{ID2D1Bitmap1, IDWriteFontFace};
use crate::viewbox::PxRect;

/// 字の絵の覚えの上限（全部の場所の合計）: 絵の量（バイト）と件数。
const GLYPH_LIMIT: (u64, usize) = (8 * 1024 * 1024, 256);
/// 字形の種類の表の上限（場所ごとの件数）。
const CLASS_LIMIT: usize = 4096;

/// 字形の種類（描く場所・拡大率・筆に依らない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GlyphClass {
    /// 色つきで、どの部分も、覚えた絵の画素の一致を確かめた形式。
    Color,
    /// 色つきだが、確かめていない形式を含む（か聞けない）。
    Unproven,
    /// 色の形式の部分が無い。
    Plain,
}

/// 文字の場所 1 つの番号（使い回さない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct LayerId(u64);

/// 字の絵の鍵（小数は、どれも `to_bits()` のまま比べる）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct GlyphKey {
    /// 覚える場所（[`LayerPictures::layer`]）。
    pub layer: LayerId,
    /// 書体の顔の番地（[`face_address`]）。
    pub face: usize,
    pub glyphs: Box<[u16]>,
    /// 送り（単位が字形 1 つなら空）。
    pub advances: Box<[u32]>,
    pub offsets: Box<[(u32, u32)]>,
    pub em: u32,
    pub sideways: bool,
    pub bidi: u32,
    pub measuring: i32,
    /// 描くときの変換の全部。
    pub transform: [u32; 6],
    /// 単位の原点（変換を掛ける前）。
    pub origin: (u32, u32),
    /// 焼くときの筆の色。
    pub brush: [u32; 4],
    /// `F16` か。
    pub art: bool,
    pub paint_tree: bool,
}

/// 鍵に入れる、書体の顔の番地。
pub(super) fn face_address(face: &IDWriteFontFace) -> usize {
    face.as_raw() as usize
}

/// 単位 1 つについて覚えること。
#[derive(Clone, Debug, PartialEq)]
pub(super) enum GlyphKind {
    /// 使い回せる。`cut` は、行の絵の画素の座標でのインクの矩形。
    /// `bitmap` が無いのは、インクだけを覚えたもの（いつも前の手順で描く）。
    Color {
        cut: PxRect,
        bitmap: Option<ID2D1Bitmap1>,
    },
    /// 的の中にインクが無い。
    Blank,
}

/// 覚え 1 件。
pub(super) struct GlyphEntry {
    /// 鍵の番地を使い回させないために持つ。
    face: IDWriteFontFace,
    kind: GlyphKind,
    bytes: u64,
    used: u64,
}

impl GlyphEntry {
    pub(super) fn new(face: &IDWriteFontFace, kind: GlyphKind) -> GlyphEntry {
        let bytes = match &kind {
            GlyphKind::Color {
                bitmap: Some(bitmap),
                ..
            } => {
                // SAFETY: 生きている絵の寸を読むだけ。
                let size = unsafe { bitmap.GetPixelSize() };
                // 字の絵は、色空間に依らず 1 画素 4 バイト。
                u64::from(size.width) * u64::from(size.height) * 4
            }
            _ => 0,
        };
        GlyphEntry {
            face: face.clone(),
            kind,
            bytes,
            used: 0,
        }
    }
}

/// 全部の文字の場所が分け合う置き場。
pub(crate) type SharedPictures = Rc<RefCell<PictureStore>>;

/// World の置き場（無ければ入れる）。
pub(crate) fn pictures_in(world: &mut World) -> SharedPictures {
    if let Some(store) = world.get_non_send::<SharedPictures>() {
        return Rc::clone(store);
    }
    let store = SharedPictures::default();
    world.insert_non_send(Rc::clone(&store));
    store
}

/// 字の絵の覚えを持ち、全部の場所の合計の上限を守る。
pub(crate) struct PictureStore {
    glyphs: HashMap<GlyphKey, GlyphEntry>,
    glyph_limit: (u64, usize),
    /// 使った順を比べる数。
    clock: u64,
    /// 較正のための壊し方。
    #[cfg(test)]
    pub(super) fault: Fault,
    /// 描いた色つきの字形の数（焼くときの描きを含む。インクを測るための描きは数えない）。
    #[cfg(test)]
    pub(super) glyphs_drawn: u64,
    /// 覚えた絵を置いた回数。
    #[cfg(test)]
    pub(super) glyphs_placed: u64,
    /// 前の手順で描いた走りの写しのインクを測った回数（焼くときの測りは数えない）。
    #[cfg(test)]
    pub(super) inks_measured: u64,
}

/// 較正のための壊し方の種類。
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Fault {
    #[default]
    None,
    /// 描く場所（変換の平行移動と原点）を鍵に入れない。
    DropPlace,
    /// 先に在るインクと重なっても置く（走りの中の字形どうしの重なりは見る）。
    IgnoreInk,
}

impl Default for PictureStore {
    fn default() -> PictureStore {
        PictureStore {
            glyphs: HashMap::new(),
            glyph_limit: GLYPH_LIMIT,
            clock: 0,
            #[cfg(test)]
            fault: Fault::None,
            #[cfg(test)]
            glyphs_drawn: 0,
            #[cfg(test)]
            glyphs_placed: 0,
            #[cfg(test)]
            inks_measured: 0,
        }
    }
}

impl PictureStore {
    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    fn glyph_bytes(&self) -> u64 {
        self.glyphs.values().map(|entry| entry.bytes).sum()
    }

    /// 上限に収まるまで、使っていない時間の長い順に手放す。
    fn trim_glyphs(&mut self) {
        let (bytes, count) = self.glyph_limit;
        while self.glyphs.len() > count || self.glyph_bytes() > bytes {
            let oldest = self.glyphs.iter().min_by_key(|(_, entry)| entry.used);
            let Some(oldest) = oldest.map(|(key, _)| key.clone()) else {
                return;
            };
            self.glyphs.remove(&oldest);
        }
    }

    /// 上限（量・件数）を替え、すぐに収める。
    #[cfg(test)]
    pub(super) fn limit_glyphs(&mut self, bytes: u64, count: usize) {
        self.glyph_limit = (bytes, count);
        self.trim_glyphs();
    }

    /// 持っている量と件数（全部の場所の合計）。
    #[cfg(test)]
    pub(super) fn glyphs_held(&self) -> (u64, usize) {
        (self.glyph_bytes(), self.glyphs.len())
    }
}

/// 種類の表の鍵: 顔の番地・字形の番号・塗りの木を使うか。
type ClassKey = (usize, u16, bool);

/// 文字の場所 1 つの取っ手。落ちると、この場所の覚えを全部手放す。
pub(crate) struct LayerPictures {
    store: SharedPictures,
    layer: LayerId,
    /// 顔は、鍵の番地を使い回させないために持つ。
    classes: RefCell<HashMap<ClassKey, (IDWriteFontFace, GlyphClass)>>,
    /// 最後のフレームの、拡大率・合成の色空間・結果（描いている間は `None`・失敗は `Some(false)`）。
    #[cfg(test)]
    pub(crate) last_frame: std::cell::Cell<Option<(f32, ComposeMode, Option<bool>)>>,
}

impl LayerPictures {
    pub(crate) fn new(store: &SharedPictures) -> LayerPictures {
        // 置き場を借りずに番号を振る（借りられない回でも、番号が重ならない）。
        static NEXT: AtomicU64 = AtomicU64::new(0);
        LayerPictures {
            store: Rc::clone(store),
            layer: LayerId(NEXT.fetch_add(1, Ordering::Relaxed)),
            classes: RefCell::default(),
            #[cfg(test)]
            last_frame: Default::default(),
        }
    }

    /// フレームの始まり（描く前に、拡大率と合成の色空間を受け取る）。
    pub(super) fn begin_frame(&self, scale: f32, compose: ComposeMode) {
        #[cfg(test)]
        self.last_frame.set(Some((scale, compose, None)));
        #[cfg(not(test))]
        let _ = (scale, compose);
    }

    /// 描けたフレームの終わり。
    pub(super) fn end_frame(&self) {
        #[cfg(test)]
        self.finish_frame(true);
    }

    #[cfg(test)]
    fn finish_frame(&self, drawn: bool) {
        let frame = self.last_frame.get();
        self.last_frame
            .set(frame.map(|(scale, compose, _)| (scale, compose, Some(drawn))));
    }

    /// 置き場を借りる。もう借りているなら `error!` を残して `None`。
    fn open(&self) -> Option<RefMut<'_, PictureStore>> {
        let store = self.store.try_borrow_mut();
        if store.is_err() {
            tracing::error!(layer = self.layer.0, "字の絵の置き場をもう借りている");
        }
        store.ok()
    }

    fn release(&self) {
        if let Some(mut store) = self.open() {
            store.glyphs.retain(|key, _| key.layer != self.layer);
        }
    }

    /// 鍵に入れる、この場所の番号。
    pub(super) fn layer(&self) -> LayerId {
        self.layer
    }

    #[cfg(test)]
    pub(super) fn tally(&self, add: impl FnOnce(&mut PictureStore)) {
        add(&mut self.store.borrow_mut());
    }

    #[cfg(test)]
    pub(super) fn fault(&self) -> Fault {
        self.store.borrow().fault
    }

    /// 較正の壊し方を当てた鍵。
    #[cfg(test)]
    pub(super) fn faulted(&self, mut key: GlyphKey) -> GlyphKey {
        if self.fault() == Fault::DropPlace {
            key.transform[4..].fill(0);
            key.origin = (0, 0);
        }
        key
    }

    /// 覚えた字の絵（使った順が新しくなる）。
    pub(super) fn glyph(&self, key: &GlyphKey) -> Option<GlyphKind> {
        debug_assert_eq!(key.layer, self.layer);
        let mut store = self.open()?;
        let now = store.tick();
        let entry = store.glyphs.get_mut(key)?;
        entry.used = now;
        Some(entry.kind.clone())
    }

    /// 覚える。1 件で上限を越えるなら絵を捨て、インクだけを覚えて `false`。
    pub(super) fn remember(&self, key: GlyphKey, mut entry: GlyphEntry) -> bool {
        debug_assert_eq!(key.layer, self.layer);
        debug_assert_eq!(key.face, face_address(&entry.face));
        let Some(mut store) = self.open() else {
            return false;
        };
        let fits = entry.bytes <= store.glyph_limit.0;
        if !fits && let GlyphKind::Color { bitmap, .. } = &mut entry.kind {
            *bitmap = None;
            entry.bytes = 0;
        }
        entry.used = store.tick();
        store.glyphs.insert(key, entry);
        store.trim_glyphs();
        fits
    }

    /// 表に在る種類。無ければ `ask` で聞いて覚える。
    pub(super) fn class(
        &self,
        face: &IDWriteFontFace,
        glyph: u16,
        paint_tree: bool,
        ask: impl FnOnce() -> GlyphClass,
    ) -> GlyphClass {
        let key = (face_address(face), glyph, paint_tree);
        let known = self.classes.borrow().get(&key).map(|(_, class)| *class);
        known.unwrap_or_else(|| {
            let class = ask();
            let mut classes = self.classes.borrow_mut();
            if classes.len() >= CLASS_LIMIT {
                classes.clear();
            }
            classes.insert(key, (face.clone(), class));
            class
        })
    }

    /// この場所の覚えと種類の表を全部捨てる（フレームの失敗か、場所の片付け）。
    pub(crate) fn fail(&self) {
        #[cfg(test)]
        self.finish_frame(false);
        self.release();
        self.classes.borrow_mut().clear();
    }
}

impl Drop for LayerPictures {
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(test)]
#[path = "viewbox_draw_pictures_tests.rs"]
mod tests;
