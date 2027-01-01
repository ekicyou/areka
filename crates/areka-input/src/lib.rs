//! UI→kanade のマウス入力配信配線。
//!
//! キャラ窓のポインタイベントを捉え、当たり判定名を collision-geometry の resolver で解決し、
//! 送出間引き（`throttle`）を通して kanade へマウス入力メッセージとして配信する薄い配線層。

pub mod balloon;
pub mod balloon_wheel;
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    clippy::type_complexity
)]
mod bindings;
pub mod char_watch;
pub mod choice_drain;
pub mod click;
mod drag;
mod hover_region;
pub mod input_slot;
pub mod link_press;
mod release_inside;
pub mod seat_route;
pub mod shell_box;
pub mod shell_box_handler;
pub(crate) mod throttle;
pub mod user_break;
pub mod user_response;
mod wheel;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use areka_emo_present::EmoPresenter;
use areka_interface::exit::ExitOrigin;
use areka_kanade::{ClickButton, CloseReason, KanadeMsg, MouseButton, MouseEventKind, MouseInput};
use bevy_ecs::prelude::*;
use wintf::ecs::WindowHidden;
use wintf::ecs::drag::{OnDragEnd, OnDragStart};
use wintf::ecs::pointer::{DoubleClick, OnPointerMoved, OnPointerPressed, Phase, PointerState};

use areka_placement::seat::{GhostSeatId, in_seat_map, in_seat_map_mut};
use areka_placement::seat_windows::seat_window_entities;
use areka_placement::spawn::{BalloonWindowMarker, CharWindowMarker, GhostWindowMarker};
use areka_runtime::app_exit::quit_app;
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::hit_region::{HitRegion, resolve_hit_region};
use areka_runtime::hold;
use areka_runtime::target_map::{balloon_target, shell_target};
use throttle::{MouseMoveThrottle, plan_mouse_move};

/// UI スレッド所有のマウス入力配信資源（NonSend）。
///
/// kanade への投函端（[`Sender`] クローン）・per-scope 間引き状態・当たり判定 resolver の
/// 供給源（実／mock の差し替えシーム・[`RegionSource`]）・注入可能な時刻源（`now_ms`）を
/// 1 資源に束ねる。[`Sender`] 単体は `Send` だが、resolver（presenter 読み）と間引き状態が
/// UI スレッド所有ゆえ NonSend 1 個に束ねる（`RuntimeWiring` 前例と同型・順序依存なし self-gating）。
///
/// 送出ヘルパを呼ぶのはこの crate のハンドラ（移動・押下・解放・ドラッグ）と見張りの系（`char_watch`）。
/// `wire_mouse_input` が World へ挿入する（areka-session がゴーストの起動に成功するごとに呼ぶ）。
///
/// crate の外の本番のコードが呼ぶ操作は 4 つである: メニュー側が使う右ダブルクリックの預かりの取り出しと送出
/// （`take_pending_right_double_click`／`send_pending_right_double_click`・[`PendingDoubleClick`] の
/// 不変条件）と、メニューの「終了」と OS の窓の閉鎖要求の受け口が呼ぶ `send_close_request` と、席の窓を
/// 隠す側が呼ぶ `set_muted`。
pub struct MouseWiring {
    /// `GhostRuntime::kanade()` クローン（std mpsc）。
    sender: Sender<KanadeMsg>,
    /// per-scope 間引き状態（scope→状態）。
    throttle: HashMap<u32, MouseMoveThrottle>,
    /// 実／mock の差し替えシーム。
    region_source: RegionSource,
    /// 注入可能 clock（既定: 起動からの経過 ms・単調）。
    now_ms: Box<dyn FnMut() -> u64>,
    /// 預かっている右ダブルクリック（高々 1 件・[`PendingDoubleClick`]）。
    pending_right_double_click: Option<PendingDoubleClick>,
    /// 押下の控え（鍵＝キャラ窓の entity とボタン・解放で取り出す・[`click::PressNote`]）。
    presses: HashMap<(Entity, ClickButton), click::PressNote>,
    /// 窓ごとの出入りの見張りの状態（鍵＝キャラ窓の entity・[`hover_region::HoverState`]）。
    hover: HashMap<Entity, hover_region::HoverState>,
    /// 窓ごとのホイールの溜め（鍵＝キャラ窓の entity・[`wheel::WheelAccum`]）。
    wheel: HashMap<Entity, wheel::WheelAccum>,
    /// 応答の履歴に載せるゴースト名（一覧の値を切り詰めたもの・試験の構築子では空）。
    ghost: Arc<str>,
    /// マウスの知らせを閉じているか（[`MouseWiring::set_muted`]）。
    muted: bool,
    /// OS の「マウスを止めたと見なす時間」（ms）の読み口。
    hover_ms: fn() -> u64,
    /// OS のボタンがどれか押されているかの読み口。
    buttons_held: fn() -> bool,
}

