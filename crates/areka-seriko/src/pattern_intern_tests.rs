//! コマの状態を内容で引く表のテスト。

use super::PatternInterner;
use crate::looper::LoopRuntime;
use crate::looper::tests::{always_fire, cfg, table_single};
use areka_emo_compose::{ComposeMethod, PatternFrame, PatternState};
use areka_parsers::shell::Interval;

fn state(surface_id: u32) -> PatternState {
    let mut p = PatternState::default();
    p.set(
        0,
        PatternFrame {
            surface_id,
            method: ComposeMethod::Overlay,
            x: 0,
            y: 0,
        },
    );
    p
}

#[test]
fn same_content_twice_returns_the_same_shared_table() {
    let mut interner = PatternInterner::default();
    let first = interner.intern(&state(2106));
    let second = interner.intern(&state(2106));
    assert!(first.shares_tables_with(&second));
    assert_eq!(interner.len(), 1);
}

#[test]
fn different_content_gets_its_own_entry() {
    let mut interner = PatternInterner::default();
    let a = interner.intern(&state(2106));
    let b = interner.intern(&state(2110));
    assert!(!a.shares_tables_with(&b));
    assert_eq!(interner.len(), 2);
}

#[test]
fn replacing_the_shell_table_empties_the_interner() {
    let table = || table_single(10, 0, Interval::Random { k: 4 }, &[(2106, 0)]);
    let mut rt = LoopRuntime::new(cfg(table(), always_fire()));
    rt.intern_pattern(&state(2106));
    assert_eq!(rt.interned_patterns(), 1);
    rt.replace_shell_table(table());
    assert_eq!(rt.interned_patterns(), 0);
}

#[test]
fn replacing_the_balloon_tables_empties_the_interner() {
    let table = || table_single(10, 0, Interval::Random { k: 4 }, &[(2106, 0)]);
    let mut rt = LoopRuntime::new(cfg(table(), always_fire()));
    rt.intern_pattern(&state(2106));
    rt.replace_balloon_tables(Default::default());
    assert_eq!(rt.interned_patterns(), 0);
}

/// 2 度目のまばたきの同じコマは、1 度目に据えた表を共有して出る（刻みが変わった絵を表から引く）。
#[test]
fn the_same_frame_in_a_later_blink_shares_the_first_table() {
    use crate::looper::tests::shown_shell_with_binds;
    use crate::output::DisplayCommand;
    use dola::time::testing::at_ms;

    let table = table_single(
        10,
        0,
        Interval::Random { k: 4 },
        &[(2106, 0), (2107, 50), (-1, 50)],
    );
    let mut rt = LoopRuntime::new(cfg(table, always_fire()));
    let (mut states, _) = shown_shell_with_binds(10, areka_emo_compose::BindSet::from_ids([]));
    let mut closed = Vec::new();
    let mut interned_after_first = None;
    let mut now = 0;
    while now <= 2300 {
        for cmd in rt.on_tick(at_ms(now), &mut states) {
            if let DisplayCommand::Show { pattern, .. } = cmd
                && pattern.get(0).map(|f| f.surface_id) == Some(2106)
            {
                closed.push(pattern);
            }
        }
        assert!(
            rt.drafts().iter().all(|d| d.owns_tables()),
            "{now}ms: 作業の表を共有すると次の書き換えで表を写す"
        );
        if now >= 1500 && interned_after_first.is_none() {
            interned_after_first = Some(rt.interned_patterns());
        }
        now += 16;
    }
    assert_eq!(closed.len(), 2, "まばたきが 2 度");
    assert!(closed[0].shares_tables_with(&closed[1]));
    assert!(!rt.drafts().is_empty());
    assert!(rt.interned_patterns() >= 2);
    assert_eq!(Some(rt.interned_patterns()), interned_after_first);
}
