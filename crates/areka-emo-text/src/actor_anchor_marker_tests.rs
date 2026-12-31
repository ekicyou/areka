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

/// 印の下線は形状だけに従う。範囲の中の `\f[underline,false]` では消えず、印なしと矩形では作者の下線が残り、
/// 作者の下線と重なる所は印の線の色の 1 本になる。範囲の外の字には印の下線が付かない。
#[test]
fn the_mark_underline_follows_only_its_style_and_yields_no_second_line() {
    for mode in MODES {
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
            let idle = shaped_paints(shape).1;
            // 台本と、作者の下線の在る字の数（行の頭から）。
            for (script, authored) in [
                (r"\0・\_a[x]・・\_a・", 0),
                (r"\0・\_a[x]・\f[underline,false]・\_a・", 0),
                (r"\0\f[underline,1]・\_a[x]・・\_a・", 4),
                (r"\0\f[underline,1]・\_a[x]・\f[underline,false]・\_a・", 2),
            ] {
                let mut scene = Scene::balloon_of(&definition, script);
                scene.play_out();
                scene.shoot();
                let anchor = scene.hit_rects(0);
                let cells = |n: u32| match (mode.0, anchor[0]) {
                    (WritingMode::HorizontalTb, [l, t, _, b]) => [l - 20, t, l - 20 + n * 20, b],
                    (_, [l, t, r, _]) => [l, t - 20, r, t - 20 + n * 20],
                };
                let ground = Ground::new(mode, "・・・・", &[cells(4)]);
                let what = format!("{} {} {script}", mode.1, shape.0);
                let markers = [(&anchor[..], idle)];
                ground.assert_painted(&what, &scene.pixels(), &markers, &[cells(authored)]);
            }
        }
    }
}

/// `anchor.*` の無い定義（選択肢の印の形ごと・書字方向ごと）。
fn without_anchor_keys() -> Vec<String> {
    let looks = [
        "",
        "cursor.style,square\n",
        "cursor.style,underline\n",
        "cursor.style,none\n",
    ];
    let modes = MODES.iter();
    let one = |&(_, mode): &(_, &str)| {
        looks.map(|look| {
            format!(
                "font.name,Yu Gothic UI\nfont.height,24\nfont.color.r,30\nfont.color.g,60\nfont.color.b,120
writing_mode,{mode}\n{look}"
            )
        })
    };
    modes.flat_map(one).collect()
}

/// アンカーの台本と、同じ字に作者の下線を引いた台本（`{` が `\f[underline,1]`・`}` が `\f[underline,0]`）。
const LINED: [(&str, &str); 7] = [
    (r"前\_a[x]はい\_a後", "前{はい}後"),
    (
        r"\_a[x]素\f[color,red]色\f[height,36]大\f[default]\f[underline,0]無\f[default]\_a後",
        r"{素\f[color,red]色\f[height,36]大\f[default]{無}後",
    ),
    (
        r"\f[underline,1]下線\f[default]\_a[x]はい\_a後",
        "{下線はい}後",
    ),
    (
        r"\f[underline,1]下\f[height,36]線\f[underline,0]\_a[x]は\f[height,40]い\_a\f[default]後",
        r"{下\f[height,36]線は\f[height,40]い\f[default]後",
    ),
    (
        r"\_a[x]は\f[height,36]い\_a\f[default]\f[underline,1]下線\f[default]後",
        r"{は\f[height,36]い\f[default]{下線}後",
    ),
    (r"\_a[x]はい\_a\_a[y]いいえ\_a後", "{はいいいえ}後"),
    (
        r"前\_a[x]折り返す長い長い長いアンカー\_a後",
        "前{折り返す長い長い長いアンカー}後",
    ),
];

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

/// `anchor.*` の無い定義では、マウスの乗っていないアンカーは、飛び先を覚える前も後も、同じ字に作者の下線を
/// 引いた台本と 1 画素も違わない（面の端の行も）。
#[test]
fn an_anchor_without_anchor_keys_looks_like_the_authored_underline() {
    for definition in without_anchor_keys() {
        for (anchor, authored) in LINED {
            for head in ["", r"頭\n[250]", r"頭\n[1050]"] {
                let authored = authored
                    .replace('{', r"\f[underline,1]")
                    .replace('}', r"\f[underline,0]");
                let want = settled_pixels(&definition, &format!(r"\0{head}{authored}"), |_| {});
                assert!(want.iter().any(|byte| *byte != 0), "前提: 何か見える");
                let script = format!(r"\0{head}{anchor}");
                let marked = settled_pixels(&definition, &script, |_| {});
                assert!(marked == want, "{definition}{script}");
                let visited = settled_pixels(&definition, &script, |rt| {
                    rt.mark_anchor_visited("x", &[]);
                });
                assert!(visited == want, "訪問済み {definition}{script}");
            }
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
