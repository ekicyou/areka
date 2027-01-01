//! 毎フレームの箱の同期。
//!
//! 置き場所は結線が渡す「シェルの窓がいま表示している絵の番号」だけから導く。台本の `\s` は文字の行き先だけを決める。
//!
//! 面はここでは作らない（箱の面の提示は `actor_box_present_tests.rs`）ので、ここでは「登録の状態」（装着先・配置の入力・
//! 置き場所）で見る。`World` は予約スロットの entity を得るためだけに使い、COM は使わない。
//! 箱の束はテストの中に持つ surfaces.txt の文面を畳んで作る（検体は読まない）。

use areka_emo_compose::{BoxLayout, BoxPlacement};
use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::World;
use dola::cue::{ActorKey, CueCommand, TalkCue};
use dola::time::testing::ms;
use log_capture_kit::{CapturedEvent, capture};

use super::test_support::{
    COARSE_WRAP_MESSAGE, FONT_HEIGHT_ZERO, IGNORED_ORIGIN_MESSAGE, MARKER_FALLBACK_MESSAGE,
    box_layout, box_name, capture_checked, cue, emote, fake_resolver, items_at, physical,
    spawn_reserved_slot, text,
};
use super::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding};
use crate::draw::DEFAULT_BALLOON_BACKGROUND;
use crate::place::{PlaceKey, TextPlace};
use crate::state::{TextItem, TextLayerConfig};

/// サーフェス 0 は箱 a・b、1 は a を別の位置に、2 は b だけ、3 は a をサーフェスからはみ出す位置に置く。
/// 4 は箱を持たない（画像だけのサーフェス）。
const SHELL: &str = "\
balloon.a
{
size,100,50
validrect.left,10
validrect.right,-20
origin.x,-30
}
balloon.b
{
size,60,40
}
surface0
{
element1,balloon,a,10,20
element2,balloon,b,0,100
}
surface1
{
element1,balloon,a,30,40
}
surface2
{
element1,balloon,b,0,0
}
surface3
{
element1,balloon,a,150,0
}
";

/// シェルの窓のサーフェスの画像の大きさ（はみ出しの判定に使う native 原寸）。
pub(super) const SHELL_IMAGE: (u32, u32) = (200, 300);

/// はみ出しの警告の文言（発行点と 1 文字も違わないこと）。
pub(super) const OVERFLOW_MESSAGE: &str = "箱がサーフェスの画像からはみ出している——採ったうえで、はみ出した部分は窓の端まで（余白が在ればその内側まで）見える";

/// 登録したときの記録の文言（同じ置き場所で何もしないことを数えるのに使う）。
const REGISTER_MESSAGE: &str = "箱の置き場所を登録した（面は次の提示で作る）";

pub(super) fn layout() -> BoxLayout {
    box_layout(SHELL)
}

pub(super) fn select(actor: &str, name: &str) -> TalkCue {
    cue(
        actor,
        ms(0),
        CueCommand::BalloonSurface {
            key: name.to_owned(),
        },
    )
}

pub(super) struct Fixture {
    pub(super) world: World,
    pub(super) rt: TextLayerRuntime,
    pub(super) layout: BoxLayout,
    pub(super) window: Entity,
    pub(super) slot: Entity,
    /// シェルの窓がいま表示している絵の番号（結線が表示層から照会して渡す値・非表示は `None`）。
    pub(super) picture: Option<u32>,
}

pub(super) fn fixture() -> Fixture {
    let mut world = World::new();
    let (window, slot) = spawn_reserved_slot(&mut world);
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let layout = layout();
    rt.set_box_layout(&mut world, layout.clone(), fake_resolver(), vec![]);
    Fixture {
        world,
        rt,
        layout,
        window,
        slot,
        picture: None,
    }
}

impl Fixture {
    pub(super) fn shell(&self, scale: f32) -> TextSlotBinding {
        TextSlotBinding::new(
            self.slot,
            self.window,
            scale,
            physical(SHELL_IMAGE, scale),
            SHELL_IMAGE,
        )
    }

