//! 当たり判定で止まって出る本物のツールチップを測る走り（筋書きを使わない）。
//!
//! 検体の写しのむらさきの体を横の帯に分け、帯ごとに別の当たり判定と文字を持たせる。カーソルを帯の上で止め、
//! 出た窓・消えた記録・重なり・カーソルの絵を読む。答えの形と置き場は親の走りと同じで、
//! `target\reactor-tooltip-hover\<走り>.txt` に 1 点 1 行で残す。
//!
//! - `gui_tooltip_hover_on_every_screen`（画面 1 枚に約 1 分）: 今ある画面の全部で、出る・離れると消える・
//!   大きさと場所・カーソルの絵との重なり。画面の並び・拡大率・カーソルの大きさは設定を読むだけで、
//!   測れる点と測れない点を先に書く。設定を替えたら、この 1 本を回し直せばよい。
//! - `gui_tooltip_hover_with_windows_and_menus`（約 4 分）: 「常に手前に表示」のオンとオフ、出た後の上げ直し、
//!   ゴーストの答え、1 回目の押下、メニューとの順。
//! - `gui_tooltip_hover_without_the_runtime`（約 1 分）: 土台を使えない起動で、何も出ず記録が 1 件残る。
//!
//! 回し方は親の走りと同じで、名を `gui_tooltip_hover_` に替える。

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use real_run_kit::{Launch, RealRun, Run};

use super::answers::{contains, edges_in, measured_of, overlaps, plant_memory, planted_place};
use super::{
    Asked, NUDGE_EVERY, TIP_CLOSED, TIP_OPENED, character_standing, facts, glide, judged_look,
    on_tip, on_window, other_rect, settled_tip,
};
use crate::bindings::{
    HWND, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    VK_ESCAPE,
};
use crate::common::{json, lines_with, mouse, wait_new};
use crate::desktop::{
    Child, DESK, Records, click, field_text, foreground, gate_closed, hwnds, tap, trial_point,
    wait_line, windows_of,
};
use crate::probe::{close_window, inside, menus_above, spawn_other_window, topmost, verdict};
use crate::screens::{
    Screen, cursor_extent, cursor_picture, cursor_setting, hover_ms, screens, wait_desktop,
};
use crate::{DIALOG_CLASS, FAILURES, field_u64};

/// 番（areka-input）と重なりの上げ直しを debug、SHIORI へ送る要求を trace まで開ける。
const LOG: &str = "info,areka_reactor=debug,areka::reactor=debug,areka_input=debug,\
                   areka_runtime::frame::window_state=debug,kanade=trace";
const OUT_DIR: &str = "reactor-tooltip-hover";
const LIMIT: Duration = Duration::from_secs(420);
const GREETED: &str = "event=\"steady_talk_done\"";
const HOVER_SENT: &str = "event=\"mouse_event_sent\" id=\"OnMouseHover\"";
const OPPORTUNITY: &str = "event=\"shell_tooltip_opportunity\"";
const HIDDEN: &str = "event=\"shell_tooltip_hidden\"";
const UNAVAILABLE: &str = "event=\"tooltip_unavailable\"";
const RAISED_FOR_TALK: &str = "event=\"raise_on_talk\"";
const RAISED_BY_SCRIPT: &str = "ゴーストの窓を今いる帯の最上へ出す";
const STAY_CHANGED: &str = "常に手前の状態が変わった";
const MENU_OPENED: &str = "[menu::on_opened] menu opened";
const MENU_SHOWN: &str = "event=\"menu_shown\"";
const CURSOR_CHOSEN: &str = "キャラクターの窓のカーソルの形を選び直した";
/// 検体のむらさきの絵の大きさ。
const BODY: (i32, i32) = (382, 547);
const MENU_ROUNDS: usize = 20;
const OPEN_SECS: u64 = 5;

/// 体の帯 1 つの当たり判定。`text` が無ければ文字をゴーストに問い合わせる。
struct Region {
    name: &'static str,
    /// 絵の中の上端と下端。
    band: (i32, i32),
    /// 絵の中の、カーソルを止める点。
    at: (i32, i32),
    text: Option<fn() -> String>,
    /// cursorブレスに書く形。無ければ既定の形。
    cursor: Option<&'static str>,
}

fn short_text() -> String {
    "ツールチップ".to_owned()
}

