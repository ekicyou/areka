windows_core::link!("kernel32.dll" "system" fn GlobalAlloc(uflags : UINT, dwbytes : SIZE_T) -> HGLOBAL);
windows_core::link!("kernel32.dll" "system" fn GlobalFree(hmem : HGLOBAL) -> HGLOBAL);
pub type HGLOBAL = *mut core::ffi::c_void;
pub type SIZE_T = usize;
pub type UINT = u32;
