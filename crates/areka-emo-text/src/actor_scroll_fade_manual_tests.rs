//! 押し出された行の薄れと、手動の送り・見えている字の数・当たり・トークの終わりとの合わせのテスト

use std::cell::RefCell;

use wintf::ecs::Visual;

use super::super::super::held::receive_msg;
use super::*;
use crate::actor::{ChoiceHitRow, ShownBox};
use crate::scroll_marker::{MarkerShown, WheelLines, marker_visibility, window_for};
use crate::sink::TextMsg;

/// 手動を始める道（矢印・ホイールの 1 画面・ホイールの 2 行）。
#[derive(Clone, Copy, Debug)]
enum Start {
    Arrow,
    WheelPage,
    WheelTwoLines,
}

fn start_manual(rt: &mut TextLayerRuntime, place: &PlaceKey, how: Start) -> ScrollChange {
    match how {
        Start::Arrow => rt.scroll_manual_at(place, ScrollDir::Older, 1),
        Start::WheelPage => rt.wheel_at(place, 120, WheelLines::Page),
        Start::WheelTwoLines => rt.wheel_at(place, 120, WheelLines::Lines(2)),
    }
}

/// 押し出された行が数本薄れている途中（長さ 5000ms）で、次の字がまだ現れていないフレームの時刻。
const MID_FADE_MS: i64 = 650;

/// 台詞を [`MID_FADE_MS`] まで提示した普通のバルーンの台。
fn faded_rig(scroll_out: Option<&str>) -> (World, TextLayerRuntime, PlaceKey) {
    let (mut world, mut rt, place, _) = talk_rig(&talk_model(scroll_out));
    let mut t = 0;
    while t <= MID_FADE_MS {
        present(&mut rt, &mut world, t);
        t += FRAME_MS;
    }
    (world, rt, place)
}

fn line_nodes(rt: &TextLayerRuntime, world: &World, place: &PlaceKey) -> Vec<Entity> {
    world
        .get::<Children>(rt.surfaces[place].surface.scroll_node())
        .map(|c| c.iter().copied().collect())
        .unwrap_or_default()
}

/// 送りの節の子の不透明度（ビット列）。
fn opacities(rt: &TextLayerRuntime, world: &World, place: &PlaceKey) -> Vec<u32> {
    line_nodes(rt, world, place)
        .into_iter()
        .map(|n| world.get::<Visual>(n).expect("行の節").opacity.to_bits())
        .collect()
}

/// そのフレームの矢印の出方（提示が使う式と同じ入力で求める）。
fn arrows(rt: &mut TextLayerRuntime, place: &PlaceKey, now: i64) -> MarkerShown {
    let resolved = rt.layout_input[place].clone();
    let lines = rt
        .arrange_for_test(place, &FixedMetrics, at_ms(now))
        .expect("配置");
    let mut scroll = rt.scrolls[place].clone();
    let (window, _) = window_for(
        &lines,
        &resolved.region,
        resolved.mode,
        &mut scroll,
        &ScaleContract::new(1.0, None),
    );
    marker_visibility(&window, &scroll)
}

