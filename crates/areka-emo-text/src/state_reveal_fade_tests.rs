//! 字ごとの現れ方の列と台本の指示のテスト（模擬時刻）。

use areka_sakura::contract::TalkCue;
use dola::time::testing::ms;
use log_capture_kit::{capture, count_levels};

use super::fades::GlyphFades;
use super::route_tests::{boxed, select, show, state_with_boxes};
use super::test_support::{self, reveal_times_of};
use super::test_support::{at, choice, cue, text, write};
use super::*;
use crate::reveal_fade::{DEFAULT_FADE, REVEAL_ARG, TEXT_COMMAND, fade_opacity};
use crate::reveal_motion::{Motion, MotionKind};
use dola::cue::OriginNotice;

const FADE: RevealMode = fade(DEFAULT_FADE);
const INSTANT: RevealMode = RevealMode {
    fade: None,
    motion: None,
};
/// 場所の既定に従う字を見分けるための、どの指示とも違う既定。
const PLACE_DEFAULT: RevealMode = fade(ms(999));

const fn fade(length: TimeSpan) -> RevealMode {
    RevealMode {
        fade: Some(length),
        motion: None,
    }
}

fn text_tag(actor: &str, tokens: &[&str]) -> TalkCue {
    cue(
        actor,
        TimeSpan::ZERO,
        CueCommand::command_carrier(
            TEXT_COMMAND,
            tokens.iter().map(|t| (*t).to_owned()).collect(),
        ),
    )
}

fn reveal(actor: &str, args: &[&str]) -> TalkCue {
    let mut tokens = vec![REVEAL_ARG];
    tokens.extend_from_slice(args);
    text_tag(actor, &tokens)
}

fn clear_all() -> TalkCue {
    cue("0", TimeSpan::ZERO, CueCommand::ClearAll)
}

fn modes(state: &TextLayerState, key: &PlaceKey) -> Vec<RevealMode> {
    let schedule = state.place_state(key).expect("place should exist").reveal();
    (0..schedule.times().len())
        .map(|i| schedule.mode_of(i, PLACE_DEFAULT))
        .collect()
}

fn balloon_modes(state: &TextLayerState, actor: &str) -> Vec<RevealMode> {
    modes(state, &at(actor, TextPlace::Balloon))
}

#[test]
fn only_glyphs_added_after_the_directive_fade_and_keep_their_mode() {
    let mut state = TextLayerState::default();
    write(&mut state, "0", "あい");
    state.apply_cue(&reveal("0", &["fade"]));
    write(&mut state, "0", "う");
    state.apply_cue(&reveal("0", &["fade", "80"]));
    write(&mut state, "0", "え");
    state.apply_cue(&reveal("0", &["none"]));
    write(&mut state, "0", "お");
    assert_eq!(
        balloon_modes(&state, "0"),
        [PLACE_DEFAULT, PLACE_DEFAULT, FADE, fade(ms(80)), INSTANT]
    );
}

#[test]
fn a_talk_without_directives_keeps_the_default_column() {
    let mut state = TextLayerState::default();
    write(&mut state, "0", "あいう");
    state.apply_cue(&choice("0", "X1", "はい"));
    let schedule = state.actor_state(&ActorKey::from("0")).unwrap().reveal();
    assert_eq!(schedule.fades, GlyphFades::default());
}

#[test]
fn the_directive_reaches_every_scope_box_choice_and_marker() {
    let mut state = state_with_boxes();
    state.apply_cue(&reveal("0", &["fade"]));
    show(&mut state, "0", 3);
    write(&mut state, "0", "ふ");
    state.apply_cue(&choice("0", "X1", "はい"));
    state.apply_cue(&cue(
        "0",
        TimeSpan::ZERO,
        CueCommand::command_carrier("*", vec![]),
    ));
    show(&mut state, "1", 1);
    state.apply_cue(&select("1", "a"));
    write(&mut state, "1", "い");
    assert_eq!(balloon_modes(&state, "0"), [FADE; 4]);
    assert_eq!(modes(&state, &at("1", boxed("a"))), [FADE]);
}

