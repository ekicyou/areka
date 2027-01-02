//! 右クリックメニュー。
//!
//! このファイルは登記の口を持つ: 枠 18 種（[`Frame::ALL`]）、登記の単位
//! （[`MenuItem`]）、枠ごとに 1 つだけ持つ供給関数（[`Supplier`]）、登記・取り消し・写しの
//! 取得（[`MenuRegistry`]）。列挙・切替・インストール・更新の各枠はメニュー本体を
//! 触らず、自分の枠へ供給関数を登記して項目を足している（登記者は `*_frame.rs`）。
//! 登記の口と kanade の送り口は席ごとの [`MenuWiring`]（席の表）が、表示 1 枚の旗・照会の返事待ちは
//! プロセスに 1 つの [`MenuDesk`] が持つ（メニューは 1 枚ずつ開く）。
//! 起動時の結線（[`wire_menu`]）と、本体が自分で登記する 2 項目（情報・終了）もここに置く。
//!
//! 配下の module は役割ごとに分かれる: [`layout`]（並びの表）・[`icons`]（固定の項目と見出しの図形）・[`plan`]（構造の計算）・[`captions`]（項目名と
//! 表示可否の照会）・[`trigger`]（引き金と表示の段取り）・[`win32`]（OS 表示）・
//! [`clipboard`]（クリップボードへの書き込み）・
//! [`link_menu`]（リンクの右クリックで開くコピーのメニュー）・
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
//! [`close_all_frame`]（「すべて終了」枠の供給関数）・
//! [`os_notification_frame`]（「通知を受け取る」枠の供給関数）・
//! [`start_menu_frame`]（「スタートメニューに登録」枠の供給関数）・
//! [`thumbnail`]（指している行のサムネイル）。

pub(crate) mod balloon_frame;
pub(crate) mod call_ghost_frame;
pub(crate) mod captions;
mod clipboard;
pub(crate) mod close_all_frame;
pub(crate) mod describe;
pub(crate) mod ghost_frame;
pub(crate) mod ghost_swap_frame;
mod icons;
pub(crate) mod info_frame;
pub(crate) mod install_frame;
mod layout;
mod link_menu;
pub(crate) mod os_notification_frame;
pub(crate) mod plan;
pub(crate) mod reactor_show;
pub(crate) mod readme_load;
pub(crate) mod readme_window;
pub(crate) mod reset_balloon_pos_frame;
pub(crate) mod reset_pos_frame;
pub(crate) mod roots_frame;
pub(crate) mod runtime_guide;
pub(crate) mod settings_frame;
pub(crate) mod shell_frame;
pub(crate) mod shortcut;
pub(crate) mod start_menu_frame;
mod thumbnail;
pub(crate) mod tray_open;
pub(crate) mod trigger;
pub(crate) mod update_frame;
pub(crate) mod version_info;
pub(crate) mod win32;

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender};

use crate::bindings::HWND;
use crate::reactor::ReactorPumped;
use areka_input::input_slot::InputSlot;
use areka_input::link_press::{LinkRelease, take_link_release};
use areka_interface::layer_notice::{LayerNotice, LayerNoticeDrain, LayerNoticeOrder, subscribe};
use areka_kanade::KanadeMsg;
use areka_reactor::MenuIcon;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::Schedules;
use wintf::ecs::Input;
use wintf::ecs::pointer::{OnPointerReleased, Phase, PointerState};

use areka_placement::seat::{
    GhostSeatForgetters, GhostSeatId, GhostSeatIndex, forget_in_seat_map, put_in_seat_map,
    seat_ghost_name,
};
use areka_placement::seat_windows::{seat_window_entities, seat_windows};
use areka_placement::spawn::{BalloonWindowMarker, CharWindowMarker};
use areka_reactor::TextWindowId;
use trigger::PendingQuery;

/// バージョン情報の窓の鍵。
pub(crate) const VERSION_INFO_WINDOW: TextWindowId = TextWindowId(0);
/// 説明書の窓の鍵。
pub(crate) const README_WINDOW: TextWindowId = TextWindowId(1);

/// メニューの枠。判別値を登記の添字に使う。画面の並びは [`layout`] が決める。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Frame {
    /// ゴースト
    Ghost,
    /// 他のゴーストを呼ぶ
    CallGhost,
    /// 交代モード
    GhostSwap,
    /// シェル
    Shell,
    /// バルーン
    Balloon,
    /// シェル位置初期化
    ResetPosition,
    /// バルーン位置初期化
    ResetBalloonPosition,
    /// ネットワーク更新
    Update,
    /// インストール
    Install,
    /// 置き場を追加
    RootAdd,
    /// 置き場を先頭へ
    RootFront,
    /// 置き場を外す
    RootRemove,
    /// 通知を受け取る
    OsNotification,
    /// スタートメニューに登録
    StartMenu,
    /// 設定…
    Settings,
    /// 情報
    Info,
    /// 終了
    Close,
    /// すべて終了
    CloseAll,
}

