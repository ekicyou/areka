use super::*;
use crate::msg::CloseReason;
use crate::schedule::translate_test_support::config;
use crate::status::{ExecutionSnapshot, ExecutionStatus};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

/// テスト用の有界待機: 別スレッドで `f` を走らせ、期限内に完了しなければ失敗させる
/// （どのテストもハングしない）。
fn run_bounded<F: FnOnce() + Send + 'static>(what: &str, timeout: Duration, f: F) {
    let (done_tx, done_rx) = mpsc::sync_channel::<()>(0);
    thread::spawn(move || {
        f();
        let _ = done_tx.send(());
    });
    // 閉包が panic すると完了の合図の送信端が落ちて Disconnected になる＝時間切れと分けて報告する。
    match done_rx.recv_timeout(timeout) {
        Ok(()) => {}
        Err(mpsc::RecvTimeoutError::Disconnected) => panic!("'{what}' panicked"),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            panic!("'{what}' did not complete within {timeout:?} (possible hang)")
        }
    }
}

/// リソース照会結果を捨てる no-op sink（結果を使わない結線 Implementation Notes）。
/// prefetch は駆動されるが sink は何もしない——本モジュールの停止・順序・失敗系テストは
/// prefetch 結果に依存しないため、副作用のないクロージャで十分。
fn noop_sink() -> crate::schedule::resources::ResourceSink {
    Box::new(|_, _| {})
}

/// 受領した ShioriMsg の要約（mock shiori が記録列へ蓄積する）。
#[derive(Debug, Clone, PartialEq)]
enum Recorded {
    Get(String),
    Notify(String),
    Unload,
    Close,
}

/// mock shiori アクターを spawn し、(送信端, 記録受信端, join ハンドル) を返す。
/// 受領した Request/Unload を記録し、`answer` が (受領イベント要約) に対して決めた ShioriOutcome を
/// 返す。Close を記録して停止する。
fn spawn_mock_shiori(
    answer: impl Fn(&Recorded) -> ShioriOutcome + Send + 'static,
) -> (Sender<ShioriMsg>, Receiver<Recorded>, ActorHandle) {
    let (rec_tx, rec_rx) = mpsc::channel::<Recorded>();
    let (tx, handle) = spawn_actor::<ShioriMsg, _>("mock-shiori", move |rx| {
        while let Ok(msg) = rx.recv() {
            match msg {
                ShioriMsg::Request { call, reply } => {
                    let rec = match &call {
                        ShioriCall::Get { id, .. } => Recorded::Get(id.as_str().to_string()),
                        ShioriCall::Notify { id, .. } => Recorded::Notify(id.as_str().to_string()),
                    };
                    let _ = rec_tx.send(rec.clone());
                    let _ = reply.send(answer(&rec));
                }
                ShioriMsg::Unload { reply } => {
                    let _ = rec_tx.send(Recorded::Unload);
                    let _ = reply.send(answer(&Recorded::Unload));
                }
                ShioriMsg::Close => {
                    let _ = rec_tx.send(Recorded::Close);
                    break;
                }
            }
        }
    });
    (tx, rec_rx, handle)
}

/// 良性の既定応答: NOTIFY 系→Notified・Unload→Unloaded・GET→NoContent。
fn benign(rec: &Recorded) -> ShioriOutcome {
    match rec {
        Recorded::Notify(_) => ShioriOutcome::Notified,
        Recorded::Unload => ShioriOutcome::Unloaded,
        Recorded::Get(_) => ShioriOutcome::NoContent,
        Recorded::Close => ShioriOutcome::Notified,
    }
}

// --- 1. 停止観測: Close 送信 → join 成功（有界時間内） ---

#[test]
fn close_message_terminates_and_join_succeeds() {
    let (shiori_tx, _rec_rx, shiori_handle) = spawn_mock_shiori(benign);
    let (sakura_tx, _sakura_rx) = mpsc::channel::<TalkCommand>();

    let (kanade_tx, kanade_handle) = spawn_kanade(config(), shiori_tx, sakura_tx, noop_sink());

    kanade_tx.send(KanadeMsg::Close).expect("send Close");
    drop(kanade_tx);

    run_bounded(
        "kanade join after Close",
        Duration::from_secs(5),
        move || {
            kanade_handle
                .join()
                .expect("kanade body completes normally after Close");
        },
    );
    // mock shiori も後片付け（kanade は StopSelf 経路を通らないため Close は来ない→
    // shiori 送信端 drop で自然終了）。ここでは shiori_handle を join せず drop で detach。
    drop(shiori_handle);
}

