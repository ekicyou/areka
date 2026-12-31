//! `launch` の兄弟のテスト。子を起こさずに、組んだ `Command` の環境と引数を値で確かめる
//! （開発者の環境変数を試験のプロセスに置かずに確かめる）。

use super::*;
use std::collections::{BTreeSet, HashMap};

/// 組んだ `Command` の環境の指定（外す側は `None`）。
fn envs(cmd: &Command) -> HashMap<String, Option<String>> {
    cmd.get_envs()
        .map(|(k, v)| {
            (
                k.to_string_lossy().into_owned(),
                v.map(|v| v.to_string_lossy().into_owned()),
            )
        })
        .collect()
}

fn args(cmd: &Command) -> Vec<String> {
    cmd.get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect()
}

fn set(e: &HashMap<String, Option<String>>, key: &str) -> String {
    e.get(key)
        .unwrap_or_else(|| panic!("{key} が指定されていない: {e:?}"))
        .clone()
        .unwrap_or_else(|| panic!("{key} が外す側にある: {e:?}"))
}

fn plain(exe: &str) -> Command {
    let p = |s: &str| std::path::absolute(s).unwrap();
    RealRun::new(exe).child_command(&[], &p("r"), &p("p"), &p("t"), 4321)
}

#[test]
fn removes_the_user_root_and_sets_the_kit_defaults() {
    let cmd = plain("areka.exe");
    let e = envs(&cmd);
    // 書ける根は外したまま。ほかの変数は窓口の既定で上書き（受け継がない）。
    assert_eq!(e.get("AREKA_USER_ROOT"), Some(&None));
    assert_eq!(
        set(&e, "AREKA_ROOT"),
        abs(Path::new("r")).display().to_string()
    );
    assert_eq!(
        set(&e, "AREKA_PROFILE_DIR"),
        abs(Path::new("p")).display().to_string()
    );
    assert_eq!(set(&e, "AREKA_MCP_PORT"), "4321");
    assert_eq!(set(&e, "AREKA_NO_ALERT"), "1");
    assert_eq!(set(&e, "NO_COLOR"), "1");
    // 開発者の環境の PASTA_DEBUG=1 を受け継ぐと、ほかの pasta が握る 9276 とぶつかって LOAD に失敗する。
    assert_eq!(set(&e, "PASTA_DEBUG"), "0");
    let safety = Limits::default().safety_exit.as_millis().to_string();
    assert_eq!(set(&e, "AREKA_APP_SMOKE_EXIT_MS"), safety);
    assert_eq!(set(&e, "RUST_LOG"), "info");
    assert!(args(&cmd).is_empty());
}

#[test]
fn child_runs_the_foundation_as_absent_with_temp_in_the_run_dir() {
    let e = envs(&plain("areka.exe"));
    assert_eq!(set(&e, "AREKA_REACTOR_RUNTIME"), "absent");
    let temp = abs(Path::new("t")).display().to_string();
    assert_eq!(set(&e, "TEMP"), temp);
    assert_eq!(set(&e, "TMP"), temp);
}

/// 本物の土台を起こす走りは、開発者の環境に残った指定も受け継がない。
#[test]
fn real_reactor_runtime_removes_the_absent_default() {
    let cmd = RealRun::new("areka.exe")
        .real_reactor_runtime()
        .child_command(&[], Path::new("r"), Path::new("p"), Path::new("t"), 1);
    assert_eq!(envs(&cmd).get("AREKA_REACTOR_RUNTIME"), Some(&None));
}

