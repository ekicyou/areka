//! パッケージのイベントの並びと、中身どうしの関わりのテスト。
//!
//! 偽の口の上で本物の `areka-nar` を走らせ、送るイベント・画面・記録・根の下のファイルを見る。

use std::collections::BTreeMap;
use std::fs::File;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use areka_nar::InstallKind;
use sample_ghost_kit::NarBuilder;

use super::package_test_support::{
    PACKAGE_NAME, notices, one, package_nar, run, run_package, steps, with_balloon, with_content,
    with_ghost, with_shell,
};
use crate::install::ends::{ArchiveEnd, Completion};
use crate::install::procedure::InstalledRecord;
use crate::install::procedure::procedure_test_support::{
    ARCHIVE, Call, FakePorts, RUNNING, RUNNING_SAKURA, ghost_nar, joined, with_terms,
};
use areka_session::alert::YesNo;

/// 扱わない種別の中身。
fn with_plugin(nar: NarBuilder, folder: &str) -> NarBuilder {
    with_content(nar, folder, &["type,plugin", "name,p", "directory,p"])
}

/// 中身 `folder` に利用条件を足す。
fn terms_in(nar: NarBuilder, folder: &str) -> NarBuilder {
    nar.file(format!("{folder}/terms.txt"), b"terms").done()
}

/// 根の下にファイルを置く。
fn put(ports: &FakePorts, relative: &str, data: &str) {
    let path = ports.under_root(relative);
    std::fs::create_dir_all(path.parent().expect("親がある")).expect("フォルダを作れる");
    std::fs::write(path, data).expect("ファイルを置ける");
}

/// 根の下にファイルを置いて掴み、入れ先の入れ替え（`rename`）を拒ませる。読むことは許す。
fn hold(ports: &FakePorts, relative: &str) -> File {
    const FILE_SHARE_READ: u32 = 1;
    put(ports, relative, "held");
    File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(ports.under_root(relative))
        .expect("掴める")
}

