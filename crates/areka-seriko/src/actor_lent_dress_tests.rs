//! 着せ替えの鍵とアニメーションの番号が違うシェルで、着せ替えの命令が指した持ち主のアニメーションだけを動かすかの檻。
//!
//! 自前の面 0・相手甲の面 100・相手乙の面 200 が、同じ番号 10 と 11 のアニメーションを持つ。鍵は自前が 10・11、
//! 甲が 1010・1011、乙が 2010。自前の面 300 は面 100 を部品に置く。どのパーツも着せ替えの名前で引ける。

use std::sync::Arc;

use areka_emo_compose::{Lenders, PatternState};
use areka_parsers::shell::LenderId;
use dola::cue::ActorKey;
use dola::time::testing::{at_ms, ms};

use crate::actor::SerikoMsg;
use crate::actor::test_support::{ActorRig, carrier_cue, emote_cue, text, top_frames};
use crate::bind::tests::groups_of;
use crate::output::DisplayCommand;
use crate::resolve::SurfaceTarget;
use crate::state::{ScopeStates, Slot};
use crate::test_support::{capture_logs, count, lenders_of, one_frame_pattern, part_frames};
use crate::{AnimationTable, DefaultBinds};

const GROUPS: &str = "charset,UTF-8\r\nsakura.bindgroup10.name,己,十\r\n\
    sakura.bindgroup1010.name,甲,十\r\nsakura.bindgroup1011.name,甲,十一\r\n\
    sakura.bindgroup2010.name,乙,十\r\nsakura.bindgroup1010.hover,閉じる\r\n";

fn lenders() -> Arc<Lenders> {
    let (a, b) = (LenderId(1), LenderId(2));
    Arc::new(Lenders::new(
        "home".into(),
        Vec::new(),
        [(100, (a, 0)), (110, (a, 10)), (200, (b, 0))].into(),
        [((a, 10), 1010), ((a, 11), 1011), ((b, 10), 2010)].into(),
    ))
}

/// 101 を 500ms 出して 102 を残す。`always` は 102 も 500ms で 101 へ戻り、繰り返す。
fn anim(id: u32, interval: &str) -> String {
    let back = match interval.contains("always") {
        true => format!("animation{id}.pattern2,overlay,101,500\n"),
        false => String::new(),
    };
    format!(
        "animation{id}.interval,{interval}\nanimation{id}.pattern0,overlay,101,0\n\
         animation{id}.pattern1,overlay,102,500\n{back}"
    )
}

/// 面 0・100・200 に `lines` を置いた本文。
fn shell(lines: &str) -> String {
    let faces: String = [0, 100, 200]
        .map(|id| format!("surface{id}\n{{\n{lines}}}\n"))
        .concat();
    format!(
        "{faces}surface300\n{{\nelement0,overlay,100,0,0\n}}\nsurface101\n{{\n}}\nsurface102\n{{\n}}\n\
         surface110\n{{\n{}}}\n",
        anim(0, "runonce"),
    )
}

/// 面 `face` を 0 に出した舞台。
fn stage(lines: &str, face: &str) -> ActorRig {
    let mut rig = ActorRig::from_composite_shell(&shell(lines), &groups_of(GROUPS), lenders());
    rig.hear_fired(at_ms(0), emote_cue(ms(0), "0", face));
    rig.tick(at_ms(0));
    rig
}

fn bind(rig: &mut ActorRig, tokens: &[&str], at: i64) -> Vec<DisplayCommand> {
    rig.hear_fired(at_ms(at), carrier_cue("0", "bind", tokens))
}

/// `from` から `to` まで 100ms ごとに刻み、番号 10 のコマが 1 度でも出たか。
fn moves(rig: &mut ActorRig, face: &str, from: i64, to: i64) -> bool {
    let mut seen = false;
    for t in (from..=to).step_by(100) {
        rig.tick(at_ms(t));
        seen |= !cells(held(rig), face).is_empty();
    }
    seen
}

fn held(rig: &ActorRig) -> &PatternState {
    rig.states
        .current_pattern(&ActorKey::from("0"), Slot::Shell)
}

/// 面 `face` のコマ（面 300 は部品 100 のコマ）。
fn cells(pattern: &PatternState, face: &str) -> Vec<(u32, u32)> {
    match face {
        "300" => part_frames(pattern, 100),
        _ => top_frames(pattern),
    }
}

