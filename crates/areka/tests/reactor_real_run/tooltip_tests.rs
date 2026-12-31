//! ツールチップの測りの読みと答えの決めの純粋な関数の試験（子を起こさない・常時のテストで走る）。

use super::*;

const OPENED_LINE: &str = "DEBUG areka_reactor::reactor_thread::tooltip: [tooltip::on_opened] tooltip opened \
    event=\"reactor_part_opened\" ticket=1 x=-900 y=400 rects=[[-899, 421, -780, 455]] \
    measured=(118, 34) open_ms=12 topmost=true";

#[test]
fn the_opened_line_is_read() {
    assert_eq!(tip_rects(OPENED_LINE), [[-899, 421, -780, 455]]);
    assert_eq!(
        tip_rects("rects=[[1, 2, 3, 4], [-5, 6, 7, 8]] measured=(1, 2)"),
        [[1, 2, 3, 4], [-5, 6, 7, 8]]
    );
    assert_eq!(tip_rects("rects=[] measured=(1, 2)"), [[0; 4]; 0]);
    assert_eq!(tip_rects("no rects"), [[0; 4]; 0]);
    assert_eq!(measured_of(OPENED_LINE), Some((118, 34)));
    assert_eq!(measured_of("measured=(1"), None);
}

#[test]
fn only_the_four_edges_are_counted() {
    let log = "event=\"mouse_event_sent\" id=\"OnMouseEnter\" scope=0\n\
               event=\"mouse_event_sent\" id=\"OnMouseEnterAll\" scope=0\n\
               event=\"mouse_event_sent\" id=\"OnMouseLeave\" scope=0\n\
               event=\"mouse_event_sent\" id=\"OnMouseLeaveAll\" scope=0\n\
               event=\"mouse_event_sent\" id=\"OnMouseHover\" scope=0\n\
               event=\"shiori_request\" method=GET id=OnMouseEnter references=[]\n";
    assert_eq!(edges_in(log), 4);
}

#[test]
fn moves_are_counted_only_in_the_region() {
    let log = "event=\"shiori_request\" method=GET id=OnMouseMove references=[\"1\", \"2\", \"0\", \"0\", \"TooltipProbe\", \"0\"]\n\
               event=\"shiori_request\" method=GET id=OnMouseMove references=[\"1\", \"2\", \"0\", \"0\", \"\", \"0\"]\n\
               event=\"shiori_request\" method=GET id=OnMouseHover references=[\"1\", \"2\", \"0\", \"0\", \"TooltipProbe\", \"0\"]\n";
    assert_eq!(moves_in(log), 1);
}

#[test]
fn round_trips_are_met_only_when_all_twenty_are_quiet_and_moving() {
    let good = Round {
        on_tip: true,
        edges: 0,
        moves: NUDGES,
        same_cursor: true,
    };
    assert_eq!(rounds_answer(2, &[good; 20]), "met");
    assert_eq!(
        rounds_answer(2, &[good; 19]),
        "unmeasured(rounds=19)",
        "one round short"
    );
    assert_eq!(
        rounds_answer(0, &[good; 20]),
        "unmeasured(no_edge_was_ever_logged)"
    );
    for bad in [
        Round { edges: 1, ..good },
        Round { moves: 0, ..good },
        Round {
            moves: NUDGES - 1,
            ..good
        },
        Round {
            same_cursor: false,
            ..good
        },
    ] {
        let mut rounds = [good; 20];
        rounds[7] = bad;
        assert_eq!(rounds_answer(2, &rounds), "not_met", "{bad:?}");
        assert_eq!(rounds_answer(2, &rounds[..8]), "not_met", "{bad:?}");
    }
    let covered = Round {
        on_tip: false,
        ..good
    };
    for covered in [
        covered,
        Round {
            edges: 1,
            ..covered
        },
    ] {
        let mut rounds = [good; 20];
        rounds[7] = covered;
        assert_eq!(
            rounds_answer(2, &rounds),
            "unmeasured(rounds_off_the_tooltip=1)",
            "{covered:?}"
        );
    }
}

