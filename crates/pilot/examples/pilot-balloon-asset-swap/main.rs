//! 先進坑 pilot-balloon-asset-swap（使い捨て）。
//!
//! 走っているバルーン窓を閉じずに、present のバルーン資産だけを別のバルーンへ差し替えたとき、
//! どのフレームにも崩れ（混在・空・古い絵の残り・大きさの食い違い）が出ないかを確かめる。
//! 一次記録は隣の `README.md`（3 幕）。
//!
//! 実行: `cargo run -p pilot --example pilot-balloon-asset-swap`
//! 上限時間: `AREKA_APP_SMOKE_EXIT_MS`（ミリ秒・空／非数値は既定 90 秒）。
//!
//! 終了コード: 0＝完了・1＝上限時間で打ち切り・2＝初期化の失敗・3＝較正不合格。
//!
//! 窓の器は手本 `crates/areka/examples/emo-present.rs`（とその同名フォルダ）から
//! バルーン窓 1 つ分を写した。起動は `run()` の前に同期で組む（手本の非同期投函は使わない）。

mod capture;
mod observe;
mod signature;
mod swap;

#[allow(
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "例ごとに使う名が違い、束縛を共有するため"
)]
#[path = "../../tests/support/bindings.rs"]
mod bindings;

/// 生の値から Win32 の取っ手を組む（この例で取っ手を組み直すのはここだけ）。
fn handle_from_raw<T>(raw: *mut std::ffi::c_void) -> *mut T {
    raw as *mut T
}

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bevy_ecs::name::Name;
use bevy_ecs::prelude::*;
use bindings::{
    GetWindowRect, HWND, IsWindowVisible, RECT, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP, WS_VISIBLE,
};
use tracing_subscriber::EnvFilter;

use wintf::ecs::clickthrough::ClickThroughRegistryHandle;
use wintf::ecs::layout::HitTest;
use wintf::ecs::{
    FrameCount, FrameFinalize, Point, SizeI, UISetup, Update, Window, WindowHandle, WindowPos,
    WindowStyle, apply_window_pos_changes,
};
use wintf::{WinApp, WindowExStyleFlags, WindowStyleFlags};

use areka_emo_atlas::{AtlasTable, WicDecoderArm};
use areka_emo_compose::{BindSet, ComposedSurface, EmoWorld, PatternState};
use areka_emo_present::{OffscreenRenderer, build_balloon_target};
use sample_ghost_kit::SampleRoot;

/// 上限時間の環境変数（本体 `areka` の smoke と同じ名前）。
const EXIT_ENV: &str = "AREKA_APP_SMOKE_EXIT_MS";
/// 上限時間の既定。
const DEFAULT_EXIT_MS: u64 = 90_000;
/// 窓の固定位置（物理 px・スクリーン座標）。
const WINDOW_POS: Point = Point { x: 160, y: 160 };

// ---------------------------------------------------------------------------
// 終了の理由と終了コード
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExitReason {
    Completed,
    CalibrationFailed,
    Deadline,
    InitFailure,
}

fn exit_code(reason: ExitReason) -> i32 {
    match reason {
        ExitReason::Completed => 0,
        ExitReason::Deadline => 1,
        ExitReason::InitFailure => 2,
        ExitReason::CalibrationFailed => 3,
    }
}

/// 台本を終えたときの終了の理由（較正不合格なら 3）。台本の終わり（`swap::Step::Done`）が使う。
fn completed_reason(verdict: &observe::Verdict) -> ExitReason {
    match verdict {
        observe::Verdict::Passed => ExitReason::Completed,
        observe::Verdict::Failed(_) => ExitReason::CalibrationFailed,
    }
}

/// `AREKA_APP_SMOKE_EXIT_MS` → 上限時間（ms）。空・非数値は既定。
fn exit_ms_from(value: Option<&str>) -> u64 {
    value
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(DEFAULT_EXIT_MS)
}

fn exit_ms_from_env() -> u64 {
    exit_ms_from(std::env::var(EXIT_ENV).ok().as_deref())
}

