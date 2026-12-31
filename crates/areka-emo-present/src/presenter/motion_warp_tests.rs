//! 動きの台帳の答えを画面へ渡し、動きの途中・終わった後・書き出しの画素を読み戻して確かめる（窓は出さない・GPU）。
//!
//! 絵は 1 色の四角 4 枚分で、途中の値は画素の境に揃う数だけを選ぶ。期待の画素は、四角の置き場所を数で書いて塗る。
//! 許しは 1 だけ（半分の濃さの 127.5 が、描く装置によって 127 にも 128 にもなる）。

use areka_emo_compose::keyframe::{CopiedBraces, KeyframeReading, KeyframeSource};
use areka_emo_compose::motion::{
    MotionFault, MotionInput, MotionIssue, Presence, ShellMotions, Slot,
};
use areka_parsers::shell::parse_all;
use bevy_ecs::system::SystemState;
use dola::{TimeDelta, TimePoint};
use wintf::ecs::{SurfaceImage, SurfaceReadback, warp_d2d_device};

use super::super::test_support::{
    bake_world, hide_ok, make_world_with_gpu, mount_entities, paint_screen, show_with_ok,
    spawn_window_with_dpi,
};
use super::super::{BindSet, PatternState, World};
use super::*;
use crate::gpu_atlas::GpuAtlas;

const T: TargetId = TargetId(0);
/// 外形。
const W: usize = 16;
const H: usize = 12;

type Px = [u8; 4];
/// 左・上・右・下。
type Rect = [i32; 4];
type Picture = [[Px; W]; H];

const CLEAR: Px = [0; 4];
/// 左上・右上・左下・右下の四角の色（乗算済み BGRA）。
const COLORS: [Px; 4] = [
    [200, 40, 0, 255],
    [0, 220, 60, 255],
    [30, 0, 240, 255],
    [160, 100, 20, 255],
];

/// どれも 10 秒の直線の動きで、`運ぶ` のほかは 5 秒の値を見る。
const DEFS: &str = "\
keyframe.ずらす\n{\ntarget,translate\ntime,10s\neasing,linear\nframe,0%,0 0\nframe,100%,6 -4\n}\n\
keyframe.広げる\n{\ntarget,scaling\ntime,10s\neasing,linear\nframe,0%,100% 100%\nframe,100%,300% 300%\n}\n\
keyframe.裏返す\n{\ntarget,scaling-x\ntime,10s\neasing,linear\nframe,0%,100%\nframe,100%,-300%\n}\n\
keyframe.回す\n{\ntarget,rotate\ntime,10s\neasing,linear\nframe,0%,0deg\nframe,100%,180deg\n}\n\
keyframe.薄める\n{\ntarget,alpha\ntime,10s\neasing,linear\nframe,0%,100%\nframe,100%,0%\n}\n\
keyframe.切り抜く\n{\ntarget,clipping\ntime,10s\neasing,linear\nframe,0%,0% 0% 100% 100%\nframe,100%,100% 0% 100% 0%\n}\n\
keyframe.画素で切り抜く\n{\ntarget,clipping\ntime,10s\neasing,linear\nframe,0%,0 0 8 4\nframe,100%,8 0 8 0\n}\n\
keyframe.下を残す\n{\ntarget,clipping\ntime,10s\neasing,linear\nframe,0%,0% 0% 100% 100%\nframe,100%,0% 100% 100% 100%\n}\n\
keyframe.運ぶ\n{\ntarget,translate-x\ntime,10s\neasing,linear\nframe,0%,0\nframe,100%,10\n}\n";

/// どの相手にも当てる動き。
const MOTIONS: [&str; 7] = [
    "ずらす",
    "広げる",
    "裏返す",
    "回す",
    "薄める",
    "切り抜く",
    "運ぶ",
];

/// 動きを当てる相手。どれも止まっている間は同じ絵になる。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Subject {
    Element,
    Group,
    Whole,
    /// 部品として置いたサーフェスの中の element。
    InsidePart,
    /// 部品として置いたサーフェス自身。
    Part,
}
use Subject::*;

const SUBJECTS: [Subject; 5] = [Element, Group, Whole, InsidePart, Part];

impl Subject {
    fn face(self, motion: &str) -> u32 {
        let at = MOTIONS.iter().position(|&one| one == motion);
        100 * (self as u32 + 1) + at.expect("載っている動き") as u32
    }
}

