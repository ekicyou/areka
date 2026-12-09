use std::collections::BTreeMap;

use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::*;

fn kv(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

fn run(
    shiori: &[(&str, &str)],
    shell: &[(&str, &str)],
    ghost: &[(&str, &str)],
    scope: usize,
    axis: Axis,
) -> (Option<DefaultPos>, Vec<CapturedEvent>) {
    let (shiori, shell, ghost) = (kv(shiori), kv(shell), kv(ghost));
    let layers = Layers {
        shiori: &shiori,
        shell: &shell,
        ghost: &ghost,
    };
    let (got, events) = capture(|| cascade(&layers, scope, axis));
    let warns = events
        .into_iter()
        .filter(|e| e.level == Level::WARN)
        .collect();
    (got, warns)
}

fn base(v: i32) -> Option<DefaultPos> {
    Some(DefaultPos {
        mark: Mark::BasePoint,
        coord: DefaultCoord::Screen(v),
    })
}

fn edge(v: i32) -> Option<DefaultPos> {
    Some(DefaultPos {
        mark: Mark::Edge,
        coord: DefaultCoord::Screen(v),
    })
}

#[test]
fn candidate_order_table() {
    type Kv<'a> = &'a [(&'a str, &'a str)];
    type Case<'a> = (
        &'a str,
        Kv<'a>,
        Kv<'a>,
        Kv<'a>,
        usize,
        Axis,
        Option<DefaultPos>,
    );
    let cases: &[Case] = &[
        (
            "shiori beats shell and ghost",
            &[("sakura.defaultx", "1")],
            &[("sakura.defaultx", "2")],
            &[("sakura.defaultx", "3")],
            0,
            Axis::X,
            base(1),
        ),
        (
            "shell beats ghost",
            &[],
            &[("sakura.defaultx", "2")],
            &[("sakura.defaultx", "3")],
            0,
            Axis::X,
            base(2),
        ),
        (
            "ghost alone",
            &[],
            &[],
            &[("sakura.defaultx", "3")],
            0,
            Axis::X,
            base(3),
        ),
        (
            "defaultx beats defaultleft in the same layer",
            &[],
            &[("sakura.defaultx", "2"), ("sakura.defaultleft", "9")],
            &[],
            0,
            Axis::X,
            base(2),
        ),
        (
            "upper layer defaultleft beats lower layer defaultx",
            &[("sakura.defaultleft", "1")],
            &[("sakura.defaultx", "2")],
            &[],
            0,
            Axis::X,
            edge(1),
        ),
        (
            "sakura beats char0",
            &[],
            &[("char0.defaultx", "5"), ("sakura.defaultx", "2")],
            &[],
            0,
            Axis::X,
            base(2),
        ),
        (
            "prefix is outside the mark",
            &[],
            &[("char0.defaultx", "5"), ("sakura.defaultleft", "2")],
            &[],
            0,
            Axis::X,
            edge(2),
        ),
        (
            "char0 when sakura is absent",
            &[],
            &[("char0.defaultx", "5")],
            &[],
            0,
            Axis::X,
            base(5),
        ),
        (
            "kero beats char1",
            &[],
            &[("char1.defaulty", "5"), ("kero.defaulty", "4")],
            &[],
            1,
            Axis::Y,
            base(4),
        ),
        (
            "scope 2 reads char2 only",
            &[],
            &[("char2.defaulttop", "7"), ("kero.defaulttop", "4")],
            &[],
            2,
            Axis::Y,
            edge(7),
        ),
        (
            "scope 2 ignores sakura and kero",
            &[],
            &[("sakura.defaultx", "1"), ("kero.defaultx", "2")],
            &[],
            2,
            Axis::X,
            None,
        ),
        (
            "x keys do not answer y",
            &[],
            &[("sakura.defaultx", "1"), ("sakura.defaultleft", "2")],
            &[],
            0,
            Axis::Y,
            None,
        ),
        (
            "y uses defaulty then defaulttop",
            &[],
            &[("sakura.defaulttop", "8"), ("sakura.defaulty", "-0")],
            &[],
            0,
            Axis::Y,
            Some(DefaultPos {
                mark: Mark::BasePoint,
                coord: DefaultCoord::FromFarEdge(0),
            }),
        ),
        ("nothing written", &[], &[], &[], 0, Axis::X, None),
    ];
    for (name, shiori, shell, ghost, scope, axis, want) in cases {
        let (got, warns) = run(shiori, shell, ghost, *scope, *axis);
        assert_eq!(got, *want, "{name}");
        assert!(warns.is_empty(), "{name}: {warns:?}");
    }
}

fn assert_warn(ev: &CapturedEvent, scope: &str, key: &str, value: &str, layer: &str) {
    assert_eq!(ev.field("scope"), Some(scope));
    assert_eq!(ev.field_str("key"), Some(key));
    assert_eq!(ev.field_str("value"), Some(value));
    assert_eq!(ev.field_str("layer"), Some(layer));
}

#[test]
fn unreadable_shell_defaultx_falls_to_shell_defaultleft_with_one_warn() {
    let (got, warns) = run(
        &[],
        &[("sakura.defaultx", "abc"), ("sakura.defaultleft", "40")],
        &[("sakura.defaultx", "3")],
        0,
        Axis::X,
    );
    assert_eq!(got, edge(40));
    assert_eq!(warns.len(), 1);
    assert_warn(&warns[0], "0", "sakura.defaultx", "abc", "shell");
}

#[test]
fn unreadable_shell_defaultx_without_defaultleft_falls_to_ghost_with_one_warn() {
    let (got, warns) = run(
        &[],
        &[("sakura.defaultx", "---1")],
        &[("sakura.defaultx", "3")],
        0,
        Axis::X,
    );
    assert_eq!(got, base(3));
    assert_eq!(warns.len(), 1);
    assert_warn(&warns[0], "0", "sakura.defaultx", "---1", "shell");
}

#[test]
fn each_unreadable_candidate_warns_once() {
    let (got, warns) = run(
        &[("char1.defaulty", "x")],
        &[("kero.defaulty", "y"), ("char1.defaulttop", "z")],
        &[],
        1,
        Axis::Y,
    );
    assert_eq!(got, None);
    let keys: Vec<_> = warns
        .iter()
        .map(|e| (e.field_str("key"), e.field_str("layer")))
        .collect();
    assert_eq!(
        keys,
        [
            (Some("char1.defaulty"), Some("shiori")),
            (Some("kero.defaulty"), Some("shell")),
            (Some("char1.defaulttop"), Some("shell")),
        ]
    );
}

#[test]
fn empty_shiori_value_is_absent_without_warn() {
    let (got, warns) = run(
        &[("sakura.defaultx", "")],
        &[("sakura.defaultx", "2")],
        &[],
        0,
        Axis::X,
    );
    assert_eq!(got, base(2));
    assert!(warns.is_empty(), "{warns:?}");
}

#[test]
fn empty_descript_value_is_unreadable_with_warn() {
    let (got, warns) = run(
        &[],
        &[("sakura.defaultx", "")],
        &[("sakura.defaultx", "3")],
        0,
        Axis::X,
    );
    assert_eq!(got, base(3));
    assert_eq!(warns.len(), 1);
    assert_warn(&warns[0], "0", "sakura.defaultx", "", "shell");
}
