//! バルーンの定義と台本の `\f[cursor*]` が、提示の描く結果に届くことの検査。

use areka_parsers::balloon::{BalloonModel, parse_str};
use dola::TimeSpan;
use dola::cue::ActorKey;
use dola::time::testing::ms;

use super::super::lookahead_tests::{ANCHOR, Delivery, Rig, Talk};
use super::super::test_support::{
    balloon, box_layout, box_name, com_world, fake_resolver, render_frame,
};
use super::super::{TextLayerRuntime, TextSlotBinding};
use super::present_frame;
use crate::canvas::ResidentContent;
use crate::color::{ChoicePaint, MarkerPen, Rgb};
use crate::place::{PlaceKey, TextPlace};
use crate::writing::WritingMode;

const IMAGE: (u32, u32) = (300, 100);
const RED: Rgb = (255, 0, 0);

const DEFINITION: &str = "font.color.r,1\nfont.color.g,2\nfont.color.b,3
cursor.brush.color.r,10\ncursor.brush.color.g,20\ncursor.brush.color.b,30
cursor.pen.color.r,40\ncursor.pen.color.g,50\ncursor.pen.color.b,60
cursor.font.color.r,70\ncursor.font.color.g,80\ncursor.font.color.b,90
cursor.notselect.style,underline
cursor.notselect.pen.color.r,100\ncursor.notselect.pen.color.g,110\ncursor.notselect.pen.color.b,120
cursor.notselect.font.color.r,130\ncursor.notselect.font.color.g,140\ncursor.notselect.font.color.b,150
";

/// [`DEFINITION`] から替わる先の定義。どの色も違い、形は選択中と非選択中で入れ替わる。
const NEXT_DEFINITION: &str = "font.color.r,4\nfont.color.g,5\nfont.color.b,6
cursor.style,underline
cursor.pen.color.r,41\ncursor.pen.color.g,51\ncursor.pen.color.b,61
cursor.font.color.r,71\ncursor.font.color.g,81\ncursor.font.color.b,91
cursor.notselect.style,square
cursor.notselect.brush.color.r,11\ncursor.notselect.brush.color.g,21\ncursor.notselect.brush.color.b,31
cursor.notselect.pen.color.r,101\ncursor.notselect.pen.color.g,111\ncursor.notselect.pen.color.b,121
cursor.notselect.font.color.r,131\ncursor.notselect.font.color.g,141\ncursor.notselect.font.color.b,151
";

/// [`DEFINITION`] の選択中の印。
const SELECTED: ChoicePaint = ChoicePaint {
    fill: Some((10, 20, 30)),
    frame: Some((40, 50, 60)),
    underline: None,
    text: Some((70, 80, 90)),
};
/// [`DEFINITION`] の非選択中の印。
const IDLE: ChoicePaint = ChoicePaint {
    fill: None,
    frame: None,
    underline: Some(MarkerPen::Fixed((100, 110, 120))),
    text: Some((130, 140, 150)),
};
/// `anchor.*` の無い定義で、乗っていないアンカー。
const PLAIN: ChoicePaint = ChoicePaint {
    fill: None,
    frame: None,
    underline: Some(MarkerPen::Glyph),
    text: None,
};
/// `anchor.*` の無い [`DEFINITION`] で、乗ったアンカー。
const ANCHOR_SELECTED: ChoicePaint = ChoicePaint {
    underline: Some(MarkerPen::Glyph),
    ..SELECTED
};

/// スコープ 0 の文字の場所 1 つ（普通のバルーンか箱）と、そこへ流す台本。
struct Scene {
    // 送信端を持つ `talk` は、ループを回す `rig` より先に落とす。
    talk: Talk,
    rig: Rig,
    place: PlaceKey,
    binding: TextSlotBinding,
    now: TimeSpan,
}

