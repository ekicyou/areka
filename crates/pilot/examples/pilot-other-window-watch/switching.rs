//! 項 5 と 7: 前面の交代で出るシェルの窓と、交代の直後の重なり。

use std::time::{Duration, Instant};

use super::bindings::*;
use super::items::{Own, bring_forward};
use super::target::{Cmd, Target};
use super::verdict::{Verdict, all, is_shell_exe, reorder_arrives, shell_overlap, switch_order};
use super::watch::{
    Hooks, Notice, millis, print, pump, pump_once, pump_until, take, take_and_print,
};
use super::win::{self, Win};

type Pairs = Vec<(String, String)>;

/// `length` の間に前面になった窓を、クラス名と実行ファイルの名で控える。題名は読まない。
fn collect(label: &str, length: Duration, seen: &mut Pairs) -> usize {
    let mut last = None;
    let mut others = 0;
    let mut note = |win: Win, how: &str| {
        let (class, exe) = (win.class(), win.exe());
        println!(
            "foreground item=5 step={label} t={:.1} by={how} hwnd={:#x} class=[{class}] exe=[{exe}] {} topmost={}",
            millis(Instant::now()),
            win.0,
            win.state(),
            win.topmost(),
        );
        if !win.is_ours() {
            others += 1;
            if !seen.contains(&(class.clone(), exe.clone())) {
                seen.push((class, exe));
            }
        }
    };
    pump_until(length, || {
        for n in take().iter().filter(|n| n.kind == "FOREGROUND") {
            note(n.win, "notice");
        }
        let now = win::foreground();
        if now != last {
            last = now;
            if let Some(win) = now {
                note(win, "poll");
            }
        }
        false
    });
    others
}

/// 項 5: シェルの窓のクラス名が、ふつうのアプリの窓と重ならないか。
pub fn shell_classes(manual: Duration) -> Result<(), String> {
    let own = Own::new();
    let _hooks = Hooks::install(&[])?;
    let mut seen = Pairs::new();
    let mut missing = Vec::new();
    let wait = Duration::from_millis(1500);
    let steps: [(&str, &[i32]); 5] = [
        ("start", &[VK_LWIN]),
        ("search", &[VK_LWIN, b'S' as i32]),
        ("task_view", &[VK_LWIN, VK_TAB]),
        ("input_panel", &[VK_LWIN, VK_OEM_PERIOD]),
        ("alt_tab", &[]),
    ];
    for (name, keys) in steps {
        own.0.take_foreground();
        pump(Duration::from_millis(500));
        take();
        let count = if keys.is_empty() {
            win::alt_tab(Duration::from_millis(800), true);
            collect(name, Duration::from_millis(500), &mut seen)
        } else {
            win::chord(keys);
            let count = collect(name, wait, &mut seen);
            win::chord(&[VK_ESCAPE]);
            collect("closing", Duration::from_millis(500), &mut seen);
            count
        };
        if count == 0 {
            missing.push(name);
        }
    }
    if !manual.is_zero() {
        println!(
            "manual item=5 secs={} open the desktop, IME and anything left once each",
            manual.as_secs()
        );
        collect("manual", manual, &mut seen);
    }

    let mut present = Pairs::new();
    for win in win::top_level() {
        let pair = (win.class(), win.exe());
        if !present.contains(&pair) {
            if is_shell_exe(&pair.1) {
                println!(
                    "present item=5 class=[{}] exe=[{}] {}",
                    pair.0,
                    pair.1,
                    win.state()
                );
            }
            present.push(pair);
        }
    }
    for (class, exe) in &seen {
        println!(
            "seen item=5 class=[{class}] exe=[{exe}] shell={}",
            is_shell_exe(exe)
        );
    }
    let overlap = shell_overlap(&seen, &present);
    for (class, exe) in &overlap {
        println!("overlap item=5 class=[{class}] app=[{exe}]");
    }
    // 入力パネルは文字の入る所が無いと開かないので、開かなくても結果を止めない。
    missing.retain(|name| *name != "input_panel");
    let result = match (overlap.is_empty(), missing.is_empty()) {
        (false, _) => Verdict::B,
        (true, true) => Verdict::A,
        (true, false) => Verdict::Unknown,
    };
    println!(
        "SUMMARY item=5 result={result} seen={} overlap={} not_opened={missing:?} \
         (A: no app shares a shell class now; apps not running are not covered)",
        seen.len(),
        overlap.len(),
    );
    Ok(())
}

