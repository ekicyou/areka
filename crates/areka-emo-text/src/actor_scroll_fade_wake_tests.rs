//! 押し出された行の薄れの起こしの口と、消える・隠れる・外れるときのテスト

use wintf::ecs::Visual;

use super::super::fade::{gate_time, slot_visible};
use super::*;

/// 1 フレームを提示した後の（時刻, 起こし, 門で抜けた累計, 台帳の行の数, 字が現れるフェードの途中か）。
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    t: i64,
    wants: bool,
    hits: u32,
    fades: usize,
    revealing: bool,
}

fn gate_at(rt: &TextLayerRuntime, world: &World, place: &PlaceKey, t: i64) -> Option<TimePoint> {
    gate_time(rt, place, slot_visible(rt, world, place), at_ms(t))
}

fn revealing(rt: &TextLayerRuntime, place: &PlaceKey, t: i64) -> bool {
    let default = rt.layout_input[place].reveal;
    rt.state
        .place_state(place)
        .is_some_and(|s| s.reveal().has_fading(at_ms(t), default))
}

/// `from` ms から `step` ms おきに `end` ms まで提示し、各フレームの後の答えを集める。
fn run_frames(
    rt: &mut TextLayerRuntime,
    world: &mut World,
    place: &PlaceKey,
    (from, end, step): (i64, i64, i64),
) -> Vec<Frame> {
    let mut frames = Vec::new();
    let mut t = from;
    while t <= end {
        present(rt, world, t);
        frames.push(Frame {
            t,
            wants: rt.wants_next_frame(world, at_ms(t)),
            hits: rt.frame_gate_hits,
            fades: ledger(rt, place).len(),
            revealing: revealing(rt, place, t),
        });
        t += step;
    }
    frames
}

fn frames_of(model: &BalloonModel, end: i64, step: i64) -> Vec<Frame> {
    let (mut world, mut rt, place, _) = talk_rig(model);
    run_frames(&mut rt, &mut world, &place, (0, end, step))
}

/// 薄れの間は毎フレーム起こして門が開き、期限のフレームを 1 回提示した後は起こさず、次のフレームから門で抜ける。
/// 台帳を数えない形（字のフェードだけを見る今までの答え）は薄れの途中で起こさない。
#[test]
fn the_gate_opens_every_frame_while_lines_fade_and_closes_after_the_expiry() {
    let frames = frames_of(&talk_model(Some("fade,300")), 1_600, 10);
    assert!(
        frames.iter().all(|f| !f.revealing),
        "前提: 字のフェードは無い"
    );
    for f in &frames {
        assert_eq!(f.wants, f.fades > 0, "{f:?}");
    }
    for pair in frames.windows(2) {
        if pair[0].wants {
            assert_eq!(pair[1].hits, pair[0].hits, "{:?} の次も門が開く", pair[0]);
        }
    }
    let last = frames
        .iter()
        .rposition(|f| f.fades > 0)
        .expect("薄れる行がある");
    let expiry = frames[last + 1];
    assert!(expiry.fades == 0 && !expiry.wants, "{expiry:?}");
    let settled = &frames[last + 1..];
    assert!(settled.len() >= 3, "期限の後のフレーム");
    for pair in settled.windows(2) {
        assert_eq!(
            pair[1].hits,
            pair[0].hits + 1,
            "{:?} の後は門で抜ける",
            pair[0]
        );
    }

    let ignoring_fades: Vec<bool> = frames.iter().map(|f| f.revealing).collect();
    let wants: Vec<bool> = frames.iter().map(|f| f.wants).collect();
    assert_ne!(ignoring_fades, wants);
}

/// 字が現れるフェードと押し出しの薄れが重なると、遅く終わる方まで起こす（どちらが遅くても）。
/// 台帳を数えない形は、押し出しの薄れが遅く終わる組で早く起こしをやめる。
#[test]
fn overlapping_reveal_and_scroll_out_fades_wake_until_the_later_end() {
    for (reveal, scroll_out, reveal_ends_later) in [
        ("fade,1000", "fade,100", true),
        ("fade,100", "fade,2000", false),
    ] {
        let model = talk_model(Some(scroll_out)).with_text_reveal_raw(Some(reveal.into()));
        let frames = frames_of(&model, 3_000, 10);
        for f in &frames {
            assert_eq!(
                f.wants,
                f.fades > 0 || f.revealing,
                "{reveal} {scroll_out} {f:?}"
            );
        }
        let last_of = |pick: fn(&Frame) -> bool| frames.iter().rposition(pick).expect("ある");
        let last_reveal = last_of(|f| f.revealing);
        let last_fade = last_of(|f| f.fades > 0);
        assert_eq!(
            last_reveal > last_fade,
            reveal_ends_later,
            "前提: {reveal} {scroll_out}"
        );
        assert_eq!(last_of(|f| f.wants), last_reveal.max(last_fade));
        assert!(
            frames.last().is_some_and(|f| !f.wants),
            "どちらも終わった後は起こさない"
        );

        let ignoring_fades = frames.iter().rposition(|f| f.revealing);
        assert_eq!(
            ignoring_fades == Some(last_reveal.max(last_fade)),
            reveal_ends_later,
            "{reveal} {scroll_out}"
        );
    }
}

