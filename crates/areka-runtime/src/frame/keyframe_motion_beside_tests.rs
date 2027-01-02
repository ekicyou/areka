//! 動きの在るシェルでも、SERIKO のコマ・抽選・面の `move` と、SHIORI へ送る物が止まったシェルと同じで、
//! 当たりは今見えている濃さで決まること（窓は出さない・GPU の装置を使う）。
//!
//! 止まったシェルは、動くシェルから動きを当てる行だけを除いた物。どのフレームでも、動きが働いていることを絵で見る。

use std::sync::mpsc::Receiver;

use areka_kanade::KanadeMsg;
use areka_seriko::StageNote;
use dola::cue::{ActorKey, TalkCue};
use wintf::ecs::layout::hit_test_in_window;
use wintf::ecs::{DPI, PointF};

use super::*;
use crate::hit_region::resolve_hit_region;

const SHELLS: [&str; 2] = ["still", "moving"];

/// `text` のシェルと、`text` から動きを当てる所だけを除いたシェル。`ground.png` は 100×50 の透明。
fn pair(text: &str) -> Fixture {
    let still: String = text
        .lines()
        .filter(|line| !line.starts_with("keyframe,") && !line.contains(".keyframe,"))
        .map(|line| line.split(",--keyframe,").next().expect("行").to_owned() + "\n")
        .collect();
    let fixture = fixture("");
    for (folder, text) in SHELLS.into_iter().zip([&*still, text]) {
        write_shell(&fixture.ghost(), folder, text, "");
        let ground = fixture.ghost().join("shell").join(folder);
        let blank = image::RgbaImage::new(100, 50);
        blank.save(ground.join("ground.png")).expect("絵を書く");
    }
    fixture
}

impl Desktop {
    /// seriko の抽選は時計の 1 秒の区切りで引くので、2 つのシェルの始まりを同じ時刻にそろえる。
    fn of_pair(text: &str, folder: &str) -> Self {
        let mut desktop = Self::with_balloon(folder, pair(text), emo2_balloon_root());
        desktop.start = at_ms(1_000_000);
        desktop
    }

    /// `ms` ミリ秒のフレームを画面まで回す。
    fn pass(&mut self, ms: u32) {
        self.set_time(ms);
        frame_system(&mut self.world);
        to_screen(&mut self.world, &mut self.desk);
    }

    /// 最初の席の `scope` に見える絵（濃さが半分を越える所）の左・上・右・下。立つ矩形の左上から数える。
    fn ink(&mut self, scope: usize) -> [i32; 4] {
        let window = self.window(FIRST, scope);
        let owner = surface_owner(&self.world, window);
        let margin = margin_of(&self.world, window);
        let [root, own] = [window, owner].map(|e| written_offset(&self.world, e).expect("見た目"));
        let origin = (
            (root.0 + own.0) as i32 - margin.left,
            (root.1 + own.1) as i32 - margin.top,
        );
        let (width, bytes) = surface_pixels(&mut self.world, owner);
        let inked = bytes.chunks(4).enumerate().filter(|(_, p)| p[3] >= 128);
        let mut sides = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
        for (i, _) in inked {
            let x = (i % width) as i32 + origin.0;
            let y = (i / width) as i32 + origin.1;
            sides = [
                sides[0].min(x),
                sides[1].min(y),
                sides[2].max(x + 1),
                sides[3].max(y + 1),
            ];
        }
        sides
    }

    fn assert_ink(&mut self, scope: usize, want: [f64; 4], case: &str) {
        let got = self.ink(scope);
        let near = |(&got, want): (&i32, f64)| (f64::from(got) - want).abs() <= 1.0;
        assert!(
            got.iter().zip(want).all(near),
            "{case}: スコープ {scope} の絵 {got:?} が {want:?} でない"
        );
    }
}

