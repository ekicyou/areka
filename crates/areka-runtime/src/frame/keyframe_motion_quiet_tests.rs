//! 動きを 1 つも当てていないシェルでは、書き足した行も動きの相も、絵・窓・記録・起床・描き直し・確保を変えないこと
//! （窓は出さない・GPU の装置を使う）。
//!
//! 本番の並びから相だけを外す口は無いので、相の無いときとの一致は 2 つに分けて見る。
//! - 何も書き足していないシェルと同じ台本をたどり、フレームごとに比べる。
//! - 各フレームの後に、そのフレームを初めて見る台帳で相だけを回し、跡が 1 つも無いことを見る。相が書けるのは
//!   World・表示の層の 2 つの口・起床の旗・記録・自分の入れ物（台帳と、読み終えた出直しの控え）だけで、後の相は
//!   その入れ物を読まない。だから跡が無ければ、相を外した並びと同じになる。口を同じ値で呼んでも跡は残らない
//!   ので、先に別の値を置いて見分ける。出直しの控えは空で回すので、控えが在るフレームはここでは見ていない。

use std::mem::swap;

use alloc_count_kit::AllocSession;
use areka_emo_compose::keyframe::ShellKeyframes;
use areka_emo_compose::{Look, Looks, PicturePath};
use bevy_ecs::archetype::ArchetypeId;
use bevy_ecs::change_detection::Tick;
use bevy_ecs::hierarchy::ChildOf;
use log_capture_kit::{LineFormat, format_line};

use super::*;
use crate::frame::phase_cost;

/// 何も書き足さないシェル。
const PLAIN: &str = "plain";

/// 定義だけ・名前だけ・変形の中心だけを書き足したシェル。
const QUIET: [&str; 3] = ["defined", "named", "centered"];

/// 動きの無い面。`more` を、要素の行の全部に足す。
fn still_faces(more: &str) -> String {
    format!(
        "surface0\n{{\nelement0,overlay,p50.png,0,0{more}\nelement1,overlay,p20.png,0,0\n}}\n\
         surface1\n{{\nelement0,overlay,p50.png,0,0{more}\nelement1,overlay,p30.png,20,20\n}}\n\
         surface4\n{{\nelement0,overlay,p50.png,0,0{more}\nelement1,overlay,p20.png,5,5\n\
         animation5.interval,bind\nanimation5.pattern0,overlay,10,0,0,0\n\
         animation8.interval,never\nanimation8.pattern0,overlay,11,0,0,0\n}}\n\
         surface10\n{{\nelement0,overlay,p20.png,60,0{more}\n}}\n\
         surface11\n{{\nelement0,overlay,p20.png,0,60{more}\n}}\n"
    )
}

fn quiet_shells() -> Fixture {
    let fixture = fixture("");
    for (folder, text) in [
        ("busy", format!("{MOTIONS}{FACES}")),
        (PLAIN, still_faces("")),
        ("defined", format!("{MOTIONS}{}", still_faces(""))),
        ("named", still_faces(",--name,arm")),
        ("centered", still_faces(",--transform-origin,0%,100%")),
    ] {
        write_shell(&fixture.ghost(), folder, &text, "");
    }
    fixture
}