/// 字の薄れ・字の動き・押し出された行の薄れが重なると、どれが最後に終わっても、その終わりまで毎フレーム起こす。
#[test]
fn fading_moving_and_scrolled_out_text_wakes_until_the_last_of_the_three_ends() {
    const FIRST_REVEAL: i64 = 5;
    const LAST_REVEAL: i64 = FIRST_REVEAL + GLYPH_INTERVAL_MS as i64 * 79;
    for (fade, motion, scroll_out, last) in [
        (1_500, 100, 100, [true, false, false]),
        (100, 1_500, 100, [false, true, false]),
        (100, 100, 2_000, [false, false, true]),
    ] {
        let model = talk_model(Some(&format!("fade,{scroll_out}")))
            .with_text_reveal_raw(Some(format!("fade,{fade},swing,{motion}")));
        let frames = frames_of(&model, 3_500, 10);
        let going = |f: &Frame| {
            let glyph = |length: i64| (FIRST_REVEAL..LAST_REVEAL + length).contains(&f.t);
            [glyph(fade), glyph(motion), f.fades > 0]
        };
        assert!(
            frames.iter().any(|f| going(f) == [true; 3]),
            "前提: 3 つが同時に在る"
        );
        for f in &frames {
            assert_eq!(f.wants, going(f).contains(&true), "{last:?} {f:?}");
        }
        let ending = frames.iter().rfind(|f| f.wants).expect("起こす");
        assert_eq!(going(ending), last, "前提: 最後に残るもの");
        assert!(frames.last().is_some_and(|f| !f.wants));
    }
}

/// 無効（キー無し・`none`・`fade,0`）なら、起こす時刻と門で抜けた数が同じで、起こしは字のフェードだけで決まる。
/// 薄れる定義は違う答えになる。
#[test]
fn disabled_scroll_out_wakes_and_gates_as_before() {
    let with = |scroll_out: Option<&str>| {
        let model = talk_model(scroll_out).with_text_reveal_raw(Some("fade,100".into()));
        frames_of(&model, 1_200, FRAME_MS)
            .into_iter()
            .map(|f| (f.t, f.wants, f.hits, f.fades, f.revealing))
            .collect::<Vec<_>>()
    };
    let missing = with(None);
    assert!(
        missing
            .iter()
            .all(|&(_, wants, _, fades, revealing)| fades == 0 && wants == revealing)
    );
    assert!(
        missing.iter().any(|&(_, wants, ..)| wants),
        "前提: 字のフェードで起こす"
    );
    assert_eq!(with(Some("none")), missing);
    assert_eq!(with(Some("fade,0")), missing);
    assert_ne!(with(Some("fade,300")), missing);
}

/// `\c` と台詞の先頭の消去は、届いた時点で台帳を数えず、消去のフレームで台帳が空になり、その後も起こさない。
/// 消去の要求の間も台帳を数える形は届いた時点で起こす。
#[test]
fn a_clear_empties_the_fades_and_wakes_nothing() {
    for command in [CueCommand::Clear, CueCommand::ClearAll] {
        let (mut world, mut rt, place, _) = talk_rig(&talk_model(Some(LONG_FADE)));
        let t = present_until_pushed(&mut rt, &mut world, &place);
        rt.apply_cue(&cue("0", ms(0), command.clone()));
        assert!(!ledger(&mut rt, &place).is_empty(), "前提: 消去の前の台帳");
        assert!(!revealing(&rt, &place, t), "前提: 字のフェードは無い");
        assert_eq!(gate_at(&rt, &world, &place, t), None, "{command:?}");
        assert!(!rt.wants_next_frame(&world, at_ms(t)), "{command:?}");
        let counting_fades_while_clearing =
            (!ledger(&mut rt, &place).is_empty()).then_some(at_ms(t));
        assert_ne!(
            counting_fades_while_clearing,
            gate_at(&rt, &world, &place, t)
        );

        let frames = run_frames(
            &mut rt,
            &mut world,
            &place,
            (t + FRAME_MS, t + 500, FRAME_MS),
        );
        assert!(
            frames.iter().all(|f| f.fades == 0 && !f.wants),
            "{command:?} {frames:?}"
        );
    }
}

fn set_slot_visible(world: &mut World, slot: Entity, visible: bool) {
    world
        .get_mut::<Visual>(slot)
        .expect("差し込み口")
        .is_visible = visible;
}

fn scroll_children(rt: &TextLayerRuntime, world: &World, place: &PlaceKey) -> Vec<Entity> {
    world
        .get::<Children>(rt.surfaces[place].surface.scroll_node())
        .map(|c| c.iter().copied().collect())
        .unwrap_or_default()
}

