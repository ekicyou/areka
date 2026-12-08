use dola::time::testing::at_ms;
use dola::time::testing::ms;
use std::cell::RefCell;
use std::rc::Rc;

use areka_parsers::balloon::{Font, FontColor, Origin, ValidRect};
use areka_sakura::contract::{ActorKey, CueCommand, CueSink, TimePoint};
use bevy_ecs::prelude::World;
use wintf::ecs::{GraphicsCommandList, OwnSurface};

use super::test_support::{
    balloon_model_of, capture_alive, com_world, cue, geo_model, level_count, opaque_count,
    pump_until_idle, read_back, spawn_reserved_slot,
};
use super::{
    ResolvedBalloonText, TextLayerRuntime, TextSlotBinding, present_frame, spawn_emo_text,
};
use crate::state::TextLayerConfig;
use crate::wrap::WrapMode;

// ── ログ捕捉（窓と対照の記録は `test_support` の `capture_alive` を使う） ──

/// クロージャを共有のログ捕捉窓の中で実行し、（結果, WARN 件数, ERROR 件数）を返す。
///
/// 窓が生きていることは [`capture_alive`] の対照の `error!` で確かめ、返す ERROR 件数からは除く
/// （「error 0 件」の主張が捕捉窓の死で恒真になるのを防ぐ）。
fn with_log_cage<T>(f: impl FnOnce() -> T) -> (T, usize, usize) {
    let (out, events) = capture_alive(f);
    (
        out,
        level_count(&events, tracing::Level::WARN),
        level_count(&events, tracing::Level::ERROR) - 1,
    )
}

// ══ 実 pump 3 経路（観測可能な完了状態の前半） ══

/// ケース1: 終了指示（`close`）——実 pump 上で cue が UI ドレイン経由で状態機械へ
/// 適用され、Close 受領で drain が error ログなしにクリーン終了する。
/// drain 終了は「handler クロージャ（runtime の Rc clone を捕捉）の drop」を
/// `Rc::strong_count` で決定論観測する。
#[test]
fn close_terminates_drain_cleanly_after_applying_cues_on_real_pump() {
    let ((), _warns, errors) = with_log_cage(|| {
        let runtime = Rc::new(RefCell::new(TextLayerRuntime::new(
            TextLayerConfig::default(),
        )));
        let (mut sink, _handle) = spawn_emo_text(Rc::clone(&runtime));
        assert_eq!(
            Rc::strong_count(&runtime),
            2,
            "drain handler が runtime を保持する"
        );

        sink.emit(cue("0", ms(0), CueCommand::Text("アヒル".into())));
        sink.emit(cue("0", ms(200), CueCommand::NewLine { ratio: 1.0 }));
        sink.close();

        pump_until_idle();
        runtime.borrow_mut().advance(TimePoint::MAX);

        {
            let rt = runtime.borrow();
            let actor = ActorKey::from("0");
            let state = rt
                .state()
                .actor_state(&actor)
                .expect("actor state が生成される");
            assert_eq!(
                state.items().len(),
                4,
                "グリフ 3＋改行マーカー 1 が追記される"
            );
            // 注入時刻でのリビール進行（reveal interval=50 ms 〔duration 由来〕・丸め安全マージン付き時刻）。
            assert_eq!(rt.state().visible_glyphs(&actor, at_ms(0)), 1);
            assert_eq!(rt.state().visible_glyphs(&actor, at_ms(60)), 2);
            assert_eq!(rt.state().visible_glyphs(&actor, at_ms(110)), 3);
        }

        // 送信元（sink）は生存したまま＝終了は Close（Ok(Break)）経路のみでありうる。
        assert_eq!(
            Rc::strong_count(&runtime),
            1,
            "Close 受領で drain future が drop されクリーン終了する"
        );
        drop(sink);
    });
    assert_eq!(
        errors, 0,
        "終了指示によるクリーン終了は error ログを伴わない"
    );
}

