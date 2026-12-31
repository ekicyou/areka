//! メニューを出す引き金。
//!
//! キャラクター窓で右ボタンを離したときのハンドラ（[`on_char_pointer_released`]＝登記の写しを
//! 取り、照会を送って返事待ちを預ける）と、照会の返事を毎 tick 覗いて表示するかどうかを決め、
//! 表示する計画まで作る system（[`poll_menu_query`]）と、メニューを出して閉じた後に動作を
//! 1 回だけ行う表示のタスク（[`show_task`]）を置く。
//!
//! 判断そのもの（[`poll_step`]・[`decide`]）は OS も World も触らない純粋関数で、時刻は引数で
//! 受け取る（テストが寝ずに全分岐を踏めるように）。World を触る入口（[`handle_release`]・
//! [`poll_once`]）と表示のタスク（[`run_show`]）も、時刻や OS の表示関数を引数で受ける内側の関数へ
//! 仕事を渡すだけにしてある。

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Instant;

use areka_actor::ReplyReceiver;
use areka_kanade::resources::ResourceId;
use bevy_ecs::prelude::{Entity, With, World};
use wintf::ecs::WindowHandle;
use wintf::ecs::drag::snapshot_drag_state;
use wintf::ecs::pointer::{Phase, PointerState};
use wintf::ecs::world::{EcsWorld, EcsWorldSelfRef, TickWaker};

use areka_input::seat_route::seat_wiring;
use areka_input::{MouseWiring, PendingDoubleClick, char_scope};
use areka_placement::seat::{GhostSeatId, in_seat_map, in_seat_map_mut, seat_scope};
use areka_placement::seat_windows::seat_windows_epoch;
use areka_runtime::layer_notice_drain::drain_layer_notices;

use crate::bindings::HWND;
use crate::taskbar_button::TaskbarButtonWindow;

use super::captions::{self, QUERY_TIMEOUT, QueryFailure, QueryReply, Visibility};
use super::plan::{self, MenuPlan};
use super::{Frame, MenuAction, MenuContext, MenuDesk, MenuItem, MenuWiring, desk, win32};

/// メニューの開き元。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MenuOrigin {
    /// キャラクターの窓（操作した窓の entity と、メニューの持ち主にする窓ハンドル）。
    Window { entity: Entity, hwnd: HWND },
    /// 通知領域のアイコン（開いた時の窓の組の世代）。
    TrayIcon { windows_epoch: u64 },
    /// 選択肢・アンカーのリンク。リンクやバルーンが消えても、開いたメニューは残す。
    Link,
}

/// メニューを 1 枚出すための要求（右ボタンを離した時点の材料）。
pub(crate) struct MenuRequest {
    /// 操作した窓のスコープ番号（本体側 0・相方側 1）。
    pub scope: u32,
    /// 開き元の席（窓が消えた後も預かりの右ダブルクリックを取り出せるよう控える）。
    pub seat: GhostSeatId,
    /// 開き元。
    pub origin: MenuOrigin,
    /// メニューを出す画面座標。
    pub screen_pos: (i32, i32),
}

impl MenuRequest {
    /// 開き元のゴーストがまだ同じか。
    ///
    /// アイコンの開き元は窓の見え方では死なない。世代はゴーストの終わり・切り替え・終了でだけ進む。
    /// リンクの開き元は死なない。
    pub(crate) fn alive(&self, world: &World) -> bool {
        match self.origin {
            MenuOrigin::Window { entity, .. } => world.get::<WindowHandle>(entity).is_some(),
            MenuOrigin::TrayIcon { windows_epoch } => {
                seat_windows_epoch(world, self.seat) == Some(windows_epoch)
            }
            MenuOrigin::Link => true,
        }
    }

    /// Windows の標準のメニューの持ち主の窓。アイコンとリンクからはタスクバーのボタンの窓。
    pub(crate) fn owner(&self, world: &mut World) -> Option<HWND> {
        match self.origin {
            MenuOrigin::Window { hwnd, .. } => Some(hwnd),
            MenuOrigin::TrayIcon { .. } | MenuOrigin::Link => taskbar_button_hwnd(world),
        }
    }

