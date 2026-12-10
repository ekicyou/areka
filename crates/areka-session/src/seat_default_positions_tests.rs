//! 起動で SHIORI が答えた既定位置の値が、通知と席の預かりを通り、毎フレームの相で窓の位置になるまでの檻。

use areka_placement::follow::MonitorSnapshot;
use areka_placement::reset_pos::DefaultPlacementBasis;
use areka_placement::resolver::RectPx;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::{put_seat_state, seat_state, seat_windows};
use areka_placement::shiori_defaults::PendingShioriDefaults;
use areka_runtime::frame::frame_system;
use areka_runtime::frame::test_support::{placement_basis, spawn_resnap_windows};
use wintf::ecs::RectI;
use wintf::ecs::WindowPos;
use wintf::ecs::window::drain_window_pos_commands;
use wintf::ecs::window::monitor::Monitor;

use crate::ghost_seats_pair_wiring_test_support::put_fake_wiring_for_test;
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};

const SEAT: GhostSeatId = GhostSeatId::FIRST;
const WORK_AREA: RectPx = RectPx {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1040,
};

#[test]
fn a_booted_ghosts_answered_default_x_places_its_windows_in_the_frame() {
    let mut rig = SwitchRig::new(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| {
            standard_script("").get("sakura.defaultx", Ok(Some("500".to_owned())))
        })),
    )]);
    rig.boot("A");
    let deposited =
        rig.pump_until(|rig| seat_state::<PendingShioriDefaults>(&rig.world, SEAT).is_some());
    assert!(deposited, "起動の答えが席の預かりへ届く");

    spawn_resnap_windows(&mut rig.world);
    let rect = RectI {
        left: WORK_AREA.left,
        top: WORK_AREA.top,
        right: WORK_AREA.right,
        bottom: WORK_AREA.bottom,
    };
    rig.world.spawn(Monitor {
        handle: 1,
        bounds: rect,
        work_area: rect,
        dpi: 96,
        is_primary: true,
    });
    rig.world.insert_resource(MonitorSnapshot {
        work_areas: vec![WORK_AREA],
    });
    put_seat_state(&mut rig.world, SEAT, placement_basis(Default::default(), 2));
    let _wiring = put_fake_wiring_for_test(&mut rig.world, SEAT);

    frame_system(&mut rig.world);

    assert_eq!(
        seat_state::<PendingShioriDefaults>(&rig.world, SEAT),
        None,
        "預かりは材料へ入って消える"
    );
    assert_eq!(
        seat_state::<DefaultPlacementBasis>(&rig.world, SEAT).map(|b| &b.shiori_kv),
        Some(&[("sakura.defaultx".to_owned(), "500".to_owned())].into())
    );
    let windows = seat_windows(&rig.world, SEAT).expect("席の窓");
    let window_pos = |scope: usize| {
        let window = windows.char_window(scope).expect("キャラ窓");
        let pos = rig.world.get::<WindowPos>(window).expect("窓の位置");
        (pos.position.unwrap().x, pos.size.unwrap().width)
    };
    let ((x0, w0), (x1, w1)) = (window_pos(0), window_pos(1));
    assert!(
        500 - w0 / 2 - w1 >= WORK_AREA.left,
        "前提: 寄せの要らない幅"
    );
    assert_eq!(x0, 500 - w0 / 2, "本体の基準点が 500");
    assert_eq!(x1, x0 - w1, "相方は本体の左隣（隙間 0）");

    let _ = drain_window_pos_commands();
    assert!(rig.shutdown());
}