/// ケース2: 全送信元切断（全 `EmoTextSink` clone drop）——queue 済み cue を適用し切った
/// 上で error ログなしにクリーン終了する。
#[test]
fn dropping_all_sinks_terminates_drain_cleanly_after_applying_queued_cues() {
    let ((), _warns, errors) = with_log_cage(|| {
        let runtime = Rc::new(RefCell::new(TextLayerRuntime::new(
            TextLayerConfig::default(),
        )));
        let (mut sink, _handle) = spawn_emo_text(Rc::clone(&runtime));
        let sink2 = sink.clone();

        sink.emit(cue("1", ms(0), CueCommand::Text("残置".into())));
        drop(sink);
        drop(sink2);

        pump_until_idle();
        runtime.borrow_mut().advance(TimePoint::MAX);

        let rt = runtime.borrow();
        let actor = ActorKey::from("1");
        let state = rt
            .state()
            .actor_state(&actor)
            .expect("切断前に queue 済みの cue は届く");
        assert_eq!(
            state.items().len(),
            2,
            "切断前の cue は破棄されず適用される"
        );
        drop(rt);

        assert_eq!(
            Rc::strong_count(&runtime),
            1,
            "全送信元切断で drain future が drop されクリーン終了する"
        );
    });
    assert_eq!(
        errors, 0,
        "全送信元切断によるクリーン終了は error ログを伴わない"
    );
}

/// ケース3: 個別失敗継続——runtime が借用中（UI スレッド上の別処理が保持）で cue 適用に
/// 失敗しても panic せず error 1 件で drain は継続し、借用解放後の後続 cue は
/// 適用され、Close でクリーン終了する。
#[test]
fn cue_failure_is_logged_and_drain_continues_processing_subsequent_cues() {
    let runtime = Rc::new(RefCell::new(TextLayerRuntime::new(
        TextLayerConfig::default(),
    )));
    let (mut sink, _handle) = spawn_emo_text(Rc::clone(&runtime));

    // 借用を保持したまま pump——drain handler は try_borrow_mut に失敗し Err（基盤が
    // error!＋継続）。当該 cue は失われるが drain は死なない。
    let ((), _warns, errors) = with_log_cage(|| {
        let guard = runtime.borrow_mut();
        sink.emit(cue("0", ms(0), CueCommand::Text("失われる".into())));
        pump_until_idle();
        drop(guard);
    });
    assert_eq!(
        errors, 1,
        "個別適用失敗はちょうど 1 件の error ログとして記録される"
    );
    assert_eq!(
        Rc::strong_count(&runtime),
        2,
        "個別失敗は終了経路ではない——drain は生き続ける"
    );

    let ((), _warns, errors) = with_log_cage(|| {
        sink.emit(cue("0", ms(500), CueCommand::Text("後続".into())));
        sink.close();
        pump_until_idle();
    });
    assert_eq!(
        errors, 0,
        "失敗後の後続 cue 適用と Close 終了は error ログを伴わない"
    );

    runtime.borrow_mut().advance(TimePoint::MAX);
    let rt = runtime.borrow();
    let actor = ActorKey::from("0");
    let state = rt
        .state()
        .actor_state(&actor)
        .expect("後続 cue が適用される");
    assert_eq!(
        state.items().len(),
        2,
        "失敗 cue は失われ、後続 cue のみ適用される"
    );
    drop(rt);
    assert_eq!(Rc::strong_count(&runtime), 1, "Close でクリーン終了する");
}

// ══ フレーム提示: 未解決 actor の蓄積＋スキップ＋再試行（純粋・COM 不要） ══

/// 未解決（binding 未登録）actor の cue は状態を蓄積し、present_frame は Ok のまま
/// 描画をスキップして次フレームで再試行する（actor ごと初回のみ warn!・以降 debug!）。
#[test]
fn present_frame_accumulates_and_skips_unresolved_actor_with_warn_once() {
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.apply_cue(&cue("0", ms(0), CueCommand::Text("蓄積".into())));
    let mut world = World::new(); // COM 資源なし——未解決 skip は資源に触れない

    let ((), warns, errors) = with_log_cage(|| {
        present_frame(&mut rt, &mut world, at_ms(0)).expect("未解決 actor は skip＝frame は Ok");
        present_frame(&mut rt, &mut world, at_ms(100)).expect("再試行フレームも Ok");
    });
    assert_eq!(
        warns, 1,
        "未解決 actor の warn は actor ごと初回のみ（2 フレーム目は debug）"
    );
    assert_eq!(
        errors, 0,
        "未解決 skip は error ではない（蓄積＋再試行の正常経路）"
    );

    let actor = ActorKey::from("0");
    assert!(!rt.is_attached(&actor), "未解決のまま装着されない");
    let state = rt
        .state()
        .actor_state(&actor)
        .expect("状態は蓄積継続（無損失）");
    assert_eq!(state.items().len(), 2, "skip 中も cue 状態は失われない");
}

