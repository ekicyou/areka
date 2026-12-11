//! 押し出された行の薄れの結線層のテスト

use areka_sakura::contract::{ActorKey, CueCommand};
use dola::time::testing::{at_ms, ms};

use super::super::test_support::{
    balloon, box_layout, box_name, com_world, cue, emote, fake_resolver, geo_model,
};
use super::super::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding};
use super::present_frame;
use crate::draw::DEFAULT_BALLOON_BACKGROUND;
use crate::place::{PlaceKey, TextPlace};
use crate::reveal_fade::RevealMode;
use crate::state::TextLayerConfig;

const BALLOON_FADE: RevealMode = RevealMode::Fade(dola::time::TimeSpan::from_millis(300));

/// 普通のバルーン（スコープ 1）が `fade,300`、箱 a（スコープ 0）が `none` の定義で、同じ台本を出した 2 つの場所の解いた値。
/// 返すのは（普通のバルーンの値, 箱の値, 箱の定義を普通のバルーンの定義で解いた値）。
fn resolved_per_place() -> (RevealMode, RevealMode, RevealMode) {
    let balloon_model = geo_model().with_text_scroll_out_raw(Some("fade,300".into()));
    let source = "balloon.a\n{\nsize,100,50\ntext_scroll_out,none\n}\nsurface0\n{\nelement1,balloon,a,10,20\n}\n";
    let (mut world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let layout = box_layout(source);
    rt.set_box_layout(&mut world, layout.clone(), fake_resolver(), vec![]);
    rt.apply_cue(&emote("0", "0"));
    for scope in ["0", "1"] {
        rt.apply_cue(&cue(scope, ms(0), CueCommand::Text("あいう".into())));
    }
    let shell_size = (200u32, 300u32);
    let shell = TextSlotBinding::new(slot, window, 1.0, shell_size, shell_size);
    rt.sync_box_bindings(&mut world, &[(ActorKey::from("0"), Some((shell, 0)))]);
    let name = box_name(&layout, 0, "a");
    let def = layout.def(&name).expect("a の定義");
    rt.register_actor(
        ActorKey::from("1"),
        TextSlotBinding::new(slot, window, 1.0, def.size, def.size),
        ResolvedBalloonText::resolve_with_background(
            &balloon_model,
            def.size,
            DEFAULT_BALLOON_BACKGROUND,
        ),
    );
    present_frame(&mut rt, &mut world, at_ms(10)).expect("提示");
    let boxed = PlaceKey {
        actor: ActorKey::from("0"),
        place: TextPlace::Box(name),
    };
    let wrong_box = ResolvedBalloonText::resolve_with_background(
        &balloon_model,
        def.size,
        DEFAULT_BALLOON_BACKGROUND,
    );
    (
        rt.layout_input[&balloon("1")].scroll_out,
        rt.layout_input[&boxed].scroll_out,
        wrong_box.scroll_out,
    )
}

/// 同じ台本でも、場所ごとの定義の値に解ける（普通のバルーンは `fade,300`・箱は `none`）。箱にも普通のバルーンの値を使う形は別の答えになる。
#[test]
fn scroll_out_resolves_per_place_from_each_definition() {
    let (balloon_value, box_value, box_with_balloon_rule) = resolved_per_place();
    assert_eq!(balloon_value, BALLOON_FADE);
    assert_eq!(box_value, RevealMode::Instant);
    assert_ne!(box_value, box_with_balloon_rule);
}

/// キーの無い定義は薄れさせない。
#[test]
fn scroll_out_defaults_to_instant_without_the_key() {
    let resolved = ResolvedBalloonText::resolve_with_background(
        &geo_model(),
        (100, 50),
        DEFAULT_BALLOON_BACKGROUND,
    );
    assert_eq!(resolved.scroll_out, RevealMode::Instant);
}