    /// 開き元の窓の entity（アイコンとリンクなら無し）。
    pub(crate) fn window_entity(&self) -> Option<Entity> {
        match self.origin {
            MenuOrigin::Window { entity, .. } => Some(entity),
            MenuOrigin::TrayIcon { .. } | MenuOrigin::Link => None,
        }
    }

    /// 問い合わせる表示可否の名前。アイコンとリンクからは抑止を当てないので問わない。
    fn visible_resource(&self) -> Option<ResourceId> {
        match self.origin {
            MenuOrigin::Window { .. } => Some(captions::visible_resource_for(self.scope)),
            MenuOrigin::TrayIcon { .. } | MenuOrigin::Link => None,
        }
    }

    /// 記録の欄。窓なら無し（今の行を変えない）。
    pub(crate) fn origin_field(&self) -> Option<&'static str> {
        match self.origin {
            MenuOrigin::Window { .. } => None,
            MenuOrigin::TrayIcon { .. } => Some("tray_icon"),
            MenuOrigin::Link => Some("link"),
        }
    }
}

/// タスクバーのボタンの窓のハンドル。
pub(crate) fn taskbar_button_hwnd(world: &mut World) -> Option<HWND> {
    world
        .query_filtered::<&WindowHandle, With<TaskbarButtonWindow>>()
        .iter(world)
        .next()
        .map(|handle| crate::handle_from_raw(handle.as_raw()))
}

/// 表示が 1 枚だけであることを保つ旗の持ち主。
///
/// 作ると旗が立ち、落ちると必ず旗が降りる。早期に戻る経路でも降ろし忘れが起きないよう、
/// 降ろすのは [`Drop`] の 1 か所だけにしてある。
pub(crate) struct InFlightGuard(Rc<Cell<bool>>);

impl InFlightGuard {
    /// 旗を立てて持ち主を作る。
    ///
    /// 旗が既に立っているときに呼んではならない。解放ハンドラは旗が立っていれば要求を
    /// 受けずに戻るので、ここへ来るのは旗が降りているときだけである。
    pub(crate) fn engage(flag: &Rc<Cell<bool>>) -> Self {
        debug_assert!(!flag.get(), "表示 1 枚の旗が立ったまま次の要求を受けている");
        flag.set(true);
        InFlightGuard(Rc::clone(flag))
    }
}

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

/// 照会の返事待ち 1 件分。返事が来るか期限が切れるまで、表示の机が抱える。
pub(crate) struct PendingQuery {
    /// 右ボタンを離した時点の要求。
    pub request: MenuRequest,
    /// 右クリックの時点で取った登記の写し。
    pub snapshot: Vec<(Frame, MenuItem)>,
    /// 返事の受け口。`None` は照会を送れなかったことを表し、次の tick で全件が既定名になる。
    pub rx: Option<ReplyReceiver<QueryReply>>,
    /// 返事を待つ期限（[`super::captions::QUERY_TIMEOUT`] を足した時刻）。
    pub deadline: Instant,
    /// 表示 1 枚の旗。この待ちが捨てられた時点で自動的に降りる。
    guard: InFlightGuard,
}

impl PendingQuery {
    /// 返事待ちを組み立てる。
    pub(crate) fn new(
        request: MenuRequest,
        snapshot: Vec<(Frame, MenuItem)>,
        rx: Option<ReplyReceiver<QueryReply>>,
        deadline: Instant,
        guard: InFlightGuard,
    ) -> Self {
        PendingQuery {
            request,
            snapshot,
            rx,
            deadline,
            guard,
        }
    }
}

/// 1 tick 分の返事の覗き見の結果。
#[derive(Debug)]
pub(crate) enum PollOutcome {
    /// まだ返事が来ておらず期限も残っている。次の tick でもう一度覗く。
    Wait,
    /// 待ちは終わった。返事そのものか、返事が得られなかった理由を持つ。
    Decided(Result<QueryReply, QueryFailure>),
}

