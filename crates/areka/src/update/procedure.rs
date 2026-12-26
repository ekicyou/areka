//! 更新の手続き（要求 1 件の一周・対象 1 つの一周）。
//!
//! 外とのやり取りは口 [`UpdatePorts`] の 7 つだけ（イベントを送って応えを待つ・リソースを 1 回
//! 照会する・エンジンを 1 周回す・読み直しを頼む・標準の手続きが始まったと知らせる・対象を書く前に
//! 整える・シェルの中身が変わったと知らせる）。本番の口は背景スレッドの口、テストは偽の口。
//! 手続きは告知（`alert`）を呼ばない。

use std::path::Path;

use areka_update::{FetchError, Progress, UpdateError, UpdateOutcome};

use super::refs::{
    self, EventNames, Numbering, ON_UPDATE_PROCESS_EXEC, ON_UPDATE_RESULT, ON_UPDATE_RESULT_EX,
    Ref34, TargetEnd,
};
use super::{SummaryKind, TargetKind, TargetSpec, UpdateOrder, UpdateReason, UpdateTail};

/// 手続きが外とやり取りする口（本番は背景スレッドの口・テストは偽物）。観測の閉包の中から
/// 同じ口で送るため、どれも `&self`。
pub(crate) trait UpdatePorts {
    /// イベントを今のゴーストへ GET で送り、応えを待つ。
    fn raise(&self, id: &'static str, references: Vec<String>) -> Raised;
    /// `homeurl`・`useorigin1` を 1 回照会する。kanade が居なければ None。
    fn resources(&self) -> Option<GhostResources>;
    /// エンジンを 1 周回す（門の出入り込み）。
    fn run_engine(
        &self,
        homeurl: &str,
        target: &Path,
        observe: &mut dyn FnMut(&Progress),
    ) -> EngineRun;
    /// 同じゴーストの読み直しを窓口へ頼む（後送りの列を添える・先頭が読み直した後の起動の知らせ）。
    fn request_reload(&self, ghost_dir: &Path, tail: UpdateTail);
    /// 標準の手続きが始まったと窓口へ知らせる（`OnUpdateProcessExec` の段を抜けた直後・要求 1 件につき高々 1 回）。
    fn standard_started(&self);
    /// 対象 1 つを扱う直前に整える（本番はシェルとエイリアスの重なりを見て、バルーンとシェルの
    /// フォルダを書ける所へ替える）。前の対象で依頼をやめたら呼ばない。既定は何もしない。
    fn prepare_target(&self, _target: &mut TargetSpec) {}
    /// シェルのフォルダ `dir` の中身が変わった（書いた直後か、失敗して元へ戻せなかったとき・この後で依頼をやめても呼び済み）。既定は何もしない。
    fn shell_changed(&self, _dir: &Path) {}
}

/// イベントへの応え。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Raised {
    /// ゴーストが台本を返した。
    Script,
    /// 返事なし（空の台本を含む）。
    NoReply,
    /// 終了が始まった・ゴーストが居なくなった・定常でない。
    Closed,
}

/// 照会の答え（空の値は口が None に写す）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct GhostResources {
    pub homeurl: Option<String>,
    pub useorigin1: Option<String>,
}

/// エンジンの一周の結果。
#[derive(Debug)]
pub(crate) enum EngineRun {
    Done(Result<UpdateOutcome, UpdateError>),
    /// 取得口を作れない（理由 connect）。
    Unavailable(FetchError),
    /// 終了が始まっていて走らせなかった。
    Closed,
}

/// 要求 1 件の終わり方（対象ごとの終わり方の列と、総括を送ったか〔読み直すときは列に載せて渡したか〕・
/// 読み直しを頼んだか）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct OrderEnd {
    pub ends: Vec<TargetEnd>,
    pub summarised: bool,
    pub reload_requested: bool,
}