    /// 台本の `\s` と絵の差し替えの両方が届いた状態にする（`-1` は非表示）。
    pub(super) fn show(&mut self, key: &str) {
        self.rt.apply_cue(&emote("0", key));
        self.picture = key.parse().ok();
    }

    /// 箱の同期: 拡大率が `None` ならシェルの窓が未確立。絵の番号は [`Self::picture`] を渡す。
    pub(super) fn sync(&mut self, scale: Option<f32>) {
        let shell = scale.zip(self.picture).map(|(k, n)| (self.shell(k), n));
        self.rt
            .sync_box_bindings(&mut self.world, &[(ActorKey::from("0"), shell)]);
    }

    pub(super) fn key(&self, surface: u32, name: &str) -> PlaceKey {
        PlaceKey {
            actor: ActorKey::from("0"),
            place: TextPlace::Box(box_name(&self.layout, surface, name)),
        }
    }

    /// 登録済みの装着先と置き場所（無ければ `None`）。
    fn registered(&self, surface: u32, box_name: &str) -> Option<(TextSlotBinding, BoxPlacement)> {
        let key = self.key(surface, box_name);
        let binding = self.rt.routing.get(&key).copied();
        let site = self.rt.box_sites.get(&key).cloned();
        assert_eq!(
            binding.is_some(),
            self.rt.layout_input.contains_key(&key),
            "装着先と配置の入力は対で登録する"
        );
        assert_eq!(
            binding.is_some(),
            site.is_some(),
            "装着先と置き場所は対で登録する"
        );
        binding.zip(site)
    }

    fn items(&self, surface: u32, name: &str) -> Vec<TextItem> {
        items_at(&self.rt, "0", self.key(surface, name).place)
    }
}

fn messages(events: &[CapturedEvent], message: &str) -> usize {
    events.iter().filter(|e| e.message() == message).count()
}

/// 文字を持つ箱だけが登録される。置き場所が同じなら何度呼んでも登録し直さない。
#[test]
fn only_boxes_with_text_register_and_same_placement_is_a_no_op() {
    let mut f = fixture();
    f.show("0");
    f.sync(Some(1.0));
    assert_eq!(f.registered(0, "a"), None, "文字の無い箱は登録しない");

    f.rt.apply_cue(&text("0", "あ"));
    let ((), events) = capture(|| f.sync(Some(1.0)));
    assert_eq!(messages(&events, REGISTER_MESSAGE), 1, "初めての登録");
    let (binding, site) = f.registered(0, "a").expect("文字を持つ箱 a");
    assert_eq!((site.element, site.x, site.y), (1, 10, 20));
    assert_eq!(binding.slot, f.slot, "差し込み口はシェルの窓のもの");
    assert_eq!(binding.window, f.window);
    assert_eq!(
        binding.image_size,
        (100, 50),
        "箱の大きさを画像の大きさとして持つ"
    );
    assert_eq!(f.registered(0, "b"), None, "文字の無い箱 b は登録しない");

    let ((), events) = capture_checked(|| {
        f.sync(Some(1.0));
        f.sync(Some(1.0));
    });
    assert_eq!(
        messages(&events, REGISTER_MESSAGE),
        0,
        "置き場所が同じなら登録し直さない"
    );
    assert_eq!(f.registered(0, "a").map(|r| r.1), Some(site));
}

/// 配置の入力は普通のバルーンと同じ式で、箱の大きさを画像の大きさとし、背景は白。
/// `validrect`・`origin` の負の値は箱の反対側の端からの距離のまま通る。
#[test]
fn layout_input_uses_the_box_size_as_the_image_size_with_white_background() {
    let mut f = fixture();
    f.show("0");
    f.rt.apply_cue(&text("0", "あ"));
    f.sync(Some(1.0));

    let key = f.key(0, "a");
    let def = f
        .layout
        .def(&box_name(&f.layout, 0, "a"))
        .expect("a の定義");
    let expected = ResolvedBalloonText::resolve_with_background(
        &def.model,
        def.size,
        DEFAULT_BALLOON_BACKGROUND,
    );
    assert_eq!(f.rt.layout_input.get(&key), Some(&expected));
    let region = expected.region;
    assert_eq!(region.left(), 10.0, "validrect.left は箱の左上から");
    assert_eq!(
        region.right(),
        80.0,
        "validrect.right の負の値は箱の右端から（100−20）"
    );
    assert_eq!(region.top(), 0.0, "書かれていない validrect.top は箱の上端");
    assert_eq!(
        region.bottom(),
        50.0,
        "書かれていない validrect.bottom は箱の下端"
    );
}

