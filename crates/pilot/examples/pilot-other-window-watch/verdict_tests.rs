use super::*;

fn row(kind: &'static str, actor: &'static str, thread: usize, global: usize) -> ScopeRow {
    ScopeRow {
        kind,
        actor,
        thread,
        global,
    }
}

#[test]
fn kind_needs_the_thread_hook_to_match_for_every_actor() {
    let rows = [
        row("HIDE", "self", 1, 1),
        row("HIDE", "other", 0, 1),
        row("SHOW", "self", 1, 1),
        row("SHOW", "other", 1, 2),
        row("DESTROY", "self", 1, 1),
        row("DESTROY", "kill", 1, 1),
        row("CLOAKED", "desktop", 0, 0),
    ];
    assert_eq!(kind_scope(&rows, "HIDE"), Verdict::B);
    assert_eq!(kind_scope(&rows, "SHOW"), Verdict::B);
    assert_eq!(kind_scope(&rows, "DESTROY"), Verdict::A);
    assert_eq!(kind_scope(&rows, "CLOAKED"), Verdict::Unknown);
    assert_eq!(kind_scope(&rows, "MINIMIZEEND"), Verdict::Unknown);
}

#[test]
fn an_actor_that_produced_nothing_leaves_the_kind_unknown() {
    let rows = [row("SHOW", "self", 1, 1), row("SHOW", "other", 0, 0)];
    assert_eq!(kind_scope(&rows, "SHOW"), Verdict::Unknown);
}

#[test]
fn elevated_is_a_only_when_the_thread_hook_carries_every_kind() {
    let judge = |location: (usize, usize), hide: (usize, usize)| {
        let rows = [
            row("LOCATIONCHANGE", "self", location.0, location.1),
            row("DESTROY", "self", 1, 1),
            row("HIDE", "self", hide.0, hide.1),
        ];
        elevated_notices(true, 1, &rows)
    };
    assert_eq!(judge((3, 3), (1, 1)), (Verdict::A, true));
    assert_eq!(judge((0, 3), (1, 1)), (Verdict::Partial, false));
    assert_eq!(judge((2, 3), (1, 1)), (Verdict::Partial, false));
    assert_eq!(judge((3, 3), (0, 1)), (Verdict::Partial, false));
    assert_eq!(judge((3, 3), (0, 0)), (Verdict::Partial, false));
    assert_eq!(judge((0, 0), (1, 1)), (Verdict::B, false));
}

#[test]
fn elevated_is_b_without_the_frame_or_the_foreground_notice() {
    let rows = [
        row("LOCATIONCHANGE", "self", 1, 1),
        row("DESTROY", "self", 1, 1),
    ];
    assert_eq!(elevated_notices(false, 1, &rows), (Verdict::B, true));
    assert_eq!(elevated_notices(true, 0, &rows), (Verdict::B, true));
}

#[test]
fn all_prefers_b_then_unknown() {
    use Verdict::{A, B, Unknown};
    assert_eq!(all([A, A]), A);
    assert_eq!(all([A, Unknown]), Unknown);
    assert_eq!(all([Unknown, B, A]), B);
    assert_eq!(all([]), Unknown);
}

#[test]
fn a_switch_needs_the_top_both_right_after_the_notice_and_at_the_tick() {
    assert_eq!(switch_order(0, Some(0.0)), Verdict::A);
    assert_eq!(switch_order(0, Some(0.99)), Verdict::A);
    assert_eq!(switch_order(0, Some(1.0)), Verdict::B);
    assert_eq!(switch_order(0, Some(12.0)), Verdict::B);
    assert_eq!(switch_order(1, Some(0.0)), Verdict::B);
    assert_eq!(switch_order(0, None), Verdict::B);
}

#[test]
fn reorder_is_yes_only_when_every_change_carried_one() {
    assert_eq!(reorder_arrives(&[1, 3]), "yes");
    assert_eq!(reorder_arrives(&[1, 0]), "no");
    assert_eq!(reorder_arrives(&[]), "not_tested");
}

#[test]
fn overlap_lists_only_shell_classes_shared_with_apps() {
    let pair = |class: &str, exe: &str| (class.to_string(), exe.to_string());
    let seen = [
        pair("Windows.UI.Core.CoreWindow", "SearchHost.exe"),
        pair("WorkerW", "explorer.exe"),
        pair("CabinetWClass", "explorer.exe"),
        pair("Notepad", "Notepad.exe"),
    ];
    let present = [
        pair("Windows.UI.Core.CoreWindow", "App.exe"),
        pair("WorkerW", "EXPLORER.EXE"),
        pair("Notepad", "Other.exe"),
    ];
    assert_eq!(
        shell_overlap(&seen, &present),
        vec![(
            "Windows.UI.Core.CoreWindow".to_string(),
            "App.exe".to_string()
        )]
    );
    assert!(shell_overlap(&seen, &[]).is_empty());
}

#[test]
fn arguments_choose_items_and_limits() {
    let parse = |line: &str| Args::parse(line.split_whitespace().map(str::to_string));
    let args = parse("2,4,6,7").unwrap();
    assert_eq!(args.items, vec![2, 4, 6, 7]);
    assert_eq!(args.manual_secs, 0);
    let args = parse("1,3 --wait-secs=30").unwrap();
    assert_eq!((args.items, args.wait_secs), (vec![1, 3], 30));
    let args = parse("7 --manual-secs=40").unwrap();
    assert_eq!(args.manual_secs, 40);
    for bad in ["", "0", "8", "x", "7 --manual-secs=x", "7 --what"] {
        assert!(parse(bad).is_err(), "{bad}");
    }
    assert!(parse("5 --manual-secs=600").is_err());
}