#[test]
fn clear_keeps_the_directive_and_clear_all_restores_the_default() {
    let mut state = TextLayerState::default();
    state.apply_cue(&reveal("0", &["fade"]));
    state.apply_cue(&cue("0", TimeSpan::ZERO, CueCommand::Clear));
    write(&mut state, "0", "あ");
    assert_eq!(balloon_modes(&state, "0"), [FADE]);

    state.apply_cue(&clear_all());
    write(&mut state, "0", "い");
    assert_eq!(balloon_modes(&state, "0"), [PLACE_DEFAULT]);
}

#[test]
fn the_instant_section_wins_over_the_directive_and_clear_all_lowers_it() {
    let mut state = TextLayerState::default();
    state.apply_cue(&reveal("0", &["fade"]));
    state.instant_section = true;
    write(&mut state, "0", "あ");
    state.instant_section = false;
    write(&mut state, "0", "い");
    assert_eq!(balloon_modes(&state, "0"), [INSTANT, FADE]);

    state.instant_section = true;
    state.apply_cue(&clear_all());
    assert!(!state.instant_section);
    write(&mut state, "0", "う");
    assert_eq!(balloon_modes(&state, "0"), [PLACE_DEFAULT]);
}

#[test]
fn bad_arguments_keep_the_directive_and_warn_once() {
    let bad: [&[&str]; 6] = [
        &[],
        &["Fade"],
        &["slow"],
        &["fade", "-1"],
        &["fade", "abc"],
        &["fade", "150", "x"],
    ];
    for args in bad {
        let mut state = TextLayerState::default();
        state.apply_cue(&reveal("0", &["fade", "80"]));
        let ((), counts) = count_levels(|| {
            state.apply_cue(&reveal("0", args));
        });
        assert_eq!(counts.warn, 1, "args = {args:?}");
        write(&mut state, "0", "あ");
        assert_eq!(
            balloon_modes(&state, "0"),
            [fade(ms(80))],
            "args = {args:?}"
        );
    }
}

#[test]
fn unreadable_motions_keep_the_directive_and_warn_once_with_the_arguments() {
    let bad: [&[&str]; 5] = [
        &["Hop"],
        &["hop", "-1"],
        &["hop", "swing"],
        &["none", "hop"],
        &["hop", "300", "fade"],
    ];
    for args in bad {
        let mut state = TextLayerState::default();
        state.apply_cue(&reveal("0", &["fade", "80", "hop"]));
        let ((), events) = capture(|| {
            state.apply_cue(&reveal("0", args));
        });
        let warns: Vec<_> = events
            .iter()
            .filter(|e| e.level == tracing::Level::WARN)
            .collect();
        assert_eq!(warns.len(), 1, "args = {args:?}: {events:?}");
        assert_eq!(warns[0].field("args"), Some(format!("{args:?}").as_str()));
        let text = format!("{events:?}");
        assert!(text.contains("hop") && text.contains("swing"), "{text}");
        write(&mut state, "0", "あ");
        assert_eq!(
            balloon_modes(&state, "0"),
            [RevealMode {
                fade: Some(ms(80)),
                motion: Some(Motion {
                    kind: MotionKind::Hop,
                    length: ms(200),
                }),
            }],
            "args = {args:?}"
        );
    }
}

#[test]
fn the_rehearsal_copy_is_silent_on_bad_arguments() {
    let mut copy = TextLayerState::default().rehearsal_copy();
    let ((), counts) = count_levels(|| {
        copy.apply_cue(&reveal("0", &["slow"]));
    });
    assert_eq!(counts.warn, 0);
}

#[test]
fn other_text_commands_are_skipped() {
    let mut state = TextLayerState::default();
    state.apply_cue(&reveal("0", &["fade"]));
    let before = state.clone();
    let ((), counts) = count_levels(|| {
        state.apply_cue(&text_tag("0", &[]));
        state.apply_cue(&text_tag("0", &["dance", "none"]));
    });
    assert_eq!(counts.warn, 0);
    assert_eq!(state, before);
    state.apply_cue(&text("0", "あ"));
    assert_eq!(balloon_modes(&state, "0"), [FADE]);
}

// ── 薄れている字の列と口 2 つ ──

/// 1 字ごとの間隔。
const GAP: TimeSpan = ms(50);

/// 字の数 × [`GAP`] の再生時間で書く（時刻 `at_ms` から）。
fn write_spaced(state: &mut TextLayerState, actor: &str, at_ms: u32, s: &str) {
    let n = areka_sakura::cluster::cluster_count(s) as u64;
    state.apply_cue(&test_support::cue_dur(
        actor,
        ms(at_ms),
        GAP.mul_div(n, 1),
        CueCommand::Text(s.into()),
    ));
}

