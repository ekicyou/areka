//! 拡大率の処理を待つ間に届いた操作が、待ちの後に届いたのと同じ位置になることの決定論テスト。
//!
//! 100% でキャラクターの幅 400・バルーン 300×200。150% へ移ると幅 600 と 450×300 になる。

use areka_placement::dpi_sync::DpiSyncHold;
use areka_placement::reset_balloon_pos::BalloonResetTrigger;
use areka_placement::scope_add::remove_scope_windows;
use areka_placement::script_balloon::ScriptAlign::{Bottom, Center, Left, None as Auto, Right};
use areka_placement::seat::GhostSeatId;

use super::GhostWindowKind::{self, Balloon, Char};
use super::balloon_rescale_test_support::{PlacedBy, RescaleSeat};

pub(super) const SHIFT: (i32, i32) = (10, 7);

pub(super) type Op = fn(&mut RescaleSeat);

pub(super) const SCRIPT_OPS: [(&str, Op); 5] = [
    ("ずらし", |s| s.set_offset((-30, 20))),
    ("右", |s| s.align(Right, true)),
    ("center", |s| s.align(Center, true)),
    ("向きの次にずらし", |s| {
        s.align(Bottom, true);
        s.set_offset((8, -6));
    }),
    ("右の次に左", |s| {
        s.align(Right, true);
        s.align(Left, true);
    }),
];

pub(super) const RESET_OPS: [(&str, Op); 6] = [
    ("台本の初期化", |s| {
        s.reset_by(BalloonResetTrigger::Script)
    }),
    ("メニューの初期化", |s| {
        s.reset_by(BalloonResetTrigger::Menu)
    }),
    ("近道の初期化", |s| {
        s.reset_by(BalloonResetTrigger::Shortcut)
    }),
    ("右の次に初期化", |s| {
        s.align(Right, true);
        s.reset();
    }),
    ("初期化の次に center", |s| {
        s.reset();
        s.align(Center, true);
    }),
    ("初期化の次にずらし", |s| {
        s.reset();
        s.set_offset((8, -6));
    }),
];

pub(super) const FACE_OPS: [(&str, Op); 8] = [
    ("数の面", |s| s.face(Some("20"), Some(-10))),
    ("center の面", |s| s.face(Some("center"), Some(-10))),
    ("面を替えて戻す", |s| {
        s.face(Some("20"), Some(-10));
        s.face(None, None);
    }),
    ("面を 3 つ", |s| {
        s.face(Some("20"), Some(-10));
        s.face(Some("bottom"), None);
        s.face(Some("-8"), Some(4));
    }),
    ("右の次に面", |s| {
        s.align(Right, true);
        s.face(Some("20"), Some(-10));
    }),
    ("面の次にずらし", |s| {
        s.face(Some("20"), Some(-10));
        s.set_offset((8, -6));
    }),
    ("初期化の次に面", |s| {
        s.reset();
        s.face(Some("20"), Some(-10));
    }),
    ("面の次に初期化", |s| {
        s.face(Some("20"), Some(-10));
        s.reset();
    }),
];

pub(super) const RIGHT_SHELL: &[(&str, &str)] = &[
    ("sakura.balloon.alignment", "right"),
    ("sakura.balloon.offsetx", "30"),
    ("sakura.balloon.offsety", "40"),
];
pub(super) const AUTO_SHELL: &[(&str, &str)] = &[("sakura.balloon.alignment", "none")];
const TOP_SHELL: &[(&str, &str)] = &[
    ("seriko.alignmenttodesktop", "top"),
    ("sakura.balloon.offsety", "12"),
];
/// 資産づくりが読んだ、記憶のずらし。
pub(super) const SAVED: Option<(i32, i32)> = Some((-290, 7));

