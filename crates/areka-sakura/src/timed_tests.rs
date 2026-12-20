//! `timed_directive_of` の檻。

use super::*;
use areka_parsers::sakura::{Instruction, parse};

fn read(name: &str, args: &[&str]) -> TimedTiming {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    timed_directive_of(name, &args).expect("timed directive")
}

fn ms(n: u64) -> TimeSpan {
    TimeSpan::try_from_millis(n).unwrap()
}

fn css(text: &str) -> EasingChoice {
    EasingChoice::Css(text.parse().unwrap())
}

#[test]
fn only_the_timed_directives_are_read() {
    let none = |name: &str, args: &[&str]| {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        timed_directive_of(name, &args)
    };
    assert_eq!(none("set", &["zorder", "1", "0"]), None);
    assert_eq!(none("set", &[]), None);
    assert_eq!(none("raise", &["OnTest"]), None);
    assert_eq!(read("move", &[]).kind, TimedKind::Move);
    assert_eq!(read("moveasync", &["10", "20"]).kind, TimedKind::MoveAsync);
    assert_eq!(read("set", &["scaling", "50"]).kind, TimedKind::SetScaling);
    assert_eq!(read("set", &["alpha", "50"]).kind, TimedKind::SetAlpha);
}

#[test]
fn moveasync_cancel_has_no_time_and_no_event() {
    let t = read("moveasync", &["cancel"]);
    assert_eq!(t.kind, TimedKind::MoveCancel);
    assert_eq!(t.duration, TimeSpan::ZERO);
    assert_eq!(t.event, None);
    assert_eq!(t.script_wait(), TimeSpan::ZERO);
    assert!(!t.holds_for_release());
}

#[test]
fn move_time_from_named_and_from_the_third_positional_field() {
    assert_eq!(read("move", &["--X=10", "--time=500"]).duration, ms(500));
    assert_eq!(read("move", &["--TIME=500"]).duration, ms(500));
    assert_eq!(read("move", &["10", "20", "500"]).duration, ms(500));
    assert_eq!(read("move", &["10", "20"]).duration, TimeSpan::ZERO);
    assert_eq!(read("moveasync", &["10", "20", "700"]).duration, ms(700));
    assert!(read("move", &["10", "20", "500"]).notes.is_empty());
}

#[test]
fn move_with_any_named_arg_does_not_read_positional_fields() {
    let t = read("move", &["10", "20", "500", "--easing=ease"]);
    assert_eq!(t.duration, TimeSpan::ZERO);
    assert!(t.notes.is_empty());
}

#[test]
fn move_negative_or_unreadable_time_is_zero_with_a_note() {
    for token in ["-100", "abc", "1.5"] {
        let t = read("move", &[&format!("--time={token}")]);
        assert_eq!(t.duration, TimeSpan::ZERO, "{token}");
        assert_eq!(
            t.notes,
            vec![TimedNote::UnparsableDuration {
                token: token.to_string()
            }]
        );
    }
    let t = read("move", &["10", "20", "-1"]);
    assert_eq!(t.duration, TimeSpan::ZERO);
    assert_eq!(
        t.notes,
        vec![TimedNote::UnparsableDuration { token: "-1".into() }]
    );
}

#[test]
fn set_alpha_time_is_the_second_positional_field_or_named() {
    assert_eq!(read("set", &["alpha", "30", "3000"]).duration, ms(3000));
    assert_eq!(
        read("set", &["alpha", "30", "--time=3000"]).duration,
        ms(3000)
    );
    assert_eq!(read("set", &["alpha", "30"]).duration, TimeSpan::ZERO);
}

#[test]
fn set_scaling_time_is_the_third_field_of_the_two_value_form() {
    assert_eq!(
        read("set", &["scaling", "50", "80", "1000"]).duration,
        ms(1000)
    );
    assert_eq!(
        read("set", &["scaling", "50", "80"]).duration,
        TimeSpan::ZERO
    );
    assert_eq!(read("set", &["scaling", "50"]).duration, TimeSpan::ZERO);
    assert_eq!(
        read("set", &["scaling", "50", "--time=1000"]).duration,
        ms(1000)
    );
    assert_eq!(
        read("set", &["scaling", "50", "80", "--time=1000"]).duration,
        ms(1000)
    );
}

