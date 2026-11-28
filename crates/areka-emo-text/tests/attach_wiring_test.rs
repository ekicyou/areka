//! # attach_wiring_test — 予約スロットへの装着配線の統合テスト
//!
//! 2 つの target（sakura/kero 相当）を実 `EmoPresenter` に登録して表示を確立し、
//! `text_slot_view(target)` で得た view を結線 API（`register_actor_view`——view →
//! `TextSlotBinding` → routing 登録）で actor（\0／\1）へ振り分け、各 actor のテキストが
//! 対応するバルーンの予約スロットへ**独立に**描画されることを readback で検証する。
//!
//! - emo-present は読み取り消費のみ（TextSlotView 経由）で改変しない。
//! - GPU/WUC は headless 実資源（`GraphicsCore::new()`）。
//! - 時刻は常に注入（フレームの時刻）・実時間 sleep 不使用。

#[path = "support/mod.rs"]
mod support;

use dola::time::testing::ms;
use support::present_at;
use support::{
    build_target_assets, make_world_with_gpu, opaque_count, pump_until_idle, read_back,
    render_frame, show_surface,
};

use std::cell::RefCell;
use std::rc::Rc;

use areka_emo_present::{EmoPresenter, PresentCommand, TargetId};
use areka_emo_text::actor::{TextLayerRuntime, TextSlotBinding, spawn_emo_text};
use areka_emo_text::state::TextLayerConfig;
use areka_parsers::balloon::BalloonModel;
use areka_sakura::contract::{ActorKey, CueCommand, CueSink, TalkCue, TimeSpan};
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::Children;
use bevy_ecs::prelude::World;
use log_capture_kit::{ExpectField, capture, expect_one};
use wintf::ecs::layout::{hit_test, hit_test_entity};
use wintf::ecs::{
    DPI, GlobalArrangement, GraphicsCommandList, HitTest, HitTestMode, OwnSurface, PointF, Visual,
    VisualGraphics, Window,
};

/// テスト用 cue（共有の間隔つき cue へ本ファイルの間隔を渡す）。
fn cue(actor: &str, at: TimeSpan, command: CueCommand) -> TalkCue {
    support::cue(actor, at, command, ms(0))
}

// ── 合成入力の生成補助（上流公開 API で本物を組む） ─────────

/// sakura/kero 相当の 2 target（原寸が異なる 2 バルーン）を表示確立まで組む。
/// 返り値: (presenter, window0, window1)。原寸は target0=(140,80)・target1=(120,60)。
fn setup_two_targets(world: &mut World) -> (EmoPresenter, Entity, Entity) {
    // 窓 entity には `DPI` component を明示的に載せる。不在だと `derive_scale` の縮退分岐
    // （error! ＋ k=1.0）を通り、縮退が正常経路になりすまして観測できない。
    let window0 = world.spawn((Window::default(), DPI::from_dpi(96, 96))).id();
    let window1 = world.spawn((Window::default(), DPI::from_dpi(96, 96))).id();

    let (emo_world0, atlas0) = build_target_assets(140, 80, 0x11);
    let (emo_world1, atlas1) = build_target_assets(120, 60, 0x22);

    let mut presenter = EmoPresenter::new();
    presenter
        // 作者基準 DPI は正典既定の 96（ukadoc）。本番は boot が descript の実値を供給する。
        .attach_target(TargetId(0), window0, emo_world0, atlas0, 96);
    presenter.attach_target(TargetId(1), window1, emo_world1, atlas1, 96);
    show_surface(&mut presenter, world, TargetId(0));
    show_surface(&mut presenter, world, TargetId(1));
    (presenter, window0, window1)
}

// ── k≠1 の単一 target フィクスチャ（`from_view` 檻用） ─────────────────

/// k>1 檻の native 原寸（作者画像空間・k 不変であるべき寸）。
///
/// 140/80 とも偶数ゆえ k=2 では `scaled_extent` が端数を作らない。本檻が問うのは丸めでなく
/// 「どちらの寸を読むか」の向きで、丸めは [`SUB_UNITY_NATIVE`] 側の檻が持つ。
const SCALED_NATIVE: (u32, u32) = (140, 80);

