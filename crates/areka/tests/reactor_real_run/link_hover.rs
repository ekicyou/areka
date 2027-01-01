//! バルーンとシェルの箱のリンクの上で止まって出る、本物のツールチップを測る走り。
//!
//! 検体の写しに箱を 1 つ持つサーフェスを足し、リンク 1 つの台本を送る。リンクは、カーソルを上から下へ動かして
//! 強調の記録で見つける。測るときは areka の窓の外から入れ、中でもう 1 px 動かす（窓の外から入った最初の刻みは、
//! 動いたと数えられない）。リンクの ID はイベントの名なので、押してもブラウザは開かない。
//!
//! 答えは `target\reactor-link-hover\<走り>.txt` に 1 点 1 行で残す。頭の `can_measure` の行は、その走りの
//! 測る点が測れるか。`unmeasured` は残すだけで、`not_met` が 1 行でもあれば、その行を全部書いて落とす。
//!
//! - `gui_tooltip_link_hover_on_a_balloon`（約 1 分）: 選択肢とアンカーの行き先・ゴーストの答え・長い URL・
//!   出ている間の `\b[-1]`。
//! - `gui_tooltip_link_hover_in_a_shell_box`（約 1 分）: 箱のリンクで、選択肢とアンカーの行き先・ゴーストの答え。
//! - `gui_tooltip_link_hover_raised_and_clicked`（約 1 分）: 台詞の途中の `\v` の後の重なり・1 回目の左クリック。
//! - `gui_tooltip_link_hover_above_the_primary_screen`（約 30 秒）: y が負の画面での位置。画面が無ければ、
//!   「測れない」と残して終わる。
//!
//! 回し方は親の走りと同じで、名を `gui_tooltip_link_hover_` に替える。

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::answers::contains;
use super::hover::order::{in_front_of, order_of, raised_answer, watch};
use super::hover::{
    BODY, OPEN_SECS, OtherApp, RAISED_BY_SCRIPT, Shown, Stage, coverage, record_shown,
    rewrite_ghost, stamp_ms, with_handlers,
};
use super::{TIP_CLOSED, TIP_OPENED, character_standing, cursor, facts};
use crate::bindings::{HWND, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP};
use crate::common::{lines_with, mouse, wait_new};
use crate::desktop::{DESK, Records, field_text, foreground, gate_closed};
use crate::probe::{dpi_of, verdict};
use crate::screens::{Screen, cursor_setting, hover_ms, screens, wait_desktop};

const OUT_DIR: &str = "reactor-link-hover";
const HOVER: &str = "event=\"link_hover_opportunity\"";
const OPPORTUNITY: &str = "event=\"link_tooltip_opportunity\"";
const HIDDEN: &str = "event=\"link_tooltip_hidden\"";
const SELECTED: &str = "event=\"choice_selected\"";
/// バルーンと箱のどちらの強調の記録にも在る字。
const LIT: &str = "choice_hover_inject\"";
/// 箱の左上の点と大きさ（絵の中・体の絵の透けない所）。
const BOX: [i32; 4] = [120, 270, 150, 100];
/// 台本を送ってから、リンクの字が出終わるまで。
const TALK: Duration = Duration::from_millis(1_500);

/// 箱を 1 つ持つサーフェス 900 を足す。
fn boxed(surfaces: &str) -> String {
    let [x, y, w, h] = BOX;
    format!(
        "{surfaces}\nballoon.LinkBox\n{{\nsize,{w},{h}\nfont.height,24\n}}\n\
         surface900\n{{\nelement0,overlay,purple/0/base1.png,0,0\nelement1,balloon,LinkBox,{x},{y}\n}}\n"
    )
}

fn with_link_answers(boot_lua: &str) -> String {
    let answers = r#"
REG.balloon_tooltip = function(act)
    if act.req.reference[1] == "OnLinkAsk" then return "ゴーストの答え\\n2 行目" end
end
"#;
    with_handlers(boot_lua, answers)
}

fn prepare(ghost: &Path) {
    rewrite_ghost(ghost, boxed, with_link_answers);
}

/// 測るリンク 1 つ。
#[derive(Clone, Copy)]
struct Link {
    name: &'static str,
    kind: &'static str,
    id: &'static str,
    /// ツールチップの文字の出どころ。
    source: &'static str,
    destination: fn() -> String,
    in_box: bool,
    /// リンクの後に続ける台本。
    then: &'static str,
}

