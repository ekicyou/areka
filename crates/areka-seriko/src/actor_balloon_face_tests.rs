//! バルーンに在る面の集まりの知らせと、切り替えの合図に載る面の決定論テスト。

use super::test_support::*;
use super::*;
use crate::SkinFacts;
use crate::looper::tests::{always_fire, cfg, pattern_of};
use crate::output::MockSurfaceOutput;
use crate::table::AnimationTable;
use crate::test_support::table_of;
use dola::cue::{CueFinding, CueProbe, CueSink};
use dola::time::testing::{at_ms, ms};
use log_capture_kit::{CapturedEvent, capture};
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
    balloon_cue_of("0", key)
}

fn balloon_cue_of(scope: &str, key: &str) -> TalkCue {
    cue(
        ms(0),
        scope,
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

/// 面 `n` が同じ番号の `always` を 1 つ持つ表。絵は `n*10+101`（周の頭＝指令に載らない）→ 100 ms 後に
/// `n*10+102` → さらに 100 ms 後に頭へ戻る。
fn animated(ids: &[u32]) -> AnimationTable {
    let mut text = String::new();
    for n in ids {
        let (first, second) = (n * 10 + 101, n * 10 + 102);
        text += &format!(
            "surface{n}\n{{\nanimation{n}.interval,always\n\
             animation{n}.pattern0,overlay,{first},0,0,0\n\
             animation{n}.pattern1,overlay,{second},100,0,0\n\
             animation{n}.pattern2,overlay,{first},100,0,0\n}}\n\
             surface{first}\n{{\n}}\nsurface{second}\n{{\n}}\n"
        );
    }
    table_of(&text)
}

fn animated_tables(scopes: &[(u32, &[u32])]) -> BTreeMap<ActorKey, AnimationTable> {
    scopes
        .iter()
        .map(|(scope, ids)| (ActorKey::from(scope.to_string()), animated(ids)))
        .collect()
}

/// 時刻 1000 に、スコープごとに `scopes` の面を持つバルーンへ切り替える依頼を送る。
fn switch_to(sink: &SerikoSink, scopes: &[(u32, &[u32])]) {
    let balloon_tables = animated_tables(scopes);
    let replace = SerikoReplace::Balloon {
        epoch: 1,
        at: at_ms(1000),
        keep: balloon_tables.keys().cloned().collect(),
        balloon_tables,
    };
    assert!(sink.send_replace(replace, facts(scopes)));
}

type Records = Arc<Mutex<Vec<DisplayCommand>>>;

/// `scopes` の面を持つバルーンで起こした seriko へ `send` を流し、止まるまでに出た指令と記録を返す。
fn played(
    scopes: &[(u32, &[u32])],
    send: impl FnOnce(&mut SerikoSink, &Records),
) -> (Vec<DisplayCommand>, Vec<CapturedEvent>) {
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let mut config = cfg(AnimationTable::empty(), always_fire());
    config.balloon_tables = animated_tables(scopes);
    let ((), events) = capture(|| {
        let (mut sink, handle) = spawn_seriko(
            tiny_resolver(),
            crate::DefaultBinds::default(),
            BindResolver::empty(),
            config,
            out,
        );
        sink.set_facts(facts(scopes));
        sink.send_tick(at_ms(0));
        send(&mut sink, &records);
        sink.close().unwrap();
        handle.join().unwrap();
    });
    let cmds = records.lock().unwrap().clone();
    (cmds, events)
}

/// 警告と誤りの記録を出た順に（スコープ, 頼んだ面, 出した面）で開く。面を替えた警告のほかは 0 件のはず。
fn fell_back(events: &[CapturedEvent]) -> Vec<(&str, &str, &str)> {
    events
        .iter()
        .filter(|e| e.level <= tracing::Level::WARN)
        .map(|e| {
            assert_eq!(e.level, tracing::Level::WARN, "誤りの水準は 0 件: {e:?}");
            assert_eq!(
                e.field_str("event"),
                Some("balloon_switch_face_fell_back"),
                "ほかの警告は 0 件: {e:?}"
            );
            let field = |name| e.field(name).expect("欄が在る");
            (field("scope"), field("missing"), field("to"))
        })
        .collect()
}

/// 切り替えの合図に載った（スコープ, 面）。
type Shows<'a> = Vec<(&'a str, Option<u32>)>;

/// ただ 1 件の切り替えの合図で分けた、前の指令・合図の（スコープ, 面）・後の指令。
fn around_switch(cmds: &[DisplayCommand]) -> (&[DisplayCommand], Shows<'_>, &[DisplayCommand]) {
    let at: Vec<usize> = (0..cmds.len())
        .filter(|&i| matches!(cmds[i], DisplayCommand::Rebased { .. }))
        .collect();
    let [at] = at[..] else {
        panic!("合図は 1 件のはず: {cmds:?}");
    };
    let DisplayCommand::Rebased { shows, .. } = &cmds[at] else {
        unreachable!()
    };
    let shows = shows
        .iter()
        .map(|show| (show.scope.as_str(), show.surface_id))
        .collect();
    (&cmds[..at], shows, &cmds[at + 1..])
}

/// バルーンを見せる指令（だけのはず）の（スコープ, 面, その面の `always` の絵）。
fn balloon_frames(cmds: &[DisplayCommand]) -> Vec<(&str, u32, Option<u32>)> {
    cmds.iter()
        .map(|cmd| {
            let DisplayCommand::ShowBalloon {
                scope, surface_id, ..
            } = cmd
            else {
                panic!("バルーンを見せる指令だけのはず: {cmds:?}");
            };
            let frame = pattern_of(cmd).get(*surface_id);
            (scope.as_str(), *surface_id, frame.map(|f| f.surface_id))
        })
        .collect()
}

/// 出している面 4 の無いバルーンへ切り替えると、合図が面 0 を載せ、後のコマは面 0 の定義で動き、
/// 警告が 1 件残る。止めた再生の記録は、前の面の定義で引いた `debug!` のまま。
#[test]
fn switching_away_from_the_shown_face_moves_the_signal_and_frames_to_face_0() {
    let (cmds, events) = played(&[(0, &[0, 4])], |sink, _| {
        sink.emit(balloon_cue("4"));
        switch_to(sink, &[(0, &[0])]);
        sink.send_tick(at_ms(1100));
    });

    let (before, shows, after) = around_switch(&cmds);
    assert_eq!(balloon_frames(before), [("0", 4, None)]);
    assert_eq!(shows, [("0", Some(0))]);
    assert_eq!(balloon_frames(after), [("0", 0, Some(102))]);
    assert_eq!(fell_back(&events), [("0", "4", "0")]);
    let stops: Vec<_> = events
        .iter()
        .filter(|e| e.message().contains("表の差し替えで捨てた"))
        .map(|e| (e.level, e.field("animation_id")))
        .collect();
    assert_eq!(stops, [(tracing::Level::DEBUG, Some("4"))]);
}

/// 面はスコープごとに選ぶ: 頼んだ面が無いスコープだけが替わって警告を残し、在るスコープと、`\b` が
/// 一度も無いスコープ（面 0）は警告を残さない。
#[test]
fn each_scope_gets_its_own_face_and_only_replaced_scopes_warn() {
    let old: &[(u32, &[u32])] = &[(0, &[0, 4]), (1, &[0, 2]), (2, &[0, 2]), (3, &[0, 2, 4])];
    let (cmds, events) = played(old, |sink, _| {
        sink.emit(balloon_cue_of("0", "4"));
        sink.emit(balloon_cue_of("1", "2"));
        sink.emit(balloon_cue_of("3", "2"));
        switch_to(
            sink,
            &[(0, &[0, 2]), (1, &[0, 2]), (2, &[0, 2]), (3, &[0, 4])],
        );
        sink.send_tick(at_ms(1100));
    });

    let (_, shows, after) = around_switch(&cmds);
    assert_eq!(
        shows,
        [
            ("0", Some(0)),
            ("1", Some(2)),
            ("2", Some(0)),
            ("3", Some(0))
        ]
    );
    assert_eq!(
        balloon_frames(after),
        [
            ("0", 0, Some(102)),
            ("1", 2, Some(122)),
            ("3", 0, Some(102))
        ]
    );
    assert_eq!(fell_back(&events), [("0", "4", "0"), ("3", "2", "0")]);
}

/// `\b[-1]` で隠れたスコープにも前に頼んだ面から選んだ面を載せるが、隠れたままで、見せる指令も
/// アニメーションの指令も出さない。面を替えたら警告は残す。
#[test]
fn hidden_scopes_carry_the_selected_face_but_stay_hidden() {
    let old: &[(u32, &[u32])] = &[(0, &[0, 2]), (1, &[0, 4])];
    let (cmds, events) = played(old, |sink, _| {
        sink.emit(balloon_cue_of("0", "2"));
        sink.emit(balloon_cue_of("1", "4"));
        sink.emit(balloon_cue_of("0", "-1"));
        sink.emit(balloon_cue_of("1", "-1"));
        switch_to(sink, &[(0, &[0, 2]), (1, &[0])]);
        sink.send_tick(at_ms(1100));
    });

    let (_, shows, after) = around_switch(&cmds);
    assert_eq!(shows, [("0", Some(2)), ("1", Some(0))]);
    assert_eq!(after, [], "見せる指令もアニメーションの指令も 0 件");
    assert_eq!(fell_back(&events), [("1", "4", "0")]);
}

/// 依頼より前に並んだ `\b[4]` は、捌かれるのが依頼を送った後でも、前のバルーンの面として出てから
/// 切り替えで面 0 へ替わる。
#[test]
fn a_cue_queued_before_the_request_shows_the_old_face_then_falls_back() {
    let (cmds, events) = played(&[(0, &[0, 2, 4])], |sink, records| {
        // 指令の記録の鍵を持つ間、seriko は最初の指令で止まる＝後の 2 通は必ず列に積まれる。
        let held = records.lock().unwrap();
        sink.emit(balloon_cue("2"));
        sink.emit(balloon_cue("4"));
        switch_to(sink, &[(0, &[0, 2])]);
        drop(held);
        sink.send_tick(at_ms(1100));
    });

    let (before, shows, after) = around_switch(&cmds);
    assert_eq!(balloon_frames(before), [("0", 2, None), ("0", 4, None)]);
    assert_eq!(shows, [("0", Some(0))]);
    assert_eq!(balloon_frames(after), [("0", 0, Some(102))]);
    assert_eq!(fell_back(&events), [("0", "4", "0")]);
}

/// シェルの差し替えは添えた面の集まりを使わない: 出ている面 4 のコマが続き、警告も無く、前の面も
/// 4 のまま（面の集まりの分からない次の切り替えの合図が 4 を載せる）。
#[test]
fn shell_replace_ignores_the_attached_balloon_faces() {
    let (cmds, events) = played(&[(0, &[0, 4])], |sink, _| {
        sink.emit(balloon_cue("4"));
        let replace = SerikoReplace::Shell {
            epoch: 1,
            at: at_ms(50),
            resolver: tiny_resolver(),
            static_binds: crate::DefaultBinds::default(),
            bind_resolver: BindResolver::empty(),
            shell_table: AnimationTable::empty(),
            fallback: crate::ShellSurfaceFallback::default(),
            text_routing: crate::TextRouting::default(),
            keep: keep_both(),
        };
        assert!(sink.send_replace(replace, facts(&[(0, &[0])])));
        sink.send_tick(at_ms(100));
        assert!(sink.send_replace(balloon_replace(), no_facts()));
    });

    let [
        first,
        DisplayCommand::Rebased {
            kind: RebaseKind::Shell,
            ..
        },
        second,
        DisplayCommand::Rebased {
            kind: RebaseKind::Balloon,
            shows,
            ..
        },
    ] = cmds.as_slice()
    else {
        panic!("面・シェルの合図・面・バルーンの合図の順のはず: {cmds:?}");
    };
    assert_eq!(
        balloon_frames(&[first.clone(), second.clone()]),
        [("0", 4, None), ("0", 4, Some(142))]
    );
    assert_eq!(shows.len(), 1);
    assert_eq!(shows[0].surface_id, Some(4));
    assert_eq!(fell_back(&events), []);
}