/// 返事を 1 回覗いて、待ちを続けるか終えるかを決める（純粋）。
///
/// 覗く順は ⑴ 返事の有無 → ⑵ 期限。既に届いている返事は期限が切れていても使う——待った理由は
/// 返事を得ることであり、手元にある返事を捨てて既定名に落とす理由が無いからである。
///
/// 送れなかった照会（`rx` が `None`）は覗くものが無いので、その場で「送れなかった」と決める。
///
/// 届いていた返事はこの呼び出しで受け口から取り出される。同じ返事待ちをもう一度覗いても
/// 同じ返事は出てこないので、呼び手は 1 tick に 1 回だけ呼び、`Decided` の中身を必ず使い切る。
pub(crate) fn poll_step(pending: &PendingQuery, now: Instant) -> PollOutcome {
    let Some(rx) = pending.rx.as_ref() else {
        return PollOutcome::Decided(Err(QueryFailure::SendFailed));
    };
    match rx.try_recv() {
        Ok(Some(reply)) => PollOutcome::Decided(Ok(reply)),
        Ok(None) if now < pending.deadline => PollOutcome::Wait,
        Ok(None) => PollOutcome::Decided(Err(QueryFailure::Timeout)),
        // `try_recv` が返す失敗は返信端が捨てられたときだけ（上限超過はこちらで測る）。
        Err(_) => PollOutcome::Decided(Err(QueryFailure::Dropped)),
    }
}

/// 表示可否と、預かった右ダブルクリックの行き先。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    /// メニューを出す。預かりがあれば捨てる（送らない）。
    Show,
    /// メニューを出さない。
    Suppress {
        /// 預かっていた右ダブルクリックを `OnMouseDoubleClick`（Ref5＝1）として送るか。
        send_double_click: bool,
    },
}

/// メニューを出すかどうかと、預かった右ダブルクリックを送るかどうかを 1 か所で決める（純粋）。
///
/// 正典の Ref5＝1 は「メニューを抑止したゴースト」のためのものなので、送るのは抑止したときだけで、
/// メニューを出すなら預かりは捨てる。1 度目の解放と 2 度目の押下が同じ処理単位に
/// 入っても、送る／送らないを決める場所はここ 1 か所に限る。
pub(crate) fn decide(visibility: Visibility, pending: Option<&PendingDoubleClick>) -> Decision {
    match visibility {
        Visibility::Show => Decision::Show,
        Visibility::Suppress => Decision::Suppress {
            send_double_click: pending.is_some(),
        },
    }
}

/// 表示の準備が整ったメニュー 1 枚分。
pub(crate) struct ReadyMenu {
    /// 右ボタンを離した時点の要求（持ち主の窓と、出す画面座標）。
    pub request: MenuRequest,
    /// 照会で決まった項目名を写した計画。
    pub plan: MenuPlan,
    /// 表示 1 枚の旗。この値が捨てられた時点で降りる。
    pub(crate) guard: InFlightGuard,
}

/// キャラクター窓のポインタ解放ハンドラ（Bubble 相のみ処理）。
///
/// 右ボタンの解放だけを見る。結線前・ドラッグ中なら、預かっていた右ダブルクリックを捨てて
/// `trace!` で記録し、何もしない。返事待ちまたは表示中（表示 1 枚の旗が立って
/// いる間）も `trace!` で記録して何もしないが、**預かりには触れない**（理由は下）。それ以外は
/// 右クリックの時点の登記の写しを取り、運行へ照会を送って返事待ちを預け、表示
/// 1 枚の旗を立てる。**返事は待たない**——覗くのは毎 tick の [`poll_menu_query`] である。
///
/// 旗が立っている間の解放が預かりに触れないのは、右ダブルクリックが「押下 1 →解放 1 →押下 2
/// （ここで預かる）→解放 2」の順に届くからである。SHIORI の返事がダブルクリックの間隔より
/// 遅いと、解放 2 は解放 1 の照会がまだ返事を待っている間に届く。そこで預かりを捨てると、
/// 後から `popupmenu.visible`＝0 が返ってきても送る材料が残っておらず、メニューを抑止する
/// ゴーストへ右ダブルクリックが届かなくなる。預かりは残しておき、送るか捨てるかは
/// 返事が決着した tick の [`decide`] が決める。
///
/// Tunnel 相は伝播を続けるため常に `false`。要求を預かったときだけ `true`。
pub(crate) fn on_char_pointer_released(
    world: &mut World,
    _sender: Entity,
    entity: Entity,
    ev: &Phase<PointerState>,
) -> bool {
    let state = match ev {
        Phase::Tunnel(_) => return false,
        Phase::Bubble(state) => state,
    };
    handle_release(world, entity, state, Instant::now())
}

