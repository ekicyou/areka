//! 中身 1 つの手続きのテスト。
//!
//! 偽の口の上で本物の `areka-nar` を走らせ、返る値・送るイベント・記録の欄 `content` を見る。

use std::collections::BTreeSet;
use std::path::PathBuf;

use areka_ghost::Aliases;
use areka_nar::SurvivingTree;
use log_capture_kit::{CapturedEvent, capture};
use sample_ghost_kit::NarBuilder;
use temp_path_kit::TempPath;

use super::*;
use crate::install::ends::InstalledContent;
use crate::install::judge::FailureWord;
use crate::install::procedure::Raised;
use crate::install::procedure::procedure_test_support::{
    Call, FakePorts, OverwriteScript, ghost_nar, shell_nar, with_terms, write_nar,
};
use areka_session::alert::YesNo;

/// 偽の口の起動中のゴーストの `sakura.name`。
const SAKURA: &str = "さくら";

/// 書庫 1 本を開いて通す。`Err` は口が閉じたこと。
fn run(
    ports: &mut FakePorts,
    content: Option<&str>,
    builder: NarBuilder,
) -> (Result<ContentEnd, ()>, Vec<CapturedEvent>) {
    let dir = TempPath::under_target("install-content-nar");
    let path = write_nar(&dir, "archive.nar", builder);
    let source = Source {
        archive: &path,
        content,
    };
    capture(|| {
        let archive = NarArchive::open(&path).expect("無傷の書庫は開ける");
        run_content(&source, archive, ports).map_err(|_: Closed| ())
    })
}

fn missed(name: &str, miss: Miss) -> Result<ContentEnd, ()> {
    Ok(ContentEnd::Missed {
        name: Some(name.to_owned()),
        miss,
    })
}

fn failed(word: FailureWord, rolled_back: bool) -> Miss {
    Miss::Failed { word, rolled_back }
}

/// 起動中のゴーストを開発中のフォルダ（エイリアス）のゴーストにする。
fn run_as_alias(ports: &mut FakePorts, dir: PathBuf) {
    let facts = ports.facts.as_mut().expect("素性がある");
    facts.roots = facts.roots.clone().with_aliases(Aliases {
        ghosts: vec![dir.clone()],
        ..Default::default()
    });
    facts.dir = dir.clone();
    facts.running_dir = Some(dir);
}

/// 入らなかった訳は値で返り、イベントは 1 件も送らない。
#[test]
fn a_content_that_is_not_installed_comes_back_as_a_value_without_an_event() {
    let mut refused = FakePorts::new();
    let (end, _) = run(&mut refused, Some("a"), shell_nar("よそ", &[]));
    assert_eq!(
        end,
        missed(
            "きがえ",
            Miss::Refused {
                accept: "よそ".to_owned(),
                refs: vec!["よそ".to_owned(), "shell".to_owned(), "きがえ".to_owned()],
            }
        )
    );

    let mut declined = FakePorts::new();
    declined.terms_answer = YesNo::No;
    let (end, _) = run(
        &mut declined,
        Some("a"),
        with_terms(ghost_nar("newbie", &[])),
    );
    assert_eq!(end, missed("あたらしい", Miss::Declined));

    let mut broken = FakePorts::new();
    broken.elsewhere_error = Some(vec![SurvivingTree {
        destination: PathBuf::from("dest"),
        path: PathBuf::from("kept"),
    }]);
    let (end, _) = run(&mut broken, Some("a"), ghost_nar("newbie", &[]));
    assert_eq!(
        end,
        missed("あたらしい", failed(FailureWord::FileIo, false)),
        "元へ戻せなかったことも値に載る"
    );

    for ports in [refused, declined, broken] {
        assert_eq!(ports.raised(), Vec::new());
    }
}

/// 入ったときに送るのは、利用条件の受諾だけ（展開の前）。締めは呼び手が送る。
#[test]
fn an_installed_content_sends_only_the_terms_acceptance() {
    let mut ports = FakePorts::new();
    let (end, _) = run(
        &mut ports,
        Some("a"),
        with_terms(ghost_nar(
            "newbie",
            &[
                "balloon.directory,kaku",
                "balloon.source.directory,src-kaku",
            ],
        )),
    );

    let Ok(ContentEnd::Installed(InstalledContent {
        name,
        items,
        skipped,
    })) = end
    else {
        panic!("入る: {end:?}");
    };
    assert_eq!(name, "あたらしい");
    assert_eq!((items.len(), items[0].kind), (1, "ghost"));
    assert_eq!(skipped.len(), 1);
    assert!(
        matches!(
            &ports.calls[..],
            [
                Call::Facts,
                Call::Ask(_),
                Call::Raise("OnGhostTermsAccept", _),
                Call::Elsewhere(None),
                Call::Record(_),
            ]
        ),
        "{:?}",
        ports.calls
    );
}

