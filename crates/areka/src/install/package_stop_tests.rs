//! パッケージの途中で口が閉じたときのテスト。
//!
//! 閉じる場所ごとに、残る中身・送るイベント・記録・画面を見る。

use log_capture_kit::CapturedEvent;
use sample_ghost_kit::NarBuilder;
use tracing::Level;

use super::package_test_support::{
    notices, one, package_nar, run, run_package, steps, with_balloon, with_ghost, with_shell,
};
use crate::install::ends::{ArchiveEnd, Completion};
use crate::install::procedure::Raised;
use crate::install::procedure::procedure_test_support::{
    ARCHIVE, FakePorts, OverwriteScript, RUNNING, balloon_nar, run_many, with_terms,
};
use crate::session_tests::events_named;
use areka_session::alert::YesNo;

/// 中身 a（ゴースト）が入った後に、中身 b の途中か締めで口が閉じる場面。
struct Stop {
    place: &'static str,
    set: fn(&mut FakePorts),
    b: fn(NarBuilder) -> NarBuilder,
    /// b の後に、扱われないはずのバルーン c を置くか。
    c: bool,
    /// `OnInstallBegin` の後に送ったイベント。
    raised: &'static [&'static str],
    unhandled: &'static str,
    missed: &'static str,
    /// 警告の本文の、入った物より後。
    told: &'static str,
}

fn balloon_with_terms(nar: NarBuilder) -> NarBuilder {
    with_balloon(nar, "b", "square")
        .file("b/terms.txt", b"terms")
        .done()
}

const STOPS: [Stop; 5] = [
    Stop {
        place: "素性",
        set: |ports| ports.gone_after_record = true,
        b: |nar| with_balloon(nar, "b", "square"),
        c: true,
        raised: &[],
        unhandled: r#"["b", "c"]"#,
        missed: "[]",
        told: "途中でやめたため、入れなかった物: b\n途中でやめたため、入れなかった物: c",
    },
    Stop {
        place: "受諾の知らせ",
        set: |ports| {
            ports.replies.insert("OnGhostTermsAccept", Raised::Closed);
        },
        b: balloon_with_terms,
        c: true,
        raised: &["OnGhostTermsAccept"],
        unhandled: r#"["b", "c"]"#,
        missed: "[]",
        told: "途中でやめたため、入れなかった物: b\n途中でやめたため、入れなかった物: c",
    },
    Stop {
        place: "拒否の知らせ",
        set: |ports| {
            ports.terms_answer = YesNo::No;
            ports.replies.insert("OnGhostTermsDecline", Raised::Closed);
        },
        b: balloon_with_terms,
        c: true,
        raised: &["OnGhostTermsDecline"],
        unhandled: r#"["c"]"#,
        missed: r#"[("b", "declined")]"#,
        told: "入らなかった物: square（b）— 利用条件が受け入れられなかったため\n\
               途中でやめたため、入れなかった物: c",
    },
    Stop {
        place: "展開",
        set: |ports| ports.overwrite = OverwriteScript::Closed,
        b: |nar| with_ghost(nar, "b", RUNNING),
        c: true,
        raised: &[],
        unhandled: r#"["b", "c"]"#,
        missed: "[]",
        told: "途中でやめたため、入れなかった物: b\n途中でやめたため、入れなかった物: c",
    },
    Stop {
        place: "締め",
        set: |ports| {
            ports.replies.insert("OnInstallCompleteEx", Raised::Closed);
        },
        b: |nar| with_shell(nar, "b", "よそ"),
        c: false,
        raised: &["OnInstallCompleteEx"],
        unhandled: "[]",
        missed: r#"[("b", "refused")]"#,
        told: "入らなかった物: きがえ（b）— 今のゴーストに宛てた物ではないため（宛先: よそ）",
    },
];

/// 終わりの記録・終了の問い・画面だけを、起きた順に。
fn closing_order(events: &[CapturedEvent]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|event| event.field_str("event"))
        .filter(|event| {
            [
                "install_package_done",
                "fake_exit_started",
                "fake_warn_package",
            ]
            .contains(event)
        })
        .collect()
}

