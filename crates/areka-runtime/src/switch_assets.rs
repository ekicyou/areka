//! 新しいシェル・バルーンの資産を背景のスレッドで作る部品と、荷物の置き場。
//!
//! 受理ごとに [`spawn_switch_build`] が `std::thread` を 1 本起こし、COM（MTA）の上で WIC を使って
//! 資産を作り、結果を線で UI へ返す。読み込みと復号はすべてこのスレッドで済ませ、UI は結果を
//! 受け取るだけにする（画面を進める処理の外）。失敗は差し替えの前に決まり、元の表示は
//! そのまま残る。
//!
//! - 失敗はスレッドの中でも `error!`（`event = "switch_assets_failed"`）を 1 件残し、
//!   [`SwitchBuildError`] を線で返す。
//! - スレッドが倒れたら送り手が落ちるので、受け手は切断を見る（UI が `worker_gone` として記録する）。
//! - 作り直しは受理ごと（`EmoWorld` は複製できない）。
//!
//! 荷物 [`SwapPayload`] と置き場 [`SwapSlot`] は、UI が置いてから seriko へ差し替えを頼み、
//! seriko のスレッドの表示の橋渡しが合図の世代と突き合わせて取り出すための器である。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use areka_actor::ReplySender;
use areka_emo_atlas::{AtlasTable, WicDecoderArm};
use areka_emo_compose::{EmoWorld, SurfaceRenumber};
use areka_emo_present::PresentOutcome;
use areka_emo_present::presenter::NativeExtent;
use areka_ghost::BasewareRoots;
use areka_seriko::DefaultBinds;
use areka_sylphya::PersistKey;
use tracing::{debug, error, info, warn};
use wintf::ecs::world::TickWaker;

use super::BootWiringError;
use super::assets::{BalloonAssets, ShellAssets, build_balloon_assets, build_shell_assets};
use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use crate::shell_locator::boot_locator;
/// 合成の色空間（切り替えの依頼が運ぶ値・emo-compose を直に持たない層が名指す）。
pub use areka_emo_compose::ComposeMode;
use areka_placement::PlacementError;
use areka_placement::descript_window_keys::read_default_surfaces;
use areka_placement::load_scope_windowpositions;
use areka_placement::measure::{measure_balloon_native, measure_char_native};
use areka_placement::persist::load_restored_state;
use areka_placement::reseed::BalloonPlacementInputs;
use areka_placement::scope_set::declared_scopes;
use areka_placement::source::{
    DescriptSource, load_balloon_author_dpi, load_descript_source_for_shell,
};

/// 背景の資産づくりの依頼（受理のとき 1 回）。
pub enum SwitchBuildRequest {
    /// シェル: ゴーストの根と、`shell/` の下のフォルダ名（目録に在る名前だけを渡す＝
    /// `resolve_with_shell` は名前を検査しない）、走っているバルーンのフォルダ（配置の値の
    /// `windowposition` と作者の DPI をここで読む）、走っているゴーストの合成の色空間、
    /// 依頼の時点の窓のスコープの列、合成シェルが借りる相手を探す根の並び。
    Shell {
        ghost_root: PathBuf,
        folder: String,
        balloon_dir: PathBuf,
        compose_mode: ComposeMode,
        scopes: Vec<u32>,
        roots: BasewareRoots,
    },
    /// バルーン: バルーンのフォルダと、走っているゴーストの合成の色空間、依頼の時点の窓のスコープの列。
    Balloon {
        dir: PathBuf,
        compose_mode: ComposeMode,
        scopes: Vec<u32>,
    },
}

impl SwitchBuildRequest {
    /// 記録用の種別の語。
    fn kind(&self) -> &'static str {
        match self {
            Self::Shell { .. } => "shell",
            Self::Balloon { .. } => "balloon",
        }
    }

    /// 記録用の依頼の先。
    fn target(&self) -> String {
        match self {
            Self::Shell {
                ghost_root, folder, ..
            } => ghost_root.join("shell").join(folder).display().to_string(),
            Self::Balloon { dir, .. } => dir.display().to_string(),
        }
    }
}

/// 背景の資産づくりの結果（線で UI へ返す）。
pub enum SwapBuilt {
    /// シェル: scope ごとの `EmoWorld`・アトラス・作者の DPI（新しいシェルの `seriko.dpi`）と
    /// 別名表・静的な着せ替え・着せ替えの名前表・アニメ表（[`ShellAssets`]）、配置の値
    /// （新しいシェルの `descript.txt`）、走っているバルーンの配置の値、位置の記憶（読むだけ）、
    /// 新しい descript から導いたスコープの集まり、起動と同じ面で測った元の大きさ。
    Shell {
        assets: ShellAssets,
        source: DescriptSource,
        balloon: BalloonPlacementInputs,
        restored: Vec<(PersistKey, String)>,
        declared: BTreeSet<usize>,
        natives: SwapNatives,
    },
    /// バルーン: 依頼の列の scope ごとの `EmoWorld`・アトラス・文字の模型・背景色・アニメ表、作者の DPI（新しいバルーンの `dpi`）（[`BalloonAssets`]）、面 0 の元の大きさ。
    Balloon {
        assets: BalloonAssets,
        natives: SwapNatives,
    },
}