/// 押下ハンドラが預かる右ダブルクリック 1 件分の材料。
///
/// # 不変条件
///
/// これは `OnMouseDoubleClick`（Ref5＝1）を**組み立てる材料**であって、送出の決定ではない。
/// 送るかどうかを決める場所はメニュー側の引き金の 1 か所に限る。
/// 規則は「右クリックでメニューを出すなら捨てる・ゴーストが `popupmenu.visible`＝0 でメニューを
/// 抑止したときだけ [`MouseWiring::send_pending_right_double_click`] で送る」。この crate は
/// 預かるだけで自分からは送らず、メニューを参照もしない（依存はメニュー → この crate の向き）。
/// したがってメニュー側が取り出さない限り、預かった右ダブルクリックは SHIORI へ届かない。
#[derive(Debug)]
pub struct PendingDoubleClick {
    /// 操作した窓のスコープ番号（本体側 0・相方側 1）。
    pub scope: u32,
    /// 配信空間の座標（縮約後サーフェス px）。[`HitRegion::surface_point`] の値そのまま。
    pub surface_pos: (i64, i64),
    /// 当たり判定名（無ければ `None`）。
    pub region: Option<String>,
}

/// 当たり判定名の供給源シーム（実／mock）。
///
/// `Presenter` は `wire_mouse_input` が本番で構築する。`Mock` はテスト専用。
pub enum RegionSource {
    /// 実運用: presenter で `resolve_hit_region` を呼ぶ。
    Presenter,
    /// テスト用: 固定写像で `HitRegion` を返す。
    Mock(fn(u32, i64, i64) -> HitRegion),
}

impl MouseWiring {
    /// 実運用の構築子（既定 clock＝構築時に捕捉した [`Instant`] からの経過 ms）。
    ///
    /// 既定 clock は `Instant::now()` を読むので、決定論テストは `with_clock` で clock を注入する。
    ///
    /// [`Instant`]: std::time::Instant
    pub fn new(sender: Sender<KanadeMsg>, region_source: RegionSource) -> Self {
        let start = std::time::Instant::now();
        Self {
            sender,
            throttle: HashMap::new(),
            region_source,
            now_ms: Box::new(move || start.elapsed().as_millis() as u64),
            pending_right_double_click: None,
            presses: HashMap::new(),
            hover: HashMap::new(),
            wheel: HashMap::new(),
            ghost: Arc::from(""),
            muted: false,
            hover_ms: char_watch::os_hover_ms,
            buttons_held: char_watch::os_buttons_held,
        }
    }

    /// テスト用の構築子（決定的 clock を注入する）。
    #[cfg(any(test, feature = "test-support"))]
    fn with_clock(
        sender: Sender<KanadeMsg>,
        region_source: RegionSource,
        now_ms: Box<dyn FnMut() -> u64>,
    ) -> Self {
        Self {
            sender,
            throttle: HashMap::new(),
            region_source,
            now_ms,
            pending_right_double_click: None,
            presses: HashMap::new(),
            hover: HashMap::new(),
            wheel: HashMap::new(),
            ghost: Arc::from(""),
            muted: false,
            hover_ms: || 400,
            buttons_held: || false,
        }
    }

