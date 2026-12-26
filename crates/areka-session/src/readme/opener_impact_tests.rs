//! 開く系のタグの「開いた」記録に段と出どころが付くことのテスト。
//!
//! 受け口 → 説明書の取り出しの段 → 開く処理を、テストのスレッドで通す。OS は偽物だけ。

use std::sync::mpsc;

use areka_ghost::sink::{BootCueSink, TalkMeta, TalkSender};
use areka_kanade::talk::{ScriptOrigin, TalkId};
use areka_parsers::sakura::JUMP_TAG_CARRIER;
use areka_placement::seat::GhostSeatId;
use areka_runtime::consumer_ledger::test_support::{carrier_cue, samples};
use areka_runtime::impact_table::{Impact, impact_of_command};
use dola::cue::CueSink as _;
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;

use super::super::destination::classify;
use super::super::opener_test_support::{
    FakeOs, build_ghost_root, dest_of, ghost_root, open_context,
};
use super::{OpenContext, OpenJob, Opener, serve};
use crate::readme::readme_cue::ReadmeCueSink;
use crate::readme::{ReadmeRequest, bind_pending_readme, drain_readme_requests, wire_readme};

/// 見本の行き先（`notepad.exe`・`a.txt`・フォルダ `x`）を持つ最小のゴースト。
struct Fixture {
    _tmp: TempPath,
    ctx: OpenContext,
}

impl Fixture {
    fn new() -> Self {
        let tmp = TempPath::new("open-ext-impact");
        let root = build_ghost_root(&tmp, ("g", "G"), &[("s", "S")], &[]);
        let ctx = open_context(&root);
        let master = ghost_root(&ctx).join("ghost").join("master");
        std::fs::create_dir(master.join("x")).unwrap();
        for file in ["notepad.exe", "a.txt"] {
            std::fs::write(master.join(file), b"x").unwrap();
        }
        Fixture { _tmp: tmp, ctx }
    }

    /// このゴーストが `origin`・`sender` のトークを始めた受け口と、要求の受信端。
    fn sink(
        &self,
        origin: ScriptOrigin,
        sender: TalkSender,
    ) -> (ReadmeCueSink, mpsc::Receiver<ReadmeRequest>) {
        let (tx, rx) = mpsc::channel();
        let mut sink = ReadmeCueSink::new(tx);
        let meta = TalkMeta {
            sender,
            runner: self.ctx.runner.clone(),
            ..TalkMeta::default()
        };
        sink.begin_talk(TalkId(1), origin, &meta);
        (sink, rx)
    }
}

/// 受けた要求を取り出しの段へ通し、開くスレッドがあれば偽の OS で開くまで回す。
fn drain(rx: mpsc::Receiver<ReadmeRequest>, os: &mut FakeOs, has_opener: bool) {
    let mut world = bevy_ecs::world::World::new();
    wire_readme(&mut world, Vec::new(), rx);
    bind_pending_readme(&mut world, GhostSeatId::FIRST);
    let (job_tx, job_rx) = mpsc::channel();
    // 開くスレッドが無い形では送り口をここで捨て、`serve` が待ち続けないようにする。
    if has_opener {
        world.insert_resource(Opener::from_sender(job_tx));
    } else {
        drop(job_tx);
    }
    drain_readme_requests(&mut world);
    drop(world);
    serve(job_rx, os);
}

/// 台本の 1 タグを受け口から偽の OS まで通し、出た記録と呼び出しを返す。
fn play(
    fx: &Fixture,
    (name, args): (&str, &[&str]),
    mut os: FakeOs,
    has_opener: bool,
) -> (Vec<CapturedEvent>, FakeOs) {
    let (mut sink, rx) = fx.sink(ScriptOrigin::MCP_SEND, mcp());
    let ((), events) = capture(|| {
        sink.emit(carrier_cue(name, args));
        drain(rx, &mut os, has_opener);
    });
    (events, os)
}

fn mcp() -> TalkSender {
    TalkSender::Tool("sakurascript".to_owned())
}

/// 欄の値（文字列で渡した欄は生の値、`%` で渡した欄は表示の形）。
fn val<'a>(ev: &'a CapturedEvent, name: &str) -> Option<&'a str> {
    ev.field_str(name).or_else(|| ev.field(name))
}

fn named<'a>(events: &'a [CapturedEvent], event: &str) -> Vec<&'a CapturedEvent> {
    events
        .iter()
        .filter(|e| val(e, "event") == Some(event))
        .collect()
}

fn impact_of_record(ev: &CapturedEvent) -> [Option<&str>; 3] {
    ["impact", "by", "security_level"].map(|name| val(ev, name))
}