impl Scene {
    fn new(script: &str, setup: impl FnOnce(&mut Rig, TextSlotBinding) -> PlaceKey) -> Scene {
        let mut rig = Rig::new();
        let (world, window, slot) = com_world();
        rig.world = world;
        let binding = TextSlotBinding::new(slot, window, 1.0, IMAGE, IMAGE);
        let place = setup(&mut rig, binding);
        let talk = rig.play(script, ANCHOR, Delivery::Staged);
        Scene {
            rig,
            place,
            binding,
            talk,
            now: TimeSpan::ZERO,
        }
    }

    /// [`DEFINITION`] の普通のバルーン。
    fn balloon(script: &str) -> Scene {
        Scene::balloon_of(DEFINITION, script)
    }

    fn balloon_of(definition: &str, script: &str) -> Scene {
        Scene::new(script, |rig, binding| {
            rig.runtime.borrow_mut().register_actor_binding(
                ActorKey::from("0"),
                binding,
                &parse_str(definition, None),
            );
            balloon("0")
        })
    }

    /// [`DEFINITION`] を書いた、普通のバルーンと同じ大きさの箱 a（サーフェス 0）。
    fn boxed(script: &str) -> Scene {
        Scene::boxed_of(DEFINITION, script)
    }

    fn boxed_of(definition: &str, script: &str) -> Scene {
        Scene::new(script, |rig, _| {
            let layout = box_layout(&format!(
                "balloon.a\n{{\nsize,{},{}\n{definition}}}\nsurface0\n{{\nelement1,balloon,a,0,0\n}}\n",
                IMAGE.0, IMAGE.1
            ));
            let name = box_name(&layout, 0, "a");
            let mut rt = rig.runtime.borrow_mut();
            rt.set_box_layout(&mut rig.world, layout, fake_resolver(), vec![]);
            PlaceKey {
                actor: ActorKey::from("0"),
                place: TextPlace::Box(name),
            }
        })
    }

    /// 台本を `until` まで流す。
    fn play_until(&mut self, until: TimeSpan) {
        for t in self.talk.times.clone() {
            if self.now <= t && t <= until {
                self.talk.tick(t);
                self.now = t;
            }
        }
        let now = self.talk.at(self.now);
        self.rig.runtime.borrow_mut().advance(now);
    }

    /// 台本を終わりまで流す。
    fn play_out(&mut self) {
        let end = *self.talk.times.last().expect("合図の在る台本");
        self.play_until(end);
    }

    fn with_runtime(&mut self, change: impl FnOnce(&mut TextLayerRuntime)) {
        change(&mut self.rig.runtime.borrow_mut());
    }

    /// 今のマウスの位置のまま提示した描く結果（列の順）。
    fn shoot(&mut self) -> Vec<ChoicePaint> {
        let mut rt = self.rig.runtime.borrow_mut();
        if self.place.place != TextPlace::Balloon {
            let shell = [(self.place.actor.clone(), Some((self.binding, 0)))];
            rt.sync_box_bindings(&mut self.rig.world, &shell);
        }
        present_frame(&mut rt, &mut self.rig.world, self.talk.at(self.now)).expect("提示");
        presented(&rt, &self.place)
    }

    /// マウスを `hover` へ動かして提示した描く結果。
    fn hovered(&mut self, hover: Option<usize>) -> Vec<ChoicePaint> {
        let place = self.place.clone();
        self.with_runtime(|rt| rt.inject_choice_hover_at(&place, hover));
        self.shoot()
    }

    /// 最後に提示した画素。
    fn pixels(&mut self) -> Vec<u8> {
        render_frame(&mut self.rig.world);
        let rt = self.rig.runtime.borrow();
        let surface = rt.surface_at(&self.place).expect("供給面");
        surface.read_back(&self.rig.world).expect("read_back")
    }

