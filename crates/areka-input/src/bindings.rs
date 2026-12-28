windows_core::link!("user32.dll" "system" fn GetAsyncKeyState(vkey : i32) -> SHORT);
windows_core::link!("advapi32.dll" "system" fn RegGetValueW(hkey : HKEY, lpsubkey : windows_core::PCWSTR, lpvalue : windows_core::PCWSTR, dwflags : DWORD, pdwtype : LPDWORD, pvdata : PVOID, pcbdata : LPDWORD) -> LSTATUS);
windows_core::link!("user32.dll" "system" fn SystemParametersInfoW(uiaction : UINT, uiparam : UINT, pvparam : PVOID, fwinini : UINT) -> windows_core::BOOL);
pub type DWORD = u32;
pub const ERROR_FILE_NOT_FOUND: i32 = 2;
pub type HKEY = *mut HKEY__;
pub const HKEY_CURRENT_USER: HKEY = -2147483647 as _;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HKEY__ {
    pub unused: i32,
}
pub const IDC_ARROW: windows_core::PCSTR = windows_core::PCSTR(32512 as _);
pub const IDC_CROSS: windows_core::PCSTR = windows_core::PCSTR(32515 as _);
pub const IDC_HAND: windows_core::PCSTR = windows_core::PCSTR(32649 as _);
pub const IDC_HELP: windows_core::PCSTR = windows_core::PCSTR(32651 as _);
pub const IDC_IBEAM: windows_core::PCSTR = windows_core::PCSTR(32513 as _);
pub const IDC_NO: windows_core::PCSTR = windows_core::PCSTR(32648 as _);
pub const IDC_SIZEALL: windows_core::PCSTR = windows_core::PCSTR(32646 as _);
pub const IDC_WAIT: windows_core::PCSTR = windows_core::PCSTR(32514 as _);
pub type LPDWORD = *mut u32;
pub type LSTATUS = i32;
pub type PVOID = *mut core::ffi::c_void;
pub const RRF_RT_REG_DWORD: i32 = 16;
pub type SHORT = i16;
pub const SPI_GETMOUSEHOVERTIME: i32 = 102;
pub const SPI_GETWHEELSCROLLLINES: i32 = 104;
pub type UINT = u32;
pub const VK_LBUTTON: i32 = 1;
pub const VK_MBUTTON: i32 = 4;
pub const VK_RBUTTON: i32 = 2;
pub const VK_XBUTTON1: i32 = 5;
pub const VK_XBUTTON2: i32 = 6;
