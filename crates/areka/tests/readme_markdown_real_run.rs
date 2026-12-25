//! 上限いっぱいの Markdown の説明書を 3 つのタブで開く、実機の確かめ。
//!
//! 検体 emo2 の写しのゴースト・シェル・バルーンに、上限いっぱいの `readme.md` と画像を置き、筋書き
//! `AREKA_REACTOR_TRIAL=readme:0,0` で説明書の窓を開く。落ちずに開くこと・描画の tick が途切れないこと・
//! 終了コード 0 を確かめ、開くまでの時間と、開いた後に窓が応えなかった最長の時間を控える。
//! 窓が組んで描くのは選ばれているタブ（ゴースト）だけなので、置く場所を回して 3 回起こす。いちばん長く
//! 応えなかった置き方は、1 回の値に頼らないように、もう 2 回起こす。
//!
//! 本物の窓を出すので、排他テストの机を持って回す。マウスとキーの入力は送らない。有効にするのは環境変数
//! `AREKA_REACTOR_REAL_RUN`（空でない値）。未設定なら即 return する。
//! 応えない時間の上限は最適化したビルドの実測から決めたので、必ず `--release` を付けて回す（PowerShell）:
//!     $env:AREKA_REACTOR_REAL_RUN="1"; cargo test --release --manifest-path <絶対パス>\Cargo.toml -p areka --test readme_markdown_real_run three_readmes -- --nocapture
//! 記録の行と画面の写しは `target\readme-markdown\` へ、検体の写しと子の一時フォルダは `target\` の下に取る。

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
#[path = "real_screen/common.rs"]
mod common;
#[path = "reactor_real_run/desktop.rs"]
mod desktop;
#[path = "readme_markdown_real_run/specimen.rs"]
mod specimen;

use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use bindings::{
    CreateWindowExW, DispatchMessageW, GetMessageW, HWND, HWND_MESSAGE, MSG, PostMessageW,
    SMTO_NORMAL, SendMessageTimeoutW, WM_CLOSE, WM_NULL,
};
use common::{lines_with, per_monitor};
use desktop::{Records, field_text, gate_closed, windows_of};
use real_run_kit::{EndedBy, Launch, RealRun, Run};
use specimen::{Amounts, LIMITS};
use windows_core::w;

const RUST_LOG: &str = "info,areka_reactor=debug,areka::reactor=debug,\
                        areka::menu::readme_load=debug,wintf::tick=debug";
/// 子が自分で終わるまで。開いた窓の応えを待つのもこの長さまでなので、窓も主スレッドも固まった走りは、
/// 待つのをやめて失敗になり、子は `Run` の破棄で終わる。
const SAFETY_EXIT: Duration = Duration::from_secs(60);
const DEADLINE: Duration = Duration::from_secs(75);
/// 開いた窓を見る最短の長さ。筋書きが 1 回目の頼みの 10 秒後にもう一度開くので、その分も入れる。
const WATCH: Duration = Duration::from_millis(11_500);
/// 窓が落ち着いたと見る、すぐ応え続けた長さ。
const QUIET: Duration = Duration::from_secs(1);
/// これより遅い応えを、固まったと数える。
const SLOW: Duration = Duration::from_millis(100);
/// 窓が応えない時間の上限。ふだんの値（2 秒ほど）に、ほかの仕事の重なりを見込んだ余裕を足した数。
const NO_ANSWER_LIMIT: Duration = Duration::from_secs(5);
/// 主スレッドが止まっていないと見る tick の窓の実長の上限。
const TICK_WINDOW_LIMIT_MS: u64 = 2_000;

