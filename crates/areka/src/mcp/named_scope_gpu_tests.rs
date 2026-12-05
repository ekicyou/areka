//! descript に無いスコープの名指しで窓ができる通しと、上限を越える名指しの通し（実 GPU・x64 だけ接続）。
//!
//! 土台は `dump_surface` の側の [`crate::mcp::dump_surface::gpu_test_support`]（本番の起動・受け口の並び・
//! `Input`・`Update` の段・MCP の受け口をそのまま回す）。検体の emo2 は `char2.` 以降の鍵を持たないので、
//! 起動の窓はスコープ 0・1 だけで、`\p[3]` は descript に無いスコープを名指す。

use areka_placement::resolver::RectPx;
use areka_placement::seat::SeatMapForTest as _;
use areka_placement::seat_windows::{SeatStateForTest as _, SeatWindowsForTest as _};
use areka_session::ghost_switch_test_support::BALLOON;

use areka_mcp::tools::check_script::render;
use areka_mcp::tools::{ToolCall, ToolRequest, outcome, sakurascript};
use areka_sakura::ActorKey;
use bevy_ecs::world::World;
use tracing::Level;
use windows::Win32::Foundation::RECT;
use wintf::ecs::window::monitor::Monitor;

use crate::mcp::dump_surface::gpu_test_support::{GpuRig, read_picture};
use crate::mcp::dump_surface::judge;
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::target_map::shell_target;

/// emo2 の `surfaces.txt` に在る `element0` 1 枚の面（スコープ 3 もスコープ 0 と同じシェルを使う）。
const SURFACE: u32 = 1101;
/// descript に `char3` の無いスコープ 3 を名指し、面と文字を出す台本。
const NAMING: &str = r"\0\s[0]ひとりめ。\p[3]\s[1101]さんにんめ。\e";

/// 名指しの窓の置き場の材料を据える。本番は起動の窓を作る閉包が標準の位置の材料を席へ置き、主の画面は
/// 画面の表にあるが、土台は作業領域だけを合成して窓を生やすので、同じ準備の値と主の画面をここで足す。
fn seat_placement_materials(gpu: &mut GpuRig) {
    let work = RectPx {
        left: 0,
        top: 0,
        right: 3840,
        bottom: 2100,
    };
    let prepared = areka_placement::prepare_ghost_windows_with_work_area(
        &gpu.rig.root.ghost_dir("A"),
        &gpu.rig.root.balloon_dir(BALLOON),
        work,
        Some(96),
    )
    .expect("A の配置の準備");
    let world = &mut gpu.rig.world;
    world.put_first_seat_state(prepared.default_basis);
    let rect = RECT {
        left: work.left,
        top: work.top,
        right: work.right,
        bottom: work.bottom,
    };
    world.spawn(Monitor {
        handle: 1,
        bounds: rect,
        work_area: rect,
        dpi: 96,
        is_primary: true,
    });
}

fn wiring(world: &World) -> &RuntimeWiring {
    world
        .first_seat_map::<RuntimeWiring>()
        .expect("最初の席の結線")
}

fn window_scopes(world: &World) -> Vec<usize> {
    world.first_seat_windows().scopes().collect()
}

fn is_shown(world: &World, scope: u32, id: u32) -> bool {
    wiring(world)
        .presenter()
        .last_shown(shell_target(scope))
        .is_some_and(|(shown, pic)| shown == id && pic.is_some())
}

/// スコープの普通のバルーンの文字の面に、透明でない画素がある。
fn text_has_ink(world: &World, scope: u32) -> bool {
    let runtime = wiring(world).runtime().borrow();
    runtime
        .surface(&ActorKey::from(scope.to_string()))
        .and_then(|surface| surface.read_back(world).ok())
        .is_some_and(|bytes| bytes.as_chunks::<4>().0.iter().any(|p| p[3] != 0))
}

