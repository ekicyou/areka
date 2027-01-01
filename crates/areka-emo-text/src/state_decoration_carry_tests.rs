//! 装飾の持ち運び。
//!
//! 箱の構成はテストの中の surfaces.txt の文面を `parse_boxes` → `fold_boxes` で畳んで作る
//! （検体は読まない）。`font.follow` も同じ畳み込みから引く:
//! - 箱 a: `font.follow` を書かない（＝スコープに従う）・大きさ 20・既定の色 (20,0,0)
//! - 箱 x: `font.follow,balloon`（箱に閉じる箱）・大きさ 30・既定の色 (30,0,0)
//! - 箱 c: `font.follow,scope`・大きさ 40・既定の色 (40,0,0)
//! - 普通のバルーン: 大きさ 16・既定の色 (10,0,0)
//! - 無効表示の色は既定の色の赤の成分に 1 を足したもの
//!
//! サーフェス: 0＝a・x（既定は a） 1＝x・a（既定は x） 2＝c だけ 3＝箱なし 4＝c・a（既定は c）
//!
//! 観測は「続けて書いた文字の見た目」（[`now`]）を主にする。箱の場所は最初の指令か空でない
//! 写しのときに生まれるので、場所の状態を直に覗くより、利用者に見えるものを確かめる方が確かである。

use dola::TimeSpan;
use std::collections::BTreeMap;
use std::sync::LazyLock;

use areka_emo_compose::{BoxName, FontFollow};
use dola::cue::CueCommand;

use super::super::route_tests::{key, select, show};
use super::super::test_support::{at, cue, write};
use super::super::{BoxTraits, SurfaceKeyOutcome, TextLayerState};
use crate::actor::test_support::{box_in, box_index, box_layout};
use crate::look::{LookLayers, StyleId, TextLook};
use crate::place::TextPlace;

const SHELL: &str = "\
balloon.a
{
size,100,50
}
balloon.x
{
size,80,40
font.follow,balloon
}
balloon.c
{
size,60,30
font.follow,scope
}
surface0
{
element1,balloon,a,0,0
element2,balloon,x,0,60
}
surface1
{
element1,balloon,x,0,0
element2,balloon,a,0,60
}
surface2
{
element1,balloon,c,0,0
}
surface4
{
element1,balloon,c,0,0
element2,balloon,a,0,40
}
";

const RED: (u8, u8, u8) = (255, 0, 0);
const BLUE: (u8, u8, u8) = (0, 0, 255);

/// 文面を畳んだ箱の表と、箱の名前ごとの `font.follow`（1 度だけ組む）。
type Folded = (BTreeMap<u32, Vec<BoxName>>, BTreeMap<BoxName, FontFollow>);

static FOLDED: LazyLock<Folded> = LazyLock::new(|| {
    let layout = box_layout(SHELL);
    let index = box_index(&layout, 0..=4);
    let follow = index
        .values()
        .flatten()
        .map(|name| (name.clone(), layout.def(name).expect("箱の定義").follow))
        .collect();
    (index, follow)
});

fn folded() -> &'static Folded {
    &FOLDED
}

fn name(n: &str) -> BoxName {
    box_in(&folded().0, n)
}

fn bx(n: &str) -> TextPlace {
    TextPlace::Box(name(n))
}

/// 大きさと既定の色（赤の成分）から 2 層を作る（無効表示は赤の成分に 1 を足した色）。
fn layers(height: f32, r: u8) -> LookLayers {
    let mut looks = LookLayers::default();
    looks.default.height = height;
    looks.default.color = (r, 0, 0);
    looks.disable.height = height;
    looks.disable.color = (r + 1, 0, 0);
    looks
}

/// 場所の既定の 2 層（普通のバルーン＝16・箱は名前ごと）。
fn layers_of(place: &TextPlace) -> LookLayers {
    match place {
        TextPlace::Balloon => layers(16.0, 10),
        TextPlace::Box(n) => match n.as_str() {
            "a" => layers(20.0, 20),
            "x" => layers(30.0, 30),
            _ => layers(40.0, 40),
        },
    }
}

