//! 選択肢の「済み」の境目の檻。
//!
//! 前半は GPU なしで、場所の状態（`ActorTextState`）の境目と層の状態
//! （`TextLayerState`）の口だけを固定する: 境目の範囲・消去（`\c`・台詞の頭）で 0 に戻ること・
//! 済みにした後に足された選択肢は済んでいないこと・アンカーは済みにならないこと・
//! 場所が無ければ何もしないこと・空回しの写しが境目も写すこと。
//!
//! 中ほども GPU なしで、ランタイム（`TextLayerRuntime`）の済みの口を固定する: 選択待ちの
//! 前の押下の口は何もしない・後ならその場所の選択肢の問いが偽でほかの場所は真・全部済みで偽・
//! アンカーは押せる範囲に残る・強調が外れる・当たり行の写しから選択肢の行がその場で消える。
//! 提示で写しを作り直すときの外し方は後半の実 GPU の檻が固定する。
//!
//! 後半は実 GPU で、普通のバルーンと箱の場所の両方について、済んだ行が当たり行から
//! 消えること・済みと提示で WARN 0 行・済んだ行の強調が読み戻しに出ないこと・済む前と後で強調なしの
//! 読み戻しが同じことを固定する（押下のハンドラからの通しは `areka` の `balloon_choice_settle_tests.rs`）。

use areka_sakura::contract::{ActorKey, CueCommand, TalkCue};
use dola::TimePoint;
use dola::time::testing::ms;

use super::test_support::{balloon, choice, instant};
use crate::place::PlaceKey;
use crate::state::test_support::applied;
use crate::state::{ActorTextState, ChoiceSpan, SpanKind, TextLayerState};

/// アンカーの範囲を 1 つ記録する cue の列（開き → 文字 → 閉じ）。
fn anchor(actor: &str, id: &str) -> [TalkCue; 3] {
    [
        instant(
            actor,
            CueCommand::AnchorBegin {
                id: id.to_owned(),
                references: Vec::new(),
            },
        ),
        instant(actor, CueCommand::Text(id.to_owned())),
        instant(actor, CueCommand::AnchorEnd),
    ]
}

fn place<'a>(state: &'a TextLayerState, actor: &str) -> &'a ActorTextState {
    state
        .place_state(&balloon(actor))
        .expect("場所の状態がある")
}

/// 場所の範囲ごとに「済んだ選択肢か」を並べる（序数順）。
fn settled_flags(state: &TextLayerState, actor: &str) -> Vec<(SpanKind, bool)> {
    let s = place(state, actor);
    s.choices()
        .iter()
        .map(|span: &ChoiceSpan| (span.kind, s.is_settled_choice(span)))
        .collect()
}

/// 境目の範囲: 済ませる前は全部が済んでおらず、済ませると今ある選択肢の全部が済む
/// （境目は範囲の数で止まる＝2 回済ませても同じ）。
#[test]
fn settle_moves_the_boundary_to_the_span_count_and_stops_there() {
    let mut state = applied(&[choice("0", "a"), choice("0", "b")]);
    assert_eq!(
        settled_flags(&state, "0"),
        vec![(SpanKind::Choice, false), (SpanKind::Choice, false)]
    );
    assert!(place(&state, "0").has_live_choice());

    assert!(state.settle_choices_at(&balloon("0")));
    assert_eq!(
        settled_flags(&state, "0"),
        vec![(SpanKind::Choice, true), (SpanKind::Choice, true)]
    );
    assert!(!place(&state, "0").has_live_choice());

    let once = state.clone();
    assert!(state.settle_choices_at(&balloon("0")));
    assert_eq!(state, once, "2 回目は何も変えない");
}

/// 範囲の無い場所: 済ませても何も起きず、済んでいない選択肢も無い。
#[test]
fn settle_on_a_place_without_spans_is_harmless() {
    let mut state = applied(&[instant("0", CueCommand::Text("字".into()))]);
    assert!(!place(&state, "0").has_live_choice());
    assert!(state.settle_choices_at(&balloon("0")));
    assert!(place(&state, "0").choices().is_empty());
    assert!(!place(&state, "0").has_live_choice());
}

