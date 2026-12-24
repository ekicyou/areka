//! 台本の命令を受けてから 2 つの窓が初めて出るまでの間に大きさや拡大率が変わったときの、バルーンの位置の決定論テスト。
//!
//! 利用者のずらしは記憶から戻したもので、窓は出るまで 100% の大きさ（キャラクターの幅 400・バルーン 300×200）のまま。

use areka_placement::script_balloon::ScriptAlign::{Left, Right};

use super::GhostWindowKind::{self, Balloon, Char};
use super::balloon_rescale_test_support::{RescaleSeat, Split};

const SHIFT: (i32, i32) = (10, 7);

type Shown = (GhostWindowKind, (u32, u32));

/// 出すフレームごとの窓の組（バルーンが先・同時・後）。
fn arrivals(char: Shown, balloon: Shown) -> [Vec<Vec<Shown>>; 3] {
    [
        vec![vec![balloon], vec![char]],
        vec![vec![char, balloon]],
        vec![vec![char], vec![balloon]],
    ]
}

#[test]
fn a_scale_change_before_the_first_show_ends_at_the_shown_sizes() {
    for (align, before, shown) in [(Left, (-290, 7), (-435, 11)), (Right, (410, 7), (615, 11))] {
        for frames in arrivals((Char, (400, 400)), (Balloon, (300, 200))) {
            for first in [Char, Balloon] {
                for split in [Split::SameFrame, Split::SecondHeld, Split::SecondLater] {
                    let case = format!("{align:?} {frames:?} {first:?} {split:?}");
                    let mut s = RescaleSeat::restored_before_first_show(align.clone(), SHIFT);
                    assert_eq!(s.offset(), before, "{case}: 移る前");

                    s.move_both(144, first, split);
                    assert_eq!(s.size(Balloon), (300, 200), "{case}: 大きさは届いていない");
                    assert!(s.is_unsettled(), "{case}: 着地の前");
                    for frame in &frames {
                        s.first_show(frame);
                    }

                    assert_eq!(s.offset(), shown, "{case}");
                    assert_eq!(s.shown_offset(), shown, "{case}: 窓の位置");
                    assert_eq!(
                        (s.size(Char).0, s.size(Balloon)),
                        (600, (450, 300)),
                        "{case}"
                    );
                    assert!(!s.is_unsettled(), "{case}: 着地した");
                }
            }
        }
    }
}

#[test]
fn sizes_arriving_at_the_first_show_both_move_the_balloon_without_a_scale_change() {
    for (align, shown) in [(Left, (-330, 7)), (Right, (510, 7))] {
        for frames in arrivals((Char, (500, 400)), (Balloon, (340, 240))) {
            let case = format!("{align:?} {frames:?}");
            let mut s = RescaleSeat::restored_before_first_show(align.clone(), SHIFT);
            for frame in &frames {
                s.first_show(frame);
            }

            assert_eq!(s.offset(), shown, "{case}");
            assert_eq!(s.shown_offset(), shown, "{case}: 窓の位置");
        }
    }
}
