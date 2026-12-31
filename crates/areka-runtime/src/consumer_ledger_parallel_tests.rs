//! パラレルの流れで当てるタグの表と、正準台帳の一致の檻。
//!
//! 台帳の行のうち表に無い行は、組み立てが捨て、合図にならない（区間も始まらない）。

use areka_sakura::contract::SCOPE_TAG_CARRIER;
use areka_sakura::parallel::APPLIED_COMMANDS;

use super::test_support::{cues_of, row_covers, samples, tag};

/// 台帳の行のうち当てるタグの表に無い物は、流れでは合図にならない。表に在る物は 1 つの合図になる。
#[test]
fn ledger_rows_outside_the_table_become_no_cue() {
    let mut dropped = 0;
    for (name, _, args) in samples() {
        // `\p` は `\!` の表でなく、スコープの切り替えとして当たる。
        if name == SCOPE_TAG_CARRIER {
            continue;
        }
        let applied = APPLIED_COMMANDS
            .iter()
            .any(|row| row_covers(row, name, &args));
        let tag = tag(name, &args);
        assert_eq!(cues_of(&tag), usize::from(applied), "{tag}");
        dropped += usize::from(!applied);
    }
    assert!(dropped > 0, "表に無い行を少なくとも 1 つ確かめた");
}