/// 解放 1 件分の仕事。返事を待つ期限は `now` から数える。
fn handle_release(world: &mut World, entity: Entity, state: &PointerState, now: Instant) -> bool {
    if !state.released.right {
        return false;
    }
    let seat = seat_scope(world, entity).map(|(seat, _)| seat);
    let unwired = seat.is_some_and(|seat| {
        in_seat_map::<MouseWiring>(world, seat).is_none()
            || in_seat_map::<MenuWiring>(world, seat).is_none()
    });
    if unwired {
        return ignore_release(world, entity, "not wired");
    }
    // `JustEnded` は押していない状態（左ボタンを離してから次の左押下まで休む状態）なので、
    // 待機と同じに扱う。押している間だけを「ドラッグ中」として解放を無視する。
    if snapshot_drag_state().is_button_held() {
        return ignore_release(world, entity, "dragging");
    }

    if desk(world).in_flight.get() {
        // 預かりには触れない（この関数を呼ぶ入口の doc に理由がある）。
        return trace_ignored_release("menu in flight", false);
    }
    if char_scope(world, entity).is_none() || seat.is_none() {
        return ignore_release(world, entity, "not a character window");
    }
    let Some(hwnd) = world
        .get::<WindowHandle>(entity)
        .map(|handle| crate::handle_from_raw(handle.as_raw()))
    else {
        return ignore_release(world, entity, "no window handle");
    };
    let Some(screen_pos) =
        (world.non_send::<MenuDesk>().to_screen)(hwnd, state.client_point.x, state.client_point.y)
    else {
        return ignore_release(world, entity, "client_to_screen failed");
    };
    let (Some(scope), Some((seat, _, _))) = (
        char_scope(world, entity),
        seat_wiring::<MenuWiring>(world, entity),
    ) else {
        return ignore_release(world, entity, "not wired");
    };
    let request = MenuRequest {
        scope,
        seat,
        origin: MenuOrigin::Window { entity, hwnd },
        screen_pos,
    };
    if !ask(world, request, now) {
        return ignore_release(world, entity, "not wired");
    }
    true
}

/// 要求の席の登記を写し、項目名を問い合わせ、返事待ちを机に預けて表示 1 枚の旗を立てる。
///
/// 返事は待たない。席にメニューの結線が無ければ何もせず `false`。返事を待つ期限は `now` から数える。
pub(crate) fn ask(world: &mut World, request: MenuRequest, now: Instant) -> bool {
    let in_flight = Rc::clone(&desk(world).in_flight);
    // 供給関数は `&World` を受け取り自分でも World の資源を読むので、結線は共有借用のまま写しを取り、
    // 可変で借りるのは最後に預けるときだけにする。
    let Some(wiring) = in_seat_map::<MenuWiring>(world, request.seat) else {
        return false;
    };
    let snapshot = wiring.registry.snapshot(
        world,
        &MenuContext {
            seat: request.seat,
            scope: request.scope,
        },
    );
    // 送れなかった理由はここでは記録しない。受け口の無い返事待ちとして預け、次の tick の
    // `interpret` が「全件既定名」の警告 1 行にまとめる。
    let ids = captions::query_ids(&snapshot, request.visible_resource());
    let rx = captions::send_query(&wiring.kanade, ids).ok();
    let guard = InFlightGuard::engage(&in_flight);
    world.non_send_mut::<MenuDesk>().pending = Some(PendingQuery::new(
        request,
        snapshot,
        rx,
        now + QUERY_TIMEOUT,
        guard,
    ));
    TickWaker::new().wake_after(QUERY_TIMEOUT);
    true
}

