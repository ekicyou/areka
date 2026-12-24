//! 字の絵の置き場の検査。

use std::cell::Cell;

use windows_core::IUnknown;
use wintf::com::dwrite::dwrite_create_factory;
use wintf::com::shared::D2D1DeviceContext;
use wintf::ecs::GraphicsCore;
use wintf::ecs::color::ComposeMode;

use super::super::record::target_props;
use super::super::test_support::require_hardware;
use super::*;
use crate::actor::test_support::{capture_alive, level_count};
use crate::bindings::{
    D2D_SIZE_U, D2D1_DEVICE_CONTEXT_OPTIONS_NONE, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL, ID2D1DeviceContext, IDWriteFactory2,
};

/// 1 辺 [`SIDE`] の絵 1 枚の量。
const PICTURE: u64 = (SIDE * SIDE * 4) as u64;
const SIDE: u32 = 8;

/// `DWRITE_FACTORY_TYPE_ISOLATED`。共有の工場の顔は、並んで走るほかのテストも持つので数えられない。
const ISOLATED_FACTORY: i32 = 1;

/// 既定の書体の一覧の `family` 番目の家族の、標準の顔。
fn face(factory: &IDWriteFactory2, family: u32) -> IDWriteFontFace {
    let mut fonts = None;
    // SAFETY: 生きている工場と一覧への問い合わせ。出の場所は生きている局所の値。
    unsafe {
        factory
            .GetSystemFontCollection(&mut fonts, false)
            .ok()
            .expect("書体の一覧");
        let family = fonts.expect("書体の一覧").GetFontFamily(family);
        let font = family.expect("家族").GetFirstMatchingFont(
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
        );
        font.expect("書体").CreateFontFace().expect("顔")
    }
}

fn key_of(place: &LayerPictures, face: &IDWriteFontFace, glyph: u16) -> GlyphKey {
    GlyphKey {
        layer: place.layer(),
        face: face_address(face),
        glyphs: [glyph].into(),
        advances: [].into(),
        offsets: [].into(),
        em: 24f32.to_bits(),
        sideways: false,
        bidi: 0,
        measuring: 0,
        transform: [0; 6],
        origin: (0, 0),
        brush: [0; 4],
        art: false,
        paint_tree: true,
    }
}

/// 描かずに覚えを出し入れする、ほかの層のテストの口。
impl LayerPictures {
    /// 絵の無い 1 件を覚える。
    pub(crate) fn remember_sample(&self, core: &GraphicsCore) {
        let factory = core.dwrite_factory().expect("dwrite");
        let face = face(factory.as_interface(), 0);
        let entry = GlyphEntry::new(&face, GlyphKind::Blank);
        assert!(self.remember(key_of(self, &face, 1), entry));
    }

    pub(crate) fn shares_store(&self, other: &LayerPictures) -> bool {
        Rc::ptr_eq(&self.store, &other.store)
    }

    /// この場所の覚えの件数。
    pub(crate) fn count(&self) -> usize {
        let store = self.store.borrow();
        let keys = store.glyphs.keys();
        keys.filter(|key| key.layer == self.layer).count()
    }
}

struct Bench {
    context: D2D1DeviceContext,
    /// 別々の家族の顔 2 つ。
    faces: [IDWriteFontFace; 2],
    store: SharedPictures,
}

impl Bench {
    fn new() -> Bench {
        let core = GraphicsCore::new().expect("実 GPU の装置");
        require_hardware(&core);
        let factory = dwrite_create_factory(ISOLATED_FACTORY).expect("dwrite");
        let factory = factory.as_interface::<IDWriteFactory2>();
        Bench {
            context: core
                .d2d_device()
                .expect("d2d")
                .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
                .expect("dc"),
            faces: [face(factory, 0), face(factory, 1)],
            store: SharedPictures::default(),
        }
    }

    /// 上限を絵 `pictures` 枚分と `count` 件にした置き場。
    fn limited(pictures: u64, count: usize) -> Bench {
        let bench = Bench::new();
        let mut store = bench.store.borrow_mut();
        store.limit_glyphs(pictures * PICTURE, count);
        drop(store);
        bench
    }

    fn picture(&self, side: u32) -> GlyphKind {
        let dc = self.context.as_interface::<ID2D1DeviceContext>();
        let size = D2D_SIZE_U {
            width: side,
            height: side,
        };
        // SAFETY: 生きている DC に、画素を渡さずに絵を作らせるだけ。
        let bitmap = unsafe { dc.CreateBitmap(size, None, 0, &target_props(ComposeMode::U8)) };
        GlyphKind::Color {
            cut: CUT,
            bitmap: Some(bitmap.expect("絵")),
        }
    }

    fn remember(&self, place: &LayerPictures, glyph: u16, kind: GlyphKind) -> bool {
        let entry = GlyphEntry::new(&self.faces[0], kind);
        place.remember(self.key(place, glyph), entry)
    }