/// 面 0 と 1 は 32 秒で 2 倍に広がり、まとまりと要素も 15 px の幅で行き来する。コマは、抽選・その相手を止める抽選・
/// 面をまたいで続く `always` の 3 本で、初めの 1 本は面の `move` も 2 度当てる。右端に見えるのは `always` の絵。
fn animated() -> String {
    let face = |id: u32| {
        format!(
            "surface{id}\n{{\nelement0,overlay,ground.png,0,0\nelement1,overlay,p50.png,0,0\n\
             element2,overlay,p20.png,0,0,--keyframe,sway\n\
             animation0.interval,random,3\nanimation0.keyframe,sway\n\
             animation0.pattern0,overlay,10,0,0,0\nanimation0.pattern1,move,0,200,-13,0\n\
             animation0.pattern2,overlay,11,200,5,5\nanimation0.pattern3,move,0,200,7,0\n\
             animation0.pattern4,overlay,-1,200,0,0\n\
             animation1.interval,sometimes\nanimation1.option,exclusive,(0)\nanimation1.keyframe,sway\n\
             animation1.pattern0,overlay,11,0,0,0\nanimation1.pattern1,overlay,-1,500,0,0\n\
             animation2.interval,always\nanimation2.option,shared-index\nanimation2.keyframe,sway\n\
             animation2.pattern0,overlay,10,0,60,20\nanimation2.pattern1,overlay,11,300,60,20\n\
             animation2.pattern2,overlay,10,400,60,20\nkeyframe,swell\n}}\n"
        )
    };
    format!(
        "keyframe.swell\n{{\ntarget,scaling\ntime,32s\neasing,linear\niteration-count,infinite\n\
         frame,0%,100%\nframe,100%,200%\n}}\n\
         keyframe.sway\n{{\ntarget,translate-x\ntime,2s\neasing,linear\niteration-count,infinite\nframe,50%,15\n}}\n\
         {}{}surface10\n{{\nelement0,overlay,p20.png,0,0\n}}\nsurface11\n{{\nelement0,overlay,p20.png,0,0\n}}\n",
        face(0),
        face(1)
    )
}

impl Desktop {
    fn face_at(&mut self, scope: u32, face: u32, ms: u32) {
        let cue = TalkCue {
            fire_time: self.start + TimeSpan::from_millis(ms),
            ..emote(scope, &face.to_string())
        };
        self.voices.get_mut(&FIRST).expect("席").sink.emit(cue);
    }

    /// 刻みを `ms` ミリ秒に進め、そこまでに seriko が出した指令を全部、次のフレームへ届けて書き出す。
    fn tick(&mut self, ms: u32) -> Vec<String> {
        // 誰も使わないスコープの知らせの返事が、そこまでの指令を出し終えた印になる。
        const MARK_SCOPE: u32 = 9;
        let at = self.start + TimeSpan::from_millis(ms);
        let voice = &self.voices[&FIRST];
        voice.sink.send_tick(at);
        let note = StageNote::Balloon {
            scope: ActorKey::from(MARK_SCOPE.to_string()),
            open: false,
            face: 0,
            generation: u64::from(ms) + 1,
        };
        voice.sink.send_stage(note, at);
        let mut said = Vec::new();
        loop {
            let command = voice.said.recv_timeout(Duration::from_secs(30));
            let command = command.expect("seriko が返事をする");
            said.push(match &command {
                PresentCommand::ShowSurface {
                    target,
                    surface_id,
                    binds,
                    pattern,
                    ..
                } => format!("{target:?} show {surface_id} {binds:?} {pattern:?}"),
                PresentCommand::MoveShift { target, x, y } => format!("{target:?} move {x},{y}"),
                PresentCommand::StageAck { .. } => return said,
                _ => panic!("面とずれのほかの指令"),
            });
            assert!(voice.frame.send(command).is_ok());
        }
    }
}

/// 面を 0 から 1 へ替える時刻。どちらのスコープでも `always` の 2 コマ目が出ている。
const SWITCH: u32 = 6_100;

#[test]
fn cells_lotteries_and_the_shift_of_a_surface_are_the_same_beside_a_motion() {
    let [still, moving] = SHELLS.map(|folder| {
        let mut desktop = Desktop::of_pair(&animated(), folder);
        let mut film = Vec::new();
        for step in 0..=110 {
            let ms = step * 100;
            if ms == 0 || ms == SWITCH {
                for scope in [0, 1] {
                    desktop.face_at(scope, u32::from(ms > 0), ms);
                }
            }
            let said = desktop.tick(ms);
            desktop.pass(ms);
            let (grown, swayed) = match folder {
                "moving" => {
                    let lap = ms % 2_000;
                    let swayed = f64::from(lap.min(2_000 - lap)) * 0.015;
                    (1.0 + f64::from(ms) / 32_000.0, swayed)
                }
                _ => (1.0, 0.0),
            };
            // 動きの中心は足元（外形の下端の真ん中）。
            let picture = [
                50.0 * (1.0 - grown),
                50.0 * (1.0 - grown),
                50.0 + (30.0 + swayed) * grown,
                50.0,
            ];
            for scope in [0, 1] {
                desktop.assert_ink(scope, picture, &format!("{folder}: {ms} ms"));
            }
            film.push((ms, said, [0, 1].map(|scope| desktop.standing(scope))));
        }
        film
    });
    for (got, want) in moving.iter().zip(&still) {
        assert_eq!(got, want);
    }

    for scope in [0, 1] {
        let target = shell_target(scope);
        let when = |words: &str| -> Vec<u32> {
            let words = format!("{target:?} {words}");
            let hit = still
                .iter()
                .filter(|(_, said, _)| said.iter().any(|s| s.starts_with(&words)));
            hit.map(|&(ms, ..)| ms).collect()
        };
        let (begun, ended) = (when("move -13,0"), when("move 7,0"));
        assert!(begun.len() > 1 && ended.len() > 1, "前提: 何度も当たる");
        assert!(begun.len() < 8, "前提: 外れる時も在る");
        let left_at = |ms: u32| still[ms as usize / 100].2[scope as usize].left;
        assert_eq!(left_at(begun[0]) - left_at(0), -13, "前提: 窓がずれる");
        assert_eq!(left_at(ended[0]) - left_at(0), 7);
        let carried = &still[SWITCH as usize / 100].1;
        let carried = carried
            .iter()
            .any(|s| s.starts_with(&format!("{target:?} show 1 ")) && s.contains("surface_id: 11"));
        assert!(carried, "前提: `always` が次の面へ続く");
    }
}

