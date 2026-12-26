use super::*;
use crate::bindings::{APPMODEL_ERROR_NO_PACKAGE, ERROR_INSUFFICIENT_BUFFER};

const FULL_NAME: &str = "Areka.Areka_0.4.2.0_x64__abcdefgh12345";
const FAMILY_NAME: &str = "Areka.Areka_abcdefgh12345";
const PACKAGE_DIR: &str = r"C:\Program Files\WindowsApps\Areka.Areka_0.4.2.0_x64__abcdefgh12345";
const ACCESS_DENIED: i32 = 5;

/// 本物と同じ約束（長さは終端込み・足りなければ要る長さを返す）で `text` を渡す。
unsafe fn give(text: &str, length: *mut u32, buffer: PWSTR) -> i32 {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: 呼び手 `read_text` は生きている `length` と、その長さだけ書ける `buffer` を渡す。
    unsafe {
        let capacity = std::mem::replace(&mut *length, wide.len() as u32) as usize;
        if capacity < wide.len() {
            return ERROR_INSUFFICIENT_BUFFER;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), buffer.0, wide.len());
    }
    0
}

unsafe extern "system" fn full_name(length: *mut u32, buffer: PWSTR) -> i32 {
    // SAFETY: 引数をそのまま渡すだけで、前提は `give` と同じ。
    unsafe { give(FULL_NAME, length, buffer) }
}

unsafe extern "system" fn family_name(length: *mut u32, buffer: PWSTR) -> i32 {
    // SAFETY: 引数をそのまま渡すだけで、前提は `give` と同じ。
    unsafe { give(FAMILY_NAME, length, buffer) }
}

unsafe extern "system" fn path(length: *mut u32, buffer: PWSTR) -> i32 {
    // SAFETY: 引数をそのまま渡すだけで、前提は `give` と同じ。
    unsafe { give(PACKAGE_DIR, length, buffer) }
}

unsafe extern "system" fn no_package(_: *mut u32, _: PWSTR) -> i32 {
    APPMODEL_ERROR_NO_PACKAGE
}

unsafe extern "system" fn denied(_: *mut u32, _: PWSTR) -> i32 {
    ACCESS_DENIED
}

/// 長さは答えるが、中身を渡すところで失敗する。
unsafe extern "system" fn denied_after_length(length: *mut u32, buffer: PWSTR) -> i32 {
    if !buffer.is_null() {
        return ACCESS_DENIED;
    }
    // SAFETY: 引数をそのまま渡すだけで、前提は `give` と同じ。
    unsafe { give(FULL_NAME, length, buffer) }
}

fn failed(call: &'static str, code: u32) -> IdentityAnswer {
    IdentityAnswer::Failed { call, code }
}

#[test]
fn test_process_has_no_identity() {
    assert_eq!(read_identity(), IdentityAnswer::None);
}

#[test]
fn identity_is_read_without_the_terminator() {
    assert_eq!(
        read_with(full_name, family_name, path),
        IdentityAnswer::Found {
            full_name: FULL_NAME.to_string(),
            family_name: FAMILY_NAME.to_string(),
            package_dir: PathBuf::from(PACKAGE_DIR),
        }
    );
}

#[test]
fn failure_carries_the_call_and_the_code() {
    assert_eq!(
        read_with(denied, family_name, path),
        failed("GetCurrentPackageFullName", 5)
    );
    assert_eq!(
        read_with(denied_after_length, family_name, path),
        failed("GetCurrentPackageFullName", 5)
    );
    assert_eq!(
        read_with(full_name, denied, path),
        failed("GetCurrentPackageFamilyName", 5)
    );
    assert_eq!(
        read_with(full_name, family_name, denied),
        failed("GetCurrentPackagePath", 5)
    );
}

#[test]
fn no_package_after_the_full_name_was_read_is_a_failure() {
    assert_eq!(
        read_with(full_name, no_package, path),
        failed(
            "GetCurrentPackageFamilyName",
            APPMODEL_ERROR_NO_PACKAGE as u32
        )
    );
}
