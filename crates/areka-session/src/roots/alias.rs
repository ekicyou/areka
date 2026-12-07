//! エイリアスの表の書式の読みと、書く前の検査。
//!
//! 記憶の値と環境変数の値は値で受ける（純粋）。プロセスの環境変数と記憶を読むのは `mod.rs` の薄い口だけ。
//! 書式は種類ごとに 1 本の文字列で、行の区切りは `|`。ゴースト・バルーンの行は作業フォルダの絶対パス、
//! シェルの行は `<ゴーストのフォルダ名>><シェルの作業フォルダの絶対パス>`。名前は作業フォルダの末尾。

use std::collections::HashMap;
use std::ffi::OsString;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use areka_ghost::{AliasKind, Aliases, ShellAlias, fold_key};

use super::resolve::{MEMORY_SEPARATOR, has_invalid_chars};

/// エイリアスの種類と、その記憶の鍵・環境変数の名前の組。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AliasSpec {
    pub kind: AliasKind,
    pub key: &'static str,
    pub env: &'static str,
}

/// 3 種類の組（ゴースト・バルーン・シェルの順）。
pub const ALIAS_SPECS: [AliasSpec; 3] = [
    AliasSpec {
        kind: AliasKind::Ghost,
        key: "areka.alias.ghost",
        env: "AREKA_ALIAS_GHOST",
    },
    AliasSpec {
        kind: AliasKind::Balloon,
        key: "areka.alias.balloon",
        env: "AREKA_ALIAS_BALLOON",
    },
    AliasSpec {
        kind: AliasKind::Shell,
        key: "areka.alias.shell",
        env: "AREKA_ALIAS_SHELL",
    },
];

/// 使わなかった行（記録用）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AliasSkip {
    /// 読めない行（綴りのまま・理由 `empty`／`relative`／`invalid`／`no_name`）。
    Unreadable {
        kind: AliasKind,
        row: String,
        reason: &'static str,
    },
    /// 先の行に同じ名前がある（後の行の名前と綴り・残した先の行のフォルダ）。
    Duplicate {
        kind: AliasKind,
        name: String,
        row: String,
        kept: PathBuf,
    },
}

/// 種類ごとの表の出どころ。`from_env` が真なら記憶は見ていない。`rows` は表の行の数（飛ばした行を含む）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AliasOrigin {
    pub kind: AliasKind,
    pub from_env: bool,
    pub rows: usize,
}

/// 読んだ表。`aliases` の各種類と `skipped` は表の順。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedAliases {
    pub aliases: Aliases,
    pub origins: [AliasOrigin; 3],
    pub skipped: Vec<AliasSkip>,
}

/// 書く前の検査で断った行と理由。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowRefusal {
    pub row: String,
    pub reason: &'static str,
}

/// 使える行（シェルはゴーストのフォルダ名つき）。
type Accepted = (Option<String>, PathBuf);

/// 種類ごとに環境変数が在ればその値だけ、無ければ記憶の値を読む。I/O なし。
pub fn decode_aliases(env: [Option<OsString>; 3], memory: [Option<String>; 3]) -> DecodedAliases {
    let mut aliases = Aliases::default();
    let mut skipped = Vec::new();
    let mut env = env.into_iter();
    let mut memory = memory.into_iter();
    let origins = ALIAS_SPECS.map(|spec| {
        let (env, memory) = (env.next().flatten(), memory.next().flatten());
        let from_env = env.is_some();
        let rows = match env {
            Some(value) => env_rows(&value),
            None => memory_rows(memory.as_deref().unwrap_or("")),
        };
        let count = rows.len();
        for outcome in decode_rows(spec.kind, rows) {
            match outcome {
                Ok((Some(ghost), dir)) => aliases.shells.push(ShellAlias { ghost, dir }),
                Ok((None, dir)) if spec.kind == AliasKind::Ghost => aliases.ghosts.push(dir),
                Ok((None, dir)) => aliases.balloons.push(dir),
                Err(skip) => skipped.push(skip),
            }
        }
        AliasOrigin {
            kind: spec.kind,
            from_env,
            rows: count,
        }
    });
    DecodedAliases {
        aliases,
        origins,
        skipped,
    }
}

