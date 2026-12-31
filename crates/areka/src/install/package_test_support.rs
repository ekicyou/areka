//! パッケージの書庫を組み、偽の口で一周させるテストの道具。

use log_capture_kit::CapturedEvent;
use sample_ghost_kit::{NarBuilder, install_txt};

use crate::install::ends::{ArchiveEnd, PackageEnd};
use crate::install::procedure::procedure_test_support::{Call, FakePorts, run_one};
use crate::session_tests::events_named;

/// 組むパッケージの `name`。
pub(in crate::install) const PACKAGE_NAME: &str = "つめあわせ";

/// 最上位の `install.txt` だけのパッケージ（`extra` で行を足す）。
pub(in crate::install) fn package_nar(extra: &[&str]) -> NarBuilder {
    let name = format!("name,{PACKAGE_NAME}");
    let mut lines = vec!["charset,UTF-8", "type,package", name.as_str()];
    lines.extend_from_slice(extra);
    NarBuilder::new()
        .file("install.txt", &install_txt(&lines))
        .done()
}

/// `folder` の下に、`install.txt` の行が `lines` の中身を足す。
pub(in crate::install) fn with_content(
    nar: NarBuilder,
    folder: &str,
    lines: &[&str],
) -> NarBuilder {
    let mut all = vec!["charset,UTF-8"];
    all.extend_from_slice(lines);
    nar.file(format!("{folder}/install.txt"), &install_txt(&all))
        .done()
}

/// `directory` へ入るゴーストの中身を足す（`name` も `directory`）。
pub(in crate::install) fn with_ghost(nar: NarBuilder, folder: &str, directory: &str) -> NarBuilder {
    with_content(
        nar,
        folder,
        &[
            "type,ghost",
            &format!("name,{directory}"),
            &format!("directory,{directory}"),
        ],
    )
    .file(
        format!("{folder}/ghost/master/descript.txt"),
        format!("charset,UTF-8\r\nname,{directory}\r\n").as_bytes(),
    )
    .done()
}

/// `directory` へ入るバルーンの中身を足す（`name` も `directory`）。
pub(in crate::install) fn with_balloon(
    nar: NarBuilder,
    folder: &str,
    directory: &str,
) -> NarBuilder {
    with_content(
        nar,
        folder,
        &[
            "type,balloon",
            &format!("name,{directory}"),
            &format!("directory,{directory}"),
        ],
    )
    .file(
        format!("{folder}/descript.txt"),
        format!("charset,UTF-8\r\nname,{directory}\r\n").as_bytes(),
    )
    .done()
}

/// `accept` 付きのシェルの中身を足す（`name` は `きがえ`）。
pub(in crate::install) fn with_shell(nar: NarBuilder, folder: &str, accept: &str) -> NarBuilder {
    with_content(
        nar,
        folder,
        &[
            "type,shell",
            "name,きがえ",
            "directory,dress",
            &format!("accept,{accept}"),
        ],
    )
    .file(
        format!("{folder}/descript.txt"),
        b"charset,UTF-8\r\nname,Dress\r\n",
    )
    .done()
}

/// 書庫 1 本を一周させ、終わり方と記録を返す。
pub(in crate::install) fn run(
    ports: &mut FakePorts,
    nar: NarBuilder,
) -> (ArchiveEnd, Vec<CapturedEvent>) {
    let (mut ends, events) = run_one(ports, nar);
    assert_eq!(ends.len(), 1);
    (ends.remove(0), events)
}

/// 書庫 1 本を一周させ、パッケージの終わりと記録を返す。
pub(in crate::install) fn run_package(
    ports: &mut FakePorts,
    nar: NarBuilder,
) -> (PackageEnd, Vec<CapturedEvent>) {
    match run(ports, nar) {
        (ArchiveEnd::Package(end), events) => (end, events),
        (end, _) => panic!("パッケージとして終わる: {end:?}"),
    }
}

/// 口への呼び出しの種類（イベントは名前）を順に。
pub(in crate::install) fn steps(ports: &FakePorts) -> Vec<String> {
    ports
        .calls
        .iter()
        .map(|call| match call {
            Call::Raise(id, _) => (*id).to_owned(),
            Call::Facts => "facts".to_owned(),
            Call::Ask(_) => "ask".to_owned(),
            Call::Elsewhere(_) => "elsewhere".to_owned(),
            Call::Overwrite(_) => "overwrite".to_owned(),
            Call::Record(record) => format!("record {}", record.folder),
            Call::Warn { .. } => "warn".to_owned(),
            Call::BeginContent { folder, .. } => format!("begin {folder}"),
            Call::ContentsDone => "done".to_owned(),
            Call::WarnPackage { .. } => "warn_package".to_owned(),
            Call::ExitStarted => "exit_started".to_owned(),
        })
        .collect()
}

/// パッケージの警告の本文を順に。
pub(in crate::install) fn notices(ports: &FakePorts) -> Vec<&str> {
    ports
        .calls
        .iter()
        .filter_map(|call| match call {
            Call::WarnPackage { notice, .. } => Some(notice.body.as_str()),
            _ => None,
        })
        .collect()
}

/// 1 件だけ在るはずの記録。
pub(in crate::install) fn one<'a>(events: &'a [CapturedEvent], event: &str) -> &'a CapturedEvent {
    let found = events_named(events, event);
    assert_eq!(found.len(), 1, "{event} は 1 件: {found:?}");
    found[0]
}
