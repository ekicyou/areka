use super::test_support::*;
use super::*;
use crate::compile::compile;
use crate::contract::{CueCommand, TalkId};
use crate::duration::text_playback_duration;
use dola::TimePoint;
use dola::time::testing::{at_ms, ms};
use std::sync::mpsc;
use std::time::Duration;

/// 空発火列（空 script）の talk は時間軸駆動せず、Tick を一切送らなくても
/// コンパイル結果の終端理由（空 script＝`Ended`）を伴う `TalkDone` を**即座に**返す。
/// `talk_id` は起動要求のものがエコーされる。
#[test]
fn empty_script_talk_returns_talkdone_immediately_without_tick() {
    let (done_tx, done_rx) = mpsc::channel::<TalkNotice>();
    let talk_id = TalkId(7);
    let start = StartTalk::new(talk_id, String::new());

    let sink = RecordingSink::new();
    let records = sink.records();

    let handle = spawn_talk(
        start,
        done_tx,
        one_sink(sink),
        SystemVarSnapshot::default(),
        None,
    );

    let done = recv_done(&done_rx, Duration::from_secs(5))
        .expect("空 script の talk は即座に TalkDone を返すべき");

    assert_eq!(done.talk_id, talk_id, "talk_id がエコーされること");
    assert_eq!(done.reason, TalkEndReason::Ended, "空 script は Ended");

    assert!(
        records.lock().unwrap().is_empty(),
        "空 sheet では発火が無いこと"
    );
    handle.actor.join().expect("body は正常終了する");
}

/// **`Start` の二重受領が無視される**ことを検証する（プロトコルガード・`on_start`）。
/// 1 本目（script A）で spawn 後、別 script の 2 本目 `Start`(B) を送っても A のみ再生される。
#[test]
fn duplicate_start_is_ignored_and_first_talk_plays_unchanged() {
    let (done_a_tx, done_a_rx) = mpsc::channel::<TalkNotice>();
    let id_a = TalkId(11);
    let start_a = StartTalk::new(id_a, r"\s[10]hello\_w[100]world\e".to_string());
    let sink = RecordingSink::new();
    let records = sink.records();
    let handle = spawn_talk(
        start_a,
        done_a_tx,
        one_sink(sink),
        SystemVarSnapshot::default(),
        None,
    );

    // 2 本目 Start(B)（別 script）を inbox へ。自己投函の Start(A) の後に処理され、無視される。
    let id_b = TalkId(99);
    let start_b = StartTalk::new(id_b, r"\s[77]DIFFERENT\e".to_string());
    handle
        .inbox
        .send(SakuraMsg::Start(start_b))
        .expect("2 本目 Start(B) 投函");

    // A を駆動して自然終端（world 再生完了 horizon=600ms を跨ぐ Tick(at_ms(1000)) まで）。
    handle.inbox.send(SakuraMsg::Tick(at_ms(0))).unwrap();
    handle.inbox.send(SakuraMsg::Tick(at_ms(1000))).unwrap();
    let done = recv_done(&done_a_rx, Duration::from_secs(5)).expect("A の TalkDone");
    assert_eq!(
        done.talk_id, id_a,
        "終端は A の talk_id（B に乗っ取られない）"
    );
    assert_eq!(done.reason, TalkEndReason::Ended);
    handle.actor.join().expect("body は正常終了する");

    assert_eq!(
        commands(&records),
        vec![
            CueCommand::ClearAll,
            CueCommand::Emote { key: "10".into() },
            CueCommand::Text("hello".into()),
            CueCommand::Wait,
            CueCommand::Text("world".into()),
        ],
        "A の内容のみが broadcast される（B の DIFFERENT/Emote{{77}} は不在）"
    );
}

/// **終端時に done 受信端が drop 済みでも body が panic せず clean exit する**。
/// 駆動前に `done_rx` を drop → 自然終端で `done.send` が `Err` になるが `error!` の上で `Break`。
/// 発火自体は正常（done drop は終端信号にのみ影響し broadcast には影響しない）。
#[test]
fn dropped_done_receiver_at_terminal_exits_cleanly_without_panic() {
    let (done_tx, done_rx) = mpsc::channel::<TalkNotice>();
    let start = StartTalk::new(TalkId(4), r"\s[10]hello\_w[100]world\e".to_string());
    let sink = RecordingSink::new();
    let records = sink.records();
    let handle = spawn_talk(
        start,
        done_tx,
        one_sink(sink),
        SystemVarSnapshot::default(),
        None,
    );

    drop(done_rx); // 終端 TalkDone 送出前に受信端を drop（送出は Err になる）。
    handle.inbox.send(SakuraMsg::Tick(at_ms(0))).unwrap();
    handle.inbox.send(SakuraMsg::Tick(at_ms(1000))).unwrap();

    handle
        .actor
        .join()
        .expect("done 受信端 drop でも body は panic せず正常終了する");

    assert_eq!(
        records.lock().unwrap().len(),
        5,
        "done drop は broadcast に影響しない（5 cue 配送済み）"
    );
}