/// 右ボタンの解放を受けずに終える。預かっていた右ダブルクリックは捨てる——この解放からは
/// 照会が出ないので、残しておくと後の無関係な要求の抑止で送られてしまうからである。常に `false`。
///
/// 表示 1 枚の旗が立っている間の解放だけはここを通らない（先の照会の決着が預かりを使う）。
fn ignore_release(world: &mut World, entity: Entity, reason: &'static str) -> bool {
    let dropped_double_click = seat_scope(world, entity)
        .and_then(|(seat, _)| take_deferred_double_click(world, seat))
        .is_some();
    trace_ignored_release(reason, dropped_double_click)
}

/// 解放を受けなかったことを記録する。常に `false`。
fn trace_ignored_release(reason: &'static str, dropped_double_click: bool) -> bool {
    tracing::trace!(
        event = "menu_release_ignored",
        reason = reason,
        dropped_double_click = dropped_double_click,
        "[menu] ignored release"
    );
    false
}

/// 席に預かっている右ダブルクリックを取り出す（入力の結線が無ければ預かりも無い）。
fn take_deferred_double_click(world: &mut World, seat: GhostSeatId) -> Option<PendingDoubleClick> {
    in_seat_map_mut::<MouseWiring>(world, seat)?.take_pending_right_double_click()
}

/// 毎 tick 動く system（`Input` スケジュール）。返事待ちを覗き、決着していれば計画まで作って
/// WinUI3 か Win32 の道（[`super::reactor_show::begin`]）へ渡す。
pub(crate) fn poll_menu_query(world: &mut World) {
    let Some(ready) = poll_once(world, Instant::now()) else {
        return;
    };
    super::reactor_show::begin(world, ready);
}

/// Win32 の道を実行器のタスクで起こす。外側の World への参照が無ければ記録して要求を捨てる。
///
/// 表示そのものはここでは行わない。ここは tick の中＝外側の World を借りている最中で、
/// OS のメニューは閉じるまで戻らないので、ここで出すと表示の間じゅう tick が回らなくなる。
/// 実行器へ載せたタスクが最初に進むのは tick が返って借用が解けた後である。
/// 外側の World への弱い参照は、wintf が起動時に入れる [`EcsWorldSelfRef`] から複製する。
pub(crate) fn spawn_win32(world: &mut World, ready: ReadyMenu) {
    let Some(owner) = ready.request.owner(world) else {
        tracing::error!(
            event = "menu_display_failed",
            scope = ready.request.scope,
            origin = ready.request.origin_field(),
            "[menu] no owner window for the Win32 menu: the request is dropped"
        );
        return;
    };
    let Some(outer) = world
        .get_non_send::<EcsWorldSelfRef>()
        .map(|self_ref| self_ref.0.clone())
    else {
        tracing::warn!(
            event = "menu_outer_world_ref_missing",
            scope = ready.request.scope,
            "[menu] no reference to the outer world: the request is dropped"
        );
        return;
    };
    let ReadyMenu {
        request,
        plan,
        guard,
    } = ready;
    // 返ってくる取っ手は捨ててよい（捨ててもタスクは最後まで進む）。
    drop(wintf::executor::spawn_local(show_task(
        outer, request, owner, plan, guard,
    )));
}

