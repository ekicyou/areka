//! 着せ替えの命令 1 つが、命令の前後とも有効な番号と、着せ替えの要らない animation の出ている絵を残すかの檻。
//!
//! 面 0 は着せ替え 5・7（1 つしか選べない「目」の閉・笑の順）と 8（「服」の冬）を持つ。5・7 は 101 を 500ms 出して
//! 102 を（`always` は 500ms で 101 へ戻り繰り返す）、8 は 103 を残す。1000 の刻みの抽選がどれも当てる。
//! 面 0 に置いた部品 100 も 7 と同じ animation を持つ。

use areka_emo_compose::{BindSet, Cell, ImportFrame};
use dola::time::testing::at_ms;

use crate::actor::test_support::{ActorRig, carrier_cue, single_show, top_frames};
use crate::bind::BindResolver;
use crate::looper::tests::{cfg, counting_rng};
use crate::resolve::SurfaceTarget;
use crate::state::Slot;
use crate::test_support::{part_frames, table_of};
use areka_sakura::ActorKey;

/// 7 の interval が `interval`（ほかは `bind+random,2`）の舞台を、1000 で再生を始めた後 `now` の刻みまで進める。
fn playing(interval: &str, binds: &[u32], now: i64) -> ActorRig {
    let eye = |id: u32, interval: &str| {
        let back = match interval {
            "always" => format!("animation{id}.pattern2,overlay,101,500\n"),
            // 呼ばれたときだけ再生する語は、1000 に別の animation から呼ぶ。
            "never" | "bind" => {
                format!("animation9.interval,periodic,1\nanimation9.pattern0,start,{id}\n")
            }
            _ => String::new(),
        };
        format!(
            "animation{id}.interval,{interval}\nanimation{id}.pattern0,overlay,101,0\n\
             animation{id}.pattern1,overlay,102,500\n{back}"
        )
    };
    let shell = format!(
        "surface0\n{{\nelement0,overlay,100,0,0\n{}{}animation8.interval,bind+random,2\n\
         animation8.pattern0,overlay,103,0\n}}\nsurface100\n{{\n{}}}\n\
         surface101\n{{\n}}\nsurface102\n{{\n}}\nsurface103\n{{\n}}\n",
        eye(5, "bind+random,2"),
        eye(7, interval),
        eye(7, interval),
    );
    let names = BindResolver::from_groups(&crate::bind::tests::groups_of(
        "charset,UTF-8\r\nsakura.bindgroup5.name,目,閉\r\nsakura.bindgroup7.name,目,笑\r\n\
         sakura.bindgroup8.name,服,冬\r\n",
    ));
    let (rng, _probe) = counting_rng(&[0; 4]);
    let mut rig = ActorRig::configured(
        cfg(table_of(&shell), rng),
        names,
        BindSet::from_ids(binds.iter().copied()),
    );
    rig.states
        .apply(&ActorKey::from("0"), SurfaceTarget::Show(0));
    for t in [0, 1000, now] {
        rig.tick(at_ms(t));
    }
    rig
}

/// 今の絵の番号 7 のコマ（一番上, 部品 100）。
fn seven(rig: &ActorRig) -> (Option<u32>, Option<u32>) {
    let held = rig
        .states
        .current_pattern(&ActorKey::from("0"), Slot::Shell);
    let of = |cells: Vec<(u32, u32)>| cells.iter().find(|(id, _)| *id == 7).map(|&(_, f)| f);
    (of(top_frames(held)), of(part_frames(held, 100)))
}

/// `at` に発火した着せ替えの命令が出した、ただ 1 件の `Show` の（着せ替え, 一番上のコマ）。
fn command(rig: &mut ActorRig, at: i64, tokens: &[&str]) -> (BindSet, Vec<(u32, u32)>) {
    let cue = carrier_cue("0", "bind", tokens);
    let (_, binds, pattern) = single_show(rig.hear_fired(at_ms(at), cue));
    let held = rig
        .states
        .current_pattern(&ActorKey::from("0"), Slot::Shell);
    assert_eq!(&pattern, held, "出した絵と持っている絵が同じ");
    (binds, top_frames(&pattern))
}

/// カテゴリ全体を有効にする命令の途中で外れてまた入った番号の、再生中のコマも残していた最後のコマも、1 件の `Show` に
/// 載る。遅れて届いた合図でも、今あるべきコマのまま。その後の刻みは続きから進む。
#[test]
fn frames_of_a_number_dressed_before_and_after_stay_in_the_one_show() {
    for interval in ["bind+random,2", "bind+sometimes"] {
        for (now, at, frame) in [(1100, 1200, 101), (1600, 1700, 102), (1600, 1200, 102)] {
            let mut rig = playing(interval, &[7, 8], now);
            assert_eq!(
                command(&mut rig, at, &["目", "", "1"]),
                (BindSet::from_ids([7, 8]), vec![(7, frame), (8, 103)]),
                "{interval} {now} {at}"
            );
            let later = rig.tick(at_ms(1800));
            assert_eq!(later.len(), usize::from(frame == 101), "{interval}");
            let held = rig
                .states
                .current_pattern(&ActorKey::from("0"), Slot::Shell);
            assert_eq!(top_frames(held), [(7, 102), (8, 103)], "{interval}");
        }
    }
}