/// M-boot 外タグのみで発火列が空になる script は空 sheet へコンパイルされ、Tick を要さずに
/// 末尾到達の `Ended` を伴う `TalkDone` を即座に返す（リテラル空 script とは別経路）。
#[test]
fn ignored_tags_only_script_ends_immediately_with_ended_and_no_firing() {
    let (done_tx, done_rx) = mpsc::channel::<TalkNotice>();
    let talk_id = TalkId(55);
    // 無 cue フィラーには `\0` を用いる。parser は `\0` を正典スコープタグ `SpeakerScope{n:0}` へ
    // 写像し、compile は `SpeakerScope{n}` を「scope 状態更新のみ・cue 非発行」で扱う
    // （`compile.rs` の SpeakerScope アーム）。ゆえに内容 cue は皆無で empty-sheet 即時 TalkDone
    // 経路になる。
    let start = StartTalk::new(talk_id, r"\0".to_string());
    let sink = RecordingSink::new();
    let records = sink.records();

    let handle = spawn_talk(
        start,
        done_tx,
        one_sink(sink),
        SystemVarSnapshot::default(),
        None,
    );
    let done = recv_done(&done_rx, Duration::from_secs(5))
        .expect("無視タグのみの script も空 sheet 経路で即座に TalkDone を返すべき");

    assert_eq!(done.talk_id, talk_id, "talk_id エコー（R1.3）");
    assert_eq!(
        done.reason,
        TalkEndReason::Ended,
        "終端命令のない無視タグのみ script は末尾到達で Ended（R1.4）"
    );
    assert!(
        records.lock().unwrap().is_empty(),
        "無視タグは発火を生成しない"
    );
    handle.actor.join().expect("body は正常終了する");
}

/// 先行 cue のない `\-`（quit 相当のみ）の script は空 sheet＋`end=Quit` へコンパイルされ、Tick を
/// 要さずに **`Quit`（`Ended` ではない）** を伴う `TalkDone` を即座に返す（空 sheet 経路の弁別）。
#[test]
fn quit_only_script_ends_immediately_with_quit_not_ended() {
    let (done_tx, done_rx) = mpsc::channel::<TalkNotice>();
    let talk_id = TalkId(56);
    // `\-` の先行フィラーには `\0` を用いる。parser は `\0` を `SpeakerScope{n:0}` へ写像し、
    // compile はそれを scope 状態更新のみ（cue 非発行）で扱う。ゆえに先行内容 cue のない `\-` の
    // empty-sheet＋Quit 経路になる（`\-` が Quit で切詰め＝空 sheet＋end=Quit）。
    let start = StartTalk::new(talk_id, r"\0\-".to_string());
    let sink = RecordingSink::new();
    let records = sink.records();

    let handle = spawn_talk(
        start,
        done_tx,
        one_sink(sink),
        SystemVarSnapshot::default(),
        None,
    );
    let done = recv_done(&done_rx, Duration::from_secs(5))
        .expect("quit 相当のみの script も空 sheet 経路で即座に TalkDone を返すべき");

    assert_eq!(done.talk_id, talk_id, "talk_id エコー（R1.3）");
    assert_eq!(
        done.reason,
        TalkEndReason::Quit,
        "先行 cue のない `\\-` は空 sheet＋Quit（Ended を固定送出してはならない・R6.2）"
    );
    assert_ne!(
        done.reason,
        TalkEndReason::Ended,
        "空 sheet 経路で Ended を固定送出していない"
    );
    assert!(
        records.lock().unwrap().is_empty(),
        "quit 相当のみでは発火が無い"
    );
    handle.actor.join().expect("body は正常終了する");
}

/// 再生途中の中断（Close）で `TalkDone{Interrupted}` がちょうど 1 回返り、未発火分が sink に
/// 届かないこと。`\s[10]hello\_w[500]world\e`（world は \_w[500] 後）を
/// 先頭群だけ発火させたところで Close。world（at=750ms）は未発火＝以降届いてはならない。
#[test]
fn mid_playback_close_returns_interrupted_once_and_drops_unfired_cues() {
    let (done_tx, done_rx) = mpsc::channel::<TalkNotice>();
    let talk_id = TalkId(101);
    let start = StartTalk::new(talk_id, r"\s[10]hello\_w[500]world\e".to_string());
    let sink = RecordingSink::new();
    let records = sink.records();

    let handle = spawn_talk(
        start,
        done_tx,
        one_sink(sink),
        SystemVarSnapshot::default(),
        None,
    );

    // 初回 Tick(at_ms(0)) 刻印＋at=0ms 群を発火（world は at=750ms・未達）。
    handle
        .inbox
        .send(SakuraMsg::Tick(at_ms(0)))
        .expect("Tick(at_ms(0)) 投函");
    handle.inbox.send(SakuraMsg::Close).expect("Close 投函");

    let done = recv_done(&done_rx, Duration::from_secs(5))
        .expect("中断で TalkDone{Interrupted} が返るべき");
    assert_eq!(done.talk_id, talk_id, "talk_id エコー（R6.6）");
    assert_eq!(
        done.reason,
        TalkEndReason::Interrupted,
        "中断の終端理由は Interrupted（R7.4）"
    );
    handle.actor.join().expect("body は Break 後に正常終了する");

    // at=0ms 群のみ届き（ClearAll/Emote/hello）、未発火分（world@750ms）は届いていない。
    assert_eq!(
        commands(&records),
        vec![
            CueCommand::ClearAll,
            CueCommand::Emote { key: "10".into() },
            CueCommand::Text("hello".into()),
        ],
        "中断前に届いたのは ClearAll/Emote/hello のみ（world は未発火＝破棄・R7.2）"
    );
}

