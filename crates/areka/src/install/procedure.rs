//! インストールの手続き。
//!
//! 書庫 1 本の一周（`OnInstallBegin` → 読み取りと検査 → `accept` の照合 → 利用条件 → 展開 →
//! 入れた後の記録 → 締めの知らせ）と、依頼 1 件の一周を正典の順で進める。World も
//! スレッドも門も知らず、外とのやり取りは口 [`InstallPorts`] だけ（本番は背景の
//! スレッドの口・テストは偽物）。口に切替を頼む関数は無い＝手続きが切替を要求することは
//! 型の上で起きない。

use std::path::{Path, PathBuf};

use areka_nar::{InstallKind, InstallOutcome, NarArchive, NarError, OpenedNar, SkippedCompanion};

use super::announce::{self, Closed};
use super::content::{Source, open_failed, run_content};
pub(crate) use super::ends::ArchiveEnd;
use super::ends::{ContentEnd, Miss};
use super::judge::{GhostFacts, InstalledItem};
use super::package::run_package;
use super::package_notice::PackageNotice;
use super::terms::TermsNotice;
use super::{InstallOrder, InstallOrigin};
use areka_session::alert::YesNo;

/// 手続きが外とやり取りする口（本番は背景のスレッド・テストは偽物）。
pub(crate) trait InstallPorts {
    /// 書庫 1 本の手続きを始める（`path` は書庫のパス・終了の待ちの記録に載せる）。
    fn begin_archive(&mut self, path: &Path);
    /// イベントを今のゴーストへ GET で送り、応えを待つ。定常でなければ定常まで待つ。
    fn raise(&mut self, id: &'static str, references: Vec<String>) -> Raised;
    /// 今のゴーストの素性。ゴーストが居なければ None。
    fn ghost_facts(&mut self) -> Option<GhostFacts>;
    /// 利用条件を出して答えを受ける。
    fn ask_terms(&mut self, title: &str, notice: &TermsNotice) -> YesNo;
    /// 起動中のゴースト以外の宛先へ入れる。終了が始まっていて入らなかったら None。
    fn install_elsewhere(
        &mut self,
        archive: &NarArchive,
        target_ghost: Option<&str>,
    ) -> Option<Result<InstallOutcome, NarError>>;
    /// 起動中のゴーストを降ろしてから入れ、起こし直す。
    fn overwrite_running(
        &mut self,
        archive: NarArchive,
        target_ghost: Option<String>,
    ) -> Overwritten;
    /// 入れた後の記録（受け皿・バルーンの記憶・置換語）。反映が済んでから戻る。
    fn record(&mut self, record: InstalledRecord);
    /// 飛ばした同梱があったことを利用者へ警告する（OK だけの画面）。答えは持たない。
    fn warn_skipped(&mut self, title: &str, body: &str);
    /// パッケージの中身 1 つを扱い始める（`path` は書庫のパス・`folder` は中身のフォルダ名）。
    fn begin_content(&mut self, path: &Path, folder: &str);
    /// 中身を全部扱い終えた（途中でやめたときも呼ぶ）。
    fn contents_done(&mut self);
    /// パッケージの警告（OK だけの画面）。答えは持たない。
    fn warn_package(&mut self, archive: &Path, notice: PackageNotice);
    /// 口が閉じた後に 1 回尋ねる: アプリの終了が始まったか。
    fn exit_started(&mut self) -> bool;
}

/// イベントを送った結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Raised {
    /// ゴーストが台本を返した。
    Script,
    /// 返事なし・空の台本。
    NoReply,
    /// 終了が始まった・ゴーストが居ない・往復が失敗した。
    Closed,
    /// 起動の前なので、送らなかった（受け取るゴーストが居ない）。
    Unsent,
}

/// 起動中のゴーストへ入れた結果。
pub(crate) enum Overwritten {
    Ran(Result<InstallOutcome, NarError>),
    /// 宛先はもう起動中のゴーストではない（書庫を返す）。
    NotRunning(NarArchive),
    Closed,
}

/// 入れた後に覚えること（書庫 1 本ぶん）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InstalledRecord {
    pub kind: InstallKind,
    /// `install.txt` の `name`。
    pub object_name: String,
    /// 入れた先のフォルダ名（`ghost` はゴースト・`balloon` はバルーン）。
    pub folder: String,
    /// 関わったゴーストのフォルダ名（`balloon` と最上位へ入れたフリーシェルは None）。
    pub ghost_folder: Option<String>,
}

