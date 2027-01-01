// UI スレッド常駐ランタイム（TextLayerRuntime／spawn_emo_text／present_frame）のテスト
// （`actor_*_tests.rs`・`sink` のテスト）が共有する部品（`crate::actor::test_support`）。

use std::collections::BTreeMap;
use std::ops::{ControlFlow, RangeInclusive};
use std::sync::{Arc, Mutex};

use areka_emo_compose::{BoxLayout, BoxName, EmoWorld, fold_boxes};
use areka_parsers::balloon::{
    BalloonCursor, BalloonModel, CursorColor, Font, FontColor, Origin, ValidRect, WindowPosition,
    WordWrapPoint,
};
use areka_parsers::shell::{parse, parse_boxes};
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::{ChildOf, Children};
use bevy_ecs::name::Name;
use bevy_ecs::prelude::World;
use dola::cue::{ActorKey, CueCommand, TalkCue};
use dola::time::testing::ms;
use dola::{TimePoint, TimeSpan};
use log_capture_kit::{CapturedEvent, capture};
use windows_numerics::Matrix3x2;
use wintf::com::shared::DispatcherQueueController;
use wintf::com::wuc::create_dispatcher_queue_controller;
use wintf::ecs::layout::Size as LayoutSize;
use wintf::ecs::widget::bitmap_source::AlphaMask;
use wintf::ecs::world::{EcsWorld, PostLayout, PreRenderSurface, RenderSurface};
use wintf::ecs::{
    AlphaMaskResource, Arrangement, FrameTime, GlobalArrangement, GraphicsCore, HitTest,
    OwnSurface, Point, Rect, SizeI, Visual, Window, WindowPos, WorldVisual, WucGraphicsResource,
    enqueue_surface_read,
};
use wintf_winmsg_executor::{FilterResult, MessageLoop};

use super::{ChoiceHitRow, SurfaceKeyOutcome, SurfaceKeyResolver, SurfaceRef, TextLayerRuntime};
use crate::bindings::{
    COINIT_MULTITHREADED, CoInitializeEx, Compositor, DQTAT_COM_ASTA, DQTAT_COM_NONE, ID2D1Device,
    PostQuitMessage,
};
use crate::place::{PlaceKey, TextPlace};
use crate::sink::{EmoTextSink, TextMsg, handle_text_msg_with};
use crate::state::TextItem;

// ── テスト土台 ──

/// 1 字の reveal 間隔。reveal は配送 duration 由来ゆえ、Text cue へ `N × REVEAL_INTERVAL` の
/// duration を焼き込んで 1 字 50 ms の進行を得る。
pub(crate) const REVEAL_INTERVAL: TimeSpan = ms(50);

/// `N` 字ぶんの配送 duration（`N × REVEAL_INTERVAL`）。
pub(crate) fn reveal_duration(text: &str) -> TimeSpan {
    REVEAL_INTERVAL.mul_div(areka_sakura::cluster::cluster_count(text) as u64, 1)
}

/// 起点 0 の台本の `at` の cue。
pub(crate) fn cue_at(
    actor: &str,
    at: TimeSpan,
    command: CueCommand,
    duration: TimeSpan,
) -> TalkCue {
    TalkCue::scheduled(
        TimePoint::ZERO,
        at,
        ActorKey::from(actor),
        command,
        duration,
    )
}

/// テスト用 cue。Text cue には配送 duration = `N × REVEAL_INTERVAL` を焼き込む。
/// 他コマンドは瞬時（duration=0）。
pub(crate) fn cue(actor: &str, at: TimeSpan, command: CueCommand) -> TalkCue {
    let duration = match &command {
        CueCommand::Text(t) => reveal_duration(t),
        _ => TimeSpan::ZERO,
    };
    cue_at(actor, at, command, duration)
}

