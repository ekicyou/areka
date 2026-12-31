//! 台本を本物の再生機で最後まで流す足場。残った記録は呼ぶ側が捕まえる。

use std::sync::{Arc, mpsc};

use areka_ghost::dispatcher::DispatcherMsg;
use areka_sakura::strict::StrictHooks;
use areka_sakura::{SakuraMsg, SystemVarSnapshot, talk_handler};
use areka_talk::{StartTalk, TalkId};
use dola::cue::CueSink;

use crate::strict_judges::ArekaStrictJudges;

/// 台本を呼んだスレッドの上で最後まで再生する。
pub fn replay(script: &str, strict: bool, sinks: Vec<Box<dyn CueSink + Send>>) {
    let (tx, _rx) = mpsc::channel::<DispatcherMsg>();
    let hooks = StrictHooks {
        ghost: "A".into(),
        judges: Arc::new(ArekaStrictJudges::canonical()),
    };
    let mut handle = talk_handler(sinks, SystemVarSnapshot::default(), tx, Some(hooks));
    let mut flow = handle(SakuraMsg::Start(StartTalk {
        strict,
        ..StartTalk::new(TalkId(1), script)
    }));
    for second in 0..60 {
        if flow.is_break() {
            return;
        }
        flow = handle(SakuraMsg::Tick(dola::time::testing::at_ms(second * 1_000)));
    }
    panic!("再生が終わらない: {script}");
}