/// **中断の完了通知が「終了の予約」を運ぶ**。
///
/// `fn on_close` は再生中の状態（`Armed`／`Driving`）が持ち回っている終わり方を読み、
/// それが `TalkEndReason::Quit`（台本に `\-` が在る）かどうかを `TalkDone.quit_reserved`
/// に載せる。終わり方そのものは `Interrupted` のままで、種類は増やさない。
/// 予約を終了へ結び付けるかどうかは運行の側の判断であり、本層は報告するだけである。
#[test]
fn close_reports_quit_reservation_from_script_while_reason_stays_interrupted() {
    // 与えた注入時刻まで駆動してから閉じ、返ってきた完了通知を渡すヘルパ。
    // 空の注入時刻列は初回 Tick 前（`Armed`）の中断になる。
    let close_after = |script: &str, talk_id: TalkId, ticks: &[TimePoint]| -> TalkDone {
        let (done_tx, done_rx) = mpsc::channel::<TalkNotice>();
        let start = StartTalk::new(talk_id, script.to_string());
        let handle = spawn_talk(
            start,
            done_tx,
            one_sink(NoopSink),
            SystemVarSnapshot::default(),
            None,
        );
        for t in ticks {
            handle.inbox.send(SakuraMsg::Tick(*t)).expect("Tick 投函");
        }
        handle.inbox.send(SakuraMsg::Close).expect("Close 投函");
        let done = recv_done(&done_rx, Duration::from_secs(5)).expect("中断で TalkDone が返るべき");
        handle.actor.join().expect("body は Break 後に正常終了する");
        done
    };

    // 末尾だけが違う 2 本を、同じ手順（初回 Tick(at_ms(0)) で刻印し `world`@750ms の手前で閉じる）で中断する。
    let quit = close_after(r"\s[10]hello\_w[500]world\-", TalkId(103), &[at_ms(0)]);
    assert_eq!(
        quit.reason,
        TalkEndReason::Interrupted,
        "予約が在っても終わり方は Interrupted のまま（新しい種類を増やさない・要件 3.3）"
    );
    assert!(
        quit.quit_reserved,
        "`\\-` を含む台本を閉じたら終了の予約ありと報告する（要件 3.8）"
    );

    let ended = close_after(r"\s[10]hello\_w[500]world\e", TalkId(104), &[at_ms(0)]);
    assert_eq!(
        ended.reason,
        TalkEndReason::Interrupted,
        "`\\-` の無い台本の中断も Interrupted"
    );
    assert!(
        !ended.quit_reserved,
        "`\\-` を含まない台本は終了の予約なし（要件 3.4）"
    );

    // 初回 Tick 前（`Armed`）で閉じても、同じ台本なら同じ予約を報告する。
    let quit_before_tick = close_after(r"\s[10]hello\_w[500]world\-", TalkId(105), &[]);
    assert_eq!(
        quit_before_tick.reason,
        TalkEndReason::Interrupted,
        "初回 Tick 前の中断も Interrupted"
    );
    assert!(
        quit_before_tick.quit_reserved,
        "初回 Tick 前に閉じても `\\-` の予約は報告される（要件 3.8）"
    );
}

/// 自然終端後に中断（Close）を受けても追加の `TalkDone` が発生しないこと。
/// 自然終端後はアクタースレッドが消えており `inbox.send(Close)` が `Err`＝二重終端不能の構造的証。
#[test]
fn close_after_natural_end_produces_no_extra_talkdone() {
    let (done_tx, done_rx) = mpsc::channel::<TalkNotice>();
    let talk_id = TalkId(102);
    let start = StartTalk::new(talk_id, r"\s[10]hello\_w[100]world\e".to_string());
    let handle = spawn_talk(
        start,
        done_tx,
        one_sink(NoopSink),
        SystemVarSnapshot::default(),
        None,
    );

    // 自然終端まで駆動する（0ms 刻印 → 占有 horizon=600ms を跨ぐ 1000ms）。
    handle
        .inbox
        .send(SakuraMsg::Tick(at_ms(0)))
        .expect("Tick(at_ms(0)) 投函");
    handle
        .inbox
        .send(SakuraMsg::Tick(at_ms(1000)))
        .expect("Tick(at_ms(1000)) 投函");

    let done =
        recv_done(&done_rx, Duration::from_secs(5)).expect("自然終端で TalkDone{Ended} が返るべき");
    assert_eq!(done.talk_id, talk_id, "talk_id エコー");
    assert_eq!(done.reason, TalkEndReason::Ended, "`\\e` は Ended");
    handle
        .actor
        .join()
        .expect("body は自然終端後に正常終了する");

    // 自然終端後の Close: アクターは既に消えており inbox.send は Err（二重終端不能の証）。
    let send_result = handle.inbox.send(SakuraMsg::Close);
    assert!(
        send_result.is_err(),
        "自然終端後はアクターが消えており Close 送出は失敗する（二重終端不能の証）"
    );
}

