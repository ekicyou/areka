//! 台本に書いた areka の内部の運び名が、再生・strict・`check_script` で同じに知らされ、実行されないことの檻と、
//! インストールと更新のタグが、要求を送れたときだけ影響の記録を 1 件残すことの檻。低のタグと未実装のタグが
//! 記録を増やさないことと、MCP から送った台本の記録が 1 件だけ残ることの檻も置く。

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use areka_ghost::dispatcher::DispatcherMsg;
use areka_ghost::prop_sink::{PROP_SET_CUE_NAME, PropSetCueSink};
use areka_ghost::sink::BootCueSink;
use areka_mcp::tools::{ToolCall, ToolRequest, outcome, sakurascript};
use areka_parsers::sakura::{
    Instruction, JUMP_TAG_CARRIER, ReadNote, is_reserved_command_name, parse_noted,
};
use areka_runtime::consumer_ledger::ConsumerLedger;
use areka_runtime::consumer_ledger::test_support::{carrier_cue, ledger_keys, samples};
use areka_runtime::impact_table::{IMPACT_ROWS, Impact, Second, TagForm, impact_of_command};
use areka_runtime::script_impact::IMPACT_TARGET;
use areka_runtime::spine::RecordedCall;
use areka_runtime::strict_judges::ArekaStrictJudges;
use areka_sakura::strict::{MSG_UNKNOWN_COMMAND, RECORD_TARGET, StrictHooks};
use areka_sakura::{SakuraMsg, SystemVarSnapshot, talk_handler};
use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};
use areka_session::readme::ReadmeRequest;
use areka_session::readme::readme_cue::ReadmeCueSink;
use areka_sylphya::store::{MemBackend, StoreBackend};
use areka_sylphya::{PersistKey, PersistScope, ScopeRoots, SylphyaInit, load_scope, spawn_sylphya};
use areka_talk::{ScriptOrigin, StartTalk, TalkId, TalkMeta, TalkRunner, TalkSender};
use dola::cue::{CueCommand, CueSink, TalkCue};
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use crate::install::install_cue::InstallCueSink;
use crate::mcp::check_script_judge::diagnose;
use crate::sample_test_support::switch_rig;
use crate::update::update_cue::UpdateCueSink;
use crate::window_open_cue::WindowOpenCueSink;

/// 届いた合図を全部控える受け口。
#[derive(Clone, Default)]
struct Recorder(Arc<Mutex<Vec<CueCommand>>>);

impl CueSink for Recorder {
    fn emit(&mut self, cue: TalkCue) {
        self.0.lock().unwrap().push(cue.command);
    }
}

