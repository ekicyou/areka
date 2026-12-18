use super::*;

fn facts(exiting: bool, ghost: bool, window: bool, wiring: WiringFacts) -> PictureFacts {
    PictureFacts {
        exiting,
        ghost,
        main_window: window,
        wiring,
    }
}

fn shown() -> WiringFacts {
    WiringFacts::Attached {
        target_visible: Some(true),
    }
}

#[test]
fn title_is_the_name_as_is() {
    assert_eq!(thumbnail_title("ぱすたさん"), "ぱすたさん");
}

#[test]
fn title_has_no_prefix() {
    assert!(!thumbnail_title("emo2").contains("areka"));
}

#[test]
fn title_drops_newline_and_tab() {
    assert_eq!(thumbnail_title("a\nb\tc\r"), "abc");
}

#[test]
fn title_of_only_control_chars_is_areka() {
    assert_eq!(thumbnail_title("\n\t\u{7}"), "areka");
}

#[test]
fn title_of_empty_is_areka() {
    assert_eq!(thumbnail_title(""), "areka");
}

#[test]
fn exiting_wins_over_everything() {
    assert_eq!(
        decide_picture(&facts(true, true, true, shown())),
        PictureDecision::Empty(EmptyReason::Exiting)
    );
    assert_eq!(
        decide_picture(&facts(true, false, false, WiringFacts::Missing)),
        PictureDecision::Empty(EmptyReason::Exiting)
    );
}

#[test]
fn no_ghost() {
    assert_eq!(
        decide_picture(&facts(false, false, false, WiringFacts::Missing)),
        PictureDecision::Empty(EmptyReason::NoGhost)
    );
}

#[test]
fn no_window() {
    assert_eq!(
        decide_picture(&facts(false, true, false, WiringFacts::Missing)),
        PictureDecision::Empty(EmptyReason::NoWindow)
    );
}

#[test]
fn no_wiring() {
    assert_eq!(
        decide_picture(&facts(false, true, true, WiringFacts::Missing)),
        PictureDecision::Empty(EmptyReason::NoWiring)
    );
}

#[test]
fn not_attached() {
    assert_eq!(
        decide_picture(&facts(false, true, true, WiringFacts::NotAttached)),
        PictureDecision::Empty(EmptyReason::NotAttached)
    );
}

#[test]
fn hidden_unless_target_is_visible() {
    for visible in [Some(false), None] {
        assert_eq!(
            decide_picture(&facts(
                false,
                true,
                true,
                WiringFacts::Attached {
                    target_visible: visible
                }
            )),
            PictureDecision::Empty(EmptyReason::Hidden)
        );
    }
}

#[test]
fn draws_when_everything_is_ready() {
    assert_eq!(
        decide_picture(&facts(false, true, true, shown())),
        PictureDecision::Draw
    );
}

#[test]
fn reasons_have_distinct_log_names() {
    let all = [
        EmptyReason::Exiting,
        EmptyReason::NoGhost,
        EmptyReason::NoWindow,
        EmptyReason::NoWiring,
        EmptyReason::NotAttached,
        EmptyReason::Hidden,
        EmptyReason::NotShownYet,
    ];
    let mut names: Vec<_> = all.iter().map(|r| r.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), all.len());
}
