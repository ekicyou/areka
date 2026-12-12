// =============================================================================
// 利用者の中断の判定と送り出しの決定論テスト
// =============================================================================
//
// 押下を中断にするかの判定・中断を禁じる旗の出入り・送出が 1 件ずつであることをここで固定する。
//
// 「バルーンが出ているか」は表示層への照会で、GPU 無しのテストでは可視のバルーンを作れない
// （表示が一度も確立していない target は可視化できない）。そこで送り出しのテストは照会の結果を
// 引数に取る内側の関数 `press_with_visibility` を直接呼ぶ。外側の `on_left_press` は照会だけを
// 足した薄い包みで、照会が効いていること（可視を決め打ちしていないこと）は 1 本で確かめる。
//
// 結線 `wire_user_break` と登録 `register_user_break_drain`: 旗の取り出しがポインタの配送より前に登録されていて、押下と同じ巡に届いた
// 合図がその押下の判定に効く。入力の段は wintf が組んだ本物を使い、押下は本物の配送を通す。

use areka_placement::seat::SeatMapForTest as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{self, Receiver};

use dola::time::testing::at_ms;

use areka_kanade::ExecutionStateUpdate;
use bevy_ecs::entity::Entity;
use bevy_ecs::schedule::{InternedSystemSet, IntoSystemSet, NodeId, SystemSet};
use tracing::Level;
use wintf::ecs::pointer::{OnPointerPressed, Phase, PointerState};
use wintf::ecs::world::EcsWorld;

use super::*;
use crate::balloon::test_support::{events_named, runtime_wiring_showing_talk, zero_clock};
use areka_sakura::contract::TimePoint;
use log_capture_kit::capture;

// ---------------------------------------------------------------- 道具立て

/// 受理になる入力の組（どの欄を崩すと結論が変わるかを 1 か所で見せるため）。
fn all_clear() -> (DoubleClick, bool, bool, Option<bool>, bool) {
    (DoubleClick::Left, false, false, Some(true), false)
}

/// 組をそのまま `judge_press` へ渡す。
fn judge(args: (DoubleClick, bool, bool, Option<bool>, bool)) -> PressVerdict {
    judge_press(args.0, args.1, args.2, args.3, args.4)
}

// ---------------------------------------------------------------- 押下の判定

/// 何も妨げが無ければ受け入れる。
#[test]
fn all_clear_is_break() {
    assert_eq!(judge(all_clear()), PressVerdict::Break);
}

/// 左以外のダブルクリック・単押しからは中断の合図を作らない。
#[test]
fn non_left_double_click_is_not_double_click() {
    for kind in [
        DoubleClick::None,
        DoubleClick::Right,
        DoubleClick::Middle,
        DoubleClick::XButton1,
        DoubleClick::XButton2,
    ] {
        let mut args = all_clear();
        args.0 = kind;
        assert_eq!(
            judge(args),
            PressVerdict::NotDoubleClick,
            "{kind:?} は中断の合図にしない"
        );
    }
}

/// 今回の押下が選択の確定なら作らない。
#[test]
fn selected_now_is_consumed_by_selection() {
    let mut args = all_clear();
    args.1 = true;
    assert_eq!(judge(args), PressVerdict::ConsumedBySelection);
}

/// 1 打目が選択の確定だったときの 2 打目も作らない。
#[test]
fn prev_press_selected_is_consumed_by_selection() {
    let mut args = all_clear();
    args.2 = true;
    assert_eq!(judge(args), PressVerdict::ConsumedBySelection);
}

/// バルーンが隠れている・表示層に相手が居ないのどちらも作らない。
#[test]
fn balloon_not_visible_is_balloon_hidden() {
    for visible in [Some(false), None] {
        let mut args = all_clear();
        args.3 = visible;
        assert_eq!(
            judge(args),
            PressVerdict::BalloonHidden,
            "{visible:?} では中断の合図にしない"
        );
    }
}

/// 無効化の区間では退ける。
#[test]
fn no_user_break_is_disabled() {
    let mut args = all_clear();
    args.4 = true;
    assert_eq!(judge(args), PressVerdict::Disabled);
}

/// 判定は上から順で、先に当たった結論が後ろの結論より優先する。
#[test]
fn verdicts_are_ordered_top_down() {
    assert_eq!(
        judge_press(DoubleClick::Right, true, true, Some(false), true),
        PressVerdict::NotDoubleClick
    );
    assert_eq!(
        judge_press(DoubleClick::Left, true, false, Some(false), true),
        PressVerdict::ConsumedBySelection
    );
    assert_eq!(
        judge_press(DoubleClick::Left, false, false, None, true),
        PressVerdict::BalloonHidden
    );
}

// ---------------------------------------------------------------- 旗の畳み込み

/// `\![enter,nouserbreakmode]` で区間に入る。
#[test]
fn enter_raises_flag() {
    assert_eq!(
        fold_no_user_break(false, NoUserBreakSignal::Enter),
        (true, false)
    );
}

