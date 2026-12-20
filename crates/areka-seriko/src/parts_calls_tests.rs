//! 入れ子の部品の刻みと合図で働きのコマを当てる結合のテスト。部品の中の `start` と `stop` が一番上と同じ規則で働く。
//!
//! 一番上 0 が element定義で部品 100 を置き、1 は何も置かない。刻みは `on_tick(now)`、乱数は
//! 注入列で、どちらも決定論。

use crate::looper::LoopRuntime;
use crate::looper::tests::{cfg, counting_rng, part_clock};
use crate::parts::PartAnim;
use crate::resolve::SurfaceTarget;
use crate::state::{ScopeStates, Slot};
use crate::table::AnimationTable;
use crate::test_support::{capture_logs, empty_states, part_frames, scope, table_of};
use crate::timeline::LoopRng;
use dola::TimePoint;
use dola::time::testing::at_ms;

/// 部品の中の絵の面（中身は空）。
const SURFACES: &str = "surface1\n{\n}\nsurface101\n{\n}\nsurface102\n{\n}\n\
    surface110\n{\n}\nsurface111\n{\n}\nsurface120\n{\n}\n";

/// 面 0 が部品 100 を置く。`anims` は部品 100 の animation の行。
fn shell(anims: &str) -> AnimationTable {
    let text = format!(
        "surface0\n{{\nelement0,overlay,100,0,0\n}}\nsurface100\n{{\n{anims}}}\n{SURFACES}"
    );
    table_of(&text)
}

/// シェルの面 0 を出した状態のランタイム（選びの乱数は `pick` を返し続ける）。
fn shown(anims: &str, lottery: LoopRng, pick: u32) -> (LoopRuntime, ScopeStates) {
    let mut config = cfg(shell(anims), lottery);
    config.pick_rng = Box::new(move |_bound| pick);
    let mut states = empty_states();
    states.apply(&scope(), SurfaceTarget::Show(0));
    (LoopRuntime::new(config), states)
}

/// 部品 100 の animation `id` の欄の絵（載っていなければ `None`）。
fn part_cell(states: &ScopeStates, id: u32) -> Option<u32> {
    part_cell_of(states.current_pattern(&scope(), Slot::Shell), id)
}

/// 面を `sid` へ切り替える（アクターと同じ順・出来事の時刻は `at_ms`）。
fn switch(rt: &mut LoopRuntime, states: &mut ScopeStates, sid: u32, at: TimePoint) {
    let left = states.surface_of(&scope(), Slot::Shell).unwrap_or_default();
    states.apply(&scope(), SurfaceTarget::Show(sid));
    rt.on_surface_changed(
        &scope(),
        Slot::Shell,
        left,
        crate::stop_log::StopCause::SurfaceChanged,
        at,
    );
    rt.refresh(&scope(), Slot::Shell, at, states);
}

/// 「．さくら」の形を部品の中に: 抽選で動く animation2 が `alternativestart,(0,1)` で呼ぶ。
const ALTERNATIVE: &str = "animation0.interval,never\n\
    animation0.pattern0,overlay,101,0,0,0\n\
    animation0.pattern1,overlay,102,200,0,0\n\
    animation0.pattern2,overlay,101,1000,0,0\n\
    animation1.interval,never\n\
    animation1.pattern0,overlay,110,0,0,0\n\
    animation1.pattern1,overlay,111,200,0,0\n\
    animation1.pattern2,overlay,110,1000,0,0\n\
    animation2.interval,random,2\n\
    animation2.pattern0,overlay,120,200,0,0\n\
    animation2.pattern1,alternativestart,(0,1)\n";

