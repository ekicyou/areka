//! 本番の結線（`ShioriWiring::Helper`）で起こした v4 のゴーストの、問い合わせ・post・`OnHostComplete` の e2e。
//!
//! 試験用の v4 DLL は `OnTestQuery`・`OnTestPost` を MCP の NOTIFY で受けて本体の受け側へ問い合わせ・post し、
//! 受けた `OnHostComplete` のヘッダと NOTIFY の `ID` を log の 1 行へ写す。その log を全スレッドの捕捉で読む。

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use areka_ghost::sylphya_wiring::ghost_asker_id;
use areka_ghost::ticker::TickerConfig;
use areka_ghost::{
    GhostBootOptions, GhostRuntime, ShioriWiring, SystemVarWiring, TickerMode, boot,
};
use areka_kanade::KanadeMsg;
use areka_kanade::sstp::SstpNotifyOutcome;
use areka_parsers::charset::DefaultEncoding;
use areka_sakura::contract::{CueCommand, TalkCue};
use areka_sylphya::{AskerContext, DottedResolution};
use log_capture_kit::CapturedEvent;

use crate::common::run_bounded_shutdown;
use crate::shiori4_fixture::{V4Ghost, host_v4_dll, suffixed_dll};
use crate::spine_e2e_test::RecordingSink;
use crate::spine_e2e_test::global_log_probe;

const WAIT_BOUND: Duration = Duration::from_secs(60);
const SHUTDOWN_BOUND: Duration = Duration::from_secs(30);

struct Booted {
    runtime: GhostRuntime,
    cues: Arc<Mutex<Vec<TalkCue>>>,
    log: Arc<Mutex<Vec<CapturedEvent>>>,
    ghost: V4Ghost,
}

impl Booted {
    fn start(label: &str) -> Self {
        let log = global_log_probe::install();
        let ghost = V4Ghost::new(label, "");
        ghost.place_dll(&host_v4_dll(), &suffixed_dll());
        let sink = RecordingSink::new();
        let cues = sink.records();
        let options = GhostBootOptions {
            strict_judges: None,
            ghost_root: ghost.root().to_path_buf(),
            default_encoding: DefaultEncoding::Utf8,
            shiori: ShioriWiring::Helper {
                helper_dir: ghost.helper_dir(),
            },
            parallel_sinks: Vec::new(),
            sinks: vec![Box::new(sink)],
            system_vars: SystemVarWiring::Custom(crate::common::test_system_vars()),
            app_profile_dir: None,
            ticker: TickerMode::Real(TickerConfig::default()),
        };
        let runtime = boot(options).expect("v4 のゴーストは本番の結線で起動する");
        Self {
            runtime,
            cues,
            log,
            ghost,
        }
    }

    /// MCP の NOTIFY でイベントを送る。起動の手順の途中で断られたら送り直す。
    fn notify(&self, event: &str, references: &[&str]) -> SstpNotifyOutcome {
        let until = Instant::now() + WAIT_BOUND;
        loop {
            let (reply, outcome) = areka_actor::reply_channel();
            self.runtime
                .kanade()
                .send(KanadeMsg::SstpNotify {
                    event: event.to_owned(),
                    references: references.iter().map(|r| (*r).to_owned()).collect(),
                    strict: None,
                    reply,
                })
                .expect("kanade alive");
            match outcome.recv_timeout(WAIT_BOUND).expect("NOTIFY の結果") {
                SstpNotifyOutcome::NotAccepted if Instant::now() < until => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                done => return done,
            }
        }
    }

    fn post(&self, lines: &[&str]) {
        assert_eq!(
            self.notify("OnTestPost", lines),
            SstpNotifyOutcome::NoScript
        );
    }

    fn wait_text(&self, text: &str) {
        wait_until(&format!("台詞 {text} が演出に届く"), || {
            self.cues
                .lock()
                .unwrap()
                .iter()
                .any(|cue| cue.command == CueCommand::Text(text.to_owned()))
        });
    }

    fn wait_completion(&self, tag: &str) -> Vec<String> {
        wait_until(
            &format!("Tag {tag} の OnHostComplete が SHIORI に届く"),
            || completion_of(&self.log, tag).is_some(),
        );
        completion_of(&self.log, tag).unwrap().1
    }

    fn read_property(&self, name: &str) -> DottedResolution {
        let asker = AskerContext {
            asker: ghost_asker_id(&self.runtime.mount().shiori.dir),
        };
        self.runtime
            .sylphya_reader()
            .resolve_dotted_str(&asker, name)
    }
}