/// 書く前の検査: 読みで飛ぶ行と、今フォルダが無い行（`missing`）を表の順に返す。
pub fn check_for_write(kind: AliasKind, value: &str) -> Result<(), Vec<RowRefusal>> {
    let refusals: Vec<RowRefusal> = decode_rows(kind, memory_rows(value))
        .into_iter()
        .zip(value.split(MEMORY_SEPARATOR))
        .filter_map(|(outcome, row)| match outcome {
            Ok((_, dir)) if dir.is_dir() => None,
            Ok(_) => Some(RowRefusal {
                row: row.to_string(),
                reason: "missing",
            }),
            Err(AliasSkip::Unreadable { row, reason, .. }) => Some(RowRefusal { row, reason }),
            Err(AliasSkip::Duplicate { row, .. }) => Some(RowRefusal {
                row,
                reason: "duplicate",
            }),
        })
        .collect();
    if refusals.is_empty() {
        Ok(())
    } else {
        Err(refusals)
    }
}

/// 記憶の値を行へ。空文字は 0 行。
fn memory_rows(value: &str) -> Vec<Result<String, String>> {
    if value.is_empty() {
        return Vec::new();
    }
    value
        .split(MEMORY_SEPARATOR)
        .map(|r| Ok(r.to_string()))
        .collect()
}

/// 環境変数の値を UTF-16 の `|` で行へ分けてから、行ごとに UTF-8 へ直す（直せない行は `Err` に綴りの近似）。
fn env_rows(value: &OsString) -> Vec<Result<String, String>> {
    let wide: Vec<u16> = value.encode_wide().collect();
    if wide.is_empty() {
        return Vec::new();
    }
    wide.split(|c| *c == MEMORY_SEPARATOR as u16)
        .map(|part| String::from_utf16(part).map_err(|_| String::from_utf16_lossy(part)))
        .collect()
}

/// 行ごとの結果（表の順・行と同じ数）。同じ名前の後の行は重複。
fn decode_rows(
    kind: AliasKind,
    rows: Vec<Result<String, String>>,
) -> Vec<Result<Accepted, AliasSkip>> {
    let mut seen: HashMap<(String, String), PathBuf> = HashMap::new();
    rows.into_iter()
        .map(|row| {
            let unreadable = |row: String, reason| AliasSkip::Unreadable { kind, row, reason };
            let row = row.map_err(|row| unreadable(row, "invalid"))?;
            let (ghost, dir, name) =
                read_row(kind, &row).map_err(|reason| unreadable(row.clone(), reason))?;
            let key = (
                ghost.as_deref().map(fold_key).unwrap_or_default(),
                fold_key(&name),
            );
            if let Some(kept) = seen.get(&key) {
                return Err(AliasSkip::Duplicate {
                    kind,
                    name,
                    row,
                    kept: kept.clone(),
                });
            }
            seen.insert(key, dir.clone());
            Ok((ghost, dir))
        })
        .collect()
}

/// 1 行を（ゴーストのフォルダ名・作業フォルダ・名前）へ。読めなければ理由の語。
fn read_row(kind: AliasKind, row: &str) -> Result<(Option<String>, PathBuf, String), &'static str> {
    if row.is_empty() {
        return Err("empty");
    }
    let (ghost, dir) = if kind == AliasKind::Shell {
        let (ghost, dir) = row.split_once('>').ok_or("invalid")?;
        if ghost.is_empty() || ghost.contains(['\\', '/']) || has_invalid_chars(ghost) {
            return Err("invalid");
        }
        (Some(ghost.to_string()), dir)
    } else {
        (None, row)
    };
    if dir.is_empty() {
        return Err("empty");
    }
    if has_invalid_chars(dir) {
        return Err("invalid");
    }
    let path = Path::new(dir);
    if !path.is_absolute() {
        return Err("relative");
    }
    let name = path.file_name().and_then(|n| n.to_str()).ok_or("no_name")?;
    Ok((ghost, path.to_path_buf(), name.to_string()))
}

#[cfg(test)]
#[path = "alias_tests.rs"]
mod tests;
