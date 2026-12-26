windows_core::link!("kernel32.dll" "system" fn GetCurrentPackageFamilyName(packagefamilynamelength : *mut UINT32, packagefamilyname : windows_core::PWSTR) -> LONG);
windows_core::link!("kernel32.dll" "system" fn GetCurrentPackageFullName(packagefullnamelength : *mut UINT32, packagefullname : windows_core::PWSTR) -> LONG);
windows_core::link!("kernel32.dll" "system" fn GetCurrentPackagePath(pathlength : *mut UINT32, path : windows_core::PWSTR) -> LONG);
pub const APPMODEL_ERROR_NO_PACKAGE: i32 = 15700;
pub const ERROR_INSUFFICIENT_BUFFER: i32 = 122;
pub type LONG = i32;
pub type UINT32 = u32;
