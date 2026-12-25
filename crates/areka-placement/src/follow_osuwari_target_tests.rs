//! 座れる窓の見分け（[`super::unsittable`]）・自分に戻る相手のたどり・相手と見張る窓の選び方（[`super::pick_target`]）の檻。

use wintf::ecs::RectI;
use wintf::ecs::window::{WindowFacts, WindowId, WindowView};

use super::osuwari_target::{SHELL_CLASSES, sittable_in};
use super::{
    RectPx, SeatLinks, SeatScope, SeatTarget, TargetPick, TargetReason, Unsittable, needs_exe,
    pick_target, unsittable,
};
use crate::osuwari_args::OsuwariTarget;
use crate::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};

const OWN_PROCESS: u32 = 10;
const APP_PROCESS: u32 = 20;
const APP: WindowId = WindowId(500);
const ME: SeatScope = a(0);

const fn a(scope: u32) -> SeatScope {
    SeatScope {
        seat: GhostSeatId::FIRST,
        scope,
    }
}

fn b(scope: u32) -> SeatScope {
    let mut world = bevy_ecs::world::World::new();
    let mut new_seat = || {
        let names = GhostSeatNames {
            name: String::new(),
            sakura_name: String::new(),
        };
        GhostSeatIndex::allocate(&mut world, names).0
    };
    assert_eq!(new_seat(), GhostSeatId::FIRST);
    SeatScope {
        seat: new_seat(),
        scope,
    }
}

fn app(id: WindowId) -> WindowFacts {
    WindowFacts {
        id,
        process: APP_PROCESS,
        owned: false,
        visible: true,
        minimized: false,
        captioned: false,
        cloaked: false,
        frame: Some(RectI {
            left: 400,
            top: 300,
            right: 1000,
            bottom: 900,
        }),
        class: "Notepad".to_owned(),
        exe: None,
        title: None,
    }
}

fn classed(class: &str, exe: Option<&str>) -> WindowFacts {
    WindowFacts {
        class: class.to_owned(),
        exe: exe.map(str::to_owned),
        ..app(APP)
    }
}

fn active(facts: &WindowFacts) -> Option<Unsittable> {
    unsittable(facts, false, OWN_PROCESS, ME, &SeatLinks::default())
}

fn named(facts: &WindowFacts) -> Option<Unsittable> {
    unsittable(facts, true, OWN_PROCESS, ME, &SeatLinks::default())
}

/// `links` の中で、`me` が自分のプロセスの窓 `window` を名指したときの答え。
fn named_own(links: &SeatLinks, me: SeatScope, window: WindowId) -> Option<Unsittable> {
    let facts = WindowFacts {
        process: OWN_PROCESS,
        ..app(window)
    };
    unsittable(&facts, true, OWN_PROCESS, me, links)
}

/// 渡した順に、窓 1・2・… を 1 つずつ持つキャラクターたち。
fn owners(scopes: &[SeatScope]) -> SeatLinks {
    let mut links = SeatLinks::default();
    for (window, scope) in (1..).zip(scopes) {
        links.own(WindowId(window), *scope);
    }
    links
}

#[test]
fn ordinary_window_is_sittable() {
    assert_eq!(active(&app(APP)), None);
    assert_eq!(named(&app(APP)), None);
}

#[test]
fn window_state_makes_it_unsittable_even_when_named() {
    let cases = [
        (
            WindowFacts {
                owned: true,
                ..app(APP)
            },
            Unsittable::Owned,
        ),
        (
            WindowFacts {
                minimized: true,
                ..app(APP)
            },
            Unsittable::Minimized,
        ),
        (
            WindowFacts {
                visible: false,
                ..app(APP)
            },
            Unsittable::Hidden,
        ),
        (
            WindowFacts {
                cloaked: true,
                ..app(APP)
            },
            Unsittable::Cloaked,
        ),
        (
            WindowFacts {
                frame: None,
                ..app(APP)
            },
            Unsittable::FrameUnreadable,
        ),
    ];
    for (facts, reason) in cases {
        assert_eq!(active(&facts), Some(reason));
        assert_eq!(named(&facts), Some(reason));
    }
}

#[test]
fn own_process_is_excluded_only_when_not_named() {
    let facts = WindowFacts {
        process: OWN_PROCESS,
        ..app(APP)
    };
    assert_eq!(active(&facts), Some(Unsittable::OwnProcess));
    assert_eq!(named(&facts), None);
}

