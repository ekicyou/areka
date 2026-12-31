//! キーフレームのブレスと、サーフェスのブレスの参照・名前の行の転記（`ShellText::keyframes`）の単体テスト。

use crate::shell::{
    AnimationRowKind, KeyframeBlock, KeyframeRow, KeyframeText, OptionWord, ShellIssue, ShellText,
    parse_all,
};

/// ブレスごとの、見出しの行と本体の行の（番号・原文）。
type Rows = Vec<(usize, String)>;

fn braces(input: &str) -> Vec<Rows> {
    parse_all(input)
        .keyframes
        .braces
        .iter()
        .map(|brace| {
            std::iter::once(&brace.head)
                .chain(&brace.rows)
                .map(|row| (row.line, row.text.to_string()))
                .collect()
        })
        .collect()
}

fn rows(rows: &[(usize, &str)]) -> Rows {
    rows.iter()
        .map(|&(line, text)| (line, text.to_string()))
        .collect()
}

#[test]
fn every_keyframe_heading_is_transcribed_in_written_order() {
    let input = "\
keyframe.hop1
{
target,offset-y
// コメント

  frame,0%,a, b.png\t
}
Keyframe.x
{
time,1s
}
surface0
{
element0,overlay,surface0.png,0,0
}
keyframe
{
time,2s
}
keyframe,hop1
{
}
KEYFRAME , hop2
{
}
sakura.tooltips
{
Head,説明
}
";
    assert_eq!(
        braces(input),
        [
            rows(&[
                (1, "keyframe.hop1"),
                (3, "target,offset-y"),
                (6, "frame,0%,a, b.png"),
            ]),
            rows(&[(8, "Keyframe.x"), (10, "time,1s")]),
            rows(&[(16, "keyframe"), (18, "time,2s")]),
            rows(&[(20, "keyframe,hop1")]),
            rows(&[(23, "KEYFRAME , hop2")]),
        ]
    );
    assert_eq!(parse_all(input).tooltip_braces[0].lines, ["Head,説明"]);
}

#[test]
fn rows_carry_the_shortened_heading_and_keep_the_full_text() {
    let long = format!("keyframe.{}", "あ".repeat(80));
    let text = parse_all(&format!("{long}\n{{\ntime,1s\n}}\n"));
    let brace = &text.keyframes.braces[0];
    let short = format!("keyframe.{}…", "あ".repeat(55));
    assert_eq!(&*brace.head.heading, short);
    assert_eq!(&*brace.rows[0].heading, short);
    assert_eq!(&*brace.head.text, long);
}

#[test]
fn a_brace_closed_by_the_next_heading_is_transcribed_and_an_unclosed_one_is_not() {
    assert_eq!(
        braces("keyframe.a\n{\ntime,1s\nkeyframe.b\n{\ntime,2s\n}\nkeyframe.c\n{\ntime,3s\n"),
        [
            rows(&[(1, "keyframe.a"), (3, "time,1s")]),
            rows(&[(4, "keyframe.b"), (6, "time,2s")]),
        ]
    );
}

#[test]
fn similar_headings_are_not_transcribed() {
    for heading in ["keyframes", "keyframe-hop1", "surface0,keyframe.hop1"] {
        assert!(braces(&format!("{heading}\n{{\ntime,1s\n}}\n")).is_empty());
    }
}