pub(super) const SHELL_OPS: [(&str, Op); 14] = [
    ("右のシェル", |s| s.switch_shell(RIGHT_SHELL, None)),
    ("右のシェルと記憶", |s| {
        s.switch_shell(RIGHT_SHELL, SAVED)
    }),
    ("自動のシェル", |s| s.switch_shell(AUTO_SHELL, None)),
    ("自動のシェルと記憶", |s| {
        s.switch_shell(AUTO_SHELL, SAVED)
    }),
    ("上に付くシェル", |s| s.switch_shell(TOP_SHELL, None)),
    ("上に付くシェルと記憶", |s| {
        s.switch_shell(TOP_SHELL, SAVED)
    }),
    ("シェルを 2 回", |s| {
        s.switch_shell(TOP_SHELL, SAVED);
        s.switch_shell(RIGHT_SHELL, None);
    }),
    ("center の次にシェル", |s| {
        s.align(Center, true);
        s.switch_shell(RIGHT_SHELL, SAVED);
    }),
    ("シェルの次に右とずらし", |s| {
        s.switch_shell(TOP_SHELL, SAVED);
        s.align(Right, true);
        s.set_offset((8, -6));
    }),
    ("面の次にシェル", |s| {
        s.face(Some("20"), Some(-10));
        s.switch_shell(RIGHT_SHELL, None);
    }),
    ("面の次にシェルと記憶", |s| {
        s.face(Some("center"), Some(-10));
        s.switch_shell(RIGHT_SHELL, SAVED);
    }),
    ("シェルの次に面", |s| {
        s.switch_shell(RIGHT_SHELL, None);
        s.face(Some("20"), Some(-10));
    }),
    ("記憶のシェルの次に面", |s| {
        s.switch_shell(RIGHT_SHELL, SAVED);
        s.face(Some("center"), Some(-10));
    }),
    ("記憶のシェルの次に初期化", |s| {
        s.switch_shell(RIGHT_SHELL, SAVED);
        s.reset();
    }),
];

/// 待ちの作り方（最初のフレームで先に進む窓と、札で待つ窓。どちらも空なら、相が拡大率の変わりを見る前）。
pub(super) const WAITS: [(&[GhostWindowKind], &[GhostWindowKind]); 4] = [
    (&[], &[]),
    (&[], &[Char, Balloon]),
    (&[Char], &[Balloon]),
    (&[Balloon], &[Char]),
];

/// 150% へ移る途中で待っている席。`finish` で待ちが終わる。
pub(super) fn waiting(
    by: PlacedBy,
    moved: bool,
    (first, held): (&[GhostWindowKind], &[GhostWindowKind]),
) -> RescaleSeat {
    let mut s = RescaleSeat::new(Left, by);
    if moved {
        s.user_moves(SHIFT);
    }
    s.set_dpi(&[Char, Balloon], 144);
    if !held.is_empty() {
        s.run_frame(&[first, held].concat(), held);
    }
    s
}

pub(super) fn finish(s: &mut RescaleSeat, (first, held): (&[GhostWindowKind], &[GhostWindowKind])) {
    let rest: Vec<_> = [Char, Balloon]
        .into_iter()
        .filter(|kind| held.contains(kind) || !first.contains(kind))
        .collect();
    s.run_frame(&rest, &[]);
}

fn assert_same_as_after_the_wait(ops: &[(&str, Op)]) {
    for by in [PlacedBy::Script, PlacedBy::Descript] {
        for moved in [false, true] {
            for wait in WAITS {
                for (name, op) in ops {
                    let case = format!("{by:?} 動かした {moved} {wait:?} {name}");
                    let mut after = waiting(by, moved, wait);
                    finish(&mut after, wait);
                    op(&mut after);

                    let mut during = waiting(by, moved, wait);
                    let before = during.offset();
                    op(&mut during);
                    assert_eq!(during.offset(), before, "{case}: 待ちの間は動かない");
                    finish(&mut during, wait);

                    assert_eq!(during.offset(), after.offset(), "{case}");
                    assert_eq!(during.shown_offset(), after.shown_offset(), "{case}: 窓");
                }
            }
        }
    }
}

#[test]
fn script_commands_during_the_wait_end_where_they_would_after_it() {
    assert_same_as_after_the_wait(&SCRIPT_OPS);
}

