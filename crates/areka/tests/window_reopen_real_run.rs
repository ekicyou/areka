//! 窓の開閉をくり返し、1 回あたりの private とハンドルの増えを出す走り。
//!
//! 有効にするのは環境変数 `AREKA_WINDOW_REOPEN`（開閉の回数）。未設定なら、どの走りも何もせずに終わる。
//! 回数が [`JUDGE_ROUNDS`](growth::JUDGE_ROUNDS) より少ない走りは当たりを付けるだけで、増えの有無は決めない。
//!
//! 走りは 1 つずつ、名前を指して回す。先に、同じ組の待つだけの走り（`*_idle`）を同じ回数で回しておく。
//! 待つだけの走りも areka や操作の窓を出すので、どの走りも `tools/real-run.ps1` で包んで帯の下で回す。
//! 排他テストの机は、待つだけの走りのほかで取る。PowerShell:
//!
//! ```text
//! cargo build --release --manifest-path <絶対パス>\Cargo.toml -p areka-reactor --examples
//! $env:AREKA_WINDOW_REOPEN="100"; pwsh -NoProfile -File <絶対パス>\tools\real-run.ps1 -- cargo test --release --manifest-path <絶対パス>\Cargo.toml -p areka --test window_reopen_real_run upstream_text -- --exact --nocapture
//! ```
//!
//! areka を相手にする走りは、走りと同じ頼み方の `--no-run` で先に建てておく。`cargo build` は機能の違う
//! 別の areka.exe を同じ場所へ置くことがあり、更新時刻が変わると待つだけの走りと比べられない。
//!
//! 条件・回ごとの値・結果は `target\window-reopen\<走りの名>.txt` に残る。areka の記録は隣の
//! `<走りの名>-areka.log` に残る。

#[path = "window_reopen_real_run/areka.rs"]
mod areka;
#[allow(
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    reason = "テストごとに使う名が違い、束縛を共有するため"
)]
#[path = "support/bindings.rs"]
mod bindings;
#[path = "window_reopen_real_run/child.rs"]
mod child;
#[path = "real_screen/common.rs"]
mod common;
#[path = "reactor_real_run/desktop.rs"]
mod desktop;
#[path = "window_reopen_real_run/fresh.rs"]
mod fresh;
#[path = "window_reopen_real_run/growth.rs"]
mod growth;
#[path = "window_reopen_real_run/menu.rs"]
mod menu;
#[path = "window_reopen_real_run/races.rs"]
mod races;
#[path = "window_reopen_real_run/ways.rs"]
mod ways;

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

use areka::{Act, README, SETTINGS, areka_run};
use bindings::{PostMessageW, WM_CLOSE};
use child::{Child, Meter};
use common::per_monitor;
use desktop::{HOST_CLASS, Records, Win, windows_of};
use fresh::fresh_run;
use growth::{
    Sample, Slopes, Verdict, build_stamp, first_fitted_round, fit, judge, read_idle, write_idle,
};
use races::race_run;
use ways::ways_run;

const ROUNDS_ENV: &str = "AREKA_WINDOW_REOPEN";
const FOLDER: &str = "window-reopen";
/// 起こした子が落ち着くまでの待ち。
const START_WAIT: Duration = Duration::from_secs(10);
/// 開いたことを確かめてから閉じるまでの待ち。
const OPEN_FOR: Duration = Duration::from_millis(500);
const PACE: Pace = Pace {
    after_close: Duration::from_secs(3),
    interval: Duration::from_secs(5),
    limit: Duration::from_secs(600),
};

/// くり返しの間合い。
struct Pace {
    /// 閉じてから数を読むまで。
    after_close: Duration,
    /// 回の始まりの間隔。
    interval: Duration,
    /// 走り全体の上限。
    limit: Duration,
}

/// 最後まで進んだくり返しの値と、次の時刻に遅れた回。
struct Rounds {
    samples: Vec<Sample>,
    late: Vec<usize>,
}

