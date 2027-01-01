// バルーン背景色の受け口（[`TextLayerRuntime::set_balloon_background`]／
// `background_of`）と、装着の 1 点（[`TextLayerRuntime::register_actor`]）で 2 層を
// 純粋状態へ差し込む配線。
//
// 固定するのは判断分岐だけ——「背景を受け取っているか」「装着で 2 層が届くか」
// 「再追従が同じ背景で作り直しを起こさないか」。`register_actor_binding`／
// `refresh_actor_binding` は純粋な導出と HashMap 更新のみなので COM は要らない。
// 最後の 1 本（描き手の組み立ての失敗）だけは実 GPU（`com_world`）を使う。

use areka_parsers::balloon::{
    BalloonAnchor, BalloonCursor, BalloonModel, CursorColor, Font, FontColor, Origin, ValidRect,
};
use bevy_ecs::prelude::World;
use dola::cue::ActorKey;
use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;
use wintf::ecs::color::ComposeMode;

use super::test_support::{
    MARKER_FALLBACK_MESSAGE, balloon_model_of, capture_checked, spawn_reserved_slot,
};
use super::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding};
use crate::choice::{REASON_UNKNOWN_DEFINED_METHOD, REASON_UNKNOWN_DEFINED_SHAPE};
use crate::color::{REASON_METHOD_NEEDS_BACKGROUND, mix_disabled};
use crate::draw::DEFAULT_BALLOON_BACKGROUND;
use crate::look::LookLayers;
use crate::place::PlaceKey;
use crate::state::TextLayerConfig;

/// 代表 native 原寸（`actor_scale_refresh_tests` と同値）。
const NATIVE: (u32, u32) = (400, 224);

/// 既定の 2 層と**必ず異なる**バルーン定義（名前・大きさ・文字色をすべて既定から外す）。
/// これで「装着で 2 層が届く」の述語が恒真にならない——届かなければ状態は
/// [`LookLayers::default`] のまま残り、比較が赤になる。
fn styled_model() -> BalloonModel {
    balloon_model_of(
        Origin::new(Some(0), Some(0)),
        ValidRect::new(None, None, None, None),
        Font::new(
            Some("Meiryo".to_string()),
            Some(20),
            FontColor::new(Some(200), Some(10), Some(20)),
        ),
        None,
        None,
    )
}

/// 背景色として使う非白の代表値（白との違いが混色の各成分に出る値）。
const TINTED: (u8, u8, u8) = (40, 60, 200);

fn binding(world: &mut World) -> (TextSlotBinding, ActorKey) {
    let (window, slot) = spawn_reserved_slot(world);
    (
        TextSlotBinding::new(slot, window, 1.25, (500, 280), NATIVE),
        ActorKey::from("0"),
    )
}

/// 装着（`register_actor`）の 1 点で解決済みの 2 層が純粋状態へ届く。
///
/// 較正: 「装着で 2 層を差し込まない」誤りを再現すると、状態は `LookLayers::default()`
/// のまま残り本述語が赤になる（`styled_model` が既定と全項目で違うため）。
#[test]
fn attaching_an_actor_delivers_both_look_layers_to_the_pure_state() {
    let mut world = World::new();
    let (bind, actor) = binding(&mut world);
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());

    rt.register_actor_binding(actor.clone(), bind, &styled_model());

    let resolved = &rt.layout_input[&PlaceKey::balloon(&actor)];
    let delivered = rt
        .state()
        .actor_state(&actor)
        .expect("装着でスコープが生まれる")
        .look_layers();
    assert_eq!(
        delivered, &resolved.font.looks,
        "装着で解決済みの 2 層がそのまま純粋状態へ届く（要件 3.1）"
    );
    assert_ne!(
        delivered,
        &LookLayers::default(),
        "バルーン定義の値が効いている（既定のままなら差し込みが起きていない）"
    );
}

/// 背景の受け口が未設定なら白（[`DEFAULT_BALLOON_BACKGROUND`]）。
#[test]
fn balloon_background_is_white_until_it_is_set() {
    let mut world = World::new();
    let (bind, actor) = binding(&mut world);
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    assert_eq!(
        rt.background_of(&actor),
        DEFAULT_BALLOON_BACKGROUND,
        "未設定の背景は白"
    );

    rt.register_actor_binding(actor.clone(), bind, &styled_model());

    let text = rt.layout_input[&PlaceKey::balloon(&actor)].font.color;
    assert_eq!(
        rt.state()
            .actor_state(&actor)
            .unwrap()
            .look_layers()
            .disable
            .color,
        mix_disabled(text, DEFAULT_BALLOON_BACKGROUND),
        "背景未設定のときの無効表示の色は白との混色"
    );
}