    /// (scope, 窓 client 物理 px) → [`HitRegion`]（当たり判定名＋配信空間の座標）。
    ///
    /// - [`RegionSource::Mock`] → `f(scope, x, y)`（presenter を無視）。
    /// - [`RegionSource::Presenter`] → `Some(p)` なら `resolve_hit_region(world, p, scope, x, y)`。
    ///   `presenter` 不在（`RuntimeWiring` 未挿入＝boot 前／失敗時）は `region: None` へ正常縮退する
    ///   （collision-geometry の消費想定どおり・trace）。このとき `surface_point` は**無変換の
    ///   入力値**とする——presenter が居なければ実適用 k を知る術が無く、等倍相当（縮約は恒等）が
    ///   唯一整合する縮退規約である（presenter 側の k 不在縮退と同じ扱い。座標空間の
    ///   正準契約は `areka_runtime::hit_region` の冒頭 doc）。
    ///
    /// # 座標空間
    ///
    /// 座標の全体像の正本は [`areka_runtime::hit_region`] の冒頭 doc（受領空間・吸収点・配信空間・
    /// shell 限定の旨）である。本 doc はそこへの参照＋本層の差分のみを述べる。
    ///
    /// - 受領する `x`/`y` は当該 shell 窓の client 物理 px であり、**そのまま** resolver へ渡す
    ///   （呼び手側で ÷k しない＝前処理は二重縮約になる）。
    /// - ÷k は resolver の先の presenter（`hit_region_client`）が吸収する。本層は縮約の式を持たない。
    /// - 返る [`HitRegion::surface_point`] が SHIORI へ配信する座標（縮約後サーフェス px）であり、
    ///   throttle の位置比較だけは縮約前の client px を使い続ける（[`plan_and_send_move`] 参照）。
    ///
    /// [`plan_and_send_move`]: MouseWiring::plan_and_send_move
    fn resolve_region(
        &self,
        world: &World,
        presenter: Option<&EmoPresenter>,
        scope: u32,
        x: i64,
        y: i64,
    ) -> HitRegion {
        match self.region_source {
            RegionSource::Mock(f) => f(scope, x, y),
            RegionSource::Presenter => match presenter {
                Some(p) => resolve_hit_region(world, p, scope, x, y),
                None => {
                    tracing::trace!(
                        event = "mouse_region_degrade",
                        scope,
                        "RuntimeWiring 不在（boot 前／失敗時）: region None へ正常縮退"
                    );
                    // k 不明ゆえ等倍相当（縮約は恒等）＝受領した client 物理 px をそのまま配信空間の値とする。
                    HitRegion {
                        scope,
                        region: None,
                        surface_point: (x, y),
                    }
                }
            },
        }
    }

    /// per-scope 間引き判定を通し、送出条件成立時のみ `OnMouseMove` 相当を送出する。
    ///
    /// per-scope の [`MouseMoveThrottle`] を引き（無ければ既定生成）、[`plan_mouse_move`] で
    /// (次状態, 送出可否) を求めて次状態を保存し、送出可否が true のときだけ
    /// `KanadeMsg::Mouse(MouseInput { .., kind: Move })` を [`Sender`] へ送る。
    ///
    /// # 2 つの座標空間
    ///
    /// - `client_pos`: 窓 client 物理 px。**throttle の位置比較専用**であり、縮約前の空間を保持し
    ///   続ける唯一の分岐である（縮約すると移動検出の実効粒度が k 倍粗くなる）。
    /// - `surface_pos`: resolver が返した縮約後サーフェス px。**配信する `MouseInput{x,y}` の値**
    ///   であり、`region` と同一空間に揃う。k=1.0 では両者が一致する。
    ///
    /// 座標契約の全体像は [`areka_runtime::hit_region`] の冒頭 doc（正本）を参照。
    /// 返り値は実際に送出したか。
    /// 送出失敗（kanade 停止後の [`Sender`] エラー）は warn＋no-op（false 返し）。
    fn plan_and_send_move(
        &mut self,
        scope: u32,
        client_pos: (i64, i64),
        surface_pos: (i64, i64),
        region: Option<String>,
    ) -> bool {
        let now = (self.now_ms)();
        let state = self.throttle.entry(scope).or_default();
        let (next, send) = plan_mouse_move(state, client_pos, &region, now);
        *state = next;

        if !send {
            return false;
        }

        let (x, y) = surface_pos;
        self.send_mouse(
            MouseInput {
                scope,
                x,
                y,
                region,
                kind: MouseEventKind::Move,
            },
            "move",
        )
    }