#[test]
fn logical_settings_then_caller_env_wins_last() {
    let run = RealRun::new("areka.exe")
        .rust_log("warn")
        .safety_exit(Duration::from_millis(1500))
        .env("NO_COLOR", "0")
        .env("AREKA_USER_ROOT", "u")
        .env("AREKA_MCP_PORT", "9")
        .env("EXTRA", "x");
    let cmd = run.child_command(&[], Path::new("r"), Path::new("p"), Path::new("t"), 4321);
    let e = envs(&cmd);
    assert_eq!(set(&e, "AREKA_APP_SMOKE_EXIT_MS"), "1500");
    assert_eq!(
        set(&e, "RUST_LOG"),
        "warn,areka_mcp::server=info,areka_session::app_exit=info"
    );
    assert_eq!(set(&e, "NO_COLOR"), "0");
    assert_eq!(set(&e, "AREKA_USER_ROOT"), "u");
    assert_eq!(set(&e, "AREKA_MCP_PORT"), "9");
    assert_eq!(set(&e, "EXTRA"), "x");
}

/// 最後に積まれた `AREKA_MCP_PORT` が番号として読めなければ、`.mcp_port(n)` を案内して落ちる。
#[test]
#[should_panic(expected = "`.mcp_port(n)`")]
fn an_unreadable_mcp_port_override_panics_with_the_mcp_port_hint() {
    RealRun::new("areka.exe")
        .mcp_port(4321)
        .env("AREKA_MCP_PORT", "9900")
        .env("areka_mcp_port", "x")
        .port();
}

#[test]
fn positional_args_come_first_then_caller_args() {
    let run = RealRun::new("areka.exe").arg("--x").arg("y");
    let g = abs(Path::new("g"));
    let b = abs(Path::new("b"));
    let cmd = run.child_command(&[&g, &b], Path::new("r"), Path::new("p"), Path::new("t"), 1);
    let want = [g.display().to_string(), b.display().to_string()];
    assert_eq!(
        args(&cmd),
        [&want[..], &["--x".into(), "y".into()]].concat()
    );
}

