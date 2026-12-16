//! 提示が文字の面に余白を付ける時期と回数・付けられないときの記録のテスト。

use areka_parsers::balloon::{BalloonModel, Font, FontColor, Origin, ValidRect};
use areka_sakura::contract::{ActorKey, CueCommand, TalkCue};
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::Children;
use dola::TimePoint;
use dola::time::testing::{at_ms, ms};
use log_capture_kit::CapturedEvent;
use wintf::ecs::{AlphaMaskResource, Arrangement, OwnSurface};

use super::super::super::box_sync_tests::SHELL_IMAGE;
use super::super::super::held::receive_msg;
use super::super::super::lookahead_tests::{ANCHOR, Delivery, Rig};
use super::super::super::test_support::{
    add_child_slot, balloon, balloon_model_of, box_layout, box_name, capture_checked, com_world,
    cue, fake_resolver, instant, physical, window_children,
};
use super::super::super::{Margin, ResolvedBalloonText, TextSlotBinding};
use super::super::margin::MARGIN_LIMIT_MESSAGE;
use super::super::{SURFACE_LIMIT_MESSAGE, present_frame};
use crate::actor::{ChoiceHitRow, ShownBox};
use crate::layout::PositionedLine;
use crate::place::{PlaceKey, TextPlace};
use crate::reveal_fade::{REVEAL_ARG, TEXT_COMMAND};
use crate::sink::TextMsg;
use crate::state::SpanKind;
use crate::viewbox::ScrollState;

/// バルーンの画像と、その内側の文字の領域（(30, 50) から (200, 220) の手前まで）・余白。
const IMAGE: (u32, u32) = (230, 250);
const REGION: (u32, u32) = (170, 170);
const MARGIN: Margin = Margin {
    left: 30,
    top: 50,
    right: 30,
    bottom: 30,
};

/// 描画範囲 `(左, 上, 右, 下)` と現れ方の既定を決めた、字の大きさ 20 のバルーン。
fn model((left, top, right, bottom): (i32, i32, i32, i32), reveal: &str) -> BalloonModel {
    balloon_model_of(
        Origin::new(None, None),
        ValidRect::new(Some(top), Some(bottom), Some(left), Some(right)),
        Font::new(None, Some(20), FontColor::new(None, None, None)),
        None,
        None,
    )
    .with_text_reveal_raw(Some(reveal.into()))
}

fn inset(reveal: &str) -> BalloonModel {
    model((30, 50, 200, 220), reveal)
}

/// 実 GPU の世界で提示するバルーン 0 の台と、その結線。
fn stage(model: &BalloonModel, image: (u32, u32)) -> (Rig, TextSlotBinding) {
    let (world, window, slot) = com_world();
    let mut rig = Rig::new();
    rig.world = world;
    let binding = TextSlotBinding::new(slot, window, 1.0, image, image);
    register(&rig, binding, model);
    (rig, binding)
}

fn register(rig: &Rig, binding: TextSlotBinding, model: &BalloonModel) {
    rig.runtime.borrow_mut().register_actor(
        ActorKey::from("0"),
        binding,
        ResolvedBalloonText::resolve(model, binding.image_size),
    );
}

/// 提示の後の文字の面。作り直しは、送りの節の実体が替わることで見分ける。
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    node: Entity,
    margin: Margin,
    size: (u32, u32),
    /// 置いてある行の節の数。
    lines: usize,
    /// 描き手が作られてからの行の記録の回数。
    records: u64,
}

fn frame(rig: &mut Rig, place: &PlaceKey, now: TimePoint) -> Option<Seen> {
    let mut rt = rig.runtime.borrow_mut();
    rt.advance(now);
    present_frame(&mut rt, &mut rig.world, now).expect("提示");
    let render = rt.surfaces.get(place)?;
    let surface = &render.surface;
    Some(Seen {
        node: surface.scroll_node(),
        margin: surface.margin(),
        size: surface.size(),
        lines: super::line_nodes(&rt, &rig.world, place),
        records: render.executor.stats().line_records,
    })
}