    /// 終了指示（[`KanadeMsg::CloseRequest`]）を 1 件送る。
    ///
    /// これが kanade の**正規の終了の握手**（`OnClose` GET →終了挨拶の再生 → `\-` →解放）の
    /// 入口である。送るだけで窓には触れない——窓を閉じるのは握手が終わったことを知らせる
    /// 停止通知を受けた側（`areka_runtime::frame` の終了相）であり、この順序が
    /// 「終了挨拶をしてから消える」という見え方を作る。
    ///
    /// 送出失敗（kanade 停止後の [`Sender`] エラー）は warn＋no-op。既に kanade が
    /// 止まっているなら終了は進行済みであり、ここで新たに始めるものは無い。
    ///
    /// モジュール外から呼べるのは、メニューの「終了」と OS の窓の閉鎖要求の受け口がここを使うためである。
    /// 利用者起因の終了指示を送る本番の呼び手はその 2 つである。
    /// 操作した窓のスコープは呼び手が `reason` に載せる。
    pub fn send_close_request(&mut self, reason: CloseReason) {
        if self
            .sender
            .send(KanadeMsg::CloseRequest { reason })
            .is_err()
        {
            tracing::warn!(
                event = "close_request_send_failed",
                reason = ?reason,
                "kanade Sender 送出失敗（actor 停止後）: no-op で継続"
            );
        }
    }

    /// `OnMouseDoubleClick` 相当を無条件送出する（間引きなし）。
    ///
    /// クリックは間引き対象外ゆえ throttle を通さず即送出する。`surface_pos` は resolver が返した
    /// 縮約後サーフェス px＝配信空間の値。throttle を経ないため本経路に
    /// client px は現れない。座標契約の正本は [`areka_runtime::hit_region`] の冒頭 doc。
    /// 送出失敗は warn＋no-op。
    fn send_double_click(
        &mut self,
        scope: u32,
        surface_pos: (i64, i64),
        region: Option<String>,
        button: MouseButton,
    ) {
        let (x, y) = surface_pos;
        self.send_mouse(
            MouseInput {
                scope,
                x,
                y,
                region,
                kind: MouseEventKind::DoubleClick { button },
            },
            "double_click",
        );
    }

    /// 席のマウスの知らせを閉じる（真）・開く（偽）。閉じている間の知らせは trace で記録して捨てる。
    ///
    /// 終了指示（[`send_close_request`](Self::send_close_request)）は閉じていても送る。
    pub fn set_muted(&mut self, muted: bool) {
        if self.muted && !muted {
            wintf::ecs::world::TickWaker::new().wake_after(std::time::Duration::ZERO);
        }
        self.muted = muted;
    }

    /// 送りの門が閉じているか（メニューの門か、閉じ中）。[`send_mouse`](Self::send_mouse) の条件と揃える。
    pub(crate) fn is_closed(&self) -> bool {
        hold::is_held() || self.muted
    }

    /// マウスの知らせを 1 件送り、送れたら応答の履歴に積む。失敗は warn＋何もしない。返り値は送れたか。
    fn send_mouse(&self, input: MouseInput, kind_name: &'static str) -> bool {
        if hold::is_held() {
            tracing::trace!(event = "mouse_held_by_menu", kind = kind_name);
            return false;
        }
        let scope = input.scope;
        if self.muted {
            tracing::trace!(
                event = "mouse_muted",
                ghost = %self.ghost,
                scope,
                kind = kind_name,
                "席のマウスの知らせを閉じている: 捨てる"
            );
            return false;
        }
        let record = input.clone();
        if self.sender.send(KanadeMsg::Mouse(input)).is_err() {
            tracing::warn!(
                event = "mouse_send_failed",
                scope,
                kind = kind_name,
                "kanade Sender 送出失敗（actor 停止後）: no-op で継続"
            );
            return false;
        }
        user_response::push_mouse(&self.ghost, record);
        true
    }

    /// 右ダブルクリックを預かる。前の預かりがあれば捨てて上書きする（残すのは最新の 1 件だけ）。
    pub fn defer_right_double_click(&mut self, pending: PendingDoubleClick) {
        self.pending_right_double_click = Some(pending);
    }

