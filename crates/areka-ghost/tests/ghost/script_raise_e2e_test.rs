//! 台本の `\![raise]`・`\![notify]` が本番の結線で SHIORI へ届き、返事の台本が今のトークを置き換える通しの試験。

use crate::spine_e2e_test::*;

use areka_ghost::{
    GhostBootOptions, GhostRuntime, ShioriWiring, SystemVarWiring, TickerMode, boot,
};
use areka_kanade::{
    EventId, ExecutionSnapshot, ExecutionStatus, KanadeConfig, ShioriBackend, ShioriCall,
};
use areka_parsers::charset::DefaultEncoding;
use areka_sakura::contract::{CueCommand, TalkCue};
use areka_shiori_client::ExitKind;
use areka_talk::SecurityLevel;
use std::sync::{Arc, Mutex};

fn boot_with(
    root: &std::path::Path,
    backend: ScriptedShioriBackend,
) -> (GhostRuntime, Arc<Mutex<Vec<TalkCue>>>) {
    let sink = RecordingSink::new();
    let records = sink.records();
    let options = GhostBootOptions {
        strict_judges: None,
        ghost_root: root.to_path_buf(),
        default_encoding: DefaultEncoding::Utf8,
        shiori: ShioriWiring::Custom(Box::new(move || {
            Ok(Box::new(backend) as Box<dyn ShioriBackend>)
        })),
        sinks: vec![Box::new(sink)],
        system_vars: SystemVarWiring::Custom(crate::common::test_system_vars()),
        app_profile_dir: None,
        ticker: TickerMode::Disabled,
    };
    (boot(options).expect("boot should succeed"), records)
}

fn texts(records: &Mutex<Vec<TalkCue>>) -> Vec<String> {
    records
        .lock()
        .expect("records mutex poisoned")
        .iter()
        .filter_map(|c| match &c.command {
            CueCommand::Text(t) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

fn get(id: &str, references: &[&str]) -> RecordedCall {
    RecordedCall::Get {
        id: id.to_string(),
        references: references.iter().map(|r| r.to_string()).collect(),
    }
}

#[test]
fn raise_in_boot_greeting_sends_get_with_references_and_empty_reply_keeps_playing() {
    const SHELL_NAME: &str = "RaiseNoReplyShell";
    const GREETING: &str = r#"\0A\![raise,OnX,a,,"b,c"]B\e"#;

    let temp = write_ghost_fixture("RaiseNoReplyGhost", SHELL_NAME);
    let config = KanadeConfig::new(SHELL_NAME, env!("CARGO_PKG_VERSION"));
    let (backend, handle) = boot_script_with(GREETING)
        .get("OnX", Ok(None))
        .notify("OnClose", Ok(()))
        .unload(Ok(ExitKind::Clean))
        .build();
    let (runtime, records) = boot_with(temp.path(), backend);

    let mut now: i64 = 1;
    spin_pumping_ticks(
        "B が再生されなかった",
        &mut now,
        dispatcher_tick(runtime.dispatcher()),
        || texts(&records).iter().any(|t| t == "B"),
    );
    let mut expected = expected_boot_prefix_with(&config, GREETING);
    expected.push(get("OnX", &["a", "", "b,c"]));
    wait_until("OnX の GET が届かなかった", || {
        non_status_calls(&handle).len() >= expected.len()
    });

    assert_eq!(non_status_calls(&handle), expected);
    assert_eq!(texts(&records), ["A", "B"]);

    crate::common::run_bounded_shutdown("shutdown after raise with empty reply", BOUND, runtime);
}

#[test]
fn raise_reply_replaces_greeting_drops_later_raise_and_notify_does_not_stop_the_script() {
    const SHELL_NAME: &str = "RaiseReplaceShell";
    const GREETING: &str = r"\0\![raise,OnX]\![raise,OnZ]\w9B\e";
    const REPLY: &str = r"\0X\![notify,OnY]\w9Y\e";

    let temp = write_ghost_fixture("RaiseReplaceGhost", SHELL_NAME);
    let config = KanadeConfig::new(SHELL_NAME, env!("CARGO_PKG_VERSION"));
    let (backend, handle) = boot_script_with(GREETING)
        .get("OnX", Ok(Some(REPLY.to_string())))
        .notify("OnY", Ok(()))
        .notify("OnClose", Ok(()))
        .unload(Ok(ExitKind::Clean))
        .build();
    let (runtime, records) = boot_with(temp.path(), backend);

    // 時刻を止めたまま置き換えを待ち、古い台本の B の時刻へ進ませない。
    let frozen: i64 = 1;
    let mut scratch = frozen;
    let mut freeze = dispatcher_tick(runtime.dispatcher());
    spin_pumping_ticks(
        "OnX の返事の台本が再生されなかった",
        &mut scratch,
        |_| freeze(frozen),
        || texts(&records).iter().any(|t| t == "X"),
    );

    drop(freeze);

    // Y は古い台本の B より後の時刻なので、Y が出れば古い台本が生きていれば B も出ている。
    let mut now = frozen + 1;
    spin_pumping_ticks(
        "OnY の NOTIFY の後の Y が再生されなかった",
        &mut now,
        dispatcher_tick(runtime.dispatcher()),
        || texts(&records).iter().any(|t| t == "Y"),
    );

    let source = ShioriCall::Get {
        id: EventId::ScriptRaise("OnX".to_string(), SecurityLevel::Local),
        references: Vec::new(),
        status: ExecutionStatus::derive(&ExecutionSnapshot::INACTIVE),
    };
    let mut expected = expected_boot_prefix_with(&config, GREETING);
    expected.extend([
        get("OnX", &[]),
        expected_translate(REPLY, &source),
        RecordedCall::Notify {
            id: "OnY".to_string(),
            references: Vec::new(),
        },
    ]);
    wait_until("OnY の NOTIFY が届かなかった", || {
        non_status_calls(&handle).len() >= expected.len()
    });

    let calls = non_status_calls(&handle);
    assert_eq!(calls, expected);
    assert!(
        !calls
            .iter()
            .any(|c| matches!(c, RecordedCall::Get { id, .. } | RecordedCall::Notify { id, .. } if id == "OnZ")),
        "置き換えられた台本の OnZ は届かない: {calls:?}"
    );
    assert_eq!(texts(&records), ["X", "Y"]);

    crate::common::run_bounded_shutdown("shutdown after raise replaced greeting", BOUND, runtime);
}
