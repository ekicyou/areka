//! XAudio2 の voice とエンジンのコールバックの表。
//!
//! どの関数も XAudio2 の音声のスレッドで動くので、時計を読んで合図を 1 つ送るほかは何もしない。
//! 送り口が panic しても XAudio2 へは巻き戻らない（`extern "system"` の境でプロセスが止まる）。

#[cfg(test)]
#[path = "callback_tests.rs"]
mod tests;

use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use windows_core::{HRESULT, Interface};

use crate::bindings::{IXAudio2EngineCallback, IXAudio2VoiceCallback};
use crate::bindings_uncalled::{IXAudio2EngineCallback_Vtbl, IXAudio2VoiceCallback_Vtbl};
use crate::output::{OutputEvent, OutputEventSender, VoiceId};

/// voice 1 つの合図を送る、XAudio2 へ番地を渡す構造体。
///
/// 音声のスレッドが読んでいる間に持ち主が動くので、動かすと独占を主張する `Box` でなく `Arc` で持つ。
#[repr(C)]
pub(super) struct VoiceCallback {
    table: &'static IXAudio2VoiceCallback_Vtbl,
    voice: VoiceId,
    clock: fn() -> i64,
    events: OutputEventSender,
}

impl VoiceCallback {
    pub(super) fn new(voice: VoiceId, clock: fn() -> i64, events: OutputEventSender) -> Arc<Self> {
        Arc::new(Self {
            table: &VOICE_TABLE,
            voice,
            clock,
            events,
        })
    }

    /// XAudio2 へ渡すポインター。参照の数を持たないので、使う間は `self` を生かしておく。
    pub(super) fn interface(self: &Arc<Self>) -> IXAudio2VoiceCallback {
        // SAFETY: null でなく、`#[repr(C)]` の先頭の欄が `IXAudio2VoiceCallback` の表を指す。
        // この型は COM でなく、写しても手放しても `AddRef`・`Release` を呼ばない。
        unsafe { IXAudio2VoiceCallback::from_raw(Arc::as_ptr(self).cast_mut().cast()) }
    }
}

/// エンジン全体の合図を送る、XAudio2 へ番地を渡す構造体。`Arc` で持つ理由は [`VoiceCallback`] と同じ。
#[repr(C)]
pub(super) struct EngineCallback {
    table: &'static IXAudio2EngineCallback_Vtbl,
    clock: fn() -> i64,
    events: OutputEventSender,
    /// 区切りの合図を頼まれている。
    pub(super) ticks: AtomicBool,
}

impl EngineCallback {
    pub(super) fn new(clock: fn() -> i64, events: OutputEventSender) -> Arc<Self> {
        Arc::new(Self {
            table: &ENGINE_TABLE,
            clock,
            events,
            ticks: AtomicBool::new(false),
        })
    }

    /// XAudio2 へ渡すポインター。参照の数を持たないので、使う間は `self` を生かしておく。
    pub(super) fn interface(self: &Arc<Self>) -> IXAudio2EngineCallback {
        // SAFETY: null でなく、`#[repr(C)]` の先頭の欄が `IXAudio2EngineCallback` の表を指す。
        // この型は COM でなく、写しても手放しても `AddRef`・`Release` を呼ばない。
        unsafe { IXAudio2EngineCallback::from_raw(Arc::as_ptr(self).cast_mut().cast()) }
    }
}

static VOICE_TABLE: IXAudio2VoiceCallback_Vtbl = IXAudio2VoiceCallback_Vtbl {
    OnVoiceProcessingPassStart: ignore_bytes,
    OnVoiceProcessingPassEnd: ignore,
    OnStreamEnd: ignore,
    OnBufferStart: ignore_context,
    OnBufferEnd: on_buffer_end,
    OnLoopEnd: ignore_context,
    OnVoiceError: on_voice_error,
};

static ENGINE_TABLE: IXAudio2EngineCallback_Vtbl = IXAudio2EngineCallback_Vtbl {
    OnProcessingPassStart: on_processing_pass_start,
    OnProcessingPassEnd: ignore,
    OnCriticalError: on_critical_error,
};

extern "system" fn ignore(_this: *mut c_void) {}

extern "system" fn ignore_bytes(_this: *mut c_void, _bytes: u32) {}

extern "system" fn ignore_context(_this: *mut c_void, _context: *mut c_void) {}

/// `context` は、ブロックの通し番号を番地の形で入れた値。
unsafe extern "system" fn on_buffer_end(this: *mut c_void, context: *mut c_void) {
    // SAFETY: `this` は `VoiceCallback::interface` の値。持ち主は voice を壊し終えるまで構造体を生かし、
    // 誰も書き換えない。
    let this = unsafe { &*this.cast::<VoiceCallback>() };
    (this.events)(OutputEvent::BlockEnded {
        voice: this.voice,
        seq: context.addr() as u64,
        time: (this.clock)(),
    });
}

unsafe extern "system" fn on_voice_error(this: *mut c_void, _context: *mut c_void, error: HRESULT) {
    // SAFETY: `on_buffer_end` と同じ。
    let this = unsafe { &*this.cast::<VoiceCallback>() };
    (this.events)(OutputEvent::VoiceError {
        voice: this.voice,
        code: error.0,
    });
}

unsafe extern "system" fn on_processing_pass_start(this: *mut c_void) {
    // SAFETY: `this` は `EngineCallback::interface` の値。持ち主は XAudio2 を手放すまで構造体を生かし、
    // 書き換わる欄は `AtomicBool` だけ。
    let this = unsafe { &*this.cast::<EngineCallback>() };
    if this.ticks.load(Ordering::Relaxed) {
        (this.events)(OutputEvent::Tick {
            time: (this.clock)(),
        });
    }
}

unsafe extern "system" fn on_critical_error(this: *mut c_void, error: HRESULT) {
    // SAFETY: `on_processing_pass_start` と同じ。
    let this = unsafe { &*this.cast::<EngineCallback>() };
    (this.events)(OutputEvent::Lost { code: error.0 });
}
