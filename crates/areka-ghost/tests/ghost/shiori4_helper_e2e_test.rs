//! 実際の helper のプロセスと試験用の v4 DLL を `real_connect` で結ぶ e2e。
//!
//! 今の機械の arch: 起動〜挨拶〜終了・`OnTestDir` の形・受け側の口までの問い合わせ／post／log・
//! descript の文字コードの宣言があっても UTF-8 で通ること。i686: 接尾辞なしの i686 の DLL・接尾辞つきとの
//! 並び・壊れた接尾辞つきの候補を飛ばす道。

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use areka_ghost::shiori_wiring::real_connect;
use areka_ghost::ticker::TickerConfig;
use areka_ghost::{GhostBootOptions, ShioriWiring, SystemVarWiring, TickerMode, boot};
use areka_kanade::ShioriBackend;
use areka_parsers::charset::DefaultEncoding;
use areka_sakura::contract::CueCommand;
use areka_shiori_client::{ExitKind, HostAnswer, HostRequestSink};
use log_capture_kit::{CapturedEvent, capture};

use crate::common::run_bounded_shutdown;
use crate::shiori4_fixture::{PLAIN_DLL, V4Ghost, helpers, host_v4_dll, i686_v4_dll, suffixed_dll};
use crate::spine_e2e_test::RecordingSink;

const WAIT_BOUND: Duration = Duration::from_secs(60);
const SHUTDOWN_BOUND: Duration = Duration::from_secs(30);

#[derive(Default)]
struct HostRecorder {
    requests: Mutex<Vec<String>>,
    posts: Mutex<Vec<String>>,
    logs: Mutex<Vec<String>>,
}

impl HostRequestSink for HostRecorder {
    fn request(&self, request: &str) -> HostAnswer {
        self.requests.lock().unwrap().push(request.to_owned());
        HostAnswer {
            status: 200,
            body: format!("Value: answer {request}\r\n"),
        }
    }

    fn post(&self, message: String) {
        self.posts.lock().unwrap().push(message);
    }

    fn log(&self, _level: i32, message: &str) {
        self.logs.lock().unwrap().push(message.to_owned());
    }
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + WAIT_BOUND;
    while !done() {
        assert!(Instant::now() < until, "{what} が上限の中で起きない");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// `real_connect` を今のスレッドで走らせ、接続と、その間の記録を返す。
fn connect(
    ghost: &V4Ghost,
    sink: Arc<HostRecorder>,
) -> (Box<dyn ShioriBackend>, Vec<CapturedEvent>) {
    let mount = ghost.shiori_mount();
    let (backend, events) =
        capture(|| real_connect(helpers(), mount, DefaultEncoding::Utf8, sink)());
    (
        backend.unwrap_or_else(|e| panic!("real_connect が失敗: {e}")),
        events,
    )
}

fn events<'a>(all: &'a [CapturedEvent], name: &str) -> Vec<&'a CapturedEvent> {
    all.iter()
        .filter(|e| e.field_str("event") == Some(name))
        .collect()
}

/// `shiori_entry_resolved` が 1 行で、読んだ DLL・helper の arch・口が期待どおり。
fn assert_resolved(all: &[CapturedEvent], dll: &str, helper_arch: &str) {
    let resolved = events(all, "shiori_entry_resolved");
    assert_eq!(resolved.len(), 1, "{all:?}");
    assert_eq!(resolved[0].field_str("dll"), Some(dll), "{all:?}");
    assert_eq!(
        resolved[0].field("helper_arch"),
        Some(helper_arch),
        "{all:?}"
    );
    assert_eq!(resolved[0].field_str("entry"), Some("shiori4"), "{all:?}");
}

fn expected_dir(ghost: &V4Ghost) -> String {
    let dir = std::path::absolute(ghost.master())
        .expect("absolute")
        .display()
        .to_string();
    format!("{dir}\\")
}

