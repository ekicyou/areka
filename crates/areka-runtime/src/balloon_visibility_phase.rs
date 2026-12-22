//! バルーン可視性の**配線層**（観測の収集・指令の発行・ログの出力）。
//!
//! 判断は親モジュールの純関数 [`decide`] が全て持つ。ここに置くのは「world と表示層から観測を
//! 集める」「判断が返した行動を発行する」「判断が返した事象をログへ写す」の 3 つだけで、
//! いつ出すか・いつ消すかの分岐は 1 つも持たない。
//!
//! # 1 フレームの手順
//!
//! ⑴ 表示ライフサイクル信号を全件取り出して列へ足し、フレームの時刻が来た物を頭から取り出す →
//! ⑵ scope ごとの観測を集める → ⑶ 自分が発行して
//! いない可視性の変化を前フレームとの差分で検出する → ⑷ [`decide`] を呼び、計測が動いている間は
//! 満了の時刻に、列の頭が待つ間はその時刻に合わせて次の起床を預ける → ⑸ 返った行動を発行する → ⑹ 返った事象をログへ写し、時間切れの知らせがあれば置き場のゴーストの kanade へ
//! 送る → ⑺ 不可視へ落ちた scope のポインタ滞在記録を掃除する。
//!
//! ⑶ が ⑷ より前にあるのは順序の都合ではなく必然である——[`decide`] は自分が積んだ遷移を
//! `prev_visible` へ書き込むため、その後で差分を取ると自分の発行が「外から来た変化」に化ける。
//!
//! # 縮退の向き
//!
//! 観測が取れなければ**抑止なし・エッジなし**として扱い（消えないまま固着
//! する側へ倒さない）、発行が失敗すれば**当該 scope だけ**を見送る（他 scope と会話を巻き込ま
//! ない）。いずれも記録の無い経路を作らない。

use std::cell::{Cell, Ref, RefCell};
use std::collections::BTreeMap;
use std::mem;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError};

use areka_emo_present::{EmoPresenter, PresentCommand};
use areka_emo_text::actor::{ShownBox, TextLayerRuntime};
use areka_emo_text::place::PlaceKey;
use areka_emo_text::scroll_marker::StopReason;
use areka_kanade::KanadeMsg;
use areka_sakura::held::HeldQueue;
use areka_sakura::{ActorKey, TalkId};
use bevy_ecs::prelude::With;
use bevy_ecs::world::World;
use dola::{TimePoint, TimeSpan};
use tracing::{error, info, warn};
use wintf::ecs::WindowDragging;
use wintf::ecs::common::{CachedQuery, with_cached_query};
use wintf::ecs::world::TickWaker;

use crate::balloon_hover::BalloonHover;
use crate::session_hooks::SessionHooks;
use crate::shell_box_hover::{ShellBoxHover, settle_box_hover};
use areka_placement::seat::{GhostSeatId, in_seat_map, in_seat_map_mut, seat_ghost_name};
use areka_placement::spawn::{BalloonWindowMarker, CharWindowMarker, GhostWindowMarker};

use super::super::frame::{RuntimeWiring, resolve_frame_now};
use super::super::target_map::{balloon_target, shell_target, window_scope};
use super::held::{head_wait, take_due};
use super::{
    BalloonVisibilityState, GlyphObservation, MeasurementOrigin, ScopeObservation,
    TalkLifecycleSignal, VisibilityAction, VisibilityLogEvent, VisibilityObservations,
    VisibilityTrigger, configured_timeout, decide, hide_reaches_boxes,
};

