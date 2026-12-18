//! 右クリックメニュー。
//!
//! このファイルは登記の口を持つ: 枠 15 種とその並び（[`Frame::ORDER`]）、登記の単位
//! （[`MenuItem`]）、枠ごとに 1 つだけ持つ供給関数（[`Supplier`]）、登記・取り消し・写しの
//! 取得（[`MenuRegistry`]）。列挙・切替・インストール・更新の各枠はメニュー本体を
//! 触らず、自分の枠へ供給関数を登記して項目を足している（登記者は `*_frame.rs`）。
//! 登記の口と kanade の送り口は席ごとの [`MenuWiring`]（席の表）が、表示 1 枚の旗・照会の返事待ちは
//! プロセスに 1 つの [`MenuDesk`] が持つ（メニューは 1 枚ずつ開く）。
//! 起動時の結線（[`wire_menu`]）と、本体が自分で登記する 2 項目（説明書・終了）もここに置く。
//!
//! 配下の module は役割ごとに分かれる: [`plan`]（構造の計算）・[`captions`]（項目名と
//! 表示可否の照会）・[`trigger`]（引き金と表示の段取り）・[`win32`]（OS 表示）・
//! [`ghost_frame`]（「ゴースト」枠の供給関数）・
//! [`call_ghost_frame`]（「他のゴーストを呼ぶ」枠の供給関数）・
//! [`ghost_swap_frame`]（「交代モード」枠の供給関数）・
//! [`shell_frame`]・[`balloon_frame`]（「シェル」「バルーン」枠の供給関数）・
//! [`install_frame`]（「インストール」枠の供給関数）・
//! [`update_frame`]（「ネットワーク更新」枠の供給関数）・
//! [`roots_frame`]（「置き場を追加…」「置き場を外す」枠の供給関数）・
//! [`reset_pos_frame`]（「シェル位置初期化」枠の供給関数）・
//! [`reset_balloon_pos_frame`]（「バルーン位置初期化」枠の供給関数）・
//! [`tray_open`]（通知領域のアイコンの右クリックからメニューを開く入口）・
//! [`close_all_frame`]（「すべて終了」枠の供給関数）。

pub(crate) mod balloon_frame;
pub(crate) mod call_ghost_frame;
pub(crate) mod captions;
pub(crate) mod close_all_frame;
pub(crate) mod describe;
pub(crate) mod ghost_frame;
pub(crate) mod ghost_swap_frame;
pub(crate) mod info_frame;
pub(crate) mod install_frame;
pub(crate) mod plan;
pub(crate) mod reactor_show;
pub(crate) mod reset_balloon_pos_frame;
pub(crate) mod reset_pos_frame;
pub(crate) mod roots_frame;
pub(crate) mod runtime_guide;
pub(crate) mod shell_frame;
pub(crate) mod shortcut;
pub(crate) mod tray_open;
pub(crate) mod trigger;
pub(crate) mod update_frame;
pub(crate) mod version_info;
pub(crate) mod win32;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::mpsc::Sender;

use crate::bindings::HWND;
use crate::reactor::ReactorPumped;
use areka_kanade::KanadeMsg;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::Schedules;
use wintf::ecs::Input;
use wintf::ecs::pointer::{OnPointerReleased, dispatch_pointer_events};

use areka_placement::seat::{GhostSeatId, forget_in_seat_map, put_in_seat_map, seat_ghost_name};
use areka_placement::spawn::CharWindowMarker;
use areka_session::readme;
use trigger::PendingQuery;

/// メニューの枠。宣言順がそのまま並び順（①・①'・①''・②〜⑬）で、判別値を登記の添字に使う。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Frame {
    /// ① ゴースト
    Ghost,
    /// ①' 他のゴーストを呼ぶ
    CallGhost,
    /// ①'' 交代モード
    GhostSwap,
    /// ② シェル
    Shell,
    /// ③ バルーン
    Balloon,
    /// ④ シェル位置初期化
    ResetPosition,
    /// ⑤ バルーン位置初期化
    ResetBalloonPosition,
    /// ⑥ ネットワーク更新
    Update,
    /// ⑦ インストール
    Install,
    /// ⑧ 置き場を追加
    RootAdd,
    /// ⑨ 置き場を先頭へ
    RootFront,
    /// ⑩ 置き場を外す
    RootRemove,
    /// ⑪ 説明書
    Readme,
    /// ⑫ 終了
    Close,
    /// ⑬ すべて終了
    CloseAll,
}