/// 全部の相手と動きの組の面。`moving` が偽なら、動きの行が 1 つも無い同じシェル。
fn shell_text(moving: bool) -> String {
    let brace = |id: u32, rows: &str| format!("surface{id}\n{{\n{rows}\n}}\n");
    let clear = "element0,overlay,clear.png,0,0\n";
    let halves = "element1,overlay,left.png,4,6\nelement2,overlay,right.png,8,6";
    let mut text = brace(1, "element0,overlay,left.png,0,0");
    text += &brace(2, "element0,overlay,right.png,0,0");
    if moving {
        text += DEFS;
    }
    for motion in MOTIONS {
        let (option, row) = match moving {
            true => (
                format!(",--keyframe,{motion}"),
                format!("\nkeyframe,{motion}"),
            ),
            false => Default::default(),
        };
        let group = match moving {
            true => format!("\nanimation5.keyframe,{motion}"),
            false => String::new(),
        };
        for subject in SUBJECTS {
            let id = subject.face(motion);
            let part = id + 1000;
            text += &match subject {
                Element => brace(id, &format!("{clear}element1,overlay,pic.png,4,6{option}")),
                Group => brace(
                    id,
                    &format!(
                        "{clear}animation5.interval,bind\nanimation5.pattern0,overlay,1,0,4,6\n\
                         animation5.pattern1,overlay,2,0,8,6{group}"
                    ),
                ),
                Whole => brace(id, &format!("{clear}{halves}{row}")),
                InsidePart => {
                    brace(id, &format!("{clear}element1,overlay,{part},3,5"))
                        + &brace(part, &format!("element0,overlay,pic.png,1,1{option}"))
                }
                Part => {
                    let inside = "element0,overlay,left.png,0,0\nelement1,overlay,right.png,4,0";
                    brace(id, &format!("{clear}element1,overlay,{part},4,6"))
                        + &brace(part, &format!("{inside}{row}"))
                }
            };
        }
    }
    text
}

fn ms(ms: i64) -> TimePoint {
    TimePoint::from_ticks(TimeDelta::from_millis_saturating(ms).as_ticks())
}

/// 台帳の答えを画面へ渡す、窓の無い席。
struct Stage {
    world: World,
    presenter: EmoPresenter,
    motions: ShellMotions,
    issues: Vec<MotionIssue>,
}

impl Stage {
    fn new(text: &str) -> Self {
        let text = parse_all(text);
        let (left, right) = ([COLORS[0], COLORS[2]], [COLORS[1], COLORS[3]]);
        // 絵 1 枚は、上の 2 行と下の 2 行に 1 色ずつ。
        let half = |rows: [Px; 2]| rows.map(|px| px.repeat(8)).concat();
        let both: Vec<u8> = [0, 0, 1, 1]
            .iter()
            .flat_map(|&row| [left[row].repeat(4), right[row].repeat(4)].concat())
            .collect();
        let pictures = vec![
            ("clear.png", W as u32, H as u32, vec![0; W * H * 4]),
            ("pic.png", 8, 4, both),
            ("left.png", 4, 4, half(left)),
            ("right.png", 4, 4, half(right)),
        ];
        let (_, atlas) = bake_world(text.shell.clone(), pictures);
        let source = KeyframeSource {
            text: &text.keyframes,
            shell: &text.shell,
        };
        let (mut emo_world, issues) = EmoWorld::build_with_keyframes(
            &text.shell,
            &Default::default(),
            Default::default(),
            Default::default(),
            KeyframeReading::new(&[source], CopiedBraces::default()),
            false,
        );
        assert_eq!(issues, []);
        emo_world.bind_atlas(&atlas, areka_emo_compose::SetId(0));

        let mut world = make_world_with_gpu();
        let mut presenter = EmoPresenter::new();
        let window = spawn_window_with_dpi(&mut world, 96);
        presenter.attach_target(T, window, emo_world, atlas, 96);
        Self {
            world,
            presenter,
            motions: ShellMotions::new(7),
            issues: Vec::new(),
        }
    }

    fn moving() -> Self {
        Self::new(&shell_text(true))
    }

    /// 面 `face` を出し、同じ時刻で動きを始める。
    fn show(&mut self, face: u32, now: i64) {
        show_with_ok(
            &mut self.presenter,
            &mut self.world,
            T,
            face,
            BindSet::from_ids([5]),
            PatternState::default(),
        );
        self.at(now);
    }

    fn at(&mut self, now: i64) {
        self.frame(now, false);
    }

