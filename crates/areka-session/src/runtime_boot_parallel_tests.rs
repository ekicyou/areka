//! パラレルの流れに複製する受け口の列（`parallel_sinks`）の決定論テスト。
//!
//! 確かめること: 列の中身と並びが主のトークの列の中の順と同じであること・流れが表示ライフサイクルの線へ
//! 1 件も送らないこと・登録の原本が何も送らないこと・上限を越えるスコープの `\s` が seriko と文字の層へ
//! 届かないこと・seriko と文字の層の受け口が流れ用で、起点の置き直しを送らないこと・起動した実行系の流れがこの列で当たること。

use super::*;
use areka_kanade::talk::ParallelId;
use areka_runtime::consumer_ledger::test_support::actor_carrier_cue;
use areka_runtime::spine::pump_until_idle;
use areka_sakura::TalkId;
use areka_sakura::contract::ScriptOrigin;
use dola::cue::{ActorKey, CueCommand, OriginNotice, TalkCue};
use log_capture_kit::{LineFormat, capture_lines};

use crate::ghost_switch_test_support::standard_script;

/// 届いた先が分かる受け口の名前。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Scope,
    Seriko,
    Text,
    Move,
    Lifecycle,
    ZOrder,
    WindowState,
}

/// 線ごとに、届いた合図の数を読んで空にする。
fn arrivals(rig: &Rig) -> Vec<Line> {
    [
        (Line::Scope, rig.scope_rx.try_iter().count()),
        (Line::Move, rig.move_rx.try_iter().count()),
        (Line::Lifecycle, rig.lifecycle_rx.try_iter().count()),
        (Line::ZOrder, rig.zorder_rx.try_iter().count()),
        (Line::WindowState, rig.window_state_rx.try_iter().count()),
    ]
    .into_iter()
    .filter_map(|(line, count)| (count > 0).then_some(line))
    .collect()
}

fn emote(actor: &str) -> TalkCue {
    TalkCue::scheduled(
        dola::TimePoint::ZERO,
        dola::TimeSpan::ZERO,
        ActorKey::from(actor),
        CueCommand::Emote { key: "0".into() },
        dola::TimeSpan::ZERO,
    )
}

/// 受け端の止まった seriko と文字の層が、届いた合図を落としたと書く記録の語。
const SERIKO_LOST: &str = "surface 発火を配送できず破棄した";
const TEXT_LOST: &str = "cue delivery failed";

/// seriko と文字の層を止めた束（この 2 つへ届いた合図は、落とした記録で分かる）。
fn stopped_rig() -> Rig {
    let mut rig = rig();
    rig.sources.surface.close().expect("seriko は動いている");
    let stopped = std::mem::replace(
        &mut rig.seriko,
        areka_actor::spawn_actor::<(), _>("unused", |_| {}).1,
    );
    stopped.join().expect("seriko は終わる");
    rig.sources.text.close();
    pump_until_idle();
    rig
}

/// 複製した受け口 1 本へスコープ 2 の 1 組の合図を配って落とし、届いた先を返す。
fn reached(rig: &Rig, mut sink: Box<dyn BootCueSink>) -> Vec<Line> {
    let ((), logs) = capture_lines(LineFormat::LevelFields, || {
        sink.emit(emote("2"));
        sink.emit(actor_carrier_cue("2", "move", &["10", "20"]));
        sink.emit(actor_carrier_cue("2", "set", &["zorder", "1", "0"]));
        sink.emit(actor_carrier_cue("2", "set", &["windowstate", "stayontop"]));
        drop(sink);
    });
    let mut lines = arrivals(rig);
    let logged = |word: &str| logs.iter().any(|line| line.contains(word));
    lines.extend(logged(SERIKO_LOST).then_some(Line::Seriko));
    lines.extend(logged(TEXT_LOST).then_some(Line::Text));
    lines
}

fn begun(sink: &dyn BootCueSink) -> Box<dyn BootCueSink> {
    let mut sink = sink.clone_box();
    sink.begin_flow(
        ParallelId::Script(TalkId(9)),
        ScriptOrigin::GHOST,
        &Default::default(),
    );
    sink
}

/// 流れの列は、主のトークの列から表示ライフサイクルを除いた残りと、中身も並びも同じ。
#[test]
fn parallel_sinks_follow_the_order_of_the_talk_sinks() {
    let rig = stopped_rig();
    let (talk, _lines) = runtime_sinks(&World::new(), &rig.sources);
    let of_talk: Vec<_> = talk
        .iter()
        .flat_map(|sink| reached(&rig, sink.clone_box()))
        .collect();

    let of_flow: Vec<_> = parallel_sinks(&rig.sources)
        .iter()
        .map(|sink| reached(&rig, begun(sink.as_ref())))
        .collect();

    assert_eq!(
        of_flow,
        [
            vec![Line::Scope],
            vec![Line::Seriko],
            vec![Line::Text],
            vec![Line::Move],
            vec![Line::ZOrder],
            vec![Line::WindowState],
        ],
        "1 本が 1 つの線だけへ送る"
    );
    let mut expected = of_talk.clone();
    expected.retain(|line| *line != Line::Lifecycle);
    assert_eq!(of_flow.concat(), expected, "主のトークの列: {of_talk:?}");
}

