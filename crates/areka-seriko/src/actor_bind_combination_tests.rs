//! 着せ替えの命令・面の切り替え・刻みをアクターの入り口へ流し、組み合わせの animation が `Show` に載るまでの檻。
//!
//! 面 0 は一番上の行と、置いた部品 100 の行に同じ animation を持つ。どの時刻でも、一番上と部品の欄は同じコマになる。

use areka_emo_compose::{BindSet, PatternState};
use areka_sakura::ActorKey;
use dola::TimeSpan;
use dola::time::testing::at_ms;

use crate::actor::test_support::{
    ActorRig, carrier_cue, emote_cue, frames, single_show, top_frames,
};
use crate::bind::BindResolver;
use crate::looper::tests::{always_fire, cfg};
use crate::output::DisplayCommand;
use crate::state::Slot;
use crate::test_support::{capture_logs, count, part_frames, table_of, text};

/// 101 を 500ms 出して 102 を残す。`bind+always` は 102 も 500ms で 101 へ戻り、繰り返す。
fn anim(id: u32, interval: &str) -> String {
    let back = match interval {
        "bind+always" => format!("animation{id}.pattern2,overlay,101,500\n"),
        _ => String::new(),
    };
    format!(
        "animation{id}.interval,{interval}\nanimation{id}.pattern0,overlay,101,0\n\
         animation{id}.pattern1,overlay,102,500\n{back}"
    )
}

/// 一番上と部品 100 の両方に `lines` を持つ舞台。1 つしか選べない「目」は閉＝5・笑＝7 の順、相方の「目」の閉も 5。
/// 抽選はいつも当たる。
fn rig(lines: &str, binds: &[u32]) -> ActorRig {
    let shell = format!(
        "surface0\n{{\nelement0,overlay,100,0,0\n{lines}}}\nsurface100\n{{\n{lines}}}\n\
         surface101\n{{\n}}\nsurface102\n{{\n}}\n"
    );
    let names = BindResolver::from_groups(&crate::bind::tests::groups_of(
        "charset,UTF-8\r\nsakura.bindgroup5.name,目,閉\r\nsakura.bindgroup7.name,目,笑\r\n\
         kero.bindgroup5.name,目,閉\r\n",
    ));
    ActorRig::configured(
        cfg(table_of(&shell), always_fire()),
        names,
        BindSet::from_ids(binds.iter().copied()),
    )
}

/// `at` に発火した、`who` の面を `key` にする命令。
fn face(rig: &mut ActorRig, who: &str, key: &str, at: i64) -> Vec<DisplayCommand> {
    rig.hear_fired(at_ms(at), emote_cue(TimeSpan::ZERO, who, key))
}

/// `at` に発火した、`who` の着せ替えの命令。
fn bind(rig: &mut ActorRig, who: &str, tokens: &[&str], at: i64) -> Vec<DisplayCommand> {
    rig.hear_fired(at_ms(at), carrier_cue(who, "bind", tokens))
}

/// 一番上と部品が同じコマであることを確かめ、（番号, 絵）の 1 つの列で読む。
fn both(pattern: &PatternState, at: &str) -> Vec<(u32, u32)> {
    let top = top_frames(pattern);
    assert_eq!(part_frames(pattern, 100), top, "一番上と部品が違う: {at}");
    top
}

fn held(rig: &ActorRig, at: &str) -> Vec<(u32, u32)> {
    both(
        (rig.states).current_pattern(&ActorKey::from("0"), Slot::Shell),
        at,
    )
}

/// 組み合わせが 1200 に始められるようになる道。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// 見えている面で、1200 の命令で有効になる。
    Dress,
    /// 同じ命令が、1500 の刻みの後に遅れて届く。
    LateDress,
    /// 既定で有効な着せ替えで、面が 1200 に初めて見える。
    Boot,
    /// 隠れている間に外して付け直した面が、1200 に見え直す。
    RedressHidden,
}

