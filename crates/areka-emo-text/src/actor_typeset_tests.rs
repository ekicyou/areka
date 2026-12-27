//! 禁則・ぶら下げの計画を、本番と同じ経路で流した台詞の行の並べ方へつなぐ検査。
//!
//! 台本の流し方と判定の関数は `actor_lookahead_tests.rs` のものを使う。GPU の資源は使わない。

use areka_parsers::balloon::{BalloonModel, parse_str};
use dola::TimeSpan;
use dola::cue::{ActorKey, CueCommand, TalkCue};

use super::lookahead_tests::{
    ANCHOR, Delivery, EMO2_BOOT_TALK, Rig, Stage, cells, reveal_violations, rows_of, show,
    walk_injecting, walk_with, warns,
};
use super::test_support::{balloon, capture_checked};
use crate::place::PlaceKey;

const KERO: &str = "1";

/// 折り返し基準は全角 7 字（150）、絶対上限は全角 9 字（190）。
const IMAGE: (u32, u32) = (190, 200);
const BALLOON: &str = "origin.x,0\norigin.y,0\nwordwrappoint.x,150\nfont.height,20\n";

const NEW_PATH: &str = "禁則・ぶら下げで区間の全文を使えない";
const OLD_PATH: &str =
    "文節の折り返しで区間の全文を使えない——届いた字だけで区切って配置する（修正前の動き）";

const CHAR: &str = "budoux_newline,0\n";
const PHRASE: &str = "budoux_newline,1\n";

/// 行の組み方のキーを書いていないバルーン。
fn plain(wrap: &str) -> BalloonModel {
    parse_str(&format!("{BALLOON}{wrap}"), None)
}

fn model(wrap: &str, line_break: &str, hanging: &str) -> BalloonModel {
    parse_str(
        &format!("{BALLOON}{wrap}line_break,{line_break}\nhanging_punctuation,{hanging}\n"),
        None,
    )
}

fn walk(script: &str, model: &BalloonModel, delivery: Delivery) -> Vec<Stage> {
    walk_with(script, KERO, model, IMAGE, delivery)
}

fn last(stages: &[Stage]) -> Vec<String> {
    show(&stages.last().expect("段階がある").rows)
}

/// 捕捉窓の中の全部の WARN の（文, 欄 `reason`）。
fn noted<R>(f: impl FnOnce() -> R) -> (R, Vec<(String, String)>) {
    let (value, events) = capture_checked(f);
    let notes = warns(&events)
        .iter()
        .map(|e| {
            let reason = e.field_str("reason").unwrap_or("（欄 reason なし）");
            (e.message().to_owned(), reason.to_owned())
        })
        .collect();
    (value, notes)
}

fn note(message: &str, reason: &str) -> (String, String) {
    (message.to_owned(), reason.to_owned())
}

/// 装着した場所を、同じ結線のまま別のバルーンの定義へ替える口（面の切り替え・バルーンの切り替え）。
#[derive(Clone, Copy, Debug)]
enum Switch {
    Surface,
    Balloon,
}

fn switch(rig: &Rig, place: &PlaceKey, how: Switch, model: &BalloonModel) {
    let mut rt = rig.runtime.borrow_mut();
    let binding = rt.routing[place];
    match how {
        Switch::Surface => assert!(rt.refresh_actor_binding(&place.actor, binding, model)),
        Switch::Balloon => rt.register_actor_binding(place.actor.clone(), binding, model),
    }
}

/// `emo2` の初回起動トークの行（基準は全角 7 字）。隣り合う設定は違う行になる。
const BOOT_ROWS: [(&str, &str, &str, &[&str]); 5] = [
    (
        PHRASE,
        "normal",
        "none",
        &["イイジャ", "ン！‥‥", "ええと、"],
    ),
    (CHAR, "normal", "none", &["イイジャ", "ン！‥‥ええ", "と、"]),
    (CHAR, "loose", "none", &["イイジャン！‥", "‥ええと、"]),
    (CHAR, "normal", "allow-end", &["イイジャ", "ン！‥‥ええと、"]),
    (
        PHRASE,
        "anywhere",
        "allow-end",
        &["イイジャン！", "‥‥ええと、"],
    ),
];

