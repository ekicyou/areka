//! クレートごとに `.rs` を列挙して読む。

use std::fs;
use std::io;
use std::path::Path;

use crate::ascii::os_error;
use crate::error::{SourceFault, SourceReason, SurveyError};
use crate::io::{read_utf8, relative_path};
use crate::workspace::Workspace;

/// 全クレートのソース。`files` はパスのバイトの順。
#[derive(Debug)]
pub struct Sources {
    pub files: Vec<SourceFile>,
}

/// ソース 1 つ。
#[derive(Debug)]
pub struct SourceFile {
    /// 置いてあるクレートの、`Workspace::packages` の中の番号。
    pub package: usize,
    /// ワークスペースの根からの `/` 区切りの相対パス。
    pub path: String,
    pub text: String,
}

impl Sources {
    /// 相対パスから `files` の中の番号を引く。
    pub fn index_of(&self, path: &str) -> Option<usize> {
        self.files
            .binary_search_by(|file| file.path.as_str().cmp(path))
            .ok()
    }
}

/// 全クレートの `.rs` を読む。読めない物は全部集めてから失敗にする。
pub fn read(workspace: &Workspace) -> Result<Sources, SurveyError> {
    let mut walk = Walk {
        root: &workspace.root,
        package: 0,
        files: Vec::new(),
        faults: Vec::new(),
    };
    for (index, package) in workspace.packages.iter().enumerate() {
        walk.package = index;
        walk.folder(&package.dir);
    }
    if walk.faults.is_empty() {
        walk.files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(Sources { files: walk.files })
    } else {
        walk.faults.sort_by(|a, b| a.path.cmp(&b.path));
        Err(SurveyError::Sources(walk.faults))
    }
}

struct Walk<'a> {
    root: &'a Path,
    package: usize,
    files: Vec<SourceFile>,
    faults: Vec<SourceFault>,
}

impl Walk<'_> {
    fn folder(&mut self, dir: &Path) {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(error) => return self.unreadable(dir, &error),
        };
        for entry in entries {
            match entry.and_then(|entry| Ok((entry.path(), entry.file_type()?))) {
                Ok((path, kind)) if kind.is_dir() => {
                    if !is_separate(dir, &path) {
                        self.folder(&path);
                    }
                }
                Ok((path, kind)) if kind.is_file() => {
                    if path.extension().is_some_and(|extension| extension == "rs") {
                        self.file(&path);
                    }
                }
                Ok(_) => {}
                Err(error) => self.unreadable(dir, &error),
            }
        }
    }

    fn file(&mut self, file: &Path) {
        let path = self.relative(file);
        match read_utf8(file) {
            Ok(text) => self.files.push(SourceFile {
                package: self.package,
                path,
                text,
            }),
            Err(reason) => self.faults.push(SourceFault {
                path,
                line: None,
                reason,
            }),
        }
    }

    fn unreadable(&mut self, dir: &Path, error: &io::Error) {
        self.faults.push(SourceFault {
            path: self.relative(dir),
            line: None,
            reason: SourceReason::Unreadable(os_error(error)),
        });
    }

    fn relative(&self, path: &Path) -> String {
        relative_path(self.root, path).expect("package folders are under the workspace root")
    }
}

/// 別のパッケージのフォルダか、組み立ての出力先か。
fn is_separate(parent: &Path, dir: &Path) -> bool {
    let has_manifest = |folder: &Path| folder.join("Cargo.toml").is_file();
    has_manifest(dir)
        || (dir.file_name().is_some_and(|name| name == "target") && has_manifest(parent))
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