impl SwapBuilt {
    /// 走っているシェルの既定 `running` の借り口の表から、番号の引き継ぎの表を作って箱の束に入れる。
    pub(crate) fn carry_numbers_from(&mut self, running: &DefaultBinds) {
        if let Self::Shell { assets, .. } = self {
            assets.boxes.renumber =
                SurfaceRenumber::between(running.lenders(), assets.static_binds.lenders());
        }
    }
}

/// 差し替える側の絵を起動と同じ面で測った、スコープごとの元の大きさ（測れなかったスコープは無い）。
pub type SwapNatives = BTreeMap<usize, NativeExtent>;

/// 背景の資産づくり・配置の値の読み・シェルの絵の復号の失敗。
#[derive(Debug, thiserror::Error)]
pub enum SwitchBuildError {
    /// 資産づくり（読めない・解釈できない・復号できない）の失敗。
    #[error(transparent)]
    Assets(#[from] BootWiringError),
    /// 配置の値（シェルの `descript.txt`）の読みの失敗。
    #[error(transparent)]
    Placement(#[from] PlacementError),
    /// 新しいシェルの絵が復号できない（起動は読み飛ばして続けるが、切替では元の表示のまま
    /// 失敗として返す。`BootWiringError` には足さない）。
    #[error("シェルの絵が復号できない: {shell_dir} {failures:?}")]
    ShellUndecodable {
        /// 新しいシェルのフォルダ。
        shell_dir: PathBuf,
        /// 焼く段で落ちた絵の理由（`ShellAssets::bake_failures`）。
        failures: Vec<String>,
    },
}

/// 差し替えの荷物（UI が置き場へ置き、表示の橋渡しが合図の世代と突き合わせて取り出す）。
pub struct SwapPayload {
    /// 差し替えの世代（合図 `Rebased` の `epoch` と結ぶ）。
    pub epoch: u64,
    /// scope ごとの新しい `EmoWorld`・アトラス・作者の DPI。
    pub targets: Vec<(u32, EmoWorld, AtlasTable, u16)>,
    /// scope ごとの置き換えの返信の送り手。
    pub replies: Vec<(u32, ReplySender<PresentOutcome>)>,
}

/// 荷物を 1 つ置く共有の置き場（鍵を持つのは置くときと取り出すときの一瞬だけ）。
pub type SwapSlot = Arc<Mutex<Option<SwapPayload>>>;

/// 受理ごとに背景のスレッドを 1 本起こして資産を作り、結果を 1 件だけ送る線の受け手を返す。
///
/// 受け手が切断を見たら、スレッドが倒れた（送り手が落ちた）ことを意味する。
pub fn spawn_switch_build(
    request: SwitchBuildRequest,
) -> Receiver<Result<SwapBuilt, SwitchBuildError>> {
    spawn_build_worker(
        "areka-switch-assets",
        "switch_assets_failed",
        move || build_swap(&request),
        || TickWaker::new().wake(),
    )
}

/// `build` を COM（MTA）を初期化した新しいスレッドで走らせ、結果を線で返す。送れたら `after_send` を呼ぶ。
///
/// テストが倒れるスレッドを注入できるように、本体を引数で受ける。
pub(crate) fn spawn_build_worker<T, F, A>(
    thread: &'static str,
    failed_event: &'static str,
    build: F,
    after_send: A,
) -> Receiver<T>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
    A: FnOnce() + Send + 'static,
{
    let (tx, rx) = mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name(thread.to_string())
        .spawn(move || {
            // SAFETY: このスレッドで最初の COM 初期化（MTA・WIC のデコーダの前提）。失敗すれば
            // デコーダが作れず、資産づくりの失敗として記録と `Err` が線で返る。
            let com = unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32) };
            let result = build();
            if tx.send(result).is_ok() {
                after_send();
            } else {
                debug!(
                    event = "build_result_discarded",
                    thread, "build worker: 受け手が先に消えたので作った資産を捨てる（取りやめ）"
                );
            }
            if com.is_ok() {
                // SAFETY: 上の初期化が成功したときだけ対にして解く（デコーダは `build` の中で落ち済み）。
                unsafe { CoUninitialize() };
            }
        });
    if let Err(err) = spawned {
        // 送り手はクロージャと一緒に落ちているので、受け手は切断を見る。
        error!(
            event = failed_event,
            reason = "spawn",
            thread,
            error = %err,
            "build worker: 資産づくりのスレッドを起こせなかった"
        );
    }
    rx
}