/// 複数 talk を異なる相関 ID・独立 sink で同時駆動し、各 `TalkDone` に起動時と同一の `talk_id`
/// が対応付けられ、出力が talk 間で混線しないことを確認する。
#[test]
fn multiple_talks_echo_own_talk_id_without_cross_talk_mixing() {
    // talk A: TalkId(7)・Ended 経路。
    let (done_a_tx, done_a_rx) = mpsc::channel::<TalkNotice>();
    let id_a = TalkId(7);
    let start_a = StartTalk::new(id_a, r"\s[10]hello\_w[100]world\e".to_string());
    let sink_a = RecordingSink::new();
    let records_a = sink_a.records();

    // talk B: TalkId(42)・Quit 経路（末尾 `\-`）。
    let (done_b_tx, done_b_rx) = mpsc::channel::<TalkNotice>();
    let id_b = TalkId(42);
    let start_b = StartTalk::new(id_b, r"\s[20]bye\_w[100]done\-".to_string());
    let sink_b = RecordingSink::new();
    let records_b = sink_b.records();

    let handle_a = spawn_talk(
        start_a,
        done_a_tx,
        one_sink(sink_a),
        SystemVarSnapshot::default(),
        None,
    );
    let handle_b = spawn_talk(
        start_b,
        done_b_tx,
        one_sink(sink_b),
        SystemVarSnapshot::default(),
        None,
    );

    handle_a
        .inbox
        .send(SakuraMsg::Tick(at_ms(0)))
        .expect("A Tick(at_ms(0))");
    handle_a
        .inbox
        .send(SakuraMsg::Tick(at_ms(1000)))
        .expect("A Tick(at_ms(1000))");
    handle_b
        .inbox
        .send(SakuraMsg::Tick(at_ms(0)))
        .expect("B Tick(at_ms(0))");
    handle_b
        .inbox
        .send(SakuraMsg::Tick(at_ms(1000)))
        .expect("B Tick(at_ms(1000))");

    let done_a =
        recv_done(&done_a_rx, Duration::from_secs(5)).expect("talk A は TalkDone を返すべき");
    let done_b =
        recv_done(&done_b_rx, Duration::from_secs(5)).expect("talk B は TalkDone を返すべき");

    assert_eq!(done_a.talk_id, id_a, "talk A の TalkDone は id_a をエコー");
    assert_eq!(done_b.talk_id, id_b, "talk B の TalkDone は id_b をエコー");
    assert_ne!(done_a.talk_id, done_b.talk_id, "2 talk の id は相異なる");
    assert_eq!(done_a.reason, TalkEndReason::Ended, "A の `\\e` は Ended");
    assert_eq!(done_b.reason, TalkEndReason::Quit, "B の `\\-` は Quit");

    handle_a.actor.join().expect("A body 正常終了");
    handle_b.actor.join().expect("B body 正常終了");

    assert_eq!(
        commands(&records_a),
        vec![
            CueCommand::ClearAll,
            CueCommand::Emote { key: "10".into() },
            CueCommand::Text("hello".into()),
            CueCommand::Wait,
            CueCommand::Text("world".into()),
        ],
        "A sink は A の cue 列のみ"
    );
    assert_eq!(
        commands(&records_b),
        vec![
            CueCommand::ClearAll,
            CueCommand::Emote { key: "20".into() },
            CueCommand::Text("bye".into()),
            CueCommand::Wait,
            CueCommand::Text("done".into()),
        ],
        "B sink は B の cue 列のみ"
    );
}

