//! 字の現れ方の実 GPU の画素の檻: ホバーの帯と一緒に薄れる字と、書記素をまたぐ合字の受け入れた限界。

#[path = "support/mod.rs"]
mod support;

#[path = "reveal_fade_pixels/mod.rs"]
mod pixels;

use std::collections::BTreeMap;

use wintf::ecs::color::{ComposeMode, linear_to_srgb, srgb_to_linear};

use pixels::{Bench, FADE, FADE_MS, GLYPH_MS, Script, axes};

const GOTHIC: &str = "MS Gothic";

/// 読み戻しの 1 画素（premultiplied BGRA）の並び。
fn px(bytes: &[u8]) -> &[[u8; 4]] {
    bytes.as_chunks::<4>().0
}

/// 時刻 `a` に現れた字の、フレームの時刻 `t` での不透明度（薄れている途中でなければ `None`）。
fn opacity(t: u32, a: u32) -> Option<f32> {
    (t >= a && t - a < FADE_MS).then(|| (t - a) as f32 / FADE_MS as f32)
}

/// 書体が全部この機械に在るか（無ければ名前を出して比べない）。
fn installed(what: &str, fonts: &[&str]) -> bool {
    let absent: Vec<_> = fonts
        .iter()
        .filter(|f| !support::fixture::font_is_installed(f))
        .collect();
    if !absent.is_empty() {
        eprintln!("{what}: 書体 {absent:?} がこの機械に無いので比べない");
    }
    absent.is_empty()
}

/// `limit` 階調を超えて違う最初の成分（フェードの面の値, 式の値）。
fn beyond(got: [u8; 4], want: impl Fn(usize) -> f32, limit: f32) -> Option<(u8, f32)> {
    (0..4)
        .map(|c| (got[c], want(c)))
        .find(|(g, w)| (*g as f32 - w).abs() > limit + 1e-3)
}

/// 読み戻しの 8 ビットの値から、重ねの計算をする値（`F16` は線形の光）へ直す。
fn blend_space(px: [u8; 4], compose: ComposeMode) -> [f32; 4] {
    let a = px[3] as f32 / 255.0;
    std::array::from_fn(|c| match compose {
        ComposeMode::U8 => px[c] as f32 / 255.0,
        ComposeMode::F16 if c == 3 => a,
        ComposeMode::F16 if a <= 0.0 => 0.0,
        ComposeMode::F16 => srgb_to_linear((px[c] as f32 / 255.0 / a).clamp(0.0, 1.0)) * a,
    })
}

/// [`blend_space`] の逆（`F16` は wintf の `to_bgra8` と同じ直し方）。
fn to_levels(v: [f32; 4], compose: ComposeMode) -> [f32; 4] {
    let a = v[3];
    std::array::from_fn(|c| match compose {
        ComposeMode::F16 if c < 3 && a <= 0.0 => 0.0,
        ComposeMode::F16 if c < 3 => linear_to_srgb((v[c] / a).clamp(0.0, 1.0)) * a * 255.0,
        _ => v[c] * 255.0,
    })
}

/// 「帯 × 不透明度」の上に「字 × 不透明度」を重ねた、読み戻しの 8 ビットの値。
///
/// 字の覆いの割合は、帯だけの画素 `band` と、帯の上の字の画素 `full` と、文字の色 `text` から求める。
fn overlay(band: [u8; 4], full: [u8; 4], text: [u8; 4], o: f32, compose: ComposeMode) -> [f32; 4] {
    let [band, full, text] = [band, full, text].map(|px| blend_space(px, compose));
    let far = (0..4)
        .max_by(|&a, &b| {
            (text[a] - band[a])
                .abs()
                .total_cmp(&(text[b] - band[b]).abs())
        })
        .expect("成分 4 つ");
    let cover = ((full[far] - band[far]) / (text[far] - band[far])).clamp(0.0, 1.0);
    let mixed = std::array::from_fn(|c| {
        let glyph = full[c] - (1.0 - cover) * band[c];
        o * glyph + (1.0 - o * cover) * o * band[c]
    });
    to_levels(mixed, compose)
}

