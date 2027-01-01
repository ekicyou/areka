//! 起動の依頼の持ち物（`--install` と exe の隣の `initial_install.nar`）。
//!
//! このファイルの純粋な判断（消す書庫・`callghost` の相手）は World にもファイルにも触らない。

use std::path::{Path, PathBuf};

use areka_ghost::catalog_roots::find_ghost;
use areka_ghost::{BasewareRoots, StoreKind};
use bevy_ecs::world::World;

use super::before_boot_ports::BootPorts;
use super::bootghost::{BootGhost, decide_boot_ghost};
use super::ends::Completion;
use super::package_notice::{SourceResult, with_source_result};
use super::procedure::{ArchiveEnd, InstallPorts, run_order};
use super::{InstallOrder, InstallOrigin};
use crate::cli::InstallArgs;
use areka_session::boot_config::PrepareGhost;
use areka_session::boot_request::BootRequest;
use areka_session::package::InstallSide;
use areka_session::roots::user_root::refuse_unless_outside;

/// exe の隣に置くと起動のたびに 1 回だけ入れる書庫の名前（大小を問わない）。
pub(crate) const INITIAL_INSTALL_FILE: &str = "initial_install.nar";

/// `initial_install.nar` を見るフォルダ。MSIX 版は入れ先が読み取り専用なので見ない（在れば記録だけ残す）。
fn initial_install_dir(msix: bool, exe_dir: Option<PathBuf>) -> Option<PathBuf> {
    if !msix {
        return exe_dir;
    }
    if let Some(path) = exe_dir
        .map(|dir| dir.join(INITIAL_INSTALL_FILE))
        .filter(|path| path.is_file())
    {
        tracing::info!(
            event = "initial_install_ignored",
            initial_install = %path.display(),
            "[install] MSIX 版なので initial_install.nar は入れず、消しません"
        );
    }
    None
}

/// 起動の依頼の持ち物（`main` が起動の解決の前に作って持ち、[`install`] で控えを World へ移して落とす）。
#[derive(Debug, Default)]
pub(crate) struct StartupInstall {
    /// 入れる物（根が決まったときに取り出す＝1 回だけ）。
    pending: Option<Pending>,
    /// 起動の前に入れた物の控え（入れた順・起動の後に World へ移す）。
    carried: Vec<CarriedInstall>,
    /// `callghost` で起動の後に呼ぶゴーストのフォルダ名（起動の後に World へ移す）。
    call_after_boot: Option<String>,
    /// 入れたパッケージの `bootghost` で選んだ起動のゴーストのフォルダ名（使うときだけ）。
    boot_ghost: Option<String>,
}

#[derive(Debug)]
struct Pending {
    /// 絶対に直した `--install` の値（書いた順）。
    archives: Vec<PathBuf>,
    call_ghost: bool,
    delete_source: bool,
    /// exe の本当の場所のフォルダ（解けないときと MSIX 版は None＝`initial_install.nar` を見ない）。
    exe_dir: Option<PathBuf>,
}

impl Pending {
    /// exe の隣の `initial_install.nar`（在るときだけ）。
    fn initial_install(&self) -> Option<PathBuf> {
        self.exe_dir
            .as_ref()
            .map(|dir| dir.join(INITIAL_INSTALL_FILE))
            .filter(|path| path.is_file())
    }

    /// 出さずに終わる記録（入れる物が在るときだけ warn 1 件）。
    fn record_not_submitted(&self, reason: &'static str) {
        let initial_install = self.initial_install();
        if self.archives.is_empty() && initial_install.is_none() {
            return;
        }
        tracing::warn!(
            event = "startup_install_not_submitted",
            reason,
            archives = ?self.archives,
            initial_install = ?initial_install,
            "[install] 起動の依頼を出さずに終わります"
        );
    }
}

