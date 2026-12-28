//! 絵を指すコマを一番上の欄へ書く口と、止めるコマの判定の檻。

use std::num::NonZeroU32;

use areka_emo_compose::{Cell, ImportFrame, PatternState};
use dola::time::testing::{at_ms, ms};

use super::top_calls::{put_top_always, put_visible};
use crate::pace::Pace;
use crate::table::{LapLength, LoopAnimation, LoopTrigger};
use crate::test_support::{draw_frame, picture_frame};
use crate::timeline::stop_frame;

fn anim(trigger: LoopTrigger, frames: Vec<crate::table::LoopFrame>) -> LoopAnimation {
    LoopAnimation {
        id: 4,
        gate: 4,
        trigger,
        needs_bind: false,
        once_first: false,
        hover: None,
        options: Default::default(),
        frames,
    }
}

#[test]
fn picture_frame_lands_in_the_imported_cell() {
    let a = anim(
        LoopTrigger::Random { k: 1 },
        vec![draw_frame(10, ms(0)), picture_frame(7, ms(100), 3, 5)],
    );
    let mut p = PatternState::default();
    put_visible(&mut p, &a, 1);
    assert_eq!(
        p.cell(None, 4),
        Cell::Imported(ImportFrame {
            picture: 7,
            x: 3,
            y: 5
        })
    );
    put_visible(&mut p, &a, 0);
    assert!(matches!(p.cell(None, 4), Cell::Frame(f) if f.surface_id == 10));
}

#[test]
fn top_always_writes_a_picture_frame_to_the_imported_cell() {
    let a = anim(
        LoopTrigger::Always {
            lap: LapLength::Fixed(ms(200)),
            laps: None::<NonZeroU32>,
        },
        vec![picture_frame(7, ms(100), 1, 2), draw_frame(20, ms(100))],
    );
    let mut p = PatternState::default();
    put_top_always(&mut p, &a, &Pace::REST, at_ms(0), at_ms(150));
    assert_eq!(
        p.cell(None, 4),
        Cell::Imported(ImportFrame {
            picture: 7,
            x: 1,
            y: 2
        })
    );
}

#[test]
fn picture_frame_is_not_a_stop_frame() {
    let frames = [picture_frame(7, ms(100), 0, 0), draw_frame(-1, ms(100))];
    assert_eq!(stop_frame(&frames, 0), None);
    assert_eq!(stop_frame(&frames, 1), Some(1));
}