fn get(backend: &mut Box<dyn ShioriBackend>, id: &str, reference0: &str) -> Option<String> {
    backend
        .get(id, &[reference0.to_owned()], None)
        .unwrap_or_else(|e| panic!("{id} の往復が失敗: {e:?}"))
}

fn unload(mut backend: Box<dyn ShioriBackend>) {
    assert_eq!(backend.unload().expect("unload"), ExitKind::Clean);
}

#[cfg(target_arch = "x86_64")]
const HOST_HELPER_ARCH: &str = "X64";
#[cfg(target_arch = "aarch64")]
const HOST_HELPER_ARCH: &str = "Arm64";

#[test]
fn shiori4_v4_ghost_boots_greets_and_shuts_down_through_the_real_helper() {
    let ghost = V4Ghost::new("shiori4-e2e-boot", "");
    ghost.place_dll(&host_v4_dll(), &suffixed_dll());

    let text_sink = RecordingSink::new();
    let records = text_sink.records();
    let options = GhostBootOptions {
        strict_judges: None,
        ghost_root: ghost.root().to_path_buf(),
        default_encoding: DefaultEncoding::Utf8,
        shiori: ShioriWiring::Custom(Box::new(real_connect(
            helpers(),
            ghost.shiori_mount(),
            DefaultEncoding::Utf8,
            Arc::new(HostRecorder::default()),
        ))),
        parallel_sinks: Vec::new(),
        sinks: vec![Box::new(text_sink)],
        system_vars: SystemVarWiring::Custom(crate::common::test_system_vars()),
        app_profile_dir: None,
        ticker: TickerMode::Real(TickerConfig::default()),
    };
    let runtime = boot(options).expect("v4 のゴーストは起動する");

    wait_until("挨拶の台詞が演出に届く", || {
        records
            .lock()
            .unwrap()
            .iter()
            .any(|cue| cue.command == CueCommand::Text("shiori_v4 hello".to_owned()))
    });
    run_bounded_shutdown("shiori4 v4 shutdown", SHUTDOWN_BOUND, runtime);
}

/// 本番の結線（`ShioriWiring::Helper`・本体の受け側）で起こしたゴーストが、普通の終了で上限の中に降りる。
///
/// # 非空虚性
/// 受け側が持つ `down_tx` の複製を終了の手順で閉じないと、`down-relay` の join が戻らず上限で赤。
#[test]
fn shiori4_helper_wiring_with_the_ghost_host_sink_shuts_down_within_the_bound() {
    let ghost = V4Ghost::new("shiori4-e2e-wiring", "");
    ghost.place_dll(&host_v4_dll(), &suffixed_dll());

    let text_sink = RecordingSink::new();
    let records = text_sink.records();
    let options = GhostBootOptions {
        strict_judges: None,
        ghost_root: ghost.root().to_path_buf(),
        default_encoding: DefaultEncoding::Utf8,
        shiori: ShioriWiring::Helper {
            helper_dir: ghost.helper_dir(),
        },
        parallel_sinks: Vec::new(),
        sinks: vec![Box::new(text_sink)],
        system_vars: SystemVarWiring::Custom(crate::common::test_system_vars()),
        app_profile_dir: None,
        ticker: TickerMode::Real(TickerConfig::default()),
    };
    let runtime = boot(options).expect("v4 のゴーストは本番の結線で起動する");

    wait_until("挨拶の台詞が演出に届く", || {
        records
            .lock()
            .unwrap()
            .iter()
            .any(|cue| cue.command == CueCommand::Text("shiori_v4 hello".to_owned()))
    });
    run_bounded_shutdown("shiori4 helper wiring shutdown", SHUTDOWN_BOUND, runtime);
}