/// `tag` の `OnHostComplete` を試験用 DLL が写した log の位置とヘッダ。
fn completion_of(log: &Mutex<Vec<CapturedEvent>>, tag: &str) -> Option<(usize, Vec<String>)> {
    let tag_header = format!("Tag: {tag}");
    log.lock().unwrap().iter().enumerate().find_map(|(i, e)| {
        let headers = e.message().strip_prefix("shiori_v4: host complete ")?;
        let headers: Vec<String> = headers.split(" | ").map(str::to_owned).collect();
        headers.contains(&tag_header).then_some((i, headers))
    })
}

/// `ghost` の DLL が `OnClose` の NOTIFY を受けて写した log の位置。
fn close_position(log: &Mutex<Vec<CapturedEvent>>, ghost: &V4Ghost) -> Option<usize> {
    let dir = std::path::absolute(ghost.master()).expect("absolute");
    let line = format!("shiori_v4: notify OnClose dir={}\\", dir.display());
    log.lock().unwrap().iter().position(|e| e.message() == line)
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + WAIT_BOUND;
    while !done() {
        assert!(Instant::now() < until, "{what} が上限の中で起きない");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn assert_has(headers: &[String], expected: &[&str]) {
    for want in expected {
        assert!(
            headers.iter().any(|h| h == want),
            "{want} が無い: {headers:?}"
        );
    }
}

#[test]
fn shiori4_setproperty_from_the_dll_reads_back_through_getproperty_and_the_reader() {
    let g = Booted::start("shiori4-sink-e2e-property");

    let written = g.notify(
        "OnTestQuery",
        &[
            "ID: setproperty",
            "Reference0: my.flag",
            "Reference1: e2e-value",
        ],
    );
    assert_eq!(
        written,
        SstpNotifyOutcome::Script(shiori_v4::query_value(204, b""))
    );
    assert_eq!(
        g.read_property("my.flag"),
        DottedResolution::Value("e2e-value".into())
    );

    let read = g.notify("OnTestQuery", &["ID: getproperty", "Reference0: my.flag"]);
    assert_eq!(
        read,
        SstpNotifyOutcome::Script(shiori_v4::query_value(200, b"Value: e2e-value\r\n"))
    );

    run_bounded_shutdown("shiori4 sink property shutdown", SHUTDOWN_BOUND, g.runtime);
}

#[test]
fn shiori4_tagged_send_plays_and_its_completion_reaches_the_dll_as_completed() {
    let g = Booted::start("shiori4-sink-e2e-send");
    let tag = "e2e-send-tag";

    g.post(&[
        "Command: SEND",
        r"Script: \0posted-send\e",
        &format!("Tag: {tag}"),
    ]);
    g.wait_text("posted-send");

    let headers = g.wait_completion(tag);
    assert_has(
        &headers,
        &[
            "ID: OnHostComplete",
            &format!("Tag: {tag}"),
            "Status: 200",
            "Reference1: completed",
            "SenderType: internal",
        ],
    );

    run_bounded_shutdown("shiori4 sink send shutdown", SHUTDOWN_BOUND, g.runtime);
}

/// # 非空虚性
/// 列の台本が再生されれば `Status` は 204 にならず、完了を `OnClose` の後に送れば位置の比べで赤。
#[test]
fn shiori4_queued_nobreak_send_is_answered_204_before_on_close_at_shutdown() {
    let g = Booted::start("shiori4-sink-e2e-close");
    let playing = "e2e-close-playing";
    let queued = "e2e-close-queued";
    let barrier = "e2e-close-barrier";

    g.post(&[
        "Command: SEND",
        r"Script: \0hold-close\_w[49999950]\e",
        &format!("Tag: {playing}"),
    ]);
    g.wait_text("hold-close");
    g.post(&[
        "Command: SEND",
        r"Script: \0never-played\e",
        "Option: nobreak",
        &format!("Tag: {queued}"),
    ]);
    // post は同じ道を順に流れる。不正な post の 400 が届けば、その前の post は列に入っている。
    g.post(&["Command: BOGUS", &format!("Tag: {barrier}")]);
    assert_has(&g.wait_completion(barrier), &["Status: 400"]);
    assert!(
        completion_of(&g.log, queued).is_none(),
        "終了の前に完了が出た"
    );

    run_bounded_shutdown("shiori4 sink close shutdown", SHUTDOWN_BOUND, g.runtime);

    let (complete_at, headers) = completion_of(&g.log, queued).expect("列の台本の完了が届く");
    assert_has(&headers, &["Status: 204"]);
    let close_at = close_position(&g.log, &g.ghost).expect("OnClose が SHIORI に届く");
    assert!(
        complete_at < close_at,
        "OnHostComplete({complete_at}) が OnClose({close_at}) より後"
    );
    assert!(
        !g.cues
            .lock()
            .unwrap()
            .iter()
            .any(|cue| cue.command == CueCommand::Text("never-played".to_owned())),
        "列の台本が再生された"
    );
}
