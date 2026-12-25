use super::test_support::*;
use crate::report::{HookBundleRow, ItemRow, ReexportRow, Report};

fn reexports(rows: &[ReexportRow]) -> Report {
    Report {
        reexports: rows.to_vec(),
        ..empty()
    }
}

fn items(rows: &[ItemRow]) -> Report {
    Report {
        items: rows.to_vec(),
        ..empty()
    }
}

fn bundles(rows: &[HookBundleRow]) -> Report {
    Report {
        hook_bundles: rows.to_vec(),
        ..empty()
    }
}

#[test]
fn a_reexport_in_another_module_is_moved() {
    assert_eq!(
        lines(
            &reexports(&[
                reexport("app", "ids", "talk", "TalkId"),
                reexport("app", "ids", "talk::path", "*"),
            ]),
            &reexports(&[
                reexport("app", "", "talk", "TalkId"),
                reexport("app", "new::ids", "talk::path", "*"),
            ]),
        ),
        [
            "> reexport app TalkId prod | 'ids' -> ''",
            "> reexport app talk::path::* prod | 'ids' -> 'new::ids'",
        ]
    );
}

#[test]
fn an_item_in_another_module_is_moved_with_its_routes() {
    let same = ("app", false, 1, 0);
    assert_eq!(
        lines(
            &items(&[item("talk", "", "TalkId", &[same])]),
            &items(&[item("talk", "ids::raw", "TalkId", &[same])]),
        ),
        ["> item talk TalkId | '' -> 'ids::raw'"]
    );
}

#[test]
fn an_item_named_like_its_module_and_owner_keeps_the_module_part() {
    assert_eq!(
        lines(
            &items(&[item("talk", "talk", "talk", &[])]),
            &items(&[item("talk", "other::talk", "talk", &[])]),
        ),
        ["> item talk talk | 'talk' -> 'other::talk'"]
    );
}

#[test]
fn a_hook_bundle_in_another_module_is_moved() {
    assert_eq!(
        lines(
            &bundles(&[hook_bundle("session", "scope_rect", "Seam", &["a"])]),
            &bundles(&[hook_bundle("session", "scope::rect", "Seam", &["a"])]),
        ),
        ["> hook_bundle session Seam | 'scope_rect' -> 'scope::rect'"]
    );
}

#[test]
fn a_moved_row_also_lists_its_changed_numbers_under_the_new_key() {
    assert_eq!(
        lines(
            &bundles(&[hook_bundle("session", "old", "Seam", &["a", "b"])]),
            &bundles(&[hook_bundle("session", "new", "Seam", &["a"])]),
        ),
        [
            "hook_bundle session new Seam | hooks 2 -> 1",
            "> hook_bundle session Seam | 'old' -> 'new'",
        ]
    );
}

#[test]
fn routes_of_a_moved_item_are_compared_with_each_other() {
    let before = item(
        "talk",
        "old",
        "TalkId",
        &[
            ("app", false, 3, 0),
            ("session", false, 1, 0),
            ("talk::old", true, 1, 0),
        ],
    );
    let after = item(
        "talk",
        "new",
        "TalkId",
        &[("app", false, 2, 0), ("talk::new", true, 4, 0)],
    );
    assert_eq!(
        lines(&items(&[before]), &items(&[after])),
        [
            "item talk::new::TalkId | routes_non_owner_prod 2 -> 1",
            "route talk::new::TalkId app | files_prod 3 -> 2",
            "+ route talk::new::TalkId talk::new",
            "- route talk::new::TalkId session",
            "- route talk::new::TalkId talk::old",
            "> item talk TalkId | 'old' -> 'new'",
        ]
    );
}

#[test]
fn rows_left_twice_on_either_side_stay_added_and_removed() {
    let at = |module| hook_bundle("app", module, "Seam", &["a"]);
    let (one, two) = (bundles(&[at("a")]), bundles(&[at("b"), at("c")]));
    assert_eq!(
        lines(&one, &two),
        [
            "+ hook_bundle app b Seam",
            "+ hook_bundle app c Seam",
            "- hook_bundle app a Seam",
        ]
    );
    assert_eq!(
        lines(&two, &one),
        [
            "+ hook_bundle app a Seam",
            "- hook_bundle app b Seam",
            "- hook_bundle app c Seam",
        ]
    );

    let at = |module| reexport("app", module, "talk", "TalkId");
    assert_eq!(
        lines(&reexports(&[at("a"), at("b")]), &reexports(&[at("c")])),
        [
            "+ reexport app c TalkId prod",
            "- reexport app a TalkId prod",
            "- reexport app b TalkId prod",
        ]
    );

    let at = |module| item("talk", module, "TalkId", &[("app", false, 1, 0)]);
    assert_eq!(
        lines(&items(&[at("a"), at("b")]), &items(&[at("c")])),
        [
            "+ item talk::c::TalkId",
            "+ route talk::c::TalkId app",
            "- item talk::a::TalkId",
            "- item talk::b::TalkId",
            "- route talk::a::TalkId app",
            "- route talk::b::TalkId app",
        ]
    );
}

#[test]
fn a_same_named_row_that_stays_does_not_block_the_pair() {
    let at = |module| hook_bundle("app", module, "Seam", &["a"]);
    assert_eq!(
        lines(
            &bundles(&[at("stays"), at("old")]),
            &bundles(&[at("stays"), at("new")]),
        ),
        ["> hook_bundle app Seam | 'old' -> 'new'"]
    );
}

#[test]
fn a_move_to_another_crate_is_added_and_removed() {
    let before = Report {
        reexports: vec![reexport("app", "ids", "talk", "TalkId")],
        items: vec![item("talk", "", "TalkId", &[])],
        hook_bundles: vec![hook_bundle("app", "seam", "Seam", &["a"])],
        ..empty()
    };
    let after = Report {
        reexports: vec![reexport("session", "ids", "talk", "TalkId")],
        items: vec![item("ids", "", "TalkId", &[])],
        hook_bundles: vec![hook_bundle("session", "seam", "Seam", &["a"])],
        ..empty()
    };
    assert_eq!(
        lines(&before, &after),
        [
            "+ reexport session ids TalkId prod",
            "+ item ids::TalkId",
            "+ hook_bundle session seam Seam",
            "- reexport app ids TalkId prod",
            "- item talk::TalkId",
            "- hook_bundle app seam Seam",
        ]
    );
}

#[test]
fn a_moved_folder_of_tests_is_added_and_removed() {
    let at = |folder| Report {
        test_trees: vec![test_tree("app", folder, 1, 1)],
        ..empty()
    };
    assert_eq!(
        lines(&at("src/talk_tests"), &at("src/deep/talk_tests")),
        [
            "+ test_tree app src/deep/talk_tests",
            "- test_tree app src/talk_tests",
        ]
    );
}