/// 拡大率が変わると登録が作り直される。文字の進み具合は保たれる。
#[test]
fn scale_change_rebuilds_the_registration_and_keeps_text() {
    let mut f = fixture();
    f.show("0");
    f.rt.apply_cue(&text("0", "あい"));
    f.sync(Some(1.0));
    let before = f.registered(0, "a").expect("登録済み").0;

    let ((), events) = capture(|| f.sync(Some(2.0)));
    assert_eq!(messages(&events, REGISTER_MESSAGE), 1, "作り直す");
    let after = f.registered(0, "a").expect("登録済み").0;
    assert_ne!(before, after);
    assert_eq!(after.scale, 2.0);
    assert_eq!(
        after.surface_size,
        (200, 100),
        "物理寸は箱の大きさ × 拡大率"
    );
    assert_eq!(
        after.image_size,
        (100, 50),
        "画像の大きさは拡大率に依らない"
    );
    assert_eq!(
        f.items(0, "a"),
        vec![TextItem::glyph("あ"), TextItem::glyph("い")],
        "文字の進み具合は保つ"
    );
}

/// 同じ名前の箱が新しい絵にあれば、その位置で登録し直す。置き場所を動かすのは
/// 渡された絵の番号で、台本の `\s` の cue は要らない。
#[test]
fn same_name_on_the_next_surface_moves_the_registration() {
    let mut f = fixture();
    f.show("0");
    f.rt.apply_cue(&text("0", "あ"));
    f.sync(Some(1.0));

    f.picture = Some(1);
    f.sync(Some(1.0));
    let (_, site) = f.registered(1, "a").expect("新しい絵の a");
    assert_eq!((site.x, site.y), (30, 40), "新しい絵での位置");
    assert_eq!(f.items(1, "a"), vec![TextItem::glyph("あ")]);
}

/// 台本の `\s` の cue だけでは登録は動かない。絵の番号が同じなら、受け取った番号が箱の無い面・
/// 別の置き場所の面・非表示のどれでも、登録はそのまま。
#[test]
fn surface_cue_alone_does_not_move_the_registration() {
    let mut f = fixture();
    f.show("0");
    f.rt.apply_cue(&text("0", "あ"));
    f.sync(Some(1.0));
    let before = f.registered(0, "a").expect("絵 0 の a");

    for key in ["1", "4", "-1"] {
        f.rt.apply_cue(&emote("0", key));
        let ((), events) = capture_checked(|| f.sync(Some(1.0)));
        assert_eq!(
            messages(&events, REGISTER_MESSAGE),
            0,
            "\\s[{key}] の cue だけでは登録し直さない"
        );
        assert_eq!(
            f.registered(0, "a"),
            Some(before.clone()),
            "\\s[{key}] の cue だけでは絵 0 の置き場所のまま"
        );
    }
}