/// 起動の前に入れた物 1 本の控え（目録の綴りに直した後の値・起動の後に World へ移す）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CarriedInstall {
    pub kind: areka_nar::InstallKind,
    /// 入れた先のフォルダ名（目録の綴り）。
    pub folder: String,
    /// 関わったゴーストのフォルダ名（バルーンと最上位へ入れたフリーシェルは None）。
    pub ghost_folder: Option<String>,
    /// %lastobjectname の値（install.txt の name）。
    pub object_name: String,
    /// %lastghostname の値（関わったゴーストが無ければ None＝前の値のまま）。
    pub ghost_name: Option<String>,
    /// 入れたフリーシェルのフォルダ（ほかの種別は None）。
    pub shared_shell: Option<std::path::PathBuf>,
}

/// 引き渡す頼みを組む側へ貸す中身（絶対に直した `--install` の値と 2 つの語・`initial_install.nar` は入れない）。
pub(crate) struct InstallRequest<'a> {
    pub archives: &'a [PathBuf],
    pub call_ghost: bool,
    pub delete_source: bool,
}

impl StartupInstall {
    /// `main` から 1 度だけ（`--help`・`--offline-dump` の早い戻りの後・起動の解決の前）。
    pub(crate) fn new(args: InstallArgs) -> StartupInstall {
        let exe_dir = areka_session::roots::user_root::exe_dir();
        let exe_dir = initial_install_dir(areka_session::package::is_msix(), exe_dir);
        StartupInstall::new_with(args, exe_dir)
    }

    /// `new` の中身（テストは exe の隣の代わりに `target\` の下のフォルダを渡す）。areka はどこでも
    /// 今のフォルダを変えないので、ここで直すのは「起動したときの今のフォルダ」から読むのと同じ。
    pub(crate) fn new_with(args: InstallArgs, exe_dir: Option<PathBuf>) -> StartupInstall {
        let archives = args
            .archives
            .into_iter()
            .map(|archive| match std::path::absolute(&archive) {
                Ok(path) => path,
                Err(error) => {
                    tracing::warn!(
                        event = "install_path_not_absolute",
                        archive = %archive.display(),
                        %error,
                        "[cli] --install のパスを絶対に直せないので、書いた綴りのまま渡します"
                    );
                    archive
                }
            })
            .collect();
        StartupInstall {
            pending: Some(Pending {
                archives,
                call_ghost: args.call_ghost,
                delete_source: args.delete_source,
                exe_dir,
            }),
            carried: Vec::new(),
            call_after_boot: None,
            boot_ghost: None,
        }
    }

