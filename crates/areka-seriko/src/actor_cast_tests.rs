//! `\![actor,…]` の引数の読み分けと、合図から絵の指令・記録までの檻。

use dola::cue::CueSink;
use dola::cue::test_support::carrier_cue;
use dola::time::testing::{at_ms, ms};

use super::super::test_support::{
    ActorRig, capture_logs_flow, emote_cue, no_facts, noncanonical_custom_cue, single_show,
    top_frames,
};
use super::super::{
    ACTOR_COMMAND, BIND_NOEVENT_COMMAND, NamingDefaults, SerikoMsg, SerikoReplace, SerikoSink,
    spawn_seriko,
};
use super::*;
use crate::bind::tests::groups_of;
use crate::output::{DisplayCommand, MockSurfaceOutput};
use crate::state::{DressNote, Slot};
use crate::test_support::lenders_of;
use crate::{AnimationTable, BindResolver, DefaultBinds, SerikoLoopConfig, SurfaceResolver};

const DESCRIPT: &str = "charset,UTF-8\r\n\
sakura.bindgroup10.name,目,ノーマル\r\n\
sakura.bindgroup10.default,1\r\n\
sakura.bindgroup20.name,帽子,麦わら\r\n\
sakura.bindgroup30.name,飾り,リボン\r\n\
kero.bindgroup11.name,目,ジト\r\n\
kero.bindgroup11.default,1\r\n";

/// 帽子の 20 は着ている間だけ動く絵、番号 5 は着せ替えと関係なく動く絵。
const SURFACES: &str = "surface0\n{\n\
animation5.interval,always\nanimation5.pattern0,overlay,105,0\nanimation5.pattern1,overlay,106,500\n\
animation5.pattern2,overlay,105,500\n\
animation20.interval,bind+always\nanimation20.pattern0,overlay,120,0\nanimation20.pattern1,overlay,121,500\n\
animation20.pattern2,overlay,120,500\n}\n\
surface105\n{\n}\nsurface106\n{\n}\nsurface120\n{\n}\nsurface121\n{\n}\n";

/// 面をまだ 1 つも出していない舞台。
fn unshown() -> ActorRig {
    ActorRig::from_shell(SURFACES, &groups_of(DESCRIPT))
}

/// スコープ 0 と 1 に面 0 を出した舞台。
fn stage() -> ActorRig {
    let mut rig = unshown();
    for scope in ["0", "1"] {
        rig.hear(emote_cue(ms(0), scope, "0"));
    }
    rig
}

fn actor(rig: &mut ActorRig, tokens: &[&str]) -> Vec<DisplayCommand> {
    rig.hear(carrier_cue("0", ACTOR_COMMAND, tokens))
}

fn wear(category: &str, part: &str, on: &str) -> TalkCue {
    carrier_cue("0", BIND_NOEVENT_COMMAND, &[category, part, on])
}

fn hat(rig: &mut ActorRig, on: &str) {
    rig.hear(wear("帽子", "麦わら", on));
}

fn worn(rig: &ActorRig, scope: &str) -> Vec<u32> {
    (rig.states.worn_binds(&ActorKey::from(scope)).ids()).to_vec()
}

/// 指令（どれも `Show`）ごとの（スコープ, 面, 着せ替え）。
fn shows(commands: &[DisplayCommand]) -> Vec<(&str, u32, &[u32])> {
    (commands.iter())
        .map(|command| match command {
            DisplayCommand::Show {
                scope,
                surface_id,
                binds,
                ..
            } => (scope.as_str(), *surface_id, binds.ids()),
            other => panic!("Show を期待: {other:?}"),
        })
        .collect()
}

fn enter<'a>(who: &'a str, scope: &str) -> Option<CastDirective<'a>> {
    Some(CastDirective::Enter {
        who,
        scope: ActorKey::from(scope),
    })
}

