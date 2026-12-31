//! 誤りの型と、shim の結果の値からの変換。

use std::ffi::c_char;
use std::ptr::null_mut;

use nicxlive_sys::{
    NICX_EXCEPTION, NICX_FAILURE, NICX_INVALID_ARGUMENT, NICX_OK, NicxResult,
    nicx_last_error_message,
};

use crate::log::TARGET;

/// 安全な API の結果の型。
///
/// The result type of this crate.
pub type Result<T> = core::result::Result<T, Error>;

/// テクスチャのホストが返す誤りの型。
///
/// Any error type of the host fits; it comes back as [`Error::Host`].
pub type HostError = Box<dyn std::error::Error + Send + Sync + 'static>;

/// 安全な API の誤り。
///
/// The texts of nicxlive are not always UTF-8; unreadable bytes are replaced with U+FFFD.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// 引数の誤り。
    ///
    /// An argument was refused; nothing changed.
    #[error("invalid argument: {what}")]
    InvalidArgument {
        /// 断った理由か、断った操作の名前。
        ///
        /// Why the argument was refused, or the operation that refused it.
        what: &'static str,
    },
    /// nicxlive の失敗。
    ///
    /// nicxlive reported a failure, for example for a file that is not a readable puppet.
    #[error("{op} failed: {message}")]
    Native {
        /// 操作の名前。
        ///
        /// The name of the operation.
        op: &'static str,
        /// nicxlive の文。
        ///
        /// The text of the failure.
        message: String,
    },
    /// C++ の例外。
    ///
    /// nicxlive threw a C++ exception. After some operations the [`Renderer`](crate::Renderer) is unusable.
    #[error("{op} threw a C++ exception: {message}")]
    Exception {
        /// 操作の名前。
        ///
        /// The name of the operation.
        op: &'static str,
        /// nicxlive の文。
        ///
        /// The text of the failure.
        message: String,
    },
    /// ホストの失敗。
    ///
    /// The [`TextureHost`](crate::TextureHost) returned this error. The renderer is unusable.
    #[error("the texture host failed")]
    Host(#[source] HostError),
    /// 呼ぶ順の誤り。
    ///
    /// The operation does not fit the current step of the frame, or the renderer has a puppet already.
    #[error("{op} cannot be called now: {state}")]
    CallOrder {
        /// 操作の名前。
        ///
        /// The name of the operation.
        op: &'static str,
        /// 断った理由。
        ///
        /// Why the operation does not fit now.
        state: &'static str,
    },
    /// パラメータの表に無い名前。
    ///
    /// The puppet has no parameter with this name.
    #[error("unknown parameter: {name}")]
    UnknownParameter {
        /// 渡された名前。
        ///
        /// The name that was given.
        name: String,
    },
    /// ホストの呼び返しの中か命令の窓の中からの呼び直し。
    ///
    /// The operation was called from inside a host callback or a command window; nicxlive was not called.
    #[error("{op} was called from inside a host callback or a command window")]
    Reentrant {
        /// 操作の名前。
        ///
        /// The name of the operation.
        op: &'static str,
    },
    /// 別のスレッドが nicxlive の実行時を持っている。
    ///
    /// Another thread owns the nicxlive runtime: it has a renderer, or it ended without dropping one.
    #[error("another thread owns the nicxlive runtime")]
    OtherThread,
    /// ホストの失敗・panic・C++ の例外の後で、後始末のほかを断った。
    ///
    /// An earlier failure left the renderer unusable. See [`Renderer`](crate::Renderer).
    #[error("the renderer is unusable after an earlier failure")]
    Poisoned,
    /// ファイルを読めない。
    ///
    /// The puppet file cannot be read.
    #[error("cannot read the file")]
    Io(#[from] std::io::Error),
}

/// shim の結果の値を誤りへ写し、失敗と例外の文を `tracing` へ流す。
///
/// Call it right after the shim call, on the same thread: the next failure replaces the text.
pub(crate) fn check(op: &'static str, result: NicxResult) -> Result<()> {
    let checked = to_result(op, result, last_error_text);
    match &checked {
        Err(Error::Native { message, .. }) => tracing::warn!(target: TARGET, op, "{message}"),
        Err(Error::Exception { message, .. }) => tracing::error!(target: TARGET, op, "{message}"),
        _ => {}
    }
    checked
}

/// 後始末の中の shim の失敗を `tracing` へ流す。後始末は続ける。
///
/// Call it like [`check`].
pub(crate) fn check_clean_up(op: &'static str, result: NicxResult) {
    if let Err(error) = to_result(op, result, last_error_text) {
        tracing::error!(target: TARGET, op, "{error}");
    }
}

fn to_result(
    op: &'static str,
    result: NicxResult,
    last_error: impl FnOnce() -> String,
) -> Result<()> {
    match result {
        NICX_OK => Ok(()),
        NICX_INVALID_ARGUMENT => Err(Error::InvalidArgument { what: op }),
        NICX_FAILURE => Err(Error::Native {
            op,
            message: last_error(),
        }),
        NICX_EXCEPTION => Err(Error::Exception {
            op,
            message: last_error(),
        }),
        _ => Err(Error::Native {
            op,
            message: format!("unknown result value {result}"),
        }),
    }
}

fn last_error_text() -> String {
    read_text(|buffer, capacity, length| {
        // SAFETY: `read_text` gives NULL with capacity 0 or a buffer of `capacity` bytes, and `length` is valid.
        match unsafe { nicx_last_error_message(buffer, capacity, length) } {
            NICX_OK => Ok(()),
            result => Err(result),
        }
    })
    .unwrap_or_default()
}

/// shim の文を、長さを聞いてから受け取る。UTF-8 でないバイトは置き換え文字にする。
///
/// `copy` gets a buffer, its capacity and the place for the full length: first NULL with 0, then a buffer of
/// that length.
pub(crate) fn read_text<E>(
    mut copy: impl FnMut(*mut c_char, usize, &mut usize) -> core::result::Result<(), E>,
) -> core::result::Result<String, E> {
    let mut length = 0;
    copy(null_mut(), 0, &mut length)?;
    let mut bytes = vec![0_u8; length];
    copy(bytes.as_mut_ptr().cast(), bytes.len(), &mut length)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
#[path = "error_tests.rs"]
mod tests;
