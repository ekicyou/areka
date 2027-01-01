//! アンカーの状態（選択中・非選択中・訪問済み）の切り替えと印の下線が、提示の描く結果に届くことの検査。

use super::super::super::test_support::add_child_slot;
use super::*;

/// 3 つの状態の形と色が全部違う定義。
const ANCHORS: &str = "font.height,20
anchor.style,square
anchor.brush.color.r,10\nanchor.brush.color.g,11\nanchor.brush.color.b,12
anchor.pen.color.r,13\nanchor.pen.color.g,14\nanchor.pen.color.b,15
anchor.font.color.r,16\nanchor.font.color.g,17\nanchor.font.color.b,18
anchor.notselect.style,underline
anchor.notselect.pen.color.r,23\nanchor.notselect.pen.color.g,24\nanchor.notselect.pen.color.b,25
anchor.notselect.font.color.r,26\nanchor.notselect.font.color.g,27\nanchor.notselect.font.color.b,28
anchor.visited.style,square+underline
anchor.visited.brush.color.r,30\nanchor.visited.brush.color.g,31\nanchor.visited.brush.color.b,32
anchor.visited.pen.color.r,33\nanchor.visited.pen.color.g,34\nanchor.visited.pen.color.b,35
anchor.visited.font.color.r,36\nanchor.visited.font.color.g,37\nanchor.visited.font.color.b,38
";

const HOVERED: ChoicePaint = ChoicePaint {
    fill: Some((10, 11, 12)),
    frame: Some((13, 14, 15)),
    underline: None,
    text: Some((16, 17, 18)),
};
const UNVISITED: ChoicePaint = ChoicePaint {
    fill: None,
    frame: None,
    underline: Some(MarkerPen::Fixed((23, 24, 25))),
    text: Some((26, 27, 28)),
};
const VISITED: ChoicePaint = ChoicePaint {
    fill: Some((30, 31, 32)),
    frame: Some((33, 34, 35)),
    underline: Some(MarkerPen::Fixed((33, 34, 35))),
    text: Some((36, 37, 38)),
};

/// [`ANCHORS`] から替わる先の定義と、その非選択中と訪問済み。
const NEXT_ANCHORS: &str = "font.height,20
anchor.notselect.style,none
anchor.notselect.font.color.r,56\nanchor.notselect.font.color.g,57\nanchor.notselect.font.color.b,58
anchor.visited.style,underline
anchor.visited.pen.color.r,63\nanchor.visited.pen.color.g,64\nanchor.visited.pen.color.b,65
anchor.visited.font.color.r,66\nanchor.visited.font.color.g,67\nanchor.visited.font.color.b,68
";
const NEXT_UNVISITED: ChoicePaint = ChoicePaint {
    fill: None,
    frame: None,
    underline: None,
    text: Some((56, 57, 58)),
};
const NEXT_VISITED: ChoicePaint = ChoicePaint {
    fill: None,
    frame: None,
    underline: Some(MarkerPen::Fixed((63, 64, 65))),
    text: Some((66, 67, 68)),
};

fn visit(rt: &mut TextLayerRuntime) {
    rt.mark_anchor_visited("x", &["1".to_owned()]);
}

fn line_records(scene: &Scene) -> u64 {
    let rt = scene.rig.runtime.borrow();
    rt.surfaces[&scene.place].executor.stats().line_records
}

