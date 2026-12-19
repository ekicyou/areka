//! ReadmeCueSink の自己選別と送り出しの決定論テスト。

use super::*;
use crate::readme::destination::{Destination, OpenKind, classify, link_destinations};
use areka_ghost::sink::{BootCueSink, GhostPlace, TalkMeta, TalkRunner};
use areka_kanade::talk::{ScriptOrigin, TalkId};
use areka_parsers::sakura::JUMP_TAG_CARRIER;
use areka_runtime::consumer_ledger::test_support::carrier_cue;
use areka_runtime::frame::test_support::count_level;
use dola::cue::{ActorKey, CueCommand, CueSink, TalkCue};
use dola::{DynamicValue, TimePoint, TimeSpan};
use log_capture_kit::{LineFormat, capture_lines};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

// ---------------------------------------------------------------- 道具立て

/// 受け口と受信端の組を作る。
fn sink() -> (ReadmeCueSink, Receiver<ReadmeRequest>) {
    let (tx, rx) = channel::<ReadmeRequest>();
    (ReadmeCueSink::new(tx), rx)
}

// ---------------------------------------------------------------- 受理

/// 引数なしの `\![open,readme]` は説明書の要求をちょうど 1 件送る。
#[test]
fn bare_open_readme_sends_exactly_one_request() {
    let (mut sink, rx) = sink();
    sink.emit(carrier_cue("open", &["readme"]));
    let sent: Vec<_> = rx.try_iter().collect();
    assert_eq!(
        sent.len(),
        1,
        "引数なしの \\![open,readme] は要求を 1 件だけ送る"
    );
    assert!(
        matches!(sent[0], ReadmeRequest::Readme),
        "説明書の要求のまま送る"
    );
}

// ---------------------------------------------------------------- 設定の窓

fn sent_settings_ids(rx: &Receiver<ReadmeRequest>) -> Vec<Option<String>> {
    rx.try_iter()
        .map(|req| match req {
            ReadmeRequest::Settings { id } => id,
            _ => panic!("設定の窓の頼みでないものが送られた"),
        })
        .collect()
}

/// ID なし・`ghost2` つきの指示は、それぞれ設定の窓の頼みを 1 件送り、警告しない。
#[test]
fn configurationdialog_sends_a_settings_request_with_the_optional_id() {
    let cases: &[(&[&str], Option<&str>)] = &[
        (&["configurationdialog"], None),
        (&["configurationdialog", "ghost2"], Some("ghost2")),
        (
            &["configurationdialog", "ghost2", "extra", "more"],
            Some("ghost2"),
        ),
    ];
    for (tokens, id) in cases {
        let (mut sink, rx) = sink();
        let ((), logs) = capture_lines(LineFormat::LevelTargetFields, || {
            sink.emit(carrier_cue("open", tokens))
        });
        assert_eq!(
            sent_settings_ids(&rx),
            vec![id.map(str::to_owned)],
            "{tokens:?}"
        );
        assert_eq!(count_level(&logs, "WARN"), 0, "受理は警告しない: {logs:?}");
    }
}

/// 設定の窓の選別子に似た別の選別子は読み飛ばす。
#[test]
fn similar_selectors_are_not_settings_requests() {
    for selector in [
        "configurationdialogs",
        "configuration",
        "Configurationdialog",
    ] {
        let (mut sink, rx) = sink();
        sink.emit(carrier_cue("open", &[selector, "ghost2"]));
        assert_eq!(rx.try_iter().count(), 0, "{selector}");
    }
}

// ---------------------------------------------------------------- 担当外

/// 他のコマンド名（`\![move,…]`）は何も送らない（自己選別・担当外）。
#[test]
fn other_command_name_is_benign_skip() {
    let (mut sink, rx) = sink();
    sink.emit(carrier_cue("move", &["-353", "", "", "0", "base", "base"]));
    assert_eq!(rx.try_iter().count(), 0, "担当外の名前は何も送らない");
}

