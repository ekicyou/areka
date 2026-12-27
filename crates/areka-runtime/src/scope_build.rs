//! 1 スコープぶんの資産・採寸・配置の値・位置の記憶を背景のスレッドで作る。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use areka_emo_atlas::{AlphaParams, WicDecoderArm};
use areka_emo_compose::{BoxName, ComposeMode};
use areka_emo_present::BalloonLoadError;
use areka_emo_present::balloon_marker::MarkerPair;
use areka_emo_present::shell_target::ShellTarget;
use areka_parsers::balloon::{WindowPosition, WindowPositionRaw};
use areka_placement::measure::measure_scope_in_tables;
use areka_placement::persist::load_restored_state;
use areka_placement::resolver::ScopeInput;
use areka_placement::{AuthorDpi, DefaultSurfaces, PlacementError, load_scope_windowpositions};
use areka_seriko::AnimationTable;
use areka_sylphya::PersistKey;
use dola::cue::ActorKey;
use tracing::{error, warn};
use wintf::ecs::world::TickWaker;

use super::BootWiringError;
use super::assets::{
    BalloonScopeAssets, ScopeAssets, build_balloon_assets, first_surfaces_recorded,
    initial_surface_id,
};
use super::shell_box_assets::resolve_box_markers;
use super::switch_assets::spawn_build_worker;

/// 起動か切り替えで読み込んだシェルを残した、面の表の元。
///
/// 鍵を持つのは背景のスレッドが面の表を組むあいだだけ（絵は読み込みのときに焼いた共有のもの）。
#[derive(Clone)]
pub struct ShellWorldSource {
    pub target: Arc<Mutex<ShellTarget>>,
    pub shell_dir: PathBuf,
}

impl ShellWorldSource {
    pub fn new(target: ShellTarget, shell_dir: PathBuf) -> Self {
        Self {
            target: Arc::new(Mutex::new(target)),
            shell_dir,
        }
    }
}

/// 1 スコープぶんの組み立ての依頼。
pub struct ScopeBuildRequest {
    pub scope: u32,
    pub shell: ShellWorldSource,
    pub default_surfaces: DefaultSurfaces,
    /// 依頼の時に窓が在るスコープ（合成シェルで測れないときの代わりの大きさを探す）。
    pub open_scopes: Vec<usize>,
    pub ghost_root: PathBuf,
    pub balloon_root: PathBuf,
    pub author_dpi: AuthorDpi,
    pub compose_mode: ComposeMode,
}

/// 1 スコープぶんの組み立ての結果。
pub struct ScopeBuilt {
    pub scope: u32,
    pub shell: ScopeAssets,
    pub balloon: BalloonScopeAssets,
    pub balloon_table: AnimationTable,
    pub box_markers: BTreeMap<BoxName, MarkerPair>,
    /// 倍率を掛ける前の元の大きさ。
    pub sizes: ScopeInput,
    pub windowposition: Option<(WindowPosition, WindowPositionRaw)>,
    pub restored: Vec<(PersistKey, String)>,
}

/// 1 スコープぶんの組み立ての失敗。
#[derive(Debug, thiserror::Error)]
pub enum ScopeBuildError {
    #[error(transparent)]
    Assets(#[from] BootWiringError),
    #[error(transparent)]
    Placement(#[from] PlacementError),
}

/// 組み立ての差し替え口（本番は [`spawn_scope_build`]・テストは手元で作った結果を返す）。
pub type ScopeBuilder =
    Box<dyn Fn(ScopeBuildRequest) -> Receiver<Result<ScopeBuilt, ScopeBuildError>>>;

/// 本番の組み立て口。
pub fn production_scope_builder() -> ScopeBuilder {
    Box::new(spawn_scope_build)
}

/// 背景のスレッドを 1 本起こして組み立て、結果を送った後に起床の旗を立てる。
pub fn spawn_scope_build(
    request: ScopeBuildRequest,
) -> Receiver<Result<ScopeBuilt, ScopeBuildError>> {
    spawn_build_worker(
        "areka-scope-build",
        "scope_build_failed",
        move || build_scope(&request),
        || TickWaker::new().wake(),
    )
}

/// 背景のスレッドが走らせる本体（COM 初期化済みのスレッドで呼ぶ）。失敗は `error!` を 1 件残す。
pub(crate) fn build_scope(request: &ScopeBuildRequest) -> Result<ScopeBuilt, ScopeBuildError> {
    let result = build_scope_inner(request);
    if let Err(err) = &result {
        error!(
            event = "scope_build_failed",
            scope = request.scope,
            ghost_root = %request.ghost_root.display(),
            balloon_root = %request.balloon_root.display(),
            error = %err,
            "scope_build: スコープの窓の材料を作れなかった"
        );
    }
    result
}

fn build_scope_inner(request: &ScopeBuildRequest) -> Result<ScopeBuilt, ScopeBuildError> {
    let scope = request.scope;
    let decoder = WicDecoderArm::new().map_err(BootWiringError::Decoder)?;
    let (emo_world, atlas, boxes, alpha, asset_space) = {
        let target = request
            .shell
            .target
            .lock()
            .unwrap_or_else(|poisoned| {
                warn!(
                    event = "scope_build_lock_poisoned",
                    scope,
                    "scope_build: シェルの面の表の元の錠が毒されている（握った側が倒れた）——中身をそのまま使う"
                );
                poisoned.into_inner()
            });
        (
            target.build_world(),
            target.atlas().clone(),
            target.boxes().clone(),
            AlphaParams {
                use_self_alpha: target.use_self_alpha(),
            },
            target.asset_space(),
        )
    };
    let box_markers = resolve_box_markers(
        &boxes,
        &[scope],
        &request.shell.shell_dir,
        &decoder,
        alpha,
        asset_space,
    )
    .remove(&ActorKey::from(scope.to_string()))
    .unwrap_or_default();
    let candidates = first_surfaces_recorded(
        scope,
        &emo_world,
        &request.default_surfaces,
        &mut Default::default(),
    );
    let shell = ScopeAssets {
        scope,
        emo_world,
        atlas,
        initial_surface_id: initial_surface_id(scope, &candidates, &request.default_surfaces),
    };

    let mut balloon_assets = build_balloon_assets(
        &request.balloon_root,
        &[scope],
        request.author_dpi.balloon,
        request.compose_mode,
        &decoder,
    )?;
    let (Some(balloon), Some(balloon_table)) = (
        balloon_assets.balloons.pop(),
        balloon_assets.loop_tables.remove(&scope),
    ) else {
        return Err(BootWiringError::Balloon(BalloonLoadError::NoFace0 {
            path: request.balloon_root.clone(),
            scope,
        })
        .into());
    };

    let sizes = measure_scope_in_tables(
        scope as usize,
        (&shell.emo_world, &shell.atlas),
        (&balloon.emo_world, &balloon.atlas),
        &request.default_surfaces,
        &request.open_scopes,
    )?;
    let windowposition = load_scope_windowpositions(&request.balloon_root, &[scope as usize])
        .remove(&(scope as usize));
    let restored = load_restored_state(&request.ghost_root);

    Ok(ScopeBuilt {
        scope,
        shell,
        balloon,
        balloon_table,
        box_markers,
        sizes,
        windowposition,
        restored,
    })
}

#[cfg(test)]
#[path = "scope_build_tests.rs"]
mod tests;