/// 要求 1 件を並んだ順に扱う。
pub(crate) fn run_order(order: &UpdateOrder, ports: &dyn UpdatePorts) -> OrderEnd {
    tracing::info!(
        event = "update_order_begin",
        reason = order.reason.as_ref_str(),
        targets = order.targets.len(),
        ghost_dir = %order.ghost_dir.display(),
        "[update] 更新の要求を始めます"
    );
    let mut end = OrderEnd::default();

    if order.reason == UpdateReason::Manual {
        match send(
            ports,
            ON_UPDATE_PROCESS_EXEC,
            refs::process_exec_refs(order.reason),
        ) {
            Raised::Script => {
                tracing::info!(
                    event = "update_process_exec",
                    answered = true,
                    "[update] ゴーストが更新を引き受けたので、標準の手続きを行いません"
                );
                return end;
            }
            Raised::Closed => {
                tracing::warn!(
                    event = "update_abandoned",
                    at = "process_exec",
                    "[update] ゴーストが居ないので、更新をやめます"
                );
                return end;
            }
            Raised::NoReply => {
                tracing::info!(
                    event = "update_process_exec",
                    answered = false,
                    "[update] 返事が無いので、標準の手続きへ進みます"
                );
            }
        }
    }
    ports.standard_started();

    let Some(resources) = ports.resources() else {
        tracing::warn!(
            event = "update_abandoned",
            at = "resources",
            "[update] リソースを照会できないので、更新をやめます"
        );
        return end;
    };
    tracing::info!(
        event = "update_resources",
        homeurl = resources.homeurl.as_deref().unwrap_or_default(),
        useorigin1 = resources.useorigin1.as_deref().unwrap_or_default(),
        "[update] リソースを照会しました"
    );
    let numbering = Numbering::from_useorigin1(resources.useorigin1.as_deref());
    let mut targets = order.targets.clone();

    // 後送りの列: ゴーストの成功の締めを取っておき、最後に総括を足す。
    let mut tail: UpdateTail = Vec::new();
    for spec in &mut targets {
        ports.prepare_target(spec);
        let target_end = run_target(spec, order.reason, &resources, numbering, ports, &mut tail);
        let abandoned = target_end == TargetEnd::Abandoned;
        end.ends.push(target_end);
        if abandoned {
            tracing::warn!(
                event = "update_abandoned",
                at = "target",
                target = %spec.dir.display(),
                "[update] 途中でゴーストが居なくなったので、残りの対象・総括・読み直しを送りません"
            );
            return end;
        }
    }

    let pairs: Vec<(&TargetSpec, &TargetEnd)> = targets.iter().zip(&end.ends).collect();
    let summary = refs::summary_refs(order.summary, &pairs);
    if summary.is_empty() {
        tracing::info!(
            event = "update_summary",
            sent = false,
            "[update] 更新した対象が無いので、総括を送りません"
        );
        return end;
    }
    let id = match order.summary {
        SummaryKind::Result => ON_UPDATE_RESULT,
        SummaryKind::ResultEx => ON_UPDATE_RESULT_EX,
    };
    tracing::info!(event = "update_summary", sent = true, id, references = ?summary, "[update] 総括を後送りの列の最後に置きます");
    tail.push((id, summary));
    let count = tail.len();

    if end.ends.iter().any(|e| matches!(e, TargetEnd::Changed(_))) {
        tracing::debug!(
            event = "update_tail_deferred",
            count,
            "[update] 後送りの列を読み直しの頼みに添えます"
        );
        ports.request_reload(&order.ghost_dir, tail);
        end.summarised = true;
        end.reload_requested = true;
        tracing::info!(
            event = "update_reload_asked",
            ghost_dir = %order.ghost_dir.display(),
            "[update] 同じゴーストの読み直しを頼みました"
        );
        return end;
    }

    for (id, references) in tail {
        if send(ports, id, references) == Raised::Closed {
            tracing::warn!(
                event = "update_abandoned",
                at = "tail",
                id,
                "[update] ゴーストが居ないので、後送りの列の残りを送りません"
            );
            return end;
        }
    }
    end.summarised = true;
    tracing::info!(
        event = "update_tail_sent",
        when = "at_end",
        count,
        "[update] 後送りの列を今のゴーストへ送りました"
    );
    end
}

