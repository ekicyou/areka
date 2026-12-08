//! `\s`・`\b`（隠すを含む）で一番上の再生を捨てるときの停止の記録の檻。

use std::collections::BTreeMap;

use dola::time::testing::{at_ms, ms};

use super::test_support::*;
use super::*;
use crate::looper::tests::counting_rng;
use crate::output::MockSurfaceOutput;
use crate::table::AnimationTable;
use crate::test_support::{capture_logs, cue, empty_states, table_of};

/// 面 0: 0 は `always`、1 は抽選（201 → 300ms で -1）。面 1 は何も持たない。
const FACE: &str = "surface0
{
animation0.interval,always
    animation0.pattern0,overlay,101,0,0,0
    animation0.pattern1,overlay,102,100,0,0
animation1.interval,random,2
    animation1.pattern0,overlay,201,0,0,0
    animation1.pattern1,overlay,-1,300,0,0
}
surface1
{
}
surface101
{
}
surface102
{
}
surface201
{
}
";

struct Rig {
    states: ScopeStates,
    rt: LoopRuntime,
    out: MockSurfaceOutput,
}

impl Rig {
    fn send(&mut self, msg: SerikoMsg) {
        let _ = handle_message(
            &tiny_resolver(),
            &BindResolver::empty(),
            &mut self.states,
            &mut self.rt,
            &mut self.out,
            msg,
        );
    }
}

/// `slot` 側の面 0 を出し、1000 の境界で抽選の 1 を始めた所（`always` の 0 も再生中）。
fn playing(slot: Slot) -> Rig {
    let (rng, _) = counting_rng(&[0]);
    let (shell_table, balloon_tables) = match slot {
        Slot::Shell => (table_of(FACE), BTreeMap::new()),
        Slot::Balloon => (
            AnimationTable::empty(),
            BTreeMap::from([(ActorKey::from("0"), table_of(FACE))]),
        ),
    };
    let mut rig = Rig {
        states: empty_states(),
        rt: LoopRuntime::new(SerikoLoopConfig {
            shell_table,
            balloon_tables,
            rng,
            pick_rng: crate::seeded_rng(0),
            wait_rng: crate::seeded_rng(0),
            text_routing: crate::TextRouting::default(),
            naming_defaults: Default::default(),
        }),
        out: MockSurfaceOutput::new(),
    };
    rig.send(SerikoMsg::Tick { now: at_ms(0) });
    rig.send(SerikoMsg::Cue(face_cue(slot, 0, "0")));
    rig.send(SerikoMsg::Tick { now: at_ms(1000) });
    rig
}

fn face_cue(slot: Slot, at: u32, key: &str) -> TalkCue {
    let command = match slot {
        Slot::Shell => CueCommand::Emote { key: key.into() },
        Slot::Balloon => CueCommand::BalloonSurface { key: key.into() },
    };
    cue(ms(at), "0", command, dola::TimeSpan::ZERO)
}

/// 面を `key` へ替えたときの停止の記録。
fn stop_lines(slot: Slot, key: &str) -> Vec<String> {
    let mut rig = playing(slot);
    capture_logs(|| rig.send(SerikoMsg::Cue(face_cue(slot, 1100, key))))
        .into_iter()
        .filter(|l| l.contains("loop 停止"))
        .collect()
}

fn assert_stops(lines: &[String], text: &str, slot: &str) {
    assert_eq!(lines.len(), 2, "{lines:#?}");
    for (line, (level, id)) in lines.iter().zip([("DEBUG", 0), ("INFO", 1)]) {
        assert!(line.starts_with(&format!("level={level} ")), "{line}");
        assert!(line.contains(&format!("message={text} ")), "{line}");
        for field in [
            "scope=\"0\"".to_string(),
            format!("slot={slot}"),
            format!("animation_id={id}"),
        ] {
            assert!(line.contains(&field), "{field} in {line}");
        }
    }
}

#[test]
fn shell_switch_logs_each_top_play() {
    assert_stops(
        &stop_lines(Slot::Shell, "1"),
        "seriko: loop 停止（面の切り替えで捨てた）",
        "Shell",
    );
}

#[test]
fn shell_hide_logs_each_top_play() {
    assert_stops(
        &stop_lines(Slot::Shell, "-1"),
        "seriko: loop 停止（面を隠して捨てた）",
        "Shell",
    );
}

#[test]
fn balloon_switch_logs_each_top_play() {
    assert_stops(
        &stop_lines(Slot::Balloon, "1"),
        "seriko: loop 停止（面の切り替えで捨てた）",
        "Balloon",
    );
}

#[test]
fn balloon_hide_logs_each_top_play() {
    assert_stops(
        &stop_lines(Slot::Balloon, "-1"),
        "seriko: loop 停止（面を隠して捨てた）",
        "Balloon",
    );
}