/// binding 登録済みだが COM 資源（GraphicsCore/Compositor）が World に無い場合、
/// present_frame は panic せず `Device` エラーを返す（log-first・次フレーム再試行可能）。
#[test]
fn present_frame_reports_device_error_without_panic_when_resources_missing() {
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.apply_cue(&cue("0", ms(0), CueCommand::Text("あ".into())));

    let mut world = World::new();
    let (window, slot) = spawn_reserved_slot(&mut world);
    let binding = TextSlotBinding::new(slot, window, 1.0, (60, 40), (60, 40));
    rt.register_actor(
        ActorKey::from("0"),
        binding,
        ResolvedBalloonText::resolve(&geo_model(), (60, 40)),
    );

    let (result, _warns, errors) = with_log_cage(|| present_frame(&mut rt, &mut world, at_ms(0)));
    let err = result.err().expect("COM 資源不在は Err（panic しない）");
    assert!(
        matches!(err, crate::TextLayerError::Device { .. }),
        "資源不在は Device エラー（log-first）: {err:?}"
    );
    assert!(errors >= 1, "失敗は真因文脈付き error ログを伴う");
    assert!(rt.state().actor_state(&ActorKey::from("0")).is_some());
    assert!(!rt.is_attached(&ActorKey::from("0")));
}

// ══ フレーム提示: 装着＋注入時刻駆動の進行＋Present 完結（COM・headless） ══

/// 観測可能な完了状態（後半）: 登録後の present_frame が予約スロットへ装着し、
/// 注入時刻フレームごとに可視グリフ（非透明ピクセル）が進行する。装着は初回のみで、
/// 以降のグリフ更新は同じ行の節の記録し直しのみ（World の構造変更なし・差し込み口に
/// GraphicsCommandList 不挿入＝差し込み口そのものは描かない）。Clear 後は全透明へ戻る。
#[test]
fn present_frame_attaches_once_and_progresses_glyphs_per_injected_frame() {
    // 本番 UI スレッド（MTA）を再現（WucGraphicsResource::new は DQTAT_COM_NONE を使う
    // ため COM 未初期化スレッドでは失敗する——wintf wuc_resource.rs テストと同一方針）。
    let (mut world, window, slot) = com_world();

    let actor = ActorKey::from("0");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.apply_cue(&cue("0", ms(0), CueCommand::Text("アヒル".into())));

    present_frame(&mut rt, &mut world, at_ms(0)).expect("未解決 skip フレーム");
    assert!(!rt.is_attached(&actor));

    let image = (120u32, 60u32);
    let binding = TextSlotBinding::new(slot, window, 1.0, image, image);
    rt.register_actor(
        actor.clone(),
        binding,
        ResolvedBalloonText::resolve(&geo_model(), image),
    );
    present_frame(&mut rt, &mut world, at_ms(0)).expect("装着フレーム");
    assert!(rt.is_attached(&actor), "登録後の再試行で装着される");

    assert!(
        world.get::<OwnSurface>(slot).is_some(),
        "slot が区画の描画面の持ち主になる"
    );
    assert!(
        world.get::<GraphicsCommandList>(slot).is_none(),
        "GraphicsCommandList は挿入しない（wintf 描画系と競合しない）"
    );

    // 注入時刻フレームごとの進行（reveal interval=50 ms 〔duration 由来〕・r=[0, 50, 100] ms）。
    let read = |rt: &TextLayerRuntime, world: &mut World| -> usize {
        opaque_count(&read_back(rt, world, &actor))
    };
    let n1 = read(&rt, &mut world);
    assert!(n1 > 0, "t=0ms で 1 グリフ目が可視（非透明ピクセルあり）");

    let entities_after_attach = world.entities().len();
    present_frame(&mut rt, &mut world, at_ms(60)).expect("フレーム t=60ms");
    let n2 = read(&rt, &mut world);
    assert!(
        n2 > n1,
        "t=60ms で 2 グリフ目まで可視（ピクセル単調増加）: {n1} -> {n2}"
    );

    present_frame(&mut rt, &mut world, at_ms(110)).expect("フレーム t=110ms");
    let n3 = read(&rt, &mut world);
    assert!(n3 > n2, "t=110ms で 3 グリフ目まで可視: {n2} -> {n3}");

    // 配置の覚え: 見える字が増えたフレームは作り直し、入力が同じフレームは作り直さない。
    let place = crate::place::PlaceKey::balloon(&actor);
    let rebuilds = rt.frame_rebuilds(&place).expect("装着済みの描き手");
    assert_eq!(rebuilds, 3, "字が増えた 3 フレームで作り直す");
    present_frame(&mut rt, &mut world, at_ms(120)).expect("入力が同じフレーム");
    assert_eq!(
        rt.frame_rebuilds(&place),
        Some(rebuilds),
        "同じ入力は作り直さない"
    );
    assert_eq!(read(&rt, &mut world), n3, "覚えた答えで描いても画素は同じ");

    assert_eq!(
        world.entities().len(),
        entities_after_attach,
        "グリフ更新フレームは World に entity を追加しない（供給面の提示のみ）"
    );
    assert!(
        world.get::<GraphicsCommandList>(slot).is_none(),
        "更新後も GraphicsCommandList は不挿入のまま"
    );

    rt.apply_cue(&cue("0", ms(150), CueCommand::Clear));
    present_frame(&mut rt, &mut world, at_ms(200)).expect("Clear 後フレーム");
    assert_eq!(read(&rt, &mut world), 0, "Clear 後の供給面は全域透明へ戻る");
}

