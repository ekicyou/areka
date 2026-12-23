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
pub type UINT32 = u32;
