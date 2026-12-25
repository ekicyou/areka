//! バルーンの表示の届け。
//!
//! フレームの終わり（提示の後）の届けの相で、表示層の照会 2 本（`target_visible`・`current_surface_id`）から
//! 「見えているバルーンの組」を作り、最後に kanade へ送った組と違うときだけ置き場のゴーストの
//! kanade へ `ExecutionState(Balloons(組))` を 1 件送る。表示の真実源は `EmoPresenter` のままで、
//! 台帳が覚えるのは「最後に何を送ったか」「番号が取れない旨を警告済みの scope」「scope ごとに最後に
//! 取れた番号（表示層の値の写し）」だけである。
//! 台帳は `RuntimeWiring::balloon_status`（ゴーストごとに新品）にあり、`frame_system` が提示の相の
//! 直後に [`run_status_report_phase`] を呼ぶ。窓の可視（可視性の相が発行済み）と箱の写し（同じ
//! フレームの提示で作り直し済み）がどちらもそのフレームの最終の姿になってから組を作るので、
//! 届けは画面から遅れない。
//!
//! 箱に文字が出ているスコープ（文字の層の `shown_boxes` が空でない）も、普通のバルーンの窓が
//! 見えているときと同じ形で組に載せる。
//!
//! 同じ相の、文字の層を借りる手前で、窓の知らせ（開いているか・面の番号・出番の世代）も前と違う
//! scope だけ置き場のゴーストの seriko へ送る。

use std::collections::{BTreeMap, BTreeSet};

use areka_emo_present::EmoPresenter;
use areka_emo_text::actor::TextLayerRuntime;
use areka_kanade::{BalloonBinding, ExecutionStateUpdate, KanadeMsg};
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_sakura::ActorKey;
use areka_seriko::StageNote;
use bevy_ecs::world::World;
use tracing::{debug, error, warn};

use super::{RuntimeWiring, resolve_frame_now};
use crate::session_hooks::SessionHooks;
use crate::target_map::balloon_target;

/// 最後に kanade へ送った組と、番号が取れない scope の警告済み集合と、最後に取れた番号
/// （ゴーストごと・`RuntimeWiring` が持つ）。
#[derive(Default)]
pub struct BalloonStatusLedger {
    last_sent: Vec<BalloonBinding>,
    surface_unknown_warned: BTreeSet<u32>,
    /// スコープ → 普通のバルーンの面の番号で、最後に取れたもの（表示層の値の写し）。
    last_surface: BTreeMap<u32, u32>,
    /// 文字の層を借りられない旨を記録済みか。
    runtime_busy_logged: bool,
    /// スコープ → 前に seriko へ知らせた窓の組。
    last_stage: BTreeMap<u32, StageTuple>,
    /// フレームをまたいで使い回す入れ物（中身は相の頭で作り直す）。
    scopes: Vec<u32>,
    stage_observed: Vec<StageObservation>,
    balloon_observed: Vec<BalloonObservation>,
    bindings: Vec<BalloonBinding>,
    surface_unknown: Vec<u32>,
    /// scope ごとの文字層の鍵（scope を初めて観測した時に 1 度だけ作る）。
    actors: BTreeMap<u32, ActorKey>,
}

impl BalloonStatusLedger {
    /// スコープ `scope` について覚えたこと（最後の面・知らせた窓の組・警告済み）を忘れる。
    pub(crate) fn forget_scope(&mut self, scope: u32) {
        self.last_surface.remove(&scope);
        self.last_stage.remove(&scope);
        self.surface_unknown_warned.remove(&scope);
        self.actors.remove(&scope);
    }

    /// 最後に届けた組に、見えているバルーンが 1 つでも在るか。
    pub(super) fn any_showing(&self) -> bool {
        !self.last_sent.is_empty()
    }

    /// スコープ `scope` の文字の層の鍵。
    pub(super) fn actor(&mut self, scope: u32) -> &ActorKey {
        self.actors
            .entry(scope)
            .or_insert_with(|| ActorKey::from(scope.to_string()))
    }
}

/// 窓の知らせの組（開いているか, 面の番号, 出番の世代）。
type StageTuple = (bool, u32, u64);

/// 1 scope の窓の観測（表示層の照会 3 本・表示層に装着済みの scope だけ）。
#[derive(Clone)]
struct StageObservation {
    scope: u32,
    open: bool,
    surface_id: Option<u32>,
    generation: u64,
}

/// 1 scope の観測（表示層の照会 2 本と、箱に文字が出ているか）。
pub struct BalloonObservation {
    scope: u32,
    visible: Option<bool>,
    surface_id: Option<u32>,
    box_showing: bool,
}