/// 済みにした後に足された選択肢（序数が境目以上）は済んでいない。
#[test]
fn choices_added_after_settling_are_not_settled() {
    let mut state = applied(&[choice("0", "a")]);
    state.settle_choices_at(&balloon("0"));
    state.apply_cue(&choice("0", "b"));
    assert_eq!(
        settled_flags(&state, "0"),
        vec![(SpanKind::Choice, true), (SpanKind::Choice, false)]
    );
    assert!(place(&state, "0").has_live_choice());
}

/// アンカーは境目より前でも済みにならない。アンカーしか無い場所には済んでいない選択肢が無い。
#[test]
fn anchors_are_never_settled() {
    let mut cues = vec![choice("0", "a")];
    cues.extend(anchor("0", "link"));
    let mut state = applied(&cues);
    state.settle_choices_at(&balloon("0"));
    assert_eq!(
        settled_flags(&state, "0"),
        vec![(SpanKind::Choice, true), (SpanKind::Anchor, false)]
    );

    let only_anchor = applied(&anchor("1", "link"));
    assert!(!place(&only_anchor, "1").has_live_choice());
}

/// `\c`（`Clear`）で境目が 0 に戻る: 消した後の新しい選択肢は済んでいない。
#[test]
fn clear_resets_the_boundary() {
    let mut state = applied(&[choice("0", "a"), choice("0", "b")]);
    state.settle_choices_at(&balloon("0"));
    state.apply_cue(&instant("0", CueCommand::Clear));
    state.apply_cue(&choice("0", "c"));
    assert_eq!(settled_flags(&state, "0"), vec![(SpanKind::Choice, false)]);
    assert!(place(&state, "0").has_live_choice());
}

/// 台詞の頭（`ClearAll`）でも全部の場所の境目が 0 に戻る。
#[test]
fn clear_all_resets_the_boundary_of_every_place() {
    let mut state = applied(&[choice("0", "a"), choice("1", "b")]);
    state.settle_all_choices();
    state.apply_cue(&instant("0", CueCommand::ClearAll));
    state.apply_cue(&choice("0", "c"));
    state.apply_cue(&choice("1", "d"));
    assert_eq!(settled_flags(&state, "0"), vec![(SpanKind::Choice, false)]);
    assert_eq!(settled_flags(&state, "1"), vec![(SpanKind::Choice, false)]);
}

/// 場所を指す口はその場所だけを済ませ、場所が無ければ何もしない（偽を返し、場所も作らない）。
#[test]
fn settle_at_touches_only_that_place_and_ignores_missing_places() {
    let mut state = applied(&[choice("0", "a"), choice("1", "b")]);
    assert!(state.settle_choices_at(&balloon("0")));
    assert!(!place(&state, "0").has_live_choice());
    assert!(place(&state, "1").has_live_choice(), "ほかの場所は済まない");

    let before = state.clone();
    assert!(!state.settle_choices_at(&balloon("9")));
    assert_eq!(state, before, "無い場所は作らず何も変えない");
}

/// 全部の場所を済ませる口: どの場所にも済んでいない選択肢が残らない（アンカーは残る）。
#[test]
fn settle_all_settles_every_place() {
    let mut cues = vec![choice("0", "a"), choice("1", "b")];
    cues.extend(anchor("1", "link"));
    let mut state = applied(&cues);
    state.settle_all_choices();
    assert!(state.places().all(|(_, s)| !s.has_live_choice()));
    assert_eq!(
        settled_flags(&state, "1"),
        vec![(SpanKind::Choice, true), (SpanKind::Anchor, false)]
    );
}

