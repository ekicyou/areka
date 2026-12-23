//! 起動の材料の流れ用の受け手が流れに使われ、シェル・バルーンの切り替えの道で流れが止まらないことのテスト。

use super::*;
use std::time::Duration;

use areka_actor::reply_channel;
use areka_sakura::contract::{CueCommand, CueSink, StartTalk, TalkCue, TalkId};
use dola::time::testing::at_ms;
use temp_path_kit::TempPath;

use crate::test_support::{fake_options, shutdown_bounded, write_ghost};

const WAIT: Duration = Duration::from_secs(10);

/// サーフェスの合図の番号を、並びの名前つきで知らせる受け手。
#[derive(Clone)]
struct SurfaceProbe(&'static str, Sender<(&'static str, String)>);

impl CueSink for SurfaceProbe {
    fn emit(&mut self, cue: TalkCue) {
        if let CueCommand::Emote { key } = cue.command {
            let _ = self.1.send((self.0, key));
        }
    }
}

/// 台詞の切れ目の待ち・差し替えの知らせのトーク・シェルとバルーンの置き場の書き換えの後も、
/// 流れは続きの合図を流れ用の受け手へ配る。
#[test]
fn a_flow_survives_the_shell_and_balloon_switch() {
    let temp = TempPath::new("ghost-runtime-parallel-switch");
    let root = temp.path().to_path_buf();
    write_ghost(&root);
    let (seen_tx, seen) = mpsc::channel();
    let (notice_tx, notice_rx) = mpsc::channel();
    let options = GhostBootOptions {
        sinks: vec![Box::new(SurfaceProbe("main", seen_tx.clone()))],
        parallel_sinks: vec![Box::new(SurfaceProbe("flow", seen_tx))],
        ..fake_options(root.clone())
    };
    let mut runtime = boot_with_kanade_stop(options, Some(notice_tx)).expect("boot");
    while !matches!(
        notice_rx.recv_timeout(WAIT).expect("kanade が定常に入る"),
        KanadeNotice::Steady
    ) {}
    let send = |runtime: &GhostRuntime, msg| {
        runtime.dispatcher().send(msg).expect("dispatcher alive");
    };
    let next = || seen.recv_timeout(WAIT).expect("合図が届く");

    send(
        &runtime,
        DispatcherMsg::StartParallel(StartTalk::new(
            TalkId(900),
            r"\![parallel]\s[31]\_w[500]\s[32]\e",
        )),
    );
    send(&runtime, DispatcherMsg::Tick { now: at_ms(0) });
    assert_eq!(next(), ("flow", "31".to_string()));

    let (reply, gap) = reply_channel();
    runtime
        .kanade()
        .send(KanadeMsg::AwaitTalkGap { raise: None, reply })
        .expect("kanade alive");
    assert!(
        matches!(
            gap.recv_timeout(WAIT).expect("切れ目の結果が届く"),
            areka_kanade::TalkGap::Reached { .. }
        ),
        "流れは台詞の切れ目を塞がない"
    );
    let shell = root.join("shell").join("B");
    runtime.set_shell_dir(
        shell.clone(),
        crate::sylphya_wiring::profile_areka_root(&shell),
    );
    runtime.set_balloon_dir(&root.join("balloon"));
    send(
        &runtime,
        DispatcherMsg::Start(StartTalk::new(TalkId(901), r"\s[1]\e")),
    );
    send(&runtime, DispatcherMsg::Tick { now: at_ms(100) });
    assert_eq!(next(), ("main", "1".to_string()));
    send(&runtime, DispatcherMsg::Tick { now: at_ms(600) });
    assert_eq!(next(), ("flow", "32".to_string()));

    shutdown_bounded(runtime);
}
