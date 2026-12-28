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
    let mut sink = SerikoSink::new(tx, Default::default());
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

/// 警告と誤りの記録を出た順に（スコープ, 頼んだ面, 出した面）で開く。出した面は、切り替えで替えた警告
/// だけが持ち、無い面の `\b` の警告では `None`。この 2 種のほかは 0 件のはず。
fn warned(events: &[CapturedEvent]) -> Vec<(&str, &str, Option<&str>)> {
    events
        .iter()
        .filter(|e| e.level <= tracing::Level::WARN)
        .map(|e| {
            assert_eq!(e.level, tracing::Level::WARN, "誤りの水準は 0 件: {e:?}");
            let field = |name| e.field(name).expect("欄が在る");
            match e.field_str("event") {
                Some("balloon_switch_face_fell_back") => {
                    (field("scope"), field("missing"), Some(field("to")))
                }
                Some("balloon_face_missing") => (field("scope"), field("face"), None),
                _ => panic!("ほかの警告は 0 件のはず: {e:?}"),
            }
        })
        .collect()
}

/// [`warned`] のうち、切り替えで面を替えた警告だけのはずの物。
fn fell_back(events: &[CapturedEvent]) -> Vec<(&str, &str, &str)> {
    warned(events)
        .into_iter()
        .map(|(scope, missing, to)| (scope, missing, to.expect("無い面の `\\b` の警告は 0 件")))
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
            naming_defaults: NamingDefaults::default(),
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

/// 無い面の `\b` は、続けて出た在る面の表示を変えず、1 つにつき警告を 1 件残す（同じ番号の繰り返しも）。
#[test]
fn a_missing_face_cue_shows_nothing_and_warns_once_each() {
    for missing in [&["9"][..], &["9", "8"], &["9", "9"]] {
        let (cmds, events) = played(&[(0, &[0, 2])], |sink, _| {
            sink.emit(balloon_cue("2"));
            for key in missing {
                sink.emit(balloon_cue(key));
            }
        });

        assert_eq!(balloon_frames(&cmds), [("0", 2, None)]);
        let want: Vec<_> = missing.iter().map(|face| ("0", *face, None)).collect();
        assert_eq!(warned(&events), want);
        for e in events.iter().filter(|e| e.level == tracing::Level::WARN) {
            assert!(
                e.message().contains("今のバルーンに無い面"),
                "日本語の文: {e:?}"
            );
        }
    }
}

/// 在る面をまだ知らないスコープの `\b` は、どの番号でもそのまま出し、警告しない。
#[test]
fn a_scope_with_unknown_faces_shows_any_requested_face_without_warning() {
    let (cmds, events) = played(&[(0, &[0])], |sink, _| {
        sink.emit(balloon_cue_of("1", "9"));
    });
    assert_eq!(balloon_frames(&cmds), [("1", 9, None)]);
    assert_eq!(warned(&events), []);
}

/// 面 2: animation0 は `always`（101→102・周期 100）、animation1 は `runonce` で 100 ms 後に 120 を出して
/// animation0 を止め、300 ms に 121、500 ms に 122 を出す。
const RUNONCE_STOPS_ALWAYS: &str = "surface2\n{\n\
    animation0.interval,always\n\
    animation0.pattern0,overlay,101,0,0,0\n\
    animation0.pattern1,overlay,102,50,0,0\n\
    animation0.pattern2,overlay,101,50,0,0\n\
    animation1.interval,runonce\n\
    animation1.pattern0,overlay,120,100,0,0\n\
    animation1.pattern1,stop,0\n\
    animation1.pattern2,overlay,121,200,0,0\n\
    animation1.pattern3,overlay,122,200,0,0\n}\n\
    surface101\n{\n}\nsurface102\n{\n}\nsurface120\n{\n}\nsurface121\n{\n}\nsurface122\n{\n}\n";

/// 再生中の `runonce` と止まった `always` の在る面で、コマの替わり目 300 をまたぐ時刻 350 に無い面を
/// 頼んでも、その合図では指令が出ず、次からの刻みのコマは頼まない時と同じ。
#[test]
fn a_missing_face_cue_leaves_running_and_stopped_animations_alone() {
    // 刻み 60・150・250 の後に `missing` を頼み、刻み 400・450・600 の指令を返す。
    let after = |missing: Option<&str>| {
        let mut config = cfg(AnimationTable::empty(), always_fire());
        config.balloon_tables =
            BTreeMap::from([(ActorKey::from("0"), table_of(RUNONCE_STOPS_ALWAYS))]);
        let mut rig = ActorRig::with_config(config);
        rig.send(SerikoMsg::BalloonFaces(faces(&[("0", &[0, 2])])));
        rig.tick(at_ms(0));
        rig.hear(balloon_cue("2"));
        let cell = |rig: &ActorRig, anim| {
            let pattern = rig
                .states
                .current_pattern(&ActorKey::from("0"), Slot::Balloon);
            pattern.get(anim).map(|f| f.surface_id)
        };
        rig.tick(at_ms(60));
        assert_eq!(cell(&rig, 0), Some(102), "前提: `always` が動いている");
        rig.tick(at_ms(150));
        rig.tick(at_ms(250));
        assert_eq!(
            (cell(&rig, 0), cell(&rig, 1)),
            (None, Some(120)),
            "前提: `always` は止まり `runonce` は再生中"
        );
        if let Some(key) = missing {
            let cmds = rig.hear_fired(at_ms(350), balloon_cue(key));
            assert_eq!(cmds, [], "無い面の合図では何も出ない");
        }
        [400, 450, 600].map(|t| rig.tick(at_ms(t)))
    };

    let untouched = after(None);
    let seen: Vec<_> = untouched
        .iter()
        .flatten()
        .map(|cmd| top_frames(pattern_of(cmd)))
        .collect();
    assert_eq!(seen, [[(1, 121)], [(1, 122)]], "前提: コマが進む");
    assert_eq!(after(Some("9")), untouched);
}

/// 依頼の後に並んだ `\b[4]` は、新しいバルーンで判定される: 前のバルーンにだけ在れば除き、新しいバルーンに
/// だけ在れば出す。
#[test]
fn a_cue_queued_after_the_request_is_judged_by_the_new_balloon() {
    let (cmds, events) = played(&[(0, &[0, 2, 4]), (1, &[0, 2])], |sink, records| {
        // 指令の記録の鍵を持つ間、seriko は最初の指令で止まる＝後の 4 通は必ず列に積まれる。
        let held = records.lock().unwrap();
        sink.emit(balloon_cue_of("0", "2"));
        sink.emit(balloon_cue_of("1", "2"));
        switch_to(sink, &[(0, &[0, 2]), (1, &[0, 2, 4])]);
        sink.emit(fired(at_ms(1000), balloon_cue_of("0", "4")));
        sink.emit(fired(at_ms(1000), balloon_cue_of("1", "4")));
        drop(held);
        sink.send_tick(at_ms(1100));
    });

    let (before, shows, after) = around_switch(&cmds);
    assert_eq!(balloon_frames(before), [("0", 2, None), ("1", 2, None)]);
    assert_eq!(shows, [("0", Some(2)), ("1", Some(2))]);
    assert_eq!(
        balloon_frames(after),
        [("1", 4, None), ("0", 2, Some(122)), ("1", 4, Some(142))]
    );
    assert_eq!(warned(&events), [("0", "4", None)]);
}

/// 依頼の前に並んだ `\b[4]` は、新しいバルーンに在っても前のバルーンで判定されて除かれ、覚えた番号が
/// 切り替えで出る。
#[test]
fn a_missing_cue_queued_before_the_request_is_judged_by_the_old_balloon() {
    let (cmds, events) = played(&[(0, &[0, 2])], |sink, records| {
        // 指令の記録の鍵を持つ間、seriko は最初の指令で止まる＝後の 2 通は必ず列に積まれる。
        let held = records.lock().unwrap();
        sink.emit(balloon_cue("2"));
        sink.emit(balloon_cue("4"));
        switch_to(sink, &[(0, &[0, 2, 4])]);
        drop(held);
        sink.send_tick(at_ms(1100));
    });

    let (before, shows, after) = around_switch(&cmds);
    assert_eq!(balloon_frames(before), [("0", 2, None)]);
    assert_eq!(shows, [("0", Some(4))]);
    assert_eq!(balloon_frames(after), [("0", 4, Some(142))]);
    assert_eq!(warned(&events), [("0", "4", None)]);
}

/// 切り替えで面 0 に替わった後、まだ無い `\b[4]` は面 0 のアニメーションを続けさせて警告だけを残し、
/// 在る `\b[2]` はその面を出して、その面の定義で動かす。
#[test]
fn after_a_switch_missing_cues_are_refused_and_existing_ones_show() {
    let (cmds, events) = played(&[(0, &[0, 2, 4])], |sink, _| {
        sink.emit(balloon_cue("4"));
        switch_to(sink, &[(0, &[0, 2])]);
        sink.emit(fired(at_ms(1050), balloon_cue("4")));
        sink.send_tick(at_ms(1100));
        sink.emit(fired(at_ms(1100), balloon_cue("2")));
        sink.send_tick(at_ms(1200));
    });

    let (_, shows, after) = around_switch(&cmds);
    assert_eq!(shows, [("0", Some(0))]);
    assert_eq!(
        balloon_frames(after),
        [("0", 0, Some(102)), ("0", 2, None), ("0", 2, Some(122))]
    );
    assert_eq!(warned(&events), [("0", "4", Some("0")), ("0", "4", None)]);
}

/// 在る面と無い面を続けて頼んだ後の切り替えは、頼んだ面が新しいバルーンにも無いので、前の面を出す。
#[test]
fn a_switch_after_a_missing_cue_falls_back_to_the_previous_face() {
    let (cmds, events) = played(&[(0, &[0, 2, 4])], |sink, _| {
        sink.emit(balloon_cue("2"));
        sink.emit(balloon_cue("9"));
        switch_to(sink, &[(0, &[0, 2])]);
        sink.send_tick(at_ms(1100));
    });

    let (before, shows, after) = around_switch(&cmds);
    assert_eq!(balloon_frames(before), [("0", 2, None)]);
    assert_eq!(shows, [("0", Some(2))]);
    assert_eq!(balloon_frames(after), [("0", 2, Some(122))]);
    assert_eq!(warned(&events), [("0", "9", None), ("0", "9", Some("2"))]);
}

/// `\b[-1]` は続けて出ても毎回隠す指令になる。
#[test]
fn every_hide_cue_emits_a_hide() {
    let (cmds, events) = played(&[(0, &[0])], |sink, _| {
        sink.emit(balloon_cue("-1"));
        sink.emit(balloon_cue("-1"));
    });
    let hide = DisplayCommand::HideBalloon {
        scope: ActorKey::from("0"),
    };
    assert_eq!(cmds, [hide.clone(), hide]);
    assert_eq!(warned(&events), []);
}

/// `\b[-1]` の後の無い面は隠れを解かない: 見せる指令は出ず、切り替えの合図には前の面が載り、その後も
/// アニメーションの指令は出ない。
#[test]
fn a_missing_face_cue_after_a_hide_stays_hidden_through_a_switch() {
    let (cmds, events) = played(&[(0, &[0, 2])], |sink, _| {
        sink.emit(balloon_cue("2"));
        sink.emit(balloon_cue("-1"));
        sink.emit(balloon_cue("9"));
        sink.send_tick(at_ms(100));
        switch_to(sink, &[(0, &[0, 2])]);
        sink.send_tick(at_ms(1100));
    });

    let (before, shows, after) = around_switch(&cmds);
    let [shown, DisplayCommand::HideBalloon { .. }] = before else {
        panic!("面 2 を出して隠すだけのはず: {before:?}");
    };
    assert_eq!(
        balloon_frames(std::slice::from_ref(shown)),
        [("0", 2, None)]
    );
    assert_eq!(shows, [("0", Some(2))]);
    assert_eq!(after, [], "見せる指令もアニメーションの指令も 0 件");
    assert_eq!(warned(&events), [("0", "9", None), ("0", "9", Some("2"))]);
}
