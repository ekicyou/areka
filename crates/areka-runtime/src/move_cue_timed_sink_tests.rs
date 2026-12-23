// 受け口の選び方の腕・合図の印・区切りを解く札のテスト。

use super::*;
use crate::frame::test_support::capture_logs;
use crate::frame::test_support::zero_clock;
use crate::look_cue_args::{LookValue, ScalingDirective};
use crate::talk_clock::{controllable_clock, set_now};
use areka_ghost::sink::BootCueSink;
use areka_kanade::talk::{FlowId, ReleaseLine, ScriptOrigin, TalkMeta};
use dola::cue::ActorKey;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};

const FIRE: TimePoint = TimePoint::from_ticks(12_345);

fn ms(n: i64) -> TimeSpan {
    TimeSpan::try_from_ticks(n * 10_000).expect("範囲の中")
}

fn cue_at(actor: &str, name: &str, tokens: &[&str]) -> TalkCue {
    TalkCue::scheduled(
        FIRE,
        TimeSpan::ZERO,
        ActorKey::from(actor),
        CueCommand::command_carrier(name, tokens.iter().map(|s| s.to_string()).collect()),
        TimeSpan::ZERO,
    )
}

/// 札が送った解く指示（流れの識別・時刻）の受け端。
type Released = Receiver<(FlowId, TimePoint)>;

/// 送った解く指示を受ける送り口。
fn release_line() -> (ReleaseLine, Released) {
    let (tx, rx) = channel();
    (
        ReleaseLine::new(move |flow, at| tx.send((flow, at)).is_ok()),
        rx,
    )
}

/// 解く指示の送り口と差し込んだ時計を持ち、トーク 7 を受け持つ複製。
fn talking_sink() -> (
    Box<dyn BootCueSink>,
    Receiver<PositionCue>,
    Released,
    Arc<Mutex<TimePoint>>,
) {
    let (tx, rx) = channel::<PositionCue>();
    let (line, released) = release_line();
    let (wall, clock) = controllable_clock();
    let mut registered = MoveCueSink::new(tx, clock);
    registered.bind_release_line(&line);
    let mut sink = registered.clone_box();
    sink.begin_talk(TalkId(7), ScriptOrigin::GHOST, &TalkMeta::default());
    (sink, rx, released, wall)
}

/// 札を 1 枚持つ合図を送らせ、その札を返す（終わりの時刻は FIRE + 500ms）。
fn token_of(sink: &mut dyn BootCueSink, rx: &Receiver<PositionCue>) -> ReleaseToken {
    let sent = emit_one(
        sink,
        rx,
        cue_at("0", "move", &["--X=10", "--time=500", "--event=OnDone"]),
    );
    let PositionCue::Move { release, .. } = sent else {
        panic!("移動の指令のはず: {sent:?}");
    };
    release.expect("ID つきの同期の移動は札を持つ")
}

fn dropped_lines(logs: &[String]) -> Vec<&String> {
    logs.iter()
        .filter(|l| l.contains("move_release_dropped"))
        .collect()
}

fn emit_one(sink: &mut dyn BootCueSink, rx: &Receiver<PositionCue>, cue: TalkCue) -> PositionCue {
    sink.emit(cue);
    let sent = rx.try_recv().expect("1 件送る");
    assert!(
        matches!(rx.try_recv(), Err(TryRecvError::Empty)),
        "送るのは 1 件"
    );
    sent
}

#[test]
fn move_carries_stamp_motion_and_sync_mode() {
    let (mut sink, rx, _released, _wall) = talking_sink();
    let sent = emit_one(
        sink.as_mut(),
        &rx,
        cue_at("1", "move", &["--X=10", "--time=500"]),
    );
    let PositionCue::Move {
        directive,
        motion,
        mode,
        stamp,
        release,
    } = sent
    else {
        panic!("移動の指令のはず: {sent:?}");
    };
    assert_eq!(directive.scope, 1);
    assert_eq!(directive.x, AxisSpec::Px(10));
    assert_eq!(motion.duration, ms(500));
    assert_eq!(mode, MoveMode::Sync { event: None });
    assert_eq!(
        stamp,
        CueStamp {
            fire_time: FIRE,
            flow: Some(FlowId::Main(TalkId(7)))
        }
    );
    assert!(
        release.is_none(),
        "ID の無い同期の移動は区切りを置かないので札も無い"
    );
}