/// 返事待ちを 1 回覗く。表示する計画ができたときだけ `Some`。
///
/// 返事待ちが無い tick は最初の判定で戻る（通常の tick の費用はこれだけ）。返事も期限もまだなら
/// 返事待ちを残して戻る。決着したら返事待ちを取り出し、⑴ 窓が既に無ければ記録して捨てる、
/// ⑵ 表示が抑止されていれば預かっていた右ダブルクリックを送って終える（別の窓の預かりは送らずに
/// 捨てる）、⑶ それ以外は預かりを捨てて計画を作る。⑴⑵ では旗の持ち主がここで落ちるので、表示 1 枚の旗はその場で降りる。
fn poll_once(world: &mut World, now: Instant) -> Option<ReadyMenu> {
    let result = match poll_step(world.get_non_send::<MenuDesk>()?.pending.as_ref()?, now) {
        PollOutcome::Wait => return None,
        PollOutcome::Decided(result) => result,
    };
    let PendingQuery {
        request,
        snapshot,
        guard,
        ..
    } = world.get_non_send_mut::<MenuDesk>()?.pending.take()?;
    // 預かりはどの決着でもここで取り出す。窓が消えていた場合も含めて、後の要求へ持ち越さない。
    // 返事を待っている間に届いた右ダブルクリック（2 度目の押下）もここで拾われる。
    let deferred = take_deferred_double_click(world, request.seat);

    if !request.alive(world) {
        tracing::debug!(
            event = "menu_window_gone_while_waiting",
            scope = request.scope,
            origin = request.origin_field(),
            entity = request.window_entity().map(tracing::field::debug),
            "[menu] window gone while waiting for the reply: the request is dropped"
        );
        if request.window_entity().is_none() {
            super::reactor_show::release_foreground(world);
        }
        return None;
    }

    let scope = request.scope;
    // 別の窓の預かりは、この要求の決着では送らない。`decide` へ渡す前に捨てる。
    let deferred = deferred.filter(|d| {
        let same_window = d.scope == scope;
        if !same_window {
            tracing::trace!(
                event = "menu_deferred_double_click_scope_mismatch",
                request_scope = scope,
                deferred_scope = d.scope,
                "[menu] dropped the deferred right double-click: it belongs to another window"
            );
        }
        same_window
    });
    let interpreted = captions::interpret(result, request.visible_resource(), scope);
    match decide(interpreted.visibility, deferred.as_ref()) {
        // 抑止の記録（`info!`）は `interpret` が出している。
        Decision::Suppress { send_double_click } => {
            if send_double_click && let Some(deferred) = deferred {
                in_seat_map_mut::<MouseWiring>(world, request.seat)
                    .expect("預かりを取り出せたので MouseWiring は在る")
                    .send_pending_right_double_click(deferred);
            }
            None
        }
        Decision::Show => {
            if deferred.is_some() {
                tracing::trace!(
                    event = "menu_deferred_double_click_dropped",
                    scope = scope,
                    "[menu] dropped the deferred right double-click: the menu is shown"
                );
            }
            Some(ReadyMenu {
                request,
                plan: plan::build(snapshot, &interpreted.captions),
                guard,
            })
        }
    }
}

/// OS の表示の結果。選ばれた識別子（何も選ばずに閉じたら `None`）か、組み立てか表示の失敗。
pub(crate) type ShowResult = std::result::Result<Option<u32>, win32::ShowError>;

/// 表示のタスク（UI スレッドの実行器に載る）。メニューを出し、閉じた後に動作を 1 回だけ行う。
///
/// 中身は [`run_show`] を本番の表示関数（[`show_function`]）で呼ぶだけで、途中で待つ点は無い。
/// 旗の持ち主はこのタスクが抱えるので、1 度も進まないまま捨てられても旗は降りる。
async fn show_task(
    outer: Weak<RefCell<EcsWorld>>,
    request: MenuRequest,
    owner: HWND,
    plan: MenuPlan,
    guard: InFlightGuard,
) {
    let ready = ReadyMenu {
        request,
        plan,
        guard,
    };
    let show = show_function(ready.request.origin);
    run_show(&outer, ready, owner, show);
}

/// 本番の表示関数。リンクの持ち主は見えない窓なので、閉じた後に前面を戻す。
fn show_function(origin: MenuOrigin) -> fn(HWND, (i32, i32), &MenuPlan) -> ShowResult {
    match origin {
        MenuOrigin::Link => win32::show_and_return_foreground,
        MenuOrigin::Window { .. } | MenuOrigin::TrayIcon { .. } => win32::show,
    }
}