/// `script` を先渡しの届いたところから流し、先渡しの直後と `times` のそれぞれで提示した文字の面。
fn play(
    rig: &mut Rig,
    script: &str,
    anchor: TimePoint,
    delivery: Delivery,
    times: &[u32],
) -> Vec<Option<Seen>> {
    let mut talk = rig.play(script, anchor, delivery);
    let mut seen = vec![frame(rig, &balloon("0"), anchor)];
    for &t in times {
        talk.tick(ms(t));
        seen.push(frame(rig, &balloon("0"), talk.at(ms(t))));
    }
    seen
}

fn messages(events: &[CapturedEvent], message: &str) -> usize {
    events.iter().filter(|e| e.message() == message).count()
}

/// 差し込み口の子の数（余白なしなら送りの節、余白つきなら余白つきの面の 1 つだけ）。
fn slot_children(rig: &Rig, slot: Entity) -> usize {
    rig.world.get::<Children>(slot).map_or(0, |c| c.len())
}

/// 台本の途中からの動きでも、先渡しの全文に在れば、最初の字より前か同じ回に 1 度だけ余白つきで作り直す。
/// 続く動きの無い台詞は、その面をそのまま使う。
#[test]
fn a_motion_in_the_full_text_rebuilds_the_surface_once_no_later_than_the_first_glyph() {
    // (台本, 最初の提示で見える行の数)。
    for (script, lines) in [
        ("\\0あ\\_w[500]\\![text,reveal,hop]い", 1),
        ("\\0\\_w[300]あ\\_w[500]\\![text,reveal,hop]い", 0),
    ] {
        let (mut rig, binding) = stage(&inset("none"), IMAGE);
        let plain = play(&mut rig, "\\0う", ANCHOR, Delivery::Staged, &[0, 100]);
        assert_eq!(plain[0], None, "{script}: 字の無い場所に面は無い");
        let flat = plain[1].expect("文字の面");
        assert_eq!((flat.margin, flat.size), (Margin::default(), REGION));
        assert_eq!(plain[2], plain[1], "{script}");

        let times = [0, 100, 400, 600, 900, 1300];
        let moved = play(&mut rig, script, at_ms(200_000), Delivery::Staged, &times);
        assert_eq!(moved[0], plain[1], "{script}: 前の台詞の字はまだ在る");
        let rebuilt = moved[1].expect("文字の面");
        assert_ne!(rebuilt.node, flat.node, "{script}: 最初の回に作り直す");
        assert_eq!((rebuilt.margin, rebuilt.size), (MARGIN, IMAGE), "{script}");
        assert_eq!(
            (rebuilt.lines, rebuilt.records),
            (lines, lines as u64),
            "{script}: 作り直した回に、見えている行をちょうど 1 度ずつ描く"
        );
        assert_eq!(slot_children(&rig, binding.slot), 1, "{script}");

        let next = play(
            &mut rig,
            "\\0え",
            at_ms(300_000),
            Delivery::Staged,
            &[0, 100],
        );
        for (i, seen) in moved[1..].iter().chain(&next).enumerate() {
            let seen = seen.expect("文字の面");
            assert_eq!(
                (seen.node, seen.margin),
                (rebuilt.node, MARGIN),
                "{script}: {i} 回目もそのまま"
            );
        }
        assert_eq!(next[1].map(|seen| seen.lines), Some(1), "{script}");
    }
}

/// 動きの無い台詞では、面は差し込み口そのもので文字の領域ちょうどの大きさのまま、作り直さず、
/// 字の現れた回だけ行を記録する。
#[test]
fn a_talk_without_motion_keeps_the_flat_surface_and_its_records() {
    let (mut rig, binding) = stage(&inset("none"), IMAGE);
    let script = "\\0あ\\n\\_w[500]い";
    let times = [0, 100, 600, 700, 900];
    let seen = play(&mut rig, script, ANCHOR, Delivery::Staged, &times);
    let first = seen[1].expect("文字の面");
    for (seen, (lines, records)) in seen[1..]
        .iter()
        .zip([(1, 1), (1, 1), (2, 2), (2, 2), (2, 2)])
    {
        let want = Seen {
            margin: Margin::default(),
            size: REGION,
            lines,
            records,
            ..first
        };
        assert_eq!(*seen, Some(want));
    }
    assert!(rig.world.get::<OwnSurface>(binding.slot).is_some());

    let (mut rig, _) = stage(&inset("fade,300"), IMAGE);
    let seen = play(&mut rig, script, ANCHOR, Delivery::Staged, &times);
    let first = seen[1].expect("文字の面");
    for seen in &seen[1..] {
        let seen = seen.expect("文字の面");
        assert_eq!(
            (seen.node, seen.margin, seen.size),
            (first.node, Margin::default(), REGION),
            "フェードだけ"
        );
    }
}

