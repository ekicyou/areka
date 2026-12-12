//! 有効になり直した着せ替えの、部品に残った印と時計の後始末の檻。
//!
//! 入れ物へ時計と印を直に置くので、見えているかに依らない（評価は 1 度も回さない）。

use dola::time::testing::at_ms;

use super::{Container, PartAnim, PartClocks};
use crate::state::Slot;
use crate::table::{AnimationTable, LoopAnimation};
use crate::test_support::{capture_logs, count, part_playing, scope, table_of};
use crate::trigger::{Armed, BindOn, BindsOn};
use areka_emo_compose::PartKey;
use areka_sakura::ActorKey;

const PART: PartKey = PartKey::Surface(100);

/// 部品 100 の animation 5 が `interval` の表。
fn table(interval: &str) -> AnimationTable {
    table_of(&format!(
        "surface100\n{{\nanimation5.interval,{interval}\nanimation5.pattern0,overlay,101,0\n\
         animation5.pattern1,overlay,102,500\n}}\nsurface101\n{{\n}}\nsurface102\n{{\n}}\n"
    ))
}

fn container<'a>(clocks: &'a mut PartClocks, who: &ActorKey) -> &'a mut Container {
    clocks
        .clocks
        .entry(who.clone())
        .or_default()
        .entry(Slot::Shell)
        .or_default()
}

/// 着せ替えが要る番号 5 の入れ直しだけが、残った時計（再生中も末尾の保持も）と止めた印を捨てる。再生中の時計だけを
/// 停止と記録する。ほかの番号の入れ直し・着せ替えの要らない同じ番号・`bind+random`・ほかのスコープは残る。
#[test]
fn clocks_and_stop_marks_go_only_for_the_redressed_bound_animation() {
    let playing = part_playing(at_ms(0)).expect("再生中");
    let residual = PartAnim::Residual { frame_index: 1 };
    for (interval, redressed, clock, dropped, logged) in [
        ("bind+always", 5, playing, true, 1),
        ("bind+runonce", 5, residual, true, 0),
        ("bind+always", 7, playing, false, 0),
        ("always", 5, playing, false, 0),
        ("bind+random,2", 5, playing, false, 0),
    ] {
        let mut clocks = PartClocks::default();
        let (me, other) = (scope(), ActorKey::from("1"));
        for who in [&me, &other] {
            let c = container(&mut clocks, who);
            c.clocks.insert((PART, 5), clock);
            c.stopped.insert((PART, 5));
        }
        let logs = capture_logs(|| {
            clocks.forget_dressed(&(me.clone(), Slot::Shell), &table(interval), &[redressed]);
        });
        let left = |c: &Container| (c.clocks.len(), c.stopped.len());
        let expected = if dropped { (0, 0) } else { (1, 1) };
        assert_eq!(
            left(container(&mut clocks, &me)),
            expected,
            "{interval} {redressed}"
        );
        assert_eq!(left(container(&mut clocks, &other)), (1, 1), "{interval}");
        assert_eq!(
            count(&logs, "bind から外れた ID の再生を停止"),
            logged,
            "{interval} {redressed}: {logs:#?}"
        );
    }
}

/// 部品の 1 回の印と周期の周も同じ範囲で捨てる。どの検体も印を 1 つだけ持ち、残っていれば次の開始が無い。
#[test]
fn part_marks_are_forgotten_only_for_the_redressed_bound_animation() {
    let on_at = |at| {
        let on = BindOn {
            at: at_ms(at),
            counted: 0,
        };
        BindsOn::from([(5, on)])
    };
    for (interval, redressed, at, now, expected) in [
        ("bind+runonce", 5, 3400, 3900, vec![at_ms(3400)]),
        ("bind+runonce", 7, 0, 3900, vec![]),
        ("runonce", 5, 3400, 3900, vec![]),
        ("bind+periodic,1", 5, 3400, 4500, vec![at_ms(4400)]),
        ("bind+periodic,1", 7, 0, 3900, vec![]),
        ("periodic,1", 5, 3400, 3900, vec![]),
    ] {
        let table = table(interval);
        let a: LoopAnimation = table.animations(100)[0].clone();
        let mut state = Armed::arm(at_ms(0), true, None);
        state.commit(&a, at_ms(3000), false, Some(&on_at(0)));
        let mut clocks = PartClocks::default();
        container(&mut clocks, &scope()).armed.insert(PART, state);

        clocks.forget_dressed(&(scope(), Slot::Shell), &table, &[redressed]);
        assert_eq!(
            container(&mut clocks, &scope()).armed[&PART].next_starts(
                &a,
                at_ms(now),
                None,
                Some(&on_at(at))
            ),
            expected,
            "{interval} {redressed}"
        );
    }
}