#[test]
fn parse_reads_each_argument_shape() {
    let leave = |who| Some(CastDirective::Leave { who });
    let bad = || Some(CastDirective::Malformed);
    let long = "長".repeat(10_000);
    let long_tokens = ["enter", long.as_str(), "0"];
    let table: Vec<(&[&str], Option<CastDirective<'_>>)> = vec![
        (&["enter", "さくら", "0"], enter("さくら", "0")),
        (&["leave", "さくら"], leave("さくら")),
        (&["leave"], Some(CastDirective::LeaveAll)),
        // 名前とスコープは前後の空白を落とす。
        (&["enter", " さくら　", " 1 "], enter("さくら", "1")),
        (&["leave", " さくら "], leave("さくら")),
        // 名前は中身を調べない。
        (&["enter", "a,\nb", "0"], enter("a,\nb", "0")),
        (&long_tokens, enter(&long, "0")),
        // 鍵は読んだ数の綴り。
        (&["enter", "a", "00"], enter("a", "0")),
        (&["enter", "a", "+0"], enter("a", "0")),
        (&["enter", "a", "4294967295"], enter("a", "4294967295")),
        (&["enter", "a", "4294967296"], bad()),
        (&["enter", "a", "-1"], bad()),
        (&["enter", "a", "1.0"], bad()),
        (&["enter", "a", "０"], bad()),
        (&["enter", "a", "x"], bad()),
        // 足りない・空。
        (&["enter"], bad()),
        (&["enter", "a"], bad()),
        (&["enter", "a", ""], bad()),
        (&["enter", "", "0"], bad()),
        (&["enter", " ", "0"], bad()),
        (&["leave", ""], bad()),
        (&["leave", " "], bad()),
        // 多い引数は読まない。
        (&["enter", "a", "1", "x"], enter("a", "1")),
        (&["leave", "a", ""], leave("a")),
        // 担当外。第 1 引数の空白は落とさない。
        (&[], None),
        (&[""], None),
        (&["dance", "a", "0"], None),
        (&["Enter", "a", "0"], None),
        (&[" enter", "a", "0"], None),
        (&["leave ", "a"], None),
    ];
    for (tokens, expected) in table {
        assert_eq!(parse(tokens), expected, "{tokens:?}");
    }
}

#[test]
fn only_an_arrival_that_changes_the_dress_shows_once_on_its_own_scope() {
    let mut rig = stage();
    hat(&mut rig, "1");
    assert!(
        actor(&mut rig, &["enter", "さくら", "0"]).is_empty(),
        "今の姿のまま"
    );
    assert_eq!(worn(&rig, "0"), [10, 20]);
    assert!(
        actor(&mut rig, &["enter", "さくら", "0"]).is_empty(),
        "既に居る"
    );

    let first = actor(&mut rig, &["enter", "うにゅう", "0"]);
    assert_eq!(shows(&first), [("0", 0, &[10][..])], "初期状態");
    let back = actor(&mut rig, &["enter", "さくら", "0"]);
    assert_eq!(shows(&back), [("0", 0, &[10, 20][..])], "戻す");
    let moved = actor(&mut rig, &["enter", "さくら", "1"]);
    assert_eq!(
        shows(&moved),
        [("1", 0, &[10, 20][..])],
        "移った元には出さない"
    );
    assert_eq!(worn(&rig, "0"), [10, 20]);

    assert!(actor(&mut rig, &["leave", "さくら"]).is_empty());
    actor(&mut rig, &["enter", "さくら", "1"]);
    assert!(actor(&mut rig, &["leave"]).is_empty());
    assert_eq!(worn(&rig, "1"), [10, 20], "退場では着せ替えを替えない");
    let after = actor(&mut rig, &["enter", "まゆら", "1"]);
    assert_eq!(shows(&after), [("1", 0, &[11][..])], "空いた場所");
}

