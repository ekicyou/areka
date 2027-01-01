//! 跳ねの実 GPU の画素の檻: 跳ねの高さ・字に付くもの（線・絵文字・選択肢・アンカー・印）と、ホバーの帯。

#[path = "support/mod.rs"]
mod support;

#[path = "reveal_fade_pixels/mod.rs"]
mod pixels;

#[path = "reveal_motion_pixels/mod.rs"]
mod motion;

use dola::cue::CueCommand;
use wintf::ecs::color::ComposeMode;

use motion::{
    FONT_PX, HIDDEN, HOP, NONE, Px, Stage, bench, differing, max_step, region_width, text_regions,
};
use pixels::{Axes, Bench, Place, Script, axes};

const FONT: &str = "MS Gothic";
const EMOJI_FONT: &str = "Segoe UI Emoji";
/// 跳ねの長さ（`HOP` の値）の半分。
const HALF_MS: u32 = 150;

struct Target {
    name: &'static str,
    fonts: &'static [&'static str],
    write: fn(&mut Script),
}

fn target_list() -> Vec<Target> {
    let all = [
        Target {
            name: "字",
            fonts: &[FONT],
            write: |s| s.text("あ"),
        },
        Target {
            name: "ZWJ の絵文字",
            fonts: &[FONT, EMOJI_FONT],
            write: |s| s.text("👨\u{200D}👩\u{200D}👧"),
        },
        Target {
            name: "下線と打ち消し線",
            fonts: &[FONT],
            write: |s| {
                s.tag(&["underline", "1"]);
                s.tag(&["strike", "1"]);
                s.text("あ");
                s.tag(&["default"]);
            },
        },
        Target {
            name: "色と太字",
            fonts: &[FONT],
            write: |s| {
                s.tag(&["color", "200", "40", "40"]);
                s.tag(&["bold", "1"]);
                s.text("あ");
                s.tag(&["default"]);
            },
        },
        Target {
            name: "選択肢",
            fonts: &[FONT],
            write: |s| s.choice("は"),
        },
        Target {
            name: "アンカー",
            fonts: &[FONT],
            write: |s| {
                s.push(CueCommand::AnchorBegin {
                    id: "a".to_owned(),
                    references: Vec::new(),
                });
                s.text("あ");
                s.push(CueCommand::AnchorEnd);
            },
        },
        Target {
            name: "印",
            fonts: &[FONT],
            write: |s| s.marker(),
        },
    ];
    all.into_iter()
        .filter(|t| {
            let absent: Vec<_> = t
                .fonts
                .iter()
                .filter(|f| !support::fixture::font_is_installed(f))
                .collect();
            if !absent.is_empty() {
                eprintln!("{}: 書体 {absent:?} がこの機械に無いので比べない", t.name);
            }
            absent.is_empty()
        })
        .collect()
}

/// 描き方の組に、拡大率の半端な組を足したもの。
fn scaled_axes() -> Vec<Axes> {
    let mut out = axes();
    for vertical in [false, true] {
        for scale in [1.5, 2.0] {
            out.push(Axes {
                vertical,
                scale,
                compose: ComposeMode::U8,
                place: Place::Balloon,
                word_wrap: false,
            });
        }
    }
    out
}

/// 1 行目に落ち着いた字、2 行目に空きを置いて、動かす字 `write` が 1 つだけ独りで現れる台本と、現れる時刻。
/// `after` があれば、動かす字の次に落ち着いた字として足す。
///
/// 縦書きでは 2 列目の 3 つ目なので、跳ねた字は同じ列の空きへ入る。
fn lone(write: fn(&mut Script), after: Option<fn(&mut Script)>) -> (Stage, u32) {
    let mut stage = Stage::default();
    stage.add(false, 1.0, |s| s.text("あ"));
    stage.newline();
    stage.add(false, 1.0, |s| s.text("　　"));
    let at = stage.at;
    stage.add(true, 1.0, write);
    if let Some(after) = after {
        stage.add(false, 1.0, after);
    }
    (stage, at)
}