// --- 2. sakura 切断: `TalkCommand::Start` 送出失敗 → error!＋運行継続（終了しない）→ Close で停止 ---

#[test]
fn sakura_disconnected_start_talk_failure_continues_run() {
    // OnBoot（BootMain の GET）に Value を返す mock shiori: これで起動指示が発行される。
    let (shiori_tx, rec_rx, shiori_handle) = spawn_mock_shiori(|rec| match rec {
        Recorded::Notify(_) => ShioriOutcome::Notified,
        Recorded::Unload => ShioriOutcome::Unloaded,
        Recorded::Get(id) if id == "OnBoot" => {
            ShioriOutcome::Value(r"\0hi\e".to_string(), areka_talk::SecurityLevel::Local)
        }
        Recorded::Get(_) => ShioriOutcome::NoContent,
        Recorded::Close => ShioriOutcome::Notified,
    });

    let (sakura_tx, sakura_rx) = mpsc::channel::<TalkCommand>();
    drop(sakura_rx);

    let (kanade_tx, kanade_handle) = spawn_kanade(config(), shiori_tx, sakura_tx, noop_sink());

    kanade_tx.send(KanadeMsg::Boot).expect("send Boot");
    kanade_tx.send(KanadeMsg::Close).expect("send Close");
    drop(kanade_tx);

    run_bounded(
        "kanade join after sakura disconnect + Close",
        Duration::from_secs(5),
        move || {
            kanade_handle
                .join()
                .expect("kanade continues past TalkCommand send failure, then stops on Close");
        },
    );
    // 運行が続いた＝故障の道（Unloading{Fault}）へ倒れていない: Close での停止は Unload を送らない。
    let recorded: Vec<Recorded> = rec_rx.try_iter().collect();
    assert!(
        !recorded.contains(&Recorded::Unload),
        "talk 指示の送出失敗で故障の道へ倒れてはならない（Unload が届いた）: {recorded:?}"
    );
    drop(shiori_handle);
}

// --- 3. Mouse 写像: KanadeMsg::Mouse → Input::Mouse・非 Steady（Idle）では ---
//         SHIORI 問い合わせを一切発行せず、その後 Close で正常停止する。

#[test]
fn mouse_msg_maps_to_input_and_is_ignored_in_idle_phase() {
    use crate::msg::{MouseButton, MouseEventKind, MouseInput};

    let (shiori_tx, rec_rx, shiori_handle) = spawn_mock_shiori(benign);
    let (sakura_tx, _sakura_rx) = mpsc::channel::<TalkCommand>();

    let (kanade_tx, kanade_handle) = spawn_kanade(config(), shiori_tx, sakura_tx, noop_sink());

    kanade_tx
        .send(KanadeMsg::Mouse(MouseInput {
            scope: 0,
            x: 5,
            y: 7,
            region: Some("head".to_string()),
            kind: MouseEventKind::DoubleClick {
                button: MouseButton::Left,
            },
        }))
        .expect("send Mouse");
    kanade_tx.send(KanadeMsg::Close).expect("send Close");
    drop(kanade_tx);

    run_bounded(
        "kanade join after Mouse+Close",
        Duration::from_secs(5),
        move || {
            kanade_handle
                .join()
                .expect("kanade stops cleanly after Mouse in Idle");
        },
    );

    // Idle でのマウスは SHIORI へ何も届けない（Close も StopSelf 経路を通らないため未受領）。
    assert!(
        rec_rx.try_recv().is_err(),
        "Idle でのマウス入力は SHIORI へ問い合わせを発行しない（DD-IE-8）"
    );
    drop(shiori_handle);
}

// --- 4. ForceQuit 順序: OnClose NOTIFY → Unload → Close の順で shiori が受領 ---

