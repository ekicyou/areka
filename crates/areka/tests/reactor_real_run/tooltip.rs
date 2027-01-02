//! 筋書き `tooltip`・`tooltip-cycle` でツールチップの実機の振る舞いを測る走り。
//!
//! 先に 1 度子を起こしてキャラクターの居場所と、体の上の点を決め、もう 1 度起こして、その点へツールチップを
//! 出させる。検体は起動ごとに新しい写しなので、位置の記憶は次の起動へ残らない。2 枚目の画面では、
//! どちらの起動の写しにも同じ位置の記憶を植え、同じ所に立たせる。検体の写しの当たり判定は、
//! 体の全体の 1 つに替える（撫でに答える台詞が出ず、点と文字の両方が 1 つの当たり判定に入る）。
//!
//! 答えは 1 行（`<点の名> <欄>=<値> ... answer=<答え>`）で `target\reactor-tooltip\<走り>.txt` へ、
//! 画面の写しも同じ所へ置く。答えは `met`・`not_met`・`unmeasured(<理由>)` で、見ていないことが残れば `met` にしない。
//! 見た目は、落ち着いた窓の写しから縁をたどって読んだ枠で決める（窓は枠の外に見えない余白を持つ）。
//! 答えが外れても落とさず、出し入れの数が足りないときと、支度ができないときだけ落とす。
//!
//! 走りと所要（建てる時間は入らない）:
//! `gui_tooltip_texts_on_the_primary_screen`・`gui_tooltip_texts_on_the_other_screen`（往復・消えないこと・
//! 大きさと場所、各約 6 分）、`gui_tooltip_cycle_keeps_the_foreground`（前面と文字の入力・出るまでの時間、
//! 約 3 分）、`gui_tooltip_first_press_reaches_the_character`（押下、約 6 分）。
//!
//! 入力を送るので、排他テストの机を持ち、帯を付けて 1 本ずつ回す:
//! `$env:AREKA_REACTOR_REAL_RUN="1"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test -p areka --test reactor_real_run -- --ignored gui_tooltip_ --test-threads=1 --nocapture`

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use real_run_kit::{Launch, RealRun, Run};

use super::probe::{
    close_window, dpi_of, inside, other_monitor_point, spawn_other_window, to_pixels, to_screen,
    typed,
};
use super::{FAILURES, OUTCOME, RUST_LOG, TRIAL_ENV, field_u64, near};
use crate::bindings::{
    CURSORINFO, GetCursorInfo, GetWindowThreadProcessId, HWND, INPUT, INPUT_0, INPUT_KEYBOARD,
    KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    POINT, SendInput, VK_CONTROL, VK_ESCAPE, WindowFromPoint,
};
use crate::common::{lines_with, mouse, wait_new};
use crate::desktop::{
    Child, DESK, HOST_CLASS, Records, Win, click, field_text, foreground, gate_closed, tap,
    thread_of, trial_point, wait_line, windows_of,
};
use answers::*;

/// 出入り（debug）と、SHIORI へ送る要求（trace）まで開ける。
const MOUSE_LOG: &str = "info,areka_reactor=debug,areka::reactor=debug,kanade=trace";
const OUT_DIR: &str = "reactor-tooltip";
const TIP_OPENED: &str = "[tooltip::on_opened] tooltip opened";
const TIP_CLOSED: &str = "[tooltip::finish] tooltip closed";
const TRIAL_OPENED: &str = "event=\"reactor_trial_opened\"";
const TRIAL_REQUESTED: &str = "event=\"reactor_trial_requested\"";
const MENU_SHOWN: &str = "event=\"menu_shown\"";
const REGION: &str = "TooltipProbe";
/// 筋書きが避けさせる正方形の半分の辺（本体の `reactor::trial` の `TOOLTIP_AVOID`）。
const AVOID: i32 = 16;
const TEXTS: usize = 4;
const CYCLES: usize = 20;
const ROUND_TRIPS: usize = 20;
/// 1 往復のうち、ツールチップの上でカーソルを小さく動かす回数。
const NUDGES: usize = 4;
/// 小さく動かす間隔。本体は同じ当たり判定の中の移動を 100 ミリ秒に 1 件までしか送らず、刻みも揺れるので、
/// 近い間隔では届いた移動も数に出ない。
const NUDGE_EVERY: Duration = Duration::from_millis(250);
const TRIES: usize = 10;
const DRAG_PX: i32 = 40;
/// キャラクターが落ち着くのを待つ読みの回数の上限（1 回 40 ミリ秒）と、点の上に立つのを待つ長さ。
const STAND_TRIES: usize = 250;
const STAND_LIMIT: Duration = Duration::from_secs(8);
/// 4 つの文を 70 秒ずつ置く長さと、起動の余り。
const TEXTS_LIMIT: Duration = Duration::from_secs(360);
/// 1 回目の前の 5 秒の休みと、2 秒の出しと 2 秒の休みを 20 回と、起動の余り。
const CYCLE_LIMIT: Duration = Duration::from_secs(150);
const STEADY_SECS: u64 = 40;
const IDLE: Duration = Duration::from_secs(60);
/// 窓が落ち着くのを待つ読みの回数の上限（1 回 40 ミリ秒）。
const SETTLE_TRIES: usize = 50;