#[test]
fn the_argument_picks_the_scope_whoever_is_speaking() {
    let mut rig = stage();
    hat(&mut rig, "1");
    actor(&mut rig, &["enter", "さくら", "0"]);
    let shown = rig.hear(carrier_cue("1", ACTOR_COMMAND, &["enter", "うにゅう", "0"]));
    assert_eq!(shows(&shown), [("0", 0, &[10][..])]);
    assert_eq!(worn(&rig, "1"), [11]);
}

#[test]
fn a_scope_without_a_surface_stays_so_and_wears_the_dress_from_the_next_surface() {
    let mut rig = unshown();
    rig.hear(emote_cue(ms(0), "0", "0"));
    hat(&mut rig, "1");
    actor(&mut rig, &["enter", "さくら", "0"]);
    rig.hear(emote_cue(ms(0), "0", "-1"));

    assert!(
        actor(&mut rig, &["enter", "うにゅう", "0"]).is_empty(),
        "隠れている"
    );
    let shown = rig.hear(emote_cue(ms(0), "0", "0"));
    assert_eq!(shows(&shown), [("0", 0, &[10][..])]);

    assert!(
        actor(&mut rig, &["enter", "さくら", "1"]).is_empty(),
        "まだ出していない"
    );
    let shown = rig.hear(emote_cue(ms(0), "1", "0"));
    assert_eq!(shows(&shown), [("1", 0, &[10, 20][..])]);
}

#[test]
fn an_arrival_draws_and_animates_like_bind_noevent() {
    let mut cast = stage();
    hat(&mut cast, "1");
    actor(&mut cast, &["enter", "さくら", "0"]);
    let mut bind = stage();
    hat(&mut bind, "1");

    // 刻みと刻みの間に、別のスコープの話し手から発火させる。
    for (from, who, on) in [(0, "うにゅう", "0"), (4000, "さくら", "1")] {
        for at in [from + 100, from + 600, from + 1100] {
            assert_eq!(cast.tick(at_ms(at)), bind.tick(at_ms(at)), "{at}");
        }
        let at = at_ms(from + 1700);
        let entered = cast.hear_fired(at, carrier_cue("1", ACTOR_COMMAND, &["enter", who, "0"]));
        let bound = bind.hear_fired(
            at,
            carrier_cue("0", BIND_NOEVENT_COMMAND, &["帽子", "麦わら", on]),
        );
        assert_eq!(entered, bound, "{who}");
        let (_, _, pattern) = single_show(entered);
        assert_eq!(top_frames(&pattern), [(5, 106)], "{who}");
        for at in [from + 1900, from + 2250, from + 3250] {
            assert_eq!(cast.tick(at_ms(at)), bind.tick(at_ms(at)), "{at}");
        }
    }
    let held = (cast.states).current_pattern(&ActorKey::from("0"), Slot::Shell);
    assert!(top_frames(held).contains(&(20, 121)), "帽子は動いている");

    // 待ちを挟まずに続く `\s` は、入れ替えた後の着せ替えで出る。
    let at = at_ms(8000);
    let face_after = |rig: &mut ActorRig, dressing| {
        rig.hear_fired(at, dressing);
        rig.hear_fired(at, emote_cue(ms(0), "0", "105"))
    };
    let entered = face_after(
        &mut cast,
        carrier_cue("1", ACTOR_COMMAND, &["enter", "うにゅう", "0"]),
    );
    let bound = face_after(&mut bind, wear("帽子", "麦わら", "0"));
    assert_eq!(entered, bound);
    assert_eq!(shows(&entered), [("0", 105, &[10][..])]);
}

/// `tokens` の合図が残した、名前の欄が `actor` の記録。
fn logged(rig: &mut ActorRig, tokens: &[&str]) -> Vec<String> {
    let (logs, _) = capture_logs_flow(|| actor(rig, tokens));
    (logs.lines())
        .filter(|line| line.contains("name=\"actor\""))
        .map(str::to_owned)
        .collect()
}