#[test]
fn force_quit_emits_onclose_notify_then_unload_then_close_in_order() {
    let (shiori_tx, rec_rx, shiori_handle) = spawn_mock_shiori(benign);
    let (sakura_tx, _sakura_rx) = mpsc::channel::<TalkCommand>();

    let (kanade_tx, kanade_handle) = spawn_kanade(config(), shiori_tx, sakura_tx, noop_sink());

    kanade_tx
        .send(KanadeMsg::ForceQuit {
            reason: CloseReason::System,
        })
        .expect("send ForceQuit");
    drop(kanade_tx);

    let (collected_tx, collected_rx) = mpsc::channel::<Vec<Recorded>>();
    thread::spawn(move || {
        let mut seq = Vec::new();
        while let Ok(rec) = rec_rx.recv_timeout(Duration::from_secs(5)) {
            let is_close = rec == Recorded::Close;
            seq.push(rec);
            if is_close {
                break;
            }
        }
        let _ = collected_tx.send(seq);
    });

    let seq = collected_rx
        .recv_timeout(Duration::from_secs(6))
        .expect("collector should finish within bound");

    // OnClose NOTIFY（一報）→ Unload → Close の順。
    assert_eq!(
        seq,
        vec![
            Recorded::Notify("OnClose".to_string()),
            Recorded::Unload,
            Recorded::Close,
        ],
        "ForceQuit は OnClose NOTIFY → Unload → Close の順で shiori へ届く（execute-batch/reinject-last）"
    );

    run_bounded(
        "kanade join after ForceQuit",
        Duration::from_secs(5),
        move || {
            kanade_handle
                .join()
                .expect("kanade terminates after ForceQuit sequence");
        },
    );
    drop(shiori_handle);
}

// --- 5. アクターシェルの失敗ログ＋応答写像 ---
//
// シェルの往復ヘルパ（round_trip 系）をテストスレッド上で**直接**呼び、二つの失敗
// サブ経路が (i) いずれも `ShioriOutcome::Failed(ShioriFailure::Ipc)` へ写像され、
// (ii) それぞれ規約の `error!`（event=shiori_send_failed／shiori_reply_dropped）を
// 発火することを検証する。ヘルパは同期関数ゆえログはテストスレッドで発行され、
// `log_capture::capture`（thread-local subscriber）で確実に捕捉される（PITFALL:
// spawn したアクタースレッドのログは捕えられない——ここでは往復ヘルパを直接呼ぶ）。
use crate::schedule::log_capture::{assert_logged, capture};
use tracing::Level;

/// 往復の檻へ渡す GET 呼出（Status は非アクティブ）。兄弟の檻もこれを使う。
pub(super) fn get(id: EventId, references: &[&str]) -> ShioriCall {
    ShioriCall::Get {
        id,
        references: references.iter().map(|r| r.to_string()).collect(),
        status: ExecutionStatus::derive(&ExecutionSnapshot::INACTIVE),
    }
}

/// `round_trip_request` の入力（`OnBoot`・許可表にある固定 ID・受領の照合が ID を見る）。兄弟の檻もこれを使う。
pub(super) fn probe_get_call() -> ShioriCall {
    get(EventId::Static("OnBoot"), &["master"])
}

/// 1 件の Request を受けて控え、`reply` を返す偽の SHIORI。join すると受けた呼出が返る。兄弟の檻もこれを使う。
pub(crate) fn fake_shiori(
    reply: ShioriOutcome,
) -> (
    mpsc::Sender<ShioriMsg>,
    thread::JoinHandle<Option<ShioriCall>>,
) {
    let (shiori_tx, shiori_rx) = mpsc::channel::<ShioriMsg>();
    let helper = thread::spawn(move || match shiori_rx.recv() {
        Ok(ShioriMsg::Request { call, reply: tx }) => {
            let _ = tx.send(reply);
            Some(call)
        }
        _ => None,
    });
    (shiori_tx, helper)
}

// (a) shiori 送出失敗: Receiver を drop した Sender へ往復 → 送出が Err →
//     `shiori_send_failed` を error! し `Failed(Ipc)` を返す。別スレッド不要。
#[test]
fn shiori_send_failure_maps_to_ipc_and_logs() {
    let (shiori_tx, shiori_rx) = mpsc::channel::<ShioriMsg>();
    drop(shiori_rx); // 送出は必ず Err。

    let mut outcome: Option<ShioriOutcome> = None;
    let events = capture(|| {
        outcome = Some(round_trip_request(&shiori_tx, probe_get_call()));
    });

    assert!(
        matches!(outcome, Some(ShioriOutcome::Failed(ShioriFailure::Ipc(_)))),
        "shiori 送出失敗は Failed(Ipc) へ写像されるべき"
    );
    assert_logged(&events, Level::ERROR, "shiori_send_failed");
}

