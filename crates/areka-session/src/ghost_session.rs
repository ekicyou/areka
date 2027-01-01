//! 起こし直しの単位。
//!
//! ゴーストを 1 体起こす手順を、**プロセスに 1 回**のもの（系の登録）と**ゴーストごと**のもの
//! （状態の載せ替え）に分けて置く。系はどれも状態（`NonSend`／`Resource`）が無ければ無操作で
//! 戻るので、登録を先に 1 度だけ済ませ、状態は後から入れ替えても系は新しい状態を見る。
//! 各結線（`wire_*`）は状態の挿入だけを行い、系を登録しない。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use areka_kanade::{BootOrigin, KanadeNotice};
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_runtime::shell_locator::boot_locator;
use bevy_ecs::schedule::Schedules;
use bevy_ecs::world::World;
use wintf::ecs::FrameFinalize;
use wintf::ecs::widget::bitmap_source::{BoxedCommand, CommandSender, WintfTaskPool};

use crate::app_exit;
use crate::boot_config::{ghost_boot_options, is_benign_boot_error};
use crate::readme;
use crate::runtime_boot::CueSinkSources;
use areka_interface::boot_context::{BootContext, ModulePolicy};
use areka_interface::layer_notice::{LayerNotice, tell};
use areka_interface::seat_current::ConfigInputs;
use areka_interface::seat_current::{BalloonDecision, GhostDecision};
use areka_interface::seat_ghost::SeatGhost;
use areka_runtime::app_exit::WindowsClosed;

#[path = "ghost_session_balloon_props.rs"]
mod ghost_session_balloon_props;
#[path = "ghost_session_scope_monitor.rs"]
pub mod ghost_session_scope_monitor;
#[path = "ghost_session_scope_rect.rs"]
pub mod ghost_session_scope_rect;
#[path = "ghost_session_scope_scale.rs"]
pub mod ghost_session_scope_scale;
#[path = "ghost_session_shell_tooltips.rs"]
mod ghost_session_shell_tooltips;

#[path = "ghost_session_runtime.rs"]
mod ghost_session_runtime;
pub(crate) use ghost_session_runtime::{DownTarget, shut_down_timed};
pub use ghost_session_runtime::{RuntimeRebuild, rebuild_runtime_in_place};

#[path = "ghost_session_handle.rs"]
mod handle;

#[path = "ghost_seats.rs"]
pub mod ghost_seats;
pub use ghost_seats::{
    GhostSeatOrigin, GhostSeats, seat_current, seat_running, seat_session, unseat,
};

/// 系の登録をプロセスに 1 回・1 か所から行う。
///
/// 各系の並び（`before`／`after`・`chain`）は各登録関数が持つ。ここは順に呼ぶだけ。
///
/// `Input` の各系と `Update` の毎フレームの相は LogSink の起動でも登録されるが、どれも席の
/// 結線が無ければ無操作で戻る。バルーンの離脱の系だけは窓の席に `BalloonWiring` が無いと
/// `warn!(input_seat_unresolved)` の枝を持つが、LogSink の起動のバルーン窓は
/// `HitTest::none()` のままで `PointerLeave` が立たず、そこへは届かない。
pub fn register_systems(world: &mut World) {
    ghost_seats::install(world);
    crate::ghost_swap::install(world);
    areka_runtime::register_frame_system(world);
    areka_input::seat_route::register_notice_receiver(world);
    crate::session_notices::register_notice_receiver(world);
    crate::ghost_quit::register_ghost_quit_phase(world);
    // 記憶を書けない失敗の受け口と汲み出し（プロセスに 1 回）。
    crate::write_failure::install(world);

    readme::register_readme_drain(world);
    crate::ghost_switch::register_change_drain(world);
    crate::shell_balloon_switch::register_switch_drain(world);
    crate::reload::register(world);
    crate::ghost_call_progress::register(world);
    areka_input::user_break::register_user_break_drain(world);
    areka_input::balloon::register_balloon_leave_system(world);
    areka_input::shell_box_handler::register_box_leave_system(world);
    areka_input::choice_drain::register_choice_drain(world);
    areka_input::char_watch::register_char_watch(world);
    areka_input::balloon_wheel::register_balloon_wheel(world);
    areka_input::input_slot::register_input_slots(world);

    world.resource_mut::<Schedules>().add_systems(
        FrameFinalize,
        areka_placement::spawn::register_ghost_windows_click_through,
    );
    world
        .resource_mut::<Schedules>()
        .add_systems(FrameFinalize, app_exit::attach_os_close_request);
    areka_placement::spawn::wire_zorder_pair(world);
    // スコープ → 窓の印の表を出す系。
    ghost_session_scope_rect::register(world);
    // 全スコープのバルーンの判定し直しの系。
    areka_placement::follow::register_balloon_rejudge(world);
}

