//! パッケージ 1 本の一周のテスト。
//!
//! 偽の口の上で本物の `areka-nar` を走らせ、入る物・イベント・終わり方・記録・警告を見る。

use log_capture_kit::CapturedEvent;
use sample_ghost_kit::{Corrupt, NarBuilder, install_txt};
use tracing::Level;

use super::package_test_support::{
    PACKAGE_NAME, package_nar, with_balloon, with_content, with_ghost, with_shell,
};
use crate::install::ends::{ArchiveEnd, Completion, PackageEnd};
use crate::install::judge::FailureWord;
use crate::install::procedure::Raised;
use crate::install::procedure::procedure_test_support::{
    ARCHIVE, Call, FakePorts, joined, run_one, with_terms,
};
use crate::session_tests::events_named;
use areka_session::alert::YesNo;

fn run(ports: &mut FakePorts, nar: NarBuilder) -> (ArchiveEnd, Vec<CapturedEvent>) {
    let (mut ends, events) = run_one(ports, nar);
    assert_eq!(ends.len(), 1);
    (ends.remove(0), events)
}

fn run_package(ports: &mut FakePorts, nar: NarBuilder) -> (PackageEnd, Vec<CapturedEvent>) {
    match run(ports, nar) {
        (ArchiveEnd::Package(end), events) => (end, events),
        (end, _) => panic!("パッケージとして終わる: {end:?}"),
    }
}

/// 口への呼び出しの種類（イベントは名前）を順に。
fn steps(ports: &FakePorts) -> Vec<String> {
    ports
        .calls
        .iter()
        .map(|call| match call {
            Call::Raise(id, _) => (*id).to_owned(),
            Call::Facts => "facts".to_owned(),
            Call::Ask(_) => "ask".to_owned(),
            Call::Elsewhere(_) => "elsewhere".to_owned(),
            Call::Overwrite(_) => "overwrite".to_owned(),
            Call::Record(record) => format!("record {}", record.folder),
            Call::Warn { .. } => "warn".to_owned(),
            Call::BeginContent { folder, .. } => format!("begin {folder}"),
            Call::ContentsDone => "done".to_owned(),
            Call::WarnPackage { .. } => "warn_package".to_owned(),
            Call::ExitStarted => "exit_started".to_owned(),
        })
        .collect()
}

/// パッケージの警告の本文を順に。
fn notices(ports: &FakePorts) -> Vec<&str> {
    ports
        .calls
        .iter()
        .filter_map(|call| match call {
            Call::WarnPackage { notice, .. } => Some(notice.body.as_str()),
            _ => None,
        })
        .collect()
}

fn one<'a>(events: &'a [CapturedEvent], event: &str) -> &'a CapturedEvent {
    let found = events_named(events, event);
    assert_eq!(found.len(), 1, "{event} は 1 件: {found:?}");
    found[0]
}

