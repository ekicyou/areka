//! バルーンの定義と台本の `\f[cursor*]` が、提示の描く結果に届くことの検査。

use areka_parsers::balloon::parse_str;
use dola::cue::ActorKey;

use super::super::TextSlotBinding;
use super::super::lookahead_tests::{ANCHOR, Delivery, Rig};
use super::super::test_support::{balloon, com_world};
use super::present_frame;
use crate::canvas::ResidentContent;
use crate::color::{ChoicePaint, Rgb};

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

/// スコープ 0 の普通のバルーンに台本を出し終えて、マウスの位置ごとに提示した描く結果（列の順）。
fn painted(script: &str, hovers: &[Option<usize>]) -> Vec<Vec<ChoicePaint>> {
    let mut rig = Rig::new();
    let (world, window, slot) = com_world();
    rig.world = world;
    let actor = ActorKey::from("0");
    rig.runtime.borrow_mut().register_actor_binding(
        actor.clone(),
        TextSlotBinding::new(slot, window, 1.0, IMAGE, IMAGE),
        &parse_str(DEFINITION, None),
    );
    let mut talk = rig.play(script, ANCHOR, Delivery::Staged);
    for t in talk.times.clone() {
        talk.tick(t);
    }
    let end = talk.at(*talk.times.last().expect("合図の在る台本"));
    let mut rt = rig.runtime.borrow_mut();
    rt.advance(end);
    let mut shoot = |hover: &Option<usize>| {
        rt.inject_choice_hover(&actor, *hover);
        present_frame(&mut rt, &mut rig.world, end).expect("提示");
        let memo = rt.surfaces[&balloon("0")].frame_memo.as_ref();
        let residents = &memo.expect("提示した").canvas.residents;
        let segments = residents.iter().flat_map(|r| match &r.content {
            ResidentContent::Choice(line) => line.segments.to_vec(),
            _ => Vec::new(),
        });
        segments.map(|s| s.paint).collect()
    };
    hovers.iter().map(&mut shoot).collect()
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
    let selected = ChoicePaint {
        fill: Some((10, 20, 30)),
        frame: Some((40, 50, 60)),
        underline: None,
        text: Some((70, 80, 90)),
    };
    let idle = ChoicePaint {
        underline: Some((100, 110, 120)),
        text: Some((130, 140, 150)),
        ..Default::default()
    };
    let scripted_selected = ChoicePaint {
        underline: selected.frame,
        text: idle.text,
        ..Default::default()
    };
    let scripted_idle = ChoicePaint {
        underline: Some(RED),
        text: selected.text,
        ..Default::default()
    };
    let plain = ChoicePaint::default();
    assert_eq!(
        painted(script, &[None, Some(0), Some(1), Some(2)]),
        [
            [idle, scripted_idle, plain],
            [selected, scripted_idle, plain],
            [idle, scripted_selected, plain],
            [idle, scripted_idle, selected],
        ]
    );
}
