//! 台詞の切れ目と同じフレームにまた出た行を記録し直さないことの検査（実 GPU）。

use areka_sakura::contract::FONT_TAG_CARRIER;
use bevy_ecs::prelude::World;
use dola::TimeSpan;
use dola::cue::{ActorKey, CueCommand};
use dola::time::testing::{at_ms, ms};
use wintf::ecs::GraphicsCore;
use wintf::ecs::color::ComposeMode;

use super::test_support::{com_world, cue_at, geo_model, opaque_count, physical, read_back};
use super::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding, present_frame};
use crate::state::TextLayerConfig;
use crate::viewbox_draw::FAIL_ROW;
use crate::viewbox_draw::test_support::{require_hardware, same_pixels};

const IMAGE: (u32, u32) = (200, 120);
const K: f32 = 1.25;

/// 1 行ごとに中身の違うメニュー（色つきの字・色の行・下線と太字の行・選択肢 2 つ）。
#[derive(Clone, Copy)]
struct Menu {
    heading: &'static str,
    color: [&'static str; 3],
    ids: [&'static str; 2],
}

const MENU: Menu = Menu {
    heading: "なに\u{1f600}する",
    color: ["255", "0", "0"],
    ids: ["OnYes", "OnNo"],
};
const MENU_ROWS: u64 = 5;

struct Stage {
    world: World,
    rt: TextLayerRuntime,
    actor: ActorKey,
}

impl Stage {
    fn new(reveal: &str) -> Stage {
        let (world, window, slot) = com_world();
        require_hardware(world.resource::<GraphicsCore>());
        let actor = ActorKey::from("0");
        let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
        let model = geo_model().with_text_reveal_raw(Some(reveal.into()));
        rt.register_actor(
            actor.clone(),
            TextSlotBinding::new(slot, window, K, physical(IMAGE, K), IMAGE),
            ResolvedBalloonText::resolve(&model, IMAGE),
        );
        Stage { world, rt, actor }
    }

    fn cue(&mut self, at: u32, command: CueCommand) {
        self.rt
            .apply_cue(&cue_at("0", ms(at), command, TimeSpan::ZERO));
    }

    fn look(&mut self, at: u32, tokens: &[&str]) {
        let tokens = tokens.iter().map(|t| (*t).to_owned()).collect();
        self.cue(at, CueCommand::command_carrier(FONT_TAG_CARRIER, tokens));
    }

    /// 台詞の頭から `menu` を一度に出し、同じフレームで提示する。
    fn play(&mut self, at: u32, menu: Menu) {
        let line = CueCommand::NewLine { ratio: 1.0 };
        let [r, g, b] = menu.color;
        self.cue(at, CueCommand::ClearAll);
        self.cue(at, CueCommand::Text(menu.heading.into()));
        self.cue(at, line.clone());
        self.look(at, &["color", r, g, b]);
        self.cue(at, CueCommand::Text("いろの行".into()));
        self.cue(at, line.clone());
        self.look(at, &["default"]);
        self.look(at, &["underline", "1"]);
        self.look(at, &["bold", "1"]);
        self.cue(at, CueCommand::Text("かざりの行".into()));
        self.look(at, &["default"]);
        for (id, text) in menu.ids.into_iter().zip(["はい", "いいえ"]) {
            self.cue(at, line.clone());
            self.cue(
                at,
                CueCommand::Choice {
                    id: id.into(),
                    text: text.into(),
                    references: Vec::new(),
                },
            );
        }
        self.present(at + 1_000);
    }

    fn present(&mut self, at: u32) {
        present_frame(&mut self.rt, &mut self.world, at_ms(at.into())).expect("提示");
    }

    fn records(&self) -> u64 {
        self.rt.draw_stats(&self.actor).expect("統計").line_records
    }

    fn pixels(&mut self) -> Vec<u8> {
        let px = read_back(&self.rt, &mut self.world, &self.actor);
        assert!(opaque_count(&px) > 0, "何か描く");
        px
    }

    fn hit_ids(&self) -> Vec<String> {
        let rows = self.rt.choice_hit_rows(&self.actor);
        rows.iter().map(|row| row.id.clone()).collect()
    }
}

/// `stage` の画素が、`menu` を新しい場所へ初めて出したフレームと一致する。
fn assert_like_fresh(what: &str, stage: &mut Stage, menu: Menu) {
    let mut fresh = Stage::new("none");
    fresh.play(0, menu);
    let (want, got) = (fresh.pixels(), stage.pixels());
    let size = physical(IMAGE, K);
    same_pixels(what, size, ComposeMode::U8, &want, &got);
}

#[test]
fn the_same_menu_after_a_talk_boundary_records_nothing_and_stays_clickable() {
    let mut stage = Stage::new("none");
    stage.play(0, MENU);
    assert_eq!(stage.records(), MENU_ROWS, "初めては全部の行を記録する");
    let hits = stage.rt.choice_hit_rows(&stage.actor).to_vec();
    assert_eq!(stage.hit_ids(), MENU.ids);

    stage.play(2_000, MENU);
    assert_eq!(stage.records(), MENU_ROWS, "同じ行は記録し直さない");
    assert_eq!(stage.rt.choice_hit_rows(&stage.actor), hits, "当たる所");
    assert_like_fresh("同じ台詞", &mut stage, MENU);

    let ids = ["OnA", "OnB"];
    stage.play(4_000, Menu { ids, ..MENU });
    assert_eq!(stage.records(), MENU_ROWS, "見た目に出ない違い");
    assert_eq!(stage.hit_ids(), ids, "押すと今の台詞の選択肢が返る");
}

#[test]
fn only_the_changed_row_of_a_menu_is_recorded_after_a_talk_boundary() {
    let mut stage = Stage::new("none");
    stage.play(0, MENU);
    let heading = "なに\u{1f34e}する";
    let changed = Menu { heading, ..MENU };
    stage.play(2_000, changed);
    assert_eq!(stage.records(), MENU_ROWS + 1);
    assert_like_fresh("1 行だけ違う台詞", &mut stage, changed);
}

#[test]
fn a_row_whose_style_number_means_another_look_is_recorded_again() {
    let mut stage = Stage::new("none");
    stage.play(0, MENU);
    let color = ["0", "0", "255"];
    let blue = Menu { color, ..MENU };
    stage.play(2_000, blue);
    assert_eq!(stage.records(), MENU_ROWS + 1, "色の行だけ");
    assert_like_fresh("色だけ違う台詞", &mut stage, blue);

    // 比べる相手は、いつも直前に描いた台詞の見た目。
    stage.play(4_000, blue);
    assert_eq!(stage.records(), MENU_ROWS + 1, "同じ色の台詞");
    stage.play(6_000, MENU);
    assert_eq!(stage.records(), MENU_ROWS + 2, "前の色へ戻す台詞");
    assert_like_fresh("前の色の台詞", &mut stage, MENU);
}

#[test]
fn a_look_added_later_in_the_talk_is_known_at_the_next_boundary() {
    let mut stage = Stage::new("none");
    for at in [0, 2_000] {
        stage.cue(at, CueCommand::ClearAll);
        stage.cue(at, CueCommand::Text("あ".into()));
        stage.cue(at, CueCommand::NewLine { ratio: 1.0 });
        if at == 0 {
            stage.present(at + 100);
        }
        stage.look(at, &["color", "255", "0", "200"]);
        stage.cue(at + 200, CueCommand::Text("い".into()));
        stage.present(at + 1_000);
    }
    assert_eq!(stage.records(), 2, "途中で足した色の行も残す");
}

/// 薄れている途中の字を持つ行は、同じ濃さでまた出ても記録し直し、落ち着いた行は残す。
#[test]
fn a_row_in_progress_is_recorded_again_after_a_talk_boundary() {
    let talk = |stage: &mut Stage, at: u32| {
        stage.cue(at, CueCommand::ClearAll);
        stage.cue(at, CueCommand::Text("おちついた".into()));
        stage.cue(at, CueCommand::NewLine { ratio: 1.0 });
        stage.cue(at + 1_000, CueCommand::Text("とちゅう\u{1f600}".into()));
        stage.present(at + 1_200);
    };
    let mut stage = Stage::new("fade,400");
    talk(&mut stage, 0);
    assert_eq!(stage.records(), 2);
    let want = stage.pixels();
    talk(&mut stage, 3_000);
    assert_eq!(stage.records(), 3, "途中の行だけ");
    let (size, got) = (physical(IMAGE, K), stage.pixels());
    same_pixels("途中の行", size, ComposeMode::U8, &want, &got);
}

/// 消去のフレームの同期が途中の行で失敗したら、残すはずだった行も次のフレームで記録し直し、消去を 1 と数える。
#[test]
fn a_clear_whose_sync_failed_is_finished_by_the_next_frame() {
    let talk = |stage: &mut Stage, at: u32| {
        stage.cue(at, CueCommand::ClearAll);
        stage.cue(at, CueCommand::Text("おちついた".into()));
        stage.cue(at, CueCommand::NewLine { ratio: 1.0 });
        let (id, text, references) = ("OnYes".into(), "はい".into(), Vec::new());
        stage.cue(
            at,
            CueCommand::Choice {
                id,
                text,
                references,
            },
        );
        stage.cue(at, CueCommand::NewLine { ratio: 1.0 });
        stage.cue(at + 1_000, CueCommand::Text("とちゅう".into()));
    };
    let clears = |stage: &Stage| stage.rt.draw_stats(&stage.actor).expect("統計").full_clears;
    let mut stage = Stage::new("fade,400");
    talk(&mut stage, 0);
    stage.present(1_200);
    assert_eq!(stage.records(), 3);
    let (want, hits) = (
        stage.pixels(),
        stage.rt.choice_hit_rows(&stage.actor).to_vec(),
    );
    assert_eq!(stage.hit_ids(), ["OnYes"]);
    let cleared = clears(&stage);

    talk(&mut stage, 3_000);
    FAIL_ROW.set(Some(2));
    let failed = present_frame(&mut stage.rt, &mut stage.world, at_ms(4_200));
    FAIL_ROW.set(None);
    assert!(failed.is_err(), "途中の行の記録の失敗");
    assert_eq!((stage.records(), clears(&stage)), (3, cleared));

    stage.present(4_200);
    assert_eq!(stage.records(), 6, "全部の行を記録し直す");
    assert_eq!(clears(&stage), cleared + 1, "消去は 1 回");
    assert_eq!(stage.rt.choice_hit_rows(&stage.actor), hits, "当たる所");
    let (size, got) = (physical(IMAGE, K), stage.pixels());
    same_pixels("失敗の次のフレーム", size, ComposeMode::U8, &want, &got);
}