/// 空回しの写しは境目も写す。
#[test]
fn rehearsal_copy_carries_the_boundary() {
    let mut state = applied(&[choice("0", "a")]);
    state.settle_choices_at(&balloon("0"));
    let copy = state.rehearsal_copy();
    assert!(!place(&copy, "0").has_live_choice());
    assert_eq!(settled_flags(&copy, "0"), vec![(SpanKind::Choice, true)]);
}

// ══ ランタイムの済みの口（写し・強調・問いを同時に揃える・GPU なし） ══

use super::{ChoiceHitRow, TextLayerRuntime};
use crate::choice::HitRectPx;
use crate::state::TextLayerConfig;

/// 範囲の列から当たり行の写しを作る（提示の代わり・矩形は使わないので 0）。
fn seed_snapshot(rt: &mut TextLayerRuntime, actor: &str) {
    let place = balloon(actor);
    let rows: Vec<ChoiceHitRow> = rt
        .state
        .place_state(&place)
        .expect("場所の状態がある")
        .choices()
        .iter()
        .map(|span| ChoiceHitRow {
            kind: span.kind,
            ordinal: span.ordinal,
            id: span.id.clone(),
            label: span.label.clone(),
            references: span.references.clone(),
            rect: HitRectPx {
                left: 0.0,
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
            },
        })
        .collect();
    rt.choice_snapshot.insert(place, rows);
}

/// スコープ 0 に選択肢 2 つとアンカー 1 つ、スコープ 1 に選択肢 1 つ。写しを入れ、
/// スコープ 0 の選択肢 0・スコープ 1 の選択肢 0 に強調を入れる。
fn runtime_with_choices() -> TextLayerRuntime {
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let mut cues = vec![choice("0", "a"), choice("0", "b")];
    cues.extend(anchor("0", "link"));
    cues.push(choice("1", "c"));
    for c in &cues {
        rt.apply_cue(c);
    }
    seed_snapshot(&mut rt, "0");
    seed_snapshot(&mut rt, "1");
    rt.inject_choice_hover_at(&balloon("0"), Some(0));
    rt.inject_choice_hover_at(&balloon("1"), Some(0));
    rt
}

fn row_kinds(rt: &TextLayerRuntime, actor: &str) -> Vec<(SpanKind, usize)> {
    rt.choice_hit_rows_at(&balloon(actor))
        .iter()
        .map(|row| (row.kind, row.ordinal))
        .collect()
}

fn hover(rt: &TextLayerRuntime, actor: &str) -> Option<usize> {
    rt.choice_hover.get(&balloon(actor)).copied().flatten()
}

/// 選択待ちに入る前の押下の口は何もしない（押し直せるまま残す）。
#[test]
fn press_before_the_choice_wait_does_nothing() {
    let mut rt = runtime_with_choices();
    let rows_before = row_kinds(&rt, "0");
    rt.settle_choices_at(&balloon("0"));
    assert!(
        rt.choice_active(&ActorKey::from("0")),
        "選択肢の問いは真のまま"
    );
    assert_eq!(row_kinds(&rt, "0"), rows_before, "当たり行は残る");
    assert_eq!(hover(&rt, "0"), Some(0), "強調も残る");
    assert!(
        !place(&rt.state, "0")
            .choices()
            .iter()
            .any(|s| place(&rt.state, "0").is_settled_choice(s))
    );
}

