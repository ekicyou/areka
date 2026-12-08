windows_core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> DWORD);
windows_core::link!("user32.dll" "system" fn PostThreadMessageW(idthread : DWORD, msg : UINT, wparam : WPARAM, lparam : LPARAM) -> windows_core::BOOL);
pub type DWORD = u32;
pub type LPARAM = isize;
pub type UINT = u32;
pub const WM_NULL: i32 = 0;
pub type WPARAM = usize;
