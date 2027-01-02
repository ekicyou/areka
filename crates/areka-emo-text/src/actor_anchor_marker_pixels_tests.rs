//! アンカーの 3 つの状態と 4 つの形状が、面の全部の画素に決まった位置と色で出ることの検査。

use super::*;

const SELECTED: [Rgb; 3] = [(210, 20, 30), (40, 220, 60), (70, 80, 230)];
const IDLE: [Rgb; 3] = [(160, 170, 80), (100, 190, 180), (230, 140, 150)];
const VISITED: [Rgb; 3] = [(15, 95, 175), (185, 25, 105), (115, 195, 35)];

/// 1 つの状態の、形状と塗り・線・文字の色の定義の行。
fn state_lines(state: &str, shape: &str, colors: [Rgb; 3]) -> String {
    let mut lines = format!("anchor{state}.style,{shape}\n");
    for (part, (r, g, b)) in ["brush", "pen", "font"].iter().zip(colors) {
        for (channel, value) in [("r", r), ("g", g), ("b", b)] {
            lines += &format!("anchor{state}.{part}.color.{channel},{value}\n");
        }
    }
    lines
}

/// 形状に在る物だけを `colors` で描く印。
fn painted((_, rect, line): (&str, bool, bool), [fill, pen, text]: [Rgb; 3]) -> ChoicePaint {
    ChoicePaint {
        fill: rect.then_some(fill),
        frame: rect.then_some(pen),
        underline: line.then_some(MarkerPen::Fixed(pen)),
        text: Some(text),
    }
}

/// 印の無い 6 字の面と、始めの 3 字（作者の下線）と、2・3 字目と 5 字目（2 つのアンカー）の矩形。
fn stage(mode: (WritingMode, &str)) -> (Ground, Area, [Area; 2]) {
    let (underlined, areas) = match mode.0 {
        WritingMode::HorizontalTb => ([0, 0, 60, 20], [[20, 0, 60, 20], [80, 0, 100, 20]]),
        WritingMode::VerticalRl => ([280, 0, 300, 60], [[280, 20, 300, 60], [280, 80, 300, 100]]),
        WritingMode::VerticalLr => ([0, 0, 20, 60], [[0, 20, 20, 60], [0, 80, 20, 100]]),
    };
    let ground = Ground::new(mode, "・・・・・・", &areas);
    for [l, t, r, b] in areas {
        let solid =
            (t..b).any(|y| (l..r).any(|x| ground.glyphs[(y * IMAGE.0 + x) as usize] == u8::MAX));
        assert!(solid, "前提: {} 字の色を読める画素が在る", mode.1);
    }
    (ground, underlined, areas)
}

