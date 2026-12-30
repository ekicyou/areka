//! 窓を残して実行系だけを組み直す本体の決定論テスト。
//!
//! 切替の土台（[`SwitchRig`]）で A を起こし、置き場の単位に [`rebuild_runtime_in_place`] を当てる。
//! 確かめること: 組み直せたら同じ単位に新しい実行系が付き（seriko・loop ticker・束は残る）、新しい
//! SHIORI は `OnInitialize` の Ref0＝`reload` で起きる／起こせなければ実行系の無い単位が置き場に戻り、
//! seriko・loop ticker・束が残って、最後に降ろすと seriko の join が戻る。

use areka_kanade::KanadeMsg;
use areka_placement::seat::GhostSeatId;
use areka_user_data::profile_areka_root;

use super::*;
use crate::ghost_seats_test_support::{ghost_for_test, ghost_for_test_mut, session_for_test};
use crate::ghost_session::GhostBootInputsSource;
use crate::ghost_switch_test_support::{
    FakeShiori, SwitchRig, script_without_unload, standard_script,
};
use areka_interface::seat_current::ConfigInputs;
use areka_runtime::spine::RecordedCall;

/// A を起こして定常に着かせる（起動記録を置く＝`OnFirstBoot` を飛ばす）。
fn running_a() -> SwitchRig {
    let mut rig = SwitchRig::new(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| {
            standard_script(r"\0A\e").get("username", Ok(None))
        })),
    )]);
    rig.plant_boot_record("A");
    rig.boot("A");
    assert!(rig.wait_steady(), "A が定常に着く");
    rig
}

/// 置き場の単位の窓の側（seriko・loop ticker・束）と実行系の有無。単位が無ければ `None`。
fn slot_shape(rig: &SwitchRig) -> Option<(bool, bool, bool, bool)> {
    let ghost = ghost_for_test(&rig.world)?;
    session_for_test(&rig.world).map(|s| {
        (
            s.seriko.is_some(),
            s.loop_ticker.is_some(),
            s.sink_sources().is_some(),
            ghost.runtime().is_some(),
        )
    })
}

/// 送出端の先に生きた kanade が居るか（空の照会を投げ、返事が来れば真）。
fn kanade_answers(kanade: &std::sync::mpsc::Sender<KanadeMsg>) -> bool {
    let (reply, receiver) = areka_actor::reply_channel();
    kanade
        .send(KanadeMsg::ResourceQuery { ids: vec![], reply })
        .is_ok()
        && receiver
            .recv_timeout(std::time::Duration::from_secs(30))
            .is_ok()
}

/// 実行系を外すと単位の送出端も外れ、2 度目に外すものは無い。外した実行系と単位はどちらも降ろせる。
///
/// # 非空虚性
/// 外しても送出端を残すと 2 つ目で、外した実行系を単位に残すと 3 つ目で赤。
#[test]
fn split_runtime_drops_the_sender_and_a_second_split_is_none() {
    let mut rig = running_a();
    let (first, sender_gone, second_none) = {
        let ghost = ghost_for_test_mut(&mut rig.world).expect("A が置き場に在る");
        let first = ghost.split_runtime();
        (
            first,
            ghost.kanade().is_none(),
            ghost.split_runtime().is_none(),
        )
    };
    let old_down = first.map(|old| old.shutdown(CloseReason::System).is_ok());
    let down = rig.shutdown();

    assert_eq!(
        (old_down, sender_gone, second_none, down),
        (Some(true), true, true, true),
        "(外した実行系を降ろせた・送出端なし・2 度目は None・単位を降ろすと join が戻る)"
    );
}