/// 始まっていない登録の原本は、落ちても何も送らない（終わりの知らせを送らない）。
#[test]
fn registered_originals_send_nothing_when_dropped() {
    let rig = stopped_rig();
    let originals = parallel_sinks(&rig.sources);
    assert_eq!(originals.len(), 6);
    let ((), logs) = capture_lines(LineFormat::LevelFields, || drop(originals));
    assert_eq!(arrivals(&rig), []);
    assert_eq!(logs, [] as [String; 0]);
}

/// 上限を越えるスコープの `\s` は、流れでも seriko と文字の層へ渡らない。
#[test]
fn a_flow_surface_over_the_scope_cap_reaches_neither_seriko_nor_the_text_layer() {
    let rig = stopped_rig();
    let mut flow: Vec<_> = parallel_sinks(&rig.sources)
        .iter()
        .map(|sink| begun(sink.as_ref()))
        .collect();
    let mut lost = |actor: &str| {
        let ((), logs) = capture_lines(LineFormat::LevelFields, || {
            for sink in &mut flow {
                sink.emit(emote(actor));
            }
        });
        [SERIKO_LOST, TEXT_LOST].map(|word| logs.iter().any(|line| line.contains(word)))
    };
    assert_eq!(lost("99999999999999"), [false, false]);
    assert_eq!(lost("0"), [true, true], "陽性対照");
}

/// 列の seriko と文字の層の受け口は流れ用で、起点の置き直しを送らない（主のトーク用の複製なら、主のトークの
/// 字の時刻が動く）。
#[test]
fn parallel_sinks_send_no_origin_notice() {
    let rig = stopped_rig();
    let at = |ms| dola::TimePoint::ZERO + dola::TimeSpan::from_millis(ms);
    let notice = OriginNotice {
        effective_at: at(1130),
        origin: at(1200),
        previous: Some(at(1000)),
    };
    let errors = |sink: &mut dyn BootCueSink| {
        capture_lines(LineFormat::LevelFields, || sink.origin_set(notice)).1
    };
    for (index, sink) in parallel_sinks(&rig.sources).iter().enumerate() {
        assert_eq!(
            errors(begun(sink.as_ref()).as_mut()),
            [] as [String; 0],
            "{index} 番目"
        );
    }

    let seriko = errors(&mut ScopeGate::new(rig.sources.surface.clone()));
    let text = errors(&mut ScopeGate::new(rig.sources.text.clone()));
    for (logs, word) in [
        (seriko, "置き直しの知らせを配送できず破棄した"),
        (text, "origin notice dropped"),
    ] {
        assert!(
            matches!(logs.as_slice(), [line] if line.starts_with("level=ERROR") && line.contains(word)),
            "陽性対照: {logs:?}"
        );
    }
}

/// 起動した実行系が、台本のパラレルの区間をこの列の受け口で当てる。
#[test]
fn a_section_of_the_boot_talk_reaches_the_flow_sinks() {
    let rig = rig();
    let sample = SampleRoot::acquire("emo2").expect("emo2 は登記済みの検体");
    // 区間の中の指令は主のトークの表に載らないので、届けば流れの受け口が当てた物である。
    let (backend, handle) = standard_script(
        r"\0\![parallel,1]\![set,zorder,1,0]\![parallel,0]\![leave,nouserbreakmode]\e",
    )
    .build();
    let mut world = World::new();
    let inputs = emo2_inputs(&sample, backend);
    let runtime = boot_runtime(&mut world, inputs, &rig.sources, mpsc::channel().0, None)
        .expect("偽の SHIORI と emo2 検体で実行系が起きる");
    areka_input::seat_route::bind_pending_input(
        &mut world,
        areka_placement::seat::GhostSeatId::FIRST,
    );

    // 区間の頭の合図は、閉じる印の後ろの主のトークの合図より先に配られる。
    signals_until_leave(&world, &runtime);
    let sent = rig.zorder_rx.try_iter().count();

    shut_down("runtime_boot_parallel ghost shutdown", runtime, handle);
    drop(sample);
    assert_eq!(sent, 1, "区間の重ね順の指令がちょうど 1 件届く");
}