// (b) 応答 oneshot 切断 (ReplyError::Dropped): shiori 側が Request を**受領**したうえで
//     reply を send せず drop → 往復ヘルパは reply_rx.recv() で Dropped を観測 →
//     `shiori_reply_dropped` を error! し `Failed(Ipc)` を返す。ログはテストスレッドで
//     発火するため捕捉される。受領ヘルパスレッドは有界 join する（ハングしない）。
#[test]
fn shiori_reply_dropped_maps_to_ipc_and_logs() {
    let (shiori_tx, shiori_rx) = mpsc::channel::<ShioriMsg>();

    let (done_tx, done_rx) = mpsc::sync_channel::<()>(0);
    let helper = thread::spawn(move || {
        if let Ok(ShioriMsg::Request { call: _, reply }) = shiori_rx.recv() {
            drop(reply); // 応答を送らず切断（ReplyError::Dropped を誘発）。
        }
        let _ = done_tx.send(());
    });

    let mut outcome: Option<ShioriOutcome> = None;
    let events = capture(|| {
        outcome = Some(round_trip_request(&shiori_tx, probe_get_call()));
    });

    assert!(
        matches!(outcome, Some(ShioriOutcome::Failed(ShioriFailure::Ipc(_)))),
        "応答 oneshot 切断は Failed(Ipc) へ写像されるべき"
    );
    assert_logged(&events, Level::ERROR, "shiori_reply_dropped");

    assert!(
        done_rx.recv_timeout(Duration::from_secs(5)).is_ok(),
        "reply-drop helper が期限内に受領を完了すべき（possible hang）"
    );
    helper.join().expect("reply-drop helper joins cleanly");
}

// --- 6. talk 指示送出の失敗ログ＋運行継続 ---
//
// talk 再生系へ出る唯一の実行点 `send_talk_command` を**直接**呼び、受信端が切断された
// 状態で (i) 規約の `error!`（event=talk_command_send_failed）を発火し、(ii) 返り値も
// panic も持たず呼び手が運行を継続できる（＝既存の起動失敗規律と同一の扱い）ことを固定する。
// ヘルパは同期関数ゆえログはテストスレッドで発行され log_capture で確実に捕捉される。

#[test]
fn talk_command_send_failure_logs_error_and_continues() {
    use crate::talk::{StartTalk, TalkId};

    let (sakura_tx, sakura_rx) = mpsc::channel::<TalkCommand>();
    drop(sakura_rx); // 送出は必ず Err。

    let events = capture(|| {
        // 3 形すべてが同一の失敗規律（error! ＋継続）を通る。
        send_talk_command(
            &sakura_tx,
            TalkCommand::Start(StartTalk::new(TalkId(1), r"\e")),
        );
        send_talk_command(
            &sakura_tx,
            TalkCommand::ResolveChoice {
                talk_id: TalkId(1),
                id: "x".to_string(),
            },
        );
        send_talk_command(&sakura_tx, TalkCommand::CancelChoice { talk_id: TalkId(1) });
    });

    assert_logged(&events, Level::ERROR, "talk_command_send_failed");
    // 3 回とも記録される（黙って捨てる経路が 1 本も無い・log-first）。
    assert_eq!(
        events
            .iter()
            .filter(|e| e.event.as_deref() == Some("talk_command_send_failed"))
            .count(),
        3,
        "3 形すべての送出失敗が個別に記録されるべき（沈黙の失敗経路なし）"
    );
}

// --- 7. egress チョークポイント判断分岐檻 ---
//
// SHIORI へ出る唯一の実行点 `round_trip_request` を**直接**呼び、送出 ID の許可判定という
// 入力依存の判断分岐を両側から檻に入れる（test-only-decision-branches-not-proven-wiring）。
// ヘルパは同期関数ゆえログはテストスレッドで発行され `log_capture::capture` で確実に捕捉される。

// (a) 許可 ID（OnBoot）→ チャネルへ送出され、送出前の wire 証跡 trace! が残る。
#[test]
fn allowed_event_id_is_sent_and_wire_trace_logged() {
    let (shiori_tx, rec_rx, shiori_handle) = spawn_mock_shiori(benign);

    let mut outcome: Option<ShioriOutcome> = None;
    let events = capture(|| {
        outcome = Some(round_trip_request(&shiori_tx, probe_get_call()));
    });

    assert!(
        matches!(outcome, Some(ShioriOutcome::NoContent)),
        "許可 ID の GET は送出され mock の良性応答が返るべき"
    );
    assert_eq!(
        rec_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("許可 ID はチャネルへ送出され mock が受領するはず"),
        Recorded::Get("OnBoot".to_string())
    );
    assert_logged(&events, Level::TRACE, "shiori_request");
    // 出どころの 3 項目（運行表のイベント＝areka・internal・local）。
    let request = events
        .iter()
        .find(|e| e.event.as_deref() == Some("shiori_request"))
        .expect("shiori_request");
    let field = |name: &str| request.fields.get(name).map(String::as_str);
    assert_eq!(field("sender"), Some("areka"));
    assert_eq!(field("sender_type"), Some("internal"));
    assert_eq!(field("security_level"), Some("local"));

    drop(shiori_tx);
    drop(shiori_handle);
}