/// ツールチップを出させる点と、その画面。
struct Spot {
    profile: PathBuf,
    /// ゴーストの記憶に植えた位置。無ければ既定の位置に立つ。
    planted: Option<(i32, i32)>,
    /// 点を決めたときのキャラクターの窓の矩形。
    stood: [i32; 4],
    at: (i32, i32),
    work: [i32; 4],
}

/// `trial` は筋書きの名と点。無ければ土台を起こさない。`planted` は `Spot` の同じ名の欄。
fn spawn(
    trial: Option<(&str, (i32, i32))>,
    profile: &Path,
    planted: Option<(i32, i32)>,
    log: &str,
    limit: Duration,
) -> Run {
    let mut spec = RealRun::new(env!("CARGO_BIN_EXE_areka"))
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
            let path = ghost.join(r"shell\master\surfaces.txt");
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("{} を読めない: {e}", path.display()));
            let text = one_region(&text);
            assert!(text.contains(REGION), "検体の当たり判定の行が変わった");
            std::fs::write(&path, text)
                .unwrap_or_else(|e| panic!("{} を書けない: {e}", path.display()));
        })
        .profile_dir(profile)
        .rust_log(log)
        .safety_exit(limit)
        .deadline(limit + Duration::from_secs(60));
    if let Some((name, (x, y))) = trial {
        spec = spec
            .env(TRIAL_ENV, format!("{name}:{x},{y}"))
            .real_reactor_runtime();
    }
    spec.spawn()
}

/// カーソルを `from` から `to` へ少しずつ動かす。
fn glide(from: (i32, i32), to: (i32, i32), steps: i32) {
    for i in 1..=steps {
        mouse(
            0,
            from.0 + (to.0 - from.0) * i / steps,
            from.1 + (to.1 - from.1) * i / steps,
        );
        sleep(Duration::from_millis(30));
    }
}

fn drag(from: (i32, i32), to: (i32, i32)) {
    mouse(MOUSEEVENTF_LEFTDOWN, from.0, from.1);
    glide(from, to, 12);
    mouse(MOUSEEVENTF_LEFTUP, to.0, to.1);
}

/// カーソルを乗せて、点の下がその窓か。
fn on_window(h: HWND, (x, y): (i32, i32)) -> bool {
    mouse(0, x, y);
    // The window lets the mouse through its clear parts and decides so after the cursor came.
    sleep(Duration::from_millis(100));
    // SAFETY: POINT を値で渡す照会。
    unsafe { WindowFromPoint(POINT { x, y }) == h }
}

/// 点・その下に出る短い文・間の道と、ドラッグで横へずれた分までが、体の上に載る点。
fn body_point(c: &Win) -> Option<(i32, i32)> {
    let scale = |v: i32| v * dpi_of(c.h) as i32 / 96;
    let tip = (scale(37), AVOID + scale(21));
    let around = [
        (0, 0),
        tip,
        (tip.0 / 2, tip.1 / 2),
        (-DRAG_PX, 0),
        (tip.0 - DRAG_PX, tip.1),
    ];
    let (w, h) = (c.rect[2] - c.rect[0], c.rect[3] - c.rect[1]);
    [5, 4, 6, 3, 7]
        .into_iter()
        .flat_map(|j| [5, 4, 6, 3, 7].map(move |i| (i, j)))
        .map(|(i, j)| (c.rect[0] + w * i / 10, c.rect[1] + h * j / 10))
        .find(|(x, y)| {
            around
                .iter()
                .all(|(dx, dy)| on_window(c.h, (x + dx, y + dy)))
        })
}