/// 絵の番号だけが替われば cue が無くても登録が動き・外れ・戻る。
/// 文字の進み具合は保たれる。
#[test]
fn picture_number_alone_moves_unregisters_and_restores() {
    let mut f = fixture();
    f.show("0");
    f.rt.apply_cue(&text("0", "あ"));
    f.rt.apply_cue(&select("0", "b"));
    f.rt.apply_cue(&text("0", "い"));
    f.sync(Some(1.0));

    // 絵 1 には a だけが別の位置に在る: a は動き、b は外れる。
    f.picture = Some(1);
    f.sync(Some(1.0));
    let (_, a_site) = f.registered(1, "a").expect("絵 1 の a");
    assert_eq!((a_site.x, a_site.y), (30, 40), "動く");
    assert_eq!(f.registered(0, "b"), None, "絵 1 に無い b は外れる");

    // 箱の無い絵 4: どれも外れる。
    f.picture = Some(4);
    f.sync(Some(1.0));
    assert!(f.rt.box_sites.is_empty(), "箱の無い絵では何も登録しない");

    // 絵 0 へ戻る: 保持していた文字ごと戻る。
    f.picture = Some(0);
    f.sync(Some(1.0));
    let (_, a_site) = f.registered(0, "a").expect("絵 0 の a");
    assert_eq!((a_site.x, a_site.y), (10, 20), "戻る");
    assert!(f.registered(0, "b").is_some());
    assert_eq!(f.items(0, "a"), vec![TextItem::glyph("あ")]);
    assert_eq!(f.items(0, "b"), vec![TextItem::glyph("い")]);
}

/// 差し込み口があっても絵の番号が無ければ（絵が非表示）登録を外す。文字は残る。
#[test]
fn no_picture_number_unregisters_and_keeps_text() {
    let mut f = fixture();
    f.show("0");
    f.rt.apply_cue(&text("0", "あ"));
    f.sync(Some(1.0));
    assert!(f.registered(0, "a").is_some());

    // 台本の `\s` は絵 0 のまま、絵だけが隠れる。
    f.picture = None;
    f.sync(Some(1.0));
    assert_eq!(f.registered(0, "a"), None, "絵の番号が無い");
    assert_eq!(f.items(0, "a"), vec![TextItem::glyph("あ")], "文字は残る");

    f.picture = Some(0);
    f.sync(Some(1.0));
    assert!(f.registered(0, "a").is_some(), "絵が出れば戻る");
}

/// 名前が外れた箱は登録が片付き文字は残り、戻ると登録し直されて文字の進み具合が保たれる。今の行き先ではない箱も、文字を持てば新しいサーフェスで登録される。
#[test]
fn box_leaving_the_surface_is_unregistered_and_comes_back_with_its_text() {
    let mut f = fixture();
    f.show("0");
    f.rt.apply_cue(&text("0", "あ"));
    f.rt.apply_cue(&select("0", "b"));
    f.rt.apply_cue(&text("0", "い"));
    f.sync(Some(1.0));
    assert!(f.registered(0, "a").is_some() && f.registered(0, "b").is_some());

    // サーフェス 2 には b だけ: a は片付き、行き先でない b も登録されたまま。
    f.show("2");
    f.sync(Some(1.0));
    assert_eq!(f.registered(0, "a"), None, "名前が外れた箱は片付ける");
    assert_eq!(f.items(0, "a"), vec![TextItem::glyph("あ")], "文字は残る");
    let (_, b_site) = f.registered(2, "b").expect("b はサーフェス 2 にもある");
    assert_eq!((b_site.x, b_site.y), (0, 0));

    // 箱の無い（表に無い）サーフェス 4 と非表示: どの箱も片付く。
    f.show("4");
    f.sync(Some(1.0));
    assert_eq!(f.registered(0, "b"), None);
    f.show("-1");
    f.sync(Some(1.0));
    assert!(f.rt.box_sites.is_empty(), "非表示では何も登録しない");

    // 戻る: 保持していた文字ごと登録し直す。
    f.show("0");
    f.sync(Some(1.0));
    assert!(f.registered(0, "a").is_some() && f.registered(0, "b").is_some());
    assert_eq!(f.items(0, "a"), vec![TextItem::glyph("あ")]);
    assert_eq!(f.items(0, "b"), vec![TextItem::glyph("い")]);
}

