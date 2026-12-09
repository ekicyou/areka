windows_core::link!("bcrypt.dll" "system" fn BCryptHash(halgorithm : BCRYPT_ALG_HANDLE, pbsecret : PUCHAR, cbsecret : ULONG, pbinput : PUCHAR, cbinput : ULONG, pboutput : PUCHAR, cboutput : ULONG) -> windows_core::NTSTATUS);
windows_core::link!("kernel32.dll" "system" fn FreeLibrary(hlibmodule : HMODULE) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn LoadLibraryExW(lplibfilename : windows_core::PCWSTR, hfile : HANDLE, dwflags : DWORD) -> HMODULE);
windows_core::link!("winhttp.dll" "system" fn WinHttpCloseHandle(hinternet : HINTERNET) -> windows_core::BOOL);
windows_core::link!("winhttp.dll" "system" fn WinHttpConnect(hsession : HINTERNET, pswzservername : windows_core::PCWSTR, nserverport : INTERNET_PORT, dwreserved : DWORD) -> HINTERNET);
windows_core::link!("winhttp.dll" "system" fn WinHttpCrackUrl(pwszurl : windows_core::PCWSTR, dwurllength : DWORD, dwflags : DWORD, lpurlcomponents : LPURL_COMPONENTS) -> windows_core::BOOL);
windows_core::link!("winhttp.dll" "system" fn WinHttpOpen(pszagentw : windows_core::PCWSTR, dwaccesstype : DWORD, pszproxyw : windows_core::PCWSTR, pszproxybypassw : windows_core::PCWSTR, dwflags : DWORD) -> HINTERNET);
windows_core::link!("winhttp.dll" "system" fn WinHttpOpenRequest(hconnect : HINTERNET, pwszverb : windows_core::PCWSTR, pwszobjectname : windows_core::PCWSTR, pwszversion : windows_core::PCWSTR, pwszreferrer : windows_core::PCWSTR, ppwszaccepttypes : *mut windows_core::PCWSTR, dwflags : DWORD) -> HINTERNET);
windows_core::link!("winhttp.dll" "system" fn WinHttpQueryDataAvailable(hrequest : HINTERNET, lpdwnumberofbytesavailable : LPDWORD) -> windows_core::BOOL);
windows_core::link!("winhttp.dll" "system" fn WinHttpQueryHeaders(hrequest : HINTERNET, dwinfolevel : DWORD, pwszname : windows_core::PCWSTR, lpbuffer : LPVOID, lpdwbufferlength : LPDWORD, lpdwindex : LPDWORD) -> windows_core::BOOL);
windows_core::link!("winhttp.dll" "system" fn WinHttpReadData(hrequest : HINTERNET, lpbuffer : LPVOID, dwnumberofbytestoread : DWORD, lpdwnumberofbytesread : LPDWORD) -> windows_core::BOOL);
windows_core::link!("winhttp.dll" "system" fn WinHttpReceiveResponse(hrequest : HINTERNET, lpreserved : LPVOID) -> windows_core::BOOL);
windows_core::link!("winhttp.dll" "system" fn WinHttpSendRequest(hrequest : HINTERNET, lpszheaders : windows_core::PCWSTR, dwheaderslength : DWORD, lpoptional : LPVOID, dwoptionallength : DWORD, dwtotallength : DWORD, dwcontext : DWORD_PTR) -> windows_core::BOOL);
windows_core::link!("winhttp.dll" "system" fn WinHttpSetTimeouts(hinternet : HINTERNET, nresolvetimeout : i32, nconnecttimeout : i32, nsendtimeout : i32, nreceivetimeout : i32) -> windows_core::BOOL);
pub type BCRYPT_ALG_HANDLE = *mut core::ffi::c_void;
pub const BCRYPT_MD5_ALG_HANDLE: BCRYPT_ALG_HANDLE = 33 as _;
pub type DWORD = u32;
pub type DWORD_PTR = usize;
pub type HANDLE = *mut core::ffi::c_void;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HINSTANCE__ {
    pub unused: i32,
}
pub type HINTERNET = *mut core::ffi::c_void;
pub type HMODULE = *mut HINSTANCE__;
pub type INTERNET_PORT = u16;
pub type INTERNET_SCHEME = i32;
pub const LOAD_LIBRARY_AS_IMAGE_RESOURCE: i32 = 32;
pub type LPDWORD = *mut u32;
pub type LPURL_COMPONENTS = *mut URL_COMPONENTS;
pub type LPVOID = *mut core::ffi::c_void;
pub type PUCHAR = *mut u8;
pub type ULONG = u32;
#[repr(C, packed(4))]
#[cfg(target_arch = "x86")]
#[derive(Clone, Copy, Default)]
pub struct URL_COMPONENTS {
    pub dwStructSize: DWORD,
    pub lpszScheme: windows_core::PWSTR,
    pub dwSchemeLength: DWORD,
    pub nScheme: INTERNET_SCHEME,
    pub lpszHostName: windows_core::PWSTR,
    pub dwHostNameLength: DWORD,
    pub nPort: INTERNET_PORT,
    pub lpszUserName: windows_core::PWSTR,
    pub dwUserNameLength: DWORD,
    pub lpszPassword: windows_core::PWSTR,
    pub dwPasswordLength: DWORD,
    pub lpszUrlPath: windows_core::PWSTR,
    pub dwUrlPathLength: DWORD,
    pub lpszExtraInfo: windows_core::PWSTR,
    pub dwExtraInfoLength: DWORD,
}
#[repr(C, packed(8))]
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "arm64ec",
    target_arch = "x86_64"
))]
#[derive(Clone, Copy, Default)]
pub struct URL_COMPONENTS {
    pub dwStructSize: DWORD,
    pub lpszScheme: windows_core::PWSTR,
    pub dwSchemeLength: DWORD,
    pub nScheme: INTERNET_SCHEME,
    pub lpszHostName: windows_core::PWSTR,
    pub dwHostNameLength: DWORD,
    pub nPort: INTERNET_PORT,
    pub lpszUserName: windows_core::PWSTR,
    pub dwUserNameLength: DWORD,
    pub lpszPassword: windows_core::PWSTR,
    pub dwPasswordLength: DWORD,
    pub lpszUrlPath: windows_core::PWSTR,
    pub dwUrlPathLength: DWORD,
    pub lpszExtraInfo: windows_core::PWSTR,
    pub dwExtraInfoLength: DWORD,
}
pub const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: i32 = 4;
pub const WINHTTP_FLAG_SECURE: i32 = 8388608;
pub const WINHTTP_QUERY_FLAG_NUMBER: i32 = 536870912;
pub const WINHTTP_QUERY_STATUS_CODE: i32 = 19;
