use std::collections::BTreeMap;
use std::sync::Arc;

use super::{
    BalloonNameKey, BalloonNames, BalloonPropsTable, BalloonQuantity, FaceProps, FaceRequest,
};

fn props(seed: i32) -> FaceProps {
    FaceProps {
        validwidth: seed,
        validwidth_initial: seed - 1,
        validheight: seed + 10,
        validheight_initial: seed + 9,
        lines: 7,
        lines_initial: 6,
        basepos: (seed, seed + 2),
        char_width: Some(10),
        background: Some((1, 22, 255)),
        vertical: false,
    }
}

fn faces(ids: &[u32]) -> BTreeMap<u32, FaceProps> {
    ids.iter().map(|&id| (id, props(100 + id as i32))).collect()
}

fn num(table: &BalloonPropsTable, scope: u32) -> Option<String> {
    table.scope_text(scope, BalloonQuantity::Num)
}

fn assert_selected_in_faces(table: &BalloonPropsTable, scope: u32, ids: &[u32]) {
    let selected: u32 = num(table, scope).expect("行が在る").parse().unwrap();
    assert!(
        ids.contains(&selected),
        "採った面 {selected} が束 {ids:?} の外"
    );
}

#[test]
fn request_before_install_is_pending_and_applied_on_install() {
    let table = BalloonPropsTable::default();
    assert_eq!(table.note_requested(2, 1), FaceRequest::Pending);
    assert_eq!(num(&table, 2), None);
    assert_eq!(table.install(2, faces(&[0, 1]), 2), Some(1));
    assert_eq!(num(&table, 2).as_deref(), Some("1"));
}

#[test]
fn pending_request_absent_from_installed_faces_falls_back_to_zero() {
    let table = BalloonPropsTable::default();
    table.note_requested(0, 9);
    assert_eq!(table.install(0, faces(&[0, 1]), 2), Some(0));
}

#[test]
fn install_without_request_selects_face_zero() {
    let table = BalloonPropsTable::default();
    assert_eq!(table.install(0, faces(&[0, 3]), 2), Some(0));
    assert_eq!(num(&table, 0).as_deref(), Some("0"));
}

#[test]
fn request_for_present_face_selects_it() {
    let table = BalloonPropsTable::default();
    table.install(0, faces(&[0, 2]), 2);
    assert_eq!(table.note_requested(0, 2), FaceRequest::Selected);
    assert_eq!(num(&table, 0).as_deref(), Some("2"));
    assert_eq!(
        table.scope_text(0, BalloonQuantity::ValidWidth).as_deref(),
        Some("102")
    );
}

#[test]
fn request_for_absent_face_keeps_current_face() {
    let table = BalloonPropsTable::default();
    table.install(0, faces(&[0, 2]), 2);
    table.note_requested(0, 2);
    assert_eq!(table.note_requested(0, 4), FaceRequest::AbsentFace);
    assert_eq!(num(&table, 0).as_deref(), Some("2"));
}

#[test]
fn swap_prefers_request_made_while_face_was_absent() {
    let table = BalloonPropsTable::default();
    table.install(0, faces(&[0, 1]), 2);
    table.note_requested(0, 4);
    assert_eq!(table.install(0, faces(&[0, 4]), 2), Some(4));
}

#[test]
fn swap_falls_back_to_previous_selected_face() {
    let table = BalloonPropsTable::default();
    table.install(0, faces(&[0, 1, 2]), 3);
    table.note_requested(0, 2);
    table.note_requested(0, 4);
    assert_eq!(table.install(0, faces(&[0, 2]), 2), Some(2));
}

#[test]
fn swap_falls_back_to_zero_when_neither_request_nor_previous_exists() {
    let table = BalloonPropsTable::default();
    table.install(0, faces(&[0, 2]), 2);
    table.note_requested(0, 2);
    table.note_requested(0, 4);
    assert_eq!(table.install(0, faces(&[0, 1]), 2), Some(0));
}

