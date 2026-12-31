//! 利用者の中断（バルーンの左ダブルクリック）の判定と送り出し。
//!
//! 中断を禁じる旗・直前の押下の記憶・送出端を持ち、押下のたびに「中断にするか」を決めて、
//! 表示の側へ「隠せ」、kanade へ `KanadeMsg::UserBreak` を 1 件ずつ送る層がここへ入る。
//!
//! 判断は純関数 2 本（`judge_press`・`fold_no_user_break`）が担い、持ち物
//! [`UserBreakWiring`]・旗の取り出し [`drain_no_user_break_signals`]・押下の入口 [`on_left_press`] が
//! それを World の上で動かす。箱の押下の入口は `on_box_press`（判断は `shell_box` の
//! `judge_box_press`・`fold_talking`）。持ち物を World へ据える結線が [`wire_user_break`]（ゴーストごと）、
//! 取り出しの登録が [`register_user_break_drain`]（`areka_session::ghost_session::register_systems` からプロセスに 1 回）。

use std::sync::mpsc::{Receiver, Sender};

use areka_kanade::{ExecutionStateUpdate, KanadeMsg};
use areka_talk::TalkId;
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use wintf::ecs::Input;
use wintf::ecs::pointer::{DoubleClick, dispatch_pointer_events};

use super::shell_box::{BoxPressVerdict, fold_talking, judge_box_press};
use areka_placement::seat::{
    GhostSeatId, in_seat_map, in_seat_map_mut, seat_ghost_name, seats_in_map,
};
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::talk_clock::TalkClock;
use areka_runtime::talk_lifecycle::TalkLifecycleSignal;
use areka_runtime::target_map::balloon_target;
use areka_runtime::user_break_cue::NoUserBreakSignal;

/// 中断の配線の持ち物（NonSend・UI スレッド所有）。
pub struct UserBreakWiring {
    /// 旗の線の受信端（talk スレッドの受け口 `NoUserBreakCueSink` と対）。
    flag_rx: Receiver<NoUserBreakSignal>,
    /// 中断を禁じる旗。
    no_user_break: bool,
    /// kanade へ最後に届けた旗。送れなかった
    /// 値は記録しない（次に合図が届いた取り出しで送り直す）。
    reported_no_user_break: bool,
    /// 表示の合図の線の送出端の複製（「中断された」を送る）。
    lifecycle_tx: Sender<TalkLifecycleSignal>,
    /// 運行（kanade）への送出端の複製。
    kanade: Sender<KanadeMsg>,
    /// 押下を受けた時刻を読む時計（結線の時に渡された複製）。
    clock: TalkClock,
    /// 直前の左押下が選択の確定だったか。
    prev_press_selected: bool,
    /// 話している最中か（台詞の始まりで真・終わりで偽）。
    talking: bool,
}

impl UserBreakWiring {
    /// 汲んでいない旗の合図を取り出して数える（据え直しで捨てる数の記録に使う）。
    pub(crate) fn unread_signals(&self) -> usize {
        self.flag_rx.try_iter().count()
    }

    /// 3 本の線の端と時計から組む（旗は下りた状態・直前の押下の記憶は「確定でない」から始まる）。
    pub fn new(
        flag_rx: Receiver<NoUserBreakSignal>,
        lifecycle_tx: Sender<TalkLifecycleSignal>,
        kanade: Sender<KanadeMsg>,
        clock: TalkClock,
    ) -> Self {
        Self {
            flag_rx,
            no_user_break: false,
            reported_no_user_break: false,
            lifecycle_tx,
            kanade,
            clock,
            prev_press_selected: false,
            talking: false,
        }
    }

    /// 話している最中か（読み手は話し終えたかの判断 `finished_talking`・`balloon_pressed.rs`。
    /// [`on_box_press`] は欄を直に読む）。
    pub(crate) fn talking(&self) -> bool {
        self.talking
    }

    /// 旗の線の受信端（テスト専用の読み口・起動の通しのテストが届いた合図を 1 件ずつ読む）。
    #[cfg(any(test, feature = "test-support"))]
    pub fn flag_rx(&self) -> &Receiver<NoUserBreakSignal> {
        &self.flag_rx
    }

    /// 旗の線の受信端が今の送出端につながっているか（テスト専用の読み口）。
    ///
    /// 未読の値が残っていても 1 度の `try_recv` では生死が分からないので、`Err` が出るまで
    /// 回して最後の `Err` を見る: `Empty` なら生きている・`Disconnected` なら古い。
    /// 取り出した値は捨てる（読むのはテストだけ）。
    #[cfg(any(test, feature = "test-support"))]
    pub fn flag_source_connected(&mut self) -> bool {
        loop {
            match self.flag_rx.try_recv() {
                Ok(_) => continue,
                Err(err) => return err == std::sync::mpsc::TryRecvError::Empty,
            }
        }
    }
}