const REGIONS: [Region; 8] = [
    Region {
        name: "TipShort",
        band: (60, 200),
        at: (190, 95),
        text: Some(short_text),
        cursor: None,
    },
    Region {
        name: "TipLines",
        band: (200, 245),
        at: (190, 222),
        text: Some(|| r"1 行目\n2 行目の文\n3 行目の少し長い文".to_owned()),
        cursor: Some("system:arrow"),
    },
    Region {
        name: "TipLong",
        band: (245, 290),
        at: (190, 267),
        text: Some(|| "abcdefghij".repeat(30)),
        cursor: None,
    },
    Region {
        name: "TipTall",
        band: (290, 335),
        at: (190, 312),
        text: Some(|| {
            (1..=400)
                .map(|n| format!("{n} 行目"))
                .collect::<Vec<_>>()
                .join(r"\n")
        }),
        cursor: None,
    },
    Region {
        name: "TipCur",
        band: (335, 380),
        at: (190, 357),
        text: Some(short_text),
        cursor: Some(CUR_FILE),
    },
    Region {
        name: "TipAsk",
        band: (380, 425),
        at: (190, 402),
        text: None,
        cursor: None,
    },
    Region {
        name: "TipTalk",
        band: (425, 480),
        at: (190, 450),
        text: Some(short_text),
        cursor: None,
    },
    Region {
        name: "TipFoot",
        band: (490, 547),
        at: (152, 525),
        text: Some(short_text),
        cursor: None,
    },
];
const SHORT: &Region = &REGIONS[0];
const ASK: &Region = &REGIONS[5];
const TALK: &Region = &REGIONS[6];
const CUR_FILE: &str = "tip.cur";

/// 検体の当たり判定を帯に替え、文字とカーソルの形を足す。
fn banded(surfaces: &str) -> String {
    let rows = |row: &dyn Fn(&Region) -> Option<String>| {
        REGIONS.iter().filter_map(row).collect::<String>()
    };
    let bands: String = REGIONS
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let (top, bottom) = r.band;
            format!("collision{i},0,{top},{},{bottom},{}\n", BODY.0, r.name)
        })
        .collect();
    let body: String = surfaces
        .lines()
        .filter(|l| *l != "collision1,133,270,229,326,Bust")
        .map(|l| match l {
            "collision0,93,62,271,130,Head" => bands.clone(),
            l => format!("{l}\n"),
        })
        .collect();
    let texts = rows(&|r| r.text.map(|text| format!("{},{}\n", r.name, text())));
    let cursors = rows(&|r| {
        r.cursor
            .map(|c| format!("mouseup0,{0},{c}\nmousehover0,{0},{c}\n", r.name))
    });
    format!("{body}\nsakura.tooltips\n{{\n{texts}}}\nsakura.cursor\n{{\n{cursors}}}\n")
}

/// 短いあいさつ・`TipTalk` で止まると話す・`TipAsk` の文字を答える、の 3 つを足したスクリプト。
fn with_answers(boot_lua: &str) -> String {
    let answers = r#"
REG.OnFirstBoot = function() return "\\0\\s[1000]はじめます。\\1\\s[10]\\e" end
REG.OnBoot = REG.OnFirstBoot
REG.OnMouseHover = function(act)
    if act.req.reference[4] == "TipTalk" then return "\\0止まったときの台詞です。\\e" end
end
REG.tooltip = function(act)
    if act.req.reference[4] == "TipAsk" then return "ゴーストの答え\\n2 行目" end
end

return REG
"#;
    let body = boot_lua.trim_end().strip_suffix("return REG");
    body.expect("検体の boot.lua の終わりが変わった").to_owned() + answers
}

fn rewrite(path: &Path, change: impl FnOnce(&str) -> String) {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("{} を読めない: {e}", path.display()));
    let changed = change(&text);
    assert_ne!(text, changed, "{} の直す行が変わった", path.display());
    std::fs::write(path, changed).unwrap_or_else(|e| panic!("{} を書けない: {e}", path.display()));
}

/// 直した検体を起こす。`planted` は `Spot` の同じ名の欄。
fn spawn(planted: Option<(i32, i32)>, real_runtime: bool) -> Run {
    let spec = RealRun::new(env!("CARGO_BIN_EXE_areka"))
        .launch(Launch::Sample {
            name: "emo2".into(),
            balloon: Some("emo2-kakukaku".into()),
        })
        .before_spawn(move |staged| {
            let ghost = staged
                .ghost_folder()
                .expect("検体の写しのゴーストのフォルダが無い");
            if let Some(place) = planted {
                plant_memory(ghost, place);
            }
            let shell = ghost.join(r"shell\master");
            rewrite(&shell.join("surfaces.txt"), banded);
            let cur = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\areka-input\cursor\hand.cur");
            std::fs::copy(&cur, shell.join(CUR_FILE))
                .unwrap_or_else(|e| panic!("{} を写せない: {e}", cur.display()));
            let master = ghost.join(r"ghost\master");
            rewrite(
                &master.join(r"scripts\pasta\shiori\event\boot.lua"),
                with_answers,
            );
            // A talk of its own would raise the character in the middle of a reading.
            rewrite(&master.join("pasta.toml"), |t| {
                t.replace("talk_interval_min = 60", "talk_interval_min = 3600")
                    .replace("talk_interval_max = 90", "talk_interval_max = 3600")
            });
        })
        .rust_log(LOG)
        .safety_exit(LIMIT)
        .deadline(LIMIT + Duration::from_secs(60));
    if real_runtime {
        spec.real_reactor_runtime()
    } else {
        spec
    }
    .spawn()
}

