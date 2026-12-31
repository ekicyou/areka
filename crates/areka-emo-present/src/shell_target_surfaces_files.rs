//! シェルのフォルダの分けた surfaces のファイル（`surfaces***.txt`）を選び、読む順に開いて 1 つのシェルに読む。

use std::cmp::Reverse;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

use areka_parsers::charset::{DefaultEncoding, decode};
use areka_parsers::shell::{FileIssue, ShellText, parse_files};

use super::ShellLoadError;

/// いつも最初に読む面定義のファイル名。
pub(super) const SURFACES_TXT: &str = "surfaces.txt";

/// 読んだ surfaces のファイル。[`FileIssue::file`] は `names` の位置。
pub(crate) struct ReadFiles {
    /// 読んだファイルの名前（読んだ順）。
    pub names: Vec<String>,
    /// 開けないので飛ばした、分けたファイルのパスと理由。
    pub skipped: Vec<(PathBuf, Error)>,
    /// 面が無いときの記録に載せる `surfaces.txt` の様子（`missing`／`empty`）。
    pub surfaces_txt: &'static str,
}

impl ReadFiles {
    /// 分けたファイルを読んだ順の `info!` と、開けずに飛ばしたファイルごとの `warn!` を残す。
    pub fn log_read(&self, shell_dir: &Path) {
        if self.read_split_file() {
            tracing::info!(
                target: "areka_emo_present::shell_target",
                shell_dir = %shell_dir.display(),
                files = ?self.names,
                "shell: 分けた surfaces のファイルを含めて、この順に読んだ"
            );
        }
        for (path, error) in &self.skipped {
            tracing::warn!(
                target: "areka_emo_present::shell_target",
                path = %path.display(),
                error = %error,
                "shell: 分けた surfaces のファイルが開けないので飛ばして続ける"
            );
        }
    }

    /// 面も面の画像も無いシェルの `error!`。
    pub fn log_no_surface(&self, shell_dir: &Path) {
        if self.has_split_files() {
            tracing::error!(
                target: "areka_emo_present::shell_target",
                shell_dir = %shell_dir.display(),
                files = ?self.names,
                "shell: シェルに面が 1 つも無い（読んだ surfaces のファイルのどれも面を定義せず、面の画像も無い）"
            );
        } else {
            tracing::error!(
                target: "areka_emo_present::shell_target",
                shell_dir = %shell_dir.display(),
                surfaces_txt = self.surfaces_txt,
                "shell: シェルに面が 1 つも無い（surfaces.txt が面を定義せず、面の画像も無い）"
            );
        }
    }

    /// 面の画像だけで面を組んだときの `info!`。
    pub fn log_image_only(&self, shell_dir: &Path, surfaces: usize) {
        if self.has_split_files() {
            tracing::info!(
                target: "areka_emo_present::shell_target",
                shell_dir = %shell_dir.display(),
                files = ?self.names,
                surfaces,
                "shell: 読んだ surfaces のファイルのどれも面を定義しないので、面の画像だけで面を組んだ"
            );
        } else {
            tracing::info!(
                target: "areka_emo_present::shell_target",
                shell_dir = %shell_dir.display(),
                surfaces_txt = self.surfaces_txt,
                surfaces,
                "shell: surfaces.txt が面を定義しないので、面の画像だけで面を組んだ"
            );
        }
    }

    /// 分けたファイルを 1 つ以上読めたか。
    pub fn read_split_file(&self) -> bool {
        self.names.iter().any(|name| name != SURFACES_TXT)
    }

    /// 分けたファイルが一覧に在ったか（開けなかったものを含む）。
    fn has_split_files(&self) -> bool {
        !self.skipped.is_empty() || self.read_split_file()
    }
}

/// 名前の一覧から読む候補を選び、読む順に並べる（fs に触らない）。先頭はいつも `surfaces.txt`。
pub(super) fn select_surfaces_files(names: &[String]) -> Vec<&str> {
    let listed = names.iter().any(|name| name == SURFACES_TXT);
    let mut split: Vec<&str> = (names.iter().map(String::as_str))
        .filter(|&name| {
            // 大小だけ違う綴りは `surfaces.txt` を開けば読める。両方在るフォルダでは別のファイル。
            let same = name.eq_ignore_ascii_case(SURFACES_TXT);
            let lower = name.to_ascii_lowercase();
            lower.starts_with("surfaces")
                && lower.ends_with(".txt")
                && (!same || listed && name != SURFACES_TXT)
        })
        .collect();
    split.sort_by_cached_key(|&name| reading_order(name));
    split.insert(0, SURFACES_TXT);
    split
}

type ReadingOrder<'a> = (Vec<(char, usize, &'a str)>, Vec<Reverse<usize>>, &'a str);

/// SSP と同じ順の鍵。英字は小文字にそろえ、数字の並びは頭の `0` を除いた桁数と字で数として比べる。
/// 等しければ前の並びから `0` の多い方を先にし、最後は元の綴りで決める。
fn reading_order(name: &str) -> ReadingOrder<'_> {
    let mut marks = Vec::new();
    let mut runs = Vec::new();
    let mut rest = name;
    while let Some(c) = rest.chars().next() {
        let end = rest.find(|c: char| !c.is_ascii_digit());
        let (run, tail) = rest.split_at(end.unwrap_or(rest.len()));
        if run.is_empty() {
            marks.push((c.to_ascii_lowercase(), 0, ""));
            rest = &rest[c.len_utf8()..];
        } else {
            let value = run.trim_start_matches('0');
            marks.push(('0', value.len(), value));
            runs.push(Reverse(run.len()));
            rest = tail;
        }
    }
    (marks, runs, name)
}

/// 選んだファイルを順に開き、1 つのシェルに読む。記録は出さない。
///
/// # Errors
///
/// `surfaces.txt` が在るのに開けないときだけ [`ShellLoadError::Read`]。
pub(crate) fn read_surfaces_files(
    shell_dir: &Path,
    names: &[String],
) -> Result<(ReadFiles, ShellText<FileIssue>), ShellLoadError> {
    let mut read = ReadFiles {
        names: Vec::new(),
        skipped: Vec::new(),
        surfaces_txt: "empty",
    };
    let mut texts = Vec::new();
    for name in select_surfaces_files(names) {
        let path = shell_dir.join(name);
        match std::fs::read(&path) {
            Ok(bytes) => {
                texts.push(decode(&bytes, DefaultEncoding::Ansi));
                read.names.push(name.to_owned());
            }
            Err(error) if name != SURFACES_TXT => read.skipped.push((path, error)),
            Err(error) if error.kind() == ErrorKind::NotFound => read.surfaces_txt = "missing",
            Err(source) => return Err(ShellLoadError::Read { path, source }),
        }
    }
    let text = parse_files(texts.iter().map(String::as_str));
    Ok((read, text))
}

#[cfg(test)]
#[path = "shell_target_surfaces_files_tests.rs"]
mod tests;