/// 依頼 1 件を並んだ順に扱い、書庫ごとの終わり方を返す。
///
/// 口が閉じた書庫があれば、そこで抜ける（以後の書庫は扱わず、イベントも送らない）。
/// 書庫が 2 本以上で全部が入ったときだけ、最後に `OnInstallCompleteAll` を送る。
pub(crate) fn run_order(order: &InstallOrder, ports: &mut dyn InstallPorts) -> Vec<ArchiveEnd> {
    let mut ends = Vec::with_capacity(order.archives.len());
    for (index, archive) in order.archives.iter().enumerate() {
        let (end, stop) = run_archive(archive, &order.archives[index + 1..], order.origin, ports);
        ends.push(end);
        if stop {
            return ends;
        }
    }
    if ends.len() >= 2 {
        let all: Option<Vec<InstalledItem>> = ends
            .iter()
            .map(|end| match end {
                ArchiveEnd::Installed(items) => Some(items.clone()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
            .map(|lists| lists.concat());
        if let Some(items) = all {
            // 最後の知らせ。閉じていても、この後に送るものは無い。
            let _ = announce::all_completed(ports, &items);
        }
    }
    ends
}

/// 書庫 1 本の一周。終わり方と、以後の書庫を止めるかを返す。入れ終える前に口が閉じたら、同じ依頼の
/// まだ始めていない書庫（`rest`）の件数とパスも載せた記録を 1 件残して `Abandoned`。書いた後か
/// パッケージの中身の途中で閉じたら、その書庫には残さず、`rest` があればその先頭を `archive` にして
/// 1 件残す。
fn run_archive(
    path: &Path,
    rest: &[PathBuf],
    origin: InstallOrigin,
    ports: &mut dyn InstallPorts,
) -> (ArchiveEnd, bool) {
    match archive_steps(path, origin, ports) {
        Ok((end, true)) => {
            if let Some((next, later)) = rest.split_first() {
                tracing::warn!(
                    event = "install_abandoned",
                    archive = %next.display(),
                    skipped = later.len(),
                    skipped_archives = ?later,
                    "[install] 前の書庫の途中か締めで口が閉じたので、まだ始めていない書庫を扱いません"
                );
            }
            (end, true)
        }
        Ok(end) => end,
        Err(Closed) => {
            tracing::warn!(
                event = "install_abandoned",
                archive = %path.display(),
                skipped = rest.len(),
                skipped_archives = ?rest,
                "[install] 終了が始まった・ゴーストが居ない・往復が失敗したので、書庫の手続きを途中でやめました（まだ始めていない書庫も扱いません）"
            );
            (ArchiveEnd::Abandoned, true)
        }
    }
}

/// 書庫 1 本の手続き。書いた後に締めの知らせで口が閉じたら `Installed` と「止める」を返す。
/// パッケージなら中身を 1 つずつ扱う [`run_package`] へ渡す。
fn archive_steps(
    path: &Path,
    origin: InstallOrigin,
    ports: &mut dyn InstallPorts,
) -> Result<(ArchiveEnd, bool), Closed> {
    tracing::info!(
        event = "install_begin",
        archive = %path.display(),
        origin = ?origin,
        "[install] 書庫の手続きを始めます"
    );
    ports.begin_archive(path);
    announce::begun(ports)?;

    // 読み取りと検査（1 バイトも書かない）。
    let source = Source {
        archive: path,
        content: None,
    };
    let end = match OpenedNar::open(path) {
        Ok(OpenedNar::Single(archive)) => run_content(&source, archive, ports)?,
        Ok(OpenedNar::Package(package)) => return run_package(path, package, ports),
        Err(error) => ContentEnd::Missed {
            name: None,
            miss: open_failed(&source, &error),
        },
    };
    let content = match end {
        ContentEnd::Installed(content) => content,
        ContentEnd::Missed { miss, .. } => {
            announce::missed(ports, &miss)?;
            let end = match miss {
                Miss::Refused { .. } => ArchiveEnd::Refused,
                Miss::Declined => ArchiveEnd::Declined,
                Miss::Failed { word, .. } => ArchiveEnd::Failed(word),
            };
            return Ok((end, false));
        }
    };

    // 締めの知らせ（応えが無いときだけ旧仕様へ続ける）。結果は一度受けておき、
    // 飛ばした同梱があれば「閉じた」でも警告を求めてから返す。
    let closing = announce::completed(ports, &content.name, &content.items);
    if !content.skipped.is_empty() {
        let (title, body) = skipped_notice(path, &content.name, &content.items, &content.skipped);
        ports.warn_skipped(&title, &body);
    }
    Ok((ArchiveEnd::Installed(content.items), closing.is_err()))
}

/// 飛ばした同梱の行の後ろに添える 1 行。
pub(super) const SKIPPED_FALLBACK: &str =
    "入らなかったバルーンの代わりに、入っている別のバルーンが使われます。";

/// 警告の「入った物」の 1 行。
pub(super) fn installed_line(kind: &str, name: &str) -> String {
    let kind = match kind {
        "ghost" => "ゴースト",
        "shell" => "シェル",
        "balloon" => "バルーン",
        "supplement" => "追加ファイル",
        other => other,
    };
    format!("入った物: {kind} {name}")
}

/// 警告の「飛ばした同梱」の 1 行。
pub(super) fn skipped_line(directory: &str, source: &str) -> String {
    format!("入らなかったバルーン: {directory}（書庫に取り出し元 {source} が無かったため）")
}

/// 警告のダイアログの題名と本文（純粋）。`skipped` は空でない。
fn skipped_notice(
    archive: &Path,
    manifest_name: &str,
    items: &[InstalledItem],
    skipped: &[SkippedCompanion],
) -> (String, String) {
    let file = archive.file_name().map_or_else(
        || archive.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let lines = std::iter::once(format!("書庫: {file}"))
        .chain(
            items
                .iter()
                .map(|item| installed_line(item.kind, &item.name)),
        )
        .chain(
            skipped
                .iter()
                .map(|skip| skipped_line(&skip.directory, &skip.source)),
        )
        .chain([SKIPPED_FALLBACK.to_owned()])
        .collect::<Vec<_>>();
    (
        format!("インストールの警告 - {manifest_name}"),
        lines.join("\n"),
    )
}

#[cfg(test)]
#[path = "procedure_test_support.rs"]
pub(crate) mod procedure_test_support;

#[cfg(test)]
#[path = "procedure_tests.rs"]
mod procedure_tests;

#[cfg(test)]
#[path = "procedure_branch_tests.rs"]
mod procedure_branch_tests;

#[cfg(test)]
#[path = "procedure_skip_tests.rs"]
mod procedure_skip_tests;

#[cfg(test)]
#[path = "procedure_alias_tests.rs"]
mod procedure_alias_tests;

#[cfg(test)]
#[path = "freeshell_tests.rs"]
mod freeshell_tests;
