windows_core::link!("user32.dll" "system" fn AppendMenuW(hmenu : HMENU, uflags : UINT, uidnewitem : UINT_PTR, lpnewitem : windows_core::PCWSTR) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn ClientToScreen(hwnd : HWND, lppoint : LPPOINT) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn CloseClipboard() -> windows_core::BOOL);
windows_core::link!("ole32.dll" "system" fn CoCreateInstance(rclsid : *const IID, punkouter : *mut core::ffi::c_void, dwclscontext : DWORD, riid : *const IID, ppv : *mut LPVOID) -> windows_core::HRESULT);
windows_core::link!("ole32.dll" "system" fn CoInitializeEx(pvreserved : LPVOID, dwcoinit : DWORD) -> windows_core::HRESULT);
windows_core::link!("ole32.dll" "system" fn CoTaskMemFree(pv : LPVOID));
windows_core::link!("ole32.dll" "system" fn CoUninitialize());
windows_core::link!("comdlg32.dll" "system" fn CommDlgExtendedError() -> DWORD);
windows_core::link!("gdi32.dll" "system" fn CreateDIBSection(hdc : HDC, pbmi : *const BITMAPINFO, usage : UINT, ppvbits : *mut *mut core::ffi::c_void, hsection : HANDLE, offset : DWORD) -> HBITMAP);
windows_core::link!("user32.dll" "system" fn CreatePopupMenu() -> HMENU);
windows_core::link!("user32.dll" "system" fn CreateWindowExW(dwexstyle : DWORD, lpclassname : windows_core::PCWSTR, lpwindowname : windows_core::PCWSTR, dwstyle : DWORD, x : i32, y : i32, nwidth : i32, nheight : i32, hwndparent : HWND, hmenu : HMENU, hinstance : HINSTANCE, lpparam : LPVOID) -> HWND);
windows_core::link!("gdi32.dll" "system" fn DeleteObject(ho : HGDIOBJ) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn DestroyMenu(hmenu : HMENU) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn DestroyWindow(hwnd : HWND) -> windows_core::BOOL);
windows_core::link!("dwmapi.dll" "system" fn DwmInvalidateIconicBitmaps(hwnd : HWND) -> windows_core::HRESULT);
windows_core::link!("dwmapi.dll" "system" fn DwmSetIconicThumbnail(hwnd : HWND, hbmp : HBITMAP, dwsitflags : DWORD) -> windows_core::HRESULT);
windows_core::link!("dwmapi.dll" "system" fn DwmSetWindowAttribute(hwnd : HWND, dwattribute : DWORD, pvattribute : LPCVOID, cbattribute : DWORD) -> windows_core::HRESULT);
windows_core::link!("user32.dll" "system" fn EmptyClipboard() -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn GetForegroundWindow() -> HWND);
windows_core::link!("kernel32.dll" "system" fn GetLastError() -> DWORD);
windows_core::link!("user32.dll" "system" fn GetMenuItemCount(hmenu : HMENU) -> i32);
windows_core::link!("user32.dll" "system" fn GetMenuItemID(hmenu : HMENU, npos : i32) -> UINT);
windows_core::link!("user32.dll" "system" fn GetMenuState(hmenu : HMENU, uid : UINT, uflags : UINT) -> UINT);
windows_core::link!("user32.dll" "system" fn GetMenuStringW(hmenu : HMENU, uiditem : UINT, lpstring : windows_core::PWSTR, cchmax : i32, flags : UINT) -> i32);
windows_core::link!("kernel32.dll" "system" fn GetModuleHandleW(lpmodulename : windows_core::PCWSTR) -> HMODULE);
windows_core::link!("comdlg32.dll" "system" fn GetOpenFileNameW(param0 : LPOPENFILENAMEW) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn GetSubMenu(hmenu : HMENU, npos : i32) -> HMENU);
windows_core::link!("user32.dll" "system" fn GetSystemMetricsForDpi(nindex : i32, dpi : UINT) -> i32);
windows_core::link!("kernel32.dll" "system" fn GlobalAlloc(uflags : UINT, dwbytes : SIZE_T) -> HGLOBAL);
windows_core::link!("kernel32.dll" "system" fn GlobalFree(hmem : HGLOBAL) -> HGLOBAL);
windows_core::link!("kernel32.dll" "system" fn GlobalLock(hmem : HGLOBAL) -> LPVOID);
windows_core::link!("kernel32.dll" "system" fn GlobalUnlock(hmem : HGLOBAL) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn IsWindowVisible(hwnd : HWND) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn LoadImageW(hinst : HINSTANCE, name : windows_core::PCWSTR, r#type : UINT, cx : i32, cy : i32, fuload : UINT) -> HANDLE);
windows_core::link!("user32.dll" "system" fn OpenClipboard(hwndnewowner : HWND) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn PeekMessageW(lpmsg : LPMSG, hwnd : HWND, wmsgfiltermin : UINT, wmsgfiltermax : UINT, wremovemsg : UINT) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn PostMessageW(hwnd : HWND, msg : UINT, wparam : WPARAM, lparam : LPARAM) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn PostQuitMessage(nexitcode : i32));
windows_core::link!("shell32.dll" "system" fn SHGetKnownFolderPath(rfid : *const KNOWNFOLDERID, dwflags : DWORD, htoken : HANDLE, ppszpath : *mut windows_core::PWSTR) -> windows_core::HRESULT);
windows_core::link!("user32.dll" "system" fn SetClipboardData(uformat : UINT, hmem : HANDLE) -> HANDLE);
windows_core::link!("user32.dll" "system" fn SetForegroundWindow(hwnd : HWND) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn SetLastError(dwerrcode : DWORD));
windows_core::link!("user32.dll" "system" fn SetWindowTextW(hwnd : HWND, lpstring : windows_core::PCWSTR) -> windows_core::BOOL);
windows_core::link!("user32.dll" "system" fn TrackPopupMenuEx(hmenu : HMENU, uflags : UINT, x : i32, y : i32, hwnd : HWND, lptpm : LPTPMPARAMS) -> windows_core::BOOL);
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdaptiveNotificationText(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    AdaptiveNotificationText,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl windows_core::RuntimeType for AdaptiveNotificationText {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, IAdaptiveNotificationText>();
}
unsafe impl windows_core::Interface for AdaptiveNotificationText {
    type Vtable = <IAdaptiveNotificationText as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID = <IAdaptiveNotificationText as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl core::ops::Deref for AdaptiveNotificationText {
    type Target = IAdaptiveNotificationText;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
impl windows_core::RuntimeName for AdaptiveNotificationText {
    const NAME: &'static str = "Windows.UI.Notifications.AdaptiveNotificationText";
}
unsafe impl Send for AdaptiveNotificationText {}
unsafe impl Sync for AdaptiveNotificationText {}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppDisplayInfo(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    AppDisplayInfo,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl windows_core::RuntimeType for AppDisplayInfo {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, IAppDisplayInfo>();
}
unsafe impl windows_core::Interface for AppDisplayInfo {
    type Vtable = <IAppDisplayInfo as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID = <IAppDisplayInfo as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl core::ops::Deref for AppDisplayInfo {
    type Target = IAppDisplayInfo;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
impl windows_core::RuntimeName for AppDisplayInfo {
    const NAME: &'static str = "Windows.ApplicationModel.AppDisplayInfo";
}
unsafe impl Send for AppDisplayInfo {}
unsafe impl Sync for AppDisplayInfo {}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppInfo(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    AppInfo,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl windows_core::RuntimeType for AppInfo {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, IAppInfo>();
}
unsafe impl windows_core::Interface for AppInfo {
    type Vtable = <IAppInfo as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID = <IAppInfo as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl core::ops::Deref for AppInfo {
    type Target = IAppInfo;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
impl windows_core::RuntimeName for AppInfo {
    const NAME: &'static str = "Windows.ApplicationModel.AppInfo";
}
unsafe impl Send for AppInfo {}
unsafe impl Sync for AppInfo {}
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BITMAPINFO {
    pub bmiHeader: BITMAPINFOHEADER,
    pub bmiColors: [RGBQUAD; 1],
}
impl Default for BITMAPINFO {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BITMAPINFOHEADER {
    pub biSize: DWORD,
    pub biWidth: LONG,
    pub biHeight: LONG,
    pub biPlanes: WORD,
    pub biBitCount: WORD,
    pub biCompression: DWORD,
    pub biSizeImage: DWORD,
    pub biXPelsPerMeter: LONG,
    pub biYPelsPerMeter: LONG,
    pub biClrUsed: DWORD,
    pub biClrImportant: DWORD,
}
pub const BI_RGB: i32 = 0;
pub type BYTE = u8;
pub const CF_UNICODETEXT: i32 = 13;
pub type CLSCTX = i32;
pub const CLSCTX_INPROC_SERVER: CLSCTX = 1;
pub type COINIT = i32;
pub const COINIT_APARTMENTTHREADED: COINIT = 2;
pub const COINIT_MULTITHREADED: COINIT = 0;
pub const DIB_RGB_COLORS: i32 = 0;
pub const DWMWA_DISALLOW_PEEK: DWMWINDOWATTRIBUTE = 11;
pub const DWMWA_FORCE_ICONIC_REPRESENTATION: DWMWINDOWATTRIBUTE = 7;
pub const DWMWA_HAS_ICONIC_BITMAP: DWMWINDOWATTRIBUTE = 10;
pub type DWMWINDOWATTRIBUTE = i32;
pub type DWORD = u32;
pub const ERROR_CANCELLED: i32 = 1223;
pub const E_ACCESSDENIED: windows_core::HRESULT = windows_core::HRESULT(0x80070005_u32 as _);
pub const E_FAIL: windows_core::HRESULT = windows_core::HRESULT(0x80004005_u32 as _);
pub const E_POINTER: windows_core::HRESULT = windows_core::HRESULT(0x80004003_u32 as _);
pub type FILEOPENDIALOGOPTIONS = u32;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FILETIME {
    pub dwLowDateTime: DWORD,
    pub dwHighDateTime: DWORD,
}
pub const FOLDERID_Programs: windows_core::GUID =
    windows_core::GUID::from_u128(0xa77f5d77_2e2b_44c3_a6a2_aba601054a51);
pub const FOS_DONTADDTORECENT: _FILEOPENDIALOGOPTIONS = 33554432;
pub const FOS_FORCEFILESYSTEM: _FILEOPENDIALOGOPTIONS = 64;
pub const FOS_PATHMUSTEXIST: _FILEOPENDIALOGOPTIONS = 2048;
pub const FOS_PICKFOLDERS: _FILEOPENDIALOGOPTIONS = 32;
pub const FileOpenDialog: windows_core::GUID =
    windows_core::GUID::from_u128(0xdc1c5a9c_e88a_4dde_a5a1_60f82a20aef7);
pub const GENERIC_READ: u32 = 2147483648;
pub const GMEM_MOVEABLE: i32 = 2;
pub const GUID_WICPixelFormat32bppRGBA: windows_core::GUID =
    windows_core::GUID::from_u128(0xf5c7ad2d_6a8d_43dd_a7a8_a29935261ae9);
pub type HANDLE = *mut core::ffi::c_void;
pub type HBITMAP = *mut HBITMAP__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HBITMAP__ {
    pub unused: i32,
}
pub type HDC = *mut HDC__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HDC__ {
    pub unused: i32,
}
pub type HGDIOBJ = *mut core::ffi::c_void;
pub type HGLOBAL = *mut core::ffi::c_void;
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
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HWND__ {
    pub unused: i32,
}
windows_core::imp::define_winrt_interface!(
    IAdaptiveNotificationText,
    IAdaptiveNotificationText_Vtbl,
    0x46d4a3be_609a_4326_a40b_bfde872034a3
);
impl IAdaptiveNotificationText {
    pub(crate) fn Text(&self) -> windows_core::Result<String> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Text)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| {
                let hstring: windows_core::HSTRING = core::mem::transmute(result__);
                hstring.to_string_lossy()
            })
        }
    }
}
#[repr(C)]
pub struct IAdaptiveNotificationText_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub Text: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    IAppDisplayInfo,
    IAppDisplayInfo_Vtbl,
    0x1aeb1103_e4d4_41aa_a4f6_c4a276e79eac
);
impl IAppDisplayInfo {
    pub(crate) fn DisplayName(&self) -> windows_core::Result<String> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).DisplayName)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| {
                let hstring: windows_core::HSTRING = core::mem::transmute(result__);
                hstring.to_string_lossy()
            })
        }
    }
}
#[repr(C)]
pub struct IAppDisplayInfo_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub DisplayName: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    IAppInfo,
    IAppInfo_Vtbl,
    0xcf7f59b3_6a09_4de8_a6c0_5792d56880d1
);
impl IAppInfo {
    pub(crate) fn DisplayInfo(&self) -> windows_core::Result<AppDisplayInfo> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).DisplayInfo)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub(crate) fn PackageFamilyName(&self) -> windows_core::Result<String> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).PackageFamilyName)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| {
                let hstring: windows_core::HSTRING = core::mem::transmute(result__);
                hstring.to_string_lossy()
            })
        }
    }
}
#[repr(C)]
pub struct IAppInfo_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    Id: usize,
    AppUserModelId: usize,
    pub DisplayInfo: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub PackageFamilyName: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