fn default_of(place: &TextPlace) -> TextLook {
    layers_of(place).default
}

fn traits() -> BTreeMap<BoxName, BoxTraits> {
    folded()
        .1
        .clone()
        .into_iter()
        .map(|(n, follow)| {
            let looks = layers_of(&TextPlace::Box(n.clone()));
            (n, BoxTraits { looks, follow })
        })
        .collect()
}

/// 箱の種類を箱の表より先に入れ（`set_box_index` が今ある種類で持ち運びを判定するため）、スコープ 0・1 に普通のバルーンの 2 層を差す。
fn state() -> TextLayerState {
    let mut state = TextLayerState::default();
    state.set_box_traits(traits());
    state.set_box_index(folded().0.clone());
    for actor in ["0", "1"] {
        state.set_look_layers(&key(actor), layers_of(&TextPlace::Balloon));
    }
    state
}

fn font(state: &mut TextLayerState, actor: &str, tokens: &[&str]) {
    state.apply_cue(&super::super::test_support::font(actor, tokens));
}

fn red(state: &mut TextLayerState, actor: &str) {
    font(state, actor, &["color", "255", "0", "0"]);
}

fn blue(state: &mut TextLayerState, actor: &str) {
    font(state, actor, &["color", "0", "0", "255"]);
}

/// 書いた文字の見た目（番号列を表で引き直したもの・配置層と同じ引き方）。
fn glyph(state: &TextLayerState, actor: &str, place: TextPlace, ordinal: usize) -> TextLook {
    let s = state.place_state(&at(actor, place)).expect("場所の状態");
    s.styles()
        .resolve(s.glyph_styles()[ordinal], &s.look_layers().default)
        .clone()
}

/// 今の行き先へ 1 文字書き、その文字の見た目を返す（続きの文字が受け取る見た目）。
fn now(state: &mut TextLayerState, actor: &str) -> TextLook {
    write(state, actor, "・");
    let place = state.destination(&key(actor));
    let last = state
        .place_state(&at(actor, place.clone()))
        .expect("書いた場所")
        .glyph_styles()
        .len()
        - 1;
    glyph(state, actor, place, last)
}

fn shared(state: &TextLayerState, actor: &str) -> TextPlace {
    state.routes[&key(actor)].shared.clone()
}

// ---- スコープに従う場所どうし

#[test]
fn follow_kind_comes_from_font_follow_and_unwritten_means_scope() {
    let follow = &folded().1;
    assert_eq!(follow[&name("a")], FontFollow::Scope, "書かない＝スコープ");
    assert_eq!(follow[&name("c")], FontFollow::Scope);
    assert_eq!(follow[&name("x")], FontFollow::Balloon);
}

#[test]
fn spec_survives_select_between_scope_boxes() {
    let mut state = state();
    show(&mut state, "0", 4);
    red(&mut state, "0");
    state.apply_cue(&select("0", "a"));
    assert_eq!(state.destination(&key("0")), bx("a"));
    let g = now(&mut state, "0");
    assert_eq!((g.color, g.height), (RED, 20.0));
    assert_eq!(shared(&state, "0"), bx("a"));
}

#[test]
fn spec_survives_surface_switch_in_three_directions() {
    let mut state = state();
    show(&mut state, "0", 0); // a
    red(&mut state, "0");
    show(&mut state, "0", 2);
    assert_eq!(state.destination(&key("0")), bx("c"));
    assert_eq!(now(&mut state, "0").color, RED);
    assert_eq!(shared(&state, "0"), bx("c"));
    show(&mut state, "0", 3);
    assert_eq!(now(&mut state, "0").color, RED);
    assert_eq!(shared(&state, "0"), TextPlace::Balloon);
    // 普通のバルーンで足した指定も一緒に移る。
    font(&mut state, "0", &["bold", "1"]);
    show(&mut state, "0", 0);
    let g = now(&mut state, "0");
    assert_eq!((g.color, g.bold), (RED, true));
    assert_eq!(shared(&state, "0"), bx("a"));
}

