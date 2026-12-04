//! 名指しの既定の面: 面の指令をまだ受けていないスコープにだけ、シェルに在る最初の候補を出す。

use super::test_support::*;
use super::*;
use crate::TextRouting;
use areka_sakura::SURFACE_FOLLOWS_MARK;
use dola::time::testing::ms;

/// シェルに 0・10・214 が在り、スコープ 2 は descript に 99（シェルに無い）→ 214 と書かれ、
/// 書かれていないスコープは 10。
fn rig() -> ActorRig {
    ActorRig::with_config(SerikoLoopConfig {
        text_routing: TextRouting {
            surface_ids: [0, 10, 214].into(),
            ..TextRouting::default()
        },
        naming_defaults: NamingDefaults {
            written: [(ActorKey::from("2"), vec![99, 214])].into(),
            others: vec![10],
        },
        ..SerikoLoopConfig::disabled()
    })
}

fn named(scope: &str) -> TalkCue {
    carrier_cue(scope, SCOPE_TAG_CARRIER, &[])
}

fn shown(cmds: &[DisplayCommand]) -> Vec<(&str, u32)> {
    cmds.iter()
        .map(|c| match c {
            DisplayCommand::Show {
                scope, surface_id, ..
            } => (scope.as_str(), *surface_id),
            other => panic!("Show を期待: {other:?}"),
        })
        .collect()
}

#[test]
fn naming_an_undecided_scope_shows_the_first_candidate_in_the_shell() {
    let mut rig = rig();
    assert_eq!(shown(&rig.hear(named("2"))), [("2", 214)]);
    assert_eq!(shown(&rig.hear(named("3"))), [("3", 10)]);
}

#[test]
fn naming_again_after_the_default_shows_nothing() {
    let mut rig = rig();
    assert_eq!(shown(&rig.hear(named("3"))), [("3", 10)]);
    assert!(rig.hear(named("3")).is_empty());
}

#[test]
fn a_carrier_marked_surface_follows_shows_nothing() {
    let mut rig = rig();
    let cue = carrier_cue("3", SCOPE_TAG_CARRIER, &[SURFACE_FOLLOWS_MARK]);
    assert!(rig.hear(cue).is_empty());
    assert_eq!(shown(&rig.hear(emote_cue(ms(0), "3", "214"))), [("3", 214)]);
}

#[test]
fn a_hidden_scope_stays_hidden_when_named() {
    let mut rig = rig();
    rig.hear(emote_cue(ms(0), "3", "-1"));
    assert!(rig.hear(named("3")).is_empty());
}

#[test]
fn a_shown_scope_keeps_its_surface_when_named() {
    let mut rig = rig();
    rig.hear(emote_cue(ms(0), "3", "0"));
    assert!(rig.hear(named("3")).is_empty());
}

#[test]
fn no_candidate_in_the_shell_shows_nothing_and_warns() {
    let mut rig = ActorRig::with_config(SerikoLoopConfig {
        naming_defaults: NamingDefaults {
            written: BTreeMap::new(),
            others: vec![10],
        },
        ..SerikoLoopConfig::disabled()
    });
    let (logs, cmds) = capture_logs_flow(|| rig.hear(named("3")));
    assert!(cmds.is_empty());
    assert!(logs.contains("WARN"), "{logs}");
}

#[test]
fn without_naming_defaults_naming_shows_nothing() {
    let mut rig = ActorRig::with_config(SerikoLoopConfig::disabled());
    assert!(rig.hear(named("3")).is_empty());
}