/// 根の下の全ファイル（`/` 区切りの相対パスと中身）。作業フォルダ `.nar-work` は中身ごと除く。
fn files(ports: &FakePorts) -> BTreeMap<String, String> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
        for entry in std::fs::read_dir(dir).expect("読める") {
            let path = entry.expect("読める").path();
            if path.file_name().is_some_and(|name| name == ".nar-work") {
                continue;
            }
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let relative = path.strip_prefix(root).expect("根の下");
                out.insert(
                    relative.to_string_lossy().replace('\\', "/"),
                    String::from_utf8_lossy(&std::fs::read(&path).expect("読める")).into_owned(),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(&ports.under_root(""), &ports.under_root(""), &mut out);
    out
}

/// 依頼の書庫のパス（中身を扱い始めた呼び出しから取る）。
fn archive_path(ports: &FakePorts) -> String {
    ports
        .calls
        .iter()
        .find_map(|call| match call {
            Call::BeginContent { archive, .. } => Some(archive.display().to_string()),
            _ => None,
        })
        .expect("中身を扱い始める")
}

/// 締めの `OnInstallCompleteEx` の Reference（`items` は識別子・名前・根の下の場所）。
fn complete_ex(ports: &FakePorts, items: &[(&str, &str, &str)]) -> Vec<String> {
    let mut kinds = vec!["package"];
    let mut names = vec![PACKAGE_NAME];
    let mut places = vec![archive_path(ports)];
    for (kind, name, place) in items {
        kinds.push(kind);
        names.push(name);
        places.push(ports.under_root(place).display().to_string());
    }
    let places: Vec<&str> = places.iter().map(String::as_str).collect();
    vec![joined(&kinds), joined(&names), joined(&places)]
}

fn asked(ports: &FakePorts) -> usize {
    ports
        .calls
        .iter()
        .filter(|call| matches!(call, Call::Ask(_)))
        .count()
}

fn records(ports: &FakePorts) -> Vec<&InstalledRecord> {
    ports
        .calls
        .iter()
        .filter_map(|call| match call {
            Call::Record(record) => Some(record),
            _ => None,
        })
        .collect()
}

#[test]
fn a_partial_install_completes_with_what_went_in_and_lists_every_other_content_once() {
    let mut ports = FakePorts::new();
    let _held = hold(&ports, "ghost/locked/held.txt");
    let nar = with_ghost(package_nar(&[]), "a", "one");
    let nar = with_shell(nar, "b", "よそ");
    let nar = with_ghost(nar, "c", "locked");
    let (end, events) = run_package(&mut ports, with_balloon(nar, "d", "round"));

    assert_eq!(end.completion(), Completion::Partial);
    assert_eq!(
        ports.raised_ids(),
        ["OnInstallBegin", "OnInstallCompleteEx", "OnInstallComplete"]
    );
    let items = [
        ("ghost", "one", "ghost/one"),
        ("balloon", "round", "balloon/round"),
    ];
    assert_eq!(ports.raised()[1].1, complete_ex(&ports, &items));
    assert_eq!(ports.raised()[2].1, ["package", PACKAGE_NAME, "one"]);
    assert_eq!(asked(&ports), 0);
    assert_eq!(
        notices(&ports),
        [format!(
            "書庫: {ARCHIVE}\n入った物: ゴースト one\n入った物: バルーン round\n\
             入らなかった物: きがえ（b）— 今のゴーストに宛てた物ではないため（宛先: よそ）\n\
             入らなかった物: locked（c）— ファイルに書けなかったため"
        )]
    );
    let done = one(&events, "install_package_done");
    assert_eq!(
        done.field("missed"),
        Some(r#"[("b", "refused"), ("c", "fileio")]"#)
    );
}

#[test]
fn declined_terms_of_a_later_content_are_told_before_the_completion() {
    let mut ports = FakePorts::new();
    ports.terms_answer = YesNo::No;
    let nar = with_ghost(package_nar(&[]), "a", "newbie");
    let nar = terms_in(with_balloon(nar, "b", "round"), "b");
    let (end, _) = run_package(&mut ports, nar);

    assert_eq!(end.completion(), Completion::Partial);
    assert_eq!(
        ports.raised_ids(),
        [
            "OnInstallBegin",
            "OnGhostTermsDecline",
            "OnInstallCompleteEx",
            "OnInstallComplete"
        ]
    );
    let items = [("ghost", "newbie", "ghost/newbie")];
    assert_eq!(ports.raised()[2].1, complete_ex(&ports, &items));
    assert_eq!(asked(&ports), 1);
    assert_eq!(
        notices(&ports),
        [format!(
            "書庫: {ARCHIVE}\n入った物: ゴースト newbie\n\
             入らなかった物: round（b）— 利用条件が受け入れられなかったため"
        )]
    );
}

#[test]
fn accepted_terms_of_the_package_and_of_a_content_are_each_told() {
    let mut ports = FakePorts::new();
    let nar = terms_in(with_ghost(package_nar(&[]), "a", "newbie"), "a");
    let (end, _) = run_package(&mut ports, with_terms(nar));

    assert_eq!(end.completion(), Completion::All);
    assert_eq!(
        ports.raised_ids(),
        [
            "OnInstallBegin",
            "OnGhostTermsAccept",
            "OnGhostTermsAccept",
            "OnInstallCompleteEx",
            "OnInstallComplete"
        ]
    );
    assert_eq!(asked(&ports), 2);
    assert_eq!(notices(&ports), Vec::<&str>::new());
}

/// 1 つも入らない場面。`held` は書けなくする入れ先のファイル。
struct Nothing {
    at: &'static str,
    build: fn(NarBuilder) -> NarBuilder,
    held: Option<&'static str>,
    /// 利用条件の答え。
    answer: YesNo,
    asked: usize,
    /// `OnInstallBegin` の後に送るイベント。
    then: &'static [(&'static str, &'static [&'static str])],
}

const NOTHING: [Nothing; 6] = [
    Nothing {
        at: "扱わない種別が 2 つ",
        build: |nar| with_plugin(with_plugin(nar, "a"), "b"),
        held: None,
        answer: YesNo::Yes,
        asked: 0,
        then: &[("OnInstallFailure", &["unsupported"])],
    },
    Nothing {
        at: "書けない後に扱わない種別",
        build: |nar| with_plugin(with_balloon(nar, "a", "locked"), "b"),
        held: Some("balloon/locked/held.txt"),
        answer: YesNo::Yes,
        asked: 0,
        then: &[("OnInstallFailure", &["unsupported"])],
    },
    Nothing {
        at: "扱わない種別の後に書けない",
        build: |nar| with_balloon(with_plugin(nar, "a"), "b", "locked"),
        held: Some("balloon/locked/held.txt"),
        answer: YesNo::Yes,
        asked: 0,
        then: &[("OnInstallFailure", &["fileio"])],
    },
    Nothing {
        at: "宛先違いが 2 つの後に扱わない種別",
        build: |nar| with_plugin(with_shell(with_shell(nar, "a", "よそ"), "b", "べつ"), "c"),
        held: None,
        answer: YesNo::Yes,
        asked: 0,
        then: &[("OnInstallRefuse", &["べつ", "package", PACKAGE_NAME])],
    },
    Nothing {
        at: "拒否の後に宛先違い",
        build: |nar| with_shell(terms_in(with_ghost(nar, "a", "newbie"), "a"), "b", "よそ"),
        held: None,
        answer: YesNo::No,
        asked: 1,
        then: &[
            ("OnGhostTermsDecline", &[]),
            ("OnInstallRefuse", &["よそ", "package", PACKAGE_NAME]),
        ],
    },
    Nothing {
        at: "拒否が 2 つ",
        build: |nar| {
            let nar = terms_in(with_ghost(nar, "a", "newbie"), "a");
            terms_in(with_balloon(nar, "b", "round"), "b")
        },
        held: None,
        answer: YesNo::No,
        asked: 2,
        then: &[("OnGhostTermsDecline", &[]), ("OnGhostTermsDecline", &[])],
    },
];