/// 部品の中の `alternativestart` も、選んだ相手を呼び出しの予定の時刻に頭から始め、相手の今のコマを
/// 同じ刻みに載せる。呼んだ側は働きのコマが今のコマでも前の描くコマを残す。
#[test]
fn alternativestart_inside_a_part_starts_the_pick_at_call_time() {
    for (pick, target, other) in [(0, 0, 1), (1, 1, 0)] {
        let (lottery, probe) = counting_rng(&[0]);
        let (mut rt, mut states) = shown(ALTERNATIVE, lottery, pick);
        rt.on_tick(at_ms(0), &mut states);
        rt.on_tick(at_ms(1000), &mut states); // animation2 が 1000 に始まる。呼び出しは 1200。
        assert_eq!(part_cell(&states, target), None);

        rt.on_tick(at_ms(1500), &mut states); // 遅れた刻み: 相手は 1200 に始まり、経過 300 で 2 枚目。
        assert_eq!(part_cell(&states, target), Some(102 + 9 * target));
        assert_eq!(part_cell(&states, other), None);
        assert_eq!(part_cell(&states, 2), Some(120), "呼んだ側は前の絵を残す");
        assert_eq!(probe.lock().unwrap().calls, 1, "選びは抽選の乱数を引かない");

        rt.on_tick(at_ms(2500), &mut states); // 相手の経過 1300: 3 枚目。
        assert_eq!(part_cell(&states, target), Some(101 + 9 * target));
    }
}

/// 部品の中の `stop` の見え方は `-1` と同じ（相手の欄と時計が外れる・呼んだ側は残る）。
#[test]
fn stop_inside_a_part_looks_the_same_as_minus_one() {
    const STOP: &str = "animation0.interval,random,2\n\
        animation0.pattern0,overlay,101,0,0,0\n\
        animation0.pattern1,overlay,102,5000,0,0\n\
        animation1.interval,random,2\n\
        animation1.pattern0,overlay,120,300,0,0\n\
        animation1.pattern1,stop,0\n";
    const MINUS_ONE: &str = "animation0.interval,random,2\n\
        animation0.pattern0,overlay,101,0,0,0\n\
        animation0.pattern1,overlay,-1,300,0,0\n\
        animation1.interval,random,2\n\
        animation1.pattern0,overlay,120,300,0,0\n";
    let run = |anims: &str| {
        let (lottery, _probe) = counting_rng(&[0, 0]);
        let (mut rt, mut states) = shown(anims, lottery, 0);
        [0, 1000, 1200, 1300, 1400]
            .map(at_ms)
            .map(|t| {
                let cmds = rt.on_tick(t, &mut states);
                (cmds, states.current_pattern(&scope(), Slot::Shell).clone())
            })
            .to_vec()
    };
    let stop = run(STOP);
    assert_eq!(part_cell_of(&stop[2].1, 0), Some(101), "1200 は止める前");
    assert_eq!(part_cell_of(&stop[3].1, 0), None, "1300 で止まる");
    assert_eq!(part_cell_of(&stop[3].1, 1), Some(120), "呼んだ側は残る");
    assert_eq!(stop, run(MINUS_ONE));
}

fn part_cell_of(pattern: &areka_emo_compose::PatternState, id: u32) -> Option<u32> {
    part_frames(pattern, 100)
        .into_iter()
        .find(|&(a, _)| a == id)
        .map(|(_, f)| f)
}

/// 部品の中で止めた `always` も、面を出すまで始め直さない。面を出したら印が消え、次の刻みの時刻で
/// 頭から始まる。
#[test]
fn stopped_always_inside_a_part_stays_stopped_until_the_surface_is_shown() {
    const STOP_ALWAYS: &str = "animation0.interval,always\n\
        animation0.pattern0,overlay,101,100,0,0\n\
        animation0.pattern1,overlay,102,100,0,0\n\
        animation1.interval,random,2\n\
        animation1.pattern0,overlay,120,100,0,0\n\
        animation1.pattern1,stop,0\n";
    let (lottery, _probe) = counting_rng(&[0]);
    let (mut rt, mut states) = shown(STOP_ALWAYS, lottery, 0);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(950), &mut states);
    assert_eq!(part_cell(&states, 0), Some(101), "always は 0 から回る");
    rt.on_tick(at_ms(1000), &mut states); // animation1 が始まる。止めは 1100。
    rt.on_tick(at_ms(1100), &mut states);
    assert_eq!(part_cell(&states, 0), None);
    for t in [at_ms(1150), at_ms(1250), at_ms(2500), at_ms(3000)] {
        rt.on_tick(t, &mut states);
        assert_eq!(part_cell(&states, 0), None, "{t} でも止まったまま");
    }
    assert!(
        rt.on_surface_shown(&scope(), Slot::Shell),
        "部品の印を消した"
    );
    assert!(
        !rt.on_surface_shown(&scope(), Slot::Shell),
        "消す印はもう無い"
    );
    rt.on_tick(at_ms(3050), &mut states); // 3050 に頭から: 最初の待ちの前は何も出さない。
    assert_eq!(part_cell(&states, 0), None);
    rt.on_tick(at_ms(3160), &mut states);
    assert_eq!(part_cell(&states, 0), Some(101), "3050 から 110 ms");
}