/// 飛び先を覚えると、次のフレームで同じ飛び先の行だけが描き直されて訪問済みになる。乗っている間は
/// 選択中が勝ち、離れると訪問済みになって前の印は残らない。当たりの行はずっと変わらない。
#[test]
fn visiting_repaints_only_the_rows_of_the_same_destination() {
    let script = r"\0\s[0]\_a[x,1]あ\_a\n\_a[x,2]い\_a\n\_a[y,1]う\_a\n\_a[x,1]え\_a";
    for make in [Scene::balloon_of, Scene::boxed_of] {
        let mut scene = make(ANCHORS, script);
        scene.play_out();
        assert_eq!(scene.shoot(), [UNVISITED; 4]);
        let hit_rows = |scene: &Scene| {
            scene
                .rig
                .runtime
                .borrow()
                .choice_hit_rows_at(&scene.place)
                .to_vec()
        };
        let rows = hit_rows(&scene);
        assert_eq!(rows.len(), 4, "前提: 1 行に 1 つ");
        assert_eq!(
            scene.hovered(Some(0)),
            [HOVERED, UNVISITED, UNVISITED, UNVISITED]
        );
        assert_eq!(hit_rows(&scene), rows);

        let before = line_records(&scene);
        scene.with_runtime(visit);
        assert_eq!(scene.shoot(), [HOVERED, UNVISITED, UNVISITED, VISITED]);
        assert_eq!(line_records(&scene) - before, 1, "4 行目だけ");
        assert_eq!(hit_rows(&scene), rows);

        assert_eq!(
            scene.hovered(None),
            [VISITED, UNVISITED, UNVISITED, VISITED]
        );
        assert_eq!(line_records(&scene) - before, 2, "1 行目だけ");
        assert_eq!(hit_rows(&scene), rows);

        let mut fresh = make(ANCHORS, script);
        fresh.with_runtime(visit);
        fresh.play_out();
        fresh.shoot();
        assert!(scene.pixels() == fresh.pixels(), "前の印が残らない");
    }
}

/// 覚えた飛び先は、別のスコープのバルーンでも箱でも訪問済みになる。
#[test]
fn a_visited_destination_is_visited_in_every_scope_and_place() {
    let script = r"\0\_a[x,1]あ\_a\s[0]\_a[x,1]い\_a\1\_a[x,1]う\_a";
    let mut scene = Scene::boxed_of(ANCHORS, script);
    let model = parse_str(ANCHORS, None);
    let window = scene.binding.window;
    let slot = add_child_slot(&mut scene.rig.world, window, "slot-1");
    let other = TextSlotBinding::new(slot, window, 1.0, IMAGE, IMAGE);
    let binding = scene.binding;
    scene.with_runtime(|rt| {
        rt.register_actor_binding(ActorKey::from("0"), binding, &model);
        rt.register_actor_binding(ActorKey::from("1"), other, &model);
    });
    scene.play_out();
    let places = [balloon("0"), scene.place.clone(), balloon("1")];
    let paints = |scene: &mut Scene| {
        scene.shoot();
        let rt = scene.rig.runtime.borrow();
        places.each_ref().map(|place| presented(&rt, place))
    };
    assert_eq!(paints(&mut scene), [[UNVISITED]; 3]);
    scene.with_runtime(visit);
    assert_eq!(paints(&mut scene), [[VISITED]; 3]);
}

/// 表示中に `anchor.*` だけが違うバルーンへ替わると、台本で指定した項目を保ち、ほかの項目だけが
/// 新しい定義の値になる。
#[test]
fn a_balloon_switch_replaces_only_the_anchor_items_the_script_left_alone() {
    let script = r"\0\_a[a]あ\_a\f[anchornotselectfontcolor,red]\_a[b]い\_a";
    let mut scene = Scene::balloon_of(ANCHORS, script);
    scene.play_out();
    let red = |paint| ChoicePaint {
        text: Some(RED),
        ..paint
    };
    assert_eq!(scene.shoot(), [UNVISITED, red(UNVISITED)]);

    let next = ANCHORS
        .replace("notselect.style,underline", "notselect.style,none")
        .replace("notselect.font.color.r,26", "notselect.font.color.r,99");
    let binding = scene.binding;
    scene.with_runtime(|rt| {
        let next = parse_str(&next, None);
        assert!(rt.refresh_actor_binding(&ActorKey::from("0"), binding, &next));
    });
    let next = ChoicePaint {
        underline: None,
        text: Some((99, 27, 28)),
        ..UNVISITED
    };
    assert_eq!(scene.shoot(), [next, red(next)]);
}

