//! 実採取の emo2 の挨拶を台本の SHIORI で流し、演出の列と交信の列を全順序で固める e2e。
//!
//! 台本の偽物（`ScriptedShioriBackend`）が凍結した OnFirstBoot の `Value` を返し、それが
//! kanade→start-relay→dispatcher→sakura→`RecordingSink` へ届くまでを注入時刻だけで駆動する
//! （talk の前進は `DispatcherMsg::Tick` の `now` だけ・実時計は talk を進めない）。駆動の輪は
//! 壁時計の deadline で括り、poll は `yield_now()`。台本に無い呼び出しは偽物が panic して赤になる。
//!
//! ハードコードした期待列 `expected_greeting_sequence` がドリフトの錨（凍結 Value が変われば
//! compile が別の列を産み一致しなくなる）。観測は受け手の受領までで、実描画は見ない。
//!
//! 同じ `ghost` テストバイナリで spine と並走するので、共有ゴースト（`shared_test_ghost()`）を
//! 使い回し、駆動の輪は壁時計で括る（CPU の競合は到達を遅らせるだけ）。

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use areka_ghost::dispatcher::DispatcherMsg;
use areka_ghost::{GhostBootOptions, ShioriWiring, SystemVarWiring, TickerMode, boot};
use areka_kanade::ShioriBackend;
use areka_parsers::charset::DefaultEncoding;
use areka_sakura::contract::{ActorKey, CueCommand, TalkCue};
use areka_shiori_client::ExitKind;
use dola::time::testing::at_ms;

use crate::common::run_bounded_shutdown;
use crate::emo2_greeting_fixture::{frozen_onfirstboot_value, shared_test_ghost};
use crate::recorder::{ExchangeKind, ExchangeOutcome, ExchangeRecord, Recorder};
use crate::spine_e2e_test::{RecordingSink, ScriptedShioriBackend};

/// 凍結した挨拶の一周を積んだ台本の偽の SHIORI。`OnTranslate` は偽物の既定の 204。
///
/// `OnFirstBoot` が Value を返すので kanade は `OnBoot` を飛ばす（台本に積まない）。
fn greeting_backend() -> ScriptedShioriBackend {
    ScriptedShioriBackend::builder()
        .notify("OnInitialize", Ok(()))
        .get("username", Ok(None))
        .get("OnFirstBoot", Ok(Some(frozen_onfirstboot_value())))
        .notify("basewareversion", Ok(()))
        .notify("OnClose", Ok(()))
        .unload(Ok(ExitKind::Clean))
        .build()
        .0
}

