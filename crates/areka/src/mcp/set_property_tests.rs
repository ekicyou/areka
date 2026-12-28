//! `set_property` の書きの列と答えの写しの決定論テスト。
//!
//! 書きの列は合図を送る仕事を積んで待ち、積んだ順・panic の後・記録の行き先・外した後を見る。
//!
//! 答えの文の正本は `doc/ssp-mcp/areka-tools.md` の印 `set-property-answers` の表で、
//! 写しの関数の答えをその表の行（「場合」で引く）の `isError` と本文に突き合わせる。

use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use areka_session::ghost_seats_test_support::session_for_test;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};

use areka_mcp::ToolContent;
use areka_mcp::tools::{ToolCall, ToolRequest};
use areka_runtime::spine::SPIN_WAIT;
use areka_sylphya::persist::{PersistFailure, PersistFailureCause, PersistScope};
use areka_sylphya::store::MemBackend;
use areka_sylphya::{
    AskerId, PullShape, ScopeRoots, SetHandler, SetRequest, SylphyaInit, WriteFailed, WriteOutcome,
    spawn_sylphya,
};
use log_capture_kit::capture;

use super::*;
use crate::session_tests::events_named;
use crate::write_queue::WriteQueue;

const DOC: &str = include_str!("../../../../doc/ssp-mcp/areka-tools.md");

const LAYERS: [Layer; 4] = [Layer::App, Layer::Ghost, Layer::Shell, Layer::Balloon];

/// 印の対の間の表の行（見出しと区切りの 2 行を除く）を欄に割る。
fn rows() -> Vec<Vec<String>> {
    let (_, rest) = DOC
        .split_once("<!-- set-property-answers:begin -->")
        .expect("始めの印");
    let (body, _) = rest
        .split_once("<!-- set-property-answers:end -->")
        .expect("終わりの印");
    body.lines()
        .map(str::trim)
        .filter(|l| l.starts_with('|'))
        .skip(2)
        .map(|l| {
            l.trim_matches('|')
                .split('|')
                .map(|c| c.trim().to_string())
                .collect()
        })
        .collect()
}

/// 「場合」の欄で行を引き、`(isError, 本文)` を返す。本文の `<layer>` は層の名前に置き換える。
pub(super) fn documented(case: &str, layer: Layer) -> (bool, String) {
    let rows = rows();
    let row = rows
        .iter()
        .find(|r| r[0] == case)
        .unwrap_or_else(|| panic!("表に「{case}」の行が無い"));
    let is_error = match row[1].as_str() {
        "true" => true,
        "false" => false,
        other => panic!("「{case}」の isError の欄が読めない: {other}"),
    };
    let text = row[2].trim_matches('`').replace("<layer>", layer.as_str());
    (is_error, text)
}

pub(super) fn text_of(answer: &ToolOutcome) -> (bool, String) {
    match answer.content.as_slice() {
        [ToolContent::Text(text)] => (answer.is_error, text.clone()),
        other => panic!("本文 1 つの答えでない: {other:?}"),
    }
}

fn failures() -> [WriteFailed; 3] {
    [
        WriteFailed::Persist(PersistFailure {
            scope: PersistScope::Ghost,
            dir: Some(PathBuf::from(r"C:\ghost\profile\areka")),
            keys: Vec::new(),
            cause: PersistFailureCause::Io("os error 5".to_string()),
        }),
        WriteFailed::Volatile {
            key: "test.key".to_string(),
            reason: "locked".to_string(),
        },
        WriteFailed::Stopped,
    ]
}