const WORDS: [&str; 6] = [
    "bind+always",
    "bind+runonce",
    "bind+periodic,1",
    "bind+talk,2",
    "bind+random,2",
    "bind+sometimes",
];

/// 着けると同じ持ち主の番号だけが動き、同じ番号のよその着せ替えは、着けても外しても何も変えない。外すとその場で
/// コマが消え、着け直すと頭から動く。部品に置いた相手のサーフェスでも同じ。
#[test]
fn only_the_dress_of_the_same_owner_moves_and_drops_the_animation() {
    let owners = [("0", "己"), ("100", "甲"), ("200", "乙"), ("300", "甲")];
    for interval in WORDS {
        for (face, owner) in owners {
            let at = format!("{interval} 面 {face}");
            let others = ["己", "甲", "乙"].into_iter().filter(|o| *o != owner);
            let mut rig = stage(&anim(10, interval), face);
            for (other, t) in others.clone().zip([100, 200]) {
                bind(&mut rig, &[other, "十", "1"], t);
            }
            rig.hear_fired(at_ms(300), text(ms(0), "0", "あいうえおかきく"));
            assert!(!moves(&mut rig, face, 300, 2500), "{at}: よそで動いた");

            bind(&mut rig, &[owner, "十", "1"], 3010);
            rig.hear_fired(at_ms(3010), text(ms(0), "0", "さしすせ"));
            assert!(moves(&mut rig, face, 3100, 4600), "{at}: 動かない");
            let kept = cells(held(&rig), face);
            assert!(!kept.is_empty(), "{at}: コマが残らない");

            for (other, t) in others.zip([4601, 4602]) {
                bind(&mut rig, &[other, "十", "0"], t);
                assert_eq!(cells(held(&rig), face), kept, "{at}: {other} を外した");
            }
            let shows = bind(&mut rig, &[owner, "十", "0"], 4603);
            assert_eq!(cells(held(&rig), face), [], "{at}: 外した");
            assert_eq!(shows.len(), 1, "{at}: {shows:?}");
            assert!(!moves(&mut rig, face, 4700, 6500), "{at}: 外した後");

            bind(&mut rig, &[owner, "十", "1"], 6510);
            rig.hear_fired(at_ms(6510), text(ms(0), "0", "たちつて"));
            assert!(moves(&mut rig, face, 6600, 8000), "{at}: 着け直し");
        }
    }
}

/// 着けている間に別の持ち主の面へ替えても、番号の同じよそのアニメーションは動かない。着せ替えは残り、戻れば動く。
#[test]
fn a_worn_key_follows_its_owner_across_surfaces() {
    let mut rig = stage(&anim(10, "bind+always"), "0");
    bind(&mut rig, &["甲", "十", "1"], 100);
    for (face, moved, t) in [("0", false, 200), ("200", false, 1200), ("100", true, 2200)] {
        rig.hear_fired(at_ms(t), emote_cue(ms(0), "0", face));
        assert_eq!(moves(&mut rig, face, t + 100, t + 900), moved, "{face}");
    }
}

/// カテゴリ全体を着ける命令の途中で外れてまた着いた鍵の、残していた最後のコマは消えない。
#[test]
fn a_key_dressed_before_and_after_one_command_keeps_its_last_frame() {
    let lines = anim(10, "bind+runonce") + &anim(11, "bind+runonce");
    let mut rig = stage(&lines, "100");
    bind(&mut rig, &["甲", "十一", "1"], 100);
    moves(&mut rig, "100", 200, 1000);
    assert_eq!(top_frames(held(&rig)), [(11, 102)]);

    bind(&mut rig, &["甲", "", "1"], 1100);
    assert_eq!(top_frames(held(&rig)), [(11, 102)]);
}

/// 着せ替えの条件を持たない番号 10 のコマは、同じ番号の着せ替えを外しても残る。
#[test]
fn an_unbound_animation_keeps_its_frame_when_its_key_comes_off() {
    let mut rig = stage(&anim(10, "random,2"), "100");
    bind(&mut rig, &["甲", "十", "1"], 100);
    assert!(moves(&mut rig, "100", 200, 1900));
    let kept = top_frames(held(&rig));

    bind(&mut rig, &["甲", "十", "0"], 1901);
    assert_eq!(top_frames(held(&rig)), kept);
}

