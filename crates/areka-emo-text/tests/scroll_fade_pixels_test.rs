//! 押し出しの薄れの実 GPU の画素の檻: 押し出しの瞬間・薄れ切った直後・既定（`none` とキー無し）の画素。

#[path = "support/mod.rs"]
mod support;

#[path = "scroll_fade_pixels/mod.rs"]
mod pixels;

use pixels::{
    Bench, Case, FADE, FADE_MS, FRAME_MS, Frame, PUSH_MS, SAMPLES, Script, all_cases, axes,
    beyond_one_level, cases, differing, first_frame_at_or_after, frames_until, opacity, under,
};

/// 押し出しの薄れの長さを過ぎて、もう 1 フレーム先まで。
fn frames() -> Vec<u32> {
    frames_until(PUSH_MS + FADE_MS + FRAME_MS)
}

/// `[FADE, none]` の 2 場面で見本の台本を回した記録と、押し出しのフレームの添字（薄れと `none` が初めて違うフレーム）。
fn record(case: &Case) -> (Vec<Frame>, usize) {
    let mut bench = Bench::new(case, &[Some(FADE), Some("none")]);
    let frames = bench.record(&frames());
    let push = frames
        .iter()
        .position(|f| f.reads[0] != f.reads[1])
        .unwrap_or_else(|| panic!("{}: 薄れと none の面が一度も違わない", case.name()));
    assert!(push > 0, "{}: 最初のフレームから違う", case.name());
    (frames, push)
}

/// 押し出しのフレームの面は、同じ時刻の `none` の面の奥に、押し出しの直前のフレームの面（押し出された行だけが字を持つ）
/// × そのフレームの不透明度を重ねた答えと、各成分 1 階調以内で一致する。
/// 較正: 押し出された行を送った後の位置に描く答え（その位置は面の外なので `none` の面そのもの）とは 1 階調を超えて違う。
#[test]
#[ignore = "real GPU"]
fn the_push_frame_draws_the_line_where_it_was_under_the_instant_surface() {
    let mut red = Vec::new();
    for case in cases() {
        let (frames, push) = record(&case);
        let (before, at) = (&frames[push - 1], &frames[push]);
        let expected_t = first_frame_at_or_after(PUSH_MS);
        if at.t != expected_t {
            red.push(format!(
                "{}: 押し出しのフレーム {}ms（字の現れるフレームは {expected_t}ms）",
                case.name(),
                at.t
            ));
            continue;
        }
        let alpha = opacity(at.t, PUSH_MS, FADE_MS).expect("押し出しのフレームは薄れ切っていない");
        let (fade, none) = (&at.reads[0], &at.reads[1]);
        let answer = under(none, &before.reads[0], alpha);
        let off = beyond_one_level(fade, &answer);
        let moved = beyond_one_level(fade, none);
        if off != 0 || moved == 0 {
            red.push(format!(
                "{} t={}ms: 重ねの答えから外れた成分 {off}・送った後の位置の答えとの違い {moved}",
                case.name(),
                at.t
            ));
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

/// 期限のフレームの面は、同じ時刻の `none` の面と、同じ台本を同じ時刻で新しく付けた区画の最初の合成の両方とバイトで一致する。
/// 較正: 期限を 1 フレーム遅らせた形（期限のフレームに直前のフレームの不透明度で描き残す答え）とは違う。
#[test]
#[ignore = "real GPU"]
fn the_deadline_frame_matches_the_instant_and_a_fresh_surface_byte_for_byte() {
    let mut red = Vec::new();
    for case in cases() {
        let (frames, push) = record(&case);
        let deadline = first_frame_at_or_after(PUSH_MS + FADE_MS);
        let at = frames
            .iter()
            .find(|f| f.t == deadline)
            .expect("期限のフレームまで回す");
        let (fade, none) = (&at.reads[0], &at.reads[1]);

        let mut fresh = Bench::new(&case, &[Some(FADE)]);
        fresh.advance(deadline);
        let fresh = fresh.read_all().remove(0);

        let previous = deadline - FRAME_MS;
        let lingering = opacity(previous, PUSH_MS, FADE_MS).expect("直前のフレームは薄れの途中");
        let late = under(none, &frames[push - 1].reads[0], lingering);

        let (vs_none, vs_fresh, vs_late) = (
            differing(fade, none),
            differing(fade, &fresh),
            differing(fade, &late),
        );
        if vs_none != 0 || vs_fresh != 0 || vs_late == 0 {
            red.push(format!(
                "{} t={deadline}ms: none と違う画素 {vs_none}・新しい区画と違う画素 {vs_fresh}・1 フレーム遅らせた答えと違う画素 {vs_late}",
                case.name()
            ));
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

/// `none` を明示した面・キー無しの面・`fade,0` の面は、途中のフレームを含めてバイトで一致する。
/// 較正: 同じ台で `fade,150` の面はどこかのフレームで違う。
#[test]
#[ignore = "real GPU"]
fn none_a_missing_key_and_zero_length_match_on_every_frame() {
    let mut red = Vec::new();
    for case in cases() {
        let mut bench = Bench::new(&case, &[Some("none"), None, Some("fade,0"), Some(FADE)]);
        let mut fade_differs = false;
        for frame in bench.record(&frames()) {
            let [none, missing, zero, fade] = <[_; 4]>::try_from(frame.reads).expect("場面 4 つ");
            let (m, z) = (differing(&none, &missing), differing(&none, &zero));
            if m != 0 || z != 0 {
                red.push(format!(
                    "{} t={}ms: キー無しと違う画素 {m}・fade,0 と違う画素 {z}",
                    case.name(),
                    frame.t
                ));
            }
            fade_differs |= none != fade;
        }
        if !fade_differs {
            red.push(format!(
                "{}: fade,150 の面がどのフレームでも none と同じ",
                case.name()
            ));
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

#[test]
fn the_sample_set_has_every_combination_once() {
    let names: std::collections::BTreeSet<_> = all_cases().iter().map(|c| c.name()).collect();
    assert_eq!(all_cases().len(), SAMPLES.len() * 2 * 2 * 2);
    assert_eq!(names.len(), all_cases().len());
    assert_eq!(axes().len(), 8);
}

/// 台本の組み立ては合図を 1 つずつ積み、フレームの時刻と不透明度の式は押し出しと期限の境を正しく扱う。
#[test]
fn the_script_builder_and_the_frame_clock_hold_without_the_gpu() {
    let mut s = Script::default();
    s.text("あい");
    s.newline();
    s.choice("c", "はい");
    assert_eq!(s.cues.len(), 3);
    assert_eq!(first_frame_at_or_after(PUSH_MS), 125);
    assert_eq!(opacity(PUSH_MS + FADE_MS, PUSH_MS, FADE_MS), None);
    assert_eq!(opacity(PUSH_MS, PUSH_MS, FADE_MS), Some(1.0));
}

/// 重ねの式: 手前が透明なら奥 × 不透明度、手前が不透明なら手前のまま。
#[test]
fn under_puts_the_scaled_back_behind_the_front() {
    let front = [0, 0, 0, 0, 10, 20, 30, 255];
    let back = [200, 100, 50, 200, 200, 100, 50, 200];
    assert_eq!(
        under(&front, &back, 0.5),
        vec![100, 50, 25, 100, 10, 20, 30, 255]
    );
    assert_eq!(beyond_one_level(&[10, 10], &[11, 12]), 1);
}