// ---------------------------------------------------------------------------
// 検体の資産
// ---------------------------------------------------------------------------

/// 検体 2 つの資産と、判別に使う面の合成結果（premultiplied BGRA・原寸）。
struct Assets {
    /// StayseeBalloon
    a: (EmoWorld, AtlasTable),
    /// emo2-kakukaku
    b: (EmoWorld, AtlasTable),
    /// Staysee balloons0（335x205）
    face_a0: ComposedSurface,
    /// Staysee balloons2（335x395）
    face_a2: ComposedSurface,
    /// kakukaku balloons0（400x224）
    face_b0: ComposedSurface,
}

fn build_assets(
    decoder: &WicDecoderArm,
    staysee_dir: &Path,
    kakukaku_dir: &Path,
) -> Result<Assets, String> {
    let build = |name: &str, dir: &Path| {
        build_balloon_target(dir, decoder, 0, areka_emo_compose::ComposeMode::U8)
            .map_err(|e| format!("{name} の資産の構築に失敗（{}）: {e}", dir.display()))
    };
    // 画面と同じ hardware の装置で描く（画面の写しと同じ画素から標本点を選ぶため）。
    let mut renderer =
        OffscreenRenderer::hardware().map_err(|e| format!("画面の外の描き手を作れない: {e}"))?;
    let mut compose = |name: &str, (world, atlas): &(EmoWorld, AtlasTable), surface_id: u32| {
        let face = renderer
            .render(
                world,
                atlas,
                surface_id,
                &BindSet::default(),
                &PatternState::default(),
            )
            .map_err(|e| format!("{name} の面 {surface_id} を描けない: {e}"))?;
        if face.width() == 0 || face.height() == 0 {
            return Err(format!("{name} の面 {surface_id} の合成外形が 0 寸"));
        }
        tracing::info!(
            name,
            surface_id,
            w = face.width(),
            h = face.height(),
            "判別に使う面を合成"
        );
        Ok(face)
    };
    let a = build("StayseeBalloon", staysee_dir)?;
    let b = build("emo2-kakukaku", kakukaku_dir)?;
    Ok(Assets {
        face_a0: compose("StayseeBalloon", &a, 0)?,
        face_a2: compose("StayseeBalloon", &a, 2)?,
        face_b0: compose("emo2-kakukaku", &b, 0)?,
        a,
        b,
    })
}

/// 判別対の標本点を導出し、点の数を集合ごとに出す。見分けられない対は `Err`（終了コード 2）。
fn signature(
    pair: &str,
    p: &ComposedSurface,
    q: &ComposedSurface,
) -> Result<observe::Signature, String> {
    let sig =
        observe::derive_signature(p, q).map_err(|e| format!("判別対 {pair} の標本点: {e}"))?;
    tracing::info!(
        pair,
        only_p = sig.only_p.len(),
        only_q = sig.only_q.len(),
        both = sig.both.len(),
        uses_only_p = sig.has_only_p(),
        "判別対の標本点"
    );
    Ok(sig)
}

// ---------------------------------------------------------------------------
// World に置く状態
// ---------------------------------------------------------------------------

#[derive(Component)]
struct BalloonWindow;

/// 走行の状態（上限時間と終了の理由）。`run()` の後に終了の理由を読む。
#[derive(Resource)]
struct Run {
    deadline: Instant,
    limit_ms: u64,
    exit: Option<ExitReason>,
}

// ---------------------------------------------------------------------------
// Systems
// ---------------------------------------------------------------------------

/// クリック透過機構への窓登録（手本 `register_click_through_windows` と同じ）。
fn register_click_through(
    new_windows: Query<(Entity, &WindowHandle), (Added<WindowHandle>, With<BalloonWindow>)>,
    handle: Option<NonSend<ClickThroughRegistryHandle>>,
) {
    let Some(handle) = handle else {
        return;
    };
    for (entity, wh) in new_windows.iter() {
        handle.register(entity, *wh);
        tracing::debug!(?entity, hwnd = ?wh.as_raw(), "クリック透過機構へ窓を登録");
    }
}