/// 余白つきの面でも、次の行が動いている間は落ち着いた行を記録し直さず、落ち着いた回に 1 度描いて門が閉じる。
#[test]
fn a_settled_line_is_not_recorded_again_while_the_next_line_moves() {
    let (mut rig, _) = stage(&inset("hop,200"), IMAGE);
    for c in [
        cue("0", ms(0), CueCommand::Text("あ".into())),
        cue("0", ms(600), CueCommand::NewLine { ratio: 1.0 }),
        cue("0", ms(600), CueCommand::Text("い".into())),
    ] {
        rig.runtime.borrow_mut().apply_cue(&c);
    }
    let place = balloon("0");
    // (時刻, 行の数, それまでの記録の回数, それまでに門で抜けた回数)。
    for (t, lines, records, hits) in [
        (0, 1, 1, 0),
        (100, 1, 2, 0),
        (250, 1, 3, 0),
        (300, 1, 3, 1),
        (600, 2, 4, 1),
        (650, 2, 5, 1),
        (700, 2, 6, 1),
        (800, 2, 7, 1),
        (850, 2, 7, 2),
    ] {
        let seen = frame(&mut rig, &place, at_ms(t)).expect("文字の面");
        let gate = rig.runtime.borrow().frame_gate_hits;
        assert_eq!(seen.margin, MARGIN, "{t}ms");
        assert_eq!(
            (seen.lines, seen.records, gate),
            (lines, records, hits),
            "{t}ms"
        );
    }
}

/// 先渡しの無い台詞では、動く字の現れた回に 1 度だけ作り直し、届いている字を全部その回に描く。
#[test]
fn without_the_full_text_the_moving_glyph_rebuilds_the_surface_in_its_own_frame() {
    let (mut rig, binding) = stage(&inset("none"), IMAGE);
    let script = "\\0あ\\n\\_w[500]\\![text,reveal,hop]い";
    let times = [0, 100, 600, 700, 1300];
    let seen = play(&mut rig, script, ANCHOR, Delivery::WithoutPreview, &times);
    let seen: Vec<Seen> = seen[1..].iter().map(|s| s.expect("文字の面")).collect();
    assert_eq!(seen[1], seen[0]);
    assert_eq!(seen[0].margin, Margin::default());
    let rebuilt = seen[2].node;
    assert_ne!(rebuilt, seen[0].node);
    assert_eq!(
        (seen[2].lines, seen[2].records),
        (2, 2),
        "2 行とも 1 度ずつ"
    );
    for seen in &seen[2..] {
        assert_eq!((seen.node, seen.margin, seen.lines), (rebuilt, MARGIN, 2));
    }
    assert_eq!(slot_children(&rig, binding.slot), 1);
}

/// 字も行も変わらなくても、動きの在る続きの先渡しが届けば、その回の提示は飛ばさず余白を付ける。
#[test]
fn a_preview_alone_opens_the_gate_and_adds_the_margin() {
    let (mut rig, _) = stage(&inset("none"), IMAGE);
    rig.runtime
        .borrow_mut()
        .apply_cue(&instant("0", CueCommand::Text("あ".into())));
    let place = balloon("0");
    let flat = frame(&mut rig, &place, at_ms(0)).expect("文字の面");
    assert_eq!(frame(&mut rig, &place, at_ms(10)), Some(flat));
    assert_eq!(rig.runtime.borrow().frame_gate_hits, 1, "前提: 門が閉じた");

    let args = [REVEAL_ARG, "hop"].map(str::to_string).to_vec();
    let upcoming: [TalkCue; 2] = [
        cue(
            "0",
            ms(500),
            CueCommand::command_carrier(TEXT_COMMAND, args),
        ),
        cue("0", ms(500), CueCommand::Text("い".into())),
    ];
    rig.runtime.borrow_mut().preview_talk(&upcoming);
    let margined = frame(&mut rig, &place, at_ms(20)).expect("文字の面");
    assert_eq!((margined.margin, margined.lines), (MARGIN, 1));
    assert_eq!(frame(&mut rig, &place, at_ms(30)), Some(margined));
    assert_eq!(rig.runtime.borrow().frame_gate_hits, 2, "門はまた閉じる");
}

