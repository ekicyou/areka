use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null_mut;

use windows_core::{Error, Result};

use crate::bindings::{
    DuplicateHandle, E_UNEXPECTED, ERROR_SUCCESS, FILETIME, GW_HWNDNEXT, GW_HWNDPREV, GWL_EXSTYLE,
    GWLP_HWNDPARENT, GetCurrentProcess, GetCurrentThread, GetCurrentThreadId, GetForegroundWindow,
    GetProcessTimes, GetThreadTimes, GetWindow, GetWindowLongPtrW, HANDLE, HWND, IsWindowVisible,
    S_OK, SYNCHRONIZE, SetLastError, SetWindowLongPtrW, THREAD_QUERY_LIMITED_INFORMATION,
    WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT, WS_EX_TOPMOST, WaitForSingleObject,
};

/// スレッドの待ちの権限（0.101 のメタデータに `THREAD_SYNCHRONIZE` は無い）。
const THREAD_SYNCHRONIZE: u32 = SYNCHRONIZE as u32;

/// GetWindowLongPtrWのラッパー
#[inline(always)]
pub(crate) fn get_window_long_ptr(hwnd: HWND, index: i32) -> Result<isize> {
    // SAFETY: Win32 境界。窓の値を読むだけで、失敗は直後のスレッドのエラーで見分ける。
    unsafe {
        SetLastError(ERROR_SUCCESS as u32);
        let res = GetWindowLongPtrW(hwnd, index);
        let err = Error::from_thread();
        if err.code() != S_OK {
            return Err(err);
        }
        Ok(res)
    }
}

/// SetWindowLongPtrWのラッパー
#[inline(always)]
pub(crate) fn set_window_long_ptr(hwnd: HWND, index: i32, value: isize) -> Result<isize> {
    // SAFETY: Win32 境界。呼んだ側が渡した窓の値を書き換える。失敗は直後のスレッドのエラーで見分ける。
    unsafe {
        SetLastError(ERROR_SUCCESS as u32);
        let res = SetWindowLongPtrW(hwnd, index, value);
        if res == 0 {
            let err = Error::from_thread();
            if err.code() != S_OK {
                return Err(err);
            }
        }
        Ok(res)
    }
}

/// GetWindow で z オーダー上の隣接窓を得る共通実装。
///
/// 隣接窓が無いこと（z オーダーの端に居る）は失敗ではなく `Ok(None)`。`GetWindow` は
/// 不在でも失敗でも NULL を返すので、先に `SetLastError(ERROR_SUCCESS)` で残留エラーを消し、
/// NULL のときコードが `S_OK` なら不在、それ以外は失敗として `Err` を返す。
#[inline(always)]
fn get_window_relative(hwnd: HWND, ucmd: i32) -> Result<Option<HWND>> {
    // SAFETY: Win32 境界。z オーダーの隣を読むだけで、窓の状態は変えない。
    unsafe {
        SetLastError(ERROR_SUCCESS as u32);
        let found = GetWindow(hwnd, ucmd as u32);
        if !found.is_null() {
            return Ok(Some(found));
        }
        let err = Error::from_thread();
        if err.code() == S_OK {
            Ok(None)
        } else {
            Err(err)
        }
    }
}

/// 指定窓の 1 つ手前（z オーダー上でより前面側）にある窓を返す。
///
/// Win32 の z オーダー語彙では `GW_HWNDPREV` が「前面側の隣」を、`GW_HWNDNEXT` が
/// 「背面側の隣」を指す（"PREV/NEXT" は列挙順であって前後関係の直感とは逆になる）。
/// 「バルーンはキャラのすぐ手前」の判定はこの対応の上に立つため、名前と定数の対応を
/// ここで固定する。
///
/// 最前面でこれ以上手前が無い場合は `Ok(None)`。失敗は `Err` で返し、記録は呼び出し側が行う。
#[inline(always)]
pub(crate) fn get_window_above(hwnd: HWND) -> Result<Option<HWND>> {
    get_window_relative(hwnd, GW_HWNDPREV)
}