const REQUESTED: &str = "event=\"readme_window_requested\"";
const LOADED: &str = "event=\"readme_window_loaded\"";
// The readme window is number 1; the scenario also opens the version window, number 0.
const OPENED: &str = "event=\"reactor_text_window_opened\" window=1";
const RAISED: &str = "event=\"reactor_text_window_raised\" window=1";
const CLOSED: &str = "event=\"reactor_text_window_closed\" window=1";
const STOP_WAITED: &str = "event=\"reactor_stop\" waited_ms=";
const TICK: &str = "[tick] kind=window";
const TITLE_SUFFIX: &str = " の説明書";
/// 検体が上限の内で全部出たなら、1 つも出ない記録。
const FAILURES: [&str; 11] = [
    "event=\"readme_markdown_cut\"",
    "event=\"readme_markdown_refused\"",
    "event=\"readme_markdown_failed\"",
    "event=\"readme_window_unreadable\"",
    "event=\"readme_image_refused\"",
    "event=\"reactor_text_window_image_failed\"",
    "event=\"reactor_text_window_failed\"",
    "event=\"reactor_start_failed\"",
    "event=\"reactor_ended_unexpectedly\"",
    "event=\"reactor_job_failed\"",
    "event=\"reactor_stop_timeout\"",
];

#[test]
fn three_readmes_at_the_limits_open_while_the_character_keeps_drawing() {
    if gate_closed() {
        return;
    }
    let mut rec = Records::new("readme-markdown", "limits");
    let mut open = |first: usize| {
        let mut places = LIMITS;
        places.rotate_left(first);
        (open_watch_and_close(places, &mut rec), first)
    };
    let slowest = (0..LIMITS.len()).map(&mut open).max().expect("置き方");
    let longest = slowest.max(open(slowest.1)).max(open(slowest.1)).0;
    assert!(
        longest <= NO_ANSWER_LIMIT,
        "開いた窓が {longest:?} 応えなかった"
    );
}