/// 観測可能な完了状態: 登録済み actor に対して present_frame 後の
/// 決定論観測統計を `TextLayerRuntime::draw_stats(actor)`（`surface(actor)` と同型の
/// additive アクセサ）から外部が読み出せる。未装着 actor は `None`。
#[test]
fn draw_stats_readable_after_present_frame() {
    let (mut world, window, slot) = com_world();

    let actor = ActorKey::from("0");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());

    assert!(
        rt.draw_stats(&actor).is_none(),
        "未装着 actor の draw_stats は None"
    );

    rt.apply_cue(&cue("0", ms(0), CueCommand::Text("アヒル".into())));
    let image = (120u32, 60u32);
    let binding = TextSlotBinding::new(slot, window, 1.0, image, image);
    rt.register_actor(
        actor.clone(),
        binding,
        ResolvedBalloonText::resolve(&geo_model(), image),
    );

    present_frame(&mut rt, &mut world, at_ms(0)).expect("装着フレーム");
    let stats = rt
        .draw_stats(&actor)
        .expect("装着済み actor の draw_stats は Some");
    assert!(
        stats.line_records >= 1,
        "初回フレームで行の記録が計上される: {stats:?}"
    );
    assert!(
        stats.line_layout_creations >= 1,
        "初回フレームで行 TextLayout 生成が計上される: {stats:?}"
    );

    // 後続フレームでリビールが進むと現在行を描き直し、累計が増える（累計は減らないので
    // 「前以上」では次のフレームで何も描かなくても通る）。
    present_frame(&mut rt, &mut world, at_ms(60)).expect("フレーム t=60ms");
    let stats2 = rt.draw_stats(&actor).expect("draw_stats（t=60ms）");
    assert!(
        stats2.line_records > stats.line_records,
        "リビールが進んだフレームで行の記録が増える: {} -> {}",
        stats.line_records,
        stats2.line_records
    );
}

/// 配線の存在チェック:
/// balloon model の `budoux_newline` が `ResolvedBalloonText.wrap` へ他の解決値
/// （mode/region/font）と同じ一点解決経路で反映される。ON model（`budoux_newline,1`）
/// → `BudouxWordWrap`・キー無し → `CharByChar`（既定）。`WrapMode::resolve` の受理語彙は
/// wrap.rs の檻、`segment_plan` の境界計算は segment.rs の檻ゆえここでは再テストしない
/// （配線は存在チェック 1 本）。ON 時のみ segment_plan が走る構造保証は present_actor の
/// `match`（OFF アームは segment_plan を呼ばない）が担い、性能/構造の主張につき檻化しない。
#[test]
fn resolve_wires_wrap_mode_from_balloon_model() {
    let image = (120u32, 60u32);
    let on_model = balloon_model_of(
        Origin::new(Some(0), Some(0)),
        ValidRect::new(None, None, None, None),
        Font::new(None, None, FontColor::new(None, None, None)),
        None,
        Some("1"),
    );
    let resolved_on = ResolvedBalloonText::resolve(&on_model, image);
    assert_eq!(
        resolved_on.wrap,
        WrapMode::BudouxWordWrap,
        "budoux_newline,1 の model は wrap=BudouxWordWrap を束ねる（他の解決値と同一経路）"
    );
    let resolved_off = ResolvedBalloonText::resolve(&geo_model(), image);
    assert_eq!(
        resolved_off.wrap,
        WrapMode::CharByChar,
        "キー無しの model は wrap=CharByChar（既定）"
    );
}