/// 事前 queue 済みメッセージを全て処理し queue が空になった時点で抜ける bounded pump
/// （sink.rs テストの決定論パターン——WM_QUIT は posted メッセージが尽きた後にのみ配送）。
pub(crate) fn pump_until_idle() {
    // SAFETY: PostQuitMessage は現スレッドの message queue へ quit 要求を積むだけの
    // 無害な Win32 呼び出し（テストスレッド＝pump スレッド）。
    unsafe { PostQuitMessage(0) };
    MessageLoop::run(|_, _| FilterResult::Forward);
}

/// 捨てるときに UI のループを 1 回回す欄（装置と送信端の欄の後に置く）。
pub(crate) struct PumpOnDrop;

impl Drop for PumpOnDrop {
    fn drop(&mut self) {
        // 巻き戻りの途中で受け手が panic すると、二重の panic でプロセスが落ちる。
        if !std::thread::panicking() {
            pump_until_idle();
        }
    }
}

/// テスト用 BalloonModel（幾何のみ・font 未指定＝既定 ＭＳ ゴシック 12px・
/// validrect 未指定＝画像全域・wordwrap 未指定＝右辺折返し）。
pub(crate) fn geo_model() -> BalloonModel {
    balloon_model_of(
        Origin::new(Some(0), Some(0)),
        ValidRect::new(None, None, None, None),
        Font::new(None, None, FontColor::new(None, None, None)),
        None,
        None,
    )
}

/// 書き始めの位置・描画範囲・書体・書字方向・`budoux_newline` を決めたバルーン
/// （`windowposition`・`wordwrappoint` は書かない）。テストのバルーンはここで組む。
pub(crate) fn balloon_model_of(
    origin: Origin,
    validrect: ValidRect,
    font: Font,
    writing_mode: Option<&str>,
    budoux_newline: Option<&str>,
) -> BalloonModel {
    BalloonModel::new(
        WindowPosition::new(None, None),
        origin,
        WordWrapPoint::new(None, None),
        validrect,
        font,
        writing_mode.map(str::to_string),
        budoux_newline.map(str::to_string),
    )
}

/// cursor.\* を持つ BalloonModel（fixture 実導出＝square 塗り(105,25,25)＋白文字(255,255,255)）。
/// `geo_model` の幾何既定へ `with_cursor` で相乗せする。
pub(crate) fn cursor_model() -> BalloonModel {
    geo_model().with_cursor(BalloonCursor::new(
        Some("square".to_string()),
        CursorColor::new(Some(105), Some(25), Some(25)), // brush.color＝矩形塗り色
        CursorColor::new(Some(105), Some(25), Some(25)), // pen.color＝塗りと同じ色
        CursorColor::new(Some(255), Some(255), Some(255)), // font.color＝hover 白文字
        None,                                            // blendmethod（既定 none）
    ))
}

/// テスト用 WUC dispatcher と Compositor。
///
/// cargo test の各テストは専用スレッドで走り COM 未初期化ゆえ、ASTA を第一候補・失敗時
/// NONE を保険とする（未初期化スレッドでは ASTA が通る）。controller は Compositor より
/// 長寿命を要するため呼び出し側で保持する。
pub(crate) fn make_dispatcher_and_compositor() -> (DispatcherQueueController, Compositor) {
    let dq = create_dispatcher_queue_controller(DQTAT_COM_ASTA)
        .or_else(|e_asta| create_dispatcher_queue_controller(DQTAT_COM_NONE).map_err(|_| e_asta))
        .expect("DispatcherQueueController 生成失敗（ASTA/NONE いずれも不可）");
    let compositor = Compositor::new().expect("Compositor::new 失敗");
    (dq, compositor)
}

/// emo-present `VisualMount` の予約スロットを写した最小の形（窓の子で `Visual` だけを持つ。
/// 本物が持つ `HitTest` は持たせない）。
/// 窓は HWND の無い `Window`。返り値は (window, slot)。
pub(crate) fn spawn_reserved_slot(world: &mut World) -> (Entity, Entity) {
    let window = world.spawn(Window::default()).id();
    let slot = add_child_slot(world, window, "emo-text-layer-slot");
    (window, slot)
}

