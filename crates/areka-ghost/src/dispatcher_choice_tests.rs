use super::*;
use crate::test_log_capture::{assert_logged_event, capture};
use crate::test_support::{run_bounded, test_system_vars};
use areka_sakura::contract::TalkEndReason;
use dola::time::testing::at_ms;
use std::sync::mpsc;
use std::time::Duration;
use tracing::Level;

// ── 選択系 3 アームの受け渡し ──
//
// - 同期 state の檻（[`state_fixture`]）: [`DispatcherState::handle`] をテストスレッド上で直接駆動する。
//   再生も同じスレッドで進むので、受け手に着いた合図と、再生が inbox へ入れた知らせをその場で見る。
//   棄却・防御アームのログは [`capture`](crate::test_log_capture::capture) で見る。捕捉窓は
//   呼出スレッド局所で actor スレッドのログは載らないので、ログの語彙はこの段でしか固定できない。
// - actor e2e の檻（[`spawn_dispatcher`]）: スレッドと inbox を通した往復（選択待ち成立通知の
//   表示の終わり・解決による再開・Close funnel の中断 ACK 帰還）を固定する。

/// 同期駆動用の dispatcher 状態の fixture。
pub(super) struct StateFixture {
    pub(super) state: DispatcherState,
    pub(super) kanade_rx: mpsc::Receiver<KanadeMsg>,
    /// dispatcher 自身の inbox 受信端（再生の知らせが入る・保持しないと送出が切断される）。
    pub(super) _self_rx: mpsc::Receiver<DispatcherMsg>,
}

pub(super) fn state_fixture() -> StateFixture {
    let (kanade_tx, kanade_rx) = mpsc::channel::<KanadeMsg>();
    let (self_tx, _self_rx) = mpsc::channel::<DispatcherMsg>();
    StateFixture {
        state: DispatcherState {
            active: None,
            playback: new_playback(&self_tx),
            running: BTreeSet::new(),
            inbox: self_tx,
            hold: TalkHold::new(None),
            wait_kept: None,
            kanade: kanade_tx,
            sinks: Vec::new(),
            parallel_sinks: Vec::new(),
            system_vars: test_system_vars(),
            strict: None,
        },
        kanade_rx,
        _self_rx,
    }
}

impl StateFixture {
    /// 1 メッセージを同期処理する。選択系 3 アームは（`Tick`/`Done` と同じく）dispatcher を
    /// 停止させないので、`Continue` であることを毎回固定する（停止経路は `Close` だけ）。
    pub(super) fn feed(&mut self, msg: DispatcherMsg) {
        assert_eq!(
            self.state.handle(msg),
            ControlFlow::Continue(()),
            "選択系・Tick・Done の各アームは dispatcher を停止させない（停止経路は Close のみ）"
        );
    }

    /// トークを始める。
    pub(super) fn start(&mut self, talk_id: TalkId, script: &str) {
        self.feed(DispatcherMsg::Start(StartTalk::new(talk_id, script)));
    }

    /// 再生が inbox へ入れた次の完了を取り出す（選択待ちの知らせは読み飛ばす）。
    pub(super) fn own_done(&self) -> Option<TalkDone> {
        self._self_rx.try_iter().find_map(|msg| match msg {
            DispatcherMsg::Done(done) => Some(done),
            _ => None,
        })
    }
}

/// dispatcher へ `Close` を送り、有界の時間で join する（dispatcher のテストで共有）。
pub(super) fn close_and_join(tx: &mpsc::Sender<DispatcherMsg>, handle: ActorHandle) {
    tx.send(DispatcherMsg::Close).expect("send Close");
    run_bounded(
        "dispatcher join after Close",
        Duration::from_secs(5),
        move || {
            handle
                .join()
                .expect("dispatcher terminates normally after Close");
        },
    );
}