const CHOICE: Link = Link {
    name: "choice",
    kind: "choice",
    id: "OnLinkChoice",
    source: "destination",
    destination: || "https://example.com/choice".to_owned(),
    in_box: false,
    then: "",
};
const ANCHOR: Link = Link {
    name: "anchor",
    kind: "anchor",
    id: "OnLinkAnchor",
    destination: || "https://example.com/anchor".to_owned(),
    ..CHOICE
};
const ANSWER: Link = Link {
    name: "ghost_answer",
    id: "OnLinkAsk",
    source: "shiori",
    destination: || "https://example.com/ask".to_owned(),
    ..CHOICE
};
const LONG: Link = Link {
    name: "long_url",
    destination: || format!("https://example.com/{}", "abcdefghij".repeat(30)),
    ..CHOICE
};
const RAISED: Link = Link {
    name: "raised",
    then: r"\_w[8000]\v\_w[6000]",
    ..CHOICE
};
const BALLOON_HIDDEN: Link = Link {
    name: "balloon_hidden",
    then: r"\_w[8000]\b[-1]\_w[3000]",
    ..CHOICE
};

impl Link {
    fn script(&self) -> String {
        let surface = if self.in_box { 900 } else { 1000 };
        let (id, destination) = (self.id, (self.destination)());
        let link = match self.kind {
            "choice" => format!(r"\q[公式サイト,{id},{destination}]"),
            _ => format!(r"\_a[{id},{destination}]公式サイト\_a"),
        };
        format!(r"\0\s[{surface}]{link}{}\e", self.then)
    }
}

/// リンクの在る窓と、リンクの上の点。
struct Place {
    window: HWND,
    at: (i32, i32),
}

/// 台本を送り、リンクの字が出る窓の中を上から下へ動かして、リンクを見つける。
fn bring(rec: &mut Records, stage: &mut Stage, link: &Link) -> Place {
    stage.leave();
    stage.send(&link.script());
    sleep(TALK);
    let (window, [l, t, r, b]) = if link.in_box {
        let c = character_standing(&stage.child, stage.screen.work);
        let [l, t, r, b] = c.rect;
        let x = |v: i32| l + (r - l) * v / BODY.0;
        let y = |v: i32| t + (b - t) * v / BODY.1;
        let [left, top, w, h] = BOX;
        (c.h, [x(left), y(top), x(left + w), y(top + h)])
    } else {
        let area = |rect: [i32; 4]| i64::from(rect[2] - rect[0]) * i64::from(rect[3] - rect[1]);
        let wins = stage.child.others();
        let balloon = wins.iter().filter(|w| w.owned).max_by_key(|w| area(w.rect));
        let balloon = balloon.unwrap_or_else(|| {
            panic!(
                "{}: 台本を送って {TALK:?} たってもバルーンの窓が無い: {}",
                link.name,
                facts(&stage.child, cursor().1)
            )
        });
        (balloon.h, balloon.rect)
    };
    let lit = || {
        let lines = lines_with(&stage.child.run, LIT);
        lines.iter().filter(|l| l.contains("ordinal=Some")).count()
    };
    let (before, step) = (lit(), 6 * dpi_of(window) as i32 / 96);
    for part in [30, 50, 70] {
        let x = l + (r - l) * part / 100;
        for y in (t..b).step_by(step as usize) {
            mouse(0, x, y);
            sleep(Duration::from_millis(80));
            if lit() > before {
                // One step further in: the first lit point may be the very edge.
                let at = (x, y + step);
                let work = stage.screen.work;
                rec.add(format!(
                    "# link={} window={:?} found={at:?}",
                    link.name,
                    [l, t, r, b]
                ));
                assert!(
                    contains(work, at),
                    "{}: リンクの点 {at:?} が目当ての画面 {work:?} に無い",
                    link.name
                );
                return Place { window, at };
            }
        }
    }
    panic!(
        "{}: 窓の中 {:?} を {step} px おきに動かしてもリンクが光らない（光った記録は {before} 件のまま）: {}",
        link.name,
        [l, t, r, b],
        facts(&stage.child, cursor().1)
    );
}