/// 落ち着いた字の後に、選択肢 `choice` がまとめて現れる台本と、選択肢の現れる時刻。
fn settled_then_choice(choice: &str) -> (Script, u32) {
    let mut s = Script::default();
    s.text("選ぶ");
    s.at += FADE_MS + GLYPH_MS;
    let at = s.at;
    s.choice(choice);
    (s, at)
}

/// 薄れている途中の選択肢にホバーを当てた間、帯は字と同じ不透明度で描かれ、字は同じ不透明度で帯の上に
/// 重なる。選択肢の外は `none`＋同じホバーの面とバイトで一致する。薄れ切る直前のフレームの帯の上の字は、
/// 薄れ切った面から組んだ式と 1 階調以内で、薄れ切った後は面の全体が一致する。
///
/// 字の層の面を 3 つ並べる: フェード＋ホバー・`none`＋ホバー・`none`＋ホバーで字のインクの無い選択肢（帯だけ）。
#[test]
#[ignore = "real GPU"]
fn a_choice_under_hover_fades_with_its_band_and_follows_the_overlay_formula() {
    if !installed("HoveredChoice", &[GOTHIC]) {
        return;
    }
    let mut red = Vec::new();
    for axes in axes() {
        let name = axes.name();
        let (script, a) = settled_then_choice("はい");
        let (blank, _) = settled_then_choice("　　");
        let before_settle = a + FADE_MS - 1;
        let mut times = script.frames();
        times.push(before_settle);
        times.sort_unstable();
        let mut bench = Bench::with_script(
            &axes,
            GOTHIC,
            &Script::default(),
            &[Some(FADE), Some("none"), Some("none")],
        );
        for (scene, script) in bench.scenes.iter_mut().zip([&script, &script, &blank]) {
            for cue in &script.cues {
                scene.rt.apply_cue(cue);
            }
            let place = scene.place.clone();
            scene.rt.inject_choice_hover_at(&place, Some(0));
        }
        let frames: BTreeMap<u32, [Vec<u8>; 3]> = times
            .into_iter()
            .map(|t| {
                bench.advance(t);
                (t, <[_; 3]>::try_from(bench.read_all()).expect("場面 3 つ"))
            })
            .collect();
        let [rest, full, bare] = &frames[&a];
        let (rest, full, bare) = (px(rest), px(full), px(bare));
        let band: Vec<bool> = bare.iter().zip(rest).map(|(b, r)| b != r).collect();
        let ink: Vec<bool> = full.iter().zip(bare).map(|(f, b)| f != b).collect();
        // 帯の色からいちばん遠い、字が全部を覆う画素の色。
        let solid = (0..full.len()).filter(|&p| ink[p] && bare[p][3] == 255);
        let text = solid
            .max_by_key(|&p| {
                (0..3)
                    .map(|c| full[p][c].abs_diff(bare[p][c]) as u32)
                    .sum::<u32>()
            })
            .map(|p| full[p]);
        let Some(text) = text else {
            red.push(format!("{name}: 不透明な帯の上に字のインクが無い"));
            continue;
        };
        if (0..rest.len()).any(|p| (band[p] || ink[p]) && rest[p] != [0; 4]) {
            red.push(format!(
                "{name}: 不透明度 0 で帯が見えるか、落ち着いた字が選択肢と重なる"
            ));
            continue;
        }
        let mut edge_max = 0.0f32;
        'frames: for (&t, [fade, none, _]) in &frames {
            let (fade, none) = (px(fade), px(none));
            let Some(o) = opacity(t, a) else {
                if t >= a + FADE_MS && fade != none {
                    red.push(format!(
                        "{name} t={t}ms: 薄れ切った後に違う画素 {}",
                        fade.iter().zip(none).filter(|(f, n)| f != n).count()
                    ));
                }
                continue;
            };
            if none != full {
                red.push(format!(
                    "{name} t={t}ms: 薄れている間に none の面が変わった"
                ));
                break;
            }
            for p in 0..fade.len() {
                let f = fade[p];
                if !band[p] && !ink[p] {
                    if f != none[p] {
                        red.push(format!(
                            "{name} t={t}ms 画素 {p}: 選択肢の外で {f:?}・none＋ホバー {:?}",
                            none[p]
                        ));
                        break 'frames;
                    }
                    continue;
                }
                let want = overlay(bare[p], full[p], text, o, axes.compose);
                // 字が帯と分け合う画素は、8 ビットへ丸めて読んだ帯と答えから式を組むので、`U8` の字の絵の
                // 8 ビットの丸めと合わせて、不透明度 × 半階調だけ式が動きうる。
                let slack = if band[p] && ink[p] { o / 2.0 } else { 0.0 };
                if let Some((got, want)) = beyond(f, |c| want[c], 1.0 + slack) {
                    red.push(format!(
                        "{name} t={t}ms 画素 {p}: 不透明度 {o} で {got}・重ねの式 {want}（帯 {:?}・答え {:?}）",
                        bare[p], full[p]
                    ));
                    break 'frames;
                }
            }
        }
        // 直後の面（今の道で描いた帯の上の字）は丸めた後の正しい値なので、直前の面との差から不透明度の残りの
        // 分を式で除いた違いが、字の絵を帯へ重ねたことによる縁の違い。
        let (Some([edge, _, _]), Some((_, [after, _, _]))) = (
            frames.get(&before_settle),
            frames.range(a + FADE_MS..).next(),
        ) else {
            red.push(format!("{name}: 薄れ切る前後のフレームが無い"));
            continue;
        };
        let o = opacity(before_settle, a).expect("直前は薄れている途中");
        for (p, (e, f)) in px(edge).iter().zip(px(after)).enumerate() {
            if !ink[p] || bare[p][3] != 255 {
                continue;
            }
            let want = overlay(bare[p], *f, text, o, axes.compose);
            for c in 0..4 {
                edge_max = edge_max.max((e[c] as f32 - want[c]).abs());
            }
        }
        eprintln!("{name}: 薄れ切る直前の帯の上の字の縁の違い {edge_max:.3} 階調");
        if edge_max > 1.0 + 1e-3 {
            red.push(format!(
                "{name}: 薄れ切る直前と直後で帯の上の字の縁が {edge_max:.3} 階調違う"
            ));
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

/// 書記素をまたぐ合字を持つ書体と、その合字の綴り。
const LIGATURES: [(&str, &str); 2] = [("Gabriola", "fi"), ("Calibri", "ffi")];

/// 合字の後ろの字が現れた後も、合字の全部の画素が「`none` の面 × 先頭の字の不透明度」と 1 階調以内。
#[test]
#[ignore = "real GPU"]
fn a_ligature_across_graphemes_fades_with_its_leading_glyph() {
    let mut red = Vec::new();
    for (font, text) in LIGATURES {
        if !installed(text, &[font]) {
            continue;
        }
        for axes in axes() {
            let name = format!("{font}/{text}/{}", axes.name());
            let mut script = Script::default();
            script.text(text);
            let last = script.at - GLYPH_MS;
            let mut bench = Bench::with_script(&axes, font, &script, &[Some(FADE), Some("none")]);
            let (mut checked, reds) = (0, red.len());
            'frames: for t in script.frames() {
                bench.advance(t);
                let Some(o) = opacity(t, 0).filter(|_| t >= last) else {
                    continue;
                };
                let [fade, none] = <[_; 2]>::try_from(bench.read_all()).expect("場面 2 つ");
                if !px(&none).iter().any(|n| *n != [0; 4]) {
                    red.push(format!("{name} t={t}ms: 合字のインクが無い"));
                    break;
                }
                for (p, (f, n)) in px(&fade).iter().zip(px(&none)).enumerate() {
                    if let Some((got, want)) = beyond(*f, |c| o * n[c] as f32, 1.0) {
                        red.push(format!(
                            "{name} t={t}ms 画素 {p}: 先頭の字の不透明度 {o} で {got}・none × 不透明度 {want}"
                        ));
                        break 'frames;
                    }
                }
                checked += 1;
            }
            if checked == 0 && red.len() == reds {
                red.push(format!(
                    "{name}: 後ろの字が現れた後の薄れている途中のフレームが無い"
                ));
            }
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}
