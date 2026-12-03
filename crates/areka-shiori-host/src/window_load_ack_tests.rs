use super::loopback_tests::stand_in_parent;
use super::*;
use crate::proxy_test_support::{TestRoot, v4_copy};
use areka_shiori_host_ipc::frames::{LoadAck, QUERY_TIMEOUT};

/// 根の `file_name` を窓に読ませて中身 `payload` の LOAD を 2 度送り、親に届いた返事と `[helper]` の行を返す。
fn loads_with(root: &TestRoot, file_name: &str, payload: &[u8]) -> (Vec<Vec<u8>>, Vec<String>) {
    let (parent, (_, _, _, all)) = stand_in_parent();
    let helper = HelperMessageWindow::create(
        u32::from_le_bytes(encode_hwnd_le(parent.hwnd())),
        root.path().to_path_buf(),
        file_name.to_string(),
        QUERY_TIMEOUT,
    )
    .expect("HelperMessageWindow 生成に失敗");
    take_helper_log();
    for _ in 0..2 {
        send_copydata(
            helper.hwnd(),
            parent.hwnd(),
            MsgTag::Load,
            payload,
            REPLY_TIMEOUT,
        )
        .expect("LOAD の送出に失敗");
    }
    let log = take_helper_log();
    let acks = all.borrow().clone();
    drop(helper);
    drop(parent);
    (acks, log)
}

fn two_loads(root: &TestRoot, file_name: &str) -> (Vec<Vec<u8>>, Vec<String>) {
    loads_with(root, file_name, &[])
}

fn ack(a: LoadAck) -> Vec<u8> {
    vec![a.as_byte()]
}

fn assert_logged(log: &[String], needle: &str) {
    assert!(
        log.iter()
            .any(|l| l.starts_with("[helper]") && l.contains(needle)),
        "`{needle}` を含む [helper] の行が無い: {log:?}"
    );
}

#[test]
fn v4_dll_acks_4_and_a_second_load_returns_the_same_ack() {
    let (root, ..) = v4_copy("win-ack-v4", shiori_v4::DLL_FILE_NAME);
    let (acks, log) = two_loads(&root, shiori_v4::DLL_FILE_NAME);
    assert_eq!(acks, vec![ack(LoadAck::V4), ack(LoadAck::V4)]);
    assert_eq!(acks[0], [4]);
    assert!(
        !log.iter().any(|l| l.contains("LOAD に受信窓が無い")),
        "0 バイトは受信窓なしの正しい形で、行に残さない: {log:?}"
    );
}

#[test]
fn a_payload_that_is_neither_0_nor_4_bytes_loads_without_an_inbox_and_is_logged() {
    let (root, ..) = v4_copy("win-ack-odd-payload", shiori_v4::DLL_FILE_NAME);
    let (acks, log) = loads_with(&root, shiori_v4::DLL_FILE_NAME, &[1, 2]);
    assert_eq!(acks, vec![ack(LoadAck::V4), ack(LoadAck::V4)]);
    assert_logged(&log, "LOAD に受信窓が無い（中身 2 バイト）");
}

#[test]
fn v3_only_dll_acks_3() {
    let (root, ..) = v4_copy("win-ack-v3", "shiori_v4_v3.dll");
    let (acks, _) = two_loads(&root, "shiori_v4_v3.dll");
    assert_eq!(acks, vec![ack(LoadAck::V3Compat), ack(LoadAck::V3Compat)]);
    assert_eq!(acks[0], [3]);
}

#[test]
fn v4_load_failure_acks_0_and_is_logged() {
    let (root, ..) = v4_copy("win-ack-loadfail", "shiori_v4_loadfail.dll");
    let (acks, log) = two_loads(&root, "shiori_v4_loadfail.dll");
    assert_eq!(acks, vec![ack(LoadAck::Failed), ack(LoadAck::Failed)]);
    assert_eq!(acks[0], [0]);
    assert_logged(&log, "SHIORI を読めない: LoadFailed");
    assert!(
        !log.iter().any(|l| l.contains("LOAD 失敗")),
        "Discover の失敗は engine の行だけ: {log:?}"
    );
}

#[test]
fn a_missing_dll_acks_0_and_the_open_failure_is_logged() {
    let root = TestRoot::new("win-ack-missing");
    let (acks, log) = two_loads(&root, "absent.dll");
    assert_eq!(acks, vec![ack(LoadAck::Failed), ack(LoadAck::Failed)]);
    assert_logged(&log, "Open");
}

#[cfg(target_arch = "x86")]
#[test]
fn legacy_dll_acks_1_on_x86() {
    let (root, _) =
        crate::proxy_test_support::copy_testdll_into_unique_target_dir("win-ack-legacy");
    let (acks, _) = two_loads(&root, "shiori.dll");
    assert_eq!(acks, vec![ack(LoadAck::Legacy), ack(LoadAck::Legacy)]);
    assert_eq!(acks[0], [1]);
}

#[cfg(not(target_arch = "x86"))]
#[test]
fn legacy_only_dll_acks_0_outside_x86() {
    let root = TestRoot::new("win-ack-legacy-native");
    std::fs::copy(
        crate::proxy_test_support::native_legacy_testdll(),
        root.path().join("shiori.dll"),
    )
    .expect("copy shiori.dll into load_dir");
    let (acks, _) = two_loads(&root, "shiori.dll");
    assert_eq!(acks, vec![ack(LoadAck::Failed), ack(LoadAck::Failed)]);
}
