//! `PatternState::remove_cell`: 欄 1 つを外し、ほかの欄と空の内側の表を残さない。

use super::*;
use crate::plan_test_support::frame;

fn key() -> ImportKey {
    ImportKey {
        surface: 1,
        animation: 2,
        position: 3,
    }
}

#[test]
fn removes_each_of_four_kinds_only() {
    let mut s = PatternState::default();
    s.set(1, frame(10, 0, 0));
    s.set(2, frame(11, 0, 0));
    s.set_part(1400, 1, frame(12, 0, 0));
    s.set_part(1400, 2, frame(13, 0, 0));
    s.set_film(FilmId(7), 3);
    s.set_film(FilmId(8), 4);
    s.set_import_child(key(), 5);

    s.remove_cell(None, 1);
    assert_eq!(s.cell(None, 1), Cell::Rest);
    assert_eq!(s.cell(None, 2), Cell::Frame(&frame(11, 0, 0)));

    s.remove_cell(Some(PartKey::Surface(1400)), 1);
    assert_eq!(s.cell(Some(PartKey::Surface(1400)), 1), Cell::Rest);
    assert_eq!(
        s.cell(Some(PartKey::Surface(1400)), 2),
        Cell::Frame(&frame(13, 0, 0))
    );

    s.remove_cell(Some(PartKey::Film(FilmId(7))), 0);
    assert_eq!(s.cell(Some(PartKey::Film(FilmId(7))), 0), Cell::Rest);
    assert_eq!(s.cell(Some(PartKey::Film(FilmId(8))), 0), Cell::Picture(4));

    s.remove_cell(Some(PartKey::Import(key())), 0);
    assert_eq!(s.cell(Some(PartKey::Import(key())), 0), Cell::Rest);
}

#[test]
fn blank_cell_is_removed_too() {
    let mut s = PatternState::default();
    s.set_part_blank(5, 0);
    s.remove_cell(Some(PartKey::Surface(5)), 0);
    assert_eq!(s, PatternState::default());
}

#[test]
fn set_then_remove_equals_untouched() {
    let mut s = PatternState::default();
    s.set(1, frame(10, 0, 0));
    s.set_part(1400, 1, frame(12, 0, 0));
    s.set_film(FilmId(7), 3);
    s.set_import_child(key(), 5);
    let before = s.clone();

    s.set(9, frame(1, 0, 0));
    s.set_part(1500, 0, frame(2, 0, 0));
    s.set_film(FilmId(9), 1);
    s.set_import_child(
        ImportKey {
            surface: 9,
            animation: 9,
            position: 9,
        },
        2,
    );
    s.remove_cell(None, 9);
    s.remove_cell(Some(PartKey::Surface(1500)), 0);
    s.remove_cell(Some(PartKey::Film(FilmId(9))), 0);
    s.remove_cell(
        Some(PartKey::Import(ImportKey {
            surface: 9,
            animation: 9,
            position: 9,
        })),
        0,
    );
    assert_eq!(s, before);
}

#[test]
fn removing_absent_cell_is_noop() {
    let mut s = PatternState::default();
    s.remove_cell(None, 1);
    s.remove_cell(Some(PartKey::Surface(1)), 1);
    s.remove_cell(Some(PartKey::Film(FilmId(1))), 0);
    s.remove_cell(Some(PartKey::Import(key())), 0);
    assert_eq!(s, PatternState::default());

    s.set_film(FilmId(1), 2);
    s.remove_cell(Some(PartKey::Film(FilmId(1))), 5);
    assert_eq!(s.cell(Some(PartKey::Film(FilmId(1))), 0), Cell::Picture(2));
}