    /// 選択肢の列の番号 `ordinal` のクリックを受ける矩形（行ごと）。
    fn hit_rects(&self, ordinal: usize) -> Vec<Area> {
        let rt = self.rig.runtime.borrow();
        let rows = rt.choice_hit_rows_at(&self.place).iter();
        rows.filter(|row| row.ordinal == ordinal)
            .map(|row| {
                let r = row.rect;
                [r.left, r.top, r.right, r.bottom].map(|edge| {
                    assert_eq!(edge.fract(), 0.0, "前提: 画素の境の矩形 {r:?}");
                    edge as u32
                })
            })
            .collect()
    }
}

/// 場所が最後に提示した描く結果（列の順）。
fn presented(rt: &TextLayerRuntime, place: &PlaceKey) -> Vec<ChoicePaint> {
    let memo = rt.surfaces[place].frame_memo.as_ref();
    let residents = &memo.expect("提示した").canvas.residents;
    let segments = residents.iter().flat_map(|r| match &r.content {
        ResidentContent::Choice(line) => line.segments.to_vec(),
        _ => Vec::new(),
    });
    segments.map(|s| s.paint).collect()
}

/// 定義の値が状態ごとに出て、台本の値は後に書いた選択肢の書いた項目だけを替え、アンカーには
/// 効かない。色の語は、選択中と非選択中それぞれの定義の色になる。
#[test]
fn definition_and_script_reach_the_painted_result() {
    let script = concat!(
        r"\0\q[あ,a]",
        r"\f[cursorstyle,underline]\f[cursorfontcolor,default.cursornotselect]",
        r"\f[cursornotselectpencolor,red]\f[cursornotselectfontcolor,default.cursor]\q[い,b]",
        r"\_a[c]う\_a",
    );
    let scripted_selected = ChoicePaint {
        underline: SELECTED.frame.map(MarkerPen::Fixed),
        text: IDLE.text,
        ..Default::default()
    };
    let scripted_idle = ChoicePaint {
        underline: Some(MarkerPen::Fixed(RED)),
        text: SELECTED.text,
        ..Default::default()
    };
    let mut scene = Scene::balloon(script);
    scene.play_out();
    assert_eq!(
        [None, Some(0), Some(1), Some(2)].map(|hover| scene.hovered(hover)),
        [
            [IDLE, scripted_idle, PLAIN],
            [SELECTED, scripted_idle, PLAIN],
            [IDLE, scripted_selected, PLAIN],
            [IDLE, scripted_idle, ANCHOR_SELECTED],
        ]
    );
}

/// 同じ定義の箱と普通のバルーンは、マウスがどこに在っても描く結果と画素が同じになる。箱へ移る前の
/// `\f` も、ほかの `\f` と同じく箱へ写る。
#[test]
fn a_box_paints_the_same_result_as_the_balloon() {
    let script = concat!(
        r"\0\f[cursorfontcolor,default.cursornotselect]\f[cursornotselectpencolor,red]\s[0]",
        r"\q[あ,a]\f[cursorstyle,square+underline]\f[cursormethod,white]",
        r"\f[cursornotselectstyle,default]\f[cursornotselectfontcolor,default.cursor]\q[い,b]",
        r"\_a[c]う\_a\f[default]\q[え,d]",
    );
    let mut on_balloon = Scene::balloon(script);
    let mut in_box = Scene::boxed(script);
    on_balloon.play_out();
    in_box.play_out();

    let (mut results, mut shots) = (Vec::new(), Vec::new());
    for hover in [None, Some(0), Some(1), Some(2), Some(3), None] {
        let expected = on_balloon.hovered(hover);
        assert_eq!(in_box.hovered(hover), expected, "{hover:?}");
        let shot = on_balloon.pixels();
        assert!(in_box.pixels() == shot, "画素: {hover:?}");
        results.push(expected);
        shots.push(shot);
    }
    assert!(shots[0] != shots[1], "マウスで画素が変わる");
    assert!(shots[0] == shots[5], "前の印が残らない");
    let first_idle = ChoicePaint {
        underline: Some(MarkerPen::Fixed(RED)),
        ..IDLE
    };
    let second_idle = ChoicePaint {
        text: SELECTED.text,
        ..first_idle
    };
    let first_selected = ChoicePaint {
        text: IDLE.text,
        ..SELECTED
    };
    let second_selected = ChoicePaint {
        fill: Some((255, 255, 255)),
        underline: SELECTED.frame.map(MarkerPen::Fixed),
        ..first_selected
    };
    let idle = [first_idle, second_idle, PLAIN, IDLE];
    let mut expected = [idle; 6];
    expected[1][0] = first_selected;
    expected[2][1] = second_selected;
    expected[3][2] = ANCHOR_SELECTED;
    expected[4][3] = SELECTED;
    assert_eq!(results, expected);
}