/// その画面のキャラクターの窓。大きさと位置が落ち着くまで待つ。
fn character_standing(child: &Child, work: [i32; 4]) -> Win {
    let read = || {
        sleep(Duration::from_millis(40));
        character_on(&child.others(), work).map(|w| (w.h as isize, w.rect))
    };
    let (h, _) = settled(read, STAND_TRIES).unwrap_or_else(|| {
        panic!(
            "画面 {work:?} に落ち着いたキャラクターの窓が無い: {}",
            facts(child, center(work))
        )
    });
    let found = child.others().into_iter().find(|w| w.h as isize == h);
    found.expect("落ち着いたキャラクターの窓が消えた")
}

/// 外れたときに要る事実: 点の下の窓、子の窓、位置を戻した記録。
fn facts(child: &Child, (x, y): (i32, i32)) -> String {
    // SAFETY: POINT を値で渡す照会。
    let under = unsafe { WindowFromPoint(POINT { x, y }) };
    let mut pid = 0u32;
    // SAFETY: pid はローカルの u32 で、そこへ書くだけ。
    unsafe { GetWindowThreadProcessId(under, &mut pid) };
    let whose = windows_of(pid)
        .into_iter()
        .find(|w| w.h == under)
        .map(|w| (w.class, w.title, w.rect));
    let wins: Vec<_> = child
        .others()
        .iter()
        .map(|w| (w.h as isize, w.owned, w.rect, dpi_of(w.h)))
        .collect();
    let restored = lines_with(&child.run, "merge_scope restore");
    let cursor = cursor();
    let front = foreground();
    format!(
        "point=({x}, {y}) under={:#x} pid={pid} child_pid={} whose={whose:?} front={front:#x} \
         cursor={cursor:?}\nwindows(hwnd, owned, rect, dpi)={wins:?}\nrestored={restored:#?}",
        under as isize,
        child.run.pid(),
    )
}

/// ツールチップを出した子のキャラクターが、点・ツールチップの中ほど・
/// その間のどこでも、いちばん手前でマウスを受けることを確かめて、その窓を返す。
fn stand(rec: &mut Records, child: &Child, spot: &Spot, tip: (i32, i32)) -> HWND {
    let (x, y) = spot.at;
    let points = [tip, ((x + tip.0) / 2, (y + tip.1) / 2), spot.at];
    let until = Instant::now() + STAND_LIMIT;
    loop {
        let c = character_standing(child, spot.work);
        let missed = points.into_iter().find(|&p| !on_window(c.h, p));
        if missed.is_none() {
            rec.add(format!(
                "# stands rect={:?} stood={:?} dpi={}",
                c.rect,
                spot.stood,
                dpi_of(c.h)
            ));
            return c.h;
        }
        assert!(
            Instant::now() < until,
            "キャラクターが点の下でマウスを受けない: rect={:?} stood={:?} missed={missed:?}\n{}",
            c.rect,
            spot.stood,
            facts(child, missed.unwrap_or(spot.at))
        );
    }
}

/// 子を 1 度起こし、キャラクターを `work` の画面に置いて、体の上の点を決める。
fn arrange(rec: &mut Records, name: &str, work: [i32; 4]) -> Spot {
    let profile = std::path::absolute(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(r"..\..\target")
            .join(OUT_DIR)
            .join(format!("profile-{name}")),
    )
    .expect("記憶の置き場の絶対パス");
    if let Err(e) = std::fs::remove_dir_all(&profile)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        panic!("{} を消せない: {e}", profile.display());
    }
    let planted = (work != trial_point().1).then(|| planted_place(work));
    let run = spawn(None, &profile, planted, RUST_LOG, CYCLE_LIMIT);
    let child = Child::ready(run, false);
    let c = character_standing(&child, work);
    rec.add(format!(
        "# character rect={:?} dpi={} work={work:?}",
        c.rect,
        dpi_of(c.h)
    ));
    assert!(
        inside(c.rect, work),
        "キャラクターが目当ての画面に入らない: {:?} {work:?}",
        c.rect
    );
    let at = body_point(&c).unwrap_or_else(|| {
        panic!(
            "点と短い文の両方が載る体の上の点が無い: {:?}\n{}",
            c.rect,
            facts(&child, center(c.rect))
        )
    });
    rec.add(format!("# point={at:?}"));
    child.end(rec);
    Spot {
        profile,
        planted,
        stood: c.rect,
        at,
        work,
    }
}