/// 第 1 引数の無い裸の `\![open]` も担当外（選別子が読めないので受理しない）。
#[test]
fn bare_open_without_selector_is_benign_skip() {
    let (mut sink, rx) = sink();
    let ((), logs) = capture_lines(LineFormat::LevelTargetFields, || {
        sink.emit(carrier_cue("open", &[]))
    });
    assert_eq!(rx.try_iter().count(), 0, "裸の \\![open] は担当外");
    assert_eq!(
        count_level(&logs, "WARN"),
        0,
        "担当外は警告にしない: {logs:?}"
    );
}

// ---------------------------------------------------------------- 複製

/// 複製した受け口からの送出も同じ受信端へ届く（配送が台本ごとに複製する前提）。
#[test]
fn clone_reaches_the_same_receiver() {
    let (sink, rx) = sink();
    let mut clone = sink.clone_box();
    clone.emit(carrier_cue("open", &["readme"]));
    assert_eq!(rx.try_iter().count(), 1, "複製からの送出も同じ受信端へ届く");
}

fn runner(name: &str) -> TalkRunner {
    TalkRunner {
        name: name.into(),
        place: Some(GhostPlace {
            master: PathBuf::from(format!(r"C:\ghosts\{name}\ghost\master")),
            root: PathBuf::from(format!(r"C:\ghosts\{name}")),
        }),
    }
}

fn begin(sink: &mut dyn BootCueSink, runner: TalkRunner) {
    let meta = TalkMeta {
        runner,
        ..TalkMeta::default()
    };
    sink.begin_talk(TalkId(1), ScriptOrigin::GHOST, &meta);
}

fn sent_runners(rx: &Receiver<ReadmeRequest>) -> Vec<TalkRunner> {
    rx.try_iter()
        .map(|req| match req {
            ReadmeRequest::Open { runner, .. } => runner,
            _ => panic!("開く系の cue が開く系の要求以外として送られた"),
        })
        .collect()
}

/// 複製ごとに begin_talk で受けた実行するゴーストを、開く要求に取り違えずに載せる。
#[test]
fn each_clone_carries_its_own_talk_runner() {
    let (original, rx) = sink();
    let mut a = original.clone_box();
    let mut b = original.clone_box();
    begin(a.as_mut(), runner("a"));
    begin(b.as_mut(), runner("b"));

    a.emit(carrier_cue("open", &["file", "x"]));
    assert_eq!(sent_runners(&rx), vec![runner("a")]);
    b.emit(carrier_cue("open", &["file", "x"]));
    assert_eq!(sent_runners(&rx), vec![runner("b")]);
}

/// 複製の直後（begin_talk の前）は既定の実行するゴーストで、前のトークのものを持ち越さない。
#[test]
fn clone_box_does_not_carry_over_the_previous_runner() {
    let (original, rx) = sink();
    let mut first = original.clone_box();
    begin(first.as_mut(), runner("a"));
    let mut next = first.clone_box();

    next.emit(carrier_cue("open", &["file", "x"]));
    assert_eq!(sent_runners(&rx), vec![TalkRunner::default()]);
}

// ---------------------------------------------------------------- 開く系

/// 受信端に届いた開く系の行き先を順に取り出す（`Readme` が混じれば落とす）。
fn sent_destinations(rx: &Receiver<ReadmeRequest>) -> Vec<Destination> {
    rx.try_iter()
        .map(|req| match req {
            ReadmeRequest::Open { dest, .. } => dest,
            _ => panic!("開く系の cue が開く系の要求以外として送られた"),
        })
        .collect()
}