/// 表示中にバルーンが替わっても訪問済みは残り、台本で指定した項目だけを保って、ほかは新しい定義の訪問済みの
/// 値になる。
#[test]
fn a_balloon_switch_keeps_the_anchors_visited() {
    let script = r"\0\_a[x,1]あ\_a\f[anchorvisitedfontcolor,red]\_a[x,1]い\_a\_a[y]う\_a";
    let mut scene = Scene::balloon_of(ANCHORS, script);
    scene.play_out();
    scene.with_runtime(visit);
    let red = |paint| ChoicePaint {
        text: Some(RED),
        ..paint
    };
    assert_eq!(scene.shoot(), [VISITED, red(VISITED), UNVISITED]);

    let binding = scene.binding;
    scene.with_runtime(|rt| {
        let next = parse_str(NEXT_ANCHORS, None);
        assert!(rt.refresh_actor_binding(&ActorKey::from("0"), binding, &next));
    });
    assert_eq!(
        scene.shoot(),
        [NEXT_VISITED, red(NEXT_VISITED), NEXT_UNVISITED]
    );
}

/// シェルが替わって箱が別物になっても、次の台詞の同じ飛び先は、新しい箱の定義の訪問済みで描く。
#[test]
fn a_shell_switch_keeps_the_anchors_visited_in_the_new_box() {
    let script = r"\0\s[0]\_a[x,1]あ\_a\_a[y]う\_a";
    let mut scene = Scene::boxed_of(ANCHORS, script);
    scene.play_out();
    scene.with_runtime(visit);
    assert_eq!(scene.shoot(), [VISITED, UNVISITED]);

    let layout = box_layout(&format!(
        "balloon.a\n{{\nsize,{},{}\n{NEXT_ANCHORS}}}\nsurface0\n{{\nelement1,balloon,a,0,0\n}}\n",
        IMAGE.0, IMAGE.1
    ));
    scene.rig.runtime.borrow_mut().set_box_layout(
        &mut scene.rig.world,
        layout,
        fake_resolver(),
        vec![],
    );
    scene.talk = scene.rig.play(script, ANCHOR, Delivery::Staged);
    scene.now = TimeSpan::ZERO;
    scene.play_out();
    assert_eq!(scene.shoot(), [NEXT_VISITED, NEXT_UNVISITED]);
}

/// 同じ定義の箱と普通のバルーンは、アンカーのどの状態でも、どの書字方向でも、描く結果と画素が同じになる。
/// 箱へ移る前の `\f[anchor*]` も箱へ写る。
#[test]
fn a_box_paints_anchors_the_same_as_the_balloon() {
    let script = concat!(
        r"\0\f[anchorfontcolor,default.anchorvisited]\f[anchornotselectpencolor,red]\s[0]",
        r"\_a[x,1]あ\_a\f[anchorvisitedstyle,underline]\f[anchormethod,white]",
        r"\f[anchornotselectfontcolor,default.anchor]\_a[x,1]い\_a\f[default]\_a[y]う\_a",
    );
    let idle = ChoicePaint {
        underline: Some(MarkerPen::Fixed(RED)),
        ..UNVISITED
    };
    let hovered = ChoicePaint {
        text: VISITED.text,
        ..HOVERED
    };
    let before = [
        idle,
        ChoicePaint {
            text: HOVERED.text,
            ..idle
        },
        UNVISITED,
    ];
    let after = [
        VISITED,
        ChoicePaint {
            fill: None,
            frame: None,
            ..VISITED
        },
        UNVISITED,
    ];
    let white = ChoicePaint {
        fill: Some((255, 255, 255)),
        ..hovered
    };
    for (_, mode) in MODES {
        let definition = format!("{ANCHORS}writing_mode,{mode}\n");
        let mut on_balloon = Scene::balloon_of(&definition, script);
        let mut in_box = Scene::boxed_of(&definition, script);
        on_balloon.play_out();
        in_box.play_out();
        let mut shots = Vec::new();
        for (visited, hover, want) in [
            (false, None, before),
            (false, Some(0), [hovered, before[1], before[2]]),
            (true, Some(0), [hovered, after[1], after[2]]),
            (true, Some(1), [after[0], white, after[2]]),
            (true, None, after),
        ] {
            let what = format!("{mode}・訪問済み {visited}・{hover:?}");
            for scene in [&mut on_balloon, &mut in_box] {
                if visited {
                    scene.with_runtime(visit);
                }
                assert_eq!(scene.hovered(hover), want, "{what}・{:?}", scene.place);
            }
            let shot = on_balloon.pixels();
            assert!(in_box.pixels() == shot, "画素: {what}");
            assert!(!shots.contains(&shot), "状態ごとに画素が違う: {what}");
            shots.push(shot);
        }
    }
}