/// 窓に `Visual` だけを持つ子（名前 `name`）をもう 1 つ足す（2 つ目の差し込み口やシェルの面の代わり）。
pub(crate) fn add_child_slot(world: &mut World, window: Entity, name: &str) -> Entity {
    let id = world
        .spawn((
            Name::new(name.to_owned()),
            Visual::default(),
            ChildOf(window),
        ))
        .id();
    world.flush();
    id
}

/// 登録された箱の場所の鍵のうち最初の 1 つ（箱が 1 つだけのテストで引く）。
pub(crate) fn first_box_key(rt: &TextLayerRuntime) -> PlaceKey {
    rt.box_sites
        .keys()
        .find(|k| k.place != TextPlace::Balloon)
        .cloned()
        .expect("箱が登録されている")
}

// ── 当たり判定の World（窓・絵） ──

/// 左上 `(left, top)`・大きさ `size` の配置（窓のクライアント物理 px）。
pub(crate) fn arranged(left: f32, top: f32, size: (u32, u32)) -> GlobalArrangement {
    GlobalArrangement {
        transform: Matrix3x2::translation(left, top),
        bounds: Rect {
            left,
            top,
            right: left + size.0 as f32,
            bottom: top + size.1 as f32,
        },
    }
}

/// 位置 (0,0)・大きさ `size` の、自分では当たらない窓。
pub(crate) fn spawn_hit_window(world: &mut World, size: (u32, u32)) -> Entity {
    world
        .spawn((
            arranged(0.0, 0.0, size),
            HitTest::none(),
            WindowPos {
                position: Some(Point { x: 0, y: 0 }),
                size: Some(SizeI {
                    width: size.0 as i32,
                    height: size.1 as i32,
                }),
                ..Default::default()
            },
        ))
        .id()
}

/// 窓いっぱいの絵（親は呼び手が付ける）。マスクは `x < opaque_from_x` が透明・それより右が不透明。
pub(crate) fn spawn_picture(world: &mut World, size: (u32, u32), opaque_from_x: u32) -> Entity {
    let (w, h) = size;
    let mut px = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in opaque_from_x..w {
            px[((y * w + x) * 4 + 3) as usize] = 255;
        }
    }
    let mut mask = AlphaMaskResource::new();
    mask.set(AlphaMask::from_pbgra32(&px, w, h, w * 4));
    world
        .spawn((arranged(0.0, 0.0, size), HitTest::alpha_mask(), mask))
        .id()
}

/// 非透明ピクセル数（BGRA 密配列の α ≠ 0・draw.rs 檻と同じ述語）。
pub(crate) fn opaque_count(bytes: &[u8]) -> usize {
    bytes.chunks_exact(4).filter(|px| px[3] != 0).count()
}

// ══ 選択肢契約 API（inject_choice_hover／choice_hit_rows／choice_active・純粋・COM 不要） ══

/// 選択肢テキストを載せる Choice cue（duration はクラスタ数×REVEAL_INTERVAL・[`cue`] と同じ流儀）。
pub(crate) fn choice_cue(
    actor: &str,
    at: TimeSpan,
    id: &str,
    text: &str,
    refs: &[&str],
) -> TalkCue {
    let command = CueCommand::Choice {
        id: id.into(),
        text: text.into(),
        references: refs.iter().map(|s| s.to_string()).collect(),
    };
    cue_at(actor, at, command, reveal_duration(text))
}

// ══ 提示パイプラインとヒット行スナップショット配線（COM・headless） ══

