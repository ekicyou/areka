//! `set_property` が残す影響の記録の決定論テスト（本物の実行系で書き、残る値を書けたときだけ 1 件残る）。

use std::sync::mpsc;

use areka_mcp::tools::{Pending, ToolCall, ToolRequest};
use areka_runtime::script_impact::IMPACT_TARGET;
use areka_runtime::spine::SPIN_WAIT;
use areka_session::ghost_seats_test_support::{
    seat_for_test, session_for_test, take_session_for_test,
};
use areka_session::ghost_session::GhostSession;
use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use areka_sylphya::persist::withhold::WithholdGuard;
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::*;
use crate::mcp::McpLater;
use crate::mcp::kanade_fake_test_support::try_outcome;
use crate::sample_test_support::switch_rig;
use crate::settings::log_keep::tests::take_turn;

const FIELDS: [&str; 6] = ["impact", "by", "ghost", "layer", "property_name", "value"];

type Write = (&'static str, String, Layer);

fn rig() -> SwitchRig {
    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
    )]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.wire_app_memory();
    rig.plant_boot_record("A");
    rig.boot("A");
    crate::mcp::install(&mut rig.world, mpsc::channel().1);
    rig
}

fn alias_folder(rig: &SwitchRig, leaf: &str) -> String {
    let dir = rig.app_dir().join("alias_src").join(leaf);
    std::fs::create_dir_all(&dir).expect("フォルダを作れる");
    dir.to_string_lossy().into_owned()
}

/// 次の起動まで残る 7 つの名前と、書ける値と層。
fn kept_writes(rig: &SwitchRig) -> [Write; 7] {
    [
        ("areka.scaling.shell", "150".to_owned(), Layer::Ghost),
        (
            "areka.scaling.balloonsync",
            "false".to_owned(),
            Layer::Ghost,
        ),
        ("areka.window.raiseontalk", "false".to_owned(), Layer::Ghost),
        ("areka.log.keepdays", "30".to_owned(), Layer::App),
        ("areka.alias.ghost", alias_folder(rig, "GhostA"), Layer::App),
        ("areka.alias.balloon", String::new(), Layer::App),
        (
            "areka.alias.shell",
            format!("A>{}", alias_folder(rig, "Shell1")),
            Layer::App,
        ),
    ]
}

fn active(world: &World) -> ActiveGhost {
    resolve::active(world)
        .into_iter()
        .next()
        .expect("A が起きている")
}

/// エイリアスの環境変数は無いものとして書く仕事を積む。
fn push_set(world: &mut World, (name, value, layer): &Write) -> Pending {
    let ghost = active(world);
    let (req, pending) = ToolRequest::new(ToolCall::GetActiveGhostList);
    let args = Args {
        property_name: (*name).to_owned(),
        value: value.clone(),
        layer: *layer,
        ghost_name: None,
    };
    handle_with_env(world, &ghost, args, req.reply, |_| false);
    pending
}

/// 前に積んだ仕事が全部終わると届く合図を積む。
fn push_signal(world: &mut World) -> mpsc::Receiver<()> {
    let (tx, rx) = mpsc::channel();
    push(
        world,
        Box::new(move || {
            let _ = tx.send(());
        }),
    )
    .expect("積める");
    rx
}

fn set(world: &mut World, write: &Write) -> (bool, Vec<CapturedEvent>) {
    let (answered, events) = capture(|| {
        let pending = push_set(world, write);
        push_signal(world)
            .recv_timeout(SPIN_WAIT)
            .expect("合図が届く");
        crate::mcp::drain(world);
        try_outcome(&pending).expect("答えが届いている")
    });
    (!answered.is_error, events)
}

fn impacts(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events
        .iter()
        .filter(|e| e.target == IMPACT_TARGET)
        .collect()
}

/// 影響の記録の欄 [`FIELDS`]。
fn recorded(events: &[CapturedEvent]) -> Vec<[Option<String>; 6]> {
    impacts(events)
        .into_iter()
        .map(|e| FIELDS.map(|name| e.field_str(name).map(str::to_owned)))
        .collect()
}

fn expected(ghost: &str, (name, value, layer): &Write) -> [Option<String>; 6] {
    [
        "medium",
        "mcp:set_property",
        ghost,
        layer.as_str(),
        name,
        value,
    ]
    .map(|field| Some(field.to_owned()))
}

#[test]
fn each_kept_name_leaves_one_record_with_the_name_and_value_as_given() {
    let _turn = take_turn();
    let mut rig = rig();
    let ghost = listed_value(&active(&rig.world));

    for write in kept_writes(&rig) {
        let (ok, events) = set(&mut rig.world, &write);
        assert!(ok, "{write:?}");
        assert_eq!(recorded(&events), [expected(&ghost, &write)], "{write:?}");
        let record = impacts(&events)[0];
        assert_eq!(
            (
                record.level,
                record.field_str("event"),
                record.field("security_level")
            ),
            (tracing::Level::INFO, Some("tool_impact"), None),
            "{write:?}"
        );
        assert!(
            !events.iter().any(|e| e.message().starts_with("[mcp]")),
            "同じ 1 回に 2 行残さない: {write:?}"
        );
    }
    assert!(rig.shutdown());
}

#[test]
fn names_kept_only_in_memory_leave_no_record() {
    let mut rig = rig();
    for layer in [Layer::App, Layer::Ghost, Layer::Shell, Layer::Balloon] {
        let (ok, events) = set(&mut rig.world, &("test.free_key", "1".to_owned(), layer));
        assert!(ok, "{layer:?}");
        assert_eq!(
            recorded(&events),
            [] as [[Option<String>; 6]; 0],
            "{layer:?}"
        );
    }
    assert!(rig.shutdown());
}