/// 受け手の在る名前をゴーストの層のほかへ書いたときの、番人の本物の答え。
fn rejected_by_layer() -> WriteOutcome {
    struct Unreached;
    impl SetHandler for Unreached {
        fn set(&self, _: SetRequest<'_>) -> Result<(), &'static str> {
            unreachable!("ほかの層への書きは受け手へ渡らない")
        }
    }
    let name = "currentghost.seriko.tooltip.scope(0).textlist(Head).text";
    let parts = spawn_sylphya(SylphyaInit::new(ScopeRoots::default(), MemBackend::new()));
    let shape = PullShape::parse(name).expect("読める名前");
    parts.reader.register_set(shape, Arc::new(Unreached));
    parts
        .reader
        .kvs(AskerId::new("ghost/a"))
        .set(PersistScope::App, name, "x")
}

/// 全部の結果と、それを引く表の「場合」と、MCP の側で残す記録の event（無ければ None）。
fn cases() -> Vec<(
    WriteOutcome,
    Option<Refusal>,
    &'static str,
    Option<&'static str>,
)> {
    let mut cases = vec![
        (WriteOutcome::Written, None, "書けた", None),
        (
            WriteOutcome::Refused,
            Some(Refusal::RuntimeCommand),
            "断った・運行の命令として予約された名前",
            None,
        ),
        (
            WriteOutcome::Refused,
            Some(Refusal::FixedWriterOnly),
            "断った・areka の中の決まった書き手だけが書く名前",
            None,
        ),
        (
            WriteOutcome::Refused,
            Some(Refusal::NotSettable),
            "断った・書けない正準の語彙",
            None,
        ),
        (
            WriteOutcome::Refused,
            None,
            "断った・理由が引けない",
            Some("mcp_set_property_reason_missing"),
        ),
        (
            WriteOutcome::Refused,
            Some(Refusal::Unreadable),
            "断った・理由が引けない",
            None,
        ),
        (
            WriteOutcome::Withheld,
            None,
            "控えた",
            Some("mcp_set_property_withheld"),
        ),
    ];
    cases.push((
        rejected_by_layer(),
        None,
        "ツールチップの文字をほかの層へ書いた",
        None,
    ));
    for (reason, case) in [
        (
            "the scope must be a non-negative integer",
            "ツールチップのスコープが 0 以上の整数でない",
        ),
        ("the region name is empty", "ツールチップの当たり判定名が空"),
        (
            "no tooltip definition at this index",
            "ツールチップの番号が定義リストの範囲の外",
        ),
    ] {
        cases.push((WriteOutcome::Rejected(reason), None, case, None));
    }
    for failure in failures() {
        cases.push((WriteOutcome::Failed(failure), None, "書けなかった", None));
    }
    cases
}

#[test]
fn every_outcome_and_layer_answers_as_the_document_table_says() {
    for (outcome, refusal, case, _) in cases() {
        for layer in LAYERS {
            let answer = answer(outcome.clone(), layer, refusal, "Emily", "test.key");
            assert_eq!(
                text_of(&answer),
                documented(case, layer),
                "（{case}・{} の層）",
                layer.as_str()
            );
        }
    }
}

#[test]
fn records_only_the_withheld_warn_and_the_missing_reason_error() {
    for (outcome, refusal, case, event) in cases() {
        for layer in LAYERS {
            let (_, events) =
                capture(|| answer(outcome.clone(), layer, refusal, "Emily", "test.key"));
            let expected: Vec<(String, Option<tracing::Level>)> = event
                .map(|name| {
                    let level = if name == "mcp_set_property_withheld" {
                        tracing::Level::WARN
                    } else {
                        tracing::Level::ERROR
                    };
                    vec![(name.to_string(), Some(level))]
                })
                .unwrap_or_default();
            let seen: Vec<(String, Option<tracing::Level>)> = events
                .iter()
                .map(|e| {
                    (
                        e.field_str("event").unwrap_or_default().to_string(),
                        Some(e.level),
                    )
                })
                .collect();
            assert_eq!(seen, expected, "（{case}・{} の層）", layer.as_str());
            if let Some(name) = event {
                let fields: Vec<_> = events_named(&events, name)
                    .into_iter()
                    .map(|e| {
                        (
                            e.field_str("ghost").map(str::to_owned),
                            e.field_str("property_name").map(str::to_owned),
                        )
                    })
                    .collect();
                assert_eq!(
                    fields,
                    vec![(Some("Emily".to_owned()), Some("test.key".to_owned()))],
                    "（{case} の記録の欄 ghost・property_name）"
                );
            }
        }
    }
}

#[test]
fn the_withheld_warn_names_the_layer_it_would_have_written() {
    for layer in LAYERS {
        let (_, events) = capture(|| answer(WriteOutcome::Withheld, layer, None, "Emily", "k"));
        let layers: Vec<_> = events_named(&events, "mcp_set_property_withheld")
            .into_iter()
            .map(|e| e.field_str("layer").map(str::to_owned))
            .collect();
        assert_eq!(layers, vec![Some(layer.as_str().to_owned())]);
    }
}

#[test]
fn reads_the_refusal_reason_from_the_key_table_only_after_a_refusal() {
    for name in ["surface.num", "areka.boot.count", "a..b", "test.free_key"] {
        let ByName::Refused(reason) = rule_of(KEY_TABLE, name).by_name else {
            assert_eq!(refusal_of(name), None, "（{name}）");
            assert_eq!(
                answer_reading_the_table(WriteOutcome::Written, Layer::Ghost, "Emily", name),
                answer(WriteOutcome::Written, Layer::Ghost, None, "Emily", name),
                "（{name}）"
            );
            continue;
        };
        assert_eq!(refusal_of(name), Some(reason), "（{name}）");
        assert_eq!(
            answer_reading_the_table(WriteOutcome::Refused, Layer::Ghost, "Emily", name),
            answer(
                WriteOutcome::Refused,
                Layer::Ghost,
                Some(reason),
                "Emily",
                name
            ),
            "（{name}）"
        );
    }
}

fn signal(tx: &mpsc::Sender<u32>, n: u32) -> Job {
    let tx = tx.clone();
    Box::new(move || {
        let _ = tx.send(n);
    })
}

fn args(property_name: &str, value: &str) -> Args {
    Args {
        property_name: property_name.to_string(),
        value: value.to_string(),
        layer: Layer::Ghost,
        ghost_name: None,
    }
}

#[test]
fn answers_unavailable_with_one_warn_and_pushes_nothing_without_a_runtime() {
    use crate::mcp::kanade_fake_test_support::{ghost, try_outcome};
    let mut world = World::new();
    let (req, pending) = ToolRequest::new(ToolCall::GetActiveGhostList);

    let ((), events) = capture(|| {
        handle(&mut world, &ghost(), args(" test.key", ""), req.reply);
    });

    let warned: Vec<_> = events_named(&events, "mcp_set_property_unavailable")
        .into_iter()
        .map(|e| {
            (
                e.level,
                e.field_str("ghost").map(str::to_owned),
                e.field_str("property_name").map(str::to_owned),
            )
        })
        .collect();
    assert_eq!(
        (try_outcome(&pending), warned, events.len()),
        (
            Some(outcome::ng("Property system is not available")),
            vec![(
                tracing::Level::WARN,
                Some("Emily/Phase4.5".to_owned()),
                Some(" test.key".to_owned())
            )],
            1
        )
    );
    assert!(world.get_non_send::<WriteQueue>().is_none());
}

/// 宛先が解けないときは解決の答えをその場で返し、書きの列を起こさない。
#[test]
fn an_unresolved_target_answers_at_once_and_pushes_nothing() {
    use crate::mcp::kanade_fake_test_support::{ghost, try_outcome};
    use crate::mcp::resolve::{CANNOT_FIND, NOT_ACTIVE};
    let g = ghost();
    let cases = [
        (None, None, NOT_ACTIVE),
        (None, Some("Emily/Phase4.5"), CANNOT_FIND),
        (Some(&g), Some("Someone else"), CANNOT_FIND),
    ];
    for (active, ghost_name, want) in cases {
        let mut world = World::new();
        let (req, pending) = ToolRequest::new(ToolCall::SetProperty(Args {
            ghost_name: ghost_name.map(str::to_owned),
            ..args("test.key", "1")
        }));
        crate::mcp::dispatch(&mut world, active.cloned().as_slice(), req);
        assert_eq!(
            (
                try_outcome(&pending),
                world.get_non_send::<WriteQueue>().is_none()
            ),
            (Some(outcome::ng(want)), true),
            "{ghost_name:?}"
        );
    }
}

#[test]
fn a_pushed_call_answers_once_on_the_first_peek_after_the_signal() {
    use crate::mcp::kanade_fake_test_support::try_outcome;
    use crate::sample_test_support::switch_rig;
    use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};

    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
    )]);
    rig.boot("A");
    crate::mcp::install(&mut rig.world, mpsc::channel().1);
    let ghost = crate::mcp::resolve::active(&rig.world)
        .into_iter()
        .next()
        .expect("A が起きている");
    let (gate_tx, gate_rx) = mpsc::channel::<()>();
    push(
        &mut rig.world,
        Box::new(move || {
            let _ = gate_rx.recv();
        }),
    )
    .expect("積める");
    let (req, pending) = ToolRequest::new(ToolCall::GetActiveGhostList);

    handle(&mut rig.world, &ghost, args("test.key", "1"), req.reply);
    crate::mcp::drain(&mut rig.world);
    let while_blocked = try_outcome(&pending);

    gate_tx.send(()).expect("塞いだ仕事が待っている");
    let (tx, rx) = mpsc::channel();
    push(&mut rig.world, signal(&tx, 1)).expect("積める");
    rx.recv_timeout(SPIN_WAIT).expect("合図が届く");
    crate::mcp::drain(&mut rig.world);
    let first = try_outcome(&pending);
    let held = rig.world.non_send::<crate::mcp::McpLater>().0.len();
    let down = rig.shutdown();

    assert_eq!(
        (while_blocked, first, held, down),
        (
            None,
            Some(outcome::ok("written to the ghost layer")),
            0,
            true
        ),
        "（塞いでいる間・合図の後の最初の覗き・預かりの残り・降ろせた）"
    );
}