#[test]
fn resets_during_the_wait_end_where_they_would_after_it() {
    assert_same_as_after_the_wait(&RESET_OPS);
}

#[test]
fn face_changes_during_the_wait_end_where_they_would_after_it() {
    assert_same_as_after_the_wait(&FACE_OPS);
}

#[test]
fn a_face_change_during_the_wait_is_placed_by_the_new_sizes() {
    for by in [PlacedBy::Script, PlacedBy::Descript] {
        for (moved, want) in [(false, (-450 + 30, -15)), (true, (-435, 11))] {
            for wait in WAITS {
                let mut s = waiting(by, moved, wait);
                s.face(Some("20"), Some(-10));
                finish(&mut s, wait);
                assert_eq!(s.offset(), want, "{by:?} 動かした {moved} {wait:?}");
                assert_eq!(
                    s.shown_offset(),
                    want,
                    "{by:?} 動かした {moved} {wait:?}: 窓"
                );
            }
        }
    }
}

#[test]
fn a_face_of_another_size_during_the_wait_is_placed_by_the_delivered_size() {
    for by in [PlacedBy::Script, PlacedBy::Descript] {
        for moved in [false, true] {
            for wait in WAITS {
                for hidden in [false, true] {
                    let case = format!("{by:?} 動かした {moved} {wait:?} 隠れた {hidden}");
                    let run = |during: bool| {
                        let mut s = waiting(by, moved, wait);
                        if hidden {
                            s.hide(&[Balloon]);
                        }
                        if !during {
                            finish(&mut s, wait);
                            s.land();
                        }
                        // 本番と同じく、絵を出し、面の値を届け、そのフレームの突合で大きさが着く。
                        s.show_face(Balloon, (340, 240));
                        s.face(Some("20"), Some(-10));
                        if during {
                            if !wait.1.is_empty() {
                                s.land();
                            }
                            finish(&mut s, wait);
                        }
                        s.land();
                        assert_eq!(s.size(Balloon), (510, 360), "{case}");
                        (s.offset(), s.shown_offset())
                    };
                    let after = run(false);
                    // 動かしていない descript のバルーンは、面の値が大きさより先に届くと、前の大きさで
                    // 据えたまま動かない（150% で (-420, -15)）。預けた値は、届いた大きさで据える。
                    let want = if by == PlacedBy::Descript && !moved {
                        assert_eq!(after, ((-420, -15), (-420, -15)), "{case}");
                        ((-480, -15), (-480, -15))
                    } else {
                        after
                    };
                    assert_eq!(run(true), want, "{case}");
                }
            }
        }
    }
}

#[test]
fn a_reset_during_the_wait_is_placed_by_the_new_sizes() {
    for moved in [false, true] {
        for wait in WAITS {
            let mut s = waiting(PlacedBy::Descript, moved, wait);
            s.reset();
            finish(&mut s, wait);
            assert_eq!(s.offset(), (-450, 0), "動かした {moved} {wait:?}");
            assert_eq!(s.shown_offset(), (-450, 0), "動かした {moved} {wait:?}: 窓");
        }
    }
}

#[test]
fn a_command_during_the_wait_is_placed_by_the_new_sizes() {
    for by in [PlacedBy::Script, PlacedBy::Descript] {
        for wait in WAITS {
            let mut s = waiting(by, true, wait);
            s.align(Right, true);
            finish(&mut s, wait);
            assert_eq!(s.offset(), (600 + 15, 11), "{by:?} {wait:?}");
        }
    }
}

#[test]
fn a_command_kept_before_the_first_show_still_settles_at_the_landing() {
    for landing in [vec![(Char, (420, 400)), (Balloon, (340, 200))], vec![]] {
        let run = |kept: bool| {
            let mut s = RescaleSeat::restored_before_first_show(Left, SHIFT);
            s.set_dpi(&[Char, Balloon], 144);
            if kept {
                s.align(Right, false);
            }
            s.run_frame(&[Char, Balloon], &[]);
            if !kept {
                s.align(Right, false);
            }
            assert!(s.is_unsettled(), "着地の前");
            s.first_show(&landing)
        };
        assert_eq!(run(true), run(false), "{landing:?}");
    }
}