/// 組み直せた: 同じ単位に新しい実行系が付き、窓の側は残り、単位の送出端の先に生きた
/// kanade が居る。新しい SHIORI は `OnInitialize` の Ref0＝`reload` で起き（由来 `Reloaded{Shiori}`）、
/// 台詞を求める GET（`OnBoot` ほか）を受けない。
///
/// # 非空虚性
/// 付け直さないと実行系が無くて赤。由来を渡し違えると `OnInitialize` の Ref0 が違うか `OnBoot` が来て赤。
#[test]
fn rebuilt_runtime_is_attached_to_the_same_unit() {
    let mut rig = running_a();
    let old_kanade = ghost_for_test(&rig.world).and_then(|s| s.kanade().cloned());
    let boot_key = |rig: &SwitchRig| ghost_for_test(&rig.world).and_then(|s| s.boot());
    let old_key = boot_key(&rig).expect("起こした実行系の鍵が在る");

    let answer = rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "A");
    let shape = slot_shape(&rig);
    let new_key = boot_key(&rig);
    let new_answers = ghost_for_test(&rig.world)
        .and_then(|s| s.kanade().cloned())
        .is_some_and(|k| kanade_answers(&k));
    let old_dead = old_kanade.is_some_and(|k| !kanade_answers(&k));
    let booted = rig.wait_for(|| {
        rig.calls("A").get(1).is_some_and(|c| {
            c.iter()
                .any(|c| matches!(c, RecordedCall::Notify { id, .. } if id == "basewareversion"))
        })
    });
    let calls = rig.calls("A");
    assert!(
        rig.shutdown(),
        "組み直した単位を降ろせる（seriko の join が戻る）"
    );

    assert!(matches!(answer, RuntimeRebuild::Rebuilt), "{answer:?}");
    assert!(
        new_key.is_some_and(|key| key != old_key),
        "起こし直すと鍵も新しい: {old_key:?} → {new_key:?}"
    );
    assert_eq!(
        (shape, new_answers, old_dead, booted),
        (Some((true, true, true, true)), true, true, true),
        "(単位の形 (seriko・ticker・束・実行系)・新しい kanade が答える・古い kanade は死んだ・新しい起動が進んだ)"
    );
    let new = &calls[1];
    assert!(
        new.iter().any(|c| matches!(
            c,
            RecordedCall::Notify { id, references } if id == "OnInitialize"
                && references.first().map(String::as_str) == Some("reload")
        )),
        "新しい SHIORI は OnInitialize(Ref0=reload) を受ける: {new:?}"
    );
    assert!(
        new.iter().all(
            |c| !matches!(c, RecordedCall::Get { id, .. } if id == "OnBoot" || id == "OnFirstBoot")
        ),
        "起動の台詞を求めない: {new:?}"
    );
}

/// 付け直すと席の kanade の送り手は新しい実行系のものになり、seriko の送り手は残る。
/// その席を降ろすと、どちらの受信端も切れる（seriko は join が戻ることで見る）。
#[test]
fn attaching_a_new_runtime_replaces_kanade_and_keeps_seriko_until_the_seat_goes_down() {
    let mut rig = running_a();
    let kanade = |rig: &SwitchRig| ghost_for_test(&rig.world).and_then(|s| s.kanade().cloned());
    let old = kanade(&rig).expect("起こした実行系の送り手");

    let answer = rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "A");
    let new = kanade(&rig).expect("付け直した実行系の送り手");
    let answers = (kanade_answers(&old), kanade_answers(&new));
    let seriko_kept = ghost_for_test(&rig.world).is_some_and(|s| s.seriko().is_some())
        && session_for_test(&rig.world)
            .and_then(|s| s.seriko.as_ref())
            .is_some_and(|actor| !actor.is_finished());
    let down = rig.shutdown();

    assert!(matches!(answer, RuntimeRebuild::Rebuilt), "{answer:?}");
    assert_eq!(answers, (false, true), "(古い kanade・新しい kanade)");
    assert!(seriko_kept);
    assert!(down, "seriko の join が戻る");
    assert!(!kanade_answers(&new), "降ろした後は新しい kanade も居ない");
}

