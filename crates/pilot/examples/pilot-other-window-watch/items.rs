//! 項 1〜4 と 6: 管理者の相手・挿入位置・登録の幅・最後の枠。

use std::time::{Duration, Instant};

use super::bindings::*;
use super::target::{Cmd, Target, query_elevated};
use super::verdict::{ScopeRow, Verdict, a_if, all, elevated_notices, kind_scope};
use super::watch::{Hooks, Notice, millis, pump, pump_until, take, take_and_print};
use super::win::{self, CLASS_ELEVATED, CLASS_OWN, Win};

/// 1 つの操作の後に知らせを待つ長さ。
const STEP: Duration = Duration::from_millis(500);

unsafe extern "system" fn own_wndproc(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: OS から受けた引数をそのまま渡す。
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

/// 自分の小さい窓（ゴーストの窓の代わり）。
pub struct Own(pub Win);

impl Own {
    pub fn new() -> Self {
        let ex = WS_EX_TOOLWINDOW as u32;
        let own = win::create(
            CLASS_OWN,
            Some(own_wndproc),
            WS_POPUP,
            ex,
            [320, 320, 160, 120],
        );
        own.show(SW_SHOWNOACTIVATE);
        Self(own)
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        // SAFETY: このスレッドが作った自分の窓を 1 回だけ壊す。
        let _ = unsafe { DestroyWindow(self.0.raw()) };
    }
}

/// `to` に `on` の操作を頼み、届いた知らせを出して返す。
fn step(item: u8, name: &str, cmd: Cmd, to: Win, on: Win) -> Vec<Notice> {
    println!(
        "step item={item} step={name} t={:.1}",
        millis(Instant::now())
    );
    take();
    cmd.post(to, on);
    pump(STEP);
    take_and_print(item, name)
}

fn count(notices: &[Notice], kind: &str, win: Win, thread: bool) -> usize {
    notices
        .iter()
        .filter(|n| n.kind == kind && n.win == win && n.thread_scope == thread)
        .count()
}

/// 相手が前面になるまで待つ。
pub fn bring_forward(to: Win, on: Win) -> bool {
    Cmd::Foreground.post(to, on);
    let ok = pump_until(Duration::from_secs(1), || win::foreground() == Some(on));
    pump(Duration::from_millis(300));
    ok && win::foreground() == Some(on)
}

/// 失敗した時に訳を読めるよう、`win` の前後の窓を手前から順に出す。
fn print_neighbours(item: u8, case: &str, role: &str, win: Win) {
    let mut near: Vec<(i32, Win)> = (1..=6).map(|n| -n).zip(win.in_front()).collect();
    near.reverse();
    near.push((0, win));
    near.extend((1..=4).zip(win.behind()));
    for (offset, w) in near {
        println!(
            "neighbour item={item} case={case} of={role} offset={offset} hwnd={:#x} class={} topmost={} {}",
            w.0,
            w.class(),
            w.topmost(),
            w.state(),
        );
    }
}

/// `own` を `after` の直後へ置き、`back` のすぐ手前（`over`）か、`after` のすぐ後ろに来たかを読む。
fn place(item: u8, case: &str, own: Win, after: Win, over: Option<Win>) -> Verdict {
    let reset = own.place_after(HWND_BOTTOM);
    pump(Duration::from_millis(50));
    let fg = win::foreground();
    let background = fg.is_none_or(|f| f.thread_process().1 != std::process::id());
    let written = own.place_after(after.raw());
    pump(Duration::from_millis(50));
    let placed = match over {
        Some(back) => own.directly_over(back) && own.in_front().any(|w| w == after),
        None => after.directly_over(own),
    };
    let ok = written.is_ok() && placed && !own.topmost();
    println!(
        "place item={item} case={case} after={:#x} after_class={} background={} reset={reset:?} \
         written={written:?} placed={placed} own_topmost={} fg_kept={} ok={ok}",
        after.0,
        after.class(),
        background as u8,
        own.topmost(),
        win::foreground() == fg,
    );
    if !ok {
        print_neighbours(item, case, "placed", own);
        print_neighbours(item, case, "anchor", over.unwrap_or(after));
    }
    if background {
        a_if(ok)
    } else {
        Verdict::Unknown
    }
}

/// 前面の `back` の 1 つ手前の窓を挿入位置にする。最前面の窓しか無ければ `None`。
fn place_before(item: u8, case: &str, own: Win, back: Win) -> Option<Verdict> {
    let prev = back.in_front().find(|w| *w != own);
    match prev {
        Some(p) if !p.topmost() => Some(place(item, case, own, p, Some(back))),
        other => {
            let class = other.map(Win::class).unwrap_or_default();
            println!(
                "place item={item} case={case} skipped=no_normal_window_in_front prev=[{class}]"
            );
            None
        }
    }
}

/// 項 2: 裏のプロセスから、前面の窓のすぐ手前の窓を挿入位置にする。
pub fn insert_from_background() -> Result<(), String> {
    let own = Own::new();
    let front = Own::new();
    let back = Target::spawn(&["--x=250", "--y=250"])?;
    let mut verdicts = Vec::new();
    for round in 0..3 {
        let _ = front.0.place_after(HWND_BOTTOM);
        let ready = bring_forward(back.win, back.win);
        println!("round item=2 round={round} foreground={ready}");
        if !ready {
            verdicts.push(Verdict::Unknown);
            continue;
        }
        verdicts.extend(place_before(2, "as_is", own.0, back.win));

        // 前の場面で前面の窓のすぐ手前に置いた窓が残ると、手前の窓との間に挟まるので、先に奥へ下げる。
        let _ = own.0.place_after(HWND_BOTTOM);
        let written = front.0.raise_through_topmost();
        pump(Duration::from_millis(50));
        let raised = front.0.directly_over(back.win) && !front.0.topmost();
        println!(
            "place item=2 case=band_raise written={written:?} in_front={} directly_over={raised} own_topmost={} fg_kept={}",
            back.win.in_front().any(|w| w == front.0),
            front.0.topmost(),
            win::foreground() == Some(back.win),
        );
        if raised {
            verdicts.push(place(2, "window_in_front", own.0, front.0, Some(back.win)));
        } else {
            println!("place item=2 case=window_in_front skipped=not_raised");
            print_neighbours(2, "band_raise", "raised", front.0);
            print_neighbours(2, "band_raise", "anchor", back.win);
            verdicts.push(Verdict::Unknown);
        }
    }
    println!(
        "SUMMARY item=2 result={} cases={} ok={} (A: insert after the window in front works)",
        all(verdicts.iter().copied()),
        verdicts.len(),
        verdicts.iter().filter(|v| **v == Verdict::A).count(),
    );
    Ok(())
}

/// 項 4: 知らせごとに、相手のスレッドに絞った登録で足りるか。
pub fn hook_scope() -> Result<(), String> {
    let own = Own::new();
    let target = Target::spawn(&[])?;
    let mover = Target::spawn(&["--hidden"])?;
    let hooks = Hooks::install(&[target.win])?;
    let mut rows = Vec::new();
    let mut add = |notices: &[Notice], win: Win, actor: &'static str, kinds: &[&'static str]| {
        for &kind in kinds {
            let row = ScopeRow {
                kind,
                actor,
                thread: count(notices, kind, win, true),
                global: count(notices, kind, win, false),
            };
            println!(
                "scope item=4 event={kind} by={} thread={} global={}",
                row.actor, row.thread, row.global
            );
            rows.push(row);
        }
    };
    let steps: [(&str, Cmd, &[&str]); 8] = [
        ("move", Cmd::Move, &["LOCATIONCHANGE"]),
        ("size", Cmd::Size, &["LOCATIONCHANGE"]),
        ("maximize", Cmd::Maximize, &["LOCATIONCHANGE"]),
        ("restore_max", Cmd::Restore, &["LOCATIONCHANGE"]),
        ("minimize", Cmd::Minimize, &["MINIMIZESTART"]),
        ("restore_min", Cmd::Restore, &["MINIMIZEEND"]),
        ("hide", Cmd::Hide, &["HIDE"]),
        ("show", Cmd::Show, &["SHOW"]),
    ];
    for (actor, to) in [("self", target.win), ("other", mover.win)] {
        for (name, cmd, kinds) in steps {
            let notices = step(4, &format!("{name}/{actor}"), cmd, to, target.win);
            add(&notices, target.win, actor, kinds);
        }
    }

    own.0.take_foreground();
    pump(STEP);
    take();
    println!(
        "step item=4 step=desktop_new t={:.1}",
        millis(Instant::now())
    );
    win::chord(&[VK_LWIN, VK_CONTROL, b'D' as i32]);
    let left = pump_until(Duration::from_secs(3), || target.win.state().cloaked != 0);
    pump(STEP);
    let notices = take_and_print(4, "desktop_new");
    add(&notices, target.win, "desktop", &["CLOAKED"]);
    if left {
        // 閉じるのは、相手の隠れで「新しいデスクトップに居る」と分かった時だけ。
        println!(
            "step item=4 step=desktop_back t={:.1}",
            millis(Instant::now())
        );
        win::chord(&[VK_LWIN, VK_CONTROL, VK_F4]);
        let back = || target.win.state().cloaked == 0;
        let mut returned = pump_until(Duration::from_secs(2), back);
        for _ in 0..10 {
            if returned {
                break;
            }
            win::chord(&[VK_LWIN, VK_CONTROL, VK_LEFT]);
            returned = pump_until(Duration::from_secs(1), back);
        }
        pump(STEP);
        let notices = take_and_print(4, "desktop_back");
        add(&notices, target.win, "desktop", &["UNCLOAKED"]);
        println!("desktop item=4 returned={returned}");
    } else {
        println!("desktop item=4 switched=false (check the task view for a leftover desktop)");
    }

    let notices = step(4, "close/self", Cmd::Close, target.win, target.win);
    add(&notices, target.win, "self", &["DESTROY"]);
    drop(hooks);

    let mut killed = Target::spawn(&[])?;
    let _hooks = Hooks::install(&[killed.win])?;
    pump(STEP);
    take();
    println!(
        "step item=4 step=close/kill t={:.1}",
        millis(Instant::now())
    );
    killed.kill();
    pump(STEP);
    let notices = take_and_print(4, "close/kill");
    add(&notices, killed.win, "kill", &["DESTROY"]);

    let kinds = [
        "LOCATIONCHANGE",
        "MINIMIZESTART",
        "MINIMIZEEND",
        "HIDE",
        "SHOW",
        "CLOAKED",
        "UNCLOAKED",
        "DESTROY",
    ];
    let verdicts = kinds.map(|kind| (kind, kind_scope(&rows, kind)));
    let per_kind = verdicts.map(|(kind, v)| format!("{kind}={v}")).join(" ");
    println!(
        "SUMMARY item=4 result={} {per_kind} (A: TargetThread is enough, B: Everywhere)",
        all(verdicts.map(|(_, v)| v)),
    );
    Ok(())
}