/// 薄れの途中に手動が始まったフレームで台帳が空になり、見える窓へ戻った行は不透明で描かれる。
/// 矢印の出方・手動の位置・ホイールの送りの量は、無効のときの同じ台と同じ。
/// 手動の位置を見ない形は台帳が残り、薄れている行の節が子に残る。
#[test]
fn a_manual_scroll_empties_the_ledger_and_leaves_the_display_as_when_disabled() {
    for how in [Start::Arrow, Start::WheelPage, Start::WheelTwoLines] {
        let (mut world, mut rt, place) = faded_rig(Some(LONG_FADE));
        let (mut plain_world, mut plain, plain_place) = faded_rig(None);

        let faded = ledger(&mut rt, &place).len();
        assert!(faded > 0, "前提: 薄れている行がある {how:?}");
        let plain_nodes = line_nodes(&plain, &plain_world, &plain_place).len();
        let nodes_before = line_nodes(&rt, &world, &place).len();
        assert_eq!(nodes_before, plain_nodes + faded, "{how:?}");
        assert!(
            opacities(&rt, &world, &place)
                .into_iter()
                .any(|o| f32::from_bits(o) < 1.0),
            "前提: 薄れの途中の行がある {how:?}"
        );
        assert_eq!(rt.scrolls[&place], plain.scrolls[&plain_place], "{how:?}");

        let change = start_manual(&mut rt, &place, how);
        assert_eq!(start_manual(&mut plain, &plain_place, how), change);
        assert_eq!(change, ScrollChange::Started, "{how:?}");
        let facts = facts_before(&rt, &place, at_ms(MID_FADE_MS)).expect("描き手");
        assert!(facts.manual && facts.drop_all(), "{facts:?}");
        present(&mut rt, &mut world, MID_FADE_MS);
        present(&mut plain, &mut plain_world, MID_FADE_MS);

        assert_eq!(ledger(&mut rt, &place), Vec::<usize>::new(), "{how:?}");
        let after = opacities(&rt, &world, &place);
        assert_eq!(
            after,
            opacities(&plain, &plain_world, &plain_place),
            "{how:?}"
        );
        assert!(
            after.iter().all(|&o| o == 1.0f32.to_bits()),
            "戻った行は不透明: {after:?}"
        );
        assert_eq!(rt.scrolls[&place], plain.scrolls[&plain_place], "{how:?}");
        assert_eq!(committed(&rt, &place), committed(&plain, &plain_place));
        let shown = arrows(&mut rt, &place, MID_FADE_MS);
        assert_eq!(shown, arrows(&mut plain, &plain_place, MID_FADE_MS));
        assert!(shown.up || shown.down, "前提: 矢印が出る {how:?}");
        assert_eq!(
            rt.has_hidden_lines_at(&place),
            plain.has_hidden_lines_at(&plain_place)
        );

        let more = rt.wheel_at(&place, 120, WheelLines::Lines(1));
        assert_eq!(
            plain.wheel_at(&plain_place, 120, WheelLines::Lines(1)),
            more
        );
        assert_eq!(rt.scrolls[&place], plain.scrolls[&plain_place], "{how:?}");

        let ignoring_manual = Facts {
            manual: false,
            ..facts
        };
        assert!(!ignoring_manual.drop_all(), "{ignoring_manual:?}");
        assert_ne!(nodes_before, plain_nodes, "台帳が残る形は子の数が違う");
    }
}

/// 薄れている行の字は見えている字の数に足されず、箱の当たりの矩形と見えている箱の一覧も同じ。
/// 薄れている行の字を足す形は薄れの間に数が違う。
#[test]
fn fading_lines_change_neither_the_visible_glyph_count_nor_the_shown_boxes() {
    #[derive(Debug, PartialEq)]
    struct Frame {
        shown: Vec<ShownBox>,
        in_box: usize,
        balloon: usize,
    }
    let run = |scroll_out: Option<&str>| {
        let (mut world, mut rt, boxed) = box_talk_rig(scroll_out);
        let actor = ActorKey::from("0");
        let mut frames = Vec::new();
        let mut faded = Vec::new();
        let mut t = 0;
        while t <= TALK_END_MS {
            present(&mut rt, &mut world, t);
            let now = at_ms(t);
            frames.push(Frame {
                shown: rt.shown_boxes(&actor).to_vec(),
                in_box: rt
                    .state
                    .place_state(&boxed)
                    .map_or(0, |s| s.reveal().visible(now)),
                balloon: rt.balloon_shown_glyphs(&actor, Some(0), now),
            });
            faded.push(ledger(&mut rt, &boxed).len());
            t += FRAME_MS;
        }
        (frames, faded)
    };
    let (plain, plain_faded) = run(None);
    let (frames, faded) = run(Some(LONG_FADE));
    assert!(plain_faded.iter().all(|&n| n == 0));
    assert!(faded.iter().any(|&n| n > 0), "前提: 薄れる行がある");
    assert!(frames.iter().any(|f| !f.shown.is_empty()), "前提: 箱が出る");
    assert_eq!(frames, plain);
    assert_eq!(run(Some("none")).0, plain);

    let counting_faded: Vec<usize> = frames
        .iter()
        .zip(&faded)
        .map(|(f, n)| f.in_box + n)
        .collect();
    let counted: Vec<usize> = frames.iter().map(|f| f.in_box).collect();
    assert_ne!(counting_faded, counted);
}

