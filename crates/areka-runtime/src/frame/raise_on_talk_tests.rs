//! 話し始めの状態・判断・帯の指令と、相が画面と文字の層から値を集める所の檻。
//!
//! 画面の無い World ではバルーンを表示中にできないので、状態から先は観測の値を組んで渡す。値を集める所は、
//! 字を待つ側を画面なしで、字が見える側を実 GPU（窓は出さない）で確かめる。

use std::cell::RefCell;
use std::rc::Rc;

use areka_emo_present::EmoPresenter;
use areka_emo_text::actor::TextLayerRuntime;
use areka_emo_text::state::TextLayerConfig;
use areka_placement::raise_on_talk::RaiseOnTalkSetting;
use areka_placement::seat::{
    GhostSeatIndex, GhostSeatNames, in_seat_map_mut, put_in_seat_map, take_from_seat_map,
};
use areka_placement::seat_windows::put_seat_state;
use areka_placement::test_support::ensure_first_seat;
use areka_placement::test_support::other_windows::{FakePort, Os, app};
use areka_sakura::contract::APPEND_TAG_CARRIER;
use dola::cue::{ActorKey, CueCommand, TalkCue};
use dola::time::testing::{at_ms, ms};
use dola::{TimePoint, TimeSpan};
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::window::band_double::{Script, with_script};
use wintf::ecs::window::{
    BandOp, Beside, BesideSide, OtherWindows, WindowBandQueue, WindowBesidePlan, WindowFacts,
    WindowId, apply_window_beside,
};
use wintf::ecs::{FrameTime, RectI, WindowHidden};

use super::super::frame_system;
use super::super::shared_test_support::wiring_with;
use super::super::test_support::{
    dpi_world, gpu_on, headless_wiring_with, s2_sources, tick_wake_lock, zero_clock,
};
use super::super::window_state::test_support::{all_windows, queue_in, queue_text};
use super::*;
use crate::assets::build_boot_assets;
use crate::sample_test_support::{emo2_balloon_root, emo2_root};
use crate::source_text_test_support::{code_only, index_of};
use crate::talk_lifecycle::TalkLifecycleSignal;

const SEAT: GhostSeatId = GhostSeatId::FIRST;

fn openings(heads: u64, appends: u64) -> TalkOpenings {
    TalkOpenings { heads, appends }
}

#[test]
fn a_talk_waits_for_its_first_glyph_unless_it_appends_to_an_open_balloon() {
    // (始まり, 前のフレームにバルーンが見えていたか, 今の設定, 前の armed, 後の armed)
    for (now, open_before, setting_on, before, after) in [
        (openings(2, 1), true, true, None, Some(true)),
        (openings(2, 1), false, false, Some(true), Some(false)),
        (openings(2, 2), true, true, None, Some(true)),
        (openings(2, 2), false, true, None, Some(true)),
        (openings(1, 2), true, true, Some(true), None),
        (openings(1, 2), true, true, None, None),
        (openings(1, 2), false, true, None, Some(true)),
        (openings(1, 2), false, false, None, Some(false)),
        (openings(1, 1), true, false, Some(true), Some(true)),
        (openings(1, 1), false, true, None, None),
    ] {
        let mut state = RaiseOnTalkState {
            seen: openings(1, 1),
            armed: before,
        };
        state.note(now, open_before, setting_on);
        let case = (now, open_before, setting_on, before);
        assert_eq!(state.armed, after, "{case:?}");
        assert_eq!(state.seen, now, "{case:?}");
    }
}

#[test]
fn the_setting_then_the_menu_then_the_full_screen_app_decide() {
    let unread = || -> bool { panic!("先に決まったら全画面は読まない") };
    assert_eq!(decide(false, true, unread), Err(SkipReason::SettingOff));
    assert_eq!(decide(false, false, unread), Err(SkipReason::SettingOff));
    assert_eq!(decide(true, true, unread), Err(SkipReason::MenuOpen));
    assert_eq!(decide(true, false, || true), Err(SkipReason::FullScreen));
    assert_eq!(decide(true, false, || false), Ok(()));
}

/// 2 スコープの窓を持つ席と、その席の状態。
struct Talk {
    world: World,
    windows: Vec<Entity>,
    state: RaiseOnTalkState,
    menu_open: bool,
}

