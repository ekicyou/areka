//! オフラインの書き出し（`--offline-dump`）の走り。
//!
//! ゴーストを起こさず、窓も出さずに、指定のシェルの面を PNG のファイルへ書き出し、その間の
//! 記録を CSV に残して終了コードを返す。areka の記憶・置き場・MCP・窓の部品は呼ばない。例外は合成シェルで、
//! 借りる相手を探す根の並びとエイリアスだけを、読み取りだけの旗を立ててから読む。
//!
//! 順番: 始めの info → ゴーストの名前 → 写しの窓を開ける → スコープ →
//! `--dump-shell` → シェルの解決 → COM → シェルの読み込み → 面の段 → 写しの窓を閉じる →
//! 終了コード → CSV → 終わりの info。途中の失敗はどれも窓を閉じる段へ流れる。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx};
use areka_emo_atlas::{AnimationLimits, WicDecoderArm};
use areka_emo_compose::{EmoWorld, shell_bounds};
use areka_emo_present::shell_locator::{LoadMode, ShellSource};
use areka_emo_present::shell_target::load_shell_target_from;
use areka_emo_present::{OffscreenRenderer, ShellTarget};
use areka_ghost::BasewareRoots;
use areka_parsers::charset::DefaultEncoding;
use areka_parsers::package::{BindGroupDefaults, read_ghost_names, resolve_with_shell};
use areka_seriko::{AnimationTable, BindResolver, DefaultBinds, ScopeStates};
use dola::cue::ActorKey;

use crate::cli::OfflineDumpRequest;
use areka_runtime::shell_balloon_resolve::{find_by_name_or_folder, shell_candidates};
use areka_runtime::shell_locator::RootsShellLocator;
use areka_session::{boot_config, log_history, readonly, roots};

/// `--dump-bind` の読みと、スコープの着せ替えへの当て方。
mod bind_spec;
/// 面 1 つを時点 T まで進めて組み、シェル全体の下地に置いて PNG のファイルにする。
mod render;
/// 写した記録から CSV の中身・終了コード・CSV のファイルを作る。
mod report;
/// `--dump-surface-list` の読みと、シェルの面の番号への展開。
mod surface_list;

/// 面の段の結果（終わりの info に使う）。
#[derive(Debug, Default, Clone, Copy)]
struct DumpTally {
    written: usize,
    failed: usize,
}

/// 読み込んだシェル（面の段へ 1 度だけ渡す）。
struct LoadedShell {
    /// 選んだシェルの descript.txt の着せ替えの読み（既定の組と名前の表の元）。
    bindgroups: BindGroupDefaults,
    target: ShellTarget,
    /// 読み込みで組んだ面の表（`take_world` で 1 度だけ受け取る）。
    world: EmoWorld,
}

/// オフラインの書き出しを 1 回走らせ、終了コード（0・1・2）を返す。
pub(crate) fn run(req: &OfflineDumpRequest) -> i32 {
    tracing::info!(
        event = "offline_dump_started",
        ghost = ?req.ghost_dir,
        shell = ?req.shell,
        scope = ?req.scope,
        surfaces = ?req.surface_list,
        output_dir = ?req.output_dir,
        error_log = ?req.error_log,
        "[offline_dump] 書き出しを始めます"
    );
    // ゴーストの読み込みの失敗は窓を開けずに 0（CSV も作らない）。
    let (code, tally, worst) = match read_ghost(req.ghost_dir.as_deref()) {
        Some((root, ghost_name)) => dump(req, &root, &ghost_name),
        None => (0, DumpTally::default(), None),
    };
    tracing::info!(
        event = "offline_dump_finished",
        written = tally.written,
        failed = tally.failed,
        worst = worst.unwrap_or("none"),
        exit_code = code,
        "[offline_dump] 書き出しを終えました"
    );
    code
}

/// 写しの窓を開けてからの段（窓は必ずここで閉じる）。終了コード・面の数・最も重いレベルを返す。
fn dump(
    req: &OfflineDumpRequest,
    root: &Path,
    ghost_name: &str,
) -> (i32, DumpTally, Option<&'static str>) {
    log_history::capture_begin();
    let scope = read_scope(req.scope.as_deref());
    let tally = match load_shell(root, req.shell.as_deref()) {
        Some(shell) => surface_stage(req, scope, shell),
        None => DumpTally::default(),
    };
    let records = log_history::capture_finish();
    let code = report::exit_code(&records);
    if let Some(raw) = req.error_log.as_deref() {
        match std::path::absolute(raw) {
            // 書けなければ write_csv が error! を出す（終了コードは変えない）。
            Ok(path) => {
                let _ = report::write_csv(&path, ghost_name, &records);
            }
            Err(e) => tracing::error!(
                event = "offline_dump_error_log_write_failed",
                path = raw,
                error = %e,
                "[offline_dump] --dump-error-log のパスを読めませんでした"
            ),
        }
    }
    (code, tally, report::worst(&records))
}

