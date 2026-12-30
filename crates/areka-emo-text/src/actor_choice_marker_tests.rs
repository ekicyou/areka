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
use crate::color::{ChoicePaint, Rgb};
use crate::place::{PlaceKey, TextPlace};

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
    underline: Some((100, 110, 120)),
    text: Some((130, 140, 150)),
};
/// 乗っていないアンカー。
const PLAIN: ChoicePaint = ChoicePaint {
    fill: None,
    frame: None,
    underline: None,
    text: None,
};

/// スコープ 0 の文字の場所 1 つ（普通のバルーンか箱）と、そこへ流す台本。
struct Scene {
    rig: Rig,
    place: PlaceKey,
    binding: TextSlotBinding,
    talk: Talk,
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
        Scene::new(script, |rig, binding| {
            rig.runtime.borrow_mut().register_actor_binding(
                ActorKey::from("0"),
                binding,
                &parse_str(DEFINITION, None),
            );
            balloon("0")
        })
    }

    /// [`DEFINITION`] を書いた、普通のバルーンと同じ大きさの箱 a（サーフェス 0）。
    fn boxed(script: &str) -> Scene {
        Scene::new(script, |rig, _| {
            let layout = box_layout(&format!(
                "balloon.a\n{{\nsize,{},{}\n{DEFINITION}}}\nsurface0\n{{\nelement1,balloon,a,0,0\n}}\n",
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
        let memo = rt.surfaces[&self.place].frame_memo.as_ref();
        let residents = &memo.expect("提示した").canvas.residents;
        let segments = residents.iter().flat_map(|r| match &r.content {
            ResidentContent::Choice(line) => line.segments.to_vec(),
            _ => Vec::new(),
        });
        segments.map(|s| s.paint).collect()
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
        underline: SELECTED.frame,
        text: IDLE.text,
        ..Default::default()
    };
    let scripted_idle = ChoicePaint {
        underline: Some(RED),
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
            [IDLE, scripted_idle, SELECTED],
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
        underline: Some(RED),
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
        underline: SELECTED.frame,
        ..first_selected
    };
    let idle = [first_idle, second_idle, PLAIN, IDLE];
    let mut expected = [idle; 6];
    expected[1][0] = first_selected;
    expected[2][1] = second_selected;
    expected[3][2] = SELECTED;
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
        underline: Some(RED),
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
        underline: Some((41, 51, 61)),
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
        underline: SELECTED.frame,
        ..SELECTED
    };
    let idle = ChoicePaint {
        underline: Some(RED),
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

/// アンカーの前と中に 10 項目を全部指定しても、マウスの乗ったアンカーは選択中の定義の値だけで描き、
/// 乗っていないアンカーには印を付けない。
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
        underline: Some(RED),
        ..choice_idle
    };
    assert_eq!(
        [None, Some(0), Some(1)].map(|hover| scene.hovered(hover)),
        [
            [PLAIN, choice_idle],
            [SELECTED, choice_idle],
            [PLAIN, choice_selected],
        ]
    );
}