impl Talk {
    fn new() -> Self {
        let (mut world, gw) = dpi_world();
        world.init_resource::<WindowBandQueue>();
        Self {
            world,
            windows: all_windows(&gw),
            state: RaiseOnTalkState::default(),
            menu_open: false,
        }
    }

    /// 1 フレーム分の観測を渡し、積まれた帯の指令の数を返す（全部の窓への `Raise` だけを認める）。
    fn frame(&mut self, openings: TalkOpenings, open_before: bool, glyph_visible: bool) -> usize {
        let visible_windows = if glyph_visible {
            self.windows.clone()
        } else {
            Vec::new()
        };
        raise_observed(
            &mut self.state,
            SEAT,
            &mut self.world,
            self.menu_open,
            &TalkObservation {
                openings,
                open_before,
                glyph_visible,
                visible_windows,
            },
        );
        take_raises(&mut self.world, &self.windows)
    }
}

/// 帯の指令の列を空にし、入っていた `windows` への `Raise` の数を返す。ほかの指令があれば落ちる。
fn take_raises(world: &mut World, windows: &[Entity]) -> usize {
    let queued = queue_in(world).unwrap_or_else(|| queue_text(&[]));
    world.insert_resource(WindowBandQueue::default());
    (0..3)
        .find(|&n| queued == queue_text(&vec![(BandOp::Raise, windows); n]))
        .unwrap_or_else(|| panic!("席の全部の窓への Raise ではない: {queued}"))
}

#[test]
fn a_talk_raises_every_window_once_in_the_frame_its_first_glyph_shows() {
    let mut talk = Talk::new();
    // 隠れている窓も一緒に移す。
    let hidden = talk.windows[3];
    talk.world.entity_mut(hidden).insert(WindowHidden);

    assert_eq!(talk.frame(openings(1, 0), false, false), 0, "字の前");
    assert_eq!(talk.frame(openings(1, 0), false, true), 1, "最初の字");
    assert_eq!(talk.frame(openings(1, 0), true, true), 0, "2 つ目の字");
    assert_eq!(talk.frame(openings(1, 0), true, false), 0, "字が消えた");
    assert_eq!(talk.frame(openings(1, 0), true, true), 0, "消えた後の字");
    assert!(talk.world.get::<WindowHidden>(hidden).is_some());

    assert_eq!(
        talk.frame(openings(2, 0), true, true),
        1,
        "前のバルーンが見えたまま、始まりと同じフレームで字が出た次の台本"
    );
}

#[test]
fn a_talk_without_glyphs_does_not_raise_and_leaves_the_next_talk_its_own_raise() {
    let mut talk = Talk::new();
    for _ in 0..3 {
        assert_eq!(talk.frame(openings(1, 0), false, false), 0);
    }
    assert_eq!(talk.frame(openings(2, 0), false, false), 0);
    assert_eq!(talk.frame(openings(2, 0), false, true), 1);
    assert_eq!(talk.frame(openings(2, 0), true, true), 0);
}

#[test]
fn an_appending_talk_raises_only_when_no_balloon_was_showing() {
    let mut talk = Talk::new();
    assert_eq!(talk.frame(openings(0, 1), true, true), 0, "見えている間");
    assert_eq!(talk.frame(openings(0, 1), true, true), 0);
    assert_eq!(talk.frame(openings(0, 2), false, false), 0, "字の前");
    assert_eq!(talk.frame(openings(0, 2), false, true), 1, "見えていない間");
    assert_eq!(talk.frame(openings(0, 2), true, true), 0);
}

/// 作業領域でなくモニタの全体を覆うほかのアプリが前面に居る画面を World に据える。
fn cover_the_monitor(world: &mut World) {
    let sources = s2_sources(96);
    let bounds = sources.dpi_table.entries[0].bounds;
    world.insert_resource(sources.snapshot);
    world.insert_resource(sources.dpi_table);
    let id = WindowId(500);
    let game = WindowFacts {
        frame: Some(RectI {
            left: bounds.left,
            top: bounds.top,
            right: bounds.right,
            bottom: bounds.bottom,
        }),
        ..app(id, 0, "Game")
    };
    world.insert_non_send(OtherWindows::new(FakePort(Rc::new(RefCell::new(Os {
        windows: vec![game],
        foreground: Some(id),
        ..Os::default()
    })))));
}