/// ゴーストのフォルダを今のフォルダから絶対にし、descript.txt の `name` を読む（無ければ空）。
/// 値なし・読めないときは error! を出して None。
fn read_ghost(raw: Option<&str>) -> Option<(PathBuf, String)> {
    let Some(raw) = raw else {
        tracing::error!(
            event = "offline_dump_ghost_missing_value",
            "[offline_dump] --offline-dump にゴーストのフォルダが渡されていません"
        );
        return None;
    };
    let fail = |error: &dyn std::fmt::Debug| {
        tracing::error!(
            event = "offline_dump_ghost_unreadable",
            ghost = raw,
            error = ?error,
            "[offline_dump] ゴーストを読めませんでした"
        );
    };
    let root = std::path::absolute(raw).inspect_err(|e| fail(e)).ok()?;
    let names = read_ghost_names(&root, DefaultEncoding::Ansi)
        .inspect_err(|e| fail(e))
        .ok()?;
    Some((root, names.name.unwrap_or_default()))
}

/// `--dump-scope` の値。無ければ 0、0 以上の整数として読めなければ 0 と warn!。
fn read_scope(raw: Option<&str>) -> u32 {
    let Some(raw) = raw else { return 0 };
    raw.parse().unwrap_or_else(|_| {
        tracing::warn!(
            event = "offline_dump_scope_unreadable",
            value = raw,
            "[offline_dump] --dump-scope を 0 以上の整数として読めないのでスコープ 0 で書き出します"
        );
        0
    })
}

/// `--dump-shell` を探してシェルを解決し、COM（MTA）を初期化して読み込む。
/// 見つからない・フォルダが無い・COM の失敗は error! を出して None、読み込みの失敗は下の層の
/// error! だけで None（1 つの誤りは 1 行）。
fn load_shell(root: &Path, want: Option<&str>) -> Option<LoadedShell> {
    // 値なしは既定のシェル（利用者の記憶は読まない）。random・lastinstalled はただの名前。
    let folder = match want {
        None => None,
        Some(want) => {
            let candidates = shell_candidates(root);
            let Some(hit) = find_by_name_or_folder(&candidates, want) else {
                tracing::error!(
                    event = "offline_dump_shell_missing",
                    shell = want,
                    "[offline_dump] --dump-shell のシェルが見つからないので面を書き出しません"
                );
                return None;
            };
            Some(hit.folder.clone())
        }
    };
    let model = resolve_with_shell(root, DefaultEncoding::Ansi, folder.as_deref())
        .inspect_err(|e| {
            tracing::error!(
                event = "offline_dump_shell_unreadable",
                error = ?e,
                "[offline_dump] シェルを読めませんでした"
            );
        })
        .ok()?;
    // SAFETY: このスレッドの COM 初期化（MTA・WIC のデコーダの前提）。既に MTA なら S_FALSE で続ける。
    // プロセスはすぐ終わるので対の解除は呼ばない。
    let decoder = unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32) }
        .ok()
        .and_then(|()| WicDecoderArm::new())
        .inspect_err(|e| {
            tracing::error!(
                event = "offline_dump_com_failed",
                error = %e,
                "[offline_dump] COM（MTA）と画像のデコーダを用意できませんでした"
            );
        })
        .ok()?;
    // 根は、合成シェルの読み込みが相手を探すときにだけ求まる。
    let ghost_dir = root.to_path_buf();
    let source = ShellSource {
        dir: &model.shell.dir,
        ghost_dir: root,
        locator: &RootsShellLocator::new(move || lender_roots(&ghost_dir)),
    };
    // 失敗は load_shell_target_from 自身が error! を出す。
    let mode = LoadMode::Display(AnimationLimits::current());
    let mut target = load_shell_target_from(&source, &decoder, mode).ok()?;
    target.set_compose_mode(areka_runtime::assets::read_ghost_compose_mode(root));
    let world = target.take_world();
    tracing::info!(
        event = "offline_dump_shell_loaded",
        shell_dir = %model.shell.dir.display(),
        surfaces = world.surface_ids().count(),
        "[offline_dump] シェルを読みました"
    );
    Some(LoadedShell {
        bindgroups: model.bindgroups,
        target,
        world,
    })
}

