//! 席の名簿の値の形・書き方・復元の計画・Reference7 の選びのテスト。

use std::path::{Path, PathBuf};

use areka_placement::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};
use temp_path_kit::TempPath;

use super::*;
use crate::boot_resolve::boot_resolve_tests::{count_event, make_memory_read_only};
use crate::boot_resolve::{read_last_ghost, read_session_mark};

/// 起きた順に席の識別子を `n` 個振る。
pub(crate) fn seats(n: usize) -> Vec<GhostSeatId> {
    let mut world = World::new();
    (0..n)
        .map(|i| {
            GhostSeatIndex::allocate(
                &mut world,
                GhostSeatNames {
                    name: format!("g{i}"),
                    sakura_name: String::new(),
                },
            )
            .0
        })
        .collect()
}

fn stored(app: &Path) -> (Option<String>, Option<String>) {
    (read_session_mark(app), read_last_ghost(app))
}

fn some(s: &str) -> Option<String> {
    Some(s.to_owned())
}

/// 2 体を起こして定常まで進めた名簿と置き場。
fn two_running(label: &str) -> (TempPath, PathBuf, SeatRoster, Vec<GhostSeatId>) {
    let tmp = TempPath::under_target(label);
    let app = tmp.child("app-profile");
    let ids = seats(2);
    let mut roster = SeatRoster::new(true);
    for (folder, seat) in [("a", ids[0]), ("b", ids[1])] {
        roster.add(&app, folder).expect("加える");
        roster.bind(folder, seat);
        roster.running(&app, seat).expect("定常");
    }
    (tmp, app, roster, ids)
}

#[test]
fn decode_reads_old_single_value_empty_and_duplicates() {
    assert_eq!(
        decode("emo2"),
        vec!["emo2".to_owned()],
        "古い 1 つの値は 1 体の並び"
    );
    assert_eq!(decode(""), Vec::<String>::new(), "空は並び無し");
    assert_eq!(
        decode("a||b|"),
        vec!["a".to_owned(), "b".to_owned()],
        "空の項目は無し"
    );
    let (decoded, events) = log_capture_kit::capture(|| decode("a|b|a"));
    assert_eq!(
        decoded,
        vec!["a".to_owned(), "b".to_owned()],
        "重なりは最初の 1 度"
    );
    assert_eq!(count_event(&events, "restore_duplicate"), 1, "{events:?}");
}

#[test]
fn add_writes_mark_before_boot_and_running_writes_last() {
    let tmp = TempPath::under_target("roster-add");
    let app = tmp.child("app-profile");
    let ids = seats(2);
    let mut roster = SeatRoster::new(true);
    roster.add(&app, "a").expect("加える");
    assert_eq!(
        stored(&app),
        (some("a"), None),
        "起こす前に印へ・記憶はまだ"
    );
    roster.bind("a", ids[0]);
    roster.running(&app, ids[0]).expect("定常");
    roster.add(&app, "b").expect("加える");
    assert_eq!(stored(&app), (some("a|b"), some("a")));
    roster.bind("b", ids[1]);
    roster.running(&app, ids[1]).expect("定常");
    assert_eq!(stored(&app), (some("a|b"), some("a|b")), "起きた順");
}

#[test]
fn first_add_keeps_previous_last_ghost() {
    let tmp = TempPath::under_target("roster-keep-last");
    let app = tmp.child("app-profile");
    let mut roster = SeatRoster::new(true);
    roster.add(&app, "a").expect("加える");
    let ids = seats(1);
    roster.bind("a", ids[0]);
    roster.running(&app, ids[0]).expect("定常");
    let mut next = SeatRoster::new(true);
    next.add(&app, "b").expect("加える");
    assert_eq!(
        stored(&app),
        (some("b"), some("a")),
        "定常の前は前回の記憶を消さない"
    );
}

#[test]
fn remove_clean_drops_seat_from_both() {
    let (_tmp, app, mut roster, ids) = two_running("roster-remove");
    roster.remove_clean(&app, ids[0]).expect("外す");
    assert_eq!(stored(&app), (some("b"), some("b")));
}

#[test]
fn end_in_all_leaves_mark_but_stays_in_last() {
    let (_tmp, app, mut roster, ids) = two_running("roster-end-in-all");
    roster.end_in_all(&app, ids[0]).expect("すべての握手");
    assert_eq!(
        stored(&app),
        (some("b"), some("a|b")),
        "先に降りた席も並びに残る"
    );
    roster.end_in_all(&app, ids[1]).expect("すべての握手");
    assert_eq!(stored(&app), (None, some("a|b")), "印は空＝無し");
}