/// 5 つの `open` の形と `\j` は、規則で分類した行き先をちょうど 1 件送り、警告を出さない。
#[test]
fn open_forms_and_jump_send_classified_destination() {
    let cases: &[(&str, &[&str], OpenKind)] = &[
        ("open", &["file", "notepad.exe"], OpenKind::File),
        ("open", &["browser", "https://example.com/"], OpenKind::Url),
        ("open", &["explorer", r"C:\x"], OpenKind::Folder),
        ("open", &["explorer", "ghost", "emo2"], OpenKind::Folder),
        ("open", &["editor", "a.txt", "3"], OpenKind::Editor),
        ("open", &["mailer", "a@b.c"], OpenKind::Mail),
        (JUMP_TAG_CARRIER, &["http://example.com/"], OpenKind::Url),
        (JUMP_TAG_CARRIER, &["mailto:a@b.c"], OpenKind::Mail),
        (JUMP_TAG_CARRIER, &["file:///descript.txt"], OpenKind::File),
    ];
    for (name, tokens, kind) in cases {
        let (mut sink, rx) = sink();
        let ((), logs) = capture_lines(LineFormat::LevelTargetFields, || {
            sink.emit(carrier_cue(name, tokens))
        });
        let sent = sent_destinations(&rx);
        let expected = classify(name, tokens).unwrap().unwrap();
        assert_eq!(sent, vec![expected], "{name} {tokens:?} は 1 件だけ送る");
        assert_eq!(sent[0].target.kind(), *kind, "{name} {tokens:?} の種類");
        assert_eq!(count_level(&logs, "WARN"), 0, "受理は警告しない: {logs:?}");
    }
}

/// 断る入力は何も送らず、`open_external_rejected` の警告を綴りと理由つきで 1 行だけ残す。
#[test]
fn rejected_inputs_warn_once_and_send_nothing() {
    let cases: &[(&str, &[&str], &str)] = &[
        ("open", &["file"], "MissingArgument"),
        ("open", &["browser", ""], "MissingArgument"),
        ("open", &["explorer"], "MissingArgument"),
        ("open", &["editor"], "MissingArgument"),
        ("open", &["mailer"], "MissingArgument"),
        ("open", &["explorer", "plugin", "p"], "UnsupportedStore"),
        ("open", &["explorer", "headline", "h"], "UnsupportedStore"),
        (JUMP_TAG_CARRIER, &["nope"], "UnknownJumpId"),
        (JUMP_TAG_CARRIER, &[], "UnknownJumpId"),
    ];
    for (name, tokens, reason) in cases {
        let (mut sink, rx) = sink();
        let ((), logs) = capture_lines(LineFormat::LevelTargetFields, || {
            sink.emit(carrier_cue(name, tokens))
        });
        assert_eq!(rx.try_iter().count(), 0, "{name} {tokens:?} は何も送らない");
        let warns: Vec<&String> = logs.iter().filter(|l| l.contains("level=WARN")).collect();
        assert_eq!(warns.len(), 1, "{name} {tokens:?} は警告 1 行: {logs:?}");
        let line = warns[0];
        assert!(
            line.contains("open_external_rejected")
                && line.contains(reason)
                && line.contains("tag="),
            "{name} {tokens:?} の警告に事象名・理由・綴りが要る: {line}"
        );
    }
}

/// 同じ台本を読み込んで得た汎用コマンドを運び手の cue にして受け口へ通すと、送られた
/// 行き先の列は台本からの取り出しと一致する（同じ規則）。
#[test]
fn sink_agrees_with_link_destinations() {
    let script = concat!(
        r"\0本文\![open,mailer,a@b.c]",
        r"\![open,readme]\![open,help]\![open]",
        r"\q[選ぶ,OnX]\_a[OnY]リンク\_a",
        r"\j[https://a/]\![open,editor,x.txt,3]",
        r"\![open,file,notepad.exe]\![open,explorer,ghost,emo2]",
        r"\j[nope]\![open,browser]\![open,explorer,plugin,p]",
        r"\![open,browser,http://b/]\j[file:///descript.txt]\![open,explorer,C:\x]\e",
    );
    let (mut sink, rx) = sink();
    for ins in areka_parsers::sakura::parse(script) {
        if let areka_parsers::sakura::Instruction::GenericCommand { name, raw_args } = ins {
            sink.emit(TalkCue::scheduled(
                TimePoint::ZERO,
                TimeSpan::ZERO,
                ActorKey::from("0"),
                CueCommand::command_carrier(&name, raw_args),
                TimeSpan::ZERO,
            ));
        }
    }
    let sent: Vec<Destination> = rx
        .try_iter()
        .filter_map(|req| match req {
            ReadmeRequest::Open { dest, .. } => Some(dest),
            _ => None,
        })
        .collect();
    let extracted = link_destinations(script);
    assert_eq!(extracted.len(), 8, "見本の台本は 8 件の行き先を持つ");
    assert_eq!(sent, extracted, "受け口と取り出しは同じ列を返す");
}