/// 指定窓の 1 つ背後（z オーダー上でより背面側）にある窓を返す。
///
/// 対応関係は [`get_window_above`] の doc を参照（背面側＝`GW_HWNDNEXT`）。
/// 最背面でこれ以上背後が無い場合は `Ok(None)`。失敗は `Err` で返す。
#[inline(always)]
pub(crate) fn get_window_below(hwnd: HWND) -> Result<Option<HWND>> {
    get_window_relative(hwnd, GW_HWNDNEXT)
}

/// 現在の前面窓（フォアグラウンドウィンドウ）を返す。
///
/// 前面窓が無い状態——他プロセスが前面を手放した直後や、前面窓が別のデスクトップに居る場合
/// ——では OS が NULL を返す。これは**失敗ではなく正常な不在**であり `None` になる。
/// `Result` で包まないのは、`GetForegroundWindow` が失敗を持たない API だから。
///
/// 読み取り専用であり、前面窓を変えることは決してない。
#[inline(always)]
pub(crate) fn get_foreground_window() -> Option<HWND> {
    // SAFETY: Win32 境界。前面窓の識別子を読むだけで、窓の状態は一切変えない。
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() { None } else { Some(hwnd) }
}

/// 指定窓が可視かを返す（`IsWindowVisible`）。
///
/// 「可視」は `WS_VISIBLE` が当該窓**および祖先のすべて**に立っていることを意味する
/// （親が隠れていれば子は可視ではない）。窓が画面外に居るか、他の窓に完全に覆われているか、
/// 幅も高さも 0 かは問わない——**表示状態のスタイルだけ**の判定である。
///
/// `Result` で包まないのは、失敗を持たない API だから（無効なハンドルにも OS は `FALSE` を返す）。
///
/// 読み取り専用であり、窓の表示状態を変えることは決してない。
#[inline(always)]
pub(crate) fn is_window_visible(hwnd: HWND) -> bool {
    // SAFETY: Win32 境界。表示状態のスタイルを読むだけで、窓の状態は一切変えない。
    unsafe { IsWindowVisible(hwnd) }.as_bool()
}

/// 指定窓が**常時最前面の帯**（`WS_EX_TOPMOST`）に居るかを返す。
///
/// Windows はトップレベル窓を 2 つの帯に分けて重ねる——常時最前面の一群が、そうでない
/// 一群より必ず手前に来る。`SetWindowPos` の `hWndInsertAfter` に帯の中の窓を渡すと、
/// 対象窓自身にも `WS_EX_TOPMOST` が**付いて帯へ移る**（実測で確定した OS の性質）。
/// ゴースト窓を常時最前面にしないには、挿入位置に選ぶ窓が帯の中に居るかを**指令を出す前に**
/// 知る必要がある。
///
/// `Result` を返すのは、`GetWindowLongPtrW` の失敗（窓が消えた等）を `false` へ潰すと
/// 「帯に居ない」と読めて、ゴースト窓を帯へ入れる側へ倒れるため。倒し方は呼び出し側が決める。
#[inline(always)]
pub(crate) fn is_window_always_on_top(hwnd: HWND) -> Result<bool> {
    let ex_style = get_window_long_ptr(hwnd, GWL_EXSTYLE)?;
    Ok((ex_style as u32) & WS_EX_TOPMOST as u32 != 0)
}

/// 指定窓の owner を `owner` に設定する（`SetWindowLongPtrW(GWLP_HWNDPARENT)`）。
///
/// トップレベル窓に対する `GWLP_HWNDPARENT` の書込は親子化（`SetParent`）ではなく
/// **owner の付け替え**である。owner を張ると OS が owner 窓の浮上にあわせて被 owner 窓を
/// 前面へ連れて上がる。
/// 失敗は握り潰さず `Err` で返す（記録は呼び出し側）。
#[inline(always)]
pub(crate) fn set_window_owner(hwnd: HWND, owner: HWND) -> Result<()> {
    set_window_long_ptr(hwnd, GWLP_HWNDPARENT, owner as isize).map(|_| ())
}

