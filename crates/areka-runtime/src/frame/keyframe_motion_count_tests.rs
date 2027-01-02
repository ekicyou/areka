//! 動いている間と止まっている間に、描画面を描き直した回数と計画を組んだ回数（窓は出さない・GPU の装置を使う）。
//!
//! 描き直しは、描画の段が描画面 1 枚ごとに残す記録で数える。部品の変化の印で数えると、配置だけの変化や節が
//! 消えるだけの変化を見落とし、描かずに済んだ変化まで数えてしまう。計画は、表示の口の記録のうち、覚えた計画を
//! 使えなかった行で数える。フレームの中で計画を組むのはこの口だけである。

use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::hierarchy::Children;
use bevy_ecs::name::Name;
use log_capture_kit::CapturedEvent;

use super::*;

#[path = "keyframe_motion_quiet_tests.rs"]
mod quiet;

#[path = "keyframe_motion_beside_tests.rs"]
mod beside;

#[path = "keyframe_motion_skip_tests.rs"]
mod skip;

/// `drift`・`fade`・`trim`・`breath` は終わらずに変わり続ける。`pause` は 1 秒待ち、1 秒の動きを 1 秒空けて
/// 2 回見せて止まる。`hop` は 2 秒ごとに跳ぶ。
const MOTIONS: &str = "\
keyframe.drift\n{\ntarget,translate-x\ntime,8s\neasing,linear\niteration-count,infinite\nframe,0%,1\nframe,100%,17\n}\n\
keyframe.fade\n{\ntarget,alpha\ntime,8s\neasing,linear\niteration-count,infinite\nframe,0%,100%\nframe,100%,20%\n}\n\
keyframe.trim\n{\ntarget,clipping\ntime,8s\neasing,linear\niteration-count,infinite\nframe,0%,0 0 0 0\nframe,100%,0 16 0 0\n}\n\
keyframe.breath\n{\ntarget,scale-y\ntime,8s\neasing,linear\niteration-count,infinite\nframe,0%,1\nframe,100%,0.5\n}\n\
keyframe.pause\n{\ntarget,translate-x\ntime,1s\neasing,linear\ndelay,1s\niteration-count,2\niteration-delay,1s\n\
fill-mode,both\nframe,0%,1\nframe,100%,9\n}\n\
keyframe.hop\n{\ntarget,translate-x\ntime,4s\neasing,step-end\niteration-count,infinite\n\
frame,0%,1\nframe,50%,9\nframe,100%,9\n}\n";

/// 面 0 は 4 種類の値が、面 1 は位置だけが動き続ける。面 2 は `pause`、面 3 は `hop`。面 8 と 9 は動かない。
const FACES: &str = "\
surface0\n{\nelement0,overlay,p50.png,0,0\nelement1,overlay,p20.png,0,0,--keyframe,drift,fade\n\
element2,overlay,p20.png,0,25,--keyframe,trim\nkeyframe,breath\n}\n\
surface1\n{\nelement0,overlay,p50.png,0,0\nelement1,overlay,p20.png,0,0,--keyframe,drift\n}\n\
surface2\n{\nelement0,overlay,p50.png,0,0\nelement1,overlay,p20.png,0,0,--keyframe,pause\n}\n\
surface3\n{\nelement0,overlay,p50.png,0,0\nelement1,overlay,p20.png,0,0,--keyframe,hop\n}\n\
surface8\n{\nelement0,overlay,p50.png,0,0\n}\n\
surface9\n{\nelement0,overlay,p50.png,0,0\nelement1,overlay,p20.png,0,0\n}\n";

/// 表示の層が描画面に付ける名前。描画の段の記録は、描画面をこの名前でしか指さない。
const OWNER: &str = "emo-surface";

/// 1 フレームで描き直した描画面と、計画を組んだ対象。どちらも名前の順で、2 度なら 2 つ並ぶ。
#[derive(Debug, PartialEq)]
struct Counted {
    drawn: Vec<String>,
    planned: Vec<String>,
}

impl Counted {
    fn new<const D: usize, const P: usize>(drawn: [&str; D], planned: [TargetId; P]) -> Self {
        Self {
            drawn: drawn.map(str::to_owned).into(),
            planned: planned.map(|target| format!("{target:?}")).into(),
        }
    }
}

/// 最初の席の 2 つのキャラクター（席の番号・スコープ）。
const BODIES: [&str; 2] = ["1-0", "1-1"];

impl Desktop {
    /// 最初の席のスコープ 0 と 1 に面 `faces` を出し、最初のフレーム（0 ミリ秒）まで進める。
    fn posed(faces: [u32; 2]) -> Self {
        let fixture = fixture("");
        write_shell(&fixture.ghost(), "busy", &format!("{MOTIONS}{FACES}"), "");
        let mut desktop = Self::with_balloon("busy", fixture, emo2_balloon_root());
        desktop.pose(FIRST, faces);
        let first = desktop.count(0);
        let balloons = ["1-0 balloon", "1-1 balloon"];
        let [body, friend] = BODIES;
        assert_eq!(first.drawn, [body, balloons[0], friend, balloons[1]]);
        assert_eq!(first.planned.len(), 4, "{first:?}");
        desktop
    }

