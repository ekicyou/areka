//! 中身 1 つを、照合から入れた後の記録まで進める（単体の書庫も同じ道を通る）。

use std::path::Path;

use areka_ghost::catalog_roots::{balloons_for, same_folder_name};
use areka_nar::{
    ElementKind, InstallKind, InstallManifest, InstallOutcome, IoPhase, NarArchive, NarError,
    SurvivingTree,
};

use super::announce::{self, Closed};
use super::destination::no_shell_root;
use super::ends::{ContentEnd, InstalledContent, Miss};
use super::judge::{
    AcceptVerdict, Destination, FailureWord, GhostFacts, InstalledItem, alias_target_refused,
    destination_of, failure_word, judge_accept, kind_word, refuse_refs,
};
use super::procedure::{InstallPorts, InstalledRecord, Overwritten};
use super::terms::{TermsNotice, find_terms, nested_terms};
use areka_session::alert::YesNo;

/// 記録に載せる「どの書庫の、どの中身か」。単体の書庫では `content` が None。
pub(super) struct Source<'a> {
    pub archive: &'a Path,
    pub content: Option<&'a str>,
}

/// 照合から入れた後の記録まで。断り・失敗・拒否は記録して値で返し、イベントは送らない
/// （利用条件の受諾だけは、展開の前に送るのでここで送る）。
pub(super) fn run_content(
    source: &Source<'_>,
    archive: NarArchive,
    ports: &mut dyn InstallPorts,
) -> Result<ContentEnd, Closed> {
    let manifest = archive.manifest();
    let kind = manifest.kind;
    let name = manifest.name.clone();
    let missed = |miss| {
        Ok(ContentEnd::Missed {
            name: Some(name.clone()),
            miss,
        })
    };

    // `accept` の照合（`install.txt` の内容だけで・展開の前に）。
    let facts = ports.ghost_facts().ok_or(Closed)?;
    let target_ghost = match judge_accept(manifest, &facts) {
        AcceptVerdict::Accepted { target_ghost } => {
            tracing::info!(
                event = "install_accept",
                archive = %source.archive.display(),
                content = source.content,
                verdict = "accepted",
                accept = ?manifest.accept,
                target_ghost = ?target_ghost,
                "[install] 受け取ります"
            );
            target_ghost
        }
        AcceptVerdict::Refused { accept } => {
            // 宛先違いは失敗ではない。
            tracing::warn!(
                event = "install_refused",
                archive = %source.archive.display(),
                content = source.content,
                accept = %accept,
                running = %facts.name,
                "[install] 別のゴーストを指名した書庫なので断ります"
            );
            let refs = refuse_refs(&accept, manifest);
            return missed(Miss::Refused { accept, refs });
        }
        AcceptVerdict::AcceptMissing => {
            return missed(fail(
                source,
                Failure {
                    kind: "AcceptMissing",
                    phase: "accept",
                    rolled_back: true,
                    word: FailureWord::InvalidType,
                    survivors: &[],
                },
            ));
        }
    };

    if let Some(miss) = alias_step(source, manifest, &facts, target_ghost.as_deref()) {
        return missed(miss);
    }

    if no_shell_root(manifest, &facts.roots) {
        return missed(fail(
            source,
            Failure {
                kind: "NoShellRoot",
                phase: "destination",
                rolled_back: true,
                word: FailureWord::Unsupported,
                survivors: &[],
            },
        ));
    }

    // 利用条件（`OnInstallBegin` と照合の後・展開の前）。
    let nested = nested_terms(&archive);
    if !nested.is_empty() {
        tracing::info!(
            event = "install_terms_nested_skipped",
            archive = %source.archive.display(),
            content = source.content,
            files = ?nested,
            "[install] 同梱バルーンの中の利用条件は出しません"
        );
    }
    if let Some(notice) = find_terms(&archive)
        && !ask_terms(source, &manifest.name, &notice, ports)?
    {
        return missed(Miss::Declined);
    }
    // 利用条件の答えを待つ間に、入れ先がエイリアスを指すジャンクションに替わることがある。
    if let Some(miss) = alias_step(source, manifest, &facts, target_ghost.as_deref()) {
        return missed(miss);
    }

    let result = match destination_of(manifest, &facts) {
        Destination::RunningGhost => match ports.overwrite_running(archive, target_ghost.clone()) {
            Overwritten::Ran(result) => result,
            // その間に切り替わった＝もう起動中のゴーストではない。よそへ入れる。
            Overwritten::NotRunning(archive) => ports
                .install_elsewhere(&archive, target_ghost.as_deref())
                .ok_or(Closed)?,
            Overwritten::Closed => return Err(Closed),
        },
        Destination::Elsewhere => ports
            .install_elsewhere(&archive, target_ghost.as_deref())
            .ok_or(Closed)?,
    };
    let outcome = match result {
        Ok(outcome) => outcome,
        Err(error) => return missed(fail_nar(source, "install", &error)),
    };

    // 入れた物（識別子・名前・場所・並びは本体が先・同梱バルーンが後）。
    let items = installed_items(&outcome, &facts);
    tracing::info!(
        event = "install_done",
        archive = %source.archive.display(),
        content = source.content,
        kind = ?kind,
        places = ?items.iter().map(|item| item.place.as_str()).collect::<Vec<_>>(),
        "[install] 入れました"
    );
    ports.record(installed_record(kind, &outcome));
    Ok(ContentEnd::Installed(InstalledContent {
        name: outcome.name,
        items,
        skipped: outcome.skipped,
    }))
}