/// 背景のスレッドが走らせる本体（COM 初期化済みのスレッドで呼ぶ）。
///
/// 失敗は `error!`（`event = "switch_assets_failed"`）を 1 件残して返す。
pub(crate) fn build_swap(request: &SwitchBuildRequest) -> Result<SwapBuilt, SwitchBuildError> {
    let started = Instant::now();
    let result = match request {
        SwitchBuildRequest::Shell {
            ghost_root,
            folder,
            balloon_dir,
            compose_mode,
            scopes,
            roots,
        } => build_shell(
            ghost_root,
            folder,
            balloon_dir,
            *compose_mode,
            scopes,
            roots,
        ),
        SwitchBuildRequest::Balloon {
            dir,
            compose_mode,
            scopes,
        } => build_balloon(dir, *compose_mode, scopes),
    };
    match &result {
        Ok(_) => info!(
            event = "switch_assets_built",
            kind = request.kind(),
            target = %request.target(),
            elapsed_ms = started.elapsed().as_millis() as u64,
            "switch_assets: 差し替えの資産を作った"
        ),
        Err(err) => error!(
            event = "switch_assets_failed",
            kind = request.kind(),
            target = %request.target(),
            error = %err,
            "switch_assets: 差し替えの資産づくりに失敗（元の表示のまま）"
        ),
    }
    result
}

/// シェル: 配置の値 → 資産（作者の DPI は新しいシェルの `seriko.dpi`）→ 走っているバルーンの
/// 配置の値（`windowposition`・作者の DPI。UI スレッドで読まないためここで読む）→ 位置の記憶
/// （読むだけ）。資産を作るのは、新しい descript の集まりかつ `requested` のスコープだけ。
fn build_shell(
    ghost_root: &Path,
    folder: &str,
    balloon_dir: &Path,
    compose_mode: ComposeMode,
    requested: &[u32],
    roots: &BasewareRoots,
) -> Result<SwapBuilt, SwitchBuildError> {
    let source = load_descript_source_for_shell(ghost_root, Some(folder))?;
    let declared = declared_scopes(&source.ghost_kv, &source.shell_kv);
    let scopes: Vec<u32> = requested
        .iter()
        .copied()
        .filter(|&scope| declared.contains(&(scope as usize)))
        .collect();
    let scopes = scopes.as_slice();
    let decoder = WicDecoderArm::new().map_err(BootWiringError::Decoder)?;
    // 既定の面はゴーストの descript から起動と同じ関数で読み直す（同じファイルなので値も同じ）。
    let default_surfaces = read_default_surfaces(&source.ghost_kv);
    let assets = build_shell_assets(
        ghost_root,
        Some(folder),
        boot_locator(Some(roots.clone())).as_ref(),
        scopes,
        source.shell_author_dpi(),
        &default_surfaces,
        compose_mode,
        &decoder,
    )?;
    // 起動は落ちた絵を読み飛ばして続けるが、切替では空の窓へ差し替えず元の表示のまま失敗にする。
    if !assets.bake_failures.is_empty() {
        return Err(SwitchBuildError::ShellUndecodable {
            shell_dir: source.shell_dir.clone(),
            failures: assets.bake_failures,
        });
    }
    let scope_ids: Vec<usize> = scopes.iter().map(|&scope| scope as usize).collect();
    let balloon = BalloonPlacementInputs {
        author_dpi: load_balloon_author_dpi(balloon_dir),
        windowpositions: load_scope_windowpositions(balloon_dir, &scope_ids),
    };
    let restored = load_restored_state(ghost_root);
    let natives = keep_measured(
        "shell",
        assets.shells.iter().map(|s| {
            let scope = s.scope as usize;
            let native = measure_char_native(scope, (&s.emo_world, &s.atlas), &default_surfaces);
            (scope, native)
        }),
    );
    Ok(SwapBuilt::Shell {
        assets,
        source,
        balloon,
        restored,
        declared,
        natives,
    })
}

/// バルーン: 資産（作者の DPI は新しいバルーンの `dpi`・合成の色空間は走っているゴーストの値）。
fn build_balloon(
    dir: &Path,
    compose_mode: ComposeMode,
    scopes: &[u32],
) -> Result<SwapBuilt, SwitchBuildError> {
    let decoder = WicDecoderArm::new().map_err(BootWiringError::Decoder)?;
    let assets = build_balloon_assets(
        dir,
        scopes,
        load_balloon_author_dpi(dir),
        compose_mode,
        &decoder,
    )?;
    let natives = keep_measured(
        "balloon",
        assets.balloons.iter().map(|b| {
            let native = measure_balloon_native((&b.emo_world, &b.atlas));
            (b.scope as usize, native)
        }),
    );
    Ok(SwapBuilt::Balloon { assets, natives })
}

/// 測れたスコープだけを残す。測れなかったスコープは記録し、後始末が窓の元の大きさで代える。
fn keep_measured(
    kind: &'static str,
    measured: impl Iterator<Item = (usize, Result<NativeExtent, String>)>,
) -> SwapNatives {
    measured
        .filter_map(|(scope, native)| match native {
            Ok(native) => Some((scope, native)),
            Err(reason) => {
                warn!(
                    event = "swap_measure_failed",
                    kind,
                    scope,
                    reason = %reason,
                    "switch_assets: 差し替える絵を測れなかった（標準の位置の材料は窓の元の大きさで代える）"
                );
                None
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "switch_assets_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "switch_assets_composite_tests.rs"]
mod composite_tests;

#[cfg(test)]
#[path = "switch_assets_reset_balloon_pos_tests.rs"]
mod reset_balloon_pos_tests;