#[test]
fn each_change_of_label_is_logged_and_nothing_else_is() {
    let mut rig = stage();
    let name = "長,\n".repeat(10_000) + "子";
    let line = |verb: &str, who: &str, scope: &str, dress: &str| {
        format!("name=\"actor\" verb=\"{verb}\" who={who:?} scope={scope} dress=\"{dress}\"")
    };
    let table: [(&[&str], Vec<String>); 8] = [
        (
            &["enter", "さくら", "0"],
            vec![line("enter", "さくら", "0", "as_is")],
        ),
        (&["enter", "さくら", "0"], vec![]),
        (&["leave", "居ない"], vec![]),
        (
            &["enter", &name, "0"],
            vec![
                line("enter", "さくら", "0", "stowed"),
                line("enter", &name, "0", "initial"),
            ],
        ),
        (
            &["enter", "さくら", "1"],
            vec![line("enter", "さくら", "1", "restored")],
        ),
        (&["leave", &name], vec![line("leave", &name, "0", "stowed")]),
        (&["leave"], vec![line("leave", "さくら", "1", "stowed")]),
        (&["leave"], vec![]),
    ];
    for (tokens, expected) in table {
        let logs = logged(&mut rig, tokens);
        assert_eq!(logs.len(), expected.len(), "{logs:?}");
        for (log, expected) in logs.iter().zip(&expected) {
            assert!(log.contains("level=INFO"), "{log}");
            assert!(log.contains(expected), "{log}");
        }
    }
}

#[test]
fn a_malformed_command_changes_nothing_and_logs_one_error() {
    let mut rig = stage();
    hat(&mut rig, "1");
    actor(&mut rig, &["enter", "さくら", "0"]);
    for tokens in [&["enter", "うにゅう", "x"][..], &["enter"], &["leave", ""]] {
        let (logs, commands) = capture_logs_flow(|| actor(&mut rig, tokens));
        assert!(commands.is_empty(), "{tokens:?}");
        assert_eq!(logs.matches("level=ERROR").count(), 1, "{logs}");
        assert!(logs.contains("name=\"actor\""), "{logs}");
        assert!(logs.contains("command="), "{logs}");
    }
    assert!(
        logged(&mut rig, &["enter", "さくら", "0"]).is_empty(),
        "名札は残っている"
    );
    assert_eq!(worn(&rig, "0"), [10, 20]);
}

#[test]
fn an_unknown_first_argument_or_another_command_is_skipped() {
    let mut rig = stage();
    for (name, verb) in [(ACTOR_COMMAND, "dance"), ("move", "enter")] {
        let cue = carrier_cue("0", name, &[verb, "さくら", "0"]);
        let (logs, commands) = capture_logs_flow(|| rig.hear(cue));
        assert!(commands.is_empty());
        assert!(
            logs.contains("担当外コマンド名のキャリア cue を読み飛ばす"),
            "{logs}"
        );
        assert!(
            logs.lines().all(|line| line.contains("level=DEBUG")),
            "{logs}"
        );
    }
}

#[test]
fn a_broken_carrier_addressed_to_actor_warns() {
    let mut rig = stage();
    let (logs, commands) =
        capture_logs_flow(|| rig.hear(noncanonical_custom_cue("0", ACTOR_COMMAND)));
    assert!(commands.is_empty());
    assert_eq!(logs.matches("level=WARN").count(), 1, "{logs}");
    assert!(logs.contains("name=\"actor\""), "{logs}");
}

/// 本番と同じ受け口へ `send` の物を続けて送り、（名前の欄が `actor` の記録, 出た指令）を返す。
fn through_actor(send: impl FnOnce(&mut SerikoSink)) -> (Vec<String>, Vec<DisplayCommand>) {
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let groups = groups_of(DESCRIPT);
    let (logs, ()) = capture_logs_flow(|| {
        let (mut sink, handle) = spawn_seriko(
            SurfaceResolver::new(Default::default()),
            DefaultBinds::from_groups(&groups),
            BindResolver::from_groups(&groups),
            SerikoLoopConfig::disabled(),
            out,
        );
        send(&mut sink);
        sink.close().expect("Close を送れること");
        handle.join().expect("Close で正常終了する");
    });
    let logs = (logs.lines())
        .filter(|line| line.contains("name=\"actor\""))
        .map(str::to_owned)
        .collect();
    let commands = records.lock().unwrap().clone();
    (logs, commands)
}