// (b) 禁止 ID（OnTalk／OnHour）→ 送出されず error! を残し Failed(Internal) へ写像される。
//     チャネルへ何も届かないことを保持した record Receiver の try_recv=Empty で確認する。
#[test]
fn forbidden_event_id_is_not_sent_maps_to_internal_and_logs_error() {
    for forbidden in ["OnTalk", "OnHour"] {
        let (shiori_tx, rec_rx, shiori_handle) = spawn_mock_shiori(benign);

        let mut outcome: Option<ShioriOutcome> = None;
        let events = capture(|| {
            outcome = Some(round_trip_request(
                &shiori_tx,
                get(EventId::Static(forbidden), &["master"]),
            ));
        });

        assert!(
            matches!(
                outcome,
                Some(ShioriOutcome::Failed(ShioriFailure::Internal(_)))
            ),
            "{forbidden} は送出せず Failed(Internal) へ写像されるべき"
        );
        assert_logged(&events, Level::ERROR, "event_id_not_allowed");
        assert!(
            rec_rx.try_recv().is_err(),
            "{forbidden} はチャネルへ送出されてはならない（Req3.2）"
        );

        drop(shiori_tx);
        drop(shiori_handle);
    }
}

// --- 8. boot prefetch → ResourceSink 同期呼出 ---
//
// アクター経路（spawn_kanade）で boot を駆動し、username リソース照会（prefetch）が
// (i) OnInitialize NOTIFY の後・OnFirstBoot GET の前に mock shiori へ 1 回だけ届き、
// (ii) その応答（Value）が注入 ResourceSink へ `("username", Value(..))` として同期的に渡る
// ことを観測する。sink は別スレッド（kanade アクター）から呼ばれるため Arc<Mutex<Vec>> に記録する。

#[test]
fn boot_prefetch_issues_username_between_initialize_and_firstboot_and_calls_sink() {
    use crate::schedule::resources::{ResourceOutcome, ResourceSink};
    use std::sync::{Arc, Mutex};

    let (shiori_tx, rec_rx, shiori_handle) = spawn_mock_shiori(|rec| match rec {
        Recorded::Notify(_) => ShioriOutcome::Notified,
        Recorded::Unload => ShioriOutcome::Unloaded,
        Recorded::Get(id) if id == "username" => {
            ShioriOutcome::Value("bob".to_string(), areka_talk::SecurityLevel::Local)
        }
        Recorded::Get(_) => ShioriOutcome::NoContent,
        Recorded::Close => ShioriOutcome::Notified,
    });
    let (sakura_tx, _sakura_rx) = mpsc::channel::<TalkCommand>();

    let seen: Arc<Mutex<Vec<(&'static str, ResourceOutcome)>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_body = Arc::clone(&seen);
    let sink: ResourceSink =
        Box::new(move |id, outcome| seen_body.lock().unwrap().push((id, outcome)));

    let (kanade_tx, kanade_handle) = spawn_kanade(config(), shiori_tx, sakura_tx, sink);

    kanade_tx.send(KanadeMsg::Boot).expect("send Boot");
    kanade_tx.send(KanadeMsg::Close).expect("send Close");
    drop(kanade_tx);

    run_bounded(
        "kanade join after Boot+Close",
        Duration::from_secs(5),
        move || {
            kanade_handle
                .join()
                .expect("kanade stops cleanly after boot prefetch");
        },
    );

    let mut seq: Vec<Recorded> = Vec::new();
    let default_positions = &*crate::schedule::resource_id::BOOT_DEFAULT_POSITION_IDS;
    while seq.len() < 3 + default_positions.len() {
        match rec_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(r) => seq.push(r),
            Err(_) => break,
        }
    }
    let mut expected = vec![
        Recorded::Notify("OnInitialize".to_string()),
        Recorded::Get("username".to_string()),
    ];
    expected.extend(
        default_positions
            .iter()
            .map(|id| Recorded::Get(id.as_str().to_string())),
    );
    expected.push(Recorded::Get("OnFirstBoot".to_string()));
    assert_eq!(
        seq, expected,
        "prefetch（username と既定位置の GET）は OnInitialize 後・OnFirstBoot 前に 1 回ずつ届く"
    );

    let calls = seen.lock().unwrap().clone();
    assert_eq!(
        calls,
        vec![("username", ResourceOutcome::Value("bob".to_string()))],
        "ResourceSink は ('username', Value(\"bob\")) でちょうど 1 回呼ばれるべき（R4.1）"
    );

    drop(shiori_handle);
}