#[test]
fn named_time_wins_over_positional_with_a_note() {
    let t = read("set", &["alpha", "30", "100", "--time=200"]);
    assert_eq!(t.duration, ms(200));
    assert_eq!(
        t.notes,
        vec![TimedNote::DuplicateTime {
            named: "200".into(),
            positional: "100".into()
        }]
    );
    let t = read("set", &["scaling", "50", "60", "100", "--time=200"]);
    assert_eq!(t.duration, ms(200));
    assert_eq!(t.notes.len(), 1);
}

#[test]
fn set_negative_time_is_zero_without_a_note() {
    let t = read("set", &["alpha", "30", "-500", "--wait"]);
    assert_eq!(t.duration, TimeSpan::ZERO);
    assert!(t.notes.is_empty());
    let t = read("set", &["scaling", "50", "--time=-1"]);
    assert_eq!(t.duration, TimeSpan::ZERO);
    assert!(t.notes.is_empty());
}

#[test]
fn set_unreadable_time_is_zero_with_a_note() {
    let t = read("set", &["alpha", "30", "soon"]);
    assert_eq!(t.duration, TimeSpan::ZERO);
    assert_eq!(
        t.notes,
        vec![TimedNote::UnparsableDuration {
            token: "soon".into()
        }]
    );
}

#[test]
fn script_wait_is_positive_only_for_timed_move_and_timed_set_with_wait() {
    assert_eq!(read("move", &["--time=500"]).script_wait(), ms(500));
    assert_eq!(
        read("move", &["10", "20", "0"]).script_wait(),
        TimeSpan::ZERO
    );
    assert_eq!(
        read("moveasync", &["--time=500"]).script_wait(),
        TimeSpan::ZERO
    );
    assert_eq!(
        read("set", &["alpha", "30", "500", "--wait"]).script_wait(),
        ms(500)
    );
    assert_eq!(
        read("set", &["alpha", "30", "500"]).script_wait(),
        TimeSpan::ZERO
    );
    assert_eq!(
        read("set", &["scaling", "50", "--time=500", "--WAIT"]).script_wait(),
        ms(500)
    );
    assert_eq!(
        read("set", &["scaling", "50", "--time=500"]).script_wait(),
        TimeSpan::ZERO
    );
    assert_eq!(
        read("set", &["scaling", "50", "--wait"]).script_wait(),
        TimeSpan::ZERO
    );
    assert!(read("set", &["alpha", "30", "--wait"]).wait_flag);
}

#[test]
fn easing_defaults_to_linear() {
    assert_eq!(read("move", &["--time=500"]).easing, EasingChoice::Linear);
    assert_eq!(
        read("set", &["alpha", "30", "500"]).easing,
        EasingChoice::Linear
    );
}

#[test]
fn easing_reads_the_eight_css_forms_on_every_timed_directive() {
    let forms = [
        "linear",
        "ease",
        "ease-in",
        "ease-out",
        "ease-in-out",
        "cubic-bezier(0.2,0,0,1)",
        "steps(4,jump-end)",
        "linear(0,0.25 75%,1)",
    ];
    for form in forms {
        let arg = format!("--easing={form}");
        for (name, args) in [
            ("move", vec!["--time=500", arg.as_str()]),
            ("moveasync", vec!["--time=500", arg.as_str()]),
            ("set", vec!["alpha", "30", "500", arg.as_str()]),
            ("set", vec!["scaling", "50", "500", arg.as_str()]),
        ] {
            let t = read(name, &args);
            assert_eq!(t.easing, css(form), "{name} {form}");
            assert!(t.notes.is_empty(), "{name} {form}");
        }
    }
}