    /// 預かりを取り出す。取り出した後は空になる。
    pub fn take_pending_right_double_click(&mut self) -> Option<PendingDoubleClick> {
        self.pending_right_double_click.take()
    }

    /// 取り出した預かりを `OnMouseDoubleClick`（右ボタン＝Ref5 が 1）として送る。
    ///
    /// 中身は `send_double_click` を右ボタンで呼ぶだけである。
    pub fn send_pending_right_double_click(&mut self, pending: PendingDoubleClick) {
        self.send_double_click(
            pending.scope,
            pending.surface_pos,
            pending.region,
            MouseButton::Right,
        );
    }
}

/// ゴーストの起動に成功するごとに areka-session が呼ぶ（状態の載せ替え＝n 回・系は登録しない）。
///
/// kanade Sender クローンで `MouseWiring`（`RegionSource::Presenter`）を作り、席を据えるまで預ける
/// （[`seat_route::bind_pending_input`] が席の表へ移す）。
/// self-gating＝窓 spawn と挿入の順序に依存しない（click-through 登録と同型）。
///
/// 実行系の起動（`areka_session::runtime_boot::boot_runtime`）が成功した後に呼ばれる前提で `Presenter` を選ぶ。region は押された時に
/// 窓の席の `RuntimeWiring`（`put_session` が席の表へ据える）の presenter で解く（席に結線が無ければ
/// `resolve_region` が region None へ正常縮退する）。
///
/// `ghost` は応答の履歴に載せるゴースト名（一覧の値）。kanade の答えの外の口もここで設置する（冪等）。
pub fn wire_mouse_input(world: &mut World, sender: Sender<KanadeMsg>, ghost: &str) {
    user_response::connect_kanade();
    let mut name = ghost.to_string();
    user_response::fit_text(&mut name);
    let mut wiring = MouseWiring::new(sender, RegionSource::Presenter);
    wiring.ghost = Arc::from(name);
    seat_route::pending(world).mouse = Some(wiring);
}

/// キャラ窓へポインタハンドラ（[`on_char_pointer_moved`]／[`on_char_pointer_pressed`]）を装着する。
///
/// 全 [`CharWindowMarker`] 窓に `OnPointerMoved`＋`OnPointerPressed` を挿入する
/// （バルーン窓には付けない＝バルーンにマウス送出なし）。
///
/// # 依存方向
///
/// この結線は本来 `areka_placement::spawn` が担うのが素直だが、依存は
/// `areka_input → areka_placement` の向きで、配置の crate は入力の crate のハンドラを持てない。
/// ゆえにハンドラ装着は placement に依存できる**この crate 側**が所有する。
///
/// # タイミング契約
///
/// `spawn_ghost_windows` の**直後**に同一 `&mut World` クロージャ内で呼ぶこと
/// （キャラ窓が既に存在する状態）。同一 World-mutation 内で同期実行するため async race はない。
///
/// # ドラッグの受け手
///
/// 同じ `insert` で `OnDragStart`（`drag::on_char_drag_start`）と `OnDragEnd`
/// （`drag::on_char_drag_end_and_notify`）も入れる。この `OnDragEnd` は `areka_placement::spawn` が
/// 先に付けた `OnDragEnd(on_char_drag_end)` を**置き換える**（同じ型の部品は 1 つの窓に 1 つ）。
/// 包みが同じ `on_char_drag_end` を先に呼ぶので位置の保存は続く。順を入れ替えない
/// （`spawn_ghost_windows` の直後に呼ぶ。逆にすると spawn が包みを上書きし、知らせが止まる）。
/// バルーン窓（`OnDragEnd(on_balloon_drag_end)`）には何も付けない。
pub fn attach_char_pointer_handlers(world: &mut World, seat: GhostSeatId) {
    let char_windows = seat_window_entities::<CharWindowMarker>(world, seat);
    for e in char_windows {
        world.entity_mut(e).insert((
            OnPointerMoved(on_char_pointer_moved),
            OnPointerPressed(on_char_pointer_pressed),
            OnDragStart(drag::on_char_drag_start),
            OnDragEnd(drag::on_char_drag_end_and_notify),
        ));
    }
}

