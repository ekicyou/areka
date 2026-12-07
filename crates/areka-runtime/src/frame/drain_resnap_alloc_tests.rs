//! 温まりの後、表示の指令を受け取って畳むフレームと何も届かないフレームが確保しないこと。

use alloc_count_kit::{AllocSession, AllocTally};
use areka_emo_compose::{BindSet, PatternState};
use areka_emo_present::{PresentCommand, TargetId};

use super::{DrainFold, drain_present_commands};

fn show(target: u32, surface_id: u32) -> PresentCommand {
    PresentCommand::ShowSurface {
        target: TargetId(target),
        surface_id,
        binds: BindSet::default(),
        pattern: PatternState::default(),
        reply: None,
    }
}

/// 1 フレームに届く指令（同じ target へ続く `ShowSurface` は畳まれ、`Hide` が区切る）。
fn frame_commands(n: u32) -> Vec<PresentCommand> {
    if n % 3 == 2 {
        return Vec::new();
    }
    vec![
        show(0, n),
        show(0, n + 1),
        show(1, n),
        PresentCommand::Hide {
            target: TargetId(2),
            reply: None,
        },
        show(0, n + 2),
    ]
}

/// `frames` 個のフレームを回し、温まりの後の各フレームを数える。`extra_at` 番目のフレームで確保を 1 つ足す。
fn counted_frames(frames: u32, extra_at: Option<u32>) -> Vec<(AllocTally, usize)> {
    let session = AllocSession::begin();
    let (tx, rx) = areka_actor::retained_channel::<PresentCommand>();
    let mut fold = DrainFold::default();
    let mut frame = |cmds: &mut Vec<PresentCommand>, extra: bool| {
        let mut applied = 0;
        for cmd in cmds.drain(..) {
            tx.send(cmd).expect("受信端は生きている");
        }
        drain_present_commands(&rx, &mut fold, |cmd| {
            applied += 1;
            drop(cmd);
        });
        if extra {
            drop(std::hint::black_box(Box::new(0u64)));
        }
        applied
    };
    for n in 0..3 {
        frame(&mut frame_commands(n), false);
    }
    (0..frames)
        .map(|n| {
            let mut cmds = frame_commands(n);
            let (applied, tally) = session.window(|| frame(&mut cmds, extra_at == Some(n)));
            (tally, applied)
        })
        .collect()
}

#[test]
fn receiving_present_commands_allocates_nothing_after_warm_up() {
    let counts = counted_frames(30, None);
    assert!(
        counts.iter().any(|&(_, applied)| applied == 4),
        "畳んだ指令を当てるフレームを踏む"
    );
    assert!(
        counts.iter().any(|&(_, applied)| applied == 0),
        "何も届かないフレームを踏む"
    );
    for (n, (tally, _)) in counts.iter().enumerate() {
        assert_eq!(tally.allocs, 0, "{n} 番目のフレーム: {tally:?}");
        assert_eq!(tally.reallocs, 0, "{n} 番目のフレーム: {tally:?}");
    }
}

#[test]
fn one_added_allocation_while_receiving_turns_the_cage_red() {
    let counts = counted_frames(30, Some(10));
    let bad: Vec<usize> = (0..counts.len())
        .filter(|&n| counts[n].0.allocs != 0 || counts[n].0.reallocs != 0)
        .collect();
    assert_eq!(bad, [10]);
    assert_eq!(counts[10].0.allocs, 1);
}
