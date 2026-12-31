//! 常に手前の状態と、それを動かす取り出しの相。
//!
//! 台本のスレッドの受け口（`WindowStateCueSink`）が送った指令を、画面を持つ側で到着順に
//! 取り出し、ゴーストごとの状態（既定オフ）へ当てる。状態が変わったときはゴーストの窓の
//! 全部の entity に印 `StayOnTop` を付け外しし、wintf の帯の指令の列 `WindowBandQueue` へ
//! 入る・出るを積む。`\v` は状態を変えずに手前へ出すを積む。
//!
//! # 窓の正本が無い間は取り出さない
//!
//! 重なりの取り出しの相（`zorder_drain.rs`）と同じ作法である。`GhostWindows` が World に
//! 居ない間は `try_iter` を呼ばず、チャネルが保留を兼ねる（起動の台本の指令も落ちない）。
//!
//! # 正本の外の entity には触れない
//!
//! 印と列は `GhostWindows` の entity だけを指す（別のゴースト・メニュー・ツールチップに
//! 触れない）。

use std::sync::mpsc::Receiver;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use tracing::{debug, info};
use wintf::ecs::window::{BandOp, StayOnTop, WindowBandQueue};

use crate::window_state_cue::WindowStateDirective;
use areka_interface::seat_current::GhostSeatCurrent;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, in_seat_map};
use areka_placement::seat_windows::seat_windows;
use areka_placement::spawn::{GhostWindows, ScopeWindows};

/// ゴーストごとの常に手前の状態（`RuntimeWiring` の欄・既定＝受信端なし・オフ）。
///
/// `RuntimeWiring` と一緒に作り直される（ゴーストの切り替え・読み直し・終了）ので、新しい
/// ゴーストはオフから始まる。
#[derive(Default)]
pub struct StayOnTopState {
    /// 受け口と対の受信端（起動の結線が後から渡す・無ければ相は何もしない）。
    pub(super) rx: Option<Receiver<WindowStateDirective>>,
    /// 常に手前の状態（正本）。
    pub(super) on: bool,
}

impl StayOnTopState {
    /// 後から足したスコープの窓を今の状態に合わせる。印は窓を作るときに読まれ、初めから帯に入る。
    pub(super) fn join(&self, world: &mut World, added: &ScopeWindows) {
        if self.on {
            for window in [added.char_window, added.balloon_window] {
                world.entity_mut(window).insert(StayOnTop);
            }
        }
    }
}

/// 遷移の判断の結果。
#[derive(Debug, PartialEq, Eq)]
enum Transition {
    /// オフ→オン
    TurnOn,
    /// オン→オフ
    TurnOff,
    /// 状態と同じ指令（窓を動かさない）
    Unchanged { on: bool },
    /// `\v`（状態は変えない）
    Raise { on: bool },
}

/// 純関数：今の状態と指令から遷移を決める。
fn decide_transition(on: bool, directive: WindowStateDirective) -> Transition {
    match directive {
        WindowStateDirective::Raise => Transition::Raise { on },
        WindowStateDirective::StayOnTop { on: want } if want == on => Transition::Unchanged { on },
        WindowStateDirective::StayOnTop { on: true } => Transition::TurnOn,
        WindowStateDirective::StayOnTop { on: false } => Transition::TurnOff,
    }
}

/// Update の相：受信端を到着順に取り出して状態へ当てる。
///
/// 呼び手は `frame.rs` の重なりの取り出しの相の直後。
/// 当てる窓は `seat` の窓だけ（ほかの席の窓の常に手前は変えない）。
pub fn run_window_state_phase(state: &mut StayOnTopState, seat: GhostSeatId, world: &mut World) {
    let Some(rx) = state.rx.as_ref() else {
        return;
    };
    // 窓の正本が無い間はチャネルが保留を兼ねる（取り出さない）。
    let Some(windows) = seat_windows(world, seat) else {
        return;
    };
    let directives: Vec<WindowStateDirective> = rx.try_iter().collect();
    if directives.is_empty() {
        return;
    }
    let targets = live_targets(world, seat, windows);
    let ghost = ghost_name(world, Some(seat));
    for directive in directives {
        apply_directive(state, world, &targets, &ghost, directive);
    }
}