#[test]
fn a_ghost_and_a_balloon_go_in_as_one_install() {
    let mut ports = FakePorts::new();
    let nar = with_ghost(
        with_balloon(package_nar(&["bootghost,newbie"]), "b", "round"),
        "a",
        "newbie",
    );
    let (end, events) = run_package(&mut ports, nar);

    assert_eq!(end.completion(), Completion::All);
    assert_eq!(end.name, PACKAGE_NAME);
    assert_eq!(end.bootghost.as_deref(), Some("newbie"));
    assert_eq!(
        steps(&ports),
        [
            "OnInstallBegin",
            "begin a",
            "facts",
            "elsewhere",
            "record newbie",
            "begin b",
            "facts",
            "elsewhere",
            "record round",
            "done",
            "OnInstallCompleteEx",
            "OnInstallComplete",
        ]
    );
    let Some(Call::BeginContent { archive, .. }) = ports.calls.get(1) else {
        panic!("始まりの次に中身を扱い始める");
    };
    let ghost = ports.under_root("ghost/newbie");
    let balloon = ports.under_root("balloon/round");
    assert_eq!(
        ports.raised()[1].1,
        [
            joined(&["package", "ghost", "balloon"]),
            joined(&[PACKAGE_NAME, "newbie", "round"]),
            joined(&[
                &archive.display().to_string(),
                &ghost.display().to_string(),
                &balloon.display().to_string(),
            ]),
        ]
    );
    assert!(ghost.join("ghost/master/descript.txt").is_file());
    assert!(balloon.join("descript.txt").is_file());

    let archive = archive.display().to_string();
    let opened = one(&events, "install_package_opened");
    assert_eq!(opened.level, Level::INFO);
    assert_eq!(opened.field("archive"), Some(archive.as_str()));
    assert_eq!(opened.field_str("name"), Some(PACKAGE_NAME));
    assert_eq!(opened.field("contents"), Some(r#"["a", "b"]"#));
    assert_eq!(opened.field("skipped_folders"), Some("[]"));
    assert_eq!(opened.field_str("bootghost"), Some("newbie"));

    let done = one(&events, "install_package_done");
    assert_eq!(done.level, Level::INFO);
    assert_eq!(done.field("archive"), Some(archive.as_str()));
    assert_eq!(done.field_str("name"), Some(PACKAGE_NAME));
    assert_eq!(done.field_str("end"), Some("installed"));
    assert_eq!(
        done.field("installed"),
        Some(
            format!(
                "{:?}",
                [
                    ("a", [ghost.display().to_string()]),
                    ("b", [balloon.display().to_string()]),
                ]
            )
            .as_str()
        )
    );
    for empty in ["missed", "unhandled", "skipped_folders"] {
        assert_eq!(done.field(empty), Some("[]"), "{empty}");
    }
    assert_eq!(done.field("stopped"), Some("false"));
}

#[test]
fn a_refused_content_leaves_the_rest_installed_and_is_listed_in_one_warning() {
    let mut ports = FakePorts::new();
    let nar = with_ghost(package_nar(&[]), "a", "newbie");
    let nar = with_shell(nar, "b", "よそ");
    let nar = with_balloon(nar, "c", "round");
    let (end, events) = run_package(&mut ports, nar);

    assert_eq!(end.completion(), Completion::Partial);
    assert!(ports.under_root("ghost/newbie").is_dir());
    assert!(ports.under_root("balloon/round").is_dir());
    assert_eq!(
        ports.raised_ids(),
        ["OnInstallBegin", "OnInstallCompleteEx", "OnInstallComplete"]
    );
    assert_eq!(steps(&ports).last().unwrap(), "warn_package");
    assert_eq!(
        notices(&ports),
        [format!(
            "書庫: {ARCHIVE}\n入った物: ゴースト newbie\n入った物: バルーン round\n\
             入らなかった物: きがえ（b）— 今のゴーストに宛てた物ではないため（宛先: よそ）"
        )]
    );
    let done = one(&events, "install_package_done");
    assert_eq!(done.level, Level::WARN);
    assert_eq!(done.field_str("end"), Some("partial"));
    assert_eq!(done.field("missed"), Some(r#"[("b", "refused")]"#));
}

#[test]
fn unreadable_contents_are_failures_told_once_and_recorded_with_their_own_reasons() {
    let mut ports = FakePorts::new();
    let nar = with_content(
        package_nar(&[]),
        "a",
        &["type,plugin", "name,p", "directory,p"],
    );
    let nar = with_content(nar, "b", &["name,x", "directory,x"]);
    let (end, events) = run_package(&mut ports, nar);

    assert_eq!(end.completion(), Completion::None);
    assert_eq!(
        ports.raised(),
        [
            ("OnInstallBegin", Vec::new()),
            ("OnInstallFailure", vec!["unsupported".to_owned()]),
        ]
    );
    assert_eq!(notices(&ports), Vec::<&str>::new());
    let failed: Vec<_> = events_named(&events, "install_failed")
        .into_iter()
        .map(|event| (event.field_str("content"), event.field_str("word")))
        .collect();
    assert_eq!(
        failed,
        [
            (Some("a"), Some("unsupported")),
            (Some("b"), Some("invalid type")),
        ]
    );
    let done = one(&events, "install_package_done");
    assert_eq!(done.level, Level::WARN);
    assert_eq!(done.field_str("end"), Some("none_installed"));
    assert_eq!(
        done.field("missed"),
        Some(r#"[("a", "unsupported"), ("b", "invalid type")]"#)
    );
}

#[test]
fn a_refusal_is_told_before_a_later_failure_when_nothing_went_in() {
    let mut ports = FakePorts::new();
    let nar = with_shell(package_nar(&[]), "a", "よそ");
    let nar = with_content(nar, "b", &["type,plugin", "name,p", "directory,p"]);
    run_package(&mut ports, nar);

    assert_eq!(
        ports.raised(),
        [
            ("OnInstallBegin", Vec::new()),
            (
                "OnInstallRefuse",
                vec![
                    "よそ".to_owned(),
                    "package".to_owned(),
                    PACKAGE_NAME.to_owned()
                ]
            ),
        ]
    );
}

#[test]
fn a_folder_without_install_txt_is_warned_but_not_counted_as_missed() {
    let mut ports = FakePorts::new();
    let nar = with_ghost(package_nar(&[]), "a", "newbie")
        .file("docs/readme.txt", b"hello")
        .done();
    let (end, events) = run_package(&mut ports, nar);

    assert_eq!(end.completion(), Completion::All);
    assert_eq!(
        notices(&ports),
        [format!(
            "書庫: {ARCHIVE}\n入った物: ゴースト newbie\n\
             install.txt が無いため、飛ばしたフォルダ: docs"
        )]
    );
    let done = one(&events, "install_package_done");
    assert_eq!(done.level, Level::WARN);
    assert_eq!(done.field_str("end"), Some("installed"));
    assert_eq!(done.field("skipped_folders"), Some(r#"["docs"]"#));
}

#[test]
fn accepted_top_terms_are_asked_once_before_the_first_content() {
    let mut ports = FakePorts::new();
    let nar = with_balloon(with_ghost(package_nar(&[]), "a", "newbie"), "b", "round");
    let (end, events) = run_package(&mut ports, with_terms(nar));

    assert_eq!(end.completion(), Completion::All);
    let steps = steps(&ports);
    assert_eq!(
        steps[..4],
        ["OnInstallBegin", "ask", "OnGhostTermsAccept", "begin a"]
    );
    assert_eq!(steps.iter().filter(|step| *step == "ask").count(), 1);
    assert_eq!(one(&events, "install_terms").field("content"), None);
}

#[test]
fn declined_top_terms_install_nothing() {
    let mut ports = FakePorts::new();
    ports.terms_answer = YesNo::No;
    let nar = with_balloon(with_ghost(package_nar(&[]), "a", "newbie"), "b", "round");
    let (end, events) = run(&mut ports, with_terms(nar));

    assert_eq!(end, ArchiveEnd::Declined);
    assert_eq!(
        steps(&ports),
        ["OnInstallBegin", "ask", "OnGhostTermsDecline"]
    );
    let done = one(&events, "install_package_done");
    assert_eq!(done.level, Level::WARN);
    assert_eq!(done.field_str("end"), Some("none_installed"));
    assert_eq!(done.field("unhandled"), Some(r#"["a", "b"]"#));
}

#[test]
fn declined_content_terms_are_told_at_once_and_skip_only_that_content() {
    let mut ports = FakePorts::new();
    ports.terms_answer = YesNo::No;
    let nar = with_ghost(package_nar(&[]), "a", "newbie")
        .file("a/terms.txt", b"charset,UTF-8\r\nterms body\r\n")
        .done();
    let (end, events) = run_package(&mut ports, with_balloon(nar, "b", "round"));

    assert_eq!(end.completion(), Completion::Partial);
    assert!(!ports.under_root("ghost/newbie").exists());
    assert!(ports.under_root("balloon/round").is_dir());
    assert_eq!(
        steps(&ports),
        [
            "OnInstallBegin",
            "begin a",
            "facts",
            "ask",
            "OnGhostTermsDecline",
            "begin b",
            "facts",
            "elsewhere",
            "record round",
            "done",
            "OnInstallCompleteEx",
            "OnInstallComplete",
            "warn_package",
        ]
    );
    let done = one(&events, "install_package_done");
    assert_eq!(done.field("missed"), Some(r#"[("a", "declined")]"#));
}

#[test]
fn a_package_refused_while_opening_sends_one_failure() {
    let nameless = NarBuilder::new()
        .file(
            "install.txt",
            &install_txt(&["charset,UTF-8", "type,package"]),
        )
        .done();
    let empty = package_nar(&[]).file("docs/readme.txt", b"hello").done();
    let broken = with_ghost(package_nar(&[]), "a", "newbie")
        .file("b/broken.txt", b"broken")
        .corrupt(Corrupt::Crc)
        .done();
    for (nar, word) in [
        (
            with_ghost(nameless, "a", "newbie"),
            FailureWord::InvalidType,
        ),
        (empty, FailureWord::Unsupported),
        (broken, FailureWord::Extraction),
    ] {
        let mut ports = FakePorts::new();
        let (end, events) = run(&mut ports, nar);

        assert_eq!(end, ArchiveEnd::Failed(word));
        assert_eq!(
            ports.raised(),
            [
                ("OnInstallBegin", Vec::new()),
                ("OnInstallFailure", vec![word.as_ref_str().to_owned()]),
            ]
        );
        assert_eq!(steps(&ports).len(), 2, "中身を扱い始めない: {word:?}");
        assert!(!ports.under_root("ghost/newbie").exists());
        assert!(events_named(&events, "install_package_opened").is_empty());
    }
}

#[test]
fn a_port_closed_midway_gets_no_more_events() {
    let mut ports = FakePorts::new();
    ports.replies.insert("OnGhostTermsDecline", Raised::Closed);
    ports.terms_answer = YesNo::No;
    let nar = with_ghost(package_nar(&[]), "a", "newbie")
        .file("a/terms.txt", b"terms")
        .done();
    let (end, events) = run_package(&mut ports, with_balloon(nar, "b", "round"));

    assert_eq!(end.completion(), Completion::None);
    assert_eq!(
        ports.raised_ids(),
        ["OnInstallBegin", "OnGhostTermsDecline"]
    );
    assert_eq!(steps(&ports).last().unwrap(), "done");
    let done = one(&events, "install_package_done");
    assert_eq!(done.field("stopped"), Some("true"));
}