/// バルーン可視性の相（`frame_system` の相順から毎フレーム呼ばれる配線）。
///
/// # 相順の中での位置
///
/// drain（本フレームの表示指令の適用）の**直後**、窓寸 reconcile の**直前**に置く。3 つの
/// 制約が同時に効いている:
///
/// - 本フレームの `\b` 指令をすべて適用し終えた**後**でなければ、判断が見る「現に可視か」が
///   1 フレーム古い状態になる。
/// - 表示が積む窓寸要求を同一フレームで消化できるよう、窓寸 reconcile の**前**に置く
///   （非表示から表示へ移った時に窓寸が 1 フレーム遅れないこと）。
/// - 文字層の binding 再構築と描画より**上流**に置く。
///
/// # 事前条件
///
/// `RuntimeWiring` を world から取り出した状態（`frame_system` の内側）で呼ぶ。装着が未了で
/// `wiring.balloon_models` が空なら対象 scope がゼロ件となり、信号の取り出しだけを行って
/// 何も発行しない。panic しない。
pub fn run_balloon_visibility_phase(
    wiring: &mut RuntimeWiring,
    seat: GhostSeatId,
    world: &mut World,
) {
    // 文字層ランタイムは `Rc` を複製して受け取り、wiring の分解より前に借用を解く。
    let runtime = Rc::clone(wiring.runtime());
    let RuntimeWiring {
        presenter,
        lifecycle_rx,
        lifecycle_held,
        balloon_visibility: state,
        balloon_models,
        talk_ends,
        timed,
        ..
    } = wiring;

    // 対象 scope の母集合は装着済みバルーン（文字層スケール相と同一）。`HashMap` ゆえ列挙順は
    // 不定なので、観測・発行・ログの並びを決定論にするため昇順へ固定する。
    let mut scopes = mem::take(&mut state.phase_buffers.scopes);
    refresh_scopes(&mut scopes, balloon_models.keys().copied());

    // 進める相・文字の相と同じ関数でフレームの時刻を求める（override 無し＝本番）。
    let frame_now = resolve_frame_now(None, world);
    // 待ち時間はプロセスで一度だけ解決する（初回の呼び出しが起動時の 1 行を出す）。
    let timeout = configured_timeout();

    let arrived = drain_lifecycle(lifecycle_rx, state);
    // 届いた順を数える物なので、時刻で待たせずに線から取り出した時に数える。
    *talk_ends += arrived
        .iter()
        .filter(|s| matches!(s, TalkLifecycleSignal::TalkEnded { .. }))
        .count() as u64;
    let lifecycle = take_due(lifecycle_held, arrived, frame_now);
    let observations = collect_observations(
        presenter, &runtime, world, seat, &scopes, frame_now, lifecycle, state,
    );

    // 外因の遷移は `decide` が `prev_visible` を上書きする**前**に読む（モジュール doc の ⑶）。
    let mut hidden = log_external_transitions(state, &observations);

    let decision = decide(state, &observations, frame_now, timeout);
    for &talk in &decision.user_breaks {
        timed.get_mut().note_user_break(talk);
    }

    // 待ち時間の予約: タイムアウト計測が動いている間だけ、満了の時刻に合わせて
    // 次の起床を預ける。預けられる期限は最も早い 1 つだけで、到来すると倒れる——だから
    // 待っている限り**本相が走るたびに預け直す**。1 度預けて済ませると、後から預けられた
    // 別の期限に押し出されたときに黙って落ちる。
    match visibility_wake(frame_now, state.deadline, state.prev_suppressed) {
        VisibilityWake::At(at) => TickWaker::new().wake_at(at),
        VisibilityWake::Now => TickWaker::new().wake(),
        VisibilityWake::None => {}
    }
    // 列の頭の知らせが待つ時刻にも同じ枠で預ける（枠は早い方を残す）。
    if let Some(at) = head_deadline(lifecycle_held, frame_now) {
        TickWaker::new().wake_at(at);
    }

    let issued = issue_actions(
        presenter,
        world,
        &runtime,
        state,
        &observations,
        &decision.actions,
    );
    hidden.extend(issued.hidden.iter().copied());

    emit_visibility_logs(&decision.logs, &issued.not_shown);
    // 知らせは隠す発行を済ませた後に送る。
    notify_timeout(world, seat, decision.timeout_notice);
    clear_hover_residency(world, seat, &hidden);
    state.phase_buffers.scopes = scopes;
    state.phase_buffers.observed = observations.scopes;
}

/// フレームをまたいで使い回す入れ物（中身は使うたびに作り直し、判断はその前の中身を読まない）。
#[derive(Debug, Default)]
pub(super) struct PhaseBuffers {
    /// 装着済みバルーンの scope（昇順）。
    scopes: Vec<u32>,
    /// scope ごとの文字層の鍵（scope を初めて観測した時に 1 度だけ作る）。
    actors: BTreeMap<u32, ActorKey>,
    /// `scopes` と同じ並びの箱の観測。
    boxes: Vec<(bool, bool)>,
    /// 箱に文字が出ている scope。
    box_scopes: Vec<u32>,
    /// 前フレームの観測の表（同じ scope の欄は上書きするので、表が変わらなければ確保しない）。
    observed: BTreeMap<u32, ScopeObservation>,
    /// 時間切れの判定が数える、窓か箱が見えている scope。
    pub(super) visible: Vec<u32>,
}

impl PhaseBuffers {
    pub(super) fn forget_scope(&mut self, scope: u32) {
        self.actors.remove(&scope);
    }
}

/// 装着済みバルーンの scope の昇順の列を、鍵の集まりが変わった時だけ組み直す。
fn refresh_scopes(scopes: &mut Vec<u32>, attached: impl ExactSizeIterator<Item = u32> + Clone) {
    if attached.len() == scopes.len()
        && attached
            .clone()
            .all(|scope| scopes.binary_search(&scope).is_ok())
    {
        return;
    }
    scopes.clear();
    scopes.extend(attached);
    scopes.sort_unstable();
}

// ---------------------------------------------------------------------------
// 待ち時間の預け方（純判断）
// ---------------------------------------------------------------------------

/// 桁外れに遠い期限の頭打ち（1 時間）。
///
/// 待ち時間の値そのものに上限は無い。遠すぎる期限はここで切る——早く起きて預け直すだけで、
/// 可視性の判断は 1 つも変わらない。
const MAX_WAIT: TimeSpan = TimeSpan::from_millis(3_600_000);

/// 待ち時間の起こし方（[`visibility_wake`] の答え）。
#[derive(Debug, Clone, Copy, PartialEq)]
enum VisibilityWake {
    /// まだ待ち時間が残っている——この時刻に起こす。
    At(TimePoint),
    /// 期限は既に来ていて抑止も無い——次の画面更新で見直す。
    Now,
    /// 計測していない——何も預けない。
    None,
}