#[test]
fn every_shell_pair_is_excluded_only_when_not_named() {
    assert_eq!(SHELL_CLASSES.len(), 11);
    for (class, exe) in SHELL_CLASSES {
        for exe in [exe.to_string(), exe.to_uppercase()] {
            let facts = classed(class, Some(&exe));
            assert_eq!(active(&facts), Some(Unsittable::Shell), "{class} {exe}");
            assert_eq!(named(&facts), None, "{class} {exe}");
        }
        assert!(needs_exe(class), "{class}");
    }
}

#[test]
fn shell_class_of_another_exe_is_sittable() {
    for (class, exe) in [
        ("Windows.UI.Core.CoreWindow", "SystemSettings.exe"),
        ("ApplicationFrameWindow", "ApplicationFrameHost.exe"),
        ("Progman", "SearchHost.exe"),
    ] {
        assert_eq!(active(&classed(class, Some(exe))), None, "{class} {exe}");
    }
}

#[test]
fn shell_class_with_unreadable_exe_counts_as_shell() {
    let facts = classed("Windows.UI.Core.CoreWindow", None);
    assert_eq!(active(&facts), Some(Unsittable::Shell));
    assert_eq!(named(&facts), None);
}

#[test]
fn taskbar_and_folder_windows_are_sittable() {
    for class in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd", "CabinetWClass"] {
        assert!(!needs_exe(class), "{class}");
        assert_eq!(active(&classed(class, None)), None, "{class}");
        assert_eq!(
            active(&classed(class, Some("explorer.exe"))),
            None,
            "{class}"
        );
    }
}

#[test]
fn class_name_is_compared_exactly() {
    assert!(!needs_exe("progman"));
    assert_eq!(active(&classed("progman", Some("explorer.exe"))), None);
}

#[test]
fn lasting_reasons_come_before_temporary_ones() {
    let hidden = |facts: WindowFacts| WindowFacts {
        visible: false,
        minimized: true,
        cloaked: true,
        frame: None,
        ..facts
    };
    let shell = hidden(classed("Progman", Some("explorer.exe")));
    assert_eq!(active(&shell), Some(Unsittable::Shell));

    let own = WindowFacts {
        process: OWN_PROCESS,
        ..shell.clone()
    };
    assert_eq!(active(&own), Some(Unsittable::OwnProcess));

    let owned = WindowFacts { owned: true, ..own };
    assert_eq!(active(&owned), Some(Unsittable::Owned));

    let mut links = SeatLinks::default();
    links.own(APP, ME);
    assert_eq!(
        unsittable(&hidden(app(APP)), true, OWN_PROCESS, ME, &links),
        Some(Unsittable::LoopsBack)
    );
}

#[test]
fn temporary_reasons_keep_their_order() {
    let mut facts = WindowFacts {
        minimized: true,
        visible: false,
        cloaked: true,
        frame: None,
        ..app(APP)
    };
    assert_eq!(active(&facts), Some(Unsittable::Minimized));
    facts.minimized = false;
    assert_eq!(active(&facts), Some(Unsittable::Hidden));
    facts.visible = true;
    assert_eq!(active(&facts), Some(Unsittable::Cloaked));
    facts.cloaked = false;
    assert_eq!(active(&facts), Some(Unsittable::FrameUnreadable));
}

#[test]
fn window_absent_from_the_view_is_missing() {
    let view = WindowView {
        own_process: OWN_PROCESS,
        foreground: None,
        windows: vec![
            app(APP),
            WindowFacts {
                process: OWN_PROCESS,
                ..app(WindowId(501))
            },
        ],
    };
    let look = |id, named| sittable_in(&view, WindowId(id), named, ME, &SeatLinks::default());
    let sat = |id| {
        Ok(SeatTarget {
            id: WindowId(id),
            frame: RectPx {
                left: 400,
                top: 300,
                right: 1000,
                bottom: 900,
            },
        })
    };
    assert_eq!(look(500, false), sat(500));
    assert_eq!(look(501, false), Err(Unsittable::OwnProcess));
    assert_eq!(look(501, true), sat(501));
    assert_eq!(look(502, false), Err(Unsittable::Missing));
    assert_eq!(look(502, true), Err(Unsittable::Missing));
}