/// 選択中・非選択中・訪問済みのどれでも、4 つの形状が自分の矩形・枠・下線・文字の色だけを描く。文字の色は
/// 台本の `\f[color]` に勝ち、作者の下線は印の下線と重なる所で印の線の色の 1 本になる。選択中から訪問済みへ
/// 移ると、始めから訪問済みで描いた面と 1 画素も違わない。
#[test]
fn every_state_paints_exactly_its_own_shape_and_leaves_nothing_behind() {
    let script = r"\0\f[underline,1]・\_a[x]\f[color,255,0,0]・・\_a\f[default]・\_a[y]・\_a・";
    for mode in MODES {
        let (ground, underlined, areas) = stage(mode);
        for at in 0..SHAPES.len() {
            // 状態ごとに違う形状にして、4 回で全部の組を通す。
            let [selected, visited, idle] = [0, 1, 2].map(|next| SHAPES[(at + next) % 4]);
            let definition = [
                shaped(mode.1, "none", "none"),
                state_lines("", selected.0, SELECTED),
                state_lines(".notselect", idle.0, IDLE),
                state_lines(".visited", visited.0, VISITED),
            ]
            .concat();
            let what = format!(
                "{} 選択中 {}・非選択中 {}・訪問済み {}",
                mode.1, selected.0, idle.0, visited.0
            );
            let [selected, idle, visited] = [
                painted(selected, SELECTED),
                painted(idle, IDLE),
                painted(visited, VISITED),
            ];
            let check = |scene: &mut Scene, step: &str, first: ChoicePaint| {
                let what = format!("{what}: {step}");
                assert_eq!(scene.hit_rects(0), [areas[0]], "{what}: 当たり");
                assert_eq!(scene.hit_rects(1), [areas[1]], "{what}: 当たり");
                let pixels = scene.pixels();
                let markers = [(&areas[..1], first), (&areas[1..], idle)];
                ground.assert_painted(&what, &pixels, &markers, &[underlined]);
                pixels
            };
            let visit = |rt: &mut TextLayerRuntime| rt.mark_anchor_visited("x", &[]);

            let mut scene = Scene::balloon_of(&definition, script);
            scene.play_out();
            scene.shoot();
            check(&mut scene, "乗る前", idle);
            scene.hovered(Some(0));
            let hovered = check(&mut scene, "乗っている", selected);
            scene.with_runtime(visit);
            scene.shoot();
            assert!(
                scene.pixels() == hovered,
                "{what}: 乗っている間は選択中のまま"
            );
            scene.hovered(None);
            let left = check(&mut scene, "離れた後", visited);
            assert!(left != hovered, "{what}: 状態で画素が違う");

            let mut fresh = Scene::balloon_of(&definition, script);
            fresh.with_runtime(visit);
            fresh.play_out();
            fresh.shoot();
            assert!(fresh.pixels() == left, "{what}: 前の印が残らない");
        }
    }
}

/// 文字の色を誰も決めておらず、塗りと同じ色になる字は、どの状態でも塗りの補色で描く。台本が塗りと同じ
/// 文字の色を指定したアンカーは、その色のまま描く。
#[test]
fn text_of_the_fill_color_is_drawn_complemented_unless_the_script_chose_it() {
    let script = r"\0・\_a[x]・・\_a・\f[anchornotselectfontcolor,1,2,3]\_a[y]・\_a・";
    // 訪問済みの文字の色は、普通の文字の色 (1, 2, 3) の 3 分の 1 を切り捨てた (0, 0, 1)。
    let looks = "anchor.style,square\nanchor.notselect.style,square\nanchor.visited.style,square
anchor.pen.color.r,40\nanchor.pen.color.g,220\nanchor.pen.color.b,60
anchor.visited.brush.color.r,0\nanchor.visited.brush.color.g,0\nanchor.visited.brush.color.b,1
anchor.visited.pen.color.r,185\nanchor.visited.pen.color.g,25\nanchor.visited.pen.color.b,105
";
    let square = |fill, pen, text| painted(SHAPES[0], [fill, pen, text]);
    let complemented = square((1, 2, 3), (40, 220, 60), (254, 253, 252));
    let chosen = square((1, 2, 3), (40, 220, 60), (1, 2, 3));
    let visited = square((0, 0, 1), (185, 25, 105), (255, 255, 254));
    for mode in MODES {
        let (ground, _, areas) = stage(mode);
        let definition = shaped(mode.1, "none", "none") + looks;
        let mut scene = Scene::balloon_of(&definition, script);
        scene.play_out();
        for (step, hover, first) in [
            ("非選択中", None, complemented),
            ("選択中", Some(0), complemented),
            ("訪問済み", None, visited),
        ] {
            if step == "訪問済み" {
                scene.with_runtime(|rt| rt.mark_anchor_visited("x", &[]));
            }
            scene.hovered(hover);
            let what = format!("{} {step}", mode.1);
            let markers = [(&areas[..1], first), (&areas[1..], chosen)];
            ground.assert_painted(&what, &scene.pixels(), &markers, &[]);
        }
    }
}