    /// 時刻 `now` のフレーム。`covered` なら窓が隠れている。
    fn frame(&mut self, now: i64, covered: bool) {
        let subject = self.presenter.motion_subject(T).expect("装着済み");
        let presence = match (subject.shown, covered) {
            (false, _) => Presence::Gone,
            (true, true) => Presence::Covered,
            (true, false) => Presence::Seen,
        };
        let input = MotionInput {
            scope: 0,
            world: subject.world,
            atlas: subject.atlas,
            plan: subject.plan,
            surface: subject.surface,
            shown_serial: subject.shown_serial,
            presence,
            reappeared: false,
            em: 12.0,
            now: ms(now),
        };
        let output = self.motions.advance(input, &mut self.issues);
        if let Some(looks) = output.looks {
            let handed = self.presenter.set_target_looks(&mut self.world, T, looks);
            handed.expect("値を当てられる");
        }
    }

    /// 画面の入れ物の絵。
    fn screen(&mut self) -> Picture {
        paint_screen(&mut self.world);
        let (surface, _) = mount_entities(&self.presenter, T);
        let mut state = SystemState::<SurfaceReadback>::new(&mut self.world);
        let readback = state.get(&self.world).expect("SurfaceReadback");
        match readback.read_all(surface) {
            SurfaceImage::Pixels {
                width,
                height,
                bytes,
            } => picture((width, height), &bytes),
            SurfaceImage::Unreadable => panic!("画面の入れ物が読めない"),
        }
    }

    /// 書き出しの絵。WARP で描く（次に値か面を映すと、画面の装置へ戻る）。
    fn written(&self) -> Picture {
        let t = &self.presenter.targets[&T];
        let device = warp_d2d_device().expect("WARP の装置");
        *t.gpu.borrow_mut() = Some(GpuAtlas::new(&device, &t.atlas).expect("頁の絵"));
        let drawn = self.presenter.compose_last_shown(T).expect("表示済み");
        let drawn = drawn.expect("描ける");
        picture((drawn.width(), drawn.height()), drawn.bytes())
    }

    /// 画面と書き出しの両方が、`want` の絵になっているか。
    fn assert_drawn(&mut self, what: &str, want: &Picture, seams: Seams) {
        assert_near(&format!("{what}・画面"), &self.screen(), want, seams);
        assert_near(&format!("{what}・書き出し"), &self.written(), want, seams);
    }
}

fn picture(size: (u32, u32), bytes: &[u8]) -> Picture {
    assert_eq!(size, (W as u32, H as u32), "外形は変わらない");
    std::array::from_fn(|y| {
        std::array::from_fn(|x| {
            let at = (y * W + x) * 4;
            bytes[at..at + 4].try_into().expect("4 バイト")
        })
    })
}

/// 透明な外形に、4 つの四角を [`COLORS`] の順の色で塗った絵。外形の外は出ない。
fn painted(rects: [Rect; 4]) -> Picture {
    std::array::from_fn(|y| {
        std::array::from_fn(|x| {
            let (x, y) = (x as i32, y as i32);
            let on = |[l, t, r, b]: &Rect| (*l..*r).contains(&x) && (*t..*b).contains(&y);
            rects.iter().position(on).map_or(CLEAR, |at| COLORS[at])
        })
    })
}

const NOWHERE: Rect = [0; 4];

/// 左の列と右の列・上の行と下の行の端で決まる 4 つの四角。
fn grid([left, right]: [[i32; 2]; 2], [top, bottom]: [[i32; 2]; 2]) -> Picture {
    let cell = |[l, r]: [i32; 2], [t, b]: [i32; 2]| [l, t, r, b];
    painted([
        cell(left, top),
        cell(right, top),
        cell(left, bottom),
        cell(right, bottom),
    ])
}

/// 止まっている絵。
fn at_rest() -> Picture {
    grid([[4, 8], [8, 12]], [[6, 8], [8, 10]])
}

/// 色の境の扱い。
#[derive(Clone, Copy, PartialEq)]
enum Seams {
    Sharp,
    /// 2 倍に広げた絵の、別の色と隣り合う画素は、線形の補間で混ざるので見ない。透明との境は見る。
    Mixed,
}

fn assert_near(what: &str, got: &Picture, want: &Picture, seams: Seams) {
    let beside = |x: usize, y: usize| {
        let (left, up) = (x.saturating_sub(1), y.saturating_sub(1));
        let around = [(left, y), (x + 1, y), (x, up), (x, y + 1)];
        let mut around = around.into_iter().filter(|&(x, y)| x < W && y < H);
        around.any(|(u, v)| want[v][u] != CLEAR && want[v][u] != want[y][x])
    };
    for (x, y) in (0..H).flat_map(|y| (0..W).map(move |x| (x, y))) {
        let (g, w) = (got[y][x], want[y][x]);
        if seams == Seams::Mixed && w != CLEAR && beside(x, y) {
            continue;
        }
        let near = g.iter().zip(w).all(|(g, w)| g.abs_diff(w) <= 1);
        assert!(near, "{what} ({x}, {y}): 描いた {g:?}・期待 {w:?}");
    }
}

