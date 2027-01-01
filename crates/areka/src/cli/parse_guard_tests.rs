//! `--option` の `bootunlock`・`standalone` の語。

use super::parse_tests::{run, s, split};
use areka_session::boot_guard::policy::GuardWords;

fn words(boot_unlock: bool, standalone: bool) -> GuardWords {
    GuardWords {
        boot_unlock,
        standalone,
    }
}

/// 片方でも両方でも、綴りと大小を問わず、結果と効く語に 1 つずつ載る。
#[test]
fn guard_words_are_effective_once() {
    let rows: Vec<(Vec<&str>, GuardWords, Vec<&str>)> = vec![
        (vec![], words(false, false), vec![]),
        (
            vec!["--option", "bootunlock"],
            words(true, false),
            vec!["bootunlock"],
        ),
        (
            vec!["--option=StandAlone"],
            words(false, true),
            vec!["standalone"],
        ),
        (
            vec!["-o", "BOOTUNLOCK,standalone"],
            words(true, true),
            vec!["bootunlock", "standalone"],
        ),
        (
            vec!["/O", "standalone", "--OPTION", "bootunlock,Standalone"],
            words(true, true),
            vec!["standalone", "bootunlock"],
        ),
    ];
    for (args, want, want_effective) in rows {
        let parsed = run(&args);
        assert_eq!(parsed.options.guard, want, "{args:?}");
        let (effective, noop, ignored) = split(&parsed).1;
        let want_effective: Vec<String> = want_effective.into_iter().map(s).collect();
        assert_eq!(effective, want_effective.as_slice(), "{args:?}");
        assert!(noop.is_empty() && ignored.is_empty(), "{args:?}");
    }
}

/// 隣の何もしない語は、何もしない語のまま。
#[test]
fn layered_stays_noop_beside_guard_words() {
    let parsed = run(&["--option", "bootunlock,layered"]);
    let (effective, noop, _) = split(&parsed).1;
    assert_eq!(effective, &[s("bootunlock")]);
    assert_eq!(noop, &[s("layered")]);
}