#[test]
fn unset_items_take_each_destination_default() {
    // 大きさの違う 2 つのブレス（a＝20・c＝40）と普通のバルーン（16）。
    let mut state = state();
    show(&mut state, "0", 0);
    red(&mut state, "0");
    assert_eq!(now(&mut state, "0").height, 20.0);
    show(&mut state, "0", 2);
    let g = now(&mut state, "0");
    assert_eq!((g.color, g.height), (RED, 40.0));
    show(&mut state, "0", 3);
    assert_eq!(now(&mut state, "0").height, 16.0);
}

#[test]
fn font_default_shows_the_destination_defaults() {
    let mut state = state();
    show(&mut state, "0", 0);
    red(&mut state, "0");
    font(&mut state, "0", &["default"]);
    assert_eq!(now(&mut state, "0"), default_of(&bx("a")));
    show(&mut state, "0", 2);
    assert_eq!(now(&mut state, "0"), default_of(&bx("c")));
}

#[test]
fn per_item_default_resolves_against_the_new_destination() {
    let mut state = state();
    show(&mut state, "0", 0);
    red(&mut state, "0");
    font(&mut state, "0", &["bold", "1"]);
    font(&mut state, "0", &["color", "default"]);
    assert_eq!(now(&mut state, "0").color, (20, 0, 0));
    show(&mut state, "0", 2);
    let g = now(&mut state, "0");
    assert_eq!(g.color, (40, 0, 0), "c の既定の色");
    assert!(g.bold, "他の指定は残る");
}

#[test]
fn disable_base_and_unowned_keys_move_with_the_spec() {
    let mut state = state();
    show(&mut state, "0", 0);
    font(&mut state, "0", &["disable"]);
    font(&mut state, "0", &["align", "center"]);
    show(&mut state, "0", 2);
    let g = now(&mut state, "0");
    assert_eq!((g.color, g.height), ((41, 0, 0), 40.0), "c の無効表示");
    let at_c = state.place_state(&at("0", bx("c"))).unwrap();
    assert_eq!(
        at_c.unowned_vocab().get("align").map(Vec::as_slice),
        Some(["center".to_owned()].as_slice())
    );
    show(&mut state, "0", 3);
    assert_eq!(now(&mut state, "0").color, (11, 0, 0));
    let at_balloon = state.actor_state(&key("0")).unwrap();
    assert!(at_balloon.unowned_vocab().contains_key("align"));
}

#[test]
fn spec_does_not_cross_scopes() {
    let mut state = state();
    show(&mut state, "0", 0);
    show(&mut state, "1", 0);
    red(&mut state, "0");
    assert_eq!(now(&mut state, "1").color, (20, 0, 0));
    show(&mut state, "1", 2);
    assert_eq!(now(&mut state, "1").color, (40, 0, 0));
    assert_eq!(now(&mut state, "0").color, RED);
    assert_eq!(shared(&state, "0"), bx("a"));
}

// ---- 箱に閉じる箱 x

#[test]
fn closed_box_takes_nothing_in_and_leaks_nothing_out() {
    let mut state = state();
    show(&mut state, "0", 0);
    red(&mut state, "0");
    state.apply_cue(&select("0", "x"));
    assert_eq!(
        now(&mut state, "0"),
        default_of(&bx("x")),
        "外の赤は入らない"
    );
    blue(&mut state, "0");
    show(&mut state, "0", 2);
    assert_eq!(now(&mut state, "0").color, RED, "中の青は出ない");
}

