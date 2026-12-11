//! 押し出しの薄れの実 GPU の画素の檻: wintf の自動の昇格に入る相と、節へ戻るフレームの画素。
//!
//! 長い薄れ（`fade,1000`）の行は毎フレーム不透明度が変わるので、後に描く中身と重ならない間は wintf が自動で
//! 描画面の持ち主へ上げる。上がる前・上がる相・上がっている間・後の中身が重なって節へ戻るフレームのどれでも、面は
//! 「同じ時刻の `none` の面の奥に、押し出しの直前の面 × 不透明度を重ねた答え」に従う。
//! 何も重ならなければ上がったまま薄れ切り、期限のフレームの面は `none` の面そのものになる。

#[path = "support/mod.rs"]
mod support;

#[path = "scroll_fade_pixels/mod.rs"]
mod pixels;

use areka_sakura::contract::CueCommand;
use bevy_ecs::prelude::{Entity, World};
use bevy_ecs::system::SystemState;
use log_capture_kit::CapturedEvent;
use wintf::ecs::{SurfaceImage, SurfaceReadback};

use pixels::{
    Axes, Bench, Case, FRAME_MS, Sample, Script, beyond_one_level, cases, differing,
    first_frame_at_or_after, opacity, under,
};

const LONG_MS: u32 = 1000;
/// 上がったまま薄れ切る台本の薄れの長さ。期限をフレームの刻みにちょうど合わせ、期限の直前のフレームに
/// 1 刻みぶんの不透明度（約 2.5%）を残す（期限が 1 フレーム遅れた面を画素で見分けられる）。
const STAY_MS: u32 = 995;
/// 先頭の 2 行を押し出す字の現れる時刻（前の字が現れてから 1 秒より後・昇格の数え始めを押し出しの後にそろえる）。
const PUSH_MS: u32 = 1005;
/// 文字の領域の行送りの側の寸（image px）。行の送り 26px で、送りの比 0・3.5・5.5 の 3 行が収まり 7.5 は収まらない。
const WINDOW: u32 = 176;
/// インクの無い行（範囲はあるので行として置かれ、送りと昇格の形の見分けには効く）。
const BLANK: &str = "\u{3000}";
/// 見本の行の頭を行の中の向きへずらす量（image px）。wintf は描く範囲ににじみの余白（拡大 1 で 2px）を足して
/// 描画面に収まる節だけを上げるので、文字の領域の頭に接する行は上がらない。
const INSET: &str = "@12";
const LINE_NODE: &str = "emo-text-line";
const ACTIVATED: &str = "[surface_promotion] activated";
const DEMOTED: &str = "[surface_promotion] demoted";

/// 上がっている薄れている行に、後の中身が重なって節へ戻るきっかけ。
#[derive(Clone, Copy, Debug)]
enum Return {
    /// 次の押し出しで、字のある行がその位置へ繰り上がる。
    Scrolled,
    /// 送らずに、空いていたその位置へ字が現れる。
    Appeared,
    /// 何も重ならず、上がったまま薄れ切る。
    Never,
}

impl Return {
    /// 戻るきっかけの字の現れる時刻（戻らない台本は無い）。
    fn at_ms(self) -> Option<u32> {
        match self {
            Return::Scrolled => Some(PUSH_MS + 450),
            Return::Appeared => Some(PUSH_MS + 350),
            Return::Never => None,
        }
    }

    /// 薄れの長さ（ミリ秒）。
    fn fade_ms(self) -> u32 {
        match self {
            Return::Scrolled | Return::Appeared => LONG_MS,
            Return::Never => STAY_MS,
        }
    }

    /// 薄れ切るフレームの時刻。
    fn deadline(self) -> u32 {
        first_frame_at_or_after(PUSH_MS + self.fade_ms())
    }
}

fn feed(s: &mut Script, ratio: f32) {
    s.push(CueCommand::NewLine { ratio });
}

/// 次の字を行の中の向きへ [`INSET`] だけずらす。
fn inset(s: &mut Script, vertical: bool) {
    let (x, y) = if vertical { ("", INSET) } else { (INSET, "") };
    s.push(CueCommand::Cursor {
        x: x.to_owned(),
        y: y.to_owned(),
    });
}