fn win(h: isize, tid: u32, class: &str, visible: bool) -> Win {
    Win {
        h: h as HWND,
        tid,
        title: String::new(),
        class: class.to_owned(),
        visible,
        owned: false,
        rect: [h as i32, 0, h as i32 + 10, 10],
    }
}

/// 拡大率の低い画面に立つキャラクターは、ほかの画面のキャラクターより小さくなる。
#[test]
fn the_character_is_the_largest_window_of_its_own_screen() {
    const LEFT: [i32; 4] = [-2560, 195, 0, 1795];
    let at_rect = |h, rect, owned| Win {
        rect,
        owned,
        ..win(h, 7, "Char", true)
    };
    let wins = [
        at_rect(4, [-1900, 600, -900, 1500], true),
        at_rect(3, [-2071, 1195, -1567, 1795], false),
        at_rect(2, [1444, 904, 2116, 1704], false),
        at_rect(1, [-1567, 974, -994, 1795], false),
    ];
    let on = |work| character_on(&wins, work).map(|w| w.h as isize);
    assert_eq!(on(LEFT), Some(1));
    assert_eq!(on([0, 0, 2880, 1704]), Some(2));
    assert_eq!(on([2880, 0, 4000, 1000]), None);
}

/// 起動の採寸（868×1374）は、出した後の大きさより大きい。どの大きさでも窓の中心が目当ての画面に入る。
#[test]
fn the_planted_place_is_restored_on_the_wanted_screen() {
    const LEFT: [i32; 4] = [-2560, 195, 0, 1795];
    let (x, y) = planted_place(LEFT);
    for height in [821, 1094, 1374] {
        assert!(contains(LEFT, (x, y + height / 2)), "{height}");
    }
    let ghost = temp_path_kit::TempPath::under_target("tooltip-planted-memory");
    plant_memory(ghost.path(), (x, y));
    std::fs::write(ghost.path().join(r"ghost\master\descript.txt"), "name,a\n").unwrap();
    let restored = areka_placement::persist::load_restored_state(ghost.path());
    let values: Vec<(String, &str)> = restored
        .iter()
        .map(|(key, value)| (key.to_canonical_key(), value.as_str()))
        .collect();
    assert_eq!(
        values,
        [
            ("areka.window.scope(0).x".to_owned(), "-1280"),
            ("areka.window.scope(0).y".to_owned(), "595"),
        ]
    );
}

#[test]
fn only_one_visible_tooltip_before_the_character_counts() {
    const REACTOR: u32 = 7;
    let character = || win(1, 5, "areka", true);
    let host = || win(2, REACTOR, HOST_CLASS, true);
    let tip = |h| win(h, REACTOR, "popup", true);
    let hidden = win(4, REACTOR, "popup", false);
    let of = |wins: &[Win]| tip_in_front(wins, Some(REACTOR), 1 as HWND);
    assert_eq!(
        of(&[host(), hidden, tip(3), character()]),
        Some([3, 0, 13, 10])
    );
    assert_eq!(of(&[character(), tip(3)]), None, "behind the character");
    assert_eq!(of(&[tip(3), tip(4), character()]), None, "two tooltips");
    assert_eq!(of(&[host(), character()]), None, "no tooltip");
    assert_eq!(of(&[tip(3)]), None, "no character");
    assert_eq!(
        tip_in_front(&[tip(3), character()], None, 1 as HWND),
        None,
        "no reactor thread"
    );
    assert!(contains([3, 0, 13, 10], (3, 9)));
    assert!(!contains([3, 0, 13, 10], (13, 9)));
    assert!(!contains([3, 0, 13, 10], (3, 10)));
}

#[test]
fn a_stay_is_met_only_when_the_tooltip_was_seen_and_the_moves_arrived() {
    assert_eq!(stays_answer(0, true, 1), "met");
    assert_eq!(stays_answer(1, false, 0), "not_met");
    assert_eq!(
        stays_answer(0, false, 1),
        "unmeasured(tooltip_not_in_front)"
    );
    assert_eq!(stays_answer(0, true, 0), "unmeasured(no_moves_arrived)");
}

