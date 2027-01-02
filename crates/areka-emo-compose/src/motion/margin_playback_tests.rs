//! 余白の見積もりを、本物の再生の値を当てた計画と突き合わせるテスト。

use areka_emo_atlas::AtlasTable;
use dola::TimePoint;

use super::tests::NONE;
use super::*;
use crate::bind::BindSet;
use crate::draw_plan::{DrawPlan, PlanItem};
use crate::import::{ImportKey, ImportUse};
use crate::look::{Affine, Look, Looks};
use crate::look_apply::apply_looks;
use crate::method::is_implemented_name;
use crate::motion::issue::{Acceptance, accepts};
use crate::motion::layer::Layers;
use crate::motion::place::applied_at;
use crate::motion::playback::Playback;
use crate::motion::test_support::Scene;
use crate::normalized::Transform;
use crate::origin::PathStep;
use crate::pattern::{ImportFrame, PatternFrame, PatternState};
use crate::plan_test_support::plan_of;

/// 刻む時刻（1 秒は 1000 万）。
pub(super) const TIMES: [i64; 5] = [0, 2_500_000, 5_000_000, 7_500_000, 9_999_999];

/// 行列を f32 に丸める分と、見えない薄さの分。
const SLACK: f64 = 0.02;

/// 計画のまとめ 1 つ（か絵 1 枚）の、中の座標から外の座標への写し。
struct Sheet {
    clip: Option<[f64; 4]>,
    axes: [(f64, f64); 2],
    turn: Affine,
    at: (i64, i64),
    shown: bool,
}

impl Sheet {
    fn new(fit: Option<Fit>, transform: Transform, opacity: f32, clip: Option<[f64; 4]>) -> Self {
        Self {
            clip,
            axes: fit.map_or([(1.0, 0.0); 2], |fit| fit.axes()),
            turn: transform.turn.unwrap_or(Affine::IDENTITY),
            at: transform.offset(),
            shown: opacity > 0.0,
        }
    }

    fn out(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let [(sx, dx), (sy, dy)] = self.axes;
        let (x, y) = (sx * x + dx, sy * y + dy);
        let turn = self.turn;
        let [m11, m12, m21, m22, dx, dy] =
            [turn.m11, turn.m12, turn.m21, turn.m22, turn.dx, turn.dy].map(f64::from);
        (
            x * m11 + y * m21 + dx + self.at.0 as f64,
            x * m12 + y * m22 + dy + self.at.1 as f64,
        )
    }
}

/// 多角形 `shape` の、矩形 `rect` の中に残る分。
fn cut(mut shape: Vec<(f64, f64)>, rect: [f64; 4]) -> Vec<(f64, f64)> {
    for (i, bound) in rect.into_iter().enumerate() {
        let depth = |(x, y): (f64, f64)| {
            let along = if i % 2 == 0 { x } else { y };
            if i < 2 { along - bound } else { bound - along }
        };
        let mut kept = Vec::new();
        for (n, &a) in shape.iter().enumerate() {
            let b = shape[(n + 1) % shape.len()];
            let (da, db) = (depth(a), depth(b));
            if da >= 0.0 {
                kept.push(a);
            }
            if (da < 0.0) != (db < 0.0) {
                let t = da / (da - db);
                kept.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
            }
        }
        shape = kept;
    }
    shape
}

