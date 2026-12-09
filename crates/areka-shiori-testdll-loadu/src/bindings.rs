windows_core::link!("kernel32.dll" "system" fn GlobalAlloc(uflags : UINT, dwbytes : SIZE_T) -> HGLOBAL);
windows_core::link!("kernel32.dll" "system" fn GlobalFree(hmem : HGLOBAL) -> HGLOBAL);
windows_core::link!("kernel32.dll" "system" fn SetLastError(dwerrcode : DWORD));
pub type DWORD = u32;
pub const ERROR_ACCESS_DENIED: i32 = 5;
pub type HGLOBAL = *mut core::ffi::c_void;
pub type SIZE_T = usize;
pub type UINT = u32;