/// 背景を設定してから装着すると、無効表示の色がその背景との混色になる。
///
/// 較正: 「背景を受け取らず常に白として 2 層を組む」誤りを再現すると、
/// 白との混色と一致してしまい `assert_ne!` の側が赤になる。
#[test]
fn the_disabled_look_mixes_with_the_configured_background() {
    let mut world = World::new();
    let (bind, actor) = binding(&mut world);
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());

    rt.set_balloon_background(actor.clone(), TINTED);
    rt.register_actor_binding(actor.clone(), bind, &styled_model());

    let text = rt.layout_input[&PlaceKey::balloon(&actor)].font.color;
    let disable = rt
        .state()
        .actor_state(&actor)
        .unwrap()
        .look_layers()
        .disable
        .color;
    assert_eq!(
        disable,
        mix_disabled(text, TINTED),
        "無効表示の色は設定した背景との混色（要件 4.6）"
    );
    assert_ne!(
        disable,
        mix_disabled(text, DEFAULT_BALLOON_BACKGROUND),
        "白との混色とは違う——背景が実際に導出へ入っている"
    );
}

/// 装着と再追従が**同じ導出**を通る——同じ背景での再追従は churn ガードに掛かり、
/// 作り直しの実回数が 0 になる。
///
/// 較正: 「再追従で同じ背景でも作り直す」誤り（＝再追従だけが白で解き直す／装着だけが
/// 背景付きで解く）を再現すると作り直し回数が **1** になる（1 度目の再追従が白の値を
/// `layout_input` へ書き込むので 2 度目以降は一致する）。それでも本番では装着直後の 1 フレームで
/// 供給面を捨てて全再描画する退行なので、赤にする価値がある。
/// 数えているのは **`refresh_actor_binding` が再構築を行った実回数**。
#[test]
fn refreshing_with_the_same_background_rebuilds_zero_times() {
    let mut world = World::new();
    let (bind, actor) = binding(&mut world);
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.set_balloon_background(actor.clone(), TINTED);
    rt.register_actor_binding(actor.clone(), bind, &styled_model());

    let rebuilds = (0..3)
        .filter(|_| rt.refresh_actor_binding(&actor, bind, &styled_model()))
        .count();

    assert_eq!(
        rebuilds, 0,
        "同じ背景・同じ binding の再追従は 1 度も作り直さない（装着と同じ導出）"
    );
}

/// 背景が変われば再追従は作り直す（上のテストが「常に false」で恒真になっていない
/// ことの対照——判定キーに背景由来の値が実際に載っている）。
#[test]
fn refreshing_after_the_background_changed_rebuilds_once() {
    let mut world = World::new();
    let (bind, actor) = binding(&mut world);
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.register_actor_binding(actor.clone(), bind, &styled_model());

    rt.set_balloon_background(actor.clone(), TINTED);
    let rebuilds = (0..3)
        .filter(|_| rt.refresh_actor_binding(&actor, bind, &styled_model()))
        .count();

    assert_eq!(
        rebuilds, 1,
        "背景の変化は 1 度だけ作り直しを起こし、以降は再び静穏になる"
    );
    assert_eq!(
        rt.state()
            .actor_state(&actor)
            .unwrap()
            .look_layers()
            .disable
            .color,
        mix_disabled(
            rt.layout_input[&PlaceKey::balloon(&actor)].font.color,
            TINTED
        ),
        "作り直しの後も 2 層は新しい背景で組まれている"
    );
}

/// 背景の受け口は actor ごとに独立する（本体側の背景が相方側に効かない）。
#[test]
fn the_background_slot_is_per_actor() {
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.set_balloon_background(ActorKey::from("0"), TINTED);

    assert_eq!(rt.background_of(&ActorKey::from("0")), TINTED);
    assert_eq!(
        rt.background_of(&ActorKey::from("1")),
        DEFAULT_BALLOON_BACKGROUND,
        "相方側は未設定のまま白"
    );
}

/// `ResolvedBalloonText::resolve` は背景 白の
/// [`ResolvedBalloonText::resolve_with_background`] と同じ。
#[test]
fn resolve_is_resolve_with_a_white_background() {
    let model = styled_model();
    assert_eq!(
        ResolvedBalloonText::resolve(&model, NATIVE),
        ResolvedBalloonText::resolve_with_background(&model, NATIVE, DEFAULT_BALLOON_BACKGROUND),
        "背景を知らない呼び手は白で解決する"
    );
}