#[test]
fn when_nothing_goes_in_only_the_chosen_events_are_sent_and_no_warning_is_shown() {
    for case in &NOTHING {
        let at = case.at;
        let mut ports = FakePorts::new();
        ports.terms_answer = case.answer;
        let _held = case.held.map(|file| hold(&ports, file));
        let (end, _) = run_package(&mut ports, (case.build)(package_nar(&[])));

        assert_eq!(end.completion(), Completion::None, "{at}");
        let mut expected: Vec<(&str, Vec<String>)> = vec![("OnInstallBegin", Vec::new())];
        expected.extend(
            case.then
                .iter()
                .map(|(id, refs)| (*id, refs.iter().map(|r| r.to_string()).collect())),
        );
        assert_eq!(ports.raised(), expected, "{at}");
        assert_eq!(asked(&ports), case.asked, "{at}");
        assert_eq!(notices(&ports), Vec::<&str>::new(), "{at}");
    }
}

#[test]
fn two_ghosts_go_in_and_the_record_of_the_last_one_comes_last() {
    let mut ports = FakePorts::new();
    let nar = with_ghost(with_ghost(package_nar(&[]), "a", "one"), "b", "two");
    let (end, _) = run_package(&mut ports, nar);

    assert_eq!(end.completion(), Completion::All);
    let items = [("ghost", "one", "ghost/one"), ("ghost", "two", "ghost/two")];
    assert_eq!(ports.raised()[1].1, complete_ex(&ports, &items));
    assert_eq!(ports.raised()[2].1, ["package", PACKAGE_NAME, "one"]);
    let folders: Vec<_> = records(&ports)
        .iter()
        .map(|record| (record.folder.as_str(), record.ghost_folder.as_deref()))
        .collect();
    assert_eq!(folders, [("one", Some("one")), ("two", Some("two"))]);
}

#[test]
fn two_contents_for_the_same_folder_are_both_counted_and_the_later_one_wins() {
    let mut ports = FakePorts::new();
    let mut nar = package_nar(&[]);
    for (folder, name) in [("a", "first"), ("b", "second")] {
        nar = with_content(
            nar,
            folder,
            &["type,balloon", &format!("name,{name}"), "directory,round"],
        )
        .file(format!("{folder}/descript.txt"), name.as_bytes())
        .done();
    }
    let (end, _) = run_package(&mut ports, nar);

    assert_eq!(end.completion(), Completion::All);
    let items = [
        ("balloon", "first", "balloon/round"),
        ("balloon", "second", "balloon/round"),
    ];
    assert_eq!(ports.raised()[1].1, complete_ex(&ports, &items));
    assert_eq!(files(&ports)["balloon/round/descript.txt"], "second");
    let last = records(&ports).last().copied().expect("記録がある");
    assert_eq!(
        (last.kind, last.object_name.as_str()),
        (InstallKind::Balloon, "second")
    );
}