/// 表示中にバルーンが替わると、表示済みの選択肢は台本で指定した項目（語で書いた色は指定したときの色）を
/// 保ち、ほかの項目だけが新しい定義の値になる。替わった後に足した選択肢では、同じ語が新しい定義の色になる。
/// 付け直しでも、毎フレームの再追従でも同じ。
#[test]
fn a_balloon_switch_replaces_only_the_items_the_script_left_alone() {
    for switch in [
        |rt: &mut TextLayerRuntime, binding, next: &BalloonModel| {
            rt.register_actor_binding(ActorKey::from("0"), binding, next);
        },
        |rt: &mut TextLayerRuntime, binding, next: &BalloonModel| {
            assert!(rt.refresh_actor_binding(&ActorKey::from("0"), binding, next));
        },
    ] {
        switched_while_shown(switch);
    }
}

fn switched_while_shown(switch: fn(&mut TextLayerRuntime, TextSlotBinding, &BalloonModel)) {
    let script = concat!(
        r"\0\q[あ,a]",
        r"\f[cursorfontcolor,default.cursornotselect]\f[cursornotselectfontcolor,default.cursor]",
        r"\f[cursornotselectpencolor,red]\q[い,b]\_w[1000]\q[う,c]",
    );
    let mut scene = Scene::balloon(script);
    scene.play_until(ms(500));
    let word_idle = ChoicePaint {
        underline: Some(MarkerPen::Fixed(RED)),
        text: SELECTED.text,
        ..IDLE
    };
    let word_selected = ChoicePaint {
        text: IDLE.text,
        ..SELECTED
    };
    assert_eq!(scene.hovered(Some(1)), [IDLE, word_selected]);
    assert_eq!(scene.hovered(None), [IDLE, word_idle]);

    let binding = scene.binding;
    let next = parse_str(NEXT_DEFINITION, None);
    scene.with_runtime(|rt| switch(rt, binding, &next));
    let next_selected = ChoicePaint {
        fill: None,
        frame: None,
        underline: Some(MarkerPen::Fixed((41, 51, 61))),
        text: Some((71, 81, 91)),
    };
    let next_idle = ChoicePaint {
        fill: Some((11, 21, 31)),
        frame: Some((101, 111, 121)),
        underline: None,
        text: Some((131, 141, 151)),
    };
    let kept_idle = ChoicePaint {
        frame: Some(RED),
        text: SELECTED.text,
        ..next_idle
    };
    let kept_selected = ChoicePaint {
        text: IDLE.text,
        ..next_selected
    };
    assert_eq!(scene.shoot(), [next_idle, kept_idle]);

    scene.play_out();
    let added_idle = ChoicePaint {
        text: next_selected.text,
        ..kept_idle
    };
    let added_selected = ChoicePaint {
        text: next_idle.text,
        ..next_selected
    };
    assert_eq!(
        [None, Some(0), Some(1), Some(2)].map(|hover| scene.hovered(hover)),
        [
            [next_idle, kept_idle, added_idle],
            [next_selected, kept_idle, added_idle],
            [next_idle, kept_selected, added_idle],
            [next_idle, kept_idle, added_selected],
        ]
    );
}