pub const ICON_BIG: i32 = 1;
pub const ICON_SMALL: i32 = 0;
windows_core::imp::define_interface!(
    ID2D1Device,
    ID2D1Device_Vtbl,
    0x47dd575d_ac05_4cdd_8049_9b02cd16f44c
);
impl core::ops::Deref for ID2D1Device {
    type Target = ID2D1Resource;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(ID2D1Device, windows_core::IUnknown, ID2D1Resource);
#[repr(C)]
pub struct ID2D1Device_Vtbl {
    pub base__: ID2D1Resource_Vtbl,
    CreateDeviceContext: usize,
    CreatePrintControl: usize,
    SetMaximumTextureMemory: usize,
    GetMaximumTextureMemory: usize,
    ClearResources: usize,
}
windows_core::imp::define_interface!(
    ID2D1Resource,
    ID2D1Resource_Vtbl,
    0x2cd90691_12e2_11dc_9fed_001143a055f9
);
windows_core::imp::interface_hierarchy!(ID2D1Resource, windows_core::IUnknown);
#[repr(C)]
pub struct ID2D1Resource_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    GetFactory: usize,
}
pub const IDC_CROSS: windows_core::PCSTR = windows_core::PCSTR(32515 as _);
pub const IDC_HELP: windows_core::PCSTR = windows_core::PCSTR(32651 as _);
windows_core::imp::define_interface!(
    IFileDialog,
    IFileDialog_Vtbl,
    0x42f85136_db7e_439c_85f1_e4075d135fc8
);
impl core::ops::Deref for IFileDialog {
    type Target = IModalWindow;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(IFileDialog, windows_core::IUnknown, IModalWindow);
impl IFileDialog {
    pub(crate) unsafe fn SetOptions(&self, fos: FILEOPENDIALOGOPTIONS) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).SetOptions)(
                windows_core::Interface::as_raw(self),
                fos,
            )
        }
    }
    pub(crate) unsafe fn GetOptions(
        &self,
        pfos: *mut FILEOPENDIALOGOPTIONS,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).GetOptions)(
                windows_core::Interface::as_raw(self),
                pfos as _,
            )
        }
    }
    pub(crate) unsafe fn SetTitle<P0>(&self, psztitle: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetTitle)(
                windows_core::Interface::as_raw(self),
                psztitle.param().abi(),
            )
        }
    }
    pub(crate) unsafe fn GetResult(&self) -> windows_core::Result<IShellItem> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetResult)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