/// 合図の時刻の更新でも、頭のコマを置く前に部品の働きのコマを当てる（呼ばれた相手の頭のコマが
/// その評価の絵に載る）。
#[test]
fn refresh_applies_part_calls_at_the_event_time() {
    const CALLER: &str = "animation0.interval,always\n\
        animation0.pattern0,start,1\n\
        animation0.pattern1,overlay,120,100,0,0\n\
        animation1.interval,never\n\
        animation1.pattern0,overlay,110,0,0,0\n\
        animation1.pattern1,overlay,111,500,0,0\n";
    let (lottery, _probe) = counting_rng(&[]);
    let (mut rt, mut states) = shown(CALLER, lottery, 0);
    rt.refresh(&scope(), Slot::Shell, at_ms(700), &mut states);
    assert_eq!(part_cell(&states, 1), Some(110), "呼ばれた相手の頭のコマ");
    assert_eq!(
        part_cell(&states, 0),
        None,
        "1 周目の頭が働きのコマなら欄を外す"
    );
    // 周ごとの呼び出しで相手は 800・…・1200 に頭からやり直す。呼んだ側は周の頭（前の周の 120）。
    rt.on_tick(at_ms(1250), &mut states);
    assert_eq!(part_cell(&states, 1), Some(110));
    assert_eq!(part_cell(&states, 0), Some(120));
}

/// 呼ばれるだけ（`never`）の部品の時計は、部品が見えない間も捨てず（抽選で始まった再生と同じ・
/// 見えなかった間も進んでいた扱い）、また見えた刻みに開始からの経過のコマを出す。
#[test]
fn called_never_clock_survives_while_the_part_is_hidden() {
    const CALLED: &str = "animation0.interval,never\n\
        animation0.pattern0,overlay,101,0,0,0\n\
        animation0.pattern1,overlay,102,1000,0,0\n\
        animation0.pattern2,overlay,101,5000,0,0\n\
        animation2.interval,random,2\n\
        animation2.pattern0,overlay,120,200,0,0\n\
        animation2.pattern1,start,0\n";
    let (lottery, _probe) = counting_rng(&[0]);
    let (mut rt, mut states) = shown(CALLED, lottery, 0);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);
    rt.on_tick(at_ms(1300), &mut states); // 1200 に animation0 が始まる。
    assert_eq!(part_cell(&states, 0), Some(101));
    switch(&mut rt, &mut states, 1, at_ms(1400)); // 部品 100 は見えない。
    rt.on_tick(at_ms(1500), &mut states);
    assert_eq!(part_cell(&states, 0), None);
    switch(&mut rt, &mut states, 0, at_ms(2500)); // また見える: 1200 からの経過 1300 で 2 枚目。
    assert_eq!(part_cell(&states, 0), Some(102));
}

/// 部品の中の `move` もキャラクター全体のずれになる（シェルのずれの命令）。
#[test]
fn move_inside_a_part_becomes_the_character_shift() {
    const MOVE: &str = "animation0.interval,random,2\n\
        animation0.pattern0,overlay,101,0,0,0\n\
        animation0.pattern1,move,0,100,0,9\n";
    let (lottery, _probe) = counting_rng(&[0]);
    let (mut rt, mut states) = shown(MOVE, lottery, 0);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);
    assert_eq!(
        rt.on_tick(at_ms(1100), &mut states),
        vec![crate::DisplayCommand::MoveShift {
            scope: scope(),
            x: 0,
            y: 9
        }]
    );
}

