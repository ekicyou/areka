//! 選択肢の待ちの間に来た書き足しの台本（`\C`）・中断・終了を、台本と押下から表示の状態まで通す檻。
//!
//! 押下は本番の入力の段から入れる（[`ScriptRig::press`]）。kanade の期限は、足場が時刻を付けて送る
//! 知らせだけで決まる。

use areka_kanade::{ChangeOrigin, ChangeRequest, ChangeTarget, KanadeMsg};
use wintf::ecs::pointer::DoubleClick;

use super::append_script_test_support::{START_MS, ScriptRig, events_of, line_of, status_of};
use super::*;

/// 1 字の現れる間隔。
const GLYPH_MS: i64 = 50;

fn get(id: &str, references: &[&str]) -> RecordedCall {
    RecordedCall::Get {
        id: id.to_string(),
        references: references.iter().map(|r| r.to_string()).collect(),
    }
}

/// scope 0 の最後の字が現れ終わる時刻。
fn line_end(rig: &ScriptRig) -> i64 {
    let last = *rig.line().1.last().expect("字が在る");
    last.as_ticks() / 10_000 + GLYPH_MS
}

/// kanade から見た今の状態（話しているか・選択肢を待っているか）。
fn talking_and_choosing(h: &SpineHarness) -> (bool, bool) {
    let status = status_of(h);
    (status.contains("talking"), status.contains("choosing"))
}

fn choice_active(h: &SpineHarness) -> bool {
    h.runtime.borrow().choice_active(&ActorKey::from("0"))
}

/// `OnPrev` の選択肢を持つ台本を流し、選択肢の待ちに入るまで進める。表示の終わりの時刻を返す。
#[track_caller]
fn wait_on_choice(rig: &mut ScriptRig, script: &str) -> i64 {
    rig.send_script(script);
    rig.until("台詞の始まり", |h| !line_of(h).0.is_empty());
    rig.step_at(START_MS + 1_000);
    rig.until("選択肢の待ち", |h| {
        choice_active(h) && talking_and_choosing(h) == (true, true)
    });
    assert_eq!(rig.selectable(), ["OnPrev"]);
    assert_eq!(rig.harness().wiring.talk_ends, 0, "待ちの間はトークが続く");
    line_end(rig)
}

/// 追記の字の途中で前の台本の選択肢を押すと、前の選択肢も追記の選択肢も（ほかの scope の物も）その場で
/// 選べなくなり、選んだイベントが 1 回だけ送られ、追記は字を最後まで出してから待たずに終わる。
#[test]
fn pressing_the_earlier_choice_during_an_append_ends_every_wait() {
    let mut rig = ScriptRig::boot(|shiori| shiori.get("OnPrev", Ok(None)));
    wait_on_choice(&mut rig, r"\0\s[0]\q[前,OnPrev,r0]\e");

    let append_ms = START_MS + 2_000;
    rig.step_at(append_ms);
    rig.send_script(r"\C\q[次,OnNext]\1\q[隣,OnSide]\0ABCDEFGHIJ\e");
    rig.until("追記の始まり", |h| line_of(h).0.contains('次'));
    rig.step_at(append_ms + 200);
    rig.until("追記の字", |h| line_of(h).0 == "前次ABCDEFGHIJ");
    assert!((3..12).contains(&rig.revealed()), "前提: 追記の字の途中");
    assert_eq!(rig.harness().wiring.talk_ends, 1, "前提: 追記は再生の途中");
    assert_eq!(rig.selectable(), ["OnPrev", "OnNext", "OnSide"]);

    let (scope, choice) = rig.row_at("OnPrev");
    rig.press(scope, choice, DoubleClick::None);
    assert!(rig.selectable().is_empty(), "全部の場所の選択肢が字になる");
    rig.until("選択のイベント", |h| !events_of(h).is_empty());
    assert_eq!(talking_and_choosing(rig.harness()), (true, false));

    let end = line_end(&rig);
    rig.until_talk_ends(2, end);
    assert_eq!(talking_and_choosing(rig.harness()), (false, false));
    rig.choice_timer(end + 600_000);
    assert_eq!(events_of(rig.harness()), [get("OnPrev", &["r0"])]);
    assert_eq!(
        (rig.line().0.as_str(), rig.revealed()),
        ("前次ABCDEFGHIJ", 12)
    );
    assert_eq!(rig.balloon_shown(), Some(true));
    assert!(rig.selectable().is_empty());

    rig.shutdown();
}

