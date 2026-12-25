//! テストの見本のワークスペースを、一時の置き場へ書き出す部品。

// `tests/` の実行ファイルのテストも取り込み、そこでは一部しか使わない。
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use temp_path_kit::TempPath;

const ROOT_MANIFEST: &str = "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"3\"\n";

/// ファイルの一覧と中身。キーは根からの `/` 区切りの相対パス。
pub type Snapshot = BTreeMap<String, Vec<u8>>;

/// 見本のワークスペース。破棄でフォルダごと消える。
pub struct Fixture {
    dir: TempPath,
}

impl Fixture {
    /// `(パス, 中身)` の並びを書き出す。根の `Cargo.toml` が無ければ `crates/*` を束ねる物を足す。
    pub fn new(files: &[(&str, &str)]) -> Self {
        let fixture = Self {
            dir: TempPath::new("crate-survey-fixture"),
        };
        fixture.write("Cargo.toml", ROOT_MANIFEST);
        for (path, contents) in files {
            fixture.write(path, contents);
        }
        fixture
    }

    /// ワークスペースの根。
    pub fn root(&self) -> &Path {
        self.dir.path()
    }

    /// ファイルを 1 つ書く。親のフォルダも作り、同じパスがあれば上書きする。
    pub fn write(&self, path: &str, contents: impl AsRef<[u8]>) {
        let file = self.dir.child(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, contents).unwrap();
    }

    /// ファイルを 1 つ消す。
    pub fn remove(&self, path: &str) {
        fs::remove_file(self.dir.child(path)).unwrap();
    }

    /// 今のファイルの一覧と中身を写す。
    pub fn snapshot(&self) -> Snapshot {
        let mut files = Snapshot::new();
        collect(self.root(), "", &mut files);
        files
    }
}

/// 増えた・消えた・中身の変わったファイルのパスを、名前の順に返す。
pub fn changed_files(before: &Snapshot, after: &Snapshot) -> Vec<String> {
    let mut paths: Vec<String> = before
        .keys()
        .chain(after.keys())
        .filter(|path| before.get(*path) != after.get(*path))
        .cloned()
        .collect();
    paths.sort();
    paths.dedup();
    paths
}

/// クレートの `Cargo.toml` の文。`rest` は `[package]` の後に続く表。
pub fn manifest(name: &str, rest: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n{rest}")
}

fn collect(dir: &Path, prefix: &str, files: &mut Snapshot) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = format!("{prefix}{}", entry.file_name().to_str().unwrap());
        if entry.file_type().unwrap().is_dir() {
            collect(&entry.path(), &format!("{path}/"), files);
        } else {
            files.insert(path, fs::read(entry.path()).unwrap());
        }
    }
}
