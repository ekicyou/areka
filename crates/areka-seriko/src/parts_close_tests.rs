//! 窓の閉じ・隠す・見えなくなったで部品の 3 語の時計をどう扱うかの檻。

use std::collections::BTreeSet;

use areka_emo_compose::{PartKey, PatternState};
use dola::time::testing::at_ms;

use super::PartAnim;
use super::trigger_tests::Rig;
use crate::state::Slot;
use crate::test_support::{capture_logs, part_frames, part_playing as playing, scope};

/// 一番上 0 が子 100 を置き、一番上 1 は何も置かない。100 の `runonce`（animation 0）は 101 → 100ms で
/// 102 を保つ（`-1` なし）。`periodic,1`（animation 1）は 111 → 300ms で 112 → 300ms で `-1`。
const CLOSE: &str = "surface0\n{\nelement0,overlay,100,0,0\n}\nsurface1\n{\n}\n\
    surface100\n{\nanimation0.interval,runonce\n\
    animation0.pattern0,overlay,101,0,0,0\n\
    animation0.pattern1,overlay,102,100,0,0\n\
    animation1.interval,periodic,1\n\
    animation1.pattern0,overlay,111,0,0,0\n\
    animation1.pattern1,overlay,112,300,0,0\n\
    animation1.pattern2,overlay,-1,300,0,0\n}\n";

/// `CLOSE` に、長い `talk,3`（animation 2）・`random,2`（animation 3）・終わりなしの `always`
/// （animation 4）を足したもの。
const MIXED: &str = "surface0\n{\nelement0,overlay,100,0,0\n}\nsurface1\n{\n}\n\
    surface100\n{\nanimation0.interval,runonce\n\
    animation0.pattern0,overlay,101,0,0,0\n\
    animation0.pattern1,overlay,102,100,0,0\n\
    animation1.interval,periodic,1\n\
    animation1.pattern0,overlay,111,0,0,0\n\
    animation1.pattern1,overlay,112,300,0,0\n\
    animation1.pattern2,overlay,-1,300,0,0\n\
    animation2.interval,talk,3\n\
    animation2.pattern0,overlay,121,0,0,0\n\
    animation2.pattern1,overlay,-1,5000,0,0\n\
    animation3.interval,random,2\n\
    animation3.pattern0,overlay,131,0,0,0\n\
    animation3.pattern1,overlay,-1,5000,0,0\n\
    animation4.interval,always\n\
    animation4.pattern0,overlay,141,0,0,0\n\
    animation4.pattern1,overlay,142,100,0,0\n}\n";

/// 窓を閉じても部品の再生中の 3 語と末尾で保つコマは残り、閉じている間も開始からの経過で進み、
/// 開いた後に今のコマを出す（一番上と同じ）。
#[test]
fn closing_the_window_keeps_part_word_clocks_running() {
    let mut rig = Rig::new(CLOSE, &[]);
    let top = PatternState::default();
    let held = Some(PartAnim::Residual { frame_index: 1 });

    rig.tick_with(0, at_ms(1000), true, &top);
    assert_eq!(rig.clock(100, 0), playing(at_ms(1000)));
    let p = rig.tick_with(0, at_ms(2010), true, &top);
    assert_eq!(rig.clock(100, 0), held);
    assert_eq!(rig.clock(100, 1), playing(at_ms(2000)));
    assert_eq!(part_frames(&p, 100), vec![(0, 102), (1, 111)]);

    let p = rig.tick_with(0, at_ms(2100), false, &top);
    assert_eq!(rig.clock(100, 0), held, "閉じても末尾で保つコマを残す");
    assert_eq!(
        rig.clock(100, 1),
        playing(at_ms(2000)),
        "閉じても再生中の時計を残す"
    );
    assert_eq!(part_frames(&p, 100), vec![(0, 102), (1, 111)]);
    rig.tick_with(0, at_ms(2350), false, &top);
    assert_eq!(rig.clock(100, 1), playing(at_ms(2000)));

    let p = rig.tick_with(0, at_ms(2400), true, &top);
    assert_eq!(
        part_frames(&p, 100),
        vec![(0, 102), (1, 112)],
        "開いた後は開始からの経過のコマ"
    );
    rig.tick_with(0, at_ms(2700), true, &top);
    assert_eq!(rig.clock(100, 1), None, "閉じていた間も進んで `-1` に着く");
    assert_eq!(rig.clock(100, 0), held);
}

/// `MIXED` の 5 本を全部始める: `runonce` は末尾で保ち、`periodic`・`talk`・`random`・`always` は再生中。
fn start_all() -> Rig {
    let mut rig = Rig::new(MIXED, &[0]);
    let top = PatternState::default();
    rig.talk_tick(0, at_ms(1000), &top);
    rig.talk_tick(0, at_ms(1120), &top);
    rig.tick(0, at_ms(2010));
    assert_eq!(
        rig.clock(100, 0),
        Some(PartAnim::Residual { frame_index: 1 })
    );
    assert_eq!(rig.clock(100, 1), playing(at_ms(2000)));
    assert!(matches!(rig.clock(100, 2), Some(PartAnim::Playing { .. })));
    assert_eq!(rig.clock(100, 3), playing(at_ms(1000)));
    assert_eq!(rig.clock(100, 4), playing(at_ms(1000)));
    rig
}

/// 3 語の時計を捨てた記録だけ（`talk` の行は除かない）。
fn drops(lines: Vec<String>) -> Vec<String> {
    lines
        .into_iter()
        .filter(|l| l.contains("停止（") || l.contains("時計を捨てた"))
        .collect()
}

