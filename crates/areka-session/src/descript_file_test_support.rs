//! テストが定義のファイル `descript.txt` を書く支え。

use std::path::Path;

/// `dir` に `descript.txt`（`charset,UTF-8` の頭＋`body`＋末尾の改行・CRLF）を置く。
pub fn write_descript(dir: &Path, body: &str) {
    std::fs::create_dir_all(dir).expect("検体のフォルダを作る");
    std::fs::write(
        dir.join("descript.txt"),
        format!("charset,UTF-8\r\n{body}\r\n"),
    )
    .expect("descript.txt を書く");
}