/// 部品の再生が末尾に着く刻みに抽選が当たっても、その刻みまでの働きのコマを先に当てる。
#[test]
fn last_action_frame_in_a_part_on_the_ending_tick_is_not_lost_to_the_lottery() {
    const ENDING: &str = "animation0.interval,random,2\n\
        animation0.pattern0,overlay,101,0,0,0\n\
        animation0.pattern1,overlay,102,1000,0,0\n\
        animation0.pattern2,start,1\n\
        animation1.interval,never\n\
        animation1.pattern0,overlay,110,0,0,0\n";
    let (lottery, _probe) = counting_rng(&[0, 0]);
    let (mut rt, mut states) = shown(ENDING, lottery, 0);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states); // animation0 が 1000 に始まる。start,1 は 2000。
    rt.on_tick(at_ms(2000), &mut states);
    assert_eq!(
        part_cell(&states, 1),
        Some(110),
        "2000 に animation1 が始まる"
    );
}

/// 部品の `periodic` の次の回の時刻と、前の回の終わりの働きのコマが重なっても、前の回のコマを先に
/// 当ててから同じ時刻に始め直す（回を飛ばさない・一番上と同じ順）。
#[test]
fn last_action_frame_in_a_part_on_the_periodic_restart_tick_is_not_lost() {
    const PERIODIC: &str = "animation0.interval,periodic,1\n\
        animation0.pattern0,overlay,101,0,0,0\n\
        animation0.pattern1,overlay,102,1000,0,0\n\
        animation0.pattern2,start,1\n\
        animation1.interval,never\n\
        animation1.pattern0,overlay,110,0,0,0\n\
        animation1.pattern1,overlay,111,500,0,0\n";
    let (lottery, _probe) = counting_rng(&[]);
    let (mut rt, mut states) = shown(PERIODIC, lottery, 0);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states); // periodic は 1000 に鳴る。start,1 は 2000。
    assert_eq!(part_cell(&states, 0), Some(101));
    assert_eq!(part_cell(&states, 1), None);
    rt.on_tick(at_ms(2000), &mut states);
    assert_eq!(part_cell(&states, 1), Some(110), "前の回の start,1");
    assert_eq!(part_cell(&states, 0), Some(101), "回を飛ばさず頭から");
}

/// 遅れた刻みでも、部品の引き金の開始と働きのコマは時刻の順に当たる: 2000 に始まる 1 は 2470 の
/// `stop,1` で止まり、0 は 3000 に始まる（一番上と同じ）。
#[test]
fn part_trigger_starts_and_calls_in_a_late_tick_run_in_time_order() {
    const LATE: &str = "animation0.interval,periodic,3\n\
        animation0.pattern0,overlay,120,0,0,0\n\
        animation0.pattern1,overlay,130,5000,0,0\n\
        animation1.interval,periodic,2\n\
        animation1.pattern0,overlay,110,0,0,0\n\
        animation1.pattern1,overlay,111,5000,0,0\n\
        animation2.interval,runonce\n\
        animation2.pattern0,overlay,101,2470,0,0\n\
        animation2.pattern1,stop,1\n";
    let (lottery, _probe) = counting_rng(&[]);
    let (mut rt, mut states) = shown(LATE, lottery, 0);
    rt.on_tick(at_ms(0), &mut states); // 部品 100 が見え、2 が 0 に鳴る。
    rt.on_tick(at_ms(3100), &mut states); // 1 は 2000・stop,1 は 2470・0 は 3000。
    assert_eq!(part_cell(&states, 1), None, "2470 に止まる");
    assert_eq!(part_cell(&states, 0), Some(120), "0 は 3000 に始まる");
    assert_eq!(
        part_clock(&rt, Slot::Shell, 100, 0),
        Some(PartAnim::Playing {
            started_at: at_ms(3000),
            acts_through: Some(at_ms(3100)),
            pace: crate::pace::Pace::REST,
        }),
        "3000 に始め、3100 まで当てた"
    );
}