// ══ 印の定義の警告は置き場ごとに値が決まったときだけ ══

/// 選択中と非選択中の `cursor.style` と `cursor.blendmethod` を書いたバルーン
/// （色は在る＝未指定バルーンでない）。
fn cursor_model(style: &str, notselect_style: &str, blendmethod: &str) -> BalloonModel {
    let color = CursorColor::new(Some(105), Some(25), Some(25));
    let cursor = |style: &str, blendmethod: Option<&str>| {
        BalloonCursor::new(
            Some(style.to_string()),
            color,
            color,
            color,
            blendmethod.map(str::to_string),
        )
    };
    styled_model()
        .with_cursor(cursor(style, Some(blendmethod)))
        .with_cursor_notselect(cursor(notselect_style, None))
}

/// 警告の (key, value, reason)。`balloon` の欄は装着前に入れた名前。
fn fallbacks(events: &[CapturedEvent]) -> Vec<(&str, &str, &str)> {
    events
        .iter()
        .filter(|e| e.level == Level::WARN && e.message() == MARKER_FALLBACK_MESSAGE)
        .map(|e| {
            assert_eq!(e.field_str("balloon"), Some("飾りの検体"));
            let field = |name| e.field_str(name).expect("欄が在る");
            (field("key"), field("value"), field("reason"))
        })
        .collect()
}

/// 知らない形状（選択中と非選択中）と縮退する描画方法は、装着で 1 件ずつ。値の同じ再追従と
/// 拡大率の変わる再追従（作り直し）では 0 件。値の替わった項目だけがもう 1 件出る。
///
/// 較正: 前の値を直の登録口の後に読む誤りを再現すると、拡大率の変わる再追従で出直して赤になる。
#[test]
fn marker_fallback_warns_once_per_place_when_the_value_is_decided() {
    let mut world = World::new();
    let (bind, actor) = binding(&mut world);
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.set_balloon_label(&actor, "飾りの検体".to_string());
    let model = cursor_model("squre", "Sqare", "MergePenNot");

    let ((), attached) = capture(|| rt.register_actor_binding(actor.clone(), bind, &model));
    assert_eq!(
        fallbacks(&attached),
        [
            ("cursor.style", "squre", REASON_UNKNOWN_DEFINED_SHAPE),
            (
                "cursor.notselect.style",
                "Sqare",
                REASON_UNKNOWN_DEFINED_SHAPE
            ),
            (
                "cursor.blendmethod",
                "MergePenNot",
                REASON_METHOD_NEEDS_BACKGROUND
            ),
        ]
    );

    let (answers, same) = capture_checked(|| {
        (0..3)
            .map(|_| rt.refresh_actor_binding(&actor, bind, &model))
            .collect::<Vec<_>>()
    });
    assert_eq!(answers, vec![false; 3]);
    assert_eq!(fallbacks(&same), [], "値の同じ再追従 3 回で 0 件");

    let (window, slot) = (bind.window, bind.slot);
    let scaled = TextSlotBinding::new(slot, window, 1.5, (600, 336), NATIVE);
    let (answer, rescaled) = capture_checked(|| rt.refresh_actor_binding(&actor, scaled, &model));
    assert!(answer, "拡大率の変わる再追従は作り直す");
    assert_eq!(fallbacks(&rescaled), [], "値は同じなので 0 件");

    let xor = cursor_model("squre", "Sqare", "xor");
    let (_, changed) = capture(|| rt.refresh_actor_binding(&actor, scaled, &xor));
    assert_eq!(
        fallbacks(&changed),
        [("cursor.blendmethod", "xor", REASON_UNKNOWN_DEFINED_METHOD)],
        "替わった項目だけ 1 件"
    );

    let same_as_notselect = cursor_model("Sqare", "Sqare", "xor");
    let (_, changed) = capture(|| rt.refresh_actor_binding(&actor, scaled, &same_as_notselect));
    assert_eq!(
        fallbacks(&changed),
        [("cursor.style", "Sqare", REASON_UNKNOWN_DEFINED_SHAPE)],
        "別のキーに在る値と同じでも 1 件"
    );
}