/// 押下 1 回の結論。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PressVerdict {
    /// 左ダブルクリックではない——何もしない。
    NotDoubleClick,
    /// この押下か直前の押下が選択の確定——合図を作らない。
    ConsumedBySelection,
    /// バルーンが出ていない・観測できない——作らない。
    BalloonHidden,
    /// 中断を禁じる区間——止めず隠さず記録だけ。
    Disabled,
    /// 受け入れ——隠して、止める要求を送る。
    Break,
}

/// 押下 1 回を結論へ写す（純関数）。上から順に、最初に当たった結論を返す。
///
/// 順は ⑴ 左ダブルクリックでない ⑵ 選択の確定に消費された ⑶ バルーンが出ていない
/// ⑷ 無効化の区間 ⑸ 受理。`balloon_visible` の `None` は
/// 「表示層に相手が居ない＝観測できない」で、作らない側へ倒す。
///
/// SSTP に関する判定は 1 つも置かない。
pub(crate) fn judge_press(
    double_click: DoubleClick,
    selected_now: bool,
    prev_press_selected: bool,
    balloon_visible: Option<bool>,
    no_user_break: bool,
) -> PressVerdict {
    if double_click != DoubleClick::Left {
        PressVerdict::NotDoubleClick
    } else if selected_now || prev_press_selected {
        PressVerdict::ConsumedBySelection
    } else if balloon_visible != Some(true) {
        PressVerdict::BalloonHidden
    } else if no_user_break {
        PressVerdict::Disabled
    } else {
        PressVerdict::Break
    }
}

/// 中断を禁じる旗の畳み込み（純関数）。返り値は（次の旗, 区間外の「出る」だったか）。
///
/// 入れ子は数えない——「入る」が重なっても旗は 1 本で、「出る」1 回で区間から出る。
/// トークの終わりで旗を下ろす。
/// トークの始まりでも閉じ忘れた区間を解く（トークの終わりとの二重の守り）。
/// 区間外の「出る」は旗を変えず、呼び手が記録できるように第 2 の返り値で伝える。
pub(crate) fn fold_no_user_break(flag: bool, signal: NoUserBreakSignal) -> (bool, bool) {
    match signal {
        NoUserBreakSignal::Enter => (true, false),
        NoUserBreakSignal::Leave => (false, !flag),
        NoUserBreakSignal::TalkStarted => (false, false),
        NoUserBreakSignal::TalkEnded => (false, false),
    }
}

/// 旗の線に溜まった合図を全部取り出して旗へ畳み込む（入力の段で毎巡走る）。
///
/// 旗が変わったときと、区間外の「出る」を記録する。持ち物が無い（結線前）は
/// 取り出す線そのものが無いので、何もしない。
///
/// 全件畳んだ**後**の旗が kanade へ最後に届けた値と違えば、知らせを 1 件だけ送る（途中の値は
/// 送らない）。比べるのは合図が届いた巡だけで、
/// 送れなかったときは error を記録し、最後に届けた値を変えない＝次に合図が届いた巡で送り直す。
pub fn drain_no_user_break_signals(world: &mut World) {
    for seat in seats_in_map::<UserBreakWiring>(world) {
        let wiring = in_seat_map_mut::<UserBreakWiring>(world, seat).expect("表から引いた席");
        drain_seat(seat, wiring);
    }
}

fn drain_seat(seat: GhostSeatId, wiring: &mut UserBreakWiring) {
    let mut drained = false;
    while let Ok(signal) = wiring.flag_rx.try_recv() {
        drained = true;
        wiring.talking = fold_talking(wiring.talking, signal);
        let (value, leave_outside) = fold_no_user_break(wiring.no_user_break, signal);
        if value != wiring.no_user_break {
            wiring.no_user_break = value;
            tracing::debug!(
                event = "no_user_break_changed",
                value,
                seat = %seat,
                "中断を禁じる旗が変わった"
            );
        }
        if leave_outside {
            tracing::debug!(
                event = "no_user_break_leave_outside",
                seat = %seat,
                "区間外の leave,nouserbreakmode: 旗は下りたまま"
            );
        }
    }
    let value = wiring.no_user_break;
    if !drained || value == wiring.reported_no_user_break {
        return;
    }
    let msg = KanadeMsg::ExecutionState(ExecutionStateUpdate::NoUserBreak(value));
    if wiring.kanade.send(msg).is_ok() {
        wiring.reported_no_user_break = value;
    } else {
        tracing::error!(
            event = "no_user_break_send_failed",
            value,
            seat = %seat,
            "運行の側へ中断の無効化モードの変化を渡せない（受け手が消えている）"
        );
    }
}

