//! スレッドの COM の出入りの番人。

use std::ptr::null_mut;
use std::sync::Arc;
use std::thread::{self, ThreadId};

use windows_core::Result;

use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize, RPC_E_CHANGED_MODE};

/// スレッドを COM に入れたことの印。最後の持ち主が手放すと、COM から出る。
pub(crate) struct ComGuard(ThreadId);

impl ComGuard {
    /// 別の形（STA）で入っているスレッドは、そのまま使えて、こちらが出てもいけないので `None`。
    pub(crate) fn enter() -> Result<Option<Arc<Self>>> {
        // SAFETY: 第 1 引数は null と決まっている。成功した分は `drop` が 1 回だけ戻す。
        match unsafe { CoInitializeEx(null_mut(), COINIT_MULTITHREADED as u32) } {
            RPC_E_CHANGED_MODE => Ok(None),
            result => result
                .ok()
                .map(|()| Some(Arc::new(Self(thread::current().id())))),
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 != thread::current().id() {
            tracing::error!("[com] COM was entered on another thread and stays initialized");
            return;
        }
        // SAFETY: `enter` がこのスレッドで成功した 1 回分を戻す。このスレッドの COM の物を、持ち主が先に手放している。
        unsafe { CoUninitialize() };
    }
}