#[test]
fn own_window_and_own_balloon_lead_back() {
    let mut links = owners(&[a(0), a(1)]);
    links.own(WindowId(11), a(0));
    links.own(WindowId(12), a(1));
    let back = Some(Unsittable::LoopsBack);
    assert_eq!(named_own(&links, a(0), WindowId(1)), back);
    assert_eq!(named_own(&links, a(0), WindowId(11)), back);
    assert_eq!(named_own(&links, a(0), WindowId(12)), None);
}

#[test]
fn two_windows_cannot_sit_on_each_other() {
    let mut links = owners(&[a(0), b(0)]);
    assert_eq!(named_own(&links, a(0), WindowId(2)), None);
    links.sit(a(0), Some(WindowId(2)));
    assert_eq!(
        named_own(&links, b(0), WindowId(1)),
        Some(Unsittable::LoopsBack)
    );
    assert_eq!(
        named_own(&links, a(0), WindowId(2)),
        None,
        "the earlier sitter keeps its seat"
    );
    links.sit(a(0), None);
    assert_eq!(named_own(&links, b(0), WindowId(1)), None);
}

#[test]
fn sitting_on_a_balloon_leads_to_its_character() {
    let mut links = owners(&[a(0), b(0)]);
    links.own(WindowId(11), a(0));
    links.sit(a(0), Some(WindowId(2)));
    assert_eq!(
        named_own(&links, b(0), WindowId(11)),
        Some(Unsittable::LoopsBack)
    );
}

#[test]
fn three_windows_cannot_sit_in_a_ring() {
    let mut links = owners(&[a(0), a(1), b(0)]);
    links.sit(a(0), Some(WindowId(2)));
    links.sit(a(1), Some(WindowId(3)));
    assert_eq!(
        named_own(&links, b(0), WindowId(1)),
        Some(Unsittable::LoopsBack)
    );
    links.sit(a(1), Some(APP));
    assert_eq!(named_own(&links, b(0), WindowId(1)), None);
}

#[test]
fn group_child_leads_to_its_parent() {
    let mut links = owners(&[a(0), a(1), b(0)]);
    links.follow(a(1), a(0));
    let back = Some(Unsittable::LoopsBack);
    assert_eq!(named_own(&links, a(0), WindowId(2)), back);
    assert_eq!(named_own(&links, b(0), WindowId(2)), None);
    links.sit(a(0), Some(WindowId(3)));
    assert_eq!(named_own(&links, b(0), WindowId(2)), back);
}

#[test]
fn separate_scopes_may_sit_across_two_ghosts() {
    let mut links = owners(&[a(0), a(1), b(0), b(1)]);
    assert_eq!(named_own(&links, a(0), WindowId(4)), None);
    links.sit(a(0), Some(WindowId(4)));
    assert_eq!(named_own(&links, b(0), WindowId(2)), None);
}

#[test]
fn second_scope_may_sit_on_the_first_unless_it_sits_back() {
    let mut links = owners(&[a(0), a(1)]);
    assert_eq!(named_own(&links, a(1), WindowId(1)), None);
    links.sit(a(0), Some(WindowId(2)));
    assert_eq!(
        named_own(&links, a(1), WindowId(1)),
        Some(Unsittable::LoopsBack)
    );
}

#[test]
fn ring_that_skips_me_still_ends() {
    let mut links = owners(&[a(0), a(1), b(0), b(1)]);
    links.sit(a(1), Some(WindowId(3)));
    links.sit(b(0), Some(WindowId(2)));
    assert_eq!(named_own(&links, a(0), WindowId(2)), None);
    links.follow(b(1), b(1));
    assert_eq!(named_own(&links, a(0), WindowId(4)), None);
}

fn titled(id: isize, title: &str) -> WindowFacts {
    WindowFacts {
        title: Some(title.to_owned()),
        ..app(WindowId(id))
    }
}

fn minimized(facts: WindowFacts) -> WindowFacts {
    WindowFacts {
        minimized: true,
        frame: None,
        ..facts
    }
}

fn own(facts: WindowFacts) -> WindowFacts {
    WindowFacts {
        process: OWN_PROCESS,
        ..facts
    }
}

fn pick_linked(
    target: OsuwariTarget,
    last: Option<isize>,
    foreground: Option<isize>,
    windows: &[WindowFacts],
    links: &SeatLinks,
) -> TargetPick {
    let view = WindowView {
        own_process: OWN_PROCESS,
        foreground: foreground.map(WindowId),
        windows: windows.to_vec(),
    };
    pick_target(&target, last.map(WindowId), &view, ME, links)
}