fn emit(sink: &mut SerikoSink, cues: impl IntoIterator<Item = TalkCue>) {
    for cue in cues {
        CueSink::emit(sink, cue);
    }
}

fn cast(tokens: &[&str]) -> TalkCue {
    carrier_cue("0", ACTOR_COMMAND, tokens)
}

/// 同じ宣言のシェルへの差し替え。残すのはスコープ 0 だけ。
fn shell_keeping_0() -> SerikoReplace {
    let groups = groups_of(DESCRIPT);
    SerikoReplace::Shell {
        epoch: 1,
        at: at_ms(0),
        resolver: SurfaceResolver::new(Default::default()),
        static_binds: DefaultBinds::from_groups(&groups),
        bind_resolver: BindResolver::from_groups(&groups),
        shell_table: AnimationTable::empty(),
        fallback: Default::default(),
        text_routing: Default::default(),
        naming_defaults: NamingDefaults::default(),
        keep: [ActorKey::from("0")].into(),
    }
}

/// 残すのはスコープ 0 だけ。
fn balloon_keeping_0() -> SerikoReplace {
    SerikoReplace::Balloon {
        epoch: 1,
        at: at_ms(0),
        balloon_tables: Default::default(),
        keep: [ActorKey::from("0")].into(),
    }
}

/// さくらの帽子がしまってあり、帽子のまゆらが居るスコープ 1 が無くなる差し替えの後に、`after` が出した指令。
fn shows_after(replace: SerikoReplace, after: impl IntoIterator<Item = TalkCue>) -> Vec<Shown> {
    let (_, commands) = through_actor(|sink| {
        emit(
            sink,
            [
                emote_cue(ms(0), "0", "0"),
                emote_cue(ms(0), "1", "0"),
                wear("帽子", "麦わら", "1"),
                cast(&["enter", "まゆら", "0"]),
                cast(&["enter", "まゆら", "1"]),
                cast(&["enter", "さくら", "0"]),
                wear("帽子", "麦わら", "1"),
                cast(&["enter", "うにゅう", "0"]),
            ],
        );
        assert!(sink.send_replace(replace, no_facts()));
        emit(sink, after);
    });
    let rebased = (commands.iter())
        .position(|command| matches!(command, DisplayCommand::Rebased { .. }))
        .expect("差し替えの合図");
    (shows(&commands[rebased + 1..]).into_iter())
        .map(|(scope, surface, binds)| (scope.to_owned(), surface, binds.to_vec()))
        .collect()
}

type Shown = (String, u32, Vec<u32>);

fn on_0(binds: &[u32]) -> Shown {
    ("0".to_owned(), 0, binds.to_vec())
}

#[test]
fn a_shell_replacement_discards_every_stowed_dress_and_the_lost_scopes_too() {
    let hat = || wear("帽子", "麦わら", "1");
    let shown = shows_after(
        shell_keeping_0(),
        [
            hat(),
            cast(&["enter", "さくら", "0"]),
            hat(),
            cast(&["enter", "まゆら", "0"]),
        ],
    );
    let (hatted, initial) = (on_0(&[10, 20]), on_0(&[10]));
    assert_eq!(shown, [hatted.clone(), initial.clone(), hatted, initial]);
}

#[test]
fn a_balloon_replacement_keeps_stowed_dresses_and_stows_the_lost_scope() {
    let shown = shows_after(
        balloon_keeping_0(),
        [
            cast(&["enter", "さくら", "0"]),
            wear("帽子", "麦わら", "0"),
            cast(&["enter", "まゆら", "0"]),
        ],
    );
    assert_eq!(shown, [on_0(&[10, 20]), on_0(&[10]), on_0(&[10, 20])]);
}