struct Switch {
    result: Verdict,
    at_tick: usize,
    /// 知らせから、最上に居ると初めて読めるまで。来なければ `None`。
    top_lag_ms: Option<f64>,
    /// この交代で届いた、重なりの変化の知らせ。
    reorders: Vec<Notice>,
    /// 前面の知らせの後の重なりの変化の知らせで、前面の窓が最上に居たか。
    reorder_saw_top: bool,
}

/// `ours` のどれかが前面になるのを待ち、最上に来るまでを休まずに測る。
///
/// 刻みは知らせの関数が戻った直後にも来うる。次の画面の更新の時点（`at_tick`）は別のスレッドで読み、
/// このスレッドは重なりを読み続けて、最上に居ない間の長さ（`top_lag_ms`）を出す。
fn measure(case: &str, ours: &[Win], limit: Duration) -> Option<Switch> {
    let mut notices = Vec::new();
    let mut hit = None;
    pump_until(limit, || {
        notices.extend(take());
        hit = notices
            .iter()
            .find(|n| n.kind == "FOREGROUND" && ours.contains(&n.win))
            .cloned();
        hit.is_some()
    });
    let Some(hit) = hit else {
        print(7, case, &notices);
        return None;
    };
    let win = hit.win;
    let since = |at: Instant| (at - hit.at).as_secs_f64() * 1000.0;
    let tick = std::thread::spawn(move || {
        win::next_tick();
        let at = Instant::now();
        (at, win.above(), win::foreground() == Some(win))
    });

    let mut top_lag_ms = (hit.above == 0).then_some(0.0);
    let mut off_until_ms = 0.0;
    let mut longest_gap_ms = 0.0_f64;
    let mut polls = 0;
    let mut last = hit.done;
    while top_lag_ms.is_none() && hit.at.elapsed() < Duration::from_secs(1) {
        let above = win.above();
        let now = Instant::now();
        longest_gap_ms = longest_gap_ms.max((now - last).as_secs_f64() * 1000.0);
        last = now;
        polls += 1;
        if above == 0 {
            top_lag_ms = Some(since(now));
        } else {
            off_until_ms = since(now);
            pump_once();
        }
    }
    let (tick_at, at_tick, fg_at_tick) = tick.join().expect("the tick reader does not panic");
    pump(Duration::from_millis(300));
    notices.extend(take());
    print(7, case, &notices);

    let result = switch_order(at_tick, top_lag_ms);
    let reorders: Vec<Notice> = notices
        .into_iter()
        .filter(|n| n.kind == "REORDER")
        .collect();
    let saw_top = reorders.iter().find(|n| n.at >= hit.at && n.above == 0);
    println!(
        "switch item=7 case={case} t={:.1} at_notice={} at_tick={at_tick} tick_ms={:.1} fg_at_tick={fg_at_tick} \
         top_lag_ms={} off_top_until_ms={off_until_ms:.2} callback_ms={:.2} polls={polls} longest_gap_ms={longest_gap_ms:.2} \
         reorder={} reorder_saw_top_ms={} result={result}",
        millis(hit.at),
        hit.above,
        since(tick_at),
        top_lag_ms.map_or("never".to_string(), |ms| format!("{ms:.2}")),
        since(hit.done),
        reorders.len(),
        saw_top.map_or("-".to_string(), |n| format!("{:.2}", since(n.at))),
    );
    Some(Switch {
        result,
        at_tick,
        top_lag_ms,
        reorder_saw_top: saw_top.is_some(),
        reorders,
    })
}

