//! 実行系の側の起動。
//!
//! 起動の結線は「窓の側」（資産・presenter・文字の層・seriko・loop ticker・`RuntimeWiring`）と
//! 「実行系の側」（`GhostRuntime`）の 2 段に分かれる。窓の側が受け口の送出端の束
//! [`CueSinkSources`] を 1 度組み、[`boot_runtime`] が束の複製から sink（並びは
//! [`runtime_sinks`]）を組んで実行系を起こす。受信端が窓の側に無い線（readme・中断を禁じる旗・ゴーストの切替・シェル／バルーンの
//! 切替・読み直し・ゴーストの呼び出し）はここで新しく張り、実行系が成立したときだけ World へ据える——失敗したとき
//! World は変わらない。

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};

use areka_ghost::sink::{BootCueSink, BootKey};
use areka_ghost::{
    GhostBootError, GhostBootOptions, GhostRuntime, ShioriWiring, SystemVarWiring, TickerMode,
};
use areka_kanade::KanadeNotice;
use areka_parsers::charset::DefaultEncoding;
use bevy_ecs::world::World;
use tracing::{error, warn};

use crate::readme::readme_cue::ReadmeCueSink;
use areka_interface::cue_sinks::ScriptCueSinks;
use areka_runtime::RuntimeInputs;
use areka_runtime::balloon_face_cue::BalloonFaceCueSink;
use areka_runtime::call_cue::{CallCueSink, CallRequestRaw};
use areka_runtime::change_cue::{ChangeCueSink, ChangeRequestRaw};
use areka_runtime::move_cue::MoveCueSink;
use areka_runtime::other_ghost_cue::{OtherGhostCue, OtherGhostCueSink};
use areka_runtime::reload_args::ScriptReload;
use areka_runtime::reload_cue::ReloadCueSink;
use areka_runtime::scope_cue::{ScopeCueSink, ScopeGate};
use areka_runtime::skin_switch::SkinRequestRaw;
use areka_runtime::switch_cue::SwitchCueSink;
use areka_runtime::talk_clock::TalkClock;
use areka_runtime::talk_lifecycle::{BalloonLifecycleSink, TalkLifecycleSignal};
use areka_runtime::user_break_cue::{NoUserBreakCueSink, NoUserBreakSignal};
use areka_runtime::window_state_cue::WindowStateCueSink;
use areka_runtime::zorder_cue::ZOrderCueSink;

pub(crate) use areka_runtime::CueSinkSources;

/// 受信端が窓の側に無い線の手元の端（実行系の成立後にだけ World へ据える）。
struct RuntimeLines {
    readme_rx: Receiver<crate::readme::ReadmeRequest>,
    no_user_break_rx: Receiver<NoUserBreakSignal>,
    /// 中断を受け入れた UI が同じ線へ「中断された」を送る送出端の複製。
    user_break_lifecycle_tx: Sender<TalkLifecycleSignal>,
    change_rx: Receiver<ChangeRequestRaw>,
    switch_rx: Receiver<SkinRequestRaw>,
    reload_rx: Receiver<ScriptReload>,
    call_rx: Receiver<CallRequestRaw>,
    other_ghost_rx: Receiver<OtherGhostCue>,
}