/// `\![leave,nouserbreakmode]` で区間から出る。
#[test]
fn leave_inside_section_lowers_flag() {
    assert_eq!(
        fold_no_user_break(true, NoUserBreakSignal::Leave),
        (false, false)
    );
}

/// 区間外の「出る」は旗を下ろしたままにし、その旨を返す。
#[test]
fn leave_outside_section_is_reported() {
    assert_eq!(
        fold_no_user_break(false, NoUserBreakSignal::Leave),
        (false, true)
    );
}

/// 閉じ忘れたままトークが始まったら解く。
#[test]
fn talk_started_clears_flag() {
    assert_eq!(
        fold_no_user_break(true, NoUserBreakSignal::TalkStarted),
        (false, false)
    );
    assert_eq!(
        fold_no_user_break(false, NoUserBreakSignal::TalkStarted),
        (false, false)
    );
}

/// トークが終わったら旗を下ろす——`\![leave,nouserbreakmode]` を書かずに終わったトークの旗を、
/// 次のトークの立ち上がりまで残さない。
#[test]
fn talk_ended_lowers_flag() {
    assert_eq!(
        fold_no_user_break(true, NoUserBreakSignal::TalkEnded),
        (false, false),
        "区間の中でトークが終わったら旗は下りる（区間外の「出る」扱いにはしない）"
    );
    assert_eq!(
        fold_no_user_break(false, NoUserBreakSignal::TalkEnded),
        (false, false),
        "旗が下りているトークの終わりは何も変えない"
    );
}

/// 入れ子は数えない——「入る」2 回でも「出る」1 回で区間から出る。
#[test]
fn nesting_is_not_counted() {
    let (flag, _) = fold_no_user_break(false, NoUserBreakSignal::Enter);
    let (flag, _) = fold_no_user_break(flag, NoUserBreakSignal::Enter);
    assert!(flag, "2 回目の「入る」でも区間に入ったまま");
    let (flag, outside) = fold_no_user_break(flag, NoUserBreakSignal::Leave);
    assert!(!flag, "「出る」1 回で区間から出る");
    assert!(!outside, "区間内の「出る」は区間外の扱いにしない");
}

// ---------------------------------------------------------------- 押下の入口と旗の取り出し

/// 結線済みの World と、2 本の線の受信端・旗の線の送出端。
///
/// 受信端を `Option` で持つのは、受け手が消えた線を作るテストが片方だけ落とすためである。
struct Lines {
    world: World,
    flag_tx: Sender<NoUserBreakSignal>,
    lifecycle_rx: Option<Receiver<TalkLifecycleSignal>>,
    kanade_rx: Option<Receiver<KanadeMsg>>,
    /// 注入した時計の読み（ミリ秒・押下の前に書き換える）。
    now_ms: Arc<AtomicI64>,
}

/// `now_ms` の読みを返す時計。
fn clock_reading(now_ms: &Arc<AtomicI64>) -> TalkClock {
    let now_ms = Arc::clone(now_ms);
    TalkClock::new(Arc::new(move || at_ms(now_ms.load(Ordering::SeqCst))))
}

impl Lines {
    fn wired() -> Self {
        let (flag_tx, flag_rx) = mpsc::channel();
        let (lifecycle_tx, lifecycle_rx) = mpsc::channel();
        let (kanade_tx, kanade_rx) = mpsc::channel();
        let now_ms = Arc::new(AtomicI64::new(4_321));
        let mut world = World::new();
        world.put_first_seat_map(UserBreakWiring::new(
            flag_rx,
            lifecycle_tx,
            kanade_tx,
            clock_reading(&now_ms),
        ));
        Lines {
            world,
            flag_tx,
            lifecycle_rx: Some(lifecycle_rx),
            kanade_rx: Some(kanade_rx),
            now_ms,
        }
    }

    /// バルーンが出ている状態での押下 1 回。
    fn press(&mut self, scope: usize, double_click: DoubleClick, selected_now: bool) -> bool {
        press_with_visibility(
            &mut self.world,
            GhostSeatId::FIRST,
            scope,
            double_click,
            selected_now,
            Some(true),
        )
    }

    /// 旗の合図を 1 件流して取り出す。
    fn signal(&mut self, signal: NoUserBreakSignal) {
        self.flag_tx.send(signal).expect("受信端は持ち物が持つ");
        drain_no_user_break_signals(&mut self.world);
    }

    fn flag(&self) -> bool {
        self.world
            .first_seat_map::<UserBreakWiring>()
            .expect("結線済み")
            .no_user_break
    }

    /// 表示の合図の線へ届いた分を全部取り出す。
    fn lifecycle(&self) -> Vec<TalkLifecycleSignal> {
        let rx = self.lifecycle_rx.as_ref().expect("受信端は生きている");
        rx.try_iter().collect()
    }

    /// 運行への線へ届いた分を全部取り出す。
    fn kanade(&self) -> Vec<KanadeMsg> {
        let rx = self.kanade_rx.as_ref().expect("受信端は生きている");
        rx.try_iter().collect()
    }
}