/// 文字の領域が画像いっぱいなら、動きが在っても余白は 0 で、作り直しを繰り返さない。
#[test]
fn a_region_as_large_as_the_image_moves_on_the_flat_surface() {
    let (mut rig, _) = stage(&model((0, 0, 230, 250), "hop,200"), IMAGE);
    let seen = play(&mut rig, "\\0あ", ANCHOR, Delivery::Staged, &[0, 50, 100]);
    let first = seen[1].expect("文字の面");
    for (seen, records) in seen[1..].iter().zip(1..) {
        let want = Seen {
            margin: Margin::default(),
            size: IMAGE,
            records,
            ..first
        };
        assert_eq!(*seen, Some(want));
    }
}

/// 余白つきの面が在る間に画像の大きさが変われば、同じ面のまま余白を合わせて全部の行を 1 度描き直す。
/// 拡大率が変われば、新しい拡大率の余白つきの面を 1 度だけ作る。
#[test]
fn a_kept_surface_follows_the_image_and_a_new_scale_makes_it_once() {
    let balloon_model = inset("hop,200");
    let (mut rig, binding) = stage(&balloon_model, IMAGE);
    for c in [
        instant("0", CueCommand::Text("あ".into())),
        instant("0", CueCommand::NewLine { ratio: 1.0 }),
        instant("0", CueCommand::Text("い".into())),
    ] {
        rig.runtime.borrow_mut().apply_cue(&c);
    }
    let place = balloon("0");
    let before = frame(&mut rig, &place, at_ms(500)).expect("文字の面");
    assert_eq!((before.margin, before.lines), (MARGIN, 2));

    let wide = (260, 250);
    let wider = TextSlotBinding::new(binding.slot, binding.window, 1.0, wide, wide);
    register(&rig, wider, &balloon_model);
    let want = Seen {
        margin: Margin {
            right: 60,
            ..MARGIN
        },
        size: wide,
        records: before.records + 2,
        ..before
    };
    for t in [510, 520] {
        assert_eq!(frame(&mut rig, &place, at_ms(t)), Some(want), "{t}ms");
    }

    let scaled = TextSlotBinding::new(
        binding.slot,
        binding.window,
        1.25,
        physical(wide, 1.25),
        wide,
    );
    assert!(rig.runtime.borrow_mut().refresh_actor_binding(
        &ActorKey::from("0"),
        scaled,
        &balloon_model
    ));
    let next = frame(&mut rig, &place, at_ms(530)).expect("文字の面");
    assert_ne!(next.node, before.node);
    let margin = Margin {
        left: 37,
        top: 62,
        right: 75,
        bottom: 37,
    };
    assert_eq!(next.margin, margin);
    assert_eq!((next.lines, next.records), (2, 2));
    assert_eq!(frame(&mut rig, &place, at_ms(540)), Some(next));
}

/// 差し込み口が替われば古い差し込み口を空にして作り直し、余白はその時の動きの有無で決め直す。
#[test]
fn a_replaced_slot_gets_a_new_surface_and_decides_the_margin_again() {
    for (reveal, margin) in [("hop,200", MARGIN), ("none", Margin::default())] {
        let (mut rig, binding) = stage(&inset("hop,200"), IMAGE);
        rig.runtime
            .borrow_mut()
            .apply_cue(&instant("0", CueCommand::Text("あ".into())));
        let place = balloon("0");
        let old = frame(&mut rig, &place, at_ms(0)).expect("文字の面");
        assert_eq!(old.margin, MARGIN);

        let slot = add_child_slot(&mut rig.world, binding.window, "emo-text-layer-slot-2");
        register(&rig, TextSlotBinding { slot, ..binding }, &inset(reveal));
        let new = frame(&mut rig, &place, at_ms(50)).expect("文字の面");
        assert_ne!(new.node, old.node, "{reveal}");
        assert_eq!((new.margin, new.lines, new.records), (margin, 1, 1));
        assert_eq!(slot_children(&rig, binding.slot), 0, "{reveal}");
        assert_eq!(slot_children(&rig, slot), 1, "{reveal}");
        let after = frame(&mut rig, &place, at_ms(100)).expect("文字の面");
        assert_eq!(after.node, new.node, "{reveal}");
    }
}