#[repr(C)]
pub struct IFileDialog_Vtbl {
    pub base__: IModalWindow_Vtbl,
    SetFileTypes: usize,
    SetFileTypeIndex: usize,
    GetFileTypeIndex: usize,
    Advise: usize,
    Unadvise: usize,
    pub SetOptions: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        FILEOPENDIALOGOPTIONS,
    ) -> windows_core::HRESULT,
    pub GetOptions: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut FILEOPENDIALOGOPTIONS,
    ) -> windows_core::HRESULT,
    SetDefaultFolder: usize,
    SetFolder: usize,
    GetFolder: usize,
    GetCurrentSelection: usize,
    SetFileName: usize,
    GetFileName: usize,
    pub SetTitle: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::PCWSTR,
    ) -> windows_core::HRESULT,
    SetOkButtonLabel: usize,
    SetFileNameLabel: usize,
    pub GetResult: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    AddPlace: usize,
    SetDefaultExtension: usize,
    Close: usize,
    SetClientGuid: usize,
    ClearClientData: usize,
    SetFilter: usize,
}
windows_core::imp::define_interface!(
    IFileOpenDialog,
    IFileOpenDialog_Vtbl,
    0xd57c7288_d4ad_4768_be02_9d969532d960
);
impl core::ops::Deref for IFileOpenDialog {
    type Target = IFileDialog;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(
    IFileOpenDialog,
    windows_core::IUnknown,
    IModalWindow,
    IFileDialog
);
#[repr(C)]
pub struct IFileOpenDialog_Vtbl {
    pub base__: IFileDialog_Vtbl,
    GetResults: usize,
    GetSelectedItems: usize,
}
pub type IID = windows_core::GUID;
pub const IMAGE_ICON: i32 = 1;
windows_core::imp::define_interface!(
    IModalWindow,
    IModalWindow_Vtbl,
    0xb4db1657_70d7_485e_8e3e_6fcb5a5c1802
);
windows_core::imp::interface_hierarchy!(IModalWindow, windows_core::IUnknown);
impl IModalWindow {
    pub(crate) unsafe fn Show(&self, hwndowner: Option<HWND>) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).Show)(
                windows_core::Interface::as_raw(self),
                hwndowner.unwrap_or(core::mem::zeroed()) as _,
            )
        }
    }
}
#[repr(C)]
pub struct IModalWindow_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    pub Show: unsafe extern "system" fn(*mut core::ffi::c_void, HWND) -> windows_core::HRESULT,
}
pub type INT = i32;
windows_core::imp::define_winrt_interface!(
    INotification,
    INotification_Vtbl,
    0x108037fe_eb76_4f82_97bc_da07530a2e20
);
impl INotification {
    pub(crate) fn Visual(&self) -> windows_core::Result<NotificationVisual> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Visual)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
#[repr(C)]
pub struct INotification_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    ExpirationTime: usize,
    SetExpirationTime: usize,
    pub Visual: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    INotificationBinding,
    INotificationBinding_Vtbl,
    0xf29e4b85_0370_4ad3_b4ea_da9e35e7eabf
);
impl INotificationBinding {
    pub(crate) fn GetTextElements(
        &self,
    ) -> windows_core::Result<windows_collections::IVectorView<AdaptiveNotificationText>> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetTextElements)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