#[test]
fn a_foreground_taken_by_the_reactor_thread_is_a_change_even_before_the_first_opening() {
    assert_eq!(front_of(10, 10, 0, false), Front::Kept);
    assert_eq!(front_of(10, 10, 3, false), Front::Kept);
    assert_eq!(front_of(20, 10, 0, true), Front::Changed);
    assert_eq!(front_of(20, 10, 0, false), Front::Refocus);
    assert_eq!(front_of(20, 10, 1, false), Front::Changed);
    assert_eq!(front_of(0, 10, 0, false), Front::Refocus);
}

#[test]
fn the_foreground_is_met_only_when_every_opening_was_watched() {
    assert_eq!(foreground_answer(0, true, false, 20), "met");
    assert_eq!(foreground_answer(1, true, true, 20), "not_met");
    assert_eq!(foreground_answer(0, false, false, 20), "not_met");
    assert_eq!(
        foreground_answer(0, true, true, 20),
        "unmeasured(refocused_in_the_first_opening)"
    );
    assert_eq!(
        foreground_answer(0, true, false, 19),
        "unmeasured(watched=19)"
    );
}

#[test]
fn the_time_to_show_is_met_only_when_all_twenty_were_timed() {
    assert_eq!(visible_answer(&[100; 20]), "met");
    assert_eq!(visible_answer(&[100; 19]), "unmeasured(openings=19)");
    assert_eq!(visible_answer(&[16, 101]), "not_met");
}

#[test]
fn presses_are_met_only_when_all_ten_arrive() {
    assert_eq!(press_answer(10, 10), "met");
    assert_eq!(press_answer(9, 10), "not_met");
    assert_eq!(press_answer(9, 9), "unmeasured(tries=9)");
    assert_eq!(press_answer(3, 4), "not_met");
}

#[test]
fn the_size_gap_is_in_logical_pixels() {
    assert_eq!(size_gap([-100, 10, 80, 60], (177, 53), 144), (2.0, 2.0));
}

#[test]
fn touching_rects_do_not_overlap() {
    assert!(overlaps([0, 0, 10, 10], [9, 9, 20, 20]));
    assert!(!overlaps([0, 0, 10, 10], [10, 0, 20, 10]));
    assert!(!overlaps([-10, -10, 0, 0], [-10, 0, 0, 10]));
}

#[test]
fn the_sample_shell_gets_one_region_over_the_whole_character() {
    let shell = "surface1000\r\n{\r\ncollision0,93,62,271,130,Head\r\ncollision1,105,222,268,365,Body\r\n}\r\n";
    assert_eq!(
        one_region(shell),
        "surface1000\n{\ncollision0,0,0,4000,4000,TooltipProbe\n}\n"
    );
}

/// 拡大率 200% の画面の値。`avoid` は点 (2498, 1157) のまわり。
/// 高い文（1127）の枠の上端は、写しで読めた値ではなく、ほかの文と同じ余白とみなした値。
fn look(window: [i32; 4], frame: [i32; 4], measured: (i32, i32)) -> Look {
    Look {
        window,
        frame,
        measured,
        dpi: 192,
        work: [0, 0, 2880, 1704],
        avoid: [2482, 1141, 2514, 1173],
        taller_than: 0,
    }
}

fn three_lines() -> Look {
    look(
        [2478, 1179, 2758, 1343],
        [2498, 1183, 2738, 1307],
        (240, 124),
    )
}

#[test]
fn the_look_is_judged_on_the_frame_and_not_on_the_window() {
    let one_line = look(
        [2478, 1179, 2666, 1282],
        [2498, 1183, 2646, 1247],
        (148, 64),
    );
    // The window crosses the right edge of the work area; the frame does not.
    let wrapped = look(
        [2218, 1179, 2895, 1465],
        [2238, 1183, 2875, 1429],
        (638, 246),
    );
    // The window covers the avoided square; the frame stays above it.
    let cut = look([2478, 2, 2659, 1169], [2498, 6, 2639, 1133], (142, 1127));
    for l in [one_line, three_lines(), wrapped, cut] {
        assert_eq!(l.answer(), "met", "{l:?}");
    }
    assert_eq!(cut.margins(), [20, 4, 20, 36]);
    assert_eq!(wrapped.width(), 318.5);
}