/// 観測可能な完了状態: `ClearAll` は純粋状態の全スコープ消去に
/// 加え、**装着済み全 actor の描画実行部**へ全域クリアを伝え、既描画サーフェスに古い
/// ピクセルを残さない（`Clear` は cue.actor スコープのみ）。2 actor を装着してインクを載せ、
/// 一方の actor 名で発行した `ClearAll` が**両**供給面を全域透明へ戻すことを readback で固定する
/// （提示層でも全 render をクリアしないと前の会話の画素が残る）。
#[test]
fn clear_all_clears_every_attached_actor_render_not_just_cue_actor() {
    let (mut world, window0, slot0) = com_world();
    let (window1, slot1) = spawn_reserved_slot(&mut world);

    let sakura = ActorKey::from("0");
    let kero = ActorKey::from("1");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());

    rt.apply_cue(&cue("0", ms(0), CueCommand::Text("アヒル".into())));
    rt.apply_cue(&cue("1", ms(0), CueCommand::Text("けろ".into())));
    let image = (120u32, 60u32);
    rt.register_actor(
        sakura.clone(),
        TextSlotBinding::new(slot0, window0, 1.0, image, image),
        ResolvedBalloonText::resolve(&geo_model(), image),
    );
    rt.register_actor(
        kero.clone(),
        TextSlotBinding::new(slot1, window1, 1.0, image, image),
        ResolvedBalloonText::resolve(&geo_model(), image),
    );

    present_frame(&mut rt, &mut world, at_ms(10000)).expect("装着＋描画フレーム");
    let read = |rt: &TextLayerRuntime, a: &ActorKey, world: &mut World| -> usize {
        opaque_count(&read_back(rt, world, a))
    };
    assert!(read(&rt, &sakura, &mut world) > 0, "actor 0 にインクが載る");
    assert!(read(&rt, &kero, &mut world) > 0, "actor 1 にインクが載る");
    let sakura_fc0 = rt.draw_stats(&sakura).expect("draw_stats(0)").full_clears;
    let kero_fc0 = rt.draw_stats(&kero).expect("draw_stats(1)").full_clears;

    rt.apply_cue(&cue("0", ms(11000), CueCommand::ClearAll));
    present_frame(&mut rt, &mut world, at_ms(12000)).expect("ClearAll 後フレーム");
    assert_eq!(
        read(&rt, &sakura, &mut world),
        0,
        "ClearAll は cue.actor（0）の供給面を全域透明へ戻す"
    );
    assert_eq!(
        read(&rt, &kero, &mut world),
        0,
        "ClearAll は cue が名指ししない actor（1）の供給面も全域透明へ戻す（全 render クリア）"
    );
    // 両描画実行部が **FullClear**（request_clear 経由）を 1 回ずつ行ったことを固定する。
    // これがないと ClearAll が cue.actor の render しかクリアせず（＝退行）、
    // 名指しされない actor(1) の executor は request_clear を受けない（full_clears 不変）ため
    // 本 assert が退行を捕捉する（可視の透明化は planner の縮退経路でも起こり得るが、
    // FullClear 計上は request_clear が実際に全 render へ届いた証跡）。
    assert_eq!(
        rt.draw_stats(&sakura).expect("draw_stats(0)").full_clears,
        sakura_fc0 + 1,
        "ClearAll は cue.actor（0）の描画実行部に FullClear を 1 回起こす"
    );
    assert_eq!(
        rt.draw_stats(&kero).expect("draw_stats(1)").full_clears,
        kero_fc0 + 1,
        "ClearAll は名指しされない actor（1）の描画実行部にも FullClear を起こす（request_clear が全 render へ届いた証跡）"
    );
}