#[repr(C)]
pub struct INotificationBinding_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    Template: usize,
    SetTemplate: usize,
    Language: usize,
    SetLanguage: usize,
    Hints: usize,
    pub GetTextElements: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    INotificationVisual,
    INotificationVisual_Vtbl,
    0x68835b8e_aa56_4e11_86d3_5f9a6957bc5b
);
impl INotificationVisual {
    pub(crate) fn GetBinding(
        &self,
        templatename: &str,
    ) -> windows_core::Result<NotificationBinding> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetBinding)(
                windows_core::Interface::as_raw(self),
                core::mem::transmute_copy(&windows_core::HSTRING::from(templatename)),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
#[repr(C)]
pub struct INotificationVisual_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    Language: usize,
    SetLanguage: usize,
    Bindings: usize,
    pub GetBinding: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_interface!(
    IPersist,
    IPersist_Vtbl,
    0x0000010c_0000_0000_c000_000000000046
);
windows_core::imp::interface_hierarchy!(IPersist, windows_core::IUnknown);
#[repr(C)]
pub struct IPersist_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    GetClassID: usize,
}
windows_core::imp::define_interface!(
    IPersistFile,
    IPersistFile_Vtbl,
    0x0000010b_0000_0000_c000_000000000046
);
impl core::ops::Deref for IPersistFile {
    type Target = IPersist;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(IPersistFile, windows_core::IUnknown, IPersist);
impl IPersistFile {
    pub(crate) unsafe fn Load(
        &self,
        pszfilename: LPCOLESTR,
        dwmode: DWORD,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).Load)(
                windows_core::Interface::as_raw(self),
                pszfilename,
                dwmode,
            )
        }
    }
    pub(crate) unsafe fn Save(
        &self,
        pszfilename: Option<LPCOLESTR>,
        fremember: bool,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).Save)(
                windows_core::Interface::as_raw(self),
                pszfilename.unwrap_or(core::mem::zeroed()) as _,
                fremember.into(),
            )
        }
    }
}
#[repr(C)]
pub struct IPersistFile_Vtbl {
    pub base__: IPersist_Vtbl,
    IsDirty: usize,
    pub Load: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        LPCOLESTR,
        DWORD,
    ) -> windows_core::HRESULT,
    pub Save: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        LPCOLESTR,
        windows_core::BOOL,
    ) -> windows_core::HRESULT,
    SaveCompleted: usize,
    GetCurFile: usize,
}
windows_core::imp::define_interface!(
    IShellItem,
    IShellItem_Vtbl,
    0x43826d1e_e718_42ee_bc55_a1e261c37bfe
);
windows_core::imp::interface_hierarchy!(IShellItem, windows_core::IUnknown);
impl IShellItem {
    pub(crate) unsafe fn GetDisplayName(
        &self,
        sigdnname: SIGDN,
        ppszname: *mut windows_core::PWSTR,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).GetDisplayName)(
                windows_core::Interface::as_raw(self),
                sigdnname,
                ppszname as _,
            )
        }
    }
}
#[repr(C)]
pub struct IShellItem_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    BindToHandler: usize,
    GetParent: usize,
    pub GetDisplayName: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        SIGDN,
        *mut windows_core::PWSTR,
    ) -> windows_core::HRESULT,
    GetAttributes: usize,
    Compare: usize,
}
windows_core::imp::define_interface!(
    IShellLinkW,
    IShellLinkW_Vtbl,
    0x000214f9_0000_0000_c000_000000000046
);
windows_core::imp::interface_hierarchy!(IShellLinkW, windows_core::IUnknown);
impl IShellLinkW {
    pub(crate) unsafe fn GetPath(
        &self,
        pszfile: windows_core::PWSTR,
        cch: i32,
        pfd: Option<*mut WIN32_FIND_DATAW>,
        fflags: DWORD,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).GetPath)(
                windows_core::Interface::as_raw(self),
                pszfile,
                cch,
                pfd.unwrap_or(core::mem::zeroed()) as _,
                fflags,
            )
        }
    }
    pub(crate) unsafe fn SetWorkingDirectory<P0>(&self, pszdir: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetWorkingDirectory)(
                windows_core::Interface::as_raw(self),
                pszdir.param().abi(),
            )
        }
    }
    pub(crate) unsafe fn GetArguments(
        &self,
        pszargs: windows_core::PWSTR,
        cch: i32,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).GetArguments)(
                windows_core::Interface::as_raw(self),
                pszargs,
                cch,
            )
        }
    }
    pub(crate) unsafe fn SetArguments<P0>(&self, pszargs: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetArguments)(
                windows_core::Interface::as_raw(self),
                pszargs.param().abi(),
            )
        }
    }
    pub(crate) unsafe fn SetPath<P0>(&self, pszfile: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetPath)(
                windows_core::Interface::as_raw(self),
                pszfile.param().abi(),
            )
        }
    }
}
#[repr(C)]
pub struct IShellLinkW_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    pub GetPath: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::PWSTR,
        i32,
        *mut WIN32_FIND_DATAW,
        DWORD,
    ) -> windows_core::HRESULT,
    GetIDList: usize,
    SetIDList: usize,
    GetDescription: usize,
    SetDescription: usize,
    GetWorkingDirectory: usize,
    pub SetWorkingDirectory: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::PCWSTR,
    ) -> windows_core::HRESULT,
    pub GetArguments: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::PWSTR,
        i32,
    ) -> windows_core::HRESULT,
    pub SetArguments: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::PCWSTR,
    ) -> windows_core::HRESULT,
    GetHotkey: usize,
    SetHotkey: usize,
    GetShowCmd: usize,
    SetShowCmd: usize,
    GetIconLocation: usize,
    SetIconLocation: usize,
    SetRelativePath: usize,
    Resolve: usize,
    pub SetPath: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::PCWSTR,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    IUserNotification,
    IUserNotification_Vtbl,
    0xadf7e52f_4e53_42d5_9c33_eb5ea515b23e
);
impl IUserNotification {
    pub(crate) fn Notification(&self) -> windows_core::Result<Notification> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Notification)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub(crate) fn AppInfo(&self) -> windows_core::Result<AppInfo> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).AppInfo)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub(crate) fn Id(&self) -> windows_core::Result<u32> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Id)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub(crate) fn CreationTime(&self) -> windows_core::Result<windows_time::DateTime> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).CreationTime)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
}
#[repr(C)]
pub struct IUserNotification_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub Notification: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub AppInfo: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub Id: unsafe extern "system" fn(*mut core::ffi::c_void, *mut u32) -> windows_core::HRESULT,
    pub CreationTime: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut windows_time::DateTime,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    IUserNotificationChangedEventArgs,
    IUserNotificationChangedEventArgs_Vtbl,
    0xb6bd6839_79cf_4b25_82c0_0ce1eef81f8c
);
#[repr(C)]
pub struct IUserNotificationChangedEventArgs_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
}
windows_core::imp::define_winrt_interface!(
    IUserNotificationListener,
    IUserNotificationListener_Vtbl,
    0x62553e41_8a06_4cef_8215_6033a5be4b03
);
impl IUserNotificationListener {
    pub(crate) fn RequestAccessAsync(
        &self,
    ) -> windows_core::Result<windows_future::IAsyncOperation<UserNotificationListenerAccessStatus>>
    {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).RequestAccessAsync)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub(crate) fn GetAccessStatus(
        &self,
    ) -> windows_core::Result<UserNotificationListenerAccessStatus> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetAccessStatus)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub(crate) fn NotificationChanged<F>(
        &self,
        handler: F,
    ) -> windows_core::Result<windows_core::EventRevoker>
    where
        F: Fn(
                windows_core::Ref<UserNotificationListener>,
                windows_core::Ref<UserNotificationChangedEventArgs>,
            ) + Send
            + Sync
            + 'static,
    {
        let handler: TypedEventHandler<UserNotificationListener, UserNotificationChangedEventArgs> = {
            let com = windows_core::imp::DelegateBox::<
                TypedEventHandler<UserNotificationListener, UserNotificationChangedEventArgs>,
                F,
            >::new(
                &TypedEventHandlerBox::<
                    UserNotificationListener,
                    UserNotificationChangedEventArgs,
                    F,
                >::VTABLE,
                handler,
            );
            unsafe { core::mem::transmute(windows_core::imp::box_new(com)) }
        };
        unsafe {
            let mut result__ = core::mem::zeroed();
            let token__ = (windows_core::Interface::vtable(self).NotificationChanged)(
                windows_core::Interface::as_raw(self),
                windows_core::Interface::as_raw(&handler),
                &mut result__,
            )
            .map(|| result__)?;
            Ok(windows_core::EventRevoker::new(
                self.clone(),
                token__,
                windows_core::Interface::vtable(self).RemoveNotificationChanged,
            ))
        }
    }
    pub(crate) fn GetNotificationsAsync(
        &self,
        kinds: NotificationKinds,
    ) -> windows_core::Result<
        windows_future::IAsyncOperation<windows_collections::IVectorView<UserNotification>>,
    > {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetNotificationsAsync)(
                windows_core::Interface::as_raw(self),
                kinds,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
#[repr(C)]
pub struct IUserNotificationListener_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub RequestAccessAsync: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub GetAccessStatus: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut UserNotificationListenerAccessStatus,
    ) -> windows_core::HRESULT,
    pub NotificationChanged: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut i64,
    ) -> windows_core::HRESULT,
    pub RemoveNotificationChanged:
        unsafe extern "system" fn(*mut core::ffi::c_void, i64) -> windows_core::HRESULT,
    pub GetNotificationsAsync: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        NotificationKinds,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    IUserNotificationListenerStatics,
    IUserNotificationListenerStatics_Vtbl,
    0xff6123cf_4386_4aa3_b73d_b804e5b63b23
);
#[repr(C)]
pub struct IUserNotificationListenerStatics_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub Current: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_interface!(
    IWICBitmapDecoder,
    IWICBitmapDecoder_Vtbl,
    0x9edde9e7_8dee_47ea_99df_e6faf2ed44bf
);
windows_core::imp::interface_hierarchy!(IWICBitmapDecoder, windows_core::IUnknown);
impl IWICBitmapDecoder {
    pub(crate) unsafe fn GetFrame(
        &self,
        index: UINT,
    ) -> windows_core::Result<IWICBitmapFrameDecode> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetFrame)(
                windows_core::Interface::as_raw(self),
                index,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
#[repr(C)]
pub struct IWICBitmapDecoder_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    QueryCapability: usize,
    Initialize: usize,
    GetContainerFormat: usize,
    GetDecoderInfo: usize,
    CopyPalette: usize,
    GetMetadataQueryReader: usize,
    GetPreview: usize,
    GetColorContexts: usize,
    GetThumbnail: usize,
    GetFrameCount: usize,
    pub GetFrame: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        UINT,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_interface!(
    IWICBitmapFrameDecode,
    IWICBitmapFrameDecode_Vtbl,
    0x3b16811b_6a43_4ec9_a813_3d930c13b940
);
impl core::ops::Deref for IWICBitmapFrameDecode {
    type Target = IWICBitmapSource;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(
    IWICBitmapFrameDecode,
    windows_core::IUnknown,
    IWICBitmapSource
);
#[repr(C)]
pub struct IWICBitmapFrameDecode_Vtbl {
    pub base__: IWICBitmapSource_Vtbl,
    GetMetadataQueryReader: usize,
    GetColorContexts: usize,
    GetThumbnail: usize,
}
windows_core::imp::define_interface!(
    IWICBitmapSource,
    IWICBitmapSource_Vtbl,
    0x00000120_a8f2_4877_ba0a_fd2b6645fb94
);
windows_core::imp::interface_hierarchy!(IWICBitmapSource, windows_core::IUnknown);
impl IWICBitmapSource {
    pub(crate) unsafe fn GetSize(
        &self,
        puiwidth: *mut UINT,
        puiheight: *mut UINT,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).GetSize)(
                windows_core::Interface::as_raw(self),
                puiwidth as _,
                puiheight as _,
            )
        }
    }
    pub(crate) unsafe fn CopyPixels(
        &self,
        prc: Option<*const WICRect>,
        cbstride: UINT,
        cbbuffersize: UINT,
        pbbuffer: *mut BYTE,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).CopyPixels)(
                windows_core::Interface::as_raw(self),
                prc.unwrap_or(core::mem::zeroed()) as _,
                cbstride,
                cbbuffersize,
                pbbuffer as _,
            )
        }
    }
}
#[repr(C)]
pub struct IWICBitmapSource_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    pub GetSize: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut UINT,
        *mut UINT,
    ) -> windows_core::HRESULT,
    GetPixelFormat: usize,
    GetResolution: usize,
    CopyPalette: usize,
    pub CopyPixels: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *const WICRect,
        UINT,
        UINT,
        *mut BYTE,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_interface!(
    IWICFormatConverter,
    IWICFormatConverter_Vtbl,
    0x00000301_a8f2_4877_ba0a_fd2b6645fb94
);
impl core::ops::Deref for IWICFormatConverter {
    type Target = IWICBitmapSource;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(
    IWICFormatConverter,
    windows_core::IUnknown,
    IWICBitmapSource
);
impl IWICFormatConverter {
    pub(crate) unsafe fn Initialize<P0, P3>(
        &self,
        pisource: P0,
        dstformat: *const windows_core::GUID,
        dither: WICBitmapDitherType,
        pipalette: P3,
        alphathresholdpercent: f64,
        palettetranslate: WICBitmapPaletteType,
    ) -> windows_core::HRESULT
    where
        P0: windows_core::Param<IWICBitmapSource>,
        P3: windows_core::Param<IWICPalette>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).Initialize)(
                windows_core::Interface::as_raw(self),
                pisource.param().abi(),
                dstformat,
                dither,
                pipalette.param().abi(),
                alphathresholdpercent,
                palettetranslate,
            )
        }
    }
}
#[repr(C)]
pub struct IWICFormatConverter_Vtbl {
    pub base__: IWICBitmapSource_Vtbl,
    pub Initialize: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *const windows_core::GUID,
        WICBitmapDitherType,
        *mut core::ffi::c_void,
        f64,
        WICBitmapPaletteType,
    ) -> windows_core::HRESULT,
    CanConvert: usize,
}
windows_core::imp::define_interface!(
    IWICImagingFactory,
    IWICImagingFactory_Vtbl,
    0xec5ec8a9_c395_4314_9c77_54d7a935ff70
);
windows_core::imp::interface_hierarchy!(IWICImagingFactory, windows_core::IUnknown);
impl IWICImagingFactory {
    pub(crate) unsafe fn CreateDecoderFromFilename<P0>(
        &self,
        wzfilename: P0,
        pguidvendor: Option<*const windows_core::GUID>,
        dwdesiredaccess: DWORD,
        metadataoptions: WICDecodeOptions,
    ) -> windows_core::Result<IWICBitmapDecoder>
    where
        P0: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).CreateDecoderFromFilename)(
                windows_core::Interface::as_raw(self),
                wzfilename.param().abi(),
                pguidvendor.unwrap_or(core::mem::zeroed()) as _,
                dwdesiredaccess,
                metadataoptions,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub(crate) unsafe fn CreateFormatConverter(&self) -> windows_core::Result<IWICFormatConverter> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).CreateFormatConverter)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