#[test]
fn full_text_decides_the_rows_from_the_first_glyph_in_both_wraps() {
    for (wrap, line_break, hanging, want) in BOOT_ROWS {
        let model = model(wrap, line_break, hanging);
        let (stages, notes) = noted(|| walk(EMO2_BOOT_TALK, &model, Delivery::Staged));
        let case = format!("{wrap}{line_break} {hanging}");
        assert_eq!(last(&stages), want, "{case}");
        assert_eq!(reveal_violations(&stages), Vec::<String>::new(), "{case}");
        assert_eq!(notes, [], "{case}");
    }
}

/// `line_break` が既定でも、ぶら下げだけで新しい計画を使う。
#[test]
fn hanging_alone_uses_the_new_plan() {
    const TALK: &str = "\\1あいうえおかき\\_w[100]、く";
    let hung = walk(
        TALK,
        &model(CHAR, "anywhere", "allow-end"),
        Delivery::Staged,
    );
    assert_eq!(last(&hung), ["あいうえおかき、", "く"]);
    let old = walk(TALK, &plain(CHAR), Delivery::Staged);
    assert_eq!(last(&old), ["あいうえおかき", "、く"]);
}

#[test]
fn without_the_full_text_arrived_glyphs_are_planned_and_noted_once() {
    for wrap in [PHRASE, CHAR] {
        let model = model(wrap, "normal", "none");
        let full = walk(EMO2_BOOT_TALK, &model, Delivery::Staged);
        let (stages, notes) = noted(|| walk(EMO2_BOOT_TALK, &model, Delivery::WithoutPreview));
        assert_eq!(notes, [note(NEW_PATH, "先渡しが無い")], "{wrap}");
        assert_eq!(last(&stages), last(&full), "{wrap}: 出終われば同じ行");
        let counts = |stages: &[Stage]| -> Vec<usize> {
            stages.iter().map(|s| cells(&s.rows).len()).collect()
        };
        assert_eq!(counts(&stages), counts(&full), "{wrap}: 見える字の数");
        assert!(
            stages.iter().any(|s| show(&s.rows) == ["イイジャン！"]),
            "{wrap}: 後ろの字を知らない間は 1 行に置く: {:?}",
            rows_of(&stages)
        );
    }
}

#[test]
fn each_section_without_the_full_text_is_noted_once() {
    let script = format!("{EMO2_BOOT_TALK}\\_w[300]\\cあい\\_w[100]うえ");
    let model = model(CHAR, "normal", "none");
    let (_, notes) = noted(|| walk(&script, &model, Delivery::WithoutPreview));
    assert_eq!(notes, vec![note(NEW_PATH, "先渡しが無い"); 2]);
}

#[test]
fn a_stray_cue_is_noted_once_and_loses_no_glyph() {
    for wrap in [PHRASE, CHAR] {
        let model = model(wrap, "normal", "none");
        let run = |delivery| {
            let stray = Some((1, CueCommand::Text("ね".to_owned())));
            walk_injecting(EMO2_BOOT_TALK, KERO, &model, IMAGE, delivery, stray)
        };
        let (stages, notes) = noted(|| run(Delivery::Staged));
        assert_eq!(
            notes,
            [note(NEW_PATH, "届いた字が先渡しと食い違う")],
            "{wrap}"
        );
        assert_eq!(last(&stages).concat(), "イイジャン！ね‥‥ええと、", "{wrap}");
        let arrived = run(Delivery::WithoutPreview);
        assert_eq!(last(&stages), last(&arrived), "{wrap}");
    }
}

/// 先渡しの列が捨てられて全文だけが残ったまま設定が変わると、全文の計画を作り直す。
/// 同じ設定の間は 1 度しか作らない。
#[test]
fn a_changed_setting_rebuilds_the_plan_of_the_kept_full_text() {
    let place = balloon(KERO);
    let mut rig = Rig::new();
    rig.attach(KERO, &plain(CHAR), IMAGE);
    let mut talk = rig.play(EMO2_BOOT_TALK, ANCHOR, Delivery::Staged);
    let end = *talk.times.last().expect("時刻がある");
    talk.tick(end);
    rig.emit(TalkCue::scheduled(
        ANCHOR,
        end,
        ActorKey::from("0"),
        CueCommand::Text("ね".to_owned()),
        TimeSpan::ZERO,
    ));
    rig.rows(&place, talk.at(end));
    assert!(
        rig.runtime.borrow().lookahead.talk.upcoming.is_none(),
        "前提: 先渡しの列は捨てられた"
    );

    let ((), notes) = noted(|| {
        for (built, (wrap, line_break, hanging, want)) in (1..).zip(BOOT_ROWS) {
            let model = model(wrap, line_break, hanging);
            switch(&rig, &place, Switch::Surface, &model);
            for _ in 0..2 {
                let rows = show(&rig.rows(&place, talk.at(end)));
                assert_eq!(rows, want, "{wrap}{line_break} {hanging}");
            }
            assert_eq!(rig.runtime.borrow().lookahead.typeset_runs(&place), built);
        }
    });
    assert_eq!(notes, [], "全文は残っている");
}