/// 押した後もトークが終わった後も、済んだ選択肢はマウスが乗ったままでも乗せ直しても非選択中の印になる。
/// 台本の指定も非選択中の側を使う。
#[test]
fn a_finished_choice_is_painted_as_not_selected_under_the_mouse() {
    let script = r"\0\f[cursorstyle,underline]\f[cursornotselectpencolor,red]\q[あ,a]";
    let selected = ChoicePaint {
        fill: None,
        frame: None,
        underline: SELECTED.frame.map(MarkerPen::Fixed),
        ..SELECTED
    };
    let idle = ChoicePaint {
        underline: Some(MarkerPen::Fixed(RED)),
        ..IDLE
    };
    for (how, finish) in [
        ("押した後", press as fn(&mut TextLayerRuntime)),
        ("トークの終わり", TextLayerRuntime::end_talk_choice_wait),
    ] {
        let mut scene = Scene::balloon(script);
        scene.play_out();
        assert_eq!(scene.hovered(Some(0)), [selected], "{how}の前");
        scene.with_runtime(finish);
        assert_eq!(scene.shoot(), [idle], "{how}・乗ったまま");
        assert_eq!(scene.hovered(Some(0)), [idle], "{how}・乗せ直し");
    }
}

fn press(rt: &mut TextLayerRuntime) {
    rt.note_choice_wait_began();
    rt.settle_choices_at(&balloon("0"));
}

/// アンカーの前と中に選択肢の 10 項目を全部指定しても、マウスの乗ったアンカーは選択中の定義の値だけで描き、
/// 乗っていないアンカーは字の色の下線だけになる。
#[test]
fn a_hovered_anchor_ignores_every_script_override() {
    let overrides = concat!(
        r"\f[cursorstyle,square+underline]\f[cursorbrushcolor,red]\f[cursorfontcolor,red]",
        r"\f[cursorpencolor,red]\f[cursormethod,white]",
        r"\f[cursornotselectstyle,square]\f[cursornotselectbrushcolor,red]",
        r"\f[cursornotselectfontcolor,red]\f[cursornotselectpencolor,red]",
        r"\f[cursornotselectmethod,black]",
    );
    let script = format!(r"\0{overrides}\_a[a]あ{overrides}い\_a\q[う,b]");
    let mut scene = Scene::balloon(&script);
    scene.play_out();
    let choice_idle = ChoicePaint {
        fill: Some((0, 0, 0)),
        frame: Some(RED),
        underline: None,
        text: Some(RED),
    };
    let choice_selected = ChoicePaint {
        fill: Some((255, 255, 255)),
        underline: Some(MarkerPen::Fixed(RED)),
        ..choice_idle
    };
    assert_eq!(
        [None, Some(0), Some(1)].map(|hover| scene.hovered(hover)),
        [
            [PLAIN, choice_idle],
            [ANCHOR_SELECTED, choice_idle],
            [PLAIN, choice_selected],
        ]
    );
}

/// 左・上・右・下（右と下は含まない）。
type Area = [u32; 4];

const MODES: [(WritingMode, &str); 3] = [
    (WritingMode::HorizontalTb, "horizontal_tb"),
    (WritingMode::VerticalRl, "vertical_rl"),
    (WritingMode::VerticalLr, "vertical_lr"),
];

/// 形状の名前と、矩形・下線の有無。
const SHAPES: [(&str, bool, bool); 4] = [
    ("square", true, false),
    ("underline", false, true),
    ("square+underline", true, true),
    ("none", false, false),
];

const FONT: Rgb = (1, 2, 3);