/// `way` で始めた舞台と、最後に流した刻みの時刻と、始まった評価が出したただ 1 件の `Show` の絵。
fn start(interval: &str, way: Way) -> (ActorRig, i64, PatternState) {
    let dressed = matches!(way, Way::Boot | Way::RedressHidden);
    let mut rig = rig(&anim(5, interval), if dressed { &[5] } else { &[] });
    if way != Way::Boot {
        face(&mut rig, "0", "0", 0);
    }
    if way == Way::RedressHidden {
        rig.tick(at_ms(300));
        face(&mut rig, "0", "-1", 400);
        assert_eq!(bind(&mut rig, "0", &["目", "閉", "0"], 600), []);
        assert_eq!(rig.tick(at_ms(700)), [], "{interval}");
        assert_eq!(bind(&mut rig, "0", &["目", "閉", "1"], 900), []);
    }
    let late = way == Way::LateDress;
    let last = if late { 1500 } else { 1100 };
    for t in (1000..=last).step_by(100) {
        assert_eq!(rig.tick(at_ms(t)), [], "{interval} {way:?} {t}");
    }
    let shown = if dressed {
        face(&mut rig, "0", "0", 1200)
    } else {
        bind(&mut rig, "0", &["目", "閉", "1"], 1200)
    };
    let (_, _, pattern) = single_show(shown);
    (rig, last.max(1200), pattern)
}

/// `starts` の始まりから、時刻 `at` に出ているはずの番号 5 のコマ。`bind+always` の 101 は静止の絵と同じなので
/// 欄に載らない。
fn expected(interval: &str, starts: &[i64], at: i64) -> Vec<(u32, u32)> {
    let Some(start) = starts.iter().rfind(|&&s| s <= at) else {
        return vec![];
    };
    let frame = match (interval, at - start) {
        ("bind+always", t) if t % 1000 < 500 => return vec![],
        ("bind+always", _) => 102,
        (_, t) => 101 + u32::from(t >= 500),
    };
    vec![(5, frame)]
}

/// 動く組み合わせの全部が、命令・遅れた命令・既定の着せ替え・隠れている間の付け外しのどの道でも、一番上と部品で
/// 同じ時刻に同じコマを出す。始まりの評価の `Show` は 1 件で、その時刻のコマがもう載っている。
#[test]
fn every_combination_shows_the_same_frames_on_the_top_and_on_a_part() {
    // 文字は 2600 から 50ms に 1 字なので、3 文字目は 2700。
    for (words, starts) in [
        (&["bind+always", "bind+runonce"][..], &[1200][..]),
        (
            &["bind+random,5", "bind+sometimes", "bind+rarely"],
            &[2000, 3000],
        ),
        (&["bind+periodic,1"], &[2200, 3200]),
        (&["bind+talk,3"], &[2700]),
        (
            &[
                "bind+runonce+random,5",
                "bind+runonce+sometimes",
                "bind+runonce+rarely",
                "runonce+random,5",
                "runonce+sometimes",
                "runonce+rarely",
            ],
            &[1200, 2000, 3000],
        ),
        (
            &["bind+runonce+periodic,1", "runonce+periodic,1"],
            &[1200, 2200, 3200],
        ),
        (&["bind+runonce+talk,3", "runonce+talk,3"], &[1200, 2700]),
    ] {
        for &interval in words {
            let bound = interval.starts_with("bind");
            for way in [Way::Dress, Way::LateDress, Way::Boot, Way::RedressHidden] {
                if !bound && way != Way::Boot {
                    continue;
                }
                let (mut rig, last, pattern) = start(interval, way);
                let at = |t: i64| format!("{interval} {way:?} {t}");
                assert_eq!(
                    both(&pattern, &at(last)),
                    expected(interval, starts, last),
                    "{}",
                    at(last)
                );
                for t in (last + 100..=3900).step_by(100) {
                    if t == 2600 {
                        rig.hear_fired(at_ms(t), text(TimeSpan::ZERO, "0", "あいうえおかきくけ"));
                    }
                    rig.tick(at_ms(t));
                    assert_eq!(
                        held(&rig, &at(t)),
                        expected(interval, starts, t),
                        "{}",
                        at(t)
                    );
                }
                if bound {
                    let off = bind(&mut rig, "0", &["目", "閉", "0"], 3950);
                    let (_, binds, pattern) = single_show(off);
                    assert_eq!(binds, BindSet::from_ids([]));
                    assert_eq!(both(&pattern, &at(3950)), [], "{}", at(3950));
                    for t in (4000..=5300).step_by(100) {
                        assert_eq!(rig.tick(at_ms(t)), [], "{}", at(t));
                    }
                }
            }
        }
    }
}