fn schedule<'a>(state: &'a TextLayerState, actor: &str) -> &'a RevealSchedule {
    state.actor_state(&ActorKey::from(actor)).unwrap().reveal()
}

fn fading_of(state: &TextLayerState, actor: &str, frame_now: TimePoint) -> Vec<(usize, f32)> {
    schedule(state, actor)
        .fading(frame_now, INSTANT)
        .map(|g| (g.ordinal, g.opacity))
        .collect()
}

fn shifted(delta_ms: u32) -> OriginNotice {
    OriginNotice {
        effective_at: TimePoint::ZERO,
        origin: TimePoint::ZERO + ms(delta_ms),
        previous: Some(TimePoint::ZERO),
    }
}

#[test]
fn glyphs_fifty_ms_apart_fade_at_different_opacities() {
    let mut state = TextLayerState::default();
    state.apply_cue(&reveal("0", &["fade"]));
    write_spaced(&mut state, "0", 0, "あいうえおか");
    let times = reveal_times_of(&state, "0");
    let frame_now = times[3] + ms(25);
    let fading = fading_of(&state, "0", frame_now);
    let expected: Vec<(usize, f32)> = (0..times.len())
        .filter_map(|i| {
            fade_opacity(frame_now, times[i], FADE)
                .filter(|&o| o < 1.0)
                .map(|o| (i, o))
        })
        .collect();
    assert_eq!(fading, expected);
    assert!((2..=3).contains(&fading.len()), "{fading:?}");
    assert!(
        fading
            .windows(2)
            .all(|w| w[0].0 < w[1].0 && w[0].1 > w[1].1)
    );
    assert_eq!(
        fading.last().map(|&(i, _)| i + 1),
        Some(schedule(&state, "0").visible(frame_now))
    );
}

#[test]
fn choices_markers_and_zero_length_chunks_share_the_column_and_fade_together() {
    let mut state = TextLayerState::default();
    state.apply_cue(&reveal("0", &["fade"]));
    state.apply_cue(&test_support::cue_dur(
        "0",
        ms(100),
        TimeSpan::ZERO,
        CueCommand::Text("あい".into()),
    ));
    state.apply_cue(&cue(
        "0",
        ms(100),
        CueCommand::Choice {
            id: "X1".to_owned(),
            text: "はい".to_owned(),
            references: Vec::new(),
        },
    ));
    state.apply_cue(&cue("0", ms(100), CueCommand::command_carrier("*", vec![])));
    let frame_now = TimePoint::ZERO + ms(130);
    let fading = fading_of(&state, "0", frame_now);
    assert_eq!(
        fading.iter().map(|&(i, _)| i).collect::<Vec<_>>(),
        [0, 1, 2, 3, 4]
    );
    let first = fading[0].1;
    assert!(first > 0.0 && first < 1.0);
    assert!(fading.iter().all(|&(_, o)| o == first));
}

#[test]
fn an_origin_shift_moves_the_opacities_with_the_times() {
    let mut state = TextLayerState::default();
    state.apply_cue(&reveal("0", &["fade"]));
    write_spaced(&mut state, "0", 10, "あいうえ");
    let frame_now = reveal_times_of(&state, "0")[2] + ms(10);
    let before = fading_of(&state, "0", frame_now);
    state.apply_origin_notice(&shifted(70));
    assert_eq!(fading_of(&state, "0", frame_now + ms(70)), before);
    assert_ne!(fading_of(&state, "0", frame_now), before);
}

#[test]
fn clear_and_clear_all_leave_nothing_fading() {
    for wipe in [CueCommand::Clear, CueCommand::ClearAll] {
        let mut state = TextLayerState::default();
        state.apply_cue(&reveal("0", &["fade"]));
        write_spaced(&mut state, "0", 0, "あいう");
        let frame_now = reveal_times_of(&state, "0")[1];
        assert!(schedule(&state, "0").has_fading(frame_now, INSTANT));
        state.apply_cue(&cue("0", TimeSpan::ZERO, wipe));
        assert!(!schedule(&state, "0").has_fading(frame_now, FADE));
        assert_eq!(fading_of(&state, "0", frame_now), []);
    }
}