impl Frame {
    /// 枠の並び順。並びを決める場所はここだけで、写しも計画もこの順に従う。
    pub(crate) const ORDER: [Frame; 15] = [
        Frame::Ghost,
        Frame::CallGhost,
        Frame::GhostSwap,
        Frame::Shell,
        Frame::Balloon,
        Frame::ResetPosition,
        Frame::ResetBalloonPosition,
        Frame::Update,
        Frame::Install,
        Frame::RootAdd,
        Frame::RootFront,
        Frame::RootRemove,
        Frame::Readme,
        Frame::Close,
        Frame::CloseAll,
    ];
}

/// メニューを出した操作の文脈。供給関数と動作の両方へ渡す。
pub(crate) struct MenuContext {
    /// 右クリックされたキャラクター窓の席。印はこの席の今のゴーストから読み、動作はこの席へ当てる。
    pub seat: GhostSeatId,
    /// 右クリックされたキャラクター窓のスコープ番号（0＝本体側・1＝相方側）。
    pub scope: u32,
}

/// 枠の項目をその場で作る供給関数。メニューを出すたびに呼ばれる。
pub(crate) type Supplier = Rc<dyn Fn(&World, &MenuContext) -> MenuItem>;

/// 項目が選ばれたときの動作。メニューを閉じた後に 1 回だけ呼ばれる。
pub(crate) type MenuAction = Rc<dyn Fn(&mut World, &MenuContext)>;

/// 登記の単位。
pub(crate) struct MenuItem {
    /// 既定名（リソースが空のとき使う）。
    pub label: String,
    /// 文言に使う SHIORI リソース名（任意）。
    pub caption_resource: Option<&'static str>,
    /// `false` は選べない状態（灰色）で出す。
    pub enabled: bool,
    /// `Some(true)` でチェックを付ける。
    pub checked: Option<bool>,
    /// 選ばれたときの動作か、子項目の列のどちらか一方。
    pub body: ItemBody,
}

/// 項目の中身。動作を持つ葉か、子項目を登記順に並べたサブメニュー。
pub(crate) enum ItemBody {
    Action(MenuAction),
    /// 本番で作るのは「ゴースト」「シェル」「バルーン」枠（[`ghost_frame`]・[`shell_frame`]・
    /// [`balloon_frame`]・一覧をサブメニューで出す）。
    Submenu(Vec<MenuItem>),
}

/// 登記の口。枠ごとに供給関数を高々 1 つ持つ。
///
/// ゴーストを起こすたびに `MenuWiring` は新品になるので、登記は起こすたびにやり直す。
#[derive(Default)]
pub(crate) struct MenuRegistry {
    slots: [Option<Supplier>; Frame::ORDER.len()],
}

impl MenuRegistry {
    /// 枠へ供給関数を登記する。既に登記のある枠は後から来たものへ置き換え、`warn!` で記録する。
    pub(crate) fn register(&mut self, frame: Frame, supplier: Supplier) {
        if self.slots[frame as usize].replace(supplier).is_some() {
            tracing::warn!(
                event = "menu_registration_replaced",
                frame = ?frame,
                "[menu] registration replaced: the later supplier wins"
            );
        }
    }

    /// 枠の登記を取り消す。登記の無い枠に対しては何もしない。
    // 呼び手なし。
    #[allow(dead_code)]
    pub(crate) fn unregister(&mut self, frame: Frame) {
        self.slots[frame as usize] = None;
    }

    /// 登記のある枠だけを [`Frame::ORDER`] の順に、供給関数をその場で呼んで返す。
    pub(crate) fn snapshot(&self, world: &World, ctx: &MenuContext) -> Vec<(Frame, MenuItem)> {
        Frame::ORDER
            .iter()
            .filter_map(|&frame| {
                let supplier = self.slots[frame as usize].as_ref()?;
                Some((frame, supplier(world, ctx)))
            })
            .collect()
    }

    /// 登記のある枠を [`Frame::ORDER`] の順に返す（テスト専用の読み口・供給関数は呼ばない）。
    #[cfg(test)]
    pub(crate) fn registered_frames(&self) -> Vec<Frame> {
        Frame::ORDER
            .into_iter()
            .filter(|&frame| self.slots[frame as usize].is_some())
            .collect()
    }
}

/// 窓のクライアント座標を画面座標へ写す関数の型。写せなければ `None`。
///
/// 本番は [`win32::client_to_screen`] で、実在する窓ハンドルが要る。テストは実窓を作らずに
/// 解放ハンドラを通すため、ここへ純粋な関数を差し込む（`areka_input` の
/// `RegionSource::Mock` と同じ考え方の差し替え口）。
pub(crate) type ToScreen = fn(HWND, i32, i32) -> Option<(i32, i32)>;