/// 起こせなかった: 実行系の無い単位が置き場に戻り、seriko・loop
/// ticker・束が残る（呼び手が既定へ戻すときの `take_down` が正しく降ろせる）。最後に降ろすと join が戻る。
///
/// 起こす根を実在しない場所へ向けた作り口に差し替えて、2 回目の起動を同期で失敗させる。
///
/// # 非空虚性
/// 単位を置き場へ戻さないと `None` で赤。実行系を外さないまま戻すと実行系ありで赤。
#[test]
fn boot_failure_returns_the_unit_without_runtime_to_the_slot() {
    let mut rig = running_a();
    let original = rig
        .world
        .remove_non_send::<GhostBootInputsSource>()
        .expect("作り口が据わっている")
        .into_replaced();
    rig.world
        .insert_non_send(GhostBootInputsSource::Replaced(Box::new(
            move |cfg: &ConfigInputs, origin, modules| {
                let mut inputs = original(cfg, origin, modules);
                inputs.wiring.ghost_root = cfg.ghost_root.join("実在しない根");
                inputs
            },
        )));

    let answer = rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "A");
    let shape = slot_shape(&rig);
    let down = rig.shutdown();

    assert!(matches!(answer, RuntimeRebuild::BootFailed), "{answer:?}");
    assert_eq!(
        (shape, down),
        (Some((true, true, true, false)), true),
        "(単位の形 (seriko・ticker・束・実行系)・降ろすと join が戻る)"
    );
}

/// シェルのエイリアスで動いているゴーストを組み直しても、同じエイリアスのフォルダが実行系のシェルになる。
///
/// # 非空虚性
/// 欄をフォルダ名のまま渡すと、ゴースト内の `shell/master` が付いてエイリアスの先と一致せず赤。
#[test]
fn rebuilt_runtime_keeps_the_shell_alias_folder() {
    let mut rig = running_a();
    let ghost_dir = ghost_for_test(&rig.world)
        .map(|s| s.ghost_dir().to_path_buf())
        .expect("A が置き場に在る");
    let tmp = temp_path_kit::TempPath::under_target("rebuild-shell-alias");
    let alias = tmp.path().join("work").join("master");
    crate::ghost_switch_test_support::copy_tree(
        &ghost_dir.join("shell").join("master"),
        &alias,
        None,
    );
    {
        let mut ctx = rig
            .world
            .get_resource_mut::<areka_interface::boot_context::BootContext>()
            .expect("起動の文脈");
        ctx.roots = ctx.roots.clone().with_aliases(areka_ghost::Aliases {
            shells: vec![areka_ghost::ShellAlias {
                ghost: "A".to_owned(),
                dir: alias.clone(),
            }],
            ..areka_ghost::Aliases::default()
        });
    }
    let moved = crate::ghost_seats_test_support::ghost_for_test_mut(&mut rig.world)
        .is_some_and(|s| s.set_shell_dir(alias.clone(), profile_areka_root(&alias)));
    assert!(moved, "エイリアスへ移せた");

    let answer = rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "A");
    let mounted =
        ghost_for_test(&rig.world).and_then(|s| s.runtime().map(|r| r.mount().shell.dir.clone()));
    assert!(rig.shutdown(), "降ろせる");

    assert!(matches!(answer, RuntimeRebuild::Rebuilt), "{answer:?}");
    assert_eq!(mounted, Some(alias));
}

/// 窓を残す組み直しは、降ろした実行系の流れが残した位置の指令を捨てる（結線は組み直しをまたいで残るので、
/// 捨てなければ次のフレームで当たる）。
#[test]
fn a_rebuild_drops_the_moves_left_by_the_stopped_flows() {
    use areka_runtime::move_cue::PositionCue;
    use areka_talk::{FlowId, ParallelId, TalkId};

    let mut rig = running_a();
    let line = session_for_test(&rig.world)
        .and_then(|s| s.sink_sources().map(|sources| sources.move_tx.clone()))
        .expect("位置の指令の線");
    let flow = |flow| PositionCue::ResetWindowPos { flow: Some(flow) };
    line.send(flow(FlowId::Parallel(ParallelId::Script(TalkId(900)))))
        .expect("結線が受ける");
    line.send(flow(FlowId::Main(TalkId(901))))
        .expect("結線が受ける");

    let (answer, events) = log_capture_kit::capture(|| {
        rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "A")
    });
    assert!(rig.shutdown(), "組み直した単位を降ろせる");

    assert!(matches!(answer, RuntimeRebuild::Rebuilt), "{answer:?}");
    let dropped: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("stopped_flow_moves_dropped"))
        .collect();
    assert_eq!(dropped.len(), 1, "{events:?}");
    assert_eq!(dropped[0].field("dropped"), Some("1"), "{dropped:?}");
}