/// 項 6: 最後の枠になった後に知らせが来るか。
pub fn last_frame() -> Result<(), String> {
    let target = Target::spawn(&[])?;
    let _hooks = Hooks::install(&[target.win])?;
    let win = target.win;
    let ready = bring_forward(win, win);
    println!("ready item=6 foreground={ready}");
    let mut verdicts = Vec::new();
    for round in 0..3 {
        for (name, cmd) in [
            ("maximize", Cmd::Maximize),
            ("restore_max", Cmd::Restore),
            ("minimize", Cmd::Minimize),
            ("restore_min", Cmd::Restore),
            ("maximize_again", Cmd::Maximize),
            ("minimize_from_max", Cmd::Minimize),
            ("restore_to_max", Cmd::Restore),
            ("restore_last", Cmd::Restore),
        ] {
            let before = win.state();
            let mut last = before;
            let mut changed_at = None;
            take();
            let start = Instant::now();
            cmd.post(win, win);
            pump_until(Duration::from_millis(1200), || {
                let now = win.state();
                if now != last {
                    (last, changed_at) = (now, Some(Instant::now()));
                    println!(
                        "frame item=6 step={name} t={:.1} {now}",
                        millis(Instant::now())
                    );
                }
                false
            });
            let step = format!("{name}#{round}");
            let notices = take_and_print(6, &step);
            let notice = notices
                .iter()
                .rfind(|n| n.win == win && !matches!(n.kind, "FOREGROUND" | "NAMECHANGE"));
            let since = |at: Instant| (at - start).as_secs_f64() * 1000.0;
            let verdict = match (changed_at, notice) {
                (None, _) => Verdict::Unknown,
                (Some(_), None) => Verdict::B,
                (Some(_), Some(n)) => a_if(n.state == last),
            };
            println!(
                "settle item=6 step={step} last_change_ms={:.1} last_notice_ms={:.1} last_notice={} result={verdict}",
                changed_at.map_or(-1.0, since),
                notice.map_or(-1.0, |n| since(n.at)),
                notice.map_or("-", |n| n.kind),
            );
            verdicts.push(verdict);
        }
    }
    println!(
        "SUMMARY item=6 result={} cases={} ok={} (A: the last notice already sees the final frame)",
        all(verdicts.iter().copied()),
        verdicts.len(),
        verdicts.iter().filter(|v| **v == Verdict::A).count(),
    );
    Ok(())
}