/// 上限時間の検査（唯一の時計）。到達したら理由と打ち切りの集計（それまでの数）を出して窓を消し、
/// `run()` を戻す。
fn deadline_system(
    mut run: ResMut<Run>,
    mut observer: ResMut<observe::Observer>,
    frame: Res<FrameCount>,
    windows: Query<(Entity, Option<&WindowHandle>), With<BalloonWindow>>,
    mut commands: Commands,
) {
    if run.exit.is_some() || Instant::now() < run.deadline {
        return;
    }
    run.exit = Some(ExitReason::Deadline);
    tracing::info!(
        limit_ms = run.limit_ms,
        "終了: 上限時間に到達（打ち切り）— 窓を消す"
    );
    observer.summarize(true, frame.0);
    for (e, wh) in &windows {
        if let Some(wh) = wh {
            // 窓が最後まで画面に出ていたことの控え。
            let mut rect = RECT::default();
            let hwnd: HWND = handle_from_raw(wh.as_raw());
            // SAFETY: 生きている窓の HWND（despawn はこの後）。
            let visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
            // SAFETY: 同上。
            let got = unsafe { GetWindowRect(hwnd, &mut rect) }.as_bool();
            tracing::debug!(hwnd = ?wh.as_raw(), visible, got, ?rect, "消す直前の窓");
        }
        commands.entity(e).despawn();
    }
}

// ---------------------------------------------------------------------------
// Entry Point
// ---------------------------------------------------------------------------

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    let reason = match boot_and_run() {
        Ok(reason) => reason,
        Err(e) => {
            tracing::error!(error = %e, "終了: 初期化に失敗（run() に入らない・run() 自体の失敗も含む）");
            ExitReason::InitFailure
        }
    };
    let code = exit_code(reason);
    tracing::info!(?reason, code, "終了コード");
    std::process::exit(code);
}