/// 余白込みの大きさが上限を越える場所は、余白なしの面で描き続けて作り直さず、警告は面ごとに 1 度だけ。
/// 上限に収まれば余白つきで作り直し、また越えればその面の余白を 0 にして 1 度だけ警告する。
#[test]
fn a_margin_over_the_limit_is_dropped_with_one_warning_and_no_rebuild() {
    const OVER: (u32, u32) = (16_400, 100);
    const WITHIN: (u32, u32) = (16_300, 100);
    let region = (100, 0, 16_200, 100);
    let balloon_model = model(region, "hop,200");
    let (mut rig, over) = stage(&balloon_model, OVER);
    let place = balloon("0");

    let (seen, events) = capture_checked(|| {
        let mut seen = play(&mut rig, "\\0あ", ANCHOR, Delivery::Staged, &[0, 50, 300]);
        let next = at_ms(200_000);
        seen.extend(play(&mut rig, "\\0い", next, Delivery::Staged, &[0, 50]));
        seen
    });
    let seen: Vec<Seen> = seen.into_iter().flatten().collect();
    assert_eq!(seen.len(), 6);
    for now in &seen {
        assert_eq!(
            (now.node, now.margin, now.size),
            (seen[0].node, Margin::default(), (16_100, 100))
        );
    }
    assert!(seen[1].records > seen[0].records, "動く字を描き続ける");
    let warnings: Vec<_> = events
        .iter()
        .filter(|e| e.message() == MARGIN_LIMIT_MESSAGE)
        .collect();
    assert_eq!(warnings.len(), 1, "{events:?}");
    assert_eq!(warnings[0].level, tracing::Level::WARN);

    let within = TextSlotBinding::new(over.slot, over.window, 1.0, WITHIN, WITHIN);
    register(&rig, within, &balloon_model);
    let fitted = frame(&mut rig, &place, at_ms(200_100)).expect("文字の面");
    assert_ne!(fitted.node, seen[0].node);
    assert_eq!((fitted.margin.left, fitted.margin.right), (100, 100));

    let (again, events) = capture_checked(|| {
        register(&rig, over, &balloon_model);
        [110, 120, 130].map(|t| frame(&mut rig, &place, at_ms(200_000 + t)).expect("文字の面"))
    });
    for now in again {
        assert_eq!((now.node, now.margin), (fitted.node, Margin::default()));
    }
    assert_eq!(messages(&events, MARGIN_LIMIT_MESSAGE), 1, "{events:?}");
}

/// 文字の領域だけで上限を越える場所は今の記録だけを残し、余白の警告を重ねない。
#[test]
fn a_region_over_the_limit_says_so_without_the_margin_warning() {
    let (mut rig, _) = stage(&model((100, 0, 20_000, 100), "hop,200"), (20_100, 100));
    rig.runtime
        .borrow_mut()
        .apply_cue(&instant("0", CueCommand::Text("あ".into())));
    let (seen, events) =
        log_capture_kit::capture(|| [0, 50, 100].map(|t| frame(&mut rig, &balloon("0"), at_ms(t))));
    assert_eq!(seen, [None; 3]);
    assert_eq!(messages(&events, SURFACE_LIMIT_MESSAGE), 1, "{events:?}");
    assert_eq!(messages(&events, MARGIN_LIMIT_MESSAGE), 0, "{events:?}");
}

const SHELL_WITH_INSET_BOX: &str = "\
balloon.a
{
size,100,80
validrect.left,10
validrect.top,20
validrect.right,90
validrect.bottom,70
}
surface0
{
element1,balloon,a,10,20
}
";
const BOX_REGION_AT: (f32, f32) = (20.0, 40.0);
const BOX_MARGIN: Margin = Margin {
    left: 10,
    top: 20,
    right: 10,
    bottom: 10,
};

