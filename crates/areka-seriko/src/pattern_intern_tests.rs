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
