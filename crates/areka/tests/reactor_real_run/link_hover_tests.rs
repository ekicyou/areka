//! リンクのツールチップの走りの支度の試験（子を起こさない・常時のテストで走る）。

use areka_parsers::shell::{BoxDefinition, parse_boxes};

use super::*;

/// 箱と台本を、本体が読むのと同じ読み手で読み返す。
#[test]
fn the_sample_shell_gets_one_box_and_the_ghost_gets_the_answer() {
    let sample = sample_ghost_kit::SampleRoot::acquire("emo2").expect("検体 emo2");
    let ghost = sample.root().join(r"ghost\emo2");
    let read = |path: &str| std::fs::read_to_string(ghost.join(path)).unwrap();
    let boxes = parse_boxes(&boxed(&read(r"shell\master\surfaces.txt")));
    let braces: Vec<&str> = boxes
        .iter()
        .filter_map(|b| match b {
            BoxDefinition::Brace(b) => Some(b.name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(braces, ["LinkBox"]);
    let placed: Vec<[&str; 3]> = boxes
        .iter()
        .filter_map(|b| match b {
            BoxDefinition::Surface(s) => Some(&s.elements),
            _ => None,
        })
        .flatten()
        .map(|e| [e.name.as_str(), e.x.as_str(), e.y.as_str()])
        .collect();
    assert_eq!(placed, [["LinkBox", "120", "270"]]);
    assert!(ghost.join(r"shell\master\purple\0\base1.png").is_file());
    let lua = with_link_answers(&read(r"ghost\master\scripts\pasta\shiori\event\boot.lua"));
    assert!(lua.contains(r#"return "ゴーストの答え\\n2 行目" end"#));
    assert_eq!(lua.matches("\nreturn REG").count(), 1);
}

#[test]
fn the_scripts_hold_one_link_that_opens_nothing() {
    assert_eq!(
        CHOICE.script(),
        r"\0\s[1000]\q[公式サイト,OnLinkChoice,https://example.com/choice]\e"
    );
    let anchor = Link {
        in_box: true,
        ..ANCHOR
    };
    assert_eq!(
        anchor.script(),
        r"\0\s[900]\_a[OnLinkAnchor,https://example.com/anchor]公式サイト\_a\e"
    );
    assert!(RAISED.script().ends_with(r"]\_w[8000]\v\_w[6000]\e"));
    assert!(
        BALLOON_HIDDEN
            .script()
            .ends_with(r"]\_w[8000]\b[-1]\_w[3000]\e")
    );
}

#[test]
fn every_answer_field_that_is_not_met_is_a_miss() {
    let mut rec = Records::new("reactor-link-hover-tests", "missed");
    let blanks = "look region=choice blanks_answer=not_met answer=met";
    let whole = "look region=anchor blanks_answer=met answer=not_met";
    for line in [
        "look region=long_url blanks_answer=met answer=met",
        blanks,
        "above answer=unmeasured(no_screen_with_negative_y)",
        whole,
    ] {
        rec.add(line.to_owned());
    }
    assert_eq!(rec.missed(), [blanks, whole]);
}

#[test]
fn without_a_one_line_height_the_lines_are_unmeasured() {
    assert_eq!(lines_unmeasured(&LONG, Some(34)), None);
    assert_eq!(
        lines_unmeasured(&LONG, None).as_deref(),
        Some("lines link=long_url answer=unmeasured(no_one_line_height)")
    );
}

#[test]
fn the_head_lists_only_the_points_of_the_run() {
    let primary = Screen {
        work: [0, 0, 1920, 1040],
        dpi: 96,
        primary: true,
    };
    assert_eq!(
        can_measure(&[primary], None, &["choice", "place_above_the_primary"]),
        [
            "can_measure item=choice yes",
            "can_measure item=place_above_the_primary no(no_screen_with_negative_y)",
        ]
    );
}
