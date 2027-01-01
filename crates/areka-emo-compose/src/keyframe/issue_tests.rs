use std::collections::HashSet;

use super::*;

fn issue(fault: KeyframeFault, surfaces: Option<IssueSurfaces>) -> KeyframeIssue {
    KeyframeIssue {
        shell: SetId(0),
        row: Arc::new(KeyframeRow {
            heading: "keyframe.hop1".into(),
            file: 0,
            line: 12,
            text: "tiem,600ms".into(),
        }),
        fault,
        surfaces,
    }
}

fn message(fault: KeyframeFault, surfaces: Option<IssueSurfaces>) -> String {
    issue(fault, surfaces).message_in("surfaces.txt", |id| id.to_string())
}

fn every_fault() -> Vec<KeyframeFault> {
    use KeyframeFault as F;
    let names = || vec!["腕".to_string(), "足".to_string()];
    let options = || vec!["--delay".to_string(), "--time".to_string()];
    vec![
        F::EmptyName,
        F::NameHasComma,
        F::NameStartsWithDashes,
        F::HeadingNotLowercase,
        F::HeadingWithoutName,
        F::Replaced,
        F::Unusable(UnusableReason::NoTarget),
        F::Unusable(UnusableReason::UnknownTarget),
        F::Unusable(UnusableReason::NotYetUsable),
        F::Unusable(UnusableReason::NoPoints),
        F::Unusable(UnusableReason::NoUsableNames),
        F::TimeMissing,
        F::UnknownLine,
        F::RepeatedLine,
        F::ExtraFields,
        F::LineInComposite,
        F::UnreadableLine { fallback: None },
        F::UnreadableLine {
            fallback: Some("100%"),
        },
        F::CompositionUnused,
        F::EasingUnused,
        F::SharedNotInfinite,
        F::PointUnreadable,
        F::PointWithoutHead,
        F::PointRepeated,
        F::PointEasingUnreadable,
        F::CompositeCycle(names()),
        F::MissingName(names()),
        F::UnusableName(names()),
        F::EmptyNameField,
        F::OptionUnreadable(options()),
        F::RepeatedOption(options()),
        F::UnknownOption(options()),
        F::OptionBeforeKeyframe(options()),
        F::OptionNotOverridable(options()),
        F::OptionInCoordinates,
        F::NamelessKeyframe,
        F::EmptyElementName,
        F::ReservedName,
        F::SharedPlayOptions(names()),
        F::OnBalloon,
        F::NoPattern,
        F::RowNotLowercase,
        F::TooManyApplied,
        F::AppliedTwice(names()),
        F::OriginOverridden,
        F::NameTaken("腕".to_string()),
        F::NameSharedWithAnimation("腕".to_string()),
    ]
}

#[test]
fn every_fault_has_its_own_wording_that_names_the_row() {
    let mut seen = HashSet::new();
    for fault in every_fault() {
        let text = message(fault.clone(), None);
        assert!(
            text.starts_with(
                "shell: surfaces.txt の 12 行目（ブレス `keyframe.hop1`）の `tiem,600ms` は"
            ),
            "{fault:?}: {text}"
        );
        assert!(text.contains("ので"), "{fault:?}: {text}");
        assert!(seen.insert(text), "{fault:?} の文言がほかと同じ");
    }
}

#[test]
fn fallback_value_and_names_are_written() {
    let fallback = KeyframeFault::UnreadableLine {
        fallback: Some("100%"),
    };
    assert!(message(fallback, None).contains("`100%`"));
    for fault in every_fault() {
        let text = message(fault.clone(), None);
        match fault {
            KeyframeFault::CompositeCycle(_)
            | KeyframeFault::MissingName(_)
            | KeyframeFault::UnusableName(_)
            | KeyframeFault::SharedPlayOptions(_)
            | KeyframeFault::AppliedTwice(_) => {
                assert!(text.contains("`腕`・`足`"), "{text}")
            }
            KeyframeFault::NameTaken(_) | KeyframeFault::NameSharedWithAnimation(_) => {
                assert!(text.contains("`腕`"), "{text}")
            }
            KeyframeFault::OptionUnreadable(_)
            | KeyframeFault::RepeatedOption(_)
            | KeyframeFault::UnknownOption(_)
            | KeyframeFault::OptionBeforeKeyframe(_)
            | KeyframeFault::OptionNotOverridable(_) => {
                assert!(text.contains("`--delay`・`--time`"), "{text}")
            }
            _ => {}
        }
    }
}

#[test]
fn surfaces_are_appended_with_the_callers_spelling() {
    let base = "shell: surfaces.txt の 12 行目（ブレス `keyframe.hop1`）の `tiem,600ms` は固有名 `腕` を先の行が使っているのでこの element には固有名を付けません";
    let fault = || KeyframeFault::NameTaken("腕".to_string());
    assert_eq!(message(fault(), None), base);
    let one = IssueSurfaces {
        first: 10,
        count: 1,
    };
    assert_eq!(
        message(fault(), Some(one)),
        format!("{base}（サーフェス 10）")
    );
    let hundred = IssueSurfaces {
        first: 0,
        count: 100,
    };
    assert_eq!(
        message(fault(), Some(hundred)),
        format!("{base}（サーフェス 0 ほか 99 個）")
    );
    assert_eq!(
        issue(fault(), Some(one)).message_in("surfaces.txt", |id| format!("相手:{id}")),
        format!("{base}（サーフェス 相手:10）")
    );
}

#[test]
fn wording_fits_rows_without_a_written_option() {
    let head = "shell: surfaces.txt の 12 行目（ブレス `keyframe.hop1`）の `tiem,600ms` は";
    assert_eq!(
        message(KeyframeFault::RowNotLowercase, None),
        format!("{head}行の頭に大文字があるのでこの行を使いません。小文字で書いてください")
    );
    assert_eq!(
        message(KeyframeFault::NamelessKeyframe, None),
        format!(
            "{head}`keyframe` か `--keyframe` の後ろに名前が無いのでその `keyframe` を、次の `--keyframe` までの再生のオプションごと無視します"
        )
    );
}