#[test]
fn commands_are_applied_after_the_waiting_windows_of_another_scope_are_removed() {
    let mut s = RescaleSeat::new(Auto, PlacedBy::Script);
    s.harness.set_monitor_sources_for_dpi(96);
    s.harness.set_scope_dpi(1, 144);
    s.harness.run_dpi_phase(&mut s.fake);
    let held = s.harness.char_window(1);
    assert!(
        s.harness.world.get::<DpiSyncHold>(held).is_some(),
        "前提: スコープ 1 が札で待つ"
    );

    let standard = s.offset();
    s.set_offset((-30, 20));
    assert_eq!(s.offset(), standard, "前提: スコープ 1 を待つ");

    let world = &mut s.harness.world;
    assert!(remove_scope_windows(world, GhostSeatId::FIRST, 1));
    s.harness.run_dpi_phase(&mut s.fake);
    assert_eq!(
        s.offset(),
        (standard.0 - 30, standard.1 + 20),
        "次の相で当たる"
    );

    s.set_offset((8, -6));
    assert_eq!(
        s.offset(),
        (standard.0 + 8, standard.1 - 6),
        "続く命令はその場で当たる"
    );
}

/// 面の値が `x` のバルーンを、台本のずらしだけ（向きは面の値のまま）か descript で置いた席。
pub(super) fn placed_by_face(by: PlacedBy, x: Option<&str>, moved: bool) -> RescaleSeat {
    let mut s = RescaleSeat::new(Left, PlacedBy::Descript);
    s.face(x, None);
    if by == PlacedBy::Script {
        s.set_offset((0, 0));
    }
    if moved {
        s.user_moves(SHIFT);
    }
    s
}

pub(super) const FACES: [Option<&str>; 4] = [None, Some("40"), Some("center"), Some("bottom")];

/// 待ちの作り方と、待ちの終わらせ方。最後の 1 つは、バルーンの窓だけの拡大率が変わる。
pub(super) const BALLOON_SWITCH_WAITS: [(&str, Op, Op); 5] = [
    (
        "相の前",
        |s| s.set_dpi(&[Char, Balloon], 144),
        |s| finish(s, WAITS[0]),
    ),
    (
        "両方が札",
        |s| {
            s.set_dpi(&[Char, Balloon], 144);
            s.run_frame(&[Char, Balloon], &[Char, Balloon]);
        },
        |s| finish(s, WAITS[1]),
    ),
    (
        "バルーンが札",
        |s| {
            s.set_dpi(&[Char, Balloon], 144);
            s.run_frame(&[Char, Balloon], &[Balloon]);
        },
        |s| finish(s, WAITS[2]),
    ),
    (
        "キャラクターが札",
        |s| {
            s.set_dpi(&[Char, Balloon], 144);
            s.run_frame(&[Balloon, Char], &[Char]);
        },
        |s| finish(s, WAITS[3]),
    ),
    (
        "バルーンだけ",
        |s| s.set_dpi(&[Balloon], 144),
        |s| {
            s.run_frame(&[Balloon], &[]);
        },
    ),
];

