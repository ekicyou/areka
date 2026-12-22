//! バルーンのプロパティの表が答える面・書字方向・書ける範囲が、表示の今の定義と今の面から解いた値と
//! 一致する檻（実 GPU の装着の足場）。
//!
//! `\b[ID]` の合図は台本の受け口へ配り、seriko が返すはずの表示の指令（面の表示・置き換え）は
//! 取り出しの線へ送る。取り出し・切り替え・文字層の再追従の相を流し切ってから比べる。
//! 末尾の [`Live`] を使う檻だけは、表示の指令も切り替えの依頼も本物の seriko と橋渡しを通す。

use std::path::Path;
use std::time::Instant;

use areka_actor::{ActorHandle, RetainedSender};
use areka_emo_text::writing::WritingDirectionDecision;
use areka_kanade::TalkGap;
use areka_placement::seat::put_in_seat_map;
use areka_seriko::{BindResolver, DefaultBinds, SerikoSink, SurfaceResolver, spawn_seriko};
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::FrameTime;

use super::*;
use crate::adapter::PresentBridge;
use crate::assets::{build_balloon_assets, build_boot_assets};
use crate::balloon_face_cue::BalloonFaceCueSink;
use crate::balloon_face_facts::FaceFact;
use crate::balloon_props::BalloonQuantity;
use crate::balloon_props_derive::derive_face_props;
use crate::frame::run_text_scale_phase;
use crate::frame::switch::run_switch_phase;
use crate::session_hooks::test_support::seat_sink;
use crate::shell_balloon_resolve::SkinCandidate;
use crate::skin_switch::{SkinKind, SkinSwitchInFlight, SkinSwitchStage, SwapFinish};
use crate::switch_assets::{SwapBuilt, SwapSlot};

const COMPARED: [BalloonQuantity; 4] = [
    BalloonQuantity::Num,
    BalloonQuantity::Vertical,
    BalloonQuantity::ValidWidth,
    BalloonQuantity::ValidHeight,
];

/// 面 2 を足した emo2 のバルーンの写しで、スコープ 0 の面 0 と面 2 の設定に `face0`・`face2` を足したもの。
fn balloon_with(face0: &str, face2: &str) -> TempPath {
    let dir = two_face_balloon_root();
    let base = std::fs::read_to_string(dir.child("balloons0s.txt")).expect("面 0 の設定");
    for (name, extra) in [("balloons0s.txt", face0), ("balloons2s.txt", face2)] {
        std::fs::write(dir.child(name), format!("{base}\r\n{extra}\r\n")).expect("面の設定を置く");
    }
    dir
}

/// 取り出し・切り替え・文字層の再追従の相を、指令が尽きるまで回す。
fn settle(rig: &mut Rig) {
    for _ in 0..2 {
        run_drain_phase(&mut rig.wiring, SEAT, &mut rig.world);
        run_switch_phase(&mut rig.wiring, SEAT, &mut rig.world);
        run_text_scale_phase(&mut rig.wiring, &mut rig.world);
    }
}

/// `balloon` で起動のスコープ 0・1 を装着し、面 0 を出した席と、表示の指令の送り手。
fn booted(balloon: &Path) -> (Rig, RetainedSender<PresentCommand>) {
    let assets = build_boot_assets(&emo2_root(), balloon, &[0, 1], 96, 96).expect("資産");
    let mut rig = Rig::booted(assets);
    let (present, rx) = areka_actor::retained_channel();
    rig.wiring.rx = rx;
    for scope in [0, 1] {
        present
            .send(show(balloon_target(scope), 0))
            .expect("線は生きている");
    }
    settle(&mut rig);
    seed_standard_sizes(&mut rig);
    (rig, present)
}

/// 窓を作る道が据える標準の位置の材料を、檻の席の窓にも据える。
fn seed_standard_sizes(rig: &mut Rig) {
    let windows = areka_placement::seat_windows::seat_windows(&rig.world, SEAT)
        .cloned()
        .expect("席の窓");
    let extent = areka_emo_present::presenter::NativeExtent { w: 100, h: 100 };
    for scope in windows.scopes() {
        let char_window = windows.char_window(scope).expect("キャラクターの窓");
        rig.world
            .entity_mut(char_window)
            .insert(areka_placement::display_scaling::StandardSizes {
                char: extent,
                balloon: extent,
            });
    }
}