/// 受理のとき、表示の合図の線と運行への線へちょうど 1 件ずつ届く。
#[test]
fn accepted_break_sends_exactly_one_to_each_line() {
    let mut lines = Lines::wired();
    let (accepted, events) = capture(|| lines.press(1, DoubleClick::Left, false));

    assert!(accepted, "妨げが無ければ受け入れる");
    assert_eq!(
        lines.lifecycle(),
        vec![TalkLifecycleSignal::UserBreak { at: at_ms(4_321) }]
    );
    let to_kanade = lines.kanade();
    assert_eq!(to_kanade.len(), 1, "運行への要求はちょうど 1 件");
    assert!(
        matches!(
            to_kanade[0],
            KanadeMsg::UserBreak {
                scope: 1,
                talk_id: None
            }
        ),
        "押されたバルーンのスコープ番号を運ぶ"
    );

    let detected = events_named(&events, "balloon_break_detected");
    assert_eq!(detected.len(), 1, "検出の記録は 1 行: {events:?}");
    assert_eq!(detected[0].level, Level::TRACE);
    assert_eq!(detected[0].field("scope"), Some("1"));
}

/// 表示の合図の線へ送る時刻は、押下の時に注入した時計が読んだ値（結線の時の値でも前の押下の値でもない）。
#[test]
fn break_carries_the_clock_reading_at_each_press() {
    let mut lines = Lines::wired();
    assert!(lines.press(0, DoubleClick::Left, false));
    lines.now_ms.store(9_000, Ordering::SeqCst);
    assert!(lines.press(0, DoubleClick::Left, false));

    assert_eq!(
        lines.lifecycle(),
        vec![
            TalkLifecycleSignal::UserBreak { at: at_ms(4_321) },
            TalkLifecycleSignal::UserBreak { at: at_ms(9_000) },
        ]
    );
}

/// 単押しは中断にせず、検出としても記録しない。同じ窓で左ダブルクリックの検出が見えている
/// ことで、「記録が無い」が捕捉の空振りでないことを示す。
#[test]
fn single_press_sends_nothing_and_is_not_recorded_as_detected() {
    let mut lines = Lines::wired();
    let (_, events) = capture(|| {
        assert!(!lines.press(0, DoubleClick::None, false));
        assert!(lines.lifecycle().is_empty() && lines.kanade().is_empty());
        lines.press(0, DoubleClick::Left, false)
    });
    assert_eq!(events_named(&events, "balloon_break_detected").len(), 1);
}

/// 表示の側の受け手が消えていても記録し、運行への要求は送る。
#[test]
fn dropped_lifecycle_receiver_is_recorded_and_kanade_still_receives() {
    let mut lines = Lines::wired();
    lines.lifecycle_rx = None;
    let (_, events) = capture(|| lines.press(0, DoubleClick::Left, false));

    let failed = events_named(&events, "balloon_break_hide_send_failed");
    assert_eq!(failed.len(), 1, "隠す指示を渡せない旨が 1 行: {events:?}");
    assert_eq!(failed[0].level, Level::ERROR);
    assert_eq!(failed[0].field("scope"), Some("0"));
    assert_eq!(lines.kanade().len(), 1, "もう一方の送出はやめない");
}

/// 運行の側の受け手が消えていても記録し、隠す合図は送る。
#[test]
fn dropped_kanade_receiver_is_recorded_and_lifecycle_still_receives() {
    let mut lines = Lines::wired();
    lines.kanade_rx = None;
    let (_, events) = capture(|| lines.press(0, DoubleClick::Left, false));

    let failed = events_named(&events, "balloon_break_send_failed");
    assert_eq!(failed.len(), 1, "運行へ渡せない旨が 1 行: {events:?}");
    assert_eq!(failed[0].level, Level::ERROR);
    assert_eq!(failed[0].field("scope"), Some("0"));
    assert_eq!(
        lines.lifecycle(),
        vec![TalkLifecycleSignal::UserBreak { at: at_ms(4_321) }]
    );
}

/// 畳む口は「隠せ」だけを流し、運行へは何も送らない。表示の側の受け手が消えていれば記録して続ける。
#[test]
fn fold_balloons_sends_only_hide() {
    let mut lines = Lines::wired();
    fold_balloons(&lines.world, GhostSeatId::FIRST);
    assert_eq!(
        lines.lifecycle(),
        vec![TalkLifecycleSignal::UserBreak { at: at_ms(4_321) }]
    );

    lines.lifecycle_rx = None;
    let (_, events) = capture(|| fold_balloons(&lines.world, GhostSeatId::FIRST));
    let failed = events_named(&events, "balloon_fold_send_failed");
    assert_eq!(failed.len(), 1, "渡せない旨が 1 行: {events:?}");
    assert_eq!(failed[0].level, Level::ERROR);

    assert!(lines.kanade().is_empty(), "運行へは何も流れない");

    let (_, events) = capture(|| fold_balloons(&World::new(), GhostSeatId::FIRST));
    assert_eq!(events_named(&events, "balloon_fold_no_wiring").len(), 1);
}