#[repr(C)]
pub struct IWICImagingFactory_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    pub CreateDecoderFromFilename: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        windows_core::PCWSTR,
        *const windows_core::GUID,
        DWORD,
        WICDecodeOptions,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    CreateDecoderFromStream: usize,
    CreateDecoderFromFileHandle: usize,
    CreateComponentInfo: usize,
    CreateDecoder: usize,
    CreateEncoder: usize,
    CreatePalette: usize,
    pub CreateFormatConverter: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    CreateBitmapScaler: usize,
    CreateBitmapClipper: usize,
    CreateBitmapFlipRotator: usize,
    CreateStream: usize,
    CreateColorContext: usize,
    CreateColorTransformer: usize,
    CreateBitmap: usize,
    CreateBitmapFromSource: usize,
    CreateBitmapFromSourceRect: usize,
    CreateBitmapFromMemory: usize,
    CreateBitmapFromHBITMAP: usize,
    CreateBitmapFromHICON: usize,
    CreateComponentEnumerator: usize,
    CreateFastMetadataEncoderFromDecoder: usize,
    CreateFastMetadataEncoderFromFrameDecode: usize,
    CreateQueryWriter: usize,
    CreateQueryWriterFromReader: usize,
}
windows_core::imp::define_interface!(
    IWICImagingFactory2,
    IWICImagingFactory2_Vtbl,
    0x7b816b45_1996_4476_b132_de9e247c8af0
);
impl core::ops::Deref for IWICImagingFactory2 {
    type Target = IWICImagingFactory;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(
    IWICImagingFactory2,
    windows_core::IUnknown,
    IWICImagingFactory
);
#[repr(C)]
pub struct IWICImagingFactory2_Vtbl {
    pub base__: IWICImagingFactory_Vtbl,
    CreateImageEncoder: usize,
}
windows_core::imp::define_interface!(
    IWICPalette,
    IWICPalette_Vtbl,
    0x00000040_a8f2_4877_ba0a_fd2b6645fb94
);
windows_core::imp::interface_hierarchy!(IWICPalette, windows_core::IUnknown);
#[repr(C)]
pub struct IWICPalette_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    InitializePredefined: usize,
    InitializeCustom: usize,
    InitializeFromBitmap: usize,
    InitializeFromPalette: usize,
    GetType: usize,
    GetColorCount: usize,
    GetColors: usize,
    IsBlackWhite: usize,
    IsGrayscale: usize,
    HasAlpha: usize,
}
pub const KF_FLAG_DONT_VERIFY: KNOWN_FOLDER_FLAG = 16384;
pub type KNOWNFOLDERID = windows_core::GUID;
pub type KNOWN_FOLDER_FLAG = i32;
pub type LONG = i32;
pub type LPARAM = isize;
pub type LPCOLESTR = *const u16;
pub type LPCVOID = *const core::ffi::c_void;
pub type LPMSG = *mut MSG;
pub type LPOFNHOOKPROC = Option<
    unsafe extern "system" fn(
        param0: HWND,
        param1: UINT,
        param2: WPARAM,
        param3: LPARAM,
    ) -> UINT_PTR,
