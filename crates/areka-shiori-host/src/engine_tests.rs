//! 試験用の v4 DLL と従来の口の偽の DLL を `ShioriEngine` で直に読む試験（x64 と i686 の両方で走る）。

use super::*;
use crate::log::take_helper_log;
#[cfg(not(target_arch = "x86"))]
use crate::proxy_test_support::native_legacy_testdll;
use crate::proxy_test_support::{TestRoot, v4_copy};
use crate::relay_host::QuerySlot;
use areka_shiori_host_ipc::frames::{V4Method, decode_v4_reply, encode_v4_call};
use std::sync::Arc;
use std::time::Duration;

fn relay() -> RelayHost {
    RelayHost::new(
        0,
        None,
        Arc::new(QuerySlot::default()),
        None,
        Duration::from_millis(100),
    )
}

fn load_v4(tag: &str) -> (TestRoot, ShioriEngine, String) {
    let (root, dll, dir) = v4_copy(tag, shiori_v4::DLL_FILE_NAME);
    let (engine, ack) = ShioriEngine::load(&dll, Path::new(&dir), relay()).expect("v4 load");
    assert_eq!(ack, LoadAck::V4);
    (root, engine, dir)
}

fn v4_call(engine: &mut ShioriEngine, method: V4Method, headers: &str) -> (i32, Vec<u8>) {
    let reply = engine.request(&encode_v4_call(method, headers));
    let (status, body) = decode_v4_reply(&reply).expect("v4 reply frame");
    (status, body.to_vec())
}

#[test]
fn v4_dll_loads_as_v4_and_answers_on_boot() {
    let (_root, mut engine, _) = load_v4("engine-v4-boot");
    let (status, body) = v4_call(&mut engine, V4Method::Request, "ID: OnBoot\r\n");
    assert_eq!(status, 200);
    assert_eq!(
        body,
        format!("Value: {}\r\n", shiori_v4::GREETING).into_bytes()
    );
    engine.close();
}

#[test]
fn v4_notify_returns_the_status_and_an_empty_body() {
    let (_root, mut engine, _) = load_v4("engine-v4-notify");
    assert_eq!(
        v4_call(&mut engine, V4Method::Notify, "ID: OnBoot\r\n"),
        (204, Vec::new())
    );
}

#[test]
fn v4_body_that_is_not_utf8_stays_raw_bytes() {
    let (_root, mut engine, _) = load_v4("engine-v4-badutf8");
    let (status, body) = v4_call(&mut engine, V4Method::Request, "ID: OnTestBadUtf8\r\n");
    assert_eq!(status, 200);
    assert_eq!(body, b"Value: \xff\xfe\r\n");
}

#[test]
fn v4_load_dir_reaches_the_shiori_in_the_form_passed() {
    let (_root, mut engine, dir) = load_v4("engine-v4-dir");
    assert!(Path::new(&dir).is_absolute() && dir.ends_with('\\') && !dir.contains('/'));
    let (status, body) = v4_call(&mut engine, V4Method::Request, "ID: OnTestDir\r\n");
    assert_eq!(status, 200);
    assert_eq!(body, format!("Value: {dir}\r\n").into_bytes());
}

#[test]
fn v4_broken_frame_is_500_with_an_empty_body() {
    let (_root, mut engine, _) = load_v4("engine-v4-broken");
    let reply = engine.request(&[]);
    assert_eq!(decode_v4_reply(&reply), Ok((500, &[][..])));
}

#[test]
fn v4_panic_returns_the_negative_status_and_poisons() {
    let (_root, mut engine, _) = load_v4("engine-v4-panic");
    assert!(!engine.is_poisoned());
    let (status, body) = v4_call(&mut engine, V4Method::Request, "ID: OnTestPanic\r\n");
    assert_eq!((status, body), (shiori4_host::SHIORI_E_PANIC, Vec::new()));
    assert!(engine.is_poisoned());
}