impl Recorder {
    fn text(&self) -> String {
        let cues = self.0.lock().unwrap();
        cues.iter()
            .filter_map(|c| match c {
                CueCommand::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    fn carriers(&self) -> Vec<CueCommand> {
        let cues = self.0.lock().unwrap();
        cues.iter()
            .filter(|c| matches!(c, CueCommand::Custom { .. }))
            .cloned()
            .collect()
    }
}

/// 台本を呼んだスレッドの上で最後まで再生し、残った警告と誤りの記録を順に返す。
fn play(script: &str, strict: bool, sinks: Vec<Box<dyn CueSink + Send>>) -> Vec<CapturedEvent> {
    let ((), events) = capture(|| {
        let (tx, _rx) = mpsc::channel::<DispatcherMsg>();
        let hooks = StrictHooks {
            ghost: "A".into(),
            judges: Arc::new(ArekaStrictJudges::canonical()),
        };
        let mut handle = talk_handler(sinks, SystemVarSnapshot::default(), tx, Some(hooks));
        let mut flow = handle(SakuraMsg::Start(StartTalk {
            strict,
            ..StartTalk::new(TalkId(1), script)
        }));
        for second in 0..60 {
            if flow.is_break() {
                return;
            }
            flow = handle(SakuraMsg::Tick(dola::time::testing::at_ms(second * 1_000)));
        }
        panic!("再生が終わらない: {script}");
    });
    events
        .into_iter()
        .filter(|ev| ev.level <= tracing::Level::WARN)
        .collect()
}

/// `check_script` の診断（種類・綴り・文面）。
fn check(script: &str) -> Vec<(&'static str, String, &'static str)> {
    let judges = ArekaStrictJudges::canonical();
    diagnose(script, &parse_noted(script), &judges, None)
        .into_iter()
        .map(|d| (d.kind.as_str(), d.text, d.message))
        .collect()
}

#[track_caller]
fn assert_ignored_warning(event: &CapturedEvent, tag: &str) {
    assert_eq!(event.field_str("event"), Some("raw_ignored"), "{tag}");
    // 記録の `head` は命令の名前（英数字と `.`・`_`・`-`）までで、引数を持たない。
    let name = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    let head = tag.split_at(3 + tag[3..].find(|c| !name(c)).unwrap_or(0)).0;
    assert_eq!(event.field("head"), Some(head), "{tag}");
}

/// strict の記録が `check_script` と同じ種類・文面・綴りを持つ。
#[track_caller]
fn assert_strict_record(events: &[CapturedEvent], tag: &str) {
    let records: Vec<&str> = events
        .iter()
        .filter(|ev| ev.target == RECORD_TARGET)
        .map(|ev| ev.message())
        .collect();
    assert_eq!(records.len(), 1, "{tag}: {events:?}");
    assert!(records[0].starts_with("unknown_command "), "{records:?}");
    assert!(
        records[0].ends_with(&format!(" {MSG_UNKNOWN_COMMAND}: {tag}")),
        "{records:?}"
    );
}

/// 受け手の表の鍵のうち、台本から書けない名前の全部。
fn reserved_names() -> BTreeSet<String> {
    let names: BTreeSet<String> = ledger_keys(&ConsumerLedger::canonical())
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| is_reserved_command_name(name))
        .collect();
    assert!(names.contains(PROP_SET_CUE_NAME), "{names:?}");
    names
}

#[test]
fn every_reserved_name_is_reported_alike_and_only_that_command_is_skipped() {
    for name in reserved_names() {
        let tag = format!(r"\![{name},a,1]");
        let script = format!(r"あ{tag}い\e");

        let reads = parse_noted(&tag);
        assert_eq!(reads.len(), 1, "{tag}");
        assert_eq!(reads[0].instruction, Instruction::Raw(tag.clone()));
        assert_eq!(reads[0].notes, [ReadNote::ReservedCommand], "{tag}");

        assert_eq!(
            check(&script),
            [("unknown_command", tag.clone(), MSG_UNKNOWN_COMMAND)]
        );

        for strict in [false, true] {
            let heard = Recorder::default();
            let events = play(&script, strict, vec![Box::new(heard.clone())]);
            let (records, warnings): (Vec<_>, Vec<_>) = events
                .into_iter()
                .partition(|ev| ev.target == RECORD_TARGET);
            assert_eq!(warnings.len(), 1, "{tag} strict={strict}: {warnings:?}");
            assert_ignored_warning(&warnings[0], &tag);
            if strict {
                assert_strict_record(&records, &tag);
            } else {
                assert!(records.is_empty(), "{tag}: {records:?}");
            }
            assert_eq!(heard.text(), "あい", "{tag} strict={strict}");
            assert_eq!(heard.carriers(), [], "{tag} strict={strict}");
        }
    }
}

#[test]
fn reserved_names_in_a_parallel_flow_are_reported_once() {
    for name in reserved_names() {
        let tag = format!(r"\![{name}]");
        let script = format!(r"\![parallel,1]{tag}\![parallel,0]");
        assert_eq!(
            check(&script),
            [("unknown_command", tag.clone(), MSG_UNKNOWN_COMMAND)]
        );
        assert_strict_record(&play(&script, true, Vec::new()), &tag);
    }
}

#[test]
fn a_script_cannot_rewrite_the_boot_count() {
    let store: Arc<dyn StoreBackend> = MemBackend::new();
    let roots = ScopeRoots {
        ghost: Some(PathBuf::from("/g")),
        ..ScopeRoots::default()
    };
    let parts = spawn_sylphya(SylphyaInit::new(roots.clone(), store.clone()));
    let mut sink = PropSetCueSink::new(parts.publisher.clone());
    let key = PersistKey::BootCount.to_canonical_key();
    sink.emit(carrier_cue(PROP_SET_CUE_NAME, &[&key, "5"]));

    let script = r"\![areka.prop.set,areka.boot.count,0]\e";
    let events = play(script, false, vec![Box::new(sink)]);
    parts.publisher.barrier().expect("書き手は生きている");

    let count: Vec<_> = load_scope(PersistScope::Ghost, &roots, &store)
        .into_iter()
        .filter(|(key, _)| *key == PersistKey::BootCount)
        .collect();
    assert_eq!(count, [(PersistKey::BootCount, "5".to_owned())]);
    assert_eq!(events.len(), 1, "{events:?}");
    assert_ignored_warning(&events[0], r"\![areka.prop.set,areka.boot.count,0]");

    parts.publisher.close();
    parts.handle.join().expect("書き手は閉じる");
}

const ARCHIVE: &str = r"C:\areka-script-impact-test\hana.nar";
const URL: &str = "https://example.com/hana.nar";

/// 1 つのタグを、起動時に登録した受け口の複製へ配った結果。
struct Sent {
    requests: usize,
    opened: Vec<ReadmeRequest>,
    events: Vec<CapturedEvent>,
}

impl Sent {
    fn impacts(&self) -> Vec<&CapturedEvent> {
        self.events
            .iter()
            .filter(|ev| ev.target == IMPACT_TARGET)
            .collect()
    }

    /// `info` 以上の記録の呼び名（出た順）。
    fn names(&self) -> Vec<&str> {
        self.events
            .iter()
            .filter(|ev| ev.level <= tracing::Level::INFO)
            .map(|ev| ev.field_str("event").expect("呼び名がある"))
            .collect()
    }

    /// 影響の記録と、開くときに記録へ載る段の付いた要求の数。
    fn marks(&self) -> usize {
        let stamped = self
            .opened
            .iter()
            .filter(|request| request.impact.is_some());
        self.impacts().len() + stamped.count()
    }

    /// タグが届いた受け口の数（読み飛ばした数と、要求を送った数の和）。
    fn delivered(&self) -> usize {
        let skips = ["install_cue_skip", "update_cue_skip", "readme_cue_skip"].map(|skip| {
            self.events
                .iter()
                .filter(|ev| ev.field_str("event") == Some(skip))
                .count()
        });
        assert!(skips.iter().all(|count| *count <= 1), "{skips:?}");
        skips.iter().sum::<usize>() + self.requests + self.opened.len()
    }
}

/// 送れた要求を数えるだけで、窓口は回さない。
fn send(
    (name, args): (&str, &[&str]),
    (origin, sender): (ScriptOrigin, TalkSender),
    readonly: bool,
    receivers: bool,
) -> Sent {
    let (install_tx, install_rx) = crate::seat_cues::test_support::bound_channel();
    let (update_tx, update_rx) = crate::seat_cues::test_support::bound_channel();
    let (window_tx, window_rx) = crate::seat_cues::test_support::bound_channel();
    let (open_tx, open_rx) = mpsc::channel();
    let receivers = receivers.then_some((install_rx, update_rx, window_rx, open_rx));
    let registered: [Box<dyn BootCueSink>; 4] = [
        Box::new(InstallCueSink::with_readonly(install_tx, readonly)),
        Box::new(UpdateCueSink::with_readonly(update_tx, readonly)),
        Box::new(WindowOpenCueSink::new(window_tx)),
        Box::new(ReadmeCueSink::new(open_tx)),
    ];
    let meta = TalkMeta {
        sender,
        runner: TalkRunner {
            name: "えも".to_owned(),
            place: None,
        },
        ..TalkMeta::default()
    };
    let ((), events) = capture(|| {
        for sink in &registered {
            let mut copy = sink.clone_box();
            copy.begin_talk(TalkId(1), origin, &meta);
            copy.emit(carrier_cue(name, args));
        }
    });
    let (requests, opened) =
        receivers.map_or((0, Vec::new()), |(install, update, window, open)| {
            let requests =
                install.try_iter().count() + update.try_iter().count() + window.try_iter().count();
            (requests, open.try_iter().collect())
        });
    Sent {
        requests,
        opened,
        events,
    }
}

fn from_mcp() -> (ScriptOrigin, TalkSender) {
    (
        ScriptOrigin::MCP_SEND,
        TalkSender::Tool("sakurascript".to_owned()),
    )
}

#[test]
fn each_install_and_update_tag_is_sent_and_leaves_one_impact_record() {
    let mut tags: Vec<_> = samples()
        .into_iter()
        .filter(|(name, _, args)| {
            !matches!(*name, "open" | JUMP_TAG_CARRIER)
                && impact_of_command(name, args).is_some_and(|impact| impact > Impact::Low)
        })
        .map(|(name, _, args)| (name, args))
        .collect();
    assert_eq!(tags.len(), 4, "{tags:?}");
    tags.push(("execute", vec!["install", "url", URL, "nar"]));

    let talks = [
        ((ScriptOrigin::GHOST, TalkSender::Runner), "ghost"),
        (from_mcp(), "mcp:sakurascript"),
    ];
    for (name, args) in tags {
        let impact = impact_of_command(name, &args).expect("段がある").as_str();
        let tag = format!(r"\![{}]", [&[name], &args[..]].concat().join(","));
        for (talk, by) in talks.clone() {
            let level = talk.0.level.wire();
            let sent = send((name, &args), talk, false, true);
            assert_eq!(sent.requests, 1, "{tag} {by}");
            assert_eq!(sent.names(), ["script_impact"], "{tag} {by}");
            let impacts = sent.impacts();
            assert_eq!(impacts.len(), 1, "{tag} {by}");
            for (field, expected) in [
                ("impact", impact),
                ("by", by),
                ("security_level", level),
                ("ghost", "えも"),
            ] {
                assert_eq!(impacts[0].field_str(field), Some(expected), "{tag} {by}");
            }
            assert_eq!(impacts[0].field("tag"), Some(tag.as_str()), "{by}");
        }
    }
}

#[test]
fn refused_arguments_keep_their_warning_and_leave_no_impact_record() {
    let cases: [(&str, &[&str], &str); 8] = [
        ("execute", &["install"], "install_cue_unsupported"),
        (
            "execute",
            &["install", "path", "a.nar"],
            "install_cue_bad_path",
        ),
        (
            "execute",
            &["install", "url", "ftp://a/"],
            "install_cue_bad_url",
        ),
        (
            "execute",
            &["install", "url", URL, "zip"],
            "install_cue_unsupported_kind",
        ),
        ("updatebymyself", &["checkonly"], "update_cue_refused"),
        ("update", &["platform"], "update_cue_refused"),
        ("update", &["all", "checkonly"], "update_cue_refused"),
        ("updateother", &[], "update_cue_refused"),
    ];
    for (name, args, warning) in cases {
        let sent = send((name, args), from_mcp(), false, true);
        assert_eq!(sent.requests, 0, "{name} {args:?}");
        assert_eq!(sent.names(), [warning], "{name} {args:?}");
    }
}

#[test]
fn a_readonly_run_leaves_no_impact_record() {
    let cases: [(&str, &[&str], usize, &[&str]); 5] = [
        (
            "execute",
            &["install", "url", URL],
            0,
            &["readonly_refused"],
        ),
        ("execute", &["install", "path", ARCHIVE], 1, &[]),
        ("updatebymyself", &[], 1, &[]),
        ("update", &["all"], 1, &[]),
        ("updateother", &["--shell=S"], 1, &[]),
    ];
    for (name, args, requests, records) in cases {
        let sent = send((name, args), from_mcp(), true, true);
        assert_eq!(sent.requests, requests, "{name} {args:?}");
        assert_eq!(sent.names(), records, "{name} {args:?}");
    }
}

#[test]
fn a_request_without_a_receiver_leaves_only_the_send_failure() {
    let cases: [(&str, &[&str], &str); 3] = [
        (
            "execute",
            &["install", "path", ARCHIVE],
            "install_cue_send_failed",
        ),
        (
            "execute",
            &["install", "url", URL],
            "install_cue_send_failed",
        ),
        ("update", &["all"], "update_cue_send_failed"),
    ];
    for (name, args, failure) in cases {
        let sent = send((name, args), from_mcp(), false, false);
        assert_eq!(sent.names(), [failure], "{name} {args:?}");
    }
}

#[test]
fn a_copy_forgets_the_caller_of_the_talk_it_was_copied_from() {
    let (install_tx, _install_rx) = crate::seat_cues::test_support::bound_channel();
    let (update_tx, _update_rx) = crate::seat_cues::test_support::bound_channel();
    let cases: [(Box<dyn BootCueSink>, &str, &[&str]); 2] = [
        (
            Box::new(InstallCueSink::with_readonly(install_tx, false)),
            "execute",
            &["install", "path", ARCHIVE],
        ),
        (
            Box::new(UpdateCueSink::with_readonly(update_tx, false)),
            "update",
            &["all"],
        ),
    ];
    for (mut sink, name, args) in cases {
        sink.begin_talk(TalkId(1), ScriptOrigin::GHOST, &TalkMeta::default());
        let mut copy = sink.clone_box();
        let ((), events) = capture(|| copy.emit(carrier_cue(name, args)));
        let by: Vec<_> = events
            .iter()
            .filter(|ev| ev.target == IMPACT_TARGET)
            .map(|ev| ev.field_str("by"))
            .collect();
        assert_eq!(by, [Some("unknown")], "{name}");
    }
}

#[test]
fn low_tags_reach_every_recording_sink_and_add_no_record() {
    let tags: Vec<_> = samples()
        .into_iter()
        .filter_map(|(name, _, args)| Some((name, impact_of_command(name, &args)?, args)))
        .collect();
    let low = tags.iter().filter(|(_, impact, _)| *impact == Impact::Low);
    assert!((1..tags.len()).contains(&low.count()), "{tags:?}");

    for talk in [(ScriptOrigin::GHOST, TalkSender::Runner), from_mcp()] {
        for (name, impact, args) in &tags {
            let sent = send((name, args), talk.clone(), false, true);
            let case = format!("{name} {args:?} {talk:?}");
            assert_eq!(sent.delivered(), 3, "{case}");
            // 中と高の行は、同じ足場が記録を見落とさないことの対照になる。
            assert_eq!(sent.marks(), usize::from(*impact > Impact::Low), "{case}");
            if *impact == Impact::Low {
                assert!(sent.names().is_empty(), "{case}: {:?}", sent.names());
            }
        }
    }
}

#[test]
fn unimplemented_medium_and_high_tags_add_no_record() {
    let ledger = ConsumerLedger::canonical();
    let tags: Vec<(&str, Vec<&str>)> = IMPACT_ROWS
        .iter()
        .filter(|row| row.impact > Impact::Low)
        .filter_map(|row| match row.form {
            TagForm::Command {
                name,
                first,
                second,
            } if ledger.consumer_of(name, first).is_none() => {
                let second = match second {
                    Second::Any => Some("localhost"),
                    Second::Is(word) => Some(word),
                    Second::Written => Some(r"C:\a.nar"),
                    Second::Omitted => None,
                };
                Some((name, first.into_iter().chain(second).collect()))
            }
            _ => None,
        })
        .collect();
    assert!(
        tags.contains(&("execute", vec!["ping", "localhost"])),
        "{tags:?}"
    );

    for (name, args) in &tags {
        assert!(impact_of_command(name, args) > Some(Impact::Low), "{name}");
        let sent = send((name, args), from_mcp(), false, true);
        assert_eq!(sent.delivered(), 3, "{name} {args:?}");
        assert_eq!(sent.marks(), 0, "{name} {args:?}");
        assert!(sent.names().is_empty(), "{name}: {:?}", sent.names());
    }
    let implemented = send(
        ("execute", &["install", "path", ARCHIVE]),
        from_mcp(),
        false,
        true,
    );
    assert_eq!((implemented.delivered(), implemented.marks()), (3, 1));
}

/// 受け付けられるまで送り直す時間の上限。
const ACCEPT_WITHIN: Duration = Duration::from_secs(60);

#[test]
fn a_script_sent_by_mcp_leaves_exactly_one_impact_record() {
    const TAG: &str = r"\![updateother,--shell=在りもしない名前]";
    let ((), events) = capture(|| {
        let shiori = FakeShiori::Scripted(Box::new(|| {
            standard_script(r"\0A\e").get("OnProbe", Ok(None))
        }));
        let mut rig = switch_rig(vec![("A", shiori)]);
        rig.world.insert_resource(WintfTaskPool::with_threads(1));
        rig.wire_app_memory();
        rig.plant_boot_record("A");
        rig.boot("A");
        let (requests, inbox) = mpsc::channel();
        crate::mcp::install(&mut rig.world, inbox);

        // 起動の挨拶の再生が終わるまでは断られる。
        let started = Instant::now();
        loop {
            let (request, pending) = ToolRequest::new(ToolCall::Sakurascript(sakurascript::Args {
                script: format!(r"{TAG}\![raise,OnProbe]\e"),
                ghost_name: None,
                strict: None,
            }));
            requests.send(request).expect("窓口は開いている");
            let mut answer = None;
            assert!(
                rig.pump_talking_until(|_| {
                    answer = pending.try_answer().ok().flatten().map(|a| a.outcome);
                    answer.is_some()
                }),
                "sakurascript の答えが届かない"
            );
            if answer == Some(outcome::ok("")) {
                break;
            }
            let busy = outcome::ng("the ghost cannot accept a script now");
            assert_eq!(answer, Some(busy));
            assert!(
                started.elapsed() < ACCEPT_WITHIN,
                "起動の挨拶が終わらず、台本が受け付けられない"
            );
        }

        // 後ろの `raise` が届いたら、窓口が前の要求を取り出す回りをもう 1 回だけ回す。
        let mut turns_after_probe = 0;
        assert!(
            rig.pump_talking_until(|rig| {
                let probed =
                    rig.calls("A").iter().flatten().any(
                        |call| matches!(call, RecordedCall::Get { id, .. } if id == "OnProbe"),
                    );
                turns_after_probe += usize::from(probed);
                turns_after_probe == 2
            }),
            "台本の最後のタグまで再生されない"
        );
        assert!(rig.shutdown(), "ゴーストを降ろせない");
    });

    let impacts: Vec<_> = events
        .iter()
        .filter(|ev| ev.target == IMPACT_TARGET)
        .collect();
    assert_eq!(impacts.len(), 1, "{impacts:?}");
    for (field, expected) in [
        ("event", "script_impact"),
        ("impact", "medium"),
        ("by", "mcp:sakurascript"),
    ] {
        assert_eq!(impacts[0].field_str(field), Some(expected));
    }
    assert_eq!(impacts[0].field("tag"), Some(TAG));

    // 名前が引けずに断られ、取りに行くスレッドは起きない。
    let update: Vec<_> = events
        .iter()
        .filter_map(|ev| Some((ev.field_str("event")?, ev)))
        .filter(|(name, _)| name.starts_with("update_"))
        .collect();
    let refused: Vec<_> = update
        .iter()
        .filter(|(_, ev)| ev.level <= tracing::Level::INFO)
        .map(|(name, ev)| (*name, ev.field_str("reason"), ev.field("verdict")))
        .collect();
    assert_eq!(
        refused,
        [
            ("update_target_skipped", Some("name_not_found"), None),
            ("update_refused", Some("script"), Some("NoTargets")),
        ]
    );
    assert!(
        update
            .iter()
            .all(|(name, _)| *name != "update_worker_spawned")
    );
}
