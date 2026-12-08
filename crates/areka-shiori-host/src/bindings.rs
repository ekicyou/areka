windows_core::link!("user32.dll" "system" fn CreateWindowExW(dwexstyle : DWORD, lpclassname : windows_core::PCWSTR, lpwindowname : windows_core::PCWSTR, dwstyle : DWORD, x : i32, y : i32, nwidth : i32, nheight : i32, hwndparent : HWND, hmenu : HMENU, hinstance : HINSTANCE, lpparam : LPVOID) -> HWND);
windows_core::link!("user32.dll" "system" fn DefWindowProcW(hwnd : HWND, msg : UINT, wparam : WPARAM, lparam : LPARAM) -> LRESULT);
windows_core::link!("user32.dll" "system" fn DestroyWindow(hwnd : HWND) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn DispatchMessageW(lpmsg : *const MSG) -> LRESULT);
windows_core::link!("kernel32.dll" "system" fn FreeLibrary(hlibmodule : HMODULE) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn GetHandleInformation(hobject : HANDLE, lpdwflags : LPDWORD) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn GetLastError() -> DWORD);
windows_core::link!("user32.dll" "system" fn GetMessageW(lpmsg : LPMSG, hwnd : HWND, wmsgfiltermin : UINT, wmsgfiltermax : UINT) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn GetModuleHandleW(lpmodulename : windows_core::PCWSTR) -> HMODULE);
windows_core::link!("kernel32.dll" "system" fn GetProcAddress(hmodule : HMODULE, lpprocname : windows_core::PCSTR) -> FARPROC);
windows_core::link!("kernel32.dll" "system" fn GetStdHandle(nstdhandle : DWORD) -> HANDLE);
windows_core::link!("kernel32.dll" "system" fn GetTickCount64() -> ULONGLONG);
windows_core::link!("kernel32.dll" "system" fn GlobalAlloc(uflags : UINT, dwbytes : SIZE_T) -> HGLOBAL);
windows_core::link!("kernel32.dll" "system" fn GlobalFree(hmem : HGLOBAL) -> HGLOBAL);
windows_core::link!("kernel32.dll" "system" fn GlobalLock(hmem : HGLOBAL) -> LPVOID);
windows_core::link!("kernel32.dll" "system" fn GlobalSize(hmem : HGLOBAL) -> SIZE_T);
windows_core::link!("kernel32.dll" "system" fn GlobalUnlock(hmem : HGLOBAL) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn LoadLibraryExW(lplibfilename : windows_core::PCWSTR, hfile : HANDLE, dwflags : DWORD) -> HMODULE);
windows_core::link!("kernel32.dll" "system" fn MultiByteToWideChar(codepage : UINT, dwflags : DWORD, lpmultibytestr : LPCCH, cbmultibyte : i32, lpwidecharstr : windows_core::PWSTR, cchwidechar : i32) -> i32);
windows_core::link!("user32.dll" "system" fn PeekMessageW(lpmsg : LPMSG, hwnd : HWND, wmsgfiltermin : UINT, wmsgfiltermax : UINT, wremovemsg : UINT) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn PostMessageW(hwnd : HWND, msg : UINT, wparam : WPARAM, lparam : LPARAM) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn PostQuitMessage(nexitcode : i32));
windows_core::link!("user32.dll" "system" fn RegisterClassExW(param0 : *const WNDCLASSEXW) -> ATOM);
windows_core::link!("user32.dll" "system" fn RegisterClassW(lpwndclass : *const WNDCLASSW) -> ATOM);
windows_core::link!("user32.dll" "system" fn SendMessageW(hwnd : HWND, msg : UINT, wparam : WPARAM, lparam : LPARAM) -> LRESULT);
windows_core::link!("kernel32.dll" "system" fn SetHandleInformation(hobject : HANDLE, dwmask : DWORD, dwflags : DWORD) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn SetStdHandle(nstdhandle : DWORD, hhandle : HANDLE) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn SetThreadErrorMode(dwnewmode : DWORD, lpoldmode : LPDWORD) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn TranslateMessage(lpmsg : *const MSG) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn WideCharToMultiByte(codepage : UINT, dwflags : DWORD, lpwidecharstr : LPCWCH, cchwidechar : i32, lpmultibytestr : windows_core::PSTR, cbmultibyte : i32, lpdefaultchar : LPCCH, lpuseddefaultchar : LPBOOL) -> i32);
pub type ATOM = u16;
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct COPYDATASTRUCT {
    pub dwData: ULONG_PTR,
    pub cbData: DWORD,
    pub lpData: PVOID,
}
impl Default for COPYDATASTRUCT {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub const CP_ACP: i32 = 0;
pub type DWORD = u32;
#[cfg(target_arch = "x86")]
pub type FARPROC = Option<unsafe extern "system" fn() -> i32>;
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "arm64ec",
    target_arch = "x86_64"
))]
pub type FARPROC = Option<unsafe extern "system" fn() -> INT_PTR>;
pub type HANDLE = *mut core::ffi::c_void;
pub const HANDLE_FLAG_INHERIT: i32 = 1;
pub type HBRUSH = *mut HBRUSH__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HBRUSH__ {
    pub unused: i32,
}
pub type HCURSOR = *mut HICON__;
pub type HGLOBAL = *mut core::ffi::c_void;
pub type HICON = *mut HICON__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HICON__ {
    pub unused: i32,
}
pub type HINSTANCE = *mut HINSTANCE__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HINSTANCE__ {
    pub unused: i32,
}
pub type HMENU = *mut HMENU__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HMENU__ {
    pub unused: i32,
}
pub type HMODULE = *mut HINSTANCE__;
pub type HWND = *mut HWND__;
pub const HWND_MESSAGE: HWND = -3 as _;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HWND__ {
    pub unused: i32,
}
#[cfg_attr(target_arch = "x86", allow(dead_code))]
pub type INT_PTR = isize;
pub const LOAD_LIBRARY_SEARCH_DEFAULT_DIRS: i32 = 4096;
pub const LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR: i32 = 256;
pub type LONG = i32;
pub type LPARAM = isize;
pub type LPBOOL = *mut i32;
pub type LPCCH = *const i8;
pub type LPCWCH = *const u16;
pub type LPDWORD = *mut u32;
pub type LPMSG = *mut MSG;
pub type LPVOID = *mut core::ffi::c_void;
pub type LRESULT = isize;
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: UINT,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: DWORD,
    pub pt: POINT,
}
impl Default for MSG {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub const PM_REMOVE: i32 = 1;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct POINT {
    pub x: LONG,
    pub y: LONG,
}
pub type PVOID = *mut core::ffi::c_void;
pub const SEM_FAILCRITICALERRORS: i32 = 1;
pub const SEM_NOOPENFILEERRORBOX: i32 = 32768;
pub type SIZE_T = usize;
pub const STD_ERROR_HANDLE: DWORD = 4294967284;
pub const STD_INPUT_HANDLE: DWORD = 4294967286;
pub const STD_OUTPUT_HANDLE: DWORD = 4294967285;
pub type UINT = u32;
pub type ULONGLONG = u64;
pub type ULONG_PTR = usize;
pub const WM_APP: i32 = 32768;
pub const WM_CLOSE: i32 = 16;
pub const WM_COPYDATA: i32 = 74;
pub const WM_DESTROY: i32 = 2;
pub const WM_NULL: i32 = 0;
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct WNDCLASSEXW {
    pub cbSize: UINT,
    pub style: UINT,
    pub lpfnWndProc: WNDPROC,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: windows_core::PCWSTR,
    pub lpszClassName: windows_core::PCWSTR,
    pub hIconSm: HICON,
}
impl Default for WNDCLASSEXW {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct WNDCLASSW {
    pub style: UINT,
    pub lpfnWndProc: WNDPROC,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: windows_core::PCWSTR,
    pub lpszClassName: windows_core::PCWSTR,
}
impl Default for WNDCLASSW {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub type WNDPROC = Option<
    unsafe extern "system" fn(
        param0: HWND,
        param1: UINT,
        param2: WPARAM,
        param3: LPARAM,
    ) -> LRESULT,
>;
pub type WPARAM = usize;
