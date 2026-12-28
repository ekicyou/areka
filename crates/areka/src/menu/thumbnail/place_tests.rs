use areka_reactor::ScreenRect;
use wintf::ecs::RectI;

use super::{Screen, place};

type Edges = (i32, i32, i32, i32);

const SCREEN: Screen = screen((0, 0, 1000, 760), 96);
const STAGE: Edges = (300, 100, 500, 500);
const ROW: Edges = (310, 200, 490, 230);
const IMAGE: (u32, u32) = (240, 160);

const fn screen((left, top, right, bottom): Edges, dpi: u32) -> Screen {
    Screen {
        work: RectI {
            left,
            top,
            right,
            bottom,
        },
        dpi,
    }
}

fn rect((left, top, right, bottom): Edges) -> ScreenRect {
    ScreenRect {
        left,
        top,
        right,
        bottom,
    }
}

/// 置いた結果を確かめる。置けたなら、空でなく、作業領域の中に在り、どの段とも重ならないことも確かめる。
#[track_caller]
fn check(
    row: Edges,
    stages: &[Edges],
    screen: &Screen,
    image: (u32, u32),
    expected: Option<Edges>,
) {
    let stages: Vec<ScreenRect> = stages.iter().copied().map(rect).collect();
    let placed = place(rect(row), &stages, screen, image);
    if let Some(p) = placed {
        let work = screen.work;
        assert!(p.left < p.right && p.top < p.bottom, "空の矩形: {p:?}");
        assert!(
            work.left <= p.left
                && work.top <= p.top
                && p.right <= work.right
                && p.bottom <= work.bottom,
            "作業領域の外: {p:?}"
        );
        for s in &stages {
            assert!(
                p.right <= s.left || s.right <= p.left || p.bottom <= s.top || s.bottom <= p.top,
                "段と重なる: {p:?} {s:?}"
            );
        }
    }
    assert_eq!(placed.map(|p| (p.left, p.top, p.right, p.bottom)), expected);
}

#[test]
fn goes_right_of_the_stage_with_its_top_at_the_row() {
    check(ROW, &[STAGE], &SCREEN, IMAGE, Some((500, 200, 740, 360)));
}

#[test]
fn stays_right_when_the_width_fits_exactly() {
    let (row, stage) = ((570, 200, 750, 230), (560, 100, 760, 500));
    check(row, &[stage], &SCREEN, IMAGE, Some((760, 200, 1000, 360)));
}

#[test]
fn goes_left_when_the_right_is_too_narrow() {
    let (row, stage) = ((571, 200, 751, 230), (561, 100, 761, 500));
    check(row, &[stage], &SCREEN, IMAGE, Some((321, 200, 561, 360)));
}

#[test]
fn moves_up_or_down_into_the_work_area() {
    let (row, stage) = ((310, 700, 490, 730), (300, 500, 500, 750));
    check(row, &[stage], &SCREEN, IMAGE, Some((500, 600, 740, 760)));
    let (row, stage) = ((310, -10, 490, 20), (300, -20, 500, 400));
    check(row, &[stage], &SCREEN, IMAGE, Some((500, 0, 740, 160)));
}

#[test]
fn shrinks_to_the_work_area_height_before_choosing_the_side() {
    let image = (800, 1520);
    check(ROW, &[STAGE], &SCREEN, image, Some((500, 0, 900, 760)));
}

#[test]
fn a_shrunk_side_keeps_at_least_one_px() {
    let image = (1, 2000);
    check(ROW, &[STAGE], &SCREEN, image, Some((500, 0, 501, 760)));
}

#[test]
fn shrinks_to_the_width_of_the_wider_side() {
    let image = (1200, 480);
    check(ROW, &[STAGE], &SCREEN, image, Some((500, 200, 1000, 400)));
    let (row, stage) = ((610, 200, 790, 230), (600, 100, 800, 500));
    check(row, &[stage], &SCREEN, image, Some((0, 200, 600, 440)));
}

#[test]
fn returns_to_the_row_top_after_shrinking_to_the_width() {
    let (row, stage) = ((310, 500, 490, 530), (300, 400, 500, 740));
    let image = (1000, 400);
    check(row, &[stage], &SCREEN, image, Some((500, 500, 1000, 700)));
}