/// 項 7: 前面の知らせの次の刻みで、前面の窓が最上に居るか。重なりの変化の知らせが届くか。
pub fn foreground_order(manual: Duration) -> Result<(), String> {
    let fast = Target::spawn(&["--x=450", "--y=420"])?;
    let slow = Target::spawn(&["--slow", "--x=200", "--y=200"])?;
    let (fast_win, slow_win) = (fast.win, slow.win);
    let ours = [fast_win, slow_win];
    let _hooks = Hooks::install(&ours)?;
    let ready = bring_forward(slow_win, slow_win) && bring_forward(fast_win, fast_win);
    println!("ready item=7 foreground={ready}");
    take();
    pump(Duration::from_millis(500));
    let idle = take().iter().filter(|n| n.kind == "REORDER").count();
    println!("idle item=7 reorder_in_500ms={idle}");

    let mut cases = Vec::new();
    let mut skipped = 0;
    for round in 0..3 {
        for method in ["self", "other", "click", "alt_tab"] {
            for (name, to, from) in [("slow", slow_win, fast_win), ("fast", fast_win, slow_win)] {
                let case = format!("{method}/{name}#{round}");
                // 前の段が失敗していても、必ず「相手が奥に居る」所から始める。
                let from_ready = win::foreground() == Some(from) || bring_forward(from, from);
                if !from_ready || to.above() == 0 {
                    println!("switch item=7 case={case} skipped=not_ready");
                    skipped += 1;
                    continue;
                }
                take();
                let [left, top, right, bottom] = to.state().frame.unwrap_or_default();
                let done = match method {
                    "self" => {
                        Cmd::Foreground.post(to, to);
                        true
                    }
                    "other" => {
                        Cmd::Foreground.post(from, to);
                        true
                    }
                    "click" if name == "slow" => win::click(to, left + 100, top + 200),
                    "click" => win::click(to, right - 100, bottom - 70),
                    _ => {
                        win::alt_tab(Duration::from_millis(200), false);
                        true
                    }
                };
                match done.then(|| measure(&case, &[to], Duration::from_secs(2))) {
                    Some(Some(switch)) => cases.push(switch),
                    other => {
                        let why = if other.is_none() {
                            "covered"
                        } else {
                            "no_notice"
                        };
                        println!("switch item=7 case={case} skipped={why}");
                        skipped += 1;
                    }
                }
            }
        }
    }

    // 前面を替えずに重なりだけを変え、トップレベルの重なりの変化で知らせが届くかを見る。
    let mut order_only = Vec::new();
    let mut order_notices = Vec::new();
    for round in 0..4 {
        if win::foreground() != Some(fast_win) && !bring_forward(fast_win, fast_win) {
            break;
        }
        let (name, up) = [("slow", slow_win), ("fast", fast_win)][round % 2];
        let before = up.above();
        take();
        let written = up.raise_through_topmost();
        pump(Duration::from_millis(300));
        let mut notices = take_and_print(7, "order_only");
        notices.retain(|n| n.kind == "REORDER");
        let moved = before != 0 && up.above() == 0;
        println!(
            "order item=7 raised={name} written={written:?} moved={moved} fg_kept={} reorder={}",
            win::foreground() == Some(fast_win),
            notices.len(),
        );
        if moved {
            order_only.push(notices.len());
        }
        order_notices.extend(notices);
    }

    if !manual.is_zero() {
        println!(
            "manual item=7 secs={} switch between the two pilot windows with the taskbar",
            manual.as_secs()
        );
        let end = Instant::now() + manual;
        while Instant::now() < end {
            let left = end.saturating_duration_since(Instant::now());
            cases.extend(measure("manual", &ours, left));
        }
    }

    // どの窓番号と対象の番号で届くかは、本番の絞り込みが通す条件になる。
    let mut carriers: Vec<(Win, i32, usize)> = Vec::new();
    for n in cases.iter().flat_map(|c| &c.reorders).chain(&order_notices) {
        match carriers
            .iter_mut()
            .find(|c| (c.0, c.1) == (n.win, n.object))
        {
            Some(carrier) => carrier.2 += 1,
            None => carriers.push((n.win, n.object, 1)),
        }
    }
    for (win, object, count) in &carriers {
        println!(
            "carrier item=7 event=REORDER hwnd={:#x} class={} obj={object} count={count}",
            win.0,
            win.class()
        );
    }
    let in_switches: Vec<usize> = cases.iter().map(|c| c.reorders.len()).collect();
    println!(
        "SUMMARY item=7 part=reorder arrives={} in_switches={} in_order_only={} carriers={}",
        reorder_arrives(&[in_switches.as_slice(), order_only.as_slice()].concat()),
        reorder_arrives(&in_switches),
        reorder_arrives(&order_only),
        carriers.len(),
    );

    let late: Vec<&Switch> = cases.iter().filter(|c| c.result == Verdict::B).collect();
    let mut result = all(cases.iter().map(|c| c.result));
    if skipped > 0 && result == Verdict::A {
        result = Verdict::Unknown;
    }
    println!(
        "SUMMARY item=7 result={result} cases={} late={} skipped={skipped} off_top_at_tick={} never_on_top={} \
         max_top_lag_ms={:.2} late_with_reorder_on_top={} \
         (A: on top within 1 ms of the notice and at the next tick; B: a tick right after the notice can miss it)",
        cases.len(),
        late.len(),
        cases.iter().filter(|c| c.at_tick != 0).count(),
        cases.iter().filter(|c| c.top_lag_ms.is_none()).count(),
        cases
            .iter()
            .filter_map(|c| c.top_lag_ms)
            .fold(0.0, f64::max),
        late.iter().filter(|c| c.reorder_saw_top).count(),
    );
    Ok(())
}
