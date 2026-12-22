//! 説明書のファイル名の候補。

/// 説明書の既定のファイル名（窓に出すときに探す順）。
pub const README_NAMES: [&str; 9] = [
    "readme.md",
    "read me.md",
    "readme.markdown",
    "readme.txt",
    "readme.1st",
    "read me.txt",
    "README",
    "お読みください.txt",
    "はじめにお読みください.txt",
];

/// 説明書のファイル名の候補。空でないキーの値、続けて `README_NAMES`。
pub fn readme_candidates(key: Option<&str>) -> Vec<&str> {
    key.filter(|k| !k.is_empty())
        .into_iter()
        .chain(README_NAMES)
        .collect()
}

/// 名前が `.md` か `.markdown` で終わるか（大文字と小文字は区別しない）。
pub fn is_markdown_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.ends_with(".md") || name.ends_with(".markdown")
}