/// k<1 檻の native 原寸。
///
/// k<1 の順写像は単射でない。丸め権威 `scale_len` は k=4/5 で `142 → round(113.6) = 114` と
/// `143 → round(114.4) = 114` を返し（77 と 78 もともに 62）、異なる原寸が同じ物理寸へ潰れる。
/// 物理寸から原寸を復元する逆写像は原理的に存在せず、逆写像で導くと (142, 77) は (143, 78)
/// を返して落ちる。k>1 は拡大写像で原寸が分離するので衝突せず、「k≥1 で緑」は k<1 の証拠にならない。
const SUB_UNITY_NATIVE: (u32, u32) = (142, 77);

/// 窓 DPI を指定して balloon 相当の単一 target（native 原寸 [`SCALED_NATIVE`]）を表示確立まで組む。
///
/// 作者基準 DPI は正典既定の 96（ukadoc）ゆえ **k = window_dpi / 96**（192 → k=2）。
/// `setup_two_targets` は k=1.0 固定で、k=1 では `surface_size()` と `physical_size()` が恒等に
/// なり取り違えが観測できない。本フィクスチャはその盲点を潰す。
fn setup_scaled_target(world: &mut World, window_dpi: u16) -> (EmoPresenter, Entity) {
    setup_target_with_dpis(world, window_dpi, 96, SCALED_NATIVE)
}

/// 窓 DPI・作者 DPI・native 原寸を明示して単一 target を表示確立まで組む（**k<1 を作れる**版）。
///
/// `author_dpi > window_dpi` にすると k<1 になる（例: 作者 120／窓 96 → k=4/5）。これは本番
/// 到達可能な構成である——`parse_author_dpi` は `dpi,120` のような宣言値を素通しするため、
/// 120 DPI 基準で描いたゴーストを 100% 表示のモニタに出せばそのまま k=4/5 になる。
fn setup_target_with_dpis(
    world: &mut World,
    window_dpi: u16,
    author_dpi: u16,
    native: (u32, u32),
) -> (EmoPresenter, Entity) {
    let window = world
        .spawn((Window::default(), DPI::from_dpi(window_dpi, window_dpi)))
        .id();
    let (emo_world, atlas) = build_target_assets(native.0, native.1, 0x33);
    let mut presenter = EmoPresenter::new();
    presenter.attach_target(TargetId(0), window, emo_world, atlas, author_dpi);
    show_surface(&mut presenter, world, TargetId(0));
    (presenter, window)
}

// ── ログ捕捉（共有機構 `log-capture-kit` を統合テストからそのまま引く） ──
//
// 素朴な `tracing::subscriber::with_default` だけではログを非決定的に取りこぼす。callsite の
// 有効判定（interest）キャッシュはプロセス全体で 1 つで、捕捉窓を持たない別テストが先に踏むと
// `never` が焼き付くため。kit が probe の常駐・窓内での再計算・番兵イベントによる空振り検出で
// 塞ぐ（詳細は `log_capture_kit` の crate doc）。

// ── 共通補助 ─────────────────────────────────────────────────────────────────────────

/// テスト用 BalloonModel（幾何は既定: validrect 未指定＝画像全域・font 未指定＝既定）。
fn geo_model() -> BalloonModel {
    support::geometry_model(
        (Some(0), Some(0)),
        (None, None),
        (None, None, None, None),
        None,
        None,
    )
}

// ══ 2 target 結線シナリオで actor 別バルーンへ独立描画 ══