/// 箱の場所も同じ条件で余白が付く。先渡しが在れば初めから、無ければ動く字の現れた回に 1 度だけ作り直し、
/// 窓の子の並びは変わらず、当たりは文字の領域の同じ所に残る。
#[test]
fn a_box_gets_the_margin_by_the_same_rules_and_keeps_its_order_and_hits() {
    for delivery in [Delivery::Staged, Delivery::WithoutPreview] {
        let (world, window, slot) = com_world();
        let mut rig = Rig::new();
        rig.world = world;
        let layout = box_layout(SHELL_WITH_INSET_BOX);
        rig.runtime.borrow_mut().set_box_layout(
            &mut rig.world,
            layout.clone(),
            fake_resolver(),
            vec![],
        );
        let shell = TextSlotBinding::new(slot, window, 1.0, SHELL_IMAGE, SHELL_IMAGE);
        let place = PlaceKey {
            actor: ActorKey::from("0"),
            place: TextPlace::Box(box_name(&layout, 0, "a")),
        };
        let mut talk = rig.play(
            "\\0\\s[0]あ\\_w[500]\\![text,reveal,hop,200]い",
            ANCHOR,
            delivery,
        );
        let mut at = |t: u32| {
            talk.tick(ms(t));
            let mut rt = rig.runtime.borrow_mut();
            rt.advance(talk.at(ms(t)));
            rt.sync_box_bindings(&mut rig.world, &[(place.actor.clone(), Some((shell, 0)))]);
            drop(rt);
            let seen = frame(&mut rig, &place, talk.at(ms(t))).expect("箱の文字の面");
            let rt = rig.runtime.borrow();
            let surface = &rt.surfaces[&place].surface;
            let owner = surface.owner();
            let at = rig.world.get::<Arrangement>(owner).expect("配置").offset;
            let margin = surface.margin();
            let corner = (at.x + margin.left as f32, at.y + margin.top as f32);
            assert_eq!(corner, BOX_REGION_AT, "{delivery:?} {t}ms: 文字の領域");
            let mask = rig.world.get::<AlphaMaskResource>(owner);
            let mask = mask.and_then(AlphaMaskResource::mask).expect("当たり");
            let (w, h) = surface.size();
            let hits: Vec<(u32, u32)> = (0..h)
                .flat_map(|y| (0..w).map(move |x| (x, y)))
                .filter(|&(x, y)| mask.is_hit(x, y))
                .map(|(x, y)| (x - margin.left, y - margin.top))
                .collect();
            let children = window_children(&rig.world, window);
            let index = children.iter().position(|&child| child == owner);
            (seen, hits, (children.len(), index))
        };
        let (first, first_hits, order) = at(0);
        let early = at(100).0;
        let (moving, hits, moved_order) = at(600);
        let (settled, settled_hits, _) = at(900);

        let flat = delivery == Delivery::WithoutPreview;
        let wanted = if flat { Margin::default() } else { BOX_MARGIN };
        assert_eq!((first.margin, early.margin), (wanted, wanted));
        assert_eq!(early.node, first.node, "{delivery:?}");
        assert_eq!(moving.node != first.node, flat, "{delivery:?}");
        assert_eq!((moving.margin, moving.lines), (BOX_MARGIN, 1));
        assert_eq!(settled.node, moving.node, "{delivery:?}");
        assert_eq!(moved_order, order, "{delivery:?}: 窓の子の並び");
        assert!(!first_hits.is_empty(), "{delivery:?}: 前提");
        assert!(hits.len() > first_hits.len(), "{delivery:?}");
        assert!(
            first_hits.iter().all(|px| hits.contains(px)),
            "{delivery:?}"
        );
        assert_eq!(settled_hits, hits, "{delivery:?}: 動いても当たりは定位置");
    }
}

/// 動きの有無だけが違う同じ台本を提示の道で流した、1 フレームの値。
#[derive(Debug)]
struct Trace {
    lines: Vec<PositionedLine>,
    scroll: Option<ScrollState>,
    pushed: Vec<usize>,
    drawn: usize,
    slot: Option<Arrangement>,
    corner: Option<(f32, f32)>,
    hits: Vec<(u32, u32)>,
    visible: (usize, usize),
    shown: Vec<ShownBox>,
    rows: Vec<ChoiceHitRow>,
}

impl Trace {
    fn differing(&self, other: &Trace) -> Vec<&'static str> {
        [
            ("lines", self.lines == other.lines),
            ("scroll", self.scroll == other.scroll),
            ("pushed", self.pushed == other.pushed),
            ("drawn", self.drawn == other.drawn),
            ("slot", self.slot == other.slot),
            ("corner", self.corner == other.corner),
            ("hits", self.hits == other.hits),
            ("visible", self.visible == other.visible),
            ("shown", self.shown == other.shown),
            ("rows", self.rows == other.rows),
        ]
        .into_iter()
        .filter_map(|(name, same)| (!same).then_some(name))
        .collect()
    }
}

