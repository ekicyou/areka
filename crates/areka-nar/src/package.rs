//! 開いた書庫を単体かパッケージかに見分け、パッケージを中身の列に分ける。

use crate::error::{NarError, RefuseReason};
use crate::manifest::{PackageManifest, is_package, list_head, locate_install_txt, parse_package};
use crate::names::{EntryName, fold, same_name};
use crate::{NarArchive, find_install_txt, log_failure, log_warnings, read_entries};
use std::collections::HashMap;
use std::path::Path;

/// 開いた書庫。単体か、中身を束ねたパッケージ。
pub enum OpenedNar {
    Single(NarArchive),
    Package(NarPackage),
}

/// 検証を終えたパッケージ 1 本。
pub struct NarPackage {
    pub manifest: PackageManifest,
    /// 入れる順に並んだ中身（1 つ以上）。
    pub contents: Vec<PackageContent>,
    /// 直下に `install.txt` を持たない最上位のフォルダ（名前順）。
    pub skipped_folders: Vec<String>,
    top_files: Vec<(String, Vec<u8>)>,
}

/// 中身 1 つ。`install.txt` を読めなかった中身は、断りの理由を持つ。
pub struct PackageContent {
    /// 最上位のフォルダ名。
    pub folder: String,
    pub archive: Result<NarArchive, NarError>,
}

impl OpenedNar {
    /// 書庫を読み、検証を全部済ませる。**1 バイトも書かない**。
    ///
    /// # Errors
    ///
    /// 単体の書庫は [`NarArchive::open`] と同じ。パッケージは、書庫そのものか最上位の
    /// `install.txt` が通らないときと、中身が 1 つも無いとき。中身 1 つだけの不備は
    /// `Err` にせず [`PackageContent::archive`] に載せる。
    pub fn open(path: &Path) -> Result<OpenedNar, NarError> {
        Self::read(path).map_err(|failure| log_failure(failure, None, &[]))
    }

    fn read(path: &Path) -> Result<OpenedNar, NarError> {
        let refused = |reason| NarError::Refused {
            archive: path.to_path_buf(),
            reason,
        };
        let (names, contents) = read_entries(path)?;
        let install_txt = find_install_txt(&names, &contents).map_err(refused)?;
        if !is_package(install_txt) {
            return NarArchive::from_entries(path, None, names, contents).map(OpenedNar::Single);
        }
        let manifest = parse_package(install_txt).map_err(refused)?;
        let (top_files, folders) = split_by_folder(names, contents);
        let (found, skipped): (Vec<_>, Vec<_>) = folders
            .into_iter()
            .partition(|folder| locate_install_txt(&folder.names).is_ok());
        let mut skipped_folders: Vec<String> =
            skipped.into_iter().map(|folder| folder.name).collect();
        skipped_folders.sort_by_cached_key(|name| fold(name));
        if found.is_empty() {
            return Err(refused(RefuseReason::EmptyPackage {
                folders: list_head(skipped_folders),
            }));
        }

        log_warnings(path, None, &manifest.warnings);
        let mut contents: Vec<PackageContent> = found
            .into_iter()
            .map(|folder| PackageContent {
                archive: NarArchive::from_entries(
                    path,
                    Some(folder.name.clone()),
                    folder.names,
                    folder.contents,
                )
                .map_err(|failure| log_failure(failure, Some(&folder.name), &[])),
                folder: folder.name,
            })
            .collect();
        order_contents(&mut contents);
        Ok(OpenedNar::Package(NarPackage {
            manifest,
            contents,
            skipped_folders,
            top_files,
        }))
    }
}

impl NarPackage {
    /// 最上位のファイル 1 つの中身（大小を区別しない）。フォルダと、無い名前は `None`。
    pub fn top_file(&self, name: &str) -> Option<&[u8]> {
        self.top_files
            .iter()
            .find(|(path, _)| same_name(path, name))
            .map(|(_, bytes)| bytes.as_slice())
    }
}

/// 最上位のフォルダ 1 つ分のエントリ。名前からはフォルダの 1 段を外してある。
struct Folder {
    name: String,
    names: Vec<EntryName>,
    contents: Vec<Vec<u8>>,
}

/// エントリを、最上位のファイルと、最上位のフォルダごと（目次に最初に出た順）に分ける。
fn split_by_folder(
    names: Vec<EntryName>,
    contents: Vec<Vec<u8>>,
) -> (Vec<(String, Vec<u8>)>, Vec<Folder>) {
    let mut top_files = Vec::new();
    let mut folders: Vec<Folder> = Vec::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    for (mut entry, bytes) in names.into_iter().zip(contents) {
        if entry.components.len() == 1 && !entry.is_dir {
            top_files.push((entry.path, bytes));
            continue;
        }
        let top = entry.components.remove(0);
        let place = *places.entry(fold(&top)).or_insert_with(|| {
            folders.push(Folder {
                name: top,
                names: Vec::new(),
                contents: Vec::new(),
            });
            folders.len() - 1
        });
        if entry.components.is_empty() {
            continue;
        }
        let folder = &mut folders[place];
        entry.path = entry.components.join("/");
        entry.index = folder.contents.len();
        folder.names.push(entry);
        folder.contents.push(bytes);
    }
    (top_files, folders)
}

/// 中身を入れる順に並べる: 大小を区別しないフォルダ名の順（文字の番号の順なので `10` は `2` より前）。
fn order_contents(contents: &mut [PackageContent]) {
    contents.sort_by_cached_key(|content| fold(&content.folder));
}

#[cfg(test)]
#[path = "package_tests.rs"]
mod tests;