/// 素性は通すたびに先頭で尋ね、前の中身で見た値を使わない。
#[test]
fn the_ghost_is_asked_first_on_every_content() {
    let mut ports = FakePorts::new();
    let (end, _) = run(&mut ports, Some("a"), shell_nar(SAKURA, &[]));
    assert!(matches!(end, Ok(ContentEnd::Installed(_))), "{end:?}");
    assert_eq!(ports.calls.first(), Some(&Call::Facts));

    ports.calls.clear();
    ports.facts.as_mut().expect("素性がある").sakura_name = Some("かわった".to_owned());
    let (end, _) = run(&mut ports, Some("b"), shell_nar(SAKURA, &[]));
    assert!(
        matches!(
            end,
            Ok(ContentEnd::Missed {
                miss: Miss::Refused { .. },
                ..
            })
        ),
        "{end:?}"
    );
    assert_eq!(ports.calls, [Call::Facts]);
}

/// 口がどの段で閉じても、記録もイベントも続けずに「閉じた」を返す。
#[test]
fn a_port_closed_at_any_step_stops_the_content() {
    type Close = dyn Fn(&mut FakePorts);
    let no_ghost = |ports: &mut FakePorts| ports.facts = None;
    let accept = |ports: &mut FakePorts| {
        ports.replies.insert("OnGhostTermsAccept", Raised::Closed);
    };
    let elsewhere = |ports: &mut FakePorts| ports.elsewhere_closed = true;
    let overwrite = |ports: &mut FakePorts| ports.overwrite = OverwriteScript::Closed;
    let moved_then_closed = |ports: &mut FakePorts| {
        ports.overwrite = OverwriteScript::NotRunning;
        ports.elsewhere_closed = true;
    };
    let cases: [(&str, &Close, &str, usize); 5] = [
        ("素性", &no_ghost, "newbie", 1),
        ("受諾の知らせ", &accept, "newbie", 3),
        ("展開", &elsewhere, "newbie", 4),
        ("上書き", &overwrite, "running", 4),
        ("上書きの間に切り替わった", &moved_then_closed, "running", 5),
    ];
    for (at, close, directory, calls) in cases {
        let mut ports = FakePorts::new();
        close(&mut ports);
        let (end, _) = run(&mut ports, Some("a"), with_terms(ghost_nar(directory, &[])));
        assert_eq!(end, Err(()), "{at}");
        assert_eq!(ports.calls.len(), calls, "{at}: {:?}", ports.calls);
    }
}

/// どの記録にも、中身のフォルダ名が在るときだけ欄 `content` が付く。
#[test]
fn every_record_names_the_content_only_when_there_is_one() {
    for content in [None, Some("a")] {
        let mut events = Vec::new();

        let mut nested = FakePorts::new();
        events.extend(
            run(
                &mut nested,
                content,
                with_terms(ghost_nar(
                    "newbie",
                    &["balloon.directory,kaku", "balloon.source.directory,kaku"],
                ))
                .file("kaku/terms.txt", b"nested")
                .done(),
            )
            .1,
        );
        for answer in [YesNo::No, YesNo::Suppressed, YesNo::Unavailable] {
            let mut ports = FakePorts::new();
            ports.terms_answer = answer;
            events.extend(run(&mut ports, content, with_terms(ghost_nar("newbie", &[]))).1);
        }
        events.extend(run(&mut FakePorts::new(), content, shell_nar("よそ", &[])).1);

        let alias = TempPath::under_target("install-content-alias");
        let mut aliased = FakePorts::new();
        run_as_alias(&mut aliased, alias.path().join("dev"));
        let (end, refused) = run(&mut aliased, content, shell_nar(SAKURA, &[]));
        assert_eq!(
            end,
            missed("きがえ", failed(FailureWord::Unsupported, true))
        );
        events.extend(refused);

        let mut broken = FakePorts::new();
        broken.elsewhere_error = Some(vec![SurvivingTree {
            destination: PathBuf::from("dest"),
            path: PathBuf::from("kept"),
        }]);
        events.extend(run(&mut broken, content, ghost_nar("newbie", &[])).1);

        let missing = PathBuf::from("missing.nar");
        let Err(error) = NarArchive::open(&missing) else {
            panic!("無い書庫は開けない");
        };
        let source = Source {
            archive: &missing,
            content,
        };
        let (miss, opened) = capture(|| open_failed(&source, &error));
        assert_eq!(miss, failed(FailureWord::Extraction, true));
        events.extend(opened);

        // イベントの送信の記録は中身を知らない。
        let own: Vec<&CapturedEvent> = events
            .iter()
            .filter(|e| {
                e.field_str("event")
                    .is_some_and(|name| name.starts_with("install_") && name != "install_event")
                    && e.target.starts_with("areka::")
            })
            .collect();
        for event in &own {
            assert_eq!(event.field_str("content"), content, "{event:?}");
        }
        assert_eq!(
            own.iter()
                .filter_map(|e| e.field_str("event"))
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([
                "install_accept",
                "install_alias_target_refused",
                "install_done",
                "install_failed",
                "install_refused",
                "install_survivor",
                "install_terms",
                "install_terms_nested_skipped",
            ])
        );
        assert_eq!(
            own.iter()
                .filter(|e| e.field_str("event") == Some("install_terms"))
                .count(),
            4,
            "答えの 4 種とも"
        );
    }
}
