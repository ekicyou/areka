//! 押し出しの薄れの実 GPU の画素の檻: 薄れている途中の行の重なりと、押し出された行の凍った中身（現れる途中の字・ホバーの帯）。

#[path = "support/mod.rs"]
mod support;

#[path = "scroll_fade_pixels/mod.rs"]
mod pixels;

use areka_sakura::contract::CueCommand;
use pixels::{
    Bench, Case, FADE, FADE_MS, GAP_LINES, PUSH_MS, Sample, Script, beyond_one_level, cases,
    first_frame_at_or_after, frames_until, opacity, under,
};

/// 重なりの台本の先頭の行の現れる時刻（フレームの刻みに揃えない）。
const LEAD_MS: u32 = 5;
/// 重なりの台本の行の間隔（薄れの長さと 1 フレームより長く、薄れている行はいつも 1 つ）。
const LINE_MS: u32 = 200;
/// 重なりの台本の行の数（どの組の見える窓の行の数より多い）。
const LINES: u32 = 12;
/// 先頭の行だけが描かれているフレーム（次の行の現れる前）。
const ALONE_MS: u32 = LINE_MS;
/// 重なりの台本の改行の送りの倍率。色つきの字の行は横書きで字の箱の外へはみ出し、1 行ぶんの送りでは
/// 縁が面に覗いて不透明に描かれ続け、隣の行の帯にも掛かるので、押し出しで 1 行だけが外れ、押し出しの直前の
/// フレームで行ごとの帯が重ならない送りにする。
const FEED: f32 = 3.0;
/// 隣り合う行の色（重なる所で奥と手前を見分ける）。
const COLORS: [[&str; 3]; 2] = [["220", "30", "30"], ["30", "30", "220"]];

/// 色の違う行を [`LINE_MS`] おきに 1 行ずつ足す台本。見える窓があふれてからは 1 行ずつ押し出し、
/// 押し出された行の直前の位置へ次の行が繰り上がって重なる。
fn stacked(sample: Sample) -> Script {
    let mut s = Script::default();
    for i in 0..LINES {
        s.at = LEAD_MS + LINE_MS * i;
        if i > 0 {
            s.push(CueCommand::NewLine { ratio: FEED });
        }
        let [r, g, b] = COLORS[i as usize % 2];
        s.tag(&["color", r, g, b]);
        s.text(sample.line());
    }
    s
}

/// `t` のフレームより前で最後に行の現れた時刻（押し出しの時刻）。
fn line_start_before(t: u32) -> u32 {
    LEAD_MS + (t - LEAD_MS) / LINE_MS * LINE_MS
}

/// premultiplied BGRA の各成分に不透明度を掛けた画素。
fn scaled(bytes: &[u8], opacity: f32) -> Vec<u8> {
    bytes
        .iter()
        .map(|&v| (f32::from(v) * opacity).round() as u8)
        .collect()
}

/// 薄れている行 `back` の画素の外と内での、`fade` の面の外れ。
#[derive(Default)]
struct Split {
    /// 薄れている行の範囲の外で `none` の面と違う画素。
    outside: usize,
    /// 薄れている行の範囲の中で重ねの式から 1 階調を超えて外れた成分。
    inside: usize,
    /// `none` の面にも薄れている行にもインクの無い所で透明でない画素。
    stray: usize,
}

fn split(fade: &[u8], none: &[u8], back: &[u8], opacity: f32) -> Split {
    let answer = under(none, back, opacity);
    let px = |b: &[u8]| b.as_chunks::<4>().0.to_vec();
    let (fade, none, back, answer) = (px(fade), px(none), px(back), px(&answer));
    let mut out = Split::default();
    for i in 0..fade.len() {
        if back[i] == [0; 4] {
            out.outside += usize::from(fade[i] != none[i]);
            out.stray += usize::from(none[i] == [0; 4] && fade[i] != [0; 4]);
        } else {
            out.inside += beyond_one_level(&fade[i], &answer[i]);
        }
    }
    out
}

/// 先頭の行の像を探す、送りの向きのずれの範囲（物理ピクセル）。
const SLIDE_PX: i32 = 48;