/// 選択待ちに入った後の押下の口: その場所の選択肢が済み、問いが偽・ほかの場所は真・
/// 写しから選択肢の行がその場で消え（アンカーの行は残る）・済んだ選択肢を指す強調が外れる。
#[test]
fn press_after_the_choice_wait_settles_that_place_at_once() {
    let mut rt = runtime_with_choices();
    rt.note_choice_wait_began();
    rt.settle_choices_at(&balloon("0"));

    assert!(
        !rt.choice_active(&ActorKey::from("0")),
        "その場所の選択肢の問いは偽"
    );
    assert!(
        rt.choice_active(&ActorKey::from("1")),
        "ほかの場所は真のまま"
    );
    assert!(
        rt.hit_active(&ActorKey::from("0")),
        "アンカーは押せる範囲に残る"
    );
    assert_eq!(
        row_kinds(&rt, "0"),
        vec![(SpanKind::Anchor, 2)],
        "写しから選択肢の行が消え、アンカーの行は残る（提示を待たない）"
    );
    assert_eq!(hover(&rt, "0"), None, "済んだ選択肢を指す強調は外れる");
    assert_eq!(row_kinds(&rt, "1"), vec![(SpanKind::Choice, 0)]);
    assert_eq!(hover(&rt, "1"), Some(0), "ほかの場所の強調は残る");
}

/// アンカーを指す強調は、場所が済んでも外れない。
#[test]
fn hover_on_an_anchor_survives_settling() {
    let mut rt = runtime_with_choices();
    rt.inject_choice_hover_at(&balloon("0"), Some(2));
    rt.note_choice_wait_began();
    rt.settle_choices_at(&balloon("0"));
    assert_eq!(hover(&rt, "0"), Some(2));
}

/// トークの終わりの口: どこにも済んでいない選択肢が残らず、写しはアンカーの行だけ・
/// 強調は外れる（選択待ちに入っていなくても効く）。
#[test]
fn talk_end_settles_every_place_and_aligns_rows_and_hover() {
    let mut rt = runtime_with_choices();
    rt.end_talk_choice_wait();
    assert!(!rt.choice_active(&ActorKey::from("0")));
    assert!(!rt.choice_active(&ActorKey::from("1")));
    assert!(rt.hit_active(&ActorKey::from("0")), "アンカーは残る");
    assert_eq!(row_kinds(&rt, "0"), vec![(SpanKind::Anchor, 2)]);
    assert!(row_kinds(&rt, "1").is_empty());
    assert_eq!(hover(&rt, "0"), None);
    assert_eq!(hover(&rt, "1"), None);
}

/// 引き継いだ待ちの間の押下: 押していない場所の写しと強調も、その場で揃う。
#[test]
fn press_in_a_carried_wait_aligns_rows_and_hover_of_every_place() {
    let mut rt = runtime_with_choices();
    rt.note_choice_wait_began();
    rt.note_choice_wait_kept();
    rt.settle_choices_at(&balloon("0"));
    assert_eq!(row_kinds(&rt, "0"), vec![(SpanKind::Anchor, 2)]);
    assert!(row_kinds(&rt, "1").is_empty());
    assert_eq!(hover(&rt, "0"), None);
    assert_eq!(hover(&rt, "1"), None);
}

// ══ 済んだ行の振る舞い（実 GPU・普通のバルーンと箱） ══

use bevy_ecs::prelude::World;
use log_capture_kit::capture;

use super::box_sync_tests::{SHELL_IMAGE, layout, select};
use super::test_support::{box_name, emote, fake_resolver};
use super::test_support::{choice_cue, com_world, render_frame};
use super::{ResolvedBalloonText, TextSlotBinding, present_frame};
use crate::place::TextPlace;

/// 全部の文字が見えている時刻。
const LATE: TimePoint = TimePoint::MAX;

