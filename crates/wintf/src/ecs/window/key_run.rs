//! 押しっぱなしの続きが切れたことを知らせる番号。

use std::cell::Cell;

thread_local! {
    static RUN: Cell<u32> = const { Cell::new(0) };
}

/// 押しっぱなしの続きの番号。違えば、間に押下を見ていない所がある。UI スレッドごとの値。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyRun(u32);

/// 今の続きの番号。
pub fn key_run() -> KeyRun {
    KeyRun(RUN.with(Cell::get))
}

/// 続きを切る（次の [`key_run`] は違う値になる）。
pub fn break_key_run() {
    RUN.with(|r| r.set(r.get().wrapping_add(1)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_stays_until_broken_and_each_break_changes_it() {
        let first = key_run();
        assert_eq!(key_run(), first);
        break_key_run();
        let second = key_run();
        assert_ne!(second, first);
        break_key_run();
        assert_ne!(key_run(), second);
        assert_ne!(key_run(), first);
    }

    #[test]
    fn break_on_another_thread_does_not_change_this_thread() {
        let before = key_run();
        std::thread::spawn(|| {
            let other = key_run();
            break_key_run();
            assert_ne!(key_run(), other);
        })
        .join()
        .unwrap();
        assert_eq!(key_run(), before);
    }
}