/// 待ちの間に字を書き足すと、選択肢の時間切れは、前の台本の待ち時間を追記の終わりから数えた時刻になる。
/// 時間切れの後も選択肢は字として見えている。
///
/// 追記は、前の待ちの期限をまたいで再生させる。区切りに着いた知らせが kanade へ届いた事は、同じ線を後から
/// 通るリンクの押下のイベントで確かめる。
#[test]
fn append_restarts_the_choice_timeout_and_leaves_the_choice_as_text() {
    const TIMEOUT_MS: i64 = 5_000;
    let mut rig = ScriptRig::boot(|shiori| {
        shiori
            .get("OnLink", Ok(None))
            .get("OnChoiceTimeout", Ok(None))
    });
    let first_end = wait_on_choice(
        &mut rig,
        r"\0\s[0]\_a[OnLink]札\_a\![set,choicetimeout,5000]\q[前,OnPrev]\e",
    );
    let first_deadline = first_end + TIMEOUT_MS;

    let append_ms = first_deadline - 60;
    rig.step_at(append_ms);
    rig.send_script(r"\CXX\e");
    rig.until("足した字", |h| line_of(h).0 == "札前XX");
    let end = line_end(&rig);
    assert_eq!(end, append_ms + 2 * GLYPH_MS);

    rig.step_at(first_deadline);
    rig.choice_timer(first_deadline);
    assert_eq!(events_of(rig.harness()), [], "前の期限では時間切れにしない");
    assert_eq!(rig.waits_began(), 1, "前提: 前の期限は追記の再生の途中");
    assert_eq!(rig.selectable(), ["OnPrev"]);

    rig.step_at(end);
    rig.until_waits(2);
    let (scope, link) = rig.row_at("OnLink");
    rig.press(scope, link, DoubleClick::None);
    rig.until("リンクのイベント", |h| !events_of(h).is_empty());
    let deadline = end + TIMEOUT_MS;
    rig.step_at(deadline - 1);
    rig.choice_timer(deadline - 1);
    assert_eq!(events_of(rig.harness()), [get("OnLink", &[])]);
    assert_eq!(rig.selectable(), ["OnPrev"], "期限の直前まで選べる");

    rig.step_at(deadline);
    rig.choice_timer(deadline);
    rig.until_talk_ends(2, deadline);
    let events = [get("OnLink", &[]), get("OnChoiceTimeout", &[r"\CXX\e"])];
    assert_eq!(events_of(rig.harness()), events);
    assert!(rig.selectable().is_empty());
    assert_eq!((rig.line().0.as_str(), rig.revealed()), ("札前XX", 4));
    assert_eq!(rig.balloon_shown(), Some(true));
    assert_eq!(talking_and_choosing(rig.harness()), (false, false));

    rig.shutdown();
}

/// 引き継いだ待ちは、追記の台本の最初の刻みの前に中断すると終わる。追記の字は 1 字も出ない。
///
/// 刻みは足場だけが送るので、送らずに回せば追記は始まらない。前のトークの終わりが届いても選択肢が
/// 選べるまま・画面のトークの番号が前のままである事を、間に合った証拠として見る。
#[test]
fn breaking_before_the_first_tick_of_an_append_leaves_no_selectable_choice() {
    let mut rig = ScriptRig::boot(|shiori| shiori.get("OnBalloonBreak", Ok(None)));
    wait_on_choice(&mut rig, r"\0\s[0]\q[前,OnPrev]\e");
    let shown = rig.harness().wiring.shown_talk_id();
    assert!(shown.is_some());

    rig.step_at(START_MS + 2_000);
    rig.send_script(r"\CXX\e");
    rig.until_unticked("前のトークの終わり", |h| h.wiring.talk_ends == 1);
    rig.frame();
    assert_eq!(rig.selectable(), ["OnPrev"], "待ちは引き継がれている");
    assert_eq!(
        rig.harness().wiring.shown_talk_id(),
        shown,
        "追記は始まる前"
    );

    // 左上の隅は行の外。ダブルクリックは、1 打目の単押しの後に届く。
    rig.press(0, (0, 0), DoubleClick::None);
    rig.press(0, (0, 0), DoubleClick::Left);
    rig.until_unticked("待ちの終わり", |h| {
        !choice_active(h) && !events_of(h).is_empty()
    });
    assert!(rig.selectable().is_empty());
    assert_eq!(talking_and_choosing(rig.harness()), (false, false));

    for at in [START_MS + 2_000, START_MS + 3_000] {
        rig.step_at(at);
        assert_eq!(rig.line().0, "前", "追記の字は出ない");
        assert!(rig.selectable().is_empty());
    }
    assert_eq!(rig.harness().wiring.shown_talk_id(), shown);
    assert_eq!(rig.harness().wiring.talk_ends, 1, "追記は始まっていない");
    assert_eq!(rig.balloon_shown(), Some(false));
    assert_eq!(
        events_of(rig.harness()),
        [get("OnBalloonBreak", &[r"\CXX\e", "0", "0"])]
    );

    rig.shutdown();
}