/// 1 フレームに届ける物。
enum Act {
    Idle,
    Face(u32),
    /// 着せ替えと、コマ（サーフェスの番号と横の位置）を付けた面 4。
    Dress(&'static [u32], Option<(u32, i64)>),
    Hide,
    Speak,
}

/// 最初のフレームからのミリ秒と、そのフレームに届く物。文字は 1,000 ミリ秒から 50 ミリ秒ごとに出る。
const SCRIPT: [(u32, Act); 18] = [
    (16, Act::Idle),
    (32, Act::Face(1)),
    (48, Act::Idle),
    (64, Act::Dress(&[5], None)),
    (80, Act::Idle),
    (96, Act::Dress(&[5], Some((11, 0)))),
    (112, Act::Dress(&[5], Some((11, 3)))),
    (128, Act::Idle),
    (144, Act::Dress(&[], None)),
    (160, Act::Hide),
    (176, Act::Idle),
    (192, Act::Face(0)),
    (208, Act::Idle),
    (1_000, Act::Speak),
    (1_016, Act::Idle),
    (1_500, Act::Idle),
    (9_000, Act::Idle),
    (90_000, Act::Idle),
];

/// 動きの無いシェルを使い始めるとき。
#[derive(Clone, Copy, Debug)]
enum Entry {
    Boot,
    /// 動き続けるシェルから替える。
    FromMoving,
}

const ENTRIES: [Entry; 2] = [Entry::Boot, Entry::FromMoving];

/// 最初の席のシェル `folder` で [`SCRIPT`] をたどる。フレームは、`frame` に時刻（ミリ秒）を渡して回させる。
fn play(folder: &str, entry: Entry, mut frame: impl FnMut(&mut Desktop, u32)) {
    let (boot, start) = match entry {
        Entry::Boot => (folder, 0),
        Entry::FromMoving => ("busy", 2_000),
    };
    let mut desktop = Desktop::with_balloon(boot, quiet_shells(), emo2_balloon_root());
    desktop.pose(FIRST, [0, 0]);
    if matches!(entry, Entry::FromMoving) {
        desktop.count(0);
        desktop.ask_shell(folder, 1);
        desktop.deliver(FIRST, 2);
    }
    frame(&mut desktop, start);
    assert!(!desktop.switching(), "差し替えを終えた");
    for (ms, act) in &SCRIPT {
        let ms = start + ms;
        match *act {
            Act::Idle => {}
            Act::Face(face) => desktop.face(FIRST, 0, face),
            Act::Dress(binds, cell) => desktop.send(dressed(binds, cell)),
            Act::Hide => desktop.send(hide()),
            Act::Speak => desktop.speak(r"\0あいう", ms / 1_000 + 1),
        }
        frame(&mut desktop, ms);
    }
}

/// 起動と切り替えの両方で `watch` が見た列が、[`QUIET`] のどれでも [`PLAIN`] と同じ。列は `PLAIN` の分を返す。
fn same_as_plain<T: PartialEq + std::fmt::Debug>(
    watch: impl Fn(&mut Desktop, u32) -> T,
) -> [Vec<(u32, T)>; 2] {
    ENTRIES.map(|entry| {
        let film = |folder| {
            let mut seen = Vec::new();
            play(folder, entry, |desktop, ms| {
                seen.push((ms, watch(desktop, ms)));
            });
            seen
        };
        let plain = film(PLAIN);
        for folder in QUIET {
            for (got, want) in film(folder).iter().zip(&plain) {
                assert_eq!(got, want, "{folder}: {entry:?}");
            }
        }
        plain
    })
}

/// 走らせるたびに変わる項目か。時計で測った長さと時刻・窓の仮の番号（`error` の文にも入る）・フォルダの名前・
/// プロセスで通しの番号である。
fn varies(name: &str) -> bool {
    const NAMES: [&str; 8] = [
        "fire_time",
        "swap_ms",
        "since_commit_ms",
        "hwnd",
        "error",
        "font_dirs",
        "to",
        "epoch",
    ];
    name.ends_with("_us") || NAMES.contains(&name)
}

/// 全部の記録を、走らせるたびに変わる項目を除いて 1 行ずつにする。1 秒ごとの所要の行と、プロセスで 1 度だけの
/// 行は除く。並行に走る系の行は前後が入れ替わるので、文の順に並べる。
fn lines(mut events: Vec<CapturedEvent>) -> Vec<String> {
    const PER_PROCESS: [&str; 2] = [
        "areka_runtime::frame_cost",
        "areka_runtime::balloon_visibility::wait",
    ];
    events.retain(|e| !PER_PROCESS.contains(&&*e.target));
    let mut lines: Vec<String> = events
        .into_iter()
        .map(|mut e| {
            e.fields.retain(|(name, _)| !varies(name));
            // 項目を文の中へ書く記録も在る。
            let line = format_line(&e, LineFormat::LevelTargetFields);
            let words = line.split(' ');
            let kept = words.filter(|w| !w.split_once('=').is_some_and(|(name, _)| varies(name)));
            kept.collect::<Vec<_>>().join(" ")
        })
        .collect();
    lines.sort();
    lines
}

/// 描画面の幅と、乗算済み BGRA。
#[derive(PartialEq)]
struct Pixels(usize, Vec<u8>);

impl std::fmt::Debug for Pixels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "幅 {} の {} バイト", self.0, self.1.len())
    }
}

/// 1 つの窓の、フレームの終わりの姿。
#[derive(Debug, PartialEq)]
struct Shown {
    window: String,
    /// 見えていなければ `None`。
    pixels: Option<Pixels>,
    margin: InsetsPx,
    standing: RectI,
}

/// フレームが残した起床の求め。次の画面の更新で起こすか、何ミリ秒後に起こすか（1 秒より先は `u32::MAX`）。
type Asked = (bool, Option<u32>);