    /// 引き渡す中身（引き渡した後と起動の前に入れた後は空）。
    pub(crate) fn request(&self) -> InstallRequest<'_> {
        let pending = self.pending.as_ref();
        InstallRequest {
            archives: pending.map_or(&[], |pending| &pending.archives),
            call_ghost: pending.is_some_and(|pending| pending.call_ghost),
            delete_source: pending.is_some_and(|pending| pending.delete_source),
        }
    }

    /// 動いている areka へ引き渡せた（持ち物を空にし、落としても warn を出さない）。
    pub(crate) fn handed_over(&mut self) {
        self.pending = None;
    }

    /// 根が決まった後に 1 回だけ（2 回目からは何もせず None）。`initial_install.nar` の依頼を先に、
    /// `--install` の並びを後に、別々の依頼として起動の前の口で手続きへ渡す。書庫は、`initial_install.nar` なら
    /// 1 つでも入れば消し、`--install` なら `deletesource` があって全部入ったときだけ消す（一部だけのパッケージは
    /// 残る）。入らなかった物の警告は消した後に出す。控えと、`bootghost` で選んだゴーストを self に残す。
    /// 読み取りだけなら出どころごとに断り、何も入れず何も消さない。答えは `callghost` で起動の後に
    /// 呼ぶゴーストのフォルダ名（使うときだけ）。
    pub(crate) fn run_before_boot(
        &mut self,
        roots: &BasewareRoots,
        request: &BootRequest,
        before: &BeforeBootEnv,
    ) -> Option<String> {
        let pending = self.pending.take()?;
        let orders: Vec<InstallOrder> = [
            pending.initial_install().map(|path| InstallOrder {
                archives: vec![path],
                seat: None,
                origin: InstallOrigin::InitialInstall,
            }),
            (!pending.archives.is_empty()).then(|| InstallOrder {
                archives: pending.archives.clone(),
                seat: None,
                origin: InstallOrigin::StartupArgs,
            }),
        ]
        .into_iter()
        .flatten()
        .collect();
        if orders.is_empty() {
            tracing::debug!(
                event = "startup_install_nothing",
                "[install] 起動の前に入れる物はありません"
            );
            return None;
        }
        let (mut initial_ends, mut args_ends) = (Vec::new(), Vec::new());
        if before.readonly {
            for order in &orders {
                super::record_readonly_refused(order.origin, order.archives.len());
            }
        } else {
            (initial_ends, args_ends) =
                self.install_orders(roots, &orders, pending.delete_source, before);
        }
        let boot_target = BootTarget::of(request);
        let all_ends: Vec<&ArchiveEnd> = initial_ends.iter().chain(&args_ends).collect();
        self.boot_ghost = match decide_boot_ghost(boot_target, &all_ends, |value| {
            find_ghost(roots, value).map(|found| found.identity.folder)
        }) {
            BootGhost::Choose { folder } => Some(folder),
            BootGhost::Skip(_) | BootGhost::NotGiven => None,
        };
        let facts = CallGhostFacts {
            requested: pending.call_ghost,
            readonly: before.readonly,
            boot_target,
            ends: &args_ends,
        };
        match decide_call_ghost(&facts) {
            CallGhost::Choose { folder } => Some(folder),
            CallGhost::Skip(_) | CallGhost::NotRequested => None,
        }
    }

    /// 依頼を順に手続きへ渡し、記録して入った書庫を消し、溜めた警告を出す。答えは `initial_install.nar` と
    /// `--install` の依頼の終わり方（`callghost` の判断へは後者だけを渡す）。
    fn install_orders(
        &mut self,
        roots: &BasewareRoots,
        orders: &[InstallOrder],
        delete_source: bool,
        before: &BeforeBootEnv,
    ) -> (Vec<ArchiveEnd>, Vec<ArchiveEnd>) {
        let (mut initial_ends, mut args_ends) = (Vec::new(), Vec::new());
        let mut ports = BootPorts::new(roots.clone(), before.alert_suppressed);
        for order in orders {
            tracing::info!(
                event = "startup_install_started",
                stage = "before_boot",
                origin = ?order.origin,
                count = order.archives.len(),
                "[install] 起動の前に起動の依頼を扱い始めます"
            );
            let ends = run_order(order, &mut ports);
            let results: Vec<(&Path, &str)> = order
                .archives
                .iter()
                .enumerate()
                .map(|(index, archive)| (archive.as_path(), end_word(ends.get(index))))
                .collect();
            tracing::info!(
                event = "startup_install_done",
                stage = "before_boot",
                origin = ?order.origin,
                results = ?results,
                "[install] 起動の依頼が終わりました"
            );
            let is_args = order.origin == InstallOrigin::StartupArgs;
            let deleted = if !is_args || delete_source {
                let sources = sources_to_delete(order.origin, &order.archives, &ends);
                delete_sources(order.origin, &sources)
            } else {
                Vec::new()
            };
            // 画面の途中でアプリを閉じられても次の起動で入れ直さないように、消してから出す。
            for (archive, mut notice) in ports.take_notices() {
                let result = deleted.iter().find(|(path, _)| *path == archive);
                if let (false, Some((_, result))) = (is_args, result) {
                    notice = with_source_result(notice, *result);
                }
                ports.warn_skipped(&notice.title, &notice.body);
            }
            if is_args {
                args_ends = ends;
            } else {
                initial_ends = ends;
            }
        }
        self.carried.extend(ports.take_carried());
        (initial_ends, args_ends)
    }
}

