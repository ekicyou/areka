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
        !rt.playback.contains_key(&(scope, Slot::Shell)),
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
        rt.replace_shell_table(table_of("surface10\n{\n}\n"));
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