/// 点の上でカーソルを揺らし、当たり判定の中の移動が SHIORI へ届き始めるまで待つ。
fn wait_region_moves(child: &Child, (x, y): (i32, i32)) {
    let run = &child.run;
    let until = Instant::now() + Duration::from_secs(STEADY_SECS);
    let mut i = 0;
    while moves_in(&run.output()) == 0 {
        assert!(
            Instant::now() < until,
            "当たり判定の中の移動が {STEADY_SECS} 秒の内に届かない: {}\n{}",
            facts(child, (x, y)),
            run.output()
        );
        i += 1;
        mouse(0, x + i % 2 * 3, y);
        sleep(Duration::from_millis(120));
    }
    mouse(0, x, y);
    sleep(Duration::from_millis(500));
}

/// カーソルの形（隠れていれば 0）と位置。
fn cursor() -> (isize, (i32, i32)) {
    let mut info = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: info はローカルの CURSORINFO で、cbSize を埋めてから渡す。
    let ok = unsafe { GetCursorInfo(&mut info) }.as_bool();
    assert!(ok, "カーソルの形を読めません");
    let POINT { x, y } = info.ptScreenPos;
    (info.hCursor as isize, (x, y))
}

fn tip_now(child: &Child, character: HWND) -> Option<[i32; 4]> {
    tip_in_front(&windows_of(child.run.pid()), child.reactor_tid, character)
}

/// カーソルが見えていて、その下のツールチップがキャラクターより手前に在るか。
fn on_tip(child: &Child, character: HWND) -> bool {
    let (shape, at) = cursor();
    shape != 0 && tip_now(child, character).is_some_and(|tip| contains(tip, at))
}

fn center([l, t, r, b]: [i32; 4]) -> (i32, i32) {
    ((l + r) / 2, (t + b) / 2)
}

/// 落ち着いたツールチップの窓の矩形と dpi。出た直後の窓はまだ動く。
fn settled_tip(child: &Child) -> Option<([i32; 4], u32)> {
    settled(
        || {
            sleep(Duration::from_millis(40));
            match child.menus().as_slice() {
                [tip] => Some((tip.rect, dpi_of(tip.h))),
                _ => None,
            }
        },
        SETTLE_TRIES,
    )
}

/// 点とツールチップの間の往復と、その前に記録に出ていた出入りの数。ツールチップが消えたら、そこまでを返す。
fn round_trips(
    child: &Child,
    character: HWND,
    at: (i32, i32),
    tip: (i32, i32),
) -> (usize, Vec<Round>) {
    let run = &child.run;
    let shape = cursor().0;
    let mut rounds = Vec::new();
    let told_before = edges_in(&run.output());
    let mut edges = told_before;
    while rounds.len() < ROUND_TRIPS {
        glide(at, tip, 8);
        sleep(Duration::from_millis(150));
        let entered = moves_in(&run.output());
        let came = on_tip(child, character);
        for i in 1..=NUDGES as i32 {
            mouse(0, tip.0 + i % 2 * 3, tip.1);
            sleep(NUDGE_EVERY);
        }
        let over = cursor().0;
        sleep(Duration::from_secs(1));
        let moves = moves_in(&run.output()) - entered;
        let stayed = on_tip(child, character);
        glide(tip, at, 8);
        sleep(Duration::from_millis(150));
        let back = cursor().0;
        let log = run.output();
        if log.contains(TIP_CLOSED) {
            break;
        }
        let now = edges_in(&log);
        rounds.push(Round {
            on_tip: came && stayed,
            edges: now - edges,
            moves,
            same_cursor: over == shape && back == shape,
        });
        edges = now;
    }
    (told_before, rounds)
}

/// 出したツールチップの、写しを撮る前に分かっていること（欄は `Look` の同じ名の欄）。
struct Asked {
    window: [i32; 4],
    measured: (i32, i32),
    dpi: u32,
    work: [i32; 4],
    avoid: [i32; 4],
    taller_than: i32,
}