/// 済んだ行の通しの檻。`place` に選択肢 2 つを載せて装着済みの `rt` を受ける。
///
/// 提示→当たり行あり→選択待ちの始まり→強調したまま場所を済み→その行は当たり行から消える・
/// 済み・提示で WARN 0 行／済む前と後で強調なしの読み戻しが同じ／済んだ行に強調を入れても強調なしと同じ。
/// 済む前の強調が読み戻しを変えることを先に確かめ、読み戻しの比べが効くことを担保する。
fn settled_row_is_unpressable_and_unlit(
    rt: &mut TextLayerRuntime,
    world: &mut World,
    place: &PlaceKey,
) {
    let read = |rt: &TextLayerRuntime, world: &mut World| {
        render_frame(world);
        rt.surface_at(place)
            .expect("供給面")
            .read_back(world)
            .expect("read_back")
    };
    present_frame(rt, world, LATE).expect("提示");
    let rows = rt.choice_hit_rows_at(place).to_vec();
    let first = rows
        .iter()
        .find(|r| r.kind == SpanKind::Choice)
        .expect("前提: 選択肢の当たり行がある")
        .clone();
    let plain = read(rt, world);
    rt.inject_choice_hover_at(place, Some(first.ordinal));
    present_frame(rt, world, LATE).expect("強調の提示");
    assert_ne!(
        read(rt, world),
        plain,
        "前提: 済む前の強調は読み戻しを変える（比べが効く）"
    );

    // 押下を送れた後の口（選択待ちの始まりの後・強調したまま）。済みと次の提示の記録を檻に入れる。
    rt.note_choice_wait_began();
    let ((), events) = capture(|| {
        rt.settle_choices_at(place);
        present_frame(rt, world, LATE).expect("済んだ後の提示");
        tracing::warn!("対照の警告");
    });
    let warns: Vec<_> = events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN)
        .collect();
    assert_eq!(
        warns.len(),
        1,
        "数えられるのは対照の 1 行だけ（済み・提示で WARN 0 行）: {warns:?}"
    );
    assert!(
        !rt.choice_hit_rows_at(place)
            .iter()
            .any(|r| r.kind == SpanKind::Choice && r.ordinal == first.ordinal),
        "済んだ行は当たり行から消える（要件 1.11）"
    );
    assert_eq!(
        read(rt, world),
        plain,
        "済む前と後で強調なしの読み戻しが同じ（強調は済みで外れる・要件 1.10・1.12）"
    );

    rt.inject_choice_hover_at(place, Some(first.ordinal));
    present_frame(rt, world, LATE).expect("済んだ行へ強調を入れた提示");
    assert_eq!(
        read(rt, world),
        plain,
        "済んだ行に強調を入れても読み戻しは強調なしと同じ（要件 1.10）"
    );
}

/// 普通のバルーンの場所。
#[test]
fn settled_balloon_row_is_unpressable_and_unlit_on_the_gpu() {
    let (mut world, window, slot) = com_world();
    let actor = ActorKey::from("0");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.apply_cue(&choice_cue("0", ms(0), "OnYes", "はい", &[]));
    rt.apply_cue(&choice_cue("0", ms(200), "OnNo", "いいえ", &[]));
    let image = (120u32, 60u32);
    rt.register_actor(
        actor.clone(),
        TextSlotBinding::new(slot, window, 1.0, image, image),
        ResolvedBalloonText::resolve(&super::test_support::geo_model(), image),
    );

    settled_row_is_unpressable_and_unlit(&mut rt, &mut world, &balloon("0"));
    assert!(!rt.choice_active(&actor), "場所の選択肢が全部済んだ");
}

/// 箱の場所。サーフェス 0 の箱 b に選択肢を出す。
#[test]
fn settled_box_row_is_unpressable_and_unlit_on_the_gpu() {
    let (mut world, window, slot) = com_world();
    let actor = ActorKey::from("0");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let layout = layout();
    rt.set_box_layout(&mut world, layout.clone(), fake_resolver(), vec![]);
    rt.apply_cue(&emote("0", "0"));
    rt.apply_cue(&select("0", "b"));
    rt.apply_cue(&choice_cue("0", ms(0), "OnYes", "はい", &[]));
    rt.apply_cue(&choice_cue("0", ms(200), "OnNo", "いいえ", &[]));
    let shell = TextSlotBinding::new(slot, window, 1.0, SHELL_IMAGE, SHELL_IMAGE);
    rt.sync_box_bindings(&mut world, &[(actor.clone(), Some((shell, 0)))]);

    let box_b = PlaceKey {
        actor: actor.clone(),
        place: TextPlace::Box(box_name(&layout, 0, "b")),
    };
    settled_row_is_unpressable_and_unlit(&mut rt, &mut world, &box_b);
    assert!(!rt.choice_active(&actor), "箱の選択肢が全部済んだ");
}