#[test]
fn keyframe_braces_leave_every_other_result_unchanged() {
    const OTHERS: [&str; 4] = [
        "surface0\n{\nelement0,overlay,surface0.png,0,0\nelement1,blend-x,a.png,0,0\n\
         collision0,10,20,30,40,Head\nanimation0.interval,always\n\
         animation0.pattern0,overlay,100,50,0,0\n}\n",
        "surface.append0\n{\nelement2,overlay,b.png,1,2\n}\n",
        "sakura.cursor\n{\nmouseup0,Head,system:hand\n}\n",
        "sakura.tooltips\n{\nHead,説明\n}\n",
    ];
    let plain = parse_all(&OTHERS.concat());
    assert_eq!(plain.keyframes, KeyframeText::default());
    for heading in ["keyframe.hop1", "Keyframe.x", "keyframe", "keyframe,hop1"] {
        let brace = format!("{heading}\n{{\ntarget,alpha\nelement0,overlay,c.png,0,0\n}}\n");
        let mixed = parse_all(&(brace.clone() + &OTHERS.join(&brace)));
        assert_eq!(mixed.keyframes.braces.len(), OTHERS.len(), "{heading}");
        assert_eq!(
            ShellText {
                keyframes: KeyframeText::default(),
                ..mixed
            },
            plain,
            "{heading}"
        );
    }
}

/// `--名前 値 値` を ` | ` でつないだ綴り。
fn spell(words: &[OptionWord]) -> String {
    let spell = |word: &OptionWord| {
        [std::slice::from_ref(&word.name), &word.values[..]]
            .concat()
            .join(" ")
    };
    words.iter().map(spell).collect::<Vec<_>>().join(" | ")
}

/// ブレス 1 つの行を、行の番号つきの 1 行ずつの綴りにする（element・サーフェス自身・アニメーションの順）。
fn block(block: &KeyframeBlock) -> Vec<String> {
    let elements = block.elements.iter().map(|e| {
        let words = spell(&e.words);
        format!(
            "{}: {}#{} {} {words}",
            e.row.line, e.number, e.nth, e.method
        )
    });
    let own = block
        .own
        .iter()
        .map(|(words, row)| format!("{}: {}", row.line, spell(words)));
    let animations = block.animations.iter().map(|a| {
        let kind = match &a.kind {
            AnimationRowKind::Name(name) => format!("name={name}"),
            AnimationRowKind::Keyframe(words) => spell(words),
        };
        format!("{}: a{} {kind}", a.row.line, a.animation)
    });
    elements.chain(own).chain(animations).collect()
}

/// 本体だけを渡し、`surface0` のブレスの転記を綴りで返す（本体の 1 行目が行 3）。
fn surface(body: &str) -> Vec<String> {
    let text = parse_all(&format!("surface0\n{{\n{body}}}\n")).keyframes;
    text.surfaces.get(&0).map(block).unwrap_or_default()
}

fn lines(rows: &[std::sync::Arc<KeyframeRow>]) -> Rows {
    rows.iter()
        .map(|row| (row.line, row.text.to_string()))
        .collect()
}

#[test]
fn element_rows_keep_written_order_and_count_every_image_row_of_the_number() {
    assert_eq!(
        surface(
            "\
element2,overlay,a.png,0,0,--name,腕
element1,overlay,b.png,0,0
element1,blend-multiply,c.png,0,0,--alpha,50
element1,add,d.png,0,0,--name,数えない
element1,balloon,箱,0,0
elementX,overlay,e.png,0,0,--name,番号なし
element2,blend-add,f.png,0,0,--time,1s
element1,base,g.png,0,0,--name,体
element2,blend-screen,h.png,0,0,--keyframe,hop1
"
        ),
        [
            "3: 2#0 overlay --name 腕",
            "10: 1#2 base --name 体",
            "11: 2#2 blend-screen --keyframe hop1",
        ]
    );
}

#[test]
fn element_rows_hold_only_the_keyframe_options() {
    assert_eq!(
        surface(
            "\
element0,overlay,a.png,0,0,--foo,1,--Keyframe,A,B,--alpha,128,--delay,1s,--easing,ease
element1,overlay,b.png,0,0,--transform-origin,50%,0,--keyframe,--keyframe,,C
element2,overlay,c.png,0,0,--foo,[x,--name,a]
"
        ),
        [
            "3: 0#0 overlay --Keyframe A B | --delay 1s | --easing ease",
            "4: 1#0 overlay --transform-origin 50% 0 | --keyframe | --keyframe  C",
            "5: 2#0 overlay --name a]",
        ]
    );
}