/// 開けなかった書庫・中身を記録して、入らなかった理由にする。
pub(super) fn open_failed(source: &Source<'_>, error: &NarError) -> Miss {
    fail_nar(source, "open", error)
}

/// 利用条件の画面と受諾の知らせ。真なら進む。
pub(super) fn ask_terms(
    source: &Source<'_>,
    name: &str,
    notice: &TermsNotice,
    ports: &mut dyn InstallPorts,
) -> Result<bool, Closed> {
    let title = format!("利用条件 - {name}");
    let answer = ports.ask_terms(&title, notice);
    let archive = source.archive.display();
    let content = source.content;
    match answer {
        YesNo::Yes => {
            tracing::info!(event = "install_terms", %archive, content, file = notice.file, answer = "accept", "[install] 利用条件が受諾されました");
            announce::terms_accepted(ports)?;
            return Ok(true);
        }
        YesNo::No => {
            tracing::info!(event = "install_terms", %archive, content, file = notice.file, answer = "decline", "[install] 利用条件が拒否されました");
        }
        YesNo::Suppressed => {
            tracing::warn!(event = "install_terms", %archive, content, file = notice.file, answer = "suppressed", "[install] 告知が抑止されているので、利用条件を拒否として扱います");
        }
        YesNo::Unavailable => {
            tracing::error!(event = "install_terms", %archive, content, file = notice.file, answer = "unavailable", "[install] 利用条件の画面を出せなかったので、拒否として扱います");
        }
    }
    Ok(false)
}

/// 宛先が開発中のフォルダ（エイリアス）に当たるなら、書かずに断る。
fn alias_step(
    source: &Source<'_>,
    manifest: &InstallManifest,
    facts: &GhostFacts,
    target_ghost: Option<&str>,
) -> Option<Miss> {
    let dir = alias_target_refused(manifest, facts)?;
    tracing::warn!(
        event = "install_alias_target_refused",
        archive = %source.archive.display(),
        content = source.content,
        kind = ?manifest.kind,
        ghost = ?target_ghost,
        dir = %dir.display(),
        "[install] 宛先が開発中のフォルダ（エイリアス）に当たるので、書き込まずに断ります"
    );
    Some(Miss::Failed {
        word: FailureWord::Unsupported,
        rolled_back: true,
    })
}