/// **末尾に明示的な待ちを持つ talk**: 完了通知は cue 配送完了（entry 枯渇）でなく、末尾 Wait の
/// 再生時間を含む占有 horizon 到達で初めて発火する。
///
/// `\s[10]hello\_w[800]\e` の台本（アンカー 0）:
///   ClearAll@0 / Emote{10}@0 / hello@0(dur=D) / Wait@D(dur=0.8)。
/// 全 cue の配送は Tick(D) で完了する（entry 枯渇）が、占有 horizon＝`D + 0.8` であり、そこへ達する
/// まで `TalkDone` は発火しない。末尾待ちの 800 ms が talk 終端で切り捨てられない（早期終了しない）。
#[test]
fn trailing_wait_talkdone_fires_at_horizon_not_at_cue_exhaustion() {
    let (done_tx, done_rx) = mpsc::channel::<TalkNotice>();
    let talk_id = TalkId(720);
    let start = StartTalk::new(talk_id, r"\s[10]hello\_w[800]\e".to_string());
    let sink = RecordingSink::new();
    let records = sink.records();
    let handle = spawn_talk(
        start,
        done_tx,
        one_sink(sink),
        SystemVarSnapshot::default(),
        None,
    );

    // 期待値は本番と同一の算術で導出（10 進直書きの表現誤差を排除・注入時刻決定論）。
    let d_hello = text_playback_duration("hello"); // 0.25
    let w = ms(800); // \_w[800]
    let t_wait = at_ms(0) + d_hello; // Wait cue の相対発火時刻
    let horizon = at_ms(0) + d_hello + w; // 占有 horizon＝末尾 Wait の再生完了時刻（1050ms）
    let near_horizon = at_ms(0) + d_hello + ms(400); // horizon 手前（entry 枯渇後・horizon 未満）

    // 初回 Tick(at_ms(0)) 刻印。Tick(D) で Wait を配送し **entry を枯渇**、さらに horizon 手前まで前進する
    // （いずれも horizon 未満・単調増加 0.0 < 0.25 < 0.65 < 1.05）。
    handle.inbox.send(SakuraMsg::Tick(at_ms(0))).unwrap();
    handle.inbox.send(SakuraMsg::Tick(t_wait)).unwrap();
    handle.inbox.send(SakuraMsg::Tick(near_horizon)).unwrap();

    // 負の窓: entry 枯渇かつ horizon 手前では完了通知が **発火しない**（配送 ≠ 再生完了・早期終了しない）。
    assert!(
        recv_done(&done_rx, NEG_WINDOW).is_err(),
        "全 cue 配送済み（entry 枯渇）かつ horizon 未満では TalkDone は発火してはならない（配送 ≠ 完了・R2.5）"
    );
    // 窓明けの race なし観測: 全 cue は既に broadcast 配送済み（配送完了）だが完了はしていない。
    assert_eq!(
        commands(&records),
        vec![
            CueCommand::ClearAll,
            CueCommand::Emote { key: "10".into() },
            CueCommand::Text("hello".into()),
            CueCommand::Wait,
        ],
        "末尾 Wait まで含め全 cue が配送済み（占有 horizon 未達でも配送は完了している）"
    );
    assert!(
        !handle.actor.is_finished(),
        "配送完了後も horizon 未達ゆえ talk は駆動継続（早期終了せず TalkDone 未送出）"
    );

    // horizon 到達で初めて完了する（末尾 Wait の 800 ms が終端で切り捨てられない）。
    handle.inbox.send(SakuraMsg::Tick(horizon)).unwrap();
    let done = recv_done(&done_rx, Duration::from_secs(5))
        .expect("占有 horizon 到達で TalkDone が発火するべき");
    assert_eq!(done.talk_id, talk_id, "talk_id エコー");
    assert_eq!(done.reason, TalkEndReason::Ended, "`\\e` は Ended");
    handle.actor.join().expect("body は正常終了する");
}

/// **待ちを持たない末尾テキストのみの talk**: 完了通知は最終テキストの **配送時刻**（発火 start）でなく、
/// その再生時間 D を含む絶対終了時刻（start + D）到達で発火する。
///
/// `\s[10]hello\_w[500]world\e` の台本（アンカー 0）:
///   ClearAll@0 / Emote{10}@0 / hello@0(dur=D_h) / Wait@D_h(dur=0.5) / world@(D_h+0.5)(dur=D_w)。
/// 末尾 cue は Text(world)。world は Tick(D_h+0.5) で配送されるが（entry 枯渇）、占有 horizon＝
/// `(D_h+0.5) + D_w` であり、world の **再生時間 D_w** が終端で落とされずそこまで完了は遅れる。
#[test]
fn trailing_final_text_talkdone_fires_after_text_duration_not_at_delivery() {
    let (done_tx, done_rx) = mpsc::channel::<TalkNotice>();
    let talk_id = TalkId(721);
    let start = StartTalk::new(talk_id, r"\s[10]hello\_w[500]world\e".to_string());
    let sink = RecordingSink::new();
    let records = sink.records();
    let handle = spawn_talk(
        start,
        done_tx,
        one_sink(sink),
        SystemVarSnapshot::default(),
        None,
    );

    let d_hello = text_playback_duration("hello"); // 0.25
    let d_world = text_playback_duration("world"); // 0.25
    let t_world = at_ms(0) + d_hello + ms(500); // 末尾テキスト world の配送時刻（750ms）
    let horizon = t_world + d_world; // world の再生完了時刻＝占有 horizon（1000ms）

    // 初回 Tick(at_ms(0)) 刻印 → Tick(D_h) で Wait 配送 → Tick(t_world) で末尾 world を配送し entry 枯渇。
    // t_world は末尾テキストの **発火時刻** であって完了時刻ではない（単調 0.0 < 0.25 < 0.75）。
    handle.inbox.send(SakuraMsg::Tick(at_ms(0))).unwrap();
    handle
        .inbox
        .send(SakuraMsg::Tick(at_ms(0) + d_hello))
        .unwrap();
    handle.inbox.send(SakuraMsg::Tick(t_world)).unwrap();

    // 負の窓: 末尾テキストは配送済み（発火 start 到達）だが、その再生時間 D_w ぶん完了は遅れる。
    assert!(
        recv_done(&done_rx, NEG_WINDOW).is_err(),
        "末尾テキストの配送時刻（発火 start）では TalkDone は発火してはならない（再生時間を終端で落とさない・R2.5）"
    );
    assert_eq!(
        commands(&records),
        vec![
            CueCommand::ClearAll,
            CueCommand::Emote { key: "10".into() },
            CueCommand::Text("hello".into()),
            CueCommand::Wait,
            CueCommand::Text("world".into()),
        ],
        "末尾テキスト world まで全 cue 配送済み（発火はしたが再生は未完了）"
    );
    assert!(
        !handle.actor.is_finished(),
        "末尾テキスト配送後も start+D 未達ゆえ駆動継続（配送 ≠ 再生完了）"
    );

    // start + D（世界の再生完了＝占有 horizon）到達で初めて完了する。
    handle.inbox.send(SakuraMsg::Tick(horizon)).unwrap();
    let done = recv_done(&done_rx, Duration::from_secs(5))
        .expect("末尾テキストの再生完了（start+D）で TalkDone が発火するべき");
    assert_eq!(done.talk_id, talk_id, "talk_id エコー");
    assert_eq!(done.reason, TalkEndReason::Ended, "`\\e` は Ended");
    handle.actor.join().expect("body は正常終了する");
}