/// 起動窓の準備が descript から**1 度だけ**読み取った値のうち、呼び手（`main`）が下流へ
/// 配るもの。
///
/// どれも起動の結線（`areka_runtime::prepare_runtime` と `finish`）へ渡る搬送値で、[`prepare_ghost_windows`] 自身は解釈しない。1 つの型に
/// まとめるのは、同じ 1 度の読取から来た出所を型で示すため（別々に読み直すと、配置と重なりが
/// 違う宣言を見うる）。
#[derive(Clone)]
pub struct StartupDescriptValues {
    /// 窓を作るスコープの集まり（昇順・採寸で外したスコープは含まない）。起動の資産も同じ集まりで組む。
    pub scopes: Vec<u32>,
    /// 採寸 k₀ と attach（`attach_target`）が共有する作者基準 DPI。
    pub author_dpi: areka_placement::AuthorDpi,
    /// shell descript の `seriko.zorder` の生の値（未指定なら `None`）。解釈は台帳の層が行う。
    pub zorder_raw: Option<String>,
    /// 準備が採寸に使ったスコープごとの既定の面。起動の資産も同じ値で組む。
    pub default_surfaces: areka_placement::DefaultSurfaces,
}

/// 配置の準備（[`prepare_ghost_windows`]）が決めた起動のシェル（ゴーストの根 → シェルのフォルダ名、
/// エイリアスと最上位のシェルは絶対パス・
/// `None` は既定のシェル）。起こす処理の 2 つの入口（[`boot_ghost`]・[`boot_ghost_strict`]）が
/// 取り出して起動の結線（結線ありの腕と LogSink の倒れ先の両方）へ渡す。`RuntimeInputs`・
/// [`StartupDescriptValues`]・`GhostBootOptions` に欄を足さずに運ぶための置き場。
///
/// 準備は席を据える前に走るので席の entity には置けず、ゴーストの根で引く（同じゴーストの
/// フォルダの席は 1 つまで）。
#[derive(bevy_ecs::prelude::Resource, Default)]
pub(crate) struct BootShellChoices(pub BTreeMap<PathBuf, Option<String>>);

/// 起こすゴーストのシェル: 配置の準備がそのゴーストの根に置いた値を取り出す。無ければ
/// （準備を経ない起動）ここで決める。
fn take_boot_shell(world: &mut World, ghost_root: &Path) -> Option<String> {
    match world
        .get_resource_mut::<BootShellChoices>()
        .and_then(|mut choices| choices.0.remove(ghost_root))
    {
        Some(shell) => shell,
        None => crate::boot_resolve::decide_boot_shell(
            world.get_resource::<BootContext>().map(|ctx| &ctx.roots),
            ghost_root,
        ),
    }
}

