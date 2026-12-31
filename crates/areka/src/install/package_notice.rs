//! パッケージの警告の題名と本文（純粋）。

use std::path::Path;

use super::ends::{ContentEnd, Miss, PackageEnd};
use super::judge::FailureWord;

/// 見出し 1 つに並べる行の上限。
const MAX_LINES: usize = 8;
/// 名前 1 つの字数の上限。
const MAX_NAME_CHARS: usize = 40;

/// 飛ばした同梱の行の後ろに添える 1 行。
pub(super) const SKIPPED_FALLBACK: &str =
    "入らなかったバルーンの代わりに、入っている別のバルーンが使われます。";

/// 警告の「入った物」の 1 行（名前の中の改行などは空白にする）。
pub(super) fn installed_line(kind: &str, name: &str) -> String {
    let kind = match kind {
        "ghost" => "ゴースト",
        "shell" => "シェル",
        "balloon" => "バルーン",
        "supplement" => "追加ファイル",
        other => other,
    };
    one_line(&format!("入った物: {kind} {name}"))
}

/// 警告の「飛ばした同梱」の 1 行（名前の中の改行などは空白にする）。
pub(super) fn skipped_line(directory: &str, source: &str) -> String {
    one_line(&format!(
        "入らなかったバルーン: {directory}（書庫に取り出し元 {source} が無かったため）"
    ))
}

fn one_line(text: &str) -> String {
    text.replace(char::is_control, " ")
}

/// パッケージの警告の画面に出す題名と本文。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PackageNotice {
    pub title: String,
    pub body: String,
}

/// 書庫を消した結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceResult {
    Deleted,
    Failed,
}

/// 入った物があり、入らなかった物か飛ばした物もあるときだけ警告を組む。
pub(super) fn notice(archive: &Path, end: &PackageEnd) -> Option<PackageNotice> {
    let mut installed = Vec::new();
    let mut skipped = Vec::new();
    let mut missed = Vec::new();
    for report in &end.contents {
        match &report.end {
            ContentEnd::Installed(content) => {
                installed.extend(
                    content
                        .items
                        .iter()
                        .map(|item| installed_line(item.kind, &clip(&item.name))),
                );
                skipped.extend(
                    content
                        .skipped
                        .iter()
                        .map(|skip| skipped_line(&clip(&skip.directory), &clip(&skip.source))),
                );
            }
            ContentEnd::Missed { name, miss } => {
                let folder = clip(&report.folder);
                let who = match name {
                    Some(name) => format!("{}（{folder}）", clip(name)),
                    // 名前が無いと括弧が無いので、区切りの前に空白を置く。
                    None => format!("{folder} "),
                };
                missed.push(format!("入らなかった物: {who}— {}", reason(miss)));
            }
        }
    }
    let unhandled: Vec<String> = end
        .unhandled
        .iter()
        .map(|folder| format!("途中でやめたため、入れなかった物: {}", clip(folder)))
        .collect();
    let folders: Vec<String> = end
        .skipped_folders
        .iter()
        .map(|folder| format!("install.txt が無いため、飛ばしたフォルダ: {}", clip(folder)))
        .collect();

    let nothing_to_tell =
        missed.is_empty() && unhandled.is_empty() && folders.is_empty() && skipped.is_empty();
    if installed.is_empty() || nothing_to_tell {
        return None;
    }

    let file = archive.file_name().map_or_else(
        || archive.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let mut lines = vec![format!("書庫: {}", clip(&file))];
    push_capped(&mut lines, installed);
    let any_skipped = !skipped.is_empty();
    push_capped(&mut lines, skipped);
    if any_skipped {
        lines.push(SKIPPED_FALLBACK.to_owned());
    }
    for group in [missed, unhandled, folders] {
        push_capped(&mut lines, group);
    }
    Some(PackageNotice {
        title: format!("インストールの警告 - {}", clip(&end.name)),
        body: lines.join("\n"),
    })
}

/// 書庫を消した結果を本文の末尾に足す。
pub(super) fn with_source_result(mut notice: PackageNotice, result: SourceResult) -> PackageNotice {
    notice.body.push('\n');
    notice.body.push_str(match result {
        SourceResult::Deleted => {
            "この書庫は消しました。もう一度入れるには、書庫を用意し直してください。"
        }
        SourceResult::Failed => "この書庫を消せませんでした。次の起動でもう一度入ります。",
    });
    notice
}

fn push_capped(lines: &mut Vec<String>, group: Vec<String>) {
    let rest = group.len().saturating_sub(MAX_LINES);
    lines.extend(group.into_iter().take(MAX_LINES));
    if rest > 0 {
        lines.push(format!("ほか {rest} 件"));
    }
}

/// 制御文字を空白にし、上限を超える名前は、末尾の「…」を含めて上限の字数に切る（人が 1 文字と見る単位で数える）。
///
/// 警告の画面は NUL までしか出さず、改行は行を増やすため、書庫から来た値は全部ここを通す。
fn clip(name: &str) -> String {
    let name = one_line(name);
    if areka_sakura::cluster::cluster_count(&name) <= MAX_NAME_CHARS {
        return name;
    }
    let head: String = areka_sakura::cluster::clusters(&name)
        .take(MAX_NAME_CHARS - 1)
        .collect();
    format!("{head}…")
}

fn reason(miss: &Miss) -> String {
    let (word, rolled_back) = match miss {
        Miss::Refused { accept, .. } => {
            return format!(
                "今のゴーストに宛てた物ではないため（宛先: {}）",
                clip(accept)
            );
        }
        Miss::Declined => return "利用条件が受け入れられなかったため".to_owned(),
        Miss::Failed { word, rolled_back } => (word, *rolled_back),
    };
    let mut text = match word {
        FailureWord::InvalidType => "install.txt の書き方に不備があるため",
        FailureWord::Unsupported => "areka が扱わない種類か、入れられない置き場のため",
        FailureWord::Extraction => "中身を読めないため",
        FailureWord::FileIo => "ファイルに書けなかったため",
    }
    .to_owned();
    if !rolled_back {
        text.push_str("（元の中身を戻せませんでした。場所は記録にあります）");
    }
    text
}

#[cfg(test)]
#[path = "package_notice_tests.rs"]
mod tests;
