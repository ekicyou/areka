//! `Child` を持たないスレッドから helper プロセスを終わらせる取っ手。
//!
//! `Child::kill` は `&mut Child` を要し、`Child` は shiori のスレッドの中に閉じている。
//! 本型はプロセスの取っ手を複製して持ち、どのスレッドからでも `TerminateProcess` を呼べる。
//! `TerminateProcess` の呼び出しはこのファイルにまとめる。

use std::os::windows::io::{AsHandle, AsRawHandle, OwnedHandle};
use std::process::Child;
use std::sync::Arc;

use crate::bindings::{ERROR_ACCESS_DENIED, TerminateProcess};

/// helper のプロセスの取っ手の複製。`Clone + Send + Sync`。最後の複製の `Drop` で取っ手を閉じる。
#[derive(Debug, Clone)]
pub struct HelperTerminator(Arc<OwnedHandle>);

impl HelperTerminator {
    /// `child` のプロセスの取っ手（`PROCESS_ALL_ACCESS`）を複製して取っ手を作る。
    pub(crate) fn from_child(child: &Child) -> std::io::Result<Self> {
        Ok(Self(Arc::new(child.as_handle().try_clone_to_owned()?)))
    }

    /// helper を終了コード 1 で終わらせる。
    ///
    /// 既に終わった・終わりかけのプロセス（`TerminateProcess` が `ERROR_ACCESS_DENIED` を返す）は
    /// `Ok` に畳む（[`crate::HelperHandle::terminate`] と同じ冪等の約束）。
    /// 失敗は呼び手へ返し、本型は記録しない（記録は呼び手が `error!` で行う）。
    ///
    /// # Errors
    /// `TerminateProcess` の失敗（既に終わった場合を除く）を [`std::io::Error`] として返す。
    pub fn terminate(&self) -> std::io::Result<()> {
        // SAFETY: 取っ手は本型が所有する有効なプロセスの取っ手（`Arc<OwnedHandle>` が生きている間
        // 閉じられない）。`TerminateProcess` は取っ手を借りるだけ。
        if unsafe { TerminateProcess(self.0.as_raw_handle(), 1) }.as_bool() {
            return Ok(());
        }
        let e = std::io::Error::last_os_error();
        // 取っ手は `PROCESS_ALL_ACCESS` の複製なので、`ERROR_ACCESS_DENIED` は「既に終わった／
        // 終わりかけ」だけを意味する（終わりかけではまだシグナル状態でないので待ちは照会しない）。
        if e.raw_os_error() == Some(ERROR_ACCESS_DENIED) {
            Ok(())
        } else {
            Err(e)
        }
    }
}

#[cfg(test)]
#[path = "terminator_tests.rs"]
mod terminator_tests;