/// 満了予定とフレームの時刻と抑止の有無から「次にいつ起きるか」を決める純判断（時計に触れない）。
///
/// 計測が動いていない（フレームの時刻が無い・満了予定なし）フレームでは何も預けない——待つ相手が
/// 居ないのに起きても、判断は同じ答えを返すだけである。
fn visibility_wake(
    frame_now: Option<TimePoint>,
    deadline: Option<TimePoint>,
    suppressed: bool,
) -> VisibilityWake {
    let (Some(now), Some(deadline)) = (frame_now, deadline) else {
        return VisibilityWake::None;
    };
    if deadline > now {
        VisibilityWake::At(deadline.min(now + MAX_WAIT))
    } else if suppressed {
        // 抑止の解けはポインタとドラッグの入力か cue がフレームを起こし、そのフレームで計り直す。
        VisibilityWake::None
    } else {
        VisibilityWake::Now
    }
}

/// 列の頭の知らせが待つ時刻に起こす時刻（純判断・上限で切る）。待つ物が無いかフレームの時刻が無ければ `None`。
fn head_deadline(
    held: &HeldQueue<TalkLifecycleSignal>,
    frame_now: Option<TimePoint>,
) -> Option<TimePoint> {
    Some(frame_now? + head_wait(held, frame_now)?.min(MAX_WAIT))
}

// ---------------------------------------------------------------------------
// ⑴ 表示ライフサイクル信号の取り出し
// ---------------------------------------------------------------------------

/// 受信端に溜まった信号を**全件**取り出す。
///
/// 受け取った信号が計測へ及ぼす作用（会話開始での破棄・占有終端の更新）は判断中核が担うため、
/// ここは運ぶだけである。切断は復旧しない片道の状態なので誤りレベルで 1 回だけ記録する
/// （毎フレーム鳴らすと、切断後のログが誤りレベルの行で埋まる）。切断済みチャネルでも
/// 保留中の値は先に返るため、**取り残しは生じない**。
fn drain_lifecycle(
    rx: &Receiver<TalkLifecycleSignal>,
    state: &mut BalloonVisibilityState,
) -> Vec<TalkLifecycleSignal> {
    let mut signals = Vec::new();
    loop {
        match rx.try_recv() {
            Ok(signal) => signals.push(signal),
            Err(TryRecvError::Empty) => break,
            Err(TryRecvError::Disconnected) => {
                if !state.lifecycle_disconnect_logged {
                    state.lifecycle_disconnect_logged = true;
                    error!(
                        "[balloon-visibility] 表示ライフサイクル信号の受信端が切断された（以後の会話の占有終端を観測できない＝タイムアウト計測は始まらず表示を保持する）"
                    );
                }
                break;
            }
        }
    }
    signals
}

// ---------------------------------------------------------------------------
// ⑵ 観測の収集
// ---------------------------------------------------------------------------

