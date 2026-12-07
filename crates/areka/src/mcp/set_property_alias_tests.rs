//! `set_property` のエイリアスの鍵の受け口の決定論テスト（本物の実行系で書いて読み返す）。

use std::sync::mpsc;

use areka_mcp::tools::{Pending, ToolCall, ToolRequest, get_property};
use areka_runtime::spine::SPIN_WAIT;
use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use areka_sylphya::store::fs_backend;
use areka_sylphya::{ScopeRoots, load_scope_raw};
use log_capture_kit::capture;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::*;
use crate::mcp::kanade_fake_test_support::try_outcome;
use crate::sample_test_support::switch_rig;
use crate::session_tests::events_named;

const NOT_FOUND: &str = "Cannot find such property name.";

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

fn args(name: &str, value: &str, layer: Layer) -> Args {
    Args {
        property_name: name.to_string(),
        value: value.to_string(),
        layer,
        ghost_name: None,
    }
}

fn settle(world: &mut World) {
    let (tx, rx) = mpsc::channel();
    push(
        world,
        Box::new(move || {
            let _ = tx.send(());
        }),
    )
    .expect("積める");
    rx.recv_timeout(SPIN_WAIT).expect("合図が届く");
    crate::mcp::drain(world);
}

fn call(world: &mut World, call: ToolCall) -> Pending {
    let (req, pending) = ToolRequest::new(call);
    let active = crate::mcp::resolve::active(world);
    crate::mcp::dispatch(world, active.as_ref(), req);
    pending
}

/// 環境変数の有無を値で差して書く。
fn set_env(
    world: &mut World,
    name: &str,
    value: &str,
    layer: Layer,
    env_set: fn(AliasKind) -> bool,
) -> Option<ToolOutcome> {
    let ghost = crate::mcp::resolve::active(world)
        .into_iter()
        .next()
        .expect("A が起きている");
    let (req, pending) = ToolRequest::new(ToolCall::GetActiveGhostList);
    handle_with_env(world, &ghost, args(name, value, layer), req.reply, env_set);
    settle(world);
    try_outcome(&pending)
}

fn set(world: &mut World, name: &str, value: &str, layer: Layer) -> Option<ToolOutcome> {
    let pending = call(world, ToolCall::SetProperty(args(name, value, layer)));
    settle(world);
    try_outcome(&pending)
}

fn get(world: &mut World, name: &str) -> Option<ToolOutcome> {
    try_outcome(&call(
        world,
        ToolCall::GetProperty(get_property::Args {
            property_name: name.to_string(),
            ghost_name: None,
        }),
    ))
}

fn on_disk(rig: &SwitchRig, key: &str) -> Option<String> {
    let roots = ScopeRoots {
        app: Some(rig.app_dir()),
        ..ScopeRoots::default()
    };
    load_scope_raw(PersistScope::App, &roots, &fs_backend())
        .into_iter()
        .find_map(|(k, v)| (k == key).then_some(v))
}

fn alias_folder(rig: &SwitchRig, leaf: &str) -> String {
    let dir = rig.app_dir().join("alias_src").join(leaf);
    std::fs::create_dir_all(&dir).expect("フォルダを作れる");
    dir.to_string_lossy().into_owned()
}

#[test]
fn only_the_three_alias_keys_on_the_app_layer_take_the_alias_path() {
    let hits: Vec<_> = [
        ("areka.alias.ghost", Layer::App),
        ("areka.alias.balloon", Layer::App),
        ("areka.alias.shell", Layer::App),
        ("areka.alias.ghost", Layer::Ghost),
        ("areka.alias.shell", Layer::Balloon),
        ("areka.alias.other", Layer::App),
        ("test.key", Layer::App),
    ]
    .into_iter()
    .map(|(name, layer)| alias_spec(layer, name).map(|s| s.kind))
    .collect();
    assert_eq!(
        hits,
        vec![
            Some(AliasKind::Ghost),
            Some(AliasKind::Balloon),
            Some(AliasKind::Shell),
            None,
            None,
            None,
            None
        ]
    );
}