/// 見本の行に重ねる行。同じ位置に違う色で描く（同じ色の字は重ねる順が画素に出ない）。
fn overlay(s: &mut Script, sample: Sample, vertical: bool) {
    inset(s, vertical);
    s.tag(&["color", "200", "40", "40"]);
    s.text(sample.line());
}

/// インクの無い行の下に送りの比 2 で見本の行を [`INSET`] だけずらして置き、[`PUSH_MS`] にインクの無い行で 2 行とも押し出す台本。
/// 押し出した行は先頭に置かれ、見本の行の位置には後の中身が重ならない（昇格の候補になる）。
/// その後は `back` のきっかけで、見本の行の位置へ違う色の同じ行を重ねる（[`Return::Never`] は何も足さない）。
fn script(sample: Sample, vertical: bool, back: Return) -> Script {
    let mut s = Script::default();
    s.text(BLANK);
    feed(&mut s, 2.0);
    inset(&mut s, vertical);
    s.text(sample.line());
    s.at = PUSH_MS;
    feed(&mut s, 8.0);
    s.text(BLANK);
    match (back, back.at_ms()) {
        (Return::Appeared, Some(at)) => {
            s.at = at;
            feed(&mut s, 2.0);
            overlay(&mut s, sample, vertical);
        }
        (Return::Scrolled, Some(at)) => {
            s.at = PUSH_MS + 300;
            feed(&mut s, 3.5);
            s.text(BLANK);
            s.at = PUSH_MS + 330;
            feed(&mut s, 2.0);
            overlay(&mut s, sample, vertical);
            s.at = at;
            feed(&mut s, 2.0);
            s.text(BLANK);
        }
        _ => {}
    }
    s
}

/// 文字の領域を行送りの側で [`WINDOW`] に狭める行（後の行が勝つ）。
fn narrow(axes: &Axes) -> String {
    if axes.vertical {
        format!("validrect.left,-{}\n", 8 + WINDOW)
    } else {
        format!("validrect.bottom,{}\n", 8 + WINDOW)
    }
}

/// 最初の字のフレームと、押し出しの直前のフレームから薄れ切ったフレームまで。
fn frames(back: Return) -> Vec<u32> {
    let from = first_frame_at_or_after(PUSH_MS) - FRAME_MS;
    std::iter::once(0)
        .chain((from..=back.deadline()).step_by(FRAME_MS as usize))
        .collect()
}

/// 1 フレームの、薄れの面と `none` の面と、薄れの面の持ち主の入れ物だけ（上がった子孫を重ねない読み戻し）。
struct Shot {
    t: u32,
    fade: Vec<u8>,
    none: Vec<u8>,
    own: Vec<u8>,
    events: Vec<CapturedEvent>,
}

impl Shot {
    fn has(&self, message: &str) -> bool {
        self.events
            .iter()
            .any(|e| e.message() == message && e.field("entity") == Some(LINE_NODE))
    }
}

fn read_own(world: &mut World, owner: Entity) -> Vec<u8> {
    let mut state = SystemState::<SurfaceReadback>::new(world);
    match state.get(world).expect("SurfaceReadback").read_all(owner) {
        SurfaceImage::Pixels { bytes, .. } => bytes,
        SurfaceImage::Unreadable => panic!("持ち主の入れ物が読めない"),
    }
}

/// `back` の台本を、押し出しの薄れのキーの値ごとの場面で描く台。
fn bench(case: &Case, back: Return, values: &[Option<&str>]) -> Bench {
    Bench::with_script(
        &case.axes,
        case.sample.font(),
        &narrow(&case.axes),
        &script(case.sample, case.axes.vertical, back),
        values,
    )
}