    /// 席のスコープ 0 と 1 に面 `faces` を出す指令を、次のフレームへ届ける。
    fn pose(&mut self, seat: GhostSeatId, faces: [u32; 2]) {
        for (scope, face) in [0, 1].into_iter().zip(faces) {
            self.face(seat, scope, face);
        }
    }

    fn face(&mut self, seat: GhostSeatId, scope: u32, face: u32) {
        let voice = self.voices.get_mut(&seat).expect("席");
        voice.sink.emit(emote(scope, &face.to_string()));
        self.deliver(seat, 1);
    }

    /// 最初の席のスコープ `scope` の覚えた計画を、次のフレームで捨てる。
    fn forget(&mut self, scope: u32) {
        let forget = PresentCommand::InvalidateCache {
            target: shell_target(scope),
            reply: None,
        };
        assert!(self.voices[&FIRST].frame.send(forget).is_ok());
    }

    /// 窓の描画面の持ち主と、数えるときの名前。
    fn owners(&self) -> Vec<(String, Entity)> {
        let world = &self.world;
        let mut owners = Vec::new();
        for &seat in self.voices.keys() {
            let windows = seat_windows(world, seat).expect("窓の一式");
            for scope in [0, 1] {
                for (kind, window) in [
                    ("", windows.char_window(scope)),
                    (" balloon", windows.balloon_window(scope)),
                ] {
                    let children = world.get::<Children>(window.expect("窓"));
                    let owner = children.into_iter().flatten().find(|&&child| {
                        let name = world.get::<Name>(child);
                        name.is_some_and(|name| name.as_str() == OWNER)
                    });
                    let label = format!("{}-{scope}{kind}", seat.get());
                    owners.extend(owner.map(|&owner| (label, owner)));
                }
            }
        }
        owners
    }

    /// 次のフレームの時刻を、始まりから `ms` ミリ秒にする。
    fn set_time(&mut self, ms: u32) {
        let now = self.start + TimeSpan::from_millis(ms);
        self.world.insert_resource(FrameTime(now));
        self.world.resource_mut::<FrameCount>().0 += 1;
    }

    /// 始まりから `ms` ミリ秒のフレームを、全部の席で画面まで回して数える。
    fn count(&mut self, ms: u32) -> Counted {
        self.traced(ms).0
    }

    /// [`Self::count`] と、そのフレームの全部の記録。
    fn traced(&mut self, ms: u32) -> (Counted, Vec<CapturedEvent>) {
        self.set_time(ms);
        self.traced_now()
    }

    /// 今入っている時刻のフレームを、全部の席で画面まで回して数える。
    fn traced_now(&mut self) -> (Counted, Vec<CapturedEvent>) {
        let ((), shown) = capture(|| frame_system(&mut self.world));
        let owners = self.owners();
        for (label, owner) in &owners {
            let name = Name::new(label.clone());
            self.world.entity_mut(*owner).insert(name);
        }
        let ((), painted) = capture(|| to_screen(&mut self.world, &mut self.desk));
        for (_, owner) in owners {
            self.world.entity_mut(owner).insert(Name::new(OWNER));
        }
        // `skip` は、印は立ったが前と同じ絵だったので描かなかった行。
        let mut drawn: Vec<String> = painted
            .iter()
            .filter(|e| e.target == "wintf::damage" && e.field_str("mode") != Some("skip"))
            .map(|e| e.field("entity").expect("描画面の名前").to_owned())
            .collect();
        drawn.sort();
        let mut planned: Vec<String> = shown
            .iter()
            .filter(|e| e.message() == "apply(ShowSurface): 表示・マスクを更新")
            .filter(|e| e.field("cache_hit") == Some("false"))
            .map(|e| e.field("target_id").expect("対象").to_owned())
            .collect();
        planned.sort();
        let mut events = shown;
        events.extend(painted);
        (Counted { drawn, planned }, events)
    }
}

/// 60 Hz の画面の更新ごとのフレームを、1.6 秒続ける。
#[test]
fn only_the_moving_character_is_drawn_again_once_in_each_frame_without_a_new_plan() {
    let _every = draw_every_change();
    for (faces, moving) in [([0, 8], BODIES[0]), ([9, 1], BODIES[1])] {
        let mut desktop = Desktop::posed(faces);
        for n in 1..=100 {
            let counted = desktop.count(n * 16);
            assert_eq!(counted, Counted::new([moving], []), "{faces:?} の {n} 番目");
        }
    }
}

#[test]
fn the_still_characters_of_two_seats_are_not_drawn_beside_the_moving_ones() {
    let _every = draw_every_change();
    let mut desktop = Desktop::posed([1, 8]);
    let other = desktop.another_seat("busy");
    desktop.pose(other, [9, 0]);
    desktop.count(16);
    let other_body = format!("{}-1", other.get());
    for n in 2..=10 {
        let counted = desktop.count(n * 16);
        let moving = Counted::new([BODIES[0], &other_body], []);
        assert_eq!(counted, moving, "{n} 番目");
    }
}