/// 3 資源（GraphicsCore/WucGraphicsResource/予約スロット）を積んだ World を組む土台。
/// 返り値は (world, window, slot)。COM は本番 UI スレッド（MTA）を再現する。
/// 世界は wintf の段を持つ（[`render_frame`] で描画の係を回せる）。
pub(crate) fn com_world() -> (World, Entity, Entity) {
    let mut world = std::mem::take(ecs_world().world_mut());
    let (window, slot) = spawn_reserved_slot(&mut world);
    (world, window, slot)
}

/// 新しい GraphicsCore と WucGraphicsResource を作って World へ入れる（既にあれば差し替える）。
pub(crate) fn insert_gpu(world: &mut World) {
    let core = GraphicsCore::new().expect("GraphicsCore::new 失敗");
    let device = core.d2d_device().expect("d2d_device");
    let wuc = WucGraphicsResource::new(device.as_interface::<ID2D1Device>())
        .expect("WucGraphicsResource::new 失敗");
    world.insert_resource(core);
    world.insert_resource(wuc);
}

/// 窓の子の列（`Children` の順）。子が無ければ空。
pub(crate) fn window_children(world: &World, window: Entity) -> Vec<Entity> {
    world
        .get::<Children>(window)
        .map(|c| c.iter().copied().collect())
        .unwrap_or_default()
}

/// 拡大率 `k` の物理寸（`ceil(size × k)`・本番の差し込み口と同じ丸め）。
pub(crate) fn physical(size: (u32, u32), k: f32) -> (u32, u32) {
    (
        (size.0 as f32 * k).ceil() as u32,
        (size.1 as f32 * k).ceil() as u32,
    )
}

/// 描画の係を 1 回回してから actor の区画を読み戻す（BGRA 密配列）。
pub(crate) fn read_back(rt: &TextLayerRuntime, world: &mut World, actor: &ActorKey) -> Vec<u8> {
    render_frame(world);
    rt.surface(actor)
        .expect("供給面")
        .read_back(world)
        .expect("read_back")
}

// ── wintf の描画の係を回す足場 ──

/// 装置と WUC の資源を入れた、wintf の段を持つ世界。
pub(crate) fn ecs_world() -> EcsWorld {
    // SAFETY: COM の MTA 初期化。既に初期化済みのスレッドでは失敗を返すだけ。
    unsafe {
        let _ = CoInitializeEx(core::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let mut ecs = EcsWorld::new();
    insert_gpu(ecs.world_mut());
    ecs
}

/// HWND の無い窓の下に、物理寸 `physical`（拡大 1）の区画の持ち主 `name` と送りの節を置く。
/// 返り値は (窓, 持ち主, 送りの節)。
pub(crate) fn spawn_region_owner(
    world: &mut World,
    name: &str,
    physical: (u32, u32),
) -> (Entity, Entity, Entity) {
    let window = world.spawn(Window::default()).id();
    let owner = world
        .spawn((
            Name::new(name.to_owned()),
            Visual::default(),
            OwnSurface,
            Arrangement {
                size: LayoutSize {
                    width: physical.0 as f32,
                    height: physical.1 as f32,
                },
                ..Default::default()
            },
            HitTest::none(),
            ChildOf(window),
        ))
        .id();
    let scroll = world
        .spawn((
            Name::new(format!("{name}-scroll")),
            Visual::default(),
            WorldVisual::PENDING,
            Arrangement::default(),
            HitTest::none(),
            ChildOf(owner),
        ))
        .id();
    world.flush();
    (window, owner, scroll)
}

/// 文字の層の段の後の wintf の段（配置の伝搬 → 描画面の用意 → 描画面への描画）を 1 回回し、
/// `error!` が 0 であることを確かめて記録を返す。
pub(crate) fn render_frame(world: &mut World) -> Vec<CapturedEvent> {
    world.increment_change_tick();
    let ((), events) = capture(|| {
        world.run_schedule(PostLayout);
        world.run_schedule(PreRenderSurface);
        world.run_schedule(RenderSurface);
    });
    let errors: Vec<_> = events
        .iter()
        .filter(|e| e.level == tracing::Level::ERROR)
        .collect();
    assert!(errors.is_empty(), "描画の係が error を残した: {errors:?}");
    events
}

/// 描画面の持ち主 `owner` のこの回の `wintf::damage` の行（出ていなければ `None`・2 行は誤り）。
pub(crate) fn damage_row<'a>(
    world: &World,
    events: &'a [CapturedEvent],
    owner: Entity,
) -> Option<&'a CapturedEvent> {
    // wintf の記録の `entity` の欄の綴り（名前があれば名前・無ければ `Entity(..)`）。
    let label = world
        .get::<Name>(owner)
        .map_or_else(|| format!("Entity({owner:?})"), |n| n.to_string());
    let mut rows = events
        .iter()
        .filter(|e| e.message() == "[render_surface] damage" && e.field("entity") == Some(&label));
    let row = rows.next();
    assert!(rows.next().is_none(), "{label} の記録の行が 2 行ある");
    row
}