/// 別のアプリの窓。前面を持ち、落とすと閉じる。
struct OtherApp(isize);

impl OtherApp {
    fn in_front() -> Self {
        let rect = other_rect(trial_point().1);
        let other = OtherApp(spawn_other_window(rect));
        let (x, y) = super::center(rect);
        click(x, y);
        let until = Instant::now() + Duration::from_secs(5);
        while foreground() != other.0 {
            assert!(
                Instant::now() < until,
                "別のアプリの窓が前面を取れない: {:#x} / {:#x}",
                foreground(),
                other.0
            );
            sleep(Duration::from_millis(20));
        }
        other
    }
}

impl Drop for OtherApp {
    fn drop(&mut self) {
        close_window(self.0);
    }
}

/// 起こした子と、立っているキャラクター。
struct Stage {
    child: Child,
    h: HWND,
    rect: [i32; 4],
    screen: Screen,
}

impl Stage {
    fn raise(rec: &mut Records, screen: Screen, real_runtime: bool) -> Stage {
        let planted = (!screen.primary).then(|| planted_place(screen.work));
        let run = spawn(planted, real_runtime);
        let greeted = wait_line(&run, GREETED, 0);
        rec.add(format!("# {}", greeted.trim()));
        let child = if real_runtime {
            Child::present(run)
        } else {
            Child {
                run,
                reactor_tid: None,
            }
        };
        let c = character_standing(&child, screen.work);
        rec.add(format!("# character rect={:?} screen={screen:?}", c.rect));
        Stage {
            child,
            h: c.h,
            rect: c.rect,
            screen,
        }
    }

    fn log(&self) -> String {
        self.child.run.output()
    }

    fn count(&self, needle: &str) -> usize {
        lines_with(&self.child.run, needle).len()
    }

    /// 絵の中の点の、画面の上の点。
    fn point(&self, (x, y): (i32, i32)) -> (i32, i32) {
        let [l, t, r, b] = self.rect;
        (l + (r - l) * x / BODY.0, t + (b - t) * y / BODY.1)
    }

    /// 帯の点でカーソルを止める。戻ったときには、止めてから 100 ミリ秒たっている。
    fn enter(&self, region: &Region) -> (i32, i32) {
        let (x, y) = self.point(region.at);
        let mut under = false;
        for dx in [6, 3, 0] {
            under = on_window(self.h, (x + dx, y));
        }
        assert!(
            under,
            "{} の点でキャラクターがマウスを受けない: {}",
            region.name,
            facts(&self.child, (x, y))
        );
        (x, y)
    }

    /// カーソルをキャラクターの外へ出す。
    fn leave(&self) {
        let [l, t, ..] = self.screen.work;
        mouse(0, l + 8, t + 8);
        sleep(Duration::from_millis(300));
    }

    /// 帯で止まって出すまで待ち、開いた記録の行を返す。
    fn show(&self, region: &Region) -> Option<String> {
        let before = self.count(TIP_OPENED);
        self.enter(region);
        wait_new(&self.child.run, TIP_OPENED, before, OPEN_SECS)
    }

    /// 出たツールチップを消した理由の、いちばん新しい語。
    fn last_cause(&self) -> String {
        let hidden = lines_with(&self.child.run, HIDDEN);
        let cause = hidden.last().and_then(|l| field_text(l, "cause"));
        cause.unwrap_or("none").to_owned()
    }

    /// 台本を送る。話の途中で断られたら 1 秒おきに送り直す。
    fn send(&mut self, script: &str) {
        let args = format!("{{\"script\":{}}}", json(script));
        for _ in 0..15 {
            let reply = self.child.run.call("sakurascript", &args);
            let reply = reply.unwrap_or_else(|e| panic!("台本を送れない: {e}"));
            if !reply.text.contains("cannot accept a script now") {
                assert!(!reply.is_error, "台本 {script} の答え: {}", reply.text);
                return;
            }
            eprintln!("# {script} refused: {}", reply.text);
            sleep(Duration::from_secs(1));
        }
        panic!("台本 {script} が受け付けられない");
    }

    fn end(self, rec: &mut Records) {
        super::end(self.child, rec);
    }
}

/// 記録の行の時刻（その日の始まりからのミリ秒・UTC）。
fn stamp_ms(line: &str) -> Option<u64> {
    let time = line.split_once('T')?.1.split_once('Z')?.0;
    let mut parts = time.split(':');
    let (h, m): (u64, u64) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    let seconds: f64 = parts.next()?.parse().ok()?;
    Some((h * 60 + m) * 60_000 + (seconds * 1000.0) as u64)
}

/// 記録の行と同じ数え方の今の時刻。
fn now_ms() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    (now.expect("時計が 1970 年より前").as_millis() % 86_400_000) as u64
}

