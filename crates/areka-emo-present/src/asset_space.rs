//! 絵の素材の色空間の宣言の読み。
//!
//! シェルとバルーンの descript.txt の `areka.colorspace` を読む。fs には触らない（本文は呼び手が読んで渡す）。
//! 鍵が無いときは記録を出さずに `Srgb`。知らない値の `warn!` は `records` が出すときだけ。

use std::path::Path;

use areka_emo_compose::AssetColorSpace;

use crate::load_records::LoadRecords;

pub(crate) const ASSET_SPACE_KEY: &str = "areka.colorspace";

/// descript.txt の本文（読めなかったら `None`）から素材の色空間を読む。知らない値は `warn!` を残して `Srgb`。
pub(crate) fn read_asset_space(
    dir: &Path,
    descript: Option<&str>,
    records: LoadRecords,
) -> AssetColorSpace {
    let Some(value) =
        descript.and_then(|text| areka_parsers::kv::parse_kv(text).remove(ASSET_SPACE_KEY))
    else {
        return AssetColorSpace::Srgb;
    };
    match value.trim().to_ascii_lowercase().as_str() {
        "srgb" => AssetColorSpace::Srgb,
        "linear" => AssetColorSpace::Linear,
        _ => {
            if records.emits() {
                tracing::warn!(
                    key = ASSET_SPACE_KEY,
                    value = value.as_str(),
                    dir = %dir.display(),
                    "asset_space: 素材の色空間の値が読めないので srgb として扱う"
                );
            }
            AssetColorSpace::Srgb
        }
    }
}

#[cfg(test)]
#[path = "asset_space_tests.rs"]
mod tests;