#[test]
fn an_option_in_the_coordinate_fields_is_marked_and_not_read() {
    let input = "\
surface0
{
element0,overlay,a.png,--keyframe,hop
element0,overlay,a.png,10,--Name,腕
element0,overlay,a.png,--transform-origin,1,2,--keyframe,hop
element0,overlay,a.png,--time,1s
element0,overlay,--name,10,20
element0,overlay,a.png,0,0,--name,足
element1,balloon,箱,--name,a
element1,balloon,箱,10,--keyframe,hop
element1,balloon,箱,10,--delay,1s
}
";
    let text = parse_all(input).keyframes;
    let found = &text.surfaces[&0].elements;
    let marks: Vec<_> = found.iter().map(|e| (e.nth, e.in_coordinates)).collect();
    assert_eq!(marks, [(0, true), (1, true), (2, true), (5, false)]);
    let words: Vec<_> = found.iter().map(|e| spell(&e.words)).collect();
    assert_eq!(words, ["", "", "--keyframe hop", "--name 足"]);
    let balloons = lines(&text.balloon_rows).into_iter().map(|(line, _)| line);
    assert_eq!(balloons.collect::<Vec<_>>(), [9, 10]);
}

#[test]
fn surface_and_animation_rows_take_the_same_shape_as_element_rows() {
    assert_eq!(
        surface(
            "\
keyframe,hop1,swing,--delay,200ms,--keyframe,B,--clipping,1
animation10.keyframe,A,--foo,--transform-origin,0,0
animation10.name,帽子,余り
keyframe
animation3.name
animation3.name,
animation10.keyframe,[C,--time,1s]
keyframe,[C,--time,1s]
"
        ),
        [
            "3: --keyframe hop1 swing | --delay 200ms | --keyframe B | --clipping 1",
            "6: --keyframe",
            "10: --keyframe [C | --time 1s]",
            "4: a10 --keyframe A | --foo | --transform-origin 0 0",
            "5: a10 name=帽子",
            "7: a3 name=",
            "8: a3 name=",
            "9: a10 --keyframe [C | --time 1s]",
        ]
    );
}

#[test]
fn balloon_and_miscased_rows_go_to_their_own_lists() {
    let input = "\
surface0
{
element0,balloon,箱,0,0,--name,a
element1,balloon,箱,0,0
element1,balloon,箱,0,0,--time,1s
elementX,balloon,箱,0,0,--name,a
Keyframe,hop1
animation10.Keyframe,hop1
Animation10.keyframe,hop1
animation10.Name,帽子
Animation10.name,帽子
animationX.Keyframe,hop1
keyframes,hop1
}
surface.append0
{
element0,balloon,箱,0,0,--FOO,[x,--KEYFRAME,a]
KEYFRAME, hop1
}
sakura.surface.alias
{
Keyframe,[0]
}
";
    let text = parse_all(input).keyframes;
    assert_eq!(
        lines(&text.balloon_rows),
        rows(&[
            (3, "element0,balloon,箱,0,0,--name,a"),
            (17, "element0,balloon,箱,0,0,--FOO,[x,--KEYFRAME,a]"),
        ])
    );
    assert_eq!(
        lines(&text.miscased_rows),
        rows(&[
            (7, "Keyframe,hop1"),
            (8, "animation10.Keyframe,hop1"),
            (9, "Animation10.keyframe,hop1"),
            (18, "KEYFRAME, hop1"),
        ])
    );
    assert_eq!(&*text.miscased_rows[3].heading, "surface.append0");
    assert!(text.surfaces.is_empty() && text.appends.is_empty());
}