/// 全スコープのキャラクターとバルーン（隠れている窓も含めて、World にまだ居るものだけ）。
pub(super) fn live_targets(
    world: &World,
    seat: GhostSeatId,
    windows: &GhostWindows,
) -> Vec<Entity> {
    let registered: Vec<Entity> = windows
        .scopes()
        .flat_map(|scope| [windows.char_window(scope), windows.balloon_window(scope)])
        .flatten()
        .collect();
    let targets: Vec<Entity> = registered
        .iter()
        .copied()
        .filter(|entity| world.get_entity(*entity).is_ok())
        .collect();
    let dropped = registered.len() - targets.len();
    if dropped > 0 {
        debug!(
            seat = %seat,
            ghost = ghost_name(world, Some(seat)),
            dropped, "[window_state] 正本に載っているが World に居ない窓を飛ばす"
        );
    }
    targets
}

/// 指令 1 件を状態へ当て、印と帯の指令の列を動かし、記録する。
fn apply_directive(
    state: &mut StayOnTopState,
    world: &mut World,
    targets: &[Entity],
    ghost: &str,
    directive: WindowStateDirective,
) {
    match decide_transition(state.on, directive) {
        Transition::TurnOn | Transition::TurnOff => {
            let after = !state.on;
            for entity in targets {
                let mut entity = world.entity_mut(*entity);
                if after {
                    entity.insert(StayOnTop);
                } else {
                    entity.remove::<StayOnTop>();
                }
            }
            push_band_op(
                world,
                if after { BandOp::Enter } else { BandOp::Leave },
                targets,
            );
            info!(
                ghost,
                directive = directive_text(after),
                before = state_text(state.on),
                after = state_text(after),
                windows = targets.len(),
                "[window_state] 常に手前の状態が変わった"
            );
            state.on = after;
        }
        Transition::Unchanged { on } => {
            debug!(
                ghost,
                directive = directive_text(on),
                state = state_text(on),
                "[window_state] 常に手前の状態と同じ指令なので何もしない"
            );
        }
        Transition::Raise { on } => {
            push_band_op(world, BandOp::Raise, targets);
            debug!(
                ghost,
                band = if on { "topmost" } else { "normal" },
                windows = targets.len(),
                "[window_state] ゴーストの窓を今いる帯の最上へ出す"
            );
        }
    }
}

/// 帯の指令の列へ積む（資源が無ければ入れてから・本番で入れるのは確定段の結線）。
pub(super) fn push_band_op(world: &mut World, op: BandOp, targets: &[Entity]) {
    world
        .get_resource_or_insert_with(WindowBandQueue::default)
        .push(op, targets.to_vec());
}

/// オンのまま降ろした理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscardReason {
    /// アプリを終える
    Exit,
    /// ゴーストの切り替え（既定へ戻す道を含む）
    Switch,
    /// ゴーストの読み直し
    Reload,
}

/// オンのまま降ろすときだけ `info!` で残す（オフ・結線が無いなら何も書かない・状態は動かさない）。
///
/// 状態そのものは `RuntimeWiring` と一緒に消える。
pub fn log_stay_on_top_discard(world: &World, seat: GhostSeatId, reason: DiscardReason) {
    let on = in_seat_map::<super::RuntimeWiring>(world, seat)
        .is_some_and(|wiring| wiring.window_state.on);
    if !on {
        return;
    }
    let reason = match reason {
        DiscardReason::Exit => "exit",
        DiscardReason::Switch => "switch",
        DiscardReason::Reload => "reload",
    };
    info!(
        seat = %seat,
        ghost = ghost_name(world, Some(seat)),
        reason, "[window_state] 常に手前のまま降ろした（状態は捨てる）"
    );
}

/// 記録のゴーストの名（今のゴーストのフォルダの名・無ければ `-`）。
fn ghost_name(world: &World, seat: Option<GhostSeatId>) -> String {
    let current = seat
        .and_then(|seat| world.get_resource::<GhostSeatIndex>()?.entity(seat))
        .and_then(|entity| world.get::<GhostSeatCurrent>(entity));
    current
        .and_then(|c| c.0.ghost.folder.clone())
        .unwrap_or_else(|| "-".to_owned())
}

fn directive_text(on: bool) -> &'static str {
    if on { "stayontop" } else { "!stayontop" }
}

fn state_text(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

#[cfg(test)]
#[path = "window_state_tests.rs"]
mod tests;

// areka-runtime のテストと本体のテストの両方が使う補助。
#[cfg(any(test, feature = "test-support"))]
#[path = "window_state_test_support.rs"]
pub mod test_support;
