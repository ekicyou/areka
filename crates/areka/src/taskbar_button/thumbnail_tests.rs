use super::*;

fn facts(exiting: bool, ghost: bool, window: bool, wiring: WiringFacts) -> PictureFacts {
    PictureFacts {
        exiting,
        ghost,
        main_window: window,
        wiring,
    }
}

fn shown() -> WiringFacts {
    WiringFacts::Attached {
        target_visible: Some(true),
    }
}

#[test]
fn title_is_the_name_as_is() {
    assert_eq!(thumbnail_title("ぱすたさん"), "ぱすたさん");
}

#[test]
fn title_has_no_prefix() {
    assert!(!thumbnail_title("emo2").contains("areka"));
}

#[test]
fn title_drops_newline_and_tab() {
    assert_eq!(thumbnail_title("a\nb\tc\r"), "abc");
}

#[test]
fn title_of_only_control_chars_is_areka() {
    assert_eq!(thumbnail_title("\n\t\u{7}"), "areka");
}

#[test]
fn title_of_empty_is_areka() {
    assert_eq!(thumbnail_title(""), "areka");
}

#[test]
fn exiting_wins_over_everything() {
    assert_eq!(
        decide_picture(&facts(true, true, true, shown())),
        PictureDecision::Empty(EmptyReason::Exiting)
    );
    assert_eq!(
        decide_picture(&facts(true, false, false, WiringFacts::Missing)),
        PictureDecision::Empty(EmptyReason::Exiting)
    );
}

#[test]
fn no_ghost() {
    assert_eq!(
        decide_picture(&facts(false, false, false, WiringFacts::Missing)),
        PictureDecision::Empty(EmptyReason::NoGhost)
    );
}

#[test]
fn no_window() {
    assert_eq!(
        decide_picture(&facts(false, true, false, WiringFacts::Missing)),
        PictureDecision::Empty(EmptyReason::NoWindow)
    );
}

#[test]
fn no_wiring() {
    assert_eq!(
        decide_picture(&facts(false, true, true, WiringFacts::Missing)),
        PictureDecision::Empty(EmptyReason::NoWiring)
    );
}

#[test]
fn not_attached() {
    assert_eq!(
        decide_picture(&facts(false, true, true, WiringFacts::NotAttached)),
        PictureDecision::Empty(EmptyReason::NotAttached)
    );
}

#[test]
fn hidden_unless_target_is_visible() {
    for visible in [Some(false), None] {
        assert_eq!(
            decide_picture(&facts(
                false,
                true,
                true,
                WiringFacts::Attached {
                    target_visible: visible
                }
            )),
            PictureDecision::Empty(EmptyReason::Hidden)
        );
    }
}

#[test]
fn draws_when_everything_is_ready() {
    assert_eq!(
        decide_picture(&facts(false, true, true, shown())),
        PictureDecision::Draw
    );
}

#[test]
fn reasons_have_distinct_log_names() {
    let all = [
        EmptyReason::Exiting,
        EmptyReason::NoGhost,
        EmptyReason::NoWindow,
        EmptyReason::NoWiring,
        EmptyReason::NotAttached,
        EmptyReason::Hidden,
        EmptyReason::NotShownYet,
    ];
    let mut names: Vec<_> = all.iter().map(|r| r.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), all.len());
}

mod ghost_choice {
    use super::*;
    use areka_placement::follow::OffsetBase;
    use areka_placement::resolver::{Anchor, PointPx, ScopePlacement, SizePx};
    use areka_placement::seat::GhostSeatIndex;
    use areka_placement::source::GhostTitles;

    fn add_seat(world: &mut World, name: &str) -> GhostSeatId {
        let names = GhostSeatNames {
            name: name.to_owned(),
            sakura_name: String::new(),
        };
        GhostSeatIndex::allocate(world, names).0
    }

    fn main_window_of_first_seat(world: &mut World) -> Entity {
        let placement = ScopePlacement {
            scope: 0,
            char_pos: PointPx { x: 0, y: 0 },
            char_size: SizePx { w: 100, h: 100 },
            balloon_pos: PointPx { x: 0, y: 0 },
            balloon_size: SizePx { w: 50, h: 50 },
            balloon_offset: PointPx { x: 0, y: 0 },
            balloon_offset_base: OffsetBase::unpinned(PointPx { x: 0, y: 0 }),
            balloon_limit: true,
            anchor: Anchor::Bottom,
            balloon_keyword_base: None,
        };
        areka_placement::test_support::spawn_first_seat_windows(
            world,
            &[placement],
            &GhostTitles::from_scope_titles([(0, "s".to_string())]),
        )
        .char_window(0)
        .expect("スコープ 0 のキャラ窓")
    }

    #[test]
    fn no_seat_gives_none() {
        assert!(thumbnail_ghost(&World::new()).is_none());
    }

    #[test]
    fn one_seat_is_chosen_without_a_window() {
        let mut world = World::new();
        let seat = add_seat(&mut world, "A");
        let ghost = thumbnail_ghost(&world).expect("席がある");
        assert_eq!(ghost.seat, seat);
        assert_eq!(ghost.name, "A");
        assert_eq!(ghost.main_window, None);
    }

    #[test]
    fn two_seats_choose_the_first_to_boot() {
        let mut world = World::new();
        let first = add_seat(&mut world, "A");
        add_seat(&mut world, "B");
        let ghost = thumbnail_ghost(&world).expect("席がある");
        assert_eq!(ghost.seat, first);
        assert_eq!(ghost.name, "A");
    }

    #[test]
    fn shown_main_window_is_carried() {
        let mut world = World::new();
        add_seat(&mut world, "A");
        let window = main_window_of_first_seat(&mut world);
        let ghost = thumbnail_ghost(&world).expect("席がある");
        assert_eq!(ghost.main_window, Some(window));
    }

    #[test]
    fn hidden_main_window_gives_none() {
        let mut world = World::new();
        add_seat(&mut world, "A");
        add_seat(&mut world, "B");
        let window = main_window_of_first_seat(&mut world);
        world.entity_mut(window).insert(WindowHidden);
        assert!(thumbnail_ghost(&world).is_none());
    }
}

#[test]
fn hand_over_refuses_bytes_that_do_not_fill_the_picture() {
    let hwnd = WindowHandle::from_raw(std::ptr::null_mut());
    for bytes in [&[0u8; 15][..], &[0u8; 17][..]] {
        let picture = ThumbnailPicture {
            width: 2,
            height: 2,
            bytes,
        };
        let err = Win32Thumbnail
            .hand_over(hwnd, picture)
            .expect_err("長さの合わない絵は渡さない");
        assert_eq!(err.stage, HandOverStage::Bitmap);
    }
}

#[test]
fn hand_over_stage_names_for_the_record() {
    assert_eq!(HandOverStage::Bitmap.as_str(), "bitmap");
    assert_eq!(HandOverStage::HandOver.as_str(), "hand_over");
}
