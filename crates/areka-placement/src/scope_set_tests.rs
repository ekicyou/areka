//! スコープの集まりと `char<n>.` の鍵の読みの決定論のテスト。

use super::*;
use crate::test_support::kv;
use log_capture_kit::capture;

fn scopes(ghost: &[(&str, &str)], shell: &[(&str, &str)]) -> Vec<usize> {
    declared_scopes(&kv(ghost), &kv(shell))
        .into_iter()
        .collect()
}

#[test]
fn zero_is_always_and_one_follows_kero_signals() {
    assert_eq!(scopes(&[], &[]), [0]);
    assert_eq!(scopes(&[("kero.name", "x")], &[]), [0, 1]);
    assert_eq!(scopes(&[], &[("kero.defaultx", "0")]), [0, 1]);
}

#[test]
fn char_keys_add_their_scopes_without_filling_gaps() {
    assert_eq!(
        scopes(&[("char2.name", "a"), ("char4.name", "b")], &[]),
        [0, 2, 4]
    );
}

#[test]
fn keys_in_ghost_only_or_shell_only_both_count() {
    assert_eq!(scopes(&[("char3.name", "a")], &[]), [0, 3]);
    assert_eq!(scopes(&[], &[("char5.defaultx", "1")]), [0, 5]);
}

#[test]
fn charset_aliases_and_leading_zero_add_nothing() {
    assert_eq!(
        scopes(
            &[
                ("charset", "UTF-8"),
                ("char0.name", "a"),
                ("char1.name", "b")
            ],
            &[
                ("char02.name", "c"),
                ("char2", "d"),
                ("char.name", "e"),
                ("char-3.name", "f")
            ]
        ),
        [0]
    );
}

#[test]
fn over_cap_numbers_are_excluded_with_one_warn_each() {
    let over = (u64::from(MAX_WINDOW_SCOPE) + 1).to_string();
    let huge = "9".repeat(40);
    let ghost = [
        (format!("char{over}.name"), "a".to_owned()),
        (format!("char{over}.seriko.defaultsurface"), "1".to_owned()),
        (format!("char{huge}.name"), "b".to_owned()),
        (format!("char{MAX_WINDOW_SCOPE}.name"), "c".to_owned()),
    ]
    .into_iter()
    .collect();
    let (set, events) = capture(|| declared_scopes(&ghost, &Default::default()));
    assert_eq!(
        set.into_iter().collect::<Vec<_>>(),
        [0, MAX_WINDOW_SCOPE as usize]
    );
    let warns: Vec<_> = events
        .iter()
        .filter(|e| e.message().starts_with("scope_over_cap"))
        .collect();
    assert_eq!(warns.len(), 2, "{events:?}");
}

#[test]
fn char_key_scope_reads_rest_and_classifies() {
    assert_eq!(
        char_key_scope("char3.seriko.defaultsurface"),
        Some(CharKey::Scope {
            scope: 3,
            rest: "seriko.defaultsurface"
        })
    );
    assert_eq!(char_key_scope("char1.name"), None);
    assert_eq!(char_key_scope("char02.name"), None);
    assert_eq!(char_key_scope("charset"), None);
    assert_eq!(
        char_key_scope("char2147483648.name"),
        Some(CharKey::OverCap {
            digits: "2147483648"
        })
    );
}