/// 失敗 1 件の要約（`install_failed` の欄）。
struct Failure<'a> {
    /// `areka-nar` の失敗の種類の語（拒否は `RefuseReason::kind`・I/O は `Io`）。
    kind: &'static str,
    /// どの段で失敗したか。
    phase: &'static str,
    /// 宛先が元のままか（書く前の失敗は真）。
    rolled_back: bool,
    word: FailureWord,
    survivors: &'a [SurvivingTree],
}

fn fail_nar(source: &Source<'_>, stage: &'static str, error: &NarError) -> Miss {
    let failure = match error {
        NarError::Refused { reason, .. } => Failure {
            kind: reason.kind(),
            phase: stage,
            rolled_back: true,
            word: failure_word(error),
            survivors: &[],
        },
        NarError::Io {
            phase,
            rolled_back,
            survivors,
            ..
        } => Failure {
            kind: "Io",
            phase: match phase {
                IoPhase::Read => "read",
                IoPhase::Stage => "stage",
                IoPhase::Commit => "commit",
                IoPhase::Rollback => "rollback",
            },
            rolled_back: *rolled_back,
            word: failure_word(error),
            survivors,
        },
    };
    fail(source, failure)
}

/// 失敗を記録し、入らなかった理由にする。
fn fail(source: &Source<'_>, failure: Failure<'_>) -> Miss {
    tracing::error!(
        event = "install_failed",
        archive = %source.archive.display(),
        content = source.content,
        kind = failure.kind,
        phase = failure.phase,
        rolled_back = failure.rolled_back,
        word = failure.word.as_ref_str(),
        "[install] 書庫を入れられませんでした"
    );
    for survivor in failure.survivors {
        tracing::error!(
            event = "install_survivor",
            archive = %source.archive.display(),
            content = source.content,
            destination = %survivor.destination.display(),
            kept_at = %survivor.path.display(),
            "[install] 宛先を元へ戻せませんでした。元の中身は kept_at に残っていて、7 日で消えます"
        );
    }
    Miss::Failed {
        word: failure.word,
        rolled_back: failure.rolled_back,
    }
}

/// 入れた物（識別子・名前・場所）。同梱バルーン（先頭より後のバルーン）の名前は、入れた
/// ゴーストの中が先の目録（`<ゴースト>\balloon\<名>` の 2 段上がゴースト）の `name`。
/// 目録に無い・名前が無ければ `areka-nar` の名前（フォルダ名）。
fn installed_items(outcome: &InstallOutcome, facts: &GhostFacts) -> Vec<InstalledItem> {
    outcome
        .installed
        .iter()
        .enumerate()
        .map(|(index, element)| {
            let catalog_name = (index > 0 && element.kind == ElementKind::Balloon)
                .then(|| {
                    let folder = element.path.file_name()?.to_string_lossy();
                    let ghost_dir = element.path.parent()?.parent()?;
                    balloons_for(&facts.roots, ghost_dir)
                        .listed
                        .into_iter()
                        .find(|entry| same_folder_name(&entry.identity.folder, &folder))
                })
                .flatten()
                .and_then(|entry| entry.identity.name);
            InstalledItem {
                kind: kind_word(&element.kind),
                name: catalog_name.unwrap_or_else(|| element.name.clone()),
                place: element.path.display().to_string(),
            }
        })
        .collect()
}

/// 入れた後に覚えること。フォルダ名は本体（`installed` の先頭）の置き場の名前。
fn installed_record(kind: InstallKind, outcome: &InstallOutcome) -> InstalledRecord {
    let body = outcome.installed.first();
    let folder = body
        .and_then(|element| element.path.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ghost_folder = match kind {
        InstallKind::Ghost => Some(folder.clone()),
        InstallKind::Shell | InstallKind::Supplement => {
            body.and_then(|element| element.target_ghost.clone())
        }
        InstallKind::Balloon | InstallKind::FreeShell { .. } => None,
    };
    InstalledRecord {
        kind,
        object_name: outcome.name.clone(),
        folder,
        ghost_folder,
    }
}

#[cfg(test)]
#[path = "content_tests.rs"]
mod tests;