/// `places` をゴースト・シェル・バルーンの順に置いて起こし、開いて、見続けて、窓を閉じて、終える。
/// 測った数を控えに 1 行で残し、窓が応えなかった最長の時間を返す。
fn open_watch_and_close(places: [(&'static str, Amounts); 3], rec: &mut Records) -> Duration {
    let selected = places[0].0;
    rec.add(format!(
        "# ghost/shell/balloon={:?}",
        places.map(|place| place.0)
    ));
    // The window rectangle and the screen copy must use the same (physical) pixels.
    per_monitor();
    let mut run = RealRun::new(env!("CARGO_BIN_EXE_areka"))
        .launch(Launch::Sample {
            name: "emo2".into(),
            balloon: Some("emo2-kakukaku".into()),
        })
        .rust_log(RUST_LOG)
        .safety_exit(SAFETY_EXIT)
        .deadline(DEADLINE)
        .env("AREKA_REACTOR_TRIAL", "readme:0,0")
        .real_reactor_runtime()
        .before_spawn(move |staged| {
            let ghost = staged.ghost_folder().expect("検体の写しのゴースト");
            let folders = [
                ghost.to_path_buf(),
                only_folder(&ghost.join("shell")),
                only_folder(&ghost.join("balloon")),
            ];
            for ((_, amounts), folder) in places.into_iter().zip(folders) {
                amounts.place(&folder);
            }
        })
        .spawn();

    let requested = wait_line(&mut run, REQUESTED);
    let loaded = wait_line(&mut run, LOADED);
    let opened = wait_line(&mut run, OPENED);
    let watched = watch(readme_window(&run).h, WATCH, SAFETY_EXIT).unwrap_or_else(|| {
        panic!(
            "説明書の窓が消えたか、{SAFETY_EXIT:?} の内に落ち着かない。\n{}",
            run.output()
        )
    });
    let raised = wait_line(&mut run, RAISED);
    let shot = rec.shot(selected, readme_window(&run).rect);
    let closing = Instant::now();
    // SAFETY: 列挙で得た子の窓のハンドルへ送るだけで、中身は読まない。
    let posted = unsafe { PostMessageW(readme_window(&run).h, WM_CLOSE as u32, 0, 0) }.as_bool();
    assert!(posted, "説明書の窓へ WM_CLOSE を送れない");
    let closed = wait_line(&mut run, CLOSED);
    let close_ms = closing.elapsed().as_millis();
    let ticks = ticks_until_after(&run, &requested, &closed);
    let ended = run.close();

    let all = run.output();
    assert_eq!(ended.by, EndedBy::UserClose, "終わり方が違う。\n{all}");
    assert_eq!(ended.status.code(), Some(0), "終了コードが違う。\n{all}");
    assert_eq!(lines_with(&run, STOP_WAITED).len(), 1, "{all}");
    for failure in FAILURES {
        assert!(!all.contains(failure), "{failure} が出た。\n{all}");
    }
    let bytes: usize = places.map(|place| place.1.text().len()).iter().sum();
    assert_eq!(field(&loaded, "tabs"), 3, "{loaded}");
    assert_eq!(field(&loaded, "bytes"), bytes as u64, "{loaded}");
    for tick in &ticks {
        assert!(
            field(tick, "t_ms") <= TICK_WINDOW_LIMIT_MS && field(tick, "ticks") > 0,
            "描画の tick が途切れた: {tick}\n{all}"
        );
    }

    let after_request = ticks.iter().skip(1).map(|tick| field(tick, "max_us")).max();
    let opened_ms = ms_between(&requested, &opened);
    let result = format!(
        "result selected={selected} load_ms={} open_ms={} requested_to_opened_ms={opened_ms} \
         longest_no_answer_ms={} requested_to_answering_ms={} close_ms={close_ms} \
         longest_tick_us={} shot={shot:?}",
        field(&loaded, "elapsed_ms"),
        field(&opened, "open_ms"),
        watched.longest.as_millis(),
        u128::from(opened_ms) + watched.settled.as_millis(),
        after_request.expect("tick の行"),
    );
    for line in [requested, loaded, opened, raised, closed]
        .into_iter()
        .chain(ticks)
    {
        rec.add(line);
    }
    rec.add(result);
    watched.longest
}

/// `parent` の中の、ただ 1 つのフォルダ。
fn only_folder(parent: &Path) -> PathBuf {
    let entries = std::fs::read_dir(parent).expect("検体の写しのフォルダ");
    let mut folders = entries
        .map(|entry| entry.expect("フォルダの中身").path())
        .filter(|path| path.is_dir());
    let only = folders.next().expect("フォルダが 1 つ在る");
    assert_eq!(folders.next(), None, "{} の中のフォルダ", parent.display());
    only
}

/// `needle` の最初の行。子が先に終わるか締切を過ぎれば落ちる。
fn wait_line(run: &mut Run, needle: &str) -> String {
    if let Err(exited) = run.wait_for(needle) {
        panic!(
            "「{needle}」の前に子が終わった: {exited:?}\n{}",
            run.output()
        );
    }
    lines_with(run, needle).swap_remove(0)
}

fn readme_window(run: &Run) -> desktop::Win {
    windows_of(run.pid())
        .into_iter()
        .find(|window| window.title.ends_with(TITLE_SUFFIX))
        .unwrap_or_else(|| panic!("説明書の窓が無い。\n{}", run.output()))
}

/// 開いた後の窓の応え。
struct Watched {
    /// 1 回の応えを待った最長の時間。
    longest: Duration,
    /// 見始めてから、最後の遅い応えが返るまで。
    settled: Duration,
}

/// 開いた窓へ空の知らせを、すぐ応え続けるようになるまで送る。`limit` の内にそうならないか、窓が消えれば
/// `None`。
fn watch(window: HWND, shortest: Duration, limit: Duration) -> Option<Watched> {
    let started = Instant::now();
    let mut watched = Watched {
        longest: Duration::ZERO,
        settled: Duration::ZERO,
    };
    while started.elapsed() < shortest.max(watched.settled + QUIET) {
        let asked = Instant::now();
        let left = limit.checked_sub(started.elapsed())?;
        // SAFETY: ポインタを運ばない知らせを送るだけ。窓が消えれば 0 で戻る。応えの値は受け取らない。
        let answered = unsafe {
            SendMessageTimeoutW(
                window,
                WM_NULL as u32,
                0,
                0,
                SMTO_NORMAL as u32,
                left.as_millis() as u32 + 1,
                std::ptr::null_mut(),
            )
        };
        if answered == 0 {
            return None;
        }
        let waited = asked.elapsed();
        watched.longest = watched.longest.max(waited);
        if waited > SLOW {
            watched.settled = started.elapsed();
        }
        sleep(Duration::from_millis(10));
    }
    Some(watched)
}

/// `from` の行から、`to` の後の最初の tick の行までの、tick の行。
fn ticks_until_after(run: &Run, from: &str, to: &str) -> Vec<String> {
    let until = Instant::now() + DEADLINE;
    loop {
        let lines = lines_with(run, "");
        let at = |line: &str| lines.iter().position(|l| l == line).expect("読んだ行");
        let (from, to) = (at(from), at(to));
        if let Some(after) = lines[to..].iter().position(|l| l.contains(TICK)) {
            let ticks = lines[from..=to + after].iter();
            return ticks.filter(|l| l.contains(TICK)).cloned().collect();
        }
        assert!(
            Instant::now() < until,
            "窓を閉じた後に tick が無い。\n{}",
            run.output()
        );
        sleep(Duration::from_millis(100));
    }
}

fn field(line: &str, name: &str) -> u64 {
    field_text(line, name)
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(|| panic!("{name} の数が無い: {line}"))
}

/// 2 つの記録の行の時刻の差（ms）。
fn ms_between(from: &str, to: &str) -> u64 {
    const DAY: u64 = 86_400_000;
    (clock_ms(to) + DAY - clock_ms(from)) % DAY
}

/// 記録の行の頭の時刻（`2026-01-02T03:04:05.678901Z`）の、その日の始まりからの ms。
fn clock_ms(line: &str) -> u64 {
    let digits = |from: usize, to: usize| -> u64 {
        line.get(from..to)
            .and_then(|digits| digits.parse().ok())
            .unwrap_or_else(|| panic!("行の頭に時刻が無い: {line}"))
    };
    ((digits(11, 13) * 60 + digits(14, 16)) * 60 + digits(17, 19)) * 1000 + digits(20, 23)
}

#[test]
fn the_time_between_two_log_lines_is_read_across_midnight() {
    let line = |time: &str| format!("2026-01-02T{time}456Z  INFO areka: x event=\"y\"");
    assert_eq!(
        ms_between(&line("03:04:05.678"), &line("03:05:06.700")),
        61_022
    );
    assert_eq!(
        ms_between(&line("23:59:59.900"), &line("00:00:00.100")),
        200
    );
}

/// `frozen` の間だけ応えない、画面に出ない窓。
fn window_frozen_for(frozen: Duration) -> HWND {
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        // SAFETY: OS が持つ窓クラス `STATIC` で、メッセージだけを受ける窓を作る。親は定数、ほかは null。
        let window = unsafe {
            CreateWindowExW(
                0,
                w!("STATIC"),
                w!(""),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        send.send(window as isize).expect("受け手");
        sleep(frozen);
        let mut message = MSG::default();
        // SAFETY: message はこのスレッドの MSG で、GetMessageW が埋めた後に渡す。
        while unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) }.as_bool() {
            // SAFETY: 上と同じ。
            unsafe { DispatchMessageW(&message) };
        }
    });
    let window = receive.recv().expect("窓") as HWND;
    assert!(!window.is_null(), "窓を作れない");
    window
}

#[test]
fn a_freeze_is_measured_in_full() {
    let frozen = Duration::from_secs(1);
    let window = window_frozen_for(frozen);
    let watched = watch(window, QUIET, SAFETY_EXIT).expect("応える窓");
    assert!(watched.longest > frozen / 2, "{:?}", watched.longest);
    assert!(watched.settled >= watched.longest);
}

#[test]
fn a_window_that_never_answers_is_given_up_at_the_limit() {
    let window = window_frozen_for(Duration::from_secs(8));
    let started = Instant::now();
    assert!(watch(window, QUIET, Duration::from_millis(300)).is_none());
    let gave_up = started.elapsed();
    assert!(gave_up >= Duration::from_millis(290), "{gave_up:?}");
    assert!(gave_up < Duration::from_secs(4), "{gave_up:?}");
}
