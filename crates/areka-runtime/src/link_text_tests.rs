use areka_emo_text::actor::{ChoiceHitRow, HitRectPx};
use areka_emo_text::state::SpanKind::{self, Anchor, Choice};

use super::{copy_candidates, link_targets};

fn targets(kind: SpanKind, id: &str, references: &[&str]) -> Vec<String> {
    let references: Vec<String> = references.iter().map(|s| s.to_string()).collect();
    link_targets(kind, id, &references)
}

fn candidates(kind: SpanKind, label: &str, id: &str, references: &[&str]) -> Vec<String> {
    copy_candidates(&ChoiceHitRow {
        kind,
        ordinal: 0,
        id: id.to_owned(),
        label: label.to_owned(),
        references: references.iter().map(|s| s.to_string()).collect(),
        rect: HitRectPx {
            left: 0.0,
            top: 0.0,
            right: 10.0,
            bottom: 10.0,
        },
    })
}

const NONE: [&str; 0] = [];

#[test]
fn script_choice_gives_its_open_target() {
    assert_eq!(
        candidates(
            Choice,
            "公式サイト",
            r"script:\j[https://example.com/]",
            &[]
        ),
        ["https://example.com/"]
    );
}

#[test]
fn script_choice_gives_every_open_target_in_order() {
    assert_eq!(
        candidates(
            Choice,
            "資料",
            r"script:\j[https://a.example/]\![open,file,manual.pdf]",
            &[]
        ),
        ["https://a.example/", "manual.pdf"]
    );
}

#[test]
fn anchor_gives_the_url_in_its_references() {
    assert_eq!(
        candidates(Anchor, "example.com", "OnURL", &["https://example.com/"]),
        ["https://example.com/"]
    );
}

#[test]
fn link_without_target_gives_its_label() {
    assert_eq!(
        candidates(Choice, "今日の天気", "OnWeather", &["tokyo"]),
        ["今日の天気"]
    );
    assert_eq!(targets(Choice, "OnWeather", &["tokyo"]), NONE);
}

#[test]
fn url_values_are_taken_from_id_then_references_ignoring_prefix_case() {
    for kind in [Choice, Anchor] {
        assert_eq!(
            targets(
                kind,
                "HTTP://A.example/",
                &[
                    "x",
                    "hTTps://b.example/",
                    "File:///C:/メモ.txt",
                    "MailTo:c@d.e",
                    " http://space.example/",
                    "ftp://e.example/",
                    "httpsとは",
                    "file://server/x",
                ]
            ),
            [
                "HTTP://A.example/",
                "hTTps://b.example/",
                "File:///C:/メモ.txt",
                "MailTo:c@d.e",
            ]
        );
    }
}

#[test]
fn script_targets_hide_url_references() {
    assert_eq!(
        targets(
            Choice,
            r"script:\j[https://a.example/]",
            &["https://b.example/"]
        ),
        ["https://a.example/"]
    );
}

#[test]
fn script_without_open_target_falls_to_references_then_label() {
    let id = r"script:\0こんにちは\j[nope]\![open,browser]\![open,readme]\e";
    assert_eq!(
        targets(Choice, id, &["https://b.example/"]),
        ["https://b.example/"]
    );
    assert_eq!(candidates(Choice, "題", id, &[]), ["題"]);
}

#[test]
fn script_prefix_is_case_sensitive_like_selection() {
    let id = r"Script:\j[https://a.example/]";
    assert_eq!(targets(Choice, id, &[]), NONE);
}

#[test]
fn targets_keep_the_written_spelling() {
    assert_eq!(
        targets(
            Choice,
            concat!(
                r"script:\![open,file,..\a.txt]\![open,explorer,%APPDATA%\x]",
                r"\![open,mailer,a@b.c]\j[file:///descript.txt]\![open,editor,x.txt,3]"
            ),
            &[]
        ),
        [
            r"..\a.txt",
            r"%APPDATA%\x",
            "a@b.c",
            "file:///descript.txt",
            "x.txt",
        ]
    );
}