/// 中断の持ち物を作り、席を据えるまで預ける（`seat_route::bind_pending_input` が席の表へ移す）。
/// 旗の取り出しの登録は [`register_user_break_drain`] が行う。
///
/// 呼び手は areka-session の、実行系が成立した後に受信端を据える側（ゴーストの起動ごとに n 回＝
/// 状態の載せ替え。系の登録は `areka_session::ghost_session::register_systems` からプロセスに 1 回）。
pub fn wire_user_break(
    world: &mut World,
    flag_rx: Receiver<NoUserBreakSignal>,
    lifecycle_tx: Sender<TalkLifecycleSignal>,
    kanade: Sender<KanadeMsg>,
    clock: TalkClock,
) {
    crate::seat_route::pending(world).user_break =
        Some(UserBreakWiring::new(flag_rx, lifecycle_tx, kanade, clock));
}

/// 旗の取り出しを毎巡の入力の段へ登録する（登録だけ・持ち物は置かない）。
///
/// 並びは `dispatch_pointer_events` の**前**——押下と同じ巡に届いた「入る」「出る」を、その
/// 押下の判定より先に旗へ畳み込むためである。後ろに置くと、旗が 1 巡遅れて
/// 効く。`dispatch_pointer_events` 自身は wintf の既定の登録（`EcsWorld::new`）で `drain_task_pool_commands` の後に置かれているだけ
/// なので、前に 1 本置いても順序は循環しない。隣の取り出し（`fn register_readme_drain`・
/// `fn register_choice_drain`）はどれも「後」で、取り出しで「前」に置くのはここだけである。
///
/// 呼び手は `areka_session::ghost_session::register_systems`（プロセスに 1 回）。
pub fn register_user_break_drain(world: &mut World) {
    world.resource_mut::<Schedules>().add_systems(
        Input,
        drain_no_user_break_signals.before(dispatch_pointer_events),
    );
}

/// バルーン窓の押下ハンドラ（`fn on_balloon_pointer_pressed`）の末尾から呼ばれる入口。
/// 中断を受け入れたら `true`。
///
/// 「バルーンが出ているか」を表示層へ照会し、残りを `press_with_visibility` に任せる。
/// `RuntimeWiring` が無い・表示層に相手が居ないはどちらも「観測できない」で、作らない側へ倒れる。
pub fn on_left_press(
    world: &mut World,
    seat: GhostSeatId,
    scope: usize,
    double_click: DoubleClick,
    selected_now: bool,
) -> bool {
    // 型合わせのみ（スコープの実値は小さい。隣の `fn to_choice_input`・`choice_drain.rs` と同じ流儀）。
    let balloon_visible = in_seat_map::<RuntimeWiring>(world, seat)
        .and_then(|w| w.presenter().target_visible(balloon_target(scope as u32)));
    press_with_visibility(
        world,
        seat,
        scope,
        double_click,
        selected_now,
        balloon_visible,
    )
}

/// 押下 1 回の本体。照会の結果を引数に取るのは、GPU 無しでは可視のバルーンを作れず、
/// 受理の経路を照会ごとテストできないためである。受理の送り出しは [`send_break`]。
fn press_with_visibility(
    world: &mut World,
    seat: GhostSeatId,
    scope: usize,
    double_click: DoubleClick,
    selected_now: bool,
    balloon_visible: Option<bool>,
) -> bool {
    let talk_id = shown_talk_id(world, seat);
    let Some(wiring) = in_seat_map_mut::<UserBreakWiring>(world, seat) else {
        tracing::trace!(
            event = "balloon_break_no_wiring",
            seat = %seat,
            "中断の持ち物が無い（結線前）: 何もしない"
        );
        return false;
    };
    // 読んでから上書きする。単押しでも上書きするのは、選択を確定した 1 打目が単押しとして届くため。
    let prev_press_selected = wiring.prev_press_selected;
    wiring.prev_press_selected = selected_now;
    let verdict = judge_press(
        double_click,
        selected_now,
        prev_press_selected,
        balloon_visible,
        wiring.no_user_break,
    );
    if verdict != PressVerdict::NotDoubleClick {
        tracing::trace!(
            event = "balloon_break_detected",
            scope,
            "バルーンの左ダブルクリックを検出"
        );
    }
    match verdict {
        PressVerdict::NotDoubleClick => false,
        PressVerdict::ConsumedBySelection => {
            tracing::debug!(
                event = "balloon_break_ignored",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                reason = "selection",
                "選択の確定の続きの押下: 中断にしない"
            );
            false
        }
        PressVerdict::BalloonHidden => {
            tracing::trace!(
                event = "balloon_break_ignored",
                scope,
                reason = "balloon_hidden",
                "バルーンが出ていない・観測できない: 中断にしない"
            );
            false
        }
        PressVerdict::Disabled => {
            tracing::debug!(
                event = "balloon_break_rejected",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                reason = "no_user_break",
                "中断を禁じる区間: 止めず隠さない"
            );
            false
        }
        PressVerdict::Break => {
            send_break(wiring, scope, talk_id);
            true
        }
    }
}