fn pick(
    target: OsuwariTarget,
    last: Option<isize>,
    foreground: Option<isize>,
    windows: &[WindowFacts],
) -> TargetPick {
    pick_linked(target, last, foreground, windows, &SeatLinks::default())
}

fn by_title(text: &str, windows: &[WindowFacts]) -> TargetPick {
    pick(OsuwariTarget::Title(text.to_owned()), None, None, windows)
}

/// `id` に座る答え（枠は [`app`] の枠）。
fn sits(id: isize, reason: TargetReason, watch: &[isize]) -> TargetPick {
    TargetPick {
        target: Some(SeatTarget {
            id: WindowId(id),
            frame: RectPx {
                left: 400,
                top: 300,
                right: 1000,
                bottom: 900,
            },
        }),
        last: Some(WindowId(id)),
        watch: watch.iter().copied().map(WindowId).collect(),
        reason,
    }
}

fn no_target(last: Option<isize>, reason: Unsittable, watch: &[isize]) -> TargetPick {
    TargetPick {
        target: None,
        last: last.map(WindowId),
        watch: watch.iter().copied().map(WindowId).collect(),
        reason: TargetReason::NotFound(reason),
    }
}

#[test]
fn active_takes_the_foreground_and_replaces_the_last_window() {
    let windows = [app(WindowId(2)), app(WindowId(1))];
    for last in [None, Some(1), Some(2)] {
        assert_eq!(
            pick(OsuwariTarget::Active, last, Some(2), &windows),
            sits(2, TargetReason::Foreground, &[2])
        );
    }
}

#[test]
fn active_keeps_the_last_window_while_the_foreground_is_unsittable() {
    let desktop = classed("Progman", Some("explorer.exe"));
    let owned = WindowFacts {
        owned: true,
        ..app(APP)
    };
    for foreground in [own(app(APP)), desktop, owned] {
        assert_eq!(
            pick(
                OsuwariTarget::Active,
                Some(2),
                Some(500),
                &[foreground, app(WindowId(2))]
            ),
            sits(2, TargetReason::LastSat, &[2])
        );
    }
    assert_eq!(
        pick(OsuwariTarget::Active, Some(2), None, &[app(WindowId(2))]),
        sits(2, TargetReason::LastSat, &[2])
    );
}

#[test]
fn active_never_takes_a_substitute_from_the_other_windows() {
    let windows = [own(app(APP)), titled(2, "a"), titled(3, "b")];
    assert_eq!(
        pick(OsuwariTarget::Active, None, Some(500), &windows),
        no_target(None, Unsittable::OwnProcess, &[])
    );
    assert_eq!(
        pick(OsuwariTarget::Active, None, None, &windows),
        no_target(None, Unsittable::Missing, &[])
    );
}

#[test]
fn active_watches_a_foreground_that_may_become_sittable() {
    let hidden = WindowFacts {
        visible: false,
        ..app(APP)
    };
    let cloaked = WindowFacts {
        cloaked: true,
        ..app(APP)
    };
    let unreadable = WindowFacts {
        frame: None,
        ..app(APP)
    };
    for (foreground, reason) in [
        (minimized(app(APP)), Unsittable::Minimized),
        (hidden, Unsittable::Hidden),
        (cloaked, Unsittable::Cloaked),
        (unreadable, Unsittable::FrameUnreadable),
    ] {
        let windows = [foreground, app(WindowId(2))];
        assert_eq!(
            pick(OsuwariTarget::Active, None, Some(500), &windows),
            no_target(None, reason, &[500])
        );
        assert_eq!(
            pick(OsuwariTarget::Active, Some(2), Some(500), &windows),
            sits(2, TargetReason::LastSat, &[2, 500])
        );
    }
}

#[test]
fn last_window_is_remembered_and_watched_until_it_is_gone() {
    let hidden = WindowFacts {
        visible: false,
        ..app(WindowId(2))
    };
    let cloaked = WindowFacts {
        cloaked: true,
        ..app(WindowId(2))
    };
    for (last, reason) in [
        (minimized(app(WindowId(2))), Unsittable::Minimized),
        (hidden, Unsittable::Hidden),
        (cloaked, Unsittable::Cloaked),
    ] {
        assert_eq!(
            pick(
                OsuwariTarget::Active,
                Some(2),
                Some(500),
                &[own(app(APP)), last]
            ),
            no_target(Some(2), reason, &[2])
        );
    }
    assert_eq!(
        pick(OsuwariTarget::Active, Some(2), Some(500), &[own(app(APP))]),
        no_target(None, Unsittable::Missing, &[])
    );
}