/// \0/\1 の 2 actor を sakura/kero 相当の 2 target へ振り分けて装着し、
/// (1) 実 sink→UI ドレイン→状態→フレーム提示の通し結線で両バルーンにインクが載る、
/// (2) 各 actor の供給面が対応 target のバルーン原寸（validrect 全域）に一致する、
/// (3) 両スロットに有効 brush が装着され GraphicsCommandList は不挿入（構造）、
/// (4) \0 への後続 cue が \1 の描画へ一切波及しない（独立性・バイト同一）——を檻化する。
#[test]
fn two_actors_are_routed_to_their_own_targets_and_draw_independently() {
    let mut world = make_world_with_gpu();
    let (presenter, window0, window1) = setup_two_targets(&mut world);

    // ── 公開経路（text_slot_view）で予約スロットへ到達する ──
    let view0 = presenter
        .text_slot_view(TargetId(0))
        .expect("表示確立後の text_slot_view(0) は Some");
    let view1 = presenter
        .text_slot_view(TargetId(1))
        .expect("表示確立後の text_slot_view(1) は Some");
    assert_ne!(
        view0.slot(),
        view1.slot(),
        "target ごとに独立の予約スロット"
    );
    assert_eq!(view0.window(), window0);
    assert_eq!(view1.window(), window1);
    assert_eq!(view0.surface_size(), (140, 80));
    assert_eq!(view1.surface_size(), (120, 60));

    // ── 結線（actor→target 対応は結線側所有・view→binding→routing 登録） ──
    let sakura = ActorKey::from("0");
    let kero = ActorKey::from("1");
    let model = geo_model();
    let runtime = Rc::new(RefCell::new(TextLayerRuntime::new(
        TextLayerConfig::default(),
    )));
    runtime
        .borrow_mut()
        .register_actor_view(sakura.clone(), &view0, &model);
    runtime
        .borrow_mut()
        .register_actor_view(kero.clone(), &view1, &model);

    // ── 通し結線: sink emit（\0/\1 交互）→ UI ドレイン → 状態機械 ──
    let (mut sink, _handle) = spawn_emo_text(Rc::clone(&runtime));
    sink.emit(cue("0", ms(0), CueCommand::Text("アヒルやアヒル".into())));
    sink.emit(cue("1", ms(0), CueCommand::Text("ふむ".into())));
    sink.close();
    pump_until_idle();

    // ── フレーム提示: 両 actor が各自の予約スロットへ装着され、独立に描画される ──
    {
        let mut rt = runtime.borrow_mut();
        present_at(&mut rt, &mut world, ms(1000)).expect("提示フレーム（全リビール済み時刻）");
        assert!(
            rt.is_attached(&sakura),
            "\\0 は target0 のスロットへ装着される"
        );
        assert!(
            rt.is_attached(&kero),
            "\\1 は target1 のスロットへ装着される"
        );
    }
    let rt = runtime.borrow();

    // 各供給面の readback 寸が対応 target のバルーン原寸（validrect 全域・k=1.0）と一致
    // ＝ actor→target の振り分けが原寸レベルで正しい。
    let bytes0 = read_back(&rt, &mut world, &sakura);
    let bytes1 = read_back(&rt, &mut world, &kero);
    assert_eq!(
        bytes0.len(),
        (140 * 80 * 4) as usize,
        "\\0 の供給面は target0 原寸"
    );
    assert_eq!(
        bytes1.len(),
        (120 * 60 * 4) as usize,
        "\\1 の供給面は target1 原寸"
    );
    let ink0 = opaque_count(&bytes0);
    let ink1 = opaque_count(&bytes1);
    assert!(ink0 > 0, "\\0 のテキストが対応バルーンへ描画される");
    assert!(ink1 > 0, "\\1 のテキストが対応バルーンへ描画される");

    // 装着の構造契約: 両スロットに有効 brush・GraphicsCommandList 不挿入。
    for (name, slot) in [("slot0", view0.slot()), ("slot1", view1.slot())] {
        let vg = world
            .get::<VisualGraphics>(slot)
            .unwrap_or_else(|| panic!("{name} に VisualGraphics（区画の描画面）が装着される"));
        assert!(vg.is_valid(), "{name} の brush は有効");
        assert!(
            world.get::<GraphicsCommandList>(slot).is_none(),
            "{name} に GraphicsCommandList は挿入しない（wintf 描画系と競合しない）"
        );
    }
    drop(rt);

    // ── 独立性: \0 への後続 cue は \1 の描画へ一切波及しない ──
    {
        let mut rt = runtime.borrow_mut();
        rt.apply_cue(&cue("0", ms(1000), CueCommand::Text("追記も出る".into())));
        present_at(&mut rt, &mut world, ms(2000)).expect("追記後フレーム");
    }
    let rt = runtime.borrow();
    let ink0_after = opaque_count(&read_back(&rt, &mut world, &sakura));
    assert!(
        ink0_after > ink0,
        "\\0 の追記でインクが増える: {ink0} -> {ink0_after}"
    );
    assert_eq!(
        read_back(&rt, &mut world, &kero),
        bytes1,
        "\\0 の更新は \\1 の供給面へ波及しない（バイト同一＝独立描画）"
    );
}