fn face_cue(scope: u32, face: u32) -> TalkCue {
    cue(
        scope,
        CueCommand::BalloonSurface {
            key: face.to_string(),
        },
    )
}

fn feed(rig: &Rig, scope: u32, face: u32) {
    BalloonFaceCueSink::new(rig.wiring.balloon_props.clone()).emit(face_cue(scope, face));
}

fn table(wiring: &RuntimeWiring, scope: u32) -> [Option<String>; 4] {
    COMPARED.map(|q| wiring.balloon_props.scope_text(scope, q))
}

/// 表示の今の面・今の定義・文字の配置先の原寸から解いた値。
fn displayed(wiring: &RuntimeWiring, scope: u32) -> [Option<String>; 4] {
    let model = &wiring.balloon_models[&scope];
    let extent = wiring
        .presenter
        .text_slot_view(balloon_target(scope))
        .expect("文字の配置先")
        .surface_size();
    let area = derive_face_props(
        model,
        &FaceFact {
            extent,
            dominant_color: None,
        },
        &wiring.line_config,
        &|_, _| None,
    );
    [
        wiring
            .presenter()
            .current_surface_id(balloon_target(scope))
            .expect("表示の今の面")
            .to_string(),
        WritingDirectionDecision::resolve(model)
            .vertical_property_value()
            .to_string(),
        area.validwidth.to_string(),
        area.validheight.to_string(),
    ]
    .map(Some)
}

fn assert_agrees(rig: &Rig, scope: u32) {
    assert_eq!(
        table(&rig.wiring, scope),
        displayed(&rig.wiring, scope),
        "scope{scope} の表と表示"
    );
}

/// 新しいバルーンの資産で置き換えを取り出しの線へ送り、頼んだ段の印を置く（seriko の出し直しと同じく
/// スコープ 0 は面 `show0`、ほかは面 0 を出す）。
fn request_switch(
    rig: &mut Rig,
    present: &RetainedSender<PresentCommand>,
    balloon: &Path,
    show0: u32,
) {
    let assets = build_boot_assets(&emo2_root(), balloon, &[0, 1], 96, 96).expect("資産");
    let mut replies = Vec::new();
    let mut scopes = Vec::new();
    for b in assets.balloons {
        let (reply, rx) = reply_channel();
        present
            .send(PresentCommand::ReplaceTarget {
                target: balloon_target(b.scope),
                emo_world: Box::new(b.emo_world),
                atlas: b.atlas,
                author_dpi: 96,
                show: Some((if b.scope == 0 { show0 } else { 0 }, BindSet::default())),
                reply: Some(reply),
            })
            .expect("線は生きている");
        replies.push((b.scope, rx));
        scopes.push((b.scope, b.definitions, b.background_color, b.props));
    }
    put_flight(
        rig,
        balloon,
        SkinSwitchStage::Committed {
            epoch: 1,
            replies,
            kept: [0, 1].into(),
            finish: SwapFinish::Balloon {
                natives: Default::default(),
                scopes,
                author_dpi: 96,
            },
            marked: None,
            committed_at: Instant::now(),
        },
    );
}

/// `balloon` への切り替えの印を、段 `stage` で席へ置く。
fn put_flight(rig: &mut Rig, balloon: &Path, stage: SkinSwitchStage) {
    put_in_seat_map(
        &mut rig.world,
        SEAT,
        SkinSwitchInFlight {
            kind: SkinKind::Balloon,
            target: SkinCandidate {
                dir: balloon.to_path_buf(),
                folder: "next".to_owned(),
                name: None,
                hidden: false,
                shared: false,
            },
            stage,
        },
    );
}

#[test]
fn after_attach_the_table_answers_what_the_display_shows() {
    let balloon = balloon_with("", "validrect.left,60");
    let (rig, _present) = booted(balloon.path());
    for scope in [0, 1] {
        assert_eq!(rig.wiring.balloon_faces[&scope], 0);
        assert_agrees(&rig, scope);
    }
}

