//! アンカーの状態（選択中・非選択中・訪問済み）の切り替えが、提示の描く結果に届くことの検査。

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