/// 箱を隠す印が立っている、またはシェルの窓が未確立なら登録しない（文字は残る）。
#[test]
fn hidden_scope_or_missing_shell_window_unregisters() {
    let mut f = fixture();
    f.show("0");
    f.rt.apply_cue(&text("0", "あ"));
    f.sync(None);
    assert_eq!(f.registered(0, "a"), None, "シェルの窓が未確立");

    f.sync(Some(1.0));
    assert!(f.registered(0, "a").is_some());
    f.rt.hide_boxes(&ActorKey::from("0"));
    f.sync(Some(1.0));
    assert_eq!(f.registered(0, "a"), None, "隠す印が立っている");
    assert_eq!(f.items(0, "a"), vec![TextItem::glyph("あ")], "文字は残る");

    // 渡されないスコープもシェルの窓が未確立と同じ。
    f.rt.hidden_boxes.clear();
    f.sync(Some(1.0));
    assert!(f.registered(0, "a").is_some());
    f.rt.sync_box_bindings(&mut f.world, &[]);
    assert_eq!(f.registered(0, "a"), None, "渡されないスコープ");
}

/// 箱の束を差し替えると登録も片付く。
#[test]
fn replacing_the_bundle_drops_registrations() {
    let mut f = fixture();
    f.show("0");
    f.rt.apply_cue(&text("0", "あ"));
    f.sync(Some(1.0));
    assert!(!f.rt.box_sites.is_empty());

    f.rt.set_box_layout(&mut f.world, layout(), fake_resolver(), vec![]);
    assert!(f.rt.box_sites.is_empty(), "置き場所の登録は残らない");
    assert!(
        f.rt.routing.keys().all(|k| k.place == TextPlace::Balloon),
        "箱の装着先は残らない"
    );
}

/// はみ出す置き場所は採ったうえで、最初に面にするとき 1 度だけ警告する（サーフェス番号・名前・
/// 箱の四角・サーフェスの大きさ）。収まる置き場所は警告しない。
#[test]
fn overflowing_box_is_kept_and_warned_once() {
    let mut f = fixture();
    f.show("0");
    f.rt.apply_cue(&text("0", "あ"));
    let ((), events) = capture_checked(|| f.sync(Some(1.0)));
    assert_eq!(
        messages(&events, OVERFLOW_MESSAGE),
        0,
        "収まる箱は警告しない"
    );

    f.show("3");
    let ((), events) = capture(|| f.sync(Some(1.0)));
    let warns: Vec<&CapturedEvent> = events
        .iter()
        .filter(|e| e.message() == OVERFLOW_MESSAGE)
        .collect();
    assert_eq!(warns.len(), 1, "1 度だけ");
    let warn = warns[0];
    assert_eq!(warn.level, tracing::Level::WARN);
    assert_eq!(warn.field("surface"), Some("3"));
    assert_eq!(warn.field_str("name"), Some("a"));
    assert_eq!(warn.field("rect"), Some("(150, 0, 100, 50)"));
    assert_eq!(warn.field("surface_size"), Some("(200, 300)"));
    assert!(f.registered(3, "a").is_some(), "はみ出しても採る");

    // 離れて戻っても、拡大率が変わって作り直しても 2 度目は出さない。
    f.show("0");
    f.sync(Some(1.0));
    f.show("3");
    let ((), events) = capture_checked(|| {
        f.sync(Some(1.0));
        f.sync(Some(2.0));
    });
    assert_eq!(messages(&events, OVERFLOW_MESSAGE), 0, "2 度目は出さない");
}