/// 指定窓の owner を外す（`GWLP_HWNDPARENT` へ 0 を書く）。
///
/// owner を張ったままペアの一方を破棄すると OS の破棄カスケードがもう一方を巻き込み、
/// 後発の破棄が無効 HWND を撃つ。破棄に先立って本関数で切り離し、独立の破棄へ戻す
/// （破棄が重複しても異常終了しない）。
/// 失敗は握り潰さず `Err` で返す。
/// owner を持たない窓では OS が偽の失敗を返す。呼ぶ前に owner の有無を読むこと。
#[inline(always)]
pub(crate) fn clear_window_owner(hwnd: HWND) -> Result<()> {
    set_window_long_ptr(hwnd, GWLP_HWNDPARENT, 0).map(|_| ())
}

// ============================================================
// CPU 時間の読み取り（スレッド名簿 `ecs::world::thread_registry` と
// スレッド別 CPU 報告器のための Win32 ラッパ）
//
// 呼べる API は有効な feature（`Win32_Foundation`・`Win32_System_Threading`）の範囲に
// 限る。スレッドの**列挙**（ToolHelp）は feature が無いので使わず、生成側が自分を名簿へ
// 登録する。
// ============================================================

/// CPU 時間（カーネル／ユーザーの 2 本立て・単位は 100ns）。
///
/// Win32 の `GetThreadTimes`／`GetProcessTimes` が返す `FILETIME` は「1601 年からの
/// 絶対時刻」ではなく**経過した CPU 時間そのもの**（100ns 単位の量）である。生成時刻と
/// 終了時刻は負荷の帰属に使わないので持たない。
///
/// 壁時計（経過時間）とは別物である。待ち時間はここに現れない。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CpuTimes {
    /// カーネルモードで消費した CPU 時間（100ns 単位）。
    pub kernel_100ns: u64,
    /// ユーザーモードで消費した CPU 時間（100ns 単位）。
    pub user_100ns: u64,
}

impl CpuTimes {
    /// カーネルとユーザーの合計（100ns 単位）。
    pub const fn total_100ns(&self) -> u64 {
        self.kernel_100ns + self.user_100ns
    }

    /// カーネルモードの CPU 時間（µs・切り捨て）。
    pub const fn kernel_us(&self) -> u64 {
        self.kernel_100ns / 10
    }

    /// ユーザーモードの CPU 時間（µs・切り捨て）。
    pub const fn user_us(&self) -> u64 {
        self.user_100ns / 10
    }

    /// 合計の CPU 時間（µs・切り捨て）。
    pub const fn total_us(&self) -> u64 {
        self.total_100ns() / 10
    }
}

/// `FILETIME`（上位 32bit ＋ 下位 32bit）を 100ns 単位の u64 へ畳む。
#[inline(always)]
const fn filetime_to_100ns(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64
}

/// 呼び出しスレッドのスレッド ID（TID）を返す。
///
/// 失敗を持たない API であり `Result` では包まない。
#[inline(always)]
pub fn get_current_thread_id() -> u32 {
    // SAFETY: Win32 境界。自スレッドの識別子を読むだけで、状態は一切変えない。
    unsafe { GetCurrentThreadId() }
}

/// 呼び出しスレッドのハンドルを**複製して所有権つきで**返す。
///
/// `GetCurrentThread` が返すのは擬似ハンドル（「今このコードを走らせているスレッド」を
/// 指す定数）であり、他スレッドへ渡すと**渡した先の**スレッドを指してしまう。名簿は
/// 別スレッドから読むので、生成側で `DuplicateHandle` して実ハンドルへ変換する必要が
/// ある。複製したハンドルはスレッドが終了した後も有効で、終了時点までの CPU 時間を
/// 読み出せる。
///
/// 権限は `THREAD_QUERY_LIMITED_INFORMATION`（`GetThreadTimes` にはこれで足りる）と
/// `THREAD_SYNCHRONIZE`（[`thread_has_exited`] の `WaitForSingleObject` が要る）を与える。
/// 所有権は [`OwnedHandle`] が持ち、drop で `CloseHandle` される。
///
/// 失敗は握り潰さず `Err` で返す。
pub fn duplicate_current_thread_handle() -> Result<OwnedHandle> {
    // SAFETY: Win32 境界。自プロセス内で自スレッドのハンドルを複製するだけで、
    // スレッドの実行状態は一切変えない。複製先の生ハンドルは直後に OwnedHandle へ
    // 委ね、以後の解放は Drop が行う（複製の成功時のみ from_raw_handle へ渡す）。
    unsafe {
        let process = GetCurrentProcess();
        let mut duplicated: HANDLE = null_mut();
        DuplicateHandle(
            process,
            GetCurrentThread(),
            process,
            &mut duplicated,
            THREAD_QUERY_LIMITED_INFORMATION as u32 | THREAD_SYNCHRONIZE,
            false.into(),
            0,
        )
        .ok()?;
        Ok(OwnedHandle::from_raw_handle(duplicated))
    }
}