/// **tick 源の liveness 契約**: horizon 未満で tick が止まると `TalkDone` は発火せず、horizon まで
/// tick を送り続けると発火する（tick 源は entries 枯渇後も horizon 到達まで tick を送り続ける）。
/// drive は `is_completed()` 成立で発火する。
///
/// `\s[10]ab\_w[600]\e`（ab=2char→D=100ms・Wait 600ms・horizon=700ms）で、entry 枯渇（100ms）でも、その先の
/// horizon 手前（500ms）でも、tick を止めれば完了通知は保留され、horizon（700ms）到達で初めて発火する。
#[test]
fn talkdone_withheld_while_ticks_stop_below_horizon_then_fires_on_resume() {
    let (done_tx, done_rx) = mpsc::channel::<TalkNotice>();
    let talk_id = TalkId(722);
    let start = StartTalk::new(talk_id, r"\s[10]ab\_w[600]\e".to_string());
    let handle = spawn_talk(
        start,
        done_tx,
        one_sink(NoopSink),
        SystemVarSnapshot::default(),
        None,
    );

    let d_ab = text_playback_duration("ab"); // 0.1
    let w = ms(600);
    let horizon = at_ms(0) + d_ab + w; // 0.7

    // 初回 Tick(at_ms(0)) 刻印 → Tick(D) で Wait 配送＝entry 枯渇。ここで tick を **止める**。
    handle.inbox.send(SakuraMsg::Tick(at_ms(0))).unwrap();
    handle.inbox.send(SakuraMsg::Tick(at_ms(0) + d_ab)).unwrap();
    // tick 停止中（entry 枯渇・horizon 未満）は完了通知が発火しない。
    assert!(
        recv_done(&done_rx, NEG_WINDOW).is_err(),
        "tick が horizon 未満で止まると TalkDone は発火しない（entry 枯渇 ≠ 完了・R2.5）"
    );
    assert!(!handle.actor.is_finished(), "駆動継続（未完了）");

    // tick を再開するが依然 horizon 手前（0.5 < 0.7）。まだ発火しない。
    handle.inbox.send(SakuraMsg::Tick(at_ms(500))).unwrap();
    assert!(
        recv_done(&done_rx, NEG_WINDOW).is_err(),
        "horizon 手前まで進めても未達なら TalkDone は発火しない"
    );
    assert!(!handle.actor.is_finished(), "horizon 手前ゆえ依然駆動継続");

    // horizon まで tick を送り切ると初めて発火する（liveness 契約の正の側）。
    handle.inbox.send(SakuraMsg::Tick(horizon)).unwrap();
    let done = recv_done(&done_rx, Duration::from_secs(5))
        .expect("horizon まで tick を送り続けると TalkDone が発火するべき");
    assert_eq!(done.talk_id, talk_id, "talk_id エコー");
    assert_eq!(done.reason, TalkEndReason::Ended, "`\\e` は Ended");
    handle.actor.join().expect("body は正常終了する");
}