/// 計画の絵と塗りの 1 つずつの、根の座標で見えている所を囲む矩形。見えなければ `None`。
///
/// 範囲と切り抜きの読み方は、描く側（emo-present の `range_in_item`）と同じ。`hemmed` が偽なら、範囲では切らない。
fn seen(plan: &DrawPlan, atlas: &AtlasTable, hemmed: bool) -> Vec<Option<[f64; 4]>> {
    let corners = |[left, top, right, bottom]: [f64; 4]| {
        vec![(left, top), (right, top), (right, bottom), (left, bottom)]
    };
    let mut sheets: Vec<Sheet> = Vec::new();
    let mut all = Vec::new();
    for item in &plan.items {
        let (mut shape, shown) = match *item {
            PlanItem::GroupBegin {
                fit,
                transform,
                opacity,
                range,
                crop,
                ..
            } => {
                let (x, y) = transform.offset();
                let crop = crop.map(|c| [c.left, c.top, c.right, c.bottom].map(f64::from));
                let clip = crop.or_else(|| {
                    range.filter(|_| hemmed).map(|range| match fit {
                        Some(fit) => [0.0, 0.0, fit.from.0.into(), fit.from.1.into()],
                        None => {
                            let (left, top) = ((range.x - x) as f64, (range.y - y) as f64);
                            let (width, height) = (f64::from(range.w), f64::from(range.h));
                            [left, top, left + width, top + height]
                        }
                    })
                });
                sheets.push(Sheet::new(fit, transform, opacity, clip));
                continue;
            }
            PlanItem::GroupEnd => {
                sheets.pop();
                continue;
            }
            PlanItem::Image {
                element,
                fit,
                transform,
                opacity,
                ..
            } => {
                let size = atlas.entry(element).original;
                let own = Sheet::new(fit, transform, opacity, None);
                let shape = corners([0.0, 0.0, size.w.into(), size.h.into()]);
                (shape.into_iter().map(|p| own.out(p)).collect(), own.shown)
            }
            PlanItem::Fill { rect } => {
                let (left, top) = (rect.x as f64, rect.y as f64);
                let rect = [left, top, left + f64::from(rect.w), top + f64::from(rect.h)];
                (corners(rect), true)
            }
        };
        for sheet in sheets.iter().rev() {
            if let Some(clip) = sheet.clip {
                shape = cut(shape, clip);
            }
            shape = shape.into_iter().map(|p| sheet.out(p)).collect();
        }
        let ends = |pick: fn(f64, f64) -> f64, along: fn(&(f64, f64)) -> f64| {
            shape.iter().map(along).reduce(pick).unwrap_or(0.0)
        };
        let sides = [
            ends(f64::min, |p| p.0),
            ends(f64::min, |p| p.1),
            ends(f64::max, |p| p.0),
            ends(f64::max, |p| p.1),
        ];
        let thick = sides[2] - sides[0] > SLACK && sides[3] - sides[1] > SLACK;
        let shown = shown && sheets.iter().all(|sheet| sheet.shown) && thick;
        all.push(shown.then_some(sides));
    }
    all
}

/// 時刻 `ticks` に、描いている相手へ本物の再生が当てる値と、そのうちの絵 1 枚の切り抜きだけ。
///
/// `own` が偽なら、表示したサーフェス自身の動きを除く。
fn looks_at(scene: &Scene, facts: &[crate::PictureFacts], ticks: i64, own: bool) -> [Looks; 2] {
    let (mut moving, mut opened) = (Looks::new(), Looks::new());
    for one in facts {
        let steps = &one.path.steps;
        let applied = applied_at(scene.world.keyframes(), &one.path);
        let Some(applied) = applied.filter(|_| own || !steps.is_empty()) else {
            continue;
        };
        let wide = |(width, height)| (f64::from(width), f64::from(height));
        let basis = Basis {
            em: 20.0,
            size: wide(one.size),
            source: wide(one.source),
            shown: one.shown.map(|edge| edge as f64),
        };
        let mut layers = Layers::new(&basis);
        for motion in &applied.keyframes.applied {
            let def = motion.def();
            let start = Playback::start(motion, 1, TimePoint::from_ticks(0));
            let (Acceptance::Yes, Ok(mut playback)) = (accepts(applied.kind, &def.target), start)
            else {
                continue;
            };
            playback.tick(TimePoint::from_ticks(ticks));
            if let Some(sampled) = playback.sample() {
                layers.put(&def.target, def.composition, &sampled, &basis);
            }
        }
        let origin = applied.keyframes.transform_origin.as_ref();
        let look = layers.look(center_of(applied.kind, origin, one.size));
        let holds = |other: &crate::PictureFacts| {
            let longer = &other.path.steps;
            longer.len() > steps.len() && longer.starts_with(steps)
        };
        if look.crop.is_some() && !facts.iter().any(holds) {
            let crop = look.crop;
            opened.insert(
                one.path.clone(),
                Look {
                    crop,
                    ..Look::default()
                },
            );
        }
        moving.insert(one.path.clone(), look);
    }
    [moving, opened]
}