#[test]
fn shiori4_host_arch_dll_passes_dir_and_reaches_the_sink_over_utf8_despite_forceencoding() {
    let ghost = V4Ghost::new("shiori4-e2e-host", "shiori.forceencoding,Shift_JIS\n");
    ghost.place_dll(&host_v4_dll(), &suffixed_dll());
    let sink = Arc::new(HostRecorder::default());

    let (mut backend, log) = connect(&ghost, Arc::clone(&sink));
    assert_resolved(&log, &suffixed_dll(), HOST_HELPER_ARCH);
    let fixed = events(&log, "charset_fixed_utf8");
    assert_eq!(fixed.len(), 1, "{log:?}");
    assert_eq!(fixed[0].field_str("forceencoding"), Some("Shift_JIS"));

    let dir = get(&mut backend, "OnTestDir", "").expect("OnTestDir は Value を返す");
    assert_eq!(dir, expected_dir(&ghost));
    assert!(std::path::Path::new(&dir).is_absolute(), "{dir}");
    assert!(
        !dir.contains('/') && dir.ends_with('\\') && !dir.ends_with("\\\\"),
        "{dir}"
    );

    let reply = get(&mut backend, "OnTestQuery", "GET 問い合わせ");
    assert_eq!(
        reply.as_deref(),
        Some(shiori_v4::query_value(200, "Value: answer GET 問い合わせ\r\n".as_bytes()).as_str())
    );
    assert!(
        sink.requests
            .lock()
            .unwrap()
            .iter()
            .any(|r| r == "GET 問い合わせ"),
        "{:?}",
        sink.requests.lock().unwrap()
    );

    assert_eq!(get(&mut backend, "OnTestPost", "ぽすと"), None);
    assert_eq!(get(&mut backend, "OnTestLog", "ろぐ"), None);
    wait_until("post と log が受け側の口に届く", || {
        sink.posts.lock().unwrap().iter().any(|p| p == "ぽすと")
            && sink.logs.lock().unwrap().iter().any(|l| l == "ろぐ")
    });

    unload(backend);
}

#[test]
fn shiori4_plain_i686_dll_selects_the_i686_helper_and_loads_v4() {
    let ghost = V4Ghost::new("shiori4-e2e-i686", "");
    ghost.place_dll(&i686_v4_dll(), PLAIN_DLL);

    let (mut backend, log) = connect(&ghost, Arc::default());
    assert_resolved(&log, PLAIN_DLL, "X86");
    assert!(
        events(&log, "shiori_dll_candidate_skipped").is_empty(),
        "{log:?}"
    );
    assert_eq!(
        get(&mut backend, "OnTestDir", ""),
        Some(expected_dir(&ghost))
    );
    unload(backend);
}

#[test]
fn shiori4_suffixed_dll_wins_over_the_plain_i686_dll() {
    let ghost = V4Ghost::new("shiori4-e2e-both", "");
    ghost
        .place_dll(&host_v4_dll(), &suffixed_dll())
        .place_dll(&i686_v4_dll(), PLAIN_DLL);

    let (backend, log) = connect(&ghost, Arc::default());
    assert_resolved(&log, &suffixed_dll(), HOST_HELPER_ARCH);
    unload(backend);
}

#[test]
fn shiori4_broken_suffixed_candidate_is_skipped_and_the_i686_helper_boots() {
    let ghost = V4Ghost::new("shiori4-e2e-broken", "");
    ghost
        .place_bytes(&suffixed_dll(), b"not a PE image")
        .place_dll(&i686_v4_dll(), PLAIN_DLL);

    let (mut backend, log) = connect(&ghost, Arc::default());
    let skipped = events(&log, "shiori_dll_candidate_skipped");
    assert_eq!(skipped.len(), 1, "{log:?}");
    assert!(
        skipped[0]
            .field_str("file")
            .or(skipped[0].field("file"))
            .is_some_and(|f| f.contains(&suffixed_dll())),
        "{log:?}"
    );
    assert_resolved(&log, PLAIN_DLL, "X86");
    assert_eq!(
        get(&mut backend, "OnTestDir", ""),
        Some(expected_dir(&ghost))
    );
    unload(backend);
}