/// メニュー 1 枚分の仕事: 表示（[`display`]）→ 後始末と動作（[`finish`]）。表示の関数は引数で
/// 受ける（本番は [`show_function`]。テストは OS のメニューを出さずに結果だけを返す閉包を渡す）。
///
/// 旗の持ち主はこの関数の終わりまで生きているので、表示中の印は動作が終わるまで立っている。
/// 途中で戻る経路が増えても、降ろすのは持ち主の `Drop` なので降ろし忘れは起きない。
fn run_show(
    outer: &Weak<RefCell<EcsWorld>>,
    ready: ReadyMenu,
    owner: HWND,
    show: impl FnOnce(HWND, (i32, i32), &MenuPlan) -> ShowResult,
) {
    let ReadyMenu {
        request,
        plan,
        guard: _guard,
    } = ready;
    let _hold = areka_runtime::hold::engage();
    let outcome = display(&request, owner, &plan, show);
    finish(outer, &request, &plan, outcome);
}

/// メニューを出す。外側の World には触れない（弱い参照すら受け取らない）ので、表示の間も
/// tick は World を借りて回れる。
///
/// 「出した」の記録は表示の関数を呼ぶ**直前**に出す。OS の表示はメニューが閉じるまで戻らない
/// ので、呼んだ後に記録すると「出した」が「選ばれた」の直前にしか現れず、表示中のログを見ても
/// メニューが出ているかどうかが分からない。表示に失敗したときは、この行の後に失敗の行が続く。
fn display(
    request: &MenuRequest,
    owner: HWND,
    plan: &MenuPlan,
    show: impl FnOnce(HWND, (i32, i32), &MenuPlan) -> ShowResult,
) -> ShowResult {
    log_shown(request, plan.item_count(), Via::Win32);
    show(owner, request.screen_pos, plan)
}

/// メニューの出し方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Via {
    WinUi3,
    Win32,
}

impl Via {
    fn as_str(self) -> &'static str {
        match self {
            Via::WinUi3 => "winui3",
            Via::Win32 => "win32",
        }
    }
}

/// メニューを出したことを記録する。
pub(crate) fn log_shown(request: &MenuRequest, items: usize, via: Via) {
    tracing::info!(
        event = "menu_shown",
        scope = request.scope,
        origin = request.origin_field(),
        items = items,
        via = via.as_str(),
        "[menu] shown"
    );
}

/// メニューが閉じた後の仕事: 結果を記録し、表示中に届いた預かりを捨て、選ばれた項目の動作を
/// 1 回だけ呼ぶ。動作が送った知らせは、戻る前に受け手へ渡す。
///
/// 外側の World は `try_borrow_mut` で借りる。ここはメニューの表示が戻った直後で、表示中に
/// 入れ子で回っていた tick はどれも自分の借用を返し終えているので、通常は借りられる。
/// それでも借りられなければ待たず、やり直しもせず、`debug!` で記録して終える——UI スレッドで
/// 借用が空くのを待つと、借りている側（同じスレッド）が進めず固まるからである。World が既に
/// 捨てられていた場合（アプリの終了中）も同じく記録して終える。どちらの場合も、選ばれていれば
/// 「選ばれた」の行は先に出ている（選択そのものは起きた。動作に至らなかった理由は後続の行が語る）。
///
/// 預かっていた右ダブルクリックは、World を借りられたどの終わり方でも最初に取り出して捨てる。
/// 表示中に届いた解放は預かりを残す（[`on_char_pointer_released`] の doc）が、表示の後には
/// [`decide`] の tick が来ないので、ここで捨てないと後の無関係な要求の抑止で送られてしまう。
/// World を借りられなかったときは捨てる手段が無い。
///
/// 動作を呼ぶのは、操作した窓がまだ窓ハンドルを持っているときだけである。表示中も
/// tick は回るので、SHIORI の終了指示などで窓が消えていることが実際に起こりうる。
fn finish(
    outer: &Weak<RefCell<EcsWorld>>,
    request: &MenuRequest,
    plan: &MenuPlan,
    outcome: ShowResult,
) {
    let scope = request.scope;
    let selected = record_result(request, plan, outcome);
    let Some(outer) = outer.upgrade() else {
        return world_unavailable(scope, "world dropped");
    };
    let Ok(mut ecs) = outer.try_borrow_mut() else {
        return world_unavailable(scope, "world busy");
    };
    act(ecs.world_mut(), request, selected);
    drain_layer_notices(ecs.world_mut());
}