/// 押されたバルーンに出ている台詞のトークの番号（表示の側の可視の状態が持つ）。
/// `RuntimeWiring` が無い・番号を知らないは `None`（kanade は今のトークを止める）。
fn shown_talk_id(world: &World, seat: GhostSeatId) -> Option<TalkId> {
    in_seat_map::<RuntimeWiring>(world, seat).and_then(RuntimeWiring::shown_talk_id)
}

/// 表示の側へ「隠せ」を 1 件送る。返り値は送れたか（失敗の記録は呼び手）。
fn send_hide(wiring: &UserBreakWiring) -> bool {
    let at = wiring.clock.now();
    wiring
        .lifecycle_tx
        .send(TalkLifecycleSignal::UserBreak { at })
        .is_ok()
}

/// 中断の送り出し: 「隠せ」→「止めろ」を 1 件ずつ。どちらの失敗も `error!` で記録し、もう一方の
/// 送出はやめない（止める要求だけ落ちると「バルーンは消えたのに再生が続く」）。普通のバルーンの
/// 窓と箱の両方の入口が使う。
fn send_break(wiring: &UserBreakWiring, scope: usize, talk_id: Option<TalkId>) {
    if !send_hide(wiring) {
        tracing::error!(
            event = "balloon_break_hide_send_failed",
            scope,
            "表示の側へ「中断された」を渡せない（受け手が消えている）"
        );
    }
    let msg = KanadeMsg::UserBreak {
        scope: scope as u32,
        talk_id,
    };
    if wiring.kanade.send(msg).is_err() {
        tracing::error!(
            event = "balloon_break_send_failed",
            scope,
            talk_id = ?talk_id,
            "運行の側へ中断の要求を渡せない（受け手が消えている）: 再生は止まらない"
        );
    }
}

/// 席のバルーンと箱を、kanade へ中断を送らずに畳む（表示の側へ「隠せ」だけを送る）。
///
/// 時間切れの知らせは作られず、次のトークの始まりで自然に解ける。
pub fn fold_balloons(world: &World, seat: GhostSeatId) {
    let Some(wiring) = in_seat_map::<UserBreakWiring>(world, seat) else {
        tracing::debug!(
            event = "balloon_fold_no_wiring",
            seat = %seat,
            "中断の持ち物が無い（結線前）: バルーンを畳まない"
        );
        return;
    };
    if !send_hide(wiring) {
        tracing::error!(
            event = "balloon_fold_send_failed",
            seat = %seat,
            "表示の側へバルーンを畳む指示を渡せない（受け手が消えている）"
        );
    }
}

/// 文字の出ている箱の中の押下の入口（シェルの窓の押下ハンドラから呼ばれる）。
/// 結論が [`BoxPressVerdict::ShellOp`] 以外なら呼び手は
/// 「処理した」として既存の道へ落とさない。
///
/// 普通のバルーンの窓と同じ規則（直前の押下の記憶・中断を禁じる区間）で判断し、中断なら同じ
/// 送り出し（[`send_break`]）を使う。「バルーンが出ているか」の照会は無い——箱に文字が出て
/// いることは呼び手が `shown_boxes` で確かめている。持ち物が無い（結線前）は話していない扱い。
pub(crate) fn on_box_press(
    world: &mut World,
    seat: GhostSeatId,
    scope: usize,
    double_click: DoubleClick,
    selected_now: bool,
) -> BoxPressVerdict {
    let talk_id = shown_talk_id(world, seat);
    let Some(wiring) = in_seat_map_mut::<UserBreakWiring>(world, seat) else {
        tracing::trace!(
            event = "box_break_no_wiring",
            seat = %seat,
            "中断の持ち物が無い（結線前）: 話していない扱い"
        );
        return judge_box_press(double_click, selected_now, false, false, false);
    };
    let prev_press_selected = wiring.prev_press_selected;
    wiring.prev_press_selected = selected_now;
    let verdict = judge_box_press(
        double_click,
        selected_now,
        prev_press_selected,
        wiring.talking,
        wiring.no_user_break,
    );
    match verdict {
        BoxPressVerdict::Disabled => tracing::debug!(
            event = "box_break_rejected",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope,
            reason = "no_user_break",
            "中断を禁じる区間: 箱の左ダブルクリックで止めず隠さない"
        ),
        BoxPressVerdict::Break => send_break(wiring, scope, talk_id),
        BoxPressVerdict::ShellOp | BoxPressVerdict::ConsumedBySelection => {}
    }
    verdict
}

#[cfg(test)]
#[path = "user_break_tests.rs"]
mod tests;