/// 実 talk の選択待ち台本（sakura drive.rs の MENU_SCRIPT と同じ）。
///
/// 占有 horizon は 0.35（Choice と Barrier が 0.35 にあり、barrier が最終 horizon 要素の menu ケース）。
pub(super) const MENU_SCRIPT: &str = r"\s[10]hello\_w[100]\q[選択A,targetA]\e";

/// [`MENU_SCRIPT`] のトークを、選択待ちに入るところまで進める（最初の刻みは 7_000）。
fn waiting_menu(talk_id: TalkId) -> StateFixture {
    let mut fx = state_fixture();
    fx.start(talk_id, MENU_SCRIPT);
    fx.feed(DispatcherMsg::Tick { now: at_ms(7_000) });
    fx.feed(DispatcherMsg::Tick { now: at_ms(7_500) });
    assert!(
        matches!(fx._self_rx.try_recv(), Ok(DispatcherMsg::ChoiceWaiting(w)) if w.talk_id == talk_id),
        "前提: 選択待ちに入っている"
    );
    fx
}

/// 現行 slot と `talk_id` が一致する `ResolveChoice` は、選択肢 ID を変えずに再生へ渡り、次の刻みを
/// 待たずに区切りを解く。slot は動かない。kanade へは何も出さない。
#[test]
fn resolve_choice_resumes_matching_talk_without_touching_slot() {
    let talk_id = TalkId(901);
    let mut fx = waiting_menu(talk_id);

    fx.feed(DispatcherMsg::ResolveChoice {
        talk_id,
        id: "targetA".to_string(),
    });

    let done = fx.own_done().expect("区切りが解けてトークが終わる");
    assert_eq!((done.talk_id, done.reason), (talk_id, TalkEndReason::Ended));
    assert_eq!(
        fx.state.active,
        Some(talk_id),
        "解決で slot は解放されない（解放は完了の通知の役目）"
    );
    assert!(
        fx.kanade_rx.try_recv().is_err(),
        "解決は kanade へ何も送らない（完了通知は再生が出す TalkDone が運ぶ）"
    );
}

/// `talk_id` が現行 slot と一致しない／slot が空の `ResolveChoice` は再生へ渡さず、
/// `resolve_choice_stale`（info）で記録して棄却される。
#[test]
fn resolve_choice_with_mismatched_or_empty_slot_is_discarded_as_stale() {
    let mut fx = waiting_menu(TalkId(902));

    // 旧 talk 宛の遅れた指示。
    let events = capture(|| {
        fx.feed(DispatcherMsg::ResolveChoice {
            talk_id: TalkId(999),
            id: "targetA".to_string(),
        });
    });
    assert_logged_event(
        &events,
        Level::INFO,
        "areka_ghost::dispatcher",
        "resolve_choice_stale",
    );
    assert_eq!(
        fx.own_done(),
        None,
        "不一致 ResolveChoice は選択待ちを解かない"
    );
    assert_eq!(
        fx.state.active,
        Some(TalkId(902)),
        "stale 棄却は現行 slot を乱さない"
    );

    // talk 終了後の遅れた指示。
    fx.state.active = None;
    let events = capture(|| {
        fx.feed(DispatcherMsg::ResolveChoice {
            talk_id: TalkId(902),
            id: "targetA".to_string(),
        });
    });
    assert_logged_event(
        &events,
        Level::INFO,
        "areka_ghost::dispatcher",
        "resolve_choice_stale",
    );
    assert!(
        fx.kanade_rx.try_recv().is_err(),
        "stale 棄却は kanade へ何も送らない"
    );
}