/// 当たり判定に乗って着いた鍵が、離れて外れても停止の記録は出ない（一番上・部品）。台本で外すと 1 行ずつ出る。
#[test]
fn leaving_a_region_that_lent_a_key_logs_no_stop() {
    for face in ["100", "300"] {
        let mut rig = stage(&anim(10, "bind+always"), face);
        let hover = |region: Option<&str>, at| SerikoMsg::Hover {
            scope: 0,
            region: region.map(str::to_string),
            at: at_ms(at),
        };
        let logs = capture_logs(|| {
            rig.send(hover(Some("閉じる"), 100));
            assert!(moves(&mut rig, face, 200, 700), "{face}");
            rig.send(hover(None, 800));
            assert_eq!(cells(held(&rig), face), [], "{face}");
        });
        assert_eq!(count(&logs, "停止"), 0, "{face}: {logs:#?}");

        let logs = capture_logs(|| {
            bind(&mut rig, &["甲", "十", "1"], 1000);
            bind(&mut rig, &["甲", "十", "0"], 1200);
        });
        assert_eq!(count(&logs, "停止"), 1, "{face}: {logs:#?}");
    }
}

/// 働きのコマ `start,番号` は、相手のサーフェスでもアニメーションの番号で指す。
#[test]
fn a_call_names_the_animation_number() {
    let lines = format!(
        "animation10.interval,bind+runonce\nanimation10.pattern0,start,30\n{}",
        anim(30, "never")
    );
    let mut rig = stage(&lines, "100");
    assert!(!moves(&mut rig, "100", 100, 1000));
    bind(&mut rig, &["甲", "十", "1"], 1010);
    moves(&mut rig, "100", 1100, 1100);
    assert_eq!(top_frames(held(&rig)), [(30, 101)]);
}

/// 着せ替えの先に置いた部品の `runonce` は、鍵が着いた時刻に始まる（一番上の着せ替え・部品の中の着せ替え）。
#[test]
fn a_part_shown_by_a_key_starts_when_the_key_comes_on() {
    for lines in [
        "animation10.interval,bind\nanimation10.pattern0,overlay,110,0\n",
        "animation10.interval,bind+always\nanimation10.pattern0,overlay,110,0\n\
         animation10.pattern1,overlay,102,500\nanimation10.pattern2,overlay,110,500\n",
    ] {
        for face in ["100", "300"] {
            let mut rig = stage(lines, face);
            rig.tick(at_ms(1000));
            let logs = capture_logs(|| {
                bind(&mut rig, &["甲", "十", "1"], 1007);
            });
            let fired: Vec<_> = (logs.iter())
                .filter(|l| l.contains("trigger runonce"))
                .collect();
            assert_eq!(fired.len(), 1, "{face} {lines}: {logs:#?}");
            let at = format!("started_at={}", at_ms(1007));
            assert!(fired[0].contains(&at), "{face} {lines}: {fired:?}");
        }
    }
}

/// 外れた鍵で消す保持コマは、今の面の持ち主の番号だけ。隠れている間は、どの持ち主のコマか分からないので触らない。
#[test]
fn an_undressed_key_drops_only_the_residual_frame_it_names() {
    let scope = ActorKey::from("0");
    let binds = DefaultBinds::with_lenders(&groups_of(GROUPS), lenders());
    for (face, key, dropped) in [
        (0, 10, true),
        (0, 1010, false),
        (100, 10, false),
        (100, 1010, true),
        (100, 2010, false),
        (200, 2010, true),
    ] {
        for hidden in [false, true] {
            let mut states = ScopeStates::new(binds.clone());
            states.apply(&scope, SurfaceTarget::Show(face));
            states.apply_bind(&scope, key, true);
            states.commit_pattern(&scope, Slot::Shell, one_frame_pattern(10, 101));
            if hidden {
                states.apply(&scope, SurfaceTarget::Hide);
            }
            let logs = capture_logs(|| {
                states.apply_bind(&scope, key, false);
            });
            let left = top_frames(states.current_pattern(&scope, Slot::Shell)).is_empty();
            let expected = dropped && !hidden;
            assert_eq!(left, expected, "面 {face} 鍵 {key} 隠れ {hidden}");
            let lines = count(&logs, "保持コマを除去 scope=0 id=10");
            assert_eq!(lines, usize::from(expected), "{logs:#?}");
        }
    }
}