/// 項 1・3: 開発者が管理者として起こした相手を待ち、挿入位置と知らせを調べる。
pub fn elevated(notices: bool, insert: bool, wait: Duration) -> Result<(), String> {
    if win::is_admin() {
        return Err("items 1 and 3 need the tool to run without administrator rights".to_string());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    println!(
        "waiting for the elevated target up to {} s. Run this in PowerShell and allow UAC:",
        wait.as_secs()
    );
    println!(
        "Start-Process -FilePath '{}' -ArgumentList 'target','--elevated' -Verb RunAs -WindowStyle Hidden",
        exe.display()
    );
    let own = Own::new();
    let mut found = None;
    pump_until(wait, || {
        found = win::find(CLASS_ELEVATED);
        found.is_some()
    });
    let target = found.ok_or("the elevated target did not appear")?;
    pump(STEP);
    let mut admin = None;
    pump_until(Duration::from_secs(10), || {
        admin = query_elevated(target);
        admin.is_some()
    });
    let valid = admin == Some(true);
    println!(
        "elevated item=1,3 target_admin={admin:?} valid={valid} {}",
        target.state()
    );
    // 権限の差が無い走りの結果は、A とも B とも読ませない。
    let judge = |v: Verdict| if valid { v } else { Verdict::Unknown };

    if insert {
        let mut verdicts = Vec::new();
        for round in 0..3 {
            let ready = (0..3).any(|_| bring_forward(target, target));
            println!("round item=3 round={round} foreground={ready}");
            verdicts.push(place(3, "behind_foreground", own.0, target, None));
            let _ = place_before(3, "in_front", own.0, target);
            let away = bring_forward(target, own.0);
            println!("round item=3 round={round} own_foreground={away}");
            let _ = own.0.place_after(HWND_BOTTOM);
            let written = own.0.place_after(target.raw());
            let ok = written.is_ok() && target.directly_over(own.0);
            println!("place item=3 case=behind_background written={written:?} ok={ok}");
            verdicts.push(a_if(ok));
        }
        println!(
            "SUMMARY item=3 result={} cases={} ok={} (A: insert after an elevated window works)",
            judge(all(verdicts.iter().copied())),
            verdicts.len(),
            verdicts.iter().filter(|v| **v == Verdict::A).count(),
        );
    }
    let result = if notices {
        watch_elevated(target, own.0, judge)
    } else {
        Ok(())
    };
    if target.exists() {
        Cmd::Close.post(target, target);
        pump(STEP);
    }
    result
}

fn watch_elevated(target: Win, own: Win, judge: impl Fn(Verdict) -> Verdict) -> Result<(), String> {
    let (_hooks, refused) = Hooks::install_allowing_refusal(&[target])?;
    for e in &refused {
        println!("warn item=1 scope=thread {e}");
    }
    let mut seen = Vec::new();
    let mut happened = false;
    for _ in 0..3 {
        step(1, "foreground_away", Cmd::Foreground, target, own);
        let away = win::foreground() != Some(target);
        seen = step(1, "foreground", Cmd::Foreground, target, target);
        // 元から前面に居たままでは、知らせが来なくても「届かない」とは言えない。
        happened = away && win::foreground() == Some(target);
        if happened {
            break;
        }
    }
    let before = target.state();
    let mut framed = before.frame.is_some();
    for (name, cmd) in [
        ("move", Cmd::Move),
        ("size", Cmd::Size),
        ("maximize", Cmd::Maximize),
        ("restore_max", Cmd::Restore),
        ("minimize", Cmd::Minimize),
        ("restore_min", Cmd::Restore),
        ("hide", Cmd::Hide),
        ("show", Cmd::Show),
    ] {
        seen.extend(step(1, name, cmd, target, target));
        let state = target.state();
        println!("state item=1 step={name} {state}");
        // 本番が枠を読むのは、見えていて最小化されていない窓だけ。
        framed &= state.frame.is_some() || !state.visible || state.minimized;
        happened &= match name {
            // 枠が読めない時は動いたかを比べられないが、それだけで結果は B に決まる。
            "move" => state.frame != before.frame || !framed,
            "minimize" => state.minimized,
            "restore_min" => !state.minimized,
            "hide" => !state.visible,
            "show" => state.visible,
            _ => true,
        };
    }
    seen.extend(step(1, "close", Cmd::Close, target, target));
    happened &= !target.exists();

    let foreground = count(&seen, "FOREGROUND", target, false);
    let rows = [
        "LOCATIONCHANGE",
        "DESTROY",
        "MINIMIZESTART",
        "MINIMIZEEND",
        "HIDE",
        "SHOW",
    ]
    .map(|kind| ScopeRow {
        kind,
        actor: "self",
        thread: count(&seen, kind, target, true),
        global: count(&seen, kind, target, false),
    });
    let line: String = rows
        .iter()
        .map(|r| format!(" {}=thread:{},global:{}", r.kind, r.thread, r.global))
        .collect();
    let (verdict, thread_enough) = elevated_notices(framed, foreground, &rows);
    let result = if happened {
        judge(verdict)
    } else {
        Verdict::Unknown
    };
    println!(
        "SUMMARY item=1 result={result} thread_enough={thread_enough} thread_hooks_refused={} \
         steps_happened={happened} frame_readable={framed} FOREGROUND=global:{foreground}{line} \
         (A: all notices arrive through the thread hook and the frame is readable, \
         PARTIAL: not all of them do, B: foreground, location or destroy never arrives or no frame)",
        refused.len(),
    );
    Ok(())
}