/// 前面の窓が無く、全画面を調べられる画面を World に据える。
fn uncover_the_monitor(world: &mut World) {
    cover_the_monitor(world);
    world.insert_non_send(OtherWindows::new(FakePort(Rc::default())));
}

/// `raise_on_talk` で始まる event の名前と理由の並び。
fn records(events: &[CapturedEvent]) -> Vec<(&str, Option<&str>)> {
    events
        .iter()
        .filter_map(|e| Some((e.field_str("event")?, e)))
        .filter(|(name, _)| name.starts_with("raise_on_talk"))
        .map(|(name, e)| (name, e.field_str("reason").or_else(|| e.field("reason"))))
        .collect()
}

#[test]
fn a_suppressed_talk_stays_suppressed_after_the_cause_ends_and_the_next_talk_raises() {
    type Change = fn(&mut Talk);
    let cases: [(&str, Change, Change); 3] = [
        (
            "setting_off",
            |talk| put_seat_state(&mut talk.world, SEAT, RaiseOnTalkSetting::new(false)),
            |talk| put_seat_state(&mut talk.world, SEAT, RaiseOnTalkSetting::new(true)),
        ),
        (
            "menu_open",
            |talk| talk.menu_open = true,
            |talk| talk.menu_open = false,
        ),
        (
            "full_screen",
            |talk| cover_the_monitor(&mut talk.world),
            |talk| uncover_the_monitor(&mut talk.world),
        ),
    ];
    for (reason, set, end) in cases {
        let mut talk = Talk::new();
        set(&mut talk);
        let (raises, events) = capture(|| talk.frame(openings(1, 0), false, true));
        assert_eq!(raises, 0, "{reason}");
        assert_eq!(
            records(&events),
            [("raise_on_talk_skipped", Some(reason))],
            "{reason}"
        );
        end(&mut talk);
        assert_eq!(talk.frame(openings(1, 0), true, true), 0, "{reason}");
        assert_eq!(talk.frame(openings(2, 0), true, true), 1, "{reason}");
    }
}

#[test]
fn a_setting_changed_during_a_talk_applies_from_the_next_talk() {
    let mut talk = Talk::new();
    let set = |talk: &mut Talk, on| {
        put_seat_state(&mut talk.world, SEAT, RaiseOnTalkSetting::new(on));
    };
    assert_eq!(talk.frame(openings(1, 0), false, false), 0);
    set(&mut talk, false);
    assert_eq!(talk.frame(openings(1, 0), false, true), 1, "始まりは入");

    assert_eq!(talk.frame(openings(2, 0), true, false), 0);
    set(&mut talk, true);
    assert_eq!(talk.frame(openings(2, 0), true, true), 0, "始まりは切");

    assert_eq!(talk.frame(openings(3, 0), true, true), 1, "次の台本は入");
}

