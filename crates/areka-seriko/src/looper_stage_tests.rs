//! 刻みの「表に無い animation」の防御の腕の停止の記録の檻。

use dola::time::testing::at_ms;

use super::tests::{cfg, counting_rng, shown_shell};
use super::*;
use crate::test_support::{capture_logs, table_of};

const FACE: &str = "surface10
{
animation0.interval,random,2
    animation0.pattern0,overlay,201,0,0,0
}
surface201
{
}
";

#[test]
fn not_in_table_arm_logs_unknown_kind_stop_at_info() {
    let (rng, _) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(cfg(table_of(FACE), rng));
    let (mut states, scope) = shown_shell(10);
    rt.on_tick(at_ms(0), &mut states);
    rt.playback
        .entry((scope.clone(), Slot::Shell))
        .or_default()
        .insert(
            99,
            Playback {
                started_at: at_ms(0),
                acts_through: None,
                pace: crate::pace::Pace::REST,
            },
        );

    let lines: Vec<String> = capture_logs(|| {
        rt.on_tick(at_ms(100), &mut states);
    })
    .into_iter()
    .filter(|l| l.contains("loop 停止"))
    .collect();

    assert_eq!(lines.len(), 1, "{lines:#?}");
    let line = &lines[0];
    assert!(line.starts_with("level=INFO "), "{line}");
    assert!(
        line.contains("message=seriko: loop 停止（表に無い animation の再生を外した） "),
        "{line}"
    );
    for field in ["scope=\"0\"", "slot=Shell", "animation_id=99"] {
        assert!(line.contains(field), "{field} in {line}");
    }
    assert!(
        !rt.playback
            .get(&(scope, Slot::Shell))
            .is_some_and(|pb| pb.contains_key(&99)),
        "外した再生は残らない"
    );
}

/// 面 10 が子 100 を置き、100 の抽選（animation 0）が再生を続ける。
const PART: &str = "surface10
{
element0,overlay,100,0,0
}
surface100
{
animation0.interval,random,1
    animation0.pattern0,overlay,101,0,0,0
    animation0.pattern1,overlay,102,5000,0,0
}
";

#[test]
fn shell_table_replacement_logs_playing_part_clock_with_the_old_table() {
    let (rng, _) = counting_rng(&[0; 8]);
    let mut rt = LoopRuntime::new(cfg(table_of(PART), rng));
    let (mut states, _scope) = shown_shell(10);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);

    let lines: Vec<String> = capture_logs(|| {
        rt.stop_slot_kind(Slot::Shell, &states);
    })
    .into_iter()
    .filter(|l| l.contains("part 停止"))
    .collect();

    assert_eq!(lines.len(), 1, "{lines:#?}");
    let line = &lines[0];
    assert!(line.starts_with("level=INFO "), "{line}");
    assert!(
        line.contains("message=seriko: part 停止（表の差し替えで捨てた） "),
        "{line}"
    );
    for field in ["scope=\"0\"", "slot=Shell", "part=100", "animation_id=0"] {
        assert!(line.contains(field), "{field} in {line}");
    }
}

/// 面 10 の一番上: animation0 は抽選（5000 ms 続く）、animation1 は `always`。
const TOP: &str = "surface10
{
animation0.interval,random,1
    animation0.pattern0,overlay,201,0,0,0
    animation0.pattern1,overlay,202,5000,0,0
animation1.interval,always
    animation1.pattern0,overlay,203,0,0,0
    animation1.pattern1,overlay,204,100,0,0
}
surface201
{
}
surface202
{
}
surface203
{
}
surface204
{
}
";

#[test]
fn shell_table_replacement_logs_playing_top_animations_with_the_old_table() {
    let (rng, _) = counting_rng(&[0; 8]);
    let mut rt = LoopRuntime::new(cfg(table_of(TOP), rng));
    let (mut states, scope) = shown_shell(10);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);

    let lines: Vec<String> = capture_logs(|| {
        rt.stop_slot_kind(Slot::Shell, &states);
    })
    .into_iter()
    .filter(|l| l.contains("loop 停止"))
    .collect();

    assert_eq!(lines.len(), 2, "{lines:#?}");
    for (line, level, id) in [
        (&lines[0], "level=INFO ", "animation_id=0"),
        (&lines[1], "level=DEBUG ", "animation_id=1"),
    ] {
        assert!(line.starts_with(level), "{line}");
        assert!(
            line.contains("message=seriko: loop 停止（表の差し替えで捨てた） "),
            "{line}"
        );
        for field in ["scope=\"0\"", "slot=Shell", id] {
            assert!(line.contains(field), "{field} in {line}");
        }
    }
    assert!(
        !rt.playback.contains_key(&(scope, Slot::Shell)),
        "捨てた再生は残らない"
    );
}

#[test]
fn shell_table_replacement_rebuilds_at_the_request_time() {
    let (rng, _) = counting_rng(&[0; 8]);
    let mut rt = LoopRuntime::new(cfg(table_of(PART), rng));
    let (mut states, scope) = shown_shell(10);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);

    rt.stop_slot_kind(Slot::Shell, &states);
    states.rebase_shell(crate::DefaultBinds::uniform(
        areka_emo_compose::BindSet::from_ids([]),
    ));
    rt.replace_shell_table(table_of(PART));
    rt.refresh_replaced(&scope, Slot::Shell, at_ms(1200), &mut states);

    assert_eq!(
        rt.parts.evaluated_at(&scope, Slot::Shell),
        Some(at_ms(1200)),
        "前の評価の時刻は依頼の時刻"
    );
}

#[test]
fn balloon_table_replacement_logs_playing_top_animations_with_the_old_table() {
    let (rng, _) = counting_rng(&[0; 8]);
    let mut rt = LoopRuntime::new(SerikoLoopConfig {
        shell_table: AnimationTable::empty(),
        balloon_tables: BTreeMap::from([(crate::test_support::scope(), table_of(TOP))]),
        rng,
        pick_rng: crate::seeded_rng(0),
        wait_rng: crate::seeded_rng(0),
        text_routing: crate::TextRouting::default(),
        naming_defaults: Default::default(),
    });
    let mut states = crate::test_support::empty_states();
    states.apply_balloon(
        &crate::test_support::scope(),
        crate::SurfaceTarget::Show(10),
    );
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);

    let lines: Vec<String> = capture_logs(|| {
        rt.stop_slot_kind(Slot::Balloon, &states);
    })
    .into_iter()
    .filter(|l| l.contains("loop 停止"))
    .collect();

    assert_eq!(lines.len(), 2, "{lines:#?}");
    for (line, level, id) in [
        (&lines[0], "level=INFO ", "animation_id=0"),
        (&lines[1], "level=DEBUG ", "animation_id=1"),
    ] {
        assert!(line.starts_with(level), "{line}");
        assert!(
            line.contains("message=seriko: loop 停止（表の差し替えで捨てた） "),
            "{line}"
        );
        for field in ["scope=\"0\"", "slot=Balloon", id] {
            assert!(line.contains(field), "{field} in {line}");
        }
    }
    assert!(
        !rt.playback
            .contains_key(&(crate::test_support::scope(), Slot::Balloon)),
        "捨てた再生は残らない"
    );
}
