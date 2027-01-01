//! パッケージの中身を 1 つずつ入れて、1 回のインストールとして締める。

use std::path::Path;

use areka_nar::NarPackage;

use super::announce::{self, Closed};
use super::content::{Source, ask_terms, open_failed, run_content};
use super::ends::{ArchiveEnd, Completion, ContentEnd, ContentReport, Miss, PackageEnd};
use super::package_notice::notice;
use super::procedure::InstallPorts;
use super::terms::find_terms_in;

/// 中身を 1 つ扱った後の進み方。
enum Onward {
    Next,
    #[expect(
        dead_code,
        reason = "続け方を替えるときに `onward` だけを直せるように、やめる道を残す"
    )]
    Stop,
}

/// 中身を 1 つ扱った後、残りへ進むか。入らない中身があっても、いつも進む。
fn onward(_end: &ContentEnd) -> Onward {
    Onward::Next
}

/// パッケージ 1 本。2 つ目の値が真なら、以後の書庫を扱わない（口が閉じた）。
pub(super) fn run_package(
    path: &Path,
    package: NarPackage,
    ports: &mut dyn InstallPorts,
) -> Result<(ArchiveEnd, bool), Closed> {
    let manifest = &package.manifest;
    tracing::info!(
        event = "install_package_opened",
        archive = %path.display(),
        name = manifest.name.as_str(),
        contents = ?package.contents.iter().map(|content| content.folder.as_str()).collect::<Vec<_>>(),
        skipped_folders = ?package.skipped_folders,
        bootghost = manifest.bootghost.as_deref(),
        "[install] パッケージを開きました"
    );
    let terms = find_terms_in(|file| package.top_file(file));
    let mut end = PackageEnd {
        name: package.manifest.name,
        bootghost: package.manifest.bootghost,
        contents: Vec::with_capacity(package.contents.len()),
        unhandled: Vec::new(),
        skipped_folders: package.skipped_folders,
    };
    let mut rest = package.contents.into_iter();

    let top = Source {
        archive: path,
        content: None,
    };
    if let Some(terms) = terms {
        let told = match ask_terms(&top, &end.name, &terms, ports) {
            Ok(true) => None,
            Ok(false) => Some(announce::missed(ports, &Miss::Declined)),
            Err(Closed) => Some(Err(Closed)),
        };
        if let Some(told) = told {
            end.unhandled.extend(rest.map(|content| content.folder));
            log_done(path, &end, told.is_err(), false);
            return told.map(|()| (ArchiveEnd::Declined, false));
        }
    }

    let mut closed = false;
    for content in rest.by_ref() {
        ports.begin_content(path, &content.folder);
        let source = Source {
            archive: path,
            content: Some(&content.folder),
        };
        let result = match content.archive {
            Ok(archive) => run_content(&source, archive, ports),
            Err(error) => Ok(ContentEnd::Missed {
                name: None,
                miss: open_failed(&source, &error),
            }),
        };
        let Ok(content_end) = result else {
            closed = true;
            end.unhandled.push(content.folder);
            break;
        };
        closed = announce::after_content(ports, &content_end).is_err();
        let next = onward(&content_end);
        end.contents.push(ContentReport {
            folder: content.folder,
            end: content_end,
        });
        if closed || matches!(next, Onward::Stop) {
            break;
        }
    }
    end.unhandled.extend(rest.map(|content| content.folder));
    ports.contents_done();
    closed = closed || announce::after_package(ports, path, &end).is_err();

    let warning = notice(path, &end);
    let clean = end.completion() == Completion::All && warning.is_none();
    log_done(path, &end, closed, clean);
    if let Some(warning) = warning
        && !(closed && ports.exit_started())
    {
        ports.warn_package(path, warning);
    }
    Ok((ArchiveEnd::Package(end), closed))
}

/// パッケージの終わりの記録（`clean` は全部入って飛ばした物も無いこと）。
fn log_done(path: &Path, end: &PackageEnd, stopped: bool, clean: bool) {
    let mut installed: Vec<(&str, Vec<&str>)> = Vec::new();
    let mut missed: Vec<(&str, &str)> = Vec::new();
    for report in &end.contents {
        let folder = report.folder.as_str();
        match &report.end {
            ContentEnd::Installed(content) => installed.push((
                folder,
                content
                    .items
                    .iter()
                    .map(|item| item.place.as_str())
                    .collect(),
            )),
            ContentEnd::Missed { miss, .. } => missed.push((folder, miss_word(miss))),
        }
    }
    macro_rules! done {
        ($level:ident, $message:literal) => {
            tracing::$level!(
                event = "install_package_done",
                archive = %path.display(),
                name = end.name.as_str(),
                end = end.completion().word(),
                ?installed,
                ?missed,
                unhandled = ?end.unhandled,
                skipped_folders = ?end.skipped_folders,
                stopped,
                $message
            )
        };
    }
    if clean {
        done!(info, "[install] パッケージの中身を全部入れました");
    } else {
        done!(
            warn,
            "[install] パッケージに、入らなかった物か飛ばした物があります"
        );
    }
}

fn miss_word(miss: &Miss) -> &'static str {
    match miss {
        Miss::Refused { .. } => "refused",
        Miss::Declined => "declined",
        Miss::Failed { word, .. } => word.as_ref_str(),
    }
}

#[cfg(test)]
#[path = "package_test_support.rs"]
pub(in crate::install) mod package_test_support;

#[cfg(test)]
#[path = "package_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "package_stop_tests.rs"]
mod stop_tests;

#[cfg(test)]
#[path = "package_event_tests.rs"]
mod event_tests;
