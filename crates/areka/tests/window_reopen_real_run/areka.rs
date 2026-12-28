//! areka を起こし、MCP から台本を送って窓を開閉する走り。

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use areka_ghost::catalog::readme_file;
use real_run_kit::{EndedBy, Launch, RealRun, Run, Staged};
use sample_ghost_kit::ascii;

use crate::child::{Meter, WAIT, wait_until};
use crate::common::{json, per_monitor, wait_new};
use crate::desktop::{self, Records, Win, windows_of};
use crate::menu::{ThumbnailMenu, reactor_thread};
use crate::{
    FOLDER, PACE, Rounds, START_WAIT, conditions, gate, idle_name, press_close, repeat, report,
};

/// 走りの上限（10 分）より長くする。
const SAFETY_EXIT: Duration = Duration::from_secs(660);
const DEADLINE: Duration = Duration::from_secs(720);
const RUST_LOG: &str = "info,areka_reactor=debug,areka::menu=debug";
/// 起動のトークを待つ上限。
const BOOT_TALK_SECS: u64 = 90;
const BOOT_TALK_DONE: &str = "event=\"steady_talk_done\"";
const MINIMUM_RELEASED: &str = "event=\"reactor_window_minimum_released\"";
/// 何もしない台本。
const NOTHING: &str = r"\0\e";

/// 台本で開く areka の窓。
pub struct AppWindow {
    pub script: &'static str,
    title_end: &'static str,
    pub opened: &'static str,
    closed: &'static str,
}

pub const README: AppWindow = AppWindow {
    script: r"\0\![open,readme]\e",
    title_end: " の説明書",
    opened: "event=\"reactor_text_window_opened\"",
    closed: "event=\"reactor_text_window_closed\"",
};
pub const SETTINGS: AppWindow = AppWindow {
    script: r"\0\![open,configurationdialog]\e",
    title_end: "設定",
    opened: "event=\"reactor_settings_window_opened\"",
    closed: "event=\"reactor_settings_window_closed\"",
};

