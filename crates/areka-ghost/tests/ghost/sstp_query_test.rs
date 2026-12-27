//! 組つきの問い合わせ（`SstpQuery`）が、本番の起動の結線で応答の事実を持って返る e2e。

use std::time::Instant;

use crate::spine_e2e_test::*;

use areka_ghost::{GhostBootOptions, ShioriWiring, SystemVarWiring, TickerMode, boot};
use areka_kanade::pass_thru::PassThru;
use areka_kanade::sstp::SstpQueryOutcome;
use areka_kanade::{KanadeMsg, ShioriBackend, SstpQuery};
use areka_parsers::charset::DefaultEncoding;
use areka_shiori_client::ExitKind;

#[test]
fn sstp_query_over_the_boot_wiring_is_answered_with_status_200() {
    const SCRIPT: &str = r"\0answer\e";

    let temp = write_ghost_fixture("SstpQueryGhost", "SstpQueryShell");
    let (backend, _handle) = boot_script()
        .get("OnQueryProbe", Ok(Some(SCRIPT.to_string())))
        .notify("OnClose", Ok(()))
        .unload(Ok(ExitKind::Clean))
        .build();
    let runtime = boot(GhostBootOptions {
        strict_judges: None,
        ghost_root: temp.path().to_path_buf(),
        default_encoding: DefaultEncoding::Utf8,
        shiori: ShioriWiring::Custom(Box::new(move || {
            Ok(Box::new(backend) as Box<dyn ShioriBackend>)
        })),
        parallel_sinks: Vec::new(),
        sinks: vec![Box::new(RecordingSink::new())],
        system_vars: SystemVarWiring::Custom(crate::common::test_system_vars()),
        app_profile_dir: None,
        ticker: TickerMode::Disabled,
    })
    .expect("boot should succeed");

    // 起動の手順の途中で断られたら、挨拶の時刻を進めて送り直す。
    let mut tick = dispatcher_tick(runtime.dispatcher());
    let mut now: i64 = 1;
    let mut outcome = SstpQueryOutcome::NotAccepted;
    let until = Instant::now() + BOUND;
    while outcome == SstpQueryOutcome::NotAccepted && Instant::now() < until {
        tick(now);
        now += 1;
        std::thread::yield_now();
        let (reply, received) = areka_actor::reply_channel();
        runtime
            .kanade()
            .send(KanadeMsg::SstpQuery(SstpQuery {
                event: "OnQueryProbe".to_string(),
                references: Vec::new(),
                pass_thru: PassThru::mcp(Vec::new()).expect("空の組"),
                reply,
            }))
            .expect("kanade alive");
        outcome = received.recv_timeout(BOUND).expect("問い合わせの結果");
    }
    drop(tick);

    assert!(
        matches!(
            &outcome,
            SstpQueryOutcome::Answered(answer)
                if answer.status == 200 && answer.script.as_deref() == Some(SCRIPT)
        ),
        "{outcome:?}"
    );

    crate::common::run_bounded_shutdown("shutdown after sstp query", BOUND, runtime);
}