/// 結線前の押下は記録だけして何もしない。
#[test]
fn unwired_press_is_recorded_and_does_nothing() {
    let mut world = World::new();
    let (accepted, events) = capture(|| {
        press_with_visibility(
            &mut world,
            GhostSeatId::FIRST,
            0,
            DoubleClick::Left,
            false,
            Some(true),
        )
    });

    assert!(!accepted);
    let no_wiring = events_named(&events, "balloon_break_no_wiring");
    assert_eq!(no_wiring.len(), 1, "結線前の旨が 1 行: {events:?}");
    assert_eq!(no_wiring[0].level, Level::TRACE);
    assert!(
        world.first_seat_map::<UserBreakWiring>().is_none(),
        "持ち物を勝手に作らない"
    );
}

/// 無効化の区間ではどちらの線へも送らず、退けた旨を記録する。区間を出れば同じ押下が受理に
/// なる。
#[test]
fn disabled_section_sends_nothing_until_left() {
    let mut lines = Lines::wired();
    lines.signal(NoUserBreakSignal::Enter);
    assert!(lines.flag(), "旗の読み口から区間に入ったことが読める");
    lines.kanade(); // 旗の知らせ（「旗の変化の届け」の節で見る）を捨てる

    let (accepted, events) = capture(|| lines.press(0, DoubleClick::Left, false));
    assert!(!accepted);
    assert!(lines.lifecycle().is_empty(), "隠さない");
    assert!(lines.kanade().is_empty(), "止めない");
    let rejected = events_named(&events, "balloon_break_rejected");
    assert_eq!(rejected.len(), 1, "退けた旨が 1 行: {events:?}");
    assert_eq!(rejected[0].level, Level::DEBUG);
    assert_eq!(rejected[0].field_str("reason"), Some("no_user_break"));
    assert_eq!(rejected[0].field("scope"), Some("0"));

    lines.signal(NoUserBreakSignal::Leave);
    lines.kanade(); // 旗の知らせを捨てる
    assert!(lines.press(0, DoubleClick::Left, false), "区間を出れば受理");
    assert_eq!(lines.lifecycle().len(), 1);
    assert_eq!(lines.kanade().len(), 1);
}

/// 直前の押下の記憶は読んでから今回で上書きする: 選択を確定した単押しに続く左ダブルクリックは
/// 何も送らず、その次の左ダブルクリックは受理になる。
#[test]
fn previous_press_memory_is_read_then_overwritten() {
    let mut lines = Lines::wired();
    assert!(
        !lines.press(0, DoubleClick::None, true),
        "1 打目＝選択の確定"
    );

    let (accepted, events) = capture(|| lines.press(0, DoubleClick::Left, false));
    assert!(!accepted, "選択の確定の続きの 2 打目は中断にしない");
    assert!(lines.lifecycle().is_empty() && lines.kanade().is_empty());
    let ignored = events_named(&events, "balloon_break_ignored");
    assert_eq!(ignored.len(), 1, "見送った旨が 1 行: {events:?}");
    assert_eq!(ignored[0].level, Level::DEBUG);
    assert_eq!(ignored[0].field_str("reason"), Some("selection"));

    assert!(
        lines.press(0, DoubleClick::Left, false),
        "記憶は 2 打目で上書きされているので、次の左ダブルクリックは受理"
    );
    assert_eq!(lines.lifecycle().len(), 1);
    assert_eq!(lines.kanade().len(), 1);
}

/// 話している最中の単クリックでアンカーを選ぶと、続く 2 打目（左ダブルクリック）は中断に
/// ならない。1 打目の「選択で使った」は、当たった範囲が
/// アンカーでも選択の知らせが作られることから来る。2 打目はアンカーの上のまま（範囲が残って
/// いる）でも、範囲の外（答えの台詞に替わった）でも同じ。
#[test]
fn second_click_after_selecting_an_anchor_is_not_a_break() {
    use crate::balloon::{click_selection, test_support::anchor_row};
    let rows = [anchor_row(0, 0.0, 0.0, 40.0, 10.0)];
    let on_anchor = |x: f32| {
        click_selection(true, &rows, x, 5.0, 0)
            .is_some_and(|s| s.kind == areka_emo_text::state::SpanKind::Anchor)
    };
    assert!(on_anchor(5.0) && !on_anchor(50.0), "前提: 範囲の上と外");

    for second_x in [5.0, 50.0] {
        assert_eq!(
            judge_press(
                DoubleClick::Left,
                on_anchor(second_x),
                on_anchor(5.0),
                Some(true),
                false
            ),
            PressVerdict::ConsumedBySelection
        );
        let mut lines = Lines::wired();
        assert!(!lines.press(0, DoubleClick::None, on_anchor(5.0)));
        assert!(!lines.press(0, DoubleClick::Left, on_anchor(second_x)));
        assert!(
            lines.lifecycle().is_empty() && lines.kanade().is_empty(),
            "隠さず、止めない"
        );
    }
}