#[test]
fn fall_after_down_puts_a_removed_or_ended_seat_back_into_the_mark() {
    let (_tmp, app, mut roster, ids) = two_running("roster-fall-after-down");
    roster.end_in_all(&app, ids[0]).expect("すべての握手");
    roster.remove_clean(&app, ids[1]).expect("外す");
    roster.fall_after_down(&app, ids[0], "a").expect("止めた席");
    roster.fall_after_down(&app, ids[1], "b").expect("外した席");
    assert_eq!(
        stored(&app),
        (some("a|b"), some("a")),
        "どちらも印へ戻り、記憶は前の値のまま"
    );
}

#[test]
fn replace_keeps_position_and_last_is_default_until_running() {
    let (_tmp, app, mut roster, ids) = two_running("roster-replace");
    roster.replace(&app, ids[0], "c").expect("切り替え");
    assert_eq!(
        stored(&app),
        (some("c|b"), some(&format!("{DEFAULT_GHOST_FOLDER}|b"))),
        "切り替えの途中の席の記憶は既定"
    );
    roster.running(&app, ids[0]).expect("定常");
    assert_eq!(stored(&app), (some("c|b"), some("c|b")), "位置を保つ");
}

#[test]
fn fall_keeps_mark_and_told_by_halt_removes_it() {
    let (_tmp, app, mut roster, ids) = two_running("roster-fall");
    roster.fall(&app, ids[0]).expect("落ちた");
    assert_eq!(stored(&app), (some("a|b"), some("b")), "落ちた席は印に残る");
    roster
        .replace(&app, ids[0], DEFAULT_GHOST_FOLDER)
        .expect("既定へ");
    assert_eq!(
        read_session_mark(&app),
        some(&format!("a|{DEFAULT_GHOST_FOLDER}|b")),
        "伝え終えるまで落ちた席を印に残す"
    );
    roster.running(&app, ids[0]).expect("定常");
    roster.told_by_halt(&app, ids[0]).expect("伝え終えた");
    assert_eq!(
        stored(&app),
        (
            some(&format!("{DEFAULT_GHOST_FOLDER}|b")),
            some(&format!("{DEFAULT_GHOST_FOLDER}|b"))
        )
    );
}

#[test]
fn finish_app_reason_keeps_mark_as_is() {
    let (_tmp, app, mut roster, _ids) = two_running("roster-finish-keep");
    roster
        .finish(
            &app,
            &FinishOutcome {
                app_keep: Some("fault"),
                unclean_seats: vec![],
            },
        )
        .expect("終わり");
    assert_eq!(stored(&app), (some("a|b"), some("a|b")));
}

#[test]
fn finish_clean_keeps_only_unclean_seats_in_mark() {
    let (_tmp, app, mut roster, ids) = two_running("roster-finish-seat");
    roster
        .finish(
            &app,
            &FinishOutcome {
                app_keep: None,
                unclean_seats: vec![ids[1]],
            },
        )
        .expect("終わり");
    assert_eq!(
        stored(&app),
        (some("b"), some("a")),
        "打ち切った席だけ印に残る"
    );
}

#[test]
fn finish_clean_clears_mark_and_keeps_order() {
    let (_tmp, app, mut roster, ids) = two_running("roster-finish-clean");
    roster.end_in_all(&app, ids[0]).expect("すべての握手");
    roster
        .finish(
            &app,
            &FinishOutcome {
                app_keep: None,
                unclean_seats: vec![],
            },
        )
        .expect("終わり");
    assert_eq!(stored(&app), (None, some("a|b")));
}

#[test]
fn disabled_roster_writes_nothing() {
    let tmp = TempPath::under_target("roster-argv");
    let app = tmp.child("app-profile");
    let ids = seats(1);
    let mut roster = SeatRoster::new(false);
    roster.add(&app, "a").expect("加える");
    roster.bind("a", ids[0]);
    roster.running(&app, ids[0]).expect("定常");
    roster.remove_clean(&app, ids[0]).expect("外す");
    assert_eq!(stored(&app), (None, None));
    assert!(!app.exists(), "置き場も作らない");
}

#[test]
fn unwritable_memory_returns_failure() {
    let tmp = TempPath::under_target("roster-unwritable");
    let app = tmp.child("app-profile");
    let mut roster = SeatRoster::new(true);
    roster.add(&app, "a").expect("加える");
    let restore = make_memory_read_only(&app);
    let failed = roster.add(&app, "b");
    restore();
    assert!(failed.is_err(), "書けなければ失敗を返す");
}