/// 出す・出さないの記録は、字が見えるまでは残らず、見えてからは 1 本の台本に 1 件だけ残る。
#[test]
fn each_talk_leaves_one_record_with_its_fields_however_many_glyph_frames_follow() {
    const RAISED: (&str, &str, &str) = ("raise_on_talk", "windows", "4");
    let skipped = |reason| ("raise_on_talk_skipped", "reason", reason);
    type Set = fn(&mut Talk);
    type Expected = Vec<(&'static str, &'static str, &'static str)>;
    let cases: [(Set, Expected); 5] = [
        (|talk| uncover_the_monitor(&mut talk.world), vec![RAISED]),
        (
            |talk| put_seat_state(&mut talk.world, SEAT, RaiseOnTalkSetting::new(false)),
            vec![skipped("setting_off")],
        ),
        (|talk| talk.menu_open = true, vec![skipped("menu_open")]),
        (
            |talk| cover_the_monitor(&mut talk.world),
            vec![skipped("full_screen")],
        ),
        (
            |_| {},
            vec![
                (
                    "raise_on_talk_full_screen_unknown",
                    "reason",
                    "NoWindowPort",
                ),
                RAISED,
            ],
        ),
    ];
    for (set, expected) in cases {
        let mut talk = Talk::new();
        let seat = talk
            .world
            .resource::<GhostSeatIndex>()
            .entity(SEAT)
            .unwrap();
        talk.world.get_mut::<GhostSeatNames>(seat).unwrap().name = "さくら".to_owned();
        set(&mut talk);
        let (raises, events) = capture(|| talk.frame(openings(1, 0), false, false));
        assert_eq!((raises, records(&events)), (0, vec![]), "{expected:?}");

        let (raises, events) = capture(|| {
            (0..3)
                .map(|_| talk.frame(openings(1, 0), false, true))
                .collect::<Vec<_>>()
        });
        let raised = usize::from(expected.contains(&RAISED));
        assert_eq!(raises, [raised, 0, 0], "{expected:?}");
        let events: Vec<_> = events
            .iter()
            .filter(|e| {
                e.field_str("event")
                    .is_some_and(|name| name.starts_with("raise_on_talk"))
            })
            .collect();
        assert_eq!(events.len(), expected.len(), "{expected:?}");
        for (event, &(name, key, value)) in events.iter().zip(&expected) {
            assert_eq!(event.field_str("event"), Some(name), "{expected:?}");
            assert_eq!(event.field("seat"), Some("1"), "{name}");
            assert_eq!(event.field_str("ghost"), Some("さくら"), "{name}");
            let got = event.field_str(key).or_else(|| event.field(key));
            assert_eq!(got, Some(value), "{name}");
        }
    }
}

/// 帯の指令と同じフレームに、相手の窓との前後の順の確かめも頼む。
#[test]
fn raising_also_asks_to_check_the_order_beside_the_target_window() {
    const TARGET: isize = 500;
    // `dpi_world` の窓の偽の番号（スコープ順・キャラクター → バルーン）。
    let own = [0x100, 0x101, 0x102, 0x103];
    let mut talk = Talk::new();
    let mut plan = WindowBesidePlan::default();
    plan.publish(
        SEAT.chain_key(),
        Beside {
            windows: talk.windows.clone(),
            target: Some((WindowId(TARGET), BesideSide::Back)),
        },
    );
    talk.world.insert_resource(plan);
    let screen = |z: Vec<isize>| Script {
        in_band: z.iter().map(|&raw| (raw, false)).collect(),
        z,
        other_apps: [TARGET].into(),
        ..Script::default()
    };
    let behind = [&[TARGET], &own[..]].concat();
    let front = [&own[..], &[TARGET]].concat();
    let finalize = |world: &mut World, z: &[isize]| {
        with_script(screen(z.to_vec()), || apply_window_beside(world))
            .1
            .z
    };

    assert_eq!(finalize(&mut talk.world, &behind), behind, "前提: 順が合う");
    talk.frame(openings(1, 0), false, false);
    assert_eq!(
        finalize(&mut talk.world, &front),
        front,
        "頼まなければ直さない"
    );
    assert_eq!(talk.frame(openings(1, 0), false, true), 1);
    assert_eq!(finalize(&mut talk.world, &front), behind);
}

fn cue(at: TimePoint, command: CueCommand, span: TimeSpan) -> TalkCue {
    TalkCue::scheduled(at, TimeSpan::ZERO, ActorKey::from("0"), command, span)
}

fn head(at: TimePoint) -> TalkCue {
    cue(at, CueCommand::ClearAll, TimeSpan::ZERO)
}

#[test]
fn a_talk_that_starts_before_the_windows_exist_waits_without_an_error() {
    let mut wiring = headless_wiring_with(areka_actor::retained_channel().1, zero_clock());
    let mut world = World::new();
    ensure_first_seat(&mut world);
    world.insert_resource(FrameTime(at_ms(0)));
    // 値を外しておくと、窓が着く前に読んだときに error が残る。
    areka_placement::seat_windows::remove_seat_state::<RaiseOnTalkSetting>(&mut world, SEAT);
    wiring.runtime.borrow_mut().apply_cue(&head(at_ms(0)));

    let ((), events) = capture(|| run_raise_on_talk_phase(&mut wiring, SEAT, &mut world));
    assert_eq!(records(&events), []);
    assert_eq!(wiring.raise_on_talk.armed, None);

    super::super::test_support::spawn_resnap_windows(&mut world);
    put_seat_state(&mut world, SEAT, RaiseOnTalkSetting::new(false));
    run_raise_on_talk_phase(&mut wiring, SEAT, &mut world);
    assert_eq!(
        wiring.raise_on_talk.armed,
        Some(false),
        "窓が着いたフレームで始まりを数える"
    );
}

#[test]
fn a_frame_without_a_time_or_the_text_layer_leaves_the_start_for_the_next_frame() {
    let (mut world, _) = dpi_world();
    let mut wiring = headless_wiring_with(areka_actor::retained_channel().1, zero_clock());
    wiring.runtime.borrow_mut().apply_cue(&head(at_ms(0)));

    run_raise_on_talk_phase(&mut wiring, SEAT, &mut world);
    assert_eq!(wiring.raise_on_talk.armed, None, "フレームの時刻が無い");

    world.insert_resource(FrameTime(at_ms(0)));
    let runtime = Rc::clone(&wiring.runtime);
    let borrowed = runtime.borrow_mut();
    run_raise_on_talk_phase(&mut wiring, SEAT, &mut world);
    assert_eq!(wiring.raise_on_talk.armed, None, "文字の層を借りられない");
    drop(borrowed);

    run_raise_on_talk_phase(&mut wiring, SEAT, &mut world);
    assert_eq!(wiring.raise_on_talk.armed, Some(true));
}

#[test]
fn an_append_is_judged_by_what_the_previous_frame_reported() {
    let (mut world, _) = dpi_world();
    world.insert_resource(FrameTime(at_ms(0)));
    for (showing, armed) in [(true, None), (false, Some(true))] {
        let mut wiring = headless_wiring_with(areka_actor::retained_channel().1, zero_clock());
        if showing {
            wiring.balloon_status = super::super::status_report::test_support::showing_ledger();
        }
        let append = CueCommand::command_carrier(APPEND_TAG_CARRIER, Vec::new());
        let append = cue(at_ms(0), append, TimeSpan::ZERO);
        wiring.runtime.borrow_mut().apply_cue(&append);
        run_raise_on_talk_phase(&mut wiring, SEAT, &mut world);
        assert_eq!(wiring.raise_on_talk.armed, armed, "見えていたか={showing}");
    }
}

#[test]
fn the_frame_decides_after_the_text_and_before_the_status_report() {
    let code = code_only(include_str!("../frame.rs"));
    let call = "raise_on_talk::run_raise_on_talk_phase(wiring, seat, world);";
    assert_eq!(code.matches(call).count(), 1);
    let at = index_of(&code, call);
    assert!(index_of(&code, "run_text_phase(wiring, seat, world, None);") < at);
    assert!(at < index_of(&code, "run_status_report_phase(wiring, seat, world);"));
}

/// emo2 の検体を装着する結線を席に置き、その文字の層を返す。
fn put_emo2_wiring(world: &mut World) -> Rc<RefCell<TextLayerRuntime>> {
    let assets = build_boot_assets(&emo2_root(), &emo2_balloon_root(), &[0, 1], 96, 96)
        .expect("emo2 の検体の資産");
    let runtime = Rc::new(RefCell::new(TextLayerRuntime::new(
        TextLayerConfig::default(),
    )));
    let wiring = wiring_with(assets, Rc::clone(&runtime), EmoPresenter::new());
    put_in_seat_map(world, SEAT, wiring);
    runtime
}

/// `at` に台本を始め、`text` を 1 字 1 秒で出す。
fn start_talk(runtime: &RefCell<TextLayerRuntime>, at: i64, text: &str) {
    let mut runtime = runtime.borrow_mut();
    runtime.apply_cue(&head(at_ms(at)));
    if !text.is_empty() {
        let span = ms(1_000 * text.chars().count() as u32);
        runtime.apply_cue(&cue(at_ms(at), CueCommand::Text(text.into()), span));
    }
}

/// 本番の `frame_system` で、装着したバルーンに字が見えるフレームを作る（実 GPU・窓は出さない）。
#[test]
fn the_frame_raises_when_a_glyph_really_shows_on_an_unhidden_balloon() {
    let _wakes = tick_wake_lock();
    let (mut world, gw) = dpi_world();
    let windows = all_windows(&gw);
    let balloon = gw.balloon_window(0).unwrap();
    let _gpu = gpu_on(&mut world);
    let runtime = put_emo2_wiring(&mut world);
    let frame = |world: &mut World, now: i64| {
        world.insert_resource(FrameTime(at_ms(now)));
        frame_system(world);
        take_raises(world, &windows)
    };
    let start = |at: i64, text: &str| start_talk(&runtime, at, text);
    let glyphs = |now: i64| {
        let actor = ActorKey::from("0");
        runtime
            .borrow()
            .balloon_shown_glyphs(&actor, None, at_ms(now))
    };
    assert_eq!(frame(&mut world, 0), 0, "装着だけのフレーム");

    start(1_000, "あい");
    assert_eq!((glyphs(500), frame(&mut world, 500)), (0, 0), "字の前");
    assert_eq!((glyphs(1_000), frame(&mut world, 1_000)), (1, 1));
    assert_eq!((glyphs(2_000), frame(&mut world, 2_000)), (2, 0));

    start(3_000, "");
    assert_eq!(frame(&mut world, 3_000), 0, "字の無い台本");
    let mut wiring = take_from_seat_map::<RuntimeWiring>(&mut world, SEAT).unwrap();
    wiring
        .show_balloon_target(&mut world, balloon_target(0))
        .unwrap();
    put_in_seat_map(&mut world, SEAT, wiring);
    assert_eq!(
        (glyphs(3_100), frame(&mut world, 3_100)),
        (0, 0),
        "見えているバルーンに字が無い"
    );

    world.entity_mut(balloon).insert(WindowHidden);
    start(4_000, "う");
    let (raises, events) = capture(|| frame(&mut world, 4_000));
    assert_eq!((glyphs(4_000), raises), (1, 0), "隠れた窓");
    assert_eq!(records(&events), [], "隠れている間は記録も残さない");
    world.entity_mut(balloon).remove::<WindowHidden>();
    assert_eq!(frame(&mut world, 5_000), 1, "字が残ったまま出た");

    cover_the_monitor(&mut world);
    start(6_000, "え");
    let (raises, events) = capture(|| frame(&mut world, 6_000));
    assert_eq!(raises, 0);
    assert_eq!(
        records(&events),
        [("raise_on_talk_skipped", Some("full_screen"))],
        "見えているバルーンが全画面のモニタに在る"
    );
    let wiring = in_seat_map_mut::<RuntimeWiring>(&mut world, SEAT).unwrap();
    assert_eq!(wiring.raise_on_talk.armed, None);

    uncover_the_monitor(&mut world);
    // 中断はバルーンを隠すが、字は文字の層に残る。
    let (lifecycle_tx, lifecycle_rx) = std::sync::mpsc::channel();
    in_seat_map_mut::<RuntimeWiring>(&mut world, SEAT)
        .unwrap()
        .lifecycle_rx = lifecycle_rx;
    world.entity_mut(balloon).insert(WindowHidden);
    start(7_000, "お");
    assert_eq!(frame(&mut world, 7_000), 0, "隠れた窓");
    lifecycle_tx
        .send(TalkLifecycleSignal::UserBreak { at: at_ms(7_500) })
        .unwrap();
    assert_eq!(frame(&mut world, 7_500), 0, "中断のフレーム");
    world.entity_mut(balloon).remove::<WindowHidden>();
    assert_eq!(
        (glyphs(8_000), frame(&mut world, 8_000)),
        (1, 0),
        "中断で隠れたバルーン"
    );
}

/// 実 GPU・窓は出さない。
#[test]
fn the_frame_does_not_raise_while_the_menu_gate_is_closed() {
    let _wakes = tick_wake_lock();
    let (mut world, gw) = dpi_world();
    let windows = all_windows(&gw);
    let _gpu = gpu_on(&mut world);
    let runtime = put_emo2_wiring(&mut world);
    uncover_the_monitor(&mut world);
    let mut frame = |now: i64| {
        world.insert_resource(FrameTime(at_ms(now)));
        frame_system(&mut world);
        take_raises(&mut world, &windows)
    };
    assert_eq!(frame(0), 0, "装着だけのフレーム");

    start_talk(&runtime, 1_000, "あ");
    let (raises, events) = capture(|| {
        let _gate = crate::hold::engage();
        frame(1_000)
    });
    assert_eq!(raises, 0, "門が閉じている");
    assert_eq!(
        records(&events),
        [("raise_on_talk_skipped", Some("menu_open"))]
    );

    start_talk(&runtime, 3_000, "い");
    let (raises, events) = capture(|| frame(3_000));
    assert_eq!(raises, 1, "門が開いている");
    assert_eq!(records(&events), [("raise_on_talk", None)]);
}
