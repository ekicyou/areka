//! nicxlive のログを `tracing` へ流す中継。

use std::ffi::{c_char, c_void};
use std::mem;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::slice;

/// nicxlive から来る出来事の `tracing` の出所。
pub(crate) const TARGET: &str = "nicxlive::native";

/// `nicx_set_log_callback` に渡す、ログの受け手。
///
/// # Safety
///
/// `message` is NULL or points to `length` bytes that stay valid during the call.
pub(crate) unsafe extern "C" fn relay(
    _user_data: *mut c_void,
    message: *const c_char,
    length: usize,
) {
    // SAFETY: the caller of `relay` gives the same guarantee.
    unsafe {
        forward(
            message,
            length,
            |text| tracing::debug!(target: TARGET, "{text}"),
        )
    };
}

/// # Safety
///
/// Same as [`relay`].
unsafe fn forward(message: *const c_char, length: usize, emit: impl FnOnce(&str)) {
    if message.is_null() {
        return;
    }
    // A panic can only come from the `tracing` subscriber, so it is not reported through `tracing`.
    let result = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `message` is not NULL, so it points to `length` readable bytes.
        let bytes = unsafe { slice::from_raw_parts(message.cast::<u8>(), length) };
        emit(&String::from_utf8_lossy(bytes));
    }));
    if let Err(payload) = result {
        // Dropping the payload could panic again.
        mem::forget(payload);
    }
}

#[cfg(test)]
#[path = "log_tests.rs"]
mod tests;