#[test]
fn replacements_log_nothing_while_the_command_is_unused() {
    let replay = |label: Option<TalkCue>| {
        let (logs, _) = through_actor(|sink| {
            emit(
                sink,
                [emote_cue(ms(0), "0", "0"), emote_cue(ms(0), "1", "0")],
            );
            emit(sink, [wear("帽子", "麦わら", "1")]);
            emit(sink, label);
            assert!(sink.send_replace(balloon_keeping_0(), no_facts()));
            assert!(sink.send_replace(shell_keeping_0(), no_facts()));
        });
        logs
    };
    assert_eq!(replay(None), [""; 0]);
    let used = replay(Some(cast(&["enter", "さくら", "1"])));
    assert_eq!(used.len(), 3, "登場・消滅・破棄: {used:?}");
}

#[test]
fn commands_queued_together_apply_in_written_order() {
    let (_, commands) = through_actor(|sink| {
        emit(
            sink,
            [
                emote_cue(ms(0), "0", "0"),
                cast(&["enter", "さくら", "0"]),
                wear("帽子", "麦わら", "1"),
                cast(&["enter", "うにゅう", "0"]),
                wear("飾り", "リボン", "1"),
                cast(&["enter", "さくら", "0"]),
                cast(&["enter", "うにゅう", "0"]),
            ],
        );
    });
    let binds: Vec<_> = (shows(&commands).into_iter()).map(|show| show.2).collect();
    let expected: [&[u32]; 6] = [&[10], &[10, 20], &[10], &[10, 30], &[10, 20], &[10, 30]];
    assert_eq!(binds, expected);
}

#[test]
fn a_stowed_name_is_unknown_to_another_ghost_and_to_the_next_run() {
    let first_arrival = |rig: &mut ActorRig| {
        hat(rig, "1");
        actor(rig, &["enter", "まゆら", "0"]);
        let shown = actor(rig, &["enter", "さくら", "0"]);
        assert_eq!(shows(&shown), [("0", 0, &[10][..])]);
    };
    let (mut one, mut other) = (stage(), stage());
    hat(&mut one, "1");
    actor(&mut one, &["enter", "さくら", "0"]);
    actor(&mut one, &["enter", "うにゅう", "0"]);
    first_arrival(&mut other);
    let back = actor(&mut one, &["enter", "さくら", "0"]);
    assert_eq!(shows(&back), [("0", 0, &[10, 20][..])]);

    actor(&mut one, &["leave"]);
    drop(one);
    first_arrival(&mut stage());
}

#[test]
fn labels_and_stowed_dresses_outlive_the_talk() {
    let mut rig = stage();
    hat(&mut rig, "1");
    actor(&mut rig, &["enter", "さくら", "0"]);
    actor(&mut rig, &["enter", "うにゅう", "0"]);
    rig.send(SerikoMsg::TalkEnded);
    assert!(
        logged(&mut rig, &["enter", "うにゅう", "0"]).is_empty(),
        "まだ居る"
    );
    let back = actor(&mut rig, &["enter", "さくら", "0"]);
    assert_eq!(shows(&back), [("0", 0, &[10, 20][..])]);
}

#[test]
fn arrivals_and_departures_send_only_what_bind_noevent_sends() {
    let mut rig = stage();
    let bound = rig.hear(wear("帽子", "麦わら", "1"));
    assert_eq!(bound.len(), 1);
    let kind = std::mem::discriminant(&bound[0]);
    let table: [(&[&str], usize); 7] = [
        (&["enter", "さくら", "0"], 0),
        (&["enter", "うにゅう", "0"], 1),
        (&["enter", "さくら", "0"], 1),
        (&["enter", "さくら", "1"], 1),
        (&["leave", "さくら"], 0),
        (&["enter", "まゆら", "1"], 1),
        (&["leave"], 0),
    ];
    for (tokens, count) in table {
        let sent = actor(&mut rig, tokens);
        assert_eq!(sent.len(), count, "{tokens:?}: {sent:?}");
        for command in &sent {
            assert_eq!(std::mem::discriminant(command), kind, "{command:?}");
        }
    }
}