/// 束の複製から sink の列を組む（並びは旗の順序の保証を担うので変えない）。
///
/// 0. スコープの名指し（先頭——名指しが、その後に続く合図より先に UI の線へ入るため）
/// 1. surface（seriko）2. 文字（1・2 は上限を越えるスコープの合図を落とす包みの中）3. `\![move]`
/// 4. 表示ライフサイクル（文字より**後**——起床旗 PRESENT が文字 cue より先に倒れないため）5. 重なり
/// 6. 開く系（readme）7. 中断を禁じる旗 8. ゴーストの切替 9. シェル／バルーンの切替 10. 読み直し 11. 常に手前
/// 12. ゴーストの呼び出し 13. バルーンの面 14. 他のゴーストとの線。
///
/// その後ろに、上の層が登録した受け口の列の複製（起動の鍵 `boot` を渡した物）が登録の順に続く。
///
/// 重なりから後ろはどれも「名前＋第 1 引数」で自分宛だけを拾い、文字 cue に依存しないため末尾に足して構わない。
fn runtime_sinks(
    world: &World,
    sources: &CueSinkSources,
    boot: BootKey,
) -> (Vec<Box<dyn BootCueSink>>, RuntimeLines) {
    let CueSinkSources {
        surface,
        text,
        clock,
        balloon_props,
        move_tx,
        lifecycle_tx,
        zorder_tx,
        window_state_tx,
        scope_tx,
    } = sources.clone();
    let (readme_tx, readme_rx) = std::sync::mpsc::channel();
    let (no_user_break_tx, no_user_break_rx) = std::sync::mpsc::channel();
    let (change_tx, change_rx) = std::sync::mpsc::channel();
    let (switch_tx, switch_rx) = std::sync::mpsc::channel();
    let (reload_tx, reload_rx) = std::sync::mpsc::channel();
    let (call_tx, call_rx) = std::sync::mpsc::channel();
    let (other_ghost_tx, other_ghost_rx) = std::sync::mpsc::channel();
    let user_break_lifecycle_tx = lifecycle_tx.clone();
    let mut sinks: Vec<Box<dyn BootCueSink>> = vec![
        Box::new(ScopeCueSink::new(scope_tx)),
        Box::new(ScopeGate::new(surface)),
        Box::new(ScopeGate::new(text)),
        Box::new(MoveCueSink::new(move_tx, clock.clone())),
        Box::new(BalloonLifecycleSink::new(lifecycle_tx, clock)),
        Box::new(ZOrderCueSink::new(zorder_tx)),
        Box::new(ReadmeCueSink::new(readme_tx)),
        Box::new(NoUserBreakCueSink::new(no_user_break_tx)),
        Box::new(ChangeCueSink::new(change_tx)),
        Box::new(SwitchCueSink::new(switch_tx)),
        Box::new(ReloadCueSink::new(reload_tx)),
        Box::new(WindowStateCueSink::new(window_state_tx)),
        Box::new(CallCueSink::new(call_tx)),
        Box::new(BalloonFaceCueSink::new(balloon_props)),
        Box::new(OtherGhostCueSink::new(other_ghost_tx)),
    ];
    if let Some(registered) = world.get_resource::<ScriptCueSinks>() {
        sinks.extend(registered.for_boot(boot));
    }
    let lines = RuntimeLines {
        readme_rx,
        no_user_break_rx,
        user_break_lifecycle_tx,
        change_rx,
        switch_rx,
        reload_rx,
        call_rx,
        other_ghost_rx,
    };
    (sinks, lines)
}

/// 束の複製から、パラレルの流れに複製する sink の列を組む（並びは [`runtime_sinks`] の中の順と同じ）。
///
/// 流れはトークの始まりと終わりを知らせないので、表示ライフサイクル・中断を禁じる旗・他のゴーストとの線は入れない。
/// ほかに入れない受け口は、流れでは読み捨てるタグの物である。
pub fn parallel_sinks(sources: &CueSinkSources) -> Vec<Box<dyn BootCueSink>> {
    vec![
        Box::new(ScopeCueSink::new(sources.scope_tx.clone())),
        Box::new(ScopeGate::new(sources.surface.for_parallel())),
        Box::new(ScopeGate::new(sources.text.for_parallel())),
        Box::new(MoveCueSink::new(
            sources.move_tx.clone(),
            sources.clock.clone(),
        )),
        Box::new(ZOrderCueSink::new(sources.zorder_tx.clone())),
        Box::new(WindowStateCueSink::new(sources.window_state_tx.clone())),
    ]
}

/// 起動の鍵を新しく振る（プロセスの中で同じ値を 2 度返さない）。
pub(crate) fn mint_boot_key() -> BootKey {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    BootKey(NEXT.fetch_add(1, Ordering::Relaxed))
}

