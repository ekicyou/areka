windows_core::link!("winmm.dll" "system" fn waveOutGetNumDevs() -> UINT);
pub type UINT = u32;