    fn key(&self, place: &LayerPictures, glyph: u16) -> GlyphKey {
        key_of(place, &self.faces[0], glyph)
    }

    /// 使った順を変えずに、覚えに在る字形の番号。
    fn kept(&self, place: &LayerPictures) -> Vec<u16> {
        let store = self.store.borrow();
        let keys = store.glyphs.keys().filter(|key| key.layer == place.layer());
        let mut kept: Vec<u16> = keys.map(|key| key.glyphs[0]).collect();
        kept.sort_unstable();
        kept
    }

    fn held(&self) -> (u64, usize) {
        self.store.borrow().glyphs_held()
    }
}

const CUT: PxRect = PxRect {
    left: 1,
    top: 2,
    right: 9,
    bottom: 10,
};

const INK_ONLY: GlyphKind = GlyphKind::Color {
    cut: CUT,
    bitmap: None,
};

/// COM の物を持つ者の数。
fn holders(face: &IDWriteFontFace) -> u32 {
    let raw = face.clone().into_raw();
    // SAFETY: `into_raw` で手放した持ち分 1 つを返すだけ。`face` が生きているので物は残る。
    unsafe {
        let unknown = IUnknown::from_raw_borrowed(&raw).expect("顔");
        (unknown.vtable().Release)(raw)
    }
}

#[test]
fn a_remembered_picture_is_found_by_its_place_and_key() {
    let b = Bench::new();
    let (place, other) = (LayerPictures::new(&b.store), LayerPictures::new(&b.store));
    assert_ne!(place.layer(), other.layer());
    let kind = b.picture(SIDE);
    assert_eq!(place.glyph(&b.key(&place, 1)), None);
    assert!(b.remember(&place, 1, kind.clone()));
    assert!(b.remember(&place, 2, GlyphKind::Blank));
    assert_eq!(place.glyph(&b.key(&place, 1)), Some(kind));
    assert_eq!(place.glyph(&b.key(&place, 2)), Some(GlyphKind::Blank));
    assert_eq!(place.glyph(&b.key(&place, 3)), None);
    assert_eq!(other.glyph(&b.key(&other, 1)), None);
    assert_eq!(b.held(), (PICTURE, 2));
}

#[test]
fn the_oldest_used_picture_of_all_places_goes_first() {
    let b = Bench::limited(3, 100);
    let (left, right) = (LayerPictures::new(&b.store), LayerPictures::new(&b.store));
    for (place, glyph) in [(&left, 1), (&right, 2), (&left, 3)] {
        assert!(b.remember(place, glyph, b.picture(SIDE)));
    }
    assert!(left.glyph(&b.key(&left, 1)).is_some());
    for (glyph, want) in [
        (4, (vec![1, 3, 4], vec![])),
        (5, (vec![1, 4, 5], vec![])),
        (6, (vec![4, 5, 6], vec![])),
    ] {
        assert!(b.remember(&left, glyph, b.picture(SIDE)));
        assert_eq!((b.kept(&left), b.kept(&right)), want, "{glyph} の後");
        assert_eq!(b.held(), (3 * PICTURE, 3));
    }
}

#[test]
fn entries_without_a_picture_count_toward_the_sum_of_two_places() {
    let b = Bench::limited(100, 3);
    let (left, right) = (LayerPictures::new(&b.store), LayerPictures::new(&b.store));
    for glyph in 0..10 {
        let place = [&left, &right][usize::from(glyph % 2)];
        let kind = [INK_ONLY, GlyphKind::Blank, b.picture(SIDE)][usize::from(glyph % 3)].clone();
        assert!(b.remember(place, glyph, kind));
        assert_eq!(b.held().1, usize::from(glyph + 1).min(3));
    }
    assert_eq!((b.kept(&left), b.kept(&right)), (vec![8], vec![7, 9]));
}

#[test]
fn a_picture_over_the_limit_leaves_only_its_ink() {
    let b = Bench::limited(1, 100);
    let place = LayerPictures::new(&b.store);
    assert!(b.remember(&place, 1, b.picture(SIDE)), "ちょうどなら持つ");
    assert!(!b.remember(&place, 2, b.picture(SIDE + 1)));
    assert_eq!(place.glyph(&b.key(&place, 2)), Some(INK_ONLY));
    assert_eq!(b.kept(&place), [1, 2], "ほかの絵を追い出さない");
    assert_eq!(b.held(), (PICTURE, 2));
}

#[test]
fn remembering_the_same_key_again_replaces_the_picture() {
    let b = Bench::limited(1, 1);
    let place = LayerPictures::new(&b.store);
    assert!(b.remember(&place, 1, b.picture(SIDE)));
    let again = b.picture(SIDE);
    assert!(b.remember(&place, 1, again.clone()));
    assert_eq!(place.glyph(&b.key(&place, 1)), Some(again));
    assert_eq!(b.held(), (PICTURE, 1));
}