/// 窓の外からリンクへ入り、中でもう 1 px 動かして止める。入った点と、止めた点を返す。
fn rest_on(stage: &Stage, (x, y): (i32, i32)) -> ((i32, i32), (i32, i32)) {
    stage.leave();
    let put = |x| {
        mouse(0, x, y);
        sleep(Duration::from_millis(100));
        cursor().1
    };
    let entered = put(x);
    // The absolute input is rounded, so one pixel may not move the cursor.
    let moved = (1..=3).map(|dx| put(x + dx)).find(|at| *at != entered);
    (entered, moved.unwrap_or(entered))
}

/// 出たツールチップ 1 つ。
struct Open {
    place: Place,
    /// 止めた点。
    at: (i32, i32),
    /// 開いた記録の行。
    line: String,
    /// 出る前の前面の窓。
    front: isize,
}

/// リンクの上で止め、出るまで待つ。出た文字の出どころ・前面の窓・重なりを 1 行にする。
fn open(rec: &mut Records, stage: &mut Stage, link: &Link) -> Option<Open> {
    let place = bring(rec, stage, link);
    let (opened, told) = (stage.count(TIP_OPENED), stage.count(OPPORTUNITY));
    let front = foreground();
    let (entered, at) = rest_on(stage, place.at);
    let run = &stage.child.run;
    let line = wait_new(run, TIP_OPENED, opened, OPEN_SECS);
    let outcome = wait_new(run, OPPORTUNITY, told, 2);
    let above = in_front_of(stage, place.window);
    let same_foreground = front == foreground();
    let wanted = format!("kind=\"{}\" id=\"{}\"", link.kind, link.id);
    let text = format!("source=\"{}\" shown=true", link.source);
    let good = line.is_some()
        && outcome
            .as_deref()
            .is_some_and(|o| o.contains(&wanted) && o.contains(&text))
        && above == Some(true)
        && same_foreground;
    rec.add(format!(
        "shown link={} entered={entered:?} rested={at:?} opened={} open_ms={:?} above_its_window={above:?} foreground={front:#x} foreground_now={:#x} wanted=[{wanted} {text}] outcome={outcome:?} last_hover={:?} answer={}",
        link.name,
        line.is_some(),
        line.as_deref().and_then(|l| crate::field_u64(l, "open_ms")),
        foreground(),
        lines_with(run, HOVER).last(),
        verdict(good)
    ));
    Some(Open {
        place,
        at,
        line: line?,
        front,
    })
}

/// 場所・大きさ・カーソルの絵との重なりを残し、枠の高さを返す（読めなければ `None`）。
fn look(
    rec: &mut Records,
    stage: &Stage,
    link: &Link,
    open: &Open,
    taller_than: i32,
) -> Option<i32> {
    record_shown(
        rec,
        stage,
        Shown {
            label: link.name,
            name: link.name,
            line: &open.line,
            front: open.front,
            cur_file: false,
            shape: "-",
            taller_than,
        },
    )
}

/// カーソルをリンクの外へ出し、ツールチップが消えたかを残す。
fn hide(rec: &mut Records, stage: &Stage, link: &Link, open: &Open) {
    let closed = stage.count(TIP_CLOSED);
    stage.leave();
    let gone = wait_new(&stage.child.run, TIP_CLOSED, closed, 3).is_some();
    let (cause, on_screen) = (stage.last_cause(HIDDEN), stage.child.menus().len());
    let same_foreground = open.front == foreground();
    rec.add(format!(
        "hide link={} closed={gone} cause={cause} on_screen={on_screen} same_foreground={same_foreground} answer={}",
        link.name,
        verdict(gone && cause == "LeftLink" && on_screen == 0 && same_foreground)
    ));
}

/// 出す・見た目・消すを 1 回ずつ。枠の高さを返す（読めなければ `None`）。
fn measure(rec: &mut Records, stage: &mut Stage, link: &Link, taller_than: i32) -> Option<i32> {
    let open = open(rec, stage, link)?;
    let height = look(rec, stage, link, &open, taller_than);
    hide(rec, stage, link, &open);
    height
}

/// 1 行の枠の高さが読めず、2 行以上になったかを比べられないときの行。
fn lines_unmeasured(link: &Link, one_line: Option<i32>) -> Option<String> {
    let missing = one_line.is_none();
    missing.then(|| {
        format!(
            "lines link={} answer=unmeasured(no_one_line_height)",
            link.name
        )
    })
}