/// サーフェス `surface` を `times` の時刻で本物の再生のとおりに描き、見積もりが足りない所を初めの 1 つだけ答える。
///
/// 絵の辺が「動きで外へ出た」とは、何も当てないときに見えている辺よりも、絵 1 枚の切り抜きが開いた辺よりも
/// 外に在ること。外へ出た辺は、見積もりの `moved` の中に在るはずである。
///
/// - 開いた辺は、絵 1 枚の切り抜きだけを当て、外形では切らずに求める。開いただけでは余白にならず、外形の
///   外で開いた所を横の動きが外形の中へ運んでも、縦には動いていないからである。
/// - 部品の切り抜きは比べる相手に入れない。隠すだけなので、残った所は切り抜かないときの絵の中に在り、
///   切り抜かないときの絵が外へ出ていなければ、止まった絵の中に在る。
pub(super) fn shortage(scene: &Scene, surface: u32, times: &[i64]) -> Option<String> {
    shortage_with(scene, surface, &[], &PatternState::default(), times)
}

/// 着せ替えが `binds`、コマが `pattern` のときの [`shortage`]。
pub(super) fn shortage_with(
    scene: &Scene,
    surface: u32,
    binds: &[u32],
    pattern: &PatternState,
    times: &[i64],
) -> Option<String> {
    let mut walk = Walk::new(&scene.world, &scene.atlas, 20.0);
    let plan = scene.plan(surface, binds, pattern);
    let mut checked = Checked::default();
    let short = shortage_in(scene, &mut walk, &plan, times, &mut checked);
    assert!(checked.pictures > 0, "比べた絵が無い");
    short
}

/// 計画が `plan` のときの [`shortage`]。サーフェス自身の動きを除いた中身と、加えた全体の両方を比べる。
fn shortage_in(
    scene: &Scene,
    walk: &mut Walk,
    plan: &DrawPlan,
    times: &[i64],
    checked: &mut Checked,
) -> Option<String> {
    let inside = walk.reach(plan.surface_id);
    let whole = walk.shown(plan.surface_id).expect("表示できる");
    shortage_of(scene, plan, (inside, false), times, checked)
        .or_else(|| shortage_of(scene, plan, (whole, true), times, checked))
}

/// [`shortage_of`] が実際に比べた数。
#[derive(Debug, Default)]
struct Checked {
    /// 止まったときも動いたときも見えていて、辺を比べた絵（時刻ごとに数える）。
    pictures: usize,
    /// 動きで外へ出ていて、見積もりと比べた辺。
    edges: usize,
}