/// 部品の引き金の「再生中か」も、開始の時刻までの働きのコマを当てた後で測る（1970 に止められた 0 は
/// 2000 に再生中でないので鳴る）。
#[test]
fn part_periodic_stopped_by_a_call_before_its_boundary_restarts_at_the_boundary() {
    const STOPPED: &str = "animation0.interval,periodic,1\n\
        animation0.pattern0,overlay,120,0,0,0\n\
        animation0.pattern1,overlay,130,1500,0,0\n\
        animation2.interval,runonce\n\
        animation2.pattern0,overlay,101,1970,0,0\n\
        animation2.pattern1,stop,0\n";
    let (lottery, _probe) = counting_rng(&[]);
    let (mut rt, mut states) = shown(STOPPED, lottery, 0);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1100), &mut states); // 0 は 1000 に鳴る（2500 まで続く見込み）。
    assert_eq!(part_cell(&states, 0), Some(120));
    rt.on_tick(at_ms(2100), &mut states); // stop,0 は 1970・次の周は 2000。
    assert_eq!(part_cell(&states, 0), Some(120), "2000 に頭から");
    assert_eq!(
        part_clock(&rt, Slot::Shell, 100, 0),
        Some(PartAnim::Playing {
            started_at: at_ms(2000),
            acts_through: Some(at_ms(2100)),
            pace: crate::pace::Pace::REST,
        }),
        "2000 に始め、2100 まで当てた"
    );
}

/// 遅れた刻みで鳴った部品の再生の働きのコマも、ほかの再生の後の時刻のコマより先に当たる: 1000 に
/// 鳴った 0 の `start,1`（1100）の後に 2 の `stop,1`（1300）が当たり、1 は止まっている。
#[test]
fn part_trigger_play_acts_before_later_calls_of_other_plays() {
    const ORDER: &str = "animation0.interval,periodic,1\n\
        animation0.pattern0,overlay,120,100,0,0\n\
        animation0.pattern1,start,1\n\
        animation1.interval,never\n\
        animation1.pattern0,overlay,110,0,0,0\n\
        animation1.pattern1,overlay,111,5000,0,0\n\
        animation2.interval,runonce\n\
        animation2.pattern0,overlay,101,1300,0,0\n\
        animation2.pattern1,stop,1\n";
    let (lottery, _probe) = counting_rng(&[]);
    let (mut rt, mut states) = shown(ORDER, lottery, 0);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1500), &mut states); // 0 は 1000・start,1 は 1100・stop,1 は 1300。
    assert_eq!(part_cell(&states, 1), None, "1300 に止まる");
    assert_eq!(part_cell(&states, 0), Some(120), "0 は 1000 から続く");
}

/// 呼び出しが部品の `runonce` を、ちょうど構えた時刻に始めたら、鳴らした扱いで入れ替えない。終わった
/// 後に見え始めの時刻でもう 1 回鳴ることも無い（一番上と同じ）。
#[test]
fn part_runonce_started_by_a_call_at_its_start_time_fires_once() {
    const AT_ARM: &str = "animation0.interval,runonce\n\
        animation0.pattern0,overlay,101,0,0,0\n\
        animation0.pattern1,overlay,-1,300,0,0\n\
        animation2.interval,always\n\
        animation2.pattern0,start,0\n\
        animation2.pattern1,overlay,120,5000,0,0\n";
    let (lottery, _probe) = counting_rng(&[]);
    let (mut rt, mut states) = shown(AT_ARM, lottery, 0);
    let lines = capture_logs(|| {
        for t in [at_ms(0), at_ms(500), at_ms(1000)] {
            rt.on_tick(t, &mut states);
        }
    });
    let fired = ["runonce を鳴らした", "part=100", "animation_id=0"];
    assert_eq!(super::tests::count(&lines, &fired), 1, "{lines:#?}");
    let ended = ["seriko: part 停止", "part=100", "animation_id=0"];
    assert_eq!(
        super::tests::count(&lines, &ended),
        1,
        "再生は 1 回だけ: {lines:#?}"
    );
    assert_eq!(part_cell(&states, 0), None, "300 に終わったまま");
}

