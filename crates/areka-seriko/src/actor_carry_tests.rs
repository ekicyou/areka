//! シェルの差し替えの番号の引き継ぎの決定論テスト: 表示の面・文字の層向けの控え・字の行き先・隠れたスコープの
//! 最後の面が、同じ番号へちょうど 1 度だけ替わること。
//!
//! 番号は 100 → 101 → 102 と 1 つずつずらす。2 度替えると 1 つ余計に進む。

use std::collections::BTreeMap;

use areka_emo_compose::{SurfaceKeyOutcome, SurfaceRenumber};
use dola::cue::{ActorKey, CueSink};
use dola::time::testing::{at_ms, ms};

use super::shell_arm::carry_surfaces;
use super::test_support::*;
use super::*;
use crate::output::{DisplayCommand, MockSurfaceOutput};
use crate::state::composite;
use crate::table::AnimationTable;
use crate::{DefaultBinds, ShellSurfaceFallback};

fn old() -> DefaultBinds {
    composite("home", &[("甲", &[(100, 1), (101, 3)])])
}

fn grown() -> DefaultBinds {
    composite("home", &[("甲", &[(100, 0), (101, 1), (102, 3)])])
}

fn key(scope: u32) -> ActorKey {
    ActorKey::from(scope.to_string())
}

fn fallback(from: &DefaultBinds, to: &DefaultBinds, known: &[u32]) -> ShellSurfaceFallback {
    ShellSurfaceFallback {
        surface_ids: known.iter().copied().collect(),
        candidates: BTreeMap::from([(key(0), vec![7, 0]), (key(1), vec![10])]),
        renumber: SurfaceRenumber::between(from.lenders(), to.lenders()),
    }
}

/// スコープ 0・1 に面を出して `to` へ差し替えた後の、スコープごとの（表示の面, 文字の層向けの控え, 字の行き先の番号）。
/// 字の行き先は、箱の表が効いた後の値も同じかを確かめる。
fn swapped(
    from: DefaultBinds,
    to: DefaultBinds,
    shown: [u32; 2],
    known: &[u32],
) -> [Option<u32>; 2] {
    let mut states = ScopeStates::new(from.clone());
    let mut looper = inert_runtime();
    for (scope, id) in (0..).zip(shown) {
        states.apply(&key(scope), SurfaceTarget::Show(id));
        states.note_text_surface(&key(scope), SurfaceKeyOutcome::Show(id));
    }
    looper.seed_talk_routes(&states);
    let fallback = fallback(&from, &to, known);
    states.rebase_shell(to);
    carry_surfaces(&mut states, &mut looper, &fallback);
    // 普通のシェルどうしでは、字の行き先は箱の表が効くときに決め直す。
    let waits = fallback.renumber.is_noop();
    let before = [0, 1].map(|scope| looper.talk_surface(&key(scope)));
    let routing = crate::TextRouting {
        surface_ids: fallback.surface_ids.clone(),
        ..Default::default()
    };
    looper.replace_text_routing(at_ms(0), routing, &fallback);
    [0, 1].map(|scope| {
        let face = states.surface_of(&key(scope), Slot::Shell);
        let text = match states.text_surface(&key(scope)) {
            Some(SurfaceKeyOutcome::Show(id)) => Some(id),
            _ => None,
        };
        let feed = looper.talk_surface(&key(scope));
        assert_eq!([text, feed], [face; 2], "スコープ {scope}: 控えと行き先");
        assert!(waits || before[scope as usize] == face, "スコープ {scope}");
        face
    })
}

#[test]
fn every_holder_follows_the_same_picture_exactly_once() {
    let faces = swapped(old(), grown(), [100, 101], &[0, 100, 101, 102]);
    assert_eq!(faces, [Some(101), Some(102)]);
}

#[test]
fn another_composite_shell_starts_from_the_candidates() {
    let away = composite("away", &[("甲", &[(100, 1), (101, 3)])]);
    let faces = swapped(old(), away, [100, 101], &[0, 10, 100, 101]);
    assert_eq!(faces, [Some(0), Some(10)]);
}

#[test]
fn a_composite_shell_without_surfaces_hides_every_holder() {
    let faces = swapped(old(), composite("home", &[]), [100, 7], &[]);
    assert_eq!(faces, [None; 2]);
}

#[test]
fn ordinary_shells_keep_existing_numbers_and_skip_a_missing_material() {
    let ordinary = DefaultBinds::default;
    let known = swapped(ordinary(), ordinary(), [100, 101], &[0, 101]);
    assert_eq!(known, [Some(0), Some(101)]);
    let no_material = swapped(ordinary(), ordinary(), [100, 101], &[]);
    assert_eq!(no_material, [Some(100), Some(101)]);
}

/// 実のアクターで、出した面・隠したスコープ・渡した最後の面が写しに出て、差し替えで 1 度だけ替わる。
/// 渡しただけでは何も出さない。
#[test]
fn last_surfaces_are_published_and_renumbered_once() {
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (mut sink, handle) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        old(),
        BindResolver::empty(),
        SerikoLoopConfig::disabled(),
        out,
    );
    let mut probe = sink.clone();
    for (scope, surface) in [("0", "100"), ("1", "101"), ("1", "-1")] {
        sink.emit(emote_cue(ms(0), scope, surface));
    }
    sink.send_last_surface(2, 100);
    let to = grown();
    let fallback = fallback(&old(), &to, &[0, 100, 101, 102]);
    assert!(sink.send_replace(
        SerikoReplace::Shell {
            epoch: 1,
            at: at_ms(0),
            resolver: SurfaceResolver::new(BTreeMap::new()),
            static_binds: to,
            bind_resolver: BindResolver::empty(),
            shell_table: AnimationTable::empty(),
            fallback,
            text_routing: Default::default(),
            naming_defaults: Default::default(),
            keep: [0, 1, 2].map(key).into(),
        },
        no_facts(),
    ));
    probe.emit(emote_cue(ms(0), "0", "-1"));
    sink.close().expect("Close を送れること");
    handle.join().expect("Close で正常終了する");

    let last = [0, 1, 2, 3].map(|scope| sink.last_surface(scope));
    assert_eq!(last, [Some(101), Some(102), Some(101), None]);
    let shown_two = (records.lock().unwrap().iter())
        .any(|c| matches!(c, DisplayCommand::Show { scope, .. } if *scope == key(2)));
    assert!(!shown_two, "渡しただけの面は出さない");
}

/// 最後の面は、出した時点で写る（合成シェルでなければ写さない）。
#[test]
fn a_shown_surface_is_published_only_by_a_composite_shell() {
    let last = [DefaultBinds::default(), old()].map(|binds| {
        let (mut sink, handle) = spawn_seriko(
            SurfaceResolver::new(BTreeMap::new()),
            binds,
            BindResolver::empty(),
            SerikoLoopConfig::disabled(),
            MockSurfaceOutput::new(),
        );
        for surface in ["100", "-1", "5"] {
            sink.emit(emote_cue(ms(0), "0", surface));
        }
        sink.close().expect("Close を送れること");
        handle.join().expect("Close で正常終了する");
        sink.last_surface(0)
    });
    assert_eq!(last, [None, Some(5)]);
}