/// 押し出しの直前のフレーム `before` から先頭の行（押し出された行）の画素だけを取り出す。
///
/// 横書きでは最下行の字のインクが境界を越えると見える窓が行の途中まで寄るので、先頭の行は最初の位置
/// （`alone`）から送りの向きにずれていることがある。ずれは `alone` のインクが `before` とそのまま一致する
/// 量で決め、その行の帯（送りの向きのインクの幅）の中の `before` の画素を返す。一致するずれが 1 つで
/// ない・帯の中に別の行のインクがあるときは取り出しが曖昧なので `Err`。
fn isolate_first_line(
    alone: &[u8],
    before: &[u8],
    (w, h): (u32, u32),
    vertical: bool,
) -> Result<Vec<u8>, String> {
    let (w, h) = (w as i32, h as i32);
    let px = |b: &[u8], x: i32, y: i32| -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        [b[i], b[i + 1], b[i + 2], b[i + 3]]
    };
    let ink: Vec<(i32, i32)> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| px(alone, x, y) != [0; 4])
        .collect();
    let shift = |(x, y): (i32, i32), d: i32| if vertical { (x + d, y) } else { (x, y + d) };
    let inside = |(x, y): (i32, i32)| x >= 0 && x < w && y >= 0 && y < h;
    let matches: Vec<i32> = (-SLIDE_PX..=SLIDE_PX)
        .filter(|&d| {
            let mut seen = false;
            for &p in &ink {
                let q = shift(p, d);
                if !inside(q) {
                    continue;
                }
                if px(before, q.0, q.1) != px(alone, p.0, p.1) {
                    return false;
                }
                seen = true;
            }
            seen
        })
        .collect();
    let [d] = matches[..] else {
        return Err(format!(
            "先頭の行の像に一致するずれが 1 つでない: {matches:?}"
        ));
    };
    let block = |(x, y): (i32, i32)| if vertical { x } else { y };
    let shifted: std::collections::HashSet<(i32, i32)> = ink
        .iter()
        .map(|&p| shift(p, d))
        .filter(|&q| inside(q))
        .collect();
    let lo = shifted
        .iter()
        .map(|&q| block(q))
        .min()
        .expect("像が面に在る");
    let hi = shifted
        .iter()
        .map(|&q| block(q))
        .max()
        .expect("像が面に在る");
    let mut out = vec![0u8; before.len()];
    let mut intruders = 0;
    for y in 0..h {
        for x in 0..w {
            if !(lo..=hi).contains(&block((x, y))) {
                continue;
            }
            let v = px(before, x, y);
            if v != [0; 4] && !shifted.contains(&(x, y)) {
                intruders += 1;
            }
            let i = ((y * w + x) * 4) as usize;
            out[i..i + 4].copy_from_slice(&v);
        }
    }
    if intruders != 0 {
        return Err(format!(
            "ずれ {d}px の先頭の行の帯に別の行のインクの画素 {intruders}"
        ));
    }
    Ok(out)
}

/// 文字の領域（`validrect`）× 拡大率の物理の大きさ。
fn text_area(case: &Case) -> (u32, u32) {
    let k = case.axes.scale;
    ((224.0 * k).ceil() as u32, (184.0 * k).ceil() as u32)
}