#[test]
fn closing_midway_keeps_what_went_in_and_warns_only_while_areka_keeps_running() {
    for stop in &STOPS {
        for exit_started in [false, true] {
            let at = format!("{}・終了 {exit_started}", stop.place);
            let mut ports = FakePorts::new();
            ports.exit_started = exit_started;
            (stop.set)(&mut ports);
            let mut nar = (stop.b)(with_ghost(package_nar(&[]), "a", "newbie"));
            if stop.c {
                nar = with_balloon(nar, "c", "round");
            }
            let (end, events) = run_package(&mut ports, nar);

            assert_eq!(end.completion(), Completion::Partial, "{at}");
            assert!(ports.under_root("ghost/newbie").is_dir(), "{at}");
            assert!(!ports.under_root("balloon/square").exists(), "{at}");
            assert!(!ports.under_root("balloon/round").exists(), "{at}");
            let ids = ports.raised_ids();
            assert_eq!(ids[0], "OnInstallBegin", "{at}");
            assert_eq!(&ids[1..], stop.raised, "{at}");
            assert!(!steps(&ports).contains(&"begin c".to_owned()), "{at}");

            let done = one(&events, "install_package_done");
            assert_eq!(done.level, Level::WARN, "{at}");
            assert_eq!(done.field_str("end"), Some("partial"), "{at}");
            assert_eq!(done.field("unhandled"), Some(stop.unhandled), "{at}");
            assert_eq!(done.field("missed"), Some(stop.missed), "{at}");
            assert_eq!(done.field("stopped"), Some("true"), "{at}");

            if exit_started {
                assert_eq!(
                    closing_order(&events),
                    ["install_package_done", "fake_exit_started"],
                    "{at}"
                );
            } else {
                assert_eq!(
                    closing_order(&events),
                    [
                        "install_package_done",
                        "fake_exit_started",
                        "fake_warn_package"
                    ],
                    "{at}"
                );
                assert_eq!(
                    notices(&ports),
                    [format!(
                        "書庫: {ARCHIVE}\n入った物: ゴースト newbie\n{}",
                        stop.told
                    )],
                    "{at}"
                );
            }
        }
    }
}

#[test]
fn an_open_port_warns_after_the_record_without_asking_about_the_exit() {
    let mut ports = FakePorts::new();
    ports.exit_started = true;
    let nar = with_ghost(package_nar(&[]), "a", "newbie");
    let (_, events) = run_package(&mut ports, with_shell(nar, "b", "よそ"));

    assert_eq!(
        closing_order(&events),
        ["install_package_done", "fake_warn_package"]
    );
}

#[test]
fn closing_before_anything_went_in_is_only_recorded() {
    let mut ports = FakePorts::new();
    ports.facts = None;
    let nar = with_ghost(package_nar(&[]), "a", "newbie");
    let (end, events) = run_package(&mut ports, with_balloon(nar, "b", "round"));

    assert_eq!(end.completion(), Completion::None);
    assert_eq!(end.unhandled, ["a", "b"]);
    assert_eq!(
        steps(&ports),
        ["OnInstallBegin", "begin a", "facts", "done"]
    );
    let done = one(&events, "install_package_done");
    assert_eq!(done.field_str("end"), Some("none_installed"));
    assert_eq!(done.field("unhandled"), Some(r#"["a", "b"]"#));
    assert_eq!(done.field("stopped"), Some("true"));
}

#[test]
fn closing_at_the_top_terms_records_every_content_as_unhandled() {
    for (answer, event) in [
        (YesNo::Yes, "OnGhostTermsAccept"),
        (YesNo::No, "OnGhostTermsDecline"),
    ] {
        let mut ports = FakePorts::new();
        ports.terms_answer = answer;
        ports.replies.insert(event, Raised::Closed);
        let nar = with_balloon(with_ghost(package_nar(&[]), "a", "newbie"), "b", "round");
        let (end, events) = run(&mut ports, with_terms(nar));

        assert_eq!(end, ArchiveEnd::Abandoned, "{event}");
        assert_eq!(steps(&ports), ["OnInstallBegin", "ask", event]);
        let done = one(&events, "install_package_done");
        assert_eq!(done.level, Level::WARN, "{event}");
        assert_eq!(done.field_str("end"), Some("none_installed"), "{event}");
        assert_eq!(done.field("unhandled"), Some(r#"["a", "b"]"#), "{event}");
        assert_eq!(done.field("stopped"), Some("true"), "{event}");
    }
}

#[test]
fn archives_after_a_package_closed_midway_are_recorded_and_not_started() {
    let mut ports = FakePorts::new();
    ports.gone_after_record = true;
    let nar = with_ghost(package_nar(&[]), "a", "newbie");
    let package = with_balloon(nar, "b", "square");
    let (ends, events) = run_many(&mut ports, vec![package, balloon_nar()]);

    assert!(
        matches!(ends.as_slice(), [ArchiveEnd::Package(end)] if end.unhandled == ["b"]),
        "{ends:?}"
    );
    assert_eq!(ports.raised_ids(), ["OnInstallBegin"]);
    let abandoned = one(&events, "install_abandoned");
    assert!(
        abandoned
            .field("archive")
            .is_some_and(|archive| archive.ends_with("archive1.nar")),
        "{abandoned:?}"
    );
    assert_eq!(
        abandoned.message(),
        "[install] 前の書庫の途中か締めで口が閉じたので、まだ始めていない書庫を扱いません"
    );
    assert_eq!(events_named(&events, "install_begin").len(), 1);
}