#[test]
fn glyphs_without_a_directive_follow_the_given_default() {
    let mut state = TextLayerState::default();
    write_spaced(&mut state, "0", 0, "あいう");
    let frame_now = reveal_times_of(&state, "0")[2] + ms(10);
    let reveal = schedule(&state, "0");
    assert!(!reveal.has_fading(frame_now, INSTANT));
    assert_eq!(reveal.fading(frame_now, INSTANT).count(), 0);
    let short: Vec<_> = reveal.fading(frame_now, fade(ms(100))).collect();
    let long: Vec<_> = reveal.fading(frame_now, fade(ms(400))).collect();
    assert!(!short.is_empty());
    assert_ne!(short, long);
    assert!(long.len() > short.len());
}

#[test]
fn opacity_of_answers_the_same_value_as_the_fading_column() {
    let mut state = TextLayerState::default();
    state.apply_cue(&reveal("0", &["fade"]));
    write_spaced(&mut state, "0", 0, "あいうえ");
    let times = reveal_times_of(&state, "0");
    let frame_now = times[1] + ms(20);
    let reveal = schedule(&state, "0");
    assert!(reveal.has_fading(frame_now, INSTANT));
    for g in reveal.fading(frame_now, INSTANT) {
        assert_eq!(
            reveal.opacity_of(g.ordinal, frame_now, INSTANT),
            Some(g.opacity)
        );
    }
    assert_eq!(reveal.opacity_of(3, frame_now, INSTANT), None);
    assert_eq!(reveal.opacity_of(99, frame_now, INSTANT), None);
}

#[test]
fn finish_fades_settles_every_place_and_survives_an_origin_shift() {
    let mut state = TextLayerState::default();
    state.apply_cue(&reveal("0", &["fade"]));
    write_spaced(&mut state, "0", 0, "あいう");
    write_spaced(&mut state, "1", 0, "えお");
    let frame_now = reveal_times_of(&state, "0")[2];
    assert!(schedule(&state, "0").has_fading(frame_now, INSTANT));
    assert!(schedule(&state, "1").has_fading(frame_now, INSTANT));

    state.finish_fades();
    assert_eq!(fading_of(&state, "0", frame_now), []);
    assert_eq!(fading_of(&state, "1", frame_now), []);
    assert_eq!(
        schedule(&state, "0").opacity_of(2, frame_now, INSTANT),
        Some(1.0)
    );

    state.apply_origin_notice(&shifted(30));
    assert_eq!(fading_of(&state, "0", frame_now + ms(30)), []);
    assert_eq!(
        schedule(&state, "0").opacity_of(2, frame_now + ms(30), INSTANT),
        Some(1.0)
    );
}

#[test]
fn glyphs_after_finish_fades_fade_again() {
    let mut state = TextLayerState::default();
    state.apply_cue(&reveal("0", &["fade"]));
    write_spaced(&mut state, "0", 0, "あい");
    state.finish_fades();
    write_spaced(&mut state, "0", 0, "う");
    let times = reveal_times_of(&state, "0");
    let frame_now = times[2] + ms(10);
    assert_eq!(
        fading_of(&state, "0", frame_now)
            .iter()
            .map(|&(i, _)| i)
            .collect::<Vec<_>>(),
        [2]
    );
}

#[test]
fn glyphs_inside_the_instant_section_are_opaque_from_their_time() {
    let mut state = TextLayerState::default();
    state.apply_cue(&reveal("0", &["fade"]));
    state.set_instant_section(true);
    write_spaced(&mut state, "0", 0, "あい");
    state.set_instant_section(false);
    write_spaced(&mut state, "0", 0, "う");
    let times = reveal_times_of(&state, "0");
    let reveal = schedule(&state, "0");
    assert_eq!(reveal.opacity_of(1, times[1], INSTANT), Some(1.0));
    assert_eq!(reveal.opacity_of(2, times[2], INSTANT), Some(0.0));
    assert_eq!(
        reveal
            .fading(times[2] + ms(10), INSTANT)
            .map(|g| g.ordinal)
            .collect::<Vec<_>>(),
        [2]
    );
}