/// 2 行以上になるリンクを測る。
fn measure_lines(rec: &mut Records, stage: &mut Stage, link: &Link, one_line: Option<i32>) {
    if let Some(line) = lines_unmeasured(link, one_line) {
        rec.add(line);
    }
    measure(rec, stage, link, one_line.unwrap_or(0));
}

/// 出ている間に台本が `\v` で窓を手前へ上げた後の重なり。
fn measure_raise(rec: &mut Records, stage: &mut Stage) {
    let raised = stage.count(RAISED_BY_SCRIPT);
    let Some(open) = open(rec, stage, &RAISED) else {
        return;
    };
    let under = open.place.window;
    let until = Instant::now() + Duration::from_secs(12);
    let mut seen = Vec::new();
    while stage.count(RAISED_BY_SCRIPT) == raised && Instant::now() < until {
        seen.extend(watch(stage, under, Duration::from_millis(200)));
    }
    seen.extend(watch(stage, under, Duration::from_millis(1_500)));
    let closed = stage.count(TIP_OPENED) - stage.count(TIP_CLOSED) != 1;
    let raised_ms = lines_with(&stage.child.run, RAISED_BY_SCRIPT)
        .get(raised)
        .and_then(|l| stamp_ms(l));
    let opened_ms = stamp_ms(&open.line);
    let (first, behind) = order_of(&seen);
    let answer = if closed {
        verdict(false)
    } else {
        raised_answer(opened_ms, raised_ms, &seen)
    };
    rec.add(format!(
        "raised opened_ms={opened_ms:?} raised_ms={raised_ms:?} readings={} first_in_front={first:?} behind_at_ms={behind:?} last_in_front={:?} closed={closed} last_cause={} answer={answer}",
        seen.len(),
        seen.last().and_then(|s| s.1),
        stage.last_cause(HIDDEN)
    ));
    hide(rec, stage, &RAISED, &open);
}

/// カーソルを動かさないまま台本が `\b[-1]` でバルーンを隠すと、ツールチップも消えるか。
fn measure_balloon_hide(rec: &mut Records, stage: &mut Stage) {
    let closed = stage.count(TIP_CLOSED);
    if open(rec, stage, &BALLOON_HIDDEN).is_none() {
        return;
    }
    let gone = wait_new(&stage.child.run, TIP_CLOSED, closed, 12).is_some();
    let (cause, on_screen) = (stage.last_cause(HIDDEN), stage.child.menus().len());
    rec.add(format!(
        "balloon_hide closed={gone} cause={cause} on_screen={on_screen} answer={}",
        verdict(gone && cause == "Hidden" && on_screen == 0)
    ));
}

/// 出ている間の 1 回目の左クリックが、選択になるか。
fn measure_click(rec: &mut Records, stage: &mut Stage) {
    let Some(open) = open(rec, stage, &CHOICE) else {
        return;
    };
    let (x, y) = open.at;
    let shown = stage.child.menus().len();
    let selected = stage.count(SELECTED);
    mouse(MOUSEEVENTF_LEFTDOWN, x, y);
    sleep(Duration::from_millis(40));
    mouse(MOUSEEVENTF_LEFTUP, x, y);
    let run = &stage.child.run;
    let line = wait_new(run, SELECTED, selected, 3);
    sleep(Duration::from_secs(1));
    let times = stage.count(SELECTED) - selected;
    let id = line.as_deref().and_then(|l| field_text(l, "id"));
    let (cause, on_screen) = (stage.last_cause(HIDDEN), stage.child.menus().len());
    rec.add(format!(
        "click at={:?} tooltips_before={shown} selected={times} id={id:?} cause={cause} on_screen={on_screen} answer={}",
        open.at,
        verdict(
            (shown, times, on_screen) == (1, 1, 0) && id == Some(CHOICE.id) && cause == "Pressed"
        )
    ));
}

/// 走りが測る点ごとに、今の画面とカーソルの設定で測れるか。
fn can_measure(screens: &[Screen], setting: Option<u32>, points: &[&str]) -> Vec<String> {
    let known = coverage(screens, setting);
    let of = |point: &&str| {
        let item = format!("can_measure item={point} ");
        let line = known.iter().find(|l| l.starts_with(&item));
        line.cloned().unwrap_or_else(|| item + "yes")
    };
    points.iter().map(of).collect()
}