/// [`DEFINITION`] の色のまま、書字方向と 2 つの状態の形状を替えた定義。
fn shaped(mode: &str, selected: &str, idle: &str) -> String {
    let colors = DEFINITION.replace("style,underline", &format!("style,{idle}"));
    format!(
        "{colors}writing_mode,{mode}\nfont.height,20\ncursor.style,{selected}
cursor.notselect.brush.color.r,160\ncursor.notselect.brush.color.g,170\ncursor.notselect.brush.color.b,180
"
    )
}

/// [`shaped`] の定義で、形状に在る物だけを描く（選択中, 非選択中）の印。
fn shaped_paints((_, rect, line): (&str, bool, bool)) -> (ChoicePaint, ChoicePaint) {
    let paint = |fill, pen, text| ChoicePaint {
        fill: rect.then_some(fill),
        frame: rect.then_some(pen),
        underline: line.then_some(MarkerPen::Fixed(pen)),
        text: Some(text),
    };
    (
        paint((10, 20, 30), (40, 50, 60), (70, 80, 90)),
        paint((160, 170, 180), (100, 110, 120), (130, 140, 150)),
    )
}

/// 印の無い同じ字の面から取った、字の濃さと作者の下線の濃さ。
struct Ground {
    glyphs: Vec<u8>,
    line: Vec<u8>,
}

impl Ground {
    /// `rects` は `text` の行ごとの範囲。下線はその下側（縦書きは左側）の半分に、端から端まで在る。
    fn new((mode, name): (WritingMode, &str), text: &str, rects: &[Area]) -> Ground {
        let alphas = |tag: &str| -> Vec<u8> {
            let definition = shaped(name, "none", "none");
            let mut scene = Scene::balloon_of(&definition, &format!(r"\0{tag}{text}"));
            scene.play_out();
            scene.shoot();
            let shot = scene.pixels();
            shot.as_chunks::<4>().0.iter().map(|px| px[3]).collect()
        };
        let glyphs = alphas("");
        let mut line = alphas(r"\f[underline,1]");
        for (lined, glyph) in line.iter_mut().zip(&glyphs) {
            if lined == glyph {
                *lined = 0;
            }
        }
        let solid = |x: u32, y: u32| line[(y * IMAGE.0 + x) as usize] == 255;
        for &[l, t, r, b] in rects {
            let through = match mode {
                WritingMode::HorizontalTb => {
                    (l..r).all(|x| ((t + b) / 2..b).any(|y| solid(x, y)))
                        && !(l..r).any(|x| (t..(t + b) / 2).any(|y| solid(x, y)))
                }
                _ => {
                    (t..b).all(|y| (l..(l + r) / 2).any(|x| solid(x, y)))
                        && !(t..b).any(|y| ((l + r) / 2..r).any(|x| solid(x, y)))
                }
            };
            assert!(through, "前提: {name} {:?} の下線の側", [l, t, r, b]);
        }
        Ground { glyphs, line }
    }

