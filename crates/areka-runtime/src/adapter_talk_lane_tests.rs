//! トークの合図から出た指令が、表示の指令の受け口のトークの列を通ること。

use std::collections::BTreeMap;

use areka_emo_compose::{BindSet, PatternState};
use areka_emo_present::PresentCommand;
use areka_sakura::ActorKey;
use areka_seriko::{
    BindResolver, DefaultBinds, DisplayCommand, SerikoLoopConfig, StageNote, SurfaceOutput,
    SurfaceResolver, spawn_seriko,
};
use dola::TimeSpan;
use dola::cue::{CueCommand, CueSink, TalkCue};
use dola::time::testing::at_ms;

use super::PresentBridge;
use crate::frame::test_support::{capture_logs, count_level};

fn show(surface_id: u32) -> DisplayCommand {
    DisplayCommand::Show {
        scope: ActorKey::from("0"),
        surface_id,
        binds: BindSet::default(),
        pattern: PatternState::default(),
    }
}

/// 受け口に着いた順に、(面の番号, そこまでにトークの列から取った数) を並べる。
fn arrivals(rx: &areka_actor::RetainedReceiver<PresentCommand>) -> Vec<(Option<u32>, u64)> {
    std::iter::from_fn(|| rx.try_recv().ok())
        .map(|cmd| {
            let surface_id = match cmd {
                PresentCommand::ShowSurface { surface_id, .. } => Some(surface_id),
                _ => None,
            };
            (surface_id, rx.burst_taken())
        })
        .collect()
}

#[test]
fn send_talk_delivers_through_the_talk_lane_in_order_with_send() {
    let (tx, rx) = areka_actor::retained_channel::<PresentCommand>();
    let mut bridge = PresentBridge::new(tx);
    bridge.send(show(1));
    let steady = rx.capacity();
    bridge.send_talk(show(2));
    bridge.send_talk(DisplayCommand::Hide {
        scope: ActorKey::from("0"),
    });
    bridge.send(show(3));
    assert_eq!(rx.capacity(), steady, "トークの道は定常の列を伸ばさない");
    assert!(rx.burst_capacity() >= 2);

    assert_eq!(
        arrivals(&rx),
        [(Some(1), 0), (Some(2), 1), (None, 2), (Some(3), 2)]
    );
}

#[test]
fn send_talk_drops_an_unmappable_scope_with_one_warning_like_send() {
    let (tx, rx) = areka_actor::retained_channel::<PresentCommand>();
    let mut bridge = PresentBridge::new(tx);
    let logs = capture_logs(|| {
        bridge.send_talk(DisplayCommand::Hide {
            scope: ActorKey::from("側"),
        });
    });
    assert!(rx.try_recv().is_err());
    assert_eq!(rx.burst_capacity(), 0);
    assert_eq!(count_level(&logs, "WARN"), 1, "{logs:?}");
}

#[test]
fn a_cue_handled_by_the_seriko_actor_reaches_the_talk_lane_and_a_stage_note_the_steady_lane() {
    let (tx, rx) = areka_actor::retained_channel::<PresentCommand>();
    let (sink, handle) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        DefaultBinds::uniform(BindSet::default()),
        BindResolver::empty(),
        SerikoLoopConfig::disabled(),
        PresentBridge::new(tx),
    );
    let mut talk = sink.clone();
    talk.emit(TalkCue::scheduled(
        at_ms(0),
        TimeSpan::ZERO,
        ActorKey::from("0"),
        CueCommand::ShowSurface { id: 7 },
        TimeSpan::ZERO,
    ));
    drop(talk);
    sink.send_stage(
        StageNote::Balloon {
            scope: ActorKey::from("0"),
            open: true,
            face: 0,
            generation: 1,
        },
        at_ms(0),
    );
    sink.close().expect("アクターは生きている");
    handle.join().expect("Close で終わる");

    assert_eq!(arrivals(&rx), [(Some(7), 1), (None, 1)]);
}