impl Frame {
    /// 全部の枠（判別値の順）。画面の並びの意味は持たない。
    pub(crate) const ALL: [Frame; 18] = [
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
        Frame::OsNotification,
        Frame::StartMenu,
        Frame::Settings,
        Frame::Info,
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
    /// 行の左に出す絵（Win32 のメニューは読まない）。
    pub icon: Option<MenuIcon>,
    /// 選ばれたときの動作か、子項目の列のどちらか一方。
    pub body: ItemBody,
}

/// 項目の中身。動作を持つ葉か、子項目を登記順に並べたサブメニュー。
pub(crate) enum ItemBody {
    Action(MenuAction),
    /// ゴースト・シェル・バルーンの一覧で選ぶ行。`thumbnail_dirs` は、サムネイルを探すフォルダを先に見る順に並べる。
    Choice {
        action: MenuAction,
        thumbnail_dirs: Vec<PathBuf>,
    },
    /// 本番で作るのは「ゴースト」「シェル」「バルーン」枠（[`ghost_frame`]・[`shell_frame`]・
    /// [`balloon_frame`]・一覧をサブメニューで出す）。
    Submenu(Vec<MenuItem>),
}

/// 登記の口。枠ごとに供給関数を高々 1 つ持つ。
///
/// ゴーストを起こすたびに `MenuWiring` は新品になるので、登記は起こすたびにやり直す。
#[derive(Default)]
pub(crate) struct MenuRegistry {
    slots: [Option<Supplier>; Frame::ALL.len()],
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

    /// 登記のある枠だけを [`Frame::ALL`] の順に、供給関数をその場で呼んで返す。
    pub(crate) fn snapshot(&self, world: &World, ctx: &MenuContext) -> Vec<(Frame, MenuItem)> {
        Frame::ALL
            .iter()
            .filter_map(|&frame| {
                let supplier = self.slots[frame as usize].as_ref()?;
                Some((frame, supplier(world, ctx)))
            })
            .collect()
    }

