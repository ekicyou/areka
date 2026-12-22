//! 隠れたスコープへの追記を、台本から本番の経路で流す検査（普通のバルーンと箱の両方）。
//!
//! 字は 50ms ごとに現れる。前の台詞「あいうえおか」は、3 字が見えた 110ms で中断して隠す。

use areka_sakura::contract::{ActorKey, CueCommand, TalkCue};
use dola::TimePoint;
use dola::time::TimeSpan;
use dola::time::testing::ms;

use crate::actor::box_sync_tests::{SHELL_IMAGE, layout};
use crate::actor::lookahead_tests::{ANCHOR, Delivery, NINE_WIDE, Rig, Talk, char_by_char_model};
use crate::actor::test_support::{box_name, fake_resolver, pump_until_idle, spawn_reserved_slot};
use crate::actor::{AddedAppendText, TextSlotBinding};
use crate::place::{PlaceKey, TextPlace};
use crate::state::TextItem;

const FIRST: &str = "\\0\\s[0]あいうえおか";
/// 前の台詞の字がとうに出終わる時刻より後（`ANCHOR` からのミリ秒）。
const NEXT: u32 = 1_000;
/// その次の台本の始まり。
const THIRD: u32 = 2_000;

/// スコープ 0 の台詞が出る場所 1 つと、その場所が今出ているか。
struct Stage {
    rig: Rig,
    key: PlaceKey,
    shell: Option<TextSlotBinding>,
    count: usize,
    out: bool,
}

fn actor() -> ActorKey {
    ActorKey::from("0")
}

fn at(t: u32) -> TimePoint {
    ANCHOR + ms(t)
}

impl Stage {
    fn balloon() -> Self {
        let mut rig = Rig::new();
        rig.attach("0", &char_by_char_model(), NINE_WIDE);
        Stage {
            rig,
            key: PlaceKey::balloon(&actor()),
            shell: None,
            count: 0,
            out: false,
        }
    }

    fn boxed() -> Self {
        let mut stage = Self::balloon();
        let (window, slot) = spawn_reserved_slot(&mut stage.rig.world);
        stage.key.place = TextPlace::Box(box_name(&layout(), 0, "a"));
        stage.shell = Some(TextSlotBinding::new(
            slot,
            window,
            1.0,
            SHELL_IMAGE,
            SHELL_IMAGE,
        ));
        stage.rig.runtime.borrow_mut().set_box_layout(
            &mut stage.rig.world,
            layout(),
            fake_resolver(),
            vec![],
        );
        stage
    }

    /// 前の台詞を 3 字まで見せて中断し、隠した後のフレームまで進める。
    fn interrupted(mut self) -> Self {
        let talk = self.start(FIRST, 0);
        self.frame(0);
        self.frame(110);
        assert_eq!((self.out, self.shown()), (true, "あいう".into()), "前提");
        self.hide();
        stop(talk);
        self.frame(160);
        self.assert_hidden("隠した後");
        self
    }

    /// 台本を流し始め、頭の合図を UI の列まで届ける（当てるのは次のフレーム）。
    fn start(&self, script: &str, t: u32) -> Talk {
        let mut talk = self.rig.play(script, at(t), Delivery::Staged);
        talk.tick(TimeSpan::ZERO);
        talk
    }

    /// 1 フレーム進める。窓は「見えている字が増えたら出す」、箱は同期の登録で、出ているかを決める。
    fn frame(&mut self, t: u32) {
        let mut rt = self.rig.runtime.borrow_mut();
        rt.advance(at(t));
        if let Some(shell) = self.shell {
            rt.sync_box_bindings(&mut self.rig.world, &[(actor(), Some((shell, 0)))]);
            self.out = rt.box_sites.contains_key(&self.key);
            self.count = rt
                .state()
                .place_state(&self.key)
                .map_or(0, |s| s.reveal().visible(at(t)));
        } else {
            let count = rt.balloon_shown_glyphs(&actor(), None, at(t));
            self.out |= count > self.count;
            self.count = count;
        }
    }

    fn hide(&mut self) {
        self.rig.runtime.borrow_mut().hide_boxes(&actor());
        self.out = false;
    }

    /// 場所が持つ字の全部（まだ現れていない字も）。
    fn held(&self) -> String {
        let rt = self.rig.runtime.borrow();
        let state = rt.state().place_state(&self.key).expect("場所がある");
        state
            .items()
            .iter()
            .filter_map(|item| match item {
                TextItem::Glyph { text } => Some(&**text),
                _ => None,
            })
            .collect()
    }