/// **終端理由と絶対終了時刻の型的別概念**: `TalkDone.reason` は compile 時に確定する
/// 終端理由 `TalkEndReason`（`Ended`/`Quit`＝時間量でない）に等しく、一方 **発火の時刻** は台本由来の
/// 占有 horizon（`absolute_end_time`）で決まる——この 2 つは互いに独立した事実である。
///
/// `\s[10]hi\_w[700]\-`（末尾 `\-`→Quit・末尾に Wait 0.7）で、(1) `done.reason` が compile の
/// `TalkEndReason::Quit` に一致し（`Ended` の反例で時間由来でないことを示す）、(2) その発火は
/// `compiled.sheet.absolute_end_time()` 由来の horizon 到達まで遅れる（entry 枯渇では発火しない）ことを固定する。
#[test]
fn talkdone_reason_is_compiled_end_while_firing_time_is_horizon_derived() {
    let script = r"\s[10]hi\_w[700]\-";

    // FACT 1（終端理由）: reason は compile 時に確定する TalkEndReason（時間量でない enum）。
    let compiled = compile(
        &areka_parsers::sakura::parse(script),
        &crate::sysvar::SystemVarSnapshot::default(),
    );
    assert_eq!(
        compiled.end,
        TalkEndReason::Quit,
        "末尾 `\\-` の終端理由は Quit（時刻でなく理由）"
    );
    // FACT 2（終了時刻）: 発火時刻の権威は台本由来の占有 horizon（アンカー未刻印＝0 起点で導出）。
    let horizon = at_ms(0) + compiled.sheet.relative_end(); // 0.1(hi) + 0.7(\_w[700]) = 0.8

    let (done_tx, done_rx) = mpsc::channel::<TalkNotice>();
    let talk_id = TalkId(723);
    let start = StartTalk::new(talk_id, script.to_string());
    let handle = spawn_talk(
        start,
        done_tx,
        one_sink(NoopSink),
        SystemVarSnapshot::default(),
        None,
    );

    let d_hi = text_playback_duration("hi"); // 0.1（末尾 Wait の発火時刻＝entry 枯渇点）

    // 初回 Tick(at_ms(0)) 刻印 → Tick(D) で末尾 Wait 配送＝entry 枯渇（horizon=800ms の遥か手前）。
    handle.inbox.send(SakuraMsg::Tick(at_ms(0))).unwrap();
    handle.inbox.send(SakuraMsg::Tick(at_ms(0) + d_hi)).unwrap();
    // 発火時刻が horizon 由来である証: entry 枯渇では発火しない（reason が確定していても時刻は別権威）。
    assert!(
        recv_done(&done_rx, NEG_WINDOW).is_err(),
        "終端理由が確定していても発火は entry 枯渇でなく horizon 到達に従う（時刻は別権威・D6）"
    );
    assert!(!handle.actor.is_finished(), "horizon 未達ゆえ駆動継続");

    // 台本由来の horizon 到達で発火。reason は compile 由来（Quit）で、firing time は horizon 由来。
    handle.inbox.send(SakuraMsg::Tick(horizon)).unwrap();
    let done = recv_done(&done_rx, Duration::from_secs(5))
        .expect("台本由来の horizon 到達で TalkDone が発火するべき");
    assert_eq!(done.talk_id, talk_id, "talk_id エコー");
    assert_eq!(
        done.reason, compiled.end,
        "reason は compile が確定した TalkEndReason（Quit）に等しい（時間量でない）"
    );
    assert_eq!(
        done.reason,
        TalkEndReason::Quit,
        "末尾 `\\-` は Quit（Ended でない＝reason は時刻でなく理由由来）"
    );
    handle.actor.join().expect("body は正常終了する");
}

// ── 受け口を落としてから終わりを知らせる ──

/// 落ちるときに印を 1 つ送る受け口（受け口の最後の合図＝落ちる時の送出を模す）。
///
/// 印を送る前に [`NEG_WINDOW`] だけ待つ。受け口を落とすのが `TalkDone` の後なら、その間に
/// `TalkDone` が届いて印はまだ無い（赤）。前なら `TalkDone` は印より後にしか出ない（緑）。
/// 偶然の速さで「落とすのが送出の直後」でも印が先に見えてしまう誤りの緑をこれで消す。
struct DropMarkerSink {
    tx: mpsc::Sender<()>,
}

impl CueSink for DropMarkerSink {
    fn emit(&mut self, _cue: crate::contract::TalkCue) {}
}

impl Drop for DropMarkerSink {
    fn drop(&mut self) {
        std::thread::sleep(NEG_WINDOW);
        let _ = self.tx.send(());
    }
}

/// 受け口を 1 本だけ持つ talk を起こし、（done の受信端・印の受信端・ハンドル）を返す。
fn spawn_with_drop_marker(
    talk_id: TalkId,
) -> (mpsc::Receiver<TalkNotice>, mpsc::Receiver<()>, TalkHandle) {
    let (done_tx, done_rx) = mpsc::channel::<TalkNotice>();
    let (marker_tx, marker_rx) = mpsc::channel::<()>();
    let handle = spawn_talk(
        StartTalk::new(talk_id, r"\s[10]hello\_w[100]world\e".to_string()),
        done_tx,
        vec![Box::new(DropMarkerSink { tx: marker_tx })],
        SystemVarSnapshot::default(),
        None,
    );
    (done_rx, marker_rx, handle)
}

/// 自然終端: `TalkDone` を受け取った時点で、受け口は既に落ちて最後の合図を送り終えている。
///
/// 配送は自然終端で合流を待たずに次のトークを起こすので、受け口の最後の合図（中断の旗の
/// `TalkEnded`）が `TalkDone` より後に出ると、次のトークの合図を追い越されて旗を誤って下ろす。
#[test]
fn natural_end_drops_sinks_before_talk_done() {
    let (done_rx, marker_rx, handle) = spawn_with_drop_marker(TalkId(201));
    handle.inbox.send(SakuraMsg::Tick(at_ms(0))).unwrap();
    handle.inbox.send(SakuraMsg::Tick(at_ms(1000))).unwrap();
    let done = recv_done(&done_rx, Duration::from_secs(5)).expect("自然終端の TalkDone");
    assert_eq!(done.reason, TalkEndReason::Ended);
    assert_eq!(
        marker_rx.try_recv(),
        Ok(()),
        "TalkDone を受け取った時点で受け口は落ちている（最後の合図が TalkDone より前）"
    );
    handle.actor.join().expect("body は正常終了する");
}