#[test]
fn a_valid_table_is_written_to_the_app_layer_kept_on_disk_and_read_back() {
    let mut rig = rig();
    let a = alias_folder(&rig, "GhostA");
    let b = alias_folder(&rig, "GhostB");
    let value = format!("{a}|{b}");

    let (answered, events) = capture(|| {
        set_env(
            &mut rig.world,
            "areka.alias.ghost",
            &value,
            Layer::App,
            |_| false,
        )
    });
    let read = get(&mut rig.world, "areka.alias.ghost");
    let disk = on_disk(&rig, "areka.alias.ghost");
    let down = rig.shutdown();

    let written: Vec<_> = events_named(&events, "mcp_set_property_alias_written")
        .into_iter()
        .map(|e| {
            (
                e.field_str("kind").map(str::to_owned),
                e.field("rows").map(str::to_owned),
            )
        })
        .collect();
    assert_eq!(
        (answered, read, disk, written, down),
        (
            Some(outcome::ok(
                "written to the app layer; aliases take effect from the next start"
            )),
            Some(outcome::value(&value)),
            Some(value.clone()),
            vec![(Some("ghost".to_owned()), Some("2".to_owned()))],
            true
        ),
        "（答え・読み返し・ファイルの値・記録・降ろせた）"
    );
}

#[test]
fn refused_rows_are_answered_with_their_reasons_and_nothing_is_written() {
    let mut rig = rig();
    let ok = alias_folder(&rig, "Fine");
    let missing = rig
        .app_dir()
        .join("alias_src")
        .join("Gone")
        .to_string_lossy()
        .into_owned();
    let value = format!("{ok}|relative\\dir|{missing}");

    let (answered, events) = capture(|| {
        set_env(
            &mut rig.world,
            "areka.alias.balloon",
            &value,
            Layer::App,
            |_| false,
        )
    });
    let read = get(&mut rig.world, "areka.alias.balloon");
    let disk = on_disk(&rig, "areka.alias.balloon");
    let down = rig.shutdown();

    let refused: Vec<_> = events_named(&events, "mcp_set_property_alias_refused")
        .into_iter()
        .map(|e| {
            (
                e.field_str("kind").map(str::to_owned),
                e.field("rows").map(str::to_owned),
            )
        })
        .collect();
    assert_eq!(
        (answered, read, disk, refused, down),
        (
            Some(outcome::ng(format!(
                "alias rows refused: relative\\dir (relative); {missing} (missing)"
            ))),
            Some(outcome::ng(NOT_FOUND)),
            None,
            vec![(Some("balloon".to_owned()), Some("2".to_owned()))],
            true
        ),
        "（答え・読み返し・ファイルの値・記録・降ろせた）"
    );
}

#[test]
fn an_alias_environment_variable_refuses_the_write_and_names_the_variable() {
    let mut rig = rig();
    let a = alias_folder(&rig, "Shell1");
    let value = format!("A>{a}");

    let (answered, events) = capture(|| {
        set_env(
            &mut rig.world,
            "areka.alias.shell",
            &value,
            Layer::App,
            |kind| kind == AliasKind::Shell,
        )
    });
    let read = get(&mut rig.world, "areka.alias.shell");
    let disk = on_disk(&rig, "areka.alias.shell");
    let down = rig.shutdown();

    let locked = events_named(&events, "mcp_set_property_alias_env_locked").len();
    assert_eq!(
        (answered, read, disk, locked, down),
        (
            Some(outcome::ng(
                "the alias table is overridden by AREKA_ALIAS_SHELL; nothing was written"
            )),
            Some(outcome::ng(NOT_FOUND)),
            None,
            1,
            true
        ),
        "（答え・読み返し・ファイルの値・記録・降ろせた）"
    );
}

#[test]
fn the_same_key_on_the_ghost_layer_is_refused_as_written_only_by_areka() {
    let mut rig = rig();
    let a = alias_folder(&rig, "GhostA");

    let answered = set(&mut rig.world, "areka.alias.ghost", &a, Layer::Ghost);
    let read = get(&mut rig.world, "areka.alias.ghost");
    let down = rig.shutdown();

    assert_eq!(
        (answered, read, down),
        (
            Some(outcome::ng(format!(
                "{REFUSED} (only areka itself writes it)"
            ))),
            Some(outcome::ng(NOT_FOUND)),
            true
        ),
        "（答え・読み返し・降ろせた）"
    );
}