/// トークが自分で終わり、その完了を dispatcher が捌く前に着いた選択・中断・区切りの解きは、
/// `debug` で記録して捨てる。slot は保ち、後で捌く完了が kanade へ届く。
#[test]
fn orders_between_the_talk_end_and_its_done_are_recorded_at_debug_and_keep_the_slot() {
    let talk_id = TalkId(903);
    let mut fx = state_fixture();
    fx.start(talk_id, r"\s[1]\e");
    fx.feed(DispatcherMsg::Tick { now: at_ms(0) });
    let done = fx.own_done().expect("トークは最初の刻みで終わる");

    for order in [
        DispatcherMsg::ResolveChoice {
            talk_id,
            id: "targetA".to_string(),
        },
        DispatcherMsg::CancelChoice { talk_id },
        DispatcherMsg::ReleaseWait {
            flow: FlowId::Main(talk_id),
            at: at_ms(0),
        },
    ] {
        let events = capture(|| fx.feed(order));
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0].level, Level::DEBUG, "{events:?}");
        assert_eq!(fx.state.active, Some(talk_id));
    }

    assert_eq!(fx.own_done(), None, "完了は 1 回だけ");
    fx.feed(DispatcherMsg::Done(done));
    assert!(matches!(
        fx.kanade_rx.try_recv(),
        Ok(KanadeMsg::TalkDone(got)) if got == done
    ));
    assert_eq!(fx.state.active, None);
}

/// 一致する `CancelChoice` は再生を閉じるだけで、slot を保つ。
/// そのため再生が返す `TalkDone{Interrupted}` は `on_done` の一致判定を通り kanade へ届く。
///
/// `close_active_if_any`（slot の先行解放）を使う実装なら、閉じた直後に slot が
/// `None` になって後続の assert が落ち、続く `Done` も stale として棄却される。
#[test]
fn cancel_choice_closes_playback_and_keeps_slot_so_talkdone_reaches_kanade() {
    let talk_id = TalkId(904);
    let mut fx = waiting_menu(talk_id);

    fx.feed(DispatcherMsg::CancelChoice { talk_id });

    let done = fx.own_done().expect("閉じた再生は中断の完了を返す");
    assert_eq!(
        (done.talk_id, done.reason),
        (talk_id, TalkEndReason::Interrupted)
    );
    assert_eq!(
        fx.state.active,
        Some(talk_id),
        "閉じるだけで slot は維持される（close_active_if_any を使っていない直接証跡）"
    );

    // slot が保たれているので一致判定を通る。
    fx.feed(DispatcherMsg::Done(done));
    match fx
        .kanade_rx
        .try_recv()
        .expect("解除後の TalkDone{Interrupted} は kanade へ届くべき（DD-11）")
    {
        KanadeMsg::TalkDone(done) => {
            assert_eq!(done.talk_id, talk_id);
            assert_eq!(done.reason, TalkEndReason::Interrupted);
        }
        _ => unreachable!("dispatcher only forwards KanadeMsg::TalkDone"),
    }
    assert_eq!(
        fx.state.active, None,
        "完了通知の転送で slot が解放される（既存 on_done の規律）"
    );
}

/// `talk_id` 不一致／slot 空の `CancelChoice` は再生を閉じず、`cancel_choice_stale`（info）で
/// 記録して棄却される（現行 talk を巻き添えにしない）。
#[test]
fn cancel_choice_with_mismatched_or_empty_slot_is_discarded_as_stale() {
    let mut fx = waiting_menu(TalkId(905));

    let events = capture(|| {
        fx.feed(DispatcherMsg::CancelChoice {
            talk_id: TalkId(999),
        });
    });
    assert_logged_event(
        &events,
        Level::INFO,
        "areka_ghost::dispatcher",
        "cancel_choice_stale",
    );
    assert_eq!(
        fx.own_done(),
        None,
        "不一致 CancelChoice は現行 talk を閉じない（巻き添え終了させない）"
    );
    assert_eq!(
        fx.state.active,
        Some(TalkId(905)),
        "stale 棄却は現行 slot を乱さない"
    );

    fx.state.active = None;
    let events = capture(|| {
        fx.feed(DispatcherMsg::CancelChoice {
            talk_id: TalkId(905),
        });
    });
    assert_logged_event(
        &events,
        Level::INFO,
        "areka_ghost::dispatcher",
        "cancel_choice_stale",
    );
    assert!(
        fx.kanade_rx.try_recv().is_err(),
        "stale 棄却は kanade へ何も送らない"
    );
}