/// 計画が `plan`、見積もりが `reach`（`own` はサーフェス自身の動きを含むか）のときの [`shortage`]。
/// 比べた数を `checked` に足す。
fn shortage_of(
    scene: &Scene,
    plan: &DrawPlan,
    (reach, own): (Reach, bool),
    times: &[i64],
    checked: &mut Checked,
) -> Option<String> {
    let atlas = &scene.atlas;
    let (still, bare) = (seen(plan, atlas, true), seen(plan, atlas, false));
    let facts = plan.picture_facts(atlas);
    let (mut out, mut scratch) = (plan.clone(), Default::default());
    for &ticks in times {
        let [moving, opened] = looks_at(scene, &facts, ticks, own);
        let mut draw = |looks, hemmed| {
            apply_looks(plan, atlas, looks, &mut out, &mut scratch, &mut Vec::new());
            seen(&out, atlas, hemmed)
        };
        let (moving, opened) = (draw(&moving, true), draw(&opened, false));
        if moving.len() != still.len() || opened.len() != still.len() {
            continue;
        }
        for (nth, (moving, still)) in moving.iter().zip(&still).enumerate() {
            let (Some(moving), Some(still)) = (moving, still) else {
                continue;
            };
            checked.pictures += 1;
            for i in 0..4 {
                let beyond = |outer: f64, inner: f64| {
                    let by = if i < 2 { inner - outer } else { outer - inner };
                    by > SLACK
                };
                let widened = match (opened[nth], bare[nth]) {
                    (Some(opened), Some(bare)) if beyond(opened[i], bare[i]) => opened[i],
                    _ => still[i],
                };
                let pushed = beyond(moving[i], still[i]) && beyond(moving[i], widened);
                checked.edges += usize::from(pushed);
                if pushed && reach.moved[i].is_none_or(|edge| beyond(moving[i], edge)) {
                    return Some(format!(
                        "時刻 {ticks} の {nth} 枚目の辺 {i}: 絵 {moving:?}・元 {still:?}・\
                         開いた辺 {widened}・見積もり {reach:?}"
                    ));
                }
            }
        }
    }
    None
}

/// 種を決めた乱数（xorshift）。
struct Dice(u64);

impl Dice {
    fn below(&mut self, count: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) % count
    }

    fn between(&mut self, low: i64, high: i64) -> i64 {
        low + self.below((high - low + 1) as u64) as i64
    }

    fn one_in(&mut self, count: u64) -> bool {
        self.below(count) == 0
    }
}

/// 乱数のシェルの絵。初めの 1 枚は `surface0` の外形になる。焼く手間を抑えるために小さくする。
const SMALL: &[(&str, (u32, u32))] = &[
    ("body.png", (40, 60)),
    ("wide.png", (24, 10)),
    ("tall.png", (12, 30)),
    ("dot.png", (6, 6)),
];

/// 0% と 100% の点を持つ、1 秒の動き 1 つの行。2 つの点は種類が同じで、値は別々に振る。
fn random_motion(dice: &mut Dice) -> String {
    let kind = dice.below(12);
    let mut frame = || match kind {
        0 => ("translate-x", format!("{}", dice.between(-15, 15))),
        1 => ("translate-y", format!("{}", dice.between(-15, 15))),
        2 => {
            let (x, y) = (dice.between(-10, 10), dice.between(-30, 30));
            ("translate", format!("{x} {y}%"))
        }
        3..=5 => ("scaling", format!("{}%", dice.between(0, 180))),
        6 => ("scaling-x", format!("{}%", dice.between(-150, 150))),
        7 => ("scaling-y", format!("{}%", dice.between(0, 180))),
        8 => ("rotate", format!("{}deg", dice.between(-60, 60))),
        _ => {
            let (left, top) = (dice.between(-10, 15), dice.between(-10, 15));
            let (right, bottom) = (dice.between(5, 50), dice.between(5, 50));
            ("clipping", format!("{left} {top} {right} {bottom}"))
        }
    };
    let (target, from) = frame();
    let (_, to) = frame();
    format!("target,{target}\nframe,0%,{from}\nframe,100%,{to}")
}

/// element の行の続き。`cuts` なら静的な切り抜きも付ける。
fn random_options(dice: &mut Dice, motions: u64, cuts: bool) -> String {
    let mut options = String::new();
    if cuts && dice.one_in(3) {
        let (left, top) = (dice.between(0, 3), dice.between(0, 3));
        options += &format!(",--clipping,{left},{top},{},{}", left + 3, top + 3);
    }
    if dice.one_in(3) {
        let scale = |dice: &mut Dice| [-150, -100, 50, 100, 180][dice.below(5) as usize];
        options += &format!(",--scaling,{}%,{}%", scale(dice), scale(dice));
    }
    if dice.one_in(2) {
        let (x, y) = (dice.between(-80, 180), dice.between(-80, 180));
        options += &format!(",--transform-origin,{x}%,{y}%");
    }
    if dice.one_in(2) {
        let first = dice.below(motions);
        options += &format!(",--keyframe,m{first}");
        if dice.one_in(2) {
            options += &format!(",m{}", (first + 1 + dice.below(motions - 1)) % motions);
        }
    }
    options
}