/// 記録の行の数の欄（`shift_area` など）。
pub(crate) fn field(row: &CapturedEvent, name: &str) -> u64 {
    row.field(name)
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| panic!("記録の欄 {name} が数でない: {row:?}"))
}

/// 次のフレームの時刻を差し込む（自動の上げ下げの相を時刻で決める）。
pub(crate) fn set_frame_time(world: &mut World, t: TimePoint) {
    world.insert_resource(FrameTime(t));
}

/// 描画面の持ち主の入れ物を、上がった子孫を重ねて待って読む（BGRA 密配列）。
pub(crate) fn read_container(world: &World, owner: Entity) -> Vec<u8> {
    enqueue_surface_read(world, owner)
        .expect("読み戻しを積む")
        .expect("まだ合成していない")
        .finish()
        .expect("読み戻しを待つ")
}

// ── 画素の数え上げ ──

/// 矩形 `(x0, y0, x1, y1)`（右と下は含まない）の中で `pred` を満たす画素の数。
/// 矩形は面（幅 `width`・丈は `bytes` の長さから）の内側へ切り詰める。
pub(crate) fn count_px(
    bytes: &[u8],
    width: u32,
    (x0, y0, x1, y1): (u32, u32, u32, u32),
    pred: impl Fn(&[u8]) -> bool,
) -> usize {
    let height = (bytes.len() / 4 / width.max(1) as usize) as u32;
    let (x1, y1) = (x1.min(width), y1.min(height));
    let mut n = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * width + x) * 4) as usize;
            if pred(&bytes[i..i + 4]) {
                n += 1;
            }
        }
    }
    n
}

/// 非透明（α ≠ 0）の画素か（draw.rs 檻と同じ述語）。
pub(crate) fn inked(px: &[u8]) -> bool {
    px[3] != 0
}

/// 当たり行の矩形を画素の境（左上は切り捨て・右下は切り上げ・負は 0）へ直す。
pub(crate) fn row_px(row: &ChoiceHitRow) -> (u32, u32, u32, u32) {
    let r = row.rect;
    (
        r.left.floor().max(0.0) as u32,
        r.top.floor().max(0.0) as u32,
        r.right.ceil().max(0.0) as u32,
        r.bottom.ceil().max(0.0) as u32,
    )
}

// ── 箱の表 ──

/// surfaces.txt の文面を `parse_boxes` → `fold_boxes` で畳んだ箱の表（文面は誤りを持たないこと）。
pub(crate) fn box_layout(source: &str) -> BoxLayout {
    let world = EmoWorld::build(&parse(source));
    let (layout, report) = fold_boxes(&parse_boxes(source), &BTreeMap::new(), &world);
    assert_eq!(report.issues, vec![], "文面は誤りを持たない");
    layout
}