#[test]
fn the_peek_refuses_when_the_active_ghost_changed_without_reading_the_result() {
    use crate::mcp::kanade_fake_test_support::ghost;
    let world = World::new();
    let (tx, rx) = mpsc::channel();
    tx.send(WriteOutcome::Written).expect("受け手が居る");

    assert_eq!(
        peek(&world, &ghost(), &rx, Layer::Ghost, "test.key"),
        Some(outcome::ng("Specified ghost is not active"))
    );
    assert_eq!(
        rx.try_recv(),
        Ok(WriteOutcome::Written),
        "（結果は読まない）"
    );
}

#[test]
fn the_peek_answers_failed_with_one_error_when_the_job_vanished() {
    use crate::sample_test_support::switch_rig;
    use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};

    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
    )]);
    rig.boot("A");
    let active = crate::mcp::resolve::active(&rig.world)
        .into_iter()
        .next()
        .expect("A が起きている");
    let (pending_tx, pending_rx) = mpsc::channel::<WriteOutcome>();
    let (lost_tx, lost_rx) = mpsc::channel::<WriteOutcome>();
    drop(lost_tx);

    let (answers, events) = capture(|| {
        (
            peek(&rig.world, &active, &pending_rx, Layer::Ghost, "test.key"),
            peek(&rig.world, &active, &lost_rx, Layer::Ghost, "test.key"),
        )
    });
    let down = rig.shutdown();
    drop(pending_tx);

    let lost: Vec<_> = events_named(&events, "mcp_set_property_job_lost")
        .into_iter()
        .map(|e| e.level)
        .collect();
    assert_eq!(
        (answers, lost, down),
        (
            (None, Some(outcome::ng("failed to write the property"))),
            vec![tracing::Level::ERROR],
            true
        ),
        "（まだの覗き・消えた仕事の覗き・記録・降ろせた）"
    );
}

