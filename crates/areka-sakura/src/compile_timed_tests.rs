//! 時間つきの指令の台本の時刻の檻。
//!
//! 1. 待つ形は合図に長さを持たせ、後ろの字と `\w`・`\_w` の時刻をその長さだけ後ろへずらす。
//! 2. 待たない形とほかの汎用の `\!` は長さ 0 で、後ろの時刻を変えない。
//! 3. 知らせの ID つきの同期の `\![move]` だけ、移動の合図の直後に `WaitForRelease` の区切りを
//!    1 つ置く（移動の終わりの時刻・後ろの合図より先に並ぶ）。

use super::test_support::compile;
use super::{BarrierKind, Cue, CuePayload, TimeDelta, TimeSpan};
use crate::duration::ms_to_span;
use dola::time::testing::delta_ms;

/// 後ろに字と `\w`・`\_w` を持つ台本の尻尾。
const TAIL: &str = r"あ\w2い\_w[100]う";

fn cues_of(script: &str) -> Vec<Cue> {
    compile(&areka_parsers::sakura::parse(script))
        .sheet
        .cues()
        .to_vec()
}

/// `name` の汎用キャリアの位置。
fn carrier_index(cues: &[Cue], name: &str) -> usize {
    cues.iter()
        .position(|c| {
            matches!(&c.payload, CuePayload::Command(cmd)
                if cmd.as_command_carrier().is_some_and(|(n, _)| n == name))
        })
        .unwrap_or_else(|| panic!("{name} のキャリアが無い"))
}

fn release_barriers(cues: &[Cue]) -> Vec<usize> {
    cues.iter()
        .enumerate()
        .filter(|(_, c)| matches!(c.payload, CuePayload::Barrier(BarrierKind::WaitForRelease)))
        .map(|(i, _)| i)
        .collect()
}

/// `directive + TAIL` を、指令を長さ 0 の `\![nosuch]` に替えた台本と比べ、指令の合図の長さと
/// 後ろの合図の時刻のずれを返す（ずれは全部同じであることも確かめる）。
fn wait_and_shift(directive: &str, name: &str) -> (TimeSpan, TimeDelta) {
    let script = format!("{directive}{TAIL}");
    let timed = cues_of(&script);
    let base = cues_of(&format!(r"\![nosuch]{TAIL}"));
    let at = carrier_index(&timed, name);
    assert_eq!(at, carrier_index(&base, "nosuch"), "{script}: 指令の位置");
    let tail_timed: Vec<&Cue> = timed[at + 1..]
        .iter()
        .filter(|c| matches!(c.payload, CuePayload::Command(_)))
        .collect();
    let tail_base = &base[at + 1..];
    assert_eq!(
        tail_timed.len(),
        tail_base.len(),
        "{script}: 後ろの合図の数"
    );
    assert_eq!(tail_timed.len(), 5, "{script}: 字 3 つと待ち 2 つ");
    let shift = tail_timed[0].start_time - tail_base[0].start_time;
    for (t, b) in tail_timed.iter().zip(tail_base) {
        assert_eq!(t.start_time - b.start_time, shift, "{script}: 同じずれ");
        assert_eq!(t.duration, b.duration, "{script}: 後ろの長さは変わらない");
    }
    (timed[at].duration, shift)
}

#[test]
fn waiting_forms_shift_the_rest_by_their_length() {
    let cases = [
        (r"\![move,10,20,300]", "move"),
        (r"\![move,--X=10,--Y=20,--time=300]", "move"),
        (r"\![move,--X=10,--time=300,--event=a]", "move"),
        (r"\![set,alpha,50,300,--wait]", "set"),
        (r"\![set,alpha,50,--time=300,--wait]", "set"),
        (r"\![set,scaling,50,60,300,--wait]", "set"),
        (r"\![set,scaling,50,--time=300,--wait]", "set"),
    ];
    for (directive, name) in cases {
        let (wait, shift) = wait_and_shift(directive, name);
        assert_eq!(wait, ms_to_span(300), "{directive}: 合図の長さ");
        assert_eq!(shift, delta_ms(300), "{directive}: 後ろのずれ");
    }
}

#[test]
fn non_waiting_forms_keep_the_rest_in_place() {
    let cases = [
        (r"\![move,10,20]", "move"),
        (r"\![move,10,20,0]", "move"),
        (r"\![moveasync,10,20,300]", "moveasync"),
        (r"\![moveasync,--X=10,--time=300,--event=a]", "moveasync"),
        (r"\![moveasync,cancel]", "moveasync"),
        (r"\![set,alpha,50,300]", "set"),
        (r"\![set,alpha,50,--time=300]", "set"),
        (r"\![set,alpha,50,--wait]", "set"),
        (r"\![set,scaling,50,60,300]", "set"),
        (r"\![set,choicetimeout,300]", "set"),
        (r"\![open,readme]", "open"),
    ];
    for (directive, name) in cases {
        let (wait, shift) = wait_and_shift(directive, name);
        assert_eq!(wait, TimeSpan::ZERO, "{directive}: 合図の長さ");
        assert_eq!(shift, delta_ms(0), "{directive}: 後ろのずれ");
    }
}

#[test]
fn sync_move_with_event_places_one_release_barrier_after_the_move() {
    for script in [
        format!(r"\![move,--X=10,--time=300,--event=a]{TAIL}"),
        format!(r"\![move,--X=10,--time=300,--async=a]{TAIL}"),
        format!(r"\![move,--X=10,--event=a]{TAIL}"),
    ] {
        let cues = cues_of(&script);
        let at = carrier_index(&cues, "move");
        assert_eq!(
            release_barriers(&cues),
            [at + 1],
            "{script}: 移動の直後に 1 つ"
        );
        let barrier = &cues[at + 1];
        assert_eq!(
            barrier.start_time,
            cues[at].start_time + cues[at].duration,
            "{script}: 移動の終わりの時刻"
        );
        assert_eq!(barrier.duration, TimeSpan::ZERO, "{script}: 区切りの長さ");
        assert_eq!(barrier.actor, cues[at].actor, "{script}: 同じスコープ");
        assert!(
            cues[at + 2].start_time >= barrier.start_time,
            "{script}: 後ろの合図は区切りより前に来ない"
        );
    }
}

#[test]
fn no_release_barrier_without_event_or_for_moveasync() {
    for directive in [
        r"\![move,--X=10,--time=300]",
        r"\![move,10,20,300]",
        r"\![moveasync,--X=10,--time=300,--event=a]",
        r"\![moveasync,--X=10,--time=300,--async=a]",
        r"\![set,alpha,50,--time=300,--wait]",
    ] {
        let cues = cues_of(&format!("{directive}{TAIL}"));
        assert!(
            release_barriers(&cues).is_empty(),
            "{directive}: 区切りは無い"
        );
    }
}