/// 対象 1 つの一周（更新先を解く → 始まり → エンジン → 締め 1 件）。ゴーストの成功の締め
/// （`OnUpdateComplete`）はその場で送らずに後送りの列 `deferred` へ積む。
fn run_target(
    spec: &TargetSpec,
    reason: UpdateReason,
    resources: &GhostResources,
    numbering: Numbering,
    ports: &dyn UpdatePorts,
    deferred: &mut UpdateTail,
) -> TargetEnd {
    let tail = Ref34::new(spec.kind, reason);
    let names = EventNames::for_kind(spec.kind);

    if spec.alias || spec.in_install_folder {
        return refuse_alias(spec, tail, names, ports);
    }

    let resource = match spec.kind {
        TargetKind::Ghost => resources.homeurl.as_deref(),
        TargetKind::Shell | TargetKind::Balloon => None,
    };
    let Some(homeurl) = resource.or(spec.descript_homeurl.as_deref()) else {
        tracing::warn!(
            event = "update_target_skipped",
            reason = "no_homeurl",
            kind = tail.kind,
            name = %spec.name,
            dir = %spec.dir.display(),
            "[update] 更新先が無いので、この対象を飛ばします"
        );
        return TargetEnd::Skipped;
    };
    tracing::info!(
        event = "update_target_begin",
        kind = tail.kind,
        name = %spec.name,
        homeurl,
        dir = %spec.dir.display(),
        "[update] 対象の更新を始めます"
    );

    if send_begin(spec, tail, names, ports) == Raised::Closed {
        return done(spec, TargetEnd::Abandoned);
    }

    let mut closed = false;
    let mut observe = |p: &Progress| {
        tracing::debug!(event = "update_progress", progress = ?p, "[update] 進捗");
        for (id, references) in refs::progress_events(p, names, numbering, tail) {
            if closed {
                tracing::warn!(
                    event = "update_event_dropped",
                    id,
                    "[update] ゴーストが居ないので、進捗のイベントを送りません"
                );
            } else if send(ports, id, references) == Raised::Closed {
                closed = true;
            }
        }
    };
    let run = ports.run_engine(homeurl, &spec.dir, &mut observe);

    let (end, closing) = match run {
        EngineRun::Closed => return done(spec, TargetEnd::Abandoned),
        EngineRun::Unavailable(error) => {
            tracing::error!(
                event = "update_fetch_unavailable",
                homeurl,
                target = %spec.dir.display(),
                %error,
                "[update] 取得の部品を用意できないので、更新できません"
            );
            let word = "connect";
            (
                failed(word, None),
                (names.failure, refs::failure_refs(word, None, tail)),
            )
        }
        EngineRun::Done(Ok(outcome)) => {
            let end = match &outcome {
                UpdateOutcome::Unchanged { .. } => TargetEnd::Unchanged,
                UpdateOutcome::Updated {
                    placed,
                    undeletable,
                    leftovers,
                    ..
                } => {
                    if spec.kind == TargetKind::Shell {
                        ports.shell_changed(&spec.dir);
                    }
                    for item in undeletable {
                        tracing::warn!(event = "update_leftover", homeurl, path = %item.path.display(), error = %item.source, "[update] 更新はできましたが、消せなかった物が残っています");
                    }
                    for path in leftovers {
                        tracing::warn!(event = "update_leftover", homeurl, path = %path.display(), "[update] 更新はできましたが、片付けられなかった作業場所が残っています");
                    }
                    TargetEnd::Changed(placed.len())
                }
            };
            (end, (names.complete, refs::complete_refs(&outcome, tail)))
        }
        EngineRun::Done(Err(error)) => {
            let word = refs::failure_word(&error.reason);
            let file = error.file();
            tracing::error!(
                event = "update_failed",
                homeurl = error.homeurl.as_str(),
                target = %error.target.display(),
                stage = ?error.stage,
                kind = error.reason.kind(),
                file = file.unwrap_or_default(),
                rolled_back = error.rolled_back(),
                work = error.work.as_ref().map(|w| w.display().to_string()).unwrap_or_default(),
                word = %word,
                "[update] 対象を更新できませんでした"
            );
            if spec.kind == TargetKind::Shell && !error.rolled_back() {
                ports.shell_changed(&spec.dir);
            }
            let references = refs::failure_refs(&word, file, tail);
            (failed(&word, file), (names.failure, references))
        }
    };
    if closed {
        return done(spec, TargetEnd::Abandoned);
    }
    let succeeded = matches!(end, TargetEnd::Changed(_) | TargetEnd::Unchanged);
    if spec.kind == TargetKind::Ghost && succeeded {
        deferred.push(closing);
        return done(spec, end);
    }
    if send(ports, closing.0, closing.1) == Raised::Closed {
        return done(spec, TargetEnd::Abandoned);
    }
    done(spec, end)
}