#[test]
fn after_a_face_change_the_table_answers_what_the_display_shows() {
    let balloon = balloon_with("", "validrect.left,60");
    let (mut rig, present) = booted(balloon.path());
    let face0 = table(&rig.wiring, 0);
    feed(&rig, 0, 2);
    present
        .send(show(balloon_target(0), 2))
        .expect("線は生きている");
    settle(&mut rig);

    assert_eq!(
        rig.wiring.presenter().current_surface_id(balloon_target(0)),
        Some(2)
    );
    assert_ne!(table(&rig.wiring, 0), face0, "前提: 面 2 は面 0 と違う値");
    assert_agrees(&rig, 0);
    assert_agrees(&rig, 1);
}

#[test]
fn a_missing_face_leaves_the_table_and_the_display_on_the_same_face() {
    let balloon = balloon_with("", "validrect.left,60");
    let (mut rig, present) = booted(balloon.path());
    feed(&rig, 0, 2);
    present
        .send(show(balloon_target(0), 2))
        .expect("線は生きている");
    settle(&mut rig);
    feed(&rig, 0, 7);
    present
        .send(show(balloon_target(0), 7))
        .expect("線は生きている");
    settle(&mut rig);

    assert_eq!(rig.wiring.balloon_faces[&0], 2);
    assert_agrees(&rig, 0);
}

#[test]
fn after_a_balloon_switch_the_table_answers_what_the_new_display_shows() {
    let (mut rig, present) = booted(&emo2_balloon_root());
    let old = table(&rig.wiring, 0);
    let next = balloon_with("validrect.left,60\r\nvertical,1", "");
    request_switch(&mut rig, &present, next.path(), 0);
    settle(&mut rig);

    assert_eq!(
        WritingDirectionDecision::resolve(&rig.wiring.balloon_models[&0]).vertical_property_value(),
        1,
        "前提: 表示は新しいバルーンの縦書きの面 0"
    );
    assert_ne!(table(&rig.wiring, 0), old, "前のバルーンの値が残らない");
    assert_agrees(&rig, 0);
    assert_agrees(&rig, 1);
}

#[test]
fn a_face_requested_during_the_switch_is_answered_and_shown_by_the_new_balloon() {
    let (mut rig, present) = booted(&emo2_balloon_root());
    let next = balloon_with("", "validrect.left,60");
    request_switch(&mut rig, &present, next.path(), 2);
    feed(&rig, 0, 2);
    assert_eq!(
        rig.wiring
            .balloon_props
            .scope_text(0, BalloonQuantity::Num)
            .as_deref(),
        Some("0"),
        "前提: 前のバルーンに面 2 は無い"
    );
    settle(&mut rig);

    assert_eq!(rig.wiring.balloon_faces[&0], 2);
    assert_eq!(
        rig.wiring.presenter().current_surface_id(balloon_target(0)),
        Some(2)
    );
    assert_agrees(&rig, 0);
    assert_agrees(&rig, 1);
}

#[test]
fn a_scope_added_later_answers_what_its_display_shows() {
    let balloon = balloon_with("", "validrect.left,60");
    let (mut rig, _present) = booted(balloon.path());
    rig.name(3);
    rig.phase();
    feed(&rig, 3, 2);
    rig.route(show(balloon_target(3), 2));
    rig.requests.borrow_mut()[0].0.balloon_root = balloon.path().to_path_buf();
    rig.deliver_real(0);
    rig.phase();
    settle(&mut rig);

    assert_eq!(rig.wiring.balloon_faces[&3], 2);
    assert_agrees(&rig, 3);
}