#[test]
fn each_open_tag_leaves_one_opened_record_with_impact_and_caller() {
    let fx = Fixture::new();
    let tags: Vec<_> = samples()
        .into_iter()
        .filter_map(|(name, _, params)| {
            let impact = impact_of_command(name, &params).filter(|i| *i > Impact::Low)?;
            classify(name, &params).map(|_| (name, params, impact))
        })
        .collect();
    assert_eq!(tags.len(), 6, "開く系の見本: {tags:?}");

    let origins = [
        (ScriptOrigin::GHOST, TalkSender::Runner, "ghost"),
        (ScriptOrigin::MCP_SEND, mcp(), "mcp:sakurascript"),
    ];
    for (name, mut params, impact) in tags {
        // 見本の `C:\x` は実在しないので、ゴーストの中のフォルダに替える。
        if params.first() == Some(&"explorer") {
            params[1] = "x";
        }
        for (origin, sender, by) in origins.clone() {
            let level = origin.level.wire();
            let (mut sink, rx) = fx.sink(origin, sender);
            let mut os = FakeOs::default();
            let ((), events) = capture(|| {
                sink.emit(carrier_cue(name, &params));
                drain(rx, &mut os, true);
            });

            let case = format!("{name} {params:?} {by}: {events:?}");
            assert_eq!(os.calls.len(), 1, "{case}");
            let stamped: Vec<_> = events
                .iter()
                .filter(|e| val(e, "impact").is_some())
                .collect();
            assert_eq!(stamped.len(), 1, "{case}");
            let ev = stamped[0];
            assert_eq!(val(ev, "event"), Some("open_external"), "{case}");
            assert_eq!(named(&events, "open_external").len(), 1, "{case}");
            assert_eq!(
                impact_of_record(ev),
                [Some(impact.as_str()), Some(by), Some(level)],
                "{case}"
            );
            let names: Vec<_> = ev.fields.iter().map(|(n, _)| n.as_str()).collect();
            let at = names.iter().position(|n| *n == "event").unwrap() + 1;
            assert_eq!(names[at..at + 3], ["impact", "by", "security_level"]);
        }
    }
}

#[test]
fn failures_before_the_os_carry_impact_and_caller_without_an_opened_record() {
    let fx = Fixture::new();
    let level = ScriptOrigin::MCP_SEND.level.wire();
    let cases = [
        ("nope.txt", true, "open_external_failed"),
        ("a.txt", false, "open_external_dropped"),
    ];
    for (path, has_opener, event) in cases {
        let tag = ("open", &["editor", path][..]);
        let (events, os) = play(&fx, tag, FakeOs::default(), has_opener);
        assert_eq!(os.calls.len(), 0, "{events:?}");
        assert!(named(&events, "open_external").is_empty(), "{events:?}");
        let failed = named(&events, event);
        assert_eq!(failed.len(), 1, "{events:?}");
        assert_eq!(
            impact_of_record(failed[0]),
            [Some("high"), Some("mcp:sakurascript"), Some(level)],
            "{events:?}"
        );
    }
}

#[test]
fn an_os_refusal_stamps_only_the_opened_record() {
    let fx = Fixture::new();
    let tag = ("open", &["browser", "https://example.com/"][..]);
    let (events, os) = play(&fx, tag, FakeOs::returning(&[Err(5)]), true);
    assert_eq!(os.calls.len(), 1);
    let opened = named(&events, "open_external");
    assert_eq!(opened.len(), 1, "{events:?}");
    assert_eq!(val(opened[0], "impact"), Some("high"));
    let failed = named(&events, "open_external_failed");
    assert_eq!(failed.len(), 1, "{events:?}");
    assert_eq!(impact_of_record(failed[0]), [None; 3], "{events:?}");
}

#[test]
fn bad_arguments_leave_only_the_warning() {
    let fx = Fixture::new();
    for tag in [
        ("open", &["file"][..]),
        (JUMP_TAG_CARRIER, &["nowhere"][..]),
    ] {
        let (events, os) = play(&fx, tag, FakeOs::default(), true);
        assert_eq!(os.calls.len(), 0);
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0].level, tracing::Level::WARN);
        assert_eq!(val(&events[0], "event"), Some("open_external_rejected"));
        assert_eq!(impact_of_record(&events[0]), [None; 3]);
    }
}

#[test]
fn a_readme_record_has_no_impact_fields() {
    let fx = Fixture::new();
    let job = OpenJob {
        destination: dest_of("open", &["editor", "a.txt"]),
        context: fx.ctx.clone(),
    };
    let ((), events) = capture(|| super::execute(&mut FakeOs::default(), job));
    assert_eq!(events.len(), 1, "{events:?}");
    let mut names: Vec<_> = events[0]
        .fields
        .iter()
        .map(|(n, _)| n.as_str())
        .filter(|n| *n != "message")
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["destination", "event", "ghost", "kind", "tag", "verb"]
    );
}

#[test]
fn a_cloned_sink_does_not_keep_the_previous_caller() {
    let fx = Fixture::new();
    let (sink, rx) = fx.sink(ScriptOrigin::MCP_SEND, mcp());
    let mut clone = sink.clone_box();
    let mut os = FakeOs::default();
    let ((), events) = capture(|| {
        clone.emit(carrier_cue("open", &["browser", "https://example.com/"]));
        drain(rx, &mut os, true);
    });
    let opened = named(&events, "open_external");
    assert_eq!(opened.len(), 1, "{events:?}");
    assert_eq!(
        impact_of_record(opened[0]),
        [Some("high"), Some("unknown"), None]
    );
}