/// 印の下線は形状だけに従う。範囲の中の `\f[underline,false]` では消えず、印なしと矩形では作者の下線が残り、
/// 作者の下線と重なる所は印の線の色の 1 本になる。範囲の外の字には印の下線が付かない。
#[test]
fn the_mark_underline_follows_only_its_style_and_yields_no_second_line() {
    // 作者の下線は始めの 2 字、アンカーは 2 字目と 3 字目。
    let script = r"\0\f[underline,1]・\_a[x]・\f[underline,false]・\_a・";
    for mode in MODES {
        let cells = |from: u32, to: u32| match mode.0 {
            WritingMode::HorizontalTb => [from * 20, 0, to * 20, 20],
            WritingMode::VerticalRl => [280, from * 20, 300, to * 20],
            WritingMode::VerticalLr => [0, from * 20, 20, to * 20],
        };
        let ground = Ground::new(mode, "・・・・", &[cells(0, 4)]);
        for shape in SHAPES {
            let definition = format!(
                "{}anchor.notselect.style,{}
anchor.notselect.brush.color.r,160\nanchor.notselect.brush.color.g,170\nanchor.notselect.brush.color.b,180
anchor.notselect.pen.color.r,100\nanchor.notselect.pen.color.g,110\nanchor.notselect.pen.color.b,120
anchor.notselect.font.color.r,130\nanchor.notselect.font.color.g,140\nanchor.notselect.font.color.b,150
",
                shaped(mode.1, "none", "none"),
                shape.0
            );
            let mut scene = Scene::balloon_of(&definition, script);
            scene.play_out();
            scene.shoot();
            let (anchor, idle) = (scene.hit_rects(0), shaped_paints(shape).1);
            assert_eq!(anchor, [cells(1, 3)], "前提: 2 字と 3 字目がアンカー");
            let what = format!("{} {}", mode.1, shape.0);
            let markers = [(&anchor[..], idle)];
            ground.assert_painted(&what, &scene.pixels(), &markers, &[cells(0, 2)]);
        }
    }
}

fn settled_pixels(
    definition: &str,
    script: &str,
    setup: impl FnOnce(&mut TextLayerRuntime),
) -> Vec<u8> {
    let mut scene = Scene::balloon_of(definition, script);
    scene.with_runtime(setup);
    scene.play_out();
    scene.shoot();
    scene.pixels()
}

/// 下線の出る側の面の端（横書きは下・縦書きは左）の 2 画素の、色の付いた画素の数の多いほう。
fn edge_ink(mode: WritingMode, pixels: &[u8]) -> usize {
    let mut ink = [0; 2];
    for (at, px) in pixels.as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (at as u32 % IMAGE.0, at as u32 / IMAGE.0);
        let from_edge = match mode {
            WritingMode::HorizontalTb => IMAGE.1 - 1 - y,
            _ => x,
        };
        if from_edge < 2 && px[3] != 0 {
            ink[from_edge as usize] += 1;
        }
    }
    ink[0].max(ink[1])
}