#[test]
fn vertical_follows_face_2_at_the_cue_and_the_rebound_text_layer_after_the_frames() {
    let balloon = balloon_with("", "vertical,1");
    let (mut rig, present) = booted(balloon.path());
    let vertical = |rig: &Rig| {
        rig.wiring
            .balloon_props
            .scope_text(0, BalloonQuantity::Vertical)
    };
    let displayed_vertical = |rig: &Rig| {
        WritingDirectionDecision::resolve(&rig.wiring.balloon_models[&0]).vertical_property_value()
    };
    assert_eq!(vertical(&rig).as_deref(), Some("0"), "前提: 面 0 は横書き");

    feed(&rig, 0, 2);
    assert_eq!(
        vertical(&rig).as_deref(),
        Some("1"),
        "合図の直後に面 2 の値"
    );
    assert_eq!(displayed_vertical(&rig), 0, "前提: 表示はまだ面 0");

    present
        .send(show(balloon_target(0), 2))
        .expect("線は生きている");
    run_drain_phase(&mut rig.wiring, SEAT, &mut rig.world);
    let rebound = run_text_scale_phase(&mut rig.wiring, &mut rig.world);
    assert!(rebound.contains(&0), "文字の層が面 2 の定義へ結び直した");
    assert_eq!(vertical(&rig), Some(displayed_vertical(&rig).to_string()));
    assert_agrees(&rig, 0);
}

/// 本物の seriko・橋渡し・切り替えの相をつないだ席。
struct Live {
    rig: Rig,
    seriko: SerikoSink,
    actor: ActorHandle,
}

impl Live {
    fn boot(balloon: &Path) -> Self {
        let (mut rig, present) = booted(balloon);
        let slot = SwapSlot::default();
        rig.wiring.swap_slot = Arc::downgrade(&slot);
        let (seriko, actor) = spawn_seriko(
            SurfaceResolver::new(BTreeMap::new()),
            DefaultBinds::default(),
            BindResolver::empty(),
            SerikoLoopConfig::disabled(),
            PresentBridge::new(present).with_swap_slot(slot),
        );
        seriko.set_facts(crate::skin_facts_copy::copy(
            rig.wiring.presenter(),
            [0, 1].into_iter(),
        ));
        seat_sink(&mut rig.world, seriko.clone());
        rig.world.insert_resource(FrameTime(at_ms(0)));
        Self { rig, seriko, actor }
    }

    /// 同じ `\b[face]` の合図を、プロパティの表と seriko の両方へ流す。
    fn ask(&mut self, scope: u32, face: u32) {
        feed(&self.rig, scope, face);
        self.seriko.emit(face_cue(scope, face));
    }

    /// 切れ目の返事と資産がそろった待ちの段を置き、seriko へ差し替えを頼む所まで進める。
    fn commit_switch(&mut self, balloon: &Path) {
        let assets = build_balloon_assets(
            balloon,
            &[0, 1],
            96,
            ComposeMode::U8,
            &WicDecoderArm::new().expect("WIC のデコーダ"),
        )
        .expect("バルーンの資産");
        let (gap, gap_rx) = reply_channel();
        gap.send(TalkGap::Reached {
            marked: None,
            script: None,
        })
        .expect("受け手は在る");
        let (build, build_rx) = mpsc::channel();
        build
            .send(Ok(SwapBuilt::Balloon {
                assets,
                natives: Default::default(),
            }))
            .expect("受け手は在る");
        put_flight(
            &mut self.rig,
            balloon,
            SkinSwitchStage::Waiting {
                gap: Some(gap_rx),
                gap_result: None,
                build: build_rx,
                built: None,
            },
        );
        run_switch_phase(&mut self.rig.wiring, SEAT, &mut self.rig.world);
    }

    /// seriko を閉じて待ち合わせ、並んだ指令を全部当てた席を返す。
    fn finish(mut self) -> Rig {
        self.seriko.close().expect("seriko は生きている");
        self.actor.join().expect("Close で終わる");
        settle(&mut self.rig);
        self.rig
    }
}

/// `balloon` で起動した席で `steps` を流し切り、席と、その間の全部の記録を返す。
fn live(balloon: &Path, steps: impl FnOnce(&mut Live)) -> (Rig, Vec<CapturedEvent>) {
    capture(|| {
        let mut live = Live::boot(balloon);
        steps(&mut live);
        live.finish()
    })
}