#[test]
fn equal_widths_choose_the_right() {
    let (row, stage) = ((410, 200, 590, 230), (400, 100, 600, 500));
    let image = (800, 400);
    check(row, &[stage], &SCREEN, image, Some((600, 200, 1000, 400)));
}

#[test]
fn is_not_placed_without_a_free_width() {
    for stage in [(0, 100, 1000, 500), (-10, 100, 1010, 500)] {
        check(ROW, &[stage], &SCREEN, IMAGE, None);
    }
}

#[test]
fn is_not_placed_when_the_row_is_in_no_stage() {
    let scrolled_out = (310, 500, 490, 530);
    check(scrolled_out, &[STAGE], &SCREEN, IMAGE, None);
    check(ROW, &[], &SCREEN, IMAGE, None);
}

#[test]
fn avoids_the_parent_of_a_child_opened_to_the_left() {
    let (parent, child) = ((500, 100, 700, 500), (290, 180, 510, 400));
    let stages = [parent, child];
    let in_child = (300, 200, 490, 230);
    check(in_child, &stages, &SCREEN, IMAGE, Some((50, 200, 290, 360)));
    let in_parent = (520, 200, 690, 230);
    let right = Some((700, 200, 940, 360));
    check(in_parent, &stages, &SCREEN, IMAGE, right);
}

#[test]
fn avoids_children_opened_to_the_right() {
    let child = (490, 180, 700, 400);
    let left = Some((60, 200, 300, 360));
    check(ROW, &[STAGE, child], &SCREEN, IMAGE, left);

    let stages = [
        (100, 100, 300, 500),
        (290, 150, 500, 400),
        (490, 180, 700, 400),
    ];
    let row = (110, 200, 280, 230);
    check(row, &stages, &SCREEN, IMAGE, Some((0, 200, 100, 267)));
}

#[test]
fn uses_the_gap_in_front_of_a_stage_apart() {
    let apart = (850, 180, 950, 400);
    let image = (700, 200);
    let gap = Some((500, 200, 850, 300));
    check(ROW, &[STAGE, apart], &SCREEN, image, gap);
}

#[test]
fn ignores_stages_above_and_below_the_picture() {
    let (above, below) = ((490, 50, 700, 200), (490, 360, 700, 600));
    let right = Some((500, 200, 740, 360));
    check(ROW, &[STAGE, above, below], &SCREEN, IMAGE, right);
}

#[test]
fn scales_with_the_screen_dpi() {
    let scaled = screen((0, 0, 1000, 760), 144);
    check(ROW, &[STAGE], &scaled, IMAGE, Some((500, 200, 860, 440)));
    check(ROW, &[STAGE], &scaled, (3, 5), Some((500, 200, 505, 208)));
}

#[test]
fn works_on_a_screen_with_a_negative_origin() {
    let screen = screen((-1920, -200, 0, 840), 96);
    let (row, stage) = ((-990, 100, -810, 130), (-1000, 0, -800, 400));
    check(row, &[stage], &screen, IMAGE, Some((-800, 100, -560, 260)));
    let (row, stage) = ((-190, 100, -20, 130), (-200, 0, -10, 400));
    check(row, &[stage], &screen, IMAGE, Some((-440, 100, -200, 260)));
}

#[test]
fn starts_inside_the_work_area_when_the_stage_is_over_the_taskbar() {
    let left_bar = screen((100, 0, 1000, 760), 96);
    let (row, stage) = ((10, 200, 70, 230), (0, 100, 80, 500));
    check(row, &[stage], &left_bar, IMAGE, Some((100, 200, 340, 360)));
    let right_bar = screen((0, 0, 900, 760), 96);
    let (row, stage) = ((930, 200, 990, 230), (920, 100, 1000, 500));
    check(row, &[stage], &right_bar, IMAGE, Some((660, 200, 900, 360)));
}

#[test]
fn goes_past_the_parent_when_the_right_of_a_child_is_too_narrow() {
    let stages = [(400, 100, 600, 500), (590, 180, 800, 400)];
    let row = (600, 200, 790, 230);
    check(row, &stages, &SCREEN, IMAGE, Some((160, 200, 400, 360)));
}