/// 起動の前の道が読むプロセスの旗（本番は `readonly::is_on` と、告知の抑止または有界の自動終了と、
/// `package::install_side`）。
#[derive(Clone)]
pub(crate) struct BeforeBootEnv {
    pub readonly: bool,
    pub alert_suppressed: bool,
    pub install_side: InstallSide,
}

/// 本物の口（`main` から 1 回）。env・記憶・exe の場所・読み取りだけの旗・告知の抑止を読み、
/// [`resolve_boot_with_env`] を本番の根の解決と選び方で呼ぶ。
pub(crate) fn resolve_boot(
    request: &BootRequest,
    startup: &mut StartupInstall,
) -> Result<areka_session::boot_config::BootResolved, areka_session::alert::AlertScene> {
    let app_profile_dir = areka_session::boot_config::default_app_profile_dir();
    let before = BeforeBootEnv {
        readonly: areka_session::readonly::is_on(),
        alert_suppressed: areka_session::alert::alerts_suppressed(),
        install_side: areka_session::package::install_side(),
    };
    resolve_boot_with_env(
        areka_session::roots::resolve_roots(&app_profile_dir),
        request,
        startup,
        before,
        &app_profile_dir,
        areka_session::boot_resolve::pick_index,
        areka_session::roots::user_root::writable_ghost,
    )
}

/// 中身（テストは根の結果・旗・選び方を差し込む）。根が決まれば起動の前の道を通し、決まらなければ
/// 入れる物があれば取り出して warn `startup_install_not_submitted`（`reason=root_missing`）を 1 件残す。どちらの後も
/// 起動の解決へ進む（根の記録と告知の場面は `resolve_boot_with` が出す）。`callghost` の相手は起動の選びへ渡さず
/// `startup` に残し、`bootghost` で選んだゴーストは求めの写しに詰めて渡す。
/// 写さずに起こす（直に指された）ゴーストが入れ先の中なら、決まった後にここで止める。
pub(crate) fn resolve_boot_with_env(
    resolved: Result<areka_session::roots::ResolvedRoots, areka_session::roots::RootError>,
    request: &BootRequest,
    startup: &mut StartupInstall,
    before: BeforeBootEnv,
    app_profile_dir: &Path,
    pick: fn(usize) -> usize,
    prepare_ghost: PrepareGhost,
) -> Result<areka_session::boot_config::BootResolved, areka_session::alert::AlertScene> {
    match &resolved {
        Ok(found) => {
            startup.call_after_boot = startup.run_before_boot(&found.roots, request, &before)
        }
        Err(_) => {
            if let Some(pending) = startup.pending.take() {
                pending.record_not_submitted("root_missing");
            }
        }
    }
    let request = BootRequest {
        package_ghost: startup.boot_ghost.take(),
        ..request.clone()
    };
    let booted = areka_session::boot_config::resolve_boot_with(
        resolved,
        &request,
        app_profile_dir,
        pick,
        prepare_ghost,
    )?;
    let (_, ghost, _, _, found, _) = &booted;
    refuse_unless_outside(
        &before.install_side,
        &found.roots,
        StoreKind::Ghost,
        &ghost.dir,
    )
    .map_err(|refused| refused.boot_scene("入れ先のゴーストは直に起こせません"))?;
    Ok(booted)
}

impl Drop for StartupInstall {
    fn drop(&mut self) {
        if let Some(pending) = self.pending.take() {
            pending.record_not_submitted("boot_stopped");
        }
    }
}

/// `main` から 1 度だけ（系の登録の後）。控えを入れた順に、窓口の記録と同じ受け皿と置換語へ置き
/// （最後の 1 本が「最後に入れた物」）、`callghost` の相手を起動の後の呼び出しへ渡し、持ち物を落とす。
/// 記憶へは書かず、ゴーストへイベントは送らない。
pub(crate) fn install(world: &mut World, mut startup: StartupInstall) {
    if let Some(folder) = startup.call_after_boot.take() {
        world.insert_resource(super::startup_call::StartupCallGhost(folder));
    }
    let carried = std::mem::take(&mut startup.carried);
    if !carried.is_empty() {
        tracing::info!(
            event = "startup_install_carried",
            count = carried.len(),
            "[install] 起動の前に入れた物の控えを起動の後へ引き継ぎます"
        );
    }
    for installed in carried {
        super::desk::place_last_installed(world, installed);
    }
}

