use super::ViewboxExecutor;
use super::test_support::{
    Rig, apply_fixture_script, diff_rows, fresh_pixels, geo_model, glyph_items, layout_frame,
    opaque_count, state_frame,
};
use crate::bindings::IDWriteFactory2;
use crate::canvas::ContentCanvas;
use crate::draw::{DWriteMetrics, ResolvedFont};
use crate::layout::{VisibleWindow, WrapPlan};
use crate::region::{ScaleContract, TextRegion};
use crate::state::{TextLayerConfig, TextLayerState};
use crate::surface::TextSurface;
use crate::writing::WritingMode;
use areka_sakura::contract::ActorKey;
use dola::time::testing::at_ms;
use dola::time::testing::ms;
use dola::{TimePoint, TimeSpan};

/// 積み上げた区画へ 1 フレーム描き、新しい区画の 1 フレーム目と画素を比べる。
struct Incremental {
    rig: Rig,
    surface: TextSurface,
    exec: ViewboxExecutor,
    image: (u32, u32),
    font: ResolvedFont,
    mode: WritingMode,
    contract: ScaleContract,
}

impl Incremental {
    fn new(image: (u32, u32), font: ResolvedFont, mode: WritingMode) -> Incremental {
        let mut rig = Rig::new();
        let surface = rig.attach(image, 1.0);
        let exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
        Incremental {
            rig,
            surface,
            exec,
            image,
            font,
            mode,
            contract: ScaleContract::new(1.0, None),
        }
    }

    /// 積み上げた区画の画素と、新しい区画の 1 フレーム目の画素を返す。
    fn render(
        &mut self,
        label: &str,
        canvas: &ContentCanvas,
        window: &VisibleWindow,
    ) -> (Vec<u8>, Vec<u8>) {
        self.exec
            .render(
                canvas,
                window,
                &self.font,
                self.mode,
                &self.contract,
                &mut self.surface,
                self.rig.tree_world(),
            )
            .unwrap_or_else(|e| panic!("{label}: render 失敗: {e:?}"));
        let live = self.rig.read(&self.surface);
        let fresh = fresh_pixels(
            &mut self.rig,
            self.image,
            canvas,
            window,
            &self.font,
            self.mode,
            &self.contract,
        );
        (fresh, live)
    }
}

/// 実 fixture（font 28px・行送り 30px・validrect 320×122・実 DWriteMetrics・行 1〜3 と
/// あふれを起こす短行 9 本）を typewriter 前進でスクロールまで進め、さらに後方の時刻へ
/// 戻して（スクロール済み → 未スクロール）も、積み上げた区画が新しい区画の 1 フレーム目と
/// 画素で一致する。
#[test]
fn forward_and_backward_frames_match_a_fresh_draw() {
    let image = (320u32, 122u32);
    let mode = WritingMode::HorizontalTb;
    let model = geo_model(Some(28));
    let font = ResolvedFont::resolve(&model);
    let region = TextRegion::resolve(&model, image, mode);
    let mut inc = Incremental::new(image, font.clone(), mode);
    let factory = inc
        .rig
        .core()
        .dwrite_factory()
        .expect("dwrite_factory")
        .clone();
    let metrics = DWriteMetrics::new(
        factory.as_interface::<IDWriteFactory2>(),
        &font,
        mode,
        &TextLayerConfig::default(),
    )
    .expect("DWriteMetrics");

    let actor = ActorKey::from("0");
    let mut state = TextLayerState::default();
    const REVEAL_INTERVAL: TimeSpan = ms(50);
    apply_fixture_script(&mut state, &actor, [TimeSpan::ZERO; 4], REVEAL_INTERVAL);

    let total_glyphs = 6 + 10 + 8 + 9 * 2;
    let mut scrolled_frames = 0;
    for step in 0..=(total_glyphs + 2) {
        let t = TimePoint::ZERO + REVEAL_INTERVAL.mul_div(step, 1) + ms(1);
        let (visible, _, canvas, window) =
            state_frame(&state, &actor, t, &region, mode, font.height, &metrics);
        let (fresh, live) = inc.render("前方", &canvas, &window);
        assert!(
            visible == 0 || opaque_count(&fresh) > 0,
            "前方 step={step} visible={visible}: 新しい区画の面に墨が無い"
        );
        if window.first_visible_line > 0 {
            scrolled_frames += 1;
        }
        assert!(
            fresh == live,
            "積み上げた区画が新しい区画と食い違う: step={step} t={t} visible={visible} 相違行 y={:?}",
            diff_rows(&fresh, &live, image.0, image.1)
        );
    }
    assert!(
        scrolled_frames > 0,
        "前方の進行でスクロールが 1 度も起きていない"
    );

    let big_t = TimePoint::ZERO + REVEAL_INTERVAL.mul_div(total_glyphs + 5, 1);
    for &back_t in &[big_t, at_ms(50), at_ms(300), at_ms(100), at_ms(500)] {
        let (visible, _, canvas, window) =
            state_frame(&state, &actor, back_t, &region, mode, font.height, &metrics);
        let (fresh, live) = inc.render("後方", &canvas, &window);
        assert!(
            opaque_count(&fresh) > 0,
            "後方 back_t={back_t} visible={visible}: 新しい区画の面に墨が無い"
        );
        assert_eq!(
            window.first_visible_line > 0,
            back_t == big_t,
            "後方 back_t={back_t}: スクロールの有無が想定と違う {window:?}"
        );
        assert!(
            fresh == live,
            "後方時刻ジャンプで積み上げた区画が新しい区画と食い違う: back_t={back_t} visible={visible} 相違行 y={:?}",
            diff_rows(&fresh, &live, image.0, image.1)
                .iter()
                .take(12)
                .collect::<Vec<_>>()
        );
    }
}

/// 改行を一切含まない行内縮小（visible=6「おっはよー！」→ visible=2「おっ」）でも、積み上げた区画が
/// 新しい区画の 1 フレーム目と画素で一致し、消えた字の墨が残らない。
#[test]
fn within_line_shrink_stays_equal_to_a_fresh_draw() {
    let image = (320u32, 122u32);
    let mode = WritingMode::HorizontalTb;
    let model = geo_model(Some(28));
    let font = ResolvedFont::resolve(&model);
    let region = TextRegion::resolve(&model, image, mode);
    let mut inc = Incremental::new(image, font.clone(), mode);
    let factory = inc
        .rig
        .core()
        .dwrite_factory()
        .expect("dwrite_factory")
        .clone();
    let metrics = DWriteMetrics::new(
        factory.as_interface::<IDWriteFactory2>(),
        &font,
        mode,
        &TextLayerConfig::default(),
    )
    .expect("DWriteMetrics");
    let items = glyph_items("おっはよー！");
    let mut inks = Vec::new();
    for &visible in &[6usize, 2usize] {
        let (_, canvas, window) = layout_frame(
            &items,
            visible,
            &region,
            mode,
            font.height,
            &metrics,
            WrapPlan::CharByChar,
        );
        let (fresh, live) = inc.render("行内縮小", &canvas, &window);
        assert_eq!(
            fresh, live,
            "行内縮小 visible={visible} で積み上げた区画が新しい区画と画素で一致する"
        );
        inks.push(opaque_count(&fresh));
    }
    assert!(
        inks[1] > 0 && inks[1] < inks[0],
        "墨の画素の数 visible 6 → 2 が {inks:?}（2 字の墨が在り、6 字より少ないはず）"
    );
}