>;
pub type LPOPENFILENAMEW = *mut OPENFILENAMEW;
pub type LPPOINT = *mut POINT;
pub type LPTPMPARAMS = *mut TPMPARAMS;
pub type LPVOID = *mut core::ffi::c_void;
pub const MF_BYPOSITION: i32 = 1024;
pub const MF_CHECKED: i32 = 8;
pub const MF_ENABLED: i32 = 0;
pub const MF_GRAYED: i32 = 1;
pub const MF_POPUP: i32 = 16;
pub const MF_SEPARATOR: i32 = 2048;
pub const MF_STRING: i32 = 0;
pub const MF_UNCHECKED: i32 = 0;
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
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Notification(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    Notification,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl windows_core::RuntimeType for Notification {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, INotification>();
}
unsafe impl windows_core::Interface for Notification {
    type Vtable = <INotification as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID = <INotification as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl core::ops::Deref for Notification {
    type Target = INotification;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
impl windows_core::RuntimeName for Notification {
    const NAME: &'static str = "Windows.UI.Notifications.Notification";
}
unsafe impl Send for Notification {}
unsafe impl Sync for Notification {}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NotificationBinding(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    NotificationBinding,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl windows_core::RuntimeType for NotificationBinding {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, INotificationBinding>();
}
unsafe impl windows_core::Interface for NotificationBinding {
    type Vtable = <INotificationBinding as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID = <INotificationBinding as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl core::ops::Deref for NotificationBinding {
    type Target = INotificationBinding;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
impl windows_core::RuntimeName for NotificationBinding {
    const NAME: &'static str = "Windows.UI.Notifications.NotificationBinding";
}
unsafe impl Send for NotificationBinding {}
unsafe impl Sync for NotificationBinding {}
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct NotificationKinds(pub u32);
impl NotificationKinds {
    pub const Toast: Self = Self(1);
}
impl windows_core::imp::TypeKind for NotificationKinds {
    type TypeKind = windows_core::imp::CopyType;
}
impl windows_core::RuntimeType for NotificationKinds {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"enum(Windows.UI.Notifications.NotificationKinds;u4)",
    );
    const NAME: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::from_slice(b"Windows.UI.Notifications.NotificationKinds");
}
impl NotificationKinds {
    pub const fn contains(&self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}
impl core::ops::BitOr for NotificationKinds {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}
impl core::ops::BitAnd for NotificationKinds {
    type Output = Self;
    fn bitand(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
}
impl core::ops::BitOrAssign for NotificationKinds {
    fn bitor_assign(&mut self, other: Self) {
        self.0.bitor_assign(other.0);
    }
}
impl core::ops::BitAndAssign for NotificationKinds {
    fn bitand_assign(&mut self, other: Self) {
        self.0.bitand_assign(other.0);
    }
}
impl core::ops::Not for NotificationKinds {
    type Output = Self;
    fn not(self) -> Self {
        Self(self.0.not())
    }
}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NotificationVisual(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    NotificationVisual,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl windows_core::RuntimeType for NotificationVisual {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, INotificationVisual>();
}
unsafe impl windows_core::Interface for NotificationVisual {
    type Vtable = <INotificationVisual as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID = <INotificationVisual as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl core::ops::Deref for NotificationVisual {
    type Target = INotificationVisual;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
impl windows_core::RuntimeName for NotificationVisual {
    const NAME: &'static str = "Windows.UI.Notifications.NotificationVisual";
}
unsafe impl Send for NotificationVisual {}
unsafe impl Sync for NotificationVisual {}
pub const OFN_EXPLORER: i32 = 524288;
pub const OFN_FILEMUSTEXIST: i32 = 4096;
pub const OFN_HIDEREADONLY: i32 = 4;
pub const OFN_NOCHANGEDIR: i32 = 8;
pub const OFN_PATHMUSTEXIST: i32 = 2048;
#[repr(C, packed(1))]
#[cfg(target_arch = "x86")]
#[derive(Clone, Copy)]
pub struct OPENFILENAMEW {
    pub lStructSize: DWORD,
    pub hwndOwner: HWND,
    pub hInstance: HINSTANCE,
    pub lpstrFilter: windows_core::PCWSTR,
    pub lpstrCustomFilter: windows_core::PWSTR,
    pub nMaxCustFilter: DWORD,
    pub nFilterIndex: DWORD,
    pub lpstrFile: windows_core::PWSTR,
    pub nMaxFile: DWORD,
    pub lpstrFileTitle: windows_core::PWSTR,
    pub nMaxFileTitle: DWORD,
    pub lpstrInitialDir: windows_core::PCWSTR,
    pub lpstrTitle: windows_core::PCWSTR,
    pub Flags: DWORD,
    pub nFileOffset: WORD,
    pub nFileExtension: WORD,
    pub lpstrDefExt: windows_core::PCWSTR,
    pub lCustData: LPARAM,
    pub lpfnHook: LPOFNHOOKPROC,
    pub lpTemplateName: windows_core::PCWSTR,
    pub pvReserved: *mut core::ffi::c_void,
    pub dwReserved: DWORD,
    pub FlagsEx: DWORD,
}
#[cfg(target_arch = "x86")]
impl Default for OPENFILENAMEW {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "arm64ec",
    target_arch = "x86_64"
))]
#[derive(Clone, Copy, Debug)]
pub struct OPENFILENAMEW {
    pub lStructSize: DWORD,
    pub hwndOwner: HWND,
    pub hInstance: HINSTANCE,
    pub lpstrFilter: windows_core::PCWSTR,
    pub lpstrCustomFilter: windows_core::PWSTR,
    pub nMaxCustFilter: DWORD,
    pub nFilterIndex: DWORD,
    pub lpstrFile: windows_core::PWSTR,
    pub nMaxFile: DWORD,
    pub lpstrFileTitle: windows_core::PWSTR,
    pub nMaxFileTitle: DWORD,
    pub lpstrInitialDir: windows_core::PCWSTR,
    pub lpstrTitle: windows_core::PCWSTR,
    pub Flags: DWORD,
    pub nFileOffset: WORD,
    pub nFileExtension: WORD,
    pub lpstrDefExt: windows_core::PCWSTR,
    pub lCustData: LPARAM,
    pub lpfnHook: LPOFNHOOKPROC,
    pub lpTemplateName: windows_core::PCWSTR,
    pub pvReserved: *mut core::ffi::c_void,
    pub dwReserved: DWORD,
    pub FlagsEx: DWORD,
}
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "arm64ec",
    target_arch = "x86_64"
))]
impl Default for OPENFILENAMEW {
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
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RECT {
    pub left: LONG,
    pub top: LONG,
    pub right: LONG,
    pub bottom: LONG,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RGBQUAD {
    pub rgbBlue: BYTE,
    pub rgbGreen: BYTE,
    pub rgbRed: BYTE,
    pub rgbReserved: BYTE,
}
pub type SIGDN = i32;
pub const SIGDN_FILESYSPATH: SIGDN = -2147123200;
pub type SIZE_T = usize;
pub const SM_CXICON: i32 = 11;
pub const SM_CXSMICON: i32 = 49;
pub const SM_CYICON: i32 = 12;
pub const SM_CYSMICON: i32 = 50;
pub const STGM_READ: i32 = 0;
pub const ShellLink: windows_core::GUID =
    windows_core::GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TPMPARAMS {
    pub cbSize: UINT,
    pub rcExclude: RECT,
}
pub const TPM_LEFTALIGN: i32 = 0;
pub const TPM_RETURNCMD: i32 = 256;
pub const TPM_RIGHTBUTTON: i32 = 2;
pub const TPM_TOPALIGN: i32 = 0;
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TypedEventHandler<TSender, TResult>(
    windows_core::IUnknown,
    core::marker::PhantomData<TSender>,
    core::marker::PhantomData<TResult>,
)
where
    TSender: windows_core::RuntimeType + 'static,
    TResult: windows_core::RuntimeType + 'static;
unsafe impl<
    TSender: windows_core::RuntimeType + 'static,
    TResult: windows_core::RuntimeType + 'static,
> windows_core::Interface for TypedEventHandler<TSender, TResult>
{
    type Vtable = TypedEventHandler_Vtbl<TSender, TResult>;
    const IID: windows_core::GUID =
        windows_core::GUID::from_signature(<Self as windows_core::RuntimeType>::SIGNATURE);
}
impl<TSender: windows_core::RuntimeType + 'static, TResult: windows_core::RuntimeType + 'static>
    windows_core::RuntimeType for TypedEventHandler<TSender, TResult>
{
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::new()
        .push_slice(b"pinterface({9de1c534-6ae1-11e0-84e1-18a905bcc53f}")
        .push_slice(b";")
        .push_other(TSender::SIGNATURE)
        .push_slice(b";")
        .push_other(TResult::SIGNATURE)
        .push_slice(b")");
}
#[repr(C)]
pub struct TypedEventHandler_Vtbl<TSender, TResult>
where
    TSender: windows_core::RuntimeType + 'static,
    TResult: windows_core::RuntimeType + 'static,
{
    base__: windows_core::IUnknown_Vtbl,
    Invoke: unsafe extern "system" fn(
        this: *mut core::ffi::c_void,
        sender: windows_core::imp::AbiType<TSender>,
        args: windows_core::imp::AbiType<TResult>,
    ) -> windows_core::HRESULT,
    TSender: core::marker::PhantomData<TSender>,
    TResult: core::marker::PhantomData<TResult>,
}
struct TypedEventHandlerBox<
    TSender,
    TResult,
    F: Fn(windows_core::Ref<TSender>, windows_core::Ref<TResult>) + Send + Sync + 'static,
>(core::marker::PhantomData<(TSender, TResult, fn() -> F)>)
where
    TSender: windows_core::RuntimeType + 'static,
    TResult: windows_core::RuntimeType + 'static;
impl<
    TSender: windows_core::RuntimeType + 'static,
    TResult: windows_core::RuntimeType + 'static,
    F: Fn(windows_core::Ref<TSender>, windows_core::Ref<TResult>) + Send + Sync + 'static,
> TypedEventHandlerBox<TSender, TResult, F>
{
    const VTABLE : TypedEventHandler_Vtbl < TSender , TResult , > = TypedEventHandler_Vtbl::< TSender , TResult , > { base__ : windows_core::IUnknown_Vtbl { QueryInterface : windows_core::imp::DelegateBox::< TypedEventHandler < TSender , TResult > , F >::QueryInterface , AddRef : windows_core::imp::DelegateBox::< TypedEventHandler < TSender , TResult > , F >::AddRef , Release : windows_core::imp::DelegateBox::< TypedEventHandler < TSender , TResult > , F >::Release , } , Invoke : Self::Invoke , TSender : core::marker::PhantomData::< TSender > , TResult : core::marker::PhantomData::< TResult > } ;
    unsafe extern "system" fn Invoke(
        this: *mut core::ffi::c_void,
        sender: windows_core::imp::AbiType<TSender>,
        args: windows_core::imp::AbiType<TResult>,
    ) -> windows_core::HRESULT {
        unsafe {
            let this = &*(this as *mut *mut core::ffi::c_void
                as *mut windows_core::imp::DelegateBox<TypedEventHandler<TSender, TResult>, F>);
            (this.invoke)(
                core::mem::transmute_copy(&sender),
                core::mem::transmute_copy(&args),
            );
            windows_core::HRESULT(0)
        }
    }
}
pub type UINT = u32;
pub type UINT_PTR = usize;
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UserNotification(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    UserNotification,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl windows_core::RuntimeType for UserNotification {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, IUserNotification>();
}
unsafe impl windows_core::Interface for UserNotification {
    type Vtable = <IUserNotification as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID = <IUserNotification as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl core::ops::Deref for UserNotification {
    type Target = IUserNotification;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
impl windows_core::RuntimeName for UserNotification {
    const NAME: &'static str = "Windows.UI.Notifications.UserNotification";
}
unsafe impl Send for UserNotification {}
unsafe impl Sync for UserNotification {}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UserNotificationChangedEventArgs(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    UserNotificationChangedEventArgs,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl windows_core::RuntimeType for UserNotificationChangedEventArgs {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, IUserNotificationChangedEventArgs>();
}
unsafe impl windows_core::Interface for UserNotificationChangedEventArgs {
    type Vtable = <IUserNotificationChangedEventArgs as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID =
        <IUserNotificationChangedEventArgs as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl core::ops::Deref for UserNotificationChangedEventArgs {
    type Target = IUserNotificationChangedEventArgs;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
impl windows_core::RuntimeName for UserNotificationChangedEventArgs {
    const NAME: &'static str = "Windows.UI.Notifications.UserNotificationChangedEventArgs";
}
unsafe impl Send for UserNotificationChangedEventArgs {}
unsafe impl Sync for UserNotificationChangedEventArgs {}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UserNotificationListener(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    UserNotificationListener,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl UserNotificationListener {
    pub(crate) fn Current() -> windows_core::Result<Self> {
        Self::IUserNotificationListenerStatics(|this| unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(this).Current)(
                windows_core::Interface::as_raw(this),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        })
    }
    fn IUserNotificationListenerStatics<
        R,
        F: FnOnce(&IUserNotificationListenerStatics) -> windows_core::Result<R>,
    >(
        callback: F,
    ) -> windows_core::Result<R> {
        static SHARED: windows_core::imp::FactoryCache<
            UserNotificationListener,
            IUserNotificationListenerStatics,
        > = windows_core::imp::FactoryCache::new();
        SHARED.call(callback)
    }
}
impl windows_core::RuntimeType for UserNotificationListener {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, IUserNotificationListener>();
}
unsafe impl windows_core::Interface for UserNotificationListener {
    type Vtable = <IUserNotificationListener as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID = <IUserNotificationListener as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl core::ops::Deref for UserNotificationListener {
    type Target = IUserNotificationListener;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
impl windows_core::RuntimeName for UserNotificationListener {
    const NAME: &'static str = "Windows.UI.Notifications.Management.UserNotificationListener";
}
unsafe impl Send for UserNotificationListener {}
unsafe impl Sync for UserNotificationListener {}
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct UserNotificationListenerAccessStatus(pub i32);
impl UserNotificationListenerAccessStatus {
    pub const Unspecified: Self = Self(0);
    pub const Allowed: Self = Self(1);
    pub const Denied: Self = Self(2);
}
impl windows_core::imp::TypeKind for UserNotificationListenerAccessStatus {
    type TypeKind = windows_core::imp::CopyType;
}
impl windows_core::RuntimeType for UserNotificationListenerAccessStatus {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"enum(Windows.UI.Notifications.Management.UserNotificationListenerAccessStatus;i4)",
    );
    const NAME: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"Windows.UI.Notifications.Management.UserNotificationListenerAccessStatus",
    );
}
pub type WCHAR = u16;
pub type WICBitmapDitherType = i32;
pub const WICBitmapDitherTypeNone: WICBitmapDitherType = 0;
pub type WICBitmapPaletteType = i32;
pub const WICBitmapPaletteTypeCustom: WICBitmapPaletteType = 0;
pub const WICDecodeMetadataCacheOnDemand: WICDecodeOptions = 0;
pub type WICDecodeOptions = i32;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WICRect {
    pub X: INT,
    pub Y: INT,
    pub Width: INT,
    pub Height: INT,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WIN32_FIND_DATAW {
    pub dwFileAttributes: DWORD,
    pub ftCreationTime: FILETIME,
    pub ftLastAccessTime: FILETIME,
    pub ftLastWriteTime: FILETIME,
    pub nFileSizeHigh: DWORD,
    pub nFileSizeLow: DWORD,
    pub dwReserved0: DWORD,
    pub dwReserved1: DWORD,
    pub cFileName: [WCHAR; 260],
    pub cAlternateFileName: [WCHAR; 14],
}
impl Default for WIN32_FIND_DATAW {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub const WM_LBUTTONDBLCLK: i32 = 515;
pub const WM_LBUTTONDOWN: i32 = 513;
pub const WM_NULL: i32 = 0;
pub const WM_QUIT: i32 = 18;
pub const WM_SETICON: i32 = 128;
pub type WORD = u16;
pub type WPARAM = usize;
pub const WS_EX_APPWINDOW: i32 = 262144;
pub const WS_EX_NOACTIVATE: i32 = 134217728;
pub const WS_EX_TOOLWINDOW: i32 = 128;
pub const WS_EX_TOPMOST: i32 = 8;
pub const WS_MAXIMIZEBOX: i32 = 65536;
pub const WS_MINIMIZEBOX: i32 = 131072;
pub const WS_POPUP: u32 = 2147483648;
pub const WS_SYSMENU: i32 = 524288;
pub const WS_THICKFRAME: i32 = 262144;
pub type _FILEOPENDIALOGOPTIONS = i32;