#[test]
fn blocks_are_keyed_by_the_position_in_the_shell() {
    let input = "\
surfaceX
{
keyframe,落とす
Keyframe,落とす
element0,balloon,箱,0,0,--name,落とす
}
surface0
{
element0,overlay,a.png,0,0
}
surface.append0-9
{
keyframe,追記
}
surface.alias
{
keyframe,[0]
}
surface1,2
{
keyframe,本体
}
descript
{
keyframe,落とす
}
";
    let all = parse_all(input);
    let text = &all.keyframes;
    assert_eq!((all.shell.surfaces.len(), all.shell.appends.len()), (2, 1));
    let spelled = |blocks: &std::collections::BTreeMap<usize, KeyframeBlock>| -> Vec<_> {
        blocks.iter().map(|(&at, b)| (at, block(b))).collect()
    };
    assert_eq!(
        spelled(&text.surfaces),
        [(1, vec!["21: --keyframe 本体".to_string()])]
    );
    assert_eq!(
        spelled(&text.appends),
        [(0, vec!["13: --keyframe 追記".to_string()])]
    );
    assert_eq!(&*text.surfaces[&1].own[0].1.heading, "surface1,2");
    assert_eq!(&*text.surfaces[&1].own[0].1.text, "keyframe,本体");
    assert!(text.miscased_rows.is_empty() && text.balloon_rows.is_empty());
}

#[test]
fn an_unreadable_animation_number_is_left_to_the_existing_record() {
    let all = parse_all("surface0\n{\nanimationX.keyframe,A\nanimationX.name,B\n}\n");
    assert_eq!(all.keyframes, KeyframeText::default());
    let unreadable = |text: &str| ShellIssue::UnreadableNumber {
        heading: "surface0".into(),
        text: text.into(),
    };
    assert_eq!(
        all.issues,
        [
            unreadable("animationX.keyframe"),
            unreadable("animationX.name")
        ]
    );
}

#[test]
fn animation_name_and_keyframe_rows_do_not_count_as_a_format() {
    for lines in [
        "0interval,always\n0pattern0,100,5,overlay,0,0\n",
        "animation0.interval,always\nanimation0.pattern0,overlay,100,50,0,0\n",
        "",
    ] {
        for version in [
            "",
            "descript\n{\nversion,0\n}\n",
            "descript\n{\nversion,1\n}\n",
        ] {
            let read =
                |added: &str| parse_all(&format!("{version}surface0\n{{\n{lines}{added}}}\n"));
            let (plain, added) = (
                read(""),
                read("animation0.name,帽子\nanimation0.keyframe,A\n"),
            );
            assert_eq!(added.keyframes.surfaces[&0].animations.len(), 2);
            assert_eq!(
                (added.shell, added.issues),
                (plain.shell, plain.issues),
                "{version}{lines}"
            );
        }
    }
}

#[test]
fn a_miscased_animation_row_with_an_overflowing_number_is_listed_once() {
    let all = parse_all(
        "\
surface0
{
Animation99999999999.keyframe,hop1
ANIMATION99999999999.KEYFRAME,hop1
animation99999999999.keyframe,hop1
animation99999999999.Keyframe,hop1
animation99999999999.Name,帽子
Animation99999999999.name,帽子
Animation.keyframe,hop1
AnimationX.keyframe,hop1
}
",
    );
    assert_eq!(
        lines(&all.keyframes.miscased_rows),
        rows(&[
            (3, "Animation99999999999.keyframe,hop1"),
            (4, "ANIMATION99999999999.KEYFRAME,hop1"),
        ])
    );
    assert!(all.keyframes.surfaces.is_empty());
    let unreadable = |text: &str| ShellIssue::UnreadableNumber {
        heading: "surface0".into(),
        text: text.into(),
    };
    assert_eq!(
        all.issues,
        [
            unreadable("animation99999999999.keyframe"),
            unreadable("animation99999999999.Keyframe"),
            unreadable("animation99999999999.Name"),
        ]
    );
}

const DROPS: &str = "\
element2,overlay,a.png,0,0,--name,2の0
element1,overlay,b.png,0,0,--name,1の0
element1,overlay,c.png,0,0
element2,overlay,d.png,0,0,--name,2の1
element1,overlay,e.png,0,0,--name,1の2
element1,blend-add-glow,f.png,0,0,--name,1の3
keyframe,A
animation1.keyframe,A
";

