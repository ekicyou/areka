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
fn clear_picture_has_one_faint_pixel_and_is_otherwise_transparent() {
    let bytes = clear_picture(3, 2);
    assert_eq!(bytes.len(), 3 * 2 * 4);
    assert_eq!(&bytes[..4], &[0, 0, 0, 1]);
    assert!(bytes[4..].iter().all(|b| *b == 0));
}

#[test]
fn clear_picture_of_zero_size_is_empty() {
    assert!(clear_picture(0, 0).is_empty());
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

    pub(super) fn add_seat(world: &mut World, name: &str) -> GhostSeatId {
        let names = GhostSeatNames {
            name: name.to_owned(),
            sakura_name: String::new(),
        };
        GhostSeatIndex::allocate(world, names).0
    }

    pub(super) fn main_window_of_first_seat(world: &mut World) -> Entity {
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

mod answer_and_attributes {
    use super::*;
    use crate::session_tests::events_named;
    use crate::taskbar_button::TaskbarButtonWindow;
    use bevy_ecs::schedule::{Schedule, ScheduleLabel};

    #[derive(Resource, Default)]
    struct FakeCalls {
        attributes: Vec<(usize, ThumbnailAttribute)>,
        handed: Vec<(u32, u32, Vec<u8>)>,
        fail_attribute: Option<ThumbnailAttribute>,
        hand_over_failures: usize,
        invalidated: usize,
        fail_invalidate: usize,
        titles: Vec<String>,
        fail_title: bool,
    }

    fn fail() -> windows_core::Error {
        windows_core::Error::from_hresult(crate::bindings::E_FAIL)
    }

    impl ThumbnailCalls for FakeCalls {
        fn set_attribute(
            &mut self,
            hwnd: WindowHandle,
            attribute: ThumbnailAttribute,
        ) -> windows_core::Result<()> {
            self.attributes.push((hwnd.as_raw() as usize, attribute));
            if self.fail_attribute == Some(attribute) {
                return Err(fail());
            }
            Ok(())
        }

        fn hand_over(
            &mut self,
            _: WindowHandle,
            picture: ThumbnailPicture<'_>,
        ) -> Result<(), HandOverError> {
            self.handed
                .push((picture.width, picture.height, picture.bytes.to_vec()));
            if self.hand_over_failures > 0 {
                self.hand_over_failures -= 1;
                return Err(HandOverError {
                    stage: HandOverStage::HandOver,
                    error: fail(),
                });
            }
            Ok(())
        }

        fn invalidate(&mut self, _: WindowHandle) -> windows_core::Result<()> {
            self.invalidated += 1;
            if self.fail_invalidate > 0 {
                self.fail_invalidate -= 1;
                return Err(fail());
            }
            Ok(())
        }

        fn set_title(&mut self, _: WindowHandle, title: &str) -> windows_core::Result<()> {
            self.titles.push(title.to_owned());
            if self.fail_title {
                return Err(fail());
            }
            Ok(())
        }
    }

    const BUTTON: usize = 0x1000;

    fn handle(raw: usize) -> WindowHandle {
        WindowHandle::from_raw(raw as *mut core::ffi::c_void)
    }

    fn world_with(calls: FakeCalls) -> (World, Entity) {
        let mut world = World::new();
        world.insert_resource(calls);
        world.init_resource::<ThumbnailWatch>();
        let button = world.spawn((TaskbarButtonWindow, handle(BUTTON))).id();
        (world, button)
    }

    #[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
    struct Tick;

    fn attribute_schedule() -> Schedule {
        let mut schedule = Schedule::new(Tick);
        schedule.add_systems(on_thumbnail_window_created::<FakeCalls>);
        schedule
    }

    const ALL: [ThumbnailAttribute; 3] = [
        ThumbnailAttribute::ForceIconicRepresentation,
        ThumbnailAttribute::HasIconicBitmap,
        ThumbnailAttribute::DisallowPeek,
    ];

    #[test]
    fn the_created_button_gets_three_attributes_once_and_only_it() {
        let (mut world, _) = world_with(FakeCalls::default());
        world.spawn(handle(0x2000));
        let mut schedule = attribute_schedule();
        schedule.run(&mut world);
        schedule.run(&mut world);
        let set = &world.resource::<FakeCalls>().attributes;
        assert_eq!(*set, ALL.map(|a| (BUTTON, a)));
        assert!(world.resource::<ThumbnailWatch>().reselect);
    }

    #[test]
    fn one_failed_attribute_does_not_stop_the_rest() {
        let (mut world, _) = world_with(FakeCalls {
            fail_attribute: Some(ThumbnailAttribute::ForceIconicRepresentation),
            ..Default::default()
        });
        attribute_schedule().run(&mut world);
        assert_eq!(
            world.resource::<FakeCalls>().attributes,
            ALL.map(|a| (BUTTON, a))
        );
        assert!(world.resource::<ThumbnailWatch>().reselect);
    }

    #[test]
    fn the_watch_starts_as_requested() {
        let watch = ThumbnailWatch::default();
        assert!(watch.requested_since_invalidate);
        assert!(!watch.reselect);
    }

    #[test]
    fn no_ghost_hands_a_clear_picture_of_the_limit() {
        let (mut world, button) = world_with(FakeCalls::default());
        answer_thumbnail::<FakeCalls>(&mut world, button, 3, 2);
        assert_eq!(
            world.resource::<FakeCalls>().handed,
            [(3, 2, clear_picture(3, 2))]
        );
    }

    #[test]
    fn a_zero_limit_hands_nothing() {
        let (mut world, button) = world_with(FakeCalls::default());
        answer_thumbnail::<FakeCalls>(&mut world, button, 0, 2);
        answer_thumbnail::<FakeCalls>(&mut world, button, 3, 0);
        assert!(world.resource::<FakeCalls>().handed.is_empty());
    }

    /// 途中で戻る道でも、送った知らせを受け手へ渡してから戻る。
    #[test]
    fn the_request_drains_the_notices_before_returning() {
        use areka_interface::layer_notice::{LayerNotice, tell, unsettled};

        let (mut world, _) = world_with(FakeCalls::default());
        crate::menu::register_notices(&mut world);
        let bare = world.spawn(TaskbarButtonWindow).id();
        tell(
            &world,
            LayerNotice::SeatSteady {
                seat: areka_placement::seat::GhostSeatId::FIRST,
            },
        );
        assert!(unsettled(&world).is_some());

        answer_thumbnail::<FakeCalls>(&mut world, bare, 3, 2);

        assert_eq!(unsettled(&world), None);
    }

    #[test]
    fn a_window_without_a_handle_hands_nothing() {
        let (mut world, _) = world_with(FakeCalls::default());
        let bare = world.spawn(TaskbarButtonWindow).id();
        answer_thumbnail::<FakeCalls>(&mut world, bare, 3, 2);
        assert!(world.resource::<FakeCalls>().handed.is_empty());
    }

    #[test]
    fn after_first_exit_a_clear_picture_is_handed() {
        let (mut world, button) = world_with(FakeCalls::default());
        world.insert_resource(areka_interface::exit::FirstExit(
            areka_interface::exit::ExitOrigin::Escape,
        ));
        let ((), events) =
            log_capture_kit::capture(|| answer_thumbnail::<FakeCalls>(&mut world, button, 4, 4));
        assert_eq!(
            world.resource::<FakeCalls>().handed,
            [(4, 4, clear_picture(4, 4))]
        );
        let reasons: Vec<_> = events_named(&events, "taskbar_thumbnail_handed")
            .into_iter()
            .map(|e| e.field_str("reason"))
            .collect();
        assert_eq!(reasons, [Some("exiting")]);
    }

    #[test]
    fn missing_resources_hand_nothing_and_leave_an_error() {
        let (mut world, button) = world_with(FakeCalls::default());
        world.remove_resource::<ThumbnailWatch>();
        let ((), events) =
            log_capture_kit::capture(|| answer_thumbnail::<FakeCalls>(&mut world, button, 3, 2));
        assert!(world.resource::<FakeCalls>().handed.is_empty());

        let mut world = World::new();
        world.init_resource::<ThumbnailWatch>();
        let button = world.spawn((TaskbarButtonWindow, handle(BUTTON))).id();
        let ((), more) =
            log_capture_kit::capture(|| answer_thumbnail::<FakeCalls>(&mut world, button, 3, 2));

        let errors = events_named(&events, "taskbar_thumbnail_failed")
            .into_iter()
            .chain(events_named(&more, "taskbar_thumbnail_failed"))
            .filter(|e| {
                e.level == tracing::Level::ERROR && e.field_str("stage") == Some("resource")
            })
            .count();
        assert_eq!(errors, 2);
    }

    #[test]
    fn answering_marks_the_request() {
        let (mut world, button) = world_with(FakeCalls::default());
        world
            .resource_mut::<ThumbnailWatch>()
            .requested_since_invalidate = false;
        answer_thumbnail::<FakeCalls>(&mut world, button, 3, 2);
        assert!(
            world
                .resource::<ThumbnailWatch>()
                .requested_since_invalidate
        );
    }

    #[test]
    fn a_drawn_picture_that_fails_is_replaced_by_a_clear_one_once() {
        let mut calls = FakeCalls {
            hand_over_failures: 5,
            ..Default::default()
        };
        let drawn = [9u8; 2 * 4];
        let picture = ThumbnailPicture {
            width: 2,
            height: 1,
            bytes: &drawn,
        };
        deliver(&mut calls, handle(BUTTON), (3, 2), None, Ok(picture));
        let mut centered = vec![0u8; 3 * 2 * 4];
        centered[..2 * 4].copy_from_slice(&drawn);
        assert_eq!(
            calls.handed,
            [(3, 2, centered), (3, 2, clear_picture(3, 2))]
        );
    }

    /// 描いた絵は上限の大きさの透けた絵の中央に置いて渡す（DWM が上限の箱へ引き伸ばさないように）。
    #[test]
    fn a_drawn_picture_is_handed_centered_in_the_limit() {
        let mut calls = FakeCalls::default();
        let drawn = [9u8; 2 * 4];
        let picture = ThumbnailPicture {
            width: 2,
            height: 1,
            bytes: &drawn,
        };
        deliver(&mut calls, handle(BUTTON), (4, 3), None, Ok(picture));
        let mut want = vec![0u8; 4 * 3 * 4];
        want[(4 + 1) * 4..(4 + 3) * 4].copy_from_slice(&drawn);
        assert_eq!(calls.handed, [(4, 3, want)]);
    }

    /// 中央に置いた絵が全部透けていても、α が全部 0 の絵（DWM が黒い四角で出す）にはしない。
    #[test]
    fn a_fully_transparent_drawn_picture_keeps_one_faint_pixel() {
        let mut calls = FakeCalls::default();
        let drawn = [0u8; 3 * 2 * 4];
        let picture = ThumbnailPicture {
            width: 3,
            height: 2,
            bytes: &drawn,
        };
        deliver(&mut calls, handle(BUTTON), (3, 2), None, Ok(picture));
        assert_eq!(calls.handed, [(3, 2, clear_picture(3, 2))]);
    }

    #[test]
    fn a_clear_picture_that_fails_is_not_retried() {
        let mut calls = FakeCalls {
            hand_over_failures: 5,
            ..Default::default()
        };
        deliver(&mut calls, handle(BUTTON), (3, 2), None, Err("no_ghost"));
        assert_eq!(calls.handed.len(), 1);
    }

    #[test]
    fn a_picture_change_queues_its_window() {
        let (mut world, _) = world_with(FakeCalls::default());
        add_observers(&mut world);
        let window = world.spawn_empty().id();
        world.trigger(areka_emo_present::presenter::ShownPictureChanged { window });
        assert_eq!(world.resource::<ThumbnailWatch>().changed_windows, [window]);
    }

    #[test]
    fn setting_seat_names_raises_reselect() {
        let (mut world, _) = world_with(FakeCalls::default());
        add_observers(&mut world);
        super::ghost_choice::add_seat(&mut world, "A");
        assert!(world.resource::<ThumbnailWatch>().reselect);
    }

    #[test]
    fn three_changes_of_the_main_window_in_one_tick_invalidate_once() {
        let (mut world, _) = world_with(FakeCalls::default());
        add_observers(&mut world);
        super::ghost_choice::add_seat(&mut world, "A");
        let window = super::ghost_choice::main_window_of_first_seat(&mut world);
        world.resource_mut::<ThumbnailWatch>().reselect = false;
        for _ in 0..3 {
            world.trigger(areka_emo_present::presenter::ShownPictureChanged { window });
        }
        sync_thumbnail::<FakeCalls>(&mut world);
        let calls = world.resource::<FakeCalls>();
        assert_eq!(calls.invalidated, 1);
        assert!(calls.handed.is_empty());
        let watch = world.resource::<ThumbnailWatch>();
        assert!(watch.changed_windows.is_empty());
        assert!(!watch.requested_since_invalidate);
    }

    use areka_placement::seat::{GhostSeatIndex, forget_seat};

    struct Settled {
        world: World,
        button: Entity,
        first: GhostSeatId,
        window: Entity,
    }

    fn settled() -> Settled {
        let (mut world, button) = world_with(FakeCalls::default());
        add_observers(&mut world);
        let first = super::ghost_choice::add_seat(&mut world, "A");
        super::ghost_choice::add_seat(&mut world, "B");
        let window = super::ghost_choice::main_window_of_first_seat(&mut world);
        sync_thumbnail::<FakeCalls>(&mut world);
        let calls = world.resource_mut::<FakeCalls>().into_inner();
        calls.invalidated = 0;
        calls.titles.clear();
        Settled {
            world,
            button,
            first,
            window,
        }
    }

    impl Settled {
        fn sync(&mut self) {
            sync_thumbnail::<FakeCalls>(&mut self.world);
        }

        fn change(&mut self, window: Entity) {
            self.world
                .trigger(areka_emo_present::presenter::ShownPictureChanged { window });
        }

        fn ask(&mut self) {
            answer_thumbnail::<FakeCalls>(&mut self.world, self.button, 3, 2);
        }

        fn rename(&mut self, seat: GhostSeatId, name: &str) {
            let entity = self
                .world
                .resource::<GhostSeatIndex>()
                .entity(seat)
                .expect("席がある");
            self.world.entity_mut(entity).insert(GhostSeatNames {
                name: name.to_owned(),
                sakura_name: String::new(),
            });
        }

        fn calls(&self) -> &FakeCalls {
            self.world.resource::<FakeCalls>()
        }
    }

    #[test]
    fn removing_the_first_seat_writes_the_next_seats_name() {
        let mut s = settled();
        s.ask();
        let handed = s.calls().handed.len();
        forget_seat(&mut s.world, s.first);
        s.sync();
        assert_eq!(s.calls().titles, ["B"]);
        assert_eq!(s.calls().invalidated, 1);
        assert_eq!(s.calls().handed.len(), handed);
    }

    #[test]
    fn hiding_the_main_window_invalidates_without_a_title() {
        let mut s = settled();
        s.ask();
        s.world.entity_mut(s.window).insert(WindowHidden);
        s.sync();
        assert!(s.calls().titles.is_empty());
        assert_eq!(s.calls().invalidated, 1);
    }

    #[test]
    fn renaming_writes_the_title_once_and_the_same_name_is_not_rewritten() {
        let mut s = settled();
        s.rename(s.first, "A2");
        s.sync();
        assert_eq!(s.calls().titles, ["A2"]);
        s.rename(s.first, "A2");
        s.sync();
        assert_eq!(s.calls().titles, ["A2"]);
    }

    #[test]
    fn changes_of_other_windows_do_not_invalidate() {
        let mut s = settled();
        s.ask();
        let other = s.world.spawn_empty().id();
        s.change(other);
        s.change(other);
        s.sync();
        assert_eq!(s.calls().invalidated, 0);
        assert!(s.calls().titles.is_empty());
        assert!(
            s.world
                .resource::<ThumbnailWatch>()
                .changed_windows
                .is_empty()
        );
    }

    #[test]
    fn a_tick_without_a_mark_calls_nothing() {
        let mut s = settled();
        s.ask();
        s.sync();
        let calls = s.calls();
        assert_eq!(calls.invalidated, 0);
        assert!(calls.titles.is_empty());
    }

    #[test]
    fn no_invalidation_until_the_next_request() {
        let mut s = settled();
        s.change(s.window);
        s.sync();
        assert_eq!(s.calls().invalidated, 0);

        s.ask();
        s.change(s.window);
        s.sync();
        assert_eq!(s.calls().invalidated, 1);

        s.change(s.window);
        s.sync();
        assert_eq!(s.calls().invalidated, 1);
    }

    #[test]
    fn a_failed_invalidation_is_called_again_on_the_next_change() {
        let mut s = settled();
        s.world.resource_mut::<FakeCalls>().fail_invalidate = 1;
        s.ask();
        s.change(s.window);
        s.sync();
        assert_eq!(s.calls().invalidated, 1);
        s.change(s.window);
        s.sync();
        assert_eq!(s.calls().invalidated, 2);
        s.change(s.window);
        s.sync();
        assert_eq!(s.calls().invalidated, 2);
    }

    #[test]
    fn a_failed_title_is_written_again_at_the_next_reselect() {
        let mut s = settled();
        s.world.resource_mut::<FakeCalls>().fail_title = true;
        s.rename(s.first, "A2");
        s.sync();
        assert_eq!(s.calls().titles, ["A2"]);
        assert_eq!(
            s.world.resource::<ThumbnailWatch>().title.as_deref(),
            Some("A")
        );

        s.world.resource_mut::<FakeCalls>().fail_title = false;
        s.rename(s.first, "A2");
        s.sync();
        assert_eq!(s.calls().titles, ["A2", "A2"]);
        assert_eq!(
            s.world.resource::<ThumbnailWatch>().title.as_deref(),
            Some("A2")
        );
    }

    #[test]
    fn without_the_button_window_nothing_is_called() {
        let mut s = settled();
        s.ask();
        s.world.despawn(s.button);
        s.rename(s.first, "A2");
        s.change(s.window);
        s.sync();
        assert_eq!(s.calls().invalidated, 0);
        assert!(s.calls().titles.is_empty());
    }

    #[test]
    fn after_first_exit_nothing_is_called() {
        let mut s = settled();
        s.ask();
        s.world.insert_resource(areka_interface::exit::FirstExit(
            areka_interface::exit::ExitOrigin::Escape,
        ));
        s.rename(s.first, "A2");
        s.change(s.window);
        s.sync();
        assert_eq!(s.calls().invalidated, 0);
        assert!(s.calls().titles.is_empty());
    }
}