/// 隠れた場所は台帳に行があっても起こさず、また見えたフレームでは期限の来た行を描く前に消す。
/// 台帳を数える形は隠れている間も起こす。
#[test]
fn a_hidden_place_wakes_nothing_and_drops_expired_lines_when_shown_again() {
    let (mut world, mut rt, place, _) = talk_rig(&talk_model(Some("fade,2000")));
    let t = present_until_pushed(&mut rt, &mut world, &place);
    let fading_nodes: Vec<Entity> = scroll_children(&rt, &world, &place)
        .into_iter()
        .take(ledger(&mut rt, &place).len())
        .collect();
    assert!(!fading_nodes.is_empty());
    let slot = rt.routing[&place].slot;
    set_slot_visible(&mut world, slot, false);
    for later in [t + FRAME_MS, t + 100, t + 1_000] {
        present(&mut rt, &mut world, later);
        assert_eq!(gate_at(&rt, &world, &place, later), None, "{later}ms");
        assert!(!rt.wants_next_frame(&world, at_ms(later)), "{later}ms");
    }
    assert!(
        !ledger(&mut rt, &place).is_empty(),
        "前提: 期限の前は台帳に残る"
    );
    let counting_hidden_fades = !ledger(&mut rt, &place).is_empty();
    assert_ne!(
        counting_hidden_fades,
        rt.wants_next_frame(&world, at_ms(t + 1_000))
    );

    let shown = t + 3_000;
    set_slot_visible(&mut world, slot, true);
    present(&mut rt, &mut world, shown);
    assert_eq!(ledger(&mut rt, &place), Vec::<usize>::new());
    let children = scroll_children(&rt, &world, &place);
    assert!(
        fading_nodes
            .iter()
            .all(|n| !children.contains(n) && world.get_entity(*n).is_err()),
        "期限の来た行は消えている"
    );
    assert!(!rt.wants_next_frame(&world, at_ms(shown)));
}

/// 描き手を捨てた場所（拡大率の替わりで作り直す前）は起こさない。
#[test]
fn a_place_without_a_renderer_wakes_nothing() {
    let model = talk_model(Some(LONG_FADE));
    let (mut world, mut rt, place, _) = talk_rig(&model);
    let t = present_until_pushed(&mut rt, &mut world, &place);
    let (slot, window) = (rt.routing[&place].slot, rt.routing[&place].window);
    let scaled = TextSlotBinding::new(slot, window, 1.25, TALK_IMAGE, physical(TALK_IMAGE, 1.25));
    assert!(rt.refresh_actor_binding(&ActorKey::from("0"), scaled, &model));
    assert!(!rt.surfaces.contains_key(&place), "前提: 描き手を持たない");
    assert_eq!(gate_at(&rt, &world, &place, t), None);
    assert!(!rt.wants_next_frame(&world, at_ms(t)));
}

/// 普通のバルーンと同じ台詞を `text_scroll_out,fade,5000` の箱 a（サーフェス 0）へ置いた台。返すのは箱の場所と箱を出すシェル。
fn box_rig() -> (World, TextLayerRuntime, PlaceKey, TextSlotBinding) {
    let source = format!(
        "balloon.a\n{{\nsize,100,50\ntext_scroll_out,{LONG_FADE}\n}}\nsurface0\n{{\nelement1,balloon,a,10,20\n}}\n"
    );
    let (mut world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let layout = box_layout(&source);
    rt.set_box_layout(&mut world, layout.clone(), fake_resolver(), vec![]);
    rt.apply_cue(&emote("0", "0"));
    let talk = "あいうえおかきくけこ".repeat(8);
    let duration = ms(GLYPH_INTERVAL_MS * 80);
    rt.apply_cue(&cue_at("0", ms(5), CueCommand::Text(talk), duration));
    let shell = TextSlotBinding::new(slot, window, 1.0, (200, 300), (200, 300));
    rt.sync_box_bindings(&mut world, &[(ActorKey::from("0"), Some((shell, 0)))]);
    let boxed = PlaceKey {
        actor: ActorKey::from("0"),
        place: TextPlace::Box(box_name(&layout, 0, "a")),
    };
    (world, rt, boxed, shell)
}

/// 箱の登録が外れる（絵が箱の無いサーフェスへ替わる）と、薄れている行の節が箱の面ごと消え、起こさない。
#[test]
fn unregistering_a_box_takes_its_fading_lines_with_it() {
    let (mut world, mut rt, boxed, shell) = box_rig();
    let t = present_until_pushed(&mut rt, &mut world, &boxed);
    assert!(
        rt.wants_next_frame(&world, at_ms(t)),
        "前提: 薄れている間は起こす"
    );
    let scroll = rt.surfaces[&boxed].surface.scroll_node();
    let nodes = scroll_children(&rt, &world, &boxed);

    rt.sync_box_bindings(&mut world, &[(ActorKey::from("0"), Some((shell, 1)))]);
    assert!(!rt.surfaces.contains_key(&boxed), "箱の描き手を捨てた");
    assert!(world.get_entity(scroll).is_err(), "送りの節が消えた");
    assert!(
        nodes.iter().all(|n| world.get_entity(*n).is_err()),
        "行の節が消えた"
    );
    assert!(!rt.wants_next_frame(&world, at_ms(t)));
    present(&mut rt, &mut world, t + FRAME_MS);
    assert!(!rt.wants_next_frame(&world, at_ms(t + FRAME_MS)));
}