#[test]
fn swap_replaces_values_of_previous_balloon() {
    let table = BalloonPropsTable::default();
    table.install(0, faces(&[0]), 1);
    let mut next = BTreeMap::new();
    next.insert(0, props(500));
    table.install(0, next, 5);
    assert_eq!(
        table.scope_text(0, BalloonQuantity::ValidWidth).as_deref(),
        Some("500")
    );
    assert_eq!(
        table.scope_text(0, BalloonQuantity::Count).as_deref(),
        Some("5")
    );
}

#[test]
fn empty_bundle_is_not_installed() {
    let table = BalloonPropsTable::default();
    assert_eq!(table.install(0, BTreeMap::new(), 0), None);
    assert_eq!(num(&table, 0), None);

    table.install(0, faces(&[0, 1]), 2);
    table.note_requested(0, 1);
    assert_eq!(table.install(0, BTreeMap::new(), 0), None);
    assert_eq!(num(&table, 0).as_deref(), Some("1"));
    assert_eq!(
        table.scope_text(0, BalloonQuantity::Count).as_deref(),
        Some("2")
    );
}

#[test]
fn forget_drops_row_and_pending_request() {
    let table = BalloonPropsTable::default();
    table.install(1, faces(&[0, 3]), 2);
    table.note_requested(1, 3);
    table.forget(1);
    assert_eq!(num(&table, 1), None);
    assert_eq!(table.install(1, faces(&[0, 3]), 2), Some(0));

    table.note_requested(5, 3);
    table.forget(5);
    assert_eq!(table.install(5, faces(&[0, 3]), 2), Some(0));
}

#[test]
fn scopes_are_independent() {
    let table = BalloonPropsTable::default();
    table.install(0, faces(&[0, 1]), 2);
    table.install(1, faces(&[0, 1]), 2);
    table.note_requested(1, 1);
    assert_eq!(num(&table, 0).as_deref(), Some("0"));
    assert_eq!(num(&table, 1).as_deref(), Some("1"));
}

#[test]
fn selected_face_always_in_bundle() {
    let table = BalloonPropsTable::default();
    let bundles: [&[u32]; 4] = [&[0, 1, 2], &[0, 5], &[3], &[0, 2, 5]];
    let requests = [2, 5, 7, 1, 3, 0, 5];
    for (round, ids) in bundles.iter().enumerate() {
        table.note_requested(0, requests[round % requests.len()]);
        table.install(0, faces(ids), ids.len() as u32);
        assert_selected_in_faces(&table, 0, ids);
        for &face in &requests {
            table.note_requested(0, face);
            assert_selected_in_faces(&table, 0, ids);
        }
    }
}

#[test]
fn bundle_without_face_zero_still_selects_a_face_in_it() {
    let table = BalloonPropsTable::default();
    assert_eq!(table.install(0, faces(&[3, 4]), 2), Some(3));
}

#[test]
fn text_conversion_of_every_quantity() {
    let table = BalloonPropsTable::default();
    let mut bundle = BTreeMap::new();
    bundle.insert(
        0,
        FaceProps {
            validwidth: 436,
            validwidth_initial: 0,
            validheight: 404,
            validheight_initial: 400,
            lines: 19,
            lines_initial: 18,
            basepos: (431, 4),
            char_width: Some(10),
            background: Some((255, 0, 7)),
            vertical: true,
        },
    );
    table.install(0, bundle, 12);
    let expect = [
        (BalloonQuantity::Num, "0"),
        (BalloonQuantity::Count, "12"),
        (BalloonQuantity::ValidWidth, "436"),
        (BalloonQuantity::ValidWidthInitial, "0"),
        (BalloonQuantity::ValidHeight, "404"),
        (BalloonQuantity::ValidHeightInitial, "400"),
        (BalloonQuantity::Lines, "19"),
        (BalloonQuantity::LinesInitial, "18"),
        (BalloonQuantity::BaseposX, "431"),
        (BalloonQuantity::BaseposY, "4"),
        (BalloonQuantity::CharWidth, "10"),
        (BalloonQuantity::BackgroundColor, "255,0,7"),
        (BalloonQuantity::Vertical, "1"),
    ];
    for (quantity, text) in expect {
        assert_eq!(
            table.scope_text(0, quantity).as_deref(),
            Some(text),
            "{quantity:?}"
        );
    }
}

