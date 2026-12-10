//! シェルの切り替えで作る標準の位置の材料が、前の材料の SHIORI の層を引き継ぐ檻。

use std::collections::BTreeMap;

use areka_placement::reseed::BalloonPlacementInputs;
use areka_placement::seat_windows::SeatStateForTest as _;

use super::switch::next_default_basis;
use super::test_support::placement_basis;
use super::*;

fn kv(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|&(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

fn balloon() -> BalloonPlacementInputs {
    BalloonPlacementInputs {
        author_dpi: 96,
        windowpositions: BTreeMap::new(),
    }
}

/// 新しい材料は新しいシェルの descript の値を持ち、SHIORI の写像は前のまま残る。
#[test]
fn next_basis_keeps_the_shiori_layer_and_takes_the_new_shell() {
    let mut world = World::new();
    let mut old = placement_basis(kv(&[("sakura.defaultx", "100")]), 2);
    old.shiori_kv = kv(&[("sakura.defaultx", "1000"), ("kero.defaulttop", "40")]);
    world.put_first_seat_state(old.clone());
    let new_source = placement_basis(kv(&[("sakura.defaultx", "300")]), 2).source;

    let next = next_default_basis(&world, GhostSeatId::FIRST, new_source.clone(), balloon());

    assert_eq!(next.shiori_kv, old.shiori_kv, "SHIORI の写像を引き継ぐ");
    assert_eq!(next.source, new_source, "descript の値は新しいシェル");
    assert_eq!(
        next.placement_config().scopes[&0].default_x,
        old.placement_config().scopes[&0].default_x,
        "SHIORI の層がシェルの値より上のまま効く"
    );
}

/// 前の材料が無ければ SHIORI の写像は空で作る。
#[test]
fn next_basis_without_a_previous_one_has_an_empty_shiori_layer() {
    let world = World::new();
    let source = placement_basis(BTreeMap::new(), 1).source;

    let next = next_default_basis(&world, GhostSeatId::FIRST, source, balloon());

    assert!(next.shiori_kv.is_empty());
}