#[test]
fn owner_moves_a_a_b_through_closed_box_and_return_keeps_its_spec() {
    let mut state = state();
    show(&mut state, "0", 0);
    assert_eq!(shared(&state, "0"), bx("a"));
    red(&mut state, "0");
    state.apply_cue(&select("0", "x"));
    assert_eq!(shared(&state, "0"), bx("a"), "x へ入っても持ち主は a");
    blue(&mut state, "0");
    show(&mut state, "0", 2); // B＝c
    assert_eq!(shared(&state, "0"), bx("c"));
    assert_eq!(now(&mut state, "0").color, RED);

    // x へ戻る（同じ台詞のあいだ）: 青のまま。
    show(&mut state, "0", 0);
    state.apply_cue(&select("0", "x"));
    assert_eq!(now(&mut state, "0").color, BLUE);
    // x の中の `\f[default]` は x だけを戻し、スコープの赤は残る。
    font(&mut state, "0", &["default"]);
    assert_eq!(now(&mut state, "0"), default_of(&bx("x")));
    show(&mut state, "0", 2);
    assert_eq!(now(&mut state, "0").color, RED);

    // 箱の行き先での戻す操作（`reset_decoration`）も x だけを戻し、スコープの赤は残る。
    show(&mut state, "0", 0);
    state.apply_cue(&select("0", "x"));
    blue(&mut state, "0");
    state.reset_decoration(Some(&key("0")));
    assert_eq!(
        now(&mut state, "0"),
        default_of(&bx("x")),
        "戻す操作は行き先を戻す"
    );
    show(&mut state, "0", 2);
    assert_eq!(now(&mut state, "0").color, RED);
}

#[test]
fn balloon_to_closed_box_to_balloon_by_surface() {
    let mut state = state();
    show(&mut state, "0", 3);
    red(&mut state, "0");
    show(&mut state, "0", 1); // 既定は x
    assert_eq!(state.destination(&key("0")), bx("x"));
    assert_eq!(shared(&state, "0"), TextPlace::Balloon);
    assert_eq!(now(&mut state, "0"), default_of(&bx("x")));
    blue(&mut state, "0");
    show(&mut state, "0", 3);
    assert_eq!(now(&mut state, "0").color, RED);
}

#[test]
fn talk_starting_in_closed_box_leaves_to_an_empty_spec() {
    let mut state = state();
    show(&mut state, "0", 1);
    state.apply_cue(&cue("0", TimeSpan::ZERO, CueCommand::ClearAll));
    assert_eq!(state.destination(&key("0")), bx("x"));
    assert_eq!(shared(&state, "0"), TextPlace::Balloon);
    blue(&mut state, "0");
    show(&mut state, "0", 2);
    assert_eq!(now(&mut state, "0"), default_of(&bx("c")));
    assert_eq!(shared(&state, "0"), bx("c"));
}

// ---- 台詞の頭

#[test]
fn clear_all_leaves_no_spec_anywhere() {
    let mut state = state();
    show(&mut state, "0", 0);
    red(&mut state, "0");
    font(&mut state, "0", &["align", "center"]);
    state.apply_cue(&select("0", "x"));
    blue(&mut state, "0");
    show(&mut state, "1", 1);
    font(&mut state, "1", &["disable"]);
    state.apply_cue(&cue("0", TimeSpan::ZERO, CueCommand::ClearAll));
    assert!(
        state.actors.len() >= 4,
        "a・x・普通のバルーン 2 つの場所がある"
    );
    for (place, s) in &state.actors {
        assert!(!s.decor.has_script(), "{place:?} に指定が残る");
        assert_eq!(s.current_look(), &s.look_layers().default, "{place:?}");
    }
    assert_eq!(shared(&state, "0"), bx("a"), "既定がスコープに従う箱");
    assert_eq!(
        shared(&state, "1"),
        TextPlace::Balloon,
        "既定が箱に閉じる箱"
    );
}

