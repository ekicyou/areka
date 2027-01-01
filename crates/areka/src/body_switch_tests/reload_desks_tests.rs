//! 読み直しの窓口が、本体のインストールと更新の机の仕事の間に断ることの決定論テスト。
//!
//! 置き場のゴーストは kanade の送出端だけを持つテスト用の組み立て。判定は集めてから 1 回。

use std::path::Path;

use areka_interface::boot_context::BootContext;
use areka_interface::reload_in_flight::{ReloadInFlight, ReloadOrigin, ReloadTarget};
use areka_interface::skin::SkinKind;
use areka_interface::switch_in_flight::SwitchInFlight;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use areka_runtime::reload_args::DescriptNotes;
use areka_runtime::skin_switch::SkinSwitchInFlight;
use areka_session::reload::test_support::{
    Rig, mcp, plant_ghost_switch, plant_reload, plant_skin_switch,
};
use areka_session::reload::*;
use log_capture_kit::{capture, warn_or_worse};
use temp_path_kit::TempPath;
use tracing::Level;

use crate::install::desk::insert_busy_desk_for_test;
use crate::update::desk::insert_running_desk_for_test;

/// 一時フォルダを根にした World。
fn rig(label: &str) -> Rig {
    let temp = TempPath::new(label);
    let root = temp.path().to_path_buf();
    Rig::new(&root, Box::new(temp))
}

/// 1 件の要求を記録つきで出し、(判定, `reload_refused` の (水準, 理由, ゴースト) の並び, warn 以上の総数)。
fn refuse(
    rig: &mut Rig,
    request: ReloadRequest,
) -> (ReloadVerdict, Vec<(Level, String, String)>, usize) {
    let (verdict, events) = capture(|| request_reload(&mut rig.world, GhostSeatId::FIRST, request));
    let refused = log_capture_kit::refusals(&events, "reload_refused");
    let warns = warn_or_worse(&events).len();
    (verdict, refused, warns)
}

/// 判定は 別の読み直し → ゴースト切替 → シェル／バルーン切替 → 更新 → インストール → 文脈 の順。
/// 断りの全部を立ててから 1 つずつ外し、各段で `reload_refused` が理由とゴースト名つきで 1 件だけ残り、
/// 印は置かれない。
#[test]
fn refusals_in_order_leave_one_record_each() {
    let mut rig = rig("areka-reload-refusals");
    plant_reload(&mut rig.world);
    plant_ghost_switch(&mut rig.world);
    plant_skin_switch(&mut rig.world, SkinKind::Shell, Path::new("planted"));
    insert_running_desk_for_test(&mut rig.world);
    insert_busy_desk_for_test(&mut rig.world);
    rig.world.remove_resource::<BootContext>();
    let ghost = rig.ghost.clone();
    let one = |reason: &str| vec![(Level::WARN, reason.to_owned(), ghost.clone())];

    let mut got = Vec::new();
    got.push(refuse(&mut rig, mcp(ReloadTarget::Ghost)));
    rig.world.take_first_seat_map::<ReloadInFlight>();
    got.push(refuse(&mut rig, mcp(ReloadTarget::Ghost)));
    rig.world.take_first_seat_map::<SwitchInFlight>();
    got.push(refuse(&mut rig, mcp(ReloadTarget::Ghost)));
    rig.world.take_first_seat_map::<SkinSwitchInFlight>();
    got.push(refuse(&mut rig, mcp(ReloadTarget::Ghost)));
    crate::update::desk::remove_desk_for_test(&mut rig.world);
    got.push(refuse(&mut rig, mcp(ReloadTarget::Ghost)));
    crate::install::desk::remove_desk_for_test(&mut rig.world);
    got.push(refuse(&mut rig, mcp(ReloadTarget::Ghost)));

    use RefusedReason as R;
    assert_eq!(
        (got, rig.world.first_seat_map::<ReloadInFlight>().is_none()),
        (
            vec![
                (
                    ReloadVerdict::Refused(R::ReloadInFlight),
                    one("reload_in_flight"),
                    1
                ),
                (
                    ReloadVerdict::Refused(R::GhostSwitching),
                    one("ghost_switching"),
                    1
                ),
                (
                    ReloadVerdict::Refused(R::SkinSwitching),
                    one("skin_switching"),
                    1
                ),
                (ReloadVerdict::Refused(R::Updating), one("updating"), 1),
                (ReloadVerdict::Refused(R::Installing), one("installing"), 1),
                (ReloadVerdict::Refused(R::NoContext), one("no_context"), 1),
            ],
            true,
        ),
        "(各段の (判定, reload_refused, warn 以上の総数), 印が無い)"
    );
}

/// 更新中・インストール中の断りは MCP からの要求だけ。台本からの要求は止めない。
#[test]
fn updating_and_installing_refuse_only_mcp_requests() {
    let mut rig = rig("areka-reload-busy-origin");
    insert_running_desk_for_test(&mut rig.world);
    insert_busy_desk_for_test(&mut rig.world);
    let from_mcp = request_reload(&mut rig.world, GhostSeatId::FIRST, mcp(ReloadTarget::Shell));
    let from_script = request_reload(
        &mut rig.world,
        GhostSeatId::FIRST,
        ReloadRequest {
            target: ReloadTarget::Shell,
            origin: ReloadOrigin::Script,
            notes: DescriptNotes::default(),
        },
    );
    assert_eq!(
        (from_mcp, from_script),
        (
            ReloadVerdict::Refused(RefusedReason::Updating),
            ReloadVerdict::Accepted
        )
    );
}
