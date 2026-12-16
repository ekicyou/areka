//! フレームの全体の鍵の門の見張り（実 GPU・`present_frame` の本番の道）。
//!
//! 門を通す実行時と門を外して毎フレーム全部回す実行時に同じ変化の列を当て、毎フレームの答え
//! （読み戻しの画素・矢印・当たりの行・送りの状態・区画の置き場・箱の写し）が同じことを見る。
//! 変化の列は鍵の欄をそれぞれ少なくとも 1 度動かし、変化の後に何も変えないフレームを挟んで、
//! そのフレームが門で抜けることも数で見る。

use std::sync::Arc;

use areka_emo_present::balloon_marker::{MarkerImage, MarkerPair};
use areka_sakura::contract::{ActorKey, CueCommand};
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::World;
use dola::TimePoint;
use dola::time::testing::{at_ms, ms};
use wintf::ecs::{Arrangement, GraphicsCore, Visual};

use super::box_sync_tests::{SHELL_IMAGE, layout};
use super::present_frame;
use super::test_support::{
    balloon, choice, com_world, cue, cursor_model, emote, fake_resolver, geo_model, instant,
    physical, render_frame, text,
};
use super::{
    ChoiceHitRow, Margin, ResolvedBalloonText, ShownBox, TextArea, TextLayerRuntime,
    TextSlotBinding,
};
use crate::place::{PlaceKey, TextPlace};
use crate::scroll_marker::{MarkerKind, PlaceScroll, ScrollDir};
use crate::state::TextLayerConfig;
use crate::surface::TextSurface;

/// 既定の 12px の字で 2〜3 行しか入らないバルーン。
const IMAGE: (u32, u32) = (120, 40);
/// 全部の字が見えている時刻。
const LATE: TimePoint = TimePoint::MAX;
/// 既定の置き場（`(幅 − 20, 15)` と `(幅 − 20, 高さ − 15)`）の矢印の中の点。
const UP: (f32, f32) = (105.0, 17.0);
const DOWN: (f32, f32) = (105.0, 27.0);

fn actor() -> ActorKey {
    ActorKey::from("0")
}

/// 10×5 の不透明な矢印（`tint` で絵を見分ける）。
fn arrow(tint: u8) -> Arc<MarkerImage> {
    Arc::new(MarkerImage {
        asset: Default::default(),
        width: 10,
        height: 5,
        bgra: [tint, tint, tint, 255].repeat(50),
    })
}

fn pair(tint: u8) -> MarkerPair {
    MarkerPair {
        up: Some(arrow(tint)),
        down: Some(arrow(tint)),
    }
}

struct Rig {
    world: World,
    rt: TextLayerRuntime,
    window: Entity,
    slot: Entity,
}

impl Rig {
    fn frame(&mut self, at: TimePoint) {
        present_frame(&mut self.rt, &mut self.world, at).expect("フレーム");
    }
}

/// 1 フレームの答え。
#[derive(Debug, PartialEq)]
struct Answer {
    pixels: Vec<Option<Vec<u8>>>,
    arrows: Vec<(Option<MarkerKind>, Option<MarkerKind>)>,
    rows: Vec<Vec<ChoiceHitRow>>,
    scrolls: Vec<Option<PlaceScroll>>,
    arrangements: Vec<Option<Arrangement>>,
    boxes: Vec<ShownBox>,
}

fn answer(rig: &mut Rig, places: &[PlaceKey]) -> Answer {
    render_frame(&mut rig.world);
    let (rt, world) = (&rig.rt, &rig.world);
    Answer {
        pixels: places
            .iter()
            .map(|p| {
                rt.surface_at(p)
                    .map(|s| s.read_back(world).expect("read_back"))
            })
            .collect(),
        arrows: places
            .iter()
            .map(|p| {
                (
                    rt.marker_at_point(world, p, UP),
                    rt.marker_at_point(world, p, DOWN),
                )
            })
            .collect(),
        rows: places
            .iter()
            .map(|p| rt.choice_hit_rows_at(p).to_vec())
            .collect(),
        scrolls: places.iter().map(|p| rt.scrolls.get(p).cloned()).collect(),
        arrangements: places
            .iter()
            .map(|p| {
                rt.surfaces
                    .get(p)
                    .and_then(|r| world.get::<Arrangement>(r.surface.owner()).copied())
            })
            .collect(),
        boxes: rt.shown_boxes(&actor()).to_vec(),
    }
}