#[test]
fn v4_pump_after_a_post_does_not_disturb_the_round_trip() {
    let (_root, mut engine, _) = load_v4("engine-v4-pump");
    let (status, _) = v4_call(
        &mut engine,
        V4Method::Request,
        "ID: OnTestPost\r\nReference0: p\r\n",
    );
    assert_eq!(status, 204);
    engine.pump();
    let (status, _) = v4_call(&mut engine, V4Method::Request, "ID: OnBoot\r\n");
    assert_eq!(status, 200);
}

#[test]
fn v3_only_copy_loads_in_v3_compat_mode_with_full_text() {
    let (_root, dll, dir) = v4_copy("engine-v3", "shiori_v4_v3.dll");
    let (mut engine, ack) = ShioriEngine::load(&dll, Path::new(&dir), relay()).expect("v3 load");
    assert_eq!(ack, LoadAck::V3Compat);
    let res = engine.request(b"GET SHIORI/3.0\r\nCharset: UTF-8\r\nID: OnBoot\r\n\r\n");
    let text = String::from_utf8(res).expect("v3 response is UTF-8");
    assert!(text.starts_with("SHIORI/3.0 200 OK\r\n"), "{text:?}");
    assert!(text.contains(shiori_v4::GREETING), "{text:?}");
    assert_eq!(engine.request(b"GET \xff\r\n\r\n"), REQUEST_ERROR_RESPONSE);
    assert!(!engine.is_poisoned());
    engine.close();
}

#[test]
fn v4_load_failure_does_not_fall_back_to_the_legacy_entries() {
    let (_root, dll, dir) = v4_copy("engine-loadfail", "shiori_v4_loadfail.dll");
    match ShioriEngine::load(&dll, Path::new(&dir), relay()) {
        Err(EngineLoadError::Discover(FailReason::LoadFailed)) => {}
        Err(e) => panic!("expected LoadFailed, got {e:?}"),
        Ok((_, ack)) => panic!("_loadfail loaded as {ack:?}"),
    }
}

const V4_UNSUPPORTED: &str = "[helper] v4 で読めない: ";
const V3_FAILED: &str = "[helper] v3 で読めない: ";
const V4_NOT_EXPORTED: &str = "[helper] v4 で読めない: shiori_get_api の書き出しが無い";

fn load_log(tag: &str, file_name: &str) -> (bool, Vec<String>) {
    let (_root, dll, dir) = v4_copy(tag, file_name);
    take_helper_log();
    let loaded = ShioriEngine::load(&dll, Path::new(&dir), relay()).is_ok();
    (loaded, take_helper_log())
}

fn marked(line: &str) -> String {
    format!("{HELPER_DEBUG_PREFIX}{line}")
}

#[test]
fn an_entry_failure_before_a_readable_entry_is_written_once_with_the_debug_mark() {
    let (loaded, log) = load_log("engine-log-v3", "shiori_v4_v3.dll");
    assert!(loaded);
    let [line] = log.as_slice() else {
        panic!("v4 の失敗の 1 行だけのはず: {log:?}");
    };
    assert!(line.starts_with(&marked(V4_UNSUPPORTED)), "{line}");
}

#[test]
fn when_no_entry_is_readable_every_reason_is_rewritten_unmarked_before_the_final_failure() {
    let (loaded, log) = load_log("engine-log-v3-loadfail", "shiori_v4_v3_loadfail.dll");
    assert!(!loaded);
    let [v4_marked, v3_marked, v4, v3, last] = log.as_slice() else {
        panic!("印つき 2 行・印なし 2 行・最後の失敗のはず: {log:?}");
    };
    assert!(v4.starts_with(V4_UNSUPPORTED), "{v4}");
    assert!(v3.starts_with(V3_FAILED), "{v3}");
    assert_eq!([v4_marked, v3_marked], [&marked(v4), &marked(v3)]);
    assert_eq!(last, "[helper] SHIORI を読めない: LoadFailed");
}