/// 1 つの命令で片方が外れて片方が入ると、外れた絵が消えて入った方が始まった `Show` が 1 件だけ出る。入った方は命令の
/// 発火の時刻から進む。
#[test]
fn a_swap_in_one_command_drops_one_and_starts_the_other_in_one_show() {
    for (old, new, ticked, fired, shown, next) in [
        ("bind+always", "bind+runonce", 1600, 1600, 101, (2100, 102)),
        ("bind+runonce", "bind+always", 1600, 1000, 102, (2500, 102)),
        ("bind+runonce", "bind+runonce", 1200, 1200, 101, (1700, 102)),
    ] {
        let case = format!("{old} → {new}");
        let mut rig = rig(&format!("{}{}", anim(5, old), anim(7, new)), &[5]);
        face(&mut rig, "0", "0", 0);
        for t in [600, ticked] {
            rig.tick(at_ms(t));
        }
        assert_eq!(held(&rig, &case), [(5, 102)], "{case}");
        let cmds = bind(&mut rig, "0", &["目", "笑", "1"], fired);
        let (_, binds, pattern) = single_show(cmds);
        assert_eq!(binds, BindSet::from_ids([7]), "{case}");
        assert_eq!(both(&pattern, &case), [(7, shown)], "{case}");
        rig.tick(at_ms(next.0));
        assert_eq!(held(&rig, &case), [(7, next.1)], "{case}");
    }
}

/// カテゴリ全体を有効にする命令の途中で外れてまた入った `bind+runonce` は、残していた最後のコマも再生中のコマも
/// 1 件の `Show` に載ったまま、1 回も始め直さない。
#[test]
fn a_category_wide_command_keeps_a_bound_runonce_without_restarting_it() {
    let lines = format!("{}{}", anim(5, "bind+runonce"), anim(7, "bind+runonce"));
    for (at, frame) in [(1200, 102), (300, 101)] {
        let mut rig = rig(&lines, &[7]);
        face(&mut rig, "0", "0", 0);
        rig.tick(at_ms(at - 100));
        let logs = capture_logs(|| {
            let (_, binds, pattern) = single_show(bind(&mut rig, "0", &["目", "", "1"], at));
            assert_eq!(binds, BindSet::from_ids([7]), "{at}");
            assert_eq!(both(&pattern, "命令"), [(7, frame)], "{at}");
            if frame == 101 {
                assert_eq!(rig.tick(at_ms(450)), []);
                rig.tick(at_ms(500));
                assert_eq!(held(&rig, "前の始まりの続き"), [(7, 102)]);
            }
            for t in [at + 500, at + 900] {
                assert_eq!(rig.tick(at_ms(t)), [], "{t}");
            }
        });
        assert_eq!(held(&rig, "後"), [(7, 102)], "{at}");
        assert_eq!(count(&logs, "runonce を鳴らした"), 0, "{at}: {logs:#?}");
    }
}

/// 着せ替えの命令は宛てのスコープの組み合わせだけを動かし、別のスコープには `Show` も始まりも 1 つも足さない。
#[test]
fn a_command_moves_only_the_scope_it_is_addressed_to() {
    for interval in ["bind+always", "bind+runonce"] {
        let mut rig = rig(&anim(5, interval), &[]);
        for who in ["0", "1"] {
            face(&mut rig, who, "0", 0);
        }
        rig.tick(at_ms(900));
        let first = bind(&mut rig, "1", &["目", "閉", "1"], 1000);
        assert_eq!(frames(&first, 5).len(), 1, "{interval}");
        assert_eq!(
            frames(&rig.tick(at_ms(1600)), 5),
            [("1", Some(102))],
            "{interval}"
        );
        assert_eq!(held(&rig, interval), []);

        // 相方だけを外しても、後から有効にした本体の続きは 1700 から。
        bind(&mut rig, "0", &["目", "閉", "1"], 1700);
        bind(&mut rig, "1", &["目", "閉", "0"], 1800);
        assert_eq!(
            frames(&rig.tick(at_ms(2250)), 5),
            [("0", Some(102))],
            "{interval}"
        );
    }
}