/// 全部の相手で `motion` を始め、5 秒の絵を `want` と比べる。
fn halfway(motion: &str, seams: Seams, want: impl Fn(Subject) -> Picture) {
    let mut stage = Stage::moving();
    for (at, subject) in SUBJECTS.into_iter().enumerate() {
        let start = at as i64 * 60_000;
        stage.show(subject.face(motion), start);
        let what = format!("{motion}・{subject:?}");
        stage.assert_drawn(&format!("{what}・始まり"), &at_rest(), Seams::Sharp);
        stage.at(start + 5_000);
        stage.assert_drawn(&what, &want(subject), seams);
    }
}

#[test]
fn every_subject_is_shifted_halfway() {
    halfway("ずらす", Seams::Sharp, |_| {
        grid([[7, 11], [11, 15]], [[4, 6], [6, 8]])
    });
}

/// element とまとまりは絵の真ん中 (8, 8)、サーフェス自身は足元（外形の (8, 12)、部品の (8, 10)）から広がる。
#[test]
fn every_subject_is_doubled_around_its_own_center() {
    halfway("広げる", Seams::Mixed, |subject| {
        let rows = match subject {
            Element | Group | InsidePart => [[4, 8], [8, 12]],
            Whole => [[0, 4], [4, 8]],
            Part => [[2, 6], [6, 10]],
        };
        grid([[0, 8], [8, 16]], rows)
    });
}

#[test]
fn a_negative_scale_flips_every_subject() {
    halfway("裏返す", Seams::Sharp, |_| {
        grid([[8, 12], [4, 8]], [[6, 8], [8, 10]])
    });
}

/// 時計回りの 90 度。部品は足元を中心に回るので、右の半分が外形の下へ出る。
#[test]
fn every_subject_but_the_whole_surface_is_turned_a_quarter() {
    halfway("回す", Seams::Sharp, |subject| match subject {
        Element | Group | InsidePart => {
            painted([[8, 4, 10, 8], [8, 8, 10, 12], [6, 4, 8, 8], [6, 8, 8, 12]])
        }
        Part => painted([
            [10, 6, 12, 10],
            [10, 10, 12, 14],
            [8, 6, 10, 10],
            [8, 10, 10, 14],
        ]),
        Whole => at_rest(),
    });
}

#[test]
fn a_written_center_is_the_point_that_stays() {
    let element = |id: u32, origin: &str| {
        format!(
            "surface{id}\n{{\nelement0,overlay,clear.png,0,0\n\
             element1,overlay,pic.png,4,6,--transform-origin,{origin},--keyframe,回す\n}}\n"
        )
    };
    let text = [DEFS.to_owned(), element(0, "6,2"), element(1, "75%,50%")];
    let mut stage = Stage::new(&text.concat());
    // どちらの書き方も、外形の (10, 8) が中心になる。
    let turned = painted([
        [10, 2, 12, 6],
        [10, 6, 12, 10],
        [8, 2, 10, 6],
        [8, 6, 10, 10],
    ]);
    for (face, what) in ["画素", "割合"].into_iter().enumerate() {
        let start = face as i64 * 60_000;
        stage.show(face as u32, start);
        stage.at(start + 5_000);
        stage.assert_drawn(what, &turned, Seams::Sharp);
    }
}

#[test]
fn every_subject_is_half_as_dense_halfway() {
    halfway("薄める", Seams::Sharp, |_| {
        at_rest().map(|row| row.map(|px| px.map(|v| v.div_ceil(2))))
    });
}

/// 幅と高さの割合で、右上の四角だけが、動かずに残る。
#[test]
fn every_subject_but_the_whole_surface_is_cut_in_place() {
    halfway("切り抜く", Seams::Sharp, |subject| match subject {
        Whole => at_rest(),
        _ => painted([NOWHERE, [8, 6, 12, 8], NOWHERE, NOWHERE]),
    });
}