struct Walk {
    end_ms: u32,
    traces: Vec<Trace>,
    margins: Vec<Margin>,
    /// トークの終わりの印を当てる直前と直後の（済んでいない選択肢か・先渡しの欄が空か）。
    around_end: [(bool, bool); 2],
}

#[derive(Clone, Copy, Debug)]
enum Site {
    Balloon,
    Box,
}

const WALK_TALK: &str = "\\_a[x]あいう\\_a\\nえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろ\\_a[y]わをん\\_a\\nあいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよ\\n\\q[ええと、,c1]";
const WALK_FRAME_MS: u32 = 40;

/// `motion` を台本の頭に置いた（空なら置かない）同じ台本を、`site` の場所へ提示の道で最後まで流す。
fn walk(site: Site, scroll_out: Option<&str>, motion: &str) -> Walk {
    let actor = ActorKey::from("0");
    let scroll_out = scroll_out.map(str::to_string);
    let (mut rig, place, shell, slot, head) = match site {
        Site::Balloon => {
            let model = inset("none").with_text_scroll_out_raw(scroll_out);
            let (rig, binding) = stage(&model, IMAGE);
            (rig, balloon("0"), None, Some(binding.slot), "")
        }
        Site::Box => {
            let key = scroll_out.map_or(String::new(), |v| format!("text_scroll_out,{v}\n"));
            let source =
                SHELL_WITH_INSET_BOX.replacen("size,100,80\n", &format!("size,100,80\n{key}"), 1);
            let (world, window, slot) = com_world();
            let mut rig = Rig::new();
            rig.world = world;
            let layout = box_layout(&source);
            rig.runtime.borrow_mut().set_box_layout(
                &mut rig.world,
                layout.clone(),
                fake_resolver(),
                vec![],
            );
            let shell = TextSlotBinding::new(slot, window, 1.0, SHELL_IMAGE, SHELL_IMAGE);
            let place = PlaceKey {
                actor: actor.clone(),
                place: TextPlace::Box(box_name(&layout, 0, "a")),
            };
            (rig, place, Some(shell), None, "\\s[0]")
        }
    };
    let script = format!("\\0{head}{motion}{WALK_TALK}");
    let mut talk = rig.play(&script, ANCHOR, Delivery::Staged);
    let last = talk
        .times
        .last()
        .map_or(0, |t| t.to_std().as_millis() as u32);
    let sheet = (matches!(site, Site::Box)).then_some(0);
    let mut walk = Walk {
        end_ms: last,
        traces: Vec::new(),
        margins: Vec::new(),
        around_end: [(false, false); 2],
    };
    for t in (0..=last + 600).step_by(WALK_FRAME_MS as usize) {
        talk.tick(ms(t));
        let now = talk.at(ms(t));
        if let Some(shell) = shell {
            let mut rt = rig.runtime.borrow_mut();
            rt.advance(now);
            rt.sync_box_bindings(&mut rig.world, &[(actor.clone(), Some((shell, 0)))]);
        }
        let lines = rig.lines(&place, now);
        let seen = frame(&mut rig, &place, now);
        let mut rt = rig.runtime.borrow_mut();
        let mut trace = Trace {
            lines,
            scroll: None,
            pushed: Vec::new(),
            drawn: 0,
            slot: slot.and_then(|slot| rig.world.get::<Arrangement>(slot).copied()),
            corner: None,
            hits: Vec::new(),
            visible: (
                rt.balloon_shown_glyphs(&actor, sheet, now),
                rt.state
                    .place_state(&place)
                    .map_or(0, |s| s.reveal().visible(now)),
            ),
            shown: rt.shown_boxes(&actor).to_vec(),
            rows: rt.choice_hit_rows_at(&place).to_vec(),
        };
        if let Some(seen) = seen {
            walk.margins.push(seen.margin);
            trace.drawn = seen.lines;
            let render = rt.surfaces.get_mut(&place).expect("文字の面");
            trace.scroll = Some(render.executor.scroll_state());
            trace.pushed = render.surface.lines_mut().fade_ordinals().collect();
            if shell.is_some() {
                let owner = render.surface.owner();
                let at = rig.world.get::<Arrangement>(owner).expect("配置").offset;
                let margin = render.surface.margin();
                trace.corner = Some((at.x + margin.left as f32, at.y + margin.top as f32));
                let mask = rig.world.get::<AlphaMaskResource>(owner);
                let mask = mask.and_then(AlphaMaskResource::mask).expect("当たり");
                let (w, h) = render.surface.size();
                trace.hits = (0..h)
                    .flat_map(|y| (0..w).map(move |x| (x, y)))
                    .filter(|&(x, y)| mask.is_hit(x, y))
                    .map(|(x, y)| (x - margin.left, y - margin.top))
                    .collect();
            }
        }
        walk.traces.push(trace);
    }
    let state_of = |rig: &Rig| {
        let rt = rig.runtime.borrow();
        (rt.choice_active(&actor), rt.lookahead.talk.is_empty())
    };
    walk.around_end[0] = state_of(&rig);
    let _ = receive_msg(&rig.runtime, TextMsg::TalkEnded).expect("終わりの印");
    walk.around_end[1] = state_of(&rig);
    walk
}