// ---------------------------------------------------------------------------
// ポインタハンドラ（wintf `PointerEventHandler` 署名）
//
// 署名は `fn(&mut World, sender: Entity, entity: Entity, ev: &Phase<PointerState>) -> bool`
// （`wintf::ecs::pointer::PointerEventHandler`）。Bubble 相のみ処理し Tunnel は no-op false
// （伝播続行）。キャラ窓への登録は `attach_char_pointer_handlers` で行う。
// ---------------------------------------------------------------------------

/// キャラ窓 `CharWindowMarker.scope`（usize→u32）を上限つきの採番で取り出す。
///
/// マーカー不在（本来キャラ窓には常在）と上限越え（`window_scope` が理由を記録する）は `None` を返し、
/// 呼び手は no-op で縮退する（panic しない）。
///
/// モジュール外から呼べるのは、メニュー側も「右クリックされた窓のスコープ」を同じ規則で
/// 引くためである。
pub fn char_scope(world: &World, entity: Entity) -> Option<u32> {
    areka_runtime::target_map::window_scope(world.get::<CharWindowMarker>(entity)?.scope)
}

/// (scope, 窓 client 物理 px) → [`HitRegion`] を owned で解決する。
///
/// presenter 借用（`&RuntimeWiring`）と間引き状態（`&mut MouseWiring`）が同じ `&mut World` 上の別
/// NonSend 資源であるため、**presenter を含む解決は共有借用のみで完結させ結果を owned で取り
/// 出してから** `&mut MouseWiring` を取る（送出は呼び手が行う）。`RuntimeWiring` 不在（boot 前／失敗時）
/// は presenter=None ゆえ `resolve_region` が `region: None` へ正常縮退する（RegionSource::Mock は
/// presenter を無視）。呼び手は事前に `MouseWiring` 在を確認済み。
///
/// 返り値には `region` に加えて配信空間の座標 [`HitRegion::surface_point`] が載る。
/// 呼び手はこれを `MouseInput{x,y}` へ載せ、throttle へは受領した client px を渡す。
fn resolve_hit_owned(world: &World, window: Entity, scope: u32, x: i64, y: i64) -> HitRegion {
    let wiring = window_mouse_wiring(world, window)
        .expect("MouseWiring は呼び手が窓の席で存在確認済み（self-gating）");
    // 共有借用同士（&MouseWiring と &RuntimeWiring）ゆえ両立する。presenter は窓の席の RuntimeWiring 不在で None。
    let presenter = window_runtime_wiring(world, window).map(RuntimeWiring::presenter);
    wiring.resolve_region(world, presenter, scope, x, y)
}

/// 窓の席（席の印が無ければ `None`）。
pub(crate) fn window_seat(world: &World, window: Entity) -> Option<GhostSeatId> {
    world.get::<GhostWindowMarker>(window).map(|m| m.seat)
}

/// 窓の席のマウスの結線（記録しない。記録して捨てる口は [`seat_route::seat_wiring`]）。
pub(crate) fn window_mouse_wiring(world: &World, window: Entity) -> Option<&MouseWiring> {
    in_seat_map::<MouseWiring>(world, window_seat(world, window)?)
}

fn mouse_wiring_mut(world: &mut World, seat: GhostSeatId) -> &mut MouseWiring {
    in_seat_map_mut::<MouseWiring>(world, seat).expect("MouseWiring は呼び手が席で存在確認済み")
}

/// 窓の席の毎フレームの結線（窓に席の印が無い・席に結線が無ければ `None`）。
pub(crate) fn window_runtime_wiring(world: &World, window: Entity) -> Option<&RuntimeWiring> {
    in_seat_map::<RuntimeWiring>(world, window_seat(world, window)?)
}

/// 窓が隠れているか。表示層が絵を隠しただけ（`\s[-1]`・`\b[-1]`・バルーンの自動で閉じる）でも隠れている。
///
/// 表示層に相手が居なければ、隠れていないと答える。
pub(crate) fn window_hidden(world: &World, window: Entity) -> bool {
    let picture_hidden = || {
        let target = match world.get::<BalloonWindowMarker>(window) {
            Some(balloon) => balloon_target(balloon.scope as u32),
            None => shell_target(world.get::<CharWindowMarker>(window)?.scope as u32),
        };
        let presenter = window_runtime_wiring(world, window)?.presenter();
        Some(!presenter.target_visible(target)?)
    };
    world.get::<WindowHidden>(window).is_some() || picture_hidden().unwrap_or(false)
}

