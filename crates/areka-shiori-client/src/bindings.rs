windows_core::link!("kernel32.dll" "system" fn AssignProcessToJobObject(hjob : HANDLE, hprocess : HANDLE) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn CloseHandle(hobject : HANDLE) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn CreateEventW(lpeventattributes : LPSECURITY_ATTRIBUTES, bmanualreset : windows_core::BOOL, binitialstate : windows_core::BOOL, lpname : windows_core::PCWSTR) -> HANDLE);
windows_core::link!("kernel32.dll" "system" fn CreateJobObjectW(lpjobattributes : LPSECURITY_ATTRIBUTES, lpname : windows_core::PCWSTR) -> HANDLE);
windows_core::link!("user32.dll" "system" fn CreateWindowExW(dwexstyle : DWORD, lpclassname : windows_core::PCWSTR, lpwindowname : windows_core::PCWSTR, dwstyle : DWORD, x : i32, y : i32, nwidth : i32, nheight : i32, hwndparent : HWND, hmenu : HMENU, hinstance : HINSTANCE, lpparam : LPVOID) -> HWND);
windows_core::link!("user32.dll" "system" fn DispatchMessageW(lpmsg : *const MSG) -> LRESULT);
windows_core::link!("user32.dll" "system" fn FindWindowExW(hwndparent : HWND, hwndchildafter : HWND, lpszclass : windows_core::PCWSTR, lpszwindow : windows_core::PCWSTR) -> HWND);
windows_core::link!("kernel32.dll" "system" fn GetACP() -> UINT);
windows_core::link!("kernel32.dll" "system" fn GetLastError() -> DWORD);
windows_core::link!("user32.dll" "system" fn GetQueueStatus(flags : UINT) -> DWORD);
windows_core::link!("kernel32.dll" "system" fn GetTickCount64() -> ULONGLONG);
windows_core::link!("user32.dll" "system" fn GetWindowThreadProcessId(hwnd : HWND, lpdwprocessid : LPDWORD) -> DWORD);
windows_core::link!("kernel32.dll" "system" fn MultiByteToWideChar(codepage : UINT, dwflags : DWORD, lpmultibytestr : LPCCH, cbmultibyte : i32, lpwidecharstr : windows_core::PWSTR, cchwidechar : i32) -> i32);
windows_core::link!("kernel32.dll" "system" fn OpenEventW(dwdesiredaccess : DWORD, binherithandle : windows_core::BOOL, lpname : windows_core::PCWSTR) -> HANDLE);
windows_core::link!("kernel32.dll" "system" fn OpenProcess(dwdesiredaccess : DWORD, binherithandle : windows_core::BOOL, dwprocessid : DWORD) -> HANDLE);
windows_core::link!("user32.dll" "system" fn PeekMessageW(lpmsg : LPMSG, hwnd : HWND, wmsgfiltermin : UINT, wmsgfiltermax : UINT, wremovemsg : UINT) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn PostMessageW(hwnd : HWND, msg : UINT, wparam : WPARAM, lparam : LPARAM) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn QueryInformationJobObject(hjob : HANDLE, jobobjectinformationclass : JOBOBJECTINFOCLASS, lpjobobjectinformation : LPVOID, cbjobobjectinformationlength : DWORD, lpreturnlength : LPDWORD) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn SendMessageTimeoutW(hwnd : HWND, msg : UINT, wparam : WPARAM, lparam : LPARAM, fuflags : UINT, utimeout : UINT, lpdwresult : PDWORD_PTR) -> LRESULT);
windows_core::link!("user32.dll" "system" fn SendMessageW(hwnd : HWND, msg : UINT, wparam : WPARAM, lparam : LPARAM) -> LRESULT);
windows_core::link!("kernel32.dll" "system" fn SetEvent(hevent : HANDLE) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn SetInformationJobObject(hjob : HANDLE, jobobjectinformationclass : JOBOBJECTINFOCLASS, lpjobobjectinformation : LPVOID, cbjobobjectinformationlength : DWORD) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn TerminateProcess(hprocess : HANDLE, uexitcode : UINT) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn TranslateMessage(lpmsg : *const MSG) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn WaitForSingleObject(hhandle : HANDLE, dwmilliseconds : DWORD) -> DWORD);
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
pub const CREATE_NO_WINDOW: i32 = 134217728;
pub type DWORD = u32;
pub const ERROR_ACCESS_DENIED: i32 = 5;
pub const ERROR_TIMEOUT: i32 = 1460;
pub const EVENT_MODIFY_STATE: i32 = 2;
pub type HANDLE = *mut core::ffi::c_void;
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
pub type HWND = *mut HWND__;
pub const HWND_MESSAGE: HWND = -3 as _;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HWND__ {
    pub unused: i32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct IO_COUNTERS {
    pub ReadOperationCount: ULONGLONG,
    pub WriteOperationCount: ULONGLONG,
    pub OtherOperationCount: ULONGLONG,
    pub ReadTransferCount: ULONGLONG,
    pub WriteTransferCount: ULONGLONG,
    pub OtherTransferCount: ULONGLONG,
}
pub type JOBOBJECTINFOCLASS = i32;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct JOBOBJECT_BASIC_LIMIT_INFORMATION {
    pub PerProcessUserTimeLimit: LARGE_INTEGER,
    pub PerJobUserTimeLimit: LARGE_INTEGER,
    pub LimitFlags: DWORD,
    pub MinimumWorkingSetSize: SIZE_T,
    pub MaximumWorkingSetSize: SIZE_T,
    pub ActiveProcessLimit: DWORD,
    pub Affinity: ULONG_PTR,
    pub PriorityClass: DWORD,
    pub SchedulingClass: DWORD,
}
impl Default for JOBOBJECT_BASIC_LIMIT_INFORMATION {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
    pub BasicLimitInformation: JOBOBJECT_BASIC_LIMIT_INFORMATION,
    pub IoInfo: IO_COUNTERS,
    pub ProcessMemoryLimit: SIZE_T,
    pub JobMemoryLimit: SIZE_T,
    pub PeakProcessMemoryUsed: SIZE_T,
    pub PeakJobMemoryUsed: SIZE_T,
}
impl Default for JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: i32 = 8192;
pub const JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK: i32 = 4096;
pub const JobObjectExtendedLimitInformation: JOBOBJECTINFOCLASS = 9;
#[repr(C)]
#[derive(Clone, Copy)]
pub union LARGE_INTEGER {
    pub Anonymous: LARGE_INTEGER_0,
    pub u: LARGE_INTEGER_1,
    pub QuadPart: LONGLONG,
}
impl Default for LARGE_INTEGER {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LARGE_INTEGER_0 {
    pub LowPart: DWORD,
    pub HighPart: LONG,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LARGE_INTEGER_1 {
    pub LowPart: DWORD,
    pub HighPart: LONG,
}
pub type LONG = i32;
pub type LONGLONG = i64;
pub type LPARAM = isize;
pub type LPCCH = *const i8;
pub type LPDWORD = *mut u32;
pub type LPMSG = *mut MSG;
pub type LPSECURITY_ATTRIBUTES = *mut SECURITY_ATTRIBUTES;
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
pub type PDWORD_PTR = *mut ULONG_PTR;
pub const PM_REMOVE: i32 = 1;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct POINT {
    pub x: LONG,
    pub y: LONG,
}
pub type PVOID = *mut core::ffi::c_void;
pub const QS_SENDMESSAGE: i32 = 64;
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SECURITY_ATTRIBUTES {
    pub nLength: DWORD,
    pub lpSecurityDescriptor: LPVOID,
    pub bInheritHandle: windows_core::BOOL,
}
impl Default for SECURITY_ATTRIBUTES {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub type SIZE_T = usize;
pub const SMTO_NORMAL: i32 = 0;
pub type UINT = u32;
pub type ULONGLONG = u64;
pub type ULONG_PTR = usize;
pub const WAIT_OBJECT_0: windows_core::NTSTATUS = windows_core::NTSTATUS(0x0_u32 as _);
pub const WM_COPYDATA: i32 = 74;
pub const WM_GETTEXTLENGTH: i32 = 14;
pub const WM_NULL: i32 = 0;
pub type WPARAM = usize;
