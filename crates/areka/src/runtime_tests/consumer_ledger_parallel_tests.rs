//! パラレルの流れで当てるタグの表と、正準台帳と、本番の流れの受け口の列（`parallel_sinks`）の一致の檻。
//!
//! 台本の字を本物の再生（読み → 組み立て → 配り）へ通し、どの受け口が動いたかを受信端で見る。
//!
//! 1. 当てるタグの表の行のうち台帳に担当の在る行 → その担当の受け口 1 つだけに、1 件届く。
//! 2. 表の行のうち担当の無い行 → 合図にはなるが、どの受け口も拾わない。
//! 3. 台帳の行のうち表に無い行 → 組み立てが捨て、合図にならない（区間も始まらない）。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, channel};

use areka_emo_text::actor::{TextLayerRuntime, spawn_emo_text};
use areka_emo_text::state::TextLayerConfig;
use areka_ghost::dispatcher::DispatcherMsg;
use areka_kanade::talk::{ParallelDone, ParallelEndReason, ParallelId};
use areka_parsers::package::{BindGroupDefaults, BindGroupName, ScopeBinds};
use areka_parsers::sakura::parse;
use areka_sakura::contract::SCOPE_TAG_CARRIER;
use areka_sakura::parallel::APPLIED_COMMANDS;
use areka_sakura::{
    ParallelStart, Playback, StartTalk, SystemVarSnapshot, TalkId, compile, compile_parallel,
};
use areka_seriko::{
    BindResolver, DefaultBinds, MockSurfaceOutput, SerikoLoopConfig, SurfaceResolver, spawn_seriko,
};
use areka_session::runtime_boot::parallel_sinks;
use dola::cue::{ActorKey, CueCommand, CueSink, TalkCue};
use dola::time::testing::at_ms;

use super::super::talk_clock::TalkClock;
use super::test_support::samples;
use super::{CommandConsumer, ConsumerLedger};
use areka_runtime::CueSinkSources;
use areka_runtime::move_cue::PositionCue;
use areka_runtime::scope_cue::ScopeNamingTx;

/// 名前と引数の列を台本の字にする（`\!` でない綴りの運び手は、名前がそのままタグの綴り）。
fn tag(name: &str, args: &[&str]) -> String {
    let args = args.join(",");
    match (name.starts_with('\\'), args.is_empty()) {
        (true, true) => name.to_owned(),
        (true, false) => format!("{name}[{args}]"),
        (false, true) => format!(r"\![{name}]"),
        (false, false) => format!(r"\![{name},{args}]"),
    }
}

/// 表の行 `row` が、名前 `name`・引数 `args` のタグに当たるか。
fn row_covers(row: &[&str], name: &str, args: &[&str]) -> bool {
    row[0] == name && args.starts_with(&row[1..])
}

/// 着せ替え「腕,伸び」を持つシェルの名前表（`bind` の見本が効く形）。
fn arm_resolver() -> BindResolver {
    BindResolver::from_groups(&BindGroupDefaults::from([(
        0,
        ScopeBinds {
            names: vec![BindGroupName {
                id: 5,
                category: "腕".into(),
                part: "伸び".into(),
                thumbnail: None,
                line: 1,
            }],
            ..Default::default()
        },
    )]))
}

