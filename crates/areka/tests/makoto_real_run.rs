//! 本物の areka と検体 emo2 で、MAKOTO の DLL が台詞を変えることの実機の確かめ。
//!
//! MCP の `sakurascript` で台詞を 2 つ流し、`get_log` の `script`（翻訳の後に再生へ渡った台本）と
//! `ghost-makoto` の記録で判定する。証拠は `target\makoto-real-run\` に残る。
//! 回し方は `doc/testing.md` の「MAKOTO の DLL の実機の確かめ」。

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use real_run_kit::{EndedBy, Launch, RealRun, Run};
use temp_path_kit::TempPath;

#[allow(dead_code)]
#[path = "emo2_real_run/common.rs"]
mod common;
use common::log_gap_ms;

/// 試験用の DLL の走りを有効にする環境変数（空でない値）。
const RUN_ENV: &str = "AREKA_MAKOTO_REAL_RUN";
/// 配布物の走りを有効にする環境変数。`<ゴースト側に置くフォルダ>;<シェル側に置くフォルダ>`。
const DIRS_ENV: &str = "AREKA_MAKOTO_REAL_RUN_DIRS";
const DEFAULT_DLL: &str = "makoto.dll";
const RUST_LOG: &str = "info,kanade=debug,ghost-makoto=debug,shiori-charset=debug";
/// Shift_JIS の 2 バイト目が 0x5C になる字（表・ソ・能・十）を含む。
/// 試験用の DLL は台本の終わりに語を足すので、語も再生されるよう `\e` を付けない。
const LINES: [&str; 2] = [r"\0次の表をソースで見る能力。", r"\0十の表をもう一度。"];

const UNLOAD_START: &str = "event=\"unload_clean\"";

/// 1 回の走りで再生へ渡った台本。
struct Played {
    greeting: String,
    lines: [String; 2],
    makoto_rows: String,
}

/// フォルダの直下の、使う DLL の名前。`makoto.dll` が無ければ、1 つだけの DLL を使う。
fn dll_name(folder: &Path) -> String {
    let mut dlls: Vec<String> = std::fs::read_dir(folder)
        .unwrap_or_else(|e| panic!("{}: {e}", folder.display()))
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.to_ascii_lowercase().ends_with(".dll"))
        .collect();
    if dlls.iter().any(|n| n.eq_ignore_ascii_case(DEFAULT_DLL)) {
        return DEFAULT_DLL.to_owned();
    }
    assert_eq!(
        dlls.len(),
        1,
        "{} の直下の DLL を 1 つに決められない: {dlls:?}",
        folder.display()
    );
    dlls.remove(0)
}

/// 既に在るファイルは検体の物を残し、写さなかったパスを返す。
fn copy_missing(from: &Path, to: &Path) -> Vec<PathBuf> {
    std::fs::create_dir_all(to).unwrap();
    let mut kept = Vec::new();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let dest = to.join(path.file_name().unwrap());
        if path.is_dir() {
            kept.extend(copy_missing(&path, &dest));
        } else if dest.exists() {
            kept.push(path);
        } else {
            std::fs::copy(&path, &dest)
                .unwrap_or_else(|e| panic!("{} を写せない: {e}", path.display()));
        }
    }
    kept
}

/// `folder` の中身を `side_dir` へ置く。DLL が既定の名前でなければ `descript.txt` に宣言を足す。
fn place(folder: &Path, side_dir: &Path) -> Vec<PathBuf> {
    let dll = dll_name(folder);
    let kept = copy_missing(folder, side_dir);
    assert!(
        !kept
            .iter()
            .any(|p| p.as_os_str().eq_ignore_ascii_case(folder.join(&dll))),
        "検体に同じ名前の DLL が在る: {dll}"
    );
    if dll != DEFAULT_DLL {
        assert!(dll.is_ascii(), "DLL の名前が ASCII でない: {dll}");
        let mut descript = std::fs::OpenOptions::new()
            .append(true)
            .open(side_dir.join("descript.txt"))
            .unwrap();
        write!(descript, "\r\nmakoto,{dll}\r\n").unwrap();
    }
    kept
}