#[test]
fn spec_written_in_default_scope_box_after_clear_all_survives_switch() {
    let mut state = state();
    show(&mut state, "0", 0);
    state.apply_cue(&cue("0", TimeSpan::ZERO, CueCommand::ClearAll));
    red(&mut state, "0"); // 行き先 a で書く
    show(&mut state, "0", 2);
    assert_eq!(now(&mut state, "0").color, RED);
    show(&mut state, "0", 3);
    assert_eq!(now(&mut state, "0").color, RED);
}

// ---- シェルの切替

#[test]
fn shell_switch_points_owner_at_the_new_default_with_the_spec() {
    let mut state = state();
    show(&mut state, "0", 0);
    red(&mut state, "0");

    // 同じ表: 既定 a（スコープに従う）。
    state.set_box_traits(traits());
    state.set_box_index(folded().0.clone());
    assert_eq!(shared(&state, "0"), bx("a"));
    assert_eq!(now(&mut state, "0").color, RED);

    // 既定が箱に閉じる箱 x の表: 持ち主は普通のバルーン、x は自分の既定。
    state.set_box_traits(traits());
    state.set_box_index(BTreeMap::from([(0, vec![name("x"), name("a")])]));
    assert_eq!(state.destination(&key("0")), bx("x"));
    assert_eq!(shared(&state, "0"), TextPlace::Balloon);
    assert_eq!(now(&mut state, "0"), default_of(&bx("x")));
    state.apply_cue(&select("0", "a"));
    assert_eq!(now(&mut state, "0").color, RED);

    // 箱の無い表: 普通のバルーン。
    state.set_box_index(BTreeMap::new());
    assert_eq!(shared(&state, "0"), TextPlace::Balloon);
    assert_eq!(now(&mut state, "0").color, RED);
}

// ---- 書いた文字と、文字の届く前の既定

#[test]
fn written_glyph_styles_never_change() {
    let mut state = state();
    show(&mut state, "0", 3);
    red(&mut state, "0");
    write(&mut state, "0", "ふ");
    show(&mut state, "0", 0);
    font(&mut state, "0", &["bold", "1"]);
    write(&mut state, "0", "あ");
    let balloon_ids = state
        .actor_state(&key("0"))
        .unwrap()
        .glyph_styles()
        .to_vec();
    let a_ids = state
        .place_state(&at("0", bx("a")))
        .unwrap()
        .glyph_styles()
        .to_vec();

    font(&mut state, "0", &["default"]);
    state.apply_cue(&select("0", "x"));
    blue(&mut state, "0");
    show(&mut state, "0", 2);
    show(&mut state, "0", 3); // 普通のバルーンへ空の指定が写る
    font(&mut state, "0", &["italic", "1"]);
    show(&mut state, "0", 0);

    assert_eq!(
        state.actor_state(&key("0")).unwrap().glyph_styles(),
        balloon_ids
    );
    assert_eq!(
        state.place_state(&at("0", bx("a"))).unwrap().glyph_styles(),
        a_ids
    );
    let f = glyph(&state, "0", TextPlace::Balloon, 0);
    assert_eq!(
        (f.color, f.bold, f.italic, f.height),
        (RED, false, false, 16.0)
    );
    let a = glyph(&state, "0", bx("a"), 0);
    assert_eq!(
        (a.color, a.bold, a.italic, a.height),
        (RED, true, false, 20.0)
    );

    // シェルの切替の後も、普通のバルーンの文字は書いたときの見た目。
    state.set_box_index(folded().0.clone());
    assert_eq!(glyph(&state, "0", TextPlace::Balloon, 0).color, RED);
}