#[test]
fn same_spelling_appears_once_at_its_first_place() {
    assert_eq!(
        targets(
            Choice,
            concat!(
                r"script:\j[https://a/]\![open,file,b.txt]",
                r"\![open,browser,https://a/]\j[HTTPS://a/]"
            ),
            &[]
        ),
        ["https://a/", "b.txt", "HTTPS://a/"]
    );
    assert_eq!(
        targets(
            Anchor,
            "https://a/",
            &["https://b/", "https://a/", "https://b/", "https://A/"]
        ),
        ["https://a/", "https://b/", "https://A/"]
    );
}

#[test]
fn only_folders_opened_by_name_are_dropped() {
    assert_eq!(
        targets(
            Choice,
            concat!(
                r"script:\![open,explorer,ghost,emo2]\![open,explorer,balloon,b]",
                r"\![open,explorer,C:\x]\![open,explorer,shell,master]"
            ),
            &[]
        ),
        [r"C:\x"]
    );
}

#[test]
fn dropped_folders_fall_to_references_then_label() {
    for store in ["ghost", "balloon", "shell"] {
        let id = format!(r"script:\![open,explorer,{store},emo2]");
        assert_eq!(
            candidates(Choice, "題", &id, &["https://b.example/"]),
            ["https://b.example/"],
            "{store}"
        );
        assert_eq!(candidates(Choice, "題", &id, &[]), ["題"], "{store}");
    }
}

#[test]
fn anchor_script_is_not_read() {
    let id = r"script:\j[https://a.example/]";
    assert_eq!(candidates(Anchor, "題", id, &[]), ["題"]);
    assert_eq!(
        candidates(Anchor, "題", id, &["https://b.example/"]),
        ["https://b.example/"]
    );
}

#[test]
fn blank_label_gives_no_candidate_and_other_labels_are_untouched() {
    for kind in [Choice, Anchor] {
        for blank in ["", " ", "　", " \t\r\n　"] {
            assert_eq!(candidates(kind, blank, "OnX", &[]), NONE, "{blank:?}");
            assert_eq!(
                candidates(kind, blank, "https://a/", &[]),
                ["https://a/"],
                "{blank:?}"
            );
        }
        assert_eq!(candidates(kind, " 題\n　", "OnX", &[]), [" 題\n　"]);
    }
}

/// 範囲の選択肢（`\__q`）は `Choice` の行で届き、行をまたぐと同じ範囲の行が複数になる。
#[test]
fn range_choice_rows_give_the_same_candidates_as_a_plain_choice() {
    for (id, references) in [
        (r"script:\j[https://a.example/]", vec![]),
        ("OnX", vec!["https://b.example/".to_owned()]),
        ("OnX", vec!["tokyo".to_owned()]),
    ] {
        let plain: Vec<&str> = references.iter().map(String::as_str).collect();
        let expected = candidates(Choice, "一行目二行目", id, &plain);
        for top in [0.0, 20.0] {
            let row = ChoiceHitRow {
                kind: Choice,
                ordinal: 3,
                id: id.to_owned(),
                label: "一行目二行目".to_owned(),
                references: references.clone(),
                rect: HitRectPx {
                    left: 5.0,
                    top,
                    right: 50.0,
                    bottom: top + 20.0,
                },
            };
            assert_eq!(copy_candidates(&row), expected, "{id}");
        }
    }
}

#[test]
fn odd_input_does_not_panic() {
    for s in [
        "",
        "あいうえお",
        "httpあ",
        "https:/／",
        "mailtoあ",
        "script:",
        r"script:\",
        r"script:\j[",
        r"script:\![open,explorer,",
        "script:\u{0}\u{FFFF}",
    ] {
        for kind in [Choice, Anchor] {
            assert_eq!(targets(kind, s, &[s]), NONE, "{s:?}");
        }
    }
}