/// 席のメニューの結線（席の表に席ごとに置く NonSend）。登記の口と、その席の運行（kanade）への送り口。
pub(crate) struct MenuWiring {
    /// 登記の口。各枠はここへ供給関数を登記する。
    pub registry: MenuRegistry,
    /// 照会（`KanadeMsg::ResourceQuery`）の送り口。
    kanade: Sender<KanadeMsg>,
}

impl MenuWiring {
    pub(crate) fn new(kanade: Sender<KanadeMsg>) -> Self {
        MenuWiring {
            registry: MenuRegistry::default(),
            kanade,
        }
    }
}

/// メニューの表示の机（プロセスに 1 つの NonSend）。旗と返事待ちを動かすのは [`trigger`] だけである。
pub(crate) struct MenuDesk {
    /// 表示は 1 枚まで。右ボタンの解放で立ち、[`trigger::InFlightGuard`] が落ちると降りる。
    in_flight: Rc<Cell<bool>>,
    /// 照会の返事待ち（高々 1 件・開いた窓の席を持つ）。[`trigger::poll_menu_query`] が毎 tick 覗く。
    pending: Option<PendingQuery>,
    /// クライアント座標から画面座標への写し。本番は [`win32::client_to_screen`]。
    to_screen: ToScreen,
    /// WinUI3 で開いているメニュー（高々 1 つ）。
    open: Option<reactor_show::OpenMenu>,
    /// この起動で最初の Win32 への逃げを `warn!` で記録したか。
    fallback_warned: bool,
    /// Win32 の道を起こす関数。本番は [`trigger::spawn_win32`]。
    spawn_win32: SpawnWin32,
}

/// Win32 の道を起こす関数の型（テストは OS のメニューを出さずに書き留めるだけの関数を差し込む）。
pub(crate) type SpawnWin32 = fn(&mut World, trigger::ReadyMenu);

impl MenuDesk {
    fn new(to_screen: ToScreen) -> Self {
        MenuDesk {
            in_flight: Rc::new(Cell::new(false)),
            pending: None,
            to_screen,
            open: None,
            fallback_warned: false,
            spawn_win32: trigger::spawn_win32,
        }
    }
}

/// 表示の机（無ければ本番の写しで置く）。
fn desk(world: &mut World) -> Mut<'_, MenuDesk> {
    if !world.contains_non_send::<MenuDesk>() {
        world.insert_non_send(MenuDesk::new(win32::client_to_screen));
    }
    world.non_send_mut::<MenuDesk>()
}

/// 起動は席を据えるより先に走るので、起動で作ったメニューの結線は席を据えるまでここで預かる。
pub(crate) struct PendingSeatMenu(MenuWiring);

/// メニューを起動に結ぶ。本体の `wire_body_after_runtime`（`BODY_SYSTEMS.after_runtime_wired`）から、
/// 起動と読み直しのたびに呼ぶ（入力の結線の直後・状態の載せ替え＝n 回。系の登録は [`register_menu_poll`] を
/// `register_systems` からプロセスに 1 回）。
///
/// 結線は預かるだけで、席を据えるときに [`bind_pending_menu`] がその席の表へ移す。
/// 行うのは結線状態の預け・組込 2 項目の登記までで、**窓には触れない**（返事の取り出しの
/// 登録は [`register_menu_poll`]）。呼ばれるのは窓を作るクロージャが動くより前（1 度目は
/// `app.run()` の前）で、キャラクター窓はまだ 1 枚も無いからである（窓を作る
/// クロージャは `app.run()` の中の tick で動く）。解放ハンドラはそのクロージャが
/// [`attach_release_handlers`] で付ける。
///
/// 運行（kanade）への送り口は照会（`KanadeMsg::ResourceQuery`）に使う。
pub(crate) fn wire_menu(world: &mut World, kanade: Sender<KanadeMsg>) {
    let mut wiring = MenuWiring::new(kanade);
    wiring
        .registry
        .register(Frame::Readme, Rc::new(readme_item));
    wiring.registry.register(Frame::Close, Rc::new(close_item));
    world.insert_non_send(PendingSeatMenu(wiring));
}

/// 預かったメニューの結線をその席の表へ移す（ほかの席の結線には触らない）。席を据えるたびに呼ぶ。
pub(crate) fn bind_pending_menu(world: &mut World, seat: GhostSeatId) {
    if let Some(PendingSeatMenu(wiring)) = world.remove_non_send::<PendingSeatMenu>() {
        put_in_seat_map(world, seat, wiring);
    }
}