fn record(case: &Case, back: Return) -> Vec<Shot> {
    let fade = format!("fade,{}", back.fade_ms());
    let mut bench = bench(case, back, &[Some(fade.as_str()), Some("none")]);
    frames(back)
        .into_iter()
        .map(|t| {
            let events = bench.advance(t);
            let [fade, none] = <[_; 2]>::try_from(bench.read_all()).expect("場面 2 つ");
            let scene = &bench.scenes[0];
            let owner = scene.rt.surface_at(&scene.place).expect("文字の面").owner();
            let own = read_own(&mut bench.world, owner);
            Shot {
                t,
                fade,
                none,
                own,
                events,
            }
        })
        .collect()
}

/// 重ねの式の答え（薄れている行が奥）。薄れ切ったフレームは `none` の面そのもの。
fn answer(shot: &Shot, frozen: &[u8], fade_ms: u32) -> Vec<u8> {
    match opacity(shot.t, PUSH_MS, fade_ms) {
        Some(alpha) => under(&shot.none, frozen, alpha),
        None => shot.none.clone(),
    }
}

/// 押し出しの直前の面 × 不透明度を `back` の手前に重ねた答え（薄れている行が手前）。
fn in_front(frozen: &[u8], alpha: f32, back: &[u8]) -> Vec<u8> {
    let scaled: Vec<u8> = frozen
        .iter()
        .map(|&c| (f32::from(c) * alpha).round() as u8)
        .collect();
    under(&scaled, back, 1.0)
}

/// 押し出しの直前の面が透明な画素で `none` の面と違う画素の数と、それ以外の画素で答えから 1 階調を超えて外れた成分の数。
fn off_formula(fade: &[u8], none: &[u8], frozen: &[u8], expected: &[u8]) -> (usize, usize) {
    assert!(
        [none.len(), frozen.len(), expected.len()]
            .iter()
            .all(|&n| n == fade.len()),
        "同じ大きさの面"
    );
    let px = |b: &[u8]| b.as_chunks::<4>().0.to_vec();
    let (mut outside, mut inside) = (0, 0);
    for (((f, n), z), e) in px(fade)
        .into_iter()
        .zip(px(none))
        .zip(px(frozen))
        .zip(px(expected))
    {
        if z == [0; 4] {
            outside += usize::from(f != n);
        } else {
            inside += f.iter().zip(e).filter(|(a, b)| a.abs_diff(*b) > 1).count();
        }
    }
    (outside, inside)
}

/// 1 つの組を回し、外れを文で返す（空なら緑）。
fn check(case: &Case, back: Return) -> Vec<String> {
    let name = format!("{}/{back:?}", case.name());
    let shots = record(case, back);
    let mut red = Vec::new();
    let Some(push) = shots.iter().position(|s| s.fade != s.none) else {
        return vec![format!("{name}: 薄れと none の面が一度も違わない")];
    };
    if shots[push].t != first_frame_at_or_after(PUSH_MS) {
        return vec![format!("{name}: 押し出しのフレームが {}ms", shots[push].t)];
    }
    let frozen = shots[push - 1].fade.clone();
    let answer = |shot: &Shot| answer(shot, &frozen, back.fade_ms());

    for shot in &shots[push..] {
        let (outside, inside) = off_formula(&shot.fade, &shot.none, &frozen, &answer(shot));
        if outside != 0 || inside != 0 {
            red.push(format!(
                "{name} t={}ms: 薄れている行の外で none と違う画素 {outside}・重ねの式から外れた成分 {inside}",
                shot.t
            ));
        }
    }

    let promoted: Vec<usize> = (push..shots.len())
        .filter(|&i| differing(&shots[i].own, &shots[i].fade) != 0)
        .collect();
    let (Some(&first), Some(&last)) = (promoted.first(), promoted.last()) else {
        red.push(format!(
            "{name}: 薄れている行が上がらない（上がった子孫を重ねない読み戻しがどのフレームも同じ）"
        ));
        return red;
    };
    if last - first + 1 != promoted.len() {
        red.push(format!(
            "{name}: 上がっているフレームが続いていない {promoted:?}"
        ));
    }
    if !shots[first].has(ACTIVATED) {
        red.push(format!(
            "{name} t={}ms: 上がった最初のフレームに行の節の activated が無い",
            shots[first].t
        ));
    }
    let missed = promoted
        .iter()
        .filter(|&&i| beyond_one_level(&shots[i].own, &answer(&shots[i])) > 0)
        .count();
    if missed == 0 {
        red.push(format!(
            "{name}: 上がった子孫を重ねない読み戻しが重ねの式から外れない（上がった行が面に載っていない）"
        ));
    }

    red.extend(match back.at_ms() {
        Some(at) => returned(&name, &shots[last + 1..], &frozen, at),
        None => stayed(&name, case, &shots[first..], &frozen),
    });
    red
}

