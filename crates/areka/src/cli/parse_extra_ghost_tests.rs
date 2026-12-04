//! `--test-extra-ghost` の読みと、利用者向けの文書に載せないこと。

use super::parse_tests::{run, s, split};
use super::*;
use std::path::PathBuf;

fn dirs(v: &[&str]) -> Vec<PathBuf> {
    v.iter().map(PathBuf::from).collect()
}

#[test]
fn one_value_is_one_extra_ghost() {
    let parsed = run(&["--test-extra-ghost", r"C:\g\B"]);
    let (notes, (effective, _, ignored)) = split(&parsed);
    assert_eq!(parsed.options.extra_ghosts, dirs(&[r"C:\g\B"]));
    assert_eq!(notes, &[]);
    assert_eq!(effective, &[s("test-extra-ghost")]);
    assert_eq!(ignored, &Vec::<String>::new());
    assert_eq!(parsed.options.boot.positional_ghost, None);
}

#[test]
fn repeated_values_keep_the_written_order() {
    for args in [
        vec!["--test-extra-ghost", "B", "--test-extra-ghost", "C"],
        vec!["--test-extra-ghost=B", "--TEST-EXTRA-GHOST", "C"],
    ] {
        let parsed = run(&args);
        let (notes, (effective, _, _)) = split(&parsed);
        assert_eq!(parsed.options.extra_ghosts, dirs(&["B", "C"]), "{args:?}");
        assert_eq!(notes, &[], "{args:?}");
        assert_eq!(effective, &[s("test-extra-ghost")], "{args:?}");
    }
}

#[test]
fn no_value_boots_nothing_and_is_noted() {
    for args in [
        vec!["--test-extra-ghost"],
        vec!["--test-extra-ghost=", "--random"],
        vec!["--test-extra-ghost", ""],
    ] {
        let parsed = run(&args);
        let (notes, (effective, _, ignored)) = split(&parsed);
        assert_eq!(parsed.options.extra_ghosts, dirs(&[]), "{args:?}");
        assert_eq!(notes, &[ParseNote::ExtraGhostEmpty], "{args:?}");
        assert!(!effective.contains(&s("test-extra-ghost")), "{args:?}");
        assert_eq!(ignored, &[s("test-extra-ghost")], "{args:?}");
    }
}

#[test]
fn user_readme_does_not_mention_the_extra_ghost_option() {
    let readme = include_str!("../../../../dist/README.txt");
    assert!(!readme.contains("test-extra-ghost"));
    assert!(!readme.contains("extra-ghost"));
}