#[cfg(target_arch = "x86")]
#[test]
fn a_legacy_load_failure_also_rewrites_the_reasons_and_leaves_the_final_line_to_the_caller() {
    const ENV_FAIL: &str = "AREKA_SHIORI_TESTDLL_LOADU_FAIL";
    let _serial = crate::proxy_test_support::LOADU_SERIAL
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let root = TestRoot::new("engine-log-loadu-fail");
    let dll = root.path().join("shiori_loadu.dll");
    std::fs::copy(crate::proxy_test_support::resolve_loadu_testdll(), &dll)
        .expect("copy shiori_loadu.dll into load_dir");
    take_helper_log();
    // SAFETY: この env を読み書きするテストは LOADU_SERIAL で直列化している。
    unsafe { std::env::set_var(ENV_FAIL, "1") };
    let result = ShioriEngine::load(&dll, root.path(), relay());
    // SAFETY: 同上（LOADU_SERIAL 保持中）。
    unsafe { std::env::remove_var(ENV_FAIL) };
    match result {
        Err(EngineLoadError::Legacy(ProxyError::LoadReturnedFalse { .. })) => {}
        Err(e) => panic!("expected LoadReturnedFalse, got {e:?}"),
        Ok((_, ack)) => panic!("failing loadu loaded as {ack:?}"),
    }
    assert_eq!(
        take_helper_log(),
        [
            marked(V4_NOT_EXPORTED),
            "[helper] SHIORI 初期化の入口: loadu".to_string(),
            V4_NOT_EXPORTED.to_string(),
        ]
    );
}

#[cfg(not(target_arch = "x86"))]
#[test]
fn legacy_only_dll_is_refused_outside_x86() {
    let root = TestRoot::new("engine-legacy-native");
    let dll = root.path().join("shiori.dll");
    std::fs::copy(native_legacy_testdll(), &dll).expect("copy shiori.dll into load_dir");
    take_helper_log();
    match ShioriEngine::load(&dll, root.path(), relay()) {
        Err(EngineLoadError::Discover(FailReason::NoAllowedEntry)) => {}
        Err(e) => panic!("expected NoAllowedEntry, got {e:?}"),
        Ok((_, ack)) => panic!("legacy-only DLL loaded as {ack:?}"),
    }
    assert_eq!(
        take_helper_log(),
        [
            marked(V4_NOT_EXPORTED),
            V4_NOT_EXPORTED.to_string(),
            "[helper] SHIORI を読めない: NoAllowedEntry".to_string(),
        ]
    );
}

#[cfg(target_arch = "x86")]
#[test]
fn x86_still_loads_shiori_dll_through_the_legacy_entry() {
    let (root, dll) = crate::proxy_test_support::copy_testdll_into_unique_target_dir("engine-load");
    take_helper_log();
    let (mut engine, ack) = ShioriEngine::load(&dll, root.path(), relay()).expect("legacy load");
    assert_eq!(ack, LoadAck::Legacy);
    assert_eq!(
        take_helper_log(),
        [
            marked(V4_NOT_EXPORTED),
            "[helper] SHIORI 初期化の入口: load".to_string(),
        ]
    );
    let res = engine.request(b"GET SHIORI/3.0\r\nCharset: UTF-8\r\nID: OnTestValue\r\n\r\n");
    assert!(
        res.starts_with(b"SHIORI/3.0 "),
        "{:?}",
        String::from_utf8_lossy(&res)
    );
    assert!(!engine.is_poisoned());
    engine.close();
}

#[cfg(target_arch = "x86")]
#[test]
fn x86_still_loads_shiori_loadu_dll_through_the_legacy_entry() {
    let _serial = crate::proxy_test_support::LOADU_SERIAL
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let root = TestRoot::new("engine-loadu");
    let dll = root.path().join("shiori_loadu.dll");
    std::fs::copy(crate::proxy_test_support::resolve_loadu_testdll(), &dll)
        .expect("copy shiori_loadu.dll into load_dir");
    let (mut engine, ack) = ShioriEngine::load(&dll, root.path(), relay()).expect("loadu load");
    assert_eq!(ack, LoadAck::Legacy);
    assert_eq!(
        engine.request(b"GET SHIORI/3.0\r\nID: OnBoot\r\n\r\n"),
        b"SHIORI/3.0 400 Bad Request\r\n\r\n"
    );
    engine.close();
}