/// はみ出しの判定は拡大率に依らず native 原寸どうしで比べる。
/// k=2.0 で初めて面にする: 物理寸の箱（200×100）を native のサーフェス（200×300）と比べると
/// 収まるサーフェス 0 の a（右端 10+200=210）が誤って警告になり、native の箱を物理寸のサーフェス
/// （400×600）と比べるとはみ出すサーフェス 3 の a（右端 250）が警告されなくなる。
#[test]
fn overflow_is_judged_in_native_size_even_at_double_scale() {
    let mut f = fixture();
    f.show("0");
    f.rt.apply_cue(&text("0", "あ"));
    let ((), events) = capture(|| f.sync(Some(2.0)));
    assert_eq!(messages(&events, REGISTER_MESSAGE), 1, "k=2.0 で初めて登録");
    assert_eq!(
        messages(&events, OVERFLOW_MESSAGE),
        0,
        "native で収まる箱は k=2.0 でも警告しない"
    );

    f.show("3");
    let ((), events) = capture(|| f.sync(Some(2.0)));
    let warns: Vec<&CapturedEvent> = events
        .iter()
        .filter(|e| e.message() == OVERFLOW_MESSAGE)
        .collect();
    assert_eq!(warns.len(), 1, "native ではみ出す箱は k=2.0 でも警告する");
    assert_eq!(
        warns[0].field("rect"),
        Some("(150, 0, 100, 50)"),
        "箱の四角は native 原寸"
    );
    assert_eq!(
        warns[0].field("surface_size"),
        Some("(200, 300)"),
        "サーフェスの大きさは native 原寸"
    );
}

/// 箱の面を窓の子のどこへ挿すか: 差し込み口の直後（面を持つ箱が他に無いとき）。
/// 差し込み口が窓の子に無ければ挿す位置は無い。
#[test]
fn box_child_index_is_right_after_the_slot() {
    let mut f = fixture();
    f.show("0");
    f.rt.apply_cue(&text("0", "あ"));
    f.sync(Some(1.0));
    let key = f.key(0, "a");
    let picture = f.world.spawn_empty().id();
    let other = f.world.spawn_empty().id();
    assert_eq!(
        f.rt.box_child_index(&[other, f.slot, picture], &key),
        Some(2)
    );
    assert_eq!(f.rt.box_child_index(&[other, picture], &key), None);
    assert_eq!(
        f.rt.box_child_index(&[f.slot], &f.key(0, "b")),
        None,
        "登録されていない箱"
    );
}

/// 折り返しの基準が範囲の外（95 > 右辺 80）で、`origin.x`（0）が範囲（10〜80）の外の箱 c。
/// サーフェス 0 と 1 で置き場所が違う。
const COARSE_BOX_SHELL: &str = "\
balloon.c
{
size,100,50
validrect.left,10
validrect.right,-20
wordwrappoint.x,-5
origin.x,0
}
surface0
{
element1,balloon,c,0,0
}
surface1
{
element1,balloon,c,10,10
}
";

/// 2 つの警告の（文言, 名前の欄, 成分の欄）。
fn definition_warnings(events: &[CapturedEvent]) -> Vec<(&str, Option<&str>, Option<&str>)> {
    events
        .iter()
        .filter(|e| e.message() == COARSE_WRAP_MESSAGE || e.message() == IGNORED_ORIGIN_MESSAGE)
        .map(|e| (e.message(), e.field_str("balloon"), e.field_str("key")))
        .collect()
}

/// 箱の定義の 2 つの警告は、名前の欄が `balloon.*`ブレスの名前で、箱の名前ごとに
/// 1 度だけ出る。登録し直し（拡大率の変化・置き場所の変化・名前が外れて戻る）では出さず、
/// 箱の束を受け取り直す（読み込み直す）ともう一度出す。
#[test]
fn box_definition_warnings_name_the_brace_and_fire_once_per_box_name() {
    let layout = box_layout(COARSE_BOX_SHELL);
    let mut f = fixture();
    f.rt.set_box_layout(&mut f.world, layout.clone(), fake_resolver(), vec![]);
    f.layout = layout.clone();
    f.show("0");
    f.rt.apply_cue(&text("0", "あ"));

    let ((), events) = capture(|| f.sync(Some(1.0)));
    assert_eq!(
        definition_warnings(&events),
        vec![
            (COARSE_WRAP_MESSAGE, Some("c"), None),
            (IGNORED_ORIGIN_MESSAGE, Some("c"), Some("origin.x")),
        ],
        "最初の登録で 2 つの警告を、名前の欄をブレスの名前にして出す"
    );

    let ((), events) = capture(|| {
        f.sync(Some(2.0));
        f.show("1");
        f.sync(Some(2.0));
        f.show("-1");
        f.sync(Some(2.0));
        f.show("0");
        f.sync(Some(1.0));
    });
    assert_eq!(
        messages(&events, REGISTER_MESSAGE),
        3,
        "登録し直しは起きている"
    );
    assert_eq!(
        definition_warnings(&events),
        vec![],
        "登録し直しでは 2 度目を出さない"
    );

    f.rt.set_box_layout(&mut f.world, layout, fake_resolver(), vec![]);
    f.show("0");
    f.rt.apply_cue(&text("0", "あ"));
    let ((), events) = capture(|| f.sync(Some(1.0)));
    assert_eq!(
        definition_warnings(&events).len(),
        2,
        "箱の束を受け取り直すと（読み込み 1 回につき）もう一度出す"
    );
}