#[test]
fn dropping_an_element_row_closes_up_the_later_rows_of_the_same_number_only() {
    let rest = ["9: --keyframe A", "10: a1 --keyframe A"];
    type Case<'a> = (&'a [(u32, u32)], &'a [&'a str]);
    let cases: [Case<'_>; 6] = [
        (
            &[(1, 0)],
            &[
                "3: 2#0 overlay --name 2の0",
                "6: 2#1 overlay --name 2の1",
                "7: 1#1 overlay --name 1の2",
                "8: 1#2 blend-add-glow --name 1の3",
            ],
        ),
        // オプションが無く、転記に載っていない行。
        (
            &[(1, 1)],
            &[
                "3: 2#0 overlay --name 2の0",
                "4: 1#0 overlay --name 1の0",
                "6: 2#1 overlay --name 2の1",
                "7: 1#1 overlay --name 1の2",
                "8: 1#2 blend-add-glow --name 1の3",
            ],
        ),
        (
            &[(1, 3)],
            &[
                "3: 2#0 overlay --name 2の0",
                "4: 1#0 overlay --name 1の0",
                "6: 2#1 overlay --name 2の1",
                "7: 1#2 overlay --name 1の2",
            ],
        ),
        (
            &[(1, 0), (1, 1)],
            &[
                "3: 2#0 overlay --name 2の0",
                "6: 2#1 overlay --name 2の1",
                "8: 1#1 blend-add-glow --name 1の3",
            ],
        ),
        (
            &[(1, 0), (1, 0), (2, 0)],
            &[
                "6: 2#0 overlay --name 2の1",
                "7: 1#0 overlay --name 1の2",
                "8: 1#1 blend-add-glow --name 1の3",
            ],
        ),
        (
            &[(3, 0)],
            &[
                "3: 2#0 overlay --name 2の0",
                "4: 1#0 overlay --name 1の0",
                "6: 2#1 overlay --name 2の1",
                "7: 1#2 overlay --name 1の2",
                "8: 1#3 blend-add-glow --name 1の3",
            ],
        ),
    ];
    for (drops, expected) in cases {
        let mut text = parse_all(&format!("surface0\n{{\n{DROPS}}}\n")).keyframes;
        let dropped = text.surfaces.get_mut(&0).unwrap();
        for &(number, nth) in drops {
            dropped.drop_element(number, nth);
        }
        assert_eq!(block(dropped), [expected, &rest].concat(), "{drops:?}");
    }
}

#[test]
fn a_transcription_after_a_drop_equals_one_read_without_the_row() {
    let rows: Vec<_> = DROPS.lines().collect();
    let read = |rows: &[&str]| {
        let text = format!("surface0\n{{\n{}\n}}\n", rows.join("\n"));
        parse_all(&text)
    };
    let keys = |block: &KeyframeBlock| -> Vec<_> {
        let elements = block.elements.iter();
        elements
            .map(|e| (e.number, e.nth, e.row.text.to_string()))
            .collect()
    };
    for (at, row) in rows.iter().enumerate() {
        let path = row.split(',').nth(2).unwrap_or_default();
        if !path.ends_with(".png") {
            continue;
        }
        let mut all = read(&rows);
        let mut kept = std::collections::HashMap::new();
        let dropped = all.keyframes.surfaces.get_mut(&0).unwrap();
        all.shell.surfaces[0].elements.retain(|element| {
            let nth = kept.entry(element.layer).or_insert(0);
            if element.path.as_str() == path {
                dropped.drop_element(element.layer, *nth);
                return false;
            }
            *nth += 1;
            true
        });
        let without = read(&[&rows[..at], &rows[at + 1..]].concat());
        assert_eq!(
            keys(&all.keyframes.surfaces[&0]),
            keys(&without.keyframes.surfaces[&0]),
            "{row}"
        );
        assert_eq!(all.shell.surfaces, without.shell.surfaces);
    }
}