/// 本フレームの観測スナップショットを組む。
///
/// 観測が取れない軸は `None` として運ぶ——判断中核がそれを「エッジなし」「抑止なし」へ写す。
/// ここで既定値へ潰すと、観測できないことが判断の根拠に化ける。
#[allow(clippy::too_many_arguments)]
fn collect_observations(
    presenter: &EmoPresenter,
    runtime: &Rc<RefCell<TextLayerRuntime>>,
    world: &mut World,
    seat: GhostSeatId,
    scopes: &[u32],
    frame_now: Option<TimePoint>,
    lifecycle: Vec<TalkLifecycleSignal>,
    state: &mut BalloonVisibilityState,
) -> VisibilityObservations {
    if scopes.is_empty() {
        // 装着済みバルーンが 1 つも無い（attach 未了・またはバルーンを持たない構成）。観測する
        // 相手が居ないので観測の失敗も起こり得ない——ここで表示層や world を覗くと「起動直後の
        // 全フレームに観測失敗が 1 件出る」という嘘の記録になる。信号だけは畳み込みへ渡す。
        return VisibilityObservations {
            lifecycle,
            ..VisibilityObservations::default()
        };
    }

    let runtime = borrow_runtime(runtime, state);
    // 箱の観測（文字が出ているか・その上の滞在）。滞在は観測の直前に毎フレーム整える。
    // ドラッグ中の観測と記録の書き戻しは world の可変借用を要するため、ポインタ配線の共有借用
    // より先に済ませる。
    let buffers = &mut state.phase_buffers;
    for &scope in scopes {
        buffers
            .actors
            .entry(scope)
            .or_insert_with(|| ActorKey::from(scope.to_string()));
    }
    observe_boxes(
        world,
        seat,
        runtime.as_deref(),
        scopes,
        &buffers.actors,
        &mut state.observation_failure_logged.box_hover,
        &mut buffers.boxes,
    );
    buffers.box_scopes.clear();
    buffers.box_scopes.extend(
        scopes
            .iter()
            .zip(&buffers.boxes)
            .filter(|(_, (showing, _))| *showing)
            .map(|(&scope, _)| scope),
    );
    let dragging =
        observe_dragging(world, seat) || observe_shell_dragging(world, seat, &buffers.box_scopes);
    let hover_wiring = observe_hover_wiring(world, seat, state);

    let mut observed = mem::take(&mut state.phase_buffers.observed);
    observed.retain(|scope, _| scopes.contains(scope));
    let buffers = &state.phase_buffers;
    for (&scope, &(box_showing, box_hovered)) in scopes.iter().zip(&buffers.boxes) {
        let actor = &buffers.actors[&scope];
        let target = balloon_target(scope);
        let Some(visible) = presenter.target_visible(target) else {
            observed.remove(&scope);
            // 判断の真実源が引けない scope（表示層に target が無い）。第 2 の帳簿で代用せず、
            // 理由を記録して**当該 scope だけ**を見送る。同じ縮退が続く間の記録は 1 回。
            if state
                .observation_failure_logged
                .unattached_scopes
                .insert(scope)
            {
                error!(
                    seat = %seat,
                    ghost = seat_ghost_name(world, seat),
                    scope,
                    ?target,
                    "[balloon-visibility] 表示層に当該 scope の target が無く可視状態を観測できない → 本 scope の判断を見送る"
                );
            }
            continue;
        };
        // 観測が戻ったら次の縮退で再び 1 回鳴らせるよう武装し直す。
        state
            .observation_failure_logged
            .unattached_scopes
            .remove(&scope);

        observed.insert(
            scope,
            ScopeObservation {
                // グリフ数はフレームの時刻の関数である。時刻が無いフレーム（`FrameTime` の無い世界）は
                // 観測できない＝エッジなしとして扱う（`decide` のタイムアウト評価も同じ理由で休む）。
                // 判断中核は「表示終了信号が 1 件も無いのに可視コンテンツが現れた」ことの記録を現在時刻が
                // 分かるフレームでしか作らないが、現在時刻が無ければ表示のエッジ自体が立たないので
                // 記録の取りこぼしは起こらない。
                //
                // 消去の回数は数と同じ借用・同じ条件でだけ組にして運ぶ（片方だけが進む記憶を作らない）。
                //
                // 数は普通のバルーンの窓に今出ている文字の数（シェルの窓がいま表示している絵に
                // 箱があれば 0）。箱のある絵では窓を出さず、箱の無い絵へ替わると出る。絵の番号は
                // 表示層から引き、台本の `\s` の受け取りには従わない。
                visible_glyphs: runtime
                    .as_ref()
                    .zip(frame_now)
                    .map(|(rt, t)| GlyphObservation {
                        count: rt.balloon_shown_glyphs(
                            actor,
                            presenter.current_surface_id(shell_target(scope)),
                            t,
                        ),
                        clear_count: rt.state().clear_count(actor),
                    }),
                visible,
                hover: combine_hover(
                    hover_wiring.map(|w| w.is_balloon_hovered(scope as usize)),
                    box_hovered,
                ),
                box_showing,
                append_text: runtime.as_ref().and_then(|rt| rt.added_append_text(actor)),
            },
        );
    }

    VisibilityObservations {
        scopes: observed,
        lifecycle,
        dragging,
    }
}

/// 文字層ランタイムを借りる（失敗は誤りレベルで 1 回・当該フレームは「グリフ観測なし」）。
fn borrow_runtime<'r>(
    runtime: &'r Rc<RefCell<TextLayerRuntime>>,
    state: &mut BalloonVisibilityState,
) -> Option<Ref<'r, TextLayerRuntime>> {
    match runtime.try_borrow() {
        Ok(borrowed) => {
            state.observation_failure_logged.runtime = false;
            Some(borrowed)
        }
        Err(_) => {
            if !state.observation_failure_logged.runtime {
                state.observation_failure_logged.runtime = true;
                error!(
                    "[balloon-visibility] 文字層ランタイムを借用できない → 本フレームは可視グリフ数を観測せず、表示状態を変えない"
                );
            }
            None
        }
    }
}

/// 席のポインタ滞在の照会先（`BalloonHover`）を引く（不在は抑止なし・記録は 1 回）。
fn observe_hover_wiring<'w>(
    world: &'w World,
    seat: GhostSeatId,
    state: &mut BalloonVisibilityState,
) -> Option<&'w BalloonHover> {
    match in_seat_map::<BalloonHover>(world, seat) {
        Some(wiring) => {
            state.observation_failure_logged.hover_wiring = false;
            Some(wiring)
        }
        None => {
            if !state.observation_failure_logged.hover_wiring {
                state.observation_failure_logged.hover_wiring = true;
                error!(
                    seat = %seat,
                    ghost = seat_ghost_name(world, seat),
                    "[balloon-visibility] ポインタ配線が world に無くバルーンへの滞在を観測できない → 抑止なしとして扱う"
                );
            }
            None
        }
    }
}

/// scope ごとの箱の観測 `(箱に文字が出ているか, 文字の出ている箱の上に滞在しているか)` を
/// `scopes` と同じ並びで `boxes` へ書く。`actors` は `scopes` のすべての scope の鍵を持つ。
///
/// 文字層ランタイムを借りられなかったフレームは写しが読めないので、どちらも偽とし、滞在の記録も
/// 整えない（借用の失敗は [`borrow_runtime`] が記録済み）。この偽は「箱に文字が無い」の意味では
/// ない——同じフレームは文字の数も観測できず、判断中核はそれを見て時間切れの計測に触れない。
fn observe_boxes(
    world: &mut World,
    seat: GhostSeatId,
    runtime: Option<&TextLayerRuntime>,
    scopes: &[u32],
    actors: &BTreeMap<u32, ActorKey>,
    missing_logged: &mut bool,
    boxes: &mut Vec<(bool, bool)>,
) {
    boxes.clear();
    let Some(runtime) = runtime else {
        boxes.resize(scopes.len(), (false, false));
        return;
    };
    let mut hover = in_seat_map_mut::<ShellBoxHover>(world, seat);
    boxes.extend(scopes.iter().map(|&scope| {
        observe_scope_boxes(
            runtime.shown_boxes(&actors[&scope]),
            hover.as_deref_mut(),
            scope,
            missing_logged,
        )
    }));
}

