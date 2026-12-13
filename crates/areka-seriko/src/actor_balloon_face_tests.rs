//! バルーンに在る面の集まりの知らせの決定論テスト。

use super::test_support::*;
use super::*;
use crate::SkinFacts;
use crate::output::MockSurfaceOutput;
use crate::table::AnimationTable;
use dola::cue::{CueFinding, CueProbe, CueSink};
use dola::time::testing::{at_ms, ms};
use std::sync::{Arc, Mutex};

type Faces = BTreeMap<ActorKey, BTreeSet<u32>>;

fn faces(scopes: &[(&str, &[u32])]) -> Faces {
    scopes
        .iter()
        .map(|(scope, ids)| (ActorKey::from(*scope), ids.iter().copied().collect()))
        .collect()
}

fn facts(balloons: &[(u32, &[u32])]) -> SkinFacts {
    SkinFacts::new(
        BTreeMap::new(),
        BTreeMap::new(),
        balloons
            .iter()
            .map(|(scope, ids)| (*scope, ids.iter().copied().collect()))
            .collect(),
    )
}

fn balloon_cue(key: &str) -> TalkCue {
    cue(
        ms(0),
        "0",
        CueCommand::BalloonSurface { key: key.into() },
        ms(0),
    )
}

fn balloon_replace() -> SerikoReplace {
    SerikoReplace::Balloon {
        epoch: 1,
        at: at_ms(0),
        balloon_tables: BTreeMap::from([(ActorKey::from("0"), AnimationTable::empty())]),
        keep: keep_both(),
    }
}

/// 送り口に `send` を流し、受け口に届いた知らせを順に返す。
fn delivered(send: impl FnOnce(&mut SerikoSink)) -> Vec<SerikoMsg> {
    let (tx, rx) = areka_actor::retained_channel::<SerikoMsg>();
    let mut sink = SerikoSink::new(tx);
    send(&mut sink);
    drop(sink);
    std::iter::from_fn(|| rx.recv().ok()).collect()
}

/// 事実を据えると、その面の集まりが 1 通届く。空の集まりのスコープは載らない。
#[test]
fn set_facts_delivers_balloon_faces_without_empty_sets() {
    let msgs = delivered(|sink| sink.set_facts(facts(&[(0, &[0, 2]), (1, &[]), (2, &[0])])));
    let [SerikoMsg::BalloonFaces(got)] = msgs.as_slice() else {
        panic!("面の集まり 1 通だけのはず: {msgs:?}");
    };
    assert_eq!(*got, faces(&[("0", &[0, 2]), ("2", &[0])]));
}

/// 差し替えは、新しい事実の面の集まりを依頼と同じ 1 通に載せる（空の集まりのスコープは載らない）。
#[test]
fn send_replace_carries_the_new_balloon_faces_in_the_same_message() {
    let msgs = delivered(|sink| {
        assert!(sink.send_replace(balloon_replace(), facts(&[(0, &[0, 4]), (1, &[])])));
    });
    let [SerikoMsg::Replace { balloon_faces, .. }] = msgs.as_slice() else {
        panic!("差し替えの依頼 1 通だけのはず: {msgs:?}");
    };
    assert_eq!(*balloon_faces, faces(&[("0", &[0, 4])]));
}

/// 集まりだけを送ると、合図と同じ列に送った順で並ぶ。
#[test]
fn balloon_faces_keep_their_place_between_cues() {
    let msgs = delivered(|sink| {
        sink.emit(balloon_cue("2"));
        sink.send_balloon_faces(faces(&[("0", &[0])]));
        sink.emit(balloon_cue("4"));
    });
    let [
        SerikoMsg::Cue(_),
        SerikoMsg::BalloonFaces(got),
        SerikoMsg::Cue(_),
        SerikoMsg::TalkEnded,
    ] = msgs.as_slice()
    else {
        panic!("合図・集まり・合図・トークの終わりの順のはず: {msgs:?}");
    };
    assert_eq!(*got, faces(&[("0", &[0])]));
}

/// 集まりだけを送っても、合図の判定は据えた事実のまま（据える前は判定しない）。
#[test]
fn send_balloon_faces_leaves_the_judging_facts_alone() {
    let found = Arc::new(Mutex::new(Vec::new()));
    let sink_of_found = Arc::clone(&found);
    let probe = CueProbe::new(move |f: CueFinding| sink_of_found.lock().unwrap().push(f.point));
    let count = || found.lock().unwrap().len();
    delivered(|sink| {
        sink.send_balloon_faces(faces(&[("0", &[0])]));
        sink.emit_with(balloon_cue("9"), &probe);
        assert_eq!(count(), 0, "据える前は判定しない");
        sink.set_facts(facts(&[(0, &[0])]));
        sink.send_balloon_faces(faces(&[("0", &[0, 9])]));
        sink.emit_with(balloon_cue("9"), &probe);
        assert_eq!(count(), 1, "据えた事実に面 9 は無い");
    });
}

/// 届いた集まりに出ている面が無くても、前の面を選び直すだけで、出ている面・指令・警告は変わらない。
#[test]
fn arrival_reselects_silently() {
    let mut rig = ActorRig::with_config(SerikoLoopConfig::disabled());
    assert_eq!(rig.hear(balloon_cue("4")).len(), 1);
    let scope = ActorKey::from("0");
    assert_eq!(rig.states.selected_balloon_face(&scope), 4);

    let (logs, cmds) =
        capture_logs_flow(|| rig.send(SerikoMsg::BalloonFaces(faces(&[("0", &[0, 2])]))));

    assert_eq!(cmds, [], "指令は 0 件");
    assert!(
        !logs.contains("level=WARN") && !logs.contains("level=ERROR"),
        "警告も誤りも 0 件: {logs}"
    );
    assert_eq!(rig.states.surface_of(&scope, Slot::Balloon), Some(4));
    assert_eq!(rig.states.selected_balloon_face(&scope), 0);
}

/// 受け口が消えた後に送ると、誤りでなく `debug!` を 1 件残して戻る。
#[test]
fn balloon_faces_after_actor_stopped_log_debug() {
    let (sink, handle) = spawn_seriko(
        tiny_resolver(),
        crate::DefaultBinds::default(),
        BindResolver::empty(),
        SerikoLoopConfig::disabled(),
        MockSurfaceOutput::new(),
    );
    sink.close().unwrap();
    handle.join().unwrap();

    let sends: [&dyn Fn(); 2] = [&|| sink.send_balloon_faces(faces(&[("0", &[0])])), &|| {
        sink.set_facts(facts(&[(0, &[0])]))
    }];
    for send in sends {
        let logs = capture_text(send);
        assert_eq!(
            logs.matches("面の集まりを配送できず").count(),
            1,
            "1 件: {logs}"
        );
        assert_eq!(logs.matches("level=").count(), 1, "ほかは 0 件: {logs}");
        assert!(logs.contains("level=DEBUG"), "debug!: {logs}");
    }
}