/// `get_log` の `script` の答えから、台本だけを古い順に取り出す。
fn scripts(reply: &str) -> Vec<String> {
    reply
        .split("\r\n")
        .filter(|row| row.starts_with('#'))
        .filter_map(|row| row.split_once(" : "))
        .map(|(_, script)| script.to_owned())
        .collect()
}

/// `line` の末尾に足された語。
fn suffix<'a>(line: &str, played: &'a str) -> &'a str {
    played
        .strip_prefix(line)
        .filter(|word| !word.is_empty())
        .unwrap_or_else(|| panic!("末尾に語が足されていない: {line:?} -> {played:?}"))
}

/// `sakurascript` で流した台詞が、MAKOTO の鎖を往復した時間（ミリ秒）。
fn round_trip_ms(log: &str) -> Option<i64> {
    const REPLY: &str = "event=\"translate_reply\" source=sstp-send";
    let (before, _) = log.split_once(REPLY)?;
    let row = before.rfind('\n').map_or(0, |at| at + 1);
    log_gap_ms(&log[row..], REPLY, "event=\"translate_resume\"")
}

/// 台詞を流し、再生へ渡った台本と、MAKOTO の鎖の往復の時間（ミリ秒）を返す。
fn play(run: &mut Run, line: &str) -> (String, Option<i64>) {
    let before = run.stdout().len();
    // 再生中は断られるので、受け付けられるまで呼び直す。
    let args = serde_json::json!({ "script": line }).to_string();
    run.call_until("sakurascript", &args, "OK")
        .unwrap_or_else(|e| panic!("sakurascript: {e}\n{}", run.output()));
    let reply = run
        .call_until("get_log", r#"{"log_type":"script"}"#, line)
        .unwrap_or_else(|e| panic!("get_log: {e}\n{}", run.output()));
    let played = scripts(&reply.text)
        .into_iter()
        .rfind(|script| script.contains(line))
        .expect("答えに台詞が在る");
    let took = round_trip_ms(run.stdout().get(before..).unwrap_or_default());
    (played, took)
}

/// 両側にフォルダを置いた emo2 の写しを起こし、台詞を流して閉じる。終わり方と記録も確かめる。
fn observe(label: &str, ghost: Option<&Path>, shell: Option<&Path>) -> Played {
    let sides: Vec<(&str, String)> = [("ghost", ghost), ("shell", shell)]
        .into_iter()
        .filter_map(|(side, folder)| Some((side, dll_name(folder?))))
        .collect();
    let folders = [
        (r"ghost\master", ghost.map(Path::to_path_buf)),
        (r"shell\master", shell.map(Path::to_path_buf)),
    ];
    let mut run = RealRun::new(env!("CARGO_BIN_EXE_areka"))
        .launch(Launch::Sample {
            name: "emo2".into(),
            balloon: Some("emo2-kakukaku".into()),
        })
        .before_spawn(move |staged| {
            let root = staged.ghost_folder().expect("検体のゴースト");
            for (dir, folder) in folders {
                let Some(folder) = folder else { continue };
                for kept in place(&folder, &root.join(dir)) {
                    eprintln!("makoto_real_run: not copied (exists): {}", kept.display());
                }
            }
        })
        .rust_log(RUST_LOG)
        .safety_exit(Duration::from_secs(120))
        .deadline(Duration::from_secs(150))
        .spawn();

    let (played, took): (Vec<_>, Vec<_>) = LINES.iter().map(|line| play(&mut run, line)).unzip();
    let log = run
        .call("get_log", r#"{"log_type":"script"}"#)
        .unwrap_or_else(|e| panic!("get_log: {e}\n{}", run.output()))
        .text;
    let close_at = Instant::now();
    let ended = run.close();
    let close_ms = close_at.elapsed().as_millis();

    let out = run.stdout();
    let makoto_rows: String = out
        .lines()
        .filter(|row| row.contains("ghost-makoto") || row.contains("makoto{"))
        .fold(String::new(), |rows, row| rows + row + "\n");
    let row_of = |side: &str, dll: &str, event: &str| {
        format!("side=\"{side}\" dll=\"{dll}\" event=\"{event}\"")
    };
    let mut report = format!("{label}: translate_ms={took:?} close_ms={close_ms}");
    for (side, dll) in &sides {
        let unloaded = row_of(side, dll, "makoto_unloaded");
        let took = log_gap_ms(&out, UNLOAD_START, &unloaded);
        let _ = write!(report, " {side}_unload_ms={took:?}");
    }
    eprintln!("makoto_real_run {report}\n{log}\n{makoto_rows}");
    let evidence = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\..\target\makoto-real-run");
    std::fs::create_dir_all(&evidence).unwrap();
    std::fs::write(
        evidence.join(format!("{label}.txt")),
        format!("{report}\n\n{log}\n\n{makoto_rows}"),
    )
    .unwrap();
    std::fs::write(evidence.join(format!("{label}.log")), run.output()).unwrap();

    assert_eq!(ended.by, EndedBy::UserClose, "{}", run.output());
    assert!(ended.status.success(), "{:?}", ended.status);
    for (side, dll) in &sides {
        for event in ["makoto_loaded", "makoto_unloaded"] {
            assert!(
                makoto_rows.contains(&row_of(side, dll, event)),
                "{side} の {event} が無い\n{makoto_rows}"
            );
        }
    }
    assert!(
        !makoto_rows.contains(" WARN ") && !makoto_rows.contains(" ERROR "),
        "{makoto_rows}"
    );
    assert!(!log.contains('\u{FFFD}'), "{log}");
    Played {
        greeting: scripts(&log).swap_remove(0),
        lines: played.try_into().unwrap(),
        makoto_rows,
    }
}

/// ゴースト側だけ・シェル側だけ・両方に置いて 3 回起こし、両方では ゴースト側 → シェル側 の順に足されることを確かめる。
fn judge_three_placements(label: &str, ghost: &Path, shell: &Path) {
    let by_ghost = observe(&format!("{label}-ghost"), Some(ghost), None);
    let by_shell = observe(&format!("{label}-shell"), None, Some(shell));
    let by_both = observe(&format!("{label}-both"), Some(ghost), Some(shell));
    for (i, line) in LINES.iter().enumerate() {
        let g = suffix(line, &by_ghost.lines[i]);
        let s = suffix(line, &by_shell.lines[i]);
        assert_ne!(
            format!("{g}{s}"),
            format!("{s}{g}"),
            "2 つのフォルダが足す語では、順を見分けられない"
        );
        assert_eq!(by_both.lines[i], format!("{line}{g}{s}"));
    }
}

/// 試験用の DLL を `dll` の名前で置き、設定を書いたフォルダ。
fn test_dll_folder(name: &str, dll: &str, settings: &str) -> TempPath {
    let target = Path::new(env!("CARGO_BIN_EXE_areka"))
        .ancestors()
        .nth(2)
        .unwrap();
    let built = target.join(r"i686-pc-windows-msvc\debug\makoto.dll");
    assert!(
        built.is_file(),
        "{} が無い。先に建てる: cargo build -p areka-shiori-makoto-testdll --target i686-pc-windows-msvc",
        built.display()
    );
    let folder = TempPath::under_target(name);
    let placed = folder.child(dll);
    std::fs::copy(&built, &placed).unwrap();
    std::fs::write(placed.with_extension("testcfg"), settings).unwrap();
    folder
}

fn env_value(name: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(name).filter(|v| !v.to_string_lossy().trim().is_empty())
}

#[test]
#[ignore = "GUI: 本物の areka を起こして窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_shift_jis_replies_reach_the_playback_without_garbling() {
    if env_value(RUN_ENV).is_none() {
        return;
    }
    let word = "だソ十表";
    let folder = test_dll_folder(
        "makoto-real-sjis",
        DEFAULT_DLL,
        &format!("append={word}\nreply_charset=Shift_JIS\n"),
    );
    let played = observe("shift-jis", Some(folder.path()), None);
    assert_eq!(played.lines, LINES.map(|line| format!("{line}{word}")));
    assert!(played.greeting.ends_with(word), "{}", played.greeting);
    assert!(
        played.makoto_rows.contains("to=\"Shift_JIS\""),
        "応答が Shift_JIS で届いていない\n{}",
        played.makoto_rows
    );
}

#[test]
#[ignore = "GUI: 本物の areka を起こして窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_test_dlls_in_three_placements_translate_from_ghost_to_shell() {
    if env_value(RUN_ENV).is_none() {
        return;
    }
    let ghost = test_dll_folder("makoto-real-ghost", "standin.dll", "append=【甲】\n");
    let shell = test_dll_folder("makoto-real-shell", DEFAULT_DLL, "append=【乙】\n");
    judge_three_placements("testdll", ghost.path(), shell.path());
}