#[test]
fn a_frame_that_breaks_one_line_is_not_met() {
    let good = three_lines();
    let over_the_point = look([2478, 2, 2659, 1169], [2498, 22, 2639, 1149], (142, 1127));
    let off_the_screen = look([2478, -9, 2659, 1158], [2498, -5, 2639, 1122], (142, 1127));
    let too_wide = look(
        [2100, 1179, 2782, 1343],
        [2120, 1183, 2762, 1307],
        (642, 124),
    );
    let other_size = Look {
        measured: (246, 124),
        ..good
    };
    let not_wrapped = Look {
        taller_than: 124,
        ..good
    };
    for l in [
        over_the_point,
        off_the_screen,
        too_wide,
        other_size,
        not_wrapped,
    ] {
        assert_eq!(l.answer(), "not_met", "{l:?}");
    }
}

/// 白に近い背の上に、2 画素の縁と文字を持つ枠を描く。
fn picture(back: [u8; 3], frame: [u32; 4]) -> image::RgbImage {
    image::RgbImage::from_fn(236, 151, |x, y| {
        let within = |by: u32| {
            x >= frame[0] + by && x < frame[2] - by && y >= frame[1] + by && y < frame[3] - by
        };
        image::Rgb(if !within(0) {
            back
        } else if !within(2) {
            [240, 240, 240]
        } else if within(20) && x % 3 == 0 {
            [26, 26, 26]
        } else {
            [249 + (x % 3) as u8, 249, 249 - (y % 2) as u8]
        })
    })
}

#[test]
fn the_frame_is_found_by_its_border() {
    let frame = [44, 38, 192, 102];
    let window = [24, 34, 212, 137];
    // The last back has the color of the body itself: only the border tells them apart.
    for back in [[249, 242, 255], [255, 255, 255], [249, 249, 249]] {
        assert_eq!(
            frame_in(&picture(back, frame), window, 192),
            Some(frame),
            "{back:?}"
        );
    }
}

#[test]
fn a_picture_without_a_border_has_no_frame() {
    let plain = image::RgbImage::from_pixel(236, 151, image::Rgb([249, 249, 249]));
    assert_eq!(frame_in(&plain, [24, 34, 212, 137], 192), None);
}

#[test]
fn a_window_settles_after_several_equal_reads() {
    let mut reads = [None, Some(1169), Some(1169), Some(1179)].into_iter();
    assert_eq!(
        settled(|| reads.next().unwrap_or(Some(1179)), 20),
        Some(1179)
    );
    let mut moving = 0;
    assert_eq!(
        settled(
            || {
                moving += 1;
                Some(moving)
            },
            20
        ),
        None
    );
    assert_eq!(settled(|| None::<i32>, 20), None);
}

#[test]
fn blanks_are_counted_from_the_inside_of_the_border() {
    let frame = [44, 38, 192, 102];
    let blank = blanks(&picture([255, 255, 255], frame), frame, 192).expect("字が見つからない");
    // The letters begin 20 pixels inside the frame and lie on every third column.
    assert_eq!((blank[1], blank[3]), (9.0, 9.0));
    assert!((9.0..=10.0).contains(&blank[0]) && (9.0..=10.0).contains(&blank[2]));
    let at_150 = blanks(&picture([255, 255, 255], frame), frame, 144).expect("字が見つからない");
    assert_eq!((at_150[1], at_150[3]), (12.0, 12.0));
    let plain = image::RgbImage::from_pixel(236, 151, image::Rgb([249, 249, 249]));
    assert_eq!(blanks(&plain, frame, 192), None);
}

#[test]
fn blanks_wider_than_the_standard_tooltip_are_not_met() {
    assert_eq!(blanks_answer([10.0, 9.0, 10.0, 10.0]), "met");
    for i in 0..4 {
        let mut wide = [10.0, 9.0, 10.0, 10.0];
        wide[i] = 14.0;
        assert_eq!(blanks_answer(wide), "not_met", "{i}");
    }
}