/// タグ 1 つのパラレルの 1 本を本物の再生へ通し、動いた受け口を、届いた 1 件につき 1 つ並べて返す。
fn reached(tag: &str) -> Vec<CommandConsumer> {
    let out = MockSurfaceOutput::new();
    let shown = out.records();
    let (surface, seriko) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        DefaultBinds::uniform(areka_emo_compose::BindSet::default()),
        arm_resolver(),
        SerikoLoopConfig::disabled(),
        out,
    );
    let (text, _drain) = spawn_emo_text(Rc::new(RefCell::new(TextLayerRuntime::new(
        TextLayerConfig::default(),
    ))));
    let (move_tx, move_rx) = channel();
    let (lifecycle_tx, lifecycle_rx) = channel();
    let (zorder_tx, zorder_rx) = channel();
    let (window_state_tx, window_state_rx) = channel();
    let (scope_tx, scope_rx) = channel();
    let sources = CueSinkSources {
        surface: surface.clone(),
        text,
        clock: TalkClock::new(Arc::new(|| dola::TimePoint::ZERO)),
        balloon_props: Default::default(),
        move_tx,
        lifecycle_tx,
        zorder_tx,
        window_state_tx,
        scope_tx: ScopeNamingTx::new(scope_tx, Arc::default()),
    };
    // 出ているスコープでないと着せ替えの絵が出ないので、先に `\s[0]` を当てる。
    surface.clone().emit(TalkCue::scheduled(
        dola::TimePoint::ZERO,
        dola::TimeSpan::ZERO,
        ActorKey::from("0"),
        CueCommand::Emote { key: "0".into() },
        dola::TimeSpan::ZERO,
    ));

    // 配送と同じく、登録の原本を複製して流れの識別を渡す。
    let originals = parallel_sinks(&sources);
    let start = StartTalk::new(TalkId(1), format!(r"\![parallel]{tag}"));
    let sinks = originals
        .iter()
        .map(|sink| {
            let mut sink = sink.clone_box();
            sink.begin_flow(ParallelId::Script(start.talk_id), start.origin, &start.meta);
            sink as Box<dyn CueSink + Send>
        })
        .collect();
    let (ended_tx, ended_rx) = channel();
    let mut playback = Playback::<DispatcherMsg>::new(
        mpsc::channel().0,
        Box::new(move |done| ended_tx.send(done).expect("テストが受ける")),
    );
    playback.start_parallel(ParallelStart {
        start,
        sinks,
        strict: None,
    });
    playback.tick(at_ms(0));
    playback.tick(at_ms(60_000));
    assert_eq!(
        ended_rx.try_iter().collect::<Vec<_>>(),
        [ParallelDone {
            talk_id: TalkId(1),
            reason: ParallelEndReason::Ended,
        }],
        "{tag}: 流れは最後まで進む"
    );
    drop((playback, originals));
    surface.close().expect("seriko は動いている");
    seriko.join().expect("seriko は終わる");

    let hits = [
        (
            CommandConsumer::Seriko,
            shown.lock().expect("records").len() - 1,
        ),
        (
            CommandConsumer::MoveSink,
            move_rx
                .try_iter()
                .filter(|cue| !matches!(cue, PositionCue::ParallelEnded(_)))
                .count(),
        ),
        (CommandConsumer::ZOrderSink, zorder_rx.try_iter().count()),
        (
            CommandConsumer::WindowStateSink,
            window_state_rx.try_iter().count(),
        ),
        (
            CommandConsumer::LifecycleSink,
            lifecycle_rx.try_iter().count(),
        ),
    ];
    assert_eq!(scope_rx.try_iter().count(), 0, "{tag}: スコープ 0 の名指し");
    hits.into_iter()
        .flat_map(|(consumer, count)| std::iter::repeat_n(consumer, count))
        .collect()
}

/// パラレルの 1 本に書いたタグの合図の数。区間に書いても同じ合図になることも確かめる。
fn cues_of(tag: &str) -> usize {
    let alone = compile_parallel(&parse(&format!(r"\![parallel]{tag}")));
    let section = compile(
        &parse(&format!(r"\![parallel,1]{tag}\![parallel,0]")),
        &SystemVarSnapshot::default(),
    )
    .sections;
    let expected: Vec<_> = (!alone.is_empty()).then_some(&alone).into_iter().collect();
    assert_eq!(
        format!("{section:?}"),
        format!("{expected:?}"),
        "{tag}: 区間に書いた形"
    );
    alone.cues().len()
}

/// ⑴ 台帳に担当の在る行の見本は、その担当の受け口だけに 1 件届く。受け手を足した人が流れの列へ
/// 足し忘れると赤になる。
#[test]
fn each_applied_row_with_an_owner_reaches_its_one_flow_sink() {
    let ledger = ConsumerLedger::canonical();
    let mut seen: Vec<CommandConsumer> = Vec::new();
    for row in APPLIED_COMMANDS {
        let Some(owner) = ledger.consumer_of(row[0], row.get(1).copied()) else {
            continue;
        };
        let (name, _, args) = samples()
            .into_iter()
            .find(|(name, _, args)| row_covers(row, name, args))
            .unwrap_or_else(|| panic!("{row:?}: 台帳の見本に、この行に当たる形が無い"));
        let tag = tag(name, &args);
        assert_eq!(reached(&tag), [owner], "{tag}");
        if !seen.contains(&owner) {
            seen.push(owner);
        }
    }
    assert_eq!(
        seen.len(),
        4,
        "流れの受け口のどれにも届く行がある: {seen:?}"
    );
}

/// ⑵ 受け手のまだ無い行は、合図になって流れの受け口へ配られるが、誰も拾わない。
#[test]
fn applied_rows_without_an_owner_become_a_cue_nobody_takes() {
    let ledger = ConsumerLedger::canonical();
    for row in APPLIED_COMMANDS {
        if ledger.consumer_of(row[0], row.get(1).copied()).is_some() {
            continue;
        }
        let tag = tag(row[0], &row[1..]);
        assert_eq!(cues_of(&tag), 1, "{tag}");
        assert_eq!(reached(&tag), [], "{tag}");
    }
}

/// ⑶ 台帳の行のうち当てるタグの表に無い物は、流れでは合図にならない。表に在る物は 1 つの合図になる。
#[test]
fn ledger_rows_outside_the_table_become_no_cue() {
    let mut dropped = 0;
    for (name, _, args) in samples() {
        // `\p` は `\!` の表でなく、スコープの切り替えとして当たる。
        if name == SCOPE_TAG_CARRIER {
            continue;
        }
        let applied = APPLIED_COMMANDS
            .iter()
            .any(|row| row_covers(row, name, &args));
        let tag = tag(name, &args);
        assert_eq!(cues_of(&tag), usize::from(applied), "{tag}");
        dropped += usize::from(!applied);
    }
    assert!(dropped > 0, "表に無い行を少なくとも 1 つ確かめた");
}
