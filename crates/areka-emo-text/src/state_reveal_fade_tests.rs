//! 字ごとの現れ方の列と台本の指示のテスト（模擬時刻）。

use areka_sakura::contract::TalkCue;
use dola::time::testing::ms;
use log_capture_kit::count_levels;

use super::fades::GlyphFades;
use super::route_tests::{boxed, select, show, state_with_boxes};
use super::test_support::{at, choice, cue, text, write};
use super::*;
use crate::reveal_fade::{DEFAULT_FADE, REVEAL_ARG, TEXT_COMMAND};

const FADE: RevealMode = RevealMode::Fade(DEFAULT_FADE);
const INSTANT: RevealMode = RevealMode::Instant;
/// 場所の既定に従う字を見分けるための、どの指示とも違う既定。
const PLACE_DEFAULT: RevealMode = RevealMode::Fade(ms(999));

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
        [
            PLACE_DEFAULT,
            PLACE_DEFAULT,
            FADE,
            RevealMode::Fade(ms(80)),
            INSTANT
        ]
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
            [RevealMode::Fade(ms(80))],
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