#[test]
fn balloon_switches_during_the_wait_end_where_they_would_after_it() {
    type Switch = &'static [(u16, Option<&'static str>)];
    let switches: [Switch; 5] = [
        &[(192, None)],
        &[(192, Some("40"))],
        &[(192, Some("center"))],
        &[(192, Some("40")), (144, Some("bottom"))],
        &[(192, Some("40")), (96, Some("center"))],
    ];
    let mut wrong = Vec::new();
    for by in [PlacedBy::Script, PlacedBy::Descript] {
        for from in FACES {
            for moved in [false, true] {
                for (wait, begin, end) in BALLOON_SWITCH_WAITS {
                    for switch in switches {
                        let run = |during: bool| {
                            let mut s = placed_by_face(by, from, moved);
                            begin(&mut s);
                            if !during {
                                end(&mut s);
                            }
                            for &(author_dpi, x) in switch {
                                s.switch_balloon(author_dpi, x);
                            }
                            if during {
                                end(&mut s);
                            }
                            (s.offset(), s.shown_offset())
                        };
                        let (during, after) = (run(true), run(false));
                        if during != after {
                            wrong.push(format!(
                                "{by:?} {from:?} 動かした {moved} {wait} {switch:?}: {during:?} / {after:?}"
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} 件\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_moved_balloon_keeps_its_shift_from_the_old_keyword_through_a_switch_during_the_wait() {
    for (wait, begin, end) in BALLOON_SWITCH_WAITS {
        let mut s = placed_by_face(PlacedBy::Script, Some("center"), true);
        assert_eq!(s.offset(), (50 + 10, -200 + 7), "前提");
        begin(&mut s);
        s.switch_balloon(192, Some("40"));
        end(&mut s);
        let want = if wait == "バルーンだけ" {
            (-25 + 10, -300 + 7)
        } else {
            (75 + 15, -300 + 11)
        };
        assert_eq!(s.offset(), want, "{wait}");
        assert_eq!(s.shown_offset(), want, "{wait}: 窓");
    }
}

#[test]
fn a_switch_to_a_balloon_of_another_size_during_the_wait_keeps_the_shift() {
    for by in [Some("40"), Some("center"), Some("bottom")] {
        for (wait, begin, end) in BALLOON_SWITCH_WAITS {
            let run = |during: bool| {
                let mut s = placed_by_face(PlacedBy::Script, by, true);
                begin(&mut s);
                if !during {
                    end(&mut s);
                }
                // 本番と同じく、絵を替え、材料と面の値を届け、そのフレームの突合で大きさが着く。
                s.show_face(Balloon, (340, 240));
                s.switch_balloon(192, by);
                s.land();
                if during {
                    end(&mut s);
                    s.land();
                }
                assert_eq!(s.size(Balloon), (510, 360), "{by:?} {wait}");
                (s.offset(), s.shown_offset())
            };
            assert_eq!(run(true), run(false), "{by:?} {wait}");
        }
    }
}

#[test]
fn a_switch_before_the_first_show_keeps_the_shift_when_the_sizes_land_during_the_wait() {
    let mut s = RescaleSeat::restored_before_first_show(Left, SHIFT);
    s.face(Some("40"), None);
    s.set_dpi(&[Char, Balloon], 144);
    s.switch_balloon(192, None);
    s.first_show(&[(Char, (400, 400)), (Balloon, (300, 200))]);
    assert!(!s.is_unsettled(), "前提: 待ちの間に着地した");
    s.run_frame(&[Char, Balloon], &[]);
    assert_eq!(s.offset(), (-450 + 60 + 15, 11));
    assert_eq!(s.shown_offset(), s.offset(), "窓");
}

#[test]
fn shell_switches_during_the_wait_end_where_they_would_after_it() {
    assert_same_as_after_the_wait(&SHELL_OPS);
}

#[test]
fn a_shell_switch_during_the_wait_is_placed_by_the_new_sizes() {
    for by in [PlacedBy::Script, PlacedBy::Descript] {
        for moved in [false, true] {
            for wait in WAITS {
                for (saved, want) in [
                    (None, (-450, 12 * 3 / 2)),
                    // 記憶の値は、今の描く倍率の px としてそのまま使う。
                    (SAVED, (-290, 7)),
                ] {
                    let case = format!("{by:?} 動かした {moved} {wait:?} {saved:?}");
                    let mut s = waiting(by, moved, wait);
                    s.switch_shell(TOP_SHELL, saved);
                    finish(&mut s, wait);
                    assert_eq!(s.offset(), want, "{case}");
                    assert_eq!(s.shown_offset(), want, "{case}: 窓");
                }
            }
        }
    }
}

#[test]
fn a_shell_switch_after_a_kept_reset_does_not_bring_the_shift_back() {
    for wait in WAITS {
        let mut s = waiting(PlacedBy::Descript, true, wait);
        s.reset();
        s.switch_shell(TOP_SHELL, SAVED);
        finish(&mut s, wait);
        assert_eq!(s.offset(), (-450, 18), "{wait:?}");
        assert_eq!(s.shown_offset(), (-450, 18), "{wait:?}: 窓");
    }
}

#[test]
fn a_shell_switch_after_a_balloon_switch_in_one_wait_ends_where_it_would_after_it() {
    let mut wrong = Vec::new();
    for by in [PlacedBy::Script, PlacedBy::Descript] {
        for from in FACES {
            for moved in [false, true] {
                for (wait, begin, end) in BALLOON_SWITCH_WAITS {
                    for x in FACES {
                        for (shell, saved) in [
                            (RIGHT_SHELL, None),
                            (RIGHT_SHELL, SAVED),
                            (AUTO_SHELL, SAVED),
                        ] {
                            let run = |during: bool| {
                                let mut s = placed_by_face(by, from, moved);
                                begin(&mut s);
                                if !during {
                                    end(&mut s);
                                }
                                s.switch_balloon(192, x);
                                s.switch_shell(shell, saved);
                                if during {
                                    end(&mut s);
                                }
                                (s.offset(), s.shown_offset())
                            };
                            let (during, after) = (run(true), run(false));
                            if during != after {
                                wrong.push(format!(
                                    "{by:?} {from:?} 動かした {moved} {wait} {x:?} {shell:?} {saved:?}: {during:?} / {after:?}"
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} 件\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_kept_shell_switch_does_not_move_the_balloon_while_only_one_window_has_settled() {
    for by in [PlacedBy::Script, PlacedBy::Descript] {
        for moved in [false, true] {
            for (first, second) in [(Char, Balloon), (Balloon, Char)] {
                let run = |switch: bool| {
                    let mut s = waiting(by, moved, WAITS[0]);
                    if switch {
                        s.switch_shell(RIGHT_SHELL, SAVED);
                    }
                    s.run_frame(&[first, second], &[second])
                };
                assert_eq!(run(true), run(false), "{by:?} 動かした {moved} {first:?}");
            }
        }
    }
}

#[test]
fn a_shell_switch_before_the_first_show_lands_where_it_would_after_the_wait() {
    for saved in [None, SAVED] {
        let run = |during: bool| {
            let mut s = RescaleSeat::restored_before_first_show(Left, SHIFT);
            s.set_dpi(&[Char, Balloon], 144);
            if during {
                s.switch_shell(TOP_SHELL, saved);
            }
            s.run_frame(&[Char, Balloon], &[]);
            if !during {
                s.switch_shell(TOP_SHELL, saved);
            }
            s.first_show(&[(Char, (420, 400)), (Balloon, (340, 200))])
        };
        assert_eq!(run(true), run(false), "{saved:?}");
    }
}

#[test]
fn a_shell_that_forces_the_balloon_scale_during_the_wait_ends_where_it_would_after_it() {
    const SYNCED: &[(&str, &str)] = &[
        ("sakura.balloon.alignment", "right"),
        ("balloon.syncscale", "true"),
    ];
    for by in [PlacedBy::Script, PlacedBy::Descript] {
        for moved in [false, true] {
            for saved in [None, SAVED] {
                for (wait, begin, end) in BALLOON_SWITCH_WAITS {
                    let run = |during: bool| {
                        let mut s = placed_by_face(by, None, moved);
                        s.scale_shell(150);
                        begin(&mut s);
                        if !during {
                            end(&mut s);
                        }
                        s.switch_shell(SYNCED, saved);
                        if during {
                            end(&mut s);
                        }
                        (s.size(Balloon), s.offset(), s.shown_offset())
                    };
                    let after = run(false);
                    assert_eq!(after.0, (675, 450), "前提: 連動で大きさが替わる");
                    assert_eq!(run(true), after, "{by:?} 動かした {moved} {saved:?} {wait}");
                }
            }
        }
    }
}