/// 自前の面 0 と、帽子だけを持つ相手 1 の面 100、帽子とリボンを持つ相手 2 の面 200 の舞台。出ているのは面 100。
fn composite_stage() -> ActorRig {
    let table = |lines: &str| {
        let descript = format!("charset,UTF-8\r\nsakura.bindgroup10.name,帽子,麦わら\r\n{lines}");
        (groups_of(&descript).remove(&0).expect("表"), true)
    };
    let anim = |id: u32| {
        let (first, second) = (id + 300, id + 310);
        format!(
            "animation{id}.interval,bind+always\nanimation{id}.pattern0,overlay,{first},0\n\
             animation{id}.pattern1,overlay,{second},500\n\
             animation{id}.pattern2,overlay,{first},500\n"
        )
    };
    let surfaces = format!(
        "surface0\n{{\n}}\nsurface100\n{{\n{0}}}\nsurface200\n{{\n{0}{1}}}\n\
         surface310\n{{\n}}\nsurface311\n{{\n}}\nsurface320\n{{\n}}\nsurface321\n{{\n}}\n",
        anim(10),
        anim(11)
    );
    let lenders = lenders_of(vec![
        table(""),
        table("sakura.bindgroup11.name,飾り,リボン\r\n"),
    ]);
    let mut rig = ActorRig::from_composite_shell(&surfaces, &Default::default(), lenders);
    rig.hear(emote_cue(ms(0), "0", "100"));
    rig
}

#[test]
fn a_restored_dress_works_on_surfaces_borrowed_from_another_shell() {
    let mut rig = composite_stage();
    actor(&mut rig, &["enter", "さくら", "0"]);
    hat(&mut rig, "1");
    rig.hear(wear("飾り", "リボン", "1"));
    let other = actor(&mut rig, &["enter", "うにゅう", "0"]);
    assert_eq!(shows(&other), [("0", 100, &[][..])]);
    let back = actor(&mut rig, &["enter", "さくら", "0"]);
    assert_eq!(shows(&back), [("0", 100, &[1010, 2010, 2011][..])]);

    let shown = rig.hear_fired(at_ms(100), emote_cue(ms(0), "0", "200"));
    assert_eq!(shows(&shown), [("0", 200, &[1010, 2010, 2011][..])]);
    rig.tick(at_ms(600));
    let held = (rig.states).current_pattern(&ActorKey::from("0"), Slot::Shell);
    assert_eq!(top_frames(held), [(10, 320), (11, 321)]);

    // 着脱を書かない操作は、面に無い名前の今の着脱を名前の控えから読む。
    rig.hear_fired(at_ms(700), emote_cue(ms(0), "0", "100"));
    rig.hear_fired(
        at_ms(700),
        carrier_cue("0", BIND_NOEVENT_COMMAND, &["飾り", "リボン"]),
    );
    assert_eq!(worn(&rig, "0"), [1010, 2010]);
}

#[test]
fn an_arrival_that_swaps_only_the_notes_updates_the_shared_copy() {
    let mut rig = composite_stage();
    let copy = rig.states.worn_copy();
    let scope = ActorKey::from("0");
    actor(&mut rig, &["enter", "さくら", "0"]);
    rig.hear(wear("飾り", "リボン", "0"));
    let ribbon_off = [DressNote {
        category: "飾り".into(),
        part: "リボン".into(),
        on: false,
    }];
    assert_eq!(copy.notes(&scope), ribbon_off);

    assert!(actor(&mut rig, &["enter", "うにゅう", "0"]).is_empty());
    assert_eq!(copy.notes(&scope), []);
    assert!(actor(&mut rig, &["enter", "さくら", "0"]).is_empty());
    assert_eq!(copy.notes(&scope), ribbon_off);
}
