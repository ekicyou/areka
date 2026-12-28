//! 1 スコープぶんの組み立てのテスト。

use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx, RPC_E_CHANGED_MODE};
use log_capture_kit::{LineFormat, capture_lines};

use super::*;
use crate::assets::build_shell_assets;
use crate::frame::test_support::{synth_assets_with_balloons, tick_wake_lock};
use crate::sample_test_support::{emo2_balloon_root, emo2_root};
use areka_placement::resolver::SizePx;
use wintf::ecs::world::tick_waker::testing;

const FAILED_MARK: &str = "scope_build_failed";

fn enter_mta() {
    // SAFETY: 予約の引数は空のポインタ。初期化は解かずにスレッドの終わりまで持つ。
    let hr = unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32) };
    assert!(
        hr.is_ok() || hr == RPC_E_CHANGED_MODE,
        "COM の初期化に失敗: {hr:?}"
    );
}

/// emo2 のシェルを起動と同じ関数で読み、残した面の表の元を受け取る。
fn emo2_shell_source() -> ShellWorldSource {
    enter_mta();
    let decoder = WicDecoderArm::new().expect("WIC のデコーダ");
    build_shell_assets(
        &emo2_root(),
        None,
        &areka_emo_present::shell_locator::NoLocator,
        &[0, 1],
        96,
        &DefaultSurfaces::builtin(),
        ComposeMode::U8,
        &decoder,
    )
    .expect("emo2 のシェルは読める")
    .shell_source
    .expect("読み込んだシェルは面の表の元を残す")
}

fn request(scope: u32, balloon_root: PathBuf) -> ScopeBuildRequest {
    ScopeBuildRequest {
        scope,
        shell: emo2_shell_source(),
        default_surfaces: DefaultSurfaces::builtin(),
        open_scopes: vec![0, 1],
        ghost_root: emo2_root(),
        balloon_root,
        author_dpi: AuthorDpi::DEFAULT,
        compose_mode: ComposeMode::U8,
    }
}

fn count_failed(lines: &[String]) -> usize {
    lines
        .iter()
        .filter(|l| l.contains("level=ERROR") && l.contains(FAILED_MARK))
        .count()
}

#[test]
fn shell_source_request_and_result_can_cross_threads() {
    fn assert_send<T: Send>() {}
    assert_send::<ShellTarget>();
    assert_send::<ShellWorldSource>();
    assert_send::<ScopeBuildRequest>();
    assert_send::<Result<ScopeBuilt, ScopeBuildError>>();
}

#[test]
fn emo2_scope_two_builds_on_worker_then_raises_the_wake_flag() {
    let _wake = tick_wake_lock();
    let request = request(2, emo2_balloon_root());
    testing::clear();

    let built = spawn_scope_build(request)
        .recv()
        .expect("背景のスレッドは結果を 1 件送る")
        .expect("emo2 のスコープ 2 は組み立てられる");

    assert_eq!(built.scope, 2);
    assert_eq!(built.shell.scope, 2);
    assert_eq!(built.balloon.scope, 2);
    assert_eq!(built.sizes.scope, 2);
    assert!(built.shell.emo_world.surface_ids().next().is_some());
    assert!(built.sizes.char_size.w > 0 && built.sizes.char_size.h > 0);
    assert!(built.sizes.balloon_size.w > 0 && built.sizes.balloon_size.h > 0);

    let deadline = Instant::now() + Duration::from_secs(10);
    let mut raised = false;
    while !raised && Instant::now() < deadline {
        raised = testing::woken();
        std::thread::yield_now();
    }
    assert!(raised, "結果を送った後に起床の旗が立つ");
}

#[test]
fn missing_balloon_fails_with_one_error_and_err() {
    let request = request(2, emo2_root().join("no-such-balloon"));

    let (result, lines) = capture_lines(LineFormat::LevelTargetFields, || build_scope(&request));
    assert!(
        matches!(
            result,
            Err(ScopeBuildError::Assets(BootWiringError::Balloon(_)))
        ),
        "読めないバルーンは資産づくりで失敗する: {:?}",
        result.as_ref().err()
    );
    assert_eq!(count_failed(&lines), 1, "失敗の記録は 1 件: {lines:?}");

    assert!(
        matches!(
            spawn_scope_build(request).recv(),
            Ok(Err(ScopeBuildError::Assets(_)))
        ),
        "背景のスレッドからも失敗の型が線で返る"
    );
}

#[test]
fn the_worker_returns_the_native_sizes_of_the_boot_measure() {
    let built = build_scope(&request(2, emo2_balloon_root())).expect("組める");
    let boot = areka_placement::measure::measure_scope_sizes(
        &areka_emo_present::shell_locator::ShellSource::without_lenders(
            &emo2_root().join("shell/master"),
        ),
        &emo2_balloon_root(),
        &[0, 1, 2],
        &DefaultSurfaces::builtin(),
        &|_| areka_placement::measure::MeasureScaling::IDENTITY,
    )
    .expect("起動の採寸");
    let native = boot.natives[&2];
    assert_eq!(
        (built.sizes.char_size, built.sizes.balloon_size),
        (
            SizePx {
                w: native.char.w as i32,
                h: native.char.h as i32,
            },
            SizePx {
                w: native.balloon.w as i32,
                h: native.balloon.h as i32,
            },
        ),
        "倍率を掛ける前の大きさ"
    );
}

#[test]
fn replaced_builder_returns_a_hand_made_result() {
    let builder: ScopeBuilder = Box::new(|request: ScopeBuildRequest| {
        let mut assets = synth_assets_with_balloons(&[(request.scope, 10)], &[request.scope]);
        let (tx, rx) = mpsc::channel();
        tx.send(Ok(ScopeBuilt {
            scope: request.scope,
            shell: assets.shells.pop().expect("合成のシェル"),
            balloon: assets.balloons.pop().expect("合成のバルーン"),
            balloon_table: AnimationTable::empty(),
            box_markers: BTreeMap::new(),
            sizes: ScopeInput {
                scope: request.scope as usize,
                char_size: SizePx { w: 100, h: 200 },
                balloon_size: SizePx { w: 50, h: 60 },
            },
            windowposition: None,
            restored: Vec::new(),
        }))
        .expect("受け手は生きている");
        rx
    });

    let built = builder(request(5, emo2_balloon_root()))
        .recv()
        .expect("差し替えた口は結果を 1 件返す")
        .expect("手元で作った結果");
    assert_eq!(
        (built.scope, built.sizes.char_size),
        (5, SizePx { w: 100, h: 200 })
    );
}

#[test]
fn a_poisoned_shell_lock_is_used_with_one_warn() {
    let request = request(2, emo2_balloon_root());
    let target = Arc::clone(&request.shell.target);
    let _ = std::thread::spawn(move || {
        let _held = target.lock().expect("錠は取れる");
        panic!("錠を握ったまま倒れる");
    })
    .join();
    assert!(request.shell.target.is_poisoned(), "前提: 錠が毒されている");

    let (built, lines) = capture_lines(LineFormat::LevelTargetFields, || build_scope(&request));
    assert!(built.is_ok(), "毒された錠でも中身で組める");
    let warns = lines
        .iter()
        .filter(|l| l.contains("level=WARN") && l.contains("scope_build_lock_poisoned"))
        .count();
    assert_eq!(warns, 1, "{lines:?}");
}