#[test]
fn the_ghost_is_asked_again_after_the_running_one_was_overwritten() {
    let mut ports = FakePorts::new();
    ports.sakura_after_overwrite = Some("かわった");
    let nar = with_ghost(package_nar(&[]), "a", RUNNING);
    let nar = with_shell(nar, "b", "かわった");
    let (end, events) = run_package(&mut ports, with_shell(nar, "c", RUNNING_SAKURA));

    assert_eq!(end.completion(), Completion::Partial);
    assert_eq!(steps(&ports).iter().filter(|s| *s == "facts").count(), 3);
    assert!(steps(&ports).contains(&"overwrite".to_owned()));
    let done = one(&events, "install_package_done");
    assert_eq!(done.field("missed"), Some(r#"[("c", "refused")]"#));
}

#[test]
fn a_content_addressed_to_a_ghost_of_the_same_package_is_refused() {
    let mut ports = FakePorts::new();
    let nar = with_shell(with_ghost(package_nar(&[]), "a", "newbie"), "b", "newbie");
    let (end, events) = run_package(&mut ports, nar);

    assert_eq!(end.completion(), Completion::Partial);
    let done = one(&events, "install_package_done");
    assert_eq!(done.field("missed"), Some(r#"[("b", "refused")]"#));
    assert!(!ports.under_root("ghost/newbie/shell").exists());
    assert!(!ports.under_root("ghost/running/shell").exists());
}

#[test]
fn a_nested_package_is_not_installed_and_the_rest_is() {
    let mut ports = FakePorts::new();
    let nar = with_content(package_nar(&[]), "a", &["type,package", "name,inner"]);
    let nar = with_ghost(nar, "a/deeper", "hidden");
    let (end, events) = run_package(&mut ports, with_balloon(nar, "b", "round"));

    assert_eq!(end.completion(), Completion::Partial);
    assert_eq!(
        ports.raised_ids(),
        ["OnInstallBegin", "OnInstallCompleteEx", "OnInstallComplete"]
    );
    let items = [("balloon", "round", "balloon/round")];
    assert_eq!(ports.raised()[1].1, complete_ex(&ports, &items));
    let done = one(&events, "install_package_done");
    assert_eq!(done.field("missed"), Some(r#"[("a", "unsupported")]"#));
    assert!(!ports.under_root("ghost/hidden").exists());
    assert!(ports.under_root("balloon/round").is_dir());
}

#[test]
fn a_failed_write_restores_only_that_content_and_keeps_the_earlier_ones() {
    let mut ports = FakePorts::new();
    put(&ports, "ghost/victim/ghost/master/descript.txt", "old");
    let _held = hold(&ports, "ghost/victim/held.txt");
    let before = files(&ports);
    let nar = with_ghost(package_nar(&[]), "a", "newbie");
    let nar = with_ghost(nar, "b", "victim")
        .file("b/added.txt", b"new")
        .done();
    let (end, events) = run_package(&mut ports, with_balloon(nar, "c", "round"));

    assert_eq!(end.completion(), Completion::Partial);
    let mut after = files(&ports);
    for added in [
        "ghost/newbie/ghost/master/descript.txt",
        "ghost/newbie/install.txt",
        "balloon/round/descript.txt",
        "balloon/round/install.txt",
    ] {
        assert!(after.remove(added).is_some(), "{added}");
    }
    assert_eq!(after, before);
    let failed = one(&events, "install_failed");
    assert_eq!(failed.field_str("content"), Some("b"));
    assert_eq!(failed.field_str("phase"), Some("commit"));
    assert_eq!(failed.field("rolled_back"), Some("true"));
}

#[test]
fn no_other_top_file_of_the_package_is_written_anywhere() {
    let mut ports = FakePorts::new();
    let before = files(&ports);
    let mut nar = with_terms(with_balloon(package_nar(&[]), "a", "round"));
    for name in ["readme.txt", "thumbnail.png", "delete.txt", "descript.txt"] {
        nar = nar.file(name, b"top").done();
    }
    let (end, _) = run_package(&mut ports, nar);

    assert_eq!(end.completion(), Completion::All);
    let mut after = files(&ports);
    for added in ["balloon/round/descript.txt", "balloon/round/install.txt"] {
        assert!(after.remove(added).is_some(), "{added}");
    }
    assert_eq!(after, before);
}

#[test]
fn an_install_txt_in_a_subfolder_of_a_single_archive_is_just_a_file() {
    let mut ports = FakePorts::new();
    let inner = "charset,UTF-8\r\ntype,balloon\r\nname,inner\r\ndirectory,inner\r\n";
    let nar = ghost_nar("newbie", &[])
        .file("sub/install.txt", inner.as_bytes())
        .done();
    let (end, _) = run(&mut ports, nar);

    assert!(
        matches!(&end, ArchiveEnd::Installed(items) if items.len() == 1),
        "{end:?}"
    );
    assert_eq!(files(&ports)["ghost/newbie/sub/install.txt"], inner);
    assert!(!ports.under_root("balloon").exists());
}