/// 出したときのカーソルの点（areka が土台へ頼んだ点）。
fn asked_point(line: &str) -> Option<(i32, i32)> {
    let read = |name| field_text(line, name)?.parse().ok();
    Some((read("x")?, read("y")?))
}

/// 帯 1 つの、出た見た目とカーソルの絵を 1 行にする。枠の高さを返す。
fn record_region(
    rec: &mut Records,
    stage: &Stage,
    name: &str,
    region: &Region,
    taller_than: i32,
) -> Option<i32> {
    let front = foreground();
    let Some(line) = stage.show(region) else {
        let told = lines_with(&stage.child.run, OPPORTUNITY);
        rec.add(format!(
            "look region={} last_opportunity={:?} answer={}",
            region.name,
            told.last(),
            verdict(false)
        ));
        return None;
    };
    let (Some(at), Some(measured)) = (asked_point(&line), measured_of(&line)) else {
        panic!("開いた記録に点か大きさが無い: {line}");
    };
    let Some((window, dpi)) = settled_tip(&stage.child) else {
        rec.add(format!(
            "look region={} answer=unmeasured(the_window_did_not_settle)",
            region.name
        ));
        return None;
    };
    let standard = cursor_extent(stage.screen.dpi);
    let extent = match cursor_setting() {
        Some(base @ 33..) if region.cursor != Some(CUR_FILE) => {
            standard.max((base * stage.screen.dpi / 96) as i32)
        }
        _ => standard,
    };
    let (frame, judged) = judged_look(
        rec,
        &stage.child,
        &format!("{name}-{}", region.name),
        Asked {
            window,
            measured,
            dpi,
            work: stage.screen.work,
            avoid: [at.0 - extent, at.1 - extent, at.0 + extent, at.1 + extent],
            taller_than,
        },
    );
    rec.add(format!(
        "look region={} at={at:?} dpi={dpi} side={} topmost={} same_foreground={} open_ms={:?} window={window:?} measured={measured:?} {judged}",
        region.name,
        if frame[1] >= at.1 { "below" } else { "above" },
        field_text(&line, "topmost").unwrap_or("none"),
        front == foreground(),
        field_u64(&line, "open_ms"),
    ));
    let chosen = lines_with(&stage.child.run, CURSOR_CHOSEN);
    let shape = chosen.last().and_then(|l| l.split_once(" shape="));
    let shape = shape.map_or("none", |(_, rest)| rest.trim());
    let read = cursor_picture(at).and_then(|p| {
        p.on_screen(at)
            .map(|r| (p, r))
            .ok_or("invisible".to_owned())
    });
    rec.add(match read {
        Ok((picture, seen)) => format!(
            "cursor region={} setting={:?} avoided={extent} picture={:?} hot={:?} seen={seen:?} reach={} shape={shape} answer={}",
            region.name,
            cursor_setting(),
            picture.size,
            picture.hot,
            [at.0 - seen[0], at.1 - seen[1], seen[2] - at.0, seen[3] - at.1]
                .into_iter()
                .max()
                .unwrap_or(0),
            verdict(!overlaps(seen, frame))
        ),
        Err(e) => format!(
            "cursor region={} shape={shape} answer=unmeasured({e})",
            region.name
        ),
    });
    Some(frame[3] - frame[1])
}

/// 出たツールチップの上へカーソルを動かし、戻す。当たり判定は出ない。
fn record_pass(rec: &mut Records, stage: &Stage, region: &Region) {
    let at = stage.point(region.at);
    let Some((tip, _)) = settled_tip(&stage.child) else {
        rec.add("pass answer=unmeasured(no_tooltip)".to_owned());
        return;
    };
    let tip = super::center(tip);
    let (edges, closed) = (edges_in(&stage.log()), stage.count(TIP_CLOSED));
    glide(at, tip, 8);
    sleep(NUDGE_EVERY);
    let over = on_tip(&stage.child, stage.h);
    for dx in [3, 0] {
        mouse(0, tip.0 + dx, tip.1);
        sleep(NUDGE_EVERY);
    }
    glide(tip, at, 8);
    sleep(NUDGE_EVERY);
    let edges = edges_in(&stage.log()) - edges;
    let closed = stage.count(TIP_CLOSED) - closed;
    rec.add(format!(
        "pass region={} over_the_tooltip={over} edges={edges} closed={closed} answer={}",
        region.name,
        if over || edges > 0 || closed > 0 {
            verdict(edges == 0 && closed == 0).to_owned()
        } else {
            "unmeasured(the_cursor_was_not_on_the_tooltip)".to_owned()
        }
    ));
}