#[test]
#[ignore = "GUI: 本物の areka を起こして窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_distribution_in_three_placements_translates_from_ghost_to_shell() {
    let Some(value) = env_value(DIRS_ENV) else {
        return;
    };
    let folders: Vec<PathBuf> = std::env::split_paths(&value).collect();
    let [ghost, shell] = folders.as_slice() else {
        panic!("{DIRS_ENV} には、足す語の違うフォルダを `;` で区切って 2 つ書く: {folders:?}");
    };
    judge_three_placements("distribution", ghost, shell);
}

#[test]
fn a_folder_is_placed_without_overwriting_and_its_dll_is_declared() {
    let temp = TempPath::under_target("makoto-real-place");
    let (folder, side) = (temp.child("folder"), temp.child("side"));
    for (path, text) in [
        (folder.join("yaya.dll"), "dll"),
        (folder.join("descript.txt"), "theirs"),
        (folder.join(r"dic\word.dic"), "word"),
        (side.join("descript.txt"), "charset,UTF-8"),
    ] {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    assert_eq!(place(&folder, &side), [folder.join("descript.txt")]);

    let read = |name: &str| std::fs::read_to_string(side.join(name)).unwrap();
    assert_eq!(read("descript.txt"), "charset,UTF-8\r\nmakoto,yaya.dll\r\n");
    assert_eq!(read(r"dic\word.dic"), "word");

    std::fs::write(folder.join("MAKOTO.DLL"), "dll").unwrap();
    assert_eq!(dll_name(&folder), DEFAULT_DLL);
}

#[test]
fn scripts_are_read_from_the_log_reply_without_continuation_rows() {
    let reply = "#1 2027/01/02 03:04 [Ghost:OnBoot] えも？？ : \\0a : b\r\n\tnext : c\r\n#2 2027/01/02 03:04 [SSTP(Local,Auth)] えも？？ : \\0c";
    assert_eq!(scripts(reply), [r"\0a : b", r"\0c"]);
    assert_eq!(suffix("x", "xにゃ"), "にゃ");
}

#[test]
#[should_panic(expected = "検体に同じ名前の DLL が在る")]
fn a_dll_of_the_sample_is_found_without_regard_to_case() {
    let temp = TempPath::under_target("makoto-real-same-dll");
    let (folder, side) = (temp.child("folder"), temp.child("side"));
    for dir in [&folder, &side] {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("MAKOTO.DLL"), "dll").unwrap();
    }
    place(&folder, &side);
}

#[test]
fn the_round_trip_is_measured_on_the_played_line_not_on_the_greeting() {
    let log = "\
2027-01-01T23:15:05.500655Z  INFO kanade: event=\"translate_reply\" source=OnFirstBoot kind=\"no_content\"
2027-01-01T23:15:05.506576Z DEBUG kanade: event=\"translate_resume\" talk_id=1 changed=true
2027-01-01T23:15:22.758452Z  INFO kanade: event=\"translate_reply\" source=sstp-send kind=\"no_content\"
2027-01-01T23:15:22.759589Z DEBUG kanade: event=\"translate_resume\" talk_id=2 changed=true
";
    assert_eq!(round_trip_ms(log), Some(1));
}
