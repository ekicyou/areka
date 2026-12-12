//! 隠れているゴーストの台本から次のゴーストまでの一巡を、本物の運行表と偽の SHIORI で通すテスト。
//!
//! 時計は手で進め、1 秒ごとに全員の運行表と再生へ同じ刻みを送る。進行役は、門が起こした時と、
//! 進行役の預けた期限の前後でだけ回す。

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use areka_emo_text::scroll_marker::WheelLines;
use areka_ghost::dispatcher::DispatcherMsg;
use areka_ghost::sylphya_wiring::profile_areka_root;
use areka_kanade::{ChoiceInput, KanadeMsg, ShioriMethod};
use areka_placement::persist::{PersistWiring, char_pos_entries};
use areka_placement::resolver::PointPx;
use areka_placement::seat::in_seat_map;
use areka_placement::seat_windows::seat_windows;
use areka_placement::test_support::give_fake_handles;
use areka_runtime::spine::RecordedCall;
use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistKey, PersistOutcome, PersistScope, ScopeRoots};
use bevy_ecs::hierarchy::ChildOf;
use dola::time::testing::at_ms;
use dola::{TimePoint, TimeSpan};
use wintf::ecs::pointer::{DoubleClick, Phase, PointerState};
use wintf::ecs::world::tick_waker::testing;
use wintf::ecs::{Point, WindowPos};

use super::board::{OCCUPANCY, Turn};
use super::director::tests::{Now, clock, set, tick};
use super::enter_tests::{board, boot_extra, named, status, until_choosing};
use super::gate::tests::watched_clock;
use super::operation_tests::{rig, settled};
use super::windows::tests::marks;
use super::windows::window_entities;
use super::*;
use crate::ghost_seats_pair_test_support::spawn_seat_windows_for_test;
use crate::ghost_session::GhostSeats;
use crate::ghost_switch_test_support::{BALLOON, FakeShiori, SwitchRig, standard_script};
use crate::seat_closing::stop_tests::finish;

/// 起動では黙り、`at` 回目の時刻のイベントにだけ `talk` を返し、`answers` のほかの GET には 204 で答える。
fn talker(
    at: usize,
    talk: &'static str,
    answers: &'static [(&'static str, &'static str)],
) -> FakeShiori {
    const SILENT: [&str; 13] = [
        "OnMouseEnter",
        "OnMouseEnterAll",
        "OnMouseLeave",
        "OnMouseLeaveAll",
        "OnMouseMove",
        "OnChoiceSelectEx",
        "OnBalloonClose",
        "OnGhostChanging",
        "OnGhostChanged",
        "OnOtherGhostBooted",
        "OnOtherGhostChanged",
        "OnOtherGhostClosed",
        "OnFirstBoot",
    ];
    FakeShiori::Scripted(Box::new(move || {
        let seconds = (1..=60).fold(standard_script(""), |script, i| {
            script
                .get("OnSecondChange", Ok((i == at).then(|| talk.to_owned())))
                .notify("OnSecondChange", Ok(()))
        });
        let script = answers.iter().fold(seconds, |script, (id, talk)| {
            script.get(*id, Ok(Some((*talk).to_owned())))
        });
        (0..4)
            .flat_map(|_| SILENT)
            .fold(script, |script, id| script.get(id, Ok(None)))
    }))
}

/// 呼び出しの綴り（時刻のイベントは Reference3 つき）。
fn spell(call: RecordedCall) -> String {
    let (method, id, references) = match call {
        RecordedCall::Get { id, references } => ("GET", id, references),
        RecordedCall::Notify { id, references } => ("NOTIFY", id, references),
        RecordedCall::Unload => return "Unload".to_owned(),
    };
    match references.get(3) {
        Some(can_talk) if id == "OnSecondChange" => format!("{method} {id} {can_talk}"),
        _ => format!("{method} {id}"),
    }
}

const ASKED: &str = "GET OnSecondChange 1";
const TOLD: &str = "NOTIFY OnSecondChange 0";
const TRANSLATE: &str = "GET OnTranslate";

/// 一巡の中で、秒が進む間に起きること（席の並びの番号）。
#[derive(Clone, Copy, PartialEq)]
enum Cue {
    /// 隠れているゴーストがこの秒の時刻のイベントに台本を返す。
    Speaks(usize),
    /// 再生中のトークがこの秒で終わる。
    Ends,
}