/// 指定スレッドの CPU 時間を返す（`GetThreadTimes`）。
///
/// 引数は [`duplicate_current_thread_handle`] が返す所有権つきハンドル——擬似ハンドルや
/// 出所不明の生ハンドルを渡せない形にしてある。終了済みのスレッドでも、ハンドルが開いて
/// いる限り最終値を読める。
///
/// 失敗は握り潰さず `Err` で返す。
pub fn get_thread_times(thread: &OwnedHandle) -> Result<CpuTimes> {
    let handle: HANDLE = thread.as_raw_handle();
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: Win32 境界。読み取り専用で、4 つの出力先はいずれもスタック上の実体。
    unsafe {
        GetThreadTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user).ok()?;
    }
    Ok(CpuTimes {
        kernel_100ns: filetime_to_100ns(kernel),
        user_100ns: filetime_to_100ns(user),
    })
}

/// スレッドが終わったかを待たずに返す（`WaitForSingleObject(h, 0)`）。
///
/// `Ok(true)` はスレッドのオブジェクトが signaled（終わった）、`Ok(false)` は生きている。
/// 引数は [`duplicate_current_thread_handle`] が返す `THREAD_SYNCHRONIZE` つきのハンドル。
///
/// `WAIT_FAILED` は OS の失敗、それ以外の戻りは想定外の失敗として `Err` で返す。
pub fn thread_has_exited(thread: &OwnedHandle) -> Result<bool> {
    let handle: HANDLE = thread.as_raw_handle();
    // SAFETY: Win32 境界。待ち時間 0 で状態を読むだけ。ハンドルは `thread` が開いて持っている。
    match unsafe { WaitForSingleObject(handle, 0) } {
        r if r == WAIT_OBJECT_0.0 as u32 => Ok(true),
        r if r == WAIT_TIMEOUT as u32 => Ok(false),
        WAIT_FAILED => Err(Error::from_thread()),
        _ => Err(E_UNEXPECTED.into()),
    }
}

/// 自プロセス全体の CPU 時間を返す（`GetProcessTimes`）。
///
/// 名簿に載っているスレッドの合計との差が「名簿外の残り」（タスクプール等）であり、
/// 報告器はその差を 1 行で出す（`unregistered_rest`）。
///
/// 失敗は握り潰さず `Err` で返す。
pub fn get_process_times() -> Result<CpuTimes> {
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: Win32 境界。自プロセスの擬似ハンドルに対する読み取り専用の呼び出し。
    unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        )
        .ok()?;
    }
    Ok(CpuTimes {
        kernel_100ns: filetime_to_100ns(kernel),
        user_100ns: filetime_to_100ns(user),
    })
}

/// 試験の窓（定義済みの "Static"・0×0）を作る。見えるかは `style` 次第（`WS_VISIBLE` を渡せば見える）。壊すのは呼んだ側。
#[cfg(test)]
pub(crate) fn create_test_window(
    ex: u32,
    style: u32,
    parent: Option<HWND>,
    title: windows_core::PCWSTR,
) -> HWND {
    use crate::bindings::{CreateWindowExW, GetModuleHandleW};
    use windows_core::PCWSTR;
    // SAFETY: Win32 境界。定義済 "Static" クラスで 0×0 の窓を生成する（呼び出し側が破棄する）。
    unsafe {
        let hinstance = GetModuleHandleW(PCWSTR::null());
        assert!(
            !hinstance.is_null(),
            "GetModuleHandleW: {:?}",
            Error::from_thread()
        );
        let hwnd = CreateWindowExW(
            ex,
            windows_core::w!("Static"),
            title,
            style,
            0,
            0,
            0,
            0,
            parent.unwrap_or(null_mut()),
            null_mut(),
            hinstance,
            null_mut(),
        );
        assert!(
            !hwnd.is_null(),
            "CreateWindowExW should create a test window: {:?}",
            Error::from_thread()
        );
        hwnd
    }
}