/// エイリアス由来か、エイリアスと重なる対象と、パッケージの入れ先の対象を、通信も書き込みもせずに
/// `readonly` の失敗として知らせる。
fn refuse_alias(
    spec: &TargetSpec,
    tail: Ref34,
    names: &EventNames,
    ports: &dyn UpdatePorts,
) -> TargetEnd {
    let (reason, message) = if spec.alias {
        (
            "alias",
            "エイリアス由来か、エイリアスと重なる対象なので、更新しません",
        )
    } else {
        (
            "install_folder",
            "パッケージの入れ先の対象なので、更新しません",
        )
    };
    tracing::info!(
        event = "update_target_refused_alias",
        kind = tail.kind,
        name = %spec.name,
        dir = %spec.dir.display(),
        reason,
        "[update] {message}"
    );
    if send_begin(spec, tail, names, ports) == Raised::Closed {
        return done(spec, TargetEnd::Abandoned);
    }
    let word = "readonly";
    if send(ports, names.failure, refs::failure_refs(word, None, tail)) == Raised::Closed {
        return done(spec, TargetEnd::Abandoned);
    }
    done(spec, failed(word, None))
}

/// 対象の始まりを送る（Reference1 は絶対パス）。
fn send_begin(
    spec: &TargetSpec,
    tail: Ref34,
    names: &EventNames,
    ports: &dyn UpdatePorts,
) -> Raised {
    let dir = std::path::absolute(&spec.dir).unwrap_or_else(|error| {
        tracing::warn!(
            event = "update_absolute_failed",
            dir = %spec.dir.display(),
            %error,
            "[update] フォルダを絶対パスにできないので、そのまま載せます"
        );
        spec.dir.clone()
    });
    send(ports, names.begin, refs::begin_refs(&spec.name, &dir, tail))
}

fn failed(word: &str, file: Option<&str>) -> TargetEnd {
    TargetEnd::Failed {
        word: word.to_owned(),
        file: file.map(str::to_owned),
    }
}

/// 対象の終わり方を記録して返す。
fn done(spec: &TargetSpec, end: TargetEnd) -> TargetEnd {
    tracing::info!(event = "update_target_done", name = %spec.name, end = ?end, "[update] 対象の更新を終えました");
    end
}

/// イベントを送って応えを記録する。
fn send(ports: &dyn UpdatePorts, id: &'static str, references: Vec<String>) -> Raised {
    let raised = ports.raise(id, references);
    tracing::info!(event = "update_event", id, raised = ?raised, "[update] イベントを送りました");
    raised
}

#[cfg(test)]
#[path = "procedure_test_support.rs"]
mod procedure_test_support;

#[cfg(test)]
#[path = "procedure_tests.rs"]
mod procedure_tests;

#[cfg(test)]
#[path = "procedure_reload_tests.rs"]
mod procedure_reload_tests;

#[cfg(test)]
#[path = "procedure_alias_tests.rs"]
mod procedure_alias_tests;