/// アニメーション 1 つの行。置くサーフェスは `after` より後ろの番号だけにして、循環を作らない。
fn random_group(dice: &mut Dice, id: u64, count: u64, after: i64, motions: u64) -> String {
    let bind = dice.one_in(2);
    let interval = if bind { "bind" } else { "random,4" };
    let mut text = format!("animation{id}.interval,{interval}\n");
    for index in 0..dice.between(1, 3) {
        let (x, y) = (dice.between(-40, 40), dice.between(-40, 40));
        let row = match dice.below(8) {
            0 => format!("import,{},0,{x},{y}", SMALL[1 + dice.below(3) as usize].0),
            1..=3 if bind && id + 1 < count => format!("insert,{}", id + 1),
            word => {
                let word = ["overlay", "asis", "base", "replace"][word as usize % 4];
                format!("{word},{},0,{x},{y}", dice.between(after + 1, LAST as i64))
            }
        };
        text += &format!("animation{id}.pattern{index},{row}\n");
    }
    if dice.one_in(4) {
        return text;
    }
    text += &format!("animation{id}.keyframe,m{}", dice.below(motions));
    if dice.one_in(3) {
        let (x, y) = (dice.between(-80, 180), dice.between(-20, 60));
        text += &format!(",--transform-origin,{x}%,{y}px");
    }
    text + "\n"
}

/// 乱数のシェルの、一番後ろのサーフェスの番号。
const LAST: u64 = 3;

/// 入れ子が 3 段までの、部品・まとまり・サーフェス自身の動きの在るシェル。`surface0` は外形になる絵と、
/// 部品を 1 つは持つ。`surface3` のほかは、どれも表示したサーフェスとして確かめる。
fn random_shell(dice: &mut Dice) -> String {
    const MOTION_COUNT: u64 = 6;
    let mut text = String::new();
    for name in 0..MOTION_COUNT {
        let rows = random_motion(dice);
        text += &format!("keyframe.m{name}\n{{\ntime,1s\n{rows}\n}}\n");
    }
    for surface in 0..=LAST {
        text += &format!("surface{surface}\n{{\n");
        let mut number = 0;
        if surface == 0 {
            text += "element0,overlay,body.png,0,0\n";
            number = 1;
        }
        for row in 0..dice.between(1, 3) {
            let (x, y) = (dice.between(-20, 30), dice.between(-20, 40));
            let part = surface < LAST && (dice.one_in(2) || (surface == 0 && row == 0));
            let (method, what) = if part {
                let method = ["overlay", "asis", "replace", "replace"][dice.below(4) as usize];
                let placed = dice.between(surface as i64 + 1, LAST as i64);
                (method, placed.to_string())
            } else {
                let picture = SMALL[1 + dice.below(SMALL.len() as u64 - 1) as usize].0;
                ("overlay", picture.to_string())
            };
            let options = random_options(dice, MOTION_COUNT, !part);
            text += &format!("element{number},{method},{what},{x},{y}{options}\n");
            number += 1;
        }
        if surface < LAST {
            let count = dice.below(4);
            for id in 0..count {
                text += &random_group(dice, id, count, surface as i64, MOTION_COUNT);
            }
        }
        if dice.one_in(2) {
            text += &format!("keyframe,m{}\n", dice.below(MOTION_COUNT));
        }
        text += "}\n";
    }
    text
}