/// しまった着せ替えは組み直しをまたいで残り、組み直した後の登場で、前と同じ seriko から戻る。
///
/// # 非空虚性
/// 組み直しが seriko を替えると、前からの写しが変わらず赤。戻す着せ替えは、初期状態とも、もう 1 人の
/// 着せ替えのままとも違う。
#[test]
fn a_rebuild_keeps_the_stowed_dress_for_the_next_arrival() {
    use areka_runtime::consumer_ledger::test_support::carrier_cue;
    use dola::cue::CueSink;

    const ARM_STRETCHED: u32 = 1100;
    const ARM_FOLDED: u32 = 1101;
    const EYES_GLARING: u32 = 1301;
    const EYES_NORMAL: u32 = 1302;

    let sink = |rig: &SwitchRig| {
        session_for_test(&rig.world)
            .and_then(|s| s.sink_sources())
            .map(|sources| sources.surface.clone())
            .expect("seriko の送り手")
    };
    let mut rig = running_a();
    let old = sink(&rig);
    let wears = |rig: &SwitchRig, arm, eyes| {
        rig.wait_for(|| {
            old.worn_binds(0).is_some_and(|worn| {
                [ARM_STRETCHED, ARM_FOLDED, EYES_GLARING, EYES_NORMAL]
                    .into_iter()
                    .filter(|id| worn.contains(*id))
                    .eq([arm, eyes])
            })
        })
    };

    let mut talk = sink(&rig);
    talk.emit(carrier_cue("actor", &["enter", "さくら", "0"]));
    talk.emit(carrier_cue("bind-noevent", &["腕", "組み", "1"]));
    let sakura_dressed = wears(&rig, ARM_FOLDED, EYES_NORMAL);
    talk.emit(carrier_cue("actor", &["enter", "うにゅう", "0"]));
    talk.emit(carrier_cue("bind-noevent", &["目", "ジトー", "1"]));
    let sakura_stowed = wears(&rig, ARM_STRETCHED, EYES_GLARING);
    drop(talk);

    let answer = rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "A");
    let untouched = wears(&rig, ARM_STRETCHED, EYES_GLARING);
    sink(&rig).emit(carrier_cue("actor", &["enter", "さくら", "0"]));
    let restored = wears(&rig, ARM_FOLDED, EYES_NORMAL);
    sink(&rig).emit(carrier_cue("actor", &["enter", "うにゅう", "0"]));
    let seat_kept = wears(&rig, ARM_STRETCHED, EYES_GLARING);
    drop(old);
    assert!(rig.shutdown(), "組み直した単位を降ろせる");

    assert!(matches!(answer, RuntimeRebuild::Rebuilt), "{answer:?}");
    assert_eq!(
        (
            sakura_dressed,
            sakura_stowed,
            untouched,
            restored,
            seat_kept
        ),
        (true, true, true, true, true),
        "(さくらが着替えた・しまわれて別の人の姿になった・組み直しでは変わらない・さくらの姿が戻る・組み直しの時に居た人の姿も戻る)"
    );
}