/// 命令までの間に進んだコマは、命令の前に今の着せ替えで進めてから控える（前の刻みのコマへ戻さない）。
#[test]
fn frames_are_kept_as_of_the_fire_time_not_the_last_tick() {
    let mut rig = playing("bind+sometimes", &[7, 8], 1100);
    let (_, frames) = command(&mut rig, 1600, &["目", "", "1"]);
    assert_eq!(frames, [(7, 102), (8, 103)]);
}

/// 取り込んだ絵のコマも「消えている」の印も、同じ命令の後に元のまま残る。
#[test]
fn imported_frames_and_blank_marks_survive_the_same_command() {
    let imported = ImportFrame {
        picture: 4,
        x: 1,
        y: 2,
    };
    for cell in [Cell::Imported(imported), Cell::Blank] {
        let mut rig = playing("bind+random,2", &[7, 8], 1600);
        let me = ActorKey::from("0");
        let mut pattern = rig.states.current_pattern(&me, Slot::Shell).clone();
        match cell {
            Cell::Imported(frame) => pattern.set_import(7, frame),
            _ => pattern.set_blank(7),
        }
        rig.states.commit_pattern(&me, Slot::Shell, pattern.clone());
        let cue = carrier_cue("0", "bind", &["目", "", "1"]);
        let (_, _, shown) = single_show(rig.hear_fired(at_ms(1700), cue));
        assert_eq!(shown, pattern, "{cell:?}");
    }
}

/// 命令の後に無効の番号のコマは戻さない（ほかのパーツへ替わった・脱いだ）。
#[test]
fn frames_of_a_number_left_undressed_are_not_put_back() {
    for (binds, tokens, after) in [
        ([5, 8], ["目", "", "1"], vec![7, 8]),
        ([7, 8], ["目", "笑", "0"], vec![8]),
    ] {
        let mut rig = playing("bind+random,2", &binds, 1600);
        assert_eq!(
            command(&mut rig, 1700, &tokens),
            (BindSet::from_ids(after), vec![(8, 103)]),
            "{tokens:?}"
        );
    }
}

/// 着せ替えが要らない interval の絵は、同じ番号の着せ替えが外れても（命令の途中で外れてまた入っても）1 件の `Show` に
/// 残り、その後の刻みも、部品に書いた同じ animation と同じコマのまま続く。
#[test]
fn frames_of_an_unconditional_animation_do_not_follow_the_dressing() {
    for interval in [
        "runonce",
        "runonce+random,2",
        "random,2",
        "always",
        "periodic,1",
        "never",
    ] {
        for (tokens, after) in [
            (["目", "笑", "0"], vec![8]),
            (["目", "閉", "1"], vec![5, 8]),
            (["目", "", "1"], vec![7, 8]),
        ] {
            for at in [1200, 1700] {
                let label = format!("{interval} {tokens:?} {at}");
                let mut rig = playing(interval, &[7, 8], at - 100);
                let before = seven(&rig);
                assert!(before.0.is_some() || interval == "always", "{label}");
                assert_eq!(before.0, before.1, "{label}");
                let (binds, frames) = command(&mut rig, at, &tokens);
                assert_eq!(binds, BindSet::from_ids(after.clone()), "{label}");
                let shown = frames.iter().find(|&&(id, _)| id == 7).map(|&(_, f)| f);
                assert_eq!((shown, shown), before, "{label}");
                assert!(frames.contains(&(8, 103)), "{label}");
                for t in [1750, 1900] {
                    rig.tick(at_ms(t));
                    assert_eq!(seven(&rig), (Some(102), Some(102)), "{label} {t}");
                }
            }
        }
    }
}

/// 着せ替えが要る interval の絵は、番号が外れたら一番上でも部品でも消え、その後の刻みでも戻らない。
#[test]
fn frames_of_a_bound_animation_are_lost_with_the_dressing() {
    for interval in ["bind+random,2", "bind+runonce", "bind+runonce+random,2"] {
        for at in [1200, 1700] {
            let mut rig = playing(interval, &[7, 8], at - 100);
            assert!(seven(&rig).0.is_some(), "{interval} {at}");
            let (_, frames) = command(&mut rig, at, &["目", "笑", "0"]);
            assert_eq!(frames, [(8, 103)], "{interval} {at}");
            for t in [1750, 1900] {
                rig.tick(at_ms(t));
                assert_eq!(seven(&rig), (None, None), "{interval} {at} {t}");
            }
        }
    }
}

/// 呼ばれた純 `bind` が一番上に残した絵は、番号が外れたら消える。
#[test]
fn a_frame_left_by_a_called_pure_bind_is_lost_with_the_dressing() {
    let mut rig = playing("bind", &[7, 8], 1600);
    assert_eq!(seven(&rig).0, Some(102));
    let (_, frames) = command(&mut rig, 1700, &["目", "笑", "0"]);
    assert_eq!(frames, [(8, 103)]);
    rig.tick(at_ms(1900));
    assert_eq!(seven(&rig).0, None);
}