/// 記録済みの印は 2 つの経路で共有し、設定が変わっても同じ区間を記録し直さない。
#[test]
fn both_paths_share_the_noted_mark() {
    let place = balloon(KERO);
    let plain = plain(PHRASE);
    let normal = model(PHRASE, "normal", "none");
    for (first, second, message) in [(&plain, &normal, OLD_PATH), (&normal, &plain, NEW_PATH)] {
        let ((), notes) = noted(|| {
            let mut rig = Rig::new();
            rig.attach(KERO, first, IMAGE);
            let mut talk = rig.play(EMO2_BOOT_TALK, ANCHOR, Delivery::WithoutPreview);
            let end = *talk.times.last().expect("時刻がある");
            talk.tick(end);
            rig.rows(&place, talk.at(end));
            switch(&rig, &place, Switch::Surface, second);
            rig.rows(&place, talk.at(end));
        });
        assert_eq!(notes, [note(message, "先渡しが無い")]);
    }
}

/// 話の途中で有効な値が変わると、出ている字を新しい値で折り返し直し、その後は動かさない。
#[test]
fn switching_the_balloon_rewraps_the_text_on_screen() {
    let place = balloon(KERO);
    for how in [Switch::Surface, Switch::Balloon] {
        for wrap in [PHRASE, CHAR] {
            let (plain, normal) = (plain(wrap), model(wrap, "normal", "none"));
            let mut rig = Rig::new();
            rig.attach(KERO, &plain, IMAGE);
            let mut talk = rig.play(EMO2_BOOT_TALK, ANCHOR, Delivery::Staged);
            let times = talk.times.clone();
            for &t in &times[..2] {
                talk.tick(t);
            }
            let on_screen = |rig: &Rig| show(&rig.rows(&place, ANCHOR + times[1]));
            assert_eq!(on_screen(&rig), ["イイジャン！"], "{how:?} {wrap}");
            switch(&rig, &place, how, &normal);
            assert_eq!(on_screen(&rig), ["イイジャ", "ン！"], "{how:?} {wrap}");
            switch(&rig, &place, how, &plain);
            assert_eq!(on_screen(&rig), ["イイジャン！"], "{how:?} {wrap}");
            switch(&rig, &place, how, &normal);

            let stages: Vec<Stage> = times[1..]
                .iter()
                .map(|&time| {
                    talk.tick(time);
                    let rows = rig.rows(&place, talk.at(time));
                    Stage { time, rows }
                })
                .collect();
            assert_eq!(reveal_violations(&stages), Vec::<String>::new());
            let whole = walk(EMO2_BOOT_TALK, &normal, Delivery::Staged);
            assert_eq!(last(&stages), last(&whole), "{how:?} {wrap}");
        }
    }
}

/// 既定の値を書いたバルーンは、書いていないバルーンと同じ経路を通り、同じ行になる。
#[test]
fn default_values_keep_the_old_plans() {
    for (wrap, want, notes_without_preview) in [
        (
            PHRASE,
            ["イイジャン！", "‥‥ええと、"],
            &[note(OLD_PATH, "先渡しが無い")][..],
        ),
        (CHAR, ["イイジャン！‥", "‥ええと、"], &[]),
    ] {
        for model in [plain(wrap), model(wrap, "anywhere", "none")] {
            let (staged, notes) = noted(|| walk(EMO2_BOOT_TALK, &model, Delivery::Staged));
            assert_eq!(last(&staged), want);
            assert_eq!(notes, []);
            let (dropped, notes) = noted(|| walk(EMO2_BOOT_TALK, &model, Delivery::WithoutPreview));
            assert_eq!(last(&dropped), want);
            assert_eq!(notes, notes_without_preview, "{wrap}");
        }
    }
}