/// 観測列と「最後に取れた番号」から組を `bindings` に作り直す。`visible == Some(true)` または `box_showing` の scope だけを
/// `character_id = scope` で並べ（入力の順＝昇順）、番号が取れなかった警告の対象を `surface_unknown` に作り直す。
///
/// 番号は今の `surface_id`。取れないとき、窓が見えていれば 0 で警告の対象、箱だけなら覚えた番号（無ければ 0）で
/// 警告の対象にしない。
fn collect_bindings(
    observed: &[BalloonObservation],
    last_surface: &BTreeMap<u32, u32>,
    bindings: &mut Vec<BalloonBinding>,
    surface_unknown: &mut Vec<u32>,
) {
    bindings.clear();
    surface_unknown.clear();
    for o in observed
        .iter()
        .filter(|o| o.visible == Some(true) || o.box_showing)
    {
        let balloon_id = match o.surface_id {
            Some(id) => id,
            None if o.visible == Some(true) => {
                surface_unknown.push(o.scope);
                0
            }
            None => last_surface.get(&o.scope).copied().unwrap_or(0),
        };
        bindings.push(BalloonBinding {
            character_id: o.scope,
            balloon_id,
        });
    }
}

/// 届けの相。装着済みバルーンのスコープ（昇順）について組を作り、前と違うときだけ送る。
///
/// 文字の層を借りる手前で、窓の知らせ（[`report_stages`]）を seriko へ送る。
/// スコープの一覧は相の中で自分で作る（可視性の相の手元の一覧は使わない）。文字の層を借りられない
/// フレームは誤りの段で 1 度だけ記録して届けを次のフレームへ回し、借りられたら記録の印を戻す。
pub fn run_status_report_phase(wiring: &mut RuntimeWiring, seat: GhostSeatId, world: &World) {
    // `HashMap` の列挙順は不定なので、組の並びを決定論にするため昇順へ固定する。
    let ledger = &mut wiring.balloon_status;
    let mut scopes = std::mem::take(&mut ledger.scopes);
    scopes.clear();
    scopes.extend(wiring.balloon_models.keys().copied());
    scopes.sort_unstable();
    report_scopes(wiring, seat, world, &scopes);
    wiring.balloon_status.scopes = scopes;
}

fn report_scopes(wiring: &mut RuntimeWiring, seat: GhostSeatId, world: &World, scopes: &[u32]) {
    let ledger = &mut wiring.balloon_status;
    // 窓の知らせは文字の層を借りる手前（借りられないフレームでも届ける）。
    report_stages(&wiring.presenter, world, seat, ledger, scopes);
    let Ok(runtime) = wiring.runtime.try_borrow() else {
        if !ledger.runtime_busy_logged {
            ledger.runtime_busy_logged = true;
            error!(
                event = "balloon_status_runtime_busy",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                "文字の層を借りられないので、バルーンの組を届けるのを次のフレームへ回す"
            );
        }
        return;
    };
    ledger.runtime_busy_logged = false;
    report_balloons(&wiring.presenter, &runtime, world, seat, ledger, scopes);
}

/// 窓の知らせ。装着済みバルーンの
/// スコープ（昇順）ごとに表示層の照会 3 本（`target_visible`・`current_surface_id`・
/// `stage_generation`）を読み、前に知らせた組と違うときだけ置き場のゴーストの seriko へ送る。
///
/// 表示層に未装着の scope は知らせない（装着されたフレームで知らせる）。
pub fn report_stages(
    presenter: &EmoPresenter,
    world: &World,
    seat: GhostSeatId,
    ledger: &mut BalloonStatusLedger,
    scopes: &[u32],
) {
    let mut observed = std::mem::take(&mut ledger.stage_observed);
    observed.clear();
    observed.extend(scopes.iter().filter_map(|&scope| {
        let target = balloon_target(scope);
        Some(StageObservation {
            scope,
            open: presenter.target_visible(target)?,
            surface_id: presenter.current_surface_id(target),
            generation: presenter.stage_generation(target)?,
        })
    }));
    send_stages(world, seat, ledger, &observed);
    ledger.stage_observed = observed;
}

fn send_stages(
    world: &World,
    seat: GhostSeatId,
    ledger: &mut BalloonStatusLedger,
    observed: &[StageObservation],
) {
    let Some(frame_now) = resolve_frame_now(None, world) else {
        error!(
            event = "balloon_stage_no_frame_time",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "フレームの時刻が無いので、窓の知らせを seriko へ送らない"
        );
        return;
    };
    let sink = (SessionHooks::of(world).seriko_sink)(world, seat);
    report_stage_observed(
        ledger,
        observed,
        sink.map(|sink| move |note| sink.send_stage(note, frame_now)),
    );
}

