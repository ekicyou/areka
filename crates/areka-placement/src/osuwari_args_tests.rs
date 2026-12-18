//! お座りのオプションの読み（[`super`]）の檻。

use super::*;

fn parse(tokens: &[&str]) -> (OsuwariSpec, Vec<OsuwariNote>) {
    parse_osuwari_tokens(tokens)
}

fn unreadable(option: &str, value: &str) -> OsuwariNote {
    OsuwariNote {
        option: option.to_string(),
        value: value.to_string(),
        reason: OsuwariNoteReason::UnreadableValue,
    }
}

fn unknown(option: &str, value: &str) -> OsuwariNote {
    OsuwariNote {
        option: option.to_string(),
        value: value.to_string(),
        reason: OsuwariNoteReason::UnknownOption,
    }
}

#[test]
fn no_options_give_canon_defaults() {
    let (spec, notes) = parse(&[]);
    assert!(notes.is_empty());
    assert_eq!(
        spec,
        OsuwariSpec {
            target: OsuwariTarget::Active,
            origin: Origin {
                x: OriginX::Osuwari,
                y: OriginY::Osuwari,
            },
            target_origin: None,
            x: 0,
            y: 0,
            interval_ms: 100,
            xmove: false,
            ymove: false,
            noclip: false,
            area: OsuwariArea::WorkArea,
            side: OsuwariSide::Center,
            margin: Margin {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            zorder: OsuwariZOrder::Front,
        }
    );
}

#[test]
fn reads_each_valued_option() {
    let (spec, notes) = parse(&[
        "--target=fix",
        "--x=-12",
        "--y=34",
        "--interval=250",
        "--area=desktop",
        "--side=bottom",
        "--margin=1_2_3_4",
        "--zorder=back",
    ]);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(spec.target, OsuwariTarget::Fix);
    assert_eq!((spec.x, spec.y), (-12, 34));
    assert_eq!(spec.interval_ms, 250);
    assert_eq!(spec.area, OsuwariArea::Desktop);
    assert_eq!(spec.side, OsuwariSide::Bottom);
    assert_eq!(
        spec.margin,
        Margin {
            left: 1,
            top: 2,
            right: 3,
            bottom: 4,
        }
    );
    assert_eq!(spec.zorder, OsuwariZOrder::Back);
}

#[test]
fn reads_every_side_area_zorder_word() {
    for (word, side) in [
        ("center", OsuwariSide::Center),
        ("top", OsuwariSide::Top),
        ("left", OsuwariSide::Left),
        ("right", OsuwariSide::Right),
        ("bottom", OsuwariSide::Bottom),
    ] {
        assert_eq!(parse(&[&format!("--side={word}")]).0.side, side);
    }
    assert_eq!(parse(&["--area=workarea"]).0.area, OsuwariArea::WorkArea);
    assert_eq!(parse(&["--zorder=front"]).0.zorder, OsuwariZOrder::Front);
}

#[test]
fn reads_target_forms() {
    assert_eq!(parse(&["--target=active"]).0.target, OsuwariTarget::Active);
    assert_eq!(
        parse(&["--target=@メモ帳"]).0.target,
        OsuwariTarget::Title("メモ帳".to_string())
    );
    assert_eq!(
        parse(&["--target=#12345"]).0.target,
        OsuwariTarget::Handle(12345)
    );
    let (spec, notes) = parse(&["--target=#abc", "--target=@"]);
    assert_eq!(spec.target, OsuwariTarget::Active);
    assert_eq!(
        notes,
        vec![unreadable("target", "#abc"), unreadable("target", "@")]
    );
}

#[test]
fn origin_names_are_known_options() {
    let (_, notes) = parse(&["--origin=x", "--target-origin=y"]);
    assert!(
        notes
            .iter()
            .all(|n| n.reason == OsuwariNoteReason::UnreadableValue)
    );
}

#[test]
fn flags_accept_bare_and_true_false_values() {
    let (spec, notes) = parse(&["--xmove", "--ymove=TRUE", "--noclip=1"]);
    assert!(notes.is_empty());
    assert!(spec.xmove && spec.ymove && spec.noclip);

    let (spec, notes) = parse(&["--xmove=false", "--ymove=0", "--noclip=False"]);
    assert!(notes.is_empty());
    assert!(!spec.xmove && !spec.ymove && !spec.noclip);
}

#[test]
fn false_after_true_clears_the_flag() {
    let (spec, _) = parse(&["--xmove", "--xmove=false"]);
    assert!(!spec.xmove);
}

#[test]
fn flag_with_other_value_is_unreadable() {
    let (spec, notes) = parse(&["--noclip=yes"]);
    assert!(!spec.noclip);
    assert_eq!(notes, vec![unreadable("noclip", "yes")]);
}

#[test]
fn interval_below_ten_is_raised_to_ten() {
    assert_eq!(parse(&["--interval=0"]).0.interval_ms, 10);
    assert_eq!(parse(&["--interval=9"]).0.interval_ms, 10);
    assert_eq!(parse(&["--interval=10"]).0.interval_ms, 10);
    assert_eq!(parse(&["--interval=11"]).0.interval_ms, 11);
}

#[test]
fn margin_accepts_space_and_underscore() {
    let expected = Margin {
        left: 5,
        top: -6,
        right: 7,
        bottom: 8,
    };
    assert_eq!(parse(&["--margin=5 -6 7 8"]).0.margin, expected);
    assert_eq!(parse(&["--margin=5_-6_7_8"]).0.margin, expected);
    assert_eq!(parse(&["--margin=5_-6 7_8"]).0.margin, expected);
}

#[test]
fn margin_without_four_integers_is_unreadable() {
    for bad in ["1_2_3", "1_2_3_4_5", "1_2_x_4", ""] {
        let token = format!("--margin={bad}");
        let (spec, notes) = parse(&[&token]);
        assert_eq!(spec.margin, OsuwariSpec::default().margin, "{bad}");
        assert_eq!(notes, vec![unreadable("margin", bad)], "{bad}");
    }
}

#[test]
fn unreadable_values_leave_the_default_and_are_noted() {
    let (spec, notes) = parse(&[
        "--x=abc",
        "--y=1.5",
        "--interval=-5",
        "--area=screen",
        "--side=middle",
        "--zorder=top",
        "--target=window",
        "--x",
    ]);
    assert_eq!(spec, OsuwariSpec::default());
    assert_eq!(
        notes,
        vec![
            unreadable("x", "abc"),
            unreadable("y", "1.5"),
            unreadable("interval", "-5"),
            unreadable("area", "screen"),
            unreadable("side", "middle"),
            unreadable("zorder", "top"),
            unreadable("target", "window"),
            unreadable("x", ""),
        ]
    );
}

#[test]
fn unknown_names_are_noted_and_the_rest_is_read() {
    let (spec, notes) = parse(&["--speed=3", "--x=7", "osuwari", "--Foo"]);
    assert_eq!(spec.x, 7);
    assert_eq!(
        notes,
        vec![
            unknown("speed", "3"),
            unknown("osuwari", ""),
            unknown("Foo", "")
        ]
    );
}

#[test]
fn names_are_case_insensitive_and_last_wins() {
    let (spec, notes) = parse(&["--X=1", "--x=2", "--SIDE=top", "--Side=left", "--XMove"]);
    assert!(notes.is_empty());
    assert_eq!(spec.x, 2);
    assert_eq!(spec.side, OsuwariSide::Left);
    assert!(spec.xmove);
}

#[test]
fn unreadable_later_value_keeps_the_earlier_one() {
    let (spec, notes) = parse(&["--x=3", "--x=bad"]);
    assert_eq!(spec.x, 3);
    assert_eq!(notes, vec![unreadable("x", "bad")]);
}

#[test]
fn empty_tokens_are_skipped() {
    let (spec, notes) = parse(&["", "--x=4", ""]);
    assert!(notes.is_empty());
    assert_eq!(spec.x, 4);
}

#[test]
fn descript_value_reads_after_the_first_item() {
    let (spec, notes) = parse_descript_osuwari("osuwari,--target=fix, --side=bottom ,--xmove");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(spec.target, OsuwariTarget::Fix);
    assert_eq!(spec.side, OsuwariSide::Bottom);
    assert!(spec.xmove);
}

#[test]
fn descript_value_with_only_osuwari_is_default() {
    assert_eq!(
        parse_descript_osuwari("osuwari"),
        (OsuwariSpec::default(), Vec::new())
    );
    assert_eq!(
        parse_descript_osuwari("osuwari,"),
        (OsuwariSpec::default(), Vec::new())
    );
}

#[test]
fn script_tokens_keep_commas_inside_a_quoted_title() {
    let (spec, notes) = parse(&["--target=@a,b,c", "--x=1"]);
    assert!(notes.is_empty());
    assert_eq!(spec.target, OsuwariTarget::Title("a,b,c".to_string()));
    assert_eq!(spec.x, 1);
}

#[test]
fn arbitrary_strings_never_panic() {
    let samples = [
        "--",
        "---",
        "--=",
        "==",
        "--=x",
        "--margin=_ _ _",
        "--interval=99999999999999999999",
        "--x=-2147483649",
        "--target=#-9223372036854775809",
        "--target=@\u{0}",
        "--あ=い",
        "\u{feff}--x=1",
        "--margin=１_２_３_４",
        ",,,",
    ];
    for s in samples {
        let _ = parse(&[s]);
        let _ = parse_descript_osuwari(s);
        let _ = parse_descript_osuwari(&format!("osuwari,{s}"));
    }
    let (spec, _) = parse(&samples);
    assert!(spec.interval_ms >= 10);
}
