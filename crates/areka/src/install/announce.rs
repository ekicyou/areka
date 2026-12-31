//! インストールのイベントの名前と、知らせる時点。

use std::path::Path;

use super::ends::{Completion, ContentEnd, Miss, PackageEnd};
use super::judge::{InstalledItem, complete_ex_refs, complete_legacy_refs};
use super::procedure::{InstallPorts, Raised};

// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallBegin:1
const ON_INSTALL_BEGIN: &str = "OnInstallBegin";
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallCompleteEx:1
const ON_INSTALL_COMPLETE_EX: &str = "OnInstallCompleteEx";
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallComplete:1
const ON_INSTALL_COMPLETE: &str = "OnInstallComplete";
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallCompleteAll:1
const ON_INSTALL_COMPLETE_ALL: &str = "OnInstallCompleteAll";
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallFailure:1
const ON_INSTALL_FAILURE: &str = "OnInstallFailure";
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallRefuse:1
pub(super) const ON_INSTALL_REFUSE: &str = "OnInstallRefuse";
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnGhostTermsAccept:1
const ON_GHOST_TERMS_ACCEPT: &str = "OnGhostTermsAccept";
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnGhostTermsDecline:1
const ON_GHOST_TERMS_DECLINE: &str = "OnGhostTermsDecline";

/// 口が「閉じた」を返した（終了が始まった・ゴーストが居ない・往復が失敗した）。以後は送らない。
pub(super) struct Closed;

/// イベントを送って応えを記録する。`Closed` なら以後は送らない。
pub(super) fn send(
    ports: &mut dyn InstallPorts,
    id: &'static str,
    references: Vec<String>,
) -> Result<Raised, Closed> {
    let raised = ports.raise(id, references);
    if raised == Raised::Unsent {
        tracing::debug!(
            event = "install_event_unsent",
            id,
            "[install] 起動の前なので、イベントを送りませんでした"
        );
        return Ok(raised);
    }
    tracing::info!(event = "install_event", id, raised = ?raised, "[install] イベントを送りました");
    match raised {
        Raised::Closed => Err(Closed),
        other => Ok(other),
    }
}

/// 始まり（書庫を開く前）。
pub(super) fn begun(ports: &mut dyn InstallPorts) -> Result<(), Closed> {
    send(ports, ON_INSTALL_BEGIN, Vec::new()).map(drop)
}

/// 利用条件が受諾された。
pub(super) fn terms_accepted(ports: &mut dyn InstallPorts) -> Result<(), Closed> {
    send(ports, ON_GHOST_TERMS_ACCEPT, Vec::new()).map(drop)
}

/// 入らなかった物 1 つ（断り・失敗・拒否のどれか 1 件）。
pub(super) fn missed(ports: &mut dyn InstallPorts, miss: &Miss) -> Result<(), Closed> {
    let (id, references) = match miss {
        Miss::Refused { refs, .. } => (ON_INSTALL_REFUSE, refs.clone()),
        Miss::Declined => (ON_GHOST_TERMS_DECLINE, Vec::new()),
        Miss::Failed { word, .. } => (ON_INSTALL_FAILURE, vec![word.as_ref_str().to_owned()]),
    };
    send(ports, id, references).map(drop)
}

/// 締め。`OnInstallCompleteEx` に返事が無いときだけ、旧仕様の `OnInstallComplete` を続ける。
pub(super) fn completed(
    ports: &mut dyn InstallPorts,
    first_name: &str,
    items: &[InstalledItem],
) -> Result<(), Closed> {
    if send(ports, ON_INSTALL_COMPLETE_EX, complete_ex_refs(items))? == Raised::NoReply {
        send(
            ports,
            ON_INSTALL_COMPLETE,
            complete_legacy_refs(first_name, items),
        )?;
    }
    Ok(())
}

/// 依頼の全部が入った。
pub(super) fn all_completed(
    ports: &mut dyn InstallPorts,
    items: &[InstalledItem],
) -> Result<(), Closed> {
    send(ports, ON_INSTALL_COMPLETE_ALL, complete_ex_refs(items)).map(drop)
}

/// パッケージの中身を 1 つ扱い終えた時点（利用条件の拒否だけを知らせる）。
pub(super) fn after_content(ports: &mut dyn InstallPorts, end: &ContentEnd) -> Result<(), Closed> {
    match end {
        ContentEnd::Missed {
            miss: miss @ Miss::Declined,
            ..
        } => missed(ports, miss),
        _ => Ok(()),
    }
}

/// パッケージの全部の中身を扱い終えた時点（入った物が在れば締め、無ければ断りか失敗を 1 件だけ）。
pub(super) fn after_package(
    ports: &mut dyn InstallPorts,
    archive: &Path,
    end: &PackageEnd,
) -> Result<(), Closed> {
    if end.completion() != Completion::None {
        return completed(ports, &end.name, &end.event_items(archive));
    }
    match end.summary_miss() {
        Some(miss) => missed(ports, &miss),
        None => Ok(()),
    }
}

#[cfg(test)]
#[path = "announce_tests.rs"]
mod tests;
