//! 再生の置き場で、知らせの処理を待つ区切りを解く檻。名指された流れだけが、最後の刻みの時刻で続く。

use areka_talk::{FlowId, TalkId};
use dola::time::testing::at_ms;
use log_capture_kit::capture;

use super::tests::{Rig, field_events};
use super::*;

/// 300 ミリ秒の移動の終わりで、知らせの処理を待って止まる命令。
const MOVE: &str = r"\![move,--X=10,--time=300,--event=OnX]";

fn main_flow(id: u64) -> FlowId {
    FlowId::Main(TalkId(id))
}

fn script_flow(id: u64) -> FlowId {
    FlowId::Parallel(ParallelId::Script(TalkId(id)))
}

fn section_flow(talk: u64, index: u32) -> FlowId {
    let talk = TalkId(talk);
    FlowId::Parallel(ParallelId::Section { talk, index })
}

/// 主のトーク・その区間・番号が主のトークと同じ 1 本・別の 1 本の全部を、同じ時刻の区切りで止める。
fn all_waiting() -> Rig {
    let mut rig = Rig::new();
    rig.main(
        1,
        &format!(r"\![parallel,1]{MOVE}\s[31]\_w[9000]\![parallel,0]{MOVE}\s[1]\_w[9000]"),
    );
    rig.parallel(1, &format!(r"\![parallel]{MOVE}\s[11]\_w[9000]"));
    rig.parallel(2, &format!(r"\![parallel]{MOVE}\s[21]\_w[9000]"));
    rig.tick(0);
    rig.tick(1000);
    assert_eq!(rig.take(), Vec::<String>::new(), "区切りの後ろは出ない");
    rig
}

/// 解きは名指された物だけを続ける。主のトーク・その区間・同じ番号の 1 本・別の 1 本を取り違えない。
#[test]
fn release_resumes_only_the_named_flow() {
    let cues = [
        (main_flow(1), "main s1@1000"),
        (section_flow(1, 1), "sec1 s31@1000"),
        (script_flow(1), "p1 s11@1000"),
        (script_flow(2), "p2 s21@1000"),
    ];
    for (flow, cue) in cues {
        let mut rig = all_waiting();
        rig.playback.release(flow, at_ms(1000));
        assert_eq!(rig.take(), [cue], "{flow:?}");
        rig.tick(3000);
        assert_eq!(rig.take(), Vec::<String>::new(), "{flow:?}");
    }
}

/// 解いた流れは、最後の刻みの時刻までに来た合図を、次の刻みを待たずに当てる。その後ろは刻みを待つ。
#[test]
fn released_flow_catches_up_to_the_last_tick() {
    let mut rig = Rig::new();
    rig.parallel(
        11,
        &format!(r"\![parallel]{MOVE}\s[1]\_w[60]\s[2]\_w[60]\s[3]"),
    );
    rig.tick(0);
    rig.tick(1000);
    rig.playback.release(script_flow(11), at_ms(900));
    assert_eq!(rig.take(), ["p11 s1@900", "p11 s2@960"]);
    rig.tick(1020);
    assert_eq!(rig.take(), ["p11 s3@1020", "p11 dropped", "p11 done Ended"]);
}

/// 刻みが戻っても、解いた続きは今までに受けたいちばん後の刻みの時刻まで進む。
#[test]
fn release_after_a_backward_tick_continues_at_the_largest_tick() {
    let mut rig = Rig::new();
    rig.main(1, &format!(r"{MOVE}\s[1]\_w[60]\s[2]\_w[9000]"));
    rig.tick(0);
    rig.tick(1000);
    rig.tick(500);
    rig.playback.release(main_flow(1), at_ms(900));
    assert_eq!(rig.take(), ["main s1@900", "main s2@960"]);
}

/// 前のトークが受けた刻みより前の時刻で始まったトークも、その刻みの時刻までしか進まない。
#[test]
fn tick_plays_only_up_to_its_own_time() {
    let mut rig = Rig::new();
    rig.main(1, r"\s[1]\_w[9000]");
    rig.tick(0);
    rig.tick(1000);
    rig.playback.close_main();
    rig.take();
    rig.main(2, r"\s[2]\_w[100]\s[3]\_w[9000]");
    rig.tick(500);
    assert_eq!(rig.take(), ["main s2@500"]);
    rig.tick(600);
    assert_eq!(rig.take(), ["main s3@600"]);
}

