//! 合成の色空間の宣言の読み。
//!
//! ゴーストの `ghost/master/descript.txt` の `areka.compose` を読む。fs には触らない（本文は呼び手が読んで渡す）。
//! 鍵が無いときは記録を出さずに `U8`。知らない値の `warn!` は記録を出す読みのときだけ。

use std::path::Path;

use areka_emo_compose::ComposeMode;

use crate::load_records::LoadRecords;

/// ゴーストの descript.txt の合成の色空間の鍵。
pub const COMPOSE_MODE_KEY: &str = "areka.compose";

/// ゴーストの descript.txt の本文（読めなかったら `None`）から合成の色空間を読む。知らない値は `warn!` を残して `U8`。
pub fn read_compose_mode(ghost_master_dir: &Path, descript: Option<&str>) -> ComposeMode {
    read_compose_mode_with(ghost_master_dir, descript, LoadRecords::Emit)
}

/// [`read_compose_mode`] と同じ値を返し、知らない値の `warn!` を出さない。
pub fn read_compose_mode_quiet(ghost_master_dir: &Path, descript: Option<&str>) -> ComposeMode {
    read_compose_mode_with(ghost_master_dir, descript, LoadRecords::Quiet)
}

pub(crate) fn read_compose_mode_with(
    ghost_master_dir: &Path,
    descript: Option<&str>,
    records: LoadRecords,
) -> ComposeMode {
    let Some(value) =
        descript.and_then(|text| areka_parsers::kv::parse_kv(text).remove(COMPOSE_MODE_KEY))
    else {
        return ComposeMode::U8;
    };
    match value.trim().to_ascii_lowercase().as_str() {
        "u8" => ComposeMode::U8,
        "f16" => ComposeMode::F16,
        _ => {
            if records.emits() {
                tracing::warn!(
                    key = COMPOSE_MODE_KEY,
                    value = value.as_str(),
                    dir = %ghost_master_dir.display(),
                    "compose_mode: 合成の色空間の値が読めないので u8 として扱う"
                );
            }
            ComposeMode::U8
        }
    }
}

/// emo の合成の色空間を、描画面の木の根に付ける wintf の値にする。
pub fn root_compose_mode(mode: ComposeMode) -> wintf::ecs::color::ComposeMode {
    match mode {
        ComposeMode::U8 => wintf::ecs::color::ComposeMode::U8,
        ComposeMode::F16 => wintf::ecs::color::ComposeMode::F16,
    }
}

#[cfg(test)]
#[path = "compose_mode_tests.rs"]
mod tests;