/// 外側の入口は表示層へ照会した結果で判定する: 表示層に相手が居なければ、結線済みでも
/// どちらの線へも送らない。
#[test]
fn on_left_press_asks_the_presenter_and_ignores_when_no_balloon_is_shown() {
    let mut lines = Lines::wired();
    lines
        .world
        .put_first_seat_map(runtime_wiring_showing_talk(TalkId(7)));
    let (accepted, events) = capture(|| {
        on_left_press(
            &mut lines.world,
            GhostSeatId::FIRST,
            0,
            DoubleClick::Left,
            false,
        )
    });

    assert!(!accepted);
    assert!(lines.lifecycle().is_empty() && lines.kanade().is_empty());
    let ignored = events_named(&events, "balloon_break_ignored");
    assert_eq!(ignored.len(), 1, "見送った旨が 1 行: {events:?}");
    assert_eq!(ignored[0].level, Level::TRACE);
    assert_eq!(ignored[0].field_str("reason"), Some("balloon_hidden"));
}

/// 旗の取り出しは、旗が変わったときと区間外の「出る」を記録する。
#[test]
fn drain_records_flag_changes_and_leave_outside() {
    let mut lines = Lines::wired();

    // 「入る」2 回: 旗が変わるのは 1 回目だけなので記録は 1 行。
    let (_, events) = capture(|| {
        lines.flag_tx.send(NoUserBreakSignal::Enter).unwrap();
        lines.flag_tx.send(NoUserBreakSignal::Enter).unwrap();
        drain_no_user_break_signals(&mut lines.world);
    });
    let changed = events_named(&events, "no_user_break_changed");
    assert_eq!(changed.len(), 1, "変わったときだけ記録する: {events:?}");
    assert_eq!(changed[0].level, Level::DEBUG);
    assert_eq!(changed[0].field("value"), Some("true"));
    assert!(lines.flag());

    let (_, events) = capture(|| {
        lines.flag_tx.send(NoUserBreakSignal::TalkStarted).unwrap();
        lines.flag_tx.send(NoUserBreakSignal::Leave).unwrap();
        drain_no_user_break_signals(&mut lines.world);
    });
    let changed = events_named(&events, "no_user_break_changed");
    assert_eq!(changed.len(), 1, "{events:?}");
    assert_eq!(changed[0].field("value"), Some("false"));
    let outside = events_named(&events, "no_user_break_leave_outside");
    assert_eq!(outside.len(), 1, "{events:?}");
    assert_eq!(outside[0].level, Level::DEBUG);
    assert!(!lines.flag());
}

/// 結線前の取り出しは何もしない（落ちない）。
#[test]
fn drain_without_wiring_does_nothing() {
    let mut world = World::new();
    drain_no_user_break_signals(&mut world);
    assert!(world.first_seat_map::<UserBreakWiring>().is_none());
}

// ---------------------------------------------------------------- 旗の変化の届け

/// 運行への線へ届いた分のうち、中断の無効化モードの知らせだけを値で取り出す。
fn no_user_break_updates(msgs: &[KanadeMsg]) -> Vec<bool> {
    msgs.iter()
        .filter_map(|m| match m {
            KanadeMsg::ExecutionState(ExecutionStateUpdate::NoUserBreak(v)) => Some(*v),
            _ => None,
        })
        .collect()
}

/// 「入る」の後、kanade へ旗の知らせがちょうど 1 件届く。同じ巡に「入る」が重なっても 1 件。
/// 旗が変わらない巡は何も送らない。
#[test]
fn enter_sends_exactly_one_no_user_break_true_to_kanade() {
    let mut lines = Lines::wired();
    lines.flag_tx.send(NoUserBreakSignal::Enter).unwrap();
    lines.flag_tx.send(NoUserBreakSignal::Enter).unwrap();
    drain_no_user_break_signals(&mut lines.world);

    let msgs = lines.kanade();
    assert_eq!(msgs.len(), 1, "知らせはちょうど 1 件");
    assert_eq!(no_user_break_updates(&msgs), vec![true]);

    drain_no_user_break_signals(&mut lines.world);
    lines.signal(NoUserBreakSignal::Enter);
    assert!(lines.kanade().is_empty(), "旗が変わらなければ送らない");
}

/// 同じ巡に「入る」とトークの終わりが届けば、畳んだ後の旗は最後に送った値と同じなので
/// 何も送らない（全件畳んでから比べる）。
#[test]
fn enter_and_talk_ended_in_the_same_drain_send_nothing() {
    let mut lines = Lines::wired();
    lines.flag_tx.send(NoUserBreakSignal::Enter).unwrap();
    lines.flag_tx.send(NoUserBreakSignal::TalkEnded).unwrap();
    drain_no_user_break_signals(&mut lines.world);

    assert!(lines.kanade().is_empty(), "途中の値は送らない");
    assert!(!lines.flag());
}