#[test]
fn called_boot_sends_on_ghost_called_as_the_boot_root() {
    use crate::change::{BootOrigin, ChangedFrom};

    let (shiori_tx, rec_rx, shiori_handle) = spawn_mock_shiori(benign);
    let (sakura_tx, _sakura_rx) = mpsc::channel::<TalkCommand>();
    let mut cfg = config();
    cfg.first_boot = false;
    cfg.boot_origin = BootOrigin::Called(ChangedFrom {
        sakura_name: "かなで".to_string(),
        script: r"\0じゃあね\e".to_string(),
        name: "Kanade Ghost".to_string(),
        dir: r"C:\areka\ghost\kanade".to_string(),
    });

    let (kanade_tx, kanade_handle) = spawn_kanade(cfg, shiori_tx, sakura_tx, noop_sink());
    kanade_tx.send(KanadeMsg::Boot).expect("send Boot");
    kanade_tx.send(KanadeMsg::Close).expect("send Close");
    drop(kanade_tx);
    run_bounded("kanade join", Duration::from_secs(5), move || {
        kanade_handle.join().expect("kanade stops cleanly");
    });

    let mut seq: Vec<Recorded> = Vec::new();
    while let Ok(r) = rec_rx.recv_timeout(Duration::from_secs(1)) {
        seq.push(r);
    }
    assert!(
        seq.contains(&Recorded::Get("OnGhostCalled".to_string())),
        "呼ばれた起動は OnGhostCalled を根として送るはず（実際 {seq:?}）"
    );
    assert!(!seq.contains(&Recorded::Get("OnFirstBoot".to_string())));
    drop(shiori_handle);
}

// --- 9. egress ガードの出所カテゴリ分岐 ---
//
// submit ガードが `EventId` の出所カテゴリで分かれることを、両カテゴリの実送出パスから
// 檻に入れる。スケジューラ起源（`Static`）は固定表 ∨ リソース表——`OnTalk`／`OnHour`
// の恒久禁止はセクション 7 (b) が見る——選択起源（`Choice`）は `On` 接頭のみで受理し、
// 恒久禁止 ID であっても逐語で送出される（恒久禁止の根拠は選択起源に該当しない）。

/// テスト用の選択起源 GET 呼出（任意名イベント・[`EventId::Choice`]）。
fn probe_choice_call(id: &str) -> ShioriCall {
    get(EventId::Choice(id.to_string()), &[])
}

// (a) 選択起源の恒久禁止 ID（OnTalk／OnHour）→ ガードを通過して逐語で送出される。
//     同じ ID がスケジューラ起源では拒否されること（セクション 7 (b) の既存檻）と対になる、
//     完了状態が要求する「両方向」の許可側。
#[test]
fn choice_origin_scheduler_forbidden_ids_are_sent_verbatim() {
    for forbidden_for_scheduler in ["OnTalk", "OnHour"] {
        let (shiori_tx, rec_rx, shiori_handle) = spawn_mock_shiori(benign);

        let outcome = round_trip_request(&shiori_tx, probe_choice_call(forbidden_for_scheduler));

        assert!(
            matches!(outcome, ShioriOutcome::NoContent),
            "{forbidden_for_scheduler} は選択起源なら送出され mock の良性応答が返るべき（Req2.9）"
        );
        assert_eq!(
            rec_rx
                .recv_timeout(Duration::from_secs(5))
                .expect("選択起源の許可 ID はチャネルへ送出され mock が受領するはず"),
            Recorded::Get(forbidden_for_scheduler.to_string())
        );

        drop(shiori_tx);
        drop(shiori_handle);
    }
}

// (b) 選択起源の `On` 非接頭 ID → 送出されず `event_id_not_allowed` を記録して
//     Failed(Internal) へ写像される（受理規則違反も従来どおりの拒否語彙）。
#[test]
fn choice_origin_without_on_prefix_is_not_sent_and_logs_error() {
    for rejected in ["foo", "on", ""] {
        let (shiori_tx, rec_rx, shiori_handle) = spawn_mock_shiori(benign);

        let mut outcome: Option<ShioriOutcome> = None;
        let events = capture(|| {
            outcome = Some(round_trip_request(&shiori_tx, probe_choice_call(rejected)));
        });

        assert!(
            matches!(
                outcome,
                Some(ShioriOutcome::Failed(ShioriFailure::Internal(_)))
            ),
            "{rejected:?} は On 接頭でないゆえ送出せず Failed(Internal) へ写像されるべき"
        );
        assert_logged(&events, Level::ERROR, "event_id_not_allowed");
        assert!(
            rec_rx.try_recv().is_err(),
            "{rejected:?} はチャネルへ送出されてはならない"
        );

        drop(shiori_tx);
        drop(shiori_handle);
    }
}