#[test]
fn refused_names_and_refused_values_leave_no_record() {
    let mut rig = rig();
    let refused = [
        ("surface.num", "9", Layer::Ghost),
        ("areka.boot.count", "9", Layer::Ghost),
        ("areka.alias.ghost", "", Layer::Ghost),
        ("a..b", "9", Layer::Ghost),
        ("areka.scaling.shell", "24", Layer::Ghost),
        ("areka.scaling.shell", "150", Layer::App),
        ("areka.scaling.balloonsync", "yes", Layer::Ghost),
        ("areka.window.raiseontalk", "yes", Layer::Ghost),
        ("areka.log.keepdays", "0", Layer::App),
        ("areka.log.keepdays", "30", Layer::Ghost),
        ("areka.alias.balloon", "relative", Layer::App),
    ];
    for (name, value, layer) in refused {
        let (ok, events) = set(&mut rig.world, &(name, value.to_owned(), layer));
        assert!(!ok, "{name}={value}");
        assert!(impacts(&events).is_empty(), "{name}={value}");
    }
    assert!(rig.shutdown());
}

#[test]
fn withheld_and_failed_writes_leave_no_record() {
    let _turn = take_turn();
    let mut rig = rig();
    let writes = kept_writes(&rig);

    let guard = WithholdGuard::under(rig.root.dir());
    for write in &writes {
        let (ok, events) = set(&mut rig.world, write);
        assert!(!ok, "読み取りだけ: {write:?}");
        assert!(impacts(&events).is_empty(), "読み取りだけ: {write:?}");
    }
    drop(guard);

    session_for_test(&rig.world)
        .and_then(|session| session.runtime())
        .expect("置き場に実行系がある")
        .sylphya_publisher()
        .close();
    for write in &writes {
        let (ok, events) = set(&mut rig.world, write);
        assert!(!ok, "失敗: {write:?}");
        assert!(impacts(&events).is_empty(), "失敗: {write:?}");
    }
    assert!(rig.shutdown());
}

/// 書きの列を塞いだまま 2 つの道で書きを積み、`give_up` で答えの届かない形にしてから列を放す。
///
/// `give_up` が席から外したセッションは、書きが終わってから席へ戻して降ろす。
fn assert_recorded_after(
    give_up: impl FnOnce(&mut SwitchRig, Vec<Pending>) -> Option<GhostSession>,
) {
    let mut rig = rig();
    let ghost = listed_value(&active(&rig.world));
    let writes = [
        ("areka.scaling.shell", "150".to_owned(), Layer::Ghost),
        (
            "areka.alias.ghost",
            alias_folder(&rig, "GhostA"),
            Layer::App,
        ),
    ];

    let ((), events) = capture(|| {
        let (gate, blocked) = mpsc::channel::<()>();
        push(
            &mut rig.world,
            Box::new(move || {
                let _ = blocked.recv();
            }),
        )
        .expect("積める");
        let pending: Vec<_> = writes
            .iter()
            .map(|write| push_set(&mut rig.world, write))
            .collect();
        let done = push_signal(&mut rig.world);
        crate::mcp::drain(&mut rig.world);
        assert!(pending.iter().all(|p| try_outcome(p).is_none()));

        let taken = give_up(&mut rig, pending);

        gate.send(()).expect("塞いだ仕事が待っている");
        done.recv_timeout(SPIN_WAIT).expect("合図が届く");
        if let Some(session) = taken {
            seat_for_test(&mut rig.world, session);
        }
    });
    assert_eq!(
        recorded(&events),
        writes.each_ref().map(|write| expected(&ghost, write))
    );
    assert!(rig.shutdown());
}

#[test]
fn a_write_whose_caller_left_is_still_recorded() {
    assert_recorded_after(|rig, pending| {
        drop(pending);
        crate::mcp::drain(&mut rig.world);
        assert!(rig.world.non_send::<McpLater>().0.is_empty());
        None
    });
}

/// 切り替えの途中の形（席からは外れ、実行系はまだ降りていない）にする。
#[test]
fn a_write_whose_ghost_left_its_seat_is_still_recorded() {
    assert_recorded_after(|rig, pending| {
        let leaving = take_session_for_test(&mut rig.world);
        assert!(leaving.is_some());
        crate::mcp::drain(&mut rig.world);
        for pending in pending {
            assert_eq!(
                try_outcome(&pending),
                Some(outcome::ng(resolve::NOT_ACTIVE))
            );
        }
        leaving
    });
}

#[test]
fn a_write_whose_inbox_was_closed_is_still_recorded() {
    assert_recorded_after(|rig, pending| {
        crate::mcp::close(&mut rig.world);
        for pending in pending {
            assert!(matches!(
                pending.try_answer(),
                Err(areka_actor::ReplyError::Dropped)
            ));
        }
        None
    });
}

/// 積んだ書きが、降ろし始めた後にようやく走る形。降ろす側が待たなければ書きは失われる。
#[test]
fn a_write_still_queued_when_the_ghost_goes_down_is_written_before_its_memory_closes() {
    let mut rig = rig();
    let ghost = listed_value(&active(&rig.world));
    let write = ("areka.scaling.shell", "150".to_owned(), Layer::Ghost);

    let (down, events) = capture(|| {
        push(
            &mut rig.world,
            Box::new(|| std::thread::sleep(std::time::Duration::from_millis(500))),
        )
        .expect("積める");
        let _pending = push_set(&mut rig.world, &write);
        let done = push_signal(&mut rig.world);
        crate::mcp::close(&mut rig.world);
        let down = rig.shutdown();
        done.recv_timeout(SPIN_WAIT).expect("合図が届く");
        down
    });
    assert!(down);
    assert_eq!(recorded(&events), [expected(&ghost, &write)]);
}