// ══ 単一 actor のみの場合も当該 actor の target へ正しく装着される ══

/// 2 target を結線した上で \0 だけが発話する場合、\0 は自分の target へ装着・描画され、
/// 発話しない \1 の target スロットは無改変（予約 seam のまま・供給面も生成されない）。
#[test]
fn single_actor_attaches_only_to_its_own_target() {
    let mut world = make_world_with_gpu();
    let (presenter, _window0, _window1) = setup_two_targets(&mut world);
    let view0 = presenter.text_slot_view(TargetId(0)).expect("view0");
    let view1 = presenter.text_slot_view(TargetId(1)).expect("view1");

    let sakura = ActorKey::from("0");
    let kero = ActorKey::from("1");
    let model = geo_model();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.register_actor_view(sakura.clone(), &view0, &model);
    rt.register_actor_view(kero.clone(), &view1, &model);

    rt.apply_cue(&cue("0", ms(0), CueCommand::Text("アヒル".into())));
    present_at(&mut rt, &mut world, ms(1000)).expect("単一 actor フレーム");

    assert!(
        rt.is_attached(&sakura),
        "発話した \\0 は当該 target へ装着される"
    );
    assert!(!rt.is_attached(&kero), "発話しない \\1 は装着されない");
    assert!(rt.surface(&kero).is_none(), "\\1 の供給面は生成されない");
    assert!(
        opaque_count(&read_back(&rt, &mut world, &sakura)) > 0,
        "\\0 のテキストが自分のバルーンへ描画される"
    );
    assert!(
        world
            .get::<VisualGraphics>(view0.slot())
            .is_some_and(|vg| vg.is_valid()),
        "\\0 のスロットには有効 brush が装着される"
    );
    assert!(
        world.get::<OwnSurface>(view0.slot()).is_some(),
        "\\0 のスロットは区画の描画面の持ち主になる"
    );
    assert!(
        world.get::<OwnSurface>(view1.slot()).is_none()
            && world.get::<Children>(view1.slot()).is_none(),
        "発話しない \\1 の target スロットは無改変（予約 seam のまま・描画面の持ち主にも送りの節の親にもならない）"
    );
}

// ══ 未登録 actor の独立性: 結線済み actor の描画を乱さず蓄積のみ ══

/// \0 のみ結線した状態で \1 も発話する場合、present_frame は Ok のまま
/// \0 は正常に描画され、\1 は蓄積のみ（無損失・装着なし）で乱さない。
#[test]
fn unregistered_actor_accumulates_without_disturbing_registered_actor() {
    let mut world = make_world_with_gpu();
    let (presenter, _window0, _window1) = setup_two_targets(&mut world);
    let view0 = presenter.text_slot_view(TargetId(0)).expect("view0");

    let sakura = ActorKey::from("0");
    let kero = ActorKey::from("1");
    let model = geo_model();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.register_actor_view(sakura.clone(), &view0, &model);

    rt.apply_cue(&cue("0", ms(0), CueCommand::Text("アヒル".into())));
    rt.apply_cue(&cue("1", ms(0), CueCommand::Text("未結線".into())));
    present_at(&mut rt, &mut world, ms(1000)).expect("未登録 actor 混在でも frame は Ok");

    assert!(rt.is_attached(&sakura), "結線済み \\0 は装着される");
    assert!(!rt.is_attached(&kero), "未結線 \\1 は装着されない");
    assert!(
        opaque_count(&read_back(&rt, &mut world, &sakura)) > 0,
        "\\0 の描画は未結線 actor の存在に乱されない"
    );
    let kero_state = rt
        .state()
        .actor_state(&kero)
        .expect("未結線 \\1 の状態は蓄積される（無損失）");
    assert_eq!(kero_state.items().len(), 3, "\\1 の cue は失われない");

    // 後追い結線（表示確立後の登録）→ 次フレームで再試行が装着する。
    let view1 = presenter.text_slot_view(TargetId(1)).expect("view1");
    rt.register_actor_view(kero.clone(), &view1, &model);
    present_at(&mut rt, &mut world, ms(2000)).expect("後追い結線フレーム");
    assert!(
        rt.is_attached(&kero),
        "後追い結線の次フレームで \\1 も装着される"
    );
    assert!(
        opaque_count(&read_back(&rt, &mut world, &kero)) > 0,
        "蓄積されていた \\1 のテキストが自分のバルーンへ描画される"
    );
}