/// `anchor.*` の無い定義では、マウスの乗っていないアンカーは、飛び先を覚える前も後も、同じ字に作者の下線を
/// 引いた台本と 1 画素も違わない（大きさの違う作者の下線に続く、面の端の行も）。
#[test]
fn an_anchor_without_anchor_keys_looks_like_the_authored_underline() {
    let on = r"\f[underline,1]";
    let mixed = (
        r"\0前\_a[x]素\f[color,red]色\f[height,36]大\f[default]\f[underline,0]無\f[default]\_a\_a[y]次\_a\f[underline,1]線\f[default]後".to_owned(),
        format!(r"\0前{on}素\f[color,red]色\f[height,36]大\f[default]{on}無次線\f[default]後"),
    );
    let check = |mode: &str, look: &str, (anchor, authored): &(String, String)| {
        let definition = format!(
            "font.name,Yu Gothic UI\nfont.height,24\nfont.color.r,30\nfont.color.g,60\nfont.color.b,120
writing_mode,{mode}\n{look}"
        );
        let want = settled_pixels(&definition, authored, |_| {});
        let unvisited = settled_pixels(&definition, anchor, |_| {});
        assert!(unvisited == want, "{mode} {look} {anchor}");
        let visited = settled_pixels(&definition, anchor, |rt| {
            rt.mark_anchor_visited("x", &[]);
            rt.mark_anchor_visited("y", &[]);
        });
        assert!(visited == want, "訪問済み {mode} {look} {anchor}");
        want
    };
    for (mode, name) in MODES {
        check(name, "", &mixed);
        // 下線の出る側の端の行。大きい字の箱が、面の端の手前 0.25 画素で終わる（左から右の縦書きは最初の行）。
        let down = |extent: u32| format!(r"\0頭\n[{}]", (extent as f32 - 36.25) / 26.0 * 100.0);
        let head = match mode {
            WritingMode::HorizontalTb => down(IMAGE.1),
            WritingMode::VerticalRl => down(IMAGE.0),
            WritingMode::VerticalLr => r"\0".to_owned(),
        };
        let edge = (
            format!(r"{head}{on}\f[height,36]下\f[default]\_a[x]はい\_a"),
            format!(r"{head}{on}\f[height,36]下\f[default]{on}はい"),
        );
        let ink = edge_ink(mode, &check(name, "", &edge));
        assert!(ink >= 60, "前提: {name} 下線が面の端に在る（{ink}）");
    }
    for style in ["square", "underline", "none"] {
        check(MODES[0].1, &format!("cursor.style,{style}\n"), &mixed);
    }
}

/// `anchor.*` の無い定義では、マウスの乗ったアンカーは、同じ字に作者の下線を引いた選択中の選択肢と 1 画素も
/// 違わない。
#[test]
fn a_hovered_anchor_without_anchor_keys_looks_like_an_underlined_choice() {
    let on = r"\f[underline,1]";
    let anchor = r"\0前\_a[x]はい\_a後";
    let choice = format!(r"\0前{on}\q[はい,x]\f[default]後");
    for (_, mode) in MODES {
        for look in ["", "cursor.style,underline\n", "cursor.brush.color.r,90\n"] {
            let definition = format!(
                "font.name,Yu Gothic UI\nfont.height,24\nfont.color.r,30\nwriting_mode,{mode}\n{look}"
            );
            let [marked, authored] = [anchor, &choice].map(|script| {
                let mut scene = Scene::balloon_of(&definition, script);
                scene.play_out();
                scene.hovered(None);
                let idle = scene.pixels();
                scene.hovered(Some(0));
                assert!(scene.pixels() != idle, "前提: 乗ると変わる {mode} {look}");
                scene.pixels()
            });
            assert!(marked == authored, "{mode} {look}");
        }
    }
}

/// 定義より先に届いた飾りの無いアンカーの字は、定義を受け取った後、その定義の書体と大きさと印で描かれる。
#[test]
fn anchor_glyphs_that_arrived_before_the_definition_are_drawn_with_it() {
    let script = r"\0前\_a[x]はい\_a後";
    for keys in ["", ANCHORS] {
        let definition =
            format!("{keys}\nfont.name,Yu Gothic UI\nfont.height,32\nfont.color.r,200\n");
        let mut late = Scene::new(script, |_, _| balloon("0"));
        late.play_out();
        let binding = late.binding;
        late.with_runtime(|rt| {
            assert!(
                rt.state().actor_state(&ActorKey::from("0")).is_some(),
                "前提: 字が先に届く"
            );
            rt.register_actor_binding(ActorKey::from("0"), binding, &parse_str(&definition, None));
        });
        late.shoot();
        assert!(
            late.pixels() == settled_pixels(&definition, script, |_| {}),
            "{definition}"
        );
    }
}