/// 実行系の側の起動: 束の複製から sink（並びは [`runtime_sinks`] と [`parallel_sinks`]）を組み、交代モードの門つきで
/// （置き場が在れば）起こし、成立したら受信端を World へ据える。`Err` のとき World は変わっていない。
///
/// 停止通知の送出端は引数 `kanade_stop` をそのまま kanade へ渡す（ここでは channel を作らない）。
/// 戻りの鍵は、起こすたびに新しく振り（[`mint_boot_key`]）、登録された受け口へ渡した物と同じである。
/// 起動の由来は kanade の起動の根（`OnBoot`／`OnGhostChanged`／読み直し）の選択へ渡る。
pub fn boot_runtime(
    world: &mut World,
    inputs: RuntimeInputs,
    sources: &CueSinkSources,
    kanade_stop: Sender<KanadeNotice>,
    shell: Option<&str>,
) -> Result<(GhostRuntime, BootKey), GhostBootError> {
    let RuntimeInputs {
        ghost_root,
        balloon_root,
        shiori,
        ticker,
        app_profile_dir,
        boot_origin,
        roots: _,
    } = inputs;
    let boot = mint_boot_key();
    let (sinks, lines) = runtime_sinks(world, sources, boot);
    let boot_options = runtime_boot_options(
        ghost_root.clone(),
        shiori,
        sinks,
        parallel_sinks(sources),
        app_profile_dir,
        ticker,
    );
    let gate = crate::ghost_swap::gate::enroll(world);
    let shell = crate::shell_memory::boot_shell(world, &ghost_root, shell);
    let runtime = match areka_ghost::boot_with_gate(
        boot_options,
        Some(kanade_stop),
        boot_origin,
        shell,
        Some(&balloon_root),
        crate::write_failure::sender(world),
        gate,
    ) {
        Ok(runtime) => runtime,
        Err(err) => {
            crate::ghost_swap::gate::discard_pending(world);
            if crate::boot_config::is_benign_boot_error(&err) {
                warn!(
                    event = "runtime_boot_origin_missing",
                    error = %err,
                    "runtime: ghost boot の起点が見つかりません（実 sink 結線は不成立・帰結は呼び手が記録）"
                );
            } else {
                error!(
                    event = "runtime_boot_failed",
                    error = %err,
                    "runtime: ghost boot に失敗（実 sink 結線は不成立・帰結は呼び手が記録）"
                );
            }
            return Err(err);
        }
    };
    install_lines(world, &ghost_root, &runtime, lines, sources.clock.clone());
    Ok((runtime, boot))
}

/// 窓の在るゴーストの起動の選択肢（本番の [`boot_runtime`] と spine が同じ物を使う）。strict の判定は
/// 必ず入れる（無いと strict の記録が無言で 0 件になる）。
pub fn runtime_boot_options(
    ghost_root: std::path::PathBuf,
    shiori: ShioriWiring,
    sinks: Vec<Box<dyn BootCueSink>>,
    parallel_sinks: Vec<Box<dyn BootCueSink>>,
    app_profile_dir: Option<std::path::PathBuf>,
    ticker: TickerMode,
) -> GhostBootOptions {
    GhostBootOptions {
        strict_judges: areka_runtime::strict_judges::production(),
        ghost_root,
        default_encoding: DefaultEncoding::Ansi,
        shiori,
        sinks,
        parallel_sinks,
        system_vars: SystemVarWiring::FromSylphya,
        app_profile_dir,
        ticker,
    }
}

/// 実行系の成立後に受信端を World へ据える（どれもゴーストごとに新品・前の受信端は置き換わって落ちる）。
/// 切り替え・読み直しの受信端は席を据えるまで預ける。
/// 取り出しの系の登録は `ghost_session::register_systems` がプロセスに 1 度だけ行う。
fn install_lines(
    world: &mut World,
    ghost_root: &Path,
    runtime: &GhostRuntime,
    lines: RuntimeLines,
    clock: TalkClock,
) {
    let RuntimeLines {
        readme_rx,
        no_user_break_rx,
        user_break_lifecycle_tx,
        change_rx,
        switch_rx,
        reload_rx,
        call_rx,
        other_ghost_rx,
    } = lines;
    let readme_paths = crate::readme::resolve_path(ghost_root, runtime.mount().readme.as_deref());
    crate::readme::wire_readme(world, readme_paths, readme_rx);
    // 席を据える所（`put_session`・実行系の組み直し）がその席の表へ移す。
    crate::switch_seat::hold_switch_lines(world, change_rx, switch_rx, reload_rx, call_rx);
    crate::other_ghost_line::hold(world, other_ghost_rx);
    // 「最後に届けた旗」は新しい実行系の初期値から始まる。
    areka_input::user_break::wire_user_break(
        world,
        no_user_break_rx,
        user_break_lifecycle_tx,
        runtime.kanade().clone(),
        clock,
    );
}

#[cfg(test)]
#[path = "runtime_boot_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "runtime_boot_consumer_ledger_tests.rs"]
mod consumer_ledger_tests;

#[cfg(test)]
#[path = "runtime_boot_zorder_wiring_tests.rs"]
mod zorder_wiring_tests;