#[test]
fn moveasync_is_async_with_event_and_no_token() {
    let (mut sink, rx, _released, _wall) = talking_sink();
    let sent = emit_one(
        sink.as_mut(),
        &rx,
        cue_at(
            "0",
            "moveasync",
            &["--X=10", "--time=500", "--event=OnDone"],
        ),
    );
    let PositionCue::Move { mode, release, .. } = sent else {
        panic!("移動の指令のはず: {sent:?}");
    };
    assert_eq!(
        mode,
        MoveMode::Async {
            event: Some("OnDone".into())
        }
    );
    assert!(release.is_none(), "非同期の移動は区切りを置かない");
}

#[test]
fn moveasync_cancel_is_move_cancel() {
    let (mut sink, rx, _released, _wall) = talking_sink();
    let sent = emit_one(sink.as_mut(), &rx, cue_at("1", "moveasync", &["cancel"]));
    assert_eq!(
        sent,
        PositionCue::MoveCancel {
            scope: 1,
            stamp: CueStamp {
                fire_time: FIRE,
                flow: Some(FlowId::Main(TalkId(7)))
            }
        }
    );
}

#[test]
fn set_scaling_and_alpha_are_selected() {
    let (mut sink, rx, _released, _wall) = talking_sink();
    let sent = emit_one(
        sink.as_mut(),
        &rx,
        cue_at("0", "set", &["scaling", "50", "-100", "--time=200"]),
    );
    let PositionCue::SetScaling {
        directive,
        motion,
        stamp,
    } = sent
    else {
        panic!("倍率の指令のはず: {sent:?}");
    };
    assert_eq!(
        directive,
        ScalingDirective {
            scope: 0,
            x: LookValue::Percent(50.0),
            y: LookValue::Percent(-100.0)
        }
    );
    assert_eq!(motion.duration, ms(200));
    assert_eq!(stamp.flow, Some(FlowId::Main(TalkId(7))));

    let sent = emit_one(sink.as_mut(), &rx, cue_at("1", "set", &["alpha", "30"]));
    let PositionCue::SetAlpha {
        directive, stamp, ..
    } = sent
    else {
        panic!("透明度の指令のはず: {sent:?}");
    };
    assert_eq!(directive.scope, 1);
    assert_eq!(directive.value, LookValue::Percent(30.0));
    assert_eq!(stamp.fire_time, FIRE);
}

#[test]
fn copy_forgets_the_talk() {
    let (tx, rx) = channel::<PositionCue>();
    let mut first = MoveCueSink::new(tx, zero_clock()).clone_box();
    first.begin_talk(TalkId(3), ScriptOrigin::GHOST, &TalkMeta::default());
    let mut copy = first.clone_box();
    let sent = emit_one(copy.as_mut(), &rx, cue_at("0", "moveasync", &["cancel"]));
    let PositionCue::MoveCancel { stamp, .. } = sent else {
        panic!("止める指令のはず: {sent:?}");
    };
    assert_eq!(stamp.flow, None, "写しは番号を持ち越さない");
}

#[test]
fn sync_move_with_event_carries_token_once_dropped_releases_once() {
    let (mut sink, rx, released, wall) = talking_sink();
    let sent = emit_one(
        sink.as_mut(),
        &rx,
        cue_at("0", "move", &["--X=10", "--time=500", "--event=OnDone"]),
    );
    let PositionCue::Move { mode, release, .. } = sent else {
        panic!("移動の指令のはず: {sent:?}");
    };
    assert_eq!(
        mode,
        MoveMode::Sync {
            event: Some("OnDone".into())
        }
    );
    let token = release.expect("ID つきの同期の移動は札を持つ");
    assert!(matches!(released.try_recv(), Err(TryRecvError::Empty)));

    set_now(&wall, FIRE + ms(500));
    let logs = capture_logs(|| drop(token));
    assert_eq!(
        released.try_recv(),
        Ok((FlowId::Main(TalkId(7)), FIRE + ms(500)))
    );
    assert!(
        matches!(released.try_recv(), Err(TryRecvError::Empty)),
        "指示は 1 回"
    );
    let dropped = dropped_lines(&logs);
    assert_eq!(dropped.len(), 1, "{logs:?}");
    assert!(dropped[0].contains("level=WARN"), "{logs:?}");
    assert!(dropped[0].contains("reason=\"dropped\""), "{logs:?}");
}