/// 節へ戻る台本の外れ。`after` は上がっていた最後のフレームの次から。
fn returned(name: &str, after: &[Shot], frozen: &[u8], at_ms: u32) -> Vec<String> {
    let Some(returned) = after.first() else {
        return vec![format!("{name}: 薄れ切るまで節へ戻らない")];
    };
    let mut red = Vec::new();
    if returned.t != first_frame_at_or_after(at_ms) || !returned.has(DEMOTED) {
        red.push(format!(
            "{name}: 戻ったフレーム {}ms（重なるフレームは {}ms）・行の節の demoted {}",
            returned.t,
            first_frame_at_or_after(at_ms),
            returned.has(DEMOTED)
        ));
    }
    let Some(alpha) = opacity(returned.t, PUSH_MS, LONG_MS) else {
        red.push(format!(
            "{name} t={}ms: 薄れ切るまで節へ戻らない",
            returned.t
        ));
        return red;
    };
    let late = in_front(frozen, alpha, &returned.none);
    if beyond_one_level(&returned.fade, &late) == 0 {
        red.push(format!(
            "{name} t={}ms: 戻しを 1 回遅らせた答え（薄れている行が手前）と区別できない",
            returned.t
        ));
    }
    red
}

/// 上がったまま薄れ切る台本の外れ。`since` は上がった最初のフレームから期限のフレームまで。
fn stayed(name: &str, case: &Case, since: &[Shot], frozen: &[u8]) -> Vec<String> {
    let back = Return::Never;
    let (end, promoted) = since.split_last().expect("上がったフレームが在る");
    let mut red = Vec::new();
    for shot in promoted {
        let own = differing(&shot.own, &shot.fade);
        if shot.has(DEMOTED) || own == 0 {
            red.push(format!(
                "{name} t={}ms: 期限の前に節へ戻った（行の節の demoted {}・持ち主の入れ物だけの読みと違う画素 {own}）",
                shot.t,
                shot.has(DEMOTED)
            ));
        }
    }

    let fade = format!("fade,{STAY_MS}");
    let mut fresh = bench(case, back, &[Some(fade.as_str())]);
    fresh.advance(end.t);
    let fresh = fresh.read_all().remove(0);
    let lingering =
        opacity(end.t - FRAME_MS, PUSH_MS, STAY_MS).expect("直前のフレームは薄れの途中");
    let late = under(&end.none, frozen, lingering);
    let (vs_none, vs_fresh, vs_own, vs_late) = (
        differing(&end.fade, &end.none),
        differing(&end.fade, &fresh),
        differing(&end.fade, &end.own),
        differing(&end.fade, &late),
    );
    if end.t != back.deadline() || vs_none != 0 || vs_fresh != 0 || vs_own != 0 || vs_late == 0 {
        red.push(format!(
            "{name} t={}ms（期限は {}ms）: none と違う画素 {vs_none}・新しい区画と違う画素 {vs_fresh}・持ち主の入れ物だけの読みと違う画素 {vs_own}・1 フレーム遅らせた答えと違う画素 {vs_late}",
            end.t,
            back.deadline()
        ));
    }
    red
}

/// 空いた位置の上で上がり、次の押し出しで字のある行が繰り上がって重なるフレームに節へ戻る。
/// 較正: 上がった子孫を重ねない読み戻しは上がっている間に式から外れ、戻るフレームの面は薄れている行を手前に描く答えと違う。
#[test]
#[ignore = "real GPU"]
fn a_promoted_fading_line_returns_when_a_line_scrolls_onto_it() {
    let red: Vec<String> = cases()
        .iter()
        .flat_map(|case| check(case, Return::Scrolled))
        .collect();
    assert!(red.is_empty(), "{red:#?}");
}