/// 試験の窓を作って `f` を回し、panic でも必ず `DestroyWindow` してから panic を投げ直す。
#[cfg(test)]
pub(crate) fn with_test_window<R>(
    ex: u32,
    style: u32,
    parent: Option<HWND>,
    f: impl FnOnce(HWND) -> R + std::panic::UnwindSafe,
) -> R {
    let hwnd = create_test_window(ex, style, parent, windows_core::w!("wintf-test-window"));
    let result = std::panic::catch_unwind(move || f(hwnd));
    // SAFETY: Win32 境界。上で生成した所有ウィンドウを破棄する（テスト後始末）。
    unsafe {
        let _ = crate::bindings::DestroyWindow(hwnd);
    }
    result.unwrap_or_else(|e| std::panic::resume_unwind(e))
}

/// 出していない窓に最小化の印だけを付け、窓を出さずに `IsIconic` を真にする。印は外せない（OS が残す）。
#[cfg(test)]
pub(crate) fn mark_minimized(hwnd: HWND) {
    use crate::bindings::{GWL_STYLE, IsIconic, WS_MINIMIZE};
    let style = get_window_long_ptr(hwnd, GWL_STYLE).unwrap();
    set_window_long_ptr(hwnd, GWL_STYLE, style | WS_MINIMIZE as isize).unwrap();
    // SAFETY: Win32 境界。取っ手の値を渡すだけの読み。
    assert!(unsafe { IsIconic(hwnd) }.as_bool());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::{
        DestroyWindow, ERROR_ACCESS_DENIED, ERROR_INVALID_WINDOW_HANDLE, GW_OWNER, GWL_STYLE,
        GetDesktopWindow, IsWindow, SW_SHOWNA, ShowWindow, WS_CHILD, WS_POPUP, WS_VISIBLE,
    };
    use windows_core::{HRESULT, PCWSTR, w};

    fn invalid_window_handle() -> HRESULT {
        // HRESULT_FROM_WIN32 の形（失敗・FACILITY_WIN32 = 7）。
        HRESULT::from_components(1, 7, ERROR_INVALID_WINDOW_HANDLE as u32)
    }

    fn owner_of(hwnd: HWND) -> Option<HWND> {
        // SAFETY: Win32 境界。読み取りのみ。
        let owner = unsafe { GetWindow(hwnd, GW_OWNER as u32) };
        (!owner.is_null()).then_some(owner)
    }

    #[test]
    fn thread_roster_access_rights_keep_their_win32_values() {
        assert_eq!(THREAD_SYNCHRONIZE, 0x0010_0000);
        assert_eq!(
            THREAD_QUERY_LIMITED_INFORMATION as u32 | THREAD_SYNCHRONIZE,
            0x0010_0800
        );
    }

    // get_window_long_ptr の成功経路は窓の生成が要らない GetDesktopWindow() で検証する。
    // null HWND による決定的なエラー経路（SetLastError → Error::from_thread の変換）も固定する。

    #[test]
    fn get_window_long_ptr_with_null_hwnd_returns_invalid_window_handle() {
        let err = get_window_long_ptr(null_mut(), GWL_STYLE).unwrap_err();
        assert_eq!(err.code(), invalid_window_handle());
    }

    #[test]
    fn set_window_long_ptr_with_null_hwnd_returns_invalid_window_handle() {
        let err = set_window_long_ptr(null_mut(), GWL_EXSTYLE, 0).unwrap_err();
        assert_eq!(err.code(), invalid_window_handle());
    }

    #[test]
    fn get_window_long_ptr_succeeds_on_desktop_window() {
        // GetDesktopWindow はウィンドウ生成不要で常に有効な HWND を返す（GUI 非依存）。
        // デスクトップウィンドウは常に WS_VISIBLE を持つためスタイル値は非 0。
        let hwnd = unsafe { GetDesktopWindow() };
        let style =
            get_window_long_ptr(hwnd, GWL_STYLE).expect("desktop window style must be readable");
        assert_ne!(style, 0);
    }

    #[test]
    fn get_window_long_ptr_clears_stale_last_error_before_call() {
        // 特性化: ラッパー冒頭の SetLastError(ERROR_SUCCESS) により、呼び出し前に
        // スレッドへ残留していた無関係なエラーコードが成功判定を汚染しない。
        // （このクリアがなければ残留エラーが Err として誤報告される）
        let hwnd = unsafe { GetDesktopWindow() };
        unsafe { SetLastError(ERROR_ACCESS_DENIED as u32) };
        let res = get_window_long_ptr(hwnd, GWL_STYLE);
        assert!(res.is_ok());
    }

    // ---- z オーダー／owner ラッパー -------------------------------------------------
    //
    // 成功経路は 2 つの実窓の前後関係そのものが検証対象で、GetDesktopWindow() のような
    // 単独 HWND では作れない。自プロセス所有の実窓を生成し、SetWindowPos で既知の重なり順を
    // 作ってから実測する。
    //
    // ただし `GetWindow(GW_HWNDPREV/GW_HWNDNEXT)` が辿るのは**同じ親を持つ兄弟の列**で
    // あり、トップレベル窓の兄弟列はデスクトップ全体で共有される。同一バイナリの他テスト
    // （clickthrough など）や他プロセスが窓を生成・移動すると 2 枚の間へ割り込みうるため、
    // トップレベル窓では隣接を決定論的に固定できない（実測で再現する不安定を確認済み）。
    // そこで z オーダーの検証はテスト専用の親窓を 1 枚立て、その**子窓 2 枚**で行う。
    // 兄弟列がこの 2 枚だけに閉じるため、隣接も「隣が無いこと」も決定論的に確定する。

    /// 実所有のテスト HWND（非表示ポップアップ "Static"）を生成する。
    /// `ecs/clickthrough/controller_tests.rs` の生成レシピと同一。呼び出し側が破棄する。
    fn create_test_hwnd(title: PCWSTR) -> HWND {
        create_test_window(0, WS_POPUP, None, title)
    }

    /// テスト専用親窓の子として非表示の実窓を生成する（兄弟列を閉じるため）。
    fn create_test_child_hwnd(parent: HWND, title: PCWSTR) -> HWND {
        create_test_window(0, WS_CHILD as u32, Some(parent), title)
    }

    fn destroy_test_hwnd(hwnd: HWND) {
        // SAFETY: Win32 境界。生成した所有ウィンドウを破棄する。
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }

    use crate::ecs::window::zorder_pair_test_support::insert_after;

    #[test]
    fn get_window_above_and_below_report_real_two_window_zorder() {
        let parent = create_test_hwnd(w!("wintf-zorder-test-parent"));
        // 兄弟列はこの 2 枚だけ。**生成直後の重なりには依存しない**——配置は直後の
        // `insert_after` で明示的に作る。実測すると子窓は**先に作ったものほど手前**であり
        // （新しい子窓は兄弟列の背面側へ入る）、生成順から前後関係を読むと逆になる。
        let first = create_test_child_hwnd(parent, w!("wintf-zorder-test-first"));
        let second = create_test_child_hwnd(parent, w!("wintf-zorder-test-second"));

        // 配置 A: first を手前・second を背後にする（second を first のすぐ背後へ落とす）。
        insert_after(second, first);
        assert_eq!(
            get_window_above(second).expect("GetWindow(GW_HWNDPREV) must succeed"),
            Some(first),
            "配置 A: second の 1 つ手前は first のはず"
        );
        assert_eq!(
            get_window_below(first).expect("GetWindow(GW_HWNDNEXT) must succeed"),
            Some(second),
            "配置 A: first の 1 つ背後は second のはず"
        );
        // 兄弟が 2 枚しか居ないので、最前面／最背面の外側は「隣が無い」。
        // 失敗ではなく正常な不在なので Ok(None) で返る。
        assert_eq!(
            get_window_above(first).expect("GetWindow(GW_HWNDPREV) must succeed"),
            None,
            "配置 A: first より手前には誰も居ないはず"
        );
        assert_eq!(
            get_window_below(second).expect("GetWindow(GW_HWNDNEXT) must succeed"),
            None,
            "配置 A: second より背後には誰も居ないはず"
        );

        // 配置 B（対照）: 前後を入れ替えると、両ラッパーの答えも入れ替わる。
        // above/below の対応付け（GW_HWNDPREV=手前／GW_HWNDNEXT=背後）が取り違えられて
        // いれば、配置 A と配置 B のどちらかが必ず落ちる。
        insert_after(first, second);
        assert_eq!(
            get_window_above(first).expect("GetWindow(GW_HWNDPREV) must succeed"),
            Some(second),
            "配置 B: first の 1 つ手前は second のはず"
        );
        assert_eq!(
            get_window_below(second).expect("GetWindow(GW_HWNDNEXT) must succeed"),
            Some(first),
            "配置 B: second の 1 つ背後は first のはず"
        );
        assert_eq!(
            get_window_above(second).expect("GetWindow(GW_HWNDPREV) must succeed"),
            None,
            "配置 B: second より手前には誰も居ないはず"
        );
        assert_eq!(
            get_window_below(first).expect("GetWindow(GW_HWNDNEXT) must succeed"),
            None,
            "配置 B: first より背後には誰も居ないはず"
        );

        destroy_test_hwnd(second);
        destroy_test_hwnd(first);
        destroy_test_hwnd(parent);
    }

    #[test]
    fn with_test_window_destroys_the_window_and_rethrows_on_panic() {
        let seen = std::sync::Mutex::new(None);
        let caught = std::panic::catch_unwind(|| {
            with_test_window(0, WS_POPUP, None, |hwnd| {
                *seen.lock().unwrap() = Some(hwnd as usize);
                panic!("test body panics");
            })
        });
        assert!(caught.is_err(), "本体の panic は投げ直されるはず");
        let hwnd = seen.lock().unwrap().expect("本体が走ったはず") as HWND;
        assert!(
            !unsafe { IsWindow(hwnd) }.as_bool(),
            "panic でも窓は壊されているはず"
        );
    }

    #[test]
    fn get_window_above_and_below_report_absence_as_ok_none() {
        // デスクトップウィンドウは兄弟を持たないため、前後いずれの隣接窓も存在しない。
        // 「隣が無い」は失敗ではなく正常な不在であり Ok(None) で返る。
        // 対照は get_window_above_and_below_report_real_two_window_zorder（隣が在れば
        // Some が返る）と null HWND のエラー経路（真の失敗は Err で返る）の 2 本。
        let desktop = unsafe { GetDesktopWindow() };
        assert_eq!(get_window_above(desktop).unwrap(), None);
        assert_eq!(get_window_below(desktop).unwrap(), None);
    }

    #[test]
    fn get_window_above_with_null_hwnd_returns_invalid_window_handle() {
        let err = get_window_above(null_mut()).unwrap_err();
        assert_eq!(err.code(), invalid_window_handle());
    }

    #[test]
    fn get_window_below_with_null_hwnd_returns_invalid_window_handle() {
        let err = get_window_below(null_mut()).unwrap_err();
        assert_eq!(err.code(), invalid_window_handle());
    }

    #[test]
    fn set_window_owner_with_null_hwnd_returns_invalid_window_handle() {
        let err = set_window_owner(null_mut(), unsafe { GetDesktopWindow() }).unwrap_err();
        assert_eq!(err.code(), invalid_window_handle());
    }

    #[test]
    fn clear_window_owner_with_null_hwnd_returns_invalid_window_handle() {
        let err = clear_window_owner(null_mut()).unwrap_err();
        assert_eq!(err.code(), invalid_window_handle());
    }

    #[test]
    fn get_foreground_window_returns_absence_or_a_real_window() {
        // 何が前面に居るかはテスト環境で決まらない（他プロセスの窓が前面なのが普通）。
        // 決定論的に主張できるのは「不在（None）か、実在する窓のいずれかである」ことだけで
        // ある——NULL を実在ハンドルとして返してしまう取り違えはここで落ちる。
        // 値そのものを使った判定の網羅は純関数 `is_behind_foreground` 側で行う。
        match get_foreground_window() {
            None => {}
            Some(hwnd) => {
                assert!(
                    !hwnd.is_null(),
                    "不在は None であって NULL ハンドルではない"
                );
                assert!(
                    unsafe { IsWindow(hwnd) }.as_bool(),
                    "返るのは実在する窓のはず"
                );
            }
        }
    }

    #[test]
    fn is_window_visible_reads_the_style_and_the_whole_ancestor_chain() {
        // 「可視」は当該窓と**祖先すべて**の WS_VISIBLE で決まる。隣接の実測はこの判定で
        // 窓を読み飛ばすため、3 通り（親が隠れている／自分に WS_VISIBLE が無い／両方立つ）が
        // それぞれ別の答えになることを固定する。
        let parent = create_test_hwnd(w!("wintf-visible-test-parent"));
        let shown = create_test_window(
            0,
            (WS_CHILD | WS_VISIBLE) as u32,
            Some(parent),
            w!("wintf-visible-test-shown"),
        );
        let hidden = create_test_child_hwnd(parent, w!("wintf-visible-test-hidden"));

        // 親が隠れている間は、WS_VISIBLE を持つ子でも可視ではない。
        assert!(!is_window_visible(parent), "親窓はまだ表示していない");
        assert!(
            !is_window_visible(shown),
            "祖先が隠れている子は WS_VISIBLE を持っていても可視ではない"
        );

        // SAFETY: Win32 境界。自プロセス所有の窓を活性化せずに表示する。
        unsafe {
            let _ = ShowWindow(parent, SW_SHOWNA);
        }
        assert!(is_window_visible(parent), "表示した親窓は可視");
        assert!(
            is_window_visible(shown),
            "親が可視になれば WS_VISIBLE の子も可視になる"
        );
        // 対照: 同じ親の下でも WS_VISIBLE を持たない子は不可視のまま
        // （「常に真」を返す実装はここで落ちる）。
        assert!(
            !is_window_visible(hidden),
            "WS_VISIBLE を持たない子は親が可視でも不可視"
        );

        // 無効なハンドルは失敗ではなく「可視ではない」。
        assert!(!is_window_visible(null_mut()));

        destroy_test_hwnd(hidden);
        destroy_test_hwnd(shown);
        destroy_test_hwnd(parent);
    }

    #[test]
    fn set_then_clear_window_owner_round_trips_on_real_windows() {
        let owner = create_test_hwnd(w!("wintf-owner-test-owner"));
        let owned = create_test_hwnd(w!("wintf-owner-test-owned"));

        // 初期状態: owner 無し（対照。ここが最初から owner 有りなら以降の assert は無意味）。
        assert_eq!(
            get_window_long_ptr(owned, GWLP_HWNDPARENT).unwrap(),
            0,
            "生成直後の owner は未設定のはず"
        );

        set_window_owner(owned, owner).expect("set_window_owner must succeed");
        assert_eq!(
            get_window_long_ptr(owned, GWLP_HWNDPARENT).unwrap(),
            owner as isize,
            "GWLP_HWNDPARENT に owner の HWND が入るはず"
        );
        assert_eq!(
            owner_of(owned),
            Some(owner),
            "GetWindow(GW_OWNER) からも owner が読めるはず"
        );

        clear_window_owner(owned).expect("clear_window_owner must succeed");
        assert_eq!(
            get_window_long_ptr(owned, GWLP_HWNDPARENT).unwrap(),
            0,
            "切離し後の GWLP_HWNDPARENT は 0 のはず"
        );
        assert_eq!(
            owner_of(owned),
            None,
            "切離し後は GetWindow(GW_OWNER) も不在を返すはず"
        );

        destroy_test_hwnd(owned);
        destroy_test_hwnd(owner);
    }
}

#[cfg(test)]
#[path = "api_owner_chain_probe_tests.rs"]
mod api_owner_chain_probe_tests;

#[cfg(test)]
#[path = "api_owner_chain_nudge_probe_tests.rs"]
mod api_owner_chain_nudge_probe_tests;