/// 席のメニューの結線を消す（席の消し方として登録する）。
pub(crate) fn forget_seat_menu(world: &mut World, seat: GhostSeatId) {
    forget_in_seat_map::<MenuWiring>(world, seat);
}

/// 預かり中のメニューの結線（テストが登記を読む口）。
#[cfg(test)]
pub(crate) fn staged_menu(world: &World) -> &MenuWiring {
    &world
        .get_non_send::<PendingSeatMenu>()
        .expect("wire_menu で預けてある")
        .0
}

/// 画面座標への写しを差し替える（実窓の無いテスト用）。
#[cfg(test)]
pub(crate) fn use_to_screen_for_test(world: &mut World, to_screen: ToScreen) {
    desk(world).to_screen = to_screen;
}

/// Win32 の道を起こす関数を差し替える（OS のメニューを出さないテスト用）。
#[cfg(test)]
pub(crate) fn use_spawn_win32_for_test(world: &mut World, spawn_win32: SpawnWin32) {
    desk(world).spawn_win32 = spawn_win32;
}

/// 画面座標への写しを差し替えて結線し、最初の席へ移す（実窓の無いテスト用）。
#[cfg(test)]
pub(crate) fn wire_first_seat_menu(
    world: &mut World,
    kanade: Sender<KanadeMsg>,
    to_screen: ToScreen,
) {
    wire_menu(world, kanade);
    use_to_screen_for_test(world, to_screen);
    bind_pending_menu(world, GhostSeatId::FIRST);
}

/// 照会の返事の取り出し・「シェル位置初期化」の答えの見張り（[`reset_pos_frame::poll_reset_raise`]）・
/// WinUI3 のメニューの結果の読み（[`reactor_show::poll_menu_outcome`]）・通知領域のアイコンの知らせの
/// 振り分け（[`crate::reactor::icon_actions::run`]）を毎 tick の入力の段へ登録する（登録だけ・持ち物は置かない）。
///
/// 返事の取り出しは `dispatch_pointer_events` の後——解放ハンドラが同じ tick に預けた返事待ちを、
/// その tick のうちに 1 度覗けるようにする。結果の読みは汲む系と返事の取り出しの後——同じ tick に
/// 帳簿が即答した「使えない」も読めるようにする。
///
/// `BODY_SYSTEMS.menu_poll` として `register_systems` から呼ぶ（プロセスに 1 回）。
pub(crate) fn register_menu_poll(world: &mut World) {
    world.resource_mut::<Schedules>().add_systems(
        Input,
        trigger::poll_menu_query.after(dispatch_pointer_events),
    );
    world
        .resource_mut::<Schedules>()
        .add_systems(Input, reset_pos_frame::poll_reset_raise);
    world.resource_mut::<Schedules>().add_systems(
        Input,
        reactor_show::poll_menu_outcome
            .after(ReactorPumped)
            .after(trigger::poll_menu_query),
    );
    world.resource_mut::<Schedules>().add_systems(
        Input,
        crate::reactor::icon_actions::run.after(reactor_show::poll_menu_outcome),
    );
}

/// キャラ窓の `OnPointerReleased`（部品は 1 窓に 1 つ）。クリックの判定 → メニューの解放の順に呼ぶ。
/// 送出の端はどちらも同じ kanade の受け箱なので、クリックの段はメニューの照会より先に届く。
/// 返り値はメニューの側のもの。
fn on_char_release(
    world: &mut World,
    sender: Entity,
    entity: Entity,
    ev: &wintf::ecs::pointer::Phase<wintf::ecs::pointer::PointerState>,
) -> bool {
    if let wintf::ecs::pointer::Phase::Bubble(state) = ev
        && areka_input::hold::take_swallowed_release(state)
    {
        tracing::trace!(
            event = "menu_release_ignored",
            reason = "swallowed_by_menu",
            "[menu] ignored release"
        );
        return false;
    }
    areka_input::click::on_char_pointer_released(world, sender, entity, ev);
    trigger::on_char_pointer_released(world, sender, entity, ev)
}