/// 1 scope の箱の観測。滞在の記録は、居る箱の文字が消えていれば無しへ整えて書き戻してから読む
/// （ポインタが動かなくても、消えた箱の滞在が待ちを止め続けないため）。
///
/// 記録（`ShellBoxHover`）が無ければ滞在なしとして扱う。失う観測があるのは箱に文字が出ている
/// ときだけなので、記録はそのときに 1 度だけ出し、記録が戻れば武装し直す。
fn observe_scope_boxes(
    shown: &[ShownBox],
    hover: Option<&mut ShellBoxHover>,
    scope: u32,
    missing_logged: &mut bool,
) -> (bool, bool) {
    let showing = !shown.is_empty();
    let hovered = match hover {
        Some(hover) => {
            *missing_logged = false;
            let settled = settle_box_hover(hover.get(scope as usize), shown);
            let hovered = settled.is_some();
            hover.set(scope as usize, settled);
            hovered
        }
        None => {
            if showing && !*missing_logged {
                *missing_logged = true;
                error!(
                    scope,
                    "[balloon-visibility] 箱の上の滞在の記録が world に無く、文字の出ている箱への滞在を観測できない → 滞在なしとして扱う"
                );
            }
            false
        }
    };
    (showing, hovered)
}

/// 滞在＝バルーンの窓の上、または文字の出ている箱の上。
/// 窓の滞在が観測できなくても箱の上に居れば滞在あり。どちらも無ければ窓の観測のまま。
fn combine_hover(window: Option<bool>, on_box: bool) -> Option<bool> {
    if on_box { Some(true) } else { window }
}

/// 窓の席が `seat` か（席の印の無い窓はどの席の窓でもない）。
fn in_seat(owner: Option<&GhostWindowMarker>, seat: GhostSeatId) -> bool {
    owner.is_some_and(|o| o.seat == seat)
}

/// 席 `seat` のいずれかのバルーン窓がドラッグ中か。
///
/// `WindowDragging` はドラッグの全期間に載る窓 entity のマーカーで、バルーンではドラッグ対象が
/// 窓 entity そのものゆえ `BalloonWindowMarker` との連言で判定できる。借用や不在の資源を経由
/// しないため「観測できない」状態を持たない。
fn observe_dragging(world: &mut World, seat: GhostSeatId) -> bool {
    thread_local! {
        static DRAGGING: CachedQuery<
            Option<&'static GhostWindowMarker>,
            (With<BalloonWindowMarker>, With<WindowDragging>),
        > = const { Cell::new(None) };
    }
    with_cached_query(&DRAGGING, world, |q, world| {
        q.iter(world).any(|owner| in_seat(owner, seat))
    })
}

/// 席 `seat` の、箱に文字が出ている scope（`box_scopes`）のシェルの窓のどれかがドラッグ中か。
/// 箱の文字はシェルの窓に描かれるので、その窓のドラッグも
/// バルーン窓のドラッグと同じく待ちを止める。箱に文字が出ていない scope のシェルの窓は数えない。
/// 標識は [`observe_dragging`] と同じ `WindowDragging` を、
/// シェルの窓の `CharWindowMarker` との連言で読む。
fn observe_shell_dragging(world: &mut World, seat: GhostSeatId, box_scopes: &[u32]) -> bool {
    thread_local! {
        static SHELL_DRAGGING: CachedQuery<
            (&'static CharWindowMarker, Option<&'static GhostWindowMarker>),
            With<WindowDragging>,
        > = const { Cell::new(None) };
    }
    !box_scopes.is_empty()
        && with_cached_query(&SHELL_DRAGGING, world, |q, world| {
            q.iter(world).any(|(marker, owner)| {
                in_seat(owner, seat)
                    && window_scope(marker.scope).is_some_and(|s| box_scopes.contains(&s))
            })
        })
}

// ---------------------------------------------------------------------------
// ⑶ 自分が発行していない可視性の変化（「明示指令」）
// ---------------------------------------------------------------------------

/// 前フレームの記憶と本フレームの観測の差分を `trigger=explicit` として記録し、不可視へ落ちた
/// scope を返す（返り値はポインタ滞在の掃除対象）。
///
/// `\b[-1]` の明示的な非表示や、面切替が全透明へ退化して確立が取り消された場合がここに現れる。
/// 明示指令のログは本コントローラが一元に出し、表示層側のログ水準・
/// 書式には手を入れない。初見の scope は比較相手が無いため何も出さない（起動直後に全 scope 分の
/// 「変化した」が出るのを避ける）。
fn log_external_transitions(
    state: &BalloonVisibilityState,
    observations: &VisibilityObservations,
) -> Vec<u32> {
    let mut hidden = Vec::new();
    for (&scope, observed) in &observations.scopes {
        let Some(previous) = state.per_scope.get(&scope) else {
            continue;
        };
        if previous.prev_visible == observed.visible {
            continue;
        }
        info!(
            scope,
            trigger = VisibilityTrigger::Explicit.as_str(),
            visible = observed.visible,
            "[balloon-visibility] 本制御が発行していない可視状態の変化を検出"
        );
        if !observed.visible {
            hidden.push(scope);
        }
    }
    hidden
}