/// 窓を作る側が失敗する理由。
#[derive(Debug, thiserror::Error)]
pub enum OpenWindowsError {
    /// 配置の準備が通らない（モニタ 0 台・起動中の削除等）。
    #[error(transparent)]
    Placement(#[from] areka_placement::PlacementError),
    /// 窓を積む作業プールが World に無い（本番では `EcsWorld::new` が必ず挿す＝配線の誤り）。
    #[error("窓を作るための作業プールが World に無い")]
    TaskPoolMissing,
}

/// 準備を終えた窓: 準備が descript から 1 度だけ読んだ値と、窓を作る閉包（まだ作業プールへ
/// 渡していない）。投函（[`commit_ghost_windows`]）するまで窓は 1 枚も生えない。
#[must_use = "準備した窓は投函しないと生えない（commit_ghost_windows へ渡す）"]
pub struct PreparedWindows {
    /// 準備が descript から 1 度だけ読んだ値（ゴーストごとの結線へ渡す）。
    pub descript: StartupDescriptValues,
    /// 窓を作るゴーストの根（古い閉包の記録の欄）。
    pub ghost_root: std::path::PathBuf,
    /// 覚えた「話すときに手前に出る」の値（投函が席へ据える）。
    pub raise_on_talk: bool,
    /// 窓の生成と受け口の装着を行う閉包（投函で席を受け、`Input` 段で World に適用される）。
    pub spawn: Box<dyn FnOnce(&mut World, GhostSeatId) + Send>,
}

/// 窓の準備（同期）: 作業プールの有無 → 配置の準備 → 監視の 2 源 → 復元 → 窓を作る閉包を組む。
/// 閉包は作業プールへまだ渡さない（渡すのは [`commit_ghost_windows`]）ので、準備だけでは窓は
/// 生えない——切替先の起動に失敗したとき、壊れた切替先の窓が孤児として生えないための分割。
///
/// - 最初に作業プール（[`WintfTaskPool`]）の有無を確かめる。無ければ配置の準備に入らず
///   `error!(event = "task_pool_missing")` の上で [`OpenWindowsError::TaskPoolMissing`]。
/// - 配置の準備の失敗は [`areka_placement::PlacementError`] を包んで返す。
pub fn prepare_ghost_windows(
    world: &mut World,
    cfg: &ConfigInputs,
) -> Result<PreparedWindows, OpenWindowsError> {
    prepare_with_shell(world, cfg, None)
}

/// [`prepare_ghost_windows`] の中身。`running` は読み直しで引き継ぐシェル。その `descript.txt` が
/// 無くなっていれば使わず、記憶から決める。
fn prepare_with_shell(
    world: &mut World,
    cfg: &ConfigInputs,
    running: Option<String>,
) -> Result<PreparedWindows, OpenWindowsError> {
    if !world.contains_resource::<WintfTaskPool>() {
        tracing::error!(
            event = "task_pool_missing",
            ghost_root = %cfg.ghost_root.display(),
            "[prepare_ghost_windows] 作業プールが World に無いので窓を作れません（配置の準備に入らず失敗を返す）"
        );
        return Err(OpenWindowsError::TaskPoolMissing);
    }
    // 起動のシェルはここで 1 度だけ決め（記憶の先が無ければ `warn!` もここの 1 件）、配置の
    // 情報源へ渡したうえで資源に置く。起こす処理の入口が取り出し、同じ値を資産と実行系へ運ぶ。
    let running = running.filter(|shell| {
        let descript = cfg
            .ghost_root
            .join("shell")
            .join(shell)
            .join("descript.txt");
        let found = descript.is_file();
        if !found {
            tracing::warn!(
                event = "running_shell_missing",
                expected = %descript.display(),
                "[prepare_ghost_windows] 使っていたシェルの descript.txt が無いので、記憶から決め直します"
            );
        }
        found
    });
    let roots = world
        .get_resource::<BootContext>()
        .map(|ctx| ctx.roots.clone());
    let shell =
        running.or_else(|| crate::boot_resolve::decide_boot_shell(roots.as_ref(), &cfg.ghost_root));
    let prepared = areka_placement::prepare_ghost_windows_for_shell(
        &cfg.ghost_root,
        &cfg.balloon_root,
        shell.as_deref(),
        boot_locator(roots).as_ref(),
    )?;
    world
        .get_resource_or_init::<BootShellChoices>()
        .0
        .insert(cfg.ghost_root.clone(), shell);
    // モニタ 2 源: 起動時の実モニタから忠実転写した作業領域源とモニタ別拡大率表（物理 px・Send な
    // 純粋データ）。bottom 吸着ドラッグと拡大率の相が消費する。セッション内固定ではなく、毎フレーム
    // 先頭の同期段（`areka_runtime::frame::work_area_sync`）が実行時のモニタ表から作り直す
    // （ここが作るのは起動時の初期値で、構築関数は同期段と同一）。構築と同時に全モニタの観測を
    // 1 回出す（既定 OFF・診断 `RUST_LOG` でのみ点灯）。
    let sources =
        crate::boot_seam::boot_monitor_snapshot(&wintf::ecs::window::monitor::enumerate_monitors());

    // clickthrough 登録・OS の閉鎖要求の受け手・重なり順の対の `FrameFinalize` への結線は
    // `register_systems` が済ませてある（どれも `Added<WindowHandle>` 起点ゆえ、
    // 窓 spawn より先に結線しても取りこぼさない）。

    // 復元マージ: `load_restored_state` → `restore_and_judge` → `apply_balloon_limit` →
    // `restored_scope_marks` の順で保存位置を反映した placements を得て、titles と一緒に closure へ
    // move する。作者基準 DPI は `prepared` を分解する前に取り出して呼び手へ返す。
    let author_dpi = prepared.author_dpi;
    // 上限（`MAX_WINDOW_SCOPE`）は配置の導きが掛け済みなので u32 に収まる。
    let scopes: Vec<u32> = prepared.scopes.iter().map(|&scope| scope as u32).collect();
    // 重なりの基底の生の値も同じ読取から取り出す（解釈は結線の先＝台帳の層が行う）。
    let zorder_raw = prepared.zorder_raw.clone();
    // 窓の組の descript の値も同じ読取から取り出し、窓を作る閉包で帳簿へ据える（解釈は帳簿の層）。
    let sticky_window_raw = prepared.sticky_window_raw.clone();
    // 採寸に使った既定の面も同じ読取から写し、起動の結線へ渡す。
    let default_surfaces = prepared.default_surfaces.clone();
    // バルーンの動かせない指定の descript の段も同じ読取から写し、窓を作る閉包で帳簿へ据える。
    let balloon_dontmove = prepared.balloon_dontmove.clone();
    // 標準の位置の材料（descript の値＋バルーンの配置の値）も同じ読取から取り出し、窓の組と一緒に置く。
    let default_basis = prepared.default_basis;
    let balloon_settled = prepared.balloon_settled;
    let scaling = prepared.scaling;
    let raise_on_talk = prepared.raise_on_talk;
    // 復元は**起動時の作業領域源を 1 度だけ**読む。以後の同期段はこの判定へ効かせない——拡大率を
    // またぐ保存位置の追従は行わない。
    let (placements, restored_scopes, restored_clamped) =
        crate::boot_seam::restore_merged_placements(
            &cfg.ghost_root,
            prepared.placements,
            &sources.snapshot,
        );
    let titles = prepared.titles;

    let ghost_root = cfg.ghost_root.clone();
    let spawn = Box::new(move |world: &mut World, seat: GhostSeatId| {
        // 2 源は席をまたいで 1 つで、毎フレームの同期が新しくする。準備の時点の写しで上書きしないよう
        // 無いときだけ、同時に挿す（片方だけ古い運転を作らない）。
        if !world.contains_resource::<areka_placement::follow::MonitorSnapshot>()
            || !world.contains_resource::<areka_placement::follow::MonitorDpiTable>()
        {
            world.insert_resource(sources.snapshot);
            world.insert_resource(sources.dpi_table);
        }
        let windows =
            areka_placement::spawn::spawn_ghost_windows(world, seat, &placements, &titles);
        areka_placement::seat_windows::seed_seat_windows_state(
            world,
            seat,
            areka_placement::seat_windows::SeatWindowsSeed {
                clamped: restored_clamped,
                default_basis,
                sticky_window_raw: sticky_window_raw.as_deref(),
                balloon_dontmove: &balloon_dontmove,
                restored_scopes: &restored_scopes,
                scaling,
                balloon_settled: &balloon_settled,
            },
        );
        // spawn 直後の同一クロージャ内で同期実行するので、窓は既に在り async race はない。
        attach_window_receivers(world, seat);
        areka_runtime::seat_hidden::sync_seat_windows(world, seat);
        tell(world, LayerNotice::SeatWindowsChanged { seat });
        let scopes: Vec<usize> = windows.scopes().collect();
        tracing::info!(
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            ?scopes,
            "本物のゴースト窓を開きました（placement シーム・スコープごとにキャラ窓＋バルーン窓）"
        );
    });

    Ok(PreparedWindows {
        descript: StartupDescriptValues {
            scopes,
            author_dpi,
            zorder_raw,
            default_surfaces,
        },
        ghost_root,
        raise_on_talk,
        spawn,
    })
}

/// 席の窓へ入力の受け手（キャラ窓のポインタ・バルーン窓のポインタ）を付ける。席の今の窓へ付け直すだけなので、
/// 既に付いた窓へ重ねて呼んでも害が無い。
///
/// 本体の受け手（メニューの解放・投げ込み・位置初期化の近道）は、本体が `SeatWindowsChanged` を受けて付ける。
pub(crate) fn attach_window_receivers(world: &mut World, seat: GhostSeatId) {
    areka_input::attach_char_pointer_handlers(world, seat);
    areka_input::balloon::attach_balloon_pointer_handlers(world, seat);
}

/// 窓の投函: 準備した閉包を席と一緒に作業プールへ渡す。窓は次の `Input` 段で生え、`seat` の印を持つ。
///
/// 「話すときに手前に出る」の値は、窓を待たずにここで席へ据える。席を据えたらすぐ（同じ同期の処理の
/// 中で）呼ぶこと。窓が着くまでの間に届いた書きも、据えた値へ届く。
///
/// 閉包は投函したときの席の閉じた回数を控え、着いたときに席の entity が無いか回数が進んでいれば
/// 窓を作らない（投函の後・着く前にその席の窓を閉じた＝この窓はもう要らない）。ほかの席の閉じには
/// 影響されない。
///
/// 作業プールが無ければ（準備の後に外された＝配線の誤り）閉包を捨てた上で
/// `error!(event = "task_pool_missing")` を残す。
pub fn commit_ghost_windows(world: &mut World, prepared: PreparedWindows, seat: GhostSeatId) {
    areka_placement::seat_windows::put_seat_state(
        world,
        seat,
        areka_placement::raise_on_talk::RaiseOnTalkSetting::new(prepared.raise_on_talk),
    );
    let Some(task_pool) = world.get_resource::<WintfTaskPool>() else {
        tracing::error!(
            event = "task_pool_missing",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "[commit_ghost_windows] 作業プールが World に無いので窓を作れません（準備した窓を捨てる）"
        );
        return;
    };
    let epoch = areka_placement::seat_windows::seat_windows_epoch(world, seat);
    let (spawn, ghost_root) = (prepared.spawn, prepared.ghost_root);
    let command: BoxedCommand = Box::new(move |world: &mut World| {
        let now = areka_placement::seat_windows::seat_windows_epoch(world, seat);
        if now.is_none() || now != epoch {
            tracing::debug!(
                event = "ghost_windows_stale",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                ghost_root = %ghost_root.display(),
                "投函の後に席の窓が閉じられたので、着いた窓の閉包は窓を作らない"
            );
            return;
        }
        spawn(world, seat)
    });
    task_pool.spawn(|tx: CommandSender| async move {
        let _ = tx.send(command);
    });
}

/// 閉じた証を受けて窓を作り直す準備をする。証（[`WindowsClosed`]）の
/// 唯一の消費先で、手順は 1 度目と同じ [`prepare_ghost_windows`] へ委譲する。窓は投函
/// （[`commit_ghost_windows`]）するまで生えない（呼び手は起動が成功したときだけ投函する）。
/// `running_shell` は同じゴーストの読み直しで引き継ぐシェル。
pub fn reopen_ghost_windows(
    world: &mut World,
    cfg: &ConfigInputs,
    closed: WindowsClosed,
    running_shell: Option<String>,
) -> Result<PreparedWindows, OpenWindowsError> {
    tracing::debug!(
        seat = %closed.seat,
        ghost = seat_ghost_name(world, closed.seat),
        closed = closed.closed(),
        "[reopen_ghost_windows] 閉じた窓の後に窓を作り直す"
    );
    prepare_with_shell(world, cfg, running_shell)
}

/// ゴーストごとの結線の入力の束。
pub struct GhostBootInputs {
    /// 起動の結線の入力（ゴーストの根・バルーンの根・SHIORI の結線・時計の種類・記憶の置き場）。
    pub wiring: areka_runtime::RuntimeInputs,
    /// fallback（`LogSink`）の起動が使う 32bit SHIORI helper のパス。
    pub helper_dir: PathBuf,
    /// SHIORI の読み方の指定（結線ありの起動・倒れ先の両方がこの値で SHIORI を決める）。
    pub modules: ModulePolicy,
}

/// テストが起動入力の組み立てを差し替える閉包。
#[cfg(any(test, feature = "test-support"))]
pub type ReplacedMake = dyn Fn(&ConfigInputs, BootOrigin, ModulePolicy) -> GhostBootInputs;

/// 起動入力の組み方（World の NonSend・プロセスに 1 つ・本体が据える）。
///
/// helper のパス・記憶の置き場・SHIORI の読み方の指定はここに持たず、[`boot_inputs`] が
/// 起動の文脈（`BootContext`）から読む。
pub enum GhostBootInputsSource {
    Production,
    /// テストの差し替え（根のフォルダごとに偽の SHIORI を返す）。
    #[cfg(any(test, feature = "test-support"))]
    Replaced(Box<ReplacedMake>),
}

#[cfg(any(test, feature = "test-support"))]
impl GhostBootInputsSource {
    /// 据えてある差し替えの閉包を取り出す（別の差し替えで包むため）。
    pub fn into_replaced(self) -> Box<ReplacedMake> {
        match self {
            Self::Replaced(make) => make,
            Self::Production => panic!("差し替えが据わっていない"),
        }
    }
}

/// 据えてある組み方（[`GhostBootInputsSource`]）と起動の文脈から起動入力を組む（初回・2 体目以降・切替・
/// 組み直しのどれもここを通る）。
///
/// # Panics
/// 組み方が据わっていないとき。本番の組み方で起動の文脈が無いとき。
pub fn boot_inputs(world: &World, cfg: &ConfigInputs, boot_origin: BootOrigin) -> GhostBootInputs {
    match world.non_send::<GhostBootInputsSource>() {
        GhostBootInputsSource::Production => {
            let ctx = world.resource::<BootContext>();
            GhostBootInputs {
                wiring: areka_runtime::RuntimeInputs {
                    ghost_root: cfg.ghost_root.clone(),
                    balloon_root: cfg.balloon_root.clone(),
                    shiori: crate::boot_config::shiori_wiring_for(
                        ctx.modules,
                        ctx.helper_dir.clone(),
                    ),
                    ticker: areka_ghost::TickerMode::Real(Default::default()),
                    app_profile_dir: Some(ctx.app_profile_dir.clone()),
                    boot_origin,
                    roots: None,
                },
                helper_dir: ctx.helper_dir.clone(),
                modules: ctx.modules,
            }
        }
        #[cfg(any(test, feature = "test-support"))]
        GhostBootInputsSource::Replaced(make) => {
            // 足場は最初の 1 体を、起動の文脈を据える前に組む。
            let modules = world
                .get_resource::<BootContext>()
                .map(|ctx| ctx.modules)
                .unwrap_or_default();
            make(cfg, boot_origin, modules)
        }
    }
}

/// 結線ありの起動が成立しなかった（理由は `prepare_runtime` か `boot_runtime` が `warn!`／`error!` で記録済み）。
#[derive(Debug, thiserror::Error)]
#[error("ゴーストの起動の結線が成立しなかった")]
pub struct BootWiringFailed;

/// 席に据えていない 1 体のゴースト（起こした直後・席から取り出した後）。
///
/// 席に据えると 2 つの値は別々の席の表へ分かれ、席から取り出すと 1 つに戻る。
///
/// **落としても何も起きない。降ろすのは必ず [`GhostSession::shutdown`] を呼ぶこと**
/// （`Drop` は終了の理由を持てないので実装しない）。
pub struct GhostSession {
    /// 席のゴーストの値（実行系・kanade と seriko の送り手・根）。seriko の送り手は、降ろす最初の段で落とす。
    pub ghost: SeatGhost,
    pub seated: SeatedSession,
}

/// セッションのうち、席のゴーストの値を除いた残り。席に据えている間は [`GhostSeats`] に在る。
pub struct SeatedSession {
    pub seriko: Option<areka_actor::ActorHandle>,
    pub loop_ticker: Option<mpsc::Sender<areka_ghost::ticker::TickerMsg>>,
    /// 受け口の送出端の束（実行系を組み直すたびに複製して sink を組む）。
    /// 結線ありの腕だけが持つ。束にも seriko の送り手が載るので、降ろす最初の段で落とす。
    sinks: Option<CueSinkSources>,
    /// 起動ごとの kanade の知らせ（止まった・落ち着いた・切り替えの取り消し）の受信端。
    notices: Receiver<KanadeNotice>,
    /// 窓への結線が成立せず LogSink の起動へ倒れた単位か（倒れた先の成否を問わない・生涯で不変）。
    /// 結線ありの腕・切替の経路・テスト用の組み立ては偽。
    logsink_fallback: bool,
    /// 起動で読んだ合成の色空間（シェル・バルーンの切り替えが使う・`areka.compose` の読み直しは
    /// ゴーストを起こし直すときだけ）。
    compose_mode: areka_runtime::switch_assets::ComposeMode,
    /// 起動の結線が組んだ毎フレームの相の結線。席を据える所が席の表へ移す（据えた後は `None`）。
    runtime_wiring: Option<areka_runtime::frame::RuntimeWiring>,
}

/// ゴーストごとの結線と状態の載せ替え。
///
/// 起動の結線が成立すれば結線ありの腕（[`boot_wired`]）を、成立しなければ `LogSink` 1 本と `DiscardSink` 1 本の
/// fallback の腕を通す（初回起動の非致命）。各状態は `insert_non_send` で置き換わるので n 回
/// 呼べる（呼び手は先に [`GhostSession::shutdown`] で前のゴーストを降ろしておくこと）。証は
/// 取らない（証は [`reopen_ghost_windows`] が消費する）。
pub fn boot_ghost(
    world: &mut World,
    inputs: GhostBootInputs,
    descript: &StartupDescriptValues,
    ghost: &GhostDecision,
    balloon: &BalloonDecision,
) -> GhostSession {
    let GhostBootInputs {
        wiring,
        helper_dir,
        modules,
    } = inputs;
    // fallback の腕が使う根と App スコープの置き場（結線の入力は `boot_wired` へ move するので先に写す）。
    // 置き場は本番では起動の文脈の置き場。テストは土台の置き場か `None`。
    let ghost_root = wiring.ghost_root.clone();
    let app_profile_dir = wiring.app_profile_dir.clone();
    // 起動のシェルは結線ありの腕と倒れ先で同じ値を使う（取り出すのはここの 1 回だけ）。
    let shell = take_boot_shell(world, &ghost_root);

    // 結線が成立しなければ（asset 組立失敗・boot 失敗等）`LogSink` 1 本と `DiscardSink` 1 本の fallback boot へ倒し、非致命の
    // boot 意味論を保つ。
    let target = BootTarget::STARTUP;
    if let Ok(session) = boot_wired(
        world,
        wiring,
        target,
        descript,
        ghost,
        balloon,
        shell.as_deref(),
    ) {
        return session;
    }

    // fallback: `LogSink` 1 本と `DiscardSink` 1 本の boot。失敗は非致命——起動前の解決が `ghost/master/descript.txt` の実在を
    // 確かめているので、ここでの `MountError::StartPointMissing` は解決後の消失（起動中の削除等）に限られ、
    // `warn!` の上で `None` として骨格起動を継続する。それ以外の予期しない失敗（読取不能・shell 不在等）は
    // `error!`（分類は `is_benign_boot_error`）。
    let ghost_options =
        ghost_boot_options(ghost_root.clone(), helper_dir, app_profile_dir, modules);
    // 倒れ先も起動のシェルでマウントする。
    let (kanade_stop, notices) = mpsc::channel();
    let runtime = match areka_ghost::boot_with_gate(
        ghost_options,
        Some(kanade_stop),
        BootOrigin::Plain,
        crate::shell_memory::boot_shell(world, &ghost_root, shell.as_deref()),
        Some(&balloon.dir),
        crate::write_failure::sender(world),
        None,
    ) {
        Ok(runtime) => {
            tracing::info!(
                event = "fallback_boot_wired_off",
                seat = target.seat.map(GhostSeatId::get),
                ghost = target.seat.map_or("", |s| seat_ghost_name(world, s)),
                "LogSink フォールバックで起動しました（runtime wire 不成立）"
            );
            // 倒れ先は席を知らないので、記憶の送り口は席を据える所が結ぶ。起動成功時の記憶の書き込みは
            // wired 経路と同じ 1 か所で行う。
            crate::boot_seam::on_boot_ok(world, None, target.origin, &runtime, ghost, balloon);
            Some((runtime, crate::runtime_boot::mint_boot_key()))
        }
        Err(err) => {
            if is_benign_boot_error(&err) {
                tracing::warn!(
                    event = "fallback_boot_origin_missing",
                    seat = target.seat.map(GhostSeatId::get),
                    ghost = target.seat.map_or("", |s| seat_ghost_name(world, s)),
                    error = %err,
                    "ghost 結線層の起動起点が見つかりません（決定のみで継続・骨格起動は阻害しません）"
                );
            } else {
                tracing::error!(
                    event = "fallback_boot_failed",
                    seat = target.seat.map(GhostSeatId::get),
                    ghost = target.seat.map_or("", |s| seat_ghost_name(world, s)),
                    error = %err,
                    "ghost 結線層の起動に失敗しました（継続・骨格起動は阻害しません）"
                );
            }
            None
        }
    };
    // フォールバック経路に seriko アクター・loop ticker はない（実 sink 結線が成立していない）。
    // 倒れたことは倒れた先の成否によらず単位に残す（印の判定の材料）。
    GhostSession {
        ghost: SeatGhost::new(runtime, None, ghost_root),
        seated: SeatedSession {
            notices,
            seriko: None,
            loop_ticker: None,
            sinks: None,
            logsink_fallback: true,
            compose_mode: areka_runtime::switch_assets::ComposeMode::default(),
            runtime_wiring: None,
        },
    }
}

/// 切替用の入口（`seat` は切り替える席）: 結線が成立しなければ fallback の骨格へ倒れず
/// `Err(BootWiringFailed)` を返す（呼び手が既定ゴーストへ戻すか致命で終える）。成立したときの
/// 状態の載せ替えは [`boot_ghost`] の結線ありの腕と同じ（[`boot_wired`]）。
pub fn boot_ghost_strict(
    world: &mut World,
    seat: GhostSeatId,
    inputs: GhostBootInputs,
    descript: &StartupDescriptValues,
    ghost: &GhostDecision,
    balloon: &BalloonDecision,
) -> Result<GhostSession, BootWiringFailed> {
    // helper のパスは fallback の腕だけが使う（厳格な入口は fallback を持たない）。
    let GhostBootInputs {
        wiring,
        helper_dir: _,
        modules: _,
    } = inputs;
    let shell = take_boot_shell(world, &wiring.ghost_root);
    let target = BootTarget {
        seat: Some(seat),
        origin: ghost_seats::seat_origin(world, seat).unwrap_or(GhostSeatOrigin::Startup),
    };
    boot_wired(
        world,
        wiring,
        target,
        descript,
        ghost,
        balloon,
        shell.as_deref(),
    )
}

/// 2 体目以降の厳格な起動: [`boot_ghost_strict`] と同じだが、まだ席の無いゴーストとして起こす
/// （席の結線と App スコープの記憶は据える所が書く）。
pub(crate) fn boot_extra_strict(
    world: &mut World,
    inputs: GhostBootInputs,
    descript: &StartupDescriptValues,
    ghost: &GhostDecision,
    balloon: &BalloonDecision,
    origin: GhostSeatOrigin,
) -> Result<GhostSession, BootWiringFailed> {
    let shell = take_boot_shell(world, &inputs.wiring.ghost_root);
    let target = BootTarget { seat: None, origin };
    boot_wired(
        world,
        inputs.wiring,
        target,
        descript,
        ghost,
        balloon,
        shell.as_deref(),
    )
}

/// 起こすゴーストが入る席（起こす時点で分かっていれば）と、その席の由来。
#[derive(Clone, Copy)]
struct BootTarget {
    seat: Option<GhostSeatId>,
    origin: GhostSeatOrigin,
}

impl BootTarget {
    /// 起動: 席を据える前に起こし、据えるのは呼び手（`seat_session`）。
    const STARTUP: Self = Self {
        seat: None,
        origin: GhostSeatOrigin::Startup,
    };
}

/// 結線ありの腕（2 つの入口が共有・私有）: 起動の結線（`prepare_runtime` → `boot_runtime` → `finish`）を試み、成立すれば
/// 窓ごとの状態（マウス・メニュー・記憶・バルーンの選択・選択肢の送り）を新品で作って（入力の結線は
/// `PendingSeatInput` に預け、席を据えるとき `bind_pending_input` が席の表へ移す）[`GhostSession`] を返す。成立しなければ `Err(BootWiringFailed)`
/// （理由は失敗した側が記録済み）で、World の状態には触れない。`shell` は入口が
/// 取り出した起動のシェル（[`take_boot_shell`]）で、結線へそのまま渡す。
fn boot_wired(
    world: &mut World,
    mut wiring: areka_runtime::RuntimeInputs,
    target: BootTarget,
    descript: &StartupDescriptValues,
    ghost: &GhostDecision,
    balloon: &BalloonDecision,
    shell: Option<&str>,
) -> Result<GhostSession, BootWiringFailed> {
    // 表示も、窓の大きさの測りと同じ根の並びで合成シェルの相手を探す。
    wiring.roots = world
        .get_resource::<BootContext>()
        .map(|ctx| ctx.roots.clone());
    let ghost_dir = wiring.ghost_root.clone();
    let (kanade_stop, notices) = mpsc::channel();

    // UI 基盤・起動窓の後で、完成済み 5 トラック（seriko／sakura／emo-present／emo-text／actor）を束ねる
    // 実 sink 結線を試みる。成立したら ghost／seriko ハンドルを終了処理へ運ぶ。
    let prepared = areka_runtime::prepare_runtime(
        &wiring,
        &descript.scopes,
        descript.author_dpi,
        shell,
        &descript.default_surfaces,
    )
    .ok_or(BootWiringFailed)?;
    // 停止通知の送出端を渡すことで、終了挨拶を再生し終えてから窓が閉じる。
    let (runtime, boot) =
        crate::runtime_boot::boot_runtime(world, wiring, prepared.sources(), kanade_stop, shell)
            .map_err(|_| BootWiringFailed)?;
    let outcome = prepared.finish(descript.zorder_raw.as_deref());
    // 切り替えの間、席はまだ前のゴーストの名を持つので、起こした実行系の名で記録する。
    tracing::info!(
        seat = target.seat.map(GhostSeatId::get),
        ghost = runtime.mount().names.name.as_deref().unwrap_or(""),
        "実 sink 結線で起動しました（runtime wire 成立・SERIKO ループ ticker 稼働）"
    );
    // 実行系に結びつく窓側の結線（マウス・結線の知らせ・置換語・記憶・選択肢の送り）は
    // [`ghost_session_runtime::rewire_runtime_consumers`] が持つ。
    let tables = outcome
        .wiring
        .as_ref()
        .map(areka_runtime::frame::RuntimeWiring::property_tables);
    ghost_session_runtime::rewire_runtime_consumers(
        world,
        target.seat,
        target.origin,
        (&runtime, boot),
        ghost,
        balloon,
        tables,
    );
    // バルーン選択肢対話配線: mpsc チャネル生成＋`BalloonWiring`／`ChoiceSelectionInbox` を預け、席を据えるとき
    // `bind_pending_input` が席の表へ移して席の `BalloonHover`／`ShellBoxHover` を空で置く。離脱の系の登録は [`register_systems`]、
    // ハンドラ装着は [`prepare_ghost_windows`] が組む閉包の spawn 直後（`attach_balloon_pointer_handlers`）が担う。
    // balloon ハンドラは `RuntimeWiring` を self-gate するため wired 経路でのみ意味を持つ
    // （`wire_mouse_input` と同じ gating）。
    areka_input::balloon::wire_balloon_choice(world);
    Ok(GhostSession {
        ghost: SeatGhost::new(Some((runtime, boot)), outcome.seriko_sink, ghost_dir),
        seated: SeatedSession {
            notices,
            seriko: outcome.seriko,
            loop_ticker: outcome.loop_ticker,
            sinks: outcome.sources,
            logsink_fallback: false,
            compose_mode: outcome.compose_mode,
            runtime_wiring: outcome.wiring,
        },
    })
}

#[cfg(test)]
#[path = "boot_shell_tests.rs"]
pub(crate) mod boot_shell_tests;

#[cfg(test)]
#[path = "boot_scopes_tests.rs"]
mod boot_scopes_tests;

#[cfg(test)]
#[path = "boot_composite_shell_tests.rs"]
mod boot_composite_shell_tests;

#[cfg(test)]
#[path = "boot_log_ghost_tests.rs"]
mod boot_log_ghost_tests;

#[cfg(test)]
#[path = "shell_balloon_switch_session_lap_tests.rs"]
pub(crate) mod shell_balloon_switch_session_lap_tests;

#[cfg(test)]
#[path = "shell_balloon_switch_composite_tests.rs"]
mod shell_balloon_switch_composite_tests;

#[cfg(any(test, feature = "test-support"))]
#[path = "shell_balloon_switch_session_lap_test_support.rs"]
pub mod shell_balloon_switch_session_lap_test_support;

#[cfg(test)]
#[path = "shell_balloon_switch_session_balloon_tests.rs"]
mod shell_balloon_switch_session_balloon_tests;

#[cfg(test)]
#[path = "shell_balloon_switch_session_abort_tests.rs"]
mod shell_balloon_switch_session_abort_tests;

#[cfg(test)]
#[path = "ghost_session_switch_gpu_release_tests.rs"]
mod switch_gpu_release_tests;

#[cfg(test)]
#[path = "ghost_session_switch_translate_tests.rs"]
mod switch_translate_tests;

#[cfg(test)]
#[path = "ghost_session_restart_tests.rs"]
mod restart_tests;