/// 駆動中の中断: `TalkDone{Interrupted}` を受け取った時点で、受け口は既に落ちている。
#[test]
fn close_while_driving_drops_sinks_before_interrupted() {
    let (done_rx, marker_rx, handle) = spawn_with_drop_marker(TalkId(202));
    handle.inbox.send(SakuraMsg::Tick(at_ms(0))).unwrap();
    handle.inbox.send(SakuraMsg::Close).unwrap();
    let done = recv_done(&done_rx, Duration::from_secs(5)).expect("中断の TalkDone");
    assert_eq!(done.reason, TalkEndReason::Interrupted);
    assert_eq!(
        marker_rx.try_recv(),
        Ok(()),
        "Interrupted を受け取った時点で受け口は落ちている（最後の合図が中断の知らせより前）"
    );
    handle.actor.join().expect("body は正常終了する");
}

// ── talk のスレッドの使い回し ──

/// 落ちるときに、落とされたスレッドを送る受け口（受け口は talk の body が終わる時に body のスレッドで落ちる）。
struct ThreadProbeSink(mpsc::Sender<std::thread::ThreadId>);

impl CueSink for ThreadProbeSink {
    fn emit(&mut self, _cue: crate::contract::TalkCue) {}
}

impl Drop for ThreadProbeSink {
    fn drop(&mut self) {
        let _ = self.0.send(std::thread::current().id());
    }
}

#[test]
fn a_talk_started_after_the_previous_one_ended_runs_on_the_same_thread() {
    let carriers = areka_actor::ActorCarriers::new();
    let (seen_tx, seen_rx) = mpsc::channel();
    let run = |id: u64| {
        let (done_tx, done_rx) = mpsc::channel::<TalkNotice>();
        let handle = spawn_talk_on(
            &carriers,
            StartTalk::new(TalkId(id), String::new()),
            done_tx,
            one_sink(ThreadProbeSink(seen_tx.clone())),
            SystemVarSnapshot::default(),
            None,
        );
        let done = recv_done(&done_rx, Duration::from_secs(5)).expect("空の talk はすぐ終わる");
        assert_eq!(done.talk_id, TalkId(id));
        handle.actor.join().expect("body は正常終了する");
        seen_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("body が回ったスレッド")
    };
    let first = run(1);
    let second = run(2);
    let third = run(3);
    assert_ne!(first, std::thread::current().id());
    assert_eq!(
        first, second,
        "前の talk が終わった後の talk は同じスレッドで回る"
    );
    assert_eq!(second, third);
}

/// 開始の前の刻みと 2 度目の開始は、`error!` を残して無視し、トークを終わらせない。
#[test]
fn out_of_order_messages_are_logged_and_ignored() {
    let (mut talk, rx) = driver(one_sink(NoopSink), None);
    let start = || SakuraMsg::Start(StartTalk::new(TalkId(1), r"\s[1]\_w[100]"));
    let (flow, counts) = log_capture_kit::count_levels(|| talk.handle(SakuraMsg::Tick(at_ms(0))));
    assert!(flow.is_continue());
    assert_eq!(counts.error, 1);
    assert!(talk.handle(start()).is_continue());
    let (flow, counts) = log_capture_kit::count_levels(|| talk.handle(start()));
    assert!(flow.is_continue());
    assert_eq!(counts.error, 1);
    assert!(talk.handle(SakuraMsg::Tick(at_ms(50))).is_continue());
    assert!(talk.handle(SakuraMsg::Tick(at_ms(150))).is_break());
    assert_eq!(dones(&rx).len(), 1);
}

/// 区間の合図は主のトークの受け手へ届かず、主のトークが終われば、残りの区間を待たずに終わる。
#[test]
fn sole_talk_ends_with_main_even_if_a_section_remains() {
    let sink = RecordingSink::new();
    let records = sink.records();
    let (mut talk, rx) = driver(one_sink(sink), None);
    let script = r"\![parallel,1]\s[1]\_w[1000]\s[2]\![parallel,0]\s[3]\_w[100]";
    assert!(
        talk.handle(SakuraMsg::Start(StartTalk::new(TalkId(1), script)))
            .is_continue()
    );
    assert!(talk.handle(SakuraMsg::Tick(at_ms(0))).is_continue());
    assert!(talk.handle(SakuraMsg::Tick(at_ms(100))).is_break());
    assert_eq!(dones(&rx).len(), 1);
    let surfaces: Vec<_> = commands(&records)
        .into_iter()
        .filter(|command| matches!(command, CueCommand::Emote { .. }))
        .collect();
    assert_eq!(surfaces, [CueCommand::Emote { key: "3".into() }]);
}