/// 落ち着いた窓を写し、枠（読めなければ窓）の矩形と、大きさ・場所・余白の答えの文を返す。
fn judged_look(rec: &Records, child: &Child, label: &str, asked: Asked) -> ([i32; 4], String) {
    let Asked {
        window,
        measured,
        dpi,
        work,
        avoid,
        taller_than,
    } = asked;
    let margin = 24;
    let region = [
        window[0] - margin,
        window[1] - margin,
        window[2] + margin,
        window[3] + margin,
    ];
    let seen = rec.shot(label, region).and_then(|path| {
        if !matches!(child.menus().as_slice(), [tip] if tip.rect == window) {
            return Err("the_window_changed_during_the_shot".to_owned());
        }
        let img = image::open(&path).map_err(|e| e.to_string())?.to_rgb8();
        let size = img.dimensions();
        let [l, t] = to_pixels([window[0], window[1]], region, size);
        let [r, b] = to_pixels([window[2], window[3]], region, size);
        let frame = frame_in(&img, [l, t, r, b], dpi).ok_or("no_frame")?;
        let blank = blanks(&img, frame, dpi).ok_or("no_letters")?;
        Ok((to_screen(frame, region, size), blank))
    });
    match seen {
        Ok((frame, blank)) => {
            let look = Look {
                window,
                frame,
                measured,
                dpi,
                work,
                avoid,
                taller_than,
            };
            let text = format!(
                "frame={frame:?} margins={:?} gap={:?} width={:.1} taller_than={taller_than} in_work={} clear_of_point={} blanks={blank:.1?} blanks_answer={} answer={}",
                look.margins(),
                look.gap(),
                look.width(),
                inside(look.frame, look.work),
                !overlaps(look.frame, look.avoid),
                blanks_answer(blank),
                look.answer()
            );
            (frame, text)
        }
        Err(e) => (window, format!("answer=unmeasured({e})")),
    }
}

/// 1 つの文の大きさ・場所・窓の印を 1 行にして、枠（読めなければ窓）の矩形を返す。
/// `taller_than` は `Look` の同じ名の欄。
fn record_look(
    rec: &mut Records,
    child: &Child,
    spot: &Spot,
    round: usize,
    line: &str,
    taller_than: i32,
) -> [i32; 4] {
    let measured = measured_of(line).unwrap_or_else(|| panic!("測った大きさが無い: {line}"));
    let (window, dpi) = settled_tip(child).unwrap_or_else(|| {
        let now: Vec<[i32; 4]> = child.menus().iter().map(|w| w.rect).collect();
        panic!("ツールチップの窓が 1 つに落ち着かない: {now:?} {line}")
    });
    let request = wait_line(&child.run, TRIAL_OPENED, round - 1);
    let (x, y) = spot.at;
    let (frame, judged) = judged_look(
        rec,
        child,
        &format!("text{round}"),
        Asked {
            window,
            measured,
            dpi,
            work: spot.work,
            avoid: [x - AVOID, y - AVOID, x + AVOID, y + AVOID],
            taller_than,
        },
    );
    rec.add(format!(
        "look text={round} opened_at={:?} window={window:?} measured={measured:?} dpi={dpi} \
         topmost={} open_ms={:?} request_ms={:?} {judged}",
        tip_rects(line),
        field_text(line, "topmost").unwrap_or("none"),
        field_u64(line, "open_ms"),
        field_u64(&request, "request_ms"),
    ));
    frame
}

/// 失敗の記録の有無を残して子を閉じる。
fn end(child: Child, rec: &mut Records) {
    let log = child.run.output();
    let failures: Vec<&str> = FAILURES.into_iter().filter(|f| log.contains(f)).collect();
    rec.add(format!("# failures={failures:?}"));
    rec.save("areka.log", &log);
    child.end(rec);
}