    fn shown(&self) -> String {
        self.held().chars().take(self.count).collect()
    }

    fn assert_hidden(&self, when: &str) {
        assert!(!self.out, "{when}: 隠れたまま（{:?}）", self.key.place);
        if self.shell.is_none() {
            assert_eq!(self.count, 3, "{when}: 見えている字の数は増えない");
        }
    }

    fn assert_out(&self, text: &str) {
        assert_eq!((self.out, self.shown()), (true, text.to_owned()));
    }
}

/// 再生機を落とす（受け口がトークの終わりを送る）。
fn stop(talk: Talk) {
    drop(talk);
    pump_until_idle();
}

fn stages() -> [Stage; 2] {
    [Stage::balloon(), Stage::boxed()]
}

fn interrupted_stages() -> [Stage; 2] {
    stages().map(Stage::interrupted)
}

/// 字の無い追記では隠れたまま。続く字のある追記では、見せた字と足した字だけが出る。
#[test]
fn only_an_append_with_text_brings_back_an_interrupted_talk() {
    for mut s in interrupted_stages() {
        stop(s.start("\\C\\e", NEXT));
        for t in [NEXT, NEXT + 500] {
            s.frame(t);
            s.assert_hidden("字の無い追記");
        }
        assert_eq!(s.held(), "あいう", "隠した時刻で切る");

        let talk = s.start("\\Cはい", THIRD);
        s.frame(THIRD);
        s.assert_out("あいうは");
        s.frame(THIRD + 500);
        s.assert_out("あいうはい");
        stop(talk);
    }
}

/// 追記の時刻が隠した時刻より前でも、隠すまでに見せた字は残り、隠した後の字は残らない。
#[test]
fn a_late_append_keeps_exactly_what_was_shown_before_hiding() {
    for mut s in interrupted_stages() {
        let talk = s.start("\\Cはい", 90);
        s.frame(210);
        s.assert_out("あいうはい");
        assert_eq!(s.held(), "あいうはい");
        stop(talk);
    }
}

/// 追記を受けていないスコープは、遅れて届いた字では出直さない。
#[test]
fn text_without_an_append_leaves_the_scope_hidden() {
    for mut s in interrupted_stages() {
        s.rig.emit(TalkCue::scheduled(
            at(0),
            ms(300),
            actor(),
            CueCommand::Text("き".into()),
            ms(50),
        ));
        s.frame(500);
        s.assert_hidden("遅れて届いた字");
    }
}

/// 別のスコープに字を足した追記では、隠れたスコープは出直さない。
#[test]
fn text_added_to_another_scope_leaves_this_one_hidden() {
    for mut s in interrupted_stages() {
        let talk = s.start("\\C\\1はい", NEXT);
        s.frame(NEXT + 500);
        s.assert_hidden("別のスコープの字");
        assert_eq!(s.held(), "あいう");
        stop(talk);
    }
}

/// 隠れたままもう 1 度隠しても、隠した時刻と追記を受けた印は変わらない。
#[test]
fn hiding_again_keeps_the_first_time_and_the_received_append() {
    for mut s in interrupted_stages() {
        s.hide();
        s.frame(500);
        s.assert_hidden("2 度目");

        let mut talk = s.start("\\C\\_w[500]はい", NEXT);
        s.frame(NEXT);
        s.frame(NEXT + 16);
        s.hide();
        s.frame(NEXT + 32);
        s.assert_hidden("3 度目");
        assert_eq!(s.held(), "あいう");
        talk.tick(ms(500));
        s.frame(NEXT + 600);
        s.assert_out("あいうはい");
        stop(talk);
    }
}

/// ふつうの台本の頭の全消しで印が消え、新しい台詞だけが出る。
#[test]
fn an_ordinary_talk_still_starts_afresh() {
    for mut s in interrupted_stages() {
        let talk = s.start("\\0\\s[0]はい", NEXT);
        // 判断の側は、消した回数が変わったら 0 から数え直す。
        s.count = 0;
        s.frame(NEXT + 500);
        s.assert_out("はい");
        stop(talk);
    }
}