#[test]
fn horizontal_writing_is_zero() {
    let table = BalloonPropsTable::default();
    table.install(0, faces(&[0]), 1);
    assert_eq!(
        table.scope_text(0, BalloonQuantity::Vertical).as_deref(),
        Some("0")
    );
}

#[test]
fn missing_fields_have_no_value() {
    let table = BalloonPropsTable::default();
    let mut face = props(1);
    face.char_width = None;
    face.background = None;
    table.install(0, BTreeMap::from([(0, face)]), 1);
    assert_eq!(table.scope_text(0, BalloonQuantity::CharWidth), None);
    assert_eq!(table.scope_text(0, BalloonQuantity::BackgroundColor), None);
    assert_eq!(
        table.scope_text(0, BalloonQuantity::Lines).as_deref(),
        Some("7")
    );
}

#[test]
fn no_row_has_no_value_for_any_quantity() {
    let table = BalloonPropsTable::default();
    table.install(0, faces(&[0]), 1);
    for quantity in [
        BalloonQuantity::Num,
        BalloonQuantity::Count,
        BalloonQuantity::ValidWidth,
        BalloonQuantity::Vertical,
        BalloonQuantity::BackgroundColor,
    ] {
        assert_eq!(table.scope_text(3, quantity), None, "{quantity:?}");
    }
}

#[test]
fn names_absent_until_set_then_empty_strings_answer() {
    let table = BalloonPropsTable::default();
    assert_eq!(table.name_text(BalloonNameKey::Name), None);
    table.set_names(Arc::new(BalloonNames {
        name: "emo2".to_owned(),
        path: "C:\\b\\emo2\\".to_owned(),
        craftman: String::new(),
        craftmanw: "TH".to_owned(),
        craftmanurl: String::new(),
        homeurl: "https://example.invalid/".to_owned(),
    }));
    let expect = [
        (BalloonNameKey::Name, "emo2"),
        (BalloonNameKey::Path, "C:\\b\\emo2\\"),
        (BalloonNameKey::Craftman, ""),
        (BalloonNameKey::Craftmanw, "TH"),
        (BalloonNameKey::Craftmanurl, ""),
        (BalloonNameKey::Homeurl, "https://example.invalid/"),
    ];
    for (key, text) in expect {
        assert_eq!(table.name_text(key).as_deref(), Some(text), "{key:?}");
    }
}

#[test]
fn clone_shares_the_same_table_across_threads() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<BalloonPropsTable>();

    let table = BalloonPropsTable::default();
    let writer = table.clone();
    std::thread::spawn(move || {
        writer.install(0, faces(&[0, 2]), 2);
        writer.note_requested(0, 2);
    })
    .join()
    .unwrap();
    assert_eq!(num(&table, 0).as_deref(), Some("2"));
}

#[test]
fn poisoned_lock_keeps_serving_inner_value() {
    let table = BalloonPropsTable::default();
    table.install(0, faces(&[0]), 1);
    let poisoner = table.clone();
    let _ = std::thread::spawn(move || {
        let _guard = poisoner.inner.write().unwrap();
        panic!("鍵を持ったまま落ちる");
    })
    .join();
    assert!(table.inner.is_poisoned());
    assert_eq!(num(&table, 0).as_deref(), Some("0"));
    assert_eq!(table.install(0, faces(&[0, 1]), 2), Some(0));
    assert_eq!(table.note_requested(0, 1), FaceRequest::Selected);
}