#[test]
fn long_fades_written_earlier_still_fade_after_later_short_fades_finish() {
    let long = fade(ms(400));
    let short = fade(ms(100));
    let mut state = TextLayerState::default();
    state.apply_cue(&reveal("0", &["fade", "400"]));
    write_spaced(&mut state, "0", 0, "12");
    state.apply_cue(&reveal("0", &["fade", "100"]));
    write_spaced(&mut state, "0", 100, "あいう");
    let times = reveal_times_of(&state, "0");
    let frame_now = *times.last().unwrap() + ms(100);
    let expected: Vec<(usize, f32)> = times
        .iter()
        .enumerate()
        .filter_map(|(i, &t)| {
            fade_opacity(frame_now, t, if i < 2 { long } else { short })
                .filter(|&o| o < 1.0)
                .map(|o| (i, o))
        })
        .collect();
    assert_eq!(expected.iter().map(|&(i, _)| i).collect::<Vec<_>>(), [0, 1]);
    assert_eq!(fading_of(&state, "0", frame_now), expected);
}

// ── 動きと 2 つの長さ ──

const fn hop(length: TimeSpan) -> Motion {
    Motion {
        kind: MotionKind::Hop,
        length,
    }
}

const HOP: RevealMode = RevealMode {
    fade: None,
    motion: Some(hop(ms(300))),
};

#[test]
fn a_later_directive_replaces_the_whole_mode_and_keeps_earlier_glyphs() {
    let mut state = TextLayerState::default();
    for args in [
        &["fade", "80", "swing", "400"][..],
        &["hop", "300"],
        &["fade"],
        &["none"],
    ] {
        state.apply_cue(&reveal("0", args));
        write(&mut state, "0", "あ");
    }
    let both = RevealMode {
        fade: Some(ms(80)),
        motion: Some(Motion {
            kind: MotionKind::Swing,
            length: ms(400),
        }),
    };
    assert_eq!(balloon_modes(&state, "0"), [both, HOP, FADE, INSTANT]);
}

#[test]
fn a_glyph_is_in_progress_until_the_longer_length_ends() {
    // （フェード, 動き, 経過, 途中の字の（不透明度, 動きが残っているか））
    let cases = [
        (100, 400, 50, Some((0.5_f32, true))),
        (100, 400, 100, Some((1.0, true))),
        (100, 400, 399, Some((1.0, true))),
        (100, 400, 400, None),
        (400, 100, 99, Some((0.2475, true))),
        (400, 100, 100, Some((0.25, false))),
        (400, 100, 400, None),
        (0, 400, 0, Some((1.0, true))),
        (0, 400, 400, None),
    ];
    for (fade_ms, motion_ms, elapsed_ms, expected) in cases {
        let case = (fade_ms, motion_ms, elapsed_ms);
        let (fade, motion) = (fade_ms.to_string(), motion_ms.to_string());
        let mut state = TextLayerState::default();
        state.apply_cue(&reveal("0", &["fade", &fade, "hop", &motion]));
        write(&mut state, "0", "あ");
        let frame_now = reveal_times_of(&state, "0")[0] + ms(elapsed_ms);
        let expected = expected.map(|(opacity, moving)| FadingGlyph {
            ordinal: 0,
            opacity,
            motion: moving.then_some(hop(ms(motion_ms))),
            elapsed: ms(elapsed_ms),
        });
        let reveal = schedule(&state, "0");
        let got: Vec<_> = reveal.fading(frame_now, INSTANT).collect();
        assert_eq!(got, Vec::from_iter(expected), "{case:?}");
        assert_eq!(
            reveal.has_fading(frame_now, INSTANT),
            expected.is_some(),
            "{case:?}"
        );
    }
}

#[test]
fn moving_glyphs_come_in_order_with_their_own_elapsed_time() {
    let mut state = TextLayerState::default();
    write_spaced(&mut state, "0", 0, "あいうえおかきくけこ");
    let times = reveal_times_of(&state, "0");
    let frame_now = times[8] + ms(10);
    let got: Vec<_> = schedule(&state, "0").fading(frame_now, HOP).collect();
    // 間隔 50ms・長さ 300ms なので、見えている 9 字のうち後ろの 6 字が途中。
    let expected: Vec<_> = (3..9)
        .map(|ordinal| FadingGlyph {
            ordinal,
            opacity: 1.0,
            motion: HOP.motion,
            elapsed: frame_now.span_since(times[ordinal]).unwrap(),
        })
        .collect();
    assert_eq!(got, expected);
}