#[test]
fn update_routes_failure_to_memory_write_exit() {
    let tmp = TempPath::under_target("roster-update-fatal");
    let root = areka_ghost::BasewareRoot::new(tmp.child("root"));
    let mut world = World::new();
    world.insert_resource(crate::ghost_switch_test_support::boot_context(&root, "a"));
    let app = world
        .resource::<areka_interface::boot_context::BootContext>()
        .app_profile_dir
        .clone();
    update(&mut world, |roster, dir| roster.add(dir, "a"));
    let restore = make_memory_read_only(&app);
    update(&mut world, |roster, dir| roster.add(dir, "b"));
    restore();
    let first = world.get_resource::<areka_interface::exit::FirstExit>();
    assert!(
        matches!(
            first.map(|f| &f.0),
            Some(areka_interface::exit::ExitOrigin::MemoryWriteFailed(_))
        ),
        "記憶を書けない終わりへ"
    );
}

#[test]
fn restore_plan_splits_first_and_rest() {
    let last = decode("a|b|c");
    assert_eq!(
        restore_plan(&last, false),
        RestorePlan {
            first: some("a"),
            rest: vec!["b".to_owned(), "c".to_owned()],
        }
    );
    assert_eq!(
        restore_plan(&last, true),
        RestorePlan::default(),
        "印が在れば復元しない"
    );
}

#[test]
fn halted_name_picks_earliest_and_logs_others() {
    let names = |folder: &str| match folder {
        "a" => some("Alpha"),
        "b" => some("Beta"),
        _ => None,
    };
    let (halted, events) = log_capture_kit::capture(|| halted_name(&decode("a|b"), names));
    assert_eq!(
        halted,
        Some(HaltedName {
            name: "Alpha".to_owned(),
            others: vec!["Beta".to_owned()],
        })
    );
    assert_eq!(count_event(&events, "session_mark_others"), 1, "{events:?}");
    assert_eq!(
        halted_name(&decode("古い名前"), names).map(|h| h.name),
        some("古い名前"),
        "フォルダとして見つからない古い値は名前のまま"
    );
    assert_eq!(halted_name(&[], names), None);
}

#[test]
fn withdraw_drops_an_unbound_entry_so_a_later_bind_takes_the_new_one() {
    let tmp = TempPath::under_target("roster-withdraw");
    let app = tmp.child("app-profile");
    let ids = seats(2);
    let mut roster = SeatRoster::new(true);
    roster.add(&app, "a").expect("加える");
    roster.bind("a", ids[0]);
    roster.running(&app, ids[0]).expect("定常");
    roster.add(&app, "b").expect("加える");
    roster.withdraw(&app, "b").expect("取り下げる");
    assert_eq!(
        stored(&app),
        (some("a"), some("a")),
        "断られた b は印に残らない"
    );
    roster.add(&app, "b").expect("加え直す");
    roster.bind("b", ids[1]);
    roster.running(&app, ids[1]).expect("定常");
    assert_eq!(stored(&app), (some("a|b"), some("a|b")));
}

#[test]
fn end_at_exit_takes_the_seat_off_the_mark_and_finish_settles_it_by_teardown() {
    let ended = |label: &str| {
        let (tmp, app, mut roster, ids) = two_running(label);
        assert!(roster.end_at_exit(&app, ids[1]).expect("外す"));
        (tmp, app, roster, ids)
    };

    let (_tmp, app, mut roster, _ids) = ended("roster-end-at-exit-clean");
    assert_eq!(
        stored(&app),
        (some("a"), some("a|b")),
        "印から外し、記憶に残す"
    );
    roster
        .finish(&app, &FinishOutcome::default())
        .expect("書く");
    assert_eq!(stored(&app), (None, some("a|b")), "きれいなら外したまま");

    let (_tmp, app, mut roster, ids) = ended("roster-end-at-exit-unclean");
    let outcome = FinishOutcome {
        app_keep: None,
        unclean_seats: vec![ids[1]],
    };
    roster.finish(&app, &outcome).expect("書く");
    assert_eq!(
        stored(&app),
        (some("b"), some("a")),
        "降ろしがきれいでなければ印へ戻す"
    );

    let (_tmp, app, mut roster, _ids) = ended("roster-end-at-exit-app-keep");
    let outcome = FinishOutcome {
        app_keep: Some("run_failed"),
        unclean_seats: Vec::new(),
    };
    roster.finish(&app, &outcome).expect("書く");
    assert_eq!(
        stored(&app),
        (some("a|b"), some("a|b")),
        "外す前の状態へ戻す"
    );
}

#[test]
fn end_at_exit_on_a_seat_without_a_live_entry_writes_nothing() {
    let (_tmp, app, mut roster, ids) = two_running("roster-end-at-exit-absent");
    roster.remove_clean(&app, ids[1]).expect("外す");
    let (result, events) = log_capture_kit::capture(|| roster.end_at_exit(&app, ids[1]));
    assert_eq!(result, Ok(false));
    assert_eq!(count_event(&events, "roster_written"), 0, "{events:?}");
    assert_eq!(count_event(&events, "roster_seat_absent"), 1, "{events:?}");
}