/// `run` が残す起床の求め。ほかのテストも同じ跡を残しうるので、繰り返したうちの一番静かな答えを採る。
fn asked(now: TimePoint, mut run: impl FnMut()) -> Asked {
    let _lock = tick_wake_lock();
    let runs = (0..20).map(|_| {
        testing::clear();
        run();
        let woken = testing::woken();
        let soon = (0..=1_000).find(|&ms| testing::due_by(now + TimeSpan::from_millis(ms)));
        let late = testing::due_by(TimePoint::MAX).then_some(u32::MAX);
        (woken, soon.or(late))
    });
    runs.reduce(|(woken, due), (again, next)| {
        let latest = due.zip(next).map(|(a, b)| a.max(b));
        (woken && again, latest)
    })
    .expect("1 回は走る")
}

impl Desktop {
    fn send(&mut self, command: PresentCommand) {
        assert!(self.voices[&FIRST].frame.send(command).is_ok());
    }

    fn shown_windows(&mut self) -> Vec<Shown> {
        let owners = self.owners().into_iter();
        let world = &mut self.world;
        owners
            .map(|(name, owner)| {
                let window = world.get::<ChildOf>(owner).expect("窓").parent();
                let visible = world.get::<Visual>(owner).expect("見た目").is_visible;
                let pixels = visible.then(|| surface_pixels(world, owner));
                Shown {
                    window: name,
                    pixels: pixels.map(|(width, bytes)| Pixels(width, bytes)),
                    margin: margin_of(world, window),
                    standing: standing_of(world, window),
                }
            })
            .collect()
    }

    /// 最初の席の動きの相だけを、台帳を `ledger` に替えて回す。
    fn phase_with<R>(
        &mut self,
        ledger: &mut KeyframeMotionPhase,
        around: impl FnOnce(&mut World, &mut dyn FnMut(&mut World)) -> R,
    ) -> R {
        let world = &mut self.world;
        let mut wiring: RuntimeWiring = take_from_seat_map(world, FIRST).expect("結線");
        swap(ledger, &mut wiring.keyframe_motion);
        let out = around(world, &mut |world| {
            run_keyframe_motion_phase(&mut wiring, FIRST, world, None);
        });
        swap(ledger, &mut wiring.keyframe_motion);
        put_in_seat_map(world, FIRST, wiring);
        out
    }

    /// 2 つのスコープの余白と、どの面にも効く値を、動きの相が渡さない物に替える。
    fn mark(&mut self) {
        let mut wiring: RuntimeWiring = take_from_seat_map(&mut self.world, FIRST).expect("結線");
        let faint = Look {
            opacity: 0.5,
            ..Look::default()
        };
        let looks: Looks = [0, 1, 4]
            .map(|root| {
                (
                    PicturePath {
                        root,
                        steps: vec![],
                    },
                    faint,
                )
            })
            .into();
        for target in [0, 1].map(shell_target) {
            let (world, presenter) = (&mut self.world, &mut wiring.presenter);
            let used = presenter.set_target_overflow(world, target, MARK);
            assert_eq!(used.expect("装着"), MARK);
            let drawn = presenter.set_target_looks(world, target, &looks);
            drawn.expect("描ける");
        }
        put_in_seat_map(&mut self.world, FIRST, wiring);
    }

    /// [`Self::mark`] の余白と値が、2 つのスコープに残っている。
    fn assert_marked(&mut self, case: &str) {
        let wiring = in_seat_map::<RuntimeWiring>(&self.world, FIRST).expect("結線");
        for target in [0, 1].map(shell_target) {
            let presenter = wiring.presenter();
            assert_eq!(presenter.target_overflow(target), Some(MARK), "{case}");
            let drawn = presenter.compose_last_shown(target).expect("表示した");
            let drawn = drawn.expect("描ける");
            let densest = drawn.bytes().iter().skip(3).step_by(4).max();
            assert!(matches!(densest, Some(127 | 128)), "{case}: {densest:?}");
        }
    }
}

const MARK: OverflowMargin = OverflowMargin {
    left: 3,
    top: 4,
    right: 5,
    bottom: 6,
};

/// World の全部の実体（資源も含む）の居場所と、`since` より後に書かれた部品の数。
fn written(world: &World, since: Tick) -> (Vec<(Entity, ArchetypeId)>, usize) {
    let now = world.read_change_tick();
    let mut places = Vec::new();
    let mut touched = 0;
    for entity in world.iter_entities() {
        places.push((entity.id(), entity.archetype().id()));
        let parts = entity.archetype().components().iter();
        touched += parts
            .filter_map(|&part| entity.get_change_ticks_by_id(part))
            .filter(|ticks| ticks.is_changed(since, now))
            .count();
    }
    (places, touched)
}