// ══ `TextSlotBinding::from_view` は **物理寸**を読む（native ではない） ══

/// **production 契約の檻**（`from_view` が物理寸を読むことを確かめる正本）。
///
/// [`TextSlotBinding::from_view`] の入力 `TextSlotView` は emo-present の私有フィールド型で
/// 公開コンストラクタを持たず、唯一の構築点が `EmoPresenter::text_slot_view`（実 GPU 表示確立が
/// 前提）である。ゆえに `surface_size()`（native）を渡す旧実装へ戻す変異は in-crate のテストでは
/// 殺されない。本ケースは実 presenter から得た本物の view でその向きを固定する。
///
/// k=2（窓 DPI 192／author 96）にするのは、k=1 では `surface_size() == physical_size()` が
/// 恒等で正しい実装と旧実装を区別できず、檻が空虚になるため。
///
/// 檻の内容は 3 点:
/// 1. `binding.surface_size == view.physical_size()`（物理原寸を保持する）、
/// 2. `binding.image_size == view.surface_size()`（image px 原寸＝作者画像空間は **k 不変**）、
/// 3. 供給面の実寸が `ceil(validrect 寸 × k)`＝native の k 倍（可観測な帰結）。
///    旧実装では image 空間が 1/k へ縮み、供給面が k に依らずほぼ一定になる——「k を変えても
///    文字が拡大されない」静かな欠陥（実機走行で見つかった症状）そのもの。
#[test]
fn from_view_reads_physical_size_so_image_space_stays_k_invariant() {
    let mut world = make_world_with_gpu();
    let (presenter, _window) = setup_scaled_target(&mut world, 192);
    let view = presenter
        .text_slot_view(TargetId(0))
        .expect("表示確立後の text_slot_view は Some");

    // ── 前提の非空虚性: k=2 ゆえ native 原寸と物理寸が実際に食い違っている ──
    assert_eq!(view.scale(), 2.0, "前提: 窓 DPI 192 ／ author 96 で k=2");
    assert_eq!(view.surface_size(), SCALED_NATIVE, "前提: native 原寸");
    assert_eq!(view.physical_size(), (280, 160), "前提: 物理寸＝native×2");
    assert_ne!(
        view.surface_size(),
        view.physical_size(),
        "前提: k≠1 で 2 つの寸が数値的に弁別できる（k=1 では恒等＝檻が空虚）"
    );

    // ── 檻 (1)(2): from_view が読むのは physical_size()——surface_size() ではない ──
    let binding = TextSlotBinding::from_view(&view);
    assert_eq!(
        binding.surface_size,
        view.physical_size(),
        "TextSlotBinding::new の第 4 引数は**物理原寸**（native を渡す旧実装へ戻していないか）"
    );
    assert_eq!(
        binding.image_size,
        view.surface_size(),
        "image px 原寸は view の native をそのまま透過する（作者画像空間＝k 不変）"
    );

    // ── 檻 (3): 供給面の実寸が k 倍で伸びる（可観測な帰結） ──
    let model = geo_model();
    let sakura = ActorKey::from("0");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.register_actor_view(sakura.clone(), &view, &model);
    rt.apply_cue(&cue("0", ms(0), CueCommand::Text("アヒル".into())));
    present_at(&mut rt, &mut world, ms(1000)).expect("k=2 の初回提示（装着）");
    assert_eq!(
        rt.surface(&sakura).expect("装着済み供給面").size(),
        (280, 160),
        "供給面は ceil(validrect 寸 × k)＝native の k 倍（旧実装では k に依らず native 相当へ潰れる）"
    );
    assert!(
        opaque_count(&read_back(&rt, &mut world, &sakura)) > 0,
        "k=2 の供給面へ実際に文字が描かれる（寸だけ合って空表示、を排除）"
    );
}