/// 表のアニメーションは番号と鍵を分けて持つ。相手の着せ替えの表に無い番号の鍵は、どの着せ替えの番号とも違う。
#[test]
fn the_table_keeps_the_number_and_the_key_apart() {
    let lines = anim(10, "bind+always") + &anim(12, "bind+always");
    let mut world =
        areka_emo_compose::EmoWorld::build(&areka_parsers::shell::parse(&shell(&lines)));
    world.set_lenders(lenders(), Default::default());
    let table = AnimationTable::from_world(&world);
    let keys = |face| -> Vec<(u32, u32)> {
        (table.animations(face).iter())
            .map(|a| (a.id, a.gate))
            .collect()
    };
    assert_eq!(keys(0), [(10, 10), (12, 12)]);
    assert_eq!(keys(100), [(10, 1010), (12, u32::MAX)]);
    assert_eq!(keys(200), [(10, 2010), (12, u32::MAX)]);
}

/// 名前を持つ 2 つの相手を 1 つの指令で着け外しする。出る指令と記録は 1 件ずつで、外すと今の面の動く絵のコマも
/// 消える。どこにも無い名前は今までの `error!` を 1 行だけ残す。
#[test]
fn a_named_dress_reaches_every_lender_with_one_command_and_one_line() {
    let dress = "charset,UTF-8\r\nsakura.bindgroup10.name,帽子,麦わら\r\n";
    let table = || (groups_of(dress).remove(&0).expect("表"), true);
    let mut rig = ActorRig::from_composite_shell(
        &shell(&anim(10, "bind+always")),
        &Default::default(),
        lenders_of(vec![table(), table()]),
    );
    rig.hear_fired(at_ms(0), emote_cue(ms(0), "0", "100"));
    for (on, worn) in [("1", vec![1010, 2010]), ("0", vec![])] {
        let at = if on == "1" { 100 } else { 1000 };
        let logs = capture_logs(|| {
            let shows = bind(&mut rig, &["帽子", "麦わら", on], at);
            assert_eq!(shows.len(), 1, "{shows:?}");
        });
        assert_eq!(count(&logs, "bind 適用"), 1, "{logs:#?}");
        let binds = rig.states.worn_binds(&ActorKey::from("0"));
        assert_eq!(binds.ids(), worn, "{on}");
        assert_eq!(moves(&mut rig, "100", at + 100, at + 700), on == "1");
    }
    let logs = capture_logs(|| {
        assert_eq!(bind(&mut rig, &["帽子", "無い", "1"], 2000), []);
        assert_eq!(bind(&mut rig, &["無い", "", "1"], 2000), []);
    });
    assert_eq!(count(&logs, "名前解決できず"), 2, "{logs:#?}");
    assert_eq!(count(&logs, "ERROR"), 2, "{logs:#?}");
    assert_eq!(count(&logs, "bind_not_in_shown_surface"), 0, "{logs:#?}");
}

/// 面を出しているスコープへ読み直しの前の着せ替えが届いたら、書かれた相手だけを着せて 1 件だけ出し直す。
/// もう 1 度届いても出さない。
#[test]
fn a_restored_dress_redraws_a_shown_scope_once() {
    let dress = "charset,UTF-8\r\nsakura.bindgroup10.name,帽子,麦わら\r\n";
    let table = || (groups_of(dress).remove(&0).expect("表"), true);
    let lenders = lenders_of(vec![table(), table()]);
    let carried = crate::DressCarry {
        lender: Some(lenders.facts(LenderId(2)).expect("相手").key.clone()),
        category: "帽子".into(),
        part: "麦わら".into(),
        on: true,
    };
    let mut rig = ActorRig::from_composite_shell(&shell(""), &Default::default(), lenders);
    rig.hear_fired(at_ms(0), emote_cue(ms(0), "0", "200"));
    let mut restore = |t| {
        rig.send(SerikoMsg::DressRestore {
            actor: ActorKey::from("0"),
            at: at_ms(t),
            carried: vec![carried.clone()],
            notes: Vec::new(),
        })
    };
    let shows = restore(100);
    let [DisplayCommand::Show { binds, .. }] = &shows[..] else {
        panic!("1 件の Show: {shows:?}")
    };
    assert_eq!(binds.ids(), [2010]);
    assert_eq!(restore(200), []);
}