/// キャラ窓のポインタ移動ハンドラ（Bubble のみ処理）。
///
/// `CharWindowMarker.scope` と `PointerState.client_point`（窓 client 物理 px・前処理せず resolver へ
/// 渡す）を取り、当たり判定を解決し `plan_mouse_move` の間引き判定を通して送出条件成立時のみ
/// `KanadeMsg::Mouse(Move)` を送出する。窓の席に `MouseWiring` が無ければ窓ごとに 1 度 `input_seat_unresolved`
/// を記録して false。Tunnel 相は伝播続行のため常に false。
///
/// 座標: 間引きの位置比較は受領した client px のまま、配信する
/// `MouseInput{x,y}` は resolver が返した `surface_point`（縮約後サーフェス px）。
pub fn on_char_pointer_moved(
    world: &mut World,
    _sender: Entity,
    entity: Entity,
    ev: &Phase<PointerState>,
) -> bool {
    let state = match ev {
        Phase::Tunnel(_) => return false,
        Phase::Bubble(s) => s,
    };

    // 箱の前段: 箱の選択肢の行の上は強調だけで、シェルへは送らない。
    if shell_box_handler::on_box_pointer_moved(world, entity, state) {
        return true;
    }

    let Some(seat) = window_mouse_wiring(world, entity).and(window_seat(world, entity)) else {
        seat_route::warn_unresolved_once::<MouseWiring>(world, entity);
        return false;
    };
    let Some(scope) = char_scope(world, entity) else {
        return false;
    };
    let x = state.client_point.x as i64;
    let y = state.client_point.y as i64;

    // 止まったカーソルにも毎 tick 配られる。間引きは位置が同じなら何も送らず状態も変えないので、解かずに返す。
    if window_mouse_wiring(world, entity)
        .and_then(|w| w.throttle.get(&scope))
        .is_some_and(|t| t.seen_at((x, y)))
    {
        return false;
    }

    // presenter 借用を解いて解決結果を owned で取り出してから &mut MouseWiring を取る。
    let hit = resolve_hit_owned(world, entity, scope, x, y);
    let wiring = mouse_wiring_mut(world, seat);
    // throttle 比較＝client px（縮約前）／配信＝surface_point（縮約後）。
    wiring.plan_and_send_move(scope, (x, y), hit.surface_point, hit.region)
}

