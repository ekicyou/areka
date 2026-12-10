//! 字の現れ方の実 GPU の画素の檻: ホバーの帯の上の薄れている字と、書記素をまたぐ合字の受け入れた限界。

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

/// 重ねの式「下の絵 + 不透明度 × (答え − 下の絵)」を読み戻しの 8 ビットの値で返す。
///
/// `F16` は線形の光で重ね、読み戻しでガンマをかけて 8 ビットへ直す（wintf の `to_bgra8`）ので、
/// 式も線形へ戻して組み、同じ直し方で 8 ビットの値へ戻す。
fn overlay(rest: [u8; 4], full: [u8; 4], o: f32, compose: ComposeMode) -> [f32; 4] {
    let lerp = |r: f32, f: f32| r + o * (f - r);
    match compose {
        ComposeMode::U8 => std::array::from_fn(|c| lerp(rest[c] as f32, full[c] as f32)),
        ComposeMode::F16 => {
            let linear = |px: [u8; 4]| -> [f32; 4] {
                let a = px[3] as f32 / 255.0;
                std::array::from_fn(|c| match c {
                    3 => a,
                    _ if a <= 0.0 => 0.0,
                    _ => srgb_to_linear((px[c] as f32 / 255.0 / a).clamp(0.0, 1.0)) * a,
                })
            };
            let (r, f) = (linear(rest), linear(full));
            let mixed: [f32; 4] = std::array::from_fn(|c| lerp(r[c], f[c]));
            let a = mixed[3];
            std::array::from_fn(|c| match c {
                3 => a * 255.0,
                _ if a <= 0.0 => 0.0,
                _ => linear_to_srgb((mixed[c] / a).clamp(0.0, 1.0)) * a * 255.0,
            })
        }
    }
}

/// 落ち着いた字の後に、ホバーを当てた選択肢がまとめて現れる台本と、選択肢の現れる時刻。
fn hovered_choice() -> (Script, u32) {
    let mut s = Script::default();
    s.text("選ぶ");
    s.at += FADE_MS + GLYPH_MS;
    let at = s.at;
    s.choice("はい");
    (s, at)
}

/// 薄れている途中の選択肢にホバーを当てた間、帯（字のインクの無い所）は `none`＋同じホバーの面と
/// バイトで一致して薄れず、帯の上の字は重ねの式に従ってホバーの文字の色で描かれる。薄れ切る直前の
/// フレームの帯の上の字は、薄れ切った面からの重ねの式と 1 階調以内で、薄れ切った後は面の全体が一致する。
///
/// 字の層の面を 3 つ並べる: フェード＋ホバー・`none`＋ホバー・`none`（ホバー無し、帯の在処を見る）。
#[test]
#[ignore = "real GPU"]
fn a_fading_choice_under_hover_keeps_the_band_and_follows_the_overlay_formula() {
    if !installed("HoveredChoice", &[GOTHIC]) {
        return;
    }
    let mut red = Vec::new();
    for axes in axes() {
        let name = axes.name();
        let (script, a) = hovered_choice();
        let before_settle = a + FADE_MS - 1;
        let mut times = script.frames();
        times.push(before_settle);
        times.sort_unstable();
        let mut bench = Bench::with_script(
            &axes,
            GOTHIC,
            &script,
            &[Some(FADE), Some("none"), Some("none")],
        );
        for scene in &mut bench.scenes[..2] {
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
        let [rest, full, plain] = &frames[&a];
        let (rest, full, plain) = (px(rest), px(full), px(plain));
        let ink: Vec<bool> = rest.iter().zip(full).map(|(r, f)| r != f).collect();
        // ホバーの面だけに在って不透明な画素（帯。字の層の面は帯の外が透明）。
        let band: Vec<bool> = full
            .iter()
            .zip(plain)
            .map(|(f, p)| f[3] == 255 && *p == [0; 4])
            .collect();
        if !band.contains(&true) || !ink.contains(&true) {
            red.push(format!(
                "{name}: 帯 {}・帯の上の字のインク {} の画素が無い",
                band.iter().filter(|b| **b).count(),
                ink.iter().filter(|i| **i).count()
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
                if band[p] && f[3] != 255 {
                    red.push(format!(
                        "{name} t={t}ms 画素 {p}: 不透明度 {o} で帯が薄れた {f:?}"
                    ));
                    break 'frames;
                }
                if !ink[p] {
                    if f != none[p] {
                        red.push(format!(
                            "{name} t={t}ms 画素 {p}: 字のインクの外で {f:?}・none＋ホバー {:?}",
                            none[p]
                        ));
                        break 'frames;
                    }
                    continue;
                }
                let want = overlay(rest[p], full[p], o, axes.compose);
                // 帯と分け合う画素は、8 ビットへ丸めて読んだ帯と答えから式を組むので、`U8` の字の絵の
                // 8 ビットの丸めと合わせて、不透明度 × 半階調だけ式が動きうる。
                let slack = if rest[p] == [0; 4] { 0.0 } else { o / 2.0 };
                if let Some((got, want)) = beyond(f, |c| want[c], 1.0 + slack) {
                    red.push(format!(
                        "{name} t={t}ms 画素 {p}: 不透明度 {o} で {got}・重ねの式 {want}（帯 {:?}・答え {:?}）",
                        rest[p], full[p]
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
            if !ink[p] || rest[p][3] != 255 {
                continue;
            }
            let want = overlay(rest[p], *f, o, axes.compose);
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