/// 1 つの actor の行の記録が失敗したフレームは、その actor だけを見送り（`error!` 1 行・`Err`・
/// panic しない）、同じフレームのほかの actor は描く。次のフレームで失敗した actor も描く。
#[test]
fn a_record_failure_skips_only_that_actor_and_the_next_frame_draws_it() {
    use crate::viewbox_draw::FAIL_RECORDING;
    use areka_sakura::contract::FONT_TAG_CARRIER;

    let (mut world, window0, slot0) = com_world();
    let (window1, slot1) = spawn_reserved_slot(&mut world);
    let underlined = ActorKey::from("0");
    let plain = ActorKey::from("1");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let font = |on: &str| {
        CueCommand::command_carrier(FONT_TAG_CARRIER, vec!["underline".into(), on.into()])
    };
    rt.apply_cue(&cue("0", ms(0), font("1")));
    rt.apply_cue(&cue("0", ms(0), CueCommand::Text("アヒル".into())));
    rt.apply_cue(&cue("0", ms(0), font("0")));
    rt.apply_cue(&cue("1", ms(0), CueCommand::Text("けろ".into())));
    let image = (120u32, 60u32);
    for (actor, slot, window) in [(&underlined, slot0, window0), (&plain, slot1, window1)] {
        rt.register_actor(
            actor.clone(),
            TextSlotBinding::new(slot, window, 1.0, image, image),
            ResolvedBalloonText::resolve(&geo_model(), image),
        );
    }

    FAIL_RECORDING.set(true);
    let (failed, _warns, errors) =
        with_log_cage(|| present_frame(&mut rt, &mut world, at_ms(10_000)));
    FAIL_RECORDING.set(false);
    assert!(
        matches!(failed, Err(crate::TextLayerError::Device { .. })),
        "記録の失敗はそのフレームの Err: {failed:?}"
    );
    assert_eq!(errors, 1, "error! は失敗した所の 1 行だけ");
    let ink = |rt: &TextLayerRuntime, world: &mut World, actor: &ActorKey| {
        opaque_count(&read_back(rt, world, actor))
    };
    assert_eq!(
        ink(&rt, &mut world, &underlined),
        0,
        "失敗した actor は見送る"
    );
    assert!(
        ink(&rt, &mut world, &plain) > 0,
        "ほかの actor は同じフレームに描く"
    );

    present_frame(&mut rt, &mut world, at_ms(10_100)).expect("次のフレームは作り直す");
    assert!(
        ink(&rt, &mut world, &underlined) > 0,
        "失敗した actor も次のフレームで描く"
    );
}

/// トークの終わりで、トークの持ち主の欄（行の記録の作業の入れ物）が空になり、行の数で伸びた文字の作業の
/// 入れ物が待機の大きさへ戻る。描いた面は残り、次に字が届けば同じ入れ物を作り直して描く。
#[test]
fn talk_end_returns_talk_work_and_keeps_the_drawn_surface() {
    let (mut world, window, slot) = com_world();
    let actor = ActorKey::from("0");
    let place = crate::place::PlaceKey::balloon(&actor);
    let image = (240u32, 120u32);
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.register_actor(
        actor.clone(),
        TextSlotBinding::new(slot, window, 1.0, image, image),
        ResolvedBalloonText::resolve(&geo_model(), image),
    );
    rt.apply_cue(&cue("0", ms(0), CueCommand::Text("あいう".into())));
    present_frame(&mut rt, &mut world, at_ms(10_000)).expect("描画フレーム");
    let read =
        |rt: &TextLayerRuntime, world: &mut World| opaque_count(&read_back(rt, world, &actor));
    let ink = read(&rt, &mut world);
    assert!(ink > 0, "対照: 字が載る");
    assert!(
        !rt.lookahead.talk.is_empty(),
        "対照: 行を記録したトークの間は持ち主の欄が入れ物を持つ"
    );
    assert!(
        !rt.surfaces[&place].executor.talk_work_is_idle(),
        "対照: トークの間は文字の作業の入れ物が伸びている"
    );

    rt.release_talk();
    assert!(
        rt.lookahead.talk.is_empty(),
        "トークの終わりの後に持ち主の欄が空"
    );
    assert!(
        rt.surfaces[&place].executor.talk_work_is_idle(),
        "文字の作業の入れ物は待機の大きさ"
    );
    rt.apply_cue(&cue("0", ms(10_050), CueCommand::Text("か".into())));
    present_frame(&mut rt, &mut world, at_ms(10_100)).expect("終わりと同じフレームの提示");
    let before = ink;
    let ink = read(&rt, &mut world);
    assert!(ink > before, "対照: 終わりと同じフレームの提示が字を描く");
    assert!(
        rt.lookahead.talk.is_empty() && rt.surfaces[&place].executor.talk_work_is_idle(),
        "終わりと同じフレームの提示が伸ばした入れ物も、その提示の終わりに戻る"
    );

    rt.apply_cue(&cue("0", ms(10_200), CueCommand::Text("えお".into())));
    present_frame(&mut rt, &mut world, at_ms(20_000)).expect("次の字のフレーム");
    assert!(read(&rt, &mut world) > ink, "次の字も描く");
}