type Step = (&'static str, TimePoint, fn(&mut Rig));

/// 門を通す側と外した側へ同じ変化を当て、変化のフレームと何も変えないフレームの答えを比べる。
/// 何も変えないフレームは門を通す側で必ず門で抜ける。
fn watch(make: fn(bool) -> Rig, places: &[PlaceKey], steps: &[Step]) {
    let mut gated = make(false);
    let mut full = make(true);
    for (n, &(label, at, change)) in steps.iter().enumerate() {
        for rig in [&mut gated, &mut full] {
            change(rig);
        }
        for again in [false, true] {
            gated.frame(at);
            full.frame(at);
            assert_eq!(
                answer(&mut gated, places),
                answer(&mut full, places),
                "{label}（{}）で門を通した答えが全部回した答えと同じ",
                if again {
                    "何も変えない次のフレーム"
                } else {
                    "変化のフレーム"
                }
            );
        }
        assert_eq!(
            gated.rt.frame_gate_hits,
            n as u32 + 1,
            "{label} の後の何も変えないフレームは門で抜ける"
        );
    }
    assert_eq!(full.rt.frame_gate_hits, 0, "門を外した側は抜けない");
}

fn balloon_rig(gate_off: bool) -> Rig {
    let (world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.frame_gate_off = gate_off;
    rt.set_balloon_markers(actor(), pair(255));
    rt.register_actor(
        actor(),
        TextSlotBinding::new(slot, window, 1.0, IMAGE, IMAGE),
        ResolvedBalloonText::resolve(&geo_model(), IMAGE),
    );
    rt.apply_cue(&cue("0", ms(0), CueCommand::Text("アヒルの子".into())));
    Rig {
        world,
        rt,
        window,
        slot,
    }
}

fn noop(_: &mut Rig) {}

fn overflow(rig: &mut Rig) {
    for _ in 0..6 {
        rig.rt
            .apply_cue(&instant("0", CueCommand::NewLine { ratio: 1.0 }));
        rig.rt
            .apply_cue(&instant("0", CueCommand::Text("い".into())));
    }
}

fn older(rig: &mut Rig) {
    rig.rt.scroll_manual_at(&balloon("0"), ScrollDir::Older, 2);
}

fn newer(rig: &mut Rig) {
    rig.rt.scroll_manual_at(&balloon("0"), ScrollDir::Newer, 2);
}

fn other_arrows(rig: &mut Rig) {
    rig.rt.set_balloon_markers(actor(), pair(64));
}

fn add_choice(rig: &mut Rig) {
    rig.rt.apply_cue(&choice("0", "A"));
}

fn hover(rig: &mut Rig) {
    rig.rt.inject_choice_hover(&actor(), Some(0));
}

fn settle(rig: &mut Rig) {
    rig.rt.note_choice_wait_began();
    rig.rt.settle_choices_at(&balloon("0"));
}

fn rewrite_after_clear(rig: &mut Rig) {
    rig.rt.apply_cue(&instant("0", CueCommand::Clear));
    rig.rt
        .apply_cue(&instant("0", CueCommand::Text("アヒルの子".into())));
}

fn reinstall_lookahead(rig: &mut Rig) {
    rig.rt.set_surface_resolver(fake_resolver());
}

fn other_input(rig: &mut Rig) {
    rig.rt.layout_input.insert(
        balloon("0"),
        ResolvedBalloonText::resolve(&cursor_model(), IMAGE),
    );
}

fn rescale(rig: &mut Rig) {
    let binding = TextSlotBinding::new(rig.slot, rig.window, 1.5, physical(IMAGE, 1.5), IMAGE);
    rig.rt
        .refresh_actor_binding(&actor(), binding, &geo_model());
}

/// 装置の変化の印だけを立てる（描画の係の窓の資源は前の装置のまま使えるように、装置そのものは替えない）。
fn new_device(rig: &mut Rig) {
    rig.world.resource_mut::<GraphicsCore>().set_changed();
}

fn nudge_surface(rig: &mut Rig) {
    let owner = rig.rt.surfaces[&balloon("0")].surface.owner();
    let mut arrangement = rig
        .world
        .get_mut::<Arrangement>(owner)
        .expect("区画の Arrangement");
    arrangement.offset.x += 3.0;
}

fn set_slot_visible(rig: &mut Rig, visible: bool) {
    rig.world
        .get_mut::<Visual>(rig.slot)
        .expect("差し込み口")
        .is_visible = visible;
}

fn hide_slot(rig: &mut Rig) {
    set_slot_visible(rig, false);
}

fn show_slot(rig: &mut Rig) {
    set_slot_visible(rig, true);
}

fn clear(rig: &mut Rig) {
    rig.rt.apply_cue(&instant("0", CueCommand::Clear));
}

#[test]
fn gated_balloon_frames_answer_the_same_as_full_frames() {
    let steps: &[Step] = &[
        ("装着", at_ms(0), noop),
        ("字が進む", at_ms(60), noop),
        ("字が全部見える", LATE, noop),
        ("行があふれる", LATE, overflow),
        ("手動で古い側へ", LATE, older),
        ("差し込み口を隠す", LATE, hide_slot),
        ("差し込み口を出す", LATE, show_slot),
        ("矢印の絵の差し替え", LATE, other_arrows),
        ("自動へ戻る", LATE, newer),
        ("選択肢", LATE, add_choice),
        ("強調", LATE, hover),
        ("選択肢を済ませる", LATE, settle),
        ("消して同じ字を書き直す", LATE, rewrite_after_clear),
        ("先読みの入れ直し", LATE, reinstall_lookahead),
        ("配置の入力の差し替え", LATE, other_input),
        ("拡大率の再追従", LATE, rescale),
        ("装置の変化の印", LATE, new_device),
        ("区画の位置が外で動く", LATE, nudge_surface),
        ("消す", LATE, clear),
    ];
    watch(balloon_rig, &[balloon("0")], steps);
}

/// 余白つきの面でも、差し込み口の位置が外で動けば次のフレームに元の所へ置き直す。
#[test]
fn a_slot_moved_from_outside_is_placed_again_under_a_margined_surface() {
    let mut rig = balloon_rig(false);
    rig.frame(LATE);
    let place = balloon("0");
    let home = *rig.world.get::<Arrangement>(rig.slot).expect("差し込み口");
    let render = rig.rt.surfaces.get_mut(&place).expect("描き手");
    let area = TextArea {
        margin: Margin {
            left: 4,
            top: 3,
            right: 2,
            bottom: 1,
        },
        ..TextArea::flat(render.surface.region_size(), (home.offset.x, home.offset.y))
    };
    let binding = TextSlotBinding::new(rig.slot, rig.window, 1.0, IMAGE, IMAGE);
    let margined = TextSurface::attach(&mut rig.world, &binding, &area).expect("付ける");
    std::mem::replace(&mut render.surface, margined).release(&mut rig.world);
    rig.frame(LATE);
    let owner = rig.rt.surfaces[&place].surface.owner();
    assert_ne!(owner, rig.slot, "前提: 面の持ち主は差し込み口の子");
    let hits = rig.rt.frame_gate_hits;
    rig.frame(LATE);
    assert_eq!(rig.rt.frame_gate_hits, hits + 1, "何も変わらなければ抜ける");

    let slot = rig.slot;
    rig.world
        .get_mut::<Arrangement>(slot)
        .expect("差し込み口")
        .offset
        .x += 3.0;
    rig.frame(LATE);
    assert_eq!(rig.rt.frame_gate_hits, hits + 1, "位置が動けば抜けない");
    assert_eq!(rig.world.get::<Arrangement>(slot), Some(&home));
}

/// サーフェス 0 の箱 a（(10,20)）と b（(0,100)）に文字を書いて拡大率 1 で登録した組。
fn box_rig(gate_off: bool) -> Rig {
    let (mut world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.frame_gate_off = gate_off;
    rt.set_box_layout(&mut world, layout(), fake_resolver(), vec![]);
    rt.apply_cue(&emote("0", "0"));
    rt.apply_cue(&text("0", "あ"));
    let mut rig = Rig {
        world,
        rt,
        window,
        slot,
    };
    show_picture(&mut rig, 0);
    rig
}

fn show_picture(rig: &mut Rig, picture: u32) {
    let shell = TextSlotBinding::new(rig.slot, rig.window, 1.0, SHELL_IMAGE, SHELL_IMAGE);
    rig.rt
        .sync_box_bindings(&mut rig.world, &[(actor(), Some((shell, picture)))]);
}

fn box_key(name: &str) -> PlaceKey {
    PlaceKey {
        actor: actor(),
        place: TextPlace::Box(super::test_support::box_name(&layout(), 0, name)),
    }
}

fn picture_1(rig: &mut Rig) {
    show_picture(rig, 1);
}

fn picture_3(rig: &mut Rig) {
    show_picture(rig, 3);
}

fn picture_0(rig: &mut Rig) {
    show_picture(rig, 0);
}

fn more_text(rig: &mut Rig) {
    rig.rt.apply_cue(&text("0", "い"));
}

fn hide(rig: &mut Rig) {
    rig.rt.hide_boxes(&actor());
}

#[test]
fn gated_box_frames_answer_the_same_as_full_frames() {
    let steps: &[Step] = &[
        ("装着", LATE, noop),
        ("字が届く", LATE, more_text),
        ("絵の切替で置き場所が動く", LATE, picture_1),
        ("はみ出す置き場所", LATE, picture_3),
        ("元の絵", LATE, picture_0),
        ("箱を隠す印", LATE, hide),
    ];
    watch(box_rig, &[box_key("a"), box_key("b")], steps);
}
