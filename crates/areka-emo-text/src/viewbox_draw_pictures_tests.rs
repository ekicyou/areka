//! 字の絵の覚えと絵の控えの置き場の検査。

use std::cell::Cell;
use std::sync::Weak;

use alloc_count_kit::AllocSession;
use bevy_ecs::entity::Entity;
use windows_core::IUnknown;
use wintf::com::dwrite::dwrite_create_factory;
use wintf::com::shared::D2D1DeviceContext;
use wintf::ecs::GraphicsCore;
use wintf::ecs::color::ComposeMode;

use super::super::nodes::LinePictures;
use super::super::record::{REUSE_OFF, target_props};
use super::super::test_support::require_hardware;
use super::*;
use crate::actor::test_support::{capture_alive, level_count};
use crate::bindings::{
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_NORMAL, IDWriteFactory2,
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

impl PictureHold {
    /// 札の持ち手の数を見る口。
    pub(crate) fn watch(&self) -> Weak<()> {
        Arc::downgrade(&self.0)
    }

    /// 控えに無い札と、その残りを見る口。
    pub(crate) fn sample() -> (PictureHold, Weak<()>) {
        let hold = PictureHold(Arc::default());
        let left = Arc::downgrade(&hold.0);
        (hold, left)
    }
}

/// 置き場の数えの写し。
#[derive(Clone, Copy, Debug)]
pub(crate) struct StoreTally {
    /// 作った絵と貸した絵（[`PictureUse`] の並び）。
    pub(crate) made: [u32; 6],
    pub(crate) lent: [u32; 6],
    pub(crate) glyphs_drawn: u64,
    pub(crate) glyphs_placed: u64,
    /// 字の絵の覚えの（量, 件数）。
    pub(crate) glyphs: (u64, usize),
    /// 控えの、使っていない絵の（量, 枚数）。
    pub(crate) unused: (u64, usize),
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

    /// 控えに、使っていない小さな絵（寸 1×1 のままで、行の絵には貸せない）を 1 枚置く。控えが手放すと、返した口の持ち手が 0 になる。
    pub(crate) fn pool_sample(&self, core: &GraphicsCore) -> Weak<()> {
        let dc = context(core);
        let format = intermediate_format(ComposeMode::U8);
        let picture = self.take(dc.as_interface(), (1, 1), format, PictureUse::Moving, true);
        let sample = Arc::downgrade(&picture.expect("絵").hold.0);
        assert_eq!(sample.strong_count(), 1, "前提: 控えだけが持つ");
        sample
    }

    /// 控えに在る、この場所の絵の寸（作った順とは限らない）。
    pub(crate) fn pooled_sizes(&self) -> Vec<(u32, u32)> {
        let store = self.store.borrow();
        let own = store.pool.iter().filter(|p| p.layer == self.layer);
        own.map(|p| p.size).collect()
    }

    /// 控えから、続きの絵か焼く下敷きとして貸した絵を外す。
    pub(crate) fn drop_work_pictures(&self) {
        let mut store = self.store.borrow_mut();
        store.pool.retain(|p| !matches!(p.of, Art | Bake));
    }

    /// 控えから借りた小さな絵の札を、行の節 `row` だけに持たせる。
    pub(crate) fn hold_by_row(&self, world: &mut World, row: Entity) -> Weak<()> {
        let dc = context(world.resource::<GraphicsCore>());
        let format = intermediate_format(ComposeMode::U8);
        let picture = self.take(dc.as_interface(), (1, 1), format, PictureUse::Row, false);
        let hold = picture.expect("絵").hold;
        let left = Arc::downgrade(&hold.0);
        world.entity_mut(row).insert(LinePictures(vec![hold]));
        assert_eq!(left.strong_count(), 2, "前提: 控えと節が持つ");
        left
    }

    /// 控えの上限（全部の場所の合計）を枚数 0 にする。
    pub(crate) fn pool_nothing(&self) {
        self.store.borrow_mut().limit_pool(0, 0);
    }

    /// 札の残る絵も貸す壊し方を入れるか外す。
    pub(crate) fn lend_held(&self, on: bool) {
        self.store.borrow_mut().fault = if on { Fault::LendHeld } else { Fault::None };
    }

    /// 行の絵・残りの絵・字の絵を（作った数, 貸した数）（全部の場所の合計）。
    pub(crate) fn row_tally(&self) -> (u32, u32) {
        let store = self.store.borrow();
        let sum = |of: &[u32; 6]| of[..=Moving as usize].iter().sum();
        (sum(&store.made), sum(&store.lent))
    }

    /// 置き場の数え（全部の場所の合計）。
    pub(crate) fn tally_of_store(&self) -> StoreTally {
        let store = self.store.borrow();
        let unused = store.pool.iter().filter(|p| !p.held());
        StoreTally {
            made: store.made,
            lent: store.lent,
            glyphs_drawn: store.glyphs_drawn,
            glyphs_placed: store.glyphs_placed,
            glyphs: store.glyphs_held(),
            unused: unused.fold((0, 0), |(b, n), p| (b + p.bytes, n + 1)),
        }
    }

    /// 次に貸せる絵が在っても、1 回だけ新しく作らせる。
    pub(crate) fn make_one(&self) {
        self.store.borrow_mut().fault = Fault::MakeOne;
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

fn context(core: &GraphicsCore) -> D2D1DeviceContext {
    let device = core.d2d_device().expect("d2d");
    device
        .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
        .expect("dc")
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
            context: context(&core),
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

    fn try_take(
        &self,
        place: &LayerPictures,
        size: (u32, u32),
        mode: ComposeMode,
        of: PictureUse,
    ) -> windows_core::Result<Picture> {
        let dc = self.context.as_interface::<ID2D1DeviceContext>();
        place.take(dc, size, intermediate_format(mode), of, of == Moving)
    }

    fn take(&self, place: &LayerPictures, size: (u32, u32), of: PictureUse) -> Picture {
        let picture = self.try_take(place, size, ComposeMode::U8, of);
        picture.expect("絵")
    }

    /// 寸ちょうどの行の絵。
    fn exact(&self, place: &LayerPictures, size: (u32, u32)) -> Picture {
        let dc = self.context.as_interface::<ID2D1DeviceContext>();
        let format = intermediate_format(ComposeMode::U8);
        place.take(dc, size, format, Row, true).expect("絵")
    }

    /// 1 回目のフレームを始めた場所。
    fn place(&self) -> LayerPictures {
        let place = LayerPictures::new(&self.store);
        next_frame(&place);
        place
    }

    /// 控えに在る絵の寸（使った順）。
    fn pooled(&self) -> Vec<(u32, u32)> {
        let store = self.store.borrow();
        let mut pooled: Vec<_> = store.pool.iter().map(|p| (p.used, p.size)).collect();
        pooled.sort_unstable();
        pooled.into_iter().map(|(_, size)| size).collect()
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

fn size_of(picture: &Picture) -> (u32, u32) {
    // SAFETY: 生きている絵の寸を読むだけ。
    let size = unsafe { picture.bitmap.GetPixelSize() };
    (size.width, size.height)
}

/// 場所の次のフレームを始める。
fn next_frame(place: &LayerPictures) {
    place.begin_frame(1.0, ComposeMode::U8);
}

use PictureUse::{Art, Bake, Group, Moving, Rest, Row};

#[test]
fn a_held_picture_is_not_lent_and_a_freed_one_waits_for_the_next_frame_of_its_place() {
    let b = Bench::new();
    let (place, other) = (b.place(), b.place());
    let first = b.take(&place, (30, 20), Row);
    let (bitmap, hold) = (first.bitmap.clone(), first.hold.clone());
    let again = || {
        let picture = b.take(&place, (30, 20), Row);
        picture.bitmap == bitmap
    };
    drop(first);
    next_frame(&place);
    assert!(!again(), "札の写しが 1 つでも残れば貸さない");

    drop(hold);
    assert!(!again(), "札が落ちた回には貸さない");
    place.end_frame();
    next_frame(&other);
    other.end_frame();
    assert!(!again(), "ほかの場所のフレームは数えない");

    next_frame(&place);
    let lent = b.take(&place, (30, 20), Row);
    let rest = [(); 3].map(|()| b.take(&place, (30, 20), Row));
    let mut all: Vec<_> = rest.iter().chain([&lent]).collect();
    assert!(all.iter().any(|p| p.bitmap == bitmap), "次の回には貸す");
    while let Some(picture) = all.pop() {
        assert!(
            all.iter().all(|p| p.bitmap != picture.bitmap),
            "2 度貸さない"
        );
    }
    assert_eq!(b.pooled().len(), 4, "空いた 4 枚だけを使い回す");
}

#[test]
fn the_fault_that_lends_held_pictures_does_so() {
    let b = Bench::new();
    let place = b.place();
    let first = b.take(&place, (30, 20), Row);
    b.store.borrow_mut().fault = Fault::LendHeld;
    assert!(b.take(&place, (30, 20), Row).bitmap == first.bitmap);
}

#[test]
fn the_smallest_picture_that_fits_is_lent() {
    let b = Bench::new();
    let place = b.place();
    let sizes = [(120, 97), (64, 64), (33, 90), (96, 1)];
    let made = sizes.map(|size| b.take(&place, size, Row));
    let want = [(128, 128), (64, 64), (64, 96), (96, 32)];
    assert_eq!(made.each_ref().map(size_of), want, "32 の倍数へ切り上げる");
    drop(made);
    for (size, want) in [
        ((60, 30), (96, 32)),
        ((60, 33), (64, 64)),
        ((64, 65), (64, 96)),
        ((65, 33), (128, 128)),
        ((129, 1), (160, 32)),
        ((1, 129), (32, 160)),
    ] {
        next_frame(&place);
        assert_eq!(size_of(&b.take(&place, size, Rest)), want, "{size:?}");
    }
    assert_eq!(b.pooled().len(), 6, "収まる絵が在れば作らない");
}

#[test]
fn a_new_size_is_never_rounded_over_what_the_device_can_make() {
    assert_eq!(
        [1, 32, 33, 90].map(|side| roomy(side, 100)),
        [32, 32, 64, 96]
    );
    assert_eq!([97, 100, 101].map(|side| roomy(side, 100)), [100, 100, 101]);

    let b = Bench::new();
    let place = b.place();
    let dc = b.context.as_interface::<ID2D1DeviceContext>();
    // SAFETY: 生きている DC の値を読むだけ。
    let most = unsafe { dc.GetMaximumBitmapSize() };
    assert_eq!(size_of(&b.take(&place, (most - 1, 1), Row)), (most, 32));
    let pooled = b.pooled();
    let (result, events) =
        capture_alive(|| b.try_take(&place, (most + 1, 1), ComposeMode::U8, Row));
    assert!(result.is_err(), "作れない寸を、小さい絵にすり替えない");
    let errors = level_count(&events, tracing::Level::ERROR);
    assert_eq!(errors, 1, "対照の 1 行だけ（記録は呼び手が残す）");
    assert_eq!(b.pooled(), pooled);
}

#[test]
fn a_moving_picture_is_lent_only_at_its_exact_size() {
    let b = Bench::new();
    let place = b.place();
    let moving = b.take(&place, (33, 17), Moving).bitmap;
    let still = b.take(&place, (64, 32), Group).bitmap;
    assert_eq!(b.pooled(), [(33, 17), (64, 32)], "動く字の絵は切り上げない");

    next_frame(&place);
    assert_eq!(size_of(&b.take(&place, (33, 16), Moving)), (33, 16));
    assert_eq!(size_of(&b.take(&place, (32, 17), Moving)), (32, 17));
    let same = b.take(&place, (64, 32), Moving).bitmap;
    assert!(same == still, "寸が合えば、何のための絵でも貸す");
    assert!(b.take(&place, (33, 17), Moving).bitmap == moving);

    next_frame(&place);
    let rows = [(); 2].map(|()| b.take(&place, (33, 17), Row));
    assert!(
        rows[0].bitmap == still,
        "ほかの絵には、動く字の絵を後に回す"
    );
    assert!(rows[1].bitmap == moving, "ほかに収まる絵が無ければ貸す");
}

#[test]
fn a_row_picture_asked_at_its_exact_size_is_made_and_lent_at_that_size() {
    let b = Bench::new();
    let place = b.place();
    let roomy = b.take(&place, (33, 17), Row).bitmap;
    let exact = b.exact(&place, (33, 17)).bitmap;
    assert_eq!(b.pooled(), [(64, 32), (33, 17)]);

    next_frame(&place);
    assert_eq!(size_of(&b.exact(&place, (32, 17))), (32, 17));
    assert!(b.exact(&place, (33, 17)).bitmap == exact);
    assert!(b.exact(&place, (64, 32)).bitmap == roomy);

    next_frame(&place);
    let first = b.exact(&place, (64, 32)).bitmap;
    assert!(first == roomy);
    let second = b.exact(&place, (64, 32)).bitmap;
    next_frame(&place);
    assert!(
        b.exact(&place, (64, 32)).bitmap == second,
        "寸ちょうどに作った絵から貸す"
    );
}

#[test]
fn other_uses_leave_the_exact_pictures_for_the_next_round() {
    let b = Bench::new();
    let place = b.place();
    let round = || {
        next_frame(&place);
        let taken = [Row, Rest, Group, Moving, Moving].map(|of| b.take(&place, (30, 20), of));
        let row = b.exact(&place, (30, 20));
        drop((taken, row));
        place.end_frame();
        std::mem::take(&mut b.store.borrow_mut().made)
    };
    assert_eq!(round(), [2, 1, 1, 2, 0, 0]);
    assert_eq!(round(), [0; 6], "寸ちょうどの絵のほうが小さくても取らない");
}

#[test]
fn a_picture_is_lent_only_to_its_place_and_format() {
    let b = Bench::new();
    let (place, other) = (b.place(), b.place());
    let first = b.take(&place, (30, 20), Row).bitmap;
    next_frame(&place);
    next_frame(&other);
    assert!(b.take(&other, (30, 20), Row).bitmap != first);
    let wide = b.try_take(&place, (30, 20), ComposeMode::F16, Row);
    let wide = wide.expect("絵").bitmap;
    assert!(wide != first);
    // SAFETY: 生きている絵の形式を読むだけ。
    let formats = [&first, &wide].map(|bitmap| unsafe { bitmap.GetPixelFormat().format });
    assert_eq!(
        formats,
        [ComposeMode::U8, ComposeMode::F16].map(intermediate_format)
    );
    assert!(b.take(&place, (30, 20), Row).bitmap == first);
}

/// すぐに戻すかは、何のために作ったかでなく、最後に何のために貸したかで決まる。
#[test]
fn only_pictures_last_lent_as_work_pictures_are_free_in_the_same_frame() {
    let b = Bench::new();
    let (place, other) = (b.place(), b.place());
    for work in [Art, Bake] {
        place.fail();
        let first = b.take(&place, (30, 20), work).bitmap;
        assert!(b.take(&place, (300, 20), Row).bitmap != first);
        other.finish_art();
        assert!(b.take(&place, (30, 20), work).bitmap != first, "ほかの場所");

        place.fail();
        let first = b.take(&place, (30, 20), work);
        place.finish_art();
        let second = b.take(&place, (30, 20), work).bitmap;
        assert!(second != first.bitmap, "使用中の絵は戻さない");

        let bitmap = first.bitmap.clone();
        drop(first);
        place.finish_art();
        // 使い終わった絵 2 枚を、同じ回の行の絵と残りの絵が借りる。
        let lent = [Row, Rest].map(|of| b.take(&place, (30, 20), of).bitmap);
        assert!(lent.contains(&bitmap) && lent.contains(&second));
        place.finish_art();
        let third = b.take(&place, (30, 20), work).bitmap;
        assert!(!lent.contains(&third), "行の絵として貸した絵は戻さない");

        next_frame(&place);
        // 行の絵として作った絵も、続きの絵として貸した後は戻る。
        let again = [(); 3].map(|()| b.take(&place, (30, 20), work).bitmap);
        assert!(lent.iter().all(|bitmap| again.contains(bitmap)));
        place.finish_art();
        let same = [(); 3].map(|()| b.take(&place, (30, 20), Row).bitmap);
        assert!(same.iter().all(|bitmap| again.contains(bitmap)), "{work:?}");
    }
}

#[test]
fn a_new_scale_or_color_space_drops_the_pool_of_that_place_only() {
    let b = Bench::new();
    let (place, other) = (b.place(), b.place());
    b.take(&other, (30, 20), Row);
    assert!(b.remember(&place, 1, GlyphKind::Blank));
    for (scale, compose) in [(1.25, ComposeMode::U8), (1.25, ComposeMode::F16)] {
        let held = b.take(&place, (30, 20), Row);
        b.take(&place, (70, 20), Row);
        assert_eq!(b.pooled().len(), 3);
        place.begin_frame(scale, compose);
        assert_eq!(b.pooled(), [(32, 32)], "使用中の絵も追わない");
        drop(held);
        let first = b.take(&place, (30, 20), Row).bitmap;
        place.end_frame();
        place.begin_frame(scale, compose);
        let again = b.take(&place, (30, 20), Row).bitmap;
        assert!(again == first, "同じ値の次の回は残る");
        place.fail();
        assert!(b.remember(&place, 1, GlyphKind::Blank));
    }
    assert_eq!(b.kept(&place), [1], "字の絵の覚えは残る");
}

#[test]
fn unused_pictures_of_all_places_go_oldest_first_and_used_ones_are_not_counted() {
    let b = Bench::new();
    let (left, right) = (b.place(), b.place());
    let held = b.take(&left, (32, 32), Row);
    for (place, width) in [(&left, 64), (&right, 96), (&left, 128), (&right, 160)] {
        b.take(place, (width, 32), Row);
    }
    next_frame(&left);
    assert_eq!(size_of(&b.take(&left, (64, 32), Row)), (64, 32));
    assert_eq!(b.pooled().len(), 5, "フレームの途中では手放さない");

    let limit = |bytes, count| {
        b.store.borrow_mut().limit_pool(bytes, count);
        left.end_frame();
        b.pooled()
    };
    let all = [(32, 32), (96, 32), (128, 32), (160, 32), (64, 32)];
    assert_eq!(limit(u64::MAX, 4), all, "使用中の 1 枚は数えない");
    assert_eq!(limit(u64::MAX, 3), [all[0], all[2], all[3], all[4]]);
    let bytes = (160 + 64) * 32 * 4;
    assert_eq!(limit(bytes, 32), [all[0], all[3], all[4]]);
    assert_eq!(limit(bytes - 1, 32), [all[0], all[4]]);
    assert_eq!(limit(0, 0), [all[0]], "使用中の絵は手放さない");
    drop(held);
    assert_eq!(limit(0, 0), []);
}

#[test]
fn the_pool_keeps_its_limits_of_sixteen_mebibytes_and_many_pictures() {
    let b = Bench::new();
    let place = b.place();
    // `total` 枚のうち `count` 枚を使用中にして、残った使っていない絵の数。
    let unused = |total, count, side, mode| {
        let take = |_| b.try_take(&place, (side, side), mode, Row).expect("絵");
        let mut taken: Vec<_> = (0..total).map(take).collect();
        taken.truncate(count);
        place.end_frame();
        let left = b.pooled().len() - count;
        drop(taken);
        place.fail();
        left
    };
    let most = POOL_LIMIT.1;
    assert_eq!(unused(most + 8, 3, 32, ComposeMode::U8), most);
    // 1024 × 1024 画素は 4 MiB。`F16` はその倍。
    assert_eq!(unused(6, 0, 1024, ComposeMode::U8), 4);
    assert_eq!(unused(6, 0, 1024, ComposeMode::F16), 2);

    next_frame(&place);
    let big = [(); 4].map(|()| b.take(&place, (1024, 1024), Row));
    let small = b.take(&place, (1, 1), Row);
    drop((big, small));
    place.end_frame();
    assert_eq!(b.pooled().len(), 4, "16 MiB を少しでも越えれば手放す");
}

#[test]
fn failing_or_dropping_a_place_empties_only_its_pool() {
    let b = Bench::new();
    let (left, right) = (b.place(), b.place());
    let held = b.take(&left, (30, 20), Row);
    b.take(&left, (70, 20), Row);
    b.take(&right, (100, 20), Row);
    left.fail();
    assert_eq!(b.pooled(), [(128, 32)]);

    let bitmap = held.bitmap.clone();
    drop(held);
    next_frame(&left);
    assert!(b.take(&left, (30, 20), Row).bitmap != bitmap);
    drop(right);
    assert_eq!(b.pooled(), [(32, 32)]);
    drop(left);
    assert_eq!(b.pooled(), []);
}

#[test]
fn made_and_lent_pictures_are_counted_by_use_and_the_fault_makes_one_more() {
    let b = Bench::new();
    let place = b.place();
    let uses = [Row, Rest, Group, Moving, Art, Bake];
    let lap = || {
        next_frame(&place);
        let taken: Vec<_> = uses
            .iter()
            .enumerate()
            .flat_map(|(n, of)| vec![*of; n + 1])
            .map(|of| b.take(&place, if of == Moving { (16, 16) } else { (30, 20) }, of))
            .collect();
        drop(taken);
        place.end_frame();
        let mut store = b.store.borrow_mut();
        (
            std::mem::take(&mut store.made),
            std::mem::take(&mut store.lent),
        )
    };
    let lent = [1, 2, 3, 4, 5, 6];
    assert_eq!(lap(), (lent, lent));
    assert_eq!(lap(), ([0; 6], lent));

    b.store.borrow_mut().fault = Fault::MakeOne;
    assert_eq!(lap(), ([1, 0, 0, 0, 0, 0], lent));
    assert_eq!(lap(), ([0; 6], lent), "1 回だけ");
}

#[test]
fn with_reuse_off_every_loan_is_a_new_picture_of_the_asked_size() {
    let b = Bench::new();
    let place = b.place();
    let pooled = b.take(&place, (30, 20), Row).bitmap;
    REUSE_OFF.set(true);
    let mut seen = vec![pooled];
    for _ in 0..3 {
        next_frame(&place);
        let picture = b.take(&place, (30, 20), Row);
        assert_eq!(size_of(&picture), (30, 20));
        assert!(!seen.contains(&picture.bitmap));
        seen.push(picture.bitmap);
    }
    REUSE_OFF.set(false);
    let store = b.store.borrow();
    assert_eq!((store.made[0], store.lent[0]), (4, 4));
    assert_eq!(store.pool.len(), 1, "控えにも入れない");
}

#[test]
fn a_loan_from_a_borrowed_store_is_a_new_picture_and_one_error() {
    let b = Bench::new();
    let place = b.place();
    let borrowed = b.store.borrow_mut();
    let (picture, events) = capture_alive(|| b.take(&place, (30, 20), Row));
    drop(borrowed);
    assert_eq!(size_of(&picture), (30, 20));
    assert_eq!(level_count(&events, tracing::Level::ERROR), 1 + 1);
    assert_eq!(b.pooled(), []);
}

/// 温めの後のフレームは、貸し借りをしても、ヒープを確保しない。
#[test]
fn a_warm_frame_allocates_nothing() {
    let b = Bench::new();
    let place = b.place();
    let _held = b.take(&place, (200, 20), Row);
    let frame = || {
        next_frame(&place);
        for of in [Moving, Row] {
            b.take(&place, (30, 20), of);
        }
        place.end_frame();
    };
    frame();
    let session = AllocSession::begin();
    let ((), tally) = session.window(frame);
    assert_eq!((tally.allocs, tally.reallocs), (0, 0));
    assert_eq!(b.pooled().len(), 3);
}
