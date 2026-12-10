//! 字の現れ方の実 GPU の画素の檻: 薄れ切った行と、既定（`none` とキー無し）の画素。

#[path = "support/mod.rs"]
mod support;

#[path = "reveal_fade_pixels/mod.rs"]
mod pixels;

use pixels::{
    Axes, Bench, FADE, FADE_MS, FRAME_MS, GLYPH_MS, MIDWAY_MS, SAMPLES, Script, all_cases, axes,
    cases, differing,
};

/// 薄れ切った後の面は、`none` で同じ時刻まで進めた面とバイトで一致する。
/// 途中のフレームで面が違うことも確かめ、フェードが効いていない空振りを塞ぐ。
#[test]
#[ignore = "real GPU"]
fn a_settled_fade_matches_the_instant_surface_byte_for_byte() {
    let mut red = Vec::new();
    for case in cases() {
        let mut bench = Bench::new(&case, &[Some(FADE), Some("none")]);
        let mut midway = None;
        for t in case.frames() {
            bench.advance(t);
            if t == MIDWAY_MS {
                let [fade, none] = <[_; 2]>::try_from(bench.read_all()).expect("場面 2 つ");
                midway = Some(differing(&fade, &none));
            }
        }
        let [fade, none] = <[_; 2]>::try_from(bench.read_all()).expect("場面 2 つ");
        let settled = differing(&fade, &none);
        if midway == Some(0) || settled != 0 {
            red.push(format!(
                "{}: 途中で違う画素 {midway:?}・薄れ切った後に違う画素 {settled}",
                case.name()
            ));
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

/// `none` を明示した面とキー無しの面は、途中のフレームを含めてバイトで一致する。
#[test]
#[ignore = "real GPU"]
fn an_explicit_none_matches_a_missing_key_on_every_frame() {
    let mut red = Vec::new();
    for case in cases() {
        let mut bench = Bench::new(&case, &[Some("none"), None]);
        for t in case.frames() {
            bench.advance(t);
            let [none, missing] = <[_; 2]>::try_from(bench.read_all()).expect("場面 2 つ");
            let n = differing(&none, &missing);
            if n != 0 {
                red.push(format!("{} t={t}ms: 違う画素 {n}", case.name()));
                break;
            }
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

#[test]
fn the_sample_set_has_every_combination_once() {
    let names: std::collections::BTreeSet<_> = all_cases().iter().map(|c| c.name()).collect();
    assert_eq!(all_cases().len(), 8 * 2 * 2 * 2 * 2);
    assert_eq!(names.len(), all_cases().len());
}

/// 見本の組の外の書体と台本（合字・送りの要る長い行）も、部品を変えずに同じ組の台へ載せられる。
#[test]
fn a_script_outside_the_sample_set_fits_every_axis_without_the_gpu() {
    let _build: fn(&Axes, &str, &Script, &[Option<&str>]) -> Bench = Bench::with_script;
    let mut ligature = Script::default();
    ligature.text("fi");
    assert_eq!(ligature.settled_ms(), 2 * GLYPH_MS + FADE_MS + FRAME_MS);
    let mut long = Script::default();
    long.text(&"送りの要る長い行。".repeat(20));
    assert_eq!(long.cues.len(), 1);
    assert!(long.frames().len() > ligature.frames().len());
    assert_eq!(all_cases().len(), SAMPLES.len() * axes().len());
}