/// 動きの有無で、配置・見える行・送りの位置・押し出しの時刻と行・見えている字の数・トークの終わり・差し込み口と
/// 箱の当たり・選択肢とアンカーの矩形が、フレームごとに同じ。余白は動きのある走りだけに付く。
#[test]
fn motions_change_neither_placement_pushes_hits_nor_counts() {
    for site in [Site::Balloon, Site::Box] {
        for scroll_out in [Some("fade,5000"), None] {
            let plain = walk(site, scroll_out, "");
            let case = format!("{site:?} {scroll_out:?}");
            assert!(
                plain.margins.iter().all(|m| *m == Margin::default()),
                "{case}"
            );
            let scrolled = |walk: &Walk| {
                walk.traces
                    .iter()
                    .any(|t| t.scroll.is_some_and(|s| s.committed != 0))
            };
            assert!(scrolled(&plain), "{case}: 前提: 送りが進む");
            if scroll_out.is_some() {
                assert!(
                    plain.traces.iter().any(|t| !t.pushed.is_empty()),
                    "{case}: 前提: 行が押し出される"
                );
            }
            assert!(plain.traces.iter().any(|t| t.visible.1 > 0), "{case}");
            match site {
                Site::Balloon => {
                    let kinds = |kind: SpanKind| {
                        plain
                            .traces
                            .iter()
                            .any(|t| t.rows.iter().any(|r| r.kind == kind))
                    };
                    assert!(
                        kinds(SpanKind::Choice) && kinds(SpanKind::Anchor),
                        "{case}: 前提: 選択肢とアンカーの当たりの矩形"
                    );
                }
                Site::Box => assert!(
                    plain
                        .traces
                        .iter()
                        .any(|t| !t.hits.is_empty() && !t.shown.is_empty()),
                    "{case}: 前提: 箱の当たり"
                ),
            }
            assert_ne!(
                plain.around_end[0], plain.around_end[1],
                "{case}: 前提: 終わりの印が効く"
            );

            for motion in [
                "\\![text,reveal,hop,4000]",
                "\\![text,reveal,swing,4000]",
                "\\![text,reveal,fade,150,hop,4000]",
            ] {
                let moved = walk(site, scroll_out, motion);
                let case = format!("{case} {motion}");
                assert_eq!(moved.traces.len(), plain.traces.len(), "{case}");
                let margin = match site {
                    Site::Balloon => MARGIN,
                    Site::Box => BOX_MARGIN,
                };
                assert!(
                    moved.margins.iter().all(|m| *m == margin),
                    "{case}: 余白が付く"
                );
                for (i, (a, b)) in plain.traces.iter().zip(&moved.traces).enumerate() {
                    assert_eq!(
                        a.differing(b),
                        Vec::<&str>::new(),
                        "{case}: {i} 番目のフレーム"
                    );
                }
                assert_eq!(moved.end_ms, plain.end_ms, "{case}: トークの終わりの時刻");
                assert_eq!(moved.around_end, plain.around_end, "{case}");
            }
        }
    }
}