/// 薄れている途中のフレームの面は、薄れている行の範囲の外で同じ時刻の `none` の面とバイトで一致し、範囲の中は
/// `none` の面の奥に押し出しの直前の行の画素 × 不透明度を重ねた答えと 1 階調以内で、文字の領域の外を持たない
/// （面は文字の領域の大きさで、どちらにもインクの無い所は透明）。押し出された行の直前の位置には次の行が繰り上がって重なる。
/// 較正: 薄れている行を見える窓の行の手前に描く答えとは 1 階調を超えて違う。
#[test]
#[ignore = "real GPU"]
fn a_fading_line_stays_behind_the_window_and_leaves_the_rest_byte_equal() {
    let mut red = Vec::new();
    let limit = LEAD_MS + LINE_MS * LINES + FADE_MS;
    'cases: for case in cases() {
        let name = case.name();
        let mut bench = Bench::with_script(
            &case.axes,
            case.sample.font(),
            "",
            &stacked(case.sample),
            &[Some(FADE), Some("none")],
        );
        let mut alone: Option<Vec<u8>> = None;
        let mut previous: Option<Vec<u8>> = None;
        let mut pushed_ms = None;
        let mut back: Option<Vec<u8>> = None;
        let (mut mid, mut overlap, mut front_off) = (0, 0, 0);
        for t in frames_until(limit) {
            bench.advance(t);
            let [fade, none] = <[_; 2]>::try_from(bench.read_all()).expect("場面 2 つ");
            if t == ALONE_MS {
                alone = Some(fade.clone());
            }
            let before = previous.replace(fade.clone());
            let pushed = match pushed_ms {
                Some(p) => p,
                None if fade != none => {
                    let p = line_start_before(t);
                    if t != first_frame_at_or_after(p) || t <= ALONE_MS {
                        red.push(format!(
                            "{name}: 押し出しのフレーム {t}ms（行の現れる時刻 {p}ms）"
                        ));
                        continue 'cases;
                    }
                    match isolate_first_line(
                        alone.as_deref().expect("先頭の行だけのフレームを控えた"),
                        &before.expect("押し出しの直前のフレーム"),
                        bench.scenes[0].size(),
                        case.axes.vertical,
                    ) {
                        Ok(isolated) => back = Some(isolated),
                        Err(why) => {
                            red.push(format!("{name} t={t}ms: {why}"));
                            continue 'cases;
                        }
                    }
                    pushed_ms = Some(p);
                    p
                }
                None => continue,
            };
            let Some(alpha) = opacity(t, pushed, FADE_MS) else {
                break;
            };
            let back = back.as_deref().expect("押し出された行を取り出した");
            let s = split(&fade, &none, back, alpha);
            if s.outside != 0 || s.inside != 0 || s.stray != 0 {
                red.push(format!(
                    "{name} t={t}ms: 範囲の外で none と違う画素 {}・範囲の中で式から外れた成分 {}・インクの無い所の画素 {}",
                    s.outside, s.inside, s.stray
                ));
            }
            overlap += back
                .as_chunks::<4>()
                .0
                .iter()
                .zip(none.as_chunks::<4>().0)
                .filter(|(b, n)| **b != [0; 4] && **n != [0; 4])
                .count();
            let front = under(&scaled(back, alpha), &none, 1.0);
            front_off += beyond_one_level(&fade, &front);
            mid += 1;
        }
        if pushed_ms.is_none() {
            red.push(format!("{name}: {limit}ms まで押し出しが起きない"));
            continue;
        }
        if mid < 2 || overlap == 0 || front_off == 0 {
            red.push(format!(
                "{name}: 薄れている途中のフレーム {mid}・繰り上がった行と重なる画素 {overlap}・手前に描く答えとの違い {front_off}"
            ));
        }
        let sizes: Vec<_> = bench.scenes.iter().map(|s| s.size()).collect();
        if sizes.iter().any(|s| *s != text_area(&case)) {
            red.push(format!(
                "{name}: 面の大きさ {sizes:?} が文字の領域 {:?} でない",
                text_area(&case)
            ));
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

/// 現れる途中の字の濃さを持つ字の層の定義の行（`text_reveal` の長さは押し出しの薄れより長い）。
const REVEAL: &str = "text_reveal,fade,300\n";

/// ホバーを当てる選択肢の行と、見本の行（現れる途中で押し出す）の台本。
fn choice_and_line(sample: Sample) -> Script {
    let mut s = Script::default();
    s.choice("c", "はい");
    s.newline();
    s.text(sample.line());
    s
}

/// [`choice_and_line`] の 2 行を [`PUSH_MS`] に 1 回で押し出す台本。
fn pushing(sample: Sample) -> Script {
    let mut s = choice_and_line(sample);
    s.at = PUSH_MS;
    for _ in 0..GAP_LINES {
        s.newline();
    }
    s.text(sample.line());
    s
}

/// 現れるフェードの途中の字を含む行とホバーの帯のある選択肢の行が押し出されると、薄れの間の面は、同じ時刻の
/// `none` の面の奥に押し出しの直前のフレームの面 × 不透明度を重ねた答えと 1 階調以内で一致する。押し出しの後に
/// ホバーを外しても帯は行と一緒に薄れ、字の濃さは進まない。
/// 較正: 押し出さない同じ行の同じ時刻の面（現れるフェードを進めた答え）を重ねた答えとは 1 階調を超えて違う。
#[test]
#[ignore = "real GPU"]
fn a_pushed_line_keeps_its_reveal_and_hover_band_frozen_while_it_fades() {
    let mut red = Vec::new();
    for case in cases() {
        let name = case.name();
        let font = case.sample.font();
        let mut bench = Bench::with_script(
            &case.axes,
            font,
            REVEAL,
            &pushing(case.sample),
            &[Some(FADE), Some("none")],
        );
        let mut kept = Bench::with_script(
            &case.axes,
            font,
            REVEAL,
            &choice_and_line(case.sample),
            &[Some(FADE), Some(FADE)],
        );
        for scene in bench.scenes.iter_mut().chain(&mut kept.scenes[..1]) {
            let place = scene.place.clone();
            scene.rt.inject_choice_hover_at(&place, Some(0));
        }
        let expected_push = first_frame_at_or_after(PUSH_MS);
        let mut before: Option<Vec<u8>> = None;
        let (mut mid, mut advanced_off, mut band) = (0, 0, false);
        for t in frames_until(PUSH_MS + FADE_MS) {
            bench.advance(t);
            kept.advance(t);
            let [fade, none] = <[_; 2]>::try_from(bench.read_all()).expect("場面 2 つ");
            let [kept_hover, kept_plain] = <[_; 2]>::try_from(kept.read_all()).expect("場面 2 つ");
            if t < expected_push {
                if fade != none {
                    red.push(format!("{name} t={t}ms: 押し出しの前に none と違う"));
                }
                band |= kept_hover != kept_plain;
                before = Some(fade);
                continue;
            }
            let Some(alpha) = opacity(t, PUSH_MS, FADE_MS) else {
                break;
            };
            let back = before.as_deref().expect("押し出しの直前のフレームを控えた");
            let off = beyond_one_level(&fade, &under(&none, back, alpha));
            if off != 0 {
                red.push(format!(
                    "{name} t={t}ms: 押し出しの直前の画素 × 不透明度の答えから外れた成分 {off}"
                ));
            }
            advanced_off += beyond_one_level(&fade, &under(&none, &kept_hover, alpha));
            mid += 1;
            if t == expected_push {
                for scene in &mut bench.scenes {
                    let place = scene.place.clone();
                    scene.rt.inject_choice_hover_at(&place, None);
                }
            }
        }
        if mid < 2 || !band || advanced_off == 0 {
            red.push(format!(
                "{name}: 薄れている途中のフレーム {mid}・押し出しの前の帯 {band}・現れるフェードを進めた答えとの違い {advanced_off}"
            ));
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

/// 重なりの台本は行ごとに色の印と字を積み、押し出しの時刻は直前に現れた行の時刻になる。
#[test]
fn the_stacked_script_and_the_push_time_hold_without_the_gpu() {
    let s = stacked(Sample::Mono);
    assert_eq!(s.cues.len(), 3 * LINES as usize - 1);
    assert_eq!(line_start_before(first_frame_at_or_after(1405)), 1405);
    assert_eq!(first_frame_at_or_after(1405), 1425);
    const { assert!(LINE_MS > FADE_MS + pixels::FRAME_MS) };
    assert_eq!(scaled(&[200, 100, 0, 255], 0.5), vec![100, 50, 0, 128]);
    assert_eq!(pushing(Sample::Mono).cues.len(), 3 + GAP_LINES + 1);
}

/// 先頭の行の取り出し: 送りの向きにずれた像を一致で見つけて帯の中だけ返し、帯に別の行があれば曖昧として断る。
#[test]
fn isolating_the_first_line_follows_its_slide_and_refuses_overlap() {
    let (w, h) = (2u32, 6u32);
    let mut alone = vec![0u8; (w * h * 4) as usize];
    alone[0..4].copy_from_slice(&[1, 2, 3, 255]);
    let mut before = vec![0u8; alone.len()];
    let row = |y: u32| (y * w * 4) as usize;
    before[row(2)..row(2) + 4].copy_from_slice(&[1, 2, 3, 255]);
    before[row(5)..row(5) + 4].copy_from_slice(&[9, 9, 9, 255]);
    let got = isolate_first_line(&alone, &before, (w, h), false).expect("ずれ 2 で一致");
    let mut want = vec![0u8; alone.len()];
    want[row(2)..row(2) + 4].copy_from_slice(&[1, 2, 3, 255]);
    assert_eq!(got, want);
    before[row(2) + 4..row(2) + 8].copy_from_slice(&[9, 9, 9, 255]);
    assert!(isolate_first_line(&alone, &before, (w, h), false).is_err());
}