/// 下線の形と、そのとおりに描ける描画方法（大小無視）は 0 件。
#[test]
fn drawable_cursor_values_warn_nothing() {
    let mut world = World::new();
    let (bind, actor) = binding(&mut world);
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let model = cursor_model("Square+Underline", "underline", "NOTCOPYPEN");

    let ((), attached) = capture(|| rt.register_actor_binding(actor.clone(), bind, &model));
    assert_eq!(
        attached
            .iter()
            .filter(|e| e.message() == MARKER_FALLBACK_MESSAGE)
            .count(),
        0
    );
}

/// アンカーの 3 状態の形状と、1 つの描画方法を書いたバルーン。
fn anchor_model(styles: [&str; 3], blendmethod: &str) -> BalloonModel {
    let color = CursorColor::new(None, None, None);
    let marker = |style: &str, blendmethod: Option<&str>| {
        BalloonCursor::new(
            Some(style.to_string()),
            color,
            color,
            color,
            blendmethod.map(str::to_string),
        )
    };
    styled_model().with_anchor(BalloonAnchor {
        selected: marker(styles[0], Some(blendmethod)),
        not_selected: marker(styles[1], None),
        visited: marker(styles[2], None),
    })
}

/// アンカーの知らない形状と描けない描画方法も、装着で 1 件ずつ・値の同じ解き直しで 0 件。
#[test]
fn anchor_fallback_warns_once_per_place_when_the_value_is_decided() {
    let mut world = World::new();
    let (bind, actor) = binding(&mut world);
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.set_balloon_label(&actor, "飾りの検体".to_string());
    let model = anchor_model(["squre", "Sqare", "squar"], "MergePenNot");

    let ((), attached) = capture(|| rt.register_actor_binding(actor.clone(), bind, &model));
    let shape = REASON_UNKNOWN_DEFINED_SHAPE;
    assert_eq!(
        fallbacks(&attached),
        [
            ("anchor.style", "squre", shape),
            ("anchor.notselect.style", "Sqare", shape),
            ("anchor.visited.style", "squar", shape),
            (
                "anchor.blendmethod",
                "MergePenNot",
                REASON_METHOD_NEEDS_BACKGROUND
            ),
        ]
    );

    let (window, slot) = (bind.window, bind.slot);
    let scaled = TextSlotBinding::new(slot, window, 1.5, (600, 336), NATIVE);
    let (_, again) = capture(|| rt.refresh_actor_binding(&actor, scaled, &model));
    assert_eq!(fallbacks(&again), [], "値は同じなので 0 件");

    let valid = anchor_model(["Square+Underline", "underline", "NONE"], "NOTCOPYPEN");
    let (_, drawable) = capture(|| rt.refresh_actor_binding(&actor, scaled, &valid));
    assert_eq!(fallbacks(&drawable), [], "描ける値は 0 件");
}

/// 描き手の組み立てが失敗すれば、面を付ける閉包は呼ばれず、窓の子の entity は増えない
/// （面を付けるのは書体・計測器・描き手が全部通った後）。組み立ては無効にした `GraphicsCore` で
/// 落とし、閉包は本物の窓の子の面を付ける——先に呼べば子が 1 つ増えて赤になる。
#[test]
fn failing_build_never_attaches_and_leaves_no_window_child() {
    use super::decoration::build_actor_render;
    use super::test_support::{com_world, geo_model, window_children};
    use crate::surface::TextSurface;
    use crate::viewbox_draw::LayerPictures;
    use wintf::ecs::GraphicsCore;

    let (mut world, window, _slot) = com_world();
    let mut dead = GraphicsCore::new().expect("GraphicsCore::new 失敗");
    dead.invalidate();
    let before = window_children(&world, window);
    let resolved = ResolvedBalloonText::resolve(&geo_model(), NATIVE);
    let mut called = false;

    let result = build_actor_render(
        &dead,
        || {
            called = true;
            TextSurface::attach_window_child(
                &mut world,
                window,
                ComposeMode::U8,
                "box",
                0,
                &crate::actor::TextArea::flat((4, 4), (0.0, 0.0)),
            )
        },
        &resolved.font,
        resolved.mode,
        &TextLayerConfig::default(),
        std::rc::Rc::new(crate::draw::ProbeCache::new()),
        std::rc::Rc::new(LayerPictures::new(&Default::default())),
        &ActorKey::from("sakura"),
    );

    assert!(result.is_err(), "無効な装置では組み立てが失敗する");
    assert_eq!(
        window_children(&world, window),
        before,
        "窓の子の entity を残さない"
    );
    assert!(!called, "組み立てが失敗したら面を付ける閉包を呼ばない");
}