// (c) 境界入力: 選択起源の `"On"` 単独は受理され送出される（接頭辞判定ただ 1 条件の境界）。
#[test]
fn choice_origin_bare_on_is_accepted_and_sent() {
    let (shiori_tx, rec_rx, shiori_handle) = spawn_mock_shiori(benign);

    let outcome = round_trip_request(&shiori_tx, probe_choice_call("On"));

    assert!(
        matches!(outcome, ShioriOutcome::NoContent),
        "\"On\" 単独は On 接頭ゆえ受理され送出されるべき（境界入力）"
    );
    assert_eq!(
        rec_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("\"On\" はチャネルへ送出され mock が受領するはず"),
        Recorded::Get("On".to_string())
    );

    drop(shiori_tx);
    drop(shiori_handle);
}

// (d) 選択関連の固定 3 ID は**スケジューラ起源**（`Static`）として送出される。
#[test]
fn choice_fixed_ids_pass_the_static_guard_and_are_sent() {
    for id in ["OnChoiceSelectEx", "OnChoiceSelect", "OnChoiceTimeout"] {
        let (shiori_tx, rec_rx, shiori_handle) = spawn_mock_shiori(benign);

        let outcome = round_trip_request(&shiori_tx, get(EventId::Static(id), &["ID"]));

        assert!(
            matches!(outcome, ShioriOutcome::NoContent),
            "{id} は許可表に載ったため Static ガードを通過して送出されるべき（DD-2）"
        );
        assert_eq!(
            rec_rx
                .recv_timeout(Duration::from_secs(5))
                .expect("固定 3 ID はチャネルへ送出され mock が受領するはず"),
            Recorded::Get(id.to_string())
        );

        drop(shiori_tx);
        drop(shiori_handle);
    }
}

// --- 10. Action → TalkCommand 写像 ---
//
// drive の Action バッチ実行本体（[`execute_actions`]）を**直接**呼び、選択系 2 Action が
// `TalkCommand::{ResolveChoice, CancelChoice}` へそのまま包まれて単一チャンネルへ出ることを
// 実行で観測する。発行点は `ResolveChoice`＝選択調停（steady）・`CancelChoice`
// ＝タイムアウト解除（steady）と別々の入力に分かれており、`step` 経由では 3 形を
// 1 バッチに揃えて駆動できない（順序保存の契約は 1 バッチでしか観測できない）。写像を担う
// 実コードはここで通る（檻専用の写像を別に作らない）。

/// 檻用の talk 指示 3 形バッチ（投函順が下流での観測順である＝順序保存の契約）。
fn talk_action_batch() -> Vec<Action> {
    use crate::talk::{StartTalk, TalkId};
    vec![
        Action::ResolveChoice {
            talk_id: TalkId(7),
            id: "OnMenu".to_string(),
        },
        Action::StartTalk(StartTalk::new(TalkId(8), r"\0next\e")),
        Action::CancelChoice { talk_id: TalkId(8) },
    ]
}

#[test]
fn choice_actions_map_to_talk_commands_and_preserve_order() {
    use crate::talk::TalkId;

    let (shiori_tx, _rec_rx, shiori_handle) = spawn_mock_shiori(benign);
    let (sakura_tx, sakura_rx) = mpsc::channel::<TalkCommand>();

    // 停止通知は結線しない（`None`）——本檻の対象は talk 指示の写像であり、停止経路は通らない。
    let result = execute_actions(
        talk_action_batch(),
        &shiori_tx,
        &sakura_tx,
        &noop_sink(),
        None,
        (None, None, None),
    );

    assert!(
        result.last_reply.is_none(),
        "talk 指示は SHIORI 往復を起こさない（再投入対象にならない）"
    );
    assert!(!result.stop, "talk 指示は停止要求ではない");

    let got: Vec<TalkCommand> = sakura_rx.try_iter().collect();
    assert_eq!(got.len(), 3, "3 形すべてが同一チャンネルへ送出される");
    match &got[0] {
        TalkCommand::ResolveChoice { talk_id, id } => {
            assert_eq!(
                *talk_id,
                TalkId(7),
                "ResolveChoice の talk_id をそのまま包む"
            );
            assert_eq!(id, "OnMenu", "ResolveChoice の id をそのまま包む");
        }
        other => panic!("commands[0] は ResolveChoice のはず: {other:?}"),
    }
    match &got[1] {
        TalkCommand::Start(start) => {
            assert_eq!(start.talk_id, TalkId(8), "既存 StartTalk 写像は不変");
            assert_eq!(start.script, r"\0next\e");
        }
        other => panic!("commands[1] は Start のはず: {other:?}"),
    }
    match &got[2] {
        TalkCommand::CancelChoice { talk_id } => {
            assert_eq!(
                *talk_id,
                TalkId(8),
                "CancelChoice の talk_id をそのまま包む"
            );
        }
        other => panic!("commands[2] は CancelChoice のはず: {other:?}"),
    }

    drop(shiori_tx);
    drop(shiori_handle);
}