/// 合成シェルの相手を探す根の並び。旗を先に立てるので、利用者のフォルダは作らず、記憶も写さない。
/// 決まらなければ `warn!` を 1 行残し、ゴーストのフォルダの 2 つ上を根にする。
fn lender_roots(ghost_dir: &Path) -> BasewareRoots {
    readonly::engage(true);
    match roots::resolve_roots(&boot_config::default_app_profile_dir()) {
        Ok(found) => {
            tracing::info!(
                event = "offline_dump_roots_resolved",
                roots = ?found.status,
                skipped = ?found.skipped,
                memory_fell_back = found.memory_fell_back,
                "[offline_dump] 借りる相手を探す根を決めました"
            );
            found.roots
        }
        Err(error) => {
            let above = ghost_dir.ancestors().nth(2).unwrap_or(ghost_dir);
            tracing::warn!(
                event = "offline_dump_roots_undecided",
                error = ?error,
                root = %above.display(),
                "[offline_dump] 根の並びが決まらないので、ゴーストのフォルダの 2 つ上で借りる相手を探します"
            );
            BasewareRoots::single(above.to_path_buf())
        }
    }
}

/// 面の段。シェルを読めた走りで、写しの窓を閉じる前に 1 度だけ呼ぶ。面の指定が無ければ表と下地を
/// 作るだけで閉じる（`--dump-bind` も読まない）。着せ替えは画面と同じ決め方のそのスコープの初めの組に
/// `--dump-bind` を当てたもの（利用者の記憶は読まない）。失敗した面は飛ばす。
fn surface_stage(req: &OfflineDumpRequest, scope: u32, shell: LoadedShell) -> DumpTally {
    let LoadedShell {
        bindgroups,
        target,
        world,
    } = shell;
    // 表と下地は面の指定の有無に関わらず 1 度だけ作る（表の warn を CSV に残すため）。
    let table = AnimationTable::from_world(&world);
    let canvas = render::Canvas::from_bounds(shell_bounds(&world, target.atlas()));
    let Some(list) = req.surface_list.as_deref() else {
        return DumpTally::default();
    };

    // 既定と指定の両方に、借り口の名前と鍵を足す（借り口の無いシェルでは空の表）。
    let lenders = world.lenders();
    let resolver = BindResolver::with_lenders(&bindgroups, lenders.clone());
    let mut states = ScopeStates::new(DefaultBinds::with_lenders(&bindgroups, lenders.clone()));
    if let Some(raw) = req.bind.as_deref() {
        let specs = bind_spec::read_bind_specs(raw);
        bind_spec::apply_bind_specs(&specs, scope, &resolver, &mut states);
    }
    let binds = states
        .current_binds(&ActorKey::from(scope.to_string().as_str()))
        .clone();

    let existing: BTreeSet<u32> = world.surface_ids().collect();
    let surfaces = surface_list::read_surface_list(list).resolve(&existing);
    if canvas.exceeds_limit() {
        tracing::error!(
            event = "offline_dump_canvas_too_large",
            width = canvas.width,
            height = canvas.height,
            max = render::MAX_CANVAS_SIDE,
            "[offline_dump] シェル全体の下地が大きすぎるので面を書き出しません"
        );
        return DumpTally {
            written: 0,
            failed: surfaces.len(),
        };
    }
    let output_dir = match std::path::absolute(req.output_dir.as_deref().unwrap_or(".")) {
        Ok(dir) => dir,
        Err(e) => {
            tracing::error!(
                event = "offline_dump_output_dir_unreadable",
                output_dir = ?req.output_dir,
                error = %e,
                "[offline_dump] --dump-output-dir のパスを読めないので面を書き出しません"
            );
            return DumpTally {
                written: 0,
                failed: surfaces.len(),
            };
        }
    };
    // 値なしは既定の頭の文字列（png_path は空の頭の文字列で `0.png` を返すため）。
    let prefix = req
        .output_prefix
        .as_deref()
        .unwrap_or(render::DEFAULT_PREFIX);

    // 装置を作れなければ hardware() が error を出しているので、ここは info だけ。
    let Ok(mut renderer) = OffscreenRenderer::hardware() else {
        tracing::info!(
            event = "offline_dump_renderer_unavailable",
            "[offline_dump] 描き手を作れないので面を書き出しません"
        );
        return DumpTally {
            written: 0,
            failed: surfaces.len(),
        };
    };
    let mut tally = DumpTally::default();
    for surface_id in surfaces {
        let written = render::write_surface(
            &mut renderer,
            &world,
            target.atlas(),
            &table,
            &binds,
            scope,
            surface_id,
            &canvas,
            &output_dir,
            prefix,
        );
        match written {
            Ok(_) => tally.written += 1,
            Err(_) => tally.failed += 1,
        }
    }
    tally
}

/// 検体のゴーストを `target\` の下に組む部品（試験専用）。
#[cfg(test)]
mod offline_dump_test_support;

#[cfg(test)]
#[path = "offline_dump_tests.rs"]
mod offline_dump_tests;

#[cfg(test)]
#[path = "offline_dump_compose_tests.rs"]
mod offline_dump_compose_tests;

#[cfg(test)]
#[path = "offline_dump_composite_tests.rs"]
mod offline_dump_composite_tests;
