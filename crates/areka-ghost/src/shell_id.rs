//! シェルの識別子と、シェルの層の記憶の置き場。
//!
//! 識別子は書庫の作者が決める文字列なので、パスへは `memory_folder` を通してだけつなぐ。

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::fmt::Write;
use std::path::{Path, PathBuf};

use areka_parsers::kv::parse_kv_lowercased;

use crate::catalog;
use crate::catalog_roots::{BasewareRoots, fold_key};
use crate::catalog_shells::{ShellTier, shared_shells, shell_tier};
use crate::sylphya_wiring::profile_areka_root;

/// 識別子の決まった段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellIdSource {
    /// `descript.txt` の `id`。
    Descript,
    /// `install.txt` の `directory`。
    Install,
    /// フォルダ名。
    Folder,
}

/// シェルの識別子と、それが決まった段。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellId {
    pub value: String,
    pub source: ShellIdSource,
}

/// 同じ識別子を持つ最上位のシェル 2 つのフォルダ。`a` が根の並びで先、`id` は `a` の綴り。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellIdClash {
    pub id: String,
    pub a: PathBuf,
    pub b: PathBuf,
}

/// シェルの識別子。`descript.txt` の `id` → `install.txt` の `directory` → フォルダ名の順で、
/// 最初の空でない値。読めないファイルは `warn!` を残して次の段へ進む。
pub fn shell_id(shell_dir: &Path) -> ShellId {
    let descript_id = catalog::read_shell(shell_dir)
        .ok()
        .and_then(|(entry, _)| entry.identity.id);
    resolve(descript_id, shell_dir)
}

fn resolve(descript_id: Option<String>, shell_dir: &Path) -> ShellId {
    let install_directory =
        || parse_kv_lowercased(&catalog::install_text(shell_dir)?).remove("directory");
    let (value, source) = if let Some(id) = descript_id {
        (id, ShellIdSource::Descript)
    } else if let Some(directory) = install_directory() {
        (directory, ShellIdSource::Install)
    } else {
        (catalog::folder_name(shell_dir), ShellIdSource::Folder)
    };
    ShellId { value, source }
}

/// シェルの層の記憶の置き場。最上位のシェルはゴーストの側に識別子ごと、ほかはシェルのフォルダの中。
pub fn shell_memory_root(roots: &BasewareRoots, ghost_dir: &Path, shell_dir: &Path) -> PathBuf {
    match shell_tier(roots, ghost_dir, shell_dir) {
        ShellTier::Shared => profile_areka_root(&ghost_dir.join("ghost").join("master"))
            .join("shell")
            .join(memory_folder(&shell_id(shell_dir).value)),
        ShellTier::Alias | ShellTier::Ghost => profile_areka_root(shell_dir),
    }
}

/// 見えている最上位のシェルのうち、同じ識別子（`fold_key` で比べる）を持つ組。
/// 3 つ以上あれば、先頭のシェルと残りのそれぞれを組にする。
pub fn shell_id_clashes(roots: &BasewareRoots) -> Vec<ShellIdClash> {
    let mut first: HashMap<String, (String, PathBuf)> = HashMap::new();
    let mut clashes = Vec::new();
    for (shell, _) in shared_shells(roots, &mut Vec::new()) {
        let dir = shell.entry.dir;
        let id = resolve(shell.entry.identity.id, &dir).value;
        match first.entry(fold_key(&id)) {
            Entry::Occupied(seen) => {
                let (id, a) = seen.get().clone();
                clashes.push(ShellIdClash { id, a, b: dir });
            }
            Entry::Vacant(slot) => {
                slot.insert((id, dir));
            }
        }
    }
    clashes
}

/// 記憶のフォルダ名の上限と、超えたときに残す頭の長さ（UTF-16 の単位）。
const FOLDER_MAX: usize = 64;
const FOLDER_HEAD: usize = 40;

/// 識別子から作る、1 段のフォルダ名。公開した後に変えると、利用者の記憶が前の名前のフォルダに取り残される。
///
/// 替えた後の名前に `~` は現れないので、縮めた名前は短い識別子の名前とぶつからない。
fn memory_folder(id: &str) -> String {
    let id = fold_key(id);
    let mut name = String::from("id-");
    for c in id.chars() {
        let kept = if c.is_ascii() {
            c.is_ascii_alphanumeric() || matches!(c, '-' | '_')
        } else {
            !c.is_control()
        };
        if kept {
            name.push(c);
        } else {
            for byte in c.encode_utf8(&mut [0; 4]).bytes() {
                write!(name, "%{byte:02X}").expect("String への書き込みは失敗しない");
            }
        }
    }
    if name.encode_utf16().count() <= FOLDER_MAX {
        return name;
    }
    let mut units = 0;
    let head: String = name
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= FOLDER_HEAD
        })
        .collect();
    format!("{head}~{:016X}", fnv1a_64(id.as_bytes()))
}

/// FNV-1a 64 bit。標準のハッシュは版をまたいで同じ値を約束しないので使わない。
fn fnv1a_64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[cfg(test)]
#[path = "shell_id_tests.rs"]
mod tests;
