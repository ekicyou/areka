//! 説明書の窓の記述を、読み込みのスレッドで読んで組む。

use std::path::{Path, PathBuf};
use std::time::Instant;

use areka_ghost::catalog::{readme_charset, readme_file};
use areka_parsers::charset::{DefaultEncoding, decode, decode_readme};
use areka_parsers::kv::parse_kv_lowercased;
use areka_parsers::package::is_markdown_name;
use areka_reactor::{TabBody, TextTab, TextWindowDescription};
use tracing::{debug, error, info, warn};
use wintf::ecs::world::WakingSender;

use crate::markdown::{Converted, convert};
use crate::panic_report::message_from_payload;

const THREAD_NAME: &str = "areka-readme-load";
const DESCRIPT_FILE: &str = "descript.txt";
/// Markdown として出せなかった説明書の、字のままの文の前に置く断り。
const NOT_MARKDOWN: &str =
    "Markdown として表示できませんでした。理由は areka の記録にあります。\n\n";
/// 記録に残す、panic の文と文字コードの名前の字数。説明書の中身が載っても、全部は残さない。
const MAX_DETAIL_CHARS: usize = 200;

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
    Read {
        body: TabBody,
        file_name: String,
        encoding: &'static str,
    },
    /// 理由は読んだ所で記録に残すので、ここにはファイルの名前だけを持つ。
    Unreadable { file_name: String },
}

/// 在るタブだけを、ゴースト・シェル・バルーンの順に並べた記述を組む。
pub(crate) fn describe(title: String, mut tabs: Vec<(Kind, LoadedFile)>) -> TextWindowDescription {
    tabs.sort_by_key(|(kind, _)| *kind);
    TextWindowDescription {
        title,
        tabs: tabs
            .into_iter()
            .map(|(kind, file)| {
                let (body, status) = match file {
                    LoadedFile::Read {
                        body,
                        file_name,
                        encoding,
                    } => (body, format!("{file_name}\u{3000}{encoding}")),
                    LoadedFile::Unreadable { file_name } => (
                        TabBody::Plain(format!(
                            "{file_name} を読めませんでした。理由は areka の記録にあります。"
                        )),
                        file_name,
                    ),
                };
                TextTab {
                    heading: kind.heading().to_owned(),
                    body,
                    status: Some(status),
                    copy: None,
                }
            })
            .collect(),
    }
}

/// 説明書のファイルを読み、読み解いて記述を組む（UI のスレッドでは呼ばない）。
pub(crate) fn load(sources: &ReadmeSources) -> TextWindowDescription {
    let started = Instant::now();
    let mut bytes = 0usize;
    let mut tabs = Vec::new();
    warn_if_key_missing(Kind::Ghost, &sources.ghost_descript, &sources.ghost);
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
        warn_if_key_missing(kind, &descript, &file.path);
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

/// descript の `readme` の指すファイルが無く、既定の名前から選んだことを記録に残す。
fn warn_if_key_missing(kind: Kind, descript: &Path, chosen: &Path) {
    // 読めない理由は、同じファイルを読む `catalog` が記録に残す。
    let Ok(raw) = std::fs::read(descript) else {
        return;
    };
    let keys = parse_kv_lowercased(&decode(&raw, DefaultEncoding::Ansi));
    let Some(written) = keys.get("readme") else {
        return;
    };
    // `Path::ends_with` は大文字と小文字を区別し、頭の `./` を読み飛ばさない。
    let folded = written.to_lowercase();
    let folded = Path::new(&folded);
    if Path::new(&chosen.to_string_lossy().to_lowercase())
        .ends_with(folded.strip_prefix(".").unwrap_or(folded))
    {
        return;
    }
    warn!(
        event = "readme_key_missing",
        kind = kind.label(),
        written = written.as_str(),
        chosen = file_name(chosen).as_str(),
    );
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// フォルダに在るとおりの綴りのファイルの名前。見つからなければ探した綴り。
fn name_in_folder(path: &Path) -> String {
    let looked_for = file_name(path);
    let folder = path.parent().unwrap_or(Path::new(""));
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) => {
            debug!(
                event = "readme_window_dir_unlisted",
                path = %folder.display(),
                error = %e,
            );
            return looked_for;
        }
    };
    let folded = looked_for.to_lowercase();
    let mut found = None;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // 大文字と小文字を区別するフォルダには、大小だけが違う名前が並びうる。
        if name == looked_for {
            return name;
        }
        if name.to_lowercase() == folded {
            found = Some(name);
        }
    }
    found.unwrap_or(looked_for)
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
                file_name: name_in_folder(path),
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
    if let Some(label) = &decoded.unknown_first_line {
        let label: String = label.chars().take(MAX_DETAIL_CHARS).collect();
        warn!(
            event = "readme_first_line_charset_unknown",
            kind = kind.label(),
            path = %path.display(),
            label = label.as_str(),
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
    let body = if is_markdown_name(&file_name(path)) {
        let folder = path.parent().unwrap_or(Path::new(""));
        markdown_body(kind, path, decoded.text, |text| convert(text, folder))
    } else {
        TabBody::Plain(decoded.text)
    };
    LoadedFile::Read {
        body,
        file_name: name_in_folder(path),
        encoding: decoded.encoding,
    }
}

/// Markdown の文を塊の列にする。直せなければ、断りを付けた字のままの文にする。
fn markdown_body(
    kind: Kind,
    path: &Path,
    text: String,
    convert: impl FnOnce(&str) -> Option<Converted>,
) -> TabBody {
    let kind = kind.label();
    let shown_path = path.display();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| convert(&text)));
    let converted = match result {
        Ok(Some(converted)) => converted,
        Ok(None) => {
            warn!(
                event = "readme_markdown_refused",
                kind,
                path = %shown_path,
                reason = "line_prefix",
            );
            return TabBody::Plain(format!("{NOT_MARKDOWN}{text}"));
        }
        Err(payload) => {
            let detail = message_from_payload(&*payload);
            error!(
                event = "readme_markdown_failed",
                kind,
                path = %shown_path,
                detail = %detail.chars().take(MAX_DETAIL_CHARS).collect::<String>(),
            );
            return TabBody::Plain(format!("{NOT_MARKDOWN}{text}"));
        }
    };
    if !converted.cut.is_empty() {
        warn!(
            event = "readme_markdown_cut",
            kind,
            path = %shown_path,
            limits = %converted.cut.join(","),
        );
    }
    if converted.too_deep {
        warn!(event = "readme_markdown_too_deep", kind, path = %shown_path);
    }
    if converted.html_dropped > 0 {
        info!(
            event = "readme_markdown_html_dropped",
            kind,
            path = %shown_path,
            count = converted.html_dropped,
        );
    }
    TabBody::Blocks(converted.blocks)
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