/// サーフェス番号 → element番号の昇順の箱の名前の表。
pub(crate) fn box_index(
    layout: &BoxLayout,
    surfaces: RangeInclusive<u32>,
) -> BTreeMap<u32, Vec<BoxName>> {
    surfaces
        .map(|id| {
            let names = layout
                .placements(id)
                .iter()
                .map(|p| p.name.clone())
                .collect();
            (id, names)
        })
        .collect()
}

/// サーフェス `surface` に置いた箱の名前（名前は公開の構築口を持たないので表から拾う）。
pub(crate) fn box_name(layout: &BoxLayout, surface: u32, name: &str) -> BoxName {
    layout
        .placements(surface)
        .iter()
        .find(|p| p.name.as_str() == name)
        .expect("文面にある箱の名前")
        .name
        .clone()
}

/// 1 度組んだ箱の名前の表から名前を拾う。
pub(crate) fn box_in(index: &BTreeMap<u32, Vec<BoxName>>, name: &str) -> BoxName {
    index
        .values()
        .flatten()
        .find(|n| n.as_str() == name)
        .expect("文面にある箱の名前")
        .clone()
}

/// 偽の閉包: 数字ならその番号を表示、`-1` は非表示、それ以外は解決できない。
pub(crate) fn fake_resolver() -> SurfaceKeyResolver {
    Box::new(|_: &ActorKey, surface: SurfaceRef<'_>| match surface {
        SurfaceRef::Key("-1") => SurfaceKeyOutcome::Hide,
        SurfaceRef::Key(key) => key
            .parse()
            .map_or(SurfaceKeyOutcome::Unresolved, SurfaceKeyOutcome::Show),
        SurfaceRef::Id(id) => SurfaceKeyOutcome::Show(id),
    })
}

pub(crate) fn emote(actor: &str, key: &str) -> TalkCue {
    cue(actor, TimeSpan::ZERO, CueCommand::Emote { key: key.into() })
}

pub(crate) fn text(actor: &str, t: &str) -> TalkCue {
    cue(actor, TimeSpan::ZERO, CueCommand::Text(t.into()))
}

/// actor の場所 `place` に届いた文字の項目（場所が無ければ空）。
pub(crate) fn items_at(rt: &TextLayerRuntime, actor: &str, place: TextPlace) -> Vec<TextItem> {
    rt.state()
        .place_state(&PlaceKey {
            actor: ActorKey::from(actor),
            place,
        })
        .map_or_else(Vec::new, |s| s.items().to_vec())
}

// ── 指令の部品（瞬時の cue・記録のドレイン） ──

/// 時刻 0・配送 duration 0 の cue（reveal を待たずに全部見える）。
pub(crate) fn instant(actor: &str, command: CueCommand) -> TalkCue {
    cue_at(actor, TimeSpan::ZERO, command, TimeSpan::ZERO)
}

/// 本文が id と同じ、参照なしの瞬時の選択肢（作るのは `state::test_support::choice`）。
pub(crate) fn choice(actor: &str, id: &str) -> TalkCue {
    crate::state::test_support::choice(actor, id, id)
}

pub(crate) fn balloon(actor: &str) -> PlaceKey {
    PlaceKey::balloon(&ActorKey::from(actor))
}

/// 3 つの受け口の形で届いた便りを全部記録するドレイン（本テストスレッド＝pump スレッド）。
pub(crate) fn spawn_message_drain(name: &str) -> (EmoTextSink, Arc<Mutex<Vec<TextMsg>>>) {
    let records = Arc::new(Mutex::new(Vec::new()));
    let (on_cue, on_upcoming, on_mark) = (
        Arc::clone(&records),
        Arc::clone(&records),
        Arc::clone(&records),
    );
    let (tx, _detached_drain) = areka_actor::spawn_ui(
        name,
        move |msg: TextMsg| -> Result<ControlFlow<()>, String> {
            handle_text_msg_with(
                msg,
                |c, _| {
                    on_cue.lock().expect("records").push(TextMsg::Cue(c));
                    Ok(())
                },
                |u| {
                    on_upcoming
                        .lock()
                        .expect("records")
                        .push(TextMsg::Upcoming(u));
                    Ok(())
                },
                |m| {
                    on_mark.lock().expect("records").push(m);
                    Ok(())
                },
            )
        },
    );
    (EmoTextSink::new(tx), records)
}

