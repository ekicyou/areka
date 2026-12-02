//! 欄の取り込んだ絵のコマと取り込んだ絵の子の欄。
//!
//! 取り込んだ絵のコマは一番上と部品の欄に載り、全部を返す読み（`cell`・`cells`）にだけ現れる。
//! サーフェスを指すコマだけを返す読み（`get`・`iter`・`part`・`part_get`）は変わらない。

use super::*;
use crate::import::ImportKey;
use crate::plan_test_support::frame;

const TOP: Option<PartKey> = None;
const PIC: ImportFrame = ImportFrame {
    picture: 5,
    x: 3,
    y: -4,
};
const KEY: ImportKey = ImportKey {
    surface: 0,
    animation: 2,
    position: 1,
};

fn part(n: u32) -> Option<PartKey> {
    Some(PartKey::Surface(n))
}

#[test]
fn top_import_is_read_only_by_full_reads() {
    let mut s = PatternState::default();
    s.set_import(1, PIC);
    assert_eq!(s.cell(TOP, 1), Cell::Imported(PIC));
    assert_eq!(s.get(1), None);
    assert_eq!(s.iter().count(), 0);
    assert_eq!(
        s.cells().collect::<Vec<_>>(),
        vec![(None, 1, Cell::Imported(PIC))]
    );
    assert!(!s.is_empty());
    s.remove(1);
    assert!(s.is_empty());
}

#[test]
fn part_import_is_read_only_by_full_reads() {
    let mut s = PatternState::default();
    s.set_part_import(1400, 3, PIC);
    assert_eq!(s.cell(part(1400), 3), Cell::Imported(PIC));
    assert_eq!(s.cell(TOP, 3), Cell::Rest);
    assert_eq!(s.part_get(1400, 3), None);
    assert_eq!(s.part(1400).count(), 0);
    s.clear_parts();
    assert!(s.is_empty());
}

#[test]
fn import_and_frame_replace_each_other() {
    let mut s = PatternState::default();
    s.set(1, frame(10, 0, 0));
    s.set_import(1, PIC);
    assert_eq!(s.cell(TOP, 1), Cell::Imported(PIC));
    s.set(1, frame(10, 0, 0));
    assert_eq!(s.cell(TOP, 1), Cell::Frame(&frame(10, 0, 0)));
}

#[test]
fn drawn_ids_and_holds_count_both_kinds_of_frame() {
    let mut s = PatternState::default();
    s.set(4, frame(10, 0, 0));
    s.set_import(2, PIC);
    s.set_blank(3);
    s.set_part_import(1400, 7, PIC);
    s.set_part(1400, 6, frame(11, 0, 0));
    s.set_part_blank(1400, 8);
    assert_eq!(s.drawn_ids(None).collect::<Vec<_>>(), vec![2, 4]);
    assert_eq!(s.drawn_ids(Some(1400)).collect::<Vec<_>>(), vec![6, 7]);
    assert_eq!(s.drawn_ids(Some(1)).count(), 0);
    assert!(s.holds(None, 2) && s.holds(None, 4));
    assert!(!s.holds(None, 3) && !s.holds(None, 9));
    assert!(s.holds(part(1400), 6) && s.holds(part(1400), 7));
    assert!(!s.holds(part(1400), 8));
}

#[test]
fn import_child_cell_is_separate_and_cleared_with_parts() {
    let mut s = PatternState::default();
    let child = Some(PartKey::Import(KEY));
    assert_eq!(s.cell(child, 0), Cell::Rest);
    s.set_import_child(KEY, 9);
    assert_eq!(s.cell(child, 0), Cell::Picture(9));
    assert_eq!(s.cell(child, 1), Cell::Rest);
    assert_eq!(s.cell(TOP, 2), Cell::Rest);
    assert!(!s.holds(child, 0));
    assert_eq!(
        s.cells().collect::<Vec<_>>(),
        vec![(child, 0, Cell::Picture(9))]
    );
    assert!(!s.is_empty());
    s.clear_parts();
    assert!(s.is_empty());
}

#[test]
fn equality_and_cells_order_do_not_depend_on_insertion_order() {
    let other = ImportKey { position: 0, ..KEY };
    let mut a = PatternState::default();
    a.set_import_child(KEY, 1);
    a.set_import_child(other, 2);
    a.set_part_import(1400, 1, PIC);
    a.set_import(1, PIC);
    a.set_film(FilmId(3), 4);
    let mut b = PatternState::default();
    b.set_film(FilmId(3), 4);
    b.set_import(1, PIC);
    b.set_part_import(1400, 1, PIC);
    b.set_import_child(other, 2);
    b.set_import_child(KEY, 1);
    assert_eq!(a, b);
    let keys: Vec<_> = a.cells().map(|(k, id, _)| (k, id)).collect();
    assert_eq!(
        keys,
        vec![
            (None, 1),
            (part(1400), 1),
            (Some(PartKey::Film(FilmId(3))), 0),
            (Some(PartKey::Import(other)), 0),
            (Some(PartKey::Import(KEY)), 0),
        ]
    );
    let mut c = b.clone();
    c.set_import_child(KEY, 2);
    assert_ne!(a, c);
}
