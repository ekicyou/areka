//! 名前で書く 2 つの口（MCP の `set_property` と台本の `\![set,property]`）が、書けない名前を同じ区分で断る。
//!
//! 1 体のゴーストで、起動の台本が書いて読み返し、続けて MCP が同じ名前を書いて読み返す。
//! 区分は sylphya が断りごとに 1 件出す SET の warn の文で突き合わせる（口ごとに 1 件・同じ文・読めない名前の読みの warn は数えない）。
//! 台本の書きの済みは、後ろの `\![get,property]` が書きの列を待ち合わせてから送るイベントで知る。

use std::sync::mpsc::{self, Sender};
use std::time::Instant;

use areka_mcp::ToolOutcome;
use areka_mcp::tools::{ToolCall, ToolRequest, get_property, outcome, set_property};
use areka_runtime::spine::{RecordedCall, SPIN_WAIT};
use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use areka_sylphya::keytable::{ByName, KEY_TABLE, Refusal, rule_of};
use log_capture_kit::capture;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use crate::sample_test_support::switch_rig;

const NOT_FOUND: &str = "Cannot find such property name.";

fn rig_with(on_boot: String) -> (SwitchRig, Sender<ToolRequest>) {
    let fake = FakeShiori::Scripted(Box::new(move || {
        standard_script(&on_boot)
            .get("OnGhostChanged", Ok(None))
            .get("OnBefore", Ok(None))
            .get("OnAfter", Ok(None))
    }));
    let mut rig = switch_rig(vec![("A", fake)]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.wire_app_memory();
    rig.plant_boot_record("A");
    rig.boot("A");
    let (requests, inbox) = mpsc::channel();
    crate::mcp::install(&mut rig.world, inbox);
    (rig, requests)
}

/// 受け口へ 1 件送り、答えが届くまで汲む（届かなければ None）。
pub(crate) fn ask(
    rig: &mut SwitchRig,
    requests: &Sender<ToolRequest>,
    call: ToolCall,
) -> Option<ToolOutcome> {
    let (req, pending) = ToolRequest::new(call);
    requests.send(req).expect("受け口が居る");
    let deadline = Instant::now() + SPIN_WAIT;
    loop {
        crate::mcp::drain(&mut rig.world);
        if let Some(answer) = pending.try_answer().ok().flatten() {
            return Some(answer.outcome);
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::yield_now();
    }
}

pub(crate) fn references_of(rig: &SwitchRig, event: &str) -> Option<Vec<String>> {
    rig.calls("A")
        .into_iter()
        .flatten()
        .find_map(|call| match call {
            RecordedCall::Get { id, references } if id == event => Some(references),
            _ => None,
        })
}

#[test]
fn both_ports_refuse_the_same_unwritable_names_with_the_same_class_and_write_nothing() {
    let names = [
        ("currentghost.scope(0).surface.num", Refusal::RuntimeCommand),
        ("currentghost.sound(bgm.wav).pause", Refusal::RuntimeCommand),
        ("a..b", Refusal::Unreadable),
    ];
    for (name, class) in names {
        assert_eq!(
            rule_of(KEY_TABLE, name).by_name,
            ByName::Refused(class),
            "（{name} の鍵の表の区分）"
        );
        let script = format!(
            r"\0A\![get,property,OnBefore,{name}]\![set,property,{name},9]\![get,property,OnAfter,{name}]\e"
        );
        let ((mut rig, played, script_read, mcp_before, answered, mcp_after), events) =
            capture(|| {
                let (mut rig, requests) = rig_with(script);
                let played = rig.pump_talking_until(|rig| references_of(rig, "OnAfter").is_some());
                let script_read = (
                    references_of(&rig, "OnBefore"),
                    references_of(&rig, "OnAfter"),
                );
                let get = |name: &str| {
                    ToolCall::GetProperty(get_property::Args {
                        property_name: name.to_string(),
                        ghost_name: None,
                    })
                };
                let mcp_before = ask(&mut rig, &requests, get(name));
                let answered = ask(
                    &mut rig,
                    &requests,
                    ToolCall::SetProperty(set_property::Args {
                        property_name: name.to_string(),
                        value: "9".to_string(),
                        layer: set_property::Layer::Ghost,
                        ghost_name: None,
                    }),
                );
                let mcp_after = ask(&mut rig, &requests, get(name));
                (rig, played, script_read, mcp_before, answered, mcp_after)
            });
        let down = rig.shutdown();

        let refusal_warns: Vec<String> = events
            .iter()
            .filter(|e| {
                e.level == tracing::Level::WARN
                    && e.target.starts_with("areka_sylphya")
                    && e.field_str("key") == Some(name)
                    && e.message().starts_with("SET on")
            })
            .map(|e| e.message().to_owned())
            .collect();
        let expected_answer = match class {
            Refusal::Unreadable => "this property cannot be written by name".to_owned(),
            _ => {
                "this property cannot be written by name (reserved as a runtime command)".to_owned()
            }
        };
        let unchanged = mcp_before != Some(outcome::value("9"))
            && mcp_after == mcp_before
            && script_read.0.is_some()
            && script_read.0 == script_read.1
            && script_read.1 != Some(vec!["9".to_owned()]);
        assert_eq!(
            (played, answered, unchanged, refusal_warns.len(), down),
            (true, Some(outcome::ng(expected_answer)), true, 2, true),
            "（{name}: 台本が読み返しまで進んだ・MCP の答え・値が変わらない・断りの warn の数・降ろせた）{script_read:?} {mcp_before:?} {mcp_after:?}"
        );
        assert_eq!(
            refusal_warns[0], refusal_warns[1],
            "（{name}: 台本の口と MCP の口が同じ区分で断る）"
        );
        if class == Refusal::Unreadable {
            assert_eq!(mcp_after, Some(outcome::ng(NOT_FOUND)), "（{name}）");
        }
    }
}