// ---------------------------------------------------------------------------
// ⑸ 行動の発行
// ---------------------------------------------------------------------------

/// 発行の結果（後段のログと掃除が要る分だけ）。
struct IssueOutcome {
    /// 実際に不可視化した scope（ポインタ滞在の掃除対象）。
    hidden: Vec<u32>,
    /// 表示を発行したのに可視にならなかった scope（遷移として名乗らない・巻き戻し済み）。
    not_shown: Vec<u32>,
}

/// 判断が返した行動を表示層へ発行する。
///
/// 表示は分離された可視化の専用入口 `show_target`、非表示は既存の漏斗
/// `apply(PresentCommand::Hide)` を通す（非表示側の新しい入口は作らない）。
/// 非表示が触るのはバルーン窓の可視性と現サーフェスだけで、内容の合成キャッシュ・会話状態・
/// キャラクター窓には触れない。
///
/// 隠す契機が箱に届くとき（[`hide_reaches_boxes`]・中断の届く先は判断が畳んだ後の値）は、
/// 同じ scope の箱を隠す印も立てる。窓の非表示は列挙した scope すべてへ
/// 発行する——箱だけが出ていた scope の窓は既に不可視で、非表示は冪等である。
///
/// 中断と同じフレームに始まった追記が字を足していなければ、箱を隠す印が立つ。そのフレームに増えた
/// 字は中断した台詞の物なので、続く表示の発行を見送る。
fn issue_actions(
    presenter: &mut EmoPresenter,
    world: &mut World,
    runtime: &Rc<RefCell<TextLayerRuntime>>,
    state: &mut BalloonVisibilityState,
    observations: &VisibilityObservations,
    actions: &[VisibilityAction],
) -> IssueOutcome {
    let mut hidden = Vec::new();
    let mut not_shown = Vec::new();
    let mut text_hidden = Vec::new();
    for action in actions {
        match action {
            VisibilityAction::Show { scope } if text_hidden.contains(scope) => {
                if let Some(previous) = state.per_scope.get_mut(scope) {
                    previous.prev_visible = false;
                }
                not_shown.push(*scope);
            }
            VisibilityAction::Show { scope } => {
                if !issue_show(presenter, world, *scope) {
                    roll_back_show(state, observations, *scope);
                    not_shown.push(*scope);
                }
            }
            VisibilityAction::HideScopes { scopes, trigger } => {
                for &scope in scopes {
                    presenter.apply(
                        world,
                        PresentCommand::Hide {
                            target: balloon_target(scope),
                            reply: None,
                        },
                    );
                    hidden.push(scope);
                }
                let reaches_boxes = hide_reaches_boxes(*trigger, state.break_covers_boxes);
                text_hidden.extend(hide_scope_boxes(
                    runtime,
                    scopes,
                    *trigger,
                    reaches_boxes,
                    state.broken_talk_start(),
                ));
            }
        }
    }
    IssueOutcome { hidden, not_shown }
}

// ---------------------------------------------------------------------------
// ⑺ ポインタ滞在記録の掃除
// ---------------------------------------------------------------------------

/// 不可視へ落ちた scope のポインタ滞在の記録を落とす。
///
/// 不可視の間はポインタの離脱通知が届かないため、滞在の記録を残したままにすると抑止が真のまま
/// 固着して二度と消えないバルーンが生まれる。`BalloonHover` の不在は掃除する相手が無いだけで
/// あり、観測できなかったことは既に収集時に記録済みなのでここでは黙って戻る。
fn clear_hover_residency(world: &mut World, seat: GhostSeatId, scopes: &[u32]) {
    if scopes.is_empty() {
        return;
    }
    let Some(wiring) = in_seat_map_mut::<BalloonHover>(world, seat) else {
        return;
    };
    for &scope in scopes {
        wiring.clear_balloon_hover(scope as usize);
    }
}