/// 1 回ごとにすること。
#[derive(Clone, Copy)]
pub enum Act {
    /// 何もしない台本を送る。
    Nothing,
    Window(&'static AppWindow),
    /// サムネイルの出る右クリックメニュー。
    Menu,
}

/// areka を起こして、`act` をくり返し、結果を残す。
pub fn areka_run(name: &'static str, act: Act) {
    let Some((rounds, _lock)) = gate(name) else {
        return;
    };
    assert_eq!(matches!(act, Act::Nothing), name == idle_name(name));
    // 窓の矩形と画面の写しの座標を、どちらも物理の画素にそろえる。
    per_monitor();
    let mut rec = Records::new(FOLDER, name);
    let exe = Path::new(env!("CARGO_BIN_EXE_areka"));
    let does = match act {
        Act::Nothing => NOTHING,
        Act::Window(window) => window.script,
        Act::Menu => "right click menu with a thumbnail",
    };
    let run = with_areka(&mut rec, does, rounds, |rec, child, started| {
        reopen_areka(rec, child, act, started, rounds)
    });
    report(&mut rec, name, exe, rounds, run);
}

/// areka を起こして `job` をさせ、areka の記録を残して閉じる。`job` には、子を起こす前の時刻も渡す。
pub fn with_areka<T>(
    rec: &mut Records,
    does: &str,
    rounds: usize,
    job: impl FnOnce(&mut Records, &mut desktop::Child, Instant) -> Result<T, String>,
) -> Result<T, String> {
    let started = Instant::now();
    let exe = Path::new(env!("CARGO_BIN_EXE_areka"));
    conditions(rec, exe, &format!("areka emo2 {does}"), rounds)?;
    let run = RealRun::new(exe)
        .launch(Launch::Sample {
            name: "emo2".into(),
            balloon: Some("emo2-kakukaku".into()),
        })
        .rust_log(RUST_LOG)
        .safety_exit(SAFETY_EXIT)
        .deadline(DEADLINE)
        .real_reactor_runtime()
        .before_spawn(complete_sample)
        .spawn();
    let mut child = desktop::Child {
        run,
        reactor_tid: None,
    };
    let done = job(rec, &mut child, started);
    // 子を閉じる所で落ちても、止まった回と理由と記録を残す。
    if let Err(reason) = &done {
        rec.add(format!("stopped: {reason}"));
    }
    rec.save("areka.log", &child.run.output());
    let done = done?;
    let ended = child.run.close();
    if ended.by != EndedBy::UserClose || !ended.status.success() {
        return Err(ascii(&format!("areka did not end as asked: {ended:?}")));
    }
    Ok(done)
}

/// 検体に説明書が無ければ、短いものを置く。シェルの行を指すと出るように、ゴーストのサムネイルをシェルへ写す。
///
/// 待つだけの走りと条件がそろうように、どの走りでも同じ物を置く。
fn complete_sample(staged: &Staged<'_>) {
    let ghost = staged.ghost_folder().expect("検体の写しのゴースト");
    if readme_file(ghost, &ghost.join(r"ghost\master\descript.txt")).is_none() {
        std::fs::write(ghost.join("readme.txt"), "readme\r\n").expect("説明書を置く");
    }
    std::fs::copy(
        ghost.join("thumbnail.jpg"),
        ghost.join(r"shell\master\thumbnail.jpg"),
    )
    .expect("サムネイルを写す");
}

pub fn wait_boot_talk(run: &Run) -> Result<(), String> {
    wait_new(run, BOOT_TALK_DONE, 0, BOOT_TALK_SECS)
        .map(|_| ())
        .ok_or_else(|| format!("the boot talk did not end in {BOOT_TALK_SECS} s"))
}

fn reopen_areka(
    rec: &mut Records,
    child: &mut desktop::Child,
    act: Act,
    started: Instant,
    rounds: usize,
) -> Result<Rounds, String> {
    wait_boot_talk(&child.run)?;
    let mut meter = Meter::start(child.run.pid())?;
    sleep(START_WAIT);
    if matches!(act, Act::Menu) {
        child.reactor_tid = Some(reactor_thread(child.run.pid())?);
    }
    let mut menu = ThumbnailMenu::default();
    let done = repeat(
        rec,
        &PACE,
        started,
        rounds,
        || meter.read(),
        |rec, round| match act {
            Act::Nothing => play(&mut child.run, NOTHING),
            Act::Window(window) => reopen_app_window(&mut child.run, window, rec, round),
            Act::Menu => menu.reopen(child, rec, round),
        },
    )?;
    if let Act::Window(window) = act {
        rec.add(minimums_released(&child.run.output(), window.closed)?);
    }
    Ok(done)
}

/// `window` の題の窓（隠れた窓も含む）。
pub fn titled(pid: u32, window: &AppWindow) -> Option<Win> {
    windows_of(pid)
        .into_iter()
        .find(|w| w.title.ends_with(window.title_end))
}

pub fn play(run: &mut Run, script: &str) -> Result<(), String> {
    let args = format!("{{\"script\":{}}}", json(script));
    match run.call("sakurascript", &args) {
        Ok(reply) if !reply.is_error => Ok(()),
        Ok(reply) => Err(format!("areka refused the script: {}", ascii(&reply.text))),
        Err(e) => Err(format!(
            "the script did not reach areka: {}",
            ascii(&e.to_string())
        )),
    }
}

fn reopen_app_window(
    run: &mut Run,
    window: &AppWindow,
    rec: &mut Records,
    round: usize,
) -> Result<(), String> {
    let pid = run.pid();
    let titled = || titled(pid, window);
    let shown = || titled().filter(|w| w.visible);
    play(run, window.script)?;
    record(run, window.opened, round - 1)?;
    wait_until("showing the window", || Ok(shown()))?;
    press_close(rec, round, shown)?;
    record(run, window.closed, round - 1)?;
    wait_until("closing the window", || {
        Ok(titled().is_none().then_some(()))
    })
}

/// `needle` の記録が `count` 本を超えるまで待つ。
pub fn record(run: &Run, needle: &str, count: usize) -> Result<(), String> {
    wait_new(run, needle, count, WAIT.as_secs())
        .map(|_| ())
        .ok_or_else(|| format!("no new record {needle} in {} s", WAIT.as_secs()))
}

/// 閉じた窓の数だけ、最小の大きさの控えが消えたか。
fn minimums_released(log: &str, closed: &str) -> Result<String, String> {
    let count = |needle| log.lines().filter(|line| line.contains(needle)).count();
    let (closed, released) = (count(closed), count(MINIMUM_RELEASED));
    let line = format!("minimum sizes: closed={closed} released={released}");
    if closed == released {
        Ok(line)
    } else {
        Err(line)
    }
}

#[test]
fn a_window_whose_minimum_size_stays_fails_the_run() {
    let round = format!(
        "INFO x {}\nDEBUG x {MINIMUM_RELEASED} kind=\"text\"\n",
        README.closed
    );
    let log = round.repeat(3);
    assert_eq!(
        minimums_released(&log, README.closed).as_deref(),
        Ok("minimum sizes: closed=3 released=3")
    );
    let kept = format!("{log}INFO x {}\n", README.closed);
    assert!(minimums_released(&kept, README.closed).is_err());
}
