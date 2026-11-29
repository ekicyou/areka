//! 混ぜる尺度の宣言の読み。
//!
//! シェルの descript.txt の `areka.blendspace` を読む。fs には触らない（本文は呼び手が読んで渡す）。
//! 鍵が無いときは記録を出さずに `Srgb`。知らない値の `warn!` は `records` が出すときだけ。

use std::path::Path;

use areka_emo_compose::BlendSpace;

use crate::load_records::LoadRecords;

pub(crate) const BLEND_SPACE_KEY: &str = "areka.blendspace";

/// descript.txt の本文（読めなかったら `None`）から混ぜる尺度を読む。知らない値は `warn!` を残して `Srgb`。
pub(crate) fn read_blend_space(
    shell_dir: &Path,
    descript: Option<&str>,
    records: LoadRecords,
) -> BlendSpace {
    let Some(value) =
        descript.and_then(|text| areka_parsers::kv::parse_kv(text).remove(BLEND_SPACE_KEY))
    else {
        return BlendSpace::Srgb;
    };
    match value.trim().to_ascii_lowercase().as_str() {
        "srgb" => BlendSpace::Srgb,
        "linear" => BlendSpace::Linear,
        _ => {
            if records.emits() {
                tracing::warn!(
                    key = BLEND_SPACE_KEY,
                    value = value.as_str(),
                    dir = %shell_dir.display(),
                    "blend_space: 混ぜる尺度の値が読めないので srgb として扱う"
                );
            }
            BlendSpace::Srgb
        }
    }
}

#[cfg(test)]
#[path = "blend_space_tests.rs"]
mod tests;