/// 隠した scope の普通のバルーンの手動の位置を捨て、隠す契機が
/// 箱に届くなら（`reaches_boxes`）箱の手動の位置も捨てて箱を隠す印を立てる（印は次の台詞の頭で
/// 文字の層が自分で下ろす）。時間切れの数え方には触らない。返すのは印の立っている scope。
///
/// `broken_talk_start`（中断したトークの始まり）が在れば、そのトークの追記で足された字も中断した
/// 台詞の物なので、文字の層に追記を閉じさせてから隠す。
///
/// 文字層ランタイムを借りられなければ当該の行動だけを見送って誤りレベルで記録する（印が
/// 立たないので、箱の文字は次の判断まで出たまま＝消えない側の縮退）。
fn hide_scope_boxes(
    runtime: &Rc<RefCell<TextLayerRuntime>>,
    scopes: &[u32],
    trigger: VisibilityTrigger,
    reaches_boxes: bool,
    broken_talk_start: Option<TimePoint>,
) -> Vec<u32> {
    let Ok(mut runtime) = runtime.try_borrow_mut() else {
        error!(
            ?scopes,
            trigger = trigger.as_str(),
            "[balloon-visibility] 文字層ランタイムを借用できず箱を隠す印を立てられない → 本フレームは箱を隠さない"
        );
        return Vec::new();
    };
    if let Some(start) = broken_talk_start {
        runtime.close_append(start);
    }
    let mut hidden = Vec::new();
    for &scope in scopes {
        let actor = ActorKey::from(scope.to_string());
        if reaches_boxes {
            runtime.forget_manual_of(&actor, StopReason::Hidden);
            if runtime.hide_boxes(&actor) {
                hidden.push(scope);
            }
        } else {
            runtime.forget_manual_at(&PlaceKey::balloon(&actor), StopReason::Hidden);
        }
    }
    hidden
}

/// 1 scope の表示を発行し、**実際に可視になったか**を返す。
///
/// 成否を発行の戻り値だけで決めないのは、`show_target` が全透明への退化を正常な縮退として
/// `Ok` で返すためである（出す内容が無いので可視性を付与しない）。可視かどうかの真実源は
/// あくまで表示層の照会であり、ここでも第 2 の帳簿を作らない。
fn issue_show(presenter: &mut EmoPresenter, world: &mut World, scope: u32) -> bool {
    let target = balloon_target(scope);
    let issued = presenter.show_target(world, target);
    let visible = presenter.target_visible(target) == Some(true);
    match issued {
        Ok(()) if visible => true,
        Ok(()) => {
            // 発行そのものは通ったが可視になっていない（出す内容が無い＝全透明への退化）。
            // 失敗ではないので誤りレベルには上げず、遷移として名乗ることもしない。
            warn!(
                scope,
                ?target,
                trigger = VisibilityTrigger::Content.as_str(),
                "[balloon-visibility] 表示を発行したが可視にならなかった（出す内容が無い）→ 不可視のまま次のエッジを待つ"
            );
            false
        }
        Err(error) => {
            error!(
                scope,
                ?target,
                error = %error,
                trigger = VisibilityTrigger::Content.as_str(),
                "[balloon-visibility] 表示の発行に失敗 → 本 scope のみ見送る（他 scope と会話は巻き込まない）"
            );
            false
        }
    }
}

/// 実らなかった表示の `prev_visible` を発行前の値へ戻す。
///
/// 判断中核は `Show` を積む時点で `prev_visible` を真にする（相順では観測が発行より前に採られる
/// ため、観測値をそのまま覚えると自分が出した表示が毎フレーム外因と誤検出される）。表示が実ら
/// なかった scope をそのままにすると、今度は逆に次フレームで「外から消された」という偽の
/// `trigger=explicit` と、不要なポインタ滞在の掃除が走る。戻す先は本フレームの観測値＝
/// 「発行しなかった場合に判断中核が書いたはずの値」である。
fn roll_back_show(
    state: &mut BalloonVisibilityState,
    observations: &VisibilityObservations,
    scope: u32,
) {
    let observed_visible = observations
        .scopes
        .get(&scope)
        .is_some_and(|observed| observed.visible);
    if let Some(previous) = state.per_scope.get_mut(&scope) {
        previous.prev_visible = observed_visible;
    }
}

// ---------------------------------------------------------------------------
// ⑹ ログ
// ---------------------------------------------------------------------------