#[test]
fn finish_fades_stops_motions_of_arrived_glyphs_only() {
    let mut state = TextLayerState::default();
    state.apply_cue(&reveal("0", &["hop"]));
    write_spaced(&mut state, "0", 0, "あいう");
    let times = reveal_times_of(&state, "0");
    assert!(schedule(&state, "0").has_fading(times[1], INSTANT));
    assert!(schedule(&state, "0").has_motion(INSTANT));

    // 「う」はまだ現れていない。
    state.finish_fades();
    let reveal = schedule(&state, "0");
    for &t in &times {
        assert!(!reveal.has_fading(t, INSTANT));
    }
    assert_eq!(reveal.opacity_of(2, times[1], INSTANT), None);
    assert_eq!(reveal.opacity_of(2, times[2], INSTANT), Some(1.0));
    assert!(!reveal.has_motion(INSTANT));
    assert!(!reveal.has_motion(HOP));

    write_spaced(&mut state, "0", 0, "え");
    let reveal = schedule(&state, "0");
    assert!(reveal.has_motion(INSTANT));
    let now = reveal.times()[3] + ms(10);
    let moving: Vec<_> = reveal.fading(now, INSTANT).map(|g| g.ordinal).collect();
    assert_eq!(moving, [3]);
}

#[test]
fn glyphs_inside_the_instant_section_do_not_move() {
    let mut state = TextLayerState::default();
    state.apply_cue(&reveal("0", &["fade", "hop"]));
    state.set_instant_section(true);
    write_spaced(&mut state, "0", 0, "あい");
    let times = reveal_times_of(&state, "0");
    let reveal = schedule(&state, "0");
    assert!(!reveal.has_fading(times[1], HOP));
    assert_eq!(reveal.opacity_of(1, times[1], HOP), Some(1.0));
    assert!(!reveal.has_motion(HOP));

    state.set_instant_section(false);
    write_spaced(&mut state, "0", 0, "う");
    let reveal = schedule(&state, "0");
    assert!(reveal.has_motion(INSTANT));
    let now = reveal.times()[2] + ms(10);
    let moving: Vec<_> = reveal.fading(now, INSTANT).map(|g| g.ordinal).collect();
    assert_eq!(moving, [2]);
}

#[test]
fn has_motion_asks_every_glyph_of_the_current_segment() {
    let mut state = TextLayerState::default();
    write(&mut state, "0", "あ");
    let default_only = schedule(&state, "0");
    assert!(default_only.has_motion(HOP), "指示の無い字は既定に従う");
    assert!(!default_only.has_motion(FADE));

    state.apply_cue(&reveal("0", &["hop"]));
    assert!(
        !schedule(&state, "0").has_motion(FADE),
        "まだ字に付いていない"
    );
    write(&mut state, "0", "い");
    state.apply_cue(&reveal("0", &["none"]));
    write(&mut state, "0", "う");
    assert!(schedule(&state, "0").has_motion(FADE), "途中の区間の字");

    state.apply_cue(&cue("0", TimeSpan::ZERO, CueCommand::Clear));
    write(&mut state, "0", "え");
    assert!(
        !schedule(&state, "0").has_motion(HOP),
        "前の区間の字は数えない"
    );
}

#[test]
fn modes_without_a_motion_keep_the_search_range_and_the_glyphs_of_the_fade_alone() {
    let mut state = TextLayerState::default();
    write_spaced(&mut state, "0", 0, "あいうえおかきくけこ");
    let times = reveal_times_of(&state, "0");
    let reveal = schedule(&state, "0");
    for mode in [INSTANT, FADE, fade(ms(75))] {
        for step in 0..100 {
            let frame_now = TimePoint::ZERO + ms(step * 10);
            let expected: Vec<(usize, f32)> = (0..times.len())
                .filter_map(|i| Some((i, fade_opacity(frame_now, times[i], mode)?)))
                .filter(|&(_, o)| o < 1.0)
                .collect();
            let got: Vec<_> = reveal
                .fading(frame_now, mode)
                .map(|g| (g.ordinal, g.opacity))
                .collect();
            assert_eq!(got, expected, "{mode:?} {step}");
            assert!(
                reveal
                    .fade_window(frame_now, mode)
                    .eq(expected.iter().map(|&(i, _)| i)),
                "{mode:?} {step}: 落ち着いた字を探す範囲に入れない"
            );
        }
    }
}
