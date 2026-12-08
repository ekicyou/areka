windows_core::link!("user32.dll" "system" fn SystemParametersInfoW(uiaction : UINT, uiparam : UINT, pvparam : PVOID, fwinini : UINT) -> windows_core::BOOL);
pub type HCURSOR = *mut HICON__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HICON__ {
    pub unused: i32,
}
pub type HWND = *mut HWND__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HWND__ {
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
pub type PVOID = *mut core::ffi::c_void;
pub const SPI_GETWHEELSCROLLLINES: i32 = 104;
pub type UINT = u32;