/// 古い実行系を降ろすのに失敗しても組み直しは続き、失敗の記録と所要の記録がこの順に 1 件ずつ残る。
#[test]
fn failed_down_of_the_old_runtime_leaves_both_records() {
    let boots = std::cell::Cell::new(0usize);
    let mut rig = SwitchRig::new(vec![(
        "A",
        FakeShiori::Scripted(Box::new(move || {
            boots.set(boots.get() + 1);
            if boots.get() == 1 {
                script_without_unload()
            } else {
                standard_script(r"\0A\e").get("username", Ok(None))
            }
        })),
    )]);
    rig.plant_boot_record("A");
    rig.boot("A");
    assert!(rig.wait_steady(), "A が定常に着く");

    let (answer, events) = log_capture_kit::capture(|| {
        rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "A")
    });
    assert!(rig.shutdown(), "組み直した単位を降ろせる");

    assert!(matches!(answer, RuntimeRebuild::Rebuilt), "{answer:?}");
    let records: Vec<_> = events
        .iter()
        .filter_map(|e| {
            let event = e.field_str("event")?;
            ["ghost_switch_down_failed", "ghost_switch_down_ms"]
                .contains(&event)
                .then(|| (event, e.level, e.message()))
        })
        .collect();
    assert_eq!(
        records,
        [
            (
                "ghost_switch_down_failed",
                tracing::Level::ERROR,
                "実行系を降ろすのに失敗した——戻す先が無いので組み直しを続ける",
            ),
            (
                "ghost_switch_down_ms",
                tracing::Level::INFO,
                "実行系を降ろした",
            ),
        ],
        "{events:?}"
    );
}

/// 降ろした記録は、相手と結果の組だけで名・段・文・件数が決まり、欄と出所はどれも同じ。
#[test]
fn down_records_differ_only_by_target_and_result() {
    use tracing::Level;

    let failed = "ghost_switch_down_failed";
    let done = "ghost_switch_down_ms";
    let ghost_done = (done, Level::INFO, "ゴーストを降ろした");
    let ghost_failed = (
        failed,
        Level::ERROR,
        "ゴーストを降ろすのに失敗した——戻す先が無いので切替を続ける",
    );
    let runtime_done = (done, Level::INFO, "実行系を降ろした");
    let runtime_failed = (
        failed,
        Level::ERROR,
        "実行系を降ろすのに失敗した——戻す先が無いので組み直しを続ける",
    );
    let world = World::new();
    for (target, result, expected) in [
        (DownTarget::Ghost, Ok(()), vec![ghost_done]),
        (DownTarget::Ghost, Err(()), vec![ghost_failed]),
        (DownTarget::Runtime, Ok(()), vec![runtime_done]),
        (
            DownTarget::Runtime,
            Err(()),
            vec![runtime_failed, runtime_done],
        ),
    ] {
        let ((), events) = log_capture_kit::capture(|| {
            shut_down_timed(&world, GhostSeatId::FIRST, target, || result)
        });
        let records: Vec<_> = events
            .iter()
            .map(|e| {
                (
                    e.field_str("event").unwrap_or_default(),
                    e.level,
                    e.message(),
                )
            })
            .collect();
        assert_eq!(records, expected, "{target:?} {result:?}");
        for e in &events {
            assert_eq!(
                e.field_names_sorted(),
                ["event", "ghost", "message", "ms", "seat"],
                "{e:?}"
            );
            assert_eq!(
                e.target, "areka_session::ghost_session::ghost_session_runtime",
                "{e:?}"
            );
        }
    }
}

/// 組み直しは、新しい実行系の鍵で結線の知らせと席を据えた知らせを 1 件ずつ送り、窓の知らせは送らない。
#[test]
fn a_rebuild_tells_the_new_wiring_and_the_seat_once_each() {
    let mut rig = running_a();
    let inbox = areka_interface::layer_notice::subscribe(&mut rig.world);

    let answer = rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "A");
    let key = ghost_for_test(&rig.world).and_then(|s| s.boot());
    let told: Vec<_> = inbox
        .try_iter()
        .map(|notice| match notice {
            LayerNotice::RuntimeWired { boot, kanade } => {
                ("wired", None, Some(boot), kanade_answers(&kanade))
            }
            LayerNotice::SeatBound { seat, boot } => ("bound", Some(seat), boot, true),
            other => panic!("ほかの知らせは送らない: {other:?}"),
        })
        .collect();
    assert!(rig.shutdown(), "組み直した単位を降ろせる");

    assert!(matches!(answer, RuntimeRebuild::Rebuilt), "{answer:?}");
    assert!(key.is_some());
    assert_eq!(
        told,
        [
            ("wired", None, key, true),
            ("bound", Some(GhostSeatId::FIRST), key, true),
        ]
    );
}

