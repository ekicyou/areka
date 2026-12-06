//! 読み直しの間の `get_status` の決定論テスト。
//!
//! 偽の kanade を据えた席に読み直しの印を直に置き、受け口から `get_status` を送って `drain` で答えを取る。

use std::path::PathBuf;
use std::sync::mpsc;

use areka_mcp::tools::{Pending, ToolCall, ToolRequest};
use areka_placement::seat::SeatMapForTest as _;
use areka_runtime::reload_args::ReloadTarget;
use areka_session::reload::{ReloadInFlight, ReloadOrigin, ReloadStage};

use super::*;
use crate::mcp::kanade_fake_test_support::{answer, body_and_error, ghost, try_outcome};
use crate::mcp::{dispatch, drain};

fn plant_mark(world: &mut World) {
    world.put_first_seat_map(ReloadInFlight {
        target: ReloadTarget::Shell,
        origin: ReloadOrigin::Mcp,
        ghost: "Reloading".to_owned(),
        stage: ReloadStage::Switching {
            reserved: PathBuf::from("planted"),
        },
    });
}

fn send(world: &mut World, ghost_name: Option<&str>) -> Pending {
    let (request, pending) = ToolRequest::new(ToolCall::GetStatus(Args {
        ghost_name: ghost_name.map(str::to_owned),
    }));
    let actives = super::super::resolve::active(world);
    dispatch(world, &actives, request);
    pending
}

#[test]
fn marked_seat_answers_script_busy_without_asking_kanade() {
    let (mut world, rx) = crate::mcp::kanade_fake_test_support::rig();
    plant_mark(&mut world);
    let (request, pending) = ToolRequest::new(ToolCall::GetStatus(Args { ghost_name: None }));

    handle(
        &mut world,
        &ghost(),
        Args { ghost_name: None },
        request.reply,
    );

    assert_eq!(
        body_and_error(&answer(&pending)),
        ("scriptbusy".to_owned(), false)
    );
    assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
}

#[test]
fn mark_placed_while_waiting_answers_script_busy_on_the_next_frame() {
    let (mut world, rx) = crate::mcp::kanade_fake_test_support::rig();
    let (request, pending) = ToolRequest::new(ToolCall::GetStatus(Args { ghost_name: None }));
    handle(
        &mut world,
        &ghost(),
        Args { ghost_name: None },
        request.reply,
    );
    let _query = rx.try_recv().expect("問い合わせが届いている");
    drain(&mut world);
    assert!(try_outcome(&pending).is_none());

    plant_mark(&mut world);
    drain(&mut world);

    assert_eq!(
        body_and_error(&answer(&pending)),
        ("scriptbusy".to_owned(), false)
    );
}

#[test]
fn marked_seat_without_runtime_resolves_by_mark_name_and_by_omission() {
    for name in [Some("reloading"), None] {
        let (mut world, _rx) = crate::mcp::kanade_fake_test_support::rig();
        plant_mark(&mut world);

        let pending = send(&mut world, name);

        assert_eq!(
            body_and_error(&answer(&pending)),
            ("scriptbusy".to_owned(), false),
            "ghost_name: {name:?}"
        );
    }
}