/// 中断と追記が同じフレームに着く（追記の合図を当てた後に隠す）と、字が足されるまで隠れる。
#[test]
fn an_interrupt_in_the_frame_of_the_append_hides_until_text_is_added() {
    for mut s in stages() {
        let first = s.start(FIRST, 0);
        s.frame(110);
        stop(first);
        let mut talk = s.start("\\C\\_w[500]はい", 120);
        s.frame(126);
        s.hide();
        for t in [142, 400] {
            s.frame(t);
            s.assert_hidden("同じフレームの中断");
        }
        assert_eq!(s.held(), "あいう");
        talk.tick(ms(500));
        s.frame(700);
        s.assert_out("あいうはい");
        stop(talk);
    }
}

/// 同じフレームで足した字がもう届いていれば、その字は隠した後に足された字と同じに扱う。
#[test]
fn text_added_in_the_same_frame_is_not_lost_behind_the_interrupt() {
    for mut s in stages() {
        let first = s.start(FIRST, 0);
        s.frame(110);
        stop(first);
        let talk = s.start("\\Cはい", 120);
        s.frame(126);
        s.hide();
        s.frame(400);
        s.assert_out("あいうはい");
        stop(talk);
    }
}

/// 追記の台本そのものが中断で止まったなら、同じフレームで足した字も隠れ、遅れて届いた字でも出直さない。
#[test]
fn an_append_closed_by_the_interrupt_hides_its_text_too() {
    for mut s in stages() {
        let first = s.start(FIRST, 0);
        s.frame(110);
        stop(first);
        let talk = s.start("\\Cはい", 120);
        s.frame(126);
        s.rig.runtime.borrow_mut().close_append(at(120));
        s.hide();
        stop(talk);
        let count = s.count;
        s.rig.emit(TalkCue::scheduled(
            at(0),
            ms(300),
            actor(),
            CueCommand::Text("き".into()),
            ms(50),
        ));
        s.frame(400);
        assert!(!s.out, "{:?}", s.key.place);
        if s.shell.is_none() {
            assert_eq!(s.count, count, "見えている字の数は増えない");
        }
    }
}

/// 前のフレームまでの追記は、中断のときにはもう数えない。追記の台詞の途中でも中断で隠れる。
#[test]
fn an_append_from_an_earlier_frame_does_not_weaken_the_interrupt() {
    for mut s in stages() {
        let talk = s.start("\\C\\0\\s[0]あいうえおか", 0);
        s.frame(0);
        s.frame(110);
        s.hide();
        stop(talk);
        s.frame(500);
        s.assert_hidden("追記の台詞の中断");
        s.rig.emit(TalkCue::scheduled(
            at(0),
            ms(300),
            actor(),
            CueCommand::Text("き".into()),
            ms(50),
        ));
        s.frame(600);
        s.assert_hidden("遅れて届いた字");
    }
}

/// 同じフレームでも、追記の後の全消しで追記は終わっている。
#[test]
fn an_append_wiped_in_the_same_frame_does_not_weaken_the_interrupt() {
    for mut s in stages() {
        stop(s.start("\\C\\e", 0));
        let talk = s.start("\\0\\s[0]あいう", 0);
        s.frame(110);
        s.assert_out("あいう");
        s.hide();
        s.frame(400);
        s.assert_hidden("全消しの後の中断");
        stop(talk);
    }
}

/// 追記の字が足された事は、足されたフレームだけ、追記の始まりの時刻と場所の種類つきで読める。
/// 追記の始まりより後のフレームで足した字も数え、ふつうの台本の字とほかのスコープは数えない。
#[test]
fn added_append_text_is_reported_only_in_the_frame_it_arrives() {
    for mut s in stages() {
        let added = |s: &Stage| s.rig.runtime.borrow().added_append_text(&actor());
        let first = s.start(FIRST, 0);
        s.frame(0);
        assert_eq!(added(&s), None, "ふつうの台本");
        stop(first);

        let mut talk = s.start("\\C\\_w[500]はい", NEXT);
        s.frame(NEXT);
        assert_eq!(added(&s), None, "字がまだ無い");
        talk.tick(ms(500));
        s.frame(NEXT + 500);
        let expected = AddedAppendText {
            append_at: at(NEXT),
            in_box: s.shell.is_some(),
        };
        assert_eq!(added(&s), Some(expected));
        let other = ActorKey::from("1");
        assert_eq!(s.rig.runtime.borrow().added_append_text(&other), None);
        s.frame(NEXT + 516);
        assert_eq!(added(&s), None, "次のフレーム");
        stop(talk);
    }
}