// 送出失敗（受信端 drop）でも `error!(talk_command_send_failed)` を残して**バッチ実行は継続**する
// （選択・再生の失敗でゴーストを終了させない）。継続の証跡として、
// 失敗する talk 指示 2 件の**後ろ**に置いた ShioriUnload が実行され last_reply が満ちることを見る。
#[test]
fn talk_command_send_failure_does_not_abort_the_action_batch() {
    use crate::talk::TalkId;

    let (shiori_tx, _rec_rx, shiori_handle) = spawn_mock_shiori(benign);
    let (sakura_tx, sakura_rx) = mpsc::channel::<TalkCommand>();
    drop(sakura_rx); // talk 指示の送出は必ず Err。

    let mut result: Option<BatchResult> = None;
    let events = capture(|| {
        result = Some(execute_actions(
            vec![
                Action::ResolveChoice {
                    talk_id: TalkId(7),
                    id: "OnMenu".to_string(),
                },
                Action::CancelChoice { talk_id: TalkId(7) },
                Action::ShioriUnload,
            ],
            &shiori_tx,
            &sakura_tx,
            &noop_sink(),
            // 停止通知は結線しない（`None`）——本檻の対象は talk 指示の送出失敗の記録である。
            None,
            (None, None, None),
        ));
    });

    assert_logged(&events, Level::ERROR, "talk_command_send_failed");
    assert_eq!(
        events
            .iter()
            .filter(|e| e.event.as_deref() == Some("talk_command_send_failed"))
            .count(),
        2,
        "選択系 2 形の送出失敗が個別に記録される（沈黙の失敗経路なし）"
    );
    let result = result.expect("execute_actions returns");
    assert!(
        matches!(result.last_reply, Some((ShioriOutcome::Unloaded, "Unload"))),
        "送出失敗の後ろに置いた Action も実行される＝バッチは中断しない（運行継続）"
    );
    assert!(!result.stop);

    drop(shiori_tx);
    drop(shiori_handle);
}

// --- 11. 有界の待ちの報告: 閉包の panic を時間切れ（possible hang）と取り違えない ---

#[test]
#[should_panic(expected = "panicked")]
fn run_bounded_reports_a_panic_as_a_panic() {
    run_bounded("panicking closure", Duration::from_secs(5), || {
        panic!("boom");
    });
}

// --- 12. 受けた答えは外の口へゴースト名つきで届き、最後の返事を変えない ---

#[test]
fn answered_reaches_the_outlet_with_the_ghost_name_and_keeps_last_reply() {
    use crate::answer::{AcceptedAnswer, AnswerKind};
    use crate::answer_test_support::{answers_for, install_recording_outlet};

    install_recording_outlet();
    let ghost = "actor-answered-ghost";
    let answer = AcceptedAnswer {
        kind: AnswerKind::Choice,
        id: "OnYes".to_string(),
        text: "はい".to_string(),
        references: vec!["r3".to_string()],
        scope: 1,
        to_ghost: true,
    };
    let (shiori_tx, _rec_rx, shiori_handle) = spawn_mock_shiori(benign);
    let (sakura_tx, _sakura_rx) = mpsc::channel::<TalkCommand>();
    let seams = TranslateSeams::passthrough();

    let result = execute_batch(
        &State::initial(),
        vec![Action::ShioriUnload, Action::Answered(answer.clone())],
        &shiori_tx,
        &sakura_tx,
        &noop_sink(),
        None,
        (None, None, None),
        &seams,
        None,
        None,
        ghost,
    );

    assert_eq!(answers_for(ghost), vec![answer]);
    assert!(matches!(
        result.last_reply,
        Some((ShioriOutcome::Unloaded, "Unload"))
    ));
    assert!(!result.stop);

    drop(shiori_tx);
    drop(shiori_handle);
}