/// 合図の終わりより後に落ちた札は、落ちた時刻で解く（区切りの後を落ちた時刻へ寄せる）。
#[test]
fn late_drop_releases_at_drop_time() {
    let (mut sink, rx, released, wall) = talking_sink();
    let token = token_of(sink.as_mut(), &rx);

    set_now(&wall, FIRE + ms(2_000));
    drop(token);

    assert_eq!(
        released.try_recv(),
        Ok((FlowId::Main(TalkId(7)), FIRE + ms(2_000)))
    );
}

/// 理由を添えて捨てた札は、その理由で 1 行残して 1 回だけ解く。
#[test]
fn discarded_token_logs_its_reason_once() {
    let (mut sink, rx, released, wall) = talking_sink();
    let token = token_of(sink.as_mut(), &rx);

    set_now(&wall, FIRE + ms(700));
    let logs = capture_logs(|| token.discard("superseded"));

    assert_eq!(
        released.try_recv(),
        Ok((FlowId::Main(TalkId(7)), FIRE + ms(700)))
    );
    assert!(matches!(released.try_recv(), Err(TryRecvError::Empty)));
    let dropped = dropped_lines(&logs);
    assert_eq!(dropped.len(), 1, "{logs:?}");
    assert!(dropped[0].contains("reason=\"superseded\""), "{logs:?}");
    assert!(dropped[0].contains("talk=7"), "{logs:?}");
}

/// UI への線で送れなかった合図の札は、送り損ねの理由で解く。
#[test]
fn unsent_cue_releases_with_send_failed() {
    let (mut sink, rx, released, _wall) = talking_sink();
    drop(rx);

    let logs = capture_logs(|| {
        sink.emit(cue_at("0", "move", &["--X=10", "--event=OnDone"]));
    });

    assert_eq!(
        released.try_recv(),
        Ok((FlowId::Main(TalkId(7)), TimePoint::ZERO))
    );
    let dropped = dropped_lines(&logs);
    assert_eq!(dropped.len(), 1, "{logs:?}");
    assert!(dropped[0].contains("reason=\"send_failed\""), "{logs:?}");
}

/// 受け箱が止まった後に落ちた札は、送れなかったことを記録に残すだけで panic しない。
#[test]
fn drop_after_receiver_stopped_is_logged_without_panic() {
    let (mut sink, rx, released, _wall) = talking_sink();
    let token = token_of(sink.as_mut(), &rx);
    drop(released);

    let logs = capture_logs(|| drop(token));

    let dropped = dropped_lines(&logs);
    assert_eq!(dropped.len(), 1, "{logs:?}");
    assert!(dropped[0].contains("sent=false"), "{logs:?}");
}

#[test]
fn handed_over_token_sends_nothing_on_drop() {
    let (mut sink, rx, released, _wall) = talking_sink();
    let handle = token_of(sink.as_mut(), &rx).hand_over();
    assert_eq!(handle.flow(), FlowId::Main(TalkId(7)));
    assert!(
        matches!(released.try_recv(), Err(TryRecvError::Empty)),
        "渡した札は落ちても何も送らない"
    );
    handle.release(FIRE).expect("線は生きている");
    assert_eq!(released.try_recv(), Ok((FlowId::Main(TalkId(7)), FIRE)));
}

#[test]
fn no_token_without_talk_number() {
    let (tx, rx) = channel::<PositionCue>();
    let (line, _released) = release_line();
    let mut sink = MoveCueSink::new(tx, zero_clock());
    sink.bind_release_line(&line);
    let sent = emit_one(
        &mut sink,
        &rx,
        cue_at("0", "move", &["--X=1", "--event=OnDone"]),
    );
    let PositionCue::Move { release, .. } = sent else {
        panic!("移動の指令のはず: {sent:?}");
    };
    assert!(release.is_none(), "トークの番号が無ければ札を作れない");
}

#[test]
fn look_notes_are_logged_one_line_each() {
    let (mut sink, rx, _released, _wall) = talking_sink();
    let logs = capture_logs(|| {
        sink.emit(cue_at("0", "set", &["alpha", "abc", "--bogus=1"]));
    });
    let PositionCue::SetAlpha { directive, .. } = rx.try_recv().expect("送る") else {
        panic!("透明度の指令のはず");
    };
    assert_eq!(directive.value, LookValue::Keep);
    let noted: Vec<_> = logs
        .iter()
        .filter(|l| l.contains("look_arg_substituted"))
        .collect();
    assert_eq!(noted.len(), 2, "{logs:?}");
    assert!(noted.iter().all(|l| l.contains("level=WARN")), "{logs:?}");
}