fn measure_screen(rec: &mut Records, name: &str, screen: Screen) {
    let stage = Stage::raise(rec, screen, true);
    assert!(
        inside(stage.rect, screen.work),
        "キャラクターが目当ての画面に入らない: {:?} {screen:?}",
        stage.rect
    );
    let texts: Vec<&Region> = REGIONS
        .iter()
        .filter(|r| ![ASK.name, TALK.name].contains(&r.name))
        .collect();
    let mut one_line = 0;
    for region in &texts {
        let several_lines = ["TipLines", "TipLong", "TipTall"].contains(&region.name);
        let taller_than = if several_lines { one_line } else { 0 };
        let height = record_region(rec, &stage, name, region, taller_than);
        if region.name == SHORT.name {
            one_line = height.unwrap_or(0);
            record_pass(rec, &stage, region);
        }
    }
    let (closed, left_at) = (stage.count(TIP_CLOSED), now_ms());
    stage.leave();
    let last = wait_new(&stage.child.run, TIP_CLOSED, closed, 3);
    let after = last.and_then(|l| Some(stamp_ms(&l)?.saturating_sub(left_at)));
    let hidden = lines_with(&stage.child.run, HIDDEN);
    let left = |l: &&String| l.contains("cause=LeftRegion");
    let (opened, closed) = (stage.count(TIP_OPENED), stage.count(TIP_CLOSED));
    let left = hidden.iter().filter(left).count();
    rec.add(format!(
        "hide regions={} opened={opened} closed={closed} left_region={left} hidden={} on_screen={} closed_after_leaving_ms={after:?} answer={}",
        texts.len(),
        hidden.len(),
        stage.child.menus().len(),
        verdict(
            [opened, closed, left, hidden.len()] == [texts.len(); 4]
                && stage.child.menus().is_empty()
        )
    ));
    stage.end(rec);
}

/// 点ごとに、今の画面とカーソルの設定で測れるか。
fn coverage(screens: &[Screen], cursor: Option<u32>) -> Vec<String> {
    let is = |found: bool, missing: &str| {
        if found {
            "yes".to_owned()
        } else {
            format!("no({missing})")
        }
    };
    let any = |f: &dyn Fn(&Screen) -> bool| screens.iter().any(f);
    let cursor = cursor.unwrap_or(32);
    [
        (
            "look_at_100%",
            is(any(&|s| s.dpi == 96), "no_screen_at_100%"),
        ),
        (
            "place_above_the_primary",
            is(any(&|s| s.work[1] < 0), "no_screen_with_negative_y"),
        ),
        (
            "place_left_of_the_primary",
            is(any(&|s| s.work[0] < 0), "no_screen_with_negative_x"),
        ),
        (
            "scales_100%_and_150%_or_more",
            is(
                any(&|s| s.dpi == 96) && any(&|s| s.dpi >= 144),
                "needs_both",
            ),
        ),
        (
            "standard_cursor",
            is(cursor == 32, "the_cursor_is_enlarged"),
        ),
        (
            "enlarged_cursor",
            is(cursor > 32, "the_cursor_has_the_standard_size"),
        ),
    ]
    .map(|(item, measurable)| format!("can_measure item={item} {measurable}"))
    .to_vec()
}

#[test]
#[ignore = "GUI: 本物の areka を起こして窓を出し、マウスとキーを送る（排他テストの机で --ignored gui_）"]
fn gui_tooltip_hover_on_every_screen() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    wait_desktop();
    let mut rec = Records::new(OUT_DIR, "screens");
    let screens = screens();
    rec.add(format!(
        "# cursor_setting={:?} hover_ms={}",
        cursor_setting(),
        hover_ms()
    ));
    for line in coverage(&screens, cursor_setting()) {
        rec.add(line);
    }
    let mut failed = Vec::new();
    for (i, screen) in screens.into_iter().enumerate() {
        let _other = OtherApp::in_front();
        rec.add(format!("## screen {i} {screen:?}"));
        // The next screen is still worth measuring when one of them fails.
        let measured = catch_unwind(AssertUnwindSafe(|| {
            measure_screen(&mut rec, &format!("screen{i}"), screen)
        }));
        if measured.is_err() {
            rec.add(format!("screen {i} answer=unmeasured(the_run_stopped)"));
            failed.push(i);
        }
    }
    assert!(failed.is_empty(), "途中で止まった画面: {failed:?}");
}

/// ツールチップがキャラクターより手前か。見えている土台の窓が 1 つでなければ `None`。
fn in_front(stage: &Stage) -> Option<bool> {
    let wins = windows_of(stage.child.run.pid());
    let menus = stage.child.menus();
    let [tip] = menus.as_slice() else {
        return None;
    };
    menus_above(&hwnds(&wins), &[tip.h as isize], &[stage.h as isize])
}

/// 出てから `limit` までの重なりの読み（時刻と、手前か）。
fn watch(stage: &Stage, limit: Duration) -> Vec<(u64, Option<bool>)> {
    let until = Instant::now() + limit;
    let mut seen: Vec<(u64, Option<bool>)> = Vec::new();
    while Instant::now() < until {
        seen.push((now_ms(), in_front(stage)));
        sleep(Duration::from_millis(5));
    }
    seen
}

