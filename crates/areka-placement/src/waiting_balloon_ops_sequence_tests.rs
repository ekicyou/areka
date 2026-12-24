//! 預けた操作を、届いたときの席の材料と面の大きさで当てることの決定論テスト。

use wintf::ecs::SizeI;

use super::super::{Waiting, carry, char_size_before_waiting_ops, size_before_waiting_ops};
use super::*;
use crate::layout_basis::{note_held_face, note_late_extent};

#[test]
fn a_length_is_carried_to_another_face_at_the_same_scale() {
    assert_eq!(carry(510, (300, 96), (340, 96)), 450);
    assert_eq!(carry(360, (200, 96), (240, 96)), 300);
    assert_eq!(carry(511, (340, 96), (340, 96)), 511, "同じ面はそのまま");
    assert_eq!(
        carry(511, (300, 96), (0, 96)),
        511,
        "元の大きさが無い面はそのまま"
    );
    assert_eq!(carry(101, (1, 96), (2, 96)), 51, "半分は切り上げる");
}

#[test]
fn a_length_is_carried_between_author_dpis_by_how_large_the_faces_are_drawn() {
    assert_eq!(
        carry(450, (300, 96), (600, 192)),
        450,
        "元の大きさも作者の DPI も 2 倍の絵は、同じ大きさに描かれる"
    );
    assert_eq!(carry(450, (300, 96), (300, 192)), 900);
    assert_eq!(carry(510, (300, 96), (680, 192)), 450);
    assert_eq!(carry(450, (510, 144), (300, 96)), 510);
}

/// 面の値が数で、利用者が動かした印のあるスコープ 0 に、命令 → 作者の DPI の違うバルーンへの切り替えを届ける。
fn command_then_balloon_switch(during: bool) -> Seat {
    let mut s = Seat::new();
    s.face(0, "40");
    s.mark_moved(0);
    s.wait(0);
    if !during {
        s.settle(0);
    }
    s.offset(0, abs(5, 6));
    assert_eq!(s.swap(192), Some(96));
    s.face(0, "40");
    if during {
        s.settle(0);
        apply_waiting_ops(&mut s.world, SEAT);
    }
    s
}

#[test]
fn a_kept_command_ends_where_it_would_after_the_wait_and_leaves_the_latest_materials() {
    let (during, after) = (
        command_then_balloon_switch(true),
        command_then_balloon_switch(false),
    );
    assert_eq!(during.queued(0), 0);
    assert_eq!(during.follow(0), after.follow(0));
    assert_eq!(during.before_swap(0), None, "写しは当てるときに外れる");
    assert_eq!(
        during.world.first_seat_state::<DefaultPlacementBasis>(),
        after.world.first_seat_state::<DefaultPlacementBasis>(),
        "席の材料は、当て終えたら今の材料に戻る"
    );
}

#[test]
fn a_face_kept_before_a_balloon_switch_does_not_come_back_into_the_materials() {
    let mut s = Seat::new();
    s.wait(0);
    s.face(0, "50");
    assert_eq!(s.swap(192), Some(96));
    s.offset(0, abs(5, 6));
    s.settle(0);
    apply_waiting_ops(&mut s.world, SEAT);
    assert_eq!(s.face_in_basis(0), None);
}

