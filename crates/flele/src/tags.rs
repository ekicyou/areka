//! 曲のタグを読む公開の口。

#[cfg(test)]
#[path = "tags_tests.rs"]
mod tests;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use crate::reader::{self, OpenError, panic_reason};
use crate::types::{FailureKind, Tags};

/// 曲のタグを、音を鳴らさずに読む。呼んだスレッドで読み終える。
pub fn read_tags(path: impl AsRef<Path>) -> Result<Tags, OpenError> {
    read_with(path.as_ref(), reader::read_tags)
}

/// panic を、1 行の記録と 1 つの誤りにする。
fn read_with(
    path: &Path,
    read: impl FnOnce(&Path) -> Result<Tags, OpenError>,
) -> Result<Tags, OpenError> {
    catch_unwind(AssertUnwindSafe(|| read(path))).unwrap_or_else(|payload| {
        let reason = panic_reason(&*payload);
        tracing::error!(path = %path.display(), error = reason, "[reader] the tag reader panicked");
        Err(OpenError {
            kind: FailureKind::Read,
            message: format!("the tag reader panicked: {reason}"),
        })
    })
}