/// 最後の刻みより後の時刻で解いた流れは、その時刻の刻みを待つ。
#[test]
fn release_after_the_last_tick_waits_for_that_time() {
    let mut rig = Rig::new();
    rig.parallel(11, &format!(r"\![parallel]{MOVE}\s[1]\_w[60]"));
    rig.tick(0);
    rig.tick(1000);
    rig.playback.release(script_flow(11), at_ms(1010));
    rig.tick(1009);
    assert_eq!(rig.take(), Vec::<String>::new());
    rig.tick(1010);
    assert_eq!(rig.take(), ["p11 s1@1010"]);
}

/// 主のトークの区切りを解いた続きも、区間を始め、流れの合図と時刻の順に並ぶ。
#[test]
fn released_main_merges_with_the_section_it_starts() {
    let mut rig = Rig::new();
    rig.main(
        1,
        &format!(
            r"{MOVE}\s[1]\![parallel,1]\s[31]\_w[50]\s[32]\![parallel,0]\s[2]\_w[100]\s[3]\_w[900]"
        ),
    );
    rig.tick(0);
    rig.tick(1000);
    rig.playback.release(main_flow(1), at_ms(900));
    assert_eq!(
        rig.take(),
        [
            "main s1@900",
            "sec1 s31@900",
            "main s2@900",
            "sec1 s32@950",
            "sec1 dropped",
            "main s3@1000",
        ]
    );
}

/// 解きは、最初の刻みを待つ流れと主のトークを始めない。次の刻みの時刻で始まる。
#[test]
fn release_does_not_start_what_waits_for_its_first_tick() {
    let mut rig = Rig::new();
    rig.parallel(11, &format!(r"\![parallel]{MOVE}\s[11]\_w[9000]"));
    rig.tick(0);
    rig.tick(1000);
    rig.parallel(12, r"\![parallel]\s[21]\_w[9000]");
    rig.main(1, r"\s[1]\_w[9000]");
    rig.playback.release(script_flow(11), at_ms(1000));
    assert_eq!(rig.take(), ["p11 s11@1000"]);
    rig.tick(1050);
    assert_eq!(rig.take(), ["main s1@1050", "p12 s21@1050"]);
}

/// 区切りより先に届いた解きを流れごとに覚え、着いた時にその流れだけを止めずに続ける。
#[test]
fn early_release_is_kept_for_the_named_flow() {
    let mut rig = Rig::new();
    rig.main(1, &format!(r"{MOVE}\s[1]\_w[9000]"));
    rig.parallel(11, &format!(r"\![parallel]{MOVE}\s[11]\_w[9000]"));
    rig.parallel(12, &format!(r"\![parallel]{MOVE}\s[21]\_w[9000]"));
    rig.tick(0);
    rig.playback.release(script_flow(11), at_ms(10));
    assert_eq!(rig.take(), Vec::<String>::new());
    rig.tick(1000);
    assert_eq!(rig.take(), ["p11 s11@300"]);
}

/// 相手の居ない解きは記録して捨て、ほかの区切りを解かない。流れへの解きだけが流れの識別を記録する。
#[test]
fn release_without_a_target_is_recorded_and_discarded() {
    let mut rig = all_waiting();
    let others = [main_flow(9), script_flow(9), section_flow(9, 1)];
    for flow in others {
        let ((), events) = capture(|| rig.playback.release(flow, at_ms(1000)));
        assert_eq!(rig.take(), Vec::<String>::new(), "{flow:?}");
        let stale = field_events(&events, "release_wait_stale");
        assert_eq!(stale.len(), 1, "{flow:?}: {events:?}");
        assert_eq!(stale[0].level, tracing::Level::DEBUG);
        assert_eq!(stale[0].field("flow").is_some(), flow.parallel().is_some());
        assert_eq!(
            stale[0].field("talk_id").is_some(),
            flow.main_talk().is_some()
        );
    }

    rig.playback.close_main();
    rig.take();
    let ((), events) = capture(|| rig.playback.release(main_flow(1), at_ms(1000)));
    assert_eq!(field_events(&events, "release_wait_stale").len(), 1);
    assert_eq!(rig.take(), Vec::<String>::new());
}
