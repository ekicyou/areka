//! 端末へ出す文を ASCII だけにする。

/// ASCII でない字と、改行・タブ以外の制御文字を `\u{…}` に直す。
pub fn to_ascii(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii_graphic() || matches!(c, ' ' | '\n' | '\t') {
            out.push(c);
        } else {
            out.extend(c.escape_unicode());
        }
    }
    out
}

/// OS の失敗を、種類の名前と番号だけの文にする。
pub fn os_error(error: &std::io::Error) -> String {
    // OS の失敗の文は日本語になりうるので使わない。
    match error.raw_os_error() {
        Some(code) => format!("{:?} (os error {code})", error.kind()),
        None => format!("{:?}", error.kind()),
    }
}

#[cfg(test)]
#[path = "ascii_tests.rs"]
mod tests;