/// 判断が返した事象をログへ写す（遷移・計測は情報レベル・信号の欠落は警告）。
///
/// 判断中核は**状態が動いたフレームでしか**事象を作らないため、ここが毎フレーム鳴ることはない。
/// 各行はその事象を識別する構造化フィールドを持つ。
///
/// `not_shown` の scope については表示への遷移を出さない——発行が実らなかった以上、遷移は
/// 起きていない（起きていない遷移を記録すると、実機サインオフの合否判定が嘘をつく）。
fn emit_visibility_logs(logs: &[VisibilityLogEvent], not_shown: &[u32]) {
    for event in logs {
        match *event {
            VisibilityLogEvent::Transition {
                scope,
                trigger,
                visible,
            } => {
                if visible && not_shown.contains(&scope) {
                    continue;
                }
                info!(
                    scope,
                    trigger = trigger.as_str(),
                    visible,
                    "[balloon-visibility] バルーンの可視状態が遷移した"
                );
            }
            VisibilityLogEvent::MeasurementStarted {
                origin,
                display_end,
                deadline,
            } => match origin {
                MeasurementOrigin::StoppedAt(stopped_at) => info!(
                    origin = origin.as_str(),
                    stopped_at = %stopped_at,
                    display_end = %display_end,
                    deadline = %deadline,
                    "[balloon-visibility] タイムアウト計測を開始（起点＝止まった時刻）"
                ),
                MeasurementOrigin::DisplayEnd => info!(
                    origin = origin.as_str(),
                    display_end = %display_end,
                    deadline = %deadline,
                    "[balloon-visibility] タイムアウト計測を開始（起点＝会話の占有終端）"
                ),
                MeasurementOrigin::ChoiceWaitEndedAt(stopped_at) => info!(
                    origin = origin.as_str(),
                    stopped_at = %stopped_at,
                    display_end = %display_end,
                    deadline = %deadline,
                    "[balloon-visibility] タイムアウト計測を開始（選択肢つきのトーク・起点＝選択の待ちが解けて止まった時刻）"
                ),
            },
            VisibilityLogEvent::MeasurementDiscarded { reason, deadline } => info!(
                reason = reason.as_str(),
                deadline = %deadline, "[balloon-visibility] タイムアウト計測を破棄"
            ),
            VisibilityLogEvent::MeasurementRestarted { now, deadline } => info!(
                frame_now = %now,
                deadline = %deadline, "[balloon-visibility] 抑止が解けたのでタイムアウト計測をやり直した"
            ),
            VisibilityLogEvent::TimeoutSuppressed { kinds, deadline } => info!(
                dragging = kinds.dragging,
                hover = kinds.hover,
                deadline = %deadline,
                "[balloon-visibility] 抑止が成立しているためタイムアウトによる非表示を見送った"
            ),
            VisibilityLogEvent::DisplayEndSignalMissing => warn!(
                "[balloon-visibility] 可視コンテンツが現れたのに会話の表示終了信号が 1 件も届いていない → 計測を始めず表示を保持する"
            ),
            VisibilityLogEvent::TimeoutNoticeWithoutTalkId => warn!(
                event = "balloon_timeout_notice_failed",
                reason = "no_talk_id",
                "[balloon-visibility] 時間切れで隠したが、トークの番号が無いので知らせを載せない"
            ),
        }
    }
}

// ---------------------------------------------------------------------------
// 時間切れの知らせ
// ---------------------------------------------------------------------------

/// 判断が立てた時間切れの知らせを、置き場のゴーストの kanade へ `BalloonTimeout` として送る。
///
/// 送出端は `frame/status_report.rs` と同じく本体の口から取り出す（結線の束は変えない）。
/// ここが持つ分岐は「送出端があるか」と「送れたか」だけで、送るかどうかは判断と kanade が
/// 決める。ゴーストの切替は置き場と可視性の状態（ゴーストごとの結線）を一緒に入れ替えるので、
/// 前のゴーストのトークの番号は新しいゴーストへ届かない。
fn notify_timeout(world: &World, seat: GhostSeatId, notice: Option<TalkId>) {
    let Some(talk_id) = notice else {
        return;
    };
    let Some(kanade) = (SessionHooks::of(world).kanade)(world, seat) else {
        warn!(
            event = "balloon_timeout_notice_failed",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            reason = "no_ghost",
            talk_id = talk_id.0,
            "[balloon-visibility] 時間切れで隠したが、置き場にゴーストが無いので知らせを送らない"
        );
        return;
    };
    if kanade.send(KanadeMsg::BalloonTimeout { talk_id }).is_ok() {
        info!(
            event = "balloon_timeout_notified",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            talk_id = talk_id.0,
            "[balloon-visibility] 時間切れで隠したことを運行の側へ知らせた"
        );
    } else {
        error!(
            event = "balloon_timeout_notice_failed",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            reason = "receiver_gone",
            talk_id = talk_id.0,
            "[balloon-visibility] 時間切れの知らせを渡せない（受け手が消えている）"
        );
    }
}

// 配線の段のテストで共有する道具（headless 装着）。親の `test_support` とは別のモジュール。
#[cfg(any(test, feature = "test-support"))]
#[path = "balloon_visibility_phase_test_support.rs"]
pub mod test_support;

#[cfg(test)]
#[path = "balloon_visibility_phase_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "balloon_visibility_phase_alloc_tests.rs"]
mod alloc_tests;

// 隠れたバルーンが次の台詞の最初の文字とともに現れること。
// 本物の文字の層と本物の観測の収集を通し、場面ごとの各フレームの行動と記録を見る決定論テスト。
#[cfg(test)]
#[path = "balloon_visibility_phase_reappear_tests.rs"]
mod reappear_tests;

// 待ち時間の預け方（純判断）だけを見る決定論テスト。配線の檻とは相手が違うので分けてある。
#[cfg(test)]
#[path = "balloon_visibility_phase_wake_tests.rs"]
mod wake_tests;

// 再表示は重なりへ作用しない。その不作用と、
// 配線層が重なりの機構を名指さないことを見る決定論テスト。
#[cfg(test)]
#[path = "balloon_visibility_phase_zorder_chain_tests.rs"]
mod zorder_chain_tests;

// 観測と発行に箱をつなぐ配線。
#[cfg(test)]
#[path = "balloon_visibility_phase_box_tests.rs"]
mod box_tests;

// 利用者の中断と追記の始まりが同じフレームに着く場面。
#[cfg(test)]
#[path = "balloon_visibility_phase_append_tests.rs"]
mod append_tests;

#[cfg(test)]
#[path = "balloon_visibility_phase_seat_tests.rs"]
mod seat_tests;

// トークの終わりから計る時間切れの記録（起点の採り方・番号の無い知らせ）の水準と欄。
#[cfg(test)]
#[path = "balloon_visibility_phase_log_tests.rs"]
mod log_tests;