/// `\*` の選択肢を既定の待ち時間より後に選んでも、`\*` の無い選択肢を選んだときと同じイベントが送られ、
/// 同じ状態で待ちが終わる。
#[test]
fn picking_an_endless_choice_after_the_ordinary_timeout_ends_the_wait_as_usual() {
    for (script, waited_ms) in [
        (r"\0\s[0]\q[前,OnPrev,r0]\e", 1_000),
        (r"\0\s[0]\q[前,OnPrev,r0]\*\e", 600_000),
    ] {
        let mut rig = ScriptRig::boot(|shiori| shiori.get("OnPrev", Ok(None)));
        let picked = wait_on_choice(&mut rig, script) + waited_ms;
        rig.step_at(picked);
        rig.choice_timer(picked);
        assert_eq!(events_of(rig.harness()), [], "{script}: まだ選べる");

        let (scope, choice) = rig.row_at("OnPrev");
        rig.press(scope, choice, DoubleClick::None);
        assert!(rig.selectable().is_empty(), "{script}");
        rig.until_talk_ends(1, picked);
        assert_eq!(
            talking_and_choosing(rig.harness()),
            (false, false),
            "{script}"
        );
        rig.choice_timer(picked + 600_000);
        assert_eq!(
            events_of(rig.harness()),
            [get("OnPrev", &["r0"])],
            "{script}"
        );
        assert_eq!(rig.line().0, "前", "{script}");
        assert_eq!(rig.balloon_shown(), Some(true), "{script}");

        rig.shutdown();
    }
}

/// `\*` の選択肢は既定の待ち時間を過ぎても待ち続け、`request` が届いたら、選ばれなくても時刻を進めずに
/// 待ちが終わって、`expected` のイベントだけが順に送られる。
#[track_caller]
fn assert_endless_wait_yields_at_once(request: KanadeMsg, expected: [&str; 3]) {
    let mut rig = ScriptRig::boot(|shiori| {
        shiori
            .get("OnCloseAll", Ok(None))
            .get("OnGhostChanging", Ok(None))
            .get("OnClose", Ok(None))
    });
    let end = wait_on_choice(&mut rig, r"\0\s[0]\q[前,OnPrev]\*\e");
    let late = end + 600_000;
    rig.step_at(late);
    rig.choice_timer(late);
    assert_eq!(events_of(rig.harness()), [], "時間切れにならない");
    assert_eq!(rig.selectable(), ["OnPrev"]);

    rig.harness()
        .ghost
        .kanade()
        .send(request)
        .expect("kanade は生きている");
    rig.until_unticked("送り出しの終わり", |h| {
        events_of(h).contains(&RecordedCall::Unload) && h.wiring.talk_ends == 1 && !choice_active(h)
    });
    let events = events_of(rig.harness());
    let ids: Vec<&str> = events
        .iter()
        .map(|call| match call {
            RecordedCall::Get { id, .. } => id.as_str(),
            RecordedCall::Notify { id, .. } => panic!("NOTIFY は来ない: {id}"),
            RecordedCall::Unload => "unload",
        })
        .collect();
    assert_eq!(ids, expected);
    assert!(rig.selectable().is_empty());

    rig.shutdown();
}

#[test]
fn a_quit_request_during_an_endless_choice_wait_sends_on_close_at_once() {
    // メニューの「終了」が送るのと同じ 1 件。
    let request = KanadeMsg::CloseRequest {
        reason: CloseReason::UserAll { scope: 0 },
    };
    assert_endless_wait_yields_at_once(request, ["OnCloseAll", "OnClose", "unload"]);
}

#[test]
fn a_ghost_change_request_during_an_endless_choice_wait_sends_on_ghost_changing_at_once() {
    let request = KanadeMsg::ChangeGhost(ChangeRequest {
        target: ChangeTarget {
            sakura_name: "次".to_string(),
            name: "次".to_string(),
            dir: "next".to_string(),
        },
        origin: ChangeOrigin::Manual,
        raise_event: true,
    });
    assert_endless_wait_yields_at_once(request, ["OnGhostChanging", "OnClose", "unload"]);
}