/// **k<1 の 1px 往復欠陥の回帰檻**（実 presenter 経路）。
///
/// 旧実装は image px 原寸を `round(physical_size / k)` と逆写像で復元していた。k<1 の順写像は
/// 縮小写像で単射でなく（[`SUB_UNITY_NATIVE`] の doc 参照）、潰れた情報は割り算で戻せないため、
/// どちらか一方の原寸で必ず 1px 間違える。
///
/// 作者 DPI 120／窓 DPI 96（k=4/5）で native [`SUB_UNITY_NATIVE`]=(142,77) を通し、
/// `binding.image_size` が (142,77) のままであることを固定する。逆写像を復活させると (143,78)
/// になり落ちる。
///
/// k>1 の兄弟檻 `from_view_reads_physical_size_so_image_space_stays_k_invariant` では足りない。
/// k≥1 は逆写像でも厳密に復元するので丸めの破れが起きない。k<1 は実機サインオフ
/// （125%/200%＝k>1）も通らず、休眠していたのは同梱 emo2 fixture が DPI を宣言しない（＝96）
/// データ上の偶然にすぎなかった。
///
/// `parse_author_dpi` は宣言値を素通しするので、`dpi,120` を宣言したゴーストを 100% 表示の
/// モニタに出せば k=4/5 は本番でも到達する。
#[test]
fn from_view_keeps_image_size_exact_at_sub_unity_scale() {
    let mut world = make_world_with_gpu();
    // 作者 120 / 窓 96 → k = 96/120 = 4/5。
    let (presenter, _window) = setup_target_with_dpis(&mut world, 96, 120, SUB_UNITY_NATIVE);
    let view = presenter
        .text_slot_view(TargetId(0))
        .expect("表示確立後の text_slot_view は Some");

    // ── 前提の非空虚性: k<1 が実際に成立し、2 つの寸が食い違っている ──
    assert_eq!(view.scale(), 0.8, "前提: 窓 96 ／ author 120 で k=4/5");
    assert_eq!(view.surface_size(), SUB_UNITY_NATIVE, "前提: native 原寸");
    assert_eq!(
        view.physical_size(),
        (114, 62),
        "前提: 物理寸＝scale_len(native, 4/5)＝round(113.6)/round(61.6)"
    );
    assert_ne!(
        view.surface_size(),
        view.physical_size(),
        "前提: k≠1 で 2 つの寸が数値的に弁別できる"
    );

    // ── 檻: image px 原寸は native そのもの（逆写像なら (142, 77) へ 1px 失う） ──
    let binding = TextSlotBinding::from_view(&view);
    assert_eq!(
        binding.image_size, SUB_UNITY_NATIVE,
        "k<1 でも image px 原寸は native と厳密一致（round(physical/k) 復活なら (143, 78)）"
    );
    assert_eq!(
        binding.surface_size,
        view.physical_size(),
        "物理原寸は view の physical_size をそのまま保持"
    );
}

// ══ k 再追従の**ログ観測契約**（実機サインオフの判定源） ══