/// 読みの始めと、後ろへ回った最初の時刻。
fn order_of(seen: &[(u64, Option<bool>)]) -> (Option<bool>, Option<u64>) {
    let first = seen.first().and_then(|s| s.1);
    let behind = seen.iter().find(|s| s.1 == Some(false)).map(|s| s.0);
    (first, behind)
}

/// 帯で止めて出し、出た時点の重なりと、`act` の後の重なりを 1 行にする。
fn record_order(
    rec: &mut Records,
    stage: &mut Stage,
    stay_on_top: bool,
    region: &Region,
    raise: &str,
    act: impl FnOnce(&mut Stage),
) {
    let (opened, raised) = (stage.count(TIP_OPENED), stage.count(raise));
    stage.enter(region);
    // Read as soon as the record is there: wait_new looks only every 100 ms.
    let until = Instant::now() + Duration::from_secs(OPEN_SECS);
    while stage.count(TIP_OPENED) == opened && Instant::now() < until {
        sleep(Duration::from_millis(2));
    }
    let mut seen = watch(stage, Duration::from_millis(300));
    act(stage);
    seen.extend(watch(stage, Duration::from_millis(2_500)));
    let line = lines_with(&stage.child.run, TIP_OPENED)
        .get(opened)
        .cloned();
    let opened_ms = line.as_deref().and_then(stamp_ms);
    let raised_ms = lines_with(&stage.child.run, raise)
        .get(raised)
        .and_then(|l| stamp_ms(l));
    let (at_open, behind) = order_of(&seen);
    let since = |from: Option<u64>| Some(behind? as i64 - from? as i64);
    let word = if stay_on_top { "on" } else { "off" };
    let tip = settled_tip(&stage.child).map(|(tip, _)| tip);
    if let Some([l, t, r, b]) = tip {
        let shot = rec.shot(
            &format!("order-{word}-{}", region.name),
            [l - 60, t - 60, r + 60, b + 60],
        );
        if let Err(e) = shot {
            rec.add(format!("# no shot: {e}"));
        }
    }
    let on_character = tip.is_some_and(|tip| contains(stage.rect, super::center(tip)));
    rec.add(format!(
        "front stay_on_top={word} character_topmost={} region={} first_read_after_ms={:?} answer={}",
        topmost(stage.h),
        region.name,
        opened_ms.and_then(|from| Some(seen.first()?.0 as i64 - from as i64)),
        if line.is_none() || topmost(stage.h) != stay_on_top {
            "unmeasured(not_shown_or_wrong_band)".to_owned()
        } else {
            at_open.map_or("unmeasured(no_single_window)".to_owned(), |front| {
                verdict(front).to_owned()
            })
        }
    ));
    rec.add(format!(
        "raised stay_on_top={word} region={} raised_after_ms={:?} behind_after_open_ms={:?} behind_after_raise_ms={:?} at_the_end_in_front={:?} tooltip_over_the_character={on_character} answer={}",
        region.name,
        raised_ms.zip(opened_ms).map(|(r, o)| r as i64 - o as i64),
        since(opened_ms),
        since(raised_ms),
        seen.last().and_then(|s| s.1),
        match (raised_ms, behind) {
            (None, _) => "unmeasured(not_raised)",
            (_, None) => "stays_in_front",
            (_, Some(_)) => "hidden_by_the_character",
        }
    ));
    stage.leave();
}

fn record_orders(rec: &mut Records, stage: &mut Stage, stay_on_top: bool) {
    record_order(rec, stage, stay_on_top, SHORT, RAISED_BY_SCRIPT, |stage| {
        stage.send(r"\v\e")
    });
    record_order(rec, stage, stay_on_top, TALK, RAISED_FOR_TALK, |_| {});
    // The balloon of the talk would lie over the menus and the next readings.
    sleep(Duration::from_secs(2));
}

/// メニューの 1 回で見たもの。
#[derive(Debug, Clone, Copy, PartialEq)]
struct MenuRound {
    /// 右クリックの前にツールチップが見えていたか。
    tip_before: bool,
    /// 出たツールチップの全部が消えたか。
    tips_gone: bool,
    /// メニューが開いたと知らせたときの窓の数（記録）と、その後に見えていた土台の窓の数。
    windows: Option<u64>,
    on_screen: usize,
    in_front: bool,
}