fn has_windows(world: &World, scope: usize) -> bool {
    let windows = world.first_seat_windows();
    windows.char_window(scope).is_some() && windows.balloon_window(scope).is_some()
}

/// `check_script` を本番の口へ渡し、答えを待つ（台詞の時計は止めたまま）。
fn check(gpu: &mut GpuRig, script: &str) -> Option<areka_mcp::ToolOutcome> {
    let args = areka_mcp::tools::check_script::Args {
        script: script.to_owned(),
        ghost_name: None,
    };
    let (request, pending) = ToolRequest::new(ToolCall::CheckScript(args.clone()));
    let ghost = crate::mcp::resolve::active(&gpu.rig.world)
        .into_iter()
        .next()
        .expect("A は起動中");
    crate::mcp::check_script::handle(&mut gpu.rig.world, &ghost, args, request.reply);
    gpu.answer_of(&pending).map(|a| a.outcome)
}

/// 定常の A に `sakurascript` で台本を送る（答えは後から届く）。
fn play(gpu: &mut GpuRig, script: &str) -> areka_mcp::tools::Pending {
    let args = sakurascript::Args {
        script: script.to_owned(),
        ghost_name: None,
        strict: None,
    };
    let (request, pending) = ToolRequest::new(ToolCall::Sakurascript(args.clone()));
    let ghost = crate::mcp::resolve::active(&gpu.rig.world)
        .into_iter()
        .next()
        .expect("A は起動中");
    crate::mcp::sakurascript::handle(&mut gpu.rig.world, &ghost, args, request.reply);
    pending
}

/// `check_script` は descript に無いスコープ 3 を名指す台本に 0 件の診断を返し、ゴーストに再生させない
/// （スコープ 3 の窓ができず、偽の SHIORI の呼び出しは関所の印のほかに増えない）。同じ台本をゴーストに
/// 再生させると、スコープ 3 の窓とバルーンができて面と文字が出て、`dump_surface`・`dump_balloon` が
/// スコープ 3 をスコープ 0・1 と同じ形で返す。
///
/// # 非空虚性
/// - `check_script` がスコープの診断を出すと 0 件でなく赤。台本を再生へ回すと窓ができて赤。
/// - 名指しで窓を作らなければ、窓も面も文字も出ず待ちが切れて赤。`dump_*` は「No such scope」で赤。
/// - 名指しの後の面の指令や文字を落とすと、面 1101 か文字の画素が出ず待ちが切れて赤。窓の出来上がりより
///   先に届いた面の指令を未装着の対象へ当てると ERROR が残って赤。
#[test]
fn naming_a_scope_missing_from_descript_makes_its_windows_and_check_script_stays_quiet() {
    let mut gpu = GpuRig::new(r"\0\s[0]\e", 96);
    seat_placement_materials(&mut gpu);
    let booted = gpu.frames_until(100, |world| {
        wiring(world).attached() && is_shown(world, 0, 0)
    });
    let boot_scopes = window_scopes(&gpu.rig.world);

    // ── check_script: 0 件の診断・再生しない ──
    let first = gpu.flush_to_shiori();
    let before = gpu.calls();
    let checked = check(&mut gpu, NAMING);
    gpu.frames(30);
    let second = gpu.flush_to_shiori();
    let after = gpu.calls();
    let after_check = window_scopes(&gpu.rig.world);

    // ── 再生: 名指しで窓とバルーンができ、面と文字が出る ──
    let ((played, appeared), events) = log_capture_kit::capture(|| {
        let played = play(&mut gpu, NAMING);
        let appeared = gpu.frames_until(100, |world| {
            has_windows(world, 3) && is_shown(world, 3, SURFACE) && text_has_ink(world, 3)
        });
        (played, appeared)
    });
    let errors: Vec<_> = events.iter().filter(|e| e.level == Level::ERROR).collect();
    let accepted = gpu.answer_of(&played).map(|a| a.outcome);
    let asked = gpu.dump_surface(Some(3), None);
    let surface = gpu.answer_of(&asked);
    let asked = gpu.dump_balloon(Some(3));
    let balloon = gpu.answer_of(&asked);
    let down = gpu.shutdown();

    assert_eq!(
        (booted, boot_scopes, first.is_some(), second.is_some()),
        (true, vec![0, 1], true, true),
        "（起動した, 起動の窓のスコープ, 前の関所, 後の関所）"
    );
    assert_eq!(
        (checked, after_check),
        (Some(render(&[], None)), vec![0, 1]),
        "（check_script の答え, 答えの後の窓のスコープ）"
    );
    assert_eq!(
        after.len(),
        before.len() + 1,
        "check_script の後に増えた呼び出しは関所の印だけ: {before:?} → {after:?}"
    );
    assert_eq!(
        (appeared, accepted, down),
        (true, Some(outcome::ok("")), true),
        "（スコープ 3 の窓・面・文字が出た, sakurascript の答え, 降ろせた）"
    );
    assert!(
        errors.is_empty(),
        "名指しから表示まで ERROR が無い: {errors:?}"
    );
    let surface = surface.expect("dump_surface の答え").outcome;
    let (is_error, text, _, _) = read_picture(&surface);
    assert_eq!(
        (is_error, text),
        (false, format!("OK:{}", judge::shown_text(3, SURFACE))),
        "dump_surface はスコープ 3 の今の見た目を返す"
    );
    let balloon = balloon.expect("dump_balloon の答え").outcome;
    let (is_error, text, _, _) = read_picture(&balloon);
    assert_eq!(
        (is_error, text),
        (false, format!("OK:{}", judge::balloon_text(3))),
        "dump_balloon はスコープ 3 のバルーンを返す"
    );
}