#[test]
fn lines_without_an_applied_motion_change_no_picture_no_window_and_no_record() {
    let [boot, _] = same_as_plain(|desktop, ms| {
        let (counted, events) = desktop.traced(ms);
        (counted, desktop.shown_windows(), lines(events))
    });
    // 空の列どうしを比べていない。
    let drawn = boot
        .iter()
        .filter(|(_, (counted, ..))| !counted.drawn.is_empty());
    assert_eq!(drawn.count(), 8);
    assert!(boot.iter().all(|(_, (.., lines))| !lines.is_empty()));
}

#[test]
fn lines_without_an_applied_motion_ask_for_no_other_wake() {
    for plain in same_as_plain(|desktop, ms| {
        desktop.count(ms);
        let now = desktop.start + TimeSpan::from_millis(ms);
        asked(now, || frame_system(&mut desktop.world))
    }) {
        let start = plain[0].0;
        for (ms, asked) in plain {
            let typing = matches!(ms - start, 1_000 | 1_016);
            assert_eq!(asked != (false, None), typing, "{ms} ms: {asked:?}");
        }
    }
}

/// 描画の段は、同じシェルでも装置の都合で回数が揺れるので数えない（描き直しの数は上のテストが比べる）。相の所要の
/// 行は 1 秒に 1 度、どれかのフレームへ確保を足す。フレームの直前に出しておき、それでも当たった回に備えて、
/// シェルごとに一番少ない回数が揃うまで繰り返す。
#[test]
fn lines_without_an_applied_motion_add_no_allocation_to_any_frame() {
    let [defined, named, centered] = QUIET;
    let folders = [PLAIN, defined, named, centered];
    for entry in ENTRIES {
        let mut least = folders.map(|_| vec![(u64::MAX, u64::MAX); SCRIPT.len() + 1]);
        let settled = (0..5).any(|_| {
            for (folder, least) in folders.into_iter().zip(&mut least) {
                let mut least = least.iter_mut();
                play(folder, entry, |desktop, ms| {
                    desktop.set_time(ms);
                    phase_cost::finish(&phase_cost::PhaseLaps::start(true));
                    let session = AllocSession::begin();
                    let ((), tally) = session.window(|| frame_system(&mut desktop.world));
                    drop(session);
                    to_screen(&mut desktop.world, &mut desktop.desk);
                    let (allocs, reallocs) = least.next().expect("台本の長さ");
                    *allocs = tally.allocs.min(*allocs);
                    *reallocs = tally.reallocs.min(*reallocs);
                });
            }
            least.iter().all(|counts| *counts == least[0])
        });
        assert!(settled, "{entry:?}: {least:?}");
    }
}

/// 台帳は、フレームごとに初めて相を見る物を使う。席の台帳で回すと、面が替わったときにだけ残る跡を見落とす。
#[test]
fn the_phase_leaves_no_trace_in_a_seat_without_a_motion() {
    for entry in ENTRIES {
        for folder in QUIET {
            let [mut watched, mut counted] = [0; 2].map(KeyframeMotionPhase::new);
            let mut first = true;
            play(folder, entry, |desktop, ms| {
                let case = format!("{folder}: {entry:?} の {ms} ms");
                desktop.count(ms);
                if first {
                    let wiring = in_seat_map::<RuntimeWiring>(&desktop.world, FIRST);
                    let subject = wiring.expect("結線").presenter.motion_subject(BODY);
                    let keyframes = subject.expect("装着").world.keyframes();
                    assert_ne!(**keyframes, ShellKeyframes::default(), "書き足した行が在る");
                    desktop.mark();
                }
                desktop.assert_marked(&case);

                let ((), events) = desktop.phase_with(&mut watched, |world, phase| {
                    let since = world.increment_change_tick();
                    let before = written(world, since).0;
                    let out = capture(|| phase(world));
                    let (after, touched) = written(world, since);
                    assert!(after == before, "{case}: 実体か部品が増減した");
                    assert_eq!(touched, 0, "{case}");
                    out
                });
                assert_eq!(lines(events), [""; 0], "{case}");
                desktop.assert_marked(&case);

                let tally = desktop.phase_with(&mut counted, |world, phase| {
                    AllocSession::begin().window(|| phase(world)).1
                });
                // 最初のフレームだけ、スコープごとの台帳の入れ物を 1 つ作る。
                let made = (u64::from(first), 0);
                assert_eq!((tally.allocs, tally.reallocs), made, "{case}");

                let now = desktop.start + TimeSpan::from_millis(ms);
                let asked = asked(now, || {
                    desktop.phase_with(&mut KeyframeMotionPhase::new(0), |world, phase| {
                        phase(world);
                        phase(world);
                    });
                });
                assert_eq!(asked, (false, None), "{case}");
                first = false;
            });
        }
    }
}