    /// 登記のある枠を [`Frame::ALL`] の順に返す（テスト専用の読み口・供給関数は呼ばない）。
    #[cfg(test)]
    pub(crate) fn registered_frames(&self) -> Vec<Frame> {
        Frame::ALL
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
    /// 最後に WinUI3 で開いたメニューの通し番号。
    last_serial: u64,
    /// この起動で最初の Win32 への逃げを `warn!` で記録したか。
    fallback_warned: bool,
    /// Win32 の道を起こす関数。本番は [`trigger::spawn_win32`]。
    spawn_win32: SpawnWin32,
    /// クリップボードへ文字列を書く関数。本番は [`clipboard::write`]。
    write_clipboard: clipboard::WriteClipboard,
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
            last_serial: 0,
            fallback_warned: false,
            spawn_win32: trigger::spawn_win32,
            write_clipboard: clipboard::write,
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

/// メニューの知らせの受信端。
struct MenuNotices(Receiver<LayerNotice>);

/// 知らせの受け手と席の消し方を登録する（`register_body` から、プロセスに 1 回）。
pub(crate) fn register_notices(world: &mut World) {
    world
        .get_resource_or_init::<GhostSeatForgetters>()
        .register(forget_seat_menu);
    let inbox = subscribe(world);
    world.insert_non_send(MenuNotices(inbox));
    world.get_resource_or_init::<Schedules>().add_systems(
        LayerNoticeDrain,
        take_notices.in_set(LayerNoticeOrder::Body),
    );
}

/// 届いている知らせを全部取り出し、メニューの結線・席への据え付け・窓の受け手の付け直しを行う。
///
/// 取り出しの段のほかに、[`tray_open::open_from_tray`] も先頭で呼ぶ（同じ刻みで据え直した席のメニューを、
/// 段を待たずに新しい結線で開く）。
fn take_notices(world: &mut World) {
    let Some(inbox) = world.get_non_send::<MenuNotices>() else {
        return;
    };
    let notices: Vec<_> = inbox.0.try_iter().collect();
    for notice in notices {
        match notice {
            LayerNotice::RuntimeWired { kanade, .. } => wire_runtime_menu(world, kanade),
            LayerNotice::SeatBound { seat, .. } => {
                let seated = world
                    .get_resource::<GhostSeatIndex>()
                    .is_some_and(|index| index.entity(seat).is_some());
                if seated {
                    bind_pending_menu(world, seat);
                } else {
                    world.remove_non_send::<PendingSeatMenu>();
                }
            }
            // 知らせの後に席の窓を閉じていれば、付ける相手が無い。
            LayerNotice::SeatWindowsChanged { seat } if seat_windows(world, seat).is_some() => {
                attach_release_handlers(world, seat);
            }
            _ => {}
        }
    }
}

/// 起こした実行系のメニューの結線を作り、全部の枠を登記する（MSIX 版では「スタートメニューに登録」を除く）。
fn wire_runtime_menu(world: &mut World, kanade: Sender<KanadeMsg>) {
    wire_menu(world, kanade);
    ghost_frame::register(world);
    ghost_swap_frame::register(world);
    shell_frame::register(world);
    balloon_frame::register(world);
    install_frame::register(world);
    roots_frame::register(world);
    update_frame::register(world);
    reset_pos_frame::register(world);
    reset_balloon_pos_frame::register(world);
    close_all_frame::register(world);
    os_notification_frame::register(world);
    start_menu_frame::register(world, areka_session::package::is_msix());
}

/// メニューを起動に結ぶ。起動と読み直しのたびに、`RuntimeWired` の知らせを受けて呼ぶ（系の登録は
/// [`register_menu_poll`] を `register_body` からプロセスに 1 回）。
///
/// 結線は預かるだけで、席を据えるときに [`bind_pending_menu`] がその席の表へ移す。
/// 行うのは結線状態の預け・組込 2 項目の登記までで、**窓には触れない**（返事の取り出しの
/// 登録は [`register_menu_poll`]）。解放ハンドラは `SeatWindowsChanged` の知らせを受けて
/// [`attach_release_handlers`] が付ける。
///
/// 運行（kanade）への送り口は照会（`KanadeMsg::ResourceQuery`）に使う。
pub(crate) fn wire_menu(world: &mut World, kanade: Sender<KanadeMsg>) {
    let mut wiring = MenuWiring::new(kanade);
    wiring
        .registry
        .register(Frame::Info, Rc::new(info_frame::info_item));
    wiring
        .registry
        .register(Frame::Settings, Rc::new(settings_frame::settings_item));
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
fn forget_seat_menu(world: &mut World, seat: GhostSeatId) {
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

/// クリップボードへ書く関数を差し替える（実際のクリップボードに触れないテスト用）。
#[cfg(test)]
pub(crate) fn use_write_clipboard_for_test(
    world: &mut World,
    write_clipboard: clipboard::WriteClipboard,
) {
    desk(world).write_clipboard = write_clipboard;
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
/// 振り分け（[`crate::reactor::icon_actions::run`]）・指している行のサムネイル（[`thumbnail::follow`]）を毎 tick の入力の段へ登録する（登録だけ・持ち物は置かない）。
///
/// 答えの見張りのほかは [`InputSlot::AfterBalloonLeave`] へ入れ、`dispatch_pointer_events` の後に走らせる——解放ハンドラが同じ tick に預けた返事待ちを、
/// その tick のうちに 1 度覗けるようにする。結果の読みは汲む系と返事の取り出しの後——同じ tick に
/// 帳簿が即答した「使えない」も読めるようにする。
///
/// `register_body` から呼ぶ（プロセスに 1 回）。
pub(crate) fn register_menu_poll(world: &mut World) {
    world.resource_mut::<Schedules>().add_systems(
        Input,
        trigger::poll_menu_query.in_set(InputSlot::AfterBalloonLeave),
    );
    world
        .resource_mut::<Schedules>()
        .add_systems(Input, reset_pos_frame::poll_reset_raise);
    world.resource_mut::<Schedules>().add_systems(
        Input,
        reactor_show::poll_menu_outcome
            .in_set(InputSlot::AfterBalloonLeave)
            .after(ReactorPumped)
            .after(trigger::poll_menu_query),
    );
    world.resource_mut::<Schedules>().add_systems(
        Input,
        crate::reactor::icon_actions::run
            .in_set(InputSlot::AfterBalloonLeave)
            .after(reactor_show::poll_menu_outcome),
    );
    world.resource_mut::<Schedules>().add_systems(
        Input,
        thumbnail::follow
            .in_set(InputSlot::AfterBalloonLeave)
            .after(reactor_show::poll_menu_outcome),
    );
}

/// キャラ窓の `OnPointerReleased`（部品は 1 窓に 1 つ）。クリックの判定 → リンクの判定 → メニューの順に呼ぶ。
/// 送出の端はどちらも同じ kanade の受け箱なので、クリックの段はメニューの照会より先に届く。
/// 返り値はメニューの側のもの。
fn on_char_release(
    world: &mut World,
    sender: Entity,
    entity: Entity,
    ev: &Phase<PointerState>,
) -> bool {
    let Phase::Bubble(state) = ev else {
        return false;
    };
    if swallowed(state) {
        return false;
    }
    areka_input::click::on_char_pointer_released(world, sender, entity, ev);
    let release = take_link_release(world, entity, state);
    route_link_release(world, sender, entity, ev, release)
}

/// 普通のバルーンの窓の `OnPointerReleased`（部品は 1 窓に 1 つ）。リンクの上で始まった右クリックだけを扱う。
fn on_balloon_release(
    world: &mut World,
    sender: Entity,
    entity: Entity,
    ev: &Phase<PointerState>,
) -> bool {
    let Phase::Bubble(state) = ev else {
        return false;
    };
    if swallowed(state) {
        return false;
    }
    let release = take_link_release(world, entity, state);
    route_link_release(world, sender, entity, ev, release)
}

/// メニューが飲んだ押下の離しなら、記録して真を返す。
fn swallowed(state: &PointerState) -> bool {
    let swallowed = areka_runtime::hold::take_swallowed_release(state);
    if swallowed {
        tracing::trace!(
            event = "menu_release_ignored",
            reason = "swallowed_by_menu",
            "[menu] ignored release"
        );
    }
    swallowed
}

/// 離しを、コピーのメニューか右クリックメニューへ振り分ける。右クリックメニューはキャラクターの窓だけが開く。
fn route_link_release(
    world: &mut World,
    sender: Entity,
    entity: Entity,
    ev: &Phase<PointerState>,
    release: LinkRelease,
) -> bool {
    match release {
        LinkRelease::NoLink if world.get::<BalloonWindowMarker>(entity).is_some() => false,
        LinkRelease::NoLink => trigger::on_char_pointer_released(world, sender, entity, ev),
        LinkRelease::Left => {
            tracing::trace!(
                event = "link_menu_ignored",
                reason = "released_elsewhere",
                "[menu] the copy menu is not opened"
            );
            false
        }
        LinkRelease::Same {
            seat,
            scope,
            candidates,
        } => link_menu::open(world, entity, ev.value(), seat, scope, candidates),
    }
}

/// 席の全部の窓へ解放ハンドラを付ける（キャラクターの窓は [`on_char_release`]・バルーンの窓は [`on_balloon_release`]）。
///
/// # タイミング契約
///
/// 席の窓が増減した知らせ（`SeatWindowsChanged`）を受けるたびに呼ぶ。付くのは呼ばれた時点に在る窓だけだが、
/// 窓を作る所と足す所はどれもこの知らせを送る。既に付いている窓へ呼んでも、同じハンドラで置き換わるだけで
/// 害は無い。
///
/// [`wire_menu`] との前後は問わない。ハンドラは結線（`MenuWiring`／`MouseWiring`）が無ければ
/// 解放を無視するだけなので、boot に失敗して結線の無い起動でも害は無い。
///
/// キャラクターの窓に付けた枚数は `debug!` で記録する。0 枚は意図した呼び方ではありえない（窓より先に呼んだ）
/// ので `warn!` にする——黙って 0 枚に付けると、メニューが出ない理由がログに残らない。
pub(crate) fn attach_release_handlers(world: &mut World, seat: GhostSeatId) {
    for window in seat_window_entities::<BalloonWindowMarker>(world, seat) {
        world
            .entity_mut(window)
            .insert(OnPointerReleased(on_balloon_release));
    }
    let char_windows = seat_window_entities::<CharWindowMarker>(world, seat);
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

/// 「終了」の供給関数。常に選べる。
fn close_item(_world: &World, _ctx: &MenuContext) -> MenuItem {
    MenuItem {
        label: captions::default_label(Frame::Close).to_string(),
        caption_resource: captions::resource_for(Frame::Close),
        enabled: true,
        checked: None,
        icon: Some(icons::of_frame(Frame::Close)),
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
mod link_menu_wiring_tests;

#[cfg(test)]
mod menu_four_scope_tests;

#[cfg(test)]
mod seat_pair_test_support;

#[cfg(test)]
mod seat_pair_tests;