/// 面 0: 左上の絵は 4 秒で消えて 8 秒で戻る。その下の段は、止まった絵の上に同じ動きの絵が重なる。真ん中の絵は
/// 1 秒に 10 px ずつ右へ動き、外形の外まで出る。面 1: 自身が 1 秒に 5 px ずつ右へ動き、6 秒で消える。
const TOUCHED: &str = "\
keyframe.fade\n{\ntarget,alpha\ntime,8s\neasing,linear\nframe,0%,100%\nframe,50%,0%\nframe,100%,100%\n}\n\
keyframe.slide\n{\ntarget,translate-x\ntime,8s\neasing,linear\nfill-mode,forwards\nframe,0%,0\nframe,100%,80\n}\n\
keyframe.walk\n{\ntarget,translate-x\ntime,8s\neasing,linear\nfill-mode,forwards\nframe,0%,0\nframe,100%,40\n}\n\
keyframe.leave\n{\ntarget,alpha\ntime,8s\neasing,linear\nfill-mode,forwards\n\
frame,0%,100%\nframe,74%,100%\nframe,76%,0%\nframe,100%,0%\n}\n\
surface0\n{\nelement0,overlay,ground.png,0,0\nelement1,overlay,p20.png,0,0,--keyframe,fade\n\
element2,overlay,p20.png,0,25\nelement3,overlay,p20.png,0,25,--keyframe,fade\n\
element4,overlay,p20.png,40,0,--keyframe,slide\n\
collision0,0,0,20,20,Head\ncollision1,0,25,20,45,Foot\ncollision2,40,0,60,20,Tail\n\
collision3,80,0,100,20,Edge\n}\n\
surface1\n{\nelement0,overlay,p50.png,0,0\nkeyframe,walk,leave\n\
collision0,0,0,25,50,Left\ncollision1,25,0,50,50,Right\n}\n";

impl Desktop {
    /// 立つ矩形の左上から数えた点を、窓の当たりと名前の当たりの本番の口に尋ねる。
    /// 後ろへ通れば `-`、名前の無い当たりは `+`。
    fn touch(&self, scope: usize, (x, y): (i32, i32)) -> String {
        let window = self.window(FIRST, scope);
        let point = PointF::new(x as f32, y as f32);
        let clicked = hit_test_in_window(&self.world, window, point).is_some();
        let wiring = in_seat_map::<RuntimeWiring>(&self.world, FIRST).expect("結線");
        let (at, scope) = ((i64::from(x), i64::from(y)), scope as u32);
        let hit = resolve_hit_region(&self.world, wiring.presenter(), scope, at.0, at.1);
        match (clicked, hit.region) {
            (false, None) => "-".into(),
            (true, None) => "+".into(),
            (true, Some(name)) => name,
            (false, Some(name)) => format!("通る点の名前 {name}"),
        }
    }
}

#[test]
fn a_click_is_decided_by_the_picture_seen_now_and_the_named_ranges_stay() {
    const PARTS: [(i32, i32); 5] = [(10, 10), (10, 35), (45, 10), (90, 10), (130, 10)];
    const WHOLE: [(i32, i32); 4] = [(4, 10), (22, 30), (30, 10), (60, 10)];
    let moved = [
        (0, "Head Foot Tail - -", "Left Left Right -"),
        (1_000, "Head Foot - - -", "- Left Right -"),
        // 左上の絵の濃さは 51% と 49%。
        (1_960, "Head Foot - - -", "- Left Right -"),
        (2_040, "- Foot - - -", "- Left Right -"),
        (4_000, "- Foot - Edge -", "- Left Right +"),
        (5_960, "- Foot - - -", "- - Right +"),
        (6_040, "Head Foot - - -", "- - - -"),
        (8_000, "Head Foot - - +", "- - - -"),
    ];
    for folder in SHELLS {
        let mut desktop = Desktop::of_pair(TOUCHED, folder);
        desktop.pose(FIRST, [0, 1]);
        for (ms, parts, whole) in moved {
            desktop.pass(ms);
            let (parts, whole) = match folder {
                "moving" => (parts, whole),
                _ => (moved[0].1, moved[0].2),
            };
            let answers = PARTS.map(|at| desktop.touch(0, at)).join(" ");
            assert_eq!(answers, parts, "{folder}: {ms} ms の要素の動き");
            let answers = WHOLE.map(|at| desktop.touch(1, at)).join(" ");
            assert_eq!(answers, whole, "{folder}: {ms} ms のサーフェス自身の動き");
        }
    }
}