fn texts_on(name: &'static str, work: [i32; 4]) {
    let mut rec = Records::new(OUT_DIR, name);
    let spot = arrange(&mut rec, name, work);
    let run = spawn(
        Some(("tooltip", spot.at)),
        &spot.profile,
        spot.planted,
        MOUSE_LOG,
        TEXTS_LIMIT,
    );
    let first = wait_line(&run, TIP_OPENED, 0);
    let child = Child::present(run);
    let first = record_look(&mut rec, &child, &spot, 1, &first, 0);
    let one_line = first[3] - first[1];
    let character = stand(&mut rec, &child, &spot, center(first));
    wait_region_moves(&child, spot.at);
    let (told_before, rounds) = round_trips(&child, character, spot.at, center(first));
    for (i, r) in rounds.iter().enumerate() {
        rec.add(format!("# round {} {r:?}", i + 1));
    }
    rec.add(format!(
        "pass_through rounds={} on_tooltip={} told_before={told_before} edges={} least_moves={:?} same_cursor={} answer={}",
        rounds.len(),
        rounds.iter().filter(|r| r.on_tip).count(),
        rounds.iter().map(|r| r.edges).sum::<usize>(),
        rounds.iter().map(|r| r.moves).min(),
        rounds.iter().all(|r| r.same_cursor),
        rounds_answer(told_before, &rounds)
    ));

    let second = wait_line(&child.run, TIP_OPENED, 1);
    let idle_from = Instant::now();
    let second = record_look(&mut rec, &child, &spot, 2, &second, one_line);
    let closed = || lines_with(&child.run, TIP_CLOSED).len() - 1;
    sleep(IDLE.saturating_sub(idle_from.elapsed()));
    let after_idle = closed();
    let mut seen = vec![tip_now(&child, character).is_some()];
    tap(VK_CONTROL);
    let after_ctrl = closed();
    seen.push(tip_now(&child, character).is_some());
    let entered = moves_in(&child.run.output());
    let tip = center(second);
    glide(spot.at, tip, 8);
    seen.push(on_tip(&child, character));
    glide(tip, spot.at, 8);
    sleep(Duration::from_millis(300));
    seen.push(tip_now(&child, character).is_some());
    let after_moves = closed();
    let moves = moves_in(&child.run.output()) - entered;
    rec.add(format!(
        "stays after_idle={after_idle} after_ctrl={after_ctrl} after_moves={after_moves} seen={seen:?} moves={moves} waited_ms={} answer={}",
        idle_from.elapsed().as_millis(),
        stays_answer(after_moves, seen.iter().all(|&s| s), moves)
    ));

    for round in 3..=TEXTS {
        let line = wait_line(&child.run, TIP_OPENED, round - 1);
        record_look(&mut rec, &child, &spot, round, &line, one_line);
    }
    wait_line(&child.run, OUTCOME, TEXTS - 1);
    let opened = lines_with(&child.run, TIP_OPENED);
    let closed = lines_with(&child.run, TIP_CLOSED).len();
    end(child, &mut rec);
    assert_eq!((opened.len(), closed), (TEXTS, TEXTS), "出た数と消えた数");
    assert!(
        near(first, spot.at, spot.work),
        "点 {:?} の近くに出ていない: {first:?}",
        spot.at
    );
}

#[test]
#[ignore = "GUI: 本物の areka を起こして窓を出し、マウスとキーを送る（排他テストの机で --ignored gui_）"]
fn gui_tooltip_texts_on_the_primary_screen() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    texts_on("primary", trial_point().1);
}

#[test]
#[ignore = "GUI: 本物の areka を起こして窓を出し、マウスとキーを送る（排他テストの机で --ignored gui_）"]
fn gui_tooltip_texts_on_the_other_screen() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let (_, work) = other_monitor_point().expect("2 枚目の画面が無い");
    // The app in front is moved off the measured screen: a new window may open behind it there.
    let rect = other_rect(trial_point().1);
    let other = spawn_other_window(rect);
    click(center(rect).0, center(rect).1);
    texts_on("other", work);
    close_window(other);
}

/// 別のアプリの窓を置く所（帯の無い、作業域の右上）。
fn other_rect(work: [i32; 4]) -> [i32; 4] {
    [work[2] - 360, work[1] + 40, work[2] - 40, work[1] + 260]
}

