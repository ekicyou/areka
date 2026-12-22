//! 座れる窓の見分け（[`super::unsittable`]・[`super::sittable_in`]）と、自分に戻る相手のたどりの檻。

use wintf::ecs::RectI;
use wintf::ecs::window::{WindowFacts, WindowId, WindowView};

use super::osuwari_target::SHELL_CLASSES;
use super::{
    RectPx, SeatLinks, SeatScope, SeatTarget, Unsittable, needs_exe, sittable_in, unsittable,
};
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