// ══ 箱の印の定義の警告は箱の名前ごとに 1 度 ══

/// 選択肢とアンカーの知らない形状・描けない描画方法を書いた箱 r。
const ROP_BOX_SHELL: &str = "\
balloon.r
{
size,100,50
cursor.style,squre
cursor.notselect.style,sqare
cursor.blendmethod,mergepennot
anchor.style,squre
anchor.notselect.style,sqare
anchor.visited.style,squar
anchor.blendmethod,xor
}
surface0
{
element1,balloon,r,0,0
}
";

/// 箱の定義で、最初の登録に項目ごとに 1 件（`balloon` の欄は箱の名前）、
/// 外して付け直しても 0 件、箱の束を差し替えた後の登録で 1 件。
#[test]
fn box_marker_fallback_warns_once_per_box_name() {
    let layout = box_layout(ROP_BOX_SHELL);
    let mut f = fixture();
    f.rt.set_box_layout(&mut f.world, layout.clone(), fake_resolver(), vec![]);
    f.layout = layout.clone();
    f.show("0");
    f.rt.apply_cue(&text("0", "あ"));

    let ((), events) = capture(|| f.sync(Some(1.0)));
    let warns: Vec<&CapturedEvent> = events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN && e.message() == MARKER_FALLBACK_MESSAGE)
        .collect();
    let fields: Vec<_> = warns
        .iter()
        .map(|e| ["balloon", "key", "value"].map(|name| e.field_str(name)))
        .collect();
    assert_eq!(
        fields,
        [
            ["r", "cursor.style", "squre"],
            ["r", "cursor.notselect.style", "sqare"],
            ["r", "cursor.blendmethod", "mergepennot"],
            ["r", "anchor.style", "squre"],
            ["r", "anchor.notselect.style", "sqare"],
            ["r", "anchor.visited.style", "squar"],
            ["r", "anchor.blendmethod", "xor"],
        ]
        .map(|it| it.map(Some)),
        "最初の登録で項目ごとに 1 件・名前の欄は箱の名前"
    );

    let ((), events) = capture(|| {
        f.show("-1");
        f.sync(Some(1.0));
        f.show("0");
        f.sync(Some(1.0));
        f.sync(Some(2.0));
    });
    assert_eq!(
        messages(&events, REGISTER_MESSAGE),
        2,
        "外して付け直す・作り直すの登録し直しは起きている"
    );
    assert_eq!(
        messages(&events, MARKER_FALLBACK_MESSAGE),
        0,
        "外して付け直しても 0 件"
    );

    f.rt.set_box_layout(&mut f.world, layout, fake_resolver(), vec![]);
    f.show("0");
    f.rt.apply_cue(&text("0", "あ"));
    let ((), events) = capture(|| f.sync(Some(1.0)));
    assert_eq!(
        messages(&events, MARKER_FALLBACK_MESSAGE),
        7,
        "箱の束を差し替えた後の登録で項目ごとに 1 件"
    );
}

// ══ 箱の解決は表を入れたときに名前ごとに 1 度だけ ══

/// 書体の高さ 0 の箱 z を、サーフェス 0 と 1 の別の位置に置く。
const ZERO_HEIGHT_BOX_SHELL: &str = "balloon.z
{
size,100,50
font.height,0
}
surface0
{
element1,balloon,z,0,0
}
surface1
{
element1,balloon,z,10,10
}
";

