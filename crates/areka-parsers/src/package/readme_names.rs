//! 説明書のファイル名の候補。

/// 説明書の既定のファイル名（この順に探す）。
pub const README_NAMES: [&str; 2] = ["readme.txt", "readme.md"];

/// 説明書のファイル名の候補。キーが在ればキーだけ、無ければ `README_NAMES` の順。
pub fn readme_candidates(key: Option<&str>) -> Vec<&str> {
    match key {
        Some(k) => vec![k],
        None => README_NAMES.to_vec(),
    }
}
