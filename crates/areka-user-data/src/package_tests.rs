use super::*;
use crate::bindings::{APPMODEL_ERROR_NO_PACKAGE, ERROR_INSUFFICIENT_BUFFER};
use crate::test_support::logged;
use temp_path_kit::TempPath;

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

fn found(package_dir: impl Into<PathBuf>) -> IdentityAnswer {
    IdentityAnswer::Found {
        full_name: FULL_NAME.to_string(),
        family_name: FAMILY_NAME.to_string(),
        package_dir: package_dir.into(),
    }
}

fn msix() -> PackageRun {
    PackageRun::Msix(PackageIdentity {
        full_name: FULL_NAME.to_string(),
        family_name: FAMILY_NAME.to_string(),
    })
}

fn zip(why: ZipWhy, in_package_folder: bool) -> PackageRun {
    PackageRun::Zip {
        why,
        in_package_folder,
    }
}

fn foreign() -> ZipWhy {
    ZipWhy::Foreign {
        full_name: FULL_NAME.to_string(),
    }
}

#[test]
fn only_the_own_package_is_an_msix_run() {
    let package = Path::new(PACKAGE_DIR);
    let below = package.join("bin");
    let other_case = PathBuf::from(PACKAGE_DIR.to_uppercase());
    let unreadable = ZipWhy::Unreadable {
        call: "GetCurrentPackagePath",
        code: 5,
    };
    for manifest in [false, true] {
        let judge = |answer, exe_dir| judge(answer, exe_dir, manifest);
        for own in [package, &below, &other_case] {
            assert_eq!(judge(found(package), Some(own)), msix(), "{own:?}");
        }
        assert_eq!(
            judge(IdentityAnswer::None, Some(package)),
            zip(ZipWhy::NoIdentity, manifest)
        );
        assert_eq!(
            judge(found(package), Some(Path::new(r"C:\apps\areka"))),
            zip(foreign(), manifest)
        );
        assert_eq!(judge(found(package), None), zip(foreign(), manifest));
        assert_eq!(
            judge(failed("GetCurrentPackagePath", 5), Some(package)),
            zip(unreadable.clone(), manifest)
        );
    }
}

#[test]
fn own_identity_is_given_only_for_an_msix_run() {
    assert_eq!(msix().identity().unwrap().family_name, FAMILY_NAME);
    assert_eq!(PackageRun::UNPACKAGED.identity(), None);
    assert_eq!(zip(foreign(), true).identity(), None);
}

#[test]
fn package_data_dir_is_the_local_state_of_the_family() {
    assert_eq!(
        package_data_dir(Path::new(r"C:\Users\me\AppData\Local"), FAMILY_NAME),
        Path::new(r"C:\Users\me\AppData\Local\Packages\Areka.Areka_abcdefgh12345\LocalState")
    );
}

#[test]
fn each_result_is_logged_once() {
    let tmp = TempPath::under_target("ud-package-run-log");
    let exe_dir = tmp.path();
    let run = |answer| {
        let (run, events) = log_capture_kit::capture(|| detect_with(answer, Some(exe_dir)));
        assert!(events.iter().all(|e| e.message().is_ascii()));
        assert!(logged(&events, "package_folder_without_identity").is_empty());
        let runs = logged(&events, "package_run");
        assert_eq!(runs.len(), 1);
        (run, runs[0].clone())
    };

    let (result, event) = run(found(exe_dir));
    assert_eq!(result, msix());
    assert_eq!(event.level, tracing::Level::INFO);
    assert_eq!(event.field_str("run"), Some("msix"));
    assert_eq!(event.field_str("package"), Some(FULL_NAME));

    let (result, event) = run(IdentityAnswer::None);
    assert_eq!(result, PackageRun::UNPACKAGED);
    assert_eq!(event.level, tracing::Level::INFO);
    assert_eq!(event.field_str("run"), Some("zip"));
    assert_eq!(event.field_str("why"), Some("no_identity"));

    let (result, event) = run(found(PACKAGE_DIR));
    assert_eq!(result, zip(foreign(), false));
    assert_eq!(event.level, tracing::Level::INFO);
    assert_eq!(event.field_str("run"), Some("zip"));
    assert_eq!(event.field_str("why"), Some("foreign"));
    assert_eq!(event.field_str("package"), Some(FULL_NAME));

    let (_, event) = run(failed("GetCurrentPackageFullName", 5));
    assert_eq!(event.level, tracing::Level::WARN);
    assert_eq!(event.field_str("run"), Some("zip"));
    assert_eq!(event.field_str("why"), Some("unreadable"));
    assert_eq!(event.field_str("call"), Some("GetCurrentPackageFullName"));
    assert_eq!(event.field("code"), Some("5"));
}

#[test]
fn a_package_folder_without_the_own_identity_is_warned() {
    let tmp = TempPath::under_target("ud-package-folder-log");
    let exe_dir = tmp.path();
    std::fs::create_dir_all(exe_dir).unwrap();
    std::fs::write(exe_dir.join("AppxManifest.xml"), "").unwrap();
    let run = |answer| log_capture_kit::capture(|| detect_with(answer, Some(exe_dir)));

    for (answer, why) in [
        (IdentityAnswer::None, "no_identity"),
        (found(PACKAGE_DIR), "foreign"),
        (failed("GetCurrentPackageFullName", 5), "unreadable"),
    ] {
        let (_, events) = run(answer);
        assert_eq!(logged(&events, "package_run").len(), 1);
        let warns = logged(&events, "package_folder_without_identity");
        assert_eq!(warns.len(), 1);
        assert_eq!(warns[0].level, tracing::Level::WARN);
        assert_eq!(warns[0].field_str("why"), Some(why));
        assert_eq!(
            warns[0].field("exe_dir"),
            Some(exe_dir.display().to_string().as_str())
        );
        assert!(warns[0].message().is_ascii());
    }

    let (result, events) = run(found(exe_dir));
    assert_eq!(result, msix());
    assert!(logged(&events, "package_folder_without_identity").is_empty());
}