/// 書体の高さ 0 の箱は、表を入れたときに警告 1 件。隠して登録し直す・
/// 拡大率を変える・サーフェスを切り替えるの 3 つの登録し直しの後も 1 件のまま。
#[test]
fn box_resolution_warns_once_at_table_set_not_per_registration() {
    let layout = box_layout(ZERO_HEIGHT_BOX_SHELL);
    let mut f = fixture();
    let ((), events) = capture(|| {
        f.rt.set_box_layout(&mut f.world, layout.clone(), fake_resolver(), vec![]);
        f.layout = layout;
        f.show("0");
        f.rt.apply_cue(&text("0", "あ"));
        f.sync(Some(1.0));
        f.rt.hide_boxes(&ActorKey::from("0"));
        f.sync(Some(1.0));
        f.rt.hidden_boxes.clear();
        f.sync(Some(1.0));
        f.sync(Some(2.0));
        f.picture = Some(1);
        f.sync(Some(2.0));
    });
    assert_eq!(
        messages(&events, REGISTER_MESSAGE),
        4,
        "最初の登録と 3 つの登録し直しは起きている"
    );
    assert_eq!(
        messages(&events, FONT_HEIGHT_ZERO),
        1,
        "警告は表を入れたときの 1 件だけ"
    );
}

/// 近い辺（左 100−150＝−50）が画像の外へ解ける箱 n。
const NEAR_CLIPPED_BOX_SHELL: &str = "\
balloon.n
{
size,100,50
validrect.left,-150
}
surface0
{
element1,balloon,n,0,0
}
";

/// 近い辺を切った警告は箱の名前ごとに 1 度——登録し直しでは出さない。
#[test]
fn box_clipped_near_edge_warns_once_per_box_name() {
    let layout = box_layout(NEAR_CLIPPED_BOX_SHELL);
    let mut f = fixture();
    f.rt.set_box_layout(&mut f.world, layout.clone(), fake_resolver(), vec![]);
    f.layout = layout;
    f.show("0");
    f.rt.apply_cue(&text("0", "あ"));
    let clipped = |events: &[CapturedEvent]| {
        events
            .iter()
            .filter(|e| {
                e.field_str("key") == Some("validrect.left") && e.field_str("balloon") == Some("n")
            })
            .count()
    };

    let ((), events) = capture(|| f.sync(Some(1.0)));
    assert_eq!(clipped(&events), 1, "最初の登録で 1 件");
    let ((), events) = capture(|| {
        f.sync(Some(2.0));
        f.sync(Some(1.0));
    });
    assert_eq!(clipped(&events), 0, "登録し直しでは出さない");
}

/// 文字を持つ箱の置き場所が変わらないフレームの同期は確保しない。拡大率が変わったフレームは
/// 登録し直すので確保する（数が空で通らないことの較正）。
#[test]
fn same_placement_sync_with_box_text_allocates_nothing() {
    let session = alloc_count_kit::AllocSession::begin();
    let mut f = fixture();
    f.show("0");
    f.rt.apply_cue(&text("0", "あ"));
    let actor = ActorKey::from("0");
    let same = [(actor.clone(), Some((f.shell(1.0), 0)))];
    let rescaled = [(actor, Some((f.shell(2.0), 0)))];
    f.rt.sync_box_bindings(&mut f.world, &same);
    f.rt.sync_box_bindings(&mut f.world, &same);

    let ((), steady) = session.window(|| f.rt.sync_box_bindings(&mut f.world, &same));
    assert_eq!(steady.allocs, 0, "{steady:?}");
    assert_eq!(steady.reallocs, 0, "{steady:?}");

    let ((), moved) = session.window(|| f.rt.sync_box_bindings(&mut f.world, &rescaled));
    assert!(moved.allocs > 0, "{moved:?}");
    assert!(f.registered(0, "a").is_some(), "登録し直した箱 a");
}