/// 起こし直し: 値を書く前に起こしたゴーストへは載せない。値を書いた後は、起こした処理の中で、起こしたゴーストの
/// 記憶の書き手（そのゴーストの問い合わせ元）へ 2 つの語を載せる。記録の出所はインストールのモジュールの名前。
#[test]
fn reboot_reseeds_the_values_into_the_new_ghost() {
    use areka_ghost::sylphya_wiring::from_sylphya_provider;
    use areka_runtime::spine::SPIN_WAIT;
    use areka_sakura::sysvar::{ResolvedVar, resolve_system_var};
    use log_capture_kit::capture;

    let mut rig = SwitchRig::new(vec![
        (
            "A",
            FakeShiori::Scripted(Box::new(|| standard_script("\\0A\\e"))),
        ),
        (
            "B",
            FakeShiori::Scripted(Box::new(|| standard_script("\\0B\\e"))),
        ),
    ]);
    let reseeds = |events: Vec<log_capture_kit::CapturedEvent>| -> Vec<_> {
        events
            .into_iter()
            .filter(|e| e.field_str("event") == Some("install_names_reseeded"))
            .collect()
    };
    let ((), before) = capture(|| rig.boot("A"));
    assert!(reseeds(before).is_empty(), "値を書く前は載せない");
    rig.world.insert_resource(LastNameWords {
        ghost: Some("甲".to_owned()),
        object: Some("ゴースト甲".to_owned()),
    });
    assert!(rig.shutdown(), "A を降ろす");

    let ((), after) = capture(|| rig.boot("B"));
    let resolved = ghost_for_test(&rig.world)
        .and_then(|s| s.runtime())
        .map(|runtime| {
            runtime
                .sylphya_publisher()
                .barrier_within(SPIN_WAIT)
                .expect("書き手は生きている");
            let asker = ghost_asker_id(&runtime.mount().shiori.dir);
            let snapshot = from_sylphya_provider(runtime.sylphya_reader().clone(), asker)("");
            ["lastghostname", "lastobjectname"].map(|word| resolve_system_var(word, &snapshot))
        });
    let master = rig.root.ghost_dir("B").join("ghost").join("master");
    assert!(rig.shutdown(), "B を降ろす");

    let reseeded = reseeds(after);
    assert_eq!(reseeded.len(), 1, "起こしたら 1 回載せ直す");
    assert_eq!(reseeded[0].target, "areka::install::names");
    assert_eq!(reseeded[0].field_str("ghost"), Some("甲"));
    assert_eq!(reseeded[0].field_str("object"), Some("ゴースト甲"));
    let asker = reseeded[0].field_str("asker").expect("問い合わせ元が載る");
    assert_eq!(
        std::path::Path::new(asker),
        master,
        "起こし直した B の問い合わせ元（B の SHIORI のフォルダ）へ載せる"
    );
    assert_eq!(
        resolved,
        Some(["甲", "ゴースト甲"].map(|text| ResolvedVar::Text(text.to_owned())))
    );
}

/// 起動の文脈の SHIORI の読み方の指定が、組み直しの起動入力へ届く。
#[test]
fn a_rebuild_boots_with_the_module_policy_of_the_boot_context() {
    use areka_interface::boot_context::ModulePolicy;
    let mut rig = running_a();
    let seen = rig.record_modules();
    rig.world.resource_mut::<BootContext>().modules = ModulePolicy::Skip;

    let answer = rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "A");
    let down = rig.shutdown();

    assert!(matches!(answer, RuntimeRebuild::Rebuilt), "{answer:?}");
    assert_eq!(*seen.borrow(), [ModulePolicy::Skip]);
    assert!(down);
}