/// 跳ねの真ん中で字の絵が上へずれる整数の物理ピクセル。
fn raised(k: f32) -> usize {
    (0.15 * FONT_PX * k).round() as usize
}

/// `home`（字が定位置に居る面）から `absent`（字の無い面）との違いを字のインクとし、それを `d` 上へ
/// 運んだ面と `seen` を比べる。インクが独りでない・領域の外へ出る見本は誤りとして返す。
fn shifted_by(
    home: &[Px],
    absent: &[Px],
    seen: &[Px],
    width: usize,
    d: usize,
) -> Result<(), String> {
    let ink = differing(home, absent);
    if ink.is_empty() {
        return Err("字が描かれていない".to_owned());
    }
    let mut want = absent.to_vec();
    for &p in &ink {
        if p / width < d {
            return Err("跳ねた字が文字の領域の外へ出る".to_owned());
        }
        let q = p - d * width;
        if absent[p] != [0; 4] || absent[q] != [0; 4] {
            return Err("字のインクがほかの字と重なる".to_owned());
        }
        want[q] = home[p];
    }
    let over = differing(seen, &want);
    if over.is_empty() {
        return Ok(());
    }
    let step = over.iter().map(|&p| max_step(seen[p], want[p])).max();
    Err(format!(
        "{d} 物理ピクセル上へずれた絵と違う画素 {}（最大 {step:?} 階調）",
        over.len()
    ))
}

