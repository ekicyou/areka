// =============================================================================
// 話し始めに手前へ出す相が読む「字が見えている」の条件
//
// 親（`frame_shell_box_integration_tests.rs`）の `Cage`——実 emo2 fixture ＋ 実 GPU で本番の
// `frame_system` を回す檻——で、箱（シェル内バルーン）に字が出たフレームと、字の数は在るのに
// バルーンの窓が見えていないフレームを作り、帯の指令の列（`WindowBandQueue`）を見る。
//
// 時刻はすべて注入（`FrameTime`）で、実時間の待機は用いない。
// =============================================================================

use areka_runtime::frame::window_state::test_support::{all_windows, queue_in, queue_text};
use dola::time::testing::at_ms;
use wintf::ecs::WindowHidden;
use wintf::ecs::window::{BandOp, WindowBandQueue};

use super::*;

impl Cage {
    /// 1 フレーム回し、積まれた帯の指令の数を返して列を空にする（全部の窓への `Raise` だけを認める）。
    fn raises(&mut self) -> usize {
        self.frame();
        let windows = all_windows(&self._gw);
        let queued = queue_in(&self.world).unwrap_or_else(|| queue_text(&[]));
        self.world.insert_resource(WindowBandQueue::default());
        (0..3)
            .find(|&n| queued == queue_text(&vec![(BandOp::Raise, &windows[..]); n]))
            .unwrap_or_else(|| panic!("席の全部の窓への Raise ではない: {queued}"))
    }

    /// 箱のあるサーフェスで、scope 0 の新しい台本を字つきで始める。
    fn start_box_talk(&self, text: &str) {
        self.cue(0, CueCommand::ClearAll);
        self.picture(0, BOX_SURFACE_ID);
        self.surface(0, BOX_SURFACE);
        self.text(0, text);
    }
}

/// 箱に字が出たフレームで 1 回だけ出す。普通のバルーンの窓は見えていないままである。
#[test]
fn a_talk_raises_once_in_the_frame_its_text_shows_in_a_shell_box() {
    let mut cage = Cage::boot(SHELL, &[0]);
    assert_eq!(cage.raises(), 0, "前提: 話していない間は出さない");

    cage.start_box_talk("あい");
    let mut raised = Vec::new();
    while cage.shown_boxes(0).is_empty() {
        assert!(raised.len() < 3, "箱に字が出ない");
        raised.push(cage.raises());
    }
    assert_eq!(raised.pop(), Some(1), "箱に字が出たフレーム");
    assert!(raised.iter().all(|&n| n == 0), "字の前: {raised:?}");
    assert_eq!(cage.window_visible(0), Some(false), "窓は見えていない");
    assert_eq!(cage.raises(), 0, "次のフレーム");
}

/// キャラクターの窓が隠れている間は、箱に字が出ていても出さない。
#[test]
fn a_shell_box_on_a_hidden_character_window_does_not_raise() {
    let mut cage = Cage::boot(SHELL, &[0]);
    let character = cage._gw.char_window(0).unwrap();
    cage.world.entity_mut(character).insert(WindowHidden);

    cage.start_box_talk("あい");
    assert_eq!((cage.raises(), cage.raises()), (0, 0));
    assert_eq!(cage.shown_boxes(0), vec!["talk".to_owned()], "前提");
    assert!(cage.world.get::<WindowHidden>(character).is_some(), "前提");

    cage.world.entity_mut(character).remove::<WindowHidden>();
    assert_eq!(cage.raises(), 1, "字が残ったまま出た");
}

/// 字の数は在っても、バルーンの窓が見えていなければ出さない（利用者が最初の字の前に止めた台本は、
/// 時刻が進むと字の数だけが増え、窓は出ない）。
#[test]
fn glyphs_on_a_balloon_that_is_not_visible_do_not_raise() {
    let mut cage = Cage::boot(SHELL, &[0]);
    cage.picture(0, PLAIN_SURFACE_ID);
    cage.surface(0, PLAIN_SURFACE);
    cage.cue(0, CueCommand::ClearAll);
    cage.wiring()
        .runtime()
        .borrow_mut()
        .apply_cue(&TalkCue::scheduled(
            at_ms(6_000),
            dola::TimeSpan::ZERO,
            ActorKey::from("0"),
            CueCommand::Text("う".into()),
            dola::TimeSpan::ZERO,
        ));
    cage.lifecycle_tx
        .send(TalkLifecycleSignal::UserBreak { at: at_ms(5_000) })
        .expect("受信端は結線資源が保持している");
    assert_eq!(cage.raises(), 0, "字の前");

    cage.world.insert_resource(FrameTime(at_ms(6_000)));
    assert_eq!(cage.raises(), 0);
    let glyphs = cage.wiring().runtime().borrow().balloon_shown_glyphs(
        &ActorKey::from("0"),
        cage.picture_id(0),
        at_ms(6_000),
    );
    assert_eq!(
        (glyphs, cage.window_visible(0), cage.shown_boxes(0).len()),
        (1, Some(false), 0),
        "前提: 字の数は在り、窓は見えておらず、箱にも出ていない"
    );
    let balloon = cage._gw.balloon_window(0).unwrap();
    assert!(cage.world.get::<WindowHidden>(balloon).is_none(), "前提");
}