/// 終わり方の語（記録 `startup_install_done` の `results`・並びの残りは `not_started`）。
pub(crate) fn end_word(end: Option<&ArchiveEnd>) -> &'static str {
    match end {
        Some(ArchiveEnd::Installed(_)) => "installed",
        Some(ArchiveEnd::Refused) => "refused",
        Some(ArchiveEnd::Declined) => "declined",
        Some(ArchiveEnd::Failed(_)) => "failed",
        Some(ArchiveEnd::Abandoned) => "abandoned",
        Some(ArchiveEnd::Package(package)) => package.completion().word(),
        None => "not_started",
    }
}

/// 1 本ずつ `remove_file`（フォルダは消えない・1 本の失敗でほかをやめない）。答えは書庫ごとの結果。
pub(crate) fn delete_sources(
    origin: InstallOrigin,
    archives: &[PathBuf],
) -> Vec<(PathBuf, SourceResult)> {
    let delete = |archive: &PathBuf| match std::fs::remove_file(archive) {
        Ok(()) => {
            tracing::info!(
                event = "startup_source_deleted",
                origin = ?origin,
                archive = %archive.display(),
                "[install] 入った書庫を消しました"
            );
            SourceResult::Deleted
        }
        Err(error) => {
            tracing::warn!(
                event = "startup_source_delete_failed",
                origin = ?origin,
                archive = %archive.display(),
                %error,
                "[install] 書庫を消せないので残して次へ進みます"
            );
            SourceResult::Failed
        }
    };
    archives
        .iter()
        .map(|archive| (archive.clone(), delete(archive)))
        .collect()
}

/// 純粋: 消す書庫（`initial_install.nar` は 1 つでも入れば・`--install` は全部入ったときだけ・重ねは最初の 1 つ・書いた順）。
///
/// `ends` が短い（途中でやめた）とき、終わり方の無い書庫は「まだ扱っていない」＝消さない。
pub(crate) fn sources_to_delete(
    origin: InstallOrigin,
    archives: &[PathBuf],
    ends: &[ArchiveEnd],
) -> Vec<PathBuf> {
    let key = |path: &Path| path.to_string_lossy().to_lowercase();
    let deletable = |end: &ArchiveEnd| match end.completion() {
        Completion::All => true,
        Completion::Partial => origin == InstallOrigin::InitialInstall,
        Completion::None => false,
    };
    let mut out: Vec<PathBuf> = Vec::new();
    for (index, archive) in archives.iter().enumerate() {
        let lower = key(archive);
        if out.iter().any(|done| key(done) == lower) {
            continue;
        }
        // 同じパスのどれか 1 つでも条件を満たせば、最初の綴りで 1 回だけ。
        let delete = archives
            .iter()
            .zip(ends)
            .skip(index)
            .any(|(other, end)| key(other) == lower && deletable(end));
        if delete {
            out.push(archive.clone());
        }
    }
    out
}

/// `callghost` の判断に要る事実。
pub(crate) struct CallGhostFacts<'a> {
    /// `--option callghost` が `--install` と一緒に渡された（cli が下ろした後の値）。
    pub requested: bool,
    pub readonly: bool,
    /// 起動するゴーストの指定（位置引数・`--ghost` の値・`--random` のどれか）。在れば使わない。
    pub boot_target: Option<BootTarget>,
    /// `--install` の依頼の終わり方（`initial_install.nar` の分は渡さない）。
    pub ends: &'a [ArchiveEnd],
}

/// 起動するゴーストの指定の種類（記録 `startup_callghost_skipped` の `target`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BootTarget {
    Positional,
    GhostOption,
    Random,
}