/// 帯に入り、出るのを待つか `wait` だけ置いてから右クリックし、開いたメニューを見て閉じる。
fn menu_round(stage: &Stage, wait: Option<Duration>) -> (MenuRound, Option<u64>) {
    let run = &stage.child.run;
    let (opened, menus) = (stage.count(TIP_OPENED), stage.count(MENU_OPENED));
    let (x, y) = stage.enter(SHORT);
    if let Some(wait) = wait {
        sleep(wait);
    } else if wait_new(run, TIP_OPENED, opened, OPEN_SECS).is_some() {
        settled_tip(&stage.child);
    }
    let tip_before = in_front(stage) == Some(true);
    mouse(MOUSEEVENTF_RIGHTDOWN, x, y);
    sleep(Duration::from_millis(40));
    mouse(MOUSEEVENTF_RIGHTUP, x, y);
    let line = wait_new(run, MENU_OPENED, menus, OPEN_SECS);
    sleep(Duration::from_millis(150));
    let shown = stage.child.menus();
    let others = hwnds(&stage.child.others());
    let order = hwnds(&windows_of(run.pid()));
    let round = MenuRound {
        tip_before,
        tips_gone: stage.count(TIP_OPENED) == stage.count(TIP_CLOSED),
        windows: line.as_deref().and_then(|l| field_u64(l, " windows")),
        on_screen: shown.len(),
        in_front: menus_above(&order, &hwnds(&shown), &others) == Some(true),
    };
    if line.is_some() {
        tap(VK_ESCAPE);
    }
    let until = Instant::now() + Duration::from_secs(3);
    while !stage.child.menus().is_empty() && Instant::now() < until {
        sleep(Duration::from_millis(50));
    }
    stage.leave();
    let hover_to_open = || {
        let log = stage.log();
        let mut lines = log.lines();
        let (mut sent, mut wanted) = (None, opened);
        lines.find_map(|l| {
            if l.contains(HOVER_SENT) {
                sent = stamp_ms(l);
            }
            if !l.contains(TIP_OPENED) {
                return None;
            }
            if wanted > 0 {
                wanted -= 1;
                return None;
            }
            Some(stamp_ms(l)?.saturating_sub(sent?))
        })
    };
    (round, hover_to_open())
}

/// `alone` は、ツールチップを出さずに開いたメニュー。`tip_first` は、ツールチップが見えてから押す回か。
fn menus_answer(alone: &MenuRound, rounds: &[MenuRound], tip_first: bool, least: usize) -> String {
    let good = |r: &MenuRound| {
        r.tips_gone && r.in_front && (r.windows, r.on_screen) == (alone.windows, alone.on_screen)
    };
    if alone.windows.is_none() || alone.on_screen == 0 || alone.tip_before {
        "unmeasured(no_menu_alone)".to_owned()
    } else if !rounds.iter().all(good) {
        verdict(false).to_owned()
    } else if tip_first && rounds.iter().any(|r| !r.tip_before) {
        "unmeasured(a_round_without_a_tooltip)".to_owned()
    } else if rounds.len() < least {
        format!("unmeasured(rounds={})", rounds.len())
    } else {
        verdict(true).to_owned()
    }
}

fn record_first_press(rec: &mut Records, stage: &Stage) {
    let run = &stage.child.run;
    let shown = stage.show(SHORT).is_some();
    let (x, y) = stage.point(SHORT.at);
    let (opened, up) = (stage.count(TIP_OPENED), stage.count("id=\"OnMouseUp\""));
    mouse(MOUSEEVENTF_LEFTDOWN, x, y);
    sleep(Duration::from_millis(40));
    mouse(MOUSEEVENTF_LEFTUP, x, y);
    let arrived = wait_new(run, "id=\"OnMouseUp\"", up, 2).is_some();
    // Long enough for a second opportunity of the same stay, which must not come.
    sleep(Duration::from_millis(1_500));
    let again = stage.count(TIP_OPENED) - opened;
    let cause = stage.last_cause();
    let gone = stage.child.menus().is_empty();
    rec.add(format!(
        "press shown={shown} arrived={arrived} gone={gone} cause={cause} again_in_the_same_stay={again} answer={}",
        verdict(shown && arrived && gone && cause == "Pressed" && again == 0)
    ));
    stage.leave();
}

fn record_ghost_answer(rec: &mut Records, stage: &Stage) {
    let told = stage.count(OPPORTUNITY);
    let shown = stage.show(ASK).is_some();
    let tip = settled_tip(&stage.child);
    if let Some(([l, t, r, b], _)) = tip
        && let Err(e) = rec.shot("ghost-answer", [l, t, r, b])
    {
        rec.add(format!("# no shot: {e}"));
    }
    let line = wait_new(&stage.child.run, OPPORTUNITY, told, 2).unwrap_or_default();
    rec.add(format!(
        "ghost_answer shown={shown} window={tip:?} answer={}",
        verdict(shown && line.contains("source=\"shiori\"") && line.contains("shown=true"))
    ));
    stage.leave();
}