/// 面 0 と 1 の体は外形の右半分に在り、2 秒で右へ 100 px 寄って、4 秒で戻る。体の中では、1 秒待ってから 1 秒だけ
/// 薄くなる絵と、繰り返し動く絵が在る。
fn leaving() -> String {
    let face = |id: u32| {
        format!(
            "surface{id}\n{{\nelement0,overlay,ground.png,0,0\nelement1,overlay,p50.png,50,0\n\
             element2,overlay,p20.png,50,0,--keyframe,blink\n\
             element3,overlay,p20.png,55,25,--keyframe,flow\nkeyframe,away\n}}\n"
        )
    };
    format!(
        "keyframe.away\n{{\ntarget,translate-x\ntime,4s\neasing,linear\n\
         frame,0%,0\nframe,50%,100\nframe,100%,0\n}}\n\
         keyframe.blink\n{{\ntarget,alpha\ntime,1s\ndelay,1s\nframe,50%,0%\n}}\n\
         keyframe.flow\n{{\ntarget,translate-x\ntime,700ms\niteration-count,infinite\nframe,50%,20\n}}\n{}{}",
        face(0),
        face(1)
    )
}

/// 画面の右端（足場の作業領域）。
const SCREEN_RIGHT: i32 = 2_574;

impl Desktop {
    /// 最初の席のゴーストを、SHIORI の側へ送る物が見える形に替える。
    fn listen(&mut self) -> Receiver<KanadeMsg> {
        let (tx, heard) = mpsc::channel();
        let ghost = SeatGhost::for_test(Some(tx), self.fixture.ghost())
            .with_seriko(self.voices[&FIRST].sink.clone());
        put_in_seat_map(&mut self.world, FIRST, ghost);
        heard
    }
}

/// 送った物の中身。中身を書かない種類も、種類の番号で残す。
fn told(message: KanadeMsg) -> String {
    match message {
        KanadeMsg::RaiseEvent {
            id,
            references,
            method,
            ..
        } => format!("{id} {references:?} {method:?}"),
        KanadeMsg::ExecutionState(state) => format!("{state:?}"),
        other => format!("{:?}", std::mem::discriminant(&other)),
    }
}

#[test]
fn neither_a_motion_nor_a_picture_out_of_the_screen_tells_the_ghost_anything() {
    let [still, moving] = SHELLS.map(|folder| {
        let mut desktop = Desktop::of_pair(&leaving(), folder);
        let heard = desktop.listen();
        desktop.pose(FIRST, [0, 0]);
        let mut film = Vec::new();
        for step in 0..=42 {
            let ms = step * 250;
            // 動きの途中で面を替え、頭から始め直させる。
            let shown = if ms < 5_500 { 0 } else { 5_500 };
            if ms == 5_500 {
                desktop.pose(FIRST, [1, 1]);
            }
            desktop.pass(ms);
            if ms == 0 {
                for scope in [0, 1] {
                    let by = SCREEN_RIGHT - desktop.standing(scope).right;
                    let window = desktop.window(FIRST, scope);
                    desktop.desk.drag(&mut desktop.world, window, (by, 0));
                }
            }
            let along = (ms - shown).min(4_000);
            let dx = match folder {
                "moving" => f64::from(along.min(4_000 - along)) / 20.0,
                _ => 0.0,
            };
            for scope in [0, 1] {
                let picture = [dx + 50.0, 0.0, dx + 100.0, 50.0];
                desktop.assert_ink(scope, picture, &format!("{folder}: {ms} ms"));
                assert_eq!(desktop.standing(scope).right, SCREEN_RIGHT);
            }
            film.push((ms, heard.try_iter().map(told).collect::<Vec<_>>()));
        }
        // 同じ口が、本物のイベントは運ぶ。
        let window = desktop.window(FIRST, 0);
        desktop
            .world
            .entity_mut(window)
            .insert(DPI::from_dpi(192, 192));
        desktop.pass(11_000);
        let last: Vec<_> = heard.try_iter().map(told).collect();
        assert!(
            last.iter().any(|s| s.starts_with("OnShellScaling ")),
            "{last:?}"
        );
        film.push((11_000, last));
        film
    });
    assert_eq!(moving, still);
}
