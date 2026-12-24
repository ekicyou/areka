//! WARP の装置で色つきの字を描いた区画を外して付け直した後の画素を、新しく付けた区画とバイトで比べる。
//!
//! 外す回は実行部（記録の DC）を捨てた後も差し込み口の描画の木が命令の列の複製を持つので、その回と
//! 付け直しの回を WARP で通す（落ちず、新しい区画と同じ画素になること）。見本は emo2 の同梱バルーン・
//! 横書き・拡大率 1.0。

#[path = "support/mod.rs"]
mod support;

use areka_emo_text::actor::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding};
use areka_emo_text::state::TextLayerConfig;
use areka_parsers::balloon::{BalloonModel, parse_str};
use areka_sakura::contract::{ActorKey, CueCommand, TimePoint, TimeSpan};
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::name::Name;
use bevy_ecs::prelude::World;
use dola::time::testing::ms;
use support::fixture::{emo2_balloon_root, read_balloon_file};
use support::{
    cue, damage_row, make_world_with_warp, present_at, read_container, render_frame, set_frame_time,
};
use wintf::ecs::{Visual, Window};

const IMAGE: (u32, u32) = (400, 224);
const LINES: [&str; 6] = [
    "おっはよー！今日も😀いくで",
    "昼間から晴れて👨\u{200D}👩\u{200D}👧と散歩",
    "夜は😀星を見る",
    "もう一行😀",
    "まだ続く",
    "おわり",
];

fn model(extra: &str) -> BalloonModel {
    let dir = emo2_balloon_root();
    let mut overlay = read_balloon_file(&dir, "balloons0s.txt");
    overlay.push_str(extra);
    // 画素の期待は動きも余白も無い字の面のもの（見本の字の現れ方には左右されない）。
    parse_str(&read_balloon_file(&dir, "descript.txt"), Some(&overlay)).with_text_reveal_raw(None)
}

struct Region {
    rt: TextLayerRuntime,
    binding: TextSlotBinding,
    slot: Entity,
}

fn spawn(world: &mut World, name: &str, resolved: &ResolvedBalloonText) -> Region {
    let window = world.spawn(Window::default()).id();
    let slot = world
        .spawn((
            Name::new(name.to_owned()),
            Visual::default(),
            ChildOf(window),
        ))
        .id();
    world.flush();
    let binding = TextSlotBinding::new(slot, window, 1.0, IMAGE, IMAGE);
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.register_actor(ActorKey::from("0"), binding, resolved.clone());
    for (i, line) in LINES.iter().enumerate() {
        if i > 0 {
            rt.apply_cue(&cue("0", ms(0), CueCommand::NewLine { ratio: 1.0 }, ms(0)));
        }
        rt.apply_cue(&cue(
            "0",
            ms(0),
            CueCommand::Text((*line).to_owned()),
            ms(0),
        ));
    }
    Region { rt, binding, slot }
}

fn frame(
    world: &mut World,
    regions: &mut [&mut Region],
    t: TimeSpan,
) -> Vec<log_capture_kit::CapturedEvent> {
    set_frame_time(world, TimePoint::ZERO + t);
    for r in regions.iter_mut() {
        present_at(&mut r.rt, world, t).expect("present_frame");
    }
    render_frame(world)
}

#[test]
fn warp_reattach_after_color_glyphs_matches_a_fresh_region() {
    let actor = ActorKey::from("0");
    let resolved = ResolvedBalloonText::resolve(&model(""), IMAGE);
    let left = model("").validrect().left().unwrap_or(0);
    let collapsed =
        ResolvedBalloonText::resolve(&model(&format!("\r\nvalidrect.right,{left}\r\n")), IMAGE);
    assert!(collapsed.region.is_collapsed(), "潰れた描画範囲");

    let mut world = make_world_with_warp();
    let mut main = spawn(&mut world, "main", &resolved);
    let mut t = ms(1_000);
    frame(&mut world, &mut [&mut main], t);
    assert!(main.rt.surface(&actor).is_some(), "色つきの字を描いた区画");

    main.rt
        .register_actor(actor.clone(), main.binding, collapsed);
    t = t + ms(50);
    frame(&mut world, &mut [&mut main], t);
    assert!(main.rt.surface(&actor).is_none(), "潰れた区画は外れる");
    t = t + ms(50);
    frame(&mut world, &mut [&mut main], t);

    main.rt
        .register_actor(actor.clone(), main.binding, resolved.clone());
    t = t + ms(50);
    let events = frame(&mut world, &mut [&mut main], t);
    let row = damage_row(&world, &events, main.slot).expect("付け直した区画の行");
    assert_eq!(row.field_str("mode"), Some("full"), "{row:?}");

    let mut fresh = spawn(&mut world, "fresh", &resolved);
    frame(&mut world, &mut [&mut main, &mut fresh], t);
    let reattached = read_container(&world, main.slot);
    assert!(reattached.iter().any(|&b| b != 0), "字が描かれている");
    assert!(
        reattached == read_container(&world, fresh.slot),
        "付け直した区画が新しい区画と違う"
    );

    drop(world);
}