impl BootTarget {
    /// 起動の求めに値が在るか（`--ghost` が置き場に当たらなくても指定あり）。
    pub(crate) fn of(request: &BootRequest) -> Option<BootTarget> {
        if request.positional_ghost.is_some() {
            Some(BootTarget::Positional)
        } else if request.ghost.is_some() {
            Some(BootTarget::GhostOption)
        } else if request.random {
            Some(BootTarget::Random)
        } else {
            None
        }
    }

    pub(super) fn word(self) -> &'static str {
        match self {
            BootTarget::Positional => "positional",
            BootTarget::GhostOption => "ghost_option",
            BootTarget::Random => "random",
        }
    }
}

/// `callghost` の判断の答え。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CallGhost {
    /// 起動の後に呼ぶゴーストのフォルダ名（並びの最後に入ったゴーストの `place` の末尾）。
    Choose {
        folder: String,
    },
    Skip(CallGhostSkip),
    /// `callghost` が渡されていない（記録を出さない）。
    NotRequested,
}

/// 使わない理由（記録 `startup_callghost_skipped` の `reason`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CallGhostSkip {
    Readonly,
    BootTargetGiven(BootTarget),
    NoGhostInstalled,
}

impl CallGhostSkip {
    pub(crate) fn word(self) -> &'static str {
        match self {
            CallGhostSkip::Readonly => "readonly",
            CallGhostSkip::BootTargetGiven(_) => "boot_target_given",
            CallGhostSkip::NoGhostInstalled => "no_ghost_installed",
        }
    }
}

/// 純粋: `callghost` を使うか（順＝渡されていない → 読み取りだけ → 指定あり → ゴーストが無い → 選ぶ）。
pub(crate) fn judge_call_ghost(facts: &CallGhostFacts<'_>) -> CallGhost {
    if !facts.requested {
        CallGhost::NotRequested
    } else if facts.readonly {
        CallGhost::Skip(CallGhostSkip::Readonly)
    } else if let Some(target) = facts.boot_target {
        CallGhost::Skip(CallGhostSkip::BootTargetGiven(target))
    } else {
        let folder = facts.ends.iter().rev().find_map(|end| {
            let items = end.items();
            // 単体の書庫は本体（先頭）だけを見る。
            let body = match end {
                ArchiveEnd::Installed(_) => items.first(),
                _ => items.iter().rfind(|item| item.kind == "ghost"),
            };
            let ghost = body.filter(|item| item.kind == "ghost")?;
            Path::new(&ghost.place)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        });
        match folder {
            Some(folder) => CallGhost::Choose { folder },
            None => CallGhost::Skip(CallGhostSkip::NoGhostInstalled),
        }
    }
}

/// 起動の途中の `callghost` の判断（[`judge_call_ghost`]）。答えを info で 1 件残す（`NotRequested` は残さない）。
fn decide_call_ghost(facts: &CallGhostFacts<'_>) -> CallGhost {
    let answer = judge_call_ghost(facts);
    match &answer {
        CallGhost::Choose { folder } => tracing::info!(
            event = "startup_callghost_chosen",
            folder = %folder,
            origin = ?InstallOrigin::StartupArgs,
            "[install] 最後に入ったゴーストを起動の後に呼ぶゴーストに選びました"
        ),
        CallGhost::Skip(reason) => {
            let target = match reason {
                CallGhostSkip::BootTargetGiven(target) => Some(target.word()),
                _ => None,
            };
            tracing::info!(
                event = "startup_callghost_skipped",
                reason = reason.word(),
                target,
                "[install] callghost を使いません"
            )
        }
        CallGhost::NotRequested => {}
    }
    answer
}

#[cfg(test)]
#[path = "startup_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "startup_flow_tests.rs"]
mod flow_tests;

#[cfg(test)]
#[path = "startup_package_tests.rs"]
mod package_tests;

#[cfg(test)]
#[path = "startup_handover_tests.rs"]
mod handover_tests;
