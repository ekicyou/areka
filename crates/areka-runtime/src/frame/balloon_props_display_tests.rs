//! バルーンのプロパティの表が答える面・書字方向・書ける範囲が、表示の今の定義と今の面から解いた値と
//! 一致する檻（実 GPU の装着の足場）。
//!
//! `\b[ID]` の合図は台本の受け口へ配り、seriko が返すはずの表示の指令（面の表示・置き換え）は
//! 取り出しの線へ送る。取り出し・切り替え・文字層の再追従の相を流し切ってから比べる。

use std::path::Path;
use std::time::Instant;

use areka_actor::RetainedSender;
use areka_emo_text::writing::WritingDirectionDecision;
use areka_placement::seat::put_in_seat_map;

use super::*;
use crate::assets::build_boot_assets;
use crate::balloon_face_cue::BalloonFaceCueSink;
use crate::balloon_face_facts::FaceFact;
use crate::balloon_props::BalloonQuantity;
use crate::balloon_props_derive::derive_face_props;
use crate::frame::run_text_scale_phase;
use crate::frame::switch::run_switch_phase;
use crate::shell_balloon_resolve::SkinCandidate;
use crate::skin_switch::{SkinKind, SkinSwitchInFlight, SkinSwitchStage, SwapFinish};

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
    (rig, present)
}

fn feed(rig: &Rig, scope: u32, face: u32) {
    BalloonFaceCueSink::new(rig.wiring.balloon_props.clone()).emit(cue(
        scope,
        CueCommand::BalloonSurface {
            key: face.to_string(),
        },
    ));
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
            },
            stage: SkinSwitchStage::Committed {
                epoch: 1,
                replies,
                kept: [0, 1].into(),
                finish: SwapFinish::Balloon {
                    scopes,
                    author_dpi: 96,
                },
                marked: None,
                committed_at: Instant::now(),
            },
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
