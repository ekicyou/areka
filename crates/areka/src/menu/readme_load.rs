//! 説明書の窓の記述を、読み込みのスレッドで読んで組む。

use std::path::{Path, PathBuf};
use std::time::Instant;

use areka_ghost::catalog::{readme_charset, readme_file};
use areka_parsers::charset::{DecodedReadme, decode_readme};
use areka_reactor::{TabBody, TextTab, TextWindowDescription};
use tracing::{debug, error, warn};
use wintf::ecs::world::WakingSender;

const THREAD_NAME: &str = "areka-readme-load";
const DESCRIPT_FILE: &str = "descript.txt";

/// 主スレッドが選んだ時点で集めた、説明書の在りか。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReadmeSources {
    pub title: String,
    /// ゴーストの説明書のファイル（メニューが OS へ渡すのと同じファイル）。
    pub ghost: PathBuf,
    /// `ghost/master/descript.txt`（`readme.charset` を読む）。
    pub ghost_descript: PathBuf,
    pub shell_dir: Option<PathBuf>,
    pub balloon_dir: Option<PathBuf>,
}

/// タブの種類。宣言順がタブの並び。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Ghost,
    Shell,
    Balloon,
}

impl Kind {
    fn heading(self) -> &'static str {
        match self {
            Kind::Ghost => "ゴースト",
            Kind::Shell => "シェル",
            Kind::Balloon => "バルーン",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Kind::Ghost => "ghost",
            Kind::Shell => "shell",
            Kind::Balloon => "balloon",
        }
    }
}

pub(crate) enum LoadedFile {
    Read(DecodedReadme),
    /// 理由は読んだ所で記録に残すので、ここにはファイルの名前だけを持つ。
    Unreadable {
        file_name: String,
    },
}

/// 在るタブだけを、ゴースト・シェル・バルーンの順に並べた記述を組む。
pub(crate) fn describe(title: String, mut tabs: Vec<(Kind, LoadedFile)>) -> TextWindowDescription {
    tabs.sort_by_key(|(kind, _)| *kind);
    TextWindowDescription {
        title,
        tabs: tabs
            .into_iter()
            .map(|(kind, file)| TextTab {
                heading: kind.heading().to_owned(),
                body: TabBody::Plain(match file {
                    LoadedFile::Read(decoded) => decoded.text,
                    LoadedFile::Unreadable { file_name } => {
                        format!("{file_name} を読めませんでした。理由は areka の記録にあります。")
                    }
                }),
                status: None,
                copy: None,
            })
            .collect(),
    }
}

/// 説明書のファイルを読み、読み解いて記述を組む（UI のスレッドでは呼ばない）。
pub(crate) fn load(sources: &ReadmeSources) -> TextWindowDescription {
    let started = Instant::now();
    let mut bytes = 0usize;
    let mut tabs = Vec::new();
    let ghost_charset = readme_charset(&sources.ghost_descript);
    tabs.push((
        Kind::Ghost,
        read_one(
            Kind::Ghost,
            &sources.ghost,
            ghost_charset.as_deref(),
            &sources.ghost_descript,
            &mut bytes,
        ),
    ));
    for (kind, dir) in [
        (Kind::Shell, &sources.shell_dir),
        (Kind::Balloon, &sources.balloon_dir),
    ] {
        let Some(dir) = dir else { continue };
        let descript = dir.join(DESCRIPT_FILE);
        let Some(file) = readme_file(dir, &descript) else {
            continue;
        };
        let loaded = read_one(
            kind,
            &file.path,
            file.charset.as_deref(),
            &descript,
            &mut bytes,
        );
        tabs.push((kind, loaded));
    }
    debug!(
        event = "readme_window_loaded",
        tabs = tabs.len(),
        bytes,
        elapsed_ms = started.elapsed().as_millis() as u64,
    );
    describe(sources.title.clone(), tabs)
}

fn read_one(
    kind: Kind,
    path: &Path,
    charset: Option<&str>,
    descript: &Path,
    bytes: &mut usize,
) -> LoadedFile {
    let raw = match std::fs::read(path) {
        Ok(raw) => raw,
        Err(e) => {
            error!(
                event = "readme_window_unreadable",
                kind = kind.label(),
                path = %path.display(),
                error = %e,
            );
            return LoadedFile::Unreadable {
                file_name: path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string()),
            };
        }
    };
    *bytes += raw.len();
    let decoded = decode_readme(&raw, charset);
    if decoded.unknown_label {
        warn!(
            event = "readme_window_charset_unknown",
            kind = kind.label(),
            descript = %descript.display(),
            label = charset.unwrap_or_default(),
        );
    }
    if decoded.had_errors {
        warn!(
            event = "readme_window_decode_lossy",
            kind = kind.label(),
            path = %path.display(),
            encoding = decoded.encoding,
        );
    }
    LoadedFile::Read(decoded)
}

/// 名前つきのスレッドで読み、組んだ記述を頼み手の `key` と組にして送り、主スレッドを起こす。
pub(crate) fn spawn<K: Send + 'static>(
    key: K,
    sources: ReadmeSources,
    tx: WakingSender<(K, TextWindowDescription)>,
) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name(THREAD_NAME.to_owned())
        .spawn(move || {
            let description = load_or_empty(&sources, load);
            if tx.send((key, description)).is_err() {
                debug!(event = "readme_window_dropped", title = %sources.title);
            }
        })
        .map(drop)
}

/// 読み込みが panic しても空の記述を送る。頼み手は届いた記述で前面の戻しを送るので、
/// 何も届かないと前面が預かられたままになる。空の記述は土台が窓を開かずに断る。
fn load_or_empty(
    sources: &ReadmeSources,
    load: impl FnOnce(&ReadmeSources) -> TextWindowDescription,
) -> TextWindowDescription {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| load(sources))).unwrap_or_else(|_| {
        error!(
            event = "readme_window_load_panicked",
            title = %sources.title,
            "[menu::readme_load] readme load panicked, sending an empty description"
        );
        TextWindowDescription {
            title: sources.title.clone(),
            tabs: Vec::new(),
        }
    })
}

#[cfg(test)]
#[path = "readme_load_tests.rs"]
mod tests;
