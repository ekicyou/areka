//! 途中の替わりの実 GPU の画素の檻: 台詞の途中で動きが付いた回・最後の動きが終わった回・動いている途中の行の押し出し。

#[path = "support/mod.rs"]
mod support;

#[path = "reveal_fade_pixels/mod.rs"]
mod pixels;

#[path = "reveal_motion_pixels/mod.rs"]
mod motion;

#[path = "scroll_fade_pixels/mod.rs"]
mod scroll;

use areka_emo_text::actor::Margin;
use areka_sakura::contract::{CueCommand, TalkCue};

use motion::{FADED_SWING, HIDDEN, HOP, NONE, Px, Reveal, Sheet, Stage, bench, bench_with, sheets};
use pixels::axes;
use scroll::{beyond_one_level, opacity, under};

const FONT: &str = "MS Gothic";
const CLEAR: Px = [0; 4];

fn assert_fonts() {
    for font in [FONT, "Segoe UI Emoji"] {
        assert!(
            support::fixture::font_is_installed(font),
            "見本の書体 {font} がこの機械に無い"
        );
    }
}

/// 文字の領域の外に在るインクの画素の数。
fn ink_outside(sheet: &Sheet) -> usize {
    (0..sheet.pixels.len())
        .filter(|&p| !sheet.in_region(p) && sheet.pixels[p] != CLEAR)
        .count()
}

/// 書く所を、行送りの向きに `by` image px 戻す。
fn start_back(s: &mut pixels::Script, vertical: bool, by: u32) {
    let (x, y) = if vertical {
        (by as i32, 0)
    } else {
        (0, -(by as i32))
    };
    s.push(CueCommand::Cursor {
        x: x.to_string(),
        y: y.to_string(),
    });
}

/// 動きの付いた字の現れる時刻（フレームの刻みに揃えない）と、その直前のフレーム。
const MOVES_MS: u32 = 210;
const FLAT_MS: u32 = 200;

/// 落ち着いた字だけの 1 行目（始まりの縁をまたぐ）と、落ち着いた字の後に動く字が 2 つ続く 2 行目。
fn joined(vertical: bool) -> Stage {
    let mut stage = Stage::default();
    stage.add(false, 0.0, |s| {
        start_back(s, vertical, 12);
        s.text("国😀");
        s.tag(&["underline", "1"]);
        s.text("下");
        s.tag(&["default"]);
        s.choice("選");
        s.marker();
    });
    stage.newline();
    stage.add(false, 0.0, |s| {
        s.tag(&["color", "200", "40", "40"]);
        s.text("色😀");
    });
    stage.at = MOVES_MS;
    // 絵文字で行の丈が変わって前の字がずれないように、落ち着いた字にも在る絵文字を足す。
    stage.add(true, 0.0, |s| s.text("国😀"));
    stage
}