#[test]
fn box_place_has_its_defaults_before_any_text() {
    let mut state = state();
    show(&mut state, "0", 1); // x（写しが走らないので場所はまだ無い）
    assert!(state.place_state(&at("0", bx("x"))).is_none());
    font(&mut state, "0", &["bold", "1"]);
    write(&mut state, "0", "x");
    let s = state.place_state(&at("0", bx("x"))).unwrap();
    assert_ne!(s.glyph_styles()[0], StyleId::DEFAULT);
    let g = glyph(&state, "0", bx("x"), 0);
    assert_eq!((g.height, g.color, g.bold), (30.0, (30, 0, 0), true));

    // 空でない写しで生まれる場所も、その箱の 2 層を持っている。
    show(&mut state, "0", 3);
    red(&mut state, "0");
    show(&mut state, "0", 2);
    let at_c = state.place_state(&at("0", bx("c"))).unwrap();
    assert_eq!(at_c.look_layers(), &layers_of(&bx("c")));
    assert_eq!(now(&mut state, "0").height, 40.0);
}

// ---- 箱の無い構成

#[test]
fn without_boxes_owner_never_leaves_balloon() {
    let mut state = TextLayerState::default();
    state.set_look_layers(&key("0"), layers_of(&TextPlace::Balloon));
    red(&mut state, "0");
    for outcome in [
        SurfaceKeyOutcome::Show(0),
        SurfaceKeyOutcome::Hide,
        SurfaceKeyOutcome::Show(1),
    ] {
        state.route_surface(&key("0"), outcome);
        assert_eq!(shared(&state, "0"), TextPlace::Balloon);
    }
    state.apply_cue(&select("0", "a"));
    assert_eq!(shared(&state, "0"), TextPlace::Balloon);
    assert_eq!(now(&mut state, "0").color, RED);
    assert!(
        state.actors.keys().all(|k| k.place == TextPlace::Balloon),
        "箱の場所は 1 つも生まれない"
    );
}

// ---- 選択肢とアンカーの印の上書き

/// 印の上書きは、ほかの `\f` と同じ分け方で箱へ付いていく（語の色は、行き先の既定で決まる）。
/// 書いた字の見た目には入らない。
#[test]
fn the_marker_override_goes_with_the_script_decoration() {
    let mut state = state();
    let marker = |state: &TextLayerState, place| {
        let s = state.place_state(&at("0", place)).expect("場所の状態");
        s.current_look().marker
    };
    font(&mut state, "0", &["cursorstyle", "underline"]);
    font(&mut state, "0", &["cursorbrushcolor", "disable"]);
    font(&mut state, "0", &["anchorvisitedstyle", "square"]);
    font(&mut state, "0", &["anchor.font.color", "disable"]);
    let own = marker(&state, TextPlace::Balloon);
    let disabled = |place: &TextPlace| Some(layers_of(place).disable.color);
    assert_eq!(own.choice.selected.brush, disabled(&TextPlace::Balloon));

    state.copy_script(&key("0"), &TextPlace::Balloon, &bx("a"));
    let carried = marker(&state, bx("a"));
    assert_eq!(carried.choice.selected.shape, own.choice.selected.shape);
    assert_eq!(carried.choice.selected.brush, disabled(&bx("a")));
    assert_eq!(
        carried.anchor.visited.shape,
        Some(crate::color::MarkerShape::Square)
    );
    assert_eq!(carried.anchor.font, disabled(&bx("a")));

    assert_eq!(now(&mut state, "0"), default_of(&TextPlace::Balloon));
}

/// 行き先が箱へ替わっても、先に足した選択肢の上書きは変わらない。後の選択肢は、箱の今の上書きを持つ。
#[test]
fn a_new_destination_leaves_the_earlier_choice_as_it_was() {
    let mut state = state();
    show(&mut state, "0", 3);
    font(&mut state, "0", &["cursorbrushcolor", "disable"]);
    let choice = |id| super::super::test_support::choice("0", id, "は");
    state.apply_cue(&choice("a"));
    show(&mut state, "0", 0);
    state.apply_cue(&choice("b"));
    for place in [TextPlace::Balloon, bx("a")] {
        let there = state.place_state(&at("0", place.clone())).expect("場所");
        let [span] = there.choices() else {
            panic!("{:?}", there.choices())
        };
        let disabled = layers_of(&place).disable.color;
        assert_eq!(
            span.marker.choice.selected.brush,
            Some(disabled),
            "{place:?}"
        );
    }
}