/// `hop` の真ん中で、字の絵が `round(字の大きさの 1 割 5 分 × 拡大率)` 物理ピクセルだけ画面の上へ、ちょうどずれる。
/// 普通の字・ZWJ の絵文字・下線と打ち消し線・色と太字・選択肢・アンカー・印が、横書きでも縦書きでも、
/// 拡大率が何でも、同じ規則で動く。
#[test]
#[ignore = "real GPU"]
fn a_hopping_glyph_is_exactly_the_rounded_height_above_home_at_the_middle() {
    let mut red = Vec::new();
    for target in target_list() {
        for axes in scaled_axes() {
            let (stage, at) = lone(target.write, None);
            let pair = |moving| stage.cues(|_, is_moving| if is_moving { moving } else { NONE });
            let mut rig = bench(&axes, FONT, &[pair(NONE), pair(HIDDEN), pair(HOP)]);
            rig.advance(at + HALF_MS);
            let regions = text_regions(&rig);
            let width = region_width(&rig);
            let em = (FONT_PX * axes.scale).ceil() as usize;
            let in_first_line = |p: usize| match axes.vertical {
                true => p % width + em >= width,
                false => p / width < em,
            };
            let hidden = &regions[1];
            if (0..hidden.len()).any(|p| hidden[p] != [0; 4] && !in_first_line(p)) {
                red.push(format!(
                    "{} {}: 字を隠した面の、字の行にインクが残る",
                    target.name,
                    axes.name()
                ));
            }
            if let Err(why) =
                shifted_by(&regions[0], hidden, &regions[2], width, raised(axes.scale))
            {
                red.push(format!("{} {}: {why}", target.name, axes.name()));
            }
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

/// 帯の画素（ホバーを当てた面で不透明、当てない面で透明）。
fn band_of(hovered: &[Px], plain: &[Px]) -> Vec<bool> {
    hovered
        .iter()
        .zip(plain)
        .map(|(h, p)| h[3] == 255 && *p == [0; 4])
        .collect()
}

/// 面ごとにホバーを当てる（選択肢の 0 番）。
fn hover_first(bench: &mut Bench, count: usize) {
    for scene in &mut bench.scenes[..count] {
        let place = scene.place.clone();
        scene.rt.inject_choice_hover_at(&place, Some(0));
    }
}

/// ホバーの帯は、跳ねる選択肢の字と一緒に動かず、字の外の画素は帯だけの面とバイトで一致する。
/// 帯の上の落ち着いた字も、隣の字が跳ねても動かない（帯と字は、跳ねた字のインクとその行き先の外でバイトで一致）。
#[test]
#[ignore = "real GPU"]
fn the_hover_band_and_the_settled_glyphs_on_it_stay_home_while_glyphs_hop() {
    if !support::fixture::font_is_installed(FONT) {
        eprintln!("{FONT} がこの機械に無いので比べない");
        return;
    }
    let mut red = Vec::new();
    for axes in axes() {
        let name = axes.name();
        let d = raised(axes.scale);

        let (stage, at) = lone(|s| s.choice("は"), None);
        // 矩形は字と一緒に薄れるので、帯だけの面は字を隠しては作れない。インクの無い同じ幅の字で作る。
        let (blank, _) = lone(|s| s.choice("　"), None);
        let cues = |stage: &Stage, moving| {
            stage.cues(|_, is_moving| if is_moving { moving } else { NONE })
        };
        let mut rig = bench(
            &axes,
            FONT,
            &[
                cues(&stage, NONE),
                cues(&blank, NONE),
                cues(&stage, HOP),
                cues(&stage, NONE),
            ],
        );
        hover_first(&mut rig, 3);
        rig.advance(at + HALF_MS);
        let regions = text_regions(&rig);
        let width = region_width(&rig);
        let (home, band_only, seen, plain) = (&regions[0], &regions[1], &regions[2], &regions[3]);
        let band = band_of(band_only, plain);
        let ink = differing(home, band_only);
        if !band.contains(&true) || ink.is_empty() {
            red.push(format!(
                "{name}: 帯 {} 字のインク {} が無い",
                band.iter().filter(|b| **b).count(),
                ink.len()
            ));
            continue;
        }
        let mut reach = vec![false; home.len()];
        let mut exact = 0;
        let mut worst = 0;
        for &p in &ink {
            if p / width < d {
                red.push(format!("{name}: 跳ねた字が文字の領域の外へ出る"));
                break;
            }
            let q = p - d * width;
            reach[q] = true;
            if band_only[p][3] == 255 && band_only[p] == band_only[q] {
                exact += 1;
                worst = worst.max(max_step(seen[q], home[p]));
            }
        }
        // 帯の上で字が跳ねたとき、字の絵の縁は 1 階調までずれてよい（ホバーの帯の上の字の縁の登記と同じ）。
        if exact == 0 {
            red.push(format!("{name}: 帯の上で比べる画素が無い"));
        }
        if worst > 1 {
            red.push(format!("{name}: 帯の上で跳ねた字が定位置の字と 1 階調を超えて違う（最大 {worst} 階調・{exact} 画素）"));
        }
        let lost = (0..home.len())
            .filter(|&p| band[p] && seen[p][3] != 255)
            .count();
        if lost != 0 {
            red.push(format!("{name}: 帯の画素が {lost} 欠けた"));
        }
        let moved = (0..home.len())
            .filter(|&p| !reach[p] && seen[p] != band_only[p])
            .count();
        if moved != 0 {
            red.push(format!(
                "{name}: 跳ねた字の行き先の外で帯だけの面と違う画素 {moved}"
            ));
        }

        let (stage, at) = lone(|s| s.text("あ"), Some(|s| s.choice("はい")));
        let cues = |moving| stage.cues(|_, is_moving| if is_moving { moving } else { NONE });
        let scenes = [cues(NONE), cues(HIDDEN), cues(HOP), cues(NONE)];
        let mut rig = bench(&axes, FONT, &scenes);
        hover_first(&mut rig, 3);
        rig.advance(at + HALF_MS);
        let regions = text_regions(&rig);
        let (home, absent, seen) = (&regions[0], &regions[1], &regions[2]);
        if !band_of(home, &regions[3]).contains(&true) || differing(home, seen).is_empty() {
            red.push(format!("{name}: 帯が無いか、隣の字が動いていない"));
        }
        let mut allowed = vec![false; home.len()];
        for p in differing(home, absent) {
            allowed[p] = true;
            if p / width >= d {
                allowed[p - d * width] = true;
            }
        }
        let stray = (0..home.len())
            .filter(|&p| !allowed[p] && seen[p] != home[p])
            .count();
        if stray != 0 {
            red.push(format!(
                "{name}: 隣の字が跳ねる間に、帯と帯の上の字の画素が {stray} 動いた"
            ));
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}
