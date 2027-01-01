use super::*;
use crate::boot_guard::name::{guard_names, settle};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Instant;
use temp_path_kit::TempPath;

const LONG: Duration = Duration::from_secs(10);
const SHORT: Duration = Duration::from_millis(60);

/// `target\` の下の置き場と、その見張りの名前。
fn fixture(label: &str) -> (TempPath, String) {
    let tmp = TempPath::under_target(label);
    let me = identity().unwrap();
    let names = guard_names(&me.sid, me.session_id, &settle(tmp.path()));
    (tmp, names.mutex)
}

#[test]
fn the_identity_agrees_with_powershell() {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script = "$me = [Security.Principal.WindowsIdentity]::GetCurrent(); \
        $admin = ([Security.Principal.WindowsPrincipal]$me).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator); \
        \"$($me.User.Value) $((Get-Process -Id $PID).SessionId) $admin\"";
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .unwrap();

    let me = identity().unwrap();

    let elevated = if me.elevated { "True" } else { "False" };
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("{} {} {elevated}", me.sid, me.session_id)
    );
}

#[test]
fn an_unreadable_sid_is_unusable() {
    let not_a_token = OwnedHandle::from(std::fs::File::open("NUL").unwrap());

    let failure = token_sid(&not_a_token).unwrap_err();

    assert!(matches!(
        Take::from(failure),
        Take::Unusable { call: "GetTokenInformation", code } if code != 0
    ));
}

#[test]
fn the_guard_is_taken_refused_and_taken_again_after_release() {
    let (_tmp, name) = fixture("boot-guard-two-threads");
    let mut first = GuardMutex::new(&name);
    assert_eq!(first.try_take(Duration::ZERO), Take::Taken);

    let (sender, refused) = mpsc::channel();
    let second = thread::spawn(move || {
        let mut second = GuardMutex::new(&name);
        sender.send(second.try_take(Duration::ZERO)).unwrap();
        second.try_take(LONG)
    });

    assert_eq!(refused.recv_timeout(LONG), Ok(Take::Held));
    drop(first);
    assert_eq!(second.join().unwrap(), Take::Taken);
}

#[test]
fn a_held_guard_answers_after_the_given_wait() {
    let (_tmp, name) = fixture("boot-guard-held-wait");
    let mut first = GuardMutex::new(&name);
    assert_eq!(first.try_take(Duration::ZERO), Take::Taken);

    let (take, waited) = thread::spawn(move || timed_take(&name)).join().unwrap();

    assert_eq!(take, Take::Held);
    assert!(waited >= SHORT / 2, "{waited:?}");
}

#[test]
fn a_guard_left_by_a_dead_owner_is_taken() {
    let (_tmp, name) = fixture("boot-guard-abandoned");
    let owner_name = name.clone();
    thread::spawn(move || {
        let mut owner = GuardMutex::new(&owner_name);
        assert_eq!(owner.try_take(Duration::ZERO), Take::Taken);
        std::mem::forget(owner);
    })
    .join()
    .unwrap();

    assert_eq!(GuardMutex::new(&name).try_take(LONG), Take::Taken);
}

#[test]
fn a_guard_that_cannot_be_opened_is_denied_after_the_wait_and_reopened_later() {
    let (_tmp, name) = fixture("boot-guard-denied");
    let locked = mutex_nobody_may_open(&name);
    let mut guard = GuardMutex::new(&name);

    let started = Instant::now();
    assert_eq!(guard.try_take(SHORT), Take::Denied);
    assert!(started.elapsed() >= SHORT);

    drop(locked);
    assert_eq!(guard.try_take(Duration::ZERO), Take::Taken);
}

#[test]
fn a_name_the_os_refuses_is_unusable() {
    let mut guard = GuardMutex::new(r"Local\no-such-folder\areka-boot-guard");

    assert!(matches!(
        guard.try_take(Duration::ZERO),
        Take::Unusable { call: "CreateMutexW", code } if code != 0
    ));
}

#[test]
fn the_guard_stays_on_the_thread_that_took_it() {
    // `GuardMutex` が `Send` になると、2 つの実装のどちらかが決まらず、コンパイルが通らない。
    trait AmbiguousIfSend<A> {
        fn check() {}
    }
    impl<T> AmbiguousIfSend<()> for T {}
    impl<T: Send> AmbiguousIfSend<u8> for T {}

    <GuardMutex as AmbiguousIfSend<_>>::check();
}

fn timed_take(name: &str) -> (Take, Duration) {
    let started = Instant::now();
    let take = GuardMutex::new(name).try_take(SHORT);
    (take, started.elapsed())
}

/// だれにも開くことを許さないミューテックス。
fn mutex_nobody_may_open(name: &str) -> OwnedHandle {
    let name = HSTRING::from(name);
    let mut descriptor = std::ptr::null_mut();
    // SAFETY: 文字列は NUL で終わる定数で、受け取る先は生きている変数。
    let made = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            windows_core::w!("D:P"),
            SDDL_REVISION_1 as u32,
            &mut descriptor,
            std::ptr::null_mut(),
        )
    };
    assert!(made.as_bool());
    let mut attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor,
        bInheritHandle: false.into(),
    };
    // SAFETY: `attributes` と `name` は呼び出しの間生きている。記述子は作った後に 1 回だけ放す。
    let handle = unsafe {
        let handle = CreateMutexW(&mut attributes, false.into(), PCWSTR(name.as_ptr()));
        LocalFree(descriptor);
        handle
    };
    assert!(!handle.is_null());
    // SAFETY: 今作った取っ手で、ほかに持ち主はいない。
    unsafe { OwnedHandle::from_raw_handle(handle) }
}