/// 先渡しの無い台詞の途中で動きが付いた回は、余白の無い面を作り直す回でもすでに落ち着いた字の画素が前の回と
/// バイトで同じで、描かれない回が無い。最後の動きが終わった後の面は、動きの無い台詞の面とバイトで同じ。
#[test]
#[ignore = "real GPU"]
fn settled_glyphs_keep_every_pixel_when_a_motion_joins_and_when_the_last_one_ends() {
    assert_fonts();
    let mut red = Vec::new();
    for axes in axes() {
        let name = axes.name();
        let stage = joined(axes.vertical);
        let moved = |glyph: usize| {
            if glyph.is_multiple_of(2) {
                HOP
            } else {
                FADED_SWING
            }
        };
        let show = |settled: Reveal, moving: &dyn Fn(usize) -> Reveal| {
            stage.cues(|glyph, is_moving| if is_moving { moving(glyph) } else { settled })
        };
        let cues = [
            show(NONE, &moved),
            show(NONE, &|_| NONE),
            show(HIDDEN, &moved),
        ];
        let (now, later): (Vec<Vec<TalkCue>>, Vec<Vec<TalkCue>>) = cues
            .into_iter()
            .map(|cues| {
                let arrived = |c: &TalkCue| motion::millis(c.fire_time) < MOVES_MS;
                cues.into_iter().partition(arrived)
            })
            .unzip();
        let mut rig = bench(&axes, FONT, &now);
        rig.advance(FLAT_MS);
        let before = sheets(&rig).swap_remove(0);
        let (w, h) = before.size;
        let first_edge = |p: &usize| match axes.vertical {
            true => p % w == w - 1,
            false => p / w == 0,
        };
        let cut = (0..w * h).filter(first_edge);
        if before.margin != Margin::default()
            || cut.filter(|&p| before.pixels[p] != CLEAR).count() == 0
        {
            red.push(format!("{name}: 前提の縁をまたぐ余白の無い面でない"));
            continue;
        }
        for (scene, cues) in rig.scenes.iter_mut().zip(&later) {
            for c in cues {
                scene.rt.apply_cue(c);
            }
        }
        for (t, moving) in [
            (225, true),
            (350, true),
            (475, true),
            (525, false),
            (550, false),
        ] {
            rig.advance(t);
            let [seen, still, only] = <[Sheet; 3]>::try_from(sheets(&rig)).ok().expect("面 3 つ");
            if seen.margin == Margin::default() || still.margin != Margin::default() {
                red.push(format!(
                    "{name} {t}ms: 前提の余白 {:?} {:?}",
                    seen.margin, still.margin
                ));
                break;
            }
            let (region, moved) = (seen.region(), only.region());
            let home = still.region();
            if moving {
                let changed = motion::differing(&region, &before.pixels);
                let changed = changed.iter().filter(|&&p| moved[p] == CLEAR).count();
                if changed != 0 {
                    red.push(format!(
                        "{name} {t}ms: 落ち着いた字の、前と違う画素 {changed}"
                    ));
                }
                if region == home {
                    red.push(format!("{name} {t}ms: 前提の字が動いていない"));
                }
            } else {
                let off = motion::differing(&region, &home).len();
                let outside = ink_outside(&seen);
                if off != 0 || outside != 0 {
                    red.push(format!(
                        "{name} {t}ms: 動きの無い台詞と違う画素 {off}・領域の外に残る画素 {outside}"
                    ));
                }
            }
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

/// 動いている途中の先頭の行を押し出す字の現れる時刻（フレームの刻みに揃えない）と、その直前のフレーム。
const PUSH_MS: u32 = 130;
const LAST_DRAWN_MS: u32 = 125;
/// 押し出しの薄れの長さ（押し出された行の動きが終わるはずの時刻を越える）。
const SCROLL_OUT_MS: u32 = 400;
/// 現れ方のキーの値の行に続けて、押し出しの薄れのキーの行を書く。
const SCROLL_OUT: &str = "none\ntext_scroll_out,fade,400";

/// 跳ねる字・薄れながら揺れる色つきの字・落ち着いた字の 1 行目を、空の行を挟んだ落ち着いた字が 1 度に押し出す台本。
fn pushing(vertical: bool) -> Stage {
    let mut stage = Stage::default();
    stage.add(true, 0.0, |s| {
        start_back(s, vertical, 6);
        s.tag(&["underline", "1"]);
        s.text("国😀");
        s.tag(&["default"]);
    });
    stage.add(false, 0.0, |s| s.text("国"));
    stage.at = PUSH_MS;
    for _ in 0..scroll::GAP_LINES {
        stage.newline();
    }
    // 薄れる行と重なると、重ねの式が合成の色空間ごとに変わるので、離れた所へ書く。
    stage.add(false, 0.0, |s| s.text("　　　　あ"));
    stage
}

/// 動いている途中に押し出された行は、最後に描いた姿と濃さのまま、文字の領域の外の分も含めて薄れる。字を即座に
/// 落ち着かせる口が薄れの間に呼ばれても、行の動きが終わる時刻を過ぎても変わらない。薄れが無効なら押し出しの回に消える。
#[test]
#[ignore = "real GPU"]
fn a_line_pushed_while_moving_fades_whole_in_its_last_pose() {
    assert_fonts();
    let mut red = Vec::new();
    for axes in axes() {
        let stage = pushing(axes.vertical);
        let moving = stage.cues(|glyph, is_moving| match (is_moving, glyph) {
            (true, 0) => HOP,
            (true, _) => FADED_SWING,
            _ => NONE,
        });
        let still = stage.cues(|_, _| NONE);
        let scenes: [(Option<&str>, &[TalkCue]); 3] =
            [(Some(SCROLL_OUT), &moving), (None, &moving), (None, &still)];
        let mut rig = bench_with(&axes, FONT, &scenes);
        rig.advance(LAST_DRAWN_MS - pixels::FRAME_MS);
        let earlier = sheets(&rig).swap_remove(0);
        rig.advance(LAST_DRAWN_MS);
        let last = sheets(&rig).swap_remove(0);
        if ink_outside(&last) == 0 || last.pixels == earlier.pixels {
            red.push(format!(
                "{}: 前提の、動いている字が領域の外に無い",
                axes.name()
            ));
        }
        for t in [150, 200, 250, 400, 550] {
            let what = format!("{} {t}ms", axes.name());
            rig.advance(t);
            let [fading, gone, flat] = <[Sheet; 3]>::try_from(sheets(&rig)).ok().expect("面 3 つ");
            let left = motion::differing(&gone.region(), &flat.region()).len() + ink_outside(&gone);
            if left != 0 {
                red.push(format!("{what}: 薄れが無効なのに残る画素 {left}"));
            }
            if (fading.size, fading.margin) != (last.size, last.margin) || gone.size != last.size {
                red.push(format!(
                    "{what}: 面が {:?} {:?} から {:?} {:?} に替わった",
                    last.size, last.margin, fading.size, fading.margin
                ));
                break;
            }
            let [seen, front, back] = [&fading, &gone, &last].map(|s| s.pixels.as_flattened());
            // 行の色に不透明度を掛けて 8 ビットに丸める所が描く側と答えで違うので、1 階調まで許す。
            let off = match opacity(t, PUSH_MS, SCROLL_OUT_MS) {
                Some(alpha) => beyond_one_level(seen, &under(front, back, alpha)),
                None => scroll::differing(seen, front),
            };
            if off != 0 {
                red.push(format!("{what}: 最後の姿の薄れた答えから外れた成分 {off}"));
            }
            if t == 200 {
                for scene in &mut rig.scenes {
                    scene.rt.finish_fades();
                }
            }
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}