/// 再追従が決定論的に**ログで観測できる**ことを固定する。
///
/// 実機サインオフは、これらのフィールドを grep して判定する:
/// - 再追従 `info!`: `actor` ／ `k_old` ／ `k_new`（k の遷移そのもの）、
/// - 2 回目の装着 `info!`: `physical_size`（新 k の供給面寸）。
///
/// **判定は絶対値でなく比で行う**——ここでも `physical_size` の比が
/// `k_new / k_old` に一致することまで固定する。フィールド名の改名・ログ削除は実機サインオフの判定基準を
/// 静かに壊すため、名前と値の双方を実行テストで固定する（`expect_field` は欠落で panic する）。
///
/// 併せて「装着 `info!` は `ActorRender` 不在時のみ」（`register_actor_binding` の doc の契約）も
/// 実測する: 同一 actor で装着ログが**2 回**出るのは、間に再追従による破棄が挟まったときだけ。
#[test]
fn scale_refresh_logs_k_transition_and_reattach_physical_size() {
    let mut world = make_world_with_gpu();
    // k=1.0 から始めて 2.0 へ跳ばす（実機の 100%→200% モニタ跨ぎに相当）。
    let (mut presenter, window) = setup_scaled_target(&mut world, 96);
    let view = presenter.text_slot_view(TargetId(0)).expect("view（k=1）");
    assert_eq!(view.scale(), 1.0, "前提: 窓 DPI 96 ／ author 96 で k=1");

    let model = geo_model();
    let sakura = ActorKey::from("0");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.register_actor_view(sakura.clone(), &view, &model);
    rt.apply_cue(&cue("0", ms(0), CueCommand::Text("アヒル".into())));

    // ── 1 回目の装着ログ: physical_size は k=1 の native 寸 ──
    let attach_msg = "テキスト供給面を予約スロットへ装着した";
    let (_, attach_events) =
        capture(|| present_at(&mut rt, &mut world, ms(1000)).expect("初回提示（装着）"));
    let first_attach = expect_one(&attach_events, attach_msg);
    assert_eq!(
        first_attach.level,
        tracing::Level::INFO,
        "装着は info!（既定 RUST_LOG=info で実機ログに残る水準・log-first）"
    );
    assert_eq!(
        first_attach.expect_field("physical_size"),
        "(140, 80)",
        "k=1 の供給面寸（実機サインオフの比較基準）"
    );

    // ── 窓 DPI を 192 へ（実機のモニタ跨ぎ相当）→ presenter の適用 k が 2.0 へ跳ぶ ──
    world.entity_mut(window).insert(DPI::from_dpi(192, 192));
    presenter
        .refresh_scale(&mut world, TargetId(0))
        .expect("可視 target の k 変化は新物理寸を報告する");
    let view2 = presenter.text_slot_view(TargetId(0)).expect("view（k=2）");
    assert_eq!(view2.scale(), 2.0, "前提: 再表示で適用 k が 2.0 へ跳ぶ");

    // ── 再追従ログ: actor ／ k_old ／ k_new ──
    let (refreshed, refresh_events) = capture(|| rt.refresh_actor_scale(&sakura, &view2, &model));
    assert!(refreshed, "k 変化の再追従は true");
    let refresh_log = expect_one(&refresh_events, "文字層の再追従");
    assert_eq!(
        refresh_log.level,
        tracing::Level::INFO,
        "再追従は info!（実機 grep の水準・`areka-P0-emo-dpi-scaling` R8.7）"
    );
    assert_eq!(refresh_log.expect_field("actor"), "0", "actor フィールド");
    assert_eq!(
        refresh_log.expect_field("k_old").parse::<f64>().ok(),
        Some(1.0),
        "k_old フィールド（旧 k）"
    );
    assert_eq!(
        refresh_log.expect_field("k_new").parse::<f64>().ok(),
        Some(2.0),
        "k_new フィールド（新 k）"
    );

    // ── 2 回目の装着ログ: physical_size が新 k 寸（比 = k_new / k_old = 2.0） ──
    let (_, reattach_events) =
        capture(|| present_at(&mut rt, &mut world, ms(1000)).expect("再追従後の提示"));
    let second_attach = expect_one(&reattach_events, attach_msg);
    assert_eq!(
        second_attach.expect_field("physical_size"),
        "(280, 160)",
        "再装着の供給面寸は新 k 寸——140×80 に対し比 2.0（絶対値でなくこの比で判定する）"
    );

    // ── 装着 info! は「ActorRender 不在時のみ」——判定キー全同値の走査では 3 回目が出ない ──
    assert!(
        !rt.refresh_actor_scale(&sakura, &view2, &model),
        "k・面実寸・文字描画領域が全同値の再追従は no-op（churn ガード・`areka-P0-kero-balloon` R4.5／`areka-P0-emo-dpi-scaling` R8.5）"
    );
    let (_, idle_events) =
        capture(|| present_at(&mut rt, &mut world, ms(1000)).expect("同値 k 後の提示"));
    assert!(
        !idle_events.iter().any(|e| e.message().contains(attach_msg)),
        "破棄が挟まらないフレームでは装着 info! は出ない（毎フレーム再生成の禁止）: {idle_events:?}"
    );
}

