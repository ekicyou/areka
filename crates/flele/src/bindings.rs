windows_core::link!("ole32.dll" "system" fn CoInitializeEx(pvreserved : LPVOID, dwcoinit : DWORD) -> windows_core::HRESULT);
windows_core::link!("ole32.dll" "system" fn CoUninitialize());
windows_core::link!("kernel32.dll" "system" fn FreeLibrary(hlibmodule : HMODULE) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn GetProcAddress(hmodule : HMODULE, lpprocname : windows_core::PCSTR) -> FARPROC);
windows_core::link!("kernel32.dll" "system" fn LoadLibraryExW(lplibfilename : windows_core::PCWSTR, hfile : HANDLE, dwflags : DWORD) -> HMODULE);
pub type AUDIO_STREAM_CATEGORY = i32;
pub const AudioCategory_GameEffects: AUDIO_STREAM_CATEGORY = 6;
pub type BYTE = u8;
pub type COINIT = i32;
pub const COINIT_MULTITHREADED: COINIT = 0;
pub type DWORD = u32;
pub const E_INVALIDARG: windows_core::HRESULT = windows_core::HRESULT(0x80070057_u32 as _);
pub const E_POINTER: windows_core::HRESULT = windows_core::HRESULT(0x80004003_u32 as _);
#[cfg(target_arch = "x86")]
pub type FARPROC = Option<unsafe extern "system" fn() -> i32>;
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "arm64ec",
    target_arch = "x86_64"
))]
pub type FARPROC = Option<unsafe extern "system" fn() -> INT_PTR>;
pub type HANDLE = *mut core::ffi::c_void;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HINSTANCE__ {
    pub unused: i32,
}
pub type HMODULE = *mut HINSTANCE__;
#[cfg_attr(target_arch = "x86", allow(dead_code))]
pub type INT_PTR = isize;
windows_core::imp::define_interface!(
    IXAudio2,
    IXAudio2_Vtbl,
    0x2b02e3cf_2e0b_4ec3_be45_1b2a3fe7210d
);
windows_core::imp::interface_hierarchy!(IXAudio2, windows_core::IUnknown);
impl IXAudio2 {
    pub(crate) unsafe fn RegisterForCallbacks<P0>(&self, pcallback: P0) -> windows_core::HRESULT
    where
        P0: windows_core::Param<IXAudio2EngineCallback>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).RegisterForCallbacks)(
                windows_core::Interface::as_raw(self),
                pcallback.param().abi(),
            )
        }
    }
    pub(crate) unsafe fn CreateSourceVoice<P4>(
        &self,
        ppsourcevoice: *mut Option<IXAudio2SourceVoice>,
        psourceformat: *const WAVEFORMATEX,
        flags: UINT32,
        maxfrequencyratio: f32,
        pcallback: P4,
        psendlist: Option<*const XAUDIO2_VOICE_SENDS>,
        peffectchain: Option<*const XAUDIO2_EFFECT_CHAIN>,
    ) -> windows_core::HRESULT
    where
        P4: windows_core::Param<IXAudio2VoiceCallback>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).CreateSourceVoice)(
                windows_core::Interface::as_raw(self),
                ppsourcevoice as _,
                psourceformat,
                flags,
                maxfrequencyratio,
                pcallback.param().abi(),
                psendlist.unwrap_or(core::mem::zeroed()) as _,
                peffectchain.unwrap_or(core::mem::zeroed()) as _,
            )
        }
    }
    pub(crate) unsafe fn CreateSubmixVoice(
        &self,
        ppsubmixvoice: *mut Option<IXAudio2SubmixVoice>,
        inputchannels: UINT32,
        inputsamplerate: UINT32,
        flags: UINT32,
        processingstage: UINT32,
        psendlist: Option<*const XAUDIO2_VOICE_SENDS>,
        peffectchain: Option<*const XAUDIO2_EFFECT_CHAIN>,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).CreateSubmixVoice)(
                windows_core::Interface::as_raw(self),
                ppsubmixvoice as _,
                inputchannels,
                inputsamplerate,
                flags,
                processingstage,
                psendlist.unwrap_or(core::mem::zeroed()) as _,
                peffectchain.unwrap_or(core::mem::zeroed()) as _,
            )
        }
    }
    pub(crate) unsafe fn CreateMasteringVoice<P4>(
        &self,
        ppmasteringvoice: *mut Option<IXAudio2MasteringVoice>,
        inputchannels: UINT32,
        inputsamplerate: UINT32,
        flags: UINT32,
        szdeviceid: P4,
        peffectchain: Option<*const XAUDIO2_EFFECT_CHAIN>,
        streamcategory: AUDIO_STREAM_CATEGORY,
    ) -> windows_core::HRESULT
    where
        P4: windows_core::Param<windows_core::PCWSTR>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).CreateMasteringVoice)(
                windows_core::Interface::as_raw(self),
                ppmasteringvoice as _,
                inputchannels,
                inputsamplerate,
                flags,
                szdeviceid.param().abi(),
                peffectchain.unwrap_or(core::mem::zeroed()) as _,
                streamcategory,
            )
        }
    }
    pub(crate) unsafe fn StartEngine(&self) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).StartEngine)(windows_core::Interface::as_raw(
                self,
            ))
        }
    }
    pub(crate) unsafe fn StopEngine(&self) {
        unsafe {
            (windows_core::Interface::vtable(self).StopEngine)(windows_core::Interface::as_raw(
                self,
            ));
        }
    }
    pub(crate) unsafe fn CommitChanges(&self, operationset: UINT32) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).CommitChanges)(
                windows_core::Interface::as_raw(self),
                operationset,
            )
        }
    }
}
#[repr(C)]
pub struct IXAudio2_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    pub RegisterForCallbacks: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    UnregisterForCallbacks: usize,
    pub CreateSourceVoice: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
        *const WAVEFORMATEX,
        UINT32,
        f32,
        *mut core::ffi::c_void,
        *const XAUDIO2_VOICE_SENDS,
        *const XAUDIO2_EFFECT_CHAIN,
    ) -> windows_core::HRESULT,
    pub CreateSubmixVoice: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
        UINT32,
        UINT32,
        UINT32,
        UINT32,
        *const XAUDIO2_VOICE_SENDS,
        *const XAUDIO2_EFFECT_CHAIN,
    ) -> windows_core::HRESULT,
    pub CreateMasteringVoice: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
        UINT32,
        UINT32,
        UINT32,
        windows_core::PCWSTR,
        *const XAUDIO2_EFFECT_CHAIN,
        AUDIO_STREAM_CATEGORY,
    ) -> windows_core::HRESULT,
    pub StartEngine: unsafe extern "system" fn(*mut core::ffi::c_void) -> windows_core::HRESULT,
    pub StopEngine: unsafe extern "system" fn(*mut core::ffi::c_void),
    pub CommitChanges:
        unsafe extern "system" fn(*mut core::ffi::c_void, UINT32) -> windows_core::HRESULT,
    GetPerformanceData: usize,
    SetDebugConfiguration: usize,
}
windows_core::imp::define_interface!(IXAudio2EngineCallback, IXAudio2EngineCallback_Vtbl);
impl IXAudio2EngineCallback {
    pub(crate) unsafe fn OnProcessingPassStart(&self) {
        unsafe {
            (windows_core::Interface::vtable(self).OnProcessingPassStart)(
                windows_core::Interface::as_raw(self),
            );
        }
    }
    pub(crate) unsafe fn OnProcessingPassEnd(&self) {
        unsafe {
            (windows_core::Interface::vtable(self).OnProcessingPassEnd)(
                windows_core::Interface::as_raw(self),
            );
        }
    }
    pub(crate) unsafe fn OnCriticalError(&self, error: windows_core::HRESULT) {
        unsafe {
            (windows_core::Interface::vtable(self).OnCriticalError)(
                windows_core::Interface::as_raw(self),
                error,
            );
        }
    }
}
#[repr(C)]
pub struct IXAudio2EngineCallback_Vtbl {
    pub OnProcessingPassStart: unsafe extern "system" fn(*mut core::ffi::c_void),
    pub OnProcessingPassEnd: unsafe extern "system" fn(*mut core::ffi::c_void),
    pub OnCriticalError: unsafe extern "system" fn(*mut core::ffi::c_void, windows_core::HRESULT),
}
windows_core::imp::define_interface!(
    IXAudio2Extension,
    IXAudio2Extension_Vtbl,
    0x84ac29bb_d619_44d2_b197_e4acf7df3ed6
);
windows_core::imp::interface_hierarchy!(IXAudio2Extension, windows_core::IUnknown);
impl IXAudio2Extension {
    pub(crate) unsafe fn GetProcessingQuantum(
        &self,
        quantumnumerator: *mut UINT32,
        quantumdenominator: *mut UINT32,
    ) {
        unsafe {
            (windows_core::Interface::vtable(self).GetProcessingQuantum)(
                windows_core::Interface::as_raw(self),
                quantumnumerator as _,
                quantumdenominator as _,
            );
        }
    }
}
#[repr(C)]
pub struct IXAudio2Extension_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    pub GetProcessingQuantum:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut UINT32, *mut UINT32),
    GetProcessor: usize,
}
windows_core::imp::define_interface!(IXAudio2MasteringVoice, IXAudio2MasteringVoice_Vtbl);
impl core::ops::Deref for IXAudio2MasteringVoice {
    type Target = IXAudio2Voice;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(IXAudio2MasteringVoice, IXAudio2Voice);
impl IXAudio2MasteringVoice {
    pub(crate) unsafe fn GetChannelMask(&self, pchannelmask: *mut DWORD) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).GetChannelMask)(
                windows_core::Interface::as_raw(self),
                pchannelmask as _,
            )
        }
    }
}
#[repr(C)]
pub struct IXAudio2MasteringVoice_Vtbl {
    pub base__: IXAudio2Voice_Vtbl,
    pub GetChannelMask:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut DWORD) -> windows_core::HRESULT,
}
windows_core::imp::define_interface!(IXAudio2SourceVoice, IXAudio2SourceVoice_Vtbl);
impl core::ops::Deref for IXAudio2SourceVoice {
    type Target = IXAudio2Voice;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(IXAudio2SourceVoice, IXAudio2Voice);
impl IXAudio2SourceVoice {
    pub(crate) unsafe fn Start(
        &self,
        flags: UINT32,
        operationset: UINT32,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).Start)(
                windows_core::Interface::as_raw(self),
                flags,
                operationset,
            )
        }
    }
    pub(crate) unsafe fn Stop(&self, flags: UINT32, operationset: UINT32) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).Stop)(
                windows_core::Interface::as_raw(self),
                flags,
                operationset,
            )
        }
    }
    pub(crate) unsafe fn SubmitSourceBuffer(
        &self,
        pbuffer: *const XAUDIO2_BUFFER,
        pbufferwma: Option<*const XAUDIO2_BUFFER_WMA>,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).SubmitSourceBuffer)(
                windows_core::Interface::as_raw(self),
                pbuffer,
                pbufferwma.unwrap_or(core::mem::zeroed()) as _,
            )
        }
    }
    pub(crate) unsafe fn GetState(&self, pvoicestate: *mut XAUDIO2_VOICE_STATE, flags: UINT32) {
        unsafe {
            (windows_core::Interface::vtable(self).GetState)(
                windows_core::Interface::as_raw(self),
                pvoicestate as _,
                flags,
            );
        }
    }
    pub(crate) unsafe fn SetFrequencyRatio(
        &self,
        ratio: f32,
        operationset: UINT32,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).SetFrequencyRatio)(
                windows_core::Interface::as_raw(self),
                ratio,
                operationset,
            )
        }
    }
}
#[repr(C)]
pub struct IXAudio2SourceVoice_Vtbl {
    pub base__: IXAudio2Voice_Vtbl,
    pub Start:
        unsafe extern "system" fn(*mut core::ffi::c_void, UINT32, UINT32) -> windows_core::HRESULT,
    pub Stop:
        unsafe extern "system" fn(*mut core::ffi::c_void, UINT32, UINT32) -> windows_core::HRESULT,
    pub SubmitSourceBuffer: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *const XAUDIO2_BUFFER,
        *const XAUDIO2_BUFFER_WMA,
    ) -> windows_core::HRESULT,
    FlushSourceBuffers: usize,
    Discontinuity: usize,
    ExitLoop: usize,
    pub GetState:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut XAUDIO2_VOICE_STATE, UINT32),
    pub SetFrequencyRatio:
        unsafe extern "system" fn(*mut core::ffi::c_void, f32, UINT32) -> windows_core::HRESULT,
    GetFrequencyRatio: usize,
    SetSourceSampleRate: usize,
}
windows_core::imp::define_interface!(IXAudio2SubmixVoice, IXAudio2SubmixVoice_Vtbl);
impl core::ops::Deref for IXAudio2SubmixVoice {
    type Target = IXAudio2Voice;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(IXAudio2SubmixVoice, IXAudio2Voice);
#[repr(C)]
pub struct IXAudio2SubmixVoice_Vtbl {
    pub base__: IXAudio2Voice_Vtbl,
}
windows_core::imp::define_interface!(IXAudio2Voice, IXAudio2Voice_Vtbl);
impl IXAudio2Voice {
    pub(crate) unsafe fn GetVoiceDetails(&self, pvoicedetails: *mut XAUDIO2_VOICE_DETAILS) {
        unsafe {
            (windows_core::Interface::vtable(self).GetVoiceDetails)(
                windows_core::Interface::as_raw(self),
                pvoicedetails as _,
            );
        }
    }
    pub(crate) unsafe fn SetVolume(
        &self,
        volume: f32,
        operationset: UINT32,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).SetVolume)(
                windows_core::Interface::as_raw(self),
                volume,
                operationset,
            )
        }
    }
    pub(crate) unsafe fn SetOutputMatrix<P0>(
        &self,
        pdestinationvoice: P0,
        sourcechannels: UINT32,
        destinationchannels: UINT32,
        plevelmatrix: *const f32,
        operationset: UINT32,
    ) -> windows_core::HRESULT
    where
        P0: windows_core::Param<Self>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetOutputMatrix)(
                windows_core::Interface::as_raw(self),
                pdestinationvoice.param().abi(),
                sourcechannels,
                destinationchannels,
                plevelmatrix,
                operationset,
            )
        }
    }
    pub(crate) unsafe fn DestroyVoice(&self) {
        unsafe {
            (windows_core::Interface::vtable(self).DestroyVoice)(windows_core::Interface::as_raw(
                self,
            ));
        }
    }
}
#[repr(C)]
pub struct IXAudio2Voice_Vtbl {
    pub GetVoiceDetails:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut XAUDIO2_VOICE_DETAILS),
    SetOutputVoices: usize,
    SetEffectChain: usize,
    EnableEffect: usize,
    DisableEffect: usize,
    GetEffectState: usize,
    SetEffectParameters: usize,
    GetEffectParameters: usize,
    SetFilterParameters: usize,
    GetFilterParameters: usize,
    SetOutputFilterParameters: usize,
    GetOutputFilterParameters: usize,
    pub SetVolume:
        unsafe extern "system" fn(*mut core::ffi::c_void, f32, UINT32) -> windows_core::HRESULT,
    GetVolume: usize,
    SetChannelVolumes: usize,
    GetChannelVolumes: usize,
    pub SetOutputMatrix: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        UINT32,
        UINT32,
        *const f32,
        UINT32,
    ) -> windows_core::HRESULT,
    GetOutputMatrix: usize,
    pub DestroyVoice: unsafe extern "system" fn(*mut core::ffi::c_void),
}
windows_core::imp::define_interface!(IXAudio2VoiceCallback, IXAudio2VoiceCallback_Vtbl);
impl IXAudio2VoiceCallback {
    pub(crate) unsafe fn OnVoiceProcessingPassStart(&self, bytesrequired: UINT32) {
        unsafe {
            (windows_core::Interface::vtable(self).OnVoiceProcessingPassStart)(
                windows_core::Interface::as_raw(self),
                bytesrequired,
            );
        }
    }
    pub(crate) unsafe fn OnVoiceProcessingPassEnd(&self) {
        unsafe {
            (windows_core::Interface::vtable(self).OnVoiceProcessingPassEnd)(
                windows_core::Interface::as_raw(self),
            );
        }
    }
    pub(crate) unsafe fn OnStreamEnd(&self) {
        unsafe {
            (windows_core::Interface::vtable(self).OnStreamEnd)(windows_core::Interface::as_raw(
                self,
            ));
        }
    }
    pub(crate) unsafe fn OnBufferStart(&self, pbuffercontext: *mut core::ffi::c_void) {
        unsafe {
            (windows_core::Interface::vtable(self).OnBufferStart)(
                windows_core::Interface::as_raw(self),
                pbuffercontext as _,
            );
        }
    }
    pub(crate) unsafe fn OnBufferEnd(&self, pbuffercontext: *mut core::ffi::c_void) {
        unsafe {
            (windows_core::Interface::vtable(self).OnBufferEnd)(
                windows_core::Interface::as_raw(self),
                pbuffercontext as _,
            );
        }
    }
    pub(crate) unsafe fn OnLoopEnd(&self, pbuffercontext: *mut core::ffi::c_void) {
        unsafe {
            (windows_core::Interface::vtable(self).OnLoopEnd)(
                windows_core::Interface::as_raw(self),
                pbuffercontext as _,
            );
        }
    }
    pub(crate) unsafe fn OnVoiceError(
        &self,
        pbuffercontext: *mut core::ffi::c_void,
        error: windows_core::HRESULT,
    ) {
        unsafe {
            (windows_core::Interface::vtable(self).OnVoiceError)(
                windows_core::Interface::as_raw(self),
                pbuffercontext as _,
                error,
            );
        }
    }
}
#[repr(C)]
pub struct IXAudio2VoiceCallback_Vtbl {
    pub OnVoiceProcessingPassStart: unsafe extern "system" fn(*mut core::ffi::c_void, UINT32),
    pub OnVoiceProcessingPassEnd: unsafe extern "system" fn(*mut core::ffi::c_void),
    pub OnStreamEnd: unsafe extern "system" fn(*mut core::ffi::c_void),
    pub OnBufferStart: unsafe extern "system" fn(*mut core::ffi::c_void, *mut core::ffi::c_void),
    pub OnBufferEnd: unsafe extern "system" fn(*mut core::ffi::c_void, *mut core::ffi::c_void),
    pub OnLoopEnd: unsafe extern "system" fn(*mut core::ffi::c_void, *mut core::ffi::c_void),
    pub OnVoiceError: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        windows_core::HRESULT,
    ),
}
pub const LOAD_LIBRARY_SEARCH_SYSTEM32: i32 = 2048;
pub type LPVOID = *mut core::ffi::c_void;
pub type UINT32 = u32;
pub type UINT64 = u64;
#[repr(C, packed(1))]
#[derive(Clone, Copy, Default)]
pub struct WAVEFORMATEX {
    pub wFormatTag: WORD,
    pub nChannels: WORD,
    pub nSamplesPerSec: DWORD,
    pub nAvgBytesPerSec: DWORD,
    pub nBlockAlign: WORD,
    pub wBitsPerSample: WORD,
    pub cbSize: WORD,
}
pub const WAVE_FORMAT_IEEE_FLOAT: i32 = 3;
pub type WORD = u16;
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct XAUDIO2_BUFFER {
    pub Flags: UINT32,
    pub AudioBytes: UINT32,
    pub pAudioData: *const BYTE,
    pub PlayBegin: UINT32,
    pub PlayLength: UINT32,
    pub LoopBegin: UINT32,
    pub LoopLength: UINT32,
    pub LoopCount: UINT32,
    pub pContext: *mut core::ffi::c_void,
}
impl Default for XAUDIO2_BUFFER {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct XAUDIO2_BUFFER_WMA {
    pub pDecodedPacketCumulativeBytes: *const UINT32,
    pub PacketCount: UINT32,
}
impl Default for XAUDIO2_BUFFER_WMA {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub const XAUDIO2_COMMIT_NOW: i32 = 0;
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct XAUDIO2_EFFECT_CHAIN {
    pub EffectCount: UINT32,
    pub pEffectDescriptors: *mut XAUDIO2_EFFECT_DESCRIPTOR,
}
impl Default for XAUDIO2_EFFECT_CHAIN {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C, packed(1))]
#[derive(Default)]
pub struct XAUDIO2_EFFECT_DESCRIPTOR {
    pub pEffect: core::mem::ManuallyDrop<Option<windows_core::IUnknown>>,
    pub InitialState: windows_core::BOOL,
    pub OutputChannels: UINT32,
}
pub const XAUDIO2_END_OF_STREAM: i32 = 64;
#[repr(C, packed(1))]
#[derive(Clone, Copy, Default)]
pub struct XAUDIO2_FILTER_PARAMETERS {
    pub Type: XAUDIO2_FILTER_TYPE,
    pub Frequency: f32,
    pub OneOverQ: f32,
}
pub type XAUDIO2_FILTER_TYPE = i32;
#[repr(C, packed(1))]
#[derive(Default)]
pub struct XAUDIO2_SEND_DESCRIPTOR {
    pub Flags: UINT32,
    pub pOutputVoice: core::mem::ManuallyDrop<Option<IXAudio2Voice>>,
}
#[repr(C, packed(1))]
#[derive(Clone, Copy, Default)]
pub struct XAUDIO2_VOICE_DETAILS {
    pub CreationFlags: UINT32,
    pub ActiveFlags: UINT32,
    pub InputChannels: UINT32,
    pub InputSampleRate: UINT32,
}
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct XAUDIO2_VOICE_SENDS {
    pub SendCount: UINT32,
    pub pSends: *mut XAUDIO2_SEND_DESCRIPTOR,
}
impl Default for XAUDIO2_VOICE_SENDS {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct XAUDIO2_VOICE_STATE {
    pub pCurrentBufferContext: *mut core::ffi::c_void,
    pub BuffersQueued: UINT32,
    pub SamplesPlayed: UINT64,
}
impl Default for XAUDIO2_VOICE_STATE {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub const XAUDIO2_VOICE_USEFILTER: i32 = 8;