#[test]
fn a_zero_limit_keeps_nothing() {
    let b = Bench::new();
    let place = LayerPictures::new(&b.store);
    assert!(b.remember(&place, 1, b.picture(SIDE)));
    b.store.borrow_mut().limit_glyphs(0, 0);
    assert_eq!(b.held(), (0, 0));
    assert!(!b.remember(&place, 2, b.picture(SIDE)));
    assert_eq!(b.held(), (0, 0));
}

#[test]
fn the_limits_are_eight_mebibytes_and_256_entries() {
    let b = Bench::new();
    let place = LayerPictures::new(&b.store);
    for glyph in 0..300 {
        assert!(b.remember(&place, glyph, GlyphKind::Blank));
    }
    assert_eq!(b.held(), (0, 256));
    place.fail();
    // 1024 × 1024 画素は 4 MiB。
    for glyph in 0..3 {
        assert!(b.remember(&place, glyph, b.picture(1024)));
    }
    assert_eq!(b.held(), (8 * 1024 * 1024, 2));
}

#[test]
fn failing_or_dropping_a_place_clears_only_that_place() {
    let b = Bench::new();
    let face = &b.faces[0];
    let before = holders(face);
    let (left, right) = (LayerPictures::new(&b.store), LayerPictures::new(&b.store));
    let fill = |place: &LayerPictures| {
        b.remember(place, 1, b.picture(SIDE));
        b.remember(place, 2, INK_ONLY);
        place.class(face, 1, true, || GlyphClass::Color);
    };
    fill(&left);
    fill(&right);
    assert_eq!(b.held(), (2 * PICTURE, 4));
    assert_eq!(holders(face), before + 6, "覚えと表の 1 件ずつが顔を持つ");

    left.fail();
    assert_eq!((b.kept(&left), b.kept(&right)), (vec![], vec![1, 2]));
    assert_eq!(holders(face), before + 3);
    let asked = Cell::new(false);
    left.class(face, 1, true, || {
        asked.set(true);
        GlyphClass::Color
    });
    assert!(asked.get(), "種類の表も空になる");

    drop(right);
    assert_eq!(b.held(), (0, 0));
    drop(left);
    assert_eq!(holders(face), before);
}

#[test]
fn a_borrowed_store_is_logged_and_skipped() {
    let b = Bench::new();
    let (place, dropped) = (LayerPictures::new(&b.store), LayerPictures::new(&b.store));
    assert!(b.remember(&place, 1, INK_ONLY));
    let borrowed = b.store.borrow_mut();
    let ((), events) = capture_alive(|| {
        assert_eq!(place.glyph(&b.key(&place, 1)), None);
        assert!(!b.remember(&place, 2, INK_ONLY));
        drop(dropped);
    });
    drop(borrowed);
    let errors = level_count(&events, tracing::Level::ERROR);
    assert_eq!(
        errors,
        1 + 3,
        "対照の 1 行と、見送りごとに 1 行: {events:?}"
    );
    assert_eq!(b.kept(&place), [1]);
}

#[test]
fn a_class_is_asked_once_for_each_face_glyph_and_paint() {
    let b = Bench::new();
    let (place, asked) = (LayerPictures::new(&b.store), Cell::new(0));
    let [first, second] = &b.faces;
    let class = |face, glyph, paint_tree, answer| {
        place.class(face, glyph, paint_tree, || {
            asked.set(asked.get() + 1);
            answer
        })
    };
    use GlyphClass::{Color, Plain, Unproven};
    for _ in 0..2 {
        assert_eq!(class(first, 1, true, Color), Color);
        assert_eq!(class(first, 1, false, Unproven), Unproven);
        assert_eq!(class(first, 2, true, Plain), Plain);
        assert_eq!(class(second, 1, true, Plain), Plain);
    }
    assert_eq!(asked.get(), 4);
}

/// 聞く間に、同じ取っ手と置き場を使える。
#[test]
fn nothing_stays_borrowed_while_a_class_is_asked() {
    let b = Bench::new();
    let place = LayerPictures::new(&b.store);
    let class = place.class(&b.faces[0], 1, true, || {
        assert!(b.store.try_borrow_mut().is_ok());
        place.class(&b.faces[0], 2, true, || GlyphClass::Plain);
        GlyphClass::Color
    });
    assert_eq!(class, GlyphClass::Color);
}

#[test]
fn a_full_class_table_is_emptied_before_the_next_one() {
    let b = Bench::new();
    let place = LayerPictures::new(&b.store);
    let ask = |glyph| {
        let asked = Cell::new(false);
        place.class(&b.faces[0], glyph, true, || {
            asked.set(true);
            GlyphClass::Plain
        });
        asked.get()
    };
    assert!((0..4096).all(ask));
    assert!(!ask(0), "4,096 件目までは残る");
    assert!(ask(4096));
    assert_eq!(place.classes.borrow().len(), 1);
    assert!(ask(0));
}
