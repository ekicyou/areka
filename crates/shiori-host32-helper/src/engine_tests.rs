//! 試験用の v4 DLL と従来の口の偽の DLL を `ShioriEngine` で直に読む試験（x64 と i686 の両方で走る）。

use super::*;
use crate::proxy_test_support::TestRoot;
use crate::relay_host::QuerySlot;
use shiori_host32_ipc::frames::{V4Method, decode_v4_reply, encode_v4_call};
use std::path::PathBuf;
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

/// 新しい根へ試験用の v4 DLL を `file_name` で写す。返り値は（根、写した DLL、末尾に区切りを足した根の文字列）。
fn v4_copy(tag: &str, file_name: &str) -> (TestRoot, PathBuf, String) {
    let root = TestRoot::new(tag);
    let dll = root.path().join(file_name);
    std::fs::copy(shiori_v4::locate_built_dll(), &dll).expect("copy shiori_v4.dll into load_dir");
    let dir = format!("{}\\", root.path().display());
    (root, dll, dir)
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

/// 今の機械の arch で建てた従来の口だけの偽の DLL（`shiori.dll`）。無ければ建て方を書いて panic する。
#[cfg(not(target_arch = "x86"))]
fn native_legacy_testdll() -> PathBuf {
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..\\..\\target");
    ["debug", "release"]
        .iter()
        .map(|profile| target.join(profile).join("shiori.dll"))
        .find(|p| p.is_file())
        .unwrap_or_else(|| {
            panic!(
                "shiori.dll for this machine's arch not found under {}. Build it first: \
                 `cargo build -p shiori-host32-testdll`",
                target.display()
            )
        })
}

#[cfg(not(target_arch = "x86"))]
#[test]
fn legacy_only_dll_is_refused_outside_x86() {
    let root = TestRoot::new("engine-legacy-native");
    let dll = root.path().join("shiori.dll");
    std::fs::copy(native_legacy_testdll(), &dll).expect("copy shiori.dll into load_dir");
    match ShioriEngine::load(&dll, root.path(), relay()) {
        Err(EngineLoadError::Discover(FailReason::NoAllowedEntry)) => {}
        Err(e) => panic!("expected NoAllowedEntry, got {e:?}"),
        Ok((_, ack)) => panic!("legacy-only DLL loaded as {ack:?}"),
    }
}

#[cfg(target_arch = "x86")]
#[test]
fn x86_still_loads_shiori_dll_through_the_legacy_entry() {
    let (root, dll) = crate::proxy_test_support::copy_testdll_into_unique_target_dir("engine-load");
    let (mut engine, ack) = ShioriEngine::load(&dll, root.path(), relay()).expect("legacy load");
    assert_eq!(ack, LoadAck::Legacy);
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