fn assert_stop(line: &str, level: &str, text: &str, animation_id: u32) {
    assert!(line.starts_with(&format!("level={level} ")), "{line}");
    assert!(line.contains(&format!("message={text} ")), "{line}");
    for f in ["scope=\"0\"", "slot=Shell", "part=100"] {
        assert!(line.contains(f), "{f} in {line}");
    }
    assert!(
        line.contains(&format!("animation_id={animation_id}")),
        "{line}"
    );
}

/// 隠す（`\s[-1]`）は 3 語の時計を全部捨て、再生中の 3 語を animation ごとに「面を隠して捨てた」と
/// 記録する（`talk` は `debug!`）。末尾で保っていたコマは今の `debug!` の行のまま。抽選と終わりなしの
/// `always` の時計は残す。
#[test]
fn hiding_drops_part_word_clocks_and_logs_each_playing_one() {
    let mut rig = start_all();
    let lines = drops(capture_logs(|| {
        rig.clocks.drop_hidden(&scope(), Slot::Shell, &rig.table)
    }));
    assert_eq!(lines.len(), 3, "{lines:#?}");
    assert_stop(&lines[0], "DEBUG", "seriko: part 引き金の時計を捨てた", 0);
    assert_stop(
        &lines[1],
        "INFO",
        "seriko: part 停止（面を隠して捨てた）",
        1,
    );
    assert_stop(
        &lines[2],
        "DEBUG",
        "seriko: part 停止（面を隠して捨てた）",
        2,
    );
    for id in [0, 1, 2] {
        assert_eq!(rig.clock(100, id), None, "animation {id}");
    }
    assert_eq!(rig.clock(100, 3), playing(at_ms(1000)));
    assert_eq!(rig.clock(100, 4), playing(at_ms(1000)));
}

/// 見えなくなった部品は 3 語の時計を全部捨て、再生中の 3 語を animation ごとに「見えなくなって捨てた」と
/// 記録する（`talk` は `debug!`）。見えない間も抽選と終わりなしの `always` の時計は残る。
#[test]
fn unseen_part_drops_word_clocks_and_logs_each_playing_one() {
    let mut rig = start_all();
    let lines = drops(capture_logs(|| {
        rig.tick(1, at_ms(2100));
    }));
    assert_eq!(lines.len(), 3, "{lines:#?}");
    assert_stop(&lines[0], "DEBUG", "seriko: part 引き金の時計を捨てた", 0);
    assert_stop(
        &lines[1],
        "INFO",
        "seriko: part 停止（見えなくなって捨てた）",
        1,
    );
    assert_stop(
        &lines[2],
        "DEBUG",
        "seriko: part 停止（見えなくなって捨てた）",
        2,
    );
    for id in [0, 1, 2] {
        assert_eq!(rig.clock(100, id), None, "animation {id}");
    }
    assert_eq!(rig.clock(100, 3), playing(at_ms(1000)), "見えない間の抽選");
    assert_eq!(
        rig.clock(100, 4),
        playing(at_ms(1000)),
        "終わりなしの always"
    );
    assert!(rig.armed().is_empty());
}

/// 表の差し替えは再生中の時計を animation ごとに「表の差し替えで捨てた」と記録して捨てる（`talk`・
/// `always` は `debug!`）。末尾で保っていたコマは記録しない。
#[test]
fn table_replacement_logs_each_playing_part_clock() {
    let mut rig = start_all();
    let lines: Vec<String> = capture_logs(|| rig.clocks.clear(Slot::Shell, |_| Some(&rig.table)))
        .into_iter()
        .filter(|l| l.contains("停止（"))
        .collect();
    let text = "seriko: part 停止（表の差し替えで捨てた）";
    assert_eq!(lines.len(), 4, "{lines:#?}");
    assert_stop(&lines[0], "INFO", text, 1);
    assert_stop(&lines[1], "DEBUG", text, 2);
    assert_stop(&lines[2], "INFO", text, 3);
    assert_stop(&lines[3], "DEBUG", text, 4);
    for id in 0..5 {
        assert_eq!(rig.clock(100, id), None, "animation {id}");
    }
}

/// この評価で鳴らした 3 語の時計を見えないまま捨てたら、停止の記録に「絵に出さずに捨てた」を足す。
/// 鳴らしていない時計には足さない。
#[test]
fn fired_word_clock_dropped_unseen_logs_unshown() {
    let rig = start_all();
    let mut container = super::Container::default();
    let fired = PartKey::Surface(100);
    for id in [1, 2] {
        container.clocks.insert(
            (fired, id),
            PartAnim::Playing {
                started_at: at_ms(2000),
                acts_through: None,
            },
        );
    }
    let lines: Vec<String> = capture_logs(|| {
        super::drop_unseen_transient(
            &mut container,
            &rig.table,
            &scope(),
            Slot::Shell,
            &super::part_walk::WalkScratch::default(),
            &BTreeSet::from([(fired, 1)]),
        )
    })
    .into_iter()
    .filter(|l| l.contains("停止（") || l.contains("絵に出さずに"))
    .collect();
    assert_eq!(lines.len(), 3, "{lines:#?}");
    assert_stop(
        &lines[0],
        "INFO",
        "seriko: part 鳴らした再生を絵に出さずに捨てた",
        1,
    );
    assert_stop(
        &lines[1],
        "INFO",
        "seriko: part 停止（見えなくなって捨てた）",
        1,
    );
    assert_stop(
        &lines[2],
        "DEBUG",
        "seriko: part 停止（見えなくなって捨てた）",
        2,
    );
    assert!(container.clocks.is_empty());
}
