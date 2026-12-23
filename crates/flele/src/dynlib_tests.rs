use windows_core::PCWSTR;

use super::*;

type GetModuleHandleW = unsafe extern "system" fn(PCWSTR) -> HMODULE;

fn is_loaded(name: &str) -> bool {
    let kernel32 = Library::open("kernel32.dll").expect("kernel32 は必ず在る");
    // SAFETY: 型は `GetModuleHandleW` の宣言どおりで、`kernel32` が生きている間だけ呼ぶ。
    let get_module_handle = unsafe { kernel32.get::<GetModuleHandleW>(c"GetModuleHandleW") }
        .expect("GetModuleHandleW は必ず在る");
    let name = HSTRING::from(name);
    // SAFETY: `name` は呼び出しの間生きている NUL 終端の UTF-16。
    !unsafe { get_module_handle(PCWSTR(name.as_ptr())) }.is_null()
}

#[test]
fn existing_function_is_found_and_callable() {
    let library = Library::open("kernel32.dll").expect("kernel32 は必ず在る");
    // SAFETY: 型は `GetCurrentProcessId` の宣言どおりで、`library` が生きている間だけ呼ぶ。
    let id = unsafe {
        library
            .get::<unsafe extern "system" fn() -> u32>(c"GetCurrentProcessId")
            .expect("GetCurrentProcessId は必ず在る")()
    };
    assert_eq!(id, std::process::id());
}

#[test]
fn missing_dll_is_an_error() {
    let error = Library::open("no-such-library-for-test.dll")
        .err()
        .expect("無い DLL が読めた");
    assert!(error.code().is_err());
}

#[test]
fn missing_function_is_an_error() {
    let library = Library::open("kernel32.dll").expect("kernel32 は必ず在る");
    // SAFETY: 引けないことだけを見て、関数は呼ばない。
    let error = unsafe { library.get::<unsafe extern "system" fn()>(c"NoSuchFunctionForTest") }
        .expect_err("無い関数が引けた");
    assert!(error.code().is_err());
}

#[test]
fn drop_unloads_the_dll() {
    let name = "msimg32.dll";
    assert!(!is_loaded(name), "読む前から在ると、解放を確かめられない");
    let library = Library::open(name).expect("msimg32 は必ず在る");
    assert!(is_loaded(name));
    drop(library);
    assert!(!is_loaded(name));
}

#[test]
fn dll_beside_the_executable_is_not_searched() {
    let name = format!("dynlib-search-test-{}.dll", std::process::id());
    let beside = std::env::current_exe()
        .expect("実行ファイルの道")
        .with_file_name(&name);
    let system32 =
        std::path::Path::new(&std::env::var_os("SystemRoot").expect("SystemRoot")).join("System32");
    std::fs::copy(system32.join("msimg32.dll"), &beside).expect("DLL を写す");
    let opened = Library::open(&name).is_ok();
    std::fs::remove_file(&beside).expect("写した DLL を消す");
    assert!(!opened, "System32 の外の DLL を読んだ");
}