/// 絵の面・面の定義の面・`num` が、どれも `face` で、書字方向と書ける範囲も表示と同じ。
fn assert_all_on_face(rig: &Rig, scope: u32, face: u32) {
    let shown = rig
        .wiring
        .presenter()
        .current_surface_id(balloon_target(scope));
    let defined = rig.wiring.balloon_faces.get(&scope).copied();
    let num = rig
        .wiring
        .balloon_props
        .scope_text(scope, BalloonQuantity::Num);
    assert_eq!(
        (shown, defined, num),
        (Some(face), Some(face), Some(face.to_string())),
        "scope{scope} の絵の面・定義の面・num"
    );
    assert_agrees(rig, scope);
}

/// 切り替えが `switches` 回済み、誤りの記録が 0 件で、面を替えた警告（スコープ・頼んだ面・出した面）が
/// `fell_back`、無い面を頼んだ警告（スコープ・頼んだ面）が `missing` のとおり。
fn assert_records(
    events: &[CapturedEvent],
    switches: usize,
    fell_back: &[[&str; 3]],
    missing: &[[&str; 2]],
) {
    let errors: Vec<_> = events
        .iter()
        .filter(|e| e.level == tracing::Level::ERROR)
        .collect();
    assert!(errors.is_empty(), "誤りの記録: {errors:?}");
    let named = |name: &'static str| {
        events
            .iter()
            .filter(move |e| e.field_str("event") == Some(name))
    };
    assert_eq!(named("skin_switch_done").count(), switches);
    let seen: Vec<_> = named("balloon_switch_face_fell_back")
        .map(|e| ["scope", "missing", "to"].map(|key| e.field(key).expect("欄が在る")))
        .collect();
    assert_eq!(seen, fell_back, "面を替えた警告");
    let seen: Vec<_> = named("balloon_face_missing")
        .map(|e| ["scope", "face"].map(|key| e.field(key).expect("欄が在る")))
        .collect();
    assert_eq!(seen, missing, "無い面を頼んだ警告");
}

#[test]
fn a_face_only_the_old_balloon_has_falls_back_to_face_0_everywhere() {
    let old = balloon_with("", "validrect.left,60");
    let (rig, events) = live(old.path(), |live| {
        live.ask(0, 2);
        live.commit_switch(&emo2_balloon_root());
    });

    assert_all_on_face(&rig, 0, 0);
    assert_all_on_face(&rig, 1, 0);
    assert_records(&events, 1, &[["0", "2", "0"]], &[]);
}

#[test]
fn a_face_neither_balloon_has_falls_back_to_the_previous_face_everywhere() {
    let old = balloon_with("", "validrect.left,60");
    let new = balloon_with("", "validrect.left,90");
    let mut before = None;
    let (rig, events) = live(old.path(), |live| {
        live.ask(0, 2);
        live.ask(0, 9);
        before = Some(table(&live.rig.wiring, 0));
        live.commit_switch(new.path());
    });

    assert_all_on_face(&rig, 0, 2);
    assert_all_on_face(&rig, 1, 0);
    assert_ne!(
        Some(table(&rig.wiring, 0)),
        before,
        "面 2 の値は新しいバルーンの物"
    );
    assert_records(&events, 1, &[["0", "9", "2"]], &[["0", "9"]]);
}

#[test]
fn a_missing_face_requested_during_the_switch_leaves_everything_on_the_shared_face() {
    let old = balloon_with("", "validrect.left,60");
    let new = balloon_with("", "validrect.left,90");
    let (rig, events) = live(old.path(), |live| {
        live.ask(0, 2);
        live.commit_switch(new.path());
        live.ask(0, 9);
    });

    assert_all_on_face(&rig, 0, 2);
    assert_all_on_face(&rig, 1, 0);
    assert_records(&events, 1, &[], &[["0", "9"]]);
}

#[test]
fn a_missing_face_without_a_switch_leaves_everything_on_the_shown_face() {
    let balloon = balloon_with("", "validrect.left,60");
    let (rig, events) = live(balloon.path(), |live| {
        live.ask(0, 2);
        live.ask(0, 9);
    });

    assert_all_on_face(&rig, 0, 2);
    assert_all_on_face(&rig, 1, 0);
    assert_records(&events, 0, &[], &[["0", "9"]]);
}