// ── 記録の捕まえ方 ──

/// 捕捉窓の中で `f` を走らせ、`(戻り値, 全部の記録)` を返す。窓の内側で対照の `error!` を 1 件
/// 出し、ERROR がちょうど 1 件であることをここで確かめる（「WARN が 0 件」の主張が捕捉窓の死で
/// 恒真になるのを防ぐ・`f` が ERROR を出していないことも同時に確かめる）。
pub(crate) fn capture_checked<R>(f: impl FnOnce() -> R) -> (R, Vec<CapturedEvent>) {
    let (value, events) = capture_alive(f);
    assert_eq!(
        events
            .iter()
            .filter(|e| e.level == tracing::Level::ERROR)
            .count(),
        1,
        "対照の 1 件のほかに ERROR が出たか、対照が数えられていない: {events:?}"
    );
    (value, events)
}

/// 対照の `error!` の文。
const CONTROL_MESSAGE: &str = "捕捉窓が生きていることの対照イベント";

/// 捕捉窓の中で `f` を走らせ、窓の内側で出した対照の `error!` が 1 件数えられることだけを確かめる
/// （`f` が ERROR を出す窓で特定の記録の 0 件を言うときに使う・数える側は記録の文で絞る）。
pub(crate) fn capture_alive<R>(f: impl FnOnce() -> R) -> (R, Vec<CapturedEvent>) {
    let (value, events) = capture(|| {
        tracing::error!("{CONTROL_MESSAGE}");
        f()
    });
    assert_eq!(
        events
            .iter()
            .filter(|e| e.message() == CONTROL_MESSAGE)
            .count(),
        1,
        "対照の記録が数えられていない（捕捉窓が死んでいる）: {events:?}"
    );
    (value, events)
}

/// 捕まえた記録のうち水準が `level` のものの数。
pub(crate) fn level_count(events: &[CapturedEvent], level: tracing::Level) -> usize {
    events.iter().filter(|e| e.level == level).count()
}

/// 記録の欄を f32 として読む（`{:?}` 表現の細部に依存しないよう、解析してから比べる）。
pub(crate) fn number_field(event: &CapturedEvent, name: &str) -> f32 {
    let raw = event
        .field(name)
        .unwrap_or_else(|| panic!("欄 {name} が記録に載っていない"));
    raw.parse()
        .unwrap_or_else(|_| panic!("欄 {name} の値 {raw} を数値として読めない"))
}

// ── 警告の文（発行点と 1 文字も違わないこと） ──

/// 折返し基準の警告（実機走行の判定が grep する語・変えると判定が静かに壊れる）。
pub(crate) const COARSE_WRAP_MESSAGE: &str = "折返し基準が描画範囲の外に解決された——実効の折返し位置は描画範囲の辺になる（バルーン定義側の粗さ）";

/// 無視した `origin` 宣言の警告（`actor_decoration.rs` の発行点）。
pub(crate) const IGNORED_ORIGIN_MESSAGE: &str = "origin に指定した文字の書き始めの位置が、文字を描いてよい範囲（validrect）の外にある——指定は使わず、範囲の書き始めの角から書いた";

/// 書体の高さ 0 の警告（`draw.rs`・解き直しの中の作者向けの `warn!`）。
pub(crate) const FONT_HEIGHT_ZERO: &str =
    "font.height が 0（DirectWrite fontsize は正値必須）のため既定値 12 へフォールバックする";

/// 選択肢とアンカーの印の定義の値の警告。
pub(crate) const MARKER_FALLBACK_MESSAGE: &str =
    "バルーンの定義の印の値は、そのとおりには描けないので既定で描く";