#[test]
fn title_takes_the_frontmost_sittable_match_and_watches_every_match() {
    let owned = WindowFacts {
        owned: true,
        ..titled(9, "memo dialog")
    };
    let windows = [
        titled(8, "other"),
        app(WindowId(7)),
        owned,
        minimized(titled(6, "memo 1")),
        titled(5, "my Memo 2"),
        titled(4, "MEMO 3"),
    ];
    assert_eq!(
        by_title("mEmO", &windows),
        sits(5, TargetReason::Title, &[4, 5, 6])
    );
}

#[test]
fn title_ignores_case_beyond_ascii_but_not_width() {
    let hit = |text, title| by_title(text, &[titled(1, title)]).target.is_some();
    assert!(hit("メモ帳", "無題 - メモ帳"));
    assert!(hit("ａｂｃ", "「ＡＢＣ」の設定"));
    assert!(hit("ÉTÉ", "l'été"));
    assert!(!hit("abc", "ＡＢＣ"));
    assert!(!hit("めもちょう", "メモ帳"));
}

#[test]
fn title_without_a_sittable_match_has_no_target() {
    assert_eq!(
        by_title("memo", &[titled(1, "other"), app(WindowId(2))]),
        no_target(None, Unsittable::Missing, &[])
    );
    assert_eq!(
        by_title("memo", &[minimized(titled(2, "memo")), titled(3, "other")]),
        no_target(None, Unsittable::Minimized, &[2])
    );
}

#[test]
fn handle_takes_only_that_window() {
    let windows = [
        app(WindowId(1)),
        app(WindowId(2)),
        minimized(app(WindowId(3))),
    ];
    let handle = |number| pick(OsuwariTarget::Handle(number), None, Some(1), &windows);
    assert_eq!(handle(2), sits(2, TargetReason::Handle, &[2]));
    assert_eq!(handle(3), no_target(None, Unsittable::Minimized, &[3]));
    for number in [4, 0, -1, i64::MAX, i64::MIN] {
        assert_eq!(handle(number), no_target(None, Unsittable::Missing, &[]));
    }
}

#[test]
fn named_miss_keeps_the_last_window_without_sitting_on_it() {
    let windows = [titled(2, "other")];
    for target in [
        OsuwariTarget::Title("memo".to_owned()),
        OsuwariTarget::Handle(3),
    ] {
        assert_eq!(
            pick(target.clone(), Some(2), Some(2), &windows),
            no_target(Some(2), Unsittable::Missing, &[2])
        );
        assert_eq!(
            pick(target, Some(1), Some(2), &windows),
            no_target(None, Unsittable::Missing, &[])
        );
    }
}

#[test]
fn named_window_may_belong_to_areka_or_the_shell() {
    let shell = WindowFacts {
        exe: Some("explorer.exe".to_owned()),
        class: "Progman".to_owned(),
        ..titled(2, "memo")
    };
    for window in [own(titled(2, "memo")), shell] {
        let windows = [window];
        assert_eq!(
            by_title("memo", &windows),
            sits(2, TargetReason::Title, &[2])
        );
        assert_eq!(
            pick(OsuwariTarget::Handle(2), None, None, &windows),
            sits(2, TargetReason::Handle, &[2])
        );
    }
}

#[test]
fn window_that_leads_back_is_watched_unless_it_is_mine() {
    let mut links = owners(&[ME, b(0)]);
    links.sit(b(0), Some(WindowId(1)));
    let windows = [own(app(WindowId(1))), own(app(WindowId(2)))];
    let handle = |number| pick_linked(OsuwariTarget::Handle(number), None, None, &windows, &links);
    assert_eq!(handle(1), no_target(None, Unsittable::LoopsBack, &[]));
    assert_eq!(handle(2), no_target(None, Unsittable::LoopsBack, &[2]));
}

#[test]
fn fix_neither_searches_nor_watches() {
    assert_eq!(
        pick(OsuwariTarget::Fix, Some(2), Some(2), &[app(WindowId(2))]),
        no_target(Some(2), Unsittable::Missing, &[])
    );
}

#[test]
fn debug_output_of_a_pick_has_no_title() {
    let pick = by_title("memo", &[titled(2, "secret memo")]);
    assert_eq!(pick.target.map(|target| target.id), Some(WindowId(2)));
    let shown = format!("{pick:?}");
    assert!(!shown.contains("memo"), "{shown}");
}