/// キャラ窓のポインタ押下ハンドラ（Bubble のみ処理）。
///
/// - **Ctrl+左ダブルクリック（結線前）／Ctrl+Shift+左ダブルクリック → 強制退避**:
///   終了の統合操作（出所 `Escape`）を呼び、全窓を閉じて終了を指示し、`run()` 復帰→main
///   shutdown→`ForceQuit` 系列へ委ねる。起動に失敗した・固まったゴーストから抜ける口として残す。true。
/// - **Ctrl+左ダブルクリック（結線済み・Shift 非押下）→ Ctrl は無視する**:
///   終了指示は送らない。下の「左ダブルクリック（Ctrl なし）」とまったく同じに扱う。
///   利用者起因の終了指示を送るのはメニューの「終了」と OS の窓の閉鎖要求の受け口である。
/// - **左ダブルクリック（Ctrl なし）** → 当たり判定を解決し
///   `KanadeMsg::Mouse(DoubleClick{button: Left})` を送出。配信座標は resolver が返した
///   `surface_point`（縮約後サーフェス px）。true。
/// - **右ダブルクリック** → 当たり判定を解決するが**送らない**。スコープ・`surface_point`・
///   当たり判定名を [`PendingDoubleClick`] として高々 1 件預かる（前の預かりは上書き）。送るか
///   どうかはメニュー側が決める。true。
/// - **中／拡張ボタンのダブルクリック** → 送出しない（`OnMouseDoubleClickEx` は送らない）。false。
/// - **単発クリック**（`DoubleClick::None`）→ 送出しない。false。
/// - 右クリックメニューは本ハンドラでは扱わない（引き金は右ボタンの解放）。
///
/// Tunnel 相は伝播続行のため常に false。送出・預かりは `MouseWiring` 不在時 self-gating no-op（強制退避は
/// 上流で処理済みゆえ wiring 非依存）。
pub fn on_char_pointer_pressed(
    world: &mut World,
    _sender: Entity,
    entity: Entity,
    ev: &Phase<PointerState>,
) -> bool {
    let state = match ev {
        Phase::Tunnel(_) => return false,
        Phase::Bubble(s) => s,
    };

    // 強制退避（Ctrl+左ダブルクリック）。腕は 1 つだけである。
    //
    // 結線前（ghost boot 失敗・boot 前）、または Ctrl+**Shift** のとき、統合操作で全窓を閉じて
    // 終了を指示し、`run()` 復帰→main shutdown→`ForceQuit` 系列へ委ねる。起動に失敗した・
    // 固まったゴーストから抜ける口である。
    //
    // 結線済み（`MouseWiring` 在）で Shift 非押下なら Ctrl は無視し、下の左ダブルクリックの経路へ
    // そのまま落とす。終了指示を送るのはメニューの「終了」と OS の窓の閉鎖要求の受け口である。
    let wired = window_mouse_wiring(world, entity).is_some();
    if state.ctrl_down && state.double_click == DoubleClick::Left && (!wired || state.shift_down) {
        tracing::info!(
            event = "mouse_escape_close",
            wired,
            shift = state.shift_down,
            "Ctrl+左ダブルクリック（強制退避）: 全ゴースト窓を閉じる"
        );
        quit_app(world, ExitOrigin::Escape);
        return true;
    }

    link_press::forget_on_right_press(world, state);
    if hold::note_press(state) {
        return true;
    }

    // 箱の前段: 箱の選択肢の確定・箱での中断はシェルへ送らない。
    // 箱の判定は 1 回だけ。結果を控えてから返す（控えは結線の前は書かれない）。
    let by_box = shell_box_handler::on_box_pointer_pressed(world, entity, state);
    click::note_press(world, entity, state, by_box);
    if by_box {
        return true;
    }

    // 扱うのは左／右ダブルクリックのみ。中／拡張ボタン・単発クリックは何もしない。
    let right = match state.double_click {
        DoubleClick::Left => false,
        DoubleClick::Right => true,
        // Middle/XButton1/XButton2・None（単発）→ 送出しない。
        DoubleClick::Middle | DoubleClick::XButton1 | DoubleClick::XButton2 | DoubleClick::None => {
            return false;
        }
    };

    // 強制退避は上で処理済み。
    let Some((seat, _, _)) = seat_route::seat_wiring::<MouseWiring>(world, entity) else {
        return false;
    };
    let Some(scope) = char_scope(world, entity) else {
        return false;
    };
    let x = state.client_point.x as i64;
    let y = state.client_point.y as i64;

    let hit = resolve_hit_owned(world, entity, scope, x, y);
    let wiring = mouse_wiring_mut(world, seat);
    // 座標は surface_point（縮約後サーフェス px）。クリックは throttle を通らない。
    if right {
        // 右は送らずに預かる。送るかどうかはメニュー側が決める（[`PendingDoubleClick`] の不変条件）。
        wiring.defer_right_double_click(PendingDoubleClick {
            scope,
            surface_pos: hit.surface_point,
            region: hit.region,
        });
    } else {
        wiring.send_double_click(scope, hit.surface_point, hit.region, MouseButton::Left);
    }
    true
}

#[cfg(test)]
#[path = "char_pointer_tests.rs"]
mod tests;

#[cfg(any(test, feature = "test-support"))]
pub mod pointer_test_support;

#[cfg(test)]
#[path = "char_pointer_menu_tests.rs"]
mod menu_tests;

#[cfg(test)]
#[path = "char_clamp_tests.rs"]
mod char_clamp_tests;

#[cfg(test)]
mod char_scope_tests;

#[cfg(test)]
mod spawn_assembly_tests;

#[cfg(test)]
mod crash_report_tests;

#[cfg(test)]
mod user_response_tests;

#[cfg(test)]
mod send_mouse_record_tests;