/// IME を通さずに 1 字を打つ。
fn type_char(c: char) {
    let key = |up: i32| INPUT {
        r#type: INPUT_KEYBOARD as u32,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: 0,
                wScan: c as u16,
                dwFlags: (KEYEVENTF_UNICODE | up) as u32,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let mut inputs = [key(0), key(KEYEVENTF_KEYUP)];
    // SAFETY: 初期化済みの INPUT の配列と、その件数と INPUT の大きさを渡す。
    let sent = unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_mut_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
    assert_eq!(sent as usize, inputs.len(), "キーの入力を送れません");
}

#[test]
#[ignore = "GUI: 本物の areka を起こして窓を出し、マウスとキーを送る（排他テストの机で --ignored gui_）"]
fn gui_tooltip_cycle_keeps_the_foreground() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rec = Records::new(OUT_DIR, "cycle");
    let work = trial_point().1;
    let spot = arrange(&mut rec, "cycle", work);
    let rect = other_rect(work);
    let other = spawn_other_window(rect);
    let focus = || {
        click(center(rect).0, center(rect).1);
        mouse(0, spot.at.0, spot.at.1);
    };
    focus();
    let run = spawn(
        Some(("tooltip-cycle", spot.at)),
        &spot.profile,
        spot.planted,
        RUST_LOG,
        CYCLE_LIMIT,
    );
    typed();
    let started = Instant::now();
    let (mut samples, mut changes, mut expected) = (0usize, Vec::new(), String::new());
    let (mut refocused, mut last_refocus_ms, mut refocused_in_opening) = (0usize, None, false);
    let mut watched = BTreeSet::new();
    while lines_with(&run, OUTCOME).len() < CYCLES && started.elapsed() < CYCLE_LIMIT {
        let log = run.output();
        let count = |needle: &str| log.lines().filter(|l| l.contains(needle)).count();
        let (opened, closed) = (count(TIP_OPENED), count(TIP_CLOSED));
        let front = foreground();
        let on_reactor_thread = front != other
            && windows_of(run.pid())
                .iter()
                .any(|w| w.class == HOST_CLASS && w.tid == thread_of(front));
        samples += usize::from(opened > 0);
        match front_of(front, other, opened, on_reactor_thread) {
            Front::Kept if opened > 0 => {
                let digit = char::from(b'0' + (expected.len() % 10) as u8);
                type_char(digit);
                expected.push(digit);
                if opened > closed {
                    watched.insert(opened);
                }
            }
            Front::Kept => {}
            Front::Changed => changes.push((opened, front)),
            Front::Refocus => {
                focus();
                refocused += 1;
                last_refocus_ms = Some(started.elapsed().as_millis());
                // Read after the click: the first request may have been made while it was sent.
                refocused_in_opening |= !lines_with(&run, TRIAL_REQUESTED).is_empty();
            }
        }
        sleep(Duration::from_millis(50));
    }
    sleep(Duration::from_millis(300));
    let typed = typed();
    let opened = lines_with(&run, TIP_OPENED);
    let closed = lines_with(&run, TIP_CLOSED).len();
    let requested = lines_with(&run, TRIAL_REQUESTED).len();
    rec.add(format!(
        "foreground requested={requested} opened={} closed={closed} watched={} samples={samples} changes={changes:?} \
         refocused={refocused} last_refocus_ms={last_refocus_ms:?} refocused_in_opening={refocused_in_opening} \
         typed={} arrived={} same_text={} answer={}",
        opened.len(),
        watched.len(),
        expected.len(),
        typed.len(),
        typed == expected,
        foreground_answer(
            changes.len(),
            typed == expected,
            refocused_in_opening,
            watched.len()
        )
    ));
    let requests: Vec<u64> = lines_with(&run, TRIAL_OPENED)
        .iter()
        .filter_map(|l| field_u64(l, "request_ms"))
        .collect();
    let opens: Vec<u64> = opened
        .iter()
        .filter_map(|l| field_u64(l, "open_ms"))
        .collect();
    rec.add(format!(
        "visible request_ms={requests:?} open_ms={opens:?} longest={:?} answer={}",
        requests.iter().max(),
        visible_answer(&requests)
    ));
    rec.add(format!(
        "topmost openings={} of={}",
        opened
            .iter()
            .filter(|l| field_text(l, "topmost") == Some("true"))
            .count(),
        opened.len()
    ));
    close_window(other);
    end(Child::present(run), &mut rec);
    assert_eq!(
        (requested, opened.len(), closed),
        (CYCLES, CYCLES, CYCLES),
        "頼んだ数と出た数と消えた数"
    );
}

/// 出ている間の 1 回目の押下の種類。
#[derive(Debug, Clone, Copy)]
enum Press {
    Left,
    Middle,
    Drag,
    Right,
}

const PRESSES: [Press; 4] = [Press::Left, Press::Middle, Press::Drag, Press::Right];