// ---- 本物の実行系で書いて読み返す ----

mod real_runtime {
    use areka_mcp::tools::{Pending, get_property};
    use areka_session::ghost_session::{RuntimeRebuild, rebuild_runtime_in_place};
    use areka_session::ghost_switch::SwitchInFlight;
    use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
    use wintf::ecs::widget::bitmap_source::WintfTaskPool;

    use super::*;
    use crate::mcp::kanade_fake_test_support::try_outcome;
    use crate::sample_test_support::switch_rig;

    const NOT_FOUND: &str = "Cannot find such property name.";

    /// A と B を置き、app の層の置き場を試験ごとに分けて A を起こし、MCP の受け口を据えた土台。
    fn rig_with(on_boot: &'static str) -> SwitchRig {
        let fake = |on_boot: &'static str| {
            FakeShiori::Scripted(Box::new(move || {
                standard_script(on_boot).get("OnGhostChanged", Ok(None))
            }))
        };
        let mut rig = switch_rig(vec![("A", fake(on_boot)), ("B", fake(r"\0B\e"))]);
        rig.world.insert_resource(WintfTaskPool::with_threads(1));
        rig.wire_app_memory();
        rig.plant_boot_record("A");
        rig.plant_boot_record("B");
        rig.boot("A");
        crate::mcp::install(&mut rig.world, mpsc::channel().1);
        rig
    }

    fn call(world: &mut World, call: ToolCall) -> Pending {
        let (req, pending) = ToolRequest::new(call);
        let active = crate::mcp::resolve::active(world);
        crate::mcp::dispatch(world, active.as_ref(), req);
        pending
    }

    /// 書きの列に合図を積んで届くのを待ち、覗く関数を 1 度回す（列は FIFO なので前の書きは済んでいる）。
    fn settle(world: &mut World) {
        let (tx, rx) = mpsc::channel();
        push(world, signal(&tx, 0)).expect("積める");
        rx.recv_timeout(SPIN_WAIT).expect("合図が届く");
        crate::mcp::drain(world);
    }

    fn set(world: &mut World, name: &str, value: &str, layer: Layer) -> Option<ToolOutcome> {
        let pending = call(
            world,
            ToolCall::SetProperty(Args {
                property_name: name.to_string(),
                value: value.to_string(),
                layer,
                ghost_name: None,
            }),
        );
        settle(world);
        try_outcome(&pending)
    }

    fn get(world: &mut World, name: &str) -> Option<ToolOutcome> {
        let pending = call(
            world,
            ToolCall::GetProperty(get_property::Args {
                property_name: name.to_string(),
                ghost_name: None,
            }),
        );
        try_outcome(&pending)
    }

    fn written(layer: Layer) -> Option<ToolOutcome> {
        Some(outcome::ok(&format!(
            "written to the {} layer",
            layer.as_str()
        )))
    }

    #[test]
    fn a_free_name_written_to_the_ghost_layer_reads_back_including_the_empty_value() {
        let mut rig = rig_with(r"\0A\e");

        let answers = [
            set(&mut rig.world, "test.free_key", "書いた値", Layer::Ghost),
            get(&mut rig.world, "test.free_key"),
            set(&mut rig.world, "test.empty", "", Layer::Ghost),
            get(&mut rig.world, "test.empty"),
        ];
        let down = rig.shutdown();

        assert_eq!(
            (answers, down),
            (
                [
                    written(Layer::Ghost),
                    Some(outcome::value("書いた値")),
                    written(Layer::Ghost),
                    Some(outcome::value("")),
                ],
                true
            ),
            "（書いた・読み返した・空の値を書いた・読み返した・降ろせた）"
        );
    }

    /// バルーンの置き場が書けなくても（`profile` をファイルで塞ぐ）、`balloon` の層への名前での書きは
    /// ファイルに触れず areka を終わらせない。同じ置き場への決まった書き手の書きは終わらせる（塞ぎが効いている証し）。
    #[test]
    fn a_balloon_layer_write_by_name_never_reaches_the_balloon_folder() {
        use areka_session::app_exit::{FirstExit, write_failure_of};
        use areka_session::ghost_session::seat_current;
        use areka_session::write_failure::drain_system;

        let mut rig = rig_with(r"\0A\e");
        let balloon = seat_current(&rig.world, GhostSeatId::FIRST)
            .expect("A の席が在る")
            .balloon
            .dir
            .clone();
        let blocked = balloon.join("profile");
        std::fs::write(&blocked, b"x").expect("置き場を塞ぐ");
        let quits = |world: &mut World| {
            drain_system(world);
            world
                .get_resource::<FirstExit>()
                .is_some_and(|first| write_failure_of(&first.0).is_some())
        };

        let free = set(&mut rig.world, "test.free_key", "1", Layer::Balloon);
        let kept: Vec<_> = KEY_TABLE
            .iter()
            .filter_map(|row| match row.matches {
                areka_sylphya::keytable::KeyMatch::Shape(shape) => Some(shape.replace('*', "0")),
                _ => None,
            })
            .filter(|name| {
                !set(&mut rig.world, name, "1", Layer::Balloon).is_some_and(|a| a.is_error)
            })
            .collect();
        let by_name = (quits(&mut rig.world), std::fs::read(&blocked).ok());

        let kvs = crate::settings::seat_kvs(&rig.world, GhostSeatId::FIRST).expect("実行系が在る");
        let fixed = kvs.put(PersistScope::Balloon, &[("areka.boot.count", "1")]);
        let by_fixed_writer = quits(&mut rig.world);
        rig.shutdown();

        assert_eq!(
            (free, kept, by_name),
            (
                written(Layer::Balloon),
                Vec::<String>::new(),
                (false, Some(b"x".to_vec()))
            ),
            "（自由な名前の答え・断られなかった覚える名前・終わるか・塞いだ物）"
        );
        assert!(
            matches!(&fixed, WriteOutcome::Failed(WriteFailed::Persist(failure))
                if failure.dir == Some(blocked.join("areka")))
                && by_fixed_writer,
            "{fixed:?} {by_fixed_writer}"
        );
    }

    #[test]
    fn a_wrong_ghost_name_writes_nothing_to_the_running_ghost() {
        let mut rig = rig_with(r"\0A\e");

        let refused = try_outcome(&call(
            &mut rig.world,
            ToolCall::SetProperty(Args {
                property_name: "test.wrong_target".to_string(),
                value: "1".to_string(),
                layer: Layer::Ghost,
                ghost_name: Some("Someone else".to_string()),
            }),
        ));
        let queue_absent = rig.world.get_non_send::<WriteQueue>().is_none();
        settle(&mut rig.world);
        let read = get(&mut rig.world, "test.wrong_target");
        let down = rig.shutdown();

        assert_eq!(
            (refused, queue_absent, read, down),
            (
                Some(outcome::ng(crate::mcp::resolve::CANNOT_FIND)),
                true,
                Some(outcome::ng(NOT_FOUND)),
                true
            ),
            "（解決の答え・列は起きない・読み返し・降ろせた）"
        );
    }

    #[test]
    fn the_ghost_layer_wins_the_read_and_the_app_answer_keeps_its_layer() {
        let mut rig = rig_with(r"\0A\e");

        let answers = [
            set(&mut rig.world, "test.both", "ghost の値", Layer::Ghost),
            set(&mut rig.world, "test.both", "app の値", Layer::App),
            get(&mut rig.world, "test.both"),
        ];
        let down = rig.shutdown();

        assert_eq!(
            (answers, down),
            (
                [
                    written(Layer::Ghost),
                    written(Layer::App),
                    Some(outcome::value("ghost の値")),
                ],
                true
            ),
            "（ghost へ・app へ・読み返し・降ろせた）"
        );
    }

    /// 台本の `\![change,ghost,B]` で本物の切り替えを通し、B の宛先では app の値だけが見える。
    /// 続けて B を作り直すと、B の ghost の値は消え app の値は残る。
    #[test]
    fn app_values_outlive_a_switch_and_a_reload_while_ghost_values_do_not() {
        let mut rig = rig_with(r"\0A\![change,ghost,B]\e");
        let steady = rig.wait_steady();
        let on_a = [
            set(&mut rig.world, "test.app_only", "a", Layer::App),
            set(&mut rig.world, "test.ghost_only", "g", Layer::Ghost),
        ];

        let switched = rig.pump_talking_until(|rig| {
            rig.exit_requested()
                || (!rig.calls("B").is_empty()
                    && rig.world.first_seat_map::<SwitchInFlight>().is_none())
        });
        let now = crate::mcp::resolve::active(&rig.world)
            .into_iter()
            .next()
            .and_then(|g| g.name);
        let on_b = [
            get(&mut rig.world, "test.app_only"),
            get(&mut rig.world, "test.ghost_only"),
            set(&mut rig.world, "test.ghost_only", "b", Layer::Ghost),
            get(&mut rig.world, "test.ghost_only"),
        ];

        let rebuilt = rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "B");
        let after_reload = [
            get(&mut rig.world, "test.app_only"),
            get(&mut rig.world, "test.ghost_only"),
        ];
        let down = rig.shutdown();

        assert!(matches!(rebuilt, RuntimeRebuild::Rebuilt), "{rebuilt:?}");
        assert_eq!(
            (steady, on_a, switched, now, on_b, after_reload, down),
            (
                true,
                [written(Layer::App), written(Layer::Ghost)],
                true,
                Some("B".to_owned()),
                [
                    Some(outcome::value("a")),
                    Some(outcome::ng(NOT_FOUND)),
                    written(Layer::Ghost),
                    Some(outcome::value("b")),
                ],
                [Some(outcome::value("a")), Some(outcome::ng(NOT_FOUND))],
                true
            ),
            "（A の定常・A で書いた・B へ替わった・今のゴースト・B で読んで書いた・作り直した後・降ろせた）"
        );
    }

    /// 番人は起こした時の捕捉の窓へ記録するので、起こす所から窓に入れて sylphya の warn を全体で数える。
    #[test]
    fn names_the_table_refuses_answer_its_reason_with_one_sylphya_warn_and_no_change() {
        for name in ["surface.num", "areka.boot.count"] {
            let ByName::Refused(reason) = rule_of(KEY_TABLE, name).by_name else {
                panic!("鍵の表が {name} を断らない");
            };
            let ((mut rig, before, answered, after, label), events) = capture(|| {
                let mut rig = rig_with(r"\0A\e");
                let label = listed_value(
                    &crate::mcp::resolve::active(&rig.world)
                        .into_iter()
                        .next()
                        .expect("A が起きている"),
                );
                let before = get(&mut rig.world, name);
                let answered = set(&mut rig.world, name, "9", Layer::Ghost);
                let after = get(&mut rig.world, name);
                (rig, before, answered, after, label)
            });
            let down = rig.shutdown();

            let sylphya_warns = events
                .iter()
                .filter(|e| {
                    e.level == tracing::Level::WARN
                        && e.target.starts_with("areka_sylphya")
                        && e.field_str("key") == Some(name)
                })
                .count();
            let mcp_records = events
                .iter()
                .filter(|e| e.message().starts_with("[mcp]"))
                .count();
            assert_eq!(
                (answered, after == before, sylphya_warns, mcp_records, down),
                (
                    Some(answer(
                        WriteOutcome::Refused,
                        Layer::Ghost,
                        Some(reason),
                        &label,
                        name
                    )),
                    true,
                    1,
                    0,
                    true
                ),
                "（{name} の答え・値が変わらない・sylphya の warn・[mcp] の記録・降ろせた）"
            );
        }
    }

    #[test]
    fn a_stopped_guardian_answers_failed_with_one_sylphya_record_in_the_pushers_log() {
        let mut rig = rig_with(r"\0A\e");
        session_for_test(&rig.world)
            .and_then(|session| session.runtime())
            .expect("置き場に実行系がある")
            .sylphya_publisher()
            .close();

        let (answered, events) =
            capture(|| set(&mut rig.world, "test.free_key", "1", Layer::Ghost));
        let down = rig.shutdown();

        let sylphya: Vec<_> = events
            .iter()
            .filter(|e| e.target.starts_with("areka_sylphya"))
            .map(|e| e.level)
            .collect();
        let mcp_records = events
            .iter()
            .filter(|e| e.message().starts_with("[mcp]"))
            .count();
        assert_eq!(
            (answered, sylphya, mcp_records, down),
            (
                Some(outcome::ng("failed to write the property")),
                vec![tracing::Level::WARN],
                0,
                true
            ),
            "（答え・書きのスレッドで出た sylphya の記録・[mcp] の記録・降ろせた）"
        );
    }

    /// 書きの列の先頭に放すまで待つ仕事を積み、放す口を返す。
    fn block(world: &mut World) -> mpsc::Sender<()> {
        let (gate_tx, gate_rx) = mpsc::channel::<()>();
        push(
            world,
            Box::new(move || {
                let _ = gate_rx.recv();
            }),
        )
        .expect("積める");
        gate_tx
    }

    fn set_call(world: &mut World, name: &str, value: &str) -> Pending {
        call(
            world,
            ToolCall::SetProperty(Args {
                property_name: name.to_string(),
                value: value.to_string(),
                layer: Layer::Ghost,
                ghost_name: None,
            }),
        )
    }

    #[test]
    fn a_blocked_queue_does_not_hold_the_read_and_writes_land_in_the_pushed_order() {
        let mut rig = rig_with(r"\0A\e");
        let gate = block(&mut rig.world);

        let first = set_call(&mut rig.world, "test.order", "1");
        let second = set_call(&mut rig.world, "test.order", "2");
        let read_while_blocked = get(&mut rig.world, "test.order");
        crate::mcp::drain(&mut rig.world);
        let while_blocked = (try_outcome(&first), try_outcome(&second));

        gate.send(()).expect("塞いだ仕事が待っている");
        settle(&mut rig.world);
        let after = (try_outcome(&first), try_outcome(&second));
        let read_back = get(&mut rig.world, "test.order");
        let down = rig.shutdown();

        assert_eq!(
            (read_while_blocked, while_blocked, after, read_back, down),
            (
                Some(outcome::ng(NOT_FOUND)),
                (None, None),
                (written(Layer::Ghost), written(Layer::Ghost)),
                Some(outcome::value("2")),
                true
            ),
            "（塞いでいる間の読み・塞いでいる間の答え・合図の後の最初の覗き・読み返し・降ろせた）"
        );
    }

    #[test]
    fn a_switch_while_the_write_waits_answers_not_active_without_an_mcp_error() {
        let mut rig = rig_with(r"\0A\![change,ghost,B]\e");
        let steady = rig.wait_steady();
        let gate = block(&mut rig.world);

        let ((pending, held, switched), events) = capture(|| {
            let pending = set_call(&mut rig.world, "test.switch", "1");
            crate::mcp::drain(&mut rig.world);
            let held = try_outcome(&pending);
            let switched = rig.pump_talking_until(|rig| {
                rig.exit_requested()
                    || (!rig.calls("B").is_empty()
                        && rig.world.first_seat_map::<SwitchInFlight>().is_none())
            });
            crate::mcp::drain(&mut rig.world);
            (pending, held, switched)
        });
        let answered = try_outcome(&pending);
        gate.send(()).expect("塞いだ仕事が待っている");
        settle(&mut rig.world);
        let down = rig.shutdown();

        let mcp_errors = events
            .iter()
            .filter(|e| e.level == tracing::Level::ERROR && e.message().starts_with("[mcp]"))
            .count();
        assert_eq!(
            (steady, held, switched, answered, mcp_errors, down),
            (
                true,
                None,
                true,
                Some(outcome::ng(resolve::NOT_ACTIVE)),
                0,
                true
            ),
            "（A の定常・塞いでいる間・B へ替わった・答え・[mcp] の ERROR・降ろせた）"
        );
        assert_eq!(
            outcome::ng(resolve::NOT_ACTIVE).content,
            vec![ToolContent::Text(
                "NG:Specified ghost is not active".to_owned()
            )]
        );
    }

    #[test]
    fn closing_while_the_write_waits_drops_the_reply_and_the_queue() {
        let mut rig = rig_with(r"\0A\e");
        let gate = block(&mut rig.world);

        let pending = set_call(&mut rig.world, "test.closing", "1");
        crate::mcp::drain(&mut rig.world);
        let held = try_outcome(&pending);
        crate::mcp::close(&mut rig.world);
        let dropped = matches!(pending.try_answer(), Err(areka_actor::ReplyError::Dropped));
        let queue_left = rig.world.get_non_send::<WriteQueue>().is_some();
        gate.send(()).expect("塞いだ仕事が待っている");
        let down = rig.shutdown();

        assert_eq!(
            (held, dropped, queue_left, down),
            (None, true, false, true),
            "（塞いでいる間・答え口が落ちた・書きの列が残る・降ろせた）"
        );
    }
}