/// `\![leave,nouserbreakmode]` を書かずにトークが終わっても、旗が下りたことが kanade へ届く。
#[test]
fn talk_ended_without_leave_sends_false_after_true() {
    let mut lines = Lines::wired();
    lines.signal(NoUserBreakSignal::Enter);
    assert_eq!(no_user_break_updates(&lines.kanade()), vec![true]);

    lines.signal(NoUserBreakSignal::TalkEnded);
    let msgs = lines.kanade();
    assert_eq!(msgs.len(), 1, "知らせはちょうど 1 件");
    assert_eq!(no_user_break_updates(&msgs), vec![false]);
}

/// kanade の受け手が消えていれば error を 1 行記録し、最後に送った値は更新しない。
/// 合図の届かない巡では送り直さない（記録が毎巡積もらない）。
#[test]
fn dropped_kanade_receiver_records_one_error_and_keeps_the_last_sent_value() {
    let mut lines = Lines::wired();
    lines.kanade_rx = None;
    let (_, events) = capture(|| {
        lines.signal(NoUserBreakSignal::Enter);
        drain_no_user_break_signals(&mut lines.world);
    });

    let failed = events_named(&events, "no_user_break_send_failed");
    assert_eq!(failed.len(), 1, "渡せない旨が 1 行: {events:?}");
    assert_eq!(failed[0].level, Level::ERROR);
    assert_eq!(failed[0].field("value"), Some("true"));
    let wiring = lines
        .world
        .first_seat_map::<UserBreakWiring>()
        .expect("結線済み");
    assert!(wiring.no_user_break, "旗そのものは上がっている");
    assert!(
        !wiring.reported_no_user_break,
        "送れなかった値は最後に送った値にしない"
    );
}

// ---------------------------------------------------------------- 結線と取り出しの登録順

/// 押下ハンドラの代役。バルーンが出ているものとして、届いた押下を入口の本体へそのまま渡す
/// （本物のバルーン窓のハンドラは GPU 無しでは可視のバルーンを作れず、受理まで進めない）。
fn press_on_visible_balloon(
    world: &mut World,
    _sender: Entity,
    _entity: Entity,
    ev: &Phase<PointerState>,
) -> bool {
    let Phase::Bubble(state) = ev else {
        return false;
    };
    press_with_visibility(
        world,
        GhostSeatId::FIRST,
        0,
        state.double_click,
        false,
        Some(true),
    )
}

/// 左ダブルクリックの押下 1 回ぶんの入力（ポインタの配送が 1 巡で消費する）。
fn left_double_click() -> PointerState {
    PointerState {
        left_down: true,
        double_click: DoubleClick::Left,
        ..Default::default()
    }
}

/// 入力の段の順序の表に「旗の取り出し → ポインタの配送」の順序指定が載っているか。
///
/// 走らせた結果だけでは、順序指定を外しても実行器がたまたま同じ順に並べれば通ってしまう。
/// そこで指定そのものを表から読む。系は自分の関数の型を名前とする集合に属するので、
/// 「取り出しの集合に属する系」から「配送の集合」へ向かう辺を探す（系を実行器へ移す初回の
/// 走行より前に呼ぶこと）。
fn drain_is_ordered_before_dispatch(world: &World) -> bool {
    let schedules = world.resource::<Schedules>();
    let graph = schedules.get(Input).expect("入力の段は在る").graph();
    let set_of = |set: InternedSystemSet| graph.system_sets.get_key(set).map(NodeId::Set);
    let (Some(drain), Some(dispatch)) = (
        set_of(drain_no_user_break_signals.into_system_set().intern()),
        set_of(dispatch_pointer_events.into_system_set().intern()),
    ) else {
        return false;
    };
    graph.systems.iter().any(|(key, ..)| {
        let system = NodeId::System(key);
        graph.hierarchy().graph().contains_edge(drain, system)
            && graph.dependency().graph().contains_edge(system, dispatch)
    })
}