/// 押して、キャラクターに届いた証が出たかを返す。
fn press(child: &Child, kind: Press, (x, y): (i32, i32), forward: bool) -> bool {
    let run = &child.run;
    let arrives = |needle: &str, act: &dyn Fn()| {
        let before = lines_with(run, needle).len();
        act();
        wait_new(run, needle, before, 1).is_some()
    };
    let button = |down: i32, up: i32| {
        mouse(down, x, y);
        sleep(Duration::from_millis(40));
        mouse(up, x, y);
    };
    match kind {
        Press::Left => arrives("id=\"OnMouseUp\"", &|| {
            button(MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
        }),
        Press::Middle => arrives("id=\"OnMouseUp", &|| {
            button(MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP)
        }),
        Press::Drag => {
            let before = child.character().rect[0];
            let by = if forward { DRAG_PX } else { -DRAG_PX };
            let told = arrives("id=OnMouseDragStart ", &|| drag((x, y), (x + by, y)));
            sleep(Duration::from_millis(200));
            let moved = child.character().rect[0] - before;
            told && moved.signum() == by.signum() && moved.abs() >= DRAG_PX / 2
        }
        Press::Right => {
            let shown = arrives(MENU_SHOWN, &|| {
                button(MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
            });
            if shown {
                sleep(Duration::from_millis(400));
                tap(VK_ESCAPE);
            }
            shown
        }
    }
}

#[test]
#[ignore = "GUI: 本物の areka を起こして窓を出し、マウスとキーを送る（排他テストの机で --ignored gui_）"]
fn gui_tooltip_first_press_reaches_the_character() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rec = Records::new(OUT_DIR, "press");
    let spot = arrange(&mut rec, "press", trial_point().1);
    let (mut tries, mut hits) = ([0usize; PRESSES.len()], [0usize; PRESSES.len()]);
    // One run opens 20 times and some openings pass before the ghost listens to the mouse.
    for _ in 0..4 {
        if tries.iter().all(|&t| t >= TRIES) {
            break;
        }
        let run = spawn(
            Some(("tooltip-cycle", spot.at)),
            &spot.profile,
            spot.planted,
            MOUSE_LOG,
            CYCLE_LIMIT,
        );
        wait_line(&run, TIP_OPENED, 0);
        let child = Child::present(run);
        wait_region_moves(&child, spot.at);
        let character = child.character().h;
        while let Some(k) = (0..PRESSES.len())
            .filter(|&k| tries[k] < TRIES)
            .min_by_key(|&k| tries[k])
        {
            let seen = lines_with(&child.run, TIP_OPENED).len();
            mouse(0, spot.at.0, spot.at.1);
            if wait_new(&child.run, TIP_OPENED, seen, 12).is_none() {
                break;
            }
            let Some((tip, _)) = settled_tip(&child) else {
                rec.add(format!("# not settled opening={}", seen + 1));
                continue;
            };
            let even = tries[k].is_multiple_of(2);
            let point = if even { spot.at } else { center(tip) };
            mouse(0, point.0, point.1);
            sleep(Duration::from_millis(150));
            if lines_with(&child.run, TIP_CLOSED).len() != seen {
                rec.add(format!("# closed before the press opening={}", seen + 1));
                continue;
            }
            let there = if even {
                tip_now(&child, character).is_some()
            } else {
                on_tip(&child, character)
            };
            if !there {
                rec.add(format!(
                    "# not in front before the press opening={} on_tooltip={}",
                    seen + 1,
                    !even
                ));
                continue;
            }
            let hit = press(&child, PRESSES[k], point, even);
            tries[k] += 1;
            hits[k] += usize::from(hit);
            rec.add(format!(
                "# press {:?} opening={} on_tooltip={} arrived={hit}",
                PRESSES[k],
                seen + 1,
                !even
            ));
        }
        end(child, &mut rec);
    }
    for (k, kind) in PRESSES.iter().enumerate() {
        rec.add(format!(
            "press kind={kind:?} tries={} arrived={} answer={}",
            tries[k],
            hits[k],
            press_answer(hits[k], tries[k])
        ));
    }
}

#[path = "tooltip_answers.rs"]
mod answers;

#[path = "tooltip_hover.rs"]
mod hover;

#[path = "link_hover.rs"]
mod link_hover;

#[cfg(test)]
#[path = "tooltip_tests.rs"]
mod tests;