// ---- 差分の写し

/// 同じ手順を `REPLAY_ALL`（全部当て直す形）の偽／真で流し、（状態, 写しで当てた指定の数）を返す。
///
/// 普通のバルーンで 2 件 → 箱 a へ写す → 普通のバルーンで所有外のキーと不正な指定を含む 3 件 →
/// もう 1 度箱 a へ写す。
fn copy_twice(replay_all: bool) -> (TextLayerState, usize) {
    use super::{COPIED_SPECS, REPLAY_ALL};
    REPLAY_ALL.with(|c| c.set(replay_all));
    COPIED_SPECS.with(|c| c.set(0));
    let mut state = TextLayerState::default();
    font(&mut state, "0", &["bold", "1"]);
    font(&mut state, "0", &["italic", "1"]);
    state.copy_script(&key("0"), &TextPlace::Balloon, &bx("a"));
    font(&mut state, "0", &["align", "right"]);
    font(&mut state, "0", &["height", "+4"]);
    font(&mut state, "0", &["bold", "x"]);
    state.copy_script(&key("0"), &TextPlace::Balloon, &bx("a"));
    let copied = COPIED_SPECS.with(|c| c.get());
    REPLAY_ALL.with(|c| c.set(false));
    (state, copied)
}

#[test]
fn copy_applies_only_the_tail_and_matches_the_replay_all_copy() {
    let (diff, diff_copied) = copy_twice(false);
    let (all, all_copied) = copy_twice(true);
    assert_eq!(diff_copied, 2 + 2, "2 回目の写しは後ろの 2 件だけを当てる");
    assert_eq!(all_copied, 2 + 4, "前の作りは 2 回目も 4 件全部を当てる");

    let a = at("0", bx("a"));
    let (got, want) = (
        &diff.place_state(&a).unwrap().decor,
        &all.place_state(&a).unwrap().decor,
    );
    assert_eq!(
        got, want,
        "先の装飾状態（見た目・指定の列・所有外のキー・記録）は前の作りと同じ"
    );
    assert_eq!(got.unowned.get("align"), Some(&vec!["right".to_owned()]));
    assert!(!got.warned.is_empty(), "記録済みの印は先へ届く");
    let src = &diff
        .place_state(&at("0", TextPlace::Balloon))
        .unwrap()
        .decor;
    assert!(src.warned.is_empty(), "記録済みの印は動かす（複製しない）");
    assert_eq!(src.applied, got.applied);
    assert_eq!(src.current, got.current, "同じ 2 層なら同じ見た目");
}

/// 一括の戻しで系列が替わった後の写しは、先を元の土台から作り直して元の指定を全部当てる。
#[test]
fn copy_after_reset_rebuilds_from_the_base() {
    use super::COPIED_SPECS;
    let mut state = TextLayerState::default();
    font(&mut state, "0", &["bold", "1"]);
    state.copy_script(&key("0"), &TextPlace::Balloon, &bx("a"));
    font(&mut state, "0", &["disable"]);
    font(&mut state, "0", &["italic", "1"]);
    COPIED_SPECS.with(|c| c.set(0));
    state.copy_script(&key("0"), &TextPlace::Balloon, &bx("a"));
    assert_eq!(COPIED_SPECS.with(|c| c.get()), 1, "新しい系列の 1 件だけ");
    let got = &state.place_state(&at("0", bx("a"))).unwrap().decor;
    let src = &state
        .place_state(&at("0", TextPlace::Balloon))
        .unwrap()
        .decor;
    assert_eq!(got.applied, src.applied);
    assert_eq!(got.current, src.current);
    assert!(!got.current.bold, "前の系列の指定は残らない");
    assert!(got.current.italic);
}