#[test]
fn relative_paths_become_absolute_without_verbatim_prefix() {
    let cmd = RealRun::new(r"rel\areka.exe").child_command(
        &[Path::new(r"rel\ghost")],
        Path::new(r"rel\root"),
        Path::new(r"rel\..\profile"),
        Path::new(r"rel\temp"),
        1,
    );
    let e = envs(&cmd);
    let mut paths = vec![
        cmd.get_program().to_string_lossy().into_owned(),
        set(&e, "AREKA_ROOT"),
        set(&e, "AREKA_PROFILE_DIR"),
        set(&e, "TEMP"),
        set(&e, "TMP"),
    ];
    paths.extend(args(&cmd));
    for p in paths {
        assert!(Path::new(&p).is_absolute(), "絶対でない: {p}");
        assert!(!p.starts_with(r"\\?\"), "\\\\?\\ が付いた: {p}");
        assert!(!p.contains(r"\..\"), "正規化されていない: {p}");
    }
}

/// 位置の引数と根の決まり方。検体は本物の写しを取る。
#[test]
fn launch_variants_resolve_positional_args_and_root() {
    let dirs = RunDirs::create(Some("emo2"));
    let sample = dirs.sample().unwrap();
    let emo2 = sample.folder().to_path_buf();
    let kaku = sample.balloon("emo2-kakukaku").unwrap().to_path_buf();
    let sample_root = sample.root().to_path_buf();
    let empty = dirs.root().to_path_buf();

    let r = resolve(
        &Launch::Sample {
            name: "emo2".into(),
            balloon: Some("emo2-kakukaku".into()),
        },
        &dirs,
    );
    assert_eq!(
        (r.ghost, r.balloon, r.root),
        (Some(emo2.clone()), Some(kaku), empty.clone())
    );

    let r = resolve(
        &Launch::Sample {
            name: "emo2".into(),
            balloon: None,
        },
        &dirs,
    );
    assert_eq!(
        (r.ghost, r.balloon, r.root),
        (Some(emo2), None, empty.clone())
    );

    let r = resolve(
        &Launch::SampleRoot {
            name: "emo2".into(),
        },
        &dirs,
    );
    assert_eq!((r.ghost, r.balloon, r.root), (None, None, sample_root));

    let r = resolve(&Launch::Root("x".into()), &dirs);
    assert_eq!(
        (r.ghost, r.balloon, r.root),
        (None, None, abs(Path::new("x")))
    );

    let r = resolve(&Launch::default(), &dirs);
    assert_eq!((r.ghost, r.balloon, r.root), (None, None, empty));
}

#[test]
fn sample_name_is_given_only_for_sample_launches() {
    assert_eq!(sample_name(&Launch::Empty), None);
    assert_eq!(sample_name(&Launch::Root("x".into())), None);
    let s = Launch::SampleRoot {
        name: "emo2".into(),
    };
    assert_eq!(sample_name(&s), Some("emo2"));
    let s = Launch::Sample {
        name: "claudia".into(),
        balloon: None,
    };
    assert_eq!(sample_name(&s), Some("claudia"));
}

#[test]
fn i686_target_is_two_levels_above_areka_exe() {
    let exe = abs(Path::new(r"t\debug\areka.exe"));
    assert_eq!(i686_target(&exe), abs(Path::new(r"t\i686-pc-windows-msvc")));
}

/// 記録の段の足し方の表。
#[test]
fn compose_rust_log_table() {
    const S: &str = ",areka_mcp::server=info";
    const X: &str = ",areka_session::app_exit=info";
    let table: &[(&str, String)] = &[
        // 全体が warn 以下で、どちらの出所も親も名指していない → 両方足す。
        (
            "warn,areka_session::boot_config=info",
            format!("warn,areka_session::boot_config=info{S}{X}"),
        ),
        ("error", format!("error{S}{X}")),
        ("off", format!("off{S}{X}")),
        // 全体が info 以上 → 足さない（呼び手の debug・trace を下げない）。
        ("info,kanade=trace", "info,kanade=trace".into()),
        ("trace", "trace".into()),
        ("debug", "debug".into()),
        ("INFO", "INFO".into()),
        // 数字の段は出所の名ではない（3 以上は info 以上・2 以下は warn 以下）。
        ("3", "3".into()),
        ("2", format!("2{S}{X}")),
        // 空・未設定 → 既定の info。
        ("", "info".into()),
        ("  ", "info".into()),
        // 親を名指せばその出所には足さない（もう一方は全体の段＝無し＝off で決まる）。
        // EnvFilter の名指しは素の前方一致なので、`areka` は `areka_mcp::server` も覆う。
        ("areka=debug", "areka=debug".into()),
        ("areka_mcp=debug", format!("areka_mcp=debug{X}")),
        (
            "warn,areka=debug,areka_mcp=trace",
            "warn,areka=debug,areka_mcp=trace".into(),
        ),
        // 出所そのものを名指していれば足さない（段が何であっても）。
        (
            "warn,areka_session::app_exit=trace",
            format!("warn,areka_session::app_exit=trace{S}"),
        ),
        (
            "warn,areka_mcp::server=off",
            format!("warn,areka_mcp::server=off{X}"),
        ),
        // `::` の切れ目が無くても前方一致すれば名指し（EnvFilter と同じ規則）。
        (
            "warn,areka_m=debug,areka_session::app=debug",
            "warn,areka_m=debug,areka_session::app=debug".into(),
        ),
        ("warn,areka_m=trace", format!("warn,areka_m=trace{X}")),
        // 前方一致しない名前は名指しではない。
        (
            "warn,areka_mcp::client=debug,areka_session::app_exits=debug",
            format!("warn,areka_mcp::client=debug,areka_session::app_exits=debug{S}{X}"),
        ),
        // 段の無い出所の指定も名指し。
        ("warn,areka", "warn,areka".into()),
        // span を付けた指定はその span の中だけを開けるので名指しではない。
        (
            "warn,areka_mcp::server[req]=debug",
            format!("warn,areka_mcp::server[req]=debug{S}{X}"),
        ),
    ];
    for (base, want) in table {
        assert_eq!(&compose_rust_log(base), want, "base={base:?}");
    }
}

/// 窓口の頼る行を、`RELIED_TARGETS` の出所で本物に出しているファイル（出所・`crates` からのパス・
/// 在るはずの語）。1 つの出所の行が複数のファイルに分かれていれば、ファイルごとに 1 行を置く。
const RELIED_LINES: &[(&str, &str, &[&str])] = &[
    (
        "areka_mcp::server",
        "areka-mcp/src/server.rs",
        &[r#""MCP: 待受を始めた"#],
    ),
    (
        "areka_session::app_exit",
        "areka-session/src/app_exit.rs",
        &[r#""os_close_request""#],
    ),
    (
        "areka_session::app_exit",
        "areka-runtime/src/app_exit.rs",
        &[r#"event = "app_exit""#],
    ),
];

/// ファイルに `target:` を付けない行の出所（`areka-mcp/src/server.rs` → `areka_mcp::server`）。
fn module_target(file: &str) -> String {
    let module = file.strip_suffix(".rs").unwrap();
    let module = module.strip_suffix("/mod").unwrap_or(module);
    module
        .replacen("/src/", "/", 1)
        .replace('-', "_")
        .replace('/', "::")
}

/// `RELIED_LINES` の各ファイルが、頼る行を `RELIED_TARGETS` の出所で出している。
/// 本物は起こさず、ソースを読むだけで確かめる。
///
/// どのファイルにも、頼る行の語が在る。出所と同じモジュールのファイルには `target:` の上書きが無い。
/// 別のモジュールのファイルには、出所と同じ値の `LOG_TARGET` が在り、記録のマクロの全部が
/// `target: LOG_TARGET` で始まる。
#[test]
fn relied_targets_name_the_modules_that_emit_the_relied_lines() {
    let listed: BTreeSet<&str> = RELIED_LINES.iter().map(|(target, ..)| *target).collect();
    assert_eq!(
        listed,
        BTreeSet::from(RELIED_TARGETS),
        "RELIED_TARGETS と RELIED_LINES の出所が違う"
    );
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for &(target, file, words) in RELIED_LINES {
        let text = std::fs::read_to_string(crates.join(file)).unwrap_or_else(|e| {
            panic!(
                "出所 {target:?} の {file} を読めない: {e}。行を動かしたなら RELIED_LINES を直す"
            )
        });
        for word in words {
            assert!(
                text.contains(word),
                "出所 {target:?} の {file} に頼る行の語 {word} が無い。行を動かしたなら RELIED_LINES を直す"
            );
        }
        if module_target(file) == target {
            assert!(
                !text.contains("target:"),
                "出所 {target:?} の {file} が target: で出所を上書きしている"
            );
            continue;
        }
        let constant = format!("const LOG_TARGET: &str = {target:?};");
        assert!(text.contains(&constant), "{file} に {constant} が無い");
        for mac in [
            "trace!(", "debug!(", "info!(", "warn!(", "error!(", "event!(",
        ] {
            for (at, _) in text.match_indices(mac) {
                assert!(
                    text[at + mac.len()..]
                        .trim_start()
                        .starts_with("target: LOG_TARGET,"),
                    "{file}:{} の {mac} に target: LOG_TARGET が無い",
                    text[..at].lines().count()
                );
            }
        }
    }
}

/// 無い実行ファイルの場所（作らない・`target\` の下の名前だけ）。隣に仲介も無いフォルダ。
fn missing_exe() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/real-run-kit-missing-exe/debug/no-such-areka.exe")
}

// 仲介を揃える前に、実行ファイルの場所と理由で失敗させる。
#[test]
#[should_panic(expected = "no-such-areka.exe（ファイルが無い）")]
fn missing_exe_panics_with_path_and_reason_before_helper() {
    RealRun::new(missing_exe()).spawn();
}

#[test]
#[should_panic(expected = "no-such-areka.exe（ファイルが無い）")]
fn missing_exe_panics_with_path_and_reason_without_helper() {
    RealRun::new(missing_exe()).without_shiori_host().spawn();
}
