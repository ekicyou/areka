//! UTF-8 の読み込み・置き換え書き・相対パス。

use std::fs;
use std::path::Path;

use crate::ascii::os_error;
use crate::error::{SourceReason, SurveyError};

/// UTF-8 のファイルを読む。先頭の BOM は落とす。
pub fn read_utf8(path: &Path) -> Result<String, SourceReason> {
    let bytes = fs::read(path).map_err(|e| SourceReason::Unreadable(os_error(&e)))?;
    let mut text = String::from_utf8(bytes).map_err(|_| SourceReason::NotUtf8)?;
    if text.starts_with('\u{feff}') {
        text.remove(0);
    }
    Ok(text)
}

/// 隣の一時ファイルに書いてから置き換える。失敗しても前のファイルは変わらない。
pub fn write_replacing(path: &Path, contents: &[u8]) -> Result<(), SurveyError> {
    replace(path, contents).map_err(|e| SurveyError::Write {
        path: path.display().to_string(),
        reason: os_error(&e),
    })
}

fn replace(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut temp = path.as_os_str().to_owned();
    temp.push(format!(".{}.tmp", std::process::id()));
    let temp = Path::new(&temp);
    let result = fs::write(temp, contents).and_then(|()| fs::rename(temp, path));
    if result.is_err() {
        // 返すのは元の失敗。後始末の失敗は重ねて伝えない。
        let _ = fs::remove_file(temp);
    }
    result
}

/// `root` の下のパスを `/` 区切りの相対パスにする。外なら `None`。
pub fn relative_path(root: &Path, path: &Path) -> Option<String> {
    let rest = path.strip_prefix(root).ok()?;
    let parts: Vec<_> = rest
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect();
    Some(parts.join("/"))
}

#[cfg(test)]
#[path = "io_tests.rs"]
mod tests;