    /// 面の全部の画素が、`markers`（行ごとの矩形と印・後ろが上）から決まる色かを確かめる。
    /// `underlined` は作者の下線の在る範囲。字の縁の画素だけは、在ることだけを見る。
    fn assert_painted(
        &self,
        what: &str,
        pixels: &[u8],
        markers: &[(&[Area], ChoicePaint)],
        underlined: &[Area],
    ) {
        let inside = |[l, t, r, b]: Area, x: u32, y: u32| l <= x && x < r && t <= y && y < b;
        assert_eq!(pixels.len(), (IMAGE.0 * IMAGE.1 * 4) as usize, "面の寸");
        for (at, got) in pixels.as_chunks::<4>().0.iter().enumerate() {
            let (x, y) = (at as u32 % IMAGE.0, at as u32 / IMAGE.0);
            let (mut below, mut text, mut pen) = (None, FONT, None);
            for (areas, paint) in markers {
                for &[l, t, r, b] in areas.iter().filter(|a| inside(**a, x, y)) {
                    let edge = x == l || x + 1 == r || y == t || y + 1 == b;
                    below = paint.frame.filter(|_| edge).or(paint.fill).or(below);
                    text = paint.text.unwrap_or(text);
                    pen = paint.underline.or(pen);
                }
            }
            if underlined.iter().any(|a| inside(*a, x, y)) {
                pen = pen.or(Some(MarkerPen::Glyph));
            }
            let pen = pen.map(|pen| match pen {
                MarkerPen::Fixed(color) => color,
                MarkerPen::Glyph => text,
            });
            let (over, cover) = match (self.line[at], pen, self.glyphs[at]) {
                (line @ 1.., Some(pen), _) => (pen, line),
                (_, _, glyph) => (text, glyph),
            };
            if cover == self.glyphs[at] && (1..255).contains(&cover) {
                assert_ne!(got[3], 0, "{what}: ({x}, {y}) 字の縁");
                continue;
            }
            let bgra = |(r, g, b): Rgb| [b, g, r, 255].map(f32::from);
            let (over, below) = (bgra(over), below.map_or([0.0; 4], bgra));
            let cover = f32::from(cover) / 255.0;
            // 半分だけ掛かる線の縁は、重ねの丸めの分だけ許す。
            let slack = if cover.fract() == 0.0 { 0.0 } else { 1.5 };
            for ((over, below), got) in over.iter().zip(below).zip(got) {
                let want = over * cover + below * (1.0 - cover);
                assert!(
                    (want - f32::from(*got)).abs() <= slack,
                    "{what}: ({x}, {y}) の BGRA の {got} が {want} でない"
                );
            }
        }
    }
}

/// 4 つの形状が、選択中と非選択中のどちらでも、クリックを受ける矩形の塗りと内側 1 画素の枠・
/// 作者の下線と同じ所の下線だけを自分の色で描く。形状に無い物と、印の外には何も描かない。箱でも同じ。
#[test]
fn every_shape_paints_exactly_its_parts_in_both_states_and_every_direction() {
    let script = r"\0\s[0]・\q[・・,a]・\q[・,b]・";
    for mode in MODES {
        let areas = match mode.0 {
            WritingMode::HorizontalTb => [[20, 0, 60, 20], [80, 0, 100, 20]],
            WritingMode::VerticalRl => [[280, 20, 300, 60], [280, 80, 300, 100]],
            WritingMode::VerticalLr => [[0, 20, 20, 60], [0, 80, 20, 100]],
        };
        let ground = Ground::new(mode, "・・・・・・", &areas);
        for shape in SHAPES {
            let definition = shaped(mode.1, shape.0, shape.0);
            let mut scenes = vec![("普通のバルーン", Scene::balloon_of(&definition, script))];
            if shape.0 == "square+underline" {
                scenes.push(("箱", Scene::boxed_of(&definition, script)));
            }
            let (selected, idle) = shaped_paints(shape);
            for (place, mut scene) in scenes {
                scene.play_out();
                for (hover, paints) in [
                    (None, [idle, idle]),
                    (Some(0), [selected, idle]),
                    (Some(1), [idle, selected]),
                ] {
                    scene.hovered(hover);
                    let what = format!("{place} {} {} {hover:?}", mode.1, shape.0);
                    let rects = [0, 1].map(|ordinal| scene.hit_rects(ordinal));
                    assert_eq!(rects, areas.map(|area| vec![area]), "{what}: 当たり");
                    let markers = [(&rects[0][..], paints[0]), (&rects[1][..], paints[1])];
                    ground.assert_painted(&what, &scene.pixels(), &markers, &[]);
                }
            }
        }
    }
}