#[test]
#[ignore = "GUI: 本物の areka を起こして窓を出し、マウスとキーを送る（排他テストの机で --ignored gui_）"]
fn gui_tooltip_hover_with_windows_and_menus() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    wait_desktop();
    let mut rec = Records::new(OUT_DIR, "windows");
    let _other = OtherApp::in_front();
    let screen = screens()[0];
    let mut stage = Stage::raise(&mut rec, screen, true);
    stage.leave();
    record_ghost_answer(&mut rec, &stage);
    record_first_press(&mut rec, &stage);
    let (alone, _) = menu_round(&stage, Some(Duration::ZERO));
    rec.add(format!("# menu alone {alone:?}"));
    let (mut rounds, mut early, mut waits) = (Vec::new(), Vec::new(), Vec::new());
    for stay_on_top in [false, true] {
        if stay_on_top {
            let changed = stage.count(STAY_CHANGED);
            stage.send(r"\![set,windowstate,stayontop]\e");
            wait_line(&stage.child.run, STAY_CHANGED, changed);
            sleep(Duration::from_millis(500));
        }
        record_orders(&mut rec, &mut stage, stay_on_top);
        for _ in 0..MENU_ROUNDS / 2 {
            let (round, wait) = menu_round(&stage, None);
            rec.add(format!(
                "# menu stay_on_top={stay_on_top} {round:?} hover_to_open_ms={wait:?}"
            ));
            rounds.push(round);
            waits.extend(wait);
        }
    }
    for late in [0, 20, 40, 60, 100] {
        // enter() has already waited 100 ms; the opportunity comes hover_ms() after the last move.
        let wait = Duration::from_millis(hover_ms() - 120 + late);
        let asked = stage.count(OPPORTUNITY);
        let (round, _) = menu_round(&stage, Some(wait));
        let asked = stage.count(OPPORTUNITY) - asked;
        rec.add(format!(
            "# menu early late={late} opportunities={asked} {round:?}"
        ));
        early.push(round);
    }
    rec.add(format!(
        "menus rounds={} answer={}",
        rounds.len(),
        menus_answer(&alone, &rounds, true, MENU_ROUNDS)
    ));
    rec.add(format!(
        "menus_right_after_the_request rounds={} answer={}",
        early.len(),
        menus_answer(&alone, &early, false, early.len())
    ));
    rec.add(format!(
        "visible hover_to_open_ms={waits:?} longest={:?}",
        waits.iter().max()
    ));
    let shown = lines_with(&stage.child.run, MENU_SHOWN);
    let winui = shown
        .iter()
        .filter(|l| l.contains("via=\"winui3\""))
        .count();
    rec.add(format!("# menus shown={} via_winui3={winui}", shown.len()));
    stage.end(&mut rec);
}

#[test]
#[ignore = "GUI: 本物の areka を起こして窓を出し、マウスとキーを送る（排他テストの机で --ignored gui_）"]
fn gui_tooltip_hover_without_the_runtime() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    wait_desktop();
    let mut rec = Records::new(OUT_DIR, "absent");
    let _other = OtherApp::in_front();
    let screen = screens()[0];
    let stage = Stage::raise(&mut rec, screen, false);
    stage.leave();
    let visible = |stage: &Stage| -> Vec<isize> {
        let mut wins = windows_of(stage.child.run.pid());
        wins.retain(|w| w.visible);
        let mut all = hwnds(&wins);
        all.sort_unstable();
        all
    };
    let before = visible(&stage);
    let told_early = stage.count(UNAVAILABLE);
    let mut new_windows = 0;
    for region in [SHORT, ASK, SHORT] {
        let hovers = stage.count(HOVER_SENT);
        stage.enter(region);
        wait_new(&stage.child.run, HOVER_SENT, hovers, OPEN_SECS);
        sleep(Duration::from_millis(700));
        new_windows += visible(&stage)
            .iter()
            .filter(|h| !before.contains(h))
            .count();
        stage.leave();
    }
    let wins = windows_of(stage.child.run.pid());
    let dialogs = wins.iter().filter(|w| w.visible && w.class == DIALOG_CLASS);
    let dialogs = dialogs.count();
    let told = lines_with(&stage.child.run, UNAVAILABLE);
    let refused = lines_with(&stage.child.run, OPPORTUNITY);
    let refused = refused
        .iter()
        .filter(|l| l.contains("shown=false") && l.contains("reason=\"unavailable\""))
        .count();
    let (hovers, asked) = (stage.count(HOVER_SENT), stage.count("id=tooltip "));
    let reason = told.first().and_then(|l| field_text(l, "reason"));
    let good = (hovers, refused, asked) == (3, 3, 0)
        && (new_windows, dialogs, stage.count(TIP_OPENED)) == (0, 0, 0)
        && (told_early, told.len()) == (0, 1)
        && reason.is_some_and(|r| r.contains("RuntimeMissing"));
    rec.add(format!(
        "absent hovers={hovers} refused={refused} asked_the_ghost={asked} new_windows={new_windows} dialogs={dialogs} told_before_the_first={told_early} told={} reason={reason:?} answer={}",
        told.len(),
        verdict(good)
    ));
    let log = stage.log();
    let failures: Vec<&str> = FAILURES.into_iter().filter(|f| log.contains(f)).collect();
    stage.end(&mut rec);
    assert!(
        good && failures.is_empty(),
        "土台の無い起動の答えが違う: {failures:?}"
    );
}

#[cfg(test)]
#[path = "tooltip_hover_tests.rs"]
mod tests;