/// 上限（`i32::MAX`）を越えるスコープを名指して面と文字を出す台本が、その後ろのスコープ 0 の面まで
/// 最後まで進み、`scope_over_cap` の warn が 1 件だけで ERROR が 0 件。越えたスコープの窓は作らず、
/// 文字は持ち越さない。
///
/// # 非空虚性
/// - 上限越えで再生が止まれば、後ろの面 1101 が出ず待ちが切れて赤。
/// - 面の指令と文字の 2 つの合図ごとに warn を出すと 2 件で赤。上限越えの合図が表示の層や文字の層へ
///   届いて ERROR を残すと赤。
#[test]
fn naming_a_scope_over_the_cap_runs_to_the_end_with_one_warn() {
    const OVER: &str = "2147483648";
    let ((ran, scopes, carried, down), events) = log_capture_kit::capture(|| {
        let mut gpu = GpuRig::new(
            &format!(r"\0\s[0]\p[{OVER}]\s[0]読み捨て\0\s[{SURFACE}]おわり\e"),
            96,
        );
        let ran = gpu.frames_until(100, |world| is_shown(world, 0, SURFACE));
        gpu.frames(30);
        let scopes = window_scopes(&gpu.rig.world);
        let carried = wiring(&gpu.rig.world)
            .runtime()
            .borrow()
            .state()
            .actor_state(&ActorKey::from(OVER.to_owned()))
            .is_some();
        (ran, scopes, carried, gpu.shutdown())
    });
    let over_cap = events
        .iter()
        .filter(|e| e.level == Level::WARN && e.field_str("event") == Some("scope_over_cap"))
        .count();
    let errors: Vec<_> = events.iter().filter(|e| e.level == Level::ERROR).collect();

    assert_eq!(
        (ran, scopes, carried, down),
        (true, vec![0, 1], false, true),
        "（後ろの面まで進んだ, 窓のスコープ, 越えたスコープの文字を持ち越した, 降ろせた）"
    );
    assert_eq!(
        (over_cap, errors.len()),
        (1, 0),
        "（scope_over_cap の warn, ERROR）: {errors:?}"
    );
}