/// 観測から先の段。送り手が無い（置き場にゴーストが居ない）フレームは台帳を変えずに見送り、
/// ゴーストが据わった最初のフレームで送る。
fn report_stage_observed(
    ledger: &mut BalloonStatusLedger,
    observed: &[StageObservation],
    send: Option<impl FnMut(StageNote)>,
) {
    let changed: Vec<(u32, StageTuple)> = observed
        .iter()
        .filter_map(|o| {
            let last = ledger.last_stage.get(&o.scope);
            // 隠すと表示層は今の面の番号を消す（`Hide`）。閉じた知らせは前に知らせた番号を運ぶ。
            let face = o.surface_id.or(last.map(|t| t.1)).unwrap_or(0);
            let tuple = (o.open, face, o.generation);
            (last != Some(&tuple)).then_some((o.scope, tuple))
        })
        .collect();
    if changed.is_empty() {
        return;
    }
    let Some(mut send) = send else {
        debug!(
            event = "balloon_stage_no_ghost",
            "置き場にゴーストが無いので、窓の知らせを seriko へ送るのを見送る"
        );
        return;
    };
    for (scope, tuple @ (open, face, generation)) in changed {
        send(StageNote::Balloon {
            scope: ActorKey::from(scope.to_string()),
            open,
            face,
            generation,
        });
        ledger.last_stage.insert(scope, tuple);
    }
}

/// 照会の配線: 表示層 2 本と文字の層の `shown_boxes` を引き、置き場のゴーストの kanade（本体の口）へ送る。
///
/// `scopes` は装着済みバルーンの scope 昇順（[`run_status_report_phase`] が作る）。
pub fn report_balloons(
    presenter: &EmoPresenter,
    runtime: &TextLayerRuntime,
    world: &World,
    seat: GhostSeatId,
    ledger: &mut BalloonStatusLedger,
    scopes: &[u32],
) {
    let mut observed = std::mem::take(&mut ledger.balloon_observed);
    observed.clear();
    for &scope in scopes {
        let actor = ledger.actor(scope);
        let target = balloon_target(scope);
        observed.push(BalloonObservation {
            scope,
            visible: presenter.target_visible(target),
            surface_id: presenter.current_surface_id(target),
            box_showing: !runtime.shown_boxes(actor).is_empty(),
        });
    }
    report_observed(world, seat, ledger, &observed);
    ledger.balloon_observed = observed;
}

/// 観測から先の段。照会を持たない檻が直接踏む。
fn report_observed(
    world: &World,
    seat: GhostSeatId,
    ledger: &mut BalloonStatusLedger,
    observed: &[BalloonObservation],
) {
    // 番号が取れた scope は、組を作る前に覚え直し、警告を再武装する（窓が見えていなくても覚える）。
    for o in observed {
        if let Some(id) = o.surface_id {
            ledger.last_surface.insert(o.scope, id);
            ledger.surface_unknown_warned.remove(&o.scope);
        }
    }
    let mut bindings = std::mem::take(&mut ledger.bindings);
    let mut surface_unknown = std::mem::take(&mut ledger.surface_unknown);
    collect_bindings(
        observed,
        &ledger.last_surface,
        &mut bindings,
        &mut surface_unknown,
    );

    // 取れない scope は scope ごとに 1 回だけ警告する。
    for &scope in &surface_unknown {
        if ledger.surface_unknown_warned.insert(scope) {
            warn!(
                event = "balloon_status_surface_unknown",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope, "見えているバルーンの番号が取れないので 0 として届ける"
            );
        }
    }
    ledger.surface_unknown = surface_unknown;

    if bindings == ledger.last_sent {
        ledger.bindings = bindings;
        return;
    }
    let Some(kanade) = (SessionHooks::of(world).kanade)(world, seat) else {
        // 切替の最中など。台帳を保ち、ゴーストが据わった最初のフレームで送る。
        debug!(
            event = "balloon_status_no_ghost",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "置き場にゴーストが無いので、バルーンの組を届けるのを見送る"
        );
        ledger.bindings = bindings;
        return;
    };
    let msg = KanadeMsg::ExecutionState(ExecutionStateUpdate::Balloons(bindings.clone()));
    if kanade.send(msg).is_ok() {
        debug!(
            event = "balloon_status_reported",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            bindings = ?bindings,
            "見えているバルーンの組を運行の側へ届けた"
        );
    } else {
        // 受け手が消えた kanade へ毎フレーム鳴らさないよう、台帳は更新する。
        error!(
            event = "balloon_status_send_failed",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            bindings = ?bindings,
            "運行の側へバルーンの組を渡せない（受け手が消えている）"
        );
    }
    ledger.bindings = std::mem::replace(&mut ledger.last_sent, bindings);
}

#[cfg(test)]
#[path = "status_report_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "status_report_stage_tests.rs"]
mod stage_tests;

// areka-runtime のテストと本体のテストの両方が使う補助。
#[cfg(any(test, feature = "test-support"))]
#[path = "status_report_test_support.rs"]
pub mod test_support;