// ---------------------------------------------------------------- 記録の型

/// 8 つの場面の記録はどれもちょうど 1 行で、`[readme]` の接頭辞・場面ごとの `event=`・場面ごとの水準を
/// 持ち、受信端へは 1 件も送らない（受信端を落とす場面を除く）。
#[test]
fn every_readme_cue_line_carries_the_prefix_and_an_event() {
    let unopenable = |command: &str| {
        TalkCue::scheduled(
            TimePoint::ZERO,
            TimeSpan::ZERO,
            ActorKey::from("0"),
            CueCommand::Custom {
                command: command.into(),
                params: DynamicValue::Null,
            },
            TimeSpan::ZERO,
        )
    };
    let text = TalkCue::scheduled(
        TimePoint::ZERO,
        TimeSpan::ZERO,
        ActorKey::from("0"),
        CueCommand::Text("アヒル".into()),
        TimeSpan::ZERO,
    );
    // (場面, cue, 受信端を落とすか, 水準, event)
    let cases: Vec<(&str, TalkCue, bool, &str, &str)> = vec![
        (
            "自分宛の開けない荷物",
            unopenable("open"),
            false,
            "WARN",
            "readme_cue_unopenable",
        ),
        (
            "運搬名 \\j 宛の開けない荷物",
            unopenable(JUMP_TAG_CARRIER),
            false,
            "WARN",
            "readme_cue_unopenable",
        ),
        (
            "他人宛の開けない荷物",
            unopenable("move"),
            false,
            "DEBUG",
            "readme_cue_skip",
        ),
        (
            "キャリアでない cue",
            text,
            false,
            "DEBUG",
            "readme_cue_skip",
        ),
        (
            "引数付きの説明書タグ",
            carrier_cue("open", &["readme", "ghost", "x"]),
            false,
            "WARN",
            "readme_cue_unsupported",
        ),
        (
            "担当外のコマンド",
            carrier_cue("open", &["help"]),
            false,
            "DEBUG",
            "readme_cue_skip",
        ),
        (
            "規則が断った",
            carrier_cue("open", &["file"]),
            false,
            "WARN",
            "open_external_rejected",
        ),
        (
            "送り出しの失敗",
            carrier_cue("open", &["readme"]),
            true,
            "WARN",
            "readme_cue_send_failed",
        ),
    ];
    for (scene, cue, drop_rx, level, event) in cases {
        let (mut sink, rx) = sink();
        if drop_rx {
            drop(rx);
            let ((), logs) = capture_lines(LineFormat::LevelTargetFields, || sink.emit(cue));
            assert_one_line(scene, &logs, level, event);
        } else {
            let ((), logs) = capture_lines(LineFormat::LevelTargetFields, || sink.emit(cue));
            assert_one_line(scene, &logs, level, event);
            assert_eq!(rx.try_iter().count(), 0, "{scene}: 何も送らない");
        }
    }
}

/// 捕まえた行がちょうど 1 行で、水準・`[readme]`・`event=` の名前を持つことを確かめる。
fn assert_one_line(scene: &str, logs: &[String], level: &str, event: &str) {
    assert_eq!(logs.len(), 1, "{scene}: 記録はちょうど 1 行: {logs:?}");
    let line = &logs[0];
    assert!(
        line.contains(&format!("level={level}"))
            && line.contains("[readme]")
            && line.contains(&format!("event=\"{event}\"")),
        "{scene}: 水準 {level}・[readme]・event={event} が要る: {line}"
    );
}