/// 全 [`CharWindowMarker`] 窓へ解放ハンドラ（[`on_char_release`]＝クリックの判定 → メニューの引き金）を付ける。
///
/// # タイミング契約
///
/// キャラクター窓を作った**直後**に、同じ `&mut World` クロージャの中で呼ぶこと
/// （`ghost_session::prepare_ghost_windows` の窓を作るクロージャが
/// `areka_input::attach_char_pointer_handlers` の隣で呼ぶ）。付くのは呼ばれた時点に在る窓
/// だけだが、窓を作り直す `ghost_session::reopen_ghost_windows` も同じ `prepare_ghost_windows` を
/// 通るので、作り直した窓へもこのクロージャが付け直す。既に付いて
/// いる窓へ呼んでも、同じハンドラで置き換わるだけで害は無い。
///
/// [`wire_menu`] との前後は問わない。ハンドラは結線（`MenuWiring`／`MouseWiring`）が無ければ
/// 解放を無視するだけなので、boot に失敗して結線の無い起動でも害は無い。
///
/// 付けた枚数は `debug!` で記録する。0 枚は意図した呼び方ではありえない（窓より先に呼んだ）
/// ので `warn!` にする——黙って 0 枚に付けると、メニューが出ない理由がログに残らない。
pub(crate) fn attach_release_handlers(world: &mut World, seat: GhostSeatId) {
    let char_windows =
        areka_placement::seat_windows::seat_window_entities::<CharWindowMarker>(world, seat);
    let count = char_windows.len();
    for window in char_windows {
        world
            .entity_mut(window)
            .insert(OnPointerReleased(on_char_release));
    }
    if count == 0 {
        tracing::warn!(
            event = "menu_release_handlers_attached",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            count,
            "[menu] no character window to attach the release handler to: the menu cannot open"
        );
    } else {
        tracing::debug!(
            event = "menu_release_handlers_attached",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            count,
            "[menu] release handlers attached"
        );
    }
}

/// 枠へ供給関数を登記する（World 越しの入口）。結線の前に呼ばれたら `warn!` で記録して
/// 何もしない。呼び手は「ゴースト」枠の [`ghost_frame::register`]・「シェル」枠の
/// [`shell_frame::register`]・「バルーン」枠の [`balloon_frame::register`]・「インストール」枠の
/// [`install_frame::register`]・「ネットワーク更新」枠の [`update_frame::register`]・置き場の 2 枠の
/// [`roots_frame::register`]・「シェル位置初期化」枠の [`reset_pos_frame::register`]（どれもゴーストを起こすたび）。
pub(crate) fn register(world: &mut World, frame: Frame, supplier: Supplier) {
    let Some(mut wiring) = world.get_non_send_mut::<PendingSeatMenu>() else {
        tracing::warn!(
            event = "menu_register_no_wiring",
            frame = ?frame,
            "[menu] MenuWiring absent: the registration is dropped"
        );
        return;
    };
    wiring.0.registry.register(frame, supplier);
}

/// ⑪「説明書」の供給関数。有効／無効は写しを取るたびにファイルの在否で決まる。
/// 項目名とリソース名は [`captions::FRAME_CAPTIONS`] から引く。
fn readme_item(world: &World, ctx: &MenuContext) -> MenuItem {
    MenuItem {
        label: captions::default_label(Frame::Readme).to_string(),
        caption_resource: captions::resource_for(Frame::Readme),
        enabled: readme::is_available(world, ctx.seat),
        checked: None,
        body: ItemBody::Action(Rc::new(open_readme)),
    }
}

/// 「説明書」の動作。台本の `\![open,readme]` と同じ関数で開く。
fn open_readme(world: &mut World, ctx: &MenuContext) {
    readme::open_from_world(world, ctx.seat, readme::MENU_TAG);
}

/// ⑫「終了」の供給関数。常に選べる。
fn close_item(_world: &World, _ctx: &MenuContext) -> MenuItem {
    MenuItem {
        label: captions::default_label(Frame::Close).to_string(),
        caption_resource: captions::resource_for(Frame::Close),
        enabled: true,
        checked: None,
        body: ItemBody::Action(Rc::new(request_close)),
    }
}

/// 「終了」の動作。終了の指示の受け付けの判定へ、メニューを出した窓の席とスコープを渡す。
/// 窓を閉じるのは、終了の握手が終わったことを受けた側である。
fn request_close(world: &mut World, ctx: &MenuContext) {
    areka_session::seat_closing::request_close(world, ctx.seat, ctx.scope);
}

#[cfg(test)]
#[path = "mod_registry_tests.rs"]
mod registry_tests;

#[cfg(test)]
#[path = "mod_wiring_tests.rs"]
mod wiring_tests;

#[cfg(test)]
mod seat_pair_test_support;

#[cfg(test)]
mod seat_pair_tests;