/// 閉じた結果を記録し、選ばれた項目の動作を引き当てる。
pub(crate) fn record_result(
    request: &MenuRequest,
    plan: &MenuPlan,
    outcome: ShowResult,
) -> Option<(u32, MenuAction)> {
    let (scope, origin) = (request.scope, request.origin_field());
    match outcome {
        Err(win32::ShowError::Build(error)) => {
            tracing::error!(
                event = "menu_build_failed",
                scope = scope,
                origin = origin,
                error = %error,
                hresult = format_args!("{:#010X}", error.code().0),
                "[menu] building the menu failed"
            );
            None
        }
        Err(win32::ShowError::Track(error)) => {
            tracing::error!(
                event = "menu_display_failed",
                scope = scope,
                origin = origin,
                error = %error,
                hresult = format_args!("{:#010X}", error.code().0),
                "[menu] TrackPopupMenuEx failed"
            );
            None
        }
        Ok(None) => {
            tracing::debug!(
                event = "menu_dismissed",
                scope = scope,
                origin = origin,
                "[menu] dismissed"
            );
            None
        }
        Ok(Some(id)) => match plan.action(id) {
            Some((frame, action)) => {
                tracing::info!(
                    event = "menu_selected",
                    scope = scope,
                    origin = origin,
                    frame = frame.map(tracing::field::debug),
                    id = id,
                    "[menu] selected"
                );
                Some((id, action))
            }
            None => {
                // 計画は識別子を自分で払い出して OS へ渡しているので、ここへは来ないはずである。
                tracing::warn!(
                    event = "menu_selected_unknown_id",
                    scope = scope,
                    id = id,
                    "[menu] the selected id has no action in the plan"
                );
                None
            }
        },
    }
}

/// 表示中に届いた預かりを捨て、選ばれていて窓がまだ在れば動作を 1 回呼ぶ。
pub(crate) fn act(world: &mut World, request: &MenuRequest, selected: Option<(u32, MenuAction)>) {
    let scope = request.scope;
    if take_deferred_double_click(world, request.seat).is_some() {
        tracing::trace!(
            event = "menu_deferred_double_click_dropped",
            scope = scope,
            "[menu] dropped the right double-click deferred while the menu was open"
        );
    }
    let Some((id, action)) = selected else {
        return;
    };
    if !request.alive(world) {
        tracing::debug!(
            event = "menu_window_gone",
            scope = scope,
            origin = request.origin_field(),
            id = id,
            "[menu] window gone after menu"
        );
        return;
    }
    action(
        world,
        &MenuContext {
            seat: request.seat,
            scope,
        },
    );
}

/// 外側の World を借りられなかったことを記録する。動作は行わない。
fn world_unavailable(scope: u32, reason: &'static str) {
    tracing::debug!(
        event = "menu_world_unavailable",
        scope = scope,
        reason = reason,
        "[menu] world unavailable after menu"
    );
}

#[cfg(test)]
#[path = "trigger_tests.rs"]
mod trigger_tests;

#[cfg(test)]
#[path = "trigger_flow_tests.rs"]
mod trigger_flow_tests;

#[cfg(test)]
#[path = "trigger_show_tests.rs"]
mod trigger_show_tests;

#[cfg(test)]
#[path = "trigger_wired_tests.rs"]
mod trigger_wired_tests;

#[cfg(test)]
#[path = "trigger_origin_tests.rs"]
mod trigger_origin_tests;