/// 起動（同期）→ `run()` → 終了の理由。`Err` は初期化の失敗（`run()` に入っていない）。
fn boot_and_run() -> Result<ExitReason, String> {
    let limit_ms = exit_ms_from_env();
    let app = WinApp::new().map_err(|e| format!("WinApp の初期化に失敗: {e}"))?;

    // SampleRoot は run() の後まで生かす（Drop で複製の木が消える）。
    let staysee =
        SampleRoot::acquire("StayseeBalloon").map_err(|e| format!("検体 StayseeBalloon: {e}"))?;
    let emo2 = SampleRoot::acquire("emo2").map_err(|e| format!("検体 emo2: {e}"))?;
    let kakukaku_dir = emo2
        .balloon("emo2-kakukaku")
        .map_err(|e| format!("検体 emo2 の同梱バルーン: {e}"))?;
    let decoder = WicDecoderArm::new().map_err(|e| format!("WicDecoderArm の生成に失敗: {e:?}"))?;
    let assets = build_assets(&decoder, staysee.folder(), kakukaku_dir)?;
    let sigs: Arc<[observe::Signature; 2]> = Arc::new([
        signature("(A0,B0)", &assets.face_a0, &assets.face_b0)?,
        signature("(A0,A2)", &assets.face_a0, &assets.face_a2)?,
    ]);
    let shared = Arc::new(Mutex::new(observe::Shared::default()));
    let size = |f: &ComposedSurface| (f.width(), f.height());
    let sizes = [
        size(&assets.face_a0),
        size(&assets.face_a2),
        size(&assets.face_b0),
    ];
    let (aw, ah) = sizes[0];

    // 台本が装着に使う資産を作り置く（`EmoWorld` は `Clone` でない・差し替えの tick で復号しない）。
    let steps = swap::script();
    let (need_a, need_b) = swap::needs(&steps);
    let Assets { a, b, .. } = assets;
    let pool = |first: (EmoWorld, AtlasTable), need: usize, name: &str, dir: &Path| {
        let mut v = vec![first];
        while v.len() < need {
            v.push(
                build_balloon_target(dir, &decoder, 0, areka_emo_compose::ComposeMode::U8)
                    .map_err(|e| format!("{name} の資産（作り置き）の構築に失敗: {e}"))?,
            );
        }
        Ok::<_, String>(v)
    };
    let pool_a = pool(a, need_a, "StayseeBalloon", staysee.folder())?;
    let pool_b = pool(b, need_b, "emo2-kakukaku", kakukaku_dir)?;
    tracing::info!(
        steps = steps.len(),
        a = pool_a.len(),
        b = pool_b.len(),
        "台本と作り置きの資産"
    );

    let world = app.world();
    {
        let mut w = world.borrow_mut();
        let window = w
            .world_mut()
            .spawn((
                Name::new("Pilot-Balloon-Window"),
                BalloonWindow,
                Window {
                    title: "pilot-balloon-asset-swap".to_string(),
                    ..Default::default()
                },
                WindowStyle {
                    style: WindowStyleFlags(WS_POPUP | WS_VISIBLE as u32),
                    ex_style: WindowExStyleFlags(
                        (WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST) as u32,
                    ),
                },
                WindowPos {
                    position: Some(WINDOW_POS),
                    size: Some(SizeI {
                        width: aw as i32,
                        height: ah as i32,
                    }),
                    ..Default::default()
                },
                // 窓自身はヒット対象外。当たりは emo-surface 子（α マスク）が担う。
                HitTest::none(),
            ))
            .id();
        tracing::info!(
            ?window,
            x = WINDOW_POS.x,
            y = WINDOW_POS.y,
            w = aw,
            h = ah,
            limit_ms,
            "バルーン窓を生成"
        );
        w.world_mut()
            .insert_non_send(swap::Driver::new(window, steps, pool_a, pool_b, sizes));
        w.world_mut().insert_resource(Run {
            deadline: Instant::now() + Duration::from_millis(limit_ms),
            limit_ms,
            exit: None,
        });
        w.world_mut()
            .insert_resource(observe::Observer::new(window, sigs.clone(), shared.clone()));
        // この tick に積まれた窓の移動を tick の記録の矩形へ先取りする（observe::QueuedRect）。
        w.world_mut()
            .insert_resource(observe::QueuedRect::default());
        w.add_systems(
            UISetup,
            observe::queued_rect_system.after(apply_window_pos_changes),
        );
        // 台本の system は 2 段に登録し、段は閉じ込める。
        w.add_systems(Update, swap::swap_system_for(swap::Stage::Update));
        w.add_systems(
            FrameFinalize,
            (
                register_click_through,
                deadline_system,
                // 反映の後の差し替えは tick の記録より前。
                swap::swap_system_for(swap::Stage::FrameFinalize),
                // tick の最後（窓を消した tick は記録しない）→ 届いたフレームを観測に数える。
                observe::tick_record_system,
                observe::observe_system,
            )
                .chain(),
        );
    }

    let capture = capture::Capture::start(shared.clone(), sigs)?;
    let ran = app.run();
    capture.stop();
    // run() の失敗は初期化ではないが、窓も記録も失われているので初期化の失敗と同じ 2 に倒す。
    ran.map_err(|e| format!("run() が失敗: {e}"))?;

    let reason = world.borrow().world().resource::<Run>().exit;
    drop((staysee, emo2));
    Ok(reason.unwrap_or_else(|| {
        tracing::error!("run() が終了の理由なしに戻った（窓が外から閉じられた？）");
        ExitReason::InitFailure
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_ms_falls_back_on_empty_or_non_numeric() {
        assert_eq!(exit_ms_from(None), DEFAULT_EXIT_MS);
        assert_eq!(exit_ms_from(Some("")), DEFAULT_EXIT_MS);
        assert_eq!(exit_ms_from(Some("abc")), DEFAULT_EXIT_MS);
        assert_eq!(exit_ms_from(Some("5000")), 5000);
    }

    #[test]
    fn calibration_failure_turns_completion_into_exit_3() {
        let passed = completed_reason(&observe::Verdict::Passed);
        let failed = completed_reason(&observe::Verdict::Failed(vec!["calib-empty".into()]));
        assert_eq!((exit_code(passed), exit_code(failed)), (0, 3));
    }
}