// ══ 明示的な非表示指令は区画の部分木ごと隠し、再表示で戻る ══

/// 装着済みの区画（文字を描いた状態）の中心の点（窓クライアント座標＝物理 px）。
fn region_center(world: &World, slot: Entity) -> PointF {
    let bounds = world
        .get::<GlobalArrangement>(slot)
        .expect("配置の伝播を回した後は差し込み口に GlobalArrangement がある")
        .bounds;
    PointF::new(
        (bounds.left + bounds.right) / 2.0,
        (bounds.top + bounds.bottom) / 2.0,
    )
}

/// 文字を描いて装着した区画に対し、明示的な非表示指令は差し込み口を不可視・当たり判定停止にし
/// （部分木ごと隠れて当たらない）、描いた内容も装着も壊さない。再表示で元どおり見えて当たる。
///
/// 非表示の直前に「見えていて当たる」ことを実の値で先に主張する。事後状態だけでは、元から
/// 隠れていた区画でも同じになり、非表示が効いた証拠にならないため。
#[test]
fn explicit_hide_covers_an_attached_text_region_and_show_restores_it() {
    let mut world = make_world_with_gpu();
    let (mut presenter, window) = setup_target_with_dpis(&mut world, 96, 96, SCALED_NATIVE);
    let target = TargetId(0);
    let slot = presenter.text_slot_view(target).expect("view").slot();

    let model = geo_model();
    let sakura = ActorKey::from("0");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.register_actor_view(
        sakura.clone(),
        &presenter.text_slot_view(target).unwrap(),
        &model,
    );
    rt.apply_cue(&cue("0", ms(0), CueCommand::Text("アヒル".into())));
    present_at(&mut rt, &mut world, ms(1000)).expect("装着フレーム");
    let drawn = read_back(&rt, &mut world, &sakura);
    assert!(opaque_count(&drawn) > 0, "前提: 区画に文字が描かれている");
    assert!(
        world.get::<OwnSurface>(slot).is_some() && world.get::<Children>(slot).is_some(),
        "前提: 差し込み口が区画の持ち主として装着されている"
    );

    let point = region_center(&world, slot);
    let slot_state = |world: &World| {
        (
            world.get::<Visual>(slot).expect("Visual").is_visible,
            world
                .get::<HitTest>(slot)
                .expect("HitTest（明示付与が契約）")
                .mode,
        )
    };
    assert_eq!(
        slot_state(&world),
        (true, HitTestMode::Bounds),
        "前提: 非表示の直前は見えていて当たる"
    );
    assert!(
        hit_test_entity(&world, slot, point),
        "前提: 区画の中心に当たる"
    );
    assert!(
        hit_test(&world, window, point).is_some(),
        "前提: 窓の当たり判定が区画の中心で何かに当たる"
    );

    presenter.apply(
        &mut world,
        PresentCommand::Hide {
            target,
            reply: None,
        },
    );
    render_frame(&mut world);

    assert_eq!(
        slot_state(&world),
        (false, HitTestMode::None),
        "非表示指令で区画の持ち主が不可視かつ当たり判定停止になる（部分木ごと隠れる）"
    );
    assert!(
        !hit_test_entity(&world, slot, point),
        "隠れた区画に当たらない"
    );
    assert!(
        hit_test(&world, window, point).is_none(),
        "窓の下のどの節にも当たらない（文字だけ残って当たることがない）"
    );
    assert!(
        world.get::<OwnSurface>(slot).is_some() && world.get::<Children>(slot).is_some(),
        "非表示は区画の装着を壊さない"
    );

    show_surface(&mut presenter, &mut world, target);
    render_frame(&mut world);
    assert_eq!(
        slot_state(&world),
        (true, HitTestMode::Bounds),
        "再表示で見えて当たる状態へ戻る"
    );
    assert!(hit_test_entity(&world, slot, point), "再表示で区画に当たる");
    assert_eq!(
        read_back(&rt, &mut world, &sakura),
        drawn,
        "非表示を挟んでも描いた内容は変わらない（再描画を要さない）"
    );
}