/// 部品の抽選も、境目の刻みより前の時刻に `start,1` が始めた 1 を再生中と見て乱数を引かない
/// （部品の `runonce` 0 が 0 に鳴り、`start,1` は 980・刻みは 1050）。
#[test]
fn part_lottery_sees_a_play_started_by_an_earlier_call() {
    const ANIMS: &str = "animation0.interval,runonce\n\
        animation0.pattern0,overlay,101,980,0,0\n\
        animation0.pattern1,start,1\n\
        animation1.interval,random,2\n\
        animation1.pattern0,overlay,110,0,0,0\n\
        animation1.pattern1,overlay,111,5000,0,0\n";
    let (lottery, probe) = counting_rng(&[0]);
    let (mut rt, mut states) = shown(ANIMS, lottery, 0);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1050), &mut states);
    assert_eq!(part_cell(&states, 1), Some(110));
    assert_eq!(probe.lock().unwrap().calls, 0, "1 は 980 から再生中");
}

/// 面を出し直して始め直した部品の `always` にも、合図の時刻より前の呼び出しは当たらない（抽選の 1 が
/// 1000 に始まり、`stop,0` は 1050 と 1150。1170 の出し直しで始め直した 0 は 1300 に 2 枚目）。
#[test]
fn earlier_stop_does_not_hit_a_part_always_restarted_by_reshow() {
    const ANIMS: &str = "animation0.interval,always\n\
        animation0.pattern0,overlay,101,0,0,0\n\
        animation0.pattern1,overlay,102,100,0,0\n\
        animation0.pattern2,overlay,111,5000,0,0\n\
        animation1.interval,random,2\n\
        animation1.pattern0,overlay,110,50,0,0\n\
        animation1.pattern1,stop,0\n\
        animation1.pattern2,overlay,111,100,0,0\n\
        animation1.pattern3,stop,0\n\
        animation1.pattern4,overlay,120,5000,0,0\n";
    let (lottery, _probe) = counting_rng(&[0]);
    let (mut rt, mut states) = shown(ANIMS, lottery, 0);
    for t in [at_ms(0), at_ms(1000), at_ms(1100)] {
        rt.on_tick(t, &mut states);
    }
    assert_eq!(part_cell(&states, 0), None, "前提: 1050 に止まる");
    assert!(rt.on_surface_shown(&scope(), Slot::Shell));
    rt.refresh(&scope(), Slot::Shell, at_ms(1170), &mut states);
    rt.on_tick(at_ms(1300), &mut states);
    assert_eq!(
        part_cell(&states, 0),
        Some(102),
        "1150 の stop,0 は当たらない"
    );
}

/// 部品の合図の更新（1010）も、その時刻までの `periodic` を判定してから呼び出しを当てる: 境目 1000 に
/// 始まった 1 は、`runonce` 0 の 1005 の `stop,1` で止まる。
#[test]
fn part_refresh_judges_periodic_before_applying_calls() {
    const ANIMS: &str = "animation0.interval,runonce\n\
        animation0.pattern0,overlay,101,1005,0,0\n\
        animation0.pattern1,stop,1\n\
        animation1.interval,periodic,1\n\
        animation1.pattern0,overlay,110,0,0,0\n\
        animation1.pattern1,overlay,111,500,0,0\n";
    let (lottery, _probe) = counting_rng(&[]);
    let (mut rt, mut states) = shown(ANIMS, lottery, 0);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(500), &mut states);
    let logs = capture_logs(|| {
        rt.refresh(&scope(), Slot::Shell, at_ms(1010), &mut states);
    });
    let fired: Vec<_> = logs
        .iter()
        .filter(|l| l.contains("part trigger periodic を鳴らした"))
        .collect();
    assert_eq!(fired.len(), 1, "{logs:?}");
    assert!(
        fired[0].contains("animation_id=1")
            && fired[0].contains(&format!("started_at={}", at_ms(1000))),
        "境目 1000 に始まった（始まらなかったのではない）: {fired:?}"
    );
    rt.on_tick(at_ms(1100), &mut states);
    assert_eq!(part_cell(&states, 1), None, "1000 に始まり 1005 に止まる");
}