/// 値の変わらないフレームは、待つ間・間の間・終わった後・跳ぶ前と後のどれでも描かない。
#[test]
fn a_frame_in_which_no_value_changes_draws_nothing() {
    let mut desktop = Desktop::posed([2, 3]);
    let [pause, hop] = BODIES;
    for (ms, drawn) in [
        (500, &[][..]),
        (1_000, &[]),
        (1_500, &[pause]),
        (2_000, &[pause, hop]),
        (2_500, &[]),
        (3_000, &[pause]),
        (3_500, &[pause]),
        (4_000, &[pause, hop]),
        (4_500, &[]),
        (5_900, &[]),
        (6_000, &[hop]),
        (7_900, &[]),
        (8_000, &[hop]),
        (8_016, &[]),
    ] {
        let counted = desktop.count(ms);
        assert_eq!(counted.drawn, drawn, "{ms} ms");
        assert_eq!(counted.planned, [""; 0], "{ms} ms");
    }
}

/// スコープ 1 は、捨てたときに値が止まっている。次に値が変わるフレームまで、計画も絵も作り直さない。
#[test]
fn a_forgotten_plan_is_made_once_in_the_next_frame_that_draws() {
    let _every = draw_every_change();
    let mut desktop = Desktop::posed([1, 3]);
    let [flow, hop] = BODIES;
    let [flow_target, hop_target] = [0, 1].map(shell_target);
    desktop.forget(0);
    desktop.forget(1);
    for (ms, counted) in [
        (16, Counted::new([flow], [flow_target])),
        (32, Counted::new([flow], [])),
        (1_900, Counted::new([flow], [])),
        (2_000, Counted::new([flow, hop], [hop_target])),
        (2_016, Counted::new([flow], [])),
        (4_000, Counted::new([flow, hop], [])),
    ] {
        assert_eq!(desktop.count(ms), counted, "{ms} ms");
    }
}

/// 装置が替わった印が立つと、全部の対象が覚えた計画を捨て、見えている対象だけをその場で出し直す
/// （文字の出ていないバルーンは見えていない）。
#[test]
fn a_changed_device_makes_each_visible_plan_once() {
    let _every = draw_every_change();
    let mut desktop = Desktop::posed([1, 8]);
    desktop.world.resource_mut::<GraphicsCore>().set_changed();
    assert_eq!(
        desktop.count(16),
        Counted::new([BODIES[0]], [0, 1].map(shell_target))
    );
    for ms in [32, 48] {
        let counted = desktop.count(ms);
        assert_eq!(counted, Counted::new([BODIES[0]], []), "{ms} ms");
    }
}

/// 覚えている面へ戻るときと、最後の絵を別の大きさで書き出した後は、計画を組み直さない。
#[test]
fn another_surface_or_shell_makes_one_plan_and_an_export_makes_none() {
    let _every = draw_every_change();
    let mut desktop = Desktop::posed([1, 8]);
    let moving = || Counted::new([BODIES[0]], []);
    let bodies = [0, 1].map(shell_target);
    for (ms, face, planned) in [(16, 0, true), (48, 1, false)] {
        desktop.face(FIRST, 0, face);
        let counted = desktop.count(ms);
        assert_eq!(counted.drawn, [BODIES[0]], "{ms} ms");
        assert_eq!(counted.planned.len(), usize::from(planned), "{ms} ms");
        assert_eq!(desktop.count(ms + 16), moving(), "{ms} ms の次");
    }

    let wiring = in_seat_map::<RuntimeWiring>(&desktop.world, FIRST).expect("結線");
    let exported = wiring
        .presenter()
        .compose_last_shown_within(bodies[0], (10, 10));
    assert!(matches!(exported, Some(Ok(_))));
    assert_eq!(desktop.count(80), moving(), "書き出しの次");

    desktop.ask_shell("busy", 1);
    desktop.deliver(FIRST, 2);
    let counted = desktop.count(2_000);
    assert!(!desktop.switching(), "差し替えを終えた");
    assert_eq!(counted, Counted::new(BODIES, bodies));
    assert_eq!(desktop.count(2_016), moving(), "差し替えの次");
}

#[test]
fn a_neighbor_changed_in_the_same_frame_adds_no_draw_to_the_moving_character() {
    let _every = draw_every_change();
    let mut desktop = Desktop::posed([1, 8]);
    desktop.speak(r"\0あ", 1);
    desktop.face(FIRST, 1, 9);
    let [moving, friend] = BODIES;
    let text = "emo-text-margin-surface";
    let together = Counted::new([moving, friend, text], [shell_target(1)]);
    assert_eq!(desktop.count(1_000), together);
    assert_eq!(desktop.count(1_016), Counted::new([moving], []));
}