/// 折り返した選択肢は、どちらの行にも、閉じた枠と塗りと下線を描く。
#[test]
fn a_wrapped_choice_is_marked_on_each_row() {
    let shape = SHAPES[2];
    let (selected, idle) = shaped_paints(shape);
    for mode in MODES {
        let fits = match mode.0 {
            WritingMode::HorizontalTb => IMAGE.0,
            _ => IMAGE.1,
        } / 20;
        let label = "・".repeat(fits as usize);
        let script = format!(r"\0・\q[{label},a]");
        let mut scene = Scene::balloon_of(&shaped(mode.1, shape.0, shape.0), &script);
        scene.play_out();
        scene.shoot();
        let rects = scene.hit_rects(0);
        assert_eq!(rects.len(), 2, "前提: {} 2 行に折り返す {rects:?}", mode.1);
        let ground = Ground::new(mode, &format!("・{label}"), &rects);
        for (hover, paint) in [(None, idle), (Some(0), selected)] {
            scene.hovered(hover);
            let what = format!("{} {hover:?}", mode.1);
            ground.assert_painted(&what, &scene.pixels(), &[(&rects, paint)], &[]);
        }
    }
}

/// アンカーが選択肢を包むと、選択肢の塗り・枠・下線・文字の色がアンカーの印の上に載る。選択肢の印に
/// 無い物は、下のアンカーの印がそのまま見える。下線はどの字にも 1 本で、印の線の色が勝つ。
#[test]
fn a_choice_inside_an_anchor_is_painted_on_top() {
    let script = r"\0\_a[x]・\q[・・,a]・\_a";
    let anchor_shape = SHAPES[2];
    for mode in MODES {
        for choice_shape in SHAPES {
            let definition = shaped(mode.1, anchor_shape.0, choice_shape.0);
            let mut scene = Scene::balloon_of(&definition, script);
            scene.play_out();
            scene.shoot();
            let (anchor, choice) = (scene.hit_rects(0), scene.hit_rects(1));
            assert_eq!((anchor.len(), choice.len()), (1, 1), "前提: 1 行ずつ");
            let ground = Ground::new(mode, "・・・・", &anchor);
            let selected = shaped_paints(anchor_shape).0;
            let idle = shaped_paints(choice_shape).1;
            for (hover, paints) in [
                (None, [PLAIN, idle]),
                (Some(0), [selected, idle]),
                (Some(1), [PLAIN, selected]),
            ] {
                scene.hovered(hover);
                let what = format!("{} 中は {} {hover:?}", mode.1, choice_shape.0);
                let markers = [(&anchor[..], paints[0]), (&choice[..], paints[1])];
                ground.assert_painted(&what, &scene.pixels(), &markers, &[]);
            }
        }
    }
}

/// 作者の下線の在る選択肢では、印の下線が在る間だけ線の色の 1 本になり、印の外の下線は残る。
#[test]
fn a_marker_underline_replaces_the_authored_one_only_inside_the_choice() {
    let script = r"\0\f[underline,1]・\q[・・,a]・";
    for mode in MODES {
        let definition = shaped(mode.1, "square", "underline");
        let mut scene = Scene::balloon_of(&definition, script);
        scene.play_out();
        scene.shoot();
        let choice = scene.hit_rects(0);
        let row = match (mode.0, choice[0]) {
            (WritingMode::HorizontalTb, [l, t, r, b]) => [l - 20, t, r + 20, b],
            (_, [l, t, r, b]) => [l, t - 20, r, b + 20],
        };
        let ground = Ground::new(mode, "・・・・", &[row]);
        let (selected, idle) = (shaped_paints(SHAPES[0]).0, shaped_paints(SHAPES[1]).1);
        for (hover, paint) in [(None, idle), (Some(0), selected)] {
            scene.hovered(hover);
            let what = format!("{} {hover:?}", mode.1);
            ground.assert_painted(&what, &scene.pixels(), &[(&choice, paint)], &[row]);
        }
    }
}

#[path = "actor_anchor_marker_tests.rs"]
mod anchor_marker_tests;

#[path = "actor_anchor_marker_pixels_tests.rs"]
mod anchor_marker_pixels_tests;