/// 旗の取り出しは、同じ巡のポインタの配送より前に走る: 押下と同じ巡に届いた「入る」で
/// その押下が退けられ、押下と同じ巡に届いた「出る」でその押下が受理になる。
///
/// 入力の段は wintf が組んだ本物（`EcsWorld::new` がポインタの配送を登録済み）で、そこへ結線
/// `wire_user_break` が持ち物を入れ、登録 `register_user_break_drain` が取り出しを足す。登録を「配送の後」へ変えると、1 巡目の押下は旗が
/// 上がる前に判定されて受理になり、ここが赤になる。順序指定を外しただけのときは走行の結果が
/// 変わらないことがあるので、指定そのものを先に確かめる。
#[test]
fn signal_arriving_in_the_same_round_is_drained_before_the_press_is_judged() {
    let (flag_tx, flag_rx) = mpsc::channel();
    let (lifecycle_tx, lifecycle_rx) = mpsc::channel();
    let (kanade_tx, kanade_rx) = mpsc::channel();
    let mut ecs = EcsWorld::new();
    let world = ecs.world_mut();
    wire_user_break(world, flag_rx, lifecycle_tx, kanade_tx, zero_clock());
    crate::seat_route::bind_pending_input(world, areka_placement::seat::GhostSeatId::FIRST);
    register_user_break_drain(world);
    let window = world.spawn(OnPointerPressed(press_on_visible_balloon)).id();
    assert!(
        drain_is_ordered_before_dispatch(world),
        "取り出しに「ポインタの配送より前」の順序指定が付いている"
    );

    // 1 巡目: 「入る」と押下が同じ巡に届く → 退ける。退けた記録が、押下が判定まで届いた証拠。
    flag_tx.send(NoUserBreakSignal::Enter).unwrap();
    world.entity_mut(window).insert(left_double_click());
    let (_, events) = capture(|| world.run_schedule(Input));
    assert_eq!(
        events_named(&events, "balloon_break_rejected").len(),
        1,
        "同じ巡の「入る」が押下の判定に効く: {events:?}"
    );
    assert!(lifecycle_rx.try_recv().is_err(), "隠さない");
    assert!(
        !kanade_rx
            .try_iter()
            .any(|m| matches!(m, KanadeMsg::UserBreak { .. })),
        "止めない（旗の知らせは別のテストで見る）"
    );

    flag_tx.send(NoUserBreakSignal::Leave).unwrap();
    world.entity_mut(window).insert(left_double_click());
    world.run_schedule(Input);
    assert_eq!(
        lifecycle_rx.try_iter().collect::<Vec<_>>(),
        vec![TalkLifecycleSignal::UserBreak {
            at: TimePoint::ZERO
        }]
    );
    assert_eq!(
        kanade_rx
            .try_iter()
            .filter(|m| matches!(m, KanadeMsg::UserBreak { .. }))
            .count(),
        1,
        "止める要求はちょうど 1 件"
    );
}

// ---------------------------------------------------------------- 登録と受信端

/// 入力の段に載っている系の数（段がまだ無ければ 0）。
fn input_systems_len(world: &World) -> usize {
    world
        .resource::<Schedules>()
        .get(Input)
        .map_or(0, |input| input.systems_len())
}

/// 登録専用の関数は単独で呼べ、入力の段へ旗の取り出しをちょうど 1 つ足す（持ち物は置かない）。
#[test]
fn register_user_break_drain_alone_adds_one_system_to_the_input_schedule() {
    let mut world = World::new();
    world.init_resource::<Schedules>();

    register_user_break_drain(&mut world);

    assert_eq!(input_systems_len(&world), 1, "取り出しの 1 本だけが載る");
    assert!(
        world.first_seat_map::<UserBreakWiring>().is_none(),
        "登録は持ち物を置かない"
    );
}

/// 結線は持ち物を置くだけで、系は登録しない（登録は `register_user_break_drain`）。
#[test]
fn wire_user_break_inserts_the_wiring_without_registering() {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    let (_flag_tx, flag_rx) = mpsc::channel();
    let (lifecycle_tx, _lifecycle_rx) = mpsc::channel();
    let (kanade_tx, _kanade_rx) = mpsc::channel();

    wire_user_break(&mut world, flag_rx, lifecycle_tx, kanade_tx, zero_clock());
    crate::seat_route::bind_pending_input(&mut world, areka_placement::seat::GhostSeatId::FIRST);

    assert_eq!(input_systems_len(&world), 0, "結線は系を登録しない");
    assert!(
        world.first_seat_map::<UserBreakWiring>().is_some(),
        "結線は持ち物を置く"
    );
}

/// 旗の受信端は、送出端が生きていれば未読の値が残っていても「つながっている」。
#[test]
fn flag_source_connected_is_true_while_the_sender_lives_even_with_an_unread_value() {
    let (flag_tx, flag_rx) = mpsc::channel();
    let (lifecycle_tx, _lifecycle_rx) = mpsc::channel();
    let (kanade_tx, _kanade_rx) = mpsc::channel();
    let mut wiring = UserBreakWiring::new(flag_rx, lifecycle_tx, kanade_tx, zero_clock());
    flag_tx.send(NoUserBreakSignal::Enter).unwrap();

    assert!(wiring.flag_source_connected(), "送出端が生きている");
}

/// 旗の受信端は、送出端が落ちていれば未読の値が残っていても「古い」（1 度の `try_recv` が
/// `Ok` を返しても生きているとは言わない）。
#[test]
fn flag_source_connected_is_false_after_the_sender_drops_even_with_an_unread_value() {
    let (flag_tx, flag_rx) = mpsc::channel();
    let (lifecycle_tx, _lifecycle_rx) = mpsc::channel();
    let (kanade_tx, _kanade_rx) = mpsc::channel();
    let mut wiring = UserBreakWiring::new(flag_rx, lifecycle_tx, kanade_tx, zero_clock());
    flag_tx.send(NoUserBreakSignal::Enter).unwrap();
    drop(flag_tx);

    assert!(!wiring.flag_source_connected(), "送出端は落ちている");
}

// ---------------------------------------------------------------- 話している最中か・箱での中断

impl Lines {
    fn talking(&self) -> bool {
        self.world
            .first_seat_map::<UserBreakWiring>()
            .expect("結線済み")
            .talking()
    }