/// 頭に、画面とカーソルの設定と、この走りが測る点を並べる。
fn head(name: &'static str, screens: &[Screen], points: &[&str]) -> Records {
    let mut rec = Records::new(OUT_DIR, name);
    let setting = cursor_setting();
    rec.add(format!(
        "# cursor_setting={setting:?} hover_ms={} screens={screens:?}",
        hover_ms()
    ));
    for line in can_measure(screens, setting, points) {
        rec.add(line);
    }
    rec
}

/// 画面 `screen` に検体を起こし、`act` で測って閉じる。外れた答えが在れば、その行を書いて落とす。
fn measure_on(mut rec: Records, screen: Screen, act: impl FnOnce(&mut Records, &mut Stage)) {
    let _other = OtherApp::in_front();
    let mut stage = Stage::raise(&mut rec, screen, true, prepare);
    act(&mut rec, &mut stage);
    stage.end(&mut rec);
    let missed = rec.missed();
    assert!(
        missed.is_empty(),
        "外れた答え {} 件:\n{}",
        missed.len(),
        missed.join("\n")
    );
}

#[test]
#[ignore = "GUI: 本物の areka を起こして窓を出し、マウスを送る（排他テストの机で --ignored gui_）"]
fn gui_tooltip_link_hover_on_a_balloon() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    wait_desktop();
    let screens = screens();
    let points = [
        "choice",
        "anchor",
        "ghost_answer",
        "long_url_wraps",
        "balloon_hidden",
    ];
    let rec = head("balloon", &screens, &points);
    measure_on(rec, screens[0], |rec, stage| {
        let one_line = measure(rec, stage, &CHOICE, 0);
        measure(rec, stage, &ANCHOR, 0);
        measure_lines(rec, stage, &ANSWER, one_line);
        measure_lines(rec, stage, &LONG, one_line);
        measure_balloon_hide(rec, stage);
    });
}

#[test]
#[ignore = "GUI: 本物の areka を起こして窓を出し、マウスを送る（排他テストの机で --ignored gui_）"]
fn gui_tooltip_link_hover_in_a_shell_box() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    wait_desktop();
    let screens = screens();
    let points = ["box_choice", "box_anchor", "box_ghost_answer"];
    let rec = head("box", &screens, &points);
    measure_on(rec, screens[0], |rec, stage| {
        for link in [CHOICE, ANCHOR, ANSWER] {
            let link = Link {
                in_box: true,
                ..link
            };
            measure(rec, stage, &link, 0);
        }
    });
}

#[test]
#[ignore = "GUI: 本物の areka を起こして窓を出し、マウスを送る（排他テストの机で --ignored gui_）"]
fn gui_tooltip_link_hover_raised_and_clicked() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    wait_desktop();
    let screens = screens();
    let points = ["in_front_after_the_raise", "first_left_click"];
    let rec = head("raise-click", &screens, &points);
    measure_on(rec, screens[0], |rec, stage| {
        measure_raise(rec, stage);
        measure_click(rec, stage);
    });
}

#[test]
#[ignore = "GUI: 本物の areka を起こして窓を出し、マウスを送る（排他テストの机で --ignored gui_）"]
fn gui_tooltip_link_hover_above_the_primary_screen() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    wait_desktop();
    let screens = screens();
    let mut rec = head("above", &screens, &["place_above_the_primary"]);
    let highest = screens.iter().min_by_key(|s| s.work[1]);
    let Some(screen) = highest.copied().filter(|s| s.work[1] < 0) else {
        rec.add("above answer=unmeasured(no_screen_with_negative_y)".to_owned());
        return;
    };
    measure_on(rec, screen, |rec, stage| {
        let Some(open) = open(rec, stage, &CHOICE) else {
            return;
        };
        look(rec, stage, &CHOICE, &open, 0);
        rec.add(format!(
            "above at={:?} work={:?} answer={}",
            open.at,
            stage.screen.work,
            if open.at.1 < 0 {
                verdict(true)
            } else {
                "unmeasured(the_link_is_not_at_a_negative_y)"
            }
        ));
        hide(rec, stage, &CHOICE, &open);
    });
}

#[cfg(test)]
#[path = "link_hover_tests.rs"]
mod tests;
