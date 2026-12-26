//! XAPO の口と構造体を SDK の `xapo.h` のとおりに手で書いた宣言。

#![expect(non_snake_case, reason = "SDK の名前のまま")]
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "加工の部品を作るまで使い手が無い")
)]

use std::ffi::c_void;

use windows_core::{BOOL, GUID, HRESULT, IUnknown, interface};

use crate::bindings::WAVEFORMATEX;

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub(crate) struct XAPO_REGISTRATION_PROPERTIES {
    pub clsid: GUID,
    pub FriendlyName: [u16; 256],
    pub CopyrightInfo: [u16; 256],
    pub MajorVersion: u32,
    pub MinorVersion: u32,
    pub Flags: u32,
    pub MinInputBufferCount: u32,
    pub MaxInputBufferCount: u32,
    pub MinOutputBufferCount: u32,
    pub MaxOutputBufferCount: u32,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub(crate) struct XAPO_LOCKFORPROCESS_PARAMETERS {
    pub pFormat: *const WAVEFORMATEX,
    pub MaxFrameCount: u32,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub(crate) struct XAPO_PROCESS_BUFFER_PARAMETERS {
    pub pBuffer: *mut c_void,
    /// `XAPO_BUFFER_FLAGS`（0 は無音、1 は有効）。
    pub BufferFlags: u32,
    pub ValidFrameCount: u32,
}

// 並びは関数の表の順なので、入れ替えない。
#[interface("A410B984-9839-4819-A0BE-2856AE6B3ADB")]
pub(crate) unsafe trait IXAPO: IUnknown {
    pub unsafe fn GetRegistrationProperties(
        &self,
        properties: *mut *mut XAPO_REGISTRATION_PROPERTIES,
    ) -> HRESULT;
    pub unsafe fn IsInputFormatSupported(
        &self,
        output_format: *const WAVEFORMATEX,
        requested_input_format: *const WAVEFORMATEX,
        supported_input_format: *mut *mut WAVEFORMATEX,
    ) -> HRESULT;
    pub unsafe fn IsOutputFormatSupported(
        &self,
        input_format: *const WAVEFORMATEX,
        requested_output_format: *const WAVEFORMATEX,
        supported_output_format: *mut *mut WAVEFORMATEX,
    ) -> HRESULT;
    pub unsafe fn Initialize(&self, data: *const c_void, data_byte_size: u32) -> HRESULT;
    pub unsafe fn Reset(&self);
    pub unsafe fn LockForProcess(
        &self,
        input_count: u32,
        input_parameters: *const XAPO_LOCKFORPROCESS_PARAMETERS,
        output_count: u32,
        output_parameters: *const XAPO_LOCKFORPROCESS_PARAMETERS,
    ) -> HRESULT;
    pub unsafe fn UnlockForProcess(&self);
    pub unsafe fn Process(
        &self,
        input_count: u32,
        input_parameters: *const XAPO_PROCESS_BUFFER_PARAMETERS,
        output_count: u32,
        output_parameters: *mut XAPO_PROCESS_BUFFER_PARAMETERS,
        is_enabled: BOOL,
    );
    pub unsafe fn CalcInputFrames(&self, output_frame_count: u32) -> u32;
    pub unsafe fn CalcOutputFrames(&self, input_frame_count: u32) -> u32;
}

#[interface("26D95C66-80F2-499A-AD54-5AE7F01C6D98")]
pub(crate) unsafe trait IXAPOParameters: IUnknown {
    pub unsafe fn SetParameters(&self, parameters: *const c_void, parameter_byte_size: u32);
    pub unsafe fn GetParameters(&self, parameters: *mut c_void, parameter_byte_size: u32);
}

#[cfg(test)]
#[path = "xapo_tests.rs"]
mod tests;