/// 凍結した emo2 の初回起動の挨拶が決定論的にコンパイルされる期待演出列
/// （(actor, command) の全順序・117 件）。
///
/// sakura コンパイラ規則から構造的に導出し、実 parse+compile の観測列と照合済み。要点: 非空台本は先頭に
/// ClearAll（actor 0）を前置／話者スコープ指定（p タグ・裸の数字スコープとも）が actor を切替
/// （SpeakerScope・cue は生まない）／bang コマンド（move / bind 等）は command_carrier(name, tokens) 経由で
/// Custom キャリア cue を生む／サーフェス指定は Emote{key}／ウェイトは第一級 Wait／改行は NewLine{ratio}／
/// テキスト run は Text／終端で以降を切詰め。凍結 Value が変われば compile 出力が変わり本列に一致しなくなる。
///
/// at/duration の float は照合しない（テキスト速度チューニングが台本改変なしに壊すため）——
/// 照合対象は (actor, command) の全順序と at の非減少性のみ。
fn expected_greeting_sequence() -> Vec<(ActorKey, CueCommand)> {
    vec![
        (ActorKey::from("0"), CueCommand::ClearAll),
        (
            ActorKey::from("1"),
            CueCommand::Emote {
                key: "静観".to_string(),
            },
        ),
        (
            ActorKey::from("1"),
            CueCommand::command_carrier(
                "move",
                vec![
                    "-353".to_string(),
                    "".to_string(),
                    "".to_string(),
                    "0".to_string(),
                    "base".to_string(),
                    "base".to_string(),
                ],
            ),
        ),
        (ActorKey::from("1"), CueCommand::NewLine { ratio: 1.5_f32 }),
        (
            ActorKey::from("0"),
            CueCommand::Emote {
                key: "1000".to_string(),
            },
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["腕".to_string(), "伸び".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["紅".to_string(), "差し".to_string(), "0".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["口".to_string(), "にこっ".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["眉".to_string(), "通常".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["目".to_string(), "笑顔".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["まばたき".to_string(), "----".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::Text("はじめましてや！！".to_string()),
        ),
        (ActorKey::from("0"), CueCommand::Wait),
        (
            ActorKey::from("0"),
            CueCommand::Text("うちは、".to_string()),
        ),
        (ActorKey::from("0"), CueCommand::Wait),
        (ActorKey::from("0"), CueCommand::NewLine { ratio: 1.0_f32 }),
        (
            ActorKey::from("0"),
            CueCommand::Text("むらさき。".to_string()),
        ),
        (ActorKey::from("0"), CueCommand::Wait),
        (ActorKey::from("0"), CueCommand::NewLine { ratio: 1.5_f32 }),
        (
            ActorKey::from("1"),
            CueCommand::Emote {
                key: "笑顔".to_string(),
            },
        ),
        (
            ActorKey::from("1"),
            CueCommand::Text("僕はエモ。".to_string()),
        ),
        (ActorKey::from("1"), CueCommand::Wait),
        (ActorKey::from("1"), CueCommand::NewLine { ratio: 1.0_f32 }),
        (
            ActorKey::from("1"),
            CueCommand::Text("クール系の可愛い娘。".to_string()),
        ),
        (ActorKey::from("1"), CueCommand::Wait),
        (ActorKey::from("1"), CueCommand::NewLine { ratio: 1.5_f32 }),
        (
            ActorKey::from("0"),
            CueCommand::Emote {
                key: "1000".to_string(),
            },
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["腕".to_string(), "組み".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["紅".to_string(), "差し".to_string(), "0".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["口".to_string(), "口開".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["眉".to_string(), "シュン".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["目".to_string(), "ジトー".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec![
                    "まばたき".to_string(),
                    "ジトー".to_string(),
                    "1".to_string(),
                ],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::Text("そこ自分でいう‥".to_string()),
        ),
        (ActorKey::from("0"), CueCommand::Wait),
        (ActorKey::from("0"), CueCommand::Text("‥".to_string())),
        (ActorKey::from("0"), CueCommand::Wait),
        (ActorKey::from("0"), CueCommand::Text("。".to_string())),
        (ActorKey::from("0"), CueCommand::Wait),
        (ActorKey::from("0"), CueCommand::NewLine { ratio: 1.5_f32 }),
        (
            ActorKey::from("1"),
            CueCommand::Emote {
                key: "照れ怒り".to_string(),
            },
        ),
        (
            ActorKey::from("1"),
            CueCommand::Text("イイジャン！".to_string()),
        ),
        (ActorKey::from("1"), CueCommand::Wait),
        (ActorKey::from("1"), CueCommand::NewLine { ratio: 1.0_f32 }),
        (ActorKey::from("1"), CueCommand::Text("‥".to_string())),
        (ActorKey::from("1"), CueCommand::Wait),
        (ActorKey::from("1"), CueCommand::Text("‥".to_string())),
        (ActorKey::from("1"), CueCommand::Wait),
        (
            ActorKey::from("1"),
            CueCommand::Text("ええと、".to_string()),
        ),
        (ActorKey::from("1"), CueCommand::Wait),
        (ActorKey::from("1"), CueCommand::NewLine { ratio: 1.5_f32 }),
        (
            ActorKey::from("0"),
            CueCommand::Emote {
                key: "1000".to_string(),
            },
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["腕".to_string(), "伸び".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["紅".to_string(), "差し".to_string(), "0".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["口".to_string(), "にこっ".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["眉".to_string(), "通常".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["目".to_string(), "通常".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["まばたき".to_string(), "通常".to_string(), "1".to_string()],
            ),
        ),
        (ActorKey::from("0"), CueCommand::NewLine { ratio: 1.5_f32 }),
        (
            ActorKey::from("1"),
            CueCommand::Emote {
                key: "静観".to_string(),
            },
        ),
        (
            ActorKey::from("1"),
            CueCommand::Text("僕は日常から".to_string()),
        ),
        (ActorKey::from("1"), CueCommand::NewLine { ratio: 1.0_f32 }),
        (
            ActorKey::from("1"),
            CueCommand::Text("「感情」を".to_string()),
        ),
        (ActorKey::from("1"), CueCommand::NewLine { ratio: 1.0_f32 }),
        (
            ActorKey::from("1"),
            CueCommand::Text("探してるんだ。".to_string()),
        ),
        (ActorKey::from("1"), CueCommand::Wait),
        (ActorKey::from("1"), CueCommand::NewLine { ratio: 1.5_f32 }),
        (
            ActorKey::from("0"),
            CueCommand::Emote {
                key: "1000".to_string(),
            },
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["腕".to_string(), "組み".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["紅".to_string(), "差し".to_string(), "0".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["口".to_string(), "にこっ".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["眉".to_string(), "通常".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["目".to_string(), "静観".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["まばたき".to_string(), "----".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::Text("つまり、、".to_string()),
        ),
        (ActorKey::from("0"), CueCommand::Wait),
        (
            ActorKey::from("0"),
            CueCommand::Emote {
                key: "1000".to_string(),
            },
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["腕".to_string(), "組み".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["紅".to_string(), "差し".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["口".to_string(), "口開".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["眉".to_string(), "悲しみ".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["目".to_string(), "ジトー".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec![
                    "まばたき".to_string(),
                    "ジトー".to_string(),
                    "1".to_string(),
                ],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::Text("エモを弄ってれば".to_string()),
        ),
        (ActorKey::from("0"), CueCommand::NewLine { ratio: 1.0_f32 }),
        (ActorKey::from("0"), CueCommand::Text("OK？".to_string())),
        (ActorKey::from("0"), CueCommand::Wait),
        (ActorKey::from("0"), CueCommand::NewLine { ratio: 1.5_f32 }),
        (
            ActorKey::from("1"),
            CueCommand::Emote {
                key: "照れ怒り".to_string(),
            },
        ),
        (
            ActorKey::from("1"),
            CueCommand::Text("ちがうよう。".to_string()),
        ),
        (ActorKey::from("1"), CueCommand::Wait),
        (ActorKey::from("1"), CueCommand::NewLine { ratio: 1.5_f32 }),
        (
            ActorKey::from("0"),
            CueCommand::Emote {
                key: "1000".to_string(),
            },
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["腕".to_string(), "伸び".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["紅".to_string(), "差し".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["口".to_string(), "笑顔2".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["眉".to_string(), "通常".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["目".to_string(), "通常".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["まばたき".to_string(), "通常".to_string(), "1".to_string()],
            ),
        ),
        (ActorKey::from("0"), CueCommand::Text("まあ、".to_string())),
        (ActorKey::from("0"), CueCommand::Wait),
        (
            ActorKey::from("0"),
            CueCommand::Emote {
                key: "1000".to_string(),
            },
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["腕".to_string(), "組み".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["紅".to_string(), "差し".to_string(), "0".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["口".to_string(), "にこっ".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["眉".to_string(), "通常".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["目".to_string(), "笑顔".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::command_carrier(
                "bind",
                vec!["まばたき".to_string(), "----".to_string(), "1".to_string()],
            ),
        ),
        (
            ActorKey::from("0"),
            CueCommand::Text("これから、".to_string()),
        ),
        (ActorKey::from("0"), CueCommand::Wait),
        (ActorKey::from("0"), CueCommand::NewLine { ratio: 1.0_f32 }),
        (
            ActorKey::from("0"),
            CueCommand::Text("よろしゅうに！".to_string()),
        ),
        (ActorKey::from("0"), CueCommand::Wait),
        (ActorKey::from("0"), CueCommand::NewLine { ratio: 1.5_f32 }),
        (
            ActorKey::from("1"),
            CueCommand::Emote {
                key: "笑顔".to_string(),
            },
        ),
        (
            ActorKey::from("1"),
            CueCommand::Text("よろしくね。".to_string()),
        ),
        (ActorKey::from("1"), CueCommand::Wait),
    ]
}

/// 駆動: dispatcher へ Tick を注入し、両 sink が期待列長へ整定するまで待ち、次に注入する時刻を返す。反復回数ではなく
/// **壁時計デッドライン**で括る（並走する spine との CPU 競合で到達が遅れても偽の赤にしない）。
/// デッドラインは宙吊り防止の上限にすぎず、talk timeline の前進は注入 Tick の `now` のみ。
/// 挨拶は複数秒の台本ゆえ `now` を **大股**（+500ms/Tick）で前進させ、単一 Tick が at 昇順で due cue を
/// 一括排出する（`dola/src/cue/schedule.rs`）。golden 列長は待機の**十分条件**（超過 Tick は排出済み
/// schedule に無害）であり、届いた列の**内容**の正しさは後段の `assert_greeting_broadcast` が担う。
fn drive_until_greeting_settles(
    runtime: &areka_ghost::GhostRuntime,
    surface_records: &Arc<Mutex<Vec<TalkCue>>>,
    text_records: &Arc<Mutex<Vec<TalkCue>>>,
    who: &str,
) -> i64 {
    let expected_len = expected_greeting_sequence().len();
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut now: i64 = 500;
    while Instant::now() < deadline {
        runtime
            .dispatcher()
            .send(DispatcherMsg::Tick { now: at_ms(now) })
            .expect("dispatcher actor should still be alive while probing for the boot talk");
        now += 500;
        let s = surface_records
            .lock()
            .expect("records mutex poisoned")
            .len();
        let t = text_records.lock().expect("records mutex poisoned").len();
        if s >= expected_len && t >= expected_len {
            return now;
        }
        // hang-guard の poll 周期（talk pacing ではない）。sim 時刻は注入 Tick の `now` のみが進める。
        std::thread::yield_now();
    }
    panic!("{who}: 起動挨拶の演出列が壁時計デッドライン内に両 sink へ届かなかった（hang guard）");
}

/// 起動から終話までの一周を注入時刻のみで駆動し、起動挨拶の演出列が凍結台本由来の期待列と
/// 全順序で一致し、正常に終わることを照合する。
#[test]
fn emo2_greeting_one_lap_records_frozen_onfirstboot_cues_and_closes_cleanly() {
    // 錠は終了の確かめまで持つ（交信列の試験の記録の消去と競らない）。
    let shared = shared_test_ghost();
    let ghost_root = shared.root().to_path_buf();

    // broadcast ゆえ surface/text の両 sink が同一の全 cue を受ける。boot 前に records ハンドルを取る。
    let surface_sink = RecordingSink::new();
    let text_sink = RecordingSink::new();
    let surface_records = surface_sink.records();
    let text_records = text_sink.records();

    let options = GhostBootOptions {
        strict_judges: None,
        ghost_root: ghost_root.clone(),
        default_encoding: DefaultEncoding::Utf8,
        shiori: ShioriWiring::Custom(Box::new(|| {
            Ok(Box::new(greeting_backend()) as Box<dyn ShioriBackend>)
        })),
        parallel_sinks: Vec::new(),
        sinks: vec![Box::new(surface_sink), Box::new(text_sink)],
        system_vars: SystemVarWiring::Custom(crate::common::test_system_vars()),
        app_profile_dir: None,
        ticker: TickerMode::Disabled,
    };

    let runtime = boot(options).expect("boot should succeed through the scripted SHIORI");

    let mut now = drive_until_greeting_settles(&runtime, &surface_records, &text_records, "cues");

    let surface = surface_records
        .lock()
        .expect("records mutex poisoned")
        .clone();
    let text = text_records.lock().expect("records mutex poisoned").clone();

    assert_greeting_broadcast(&surface, "surface");
    assert_greeting_broadcast(&text, "text");

    // `shared_test_ghost()` が錠を取った後に `profile\areka` を消すので毎回初回起動で、挨拶が終わると
    // 起動の記録が書かれる。挨拶の終わりは注入 Tick でしか来ないので、送り続けて待つ。
    crate::spine_e2e_test::spin_pumping_ticks(
        "初回起動の挨拶が終わっても起動の記録（areka.boot.count）が読み口に現れなかった",
        &mut now,
        crate::spine_e2e_test::dispatcher_tick(runtime.dispatcher()),
        || crate::spine_e2e_test::boot_record_resolved(&runtime, &ghost_root),
    );

    // shutdown（ForceQuit→OnClose NOTIFY→Unload）が clean に完走し `Ok(())` を返すこと。
    run_bounded_shutdown(
        "shutdown after the emo2 greeting",
        Duration::from_secs(15),
        runtime,
    );

    assert_eq!(
        crate::spine_e2e_test::boot_record_in_place(&ghost_root).as_deref(),
        Some("1"),
        "降ろした後のゴーストの置き場に起動の記録 BootCount=\"1\" が残る"
    );

    drop(shared);
}

/// 起動挨拶の broadcast cue 列を全順序照合する共有ヘルパ。
///
/// 期待列はハードコードした [`expected_greeting_sequence`]（実 emo2 OnFirstBoot 挨拶・117 件）。照合対象は `(actor, command)` の全順序と `at` の非減少性のみ——`at`/`duration` の float は
/// テキスト速度チューニングが台本改変なしに壊すため照合しない。broadcast ゆえ surface/text いずれの sink も
/// 同一の全順序でこれを受ける。
fn assert_greeting_broadcast(cues: &[TalkCue], who: &str) {
    let golden = expected_greeting_sequence();
    let observed: Vec<(ActorKey, CueCommand)> = cues
        .iter()
        .map(|c| (c.actor.clone(), c.command.clone()))
        .collect();
    assert_eq!(
        observed, golden,
        "{who} sink は broadcast で凍結 OnFirstBoot 挨拶の (actor, command) 全順序を受けること \
         （partition は演者側 relevance・凍結台本由来）: {cues:?}"
    );
    for pair in cues.windows(2) {
        assert!(pair[0].at <= pair[1].at, "{who} 発火列は at 昇順であるべき");
    }
}

/// 台本の偽物を交信記録デコレータ `Recorder` で包み、**交信列**（発行イベントの種別・ID・順序・結果）と
/// **演出出力列**（cue）の**双方**を同一の一周から照合する。
///
/// # 交信列の決定論（ticker 無効＋Tick は dispatcher 止まり）
/// `TickerMode::Disabled` かつ dispatcher は `Tick` を kanade へ中継しない（`TalkDone` のみ中継）ため、
/// kanade は駆動ループ中に Tick を一切受けず、定常運転由来の追加交信を発行しない。したがって交信列は
/// boot 系列（`OnInitialize` NOTIFY → `username` GET(204) → `OnFirstBoot` GET(Value) →
/// `OnTranslate` GET(204) → `basewareversion` NOTIFY）に続き、shutdown（ForceQuit）が起こす close 系列
/// （`OnClose` NOTIFY → `Unload` Clean）で閉じる。`OnFirstBoot` が Value を返すため kanade フォールスルーは
/// `OnBoot` GET を**スキップ**する（`schedule/boot.rs`）。記録は shutdown 完了後に読む。
#[test]
fn emo2_greeting_one_lap_records_both_exchange_sequence_and_cues() {
    // 錠は終了の確かめまで持つ（演出列の試験の記録の消去と競らない）。
    let shared = shared_test_ghost();
    let ghost_root = shared.root();

    let (recorder, recorder_handle) = Recorder::new(greeting_backend());
    let wiring = ShioriWiring::Custom(Box::new(move || {
        Ok(Box::new(recorder) as Box<dyn ShioriBackend>)
    }));

    let surface_sink = RecordingSink::new();
    let text_sink = RecordingSink::new();
    let surface_records = surface_sink.records();
    let text_records = text_sink.records();

    let options = GhostBootOptions {
        strict_judges: None,
        ghost_root: ghost_root.to_path_buf(),
        default_encoding: DefaultEncoding::Utf8,
        shiori: wiring,
        parallel_sinks: Vec::new(),
        sinks: vec![Box::new(surface_sink), Box::new(text_sink)],
        system_vars: SystemVarWiring::Custom(crate::common::test_system_vars()),
        app_profile_dir: None,
        ticker: TickerMode::Disabled,
    };

    let runtime = boot(options).expect("boot should succeed through Custom(Recorder(scripted))");

    drive_until_greeting_settles(&runtime, &surface_records, &text_records, "exchanges");

    // 交信列の close 系列（OnClose/Unload）は shutdown が起こすため、記録は shutdown 完了後に読む。
    run_bounded_shutdown(
        "shutdown after the recorded emo2 greeting",
        Duration::from_secs(15),
        runtime,
    );

    // ================= 記録装置 (1): 交信列（Recorder） =================
    let records: Vec<ExchangeRecord> = recorder_handle.records();

    eprintln!("observed exchange records ({} 件):", records.len());
    for (i, r) in records.iter().enumerate() {
        eprintln!(
            "  [{i}] kind={:?} id={:?} references={:?} status={:?} outcome={:?}",
            r.kind, r.id, r.references, r.status, r.outcome
        );
    }

    // (kind, id, outcome) の全順序で照合する（status() は Recorder 非記録・status フィールドは定常 nuance を
    // 持つため assert 対象外）。OnFirstBoot の Value 結果は演出列の値源と同一——二記録装置の連結固定。
    let observed: Vec<(ExchangeKind, Option<String>, ExchangeOutcome)> = records
        .iter()
        .map(|r| (r.kind.clone(), r.id.clone(), r.outcome.clone()))
        .collect();
    let mut expected_exchanges: Vec<(ExchangeKind, Option<String>, ExchangeOutcome)> = vec![
        (
            ExchangeKind::Notify,
            Some("OnInitialize".to_string()),
            ExchangeOutcome::NotifyOk,
        ),
        // username の先読み（OnInitialize 後・OnFirstBoot 前）。204＝既定の username の世界。
        (
            ExchangeKind::Get,
            Some("username".to_string()),
            ExchangeOutcome::NoContent,
        ),
    ];
    expected_exchanges.extend(
        areka_kanade::resources::BOOT_DEFAULT_POSITION_IDS
            .iter()
            .map(|id| {
                (
                    ExchangeKind::Get,
                    Some(id.as_str().to_string()),
                    ExchangeOutcome::NoContent,
                )
            }),
    );
    expected_exchanges.extend([
        (
            ExchangeKind::Get,
            Some("OnFirstBoot".to_string()),
            ExchangeOutcome::Value(frozen_onfirstboot_value()),
        ),
        // 挨拶の台詞は再生の前に OnTranslate へかける（偽物の既定は 204）。
        (
            ExchangeKind::Get,
            Some("OnTranslate".to_string()),
            ExchangeOutcome::NoContent,
        ),
        (
            ExchangeKind::Notify,
            Some("basewareversion".to_string()),
            ExchangeOutcome::NotifyOk,
        ),
        // close 系列（shutdown=ForceQuit が起こす・OnClose は best-effort NOTIFY→Unload Clean）。
        (
            ExchangeKind::Notify,
            Some("OnClose".to_string()),
            ExchangeOutcome::NotifyOk,
        ),
        (
            ExchangeKind::Unload,
            None,
            ExchangeOutcome::Unloaded("Ok(Clean)".to_string()),
        ),
    ]);
    assert_eq!(
        observed, expected_exchanges,
        "交信列: 発行イベントの種別・ID・順序・結果が boot 系列→close 系列の決定論列と一致すること"
    );

    // ================= 記録装置 (2): 演出出力列（RecordingSink） =================
    let surface = surface_records
        .lock()
        .expect("records mutex poisoned")
        .clone();
    let text = text_records.lock().expect("records mutex poisoned").clone();
    assert_greeting_broadcast(&surface, "surface");
    assert_greeting_broadcast(&text, "text");

    drop(shared);
}