    /// 箱の上の押下 1 回（シェルの窓のハンドラの代役）。
    fn press_box(&mut self, scope: usize, double_click: DoubleClick) -> BoxPressVerdict {
        on_box_press(
            &mut self.world,
            GhostSeatId::FIRST,
            scope,
            double_click,
            false,
        )
    }
}

/// 台詞の始まりで真・終わりで偽。中断を禁じる区間の出入りは旗を動かさない。
#[test]
fn talk_signals_flip_the_talking_flag() {
    let mut lines = Lines::wired();
    assert!(!lines.talking(), "話していない状態から始まる");
    lines.signal(NoUserBreakSignal::TalkStarted);
    assert!(lines.talking(), "台詞の始まりで真");
    lines.signal(NoUserBreakSignal::Enter);
    lines.signal(NoUserBreakSignal::Leave);
    assert!(lines.talking(), "区間の出入りは最中のまま");
    lines.signal(NoUserBreakSignal::TalkEnded);
    assert!(!lines.talking(), "台詞の終わりで偽");
}

/// 話している最中の箱の左ダブルクリックは、普通のバルーンの窓の左ダブルクリックと同じ
/// 送り出し（「隠せ」→「止めろ」が 1 件ずつ）になる。
#[test]
fn box_break_dispatches_the_same_as_the_balloon_double_click() {
    let mut balloon = Lines::wired();
    assert!(balloon.press(1, DoubleClick::Left, false));
    let balloon_lifecycle = balloon.lifecycle();
    let balloon_kanade = balloon.kanade();

    let mut lines = Lines::wired();
    lines.signal(NoUserBreakSignal::TalkStarted);
    lines.kanade(); // 旗の知らせがあれば捨てる
    assert_eq!(
        lines.press_box(1, DoubleClick::Left),
        BoxPressVerdict::Break
    );

    assert_eq!(lines.lifecycle(), balloon_lifecycle);
    let to_kanade = lines.kanade();
    assert!(
        matches!(
            (&to_kanade[..], &balloon_kanade[..]),
            (
                [KanadeMsg::UserBreak {
                    scope: 1,
                    talk_id: None
                }],
                [KanadeMsg::UserBreak {
                    scope: 1,
                    talk_id: None
                }]
            )
        ),
        "どちらも押されたスコープの止める要求がちょうど 1 件"
    );
}

/// 話していないあいだの箱の左ダブルクリックはシェルへの操作で、何も送らない。
#[test]
fn box_double_click_while_not_talking_is_a_shell_op() {
    let mut lines = Lines::wired();
    assert_eq!(
        lines.press_box(0, DoubleClick::Left),
        BoxPressVerdict::ShellOp
    );
    assert!(lines.lifecycle().is_empty() && lines.kanade().is_empty());
}

/// 中断を禁じる区間では何も送らず、debug を 1 行だけ残す。
#[test]
fn box_break_in_the_no_break_section_sends_nothing_and_logs_one_debug_line() {
    let mut lines = Lines::wired();
    lines.signal(NoUserBreakSignal::TalkStarted);
    lines.signal(NoUserBreakSignal::Enter);
    lines.kanade(); // 旗の知らせを捨てる

    let (verdict, events) = capture(|| lines.press_box(2, DoubleClick::Left));
    assert_eq!(verdict, BoxPressVerdict::Disabled);
    assert!(lines.lifecycle().is_empty(), "隠さない");
    assert!(lines.kanade().is_empty(), "止めない");
    let debug: Vec<_> = events.iter().filter(|e| e.level == Level::DEBUG).collect();
    assert_eq!(debug.len(), 1, "debug は 1 行: {events:?}");
    assert_eq!(debug[0].field_str("event"), Some("box_break_rejected"));
    assert_eq!(debug[0].field_str("reason"), Some("no_user_break"));
    assert_eq!(debug[0].field("scope"), Some("2"));
}

// ---------------------------------------------------------------- 運ぶトークの番号

/// 可視のバルーンの中断と箱の中断のどちらも、表示の側が見せている番号を kanade へ運ぶ。
#[test]
fn both_break_entries_carry_the_shown_talk_id() {
    let mut balloon = Lines::wired();
    balloon
        .world
        .put_first_seat_map(runtime_wiring_showing_talk(TalkId(7)));
    assert!(balloon.press(1, DoubleClick::Left, false));

    let mut shell_box = Lines::wired();
    shell_box
        .world
        .put_first_seat_map(runtime_wiring_showing_talk(TalkId(7)));
    shell_box.signal(NoUserBreakSignal::TalkStarted);
    shell_box.kanade(); // 旗の知らせがあれば捨てる
    assert_eq!(
        shell_box.press_box(1, DoubleClick::Left),
        BoxPressVerdict::Break
    );

    for (entry, to_kanade) in [("balloon", balloon.kanade()), ("box", shell_box.kanade())] {
        assert!(
            matches!(
                to_kanade.as_slice(),
                [KanadeMsg::UserBreak {
                    scope: 1,
                    talk_id: Some(TalkId(7))
                }]
            ),
            "{entry} の入口が見せている番号を運ぶ（届いた数 {}）",
            to_kanade.len()
        );
    }
}