/// 空いた位置の上で上がり、送らずにその位置へ字が現れるフレームに節へ戻る。
/// 較正: 上と同じ。
#[test]
#[ignore = "real GPU"]
fn a_promoted_fading_line_returns_when_text_appears_on_it() {
    let red: Vec<String> = cases()
        .iter()
        .flat_map(|case| check(case, Return::Appeared))
        .collect();
    assert!(red.is_empty(), "{red:#?}");
}

/// 何も重ならなければ、上がったまま期限の直前のフレームまで式に従い、期限のフレームの面は同じ時刻の `none` の面と、
/// 同じ台本を同じ時刻で新しく付けた区画の最初の合成の両方とバイトで一致する。
/// 較正: 上がっている間は上がった子孫を重ねない読み戻しが面と違い、期限のフレームの面は期限を 1 フレーム遅らせた答え
/// （直前のフレームの不透明度で描き残す）と違う。
#[test]
#[ignore = "real GPU"]
fn a_promoted_fading_line_stays_promoted_until_it_fades_out() {
    let red: Vec<String> = cases()
        .iter()
        .flat_map(|case| check(case, Return::Never))
        .collect();
    assert!(red.is_empty(), "{red:#?}");
}

/// 式の部品: 押し出しの直前の面が透明な画素はバイトで、それ以外は 1 階調で比べ、手前に重ねた答えは奥の答えと違う。
#[test]
fn the_formula_parts_hold_without_the_gpu() {
    let none = [10, 10, 10, 10, 0, 0, 0, 0];
    let frozen = [0, 0, 0, 0, 200, 100, 50, 200];
    let expected = under(&none, &frozen, 0.5);
    assert_eq!(off_formula(&none, &none, &frozen, &expected), (0, 4));
    assert_eq!(off_formula(&expected, &none, &frozen, &expected), (0, 0));
    let mut moved = expected.clone();
    moved[0] = 11;
    assert_eq!(off_formula(&moved, &none, &frozen, &expected), (1, 0));

    assert_eq!(
        in_front(&frozen, 0.5, &[0; 8]),
        under(&[0; 8], &frozen, 0.5)
    );
    let visible = [0, 0, 0, 0, 100, 0, 0, 255];
    assert_ne!(
        in_front(&frozen, 0.5, &visible),
        under(&visible, &frozen, 0.5)
    );
}

#[test]
fn the_return_scripts_push_once_and_add_their_lines() {
    for back in [Return::Appeared, Return::Scrolled, Return::Never] {
        let frames = frames(back);
        assert_eq!(frames[0], 0);
        assert_eq!(frames[1], first_frame_at_or_after(PUSH_MS) - FRAME_MS);
        assert_eq!(*frames.last().expect("フレーム"), back.deadline());
        if let Some(at) = back.at_ms() {
            assert!(first_frame_at_or_after(at) < PUSH_MS + back.fade_ms());
        }
    }
    assert_eq!(script(Sample::Mono, false, Return::Appeared).cues.len(), 10);
    assert_eq!(script(Sample::Mono, true, Return::Scrolled).cues.len(), 14);
    assert_eq!(script(Sample::Mono, false, Return::Never).cues.len(), 6);
}

/// 上がったまま薄れ切る台本の期限はフレームの刻みにちょうど合い、直前のフレームは 1 刻みぶんの不透明度を残す。
#[test]
fn the_staying_fade_ends_exactly_on_a_frame() {
    let deadline = Return::Never.deadline();
    assert_eq!(deadline, PUSH_MS + STAY_MS);
    assert_eq!(opacity(deadline, PUSH_MS, STAY_MS), None);
    let lingering = opacity(deadline - FRAME_MS, PUSH_MS, STAY_MS).expect("薄れの途中");
    assert!(lingering > 0.02, "{lingering}");
}