#[test]
fn a_motion_the_whole_surface_cannot_take_is_told_and_the_one_beside_goes_on() {
    let rows = "element0,overlay,clear.png,0,0\nelement1,overlay,pic.png,4,6\n\
                keyframe,回す,切り抜く,ずらす";
    let mut stage = Stage::new(&format!("{DEFS}surface0\n{{\n{rows}\n}}\n"));
    stage.show(0, 0);
    stage.at(5_000);
    let shifted = grid([[7, 11], [11, 15]], [[4, 6], [6, 8]]);
    stage.assert_drawn("残りの動き", &shifted, Seams::Sharp);
    let told = stage.issues.iter().map(|issue| {
        let refused = matches!(issue.fault, MotionFault::Unsupported(_));
        (&*issue.keyframe.name, issue.slot, refused)
    });
    let told: Vec<_> = told.collect();
    assert_eq!(
        told,
        [("回す", Slot::Own, true), ("切り抜く", Slot::Own, true)]
    );
}

/// 元の画像 8×4 の中の位置で数える。大きさの直しも、行に書いた切り抜きも、絵の場所を動かさない。
#[test]
fn an_element_is_cut_in_the_coordinates_of_its_original_picture() {
    let element = |id: u32, row: &str| {
        format!(
            "surface{id}\n{{\nelement0,overlay,clear.png,0,0\nelement1,overlay,pic.png,{row}\n}}\n"
        )
    };
    let text = [
        DEFS.to_owned(),
        element(0, "0,2,--scaling,200%,200%,--keyframe,切り抜く"),
        element(1, "0,2,--scaling,200%,200%,--keyframe,画素で切り抜く"),
        element(2, "8,6,--clipping,4,0,8,4,--keyframe,下を残す"),
    ];
    let mut stage = Stage::new(&text.concat());
    let doubled = painted([NOWHERE, [8, 2, 16, 6], NOWHERE, NOWHERE]);
    let opened = painted([NOWHERE, NOWHERE, [4, 8, 8, 10], [8, 8, 12, 10]]);
    let cases = [
        ("割合", doubled, Seams::Mixed),
        ("画素", doubled, Seams::Mixed),
        ("行の切り抜きより広く開く", opened, Seams::Sharp),
    ];
    for (face, (what, want, seams)) in cases.into_iter().enumerate() {
        let start = face as i64 * 60_000;
        stage.show(face as u32, start);
        stage.at(start + 5_000);
        stage.assert_drawn(what, &want, seams);
    }
}

#[test]
fn a_finished_motion_leaves_the_same_bytes_as_a_shell_without_motions() {
    let (mut moving, mut still) = (Stage::moving(), Stage::new(&shell_text(false)));
    let mut start = 0;
    for (subject, motion) in SUBJECTS
        .into_iter()
        .flat_map(|subject| MOTIONS.map(|motion| (subject, motion)))
    {
        let face = subject.face(motion);
        moving.show(face, start);
        still.show(face, start);
        let plain = (still.screen(), still.written());
        let refused = subject == Whole && ["回す", "切り抜く"].contains(&motion);
        moving.at(start + 5_000);
        assert_eq!(moving.screen() == plain.0, refused, "{subject:?}・{motion}");
        moving.at(start + 10_000);
        let ended = (moving.screen(), moving.written());
        assert!(ended == plain, "{subject:?}・{motion}");
        start += 60_000;
    }
}

/// 1 秒に 1 画素ずつ右へ動く絵で、書き出しの絵がいつの値かを見る。
#[test]
fn the_written_picture_keeps_the_last_shown_values_while_out_of_sight() {
    let shifted = |by: i32| grid([[4 + by, 8 + by], [8 + by, 12 + by]], [[6, 8], [8, 10]]);
    let mut stage = Stage::moving();
    for subject in SUBJECTS {
        let what = |when: &str| format!("{subject:?}・{when}");
        let start = subject as i64 * 60_000;
        let face = subject.face("運ぶ");
        stage.show(face, start);
        stage.at(start + 1_000);
        stage.assert_drawn(&what("見えている"), &shifted(1), Seams::Sharp);

        stage.frame(start + 2_000, true);
        let kept = stage.written();
        assert_near(&what("窓が隠れた"), &kept, &shifted(1), Seams::Sharp);
        stage.at(start + 3_000);
        stage.assert_drawn(&what("窓が戻った"), &shifted(3), Seams::Sharp);

        hide_ok(&mut stage.presenter, &mut stage.world, T);
        stage.at(start + 4_000);
        let kept = stage.written();
        assert_near(&what("消えた"), &kept, &shifted(3), Seams::Sharp);
        stage.show(face, start + 5_000);
        stage.at(start + 7_000);
        stage.assert_drawn(&what("もう 1 度出た"), &shifted(2), Seams::Sharp);
    }
}