/// 普通のバルーンと同じ台詞を、`scroll_out` の箱 a（サーフェス 0）へ置いた台。
fn box_talk_rig(scroll_out: Option<&str>) -> (World, TextLayerRuntime, PlaceKey) {
    let key = scroll_out.map_or(String::new(), |v| format!("text_scroll_out,{v}\n"));
    let source = format!(
        "balloon.a\n{{\nsize,100,50\n{key}}}\nsurface0\n{{\nelement1,balloon,a,10,20\n}}\n"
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
    (world, rt, boxed)
}

/// 先頭の行が選択肢（10 字・100ms）で、続く 70 字が後の行を埋める台詞。
const CHOICE_LABEL: &str = "あいうえおかきくけこ";
const TALK_END_AT_MS: i64 = 700;

#[derive(Debug)]
struct ChoiceRun {
    rows: Vec<Vec<ChoiceHitRow>>,
    faded: Vec<usize>,
    visible: Vec<usize>,
    /// トークの終わりの印を当てる直前と直後の（済んでいない選択肢か・保持の欄が空か）。
    around_end: [(bool, bool); 2],
}

fn choice_run(scroll_out: Option<&str>) -> ChoiceRun {
    let (world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.apply_cue(&cue_at(
        "0",
        ms(5),
        CueCommand::Choice {
            id: "c".into(),
            text: CHOICE_LABEL.into(),
            references: Vec::new(),
        },
        ms(100),
    ));
    let talk = "あいうえおかきくけこ".repeat(7);
    rt.apply_cue(&cue_at("0", ms(105), CueCommand::Text(talk), ms(700)));
    rt.register_actor(
        ActorKey::from("0"),
        TextSlotBinding::new(slot, window, 1.0, TALK_IMAGE, TALK_IMAGE),
        ResolvedBalloonText::resolve(&talk_model(scroll_out), TALK_IMAGE),
    );
    let place = balloon("0");
    let actor = ActorKey::from("0");
    let (cell, mut world) = (RefCell::new(rt), world);
    let state_of = |rt: &TextLayerRuntime| (rt.choice_active(&actor), rt.lookahead.talk.is_empty());
    let mut run = ChoiceRun {
        rows: Vec::new(),
        faded: Vec::new(),
        visible: Vec::new(),
        around_end: [(false, false); 2],
    };
    let mut t = 0;
    while t <= TALK_END_MS {
        let mut rt = cell.borrow_mut();
        present(&mut rt, &mut world, t);
        if t == TALK_END_AT_MS {
            run.around_end[0] = state_of(&rt);
            drop(rt);
            let _ = receive_msg(&cell, TextMsg::TalkEnded).expect("終わりの印");
            rt = cell.borrow_mut();
            run.around_end[1] = state_of(&rt);
        }
        run.rows.push(rt.choice_hit_rows_at(&place).to_vec());
        run.visible
            .push(rt.balloon_shown_glyphs(&actor, None, at_ms(t)));
        run.faded.push(ledger(&mut rt, &place).len());
        t += FRAME_MS;
    }
    run
}

/// 薄れの有無で、選択肢の当たりの写し・見えている字の数・トークの終わりの印の効きが同じ。押し出された行の選択肢は
/// 面の外で当たらず、トークの終わりは薄れている行を待たない。薄れている行の字を数える形・終わりを薄れ切るまで待つ形は違う答えになる。
#[test]
fn fading_lines_change_neither_the_choice_hits_nor_the_talk_end() {
    let plain = choice_run(None);
    let run = choice_run(Some(LONG_FADE));
    assert!(plain.faded.iter().all(|&n| n == 0));
    assert!(run.faded.iter().any(|&n| n > 0), "前提: 薄れる行がある");
    assert_eq!(run.rows, plain.rows);
    assert_eq!(run.visible, plain.visible);
    assert_eq!(run.around_end, plain.around_end);
    assert_eq!(choice_run(Some("none")).rows, plain.rows);

    let live = run
        .rows
        .iter()
        .position(|rows| !rows.is_empty())
        .expect("前提: 選択肢が当たりを持つフレームがある");
    let pushed = run
        .faded
        .iter()
        .position(|&n| n > 0)
        .expect("前提: 行が押し出される");
    assert!(live < pushed);
    let (width, height) = (TALK_IMAGE.0 as f32, TALK_IMAGE.1 as f32);
    for (rows, &n) in run.rows.iter().zip(&run.faded).skip(pushed) {
        assert!(n > 0, "前提: 薄れている行がある");
        assert!(
            rows.iter().all(|r| {
                let rect = r.rect;
                rect.bottom <= 0.0 || rect.top >= height || rect.right <= 0.0 || rect.left >= width
            }),
            "押し出された行の選択肢は面の外で当たらない: {rows:?}"
        );
    }
    assert_ne!(run.rows[live], run.rows[pushed], "写しに残す形は違う");

    let [before, after] = run.around_end;
    assert!(before.0 && !after.0, "前提: 終わりの印で選択肢が済みになる");
    assert!(
        *run.faded.last().expect("フレーム") > 0,
        "終わりの印の後も薄れている行が残る"
    );
    assert_ne!(before, after, "薄れ切るまで待つ形は終わりの印を当てない");

    let counting_faded: Vec<usize> = run
        .visible
        .iter()
        .zip(&run.faded)
        .map(|(v, n)| v + n)
        .collect();
    assert_ne!(counting_faded, run.visible);
}
