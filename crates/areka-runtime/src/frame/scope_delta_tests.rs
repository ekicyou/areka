//! シェルとバルーンの切り替えの後始末で、窓の集まりを新しい答えに合わせる檻。

use std::time::Instant;

use areka_placement::reseed::BalloonPlacementInputs;
use areka_placement::resolver::PointPx;
use areka_placement::scope_set::declared_scopes;
use areka_placement::seat::put_in_seat_map;
use areka_placement::source::{DescriptSource, GhostTitles};
use areka_sylphya::{Axis, PersistKey};
use wintf::ecs::WindowPos;

use super::*;
use crate::frame::switch::run_switch_phase;
use crate::shell_balloon_resolve::SkinCandidate;
use crate::shell_box_assets::ShellBoxAssets;
use crate::shell_cursor_assets::ShellCursorAssets;
use crate::skin_switch::{SkinKind, SkinSwitchInFlight, SkinSwitchStage, SwapFinish};

fn kv(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|&(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

fn candidate(dir: PathBuf) -> SkinCandidate {
    SkinCandidate {
        folder: "next".to_owned(),
        dir,
        name: None,
        hidden: false,
        shared: false,
    }
}

impl Rig {
    fn shell_source(&self) -> ShellWorldSource {
        self.wiring
            .scope_adds
            .sources
            .as_ref()
            .expect("材料が据わっている")
            .shell
            .clone()
    }

    /// 頼んだ段の印を置き、返信を待たずに後始末まで差し替えの相を回す。
    fn finish_switch(&mut self, kind: SkinKind, kept: &[u32], finish: SwapFinish) -> Vec<String> {
        let target = candidate(match kind {
            SkinKind::Shell => emo2_root().join("shell").join("next"),
            SkinKind::Balloon => PathBuf::from("balloon/next"),
        });
        put_in_seat_map(
            &mut self.world,
            SEAT,
            SkinSwitchInFlight {
                kind,
                target,
                stage: SkinSwitchStage::Committed {
                    epoch: 1,
                    replies: Vec::new(),
                    kept: kept.iter().copied().collect(),
                    finish,
                    marked: None,
                    committed_at: Instant::now(),
                },
            },
        );
        capture_logs(|| run_switch_phase(&mut self.wiring, SEAT, &mut self.world))
    }

    /// 新しいシェルへの切り替えを後始末まで回す（集まりは起動と同じ関数で descript から導く）。
    fn switch_shell(
        &mut self,
        ghost_kv: &[(&str, &str)],
        shell_kv: &[(&str, &str)],
        kept: &[u32],
    ) -> Vec<String> {
        let source = DescriptSource {
            ghost_kv: kv(ghost_kv),
            shell_kv: kv(shell_kv),
            shell_dir: PathBuf::from("shell/next"),
            titles: GhostTitles::from_scope_titles((0..5).map(|s| (s, format!("s{s}")))),
        };
        let finish = SwapFinish::Shell {
            natives: Default::default(),
            declared: declared_scopes(&source.ghost_kv, &source.shell_kv),
            shell_source: Some(self.shell_source()),
            source,
            balloon: BalloonPlacementInputs {
                author_dpi: 96,
                windowpositions: BTreeMap::new(),
            },
            restored: Vec::new(),
            boxes: ShellBoxAssets::default(),
            cursors: ShellCursorAssets::default(),
            tooltips: Default::default(),
        };
        self.finish_switch(SkinKind::Shell, kept, finish)
    }

    fn switch_balloon(&mut self, kept: &[u32]) -> Vec<String> {
        let finish = SwapFinish::Balloon {
            natives: Default::default(),
            scopes: Vec::new(),
            author_dpi: 192,
        };
        self.finish_switch(SkinKind::Balloon, kept, finish)
    }

    /// 名指しで窓を足し終えた席にする。
    fn add_named(&mut self, scope: u32) {
        self.name(scope);
        self.phase();
        let index = self.requests.borrow().len() - 1;
        self.deliver(index, Ok(built(scope)));
        self.phase();
    }

    fn request(&self, index: usize) -> std::cell::Ref<'_, ScopeBuildRequest> {
        std::cell::Ref::map(self.requests.borrow(), |r| &r[index].0)
    }

    fn char_x(&self, scope: usize) -> i32 {
        let gw = seat_windows(&self.world, SEAT).expect("席の窓の表");
        let window = gw.char_window(scope).expect("窓");
        self.world
            .get::<WindowPos>(window)
            .and_then(|p| p.position)
            .expect("位置")
            .x
    }
}

fn removed_scopes(logs: &[String]) -> Vec<&String> {
    logs.iter()
        .filter(|l| l.contains("scope_removed"))
        .collect()
}

#[test]
fn a_shell_switch_removes_windows_outside_the_new_set_and_adds_the_missing_ones() {
    let mut rig = Rig::new();
    rig.add_named(3);
    assert_eq!(rig.window_scopes(), vec![0, 1, 3], "前提");
    let new_shell = rig.shell_source();

    let logs = rig.switch_shell(
        &[],
        &[
            ("kero.balloon.offsetx", "0"),
            ("char2.balloon.offsetx", "0"),
            ("seriko.dpi", "192"),
        ],
        &[0, 1],
    );

    assert_eq!(
        rig.window_scopes(),
        vec![0, 1],
        "新しい集まりに無い 3 が外れる"
    );
    assert_eq!(rig.has_targets(3), (false, false));
    let removed = removed_scopes(&logs);
    assert_eq!(removed.len(), 1, "{logs:#?}");
    assert!(
        removed[0].contains("scope=3") && removed[0].contains("reason=\"shell_switch\""),
        "{removed:#?}"
    );
    assert_eq!(rig.requested(), vec![3, 2], "新しい集まりの 2 を足す");
    {
        let request = rig.request(1);
        assert!(
            Arc::ptr_eq(&request.shell.target, &new_shell.target),
            "足す窓は入れ替えた材料で組む"
        );
        assert_eq!(request.author_dpi.shell, 192, "新しいシェルの作者の DPI");
    }
    rig.deliver(1, Ok(built(2)));
    rig.phase();
    assert_eq!(rig.window_scopes(), vec![0, 1, 2]);
    assert_eq!(rig.has_targets(2), (true, true));
}

#[test]
fn the_pending_at_commit_is_cancelled_and_its_late_result_makes_no_window() {
    let mut rig = Rig::new();
    rig.name(3);
    rig.phase();
    rig.route(show(shell_target(3), 0));
    rig.say(3, "古い台本");

    let logs = capture_logs(|| cancel_pending(&mut rig.wiring, SEAT, &mut rig.world));

    assert!(rig.wiring.scope_adds.pending.is_empty());
    assert!(rig.wiring.attached(), "作成待ちが無くなった");
    assert_eq!(
        rig.wiring
            .scope_adds
            .naming_generation
            .load(std::sync::atomic::Ordering::Relaxed),
        1,
        "走っている台本に名指しし直させる"
    );
    assert!(
        logs.iter().any(|l| l.contains("level=DEBUG")
            && l.contains("scope=3")
            && l.contains("dropped_held=1")),
        "{logs:#?}"
    );
    assert!(
        rig.wiring
            .runtime
            .borrow()
            .state()
            .actor_state(&ActorKey::from("3"))
            .is_none(),
        "文字の層が溜めた文字を忘れる"
    );
    assert!(
        rig.requests.borrow()[0].1.send(Ok(built(3))).is_err(),
        "受信端を捨てた"
    );
    rig.phase();
    assert_eq!(rig.window_scopes(), vec![0, 1]);
}

#[test]
fn a_cancelled_pending_scope_forgets_the_face_it_asked_for() {
    use crate::balloon_props::{BalloonQuantity, FaceProps};

    let mut rig = Rig::new();
    rig.name(3);
    rig.phase();
    rig.wiring.balloon_props.note_requested(3, 4);

    cancel_pending(&mut rig.wiring, SEAT, &mut rig.world);

    let face = FaceProps {
        validwidth: 100,
        validwidth_initial: 99,
        validheight: 110,
        validheight_initial: 109,
        lines: 7,
        lines_initial: 6,
        basepos: (0, 0),
        char_width: Some(10),
        background: None,
        vertical: false,
    };
    let faces = (0..=4).map(|id| (id, face)).collect();
    rig.wiring.balloon_props.install(3, faces, 5);
    assert_eq!(
        rig.wiring
            .balloon_props
            .scope_text(3, BalloonQuantity::Num)
            .as_deref(),
        Some("0"),
        "取り消した前の頼みは、次の束に持ち越さない"
    );
}

#[test]
fn a_naming_after_commit_stays_on_the_line_until_the_finish_and_is_made_with_the_new_materials() {
    let mut rig = Rig::new();
    put_in_seat_map(
        &mut rig.world,
        SEAT,
        SkinSwitchInFlight {
            kind: SkinKind::Balloon,
            target: candidate(PathBuf::from("balloon/next")),
            stage: SkinSwitchStage::Committed {
                epoch: 1,
                replies: vec![(0, reply_channel::<PresentOutcome>().1)],
                kept: [0, 1].into(),
                finish: SwapFinish::Balloon {
                    natives: Default::default(),
                    scopes: Vec::new(),
                    author_dpi: 192,
                },
                marked: None,
                committed_at: Instant::now(),
            },
        },
    );
    rig.name(3);
    rig.phase();
    assert!(
        rig.requested().is_empty(),
        "確定から後始末までは取り出さない"
    );

    rig.switch_balloon(&[0, 1]);

    assert_eq!(rig.requested(), vec![3], "後始末の最後に取り出して足す");
    let request = rig.request(0);
    assert_eq!(request.balloon_root, PathBuf::from("balloon/next"));
    assert_eq!(request.author_dpi.balloon, 192);
}

#[test]
fn a_window_named_after_the_request_is_removed_and_a_naming_after_commit_remakes_it_with_its_surface()
 {
    let mut rig = Rig::new();
    let seriko = seat_seriko(&mut rig.world);
    rig.add_named(3);
    let mut sink = seriko.sink.clone();
    sink.emit(cue(3, CueCommand::ShowSurface { id: 10 }));
    rig.name(3);

    let logs = rig.switch_balloon(&[0, 1]);

    assert_eq!(removed_scopes(&logs).len(), 1, "{logs:#?}");
    assert_eq!(rig.window_scopes(), vec![0, 1]);
    assert_eq!(
        rig.requested(),
        vec![3, 3],
        "外したスコープを名指しで作り直す"
    );
    let shown = seriko.finish();
    let threes = shown
        .iter()
        .filter(|c| {
            matches!(c, DisplayCommand::Show { scope, surface_id: 10, .. } if scope.as_str() == "3")
        })
        .count();
    assert_eq!(threes, 2, "seriko が今の面を出し直す: {shown:#?}");
}

#[test]
fn a_new_scope_surface_between_commit_and_finish_is_held_quietly_and_reshown_after_the_finish() {
    let mut rig = Rig::new();
    let seriko = seat_seriko(&mut rig.world);
    put_in_seat_map(
        &mut rig.world,
        SEAT,
        SkinSwitchInFlight {
            kind: SkinKind::Balloon,
            target: candidate(PathBuf::from("balloon/next")),
            stage: SkinSwitchStage::Committed {
                epoch: 1,
                replies: vec![(0, reply_channel::<PresentOutcome>().1)],
                kept: [0, 1].into(),
                finish: SwapFinish::Balloon {
                    natives: Default::default(),
                    scopes: Vec::new(),
                    author_dpi: 192,
                },
                marked: None,
                committed_at: Instant::now(),
            },
        },
    );
    let mut sink = seriko.sink.clone();
    sink.emit(cue(2, CueCommand::ShowSurface { id: 10 }));
    rig.name(2);

    let logs = capture_logs(|| {
        rig.route(show(shell_target(2), 10));
        rig.route(show(crate::target_map::balloon_target(2), 0));
        rig.phase();
    });

    assert_eq!(count_level(&logs, "ERROR"), 0, "{logs:#?}");
    assert!(
        logs.iter()
            .any(|l| l.contains("level=DEBUG") && l.contains("scope=2")),
        "{logs:#?}"
    );
    assert!(rig.requested().is_empty(), "確定から後始末までは作らない");

    rig.switch_balloon(&[0, 1]);

    assert_eq!(rig.requested(), vec![2], "後始末で名指しを取り出して足す");
    assert_eq!(
        rig.wiring.scope_adds.pending[&2].held.len(),
        2,
        "確定から後始末までのシェルとバルーンの指令は作成待ちへ移る"
    );
    rig.route(show(shell_target(2), 10));
    assert_eq!(
        rig.wiring.scope_adds.pending[&2].held.len(),
        2,
        "出し直した面は同じ表示対象の面へ畳んで、窓ができるまで預かる"
    );
    let shown = seriko.finish();
    let twos = shown
        .iter()
        .filter(|c| {
            matches!(c, DisplayCommand::Show { scope, surface_id: 10, .. } if scope.as_str() == "2")
        })
        .count();
    assert_eq!(twos, 2, "seriko が読み捨てられた面を出し直す: {shown:#?}");
}

#[test]
fn scope_one_standing_on_shell_kero_keys_goes_with_a_keyless_shell_and_returns_at_its_memory() {
    let mut rig = Rig::new();
    let logs = rig.switch_shell(&[], &[], &[0]);
    assert_eq!(rig.window_scopes(), vec![0], "鍵の無いシェルで相方が外れる");
    assert_eq!(removed_scopes(&logs).len(), 1, "{logs:#?}");
    assert!(rig.requested().is_empty());

    rig.switch_shell(&[], &[("kero.balloon.offsetx", "0")], &[0]);
    assert_eq!(rig.requested(), vec![1], "鍵のあるシェルで相方が戻る");
    let at = PointPx { x: 700, y: 300 };
    let remembered = [(Axis::X, at.x + 150), (Axis::Y, at.y)]
        .map(|(axis, v)| (PersistKey::WindowPos { scope: 1, axis }, v.to_string()));
    rig.deliver(
        0,
        Ok(ScopeBuilt {
            restored: remembered.into(),
            ..built(1)
        }),
    );
    rig.phase();
    assert_eq!(rig.window_scopes(), vec![0, 1]);
    assert_eq!(rig.has_targets(1), (true, true));
    assert_eq!(rig.char_x(1), at.x, "戻った窓は記憶の位置に立つ");
}

#[test]
fn scope_one_of_a_ghost_with_kero_name_stays_across_shells() {
    let mut rig = Rig::new();
    for shell in [&[][..], &[("kero.balloon.offsetx", "0")][..]] {
        let logs = rig.switch_shell(&[("kero.name", "相方")], shell, &[0, 1]);
        assert!(removed_scopes(&logs).is_empty(), "{logs:#?}");
        assert_eq!(rig.window_scopes(), vec![0, 1]);
        assert!(rig.requested().is_empty());
    }
}

#[test]
fn a_shell_switch_puts_the_new_shells_forced_balloon_sync_on_the_seat_keeping_the_remembered_sync()
{
    use areka_placement::display_scaling::seat_display_scaling;
    let mut rig = Rig::new();
    let remembered = seat_display_scaling(&rig.world, SEAT).balloon_sync;
    rig.switch_shell(&[], &[("sakura.balloon.syncscale", "true")], &[0, 1]);
    let scaling = seat_display_scaling(&rig.world, SEAT);
    assert!(scaling.forced.is_synced(0));
    assert!(!scaling.forced.is_synced(1));
    assert_eq!(scaling.balloon_sync, remembered);

    rig.switch_shell(&[], &[], &[0, 1]);
    assert!(!seat_display_scaling(&rig.world, SEAT).forced.is_synced(0));
}

/// 時間つきの移動と透明度を、スコープ 0・1・3 の窓で走らせ始めた席（フレームの時刻 0）。
fn start_timed_changes(rig: &mut Rig) {
    use crate::frame::timed_window::{TimedRequest, run_timed_window_phase};
    use crate::look_cue_args::{AlphaDirective, LookValue};
    use crate::move_cue::{CueStamp, MotionSpec, MoveMode, parse_move_directive};
    use areka_sakura::EasingChoice;
    use areka_talk::{FlowId, TalkId};
    use dola::time::testing::ms;

    let motion = MotionSpec {
        duration: ms(1000),
        easing: EasingChoice::Linear,
    };
    let stamp = CueStamp {
        fire_time: at_ms(0),
        flow: Some(FlowId::Main(TalkId(7))),
    };
    rig.world.insert_resource(wintf::ecs::FrameTime(at_ms(0)));
    {
        let mut timed = rig.wiring.timed.borrow_mut();
        for scope in [1, 3] {
            let tokens = ["--X=500", "--base=global"].map(String::from);
            timed.accept(TimedRequest::Move {
                directive: parse_move_directive(scope, &tokens).directive,
                motion: motion.clone(),
                mode: MoveMode::Async {
                    event: Some("OnDone".into()),
                },
                stamp,
                release: None,
                k: areka_emo_compose::ScaleRatio::ONE,
            });
        }
        timed.accept(TimedRequest::SetAlpha {
            directive: AlphaDirective {
                scope: 0,
                value: LookValue::Percent(0.0),
            },
            motion,
            stamp,
        });
    }
    run_timed_window_phase(&mut rig.wiring, SEAT, &mut rig.world);
    let timed = rig.wiring.timed.borrow();
    assert!(timed.moving(1) && timed.moving(3), "前提: 動いている");
    drop(timed);
    rig.world.insert_resource(wintf::ecs::FrameTime(at_ms(250)));
}

/// シェルの切り替えは、動いている移動を知らせの種なしで止め（外すスコープの移動も）、透明度は
/// 終わりの値で保つ。
#[test]
fn a_shell_switch_stops_timed_moves_without_seeds_and_keeps_the_looks() {
    let mut rig = Rig::new();
    rig.add_named(3);
    start_timed_changes(&mut rig);

    rig.switch_shell(
        &[],
        &[
            ("kero.balloon.offsetx", "0"),
            ("char2.balloon.offsetx", "0"),
        ],
        &[0, 1],
    );

    let mut timed = rig.wiring.timed.borrow_mut();
    assert!(!timed.moving(1) && !timed.moving(3));
    assert_eq!(timed.look(0).alpha, 0.0, "終わりの値で保つ");
    let advanced = timed.advance(&mut rig.world, SEAT, at_ms(500));
    assert!(advanced.ended.is_empty(), "{:?}", advanced.ended);
    assert_eq!(timed.look(0).alpha, 0.0);
}

/// バルーンの切り替えは時間つきの変化に触らない。
#[test]
fn a_balloon_switch_leaves_timed_changes_running() {
    let mut rig = Rig::new();
    rig.add_named(3);
    start_timed_changes(&mut rig);

    rig.switch_balloon(&[0, 1, 3]);

    let timed = rig.wiring.timed.borrow();
    assert!(timed.moving(1) && timed.moving(3));
    assert_eq!(timed.look(0).alpha, 100.0, "まだ刻んでいない");
}