#[test]
fn a_kept_face_is_part_of_the_materials_of_the_operations_after_it() {
    let run = |during: bool| {
        let mut s = Seat::new();
        s.mark_moved(0);
        s.wait(0);
        if !during {
            s.settle(0);
        }
        s.face(0, "50");
        let c = s.char_window(0);
        s.world.entity_mut(c).remove::<ScriptBalloonPlacement>();
        s.offset(0, abs(5, 6));
        if during {
            assert_eq!(
                s.face_in_basis(0),
                None,
                "前提: 席の材料は待ちの終わりまで替えない"
            );
            s.settle(0);
            apply_waiting_ops(&mut s.world, SEAT);
        }
        (s.follow(0), s.face_in_basis(0))
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn the_balloon_size_before_the_kept_operations_is_read_only_for_a_balloon_without_a_script_value() {
    let mut s = Seat::new();
    let (c, b) = (s.char_window(0), s.balloon_window(0));
    let size = SizeI::new(300, 50);
    let wider = NativeExtent { w: 200, h: 100 };
    assert_eq!(
        size_before_waiting_ops(&s.world, c, b, size),
        size,
        "列が無い"
    );

    s.wait(0);
    assert!(s.reset());
    s.world.entity_mut(b).insert(wider);
    assert_eq!(
        size_before_waiting_ops(&s.world, c, b, size),
        size,
        "新しい面の大きさは、まだ窓に着いていない"
    );
    note_late_extent(&mut s.world, b, None);
    assert_eq!(
        size_before_waiting_ops(&s.world, c, b, size),
        size,
        "台本のバルーン"
    );

    s.world.entity_mut(c).remove::<ScriptBalloonPlacement>();
    assert_eq!(
        size_before_waiting_ops(&s.world, c, b, size),
        SizeI::new(150, 50)
    );
}

#[test]
fn the_character_size_before_the_kept_operations_is_that_of_the_face_at_the_first_one() {
    let mut s = Seat::new();
    let c = s.char_window(0);
    let (old, wider) = (
        NativeExtent { w: 400, h: 400 },
        NativeExtent { w: 500, h: 400 },
    );
    let (size, wider_size) = (SizeI::new(600, 600), SizeI::new(750, 600));
    s.world.entity_mut(c).insert(old);
    note_late_extent(&mut s.world, c, None);
    s.world.entity_mut(c).insert(wider);
    note_late_extent(&mut s.world, c, None);
    assert_eq!(
        char_size_before_waiting_ops(&s.world, c, wider_size),
        wider_size,
        "列が無い"
    );

    s.world.entity_mut(c).insert(old);
    note_late_extent(&mut s.world, c, None);
    s.wait(0);
    s.offset(0, abs(5, 6));
    s.world.entity_mut(c).insert(wider);
    assert_eq!(
        char_size_before_waiting_ops(&s.world, c, size),
        size,
        "新しい面の大きさは、まだ窓に着いていない"
    );
    note_late_extent(&mut s.world, c, None);
    assert_eq!(char_size_before_waiting_ops(&s.world, c, wider_size), size);
}

#[test]
fn an_operation_is_kept_with_the_face_that_would_have_landed_without_the_hold() {
    let mut s = Seat::new();
    let (c, b) = (s.char_window(0), s.balloon_window(0));
    let (old, wider) = (
        NativeExtent { w: 100, h: 100 },
        NativeExtent { w: 200, h: 100 },
    );
    let landed = |s: &Seat| {
        let queue = s.world.get::<WaitingBalloonOps>(c).expect("列");
        let native = |op: &Waiting| op.landed.map(|face| face.native);
        queue.ops.iter().map(native).collect::<Vec<_>>()
    };
    note_late_extent(&mut s.world, b, None);
    s.wait(0);
    s.world.entity_mut(b).insert(wider);
    s.offset(0, abs(5, 6));
    assert_eq!(
        landed(&s),
        [Some(old)],
        "同じフレームの面の大きさは、まだ着かない"
    );

    note_held_face(&mut s.world, b);
    s.offset(0, abs(7, 8));
    assert_eq!(landed(&s), [Some(old), Some(wider)]);
}

#[test]
fn the_face_of_a_balloon_by_another_author_dpi_is_compared_by_its_drawn_size() {
    let mut s = Seat::new();
    let (c, b) = (s.char_window(0), s.balloon_window(0));
    s.world.entity_mut(c).remove::<ScriptBalloonPlacement>();
    note_late_extent(&mut s.world, b, None);
    s.wait(0);
    assert!(s.reset());

    // 元の大きさも作者の DPI も 2 倍の絵のバルーンへ切り替える（見た目の大きさは同じ）。
    let doubled = NativeExtent { w: 200, h: 200 };
    s.world.entity_mut(b).insert(doubled);
    assert_eq!(s.swap(192), Some(96));
    note_late_extent(&mut s.world, b, None);

    let size = SizeI::new(300, 50);
    assert_eq!(size_before_waiting_ops(&s.world, c, b, size), size);
}