/// 比べるプログラムの開き方と閉じ方。
#[derive(Clone, Copy)]
enum Opens {
    Nothing,
    /// 題で探し、`WM_CLOSE` で閉じる窓。
    Window(&'static str),
    /// 開いた後に自分でタイトルバーを外す窓。外した知らせを待ってから閉じる。
    StrippedWindow(&'static str),
    Menu,
}

/// 走りの回数と、同じ走りが重ならないようにする鍵。`None` なら走りは何もせずに返る。
fn gate(name: &str) -> Option<(usize, File)> {
    let rounds = rounds_from(std::env::var(ROUNDS_ENV).ok().as_deref());
    let Some(rounds) = rounds else {
        eprintln!("skip: {ROUNDS_ENV} is not set");
        return None;
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    assert!(
        names_only(&args, name),
        "{ROUNDS_ENV} is set: start one run by its name (<run> -- --exact --nocapture)"
    );
    if cfg!(debug_assertions) {
        panic!("measure with cargo test --release");
    }
    Some((rounds, lock(name)))
}

fn rounds_from(value: Option<&str>) -> Option<usize> {
    let value = value.map(str::trim).filter(|v| !v.is_empty())?;
    match value.parse() {
        Ok(rounds) if rounds > 0 => Some(rounds),
        _ => panic!("{ROUNDS_ENV} must be a round count: {value}"),
    }
}

/// 試験の引数が、この走り 1 つだけを指しているか。
fn names_only(args: &[String], name: &str) -> bool {
    let (options, names): (Vec<&String>, Vec<&String>) =
        args.iter().partition(|arg| arg.starts_with("--"));
    options.iter().any(|option| *option == "--exact") && names == [name]
}

fn lock(name: &str) -> File {
    let folder = target_folder();
    std::fs::create_dir_all(&folder).expect("the result folder");
    let file = File::create(folder.join(format!("{name}.lock"))).expect("the lock file");
    match file.try_lock() {
        Ok(()) => file,
        Err(TryLockError::WouldBlock) => panic!("{name} is already running"),
        Err(TryLockError::Error(e)) => panic!("cannot lock {name}: {:?}", e.kind()),
    }
}

fn target_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(r"..\..\target")
        .join(FOLDER)
}

/// 同じ組の待つだけの走りの名。
fn idle_name(name: &str) -> String {
    let group = name.split('_').next().unwrap_or(name);
    format!("{group}_idle")
}

/// 開閉（`cycle`）と数の読み取りを、決まった間隔でくり返す。止まったら回と理由を返す。
///
/// `started` は、子を起こす前の時刻。
fn repeat(
    rec: &mut Records,
    pace: &Pace,
    started: Instant,
    rounds: usize,
    mut read: impl FnMut() -> Result<Sample, String>,
    mut cycle: impl FnMut(&mut Records, usize) -> Result<(), String>,
) -> Result<Rounds, String> {
    rec.add(format!(
        "pace: every {} s, read {} s after close, run limit {} s, 1 MB = 1048576 bytes",
        pace.interval.as_secs(),
        pace.after_close.as_secs(),
        pace.limit.as_secs()
    ));
    let before = read().map_err(|e| format!("before the first round: {e}"))?;
    rec.add(format!(
        "before: private_mb={:.2} handles={}",
        before.private_mb, before.handles
    ));
    let begun = Instant::now();
    let mut done = Rounds {
        samples: Vec::with_capacity(rounds),
        late: Vec::new(),
    };
    for round in 1..=rounds {
        let stopped = |reason| format!("round {round}: {reason}");
        cycle(rec, round).map_err(stopped)?;
        sleep(pace.after_close);
        let sample = read().map_err(stopped)?;
        let next = pace.interval * round as u32;
        let late = begun.elapsed().saturating_sub(next);
        rec.add(format!(
            "round {round}: private_mb={:.2} handles={} late_ms={}",
            sample.private_mb,
            sample.handles,
            late.as_millis()
        ));
        done.samples.push(sample);
        if started.elapsed() > pace.limit {
            let limit = pace.limit.as_secs();
            return Err(stopped(format!("over the limit of {limit} s")));
        }
        if late.is_zero() {
            sleep(next.saturating_sub(begun.elapsed()));
        } else {
            done.late.push(round);
        }
    }
    Ok(done)
}

/// 比べるプログラム 1 本を起こして、開閉をくり返し、結果を残す。
fn example_run(name: &'static str, example: &'static str, content: &str, opens: Opens) {
    let Some((rounds, _lock)) = gate(name) else {
        return;
    };
    // 窓の矩形と画面の写しの座標を、どちらも物理の画素にそろえる。
    per_monitor();
    let mut rec = Records::new(FOLDER, name);
    let exe = example_exe(example);
    let run = reopen_example(&mut rec, &exe, example, content, opens, rounds);
    report(&mut rec, name, &exe, rounds, run);
}

/// この試験と同じプロファイルで作った example。
fn example_exe(example: &str) -> PathBuf {
    Path::new(env!("CARGO_BIN_EXE_areka"))
        .with_file_name("examples")
        .join(format!("{example}.exe"))
}

fn reopen_example(
    rec: &mut Records,
    exe: &Path,
    example: &'static str,
    content: &str,
    opens: Opens,
    rounds: usize,
) -> Result<Rounds, String> {
    let started = Instant::now();
    conditions(rec, exe, &format!("{example} {content}"), rounds)?;
    let mut child = Child::spawn(example, Command::new(exe).arg(content))?;
    let mut meter = Meter::start(child.pid())?;
    sleep(START_WAIT);
    child.alive()?;

    let done = repeat(
        rec,
        &PACE,
        started,
        rounds,
        || meter.read(),
        |rec, round| match opens {
            Opens::Nothing => child.alive(),
            Opens::Window(title) => reopen_window(&mut child, title, false, rec, round),
            Opens::StrippedWindow(title) => reopen_window(&mut child, title, true, rec, round),
            Opens::Menu => reopen_menu(&mut child, rec, round),
        },
    )?;
    let rest = child.end()?;
    if content == "list" {
        let released = rest.iter().filter(|line| *line == "released").count();
        let same = if released == rounds { "yes" } else { "no" };
        rec.add(format!(
            "released: closed={rounds} released={released} same={same}"
        ));
    }
    Ok(done)
}

/// 走りの条件を残す。
fn conditions(rec: &mut Records, exe: &Path, child: &str, rounds: usize) -> Result<(), String> {
    let stamp = build_stamp(exe).map_err(|e| {
        format!(
            "cannot read {} ({:?}); build it first",
            exe.display(),
            e.kind()
        )
    })?;
    let commit = Command::new("git")
        .args(["-C", env!("CARGO_MANIFEST_DIR"), "describe", "--always"])
        .args(["--dirty", "--abbrev=12", "--exclude=*"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default();
    rec.add(format!("child: {child}"));
    rec.add(format!("exe: {}", exe.display()));
    rec.add(format!("exe_modified_unix_ns: {stamp}"));
    rec.add(format!("commit: {commit}"));
    rec.add(format!("rounds: {rounds}"));
    Ok(())
}

fn reopen_window(
    child: &mut Child,
    title: &str,
    strips: bool,
    rec: &mut Records,
    round: usize,
) -> Result<(), String> {
    let pid = child.pid();
    let titled = || windows_of(pid).into_iter().find(|w| w.title == title);
    let shown = || titled().filter(|w| w.visible);
    child.send("open")?;
    child.wait_for("opening the window", shown)?;
    if strips {
        child.expect_line("stripped")?;
    }
    press_close(rec, round, shown)?;
    child.wait_for("closing the window", || titled().is_none().then_some(()))
}

/// 開いた窓を少し置いてから、`WM_CLOSE` を送る。
fn press_close(
    rec: &mut Records,
    round: usize,
    shown: impl Fn() -> Option<Win>,
) -> Result<(), String> {
    sleep(OPEN_FOR);
    let window = shown().ok_or("the window closed by itself")?;
    if round == 1 {
        picture(rec, "open", window.rect);
    }
    post_close(&window)
}

fn post_close(window: &Win) -> Result<(), String> {
    // SAFETY: 列挙した窓へ値だけを送る。窓が消えていれば失敗が返るだけ。
    let sent = unsafe { PostMessageW(window.h, WM_CLOSE as u32, 0, 0) };
    if sent.as_bool() {
        Ok(())
    } else {
        Err("WM_CLOSE was not taken".into())
    }
}

fn reopen_menu(child: &mut Child, rec: &mut Records, round: usize) -> Result<(), String> {
    child.expect_silence()?;
    child.send("open")?;
    child.expect_line("opened")?;
    sleep(OPEN_FOR);
    if round == 1 {
        let area = |w: &Win| (w.rect[2] - w.rect[0]) * (w.rect[3] - w.rect[1]);
        let menu = windows_of(child.pid())
            .into_iter()
            .filter(|w| w.visible && w.class != HOST_CLASS)
            .max_by_key(area)
            .ok_or("the menu has no visible window")?;
        picture(rec, "open", menu.rect);
    }
    // 前面を失ったメニューは、頼まなくても閉じる。
    child.expect_silence()?;
    child.send("close")?;
    child.expect_line("closed")
}

fn picture(rec: &mut Records, label: &str, rect: [i32; 4]) {
    let line = match rec.shot(label, rect) {
        Ok(path) => format!("picture: {}", path.display()),
        Err(reason) => format!("picture: failed ({reason})"),
    };
    rec.add(line);
}

/// 傾きと判定を残す。待つだけの走りなら、ほかの走りが引く値も書き出す。止まった走りは失敗にする。
fn report(rec: &mut Records, name: &str, exe: &Path, rounds: usize, run: Result<Rounds, String>) {
    let done = run.unwrap_or_else(|reason| {
        rec.add(format!("result: failed, no verdict: {reason}"));
        panic!("{name}: {reason}");
    });
    let list = |items: Vec<String>| match items.len() {
        0 => "0".to_owned(),
        count => format!("{count} ({})", items.join(", ")),
    };
    let late = done.late.iter().map(usize::to_string).collect();
    rec.add(format!("late rounds: {}", list(late)));
    let fit = fit(&done.samples);
    let steps = fit.steps.iter().map(|step| step.to_string()).collect();
    rec.add(format!("steps: {}", list(steps)));
    let per_round = |mb: Option<f64>, handles: Option<f64>| {
        let show = |slope: Option<f64>| slope.map_or("none".to_owned(), |v| format!("{v:+.3}"));
        format!(
            "private_mb_per_round={} handles_per_round={}",
            show(mb),
            show(handles)
        )
    };
    let private_mb = fit.private_mb.as_ref().ok().copied();
    rec.add(format!(
        "slope from round {} (idle not subtracted): {}",
        first_fitted_round(rounds),
        per_round(private_mb, fit.handles)
    ));

    let idle_name = idle_name(name);
    let idle_file = target_folder().join(format!("{idle_name}.idle.txt"));
    if name == idle_name {
        let zero = Slopes {
            private_mb: 0.0,
            handles: 0.0,
        };
        let verdict = judge(&fit, rounds, Ok(zero)).verdict;
        if let Some((private_mb, handles)) = private_mb.zip(fit.handles) {
            let slopes = Slopes {
                private_mb,
                handles,
            };
            write_idle(&idle_file, slopes, rounds, exe).expect("write the idle result");
        }
        rec.add(match verdict {
            Verdict::Grows | Verdict::Flat => "result: idle, subtracted from other runs".into(),
            other => format!("result: {other}"),
        });
        return;
    }
    let idle = read_idle(&idle_file, rounds, exe);
    if let Ok(idle) = &idle {
        rec.add(format!(
            "{idle_name}: {}",
            per_round(Some(idle.private_mb), Some(idle.handles))
        ));
    }
    let judged = judge(&fit, rounds, idle);
    rec.add(format!(
        "growth (idle subtracted): {}",
        per_round(judged.growth_mb, judged.growth_handles)
    ));
    rec.add(format!("result: {}", judged.verdict));
}

const UPSTREAM_WINDOW: Opens = Opens::Window("window_reopen test");
const FOUNDATION_WINDOW: Opens = Opens::Window("foundation_reopen test");

#[test]
fn upstream_idle() {
    example_run("upstream_idle", "window_reopen", "text", Opens::Nothing);
}

#[test]
fn upstream_blank() {
    example_run("upstream_blank", "window_reopen", "blank", UPSTREAM_WINDOW);
}

#[test]
fn upstream_text() {
    example_run("upstream_text", "window_reopen", "text", UPSTREAM_WINDOW);
}

#[test]
fn upstream_text_os_caption() {
    example_run(
        "upstream_text_os_caption",
        "window_reopen",
        "text-os-caption",
        UPSTREAM_WINDOW,
    );
}

/// 閉じる前にタイトルバーを宣言から外す。
#[test]
fn upstream_text_strip() {
    example_run(
        "upstream_text_strip",
        "window_reopen",
        "text-strip",
        Opens::StrippedWindow("window_reopen test"),
    );
}

/// 選択欄を包む部品のマウスの受け手が、閉じた数だけ破棄されたかも残す。
#[test]
fn upstream_list() {
    example_run("upstream_list", "window_reopen", "list", UPSTREAM_WINDOW);
}

#[test]
fn foundation_idle() {
    example_run(
        "foundation_idle",
        "foundation_reopen",
        "text",
        Opens::Nothing,
    );
}

#[test]
fn foundation_text() {
    example_run(
        "foundation_text",
        "foundation_reopen",
        "text",
        FOUNDATION_WINDOW,
    );
}

#[test]
fn foundation_menu() {
    example_run("foundation_menu", "foundation_reopen", "menu", Opens::Menu);
}

#[test]
fn areka_idle() {
    areka_run("areka_idle", Act::Nothing);
}

#[test]
fn areka_readme() {
    areka_run("areka_readme", Act::Window(&README));
}

#[test]
fn areka_settings() {
    areka_run("areka_settings", Act::Window(&SETTINGS));
}

#[test]
fn areka_menu_thumbnail() {
    areka_run("areka_menu_thumbnail", Act::Menu);
}

/// 増えは測らない。閉じる前後の頼みが、どの順でも失われないかを見る。
#[test]
fn close_races() {
    race_run("close_races");
}

/// 増えは測らない。回数は 1 でよい。「×」・Alt+F4・Esc・タスクバーの「閉じる」のどれで閉じても、記述を手放すかを見る。
#[test]
fn close_ways() {
    ways_run("close_ways");
}

/// 増えは測らない。回数は 1 でよい。巻き・タブ・拡大率を変えて閉じた説明書が、開き直すと初めの見え方に戻り、クリックなしで本文がキーを受けるかを見る。
#[test]
fn reopen_fresh() {
    fresh_run("reopen_fresh");
}

#[test]
fn runs_do_nothing_unless_a_round_count_is_given() {
    assert_eq!(rounds_from(None), None);
    assert_eq!(rounds_from(Some(" ")), None);
    assert_eq!(rounds_from(Some("100")), Some(100));
}

#[test]
#[should_panic(expected = "AREKA_WINDOW_REOPEN")]
fn a_bad_round_count_is_not_taken_as_unset() {
    rounds_from(Some("many"));
}

#[test]
fn only_one_run_is_started_at_a_time() {
    let only = |args: &str| {
        let args: Vec<String> = args.split_whitespace().map(str::to_owned).collect();
        names_only(&args, "upstream_text")
    };
    assert!(only("upstream_text --exact --nocapture"));
    assert!(!only("--nocapture"));
    assert!(!only("upstream_text --nocapture"));
    assert!(!only("upstream_text upstream_idle --exact"));
}

/// 数の読み取りと開閉を作り物にして、短い間合いでくり返す。
fn quick_repeat(
    name: &'static str,
    limit_ms: u64,
    mut read: impl FnMut(usize) -> Result<Sample, String>,
    mut cycle: impl FnMut(usize) -> Result<(), String>,
) -> Result<Rounds, String> {
    let pace = Pace {
        after_close: Duration::from_millis(1),
        interval: Duration::from_millis(100),
        limit: Duration::from_millis(limit_ms),
    };
    let mut reads = 0;
    repeat(
        &mut Records::new("window-reopen-test", name),
        &pace,
        Instant::now(),
        3,
        || {
            reads += 1;
            read(reads)
        },
        |_, round| cycle(round),
    )
}

fn sample(reads: usize) -> Result<Sample, String> {
    Ok(Sample {
        private_mb: reads as f64,
        handles: 1,
    })
}

#[test]
fn a_late_round_is_named_and_the_next_ones_catch_up() {
    let begun = Instant::now();
    let slow_first = |round| {
        if round == 1 {
            sleep(Duration::from_millis(120));
        }
        Ok(())
    };
    let rounds = quick_repeat("late", 60_000, sample, slow_first).unwrap();
    assert!(begun.elapsed() >= Duration::from_millis(300));
    assert_eq!(rounds.late.first(), Some(&1));
    // 1 回目の読みは開く前の値なので、列に入らない。
    let read: Vec<f64> = rounds.samples.iter().map(|s| s.private_mb).collect();
    assert_eq!(read, [2.0, 3.0, 4.0]);
}

#[test]
fn a_stopped_run_names_the_round_and_the_reason() {
    let stuck = |round| {
        if round == 2 {
            Err("stuck".to_owned())
        } else {
            Ok(())
        }
    };
    let gone = |reads| {
        if reads == 4 {
            Err("gone".to_owned())
        } else {
            sample(reads)
        }
    };
    let expect = |run: Result<Rounds, String>, reason: &str| {
        assert_eq!(run.err().as_deref(), Some(reason));
    };
    expect(
        quick_repeat("open", 60_000, sample, stuck),
        "round 2: stuck",
    );
    expect(
        quick_repeat("read", 60_000, gone, |_| Ok(())),
        "round 3: gone",
    );
    expect(
        quick_repeat("limit", 0, sample, |_| Ok(())),
        "round 1: over the limit of 0 s",
    );
}