/// 進行役が替えた物（秒・表示中のゴースト・窓の出ているゴースト・放した台本のゴースト）。
type Shown = (i64, String, Vec<&'static str>, Vec<String>);

/// 窓を持って起きているゴーストの並びと、手で進める時計。
struct Show {
    rig: SwitchRig,
    now: Now,
    wakes: Arc<AtomicUsize>,
    seats: Vec<(&'static str, GhostSeatId)>,
    /// ゴーストごとの、読み終えた呼び出しの数。
    heard: Vec<usize>,
    /// 届くはずの物が届かなかった待ち。
    missing: Vec<String>,
}

impl Show {
    /// 全員を起こして起動を終わらせ、窓（HWND は偽）を付ける。交代モードは切のまま。
    fn boot(ghosts: Vec<(&'static str, FakeShiori)>, plant: impl FnOnce(&SwitchRig)) -> Self {
        let names: Vec<_> = ghosts.iter().map(|(name, _)| *name).collect();
        let mut rig = rig(ghosts);
        if names.contains(&"C") {
            rig.add_ghost_copy("C");
            rig.plant_boot_record("C");
        }
        plant(&rig);
        let now = clock();
        let (talk_clock, wakes) = watched_clock(&now);
        rig.world.resource_mut::<GhostSwap>().clock = talk_clock;

        rig.boot(names[0]);
        let mut seats = vec![(names[0], GhostSeatId::FIRST)];
        for name in &names[1..] {
            seats.push((name, boot_extra(&mut rig, name)));
        }
        let ids: Vec<_> = seats.iter().map(|(_, seat)| *seat).collect();
        assert!(settled(&mut rig, &ids));
        for &(name, seat) in &seats {
            spawn_seat_windows_for_test(&mut rig.world, seat, &[0, 1], name);
            let windows = seat_windows(&rig.world, seat).expect("席の窓").clone();
            give_fake_handles(&mut rig.world, &windows);
            areka_input::attach_char_pointer_handlers(&mut rig.world, seat);
        }
        let heard = vec![0; seats.len()];
        let mut show = Self {
            rig,
            now,
            wakes,
            seats,
            heard,
            missing: Vec::new(),
        };
        show.news();
        show
    }

    fn seat(&self, i: usize) -> GhostSeatId {
        self.seats[i].1
    }

    /// 1 体目を表示中にして、交代モードに入れる。
    fn enter(&mut self) -> bool {
        toggle(&mut self.rig.world, self.seats[0].1)
    }

    fn kanade(&self, i: usize, msg: KanadeMsg) {
        let sessions = self.rig.world.non_send::<GhostSeats>();
        let kanade = sessions.get(self.seat(i)).and_then(|s| s.kanade());
        kanade
            .expect("kanade")
            .send(msg)
            .expect("kanade が動いている");
    }

    fn dispatcher(&self, i: usize, msg: DispatcherMsg) {
        let sessions = self.rig.world.non_send::<GhostSeats>();
        let dispatcher = sessions.get(self.seat(i)).and_then(|s| s.dispatcher());
        dispatcher
            .expect("dispatcher")
            .send(msg)
            .expect("dispatcher が動いている");
    }

    /// 前に読んだ後に届いた呼び出し（席の並び）。先に送った知らせが SHIORI へ届き切るのを待ってから読む。
    fn news(&mut self) -> Vec<Vec<String>> {
        (0..self.seats.len())
            .map(|i| {
                let _ = status(&self.rig, self.seat(i));
                let calls = self.rig.calls(self.seats[i].0).concat();
                let news = calls[self.heard[i]..].iter().cloned().map(spell);
                let news = news.collect();
                self.heard[i] = calls.len();
                news
            })
            .collect()
    }

    /// `done` になり、門が `seen` の後に刻みを起こすまで待つ。
    fn woken(&mut self, what: String, seen: usize, done: impl Fn(&Board) -> bool) {
        let arrived = self.rig.wait_for(|| {
            done(&board(&self.rig.world)) && self.wakes.load(Ordering::SeqCst) != seen
        });
        if !arrived {
            self.missing.push(what);
        }
    }

    /// 進行役を回し、替えた物があれば `shown` へ足す。占有の終わりを預けていれば返す。
    fn direct(&mut self, sec: i64, shown: &mut Vec<Shown>) -> Option<TimePoint> {
        let _lock = testing::lock();
        testing::clear();
        let events = tick(&mut self.rig.world);
        let due = match board(&self.rig.world).turn_due(at_ms(sec * 1000)) {
            Turn::Until(end) => testing::due_by(end).then_some(end),
            _ => None,
        };
        let ghosts = |event: &str, key: &str| -> Vec<String> {
            let found = named(&events, event, [key]).into_iter();
            found.map(|[ghost]| ghost.expect("ゴーストの欄")).collect()
        };
        let switched = ghosts("ghost_swap_switched", "to_ghost");
        let released = ghosts("ghost_swap_released", "ghost");
        if !switched.is_empty() || !released.is_empty() {
            let visible =
                |&&(_, seat): &&(_, GhostSeatId)| marks(&self.rig.world, seat) == [false; 4];
            let visible = self.seats.iter().filter(visible).map(|(name, _)| *name);
            shown.push((sec, switched.concat(), visible.collect(), released));
        }
        due
    }

    /// `secs` 秒を進める。返すのは 1 秒ごとに全員へ届いた呼び出しと、進行役が替えた物。
    fn play(&mut self, secs: i64, cues: &[(i64, Cue)]) -> (Vec<Vec<Vec<String>>>, Vec<Shown>) {
        let (mut asked, mut shown) = (Vec::new(), Vec::new());
        let mut due: Option<TimePoint> = None;
        let mut seen = self.wakes.load(Ordering::SeqCst);
        for sec in 1..=secs {
            let now = at_ms(sec * 1000);
            set(&self.now, now);
            // 期限の 1 秒前にも、ほかの理由で刻みが回ったとして回す。
            if due.is_some_and(|end| now + TimeSpan::from_millis(1000) >= end) {
                due = self.direct(sec, &mut shown);
            }
            for i in 0..self.seats.len() {
                self.kanade(i, KanadeMsg::Tick { now });
            }
            asked.push(self.news());

            let here = |cue: &&(i64, Cue)| cue.0 == sec;
            for &(_, cue) in cues.iter().filter(here) {
                if cue == Cue::Ends {
                    for i in 0..self.seats.len() {
                        self.dispatcher(i, DispatcherMsg::Tick { now });
                    }
                    self.woken(format!("{sec} 秒の終わり"), seen, |board| {
                        board.turn_due(now) != Turn::Playing
                    });
                } else if let Cue::Speaks(i) = cue {
                    let key = board(&self.rig.world).key_at(self.seat(i)).expect("鍵");
                    self.woken(format!("{sec} 秒の台本"), seen, |board| {
                        board.held_by(key).is_some()
                    });
                }
                let wakes = self.wakes.load(Ordering::SeqCst);
                if wakes != seen {
                    seen = wakes;
                    due = self.direct(sec, &mut shown);
                }
            }
            if !cues.contains(&(sec, Cue::Ends)) {
                for i in 0..self.seats.len() {
                    self.dispatcher(i, DispatcherMsg::Tick { now });
                }
            }
        }
        (asked, shown)
    }

    /// マウスの出入りとホイールの見張りを 1 回回す。
    fn watch(&mut self) {
        areka_input::char_watch::char_watch_with(&mut self.rig.world, || WheelLines::Lines(3));
    }

    /// 席 `i` のキャラクターの窓へカーソルを載せる。
    fn hover(&mut self, i: usize) -> Entity {
        let window = self.char_window(i);
        let pointer = PointerState {
            client_point: Point { x: 10, y: 10 },
            ..Default::default()
        };
        let on_window = self.rig.world.spawn((ChildOf(window), pointer)).id();
        self.watch();
        on_window
    }

    fn char_window(&self, i: usize) -> Entity {
        let windows = seat_windows(&self.rig.world, self.seat(i)).expect("席の窓");
        windows.char_window(0).expect("キャラクターの窓")
    }

    fn double_click(&mut self, i: usize) {
        let window = self.char_window(i);
        let click = PointerState {
            client_point: Point { x: 10, y: 10 },
            left_down: true,
            double_click: DoubleClick::Left,
            ..Default::default()
        };
        let world = &mut self.rig.world;
        assert!(areka_input::on_char_pointer_pressed(
            world,
            window,
            window,
            &Phase::Bubble(click)
        ));
    }
}

/// `spoke` 秒の時刻のイベントに台本を返し、`ended` 秒に再生が終わるゴーストへ、`sec` 秒に届く呼び出し。
fn expected(sec: i64, spoke: i64, ended: i64) -> Vec<&'static str> {
    match sec {
        _ if sec == spoke => vec![ASKED, TRANSLATE],
        _ if sec > spoke && sec <= ended => vec![TOLD],
        _ => vec![ASKED],
    }
}

/// 隠れているゴーストの台本は、その窓を出して再生され、占有が過ぎてから、届いた順に次のゴーストの窓で
/// 再生される。その間じゅう、全員に 1 秒に 1 件の時刻のイベントだけが届く。
#[test]
fn scripts_take_turns_in_their_own_windows_while_everyone_hears_only_the_clock() {
    let ghosts = vec![
        ("A", talker(5, r"\0hi\e", &[])),
        ("B", talker(1, r"\0hi\_w[2500]\e", &[])),
        ("C", talker(2, r"\0hi\e", &[])),
    ];
    let mut show = Show::boot(ghosts, |_| {});
    let entered = show.enter();
    let cues = [
        (1, Cue::Speaks(1)),
        (2, Cue::Speaks(2)),
        (4, Cue::Ends),
        (5, Cue::Speaks(0)),
        (20, Cue::Ends),
        (36, Cue::Ends),
    ];
    let (asked, shown) = show.play(38, &cues);
    let boots = ["A", "B", "C"].map(|folder| show.rig.calls(folder).len());
    let missing = std::mem::take(&mut show.missing);
    finish(&mut show.rig);

    assert!(entered);
    assert_eq!(missing, [""; 0]);
    assert_eq!(OCCUPANCY, TimeSpan::from_millis(15_000));
    let turn =
        |sec, ghost: &'static str| (sec, ghost.to_owned(), vec![ghost], vec![ghost.to_owned()]);
    assert_eq!(shown, [turn(1, "B"), turn(19, "C"), turn(35, "A")]);
    for (sec, calls) in (1..).zip(asked) {
        let all = [
            expected(sec, 5, 36),
            expected(sec, 1, 4),
            expected(sec, 2, 20),
        ];
        assert_eq!(calls, all, "{sec} 秒");
    }
    assert_eq!(boots, [1; 3], "読み込み直さない");
}

fn ghost_roots(rig: &SwitchRig, folder: &str) -> ScopeRoots {
    let base = rig.root.ghost_dir(folder).join("ghost").join("master");
    ScopeRoots {
        ghost: Some(profile_areka_root(&base)),
        ..ScopeRoots::default()
    }
}

/// ゴーストの記憶の中身と、窓の位置。
type Kept = (Vec<(PersistKey, String)>, Vec<Option<WindowPos>>);

/// 席ごとの記憶（書き終わりを待って置き場から読む）と、窓の位置。
fn memory(show: &Show) -> Vec<Kept> {
    let world = &show.rig.world;
    let of = |&(folder, seat): &(&str, GhostSeatId)| {
        let wiring = in_seat_map::<PersistWiring>(world, seat).expect("記憶の書き手");
        wiring.publisher.barrier().expect("書き手が動いている");
        let roots = ghost_roots(&show.rig, folder);
        let kept = areka_sylphya::load_scope(PersistScope::Ghost, &roots, &fs_backend());
        let windows = window_entities(world, seat);
        let places = windows.map(|window| world.get::<WindowPos>(window).cloned());
        (kept, places.collect())
    };
    show.seats.iter().map(of).collect()
}

/// カーソルの下のゴーストが隠れている間、降ろし・起動・終了・切り替え・ほかの
/// ゴーストの知らせも、マウスの出入りもバルーンの知らせも出ない。窓の位置・シェル・バルーンの記憶も変わらない。
#[test]
fn display_switch_sends_no_boot_close_or_change_event_and_keeps_the_memory() {
    const OWN_BALLOON: &str = "own-balloon";
    let ghosts = vec![
        ("A", talker(2, r"\0hi\e", &[])),
        ("B", talker(1, r"\0hi\e", &[])),
    ];
    let mut show = Show::boot(ghosts, |rig| {
        rig.add_balloon_copy(OWN_BALLOON, OWN_BALLOON);
        for (folder, x, balloon) in [("A", 111, BALLOON), ("B", 222, OWN_BALLOON)] {
            let mut entries = char_pos_entries(0, PointPx { x, y: x + 1 });
            entries.push((PersistKey::LastBalloon, balloon.to_owned()));
            entries.push((PersistKey::BootCount, "1".to_owned()));
            let roots = ghost_roots(rig, folder);
            let saved =
                areka_sylphya::save_scope(PersistScope::Ghost, &roots, &fs_backend(), entries);
            assert_eq!(saved, PersistOutcome::Saved);
        }
    });
    assert!(show.enter());
    let cursor = show.hover(0);
    let hovered = show.news();
    let before = memory(&show);

    let (first, there) = show.play(
        3,
        &[(1, Cue::Speaks(1)), (2, Cue::Speaks(0)), (2, Cue::Ends)],
    );
    show.rig.world.despawn(cursor);
    show.watch();
    let left = show.news();
    let after_hiding = memory(&show);
    let missing = std::mem::take(&mut show.missing);
    let boots = ["A", "B"].map(|folder| show.rig.calls(folder).len());
    finish(&mut show.rig);

    assert_eq!(missing, [""; 0]);
    assert!(!hovered[0].is_empty(), "隠す前の出入りは届く");
    let turns: Vec<_> = there
        .iter()
        .map(|(sec, ghost, ..)| (*sec, &**ghost))
        .collect();
    assert_eq!(turns, [(1, "B")]);
    let expected = [1, 2, 3].map(|sec| [expected(sec, 2, 9), expected(sec, 1, 2)]);
    assert_eq!(first, expected);
    assert_eq!(left, [[""; 0]; 2], "隠したことの知らせは届かない");
    assert_eq!(boots, [1; 2]);
    for ((kept, _), (x, balloon)) in before.iter().zip([("111", BALLOON), ("222", OWN_BALLOON)]) {
        let values: Vec<_> = kept.iter().map(|(_, value)| value.as_str()).collect();
        assert!(values.contains(&x) && values.contains(&balloon), "{kept:?}");
        assert!(kept.iter().any(|(key, _)| *key == PersistKey::LastShell));
    }
    assert_eq!(before, after_hiding);
}

/// 表示中のゴーストには、マウス・選択肢・投げ込みのイベントが普通のモードと同じ並びで届き、返事の台本も
/// その場で再生される。隠れているゴーストの窓のマウスの知らせは届かない。
#[test]
fn displayed_ghost_hears_the_same_screen_events_as_in_the_normal_mode() {
    const ANSWERS: &[(&str, &str)] = &[
        ("OnMouseDoubleClick", r"\0\q[yes,OnYes]\e"),
        ("OnYes", r"\0yes\e"),
        ("OnFileDrop2", r"\0thanks\e"),
    ];
    let heard = [false, true].map(|on| {
        let ghosts = vec![("A", talker(0, "", ANSWERS)), ("B", talker(0, "", ANSWERS))];
        let mut show = Show::boot(ghosts, |_| {});
        if on {
            assert!(show.enter());
        }
        let a = show.seat(0);
        for i in [1, 0] {
            show.hover(i);
            show.double_click(i);
        }
        let choosing = until_choosing(&show.rig, &[a]);
        let choice = ChoiceInput {
            id: "OnYes".to_owned(),
            label: "yes".to_owned(),
            scope: 0,
            references: Vec::new(),
        };
        show.dispatcher(0, DispatcherMsg::Choice(choice));
        let chosen = show.rig.wait_for(|| {
            let calls = show.rig.calls("A").concat();
            calls.into_iter().map(spell).any(|call| call == "GET OnYes")
        });
        show.kanade(
            0,
            KanadeMsg::RaiseEvent {
                id: "OnFileDrop2".to_owned(),
                references: vec!["a.txt".to_owned(), "0".to_owned()],
                method: ShioriMethod::Get,
                reply: None,
            },
        );
        let news = show.news();
        let talking = status(&show.rig, a).render().contains("talking");
        let held = board(&show.rig.world).waiting().len();
        finish(&mut show.rig);

        assert_eq!((choosing, chosen, talking, held), (true, true, true, 0));
        news
    });

    let [off, on] = heard;
    assert_eq!(off[0], on[0]);
    for id in [
        "OnMouseEnterAll",
        "OnMouseDoubleClick",
        "OnYes",
        "OnFileDrop2",
    ] {
        let call = format!("GET {id}");
        assert!(on[0].contains(&call), "{call}: {:?}", on[0]);
    }
    assert!(!off[1].is_empty());
    assert_eq!(on[1], [""; 0]);
}