/// アニメーションごとに、今のコマを無作為に選ぶ（出さないこともある）。部品の中のコマも、どのサーフェスの分も選ぶ。
fn random_pattern(dice: &mut Dice, scene: &Scene, shown: u32) -> PatternState {
    let (world, mut state) = (&scene.world, PatternState::default());
    for surface in world.surface_ids() {
        for animation in &world.surface(surface).expect("在る面").animations {
            if dice.one_in(2) {
                continue;
            }
            let position = dice.below(animation.patterns.len() as u64) as usize;
            let pattern = &animation.patterns[position];
            let (id, x, y) = (animation.id, pattern.x, pattern.y);
            let key = ImportKey {
                surface,
                animation: id,
                position,
            };
            if let Some(ImportUse::Sheet(picture)) = world.import_table().row(key) {
                let frame = ImportFrame { picture, x, y };
                state.set_part_import(surface, id, frame);
                if surface == shown {
                    state.set_import(id, frame);
                }
            } else if let Ok(surface_id) = u32::try_from(pattern.surface_id)
                && is_implemented_name(pattern.method.as_str())
            {
                let method = ComposeMethod::from_name(pattern.method.as_str());
                let frame = PatternFrame {
                    surface_id,
                    method,
                    x,
                    y,
                };
                state.set_part(surface, id, frame.clone());
                if surface == shown {
                    state.set(id, frame);
                }
            }
        }
    }
    state
}

#[test]
fn random_motions_mostly_change_their_value() {
    let mut dice = Dice(1);
    let changes = |_: &u32| {
        let rows = random_motion(&mut dice);
        let values: Vec<_> = rows
            .lines()
            .filter_map(|row| row.split(',').nth(2))
            .collect();
        values[0] != values[1]
    };
    let changing = (0..1000).filter(changes).count();
    assert!(changing > 900, "値の変わる動きが少ない: {changing}");
}

#[test]
fn every_edge_a_motion_pushes_out_in_random_shells_is_inside_the_estimate() {
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    let (mut pushed, mut grouped, mut checked) = (0, 0, Checked::default());
    for nth in 0..SHELLS {
        let text = random_shell(&mut dice);
        let scene = Scene::new(&text, SMALL);
        assert_eq!(scene.issues, [], "{text}");
        let middle = [1, 5_000_000].map(|from| dice.between(from, from + 4_999_998));
        let times = [0, middle[0], middle[1], 9_999_999];
        let mut walk = Walk::new(&scene.world, &scene.atlas, 20.0);
        for shown in 0..3 {
            // 原点の右下に何も描かないサーフェスは、計画を組めない。
            let worn: Vec<u32> = (0..3).filter(|_| dice.one_in(2)).collect();
            let binds = BindSet::from_ids(worn.iter().copied());
            let pattern = random_pattern(&mut dice, &scene, shown);
            let plan = plan_of(&scene.world, &scene.atlas, shown, &binds, &pattern);
            let Ok(plan) = plan else {
                continue;
            };
            let short = shortage_in(&scene, &mut walk, &plan, &times, &mut checked);
            assert_eq!(
                short, None,
                "{nth} 個目の surface{shown}・着せ替え {worn:?}・{pattern:?}\n{text}"
            );
            pushed += usize::from(walk.reach(shown).moved != NONE);
            let group = |path: crate::PicturePath| {
                matches!(path.steps.last(), Some(PathStep::Animation(_)))
            };
            grouped += usize::from(plan.pictures().any(group));
        }
    }
    assert!(
        pushed > SHELLS,
        "動きが絵を外へ出すサーフェスが少ない: {pushed}"
    );
    assert!(grouped > SHELLS, "まとまりを描いた計画が少ない: {grouped}");
    // 絵の数が変わる時刻と、止まったときに見えない絵は比べないので、比べた数も確かめる。
    assert!(
        checked.pictures > 20 * SHELLS && checked.edges > 20 * SHELLS,
        "比べた絵と辺が少ない: {checked:?}"
    );
}

/// 乱数で作るシェルの数。
const SHELLS: usize = 100;