/// 同じスコープの別の箱に済んでいない選択肢が残るあいだは、選択肢の問いは真のまま
/// （バルーンの時間切れを止めたまま・GPU なし）。
#[test]
fn a_live_choice_in_another_box_of_the_scope_keeps_choice_active() {
    let mut f = super::box_sync_tests::fixture();
    let actor = ActorKey::from("0");
    f.show("0");
    f.rt.apply_cue(&select("0", "a"));
    f.rt.apply_cue(&choice("0", "x"));
    f.rt.apply_cue(&select("0", "b"));
    f.rt.apply_cue(&choice("0", "y"));
    f.rt.note_choice_wait_began();
    let (box_a, box_b) = (f.key(0, "a"), f.key(0, "b"));

    f.rt.settle_choices_at(&box_b);
    assert!(
        f.rt.choice_active(&actor),
        "箱 a の選択肢は済んでいない＝問いは真のまま"
    );
    f.rt.settle_choices_at(&box_a);
    assert!(!f.rt.choice_active(&actor), "両方の箱が済むと偽");
}

/// `\c` は今の行き先の字だけを消し、そのスコープのほかの行き先（バルーン・別の箱・まだ現れていない
/// 選択肢も）に残る選択肢を字にする。アンカーとほかのスコープ、後から足した選択肢は選べるまま。
#[test]
fn clear_settles_the_choices_left_in_the_other_places_of_the_scope() {
    let mut f = super::box_sync_tests::fixture();
    let rt = &mut f.rt;
    let mut cues = vec![choice("0", "x")];
    cues.extend(anchor("0", "link"));
    cues.push(choice("1", "other"));
    for c in &cues {
        rt.apply_cue(c);
    }
    seed_snapshot(rt, "0");
    seed_snapshot(rt, "1");
    rt.inject_choice_hover_at(&balloon("0"), Some(0));
    rt.inject_choice_hover_at(&balloon("1"), Some(0));
    f.show("0");
    f.rt.apply_cue(&select("0", "a"));
    f.rt.apply_cue(&choice_cue("0", ms(60_000), "late", "遅い", &[]));
    f.rt.apply_cue(&select("0", "b"));
    f.rt.apply_cue(&choice("0", "y"));
    let box_a = f.key(0, "a");
    let actor = ActorKey::from("0");
    assert_eq!(row_kinds(&f.rt, "0").len(), 2, "前提: 選択肢とアンカーの行");

    f.rt.apply_cue(&instant("0", CueCommand::Clear));

    let live = |key: &PlaceKey| f.rt.state().place_state(key).unwrap().has_live_choice();
    assert!(!live(&balloon("0")) && !live(&box_a), "字になる");
    assert!(!f.rt.choice_active(&actor));
    assert_eq!(row_kinds(&f.rt, "0"), vec![(SpanKind::Anchor, 1)]);
    assert_eq!(hover(&f.rt, "0"), None);
    assert!(live(&balloon("1")), "ほかのスコープ");
    assert_eq!(row_kinds(&f.rt, "1"), vec![(SpanKind::Choice, 0)]);
    assert_eq!(hover(&f.rt, "1"), Some(0));
    assert_eq!(
        settled_flags(f.rt.state(), "0"),
        vec![(SpanKind::Choice, true), (SpanKind::Anchor, false)]
    );

    f.rt.apply_cue(&select("0", "a"));
    f.rt.apply_cue(&choice("0", "z"));
    assert!(f.rt.choice_active(&actor), "消した後に足した選択肢");
    f.rt.apply_cue(&select("0", "b"));
    f.rt.apply_cue(&instant("0", CueCommand::Clear));
    assert!(!f.rt.choice_active(&actor), "空の行き先の \\c でも同じ");
}