#[test]
fn unreadable_easing_is_linear_with_the_value_and_position() {
    let t = read("move", &["--time=500", "--easing=cubic-bezier(0.2,0"]);
    assert_eq!(t.easing, EasingChoice::Linear);
    let expected = "cubic-bezier(0.2,0"
        .parse::<CssEasing>()
        .unwrap_err()
        .position;
    assert_eq!(
        t.notes,
        vec![TimedNote::UnreadableEasing {
            value: "cubic-bezier(0.2,0".into(),
            position: expected
        }]
    );
    let t = read("set", &["alpha", "30", "500", "--easing=bounce"]);
    assert_eq!(t.easing, EasingChoice::Linear);
    assert_eq!(
        t.notes,
        vec![TimedNote::UnreadableEasing {
            value: "bounce".into(),
            position: 0
        }]
    );
}

#[test]
fn ease_maps_the_four_canonical_words_on_move_only() {
    for (word, form) in [
        ("linear", "linear"),
        ("in", "ease-in"),
        ("out", "ease-out"),
        ("inout", "ease-in-out"),
    ] {
        let arg = format!("--ease={word}");
        assert_eq!(read("move", &["--time=500", &arg]).easing, css(form));
        assert_eq!(read("moveasync", &["--time=500", &arg]).easing, css(form));
        assert_eq!(
            read("set", &["alpha", "30", "500", &arg]).easing,
            EasingChoice::Linear
        );
    }
}

#[test]
fn unknown_ease_word_is_linear_with_a_note() {
    let t = read("move", &["--time=500", "--ease=bounce"]);
    assert_eq!(t.easing, EasingChoice::Linear);
    assert_eq!(
        t.notes,
        vec![TimedNote::UnknownEase {
            value: "bounce".into()
        }]
    );
}

#[test]
fn easing_wins_over_ease_with_a_note() {
    let t = read("move", &["--time=500", "--ease=in", "--easing=ease-out"]);
    assert_eq!(t.easing, css("ease-out"));
    assert_eq!(
        t.notes,
        vec![TimedNote::EaseOverridden {
            ease: "in".into(),
            easing: "ease-out".into()
        }]
    );
}

#[test]
fn event_and_async_name_the_notice_on_move_only() {
    let t = read("move", &["--time=500", "--event=OnArrived"]);
    assert_eq!(t.event.as_deref(), Some("OnArrived"));
    assert!(t.holds_for_release());

    let t = read("move", &["--async=seat"]);
    assert_eq!(t.event.as_deref(), Some("seat"));
    assert!(t.holds_for_release());

    let t = read("moveasync", &["--time=500", "--event=seat"]);
    assert_eq!(t.event.as_deref(), Some("seat"));
    assert!(!t.holds_for_release());

    let t = read("move", &["--time=500", "--event="]);
    assert_eq!(t.event, None);
    assert!(!t.holds_for_release());

    assert_eq!(
        read("set", &["alpha", "30", "500", "--event=seat"]).event,
        None
    );
}

fn generic_args(script: &str) -> (String, Vec<String>) {
    parse(script)
        .into_iter()
        .find_map(|i| match i {
            Instruction::GenericCommand { name, raw_args } => Some((name, raw_args)),
            _ => None,
        })
        .expect("generic command")
}

#[test]
fn double_quoted_args_keep_their_commas() {
    let (name, args) =
        generic_args(r#"\![move,--X=10,--time=500,"--easing=cubic-bezier(0.2,0,0,1)"]"#);
    let t = timed_directive_of(&name, &args).unwrap();
    assert_eq!(t.duration, ms(500));
    assert_eq!(t.easing, css("cubic-bezier(0.2,0,0,1)"));
    assert!(t.notes.is_empty());

    let (name, args) = generic_args(r#"\![set,alpha,30,500,"--easing=steps(4,jump-end)",--wait]"#);
    let t = timed_directive_of(&name, &args).unwrap();
    assert_eq!(t.script_wait(), ms(500));
    assert_eq!(t.easing, css("steps(4,jump-end)"));
}
