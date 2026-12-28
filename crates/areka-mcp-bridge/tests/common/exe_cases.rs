//! 建てた exe を中継として起こす通しのテストの本体。
//!
//! 起こす exe は、このファイルを `#[path]` で読む側の根が `fn bridge() -> Command` で決める。
//!
//! 起こす exe には必ず `AREKA_MCP_PORT`（偽の受け口の番号か、テストが束ねたまま待ち受けない番号か、
//! `0`）と `AREKA_PROFILE_DIR`（`target` の下の一時フォルダ）の両方を渡す（机の本物の番号と本物の
//! 控えの置き場へ落ちない）。読めない値と未設定は既定の 20 個（机の本物の番号）へつなぎに行くので、
//! exe ごしには回さない（`config_tests.rs` の値だけの判定が持つ）。

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use areka_mcp::SERVER_NAME;
use areka_mcp_bridge::cache::Cache;
use serde_json::{Value, json};
use temp_path_kit::TempPath;

use fake_server::{FakeServer, Reply, Script, nobody};

/// 部品のテスト（クレートの中）と同じ偽の受け口。ここで使わない部品の警告は止める。
#[allow(dead_code)]
mod fake_server;

/// exe が標準入力を読み切るまでと、標準入力を閉じてから exe が終わるまでを待つ上限。
/// 過ぎたら exe を止めてテストを赤にする。
const EXIT_WAIT: Duration = Duration::from_secs(20);

/// 終わった exe の終了コードと、標準出力・標準エラーの全部。
pub(super) struct Finished {
    pub(super) code: Option<i32>,
    pub(super) stdout: String,
    pub(super) stderr: String,
    /// 標準入力を閉じてから exe が終わるまで。
    waited: Duration,
}

/// exe を引数なしで起こし、`input` を標準入力へ流して閉じ、終わるまで待つ。
/// `RUST_LOG` は外す（記録の既定の絞りで回す）。
fn run_bridge(port: u16, profile_dir: &Path, input: &str) -> Finished {
    run(command(port, profile_dir), input, true, Box::new(|| ()))
}

/// 起こす前の exe。`RUST_LOG` は外してあるので、要るテストは返った値に足す。
fn command(port: u16, profile_dir: &Path) -> Command {
    let mut command = super::bridge();
    command
        .env(areka_mcp::PORT_ENV, port.to_string())
        .env("AREKA_PROFILE_DIR", profile_dir)
        // 建った exe の隣（target\debug）には areka.exe が在り、中継は areka と同じ判断を「決めるだけ」で通る
        // （作らない）。控えは AREKA_PROFILE_DIR の下だが、開発者の書ける根の環境変数を受け継ぐと判断の記録が
        // それに左右されるので外す。
        .env_remove("AREKA_USER_ROOT")
        .env_remove("RUST_LOG")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

/// [`run_bridge`] の本体。`read_stdout` が偽なら、標準出力の管を開いたまま 1 バイトも読まない
/// （標準入力だけ閉じて読まない相手。`Finished::stdout` は空）。`before_close` は書き終えた後、
/// 標準入力を閉じる前に流すスレッドで呼ぶ（閉じる前に待つことがないなら何もしない `|| ()`）。
pub(super) fn run(
    mut command: Command,
    input: &str,
    read_stdout: bool,
    before_close: Box<dyn FnOnce() + Send>,
) -> Finished {
    let mut child = command.spawn().expect("spawn the bridge");
    // 出力は別のスレッドで読み切る（管が詰まって exe が止まらないように）。読まない標準出力の管は
    // `child` が持ったまま（exe が終わるまで開いている）。
    let stdout = read_stdout.then(|| read_all(child.stdout.take().expect("stdout of the bridge")));
    let stderr = read_all(child.stderr.take().expect("stderr of the bridge"));
    // 流すのも別のスレッド（exe が読まなくなっても、このテストは止まらない。詰まった書きは下で
    // exe を止めるとほどける）。書き終えたら、失敗していても標準入力を閉じてから知らせる。
    let mut stdin = child.stdin.take().expect("stdin of the bridge");
    let input = input.to_owned();
    let (fed, feeding) = mpsc::channel();
    std::thread::spawn(move || {
        let written = stdin.write_all(input.as_bytes());
        before_close();
        // 閉じた時刻は閉じる直前にここで取る（主スレッドが起きるのが遅れても、待った長さが縮まない）。
        let closed = Instant::now();
        drop(stdin);
        let _ = fed.send((written, closed));
    });
    let (fed, closed) = match feeding.recv_timeout(EXIT_WAIT) {
        Ok((written, closed)) => (Ok(written), closed),
        Err(error) => (Err(error), Instant::now()),
    };
    let limit = match fed {
        Ok(Ok(())) => EXIT_WAIT,
        _ => Duration::ZERO,
    };
    let status = exit_within(&mut child, closed, limit);
    let waited = closed.elapsed();
    let stdout = stdout.map(|reader| reader.join().expect("the reader of stdout"));
    let stdout = stdout.unwrap_or_default();
    let stderr = stderr.join().expect("the reader of stderr");
    let Some(status) = status.filter(|_| matches!(fed, Ok(Ok(())))) else {
        panic!(
            "the bridge did not take its stdin ({fed:?}) or did not exit within {EXIT_WAIT:?} after stdin closed\nstdout: {stdout}\nstderr: {stderr}"
        );
    };
    Finished {
        code: status.code(),
        stdout,
        stderr,
        waited,
    }
}

/// `since` から `limit` の内に終わるのを待つ。過ぎたら exe を止めて `None`。
fn exit_within(child: &mut Child, since: Instant, limit: Duration) -> Option<ExitStatus> {
    loop {
        match child.try_wait().expect("wait for the bridge") {
            Some(status) => return Some(status),
            None if since.elapsed() > limit => {
                child.kill().expect("stop the bridge");
                child.wait().expect("wait for the stopped bridge");
                return None;
            }
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    }
}

/// 応答を 1 行読んでから次の行を書く相手。落とすと、まだ動いている exe を止める。
struct Talk {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: mpsc::Receiver<String>,
    stderr: Option<JoinHandle<String>>,
}

impl Talk {
    fn start(mut command: Command) -> Talk {
        let mut child = command.spawn().expect("spawn the bridge");
        let stdout = BufReader::new(child.stdout.take().expect("stdout of the bridge"));
        let stderr = read_all(child.stderr.take().expect("stderr of the bridge"));
        let (line_read, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in stdout.lines() {
                let _ = line_read.send(line.expect("read a line of stdout"));
            }
        });
        Talk {
            stdin: child.stdin.take(),
            child,
            lines,
            stderr: Some(stderr),
        }
    }

    /// 要求の 1 行を書き、応答の 1 行が届くまで待つ。
    fn ask(&mut self, line: &str) -> Value {
        let stdin = self.stdin.as_mut().expect("stdin of the bridge");
        let answered = stdin
            .write_all(line.as_bytes())
            .map_err(|error| error.to_string())
            .and_then(|()| {
                let answer = self.lines.recv_timeout(EXIT_WAIT);
                answer.map_err(|error| error.to_string())
            });
        match answered {
            Ok(answer) => serde_json::from_str(&answer).expect("a line of stdout is JSON"),
            Err(error) => {
                let stderr = self.stop();
                panic!("no answer to {line:?} within {EXIT_WAIT:?} ({error})\nstderr: {stderr}")
            }
        }
    }

    /// 標準入力を閉じて終わりを待つ。終了コードは 0 で、読んでいない応答の行は残っていない。
    /// 標準エラーの全部を返す。
    fn finish(mut self) -> String {
        drop(self.stdin.take());
        let status = exit_within(&mut self.child, Instant::now(), EXIT_WAIT);
        let stderr = self.stop();
        let code = status.and_then(|status| status.code());
        assert_eq!(code, Some(0), "status: {status:?}\nstderr: {stderr}");
        let left: Vec<_> = self.lines.iter().collect();
        assert!(left.is_empty(), "unread lines: {left:?}\nstderr: {stderr}");
        stderr
    }

    /// まだ動いていれば止め、標準エラーの全部を返す。
    fn stop(&mut self) -> String {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let stderr = self.stderr.take().map(JoinHandle::join);
        stderr.and_then(Result::ok).unwrap_or_default()
    }
}

impl Drop for Talk {
    fn drop(&mut self) {
        self.stop();
    }
}

/// 管を終わりまで読むスレッド。
fn read_all(mut pipe: impl Read + Send + 'static) -> JoinHandle<String> {
    std::thread::spawn(move || {
        let mut text = String::new();
        pipe.read_to_string(&mut text)
            .expect("read a pipe of the bridge");
        text
    })
}

/// 要求の 1 行（LF 付き）。`params` が `Null` なら欄ごと載せない。
fn request(id: impl Into<Value>, method: &str, params: Value) -> String {
    let mut line = json!({"jsonrpc": "2.0", "id": id.into(), "method": method});
    if !params.is_null() {
        line["params"] = params;
    }
    format!("{line}\n")
}

/// 最初の問い合わせの 1 行（版 `2025-06-18`）。
pub(super) fn initialize(id: impl Into<Value>) -> String {
    let params = json!({
        "protocolVersion": "2025-06-18",
        "capabilities": {},
        "clientInfo": {"name": "exe-test", "version": "0"},
    });
    request(id, "initialize", params)
}

/// ツールの呼び出しの 1 行。
fn call(id: impl Into<Value>) -> String {
    let params = json!({"name": "get_status", "arguments": {}});
    request(id, "tools/call", params)
}

/// 通知の 1 行（`id` なし）。
fn notification(method: &str) -> String {
    format!("{}\n", json!({"jsonrpc": "2.0", "method": method}))
}

/// 偽の受け口が `tools/call` に返す成功の結果。
fn called() -> Reply {
    Reply::Result(json!({"content": [{"type": "text", "text": "done"}]}))
}

/// 標準出力を応答の行に分ける。応答の行（LF で終わる、`id` と結果かエラーを持つ JSON-RPC の
/// 1 行）のほかに 1 バイトでもあれば panic（記録・空の行・BOM・CR が無い）。
pub(super) fn answer_lines(done: &Finished) -> Vec<Value> {
    let Finished { stdout, stderr, .. } = done;
    let lines = stdout
        .strip_suffix('\n')
        .unwrap_or_else(|| panic!("stdout does not end with LF: {stdout:?}\nstderr: {stderr}"));
    assert!(
        !stdout.contains('\r') && !stdout.starts_with('\u{feff}'),
        "stdout has a CR or a BOM: {stdout:?}"
    );
    let answer = |line: &str| {
        let answer: Value = serde_json::from_str(line).unwrap_or_else(|error| {
            panic!("a line of stdout is not JSON ({error}): {line:?}\nstdout: {stdout}\nstderr: {stderr}")
        });
        assert_eq!(answer["jsonrpc"], "2.0", "not an answer line: {line}");
        assert!(!answer["id"].is_null(), "an answer without id: {line}");
        assert!(
            answer.get("result").is_some() != answer.get("error").is_some(),
            "neither a result nor an error: {line}"
        );
        answer
    };
    lines.split('\n').map(answer).collect()
}

/// この `id` への応答。ちょうど 1 行でなければ panic（応答の順は決まっていない）。
fn answer_to(answers: &[Value], id: impl Into<Value>) -> &Value {
    let id = id.into();
    let mut found = answers.iter().filter(|answer| answer["id"] == id);
    match (found.next(), found.next()) {
        (Some(answer), None) => answer,
        _ => panic!("not exactly one answer to id {id}: {answers:?}"),
    }
}

/// 標準エラーの記録のうち、この文を含む行。無ければ panic。
fn record<'a>(stderr: &'a str, words: &str) -> &'a str {
    let mut lines = stderr.lines();
    lines
        .find(|line| line.contains(words))
        .unwrap_or_else(|| panic!("stderr lacks {words:?}: {stderr}"))
}

/// 引数なしで起こした exe に `initialize` の 1 行を流して閉じると、
/// 標準出力は応答の 1 行だけ・記録は標準エラー・終了コード 0。応答は標準入力が閉じた後に
/// 書かれる（探索と握手は行を読んだ後に走る）。
#[test]
fn one_initialize_line_then_eof_gives_one_answer_line_and_exit_code_0() {
    let areka = FakeServer::start(Script::areka());
    let profile = TempPath::under_target("bridge-exe");
    let request = json!({"jsonrpc": "2.0", "id": 7, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18",
        "capabilities": {},
        "clientInfo": {"name": "exe-test", "version": "0"},
    }});

    let done = run_bridge(areka.port(), profile.path(), &format!("{request}\n"));
    let Finished { stdout, stderr, .. } = &done;

    assert_eq!(done.code, Some(0), "stdout: {stdout}\nstderr: {stderr}");
    let line = stdout
        .strip_suffix('\n')
        .unwrap_or_else(|| panic!("stdout does not end with LF: {stdout:?}\nstderr: {stderr}"));
    assert!(!line.contains('\n'), "stdout is not one line: {stdout:?}");
    let answer: Value = serde_json::from_str(line).expect("the line of stdout is JSON");
    assert_eq!(answer["id"], 7);
    assert_eq!(answer["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(answer["result"]["serverInfo"]["name"], SERVER_NAME);
    // 記録は標準エラー: 起動時の 3 行（候補の列・控えの置き場・3 つの時間）と、つないだこと、
    // 最初の問い合わせに答えたこと（相手が話した版と返した版）。
    let cache_dir = profile.child("mcp-bridge");
    let expected = [
        format!("ports=[{}]", areka.port()),
        cache_dir.display().to_string(),
        "connect=300ms verify=3s reply=30s".to_owned(),
        "connected to areka".to_owned(),
        "answered the first inquiry".to_owned(),
        "requested=2025-06-18 answered=2025-06-18".to_owned(),
    ];
    for expected in expected {
        assert!(
            stderr.contains(&expected),
            "stderr lacks {expected:?}: {stderr}"
        );
    }
    assert!(
        !stderr.contains("\"jsonrpc\""),
        "an answer line leaked to stderr: {stderr}"
    );
    // 既定の絞りでは、rmcp 自身の `info`（つないだ相手の情報の全部・通知の本文）を出さない。
    assert!(
        !stderr.contains("Service initialized"),
        "the default filter lets the info lines of rmcp through: {stderr}"
    );
    // 控えは `AREKA_PROFILE_DIR` の下に書かれた（環境を読む口から控えまでの通し）。
    assert!(cache_dir.join("server-info.json").is_file());
    // 控えのフォルダは `target` の下で `LOCALAPPDATA` の下ではないので、箱かどうかは見分けられない（`why="not_under_local_app_data"`）。
    // その 1 件は環境を読む口が 1 回だけ出し、`exe.rs` の候補の行より前に並ぶ。
    const B2: &str = "[bridge] cannot tell whether writes under LOCALAPPDATA are redirected";
    assert_eq!(stderr.matches(B2).count(), 1, "stderr: {stderr}");
    let b2 = stderr.find(B2).expect("the B2 line");
    let candidates = stderr
        .find("[bridge] candidates")
        .expect("the candidates line");
    assert!(
        b2 < candidates,
        "the B2 line is not before the candidates line: {stderr}"
    );
}

/// 要求・通知・空の行・空白だけの行を混ぜて流しても、標準出力は `id` を持つ要求の
/// 数だけの応答の行だけ（順は決まっていない）。記録は標準エラーに出て、応答の行は混ざらない。
#[test]
fn several_lines_give_only_answer_lines_on_stdout_and_records_on_stderr() {
    let areka = FakeServer::start(Script::areka().on("tools/call", called()));
    let profile = TempPath::under_target("bridge-exe");
    let input = [
        initialize(1),
        notification("notifications/initialized"),
        "\n".to_owned(),
        " \t \r\n".to_owned(),
        request(2, "tools/list", Value::Null),
        notification("notifications/roots/list_changed"),
        request("p-1", "ping", Value::Null),
        call(3),
    ];

    let done = run_bridge(areka.port(), profile.path(), &input.concat());
    let Finished { stdout, stderr, .. } = &done;

    assert_eq!(done.code, Some(0), "stdout: {stdout}\nstderr: {stderr}");
    let answers = answer_lines(&done);
    assert_eq!(answers.len(), 4, "stdout: {stdout}\nstderr: {stderr}");
    let first = answer_to(&answers, 1);
    assert_eq!(first["result"]["serverInfo"]["name"], SERVER_NAME);
    assert_eq!(answer_to(&answers, 2)["result"]["tools"], json!([]));
    assert_eq!(answer_to(&answers, "p-1")["result"], json!({}));
    let called = answer_to(&answers, 3);
    assert_eq!(called["result"]["content"][0]["text"], "done");
    // 記録は標準エラーだけにある（中継の行は `[bridge]` で始まる文を持つ）。
    assert!(!stdout.contains("[bridge]"), "a record on stdout: {stdout}");
    for words in [
        "[bridge] connected to areka",
        "[bridge] answered the first inquiry",
        "[bridge] finished",
    ] {
        record(stderr, words);
    }
    assert!(
        !stderr.contains("\"jsonrpc\""),
        "an answer line leaked to stderr: {stderr}"
    );
}

/// `AREKA_MCP_PORT=0` では、`id` を持つ要求の全部（`ping` も）に同じエラーで答える。
/// 使える控えがあっても使わない。エラーの中身を rmcp の記録が写さない（既定の絞りの `rmcp=error`）。
#[test]
fn port_0_answers_every_request_with_the_error_and_ignores_a_valid_cache() {
    let profile = TempPath::under_target("bridge-exe");
    // 控えを本物の形で用意する: areka につないだ exe に 2 つとも書かせる。
    let areka = FakeServer::start(Script::areka());
    let seed = [initialize(1), request(2, "tools/list", Value::Null)];
    let seeded = run_bridge(areka.port(), profile.path(), &seed.concat());
    assert_eq!(seeded.code, Some(0), "stderr: {}", seeded.stderr);
    let cache = Cache::new(Some(profile.child("mcp-bridge")));
    assert!(cache.load_server_info().is_some() && cache.load_tools().is_some());
    let input = [
        initialize(1),
        request(2, "tools/list", Value::Null),
        notification("notifications/initialized"),
        request(3, "ping", Value::Null),
        call(4),
    ];

    let done = run_bridge(0, profile.path(), &input.concat());
    let Finished { stdout, stderr, .. } = &done;

    assert_eq!(done.code, Some(0), "stdout: {stdout}\nstderr: {stderr}");
    let answers = answer_lines(&done);
    assert_eq!(answers.len(), 4, "stdout: {stdout}\nstderr: {stderr}");
    for id in 1..=4 {
        let error = &answer_to(&answers, id)["error"];
        assert_eq!(error["code"], -1, "id {id}: {stdout}");
        assert_eq!(
            error["message"], "Server not available: AREKA_MCP_PORT=0 (areka does not listen)",
            "id {id}: {stdout}"
        );
    }
    record(
        stderr,
        "AREKA_MCP_PORT=0: the bridge will not look for areka",
    );
    assert!(
        !stderr.contains("response error"),
        "the default filter lets the warn lines of rmcp through: {stderr}"
    );
}

/// 番号を指定すると、候補はその番号だけ。areka ならつなぎ、areka でない相手なら「居ない」
/// エラー（文に載る候補はその 1 つ）で、要求はその相手へ届けない。
/// 飛ばした番号と名乗り、控えで答えたことが標準エラーに残る。
#[test]
fn a_given_port_is_the_only_one_tried() {
    let areka = FakeServer::start(Script::areka());
    let profile = TempPath::under_target("bridge-exe");
    let input = [initialize(1), request(2, "ping", Value::Null)];

    let done = run_bridge(areka.port(), profile.path(), &input.concat());

    let Finished { stdout, stderr, .. } = &done;
    assert_eq!(done.code, Some(0), "stdout: {stdout}\nstderr: {stderr}");
    let answers = answer_lines(&done);
    assert_eq!(answers.len(), 2, "stdout: {stdout}\nstderr: {stderr}");
    let first = answer_to(&answers, 1);
    assert_eq!(first["result"]["serverInfo"]["name"], SERVER_NAME);
    assert_eq!(answer_to(&answers, 2)["result"], json!({}));
    assert_eq!(areka.requests_of("ping").len(), 1);
    record(stderr, &format!("ports=[{}]", areka.port()));

    // areka でない相手の番号を指定する。最初の問い合わせには、上の回が書いた控えで答える。
    let other = FakeServer::start(Script::named("ssp-mcp-server"));
    let port = other.port();
    let input = [call(1), initialize(2)];

    let done = run_bridge(port, profile.path(), &input.concat());

    let Finished { stdout, stderr, .. } = &done;
    assert_eq!(done.code, Some(0), "stdout: {stdout}\nstderr: {stderr}");
    let answers = answer_lines(&done);
    assert_eq!(answers.len(), 2, "stdout: {stdout}\nstderr: {stderr}");
    let error = &answer_to(&answers, 1)["error"];
    assert_eq!(error["code"], -1, "stdout: {stdout}");
    assert_eq!(
        error["message"],
        format!(
            "Server not available: {SERVER_NAME} not found on 127.0.0.1 ports {port}; port {port} answered as \"ssp-mcp-server\""
        ),
        "stderr: {stderr}"
    );
    assert_eq!(other.requests_of("tools/call").len(), 0);
    let cached = answer_to(&answers, 2);
    assert_eq!(cached["result"]["serverInfo"]["name"], SERVER_NAME);
    // 飛ばした候補は、番号と名乗りを残す。控えで答えたことは、その方法を残す。
    let skipped = record(stderr, "skipped a candidate: it answered as another server");
    assert!(
        skipped.contains(&format!("port={port}")) && skipped.contains("\"ssp-mcp-server\""),
        "{skipped}"
    );
    let cached = record(stderr, "[bridge] areka not found; answered from the cache");
    assert!(cached.contains("method=\"initialize\""), "{cached}");
}

/// 同じ受け口と同じ控えの置き場に exe を 2 つ同時に起こしても、それぞれの標準出力は
/// 自分の要求への応答だけで、控えは 2 つとも読める答えの全体のまま（書きかけの一時ファイルも残らない）。
#[test]
fn two_bridges_at_once_keep_their_answers_apart_and_the_cache_readable() {
    let slow = Reply::Delayed(Duration::from_millis(30), Box::new(called()));
    let areka = FakeServer::start(Script::areka().on("tools/call", slow));
    let profile = TempPath::under_target("bridge-exe");
    let (port, dir) = (areka.port(), profile.path());
    // `<名前>-1` が最初の問い合わせ、後は `tools/list`（控えを書く）と `tools/call` を交互に。
    let input = |who: &str| {
        let mut lines = initialize(format!("{who}-1"));
        for n in 2..=20 {
            let id = format!("{who}-{n}");
            lines += &match n % 2 {
                0 => request(id, "tools/list", Value::Null),
                _ => call(id),
            };
        }
        lines
    };

    let (a, b) = std::thread::scope(|scope| {
        let a = scope.spawn(|| run_bridge(port, dir, &input("a")));
        let b = scope.spawn(|| run_bridge(port, dir, &input("b")));
        (a.join().expect("bridge a"), b.join().expect("bridge b"))
    });

    for (who, done) in [("a", &a), ("b", &b)] {
        let Finished { stdout, stderr, .. } = done;
        assert_eq!(done.code, Some(0), "stdout: {stdout}\nstderr: {stderr}");
        let answers = answer_lines(done);
        assert_eq!(answers.len(), 20, "stdout: {stdout}\nstderr: {stderr}");
        for n in 1..=20 {
            let answer = answer_to(&answers, format!("{who}-{n}"));
            assert!(answer.get("result").is_some(), "{answer}\nstderr: {stderr}");
        }
    }
    let cache_dir = profile.child("mcp-bridge");
    let cache = Cache::new(Some(cache_dir.clone()));
    assert!(cache.load_server_info().is_some());
    assert!(cache.load_tools().is_some());
    let left: Vec<_> = std::fs::read_dir(&cache_dir)
        .expect("list the cache dir")
        .map(|entry| entry.expect("an entry of the cache dir").file_name())
        .filter(|name| name.to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(left.is_empty(), "temporary files are left: {left:?}");
}

/// 相手が標準入力だけ閉じて標準出力を読まないと、詰まった応答の書きは終わらない。
/// 中継は rmcp の 5 秒の後に、rmcp が自分で戻るか中継の 6 秒の見切りで、どちらかの記録を
/// 標準エラーに残して終了コード 0 で終わる（このテストは約 6 秒かかる。待つだけで、計算はしない）。
#[test]
fn stdin_closed_while_stdout_is_never_read_exits_with_code_0_by_the_bound() {
    let profile = TempPath::under_target("bridge-exe");
    // 応答は 1 行 100 バイトを越えるので、3 万行で標準出力の管が確実に詰まる。
    let input: String = (0..30_000)
        .map(|n| request(n, "ping", Value::Null))
        .collect();

    let done = run(command(0, profile.path()), &input, false, Box::new(|| ()));

    let stderr = &done.stderr;
    assert_eq!(done.code, Some(0), "stderr: {stderr}");
    assert!(
        stderr.contains("[bridge] finished")
            || stderr.contains("[bridge] stdout is still not read"),
        "neither rmcp nor the bridge's own bound ended the bridge: {stderr}"
    );
    let waited = done.waited;
    assert!(
        (Duration::from_secs(5)..Duration::from_secs(15)).contains(&waited),
        "the bridge exited {waited:?} after stdin closed\nstderr: {stderr}"
    );
}

/// 中継が rmcp の待ちから自分で戻って終わったこと（中継の 6 秒の見切りの枝ではない）。
fn finished_by_itself(stderr: &str) {
    record(stderr, "[bridge] finished");
    assert!(
        !stderr.contains("[bridge] stdout is still not read"),
        "the bridge quit by its own bound: {stderr}"
    );
}

/// `tools/call` が受け口へ届くまで待つ（[`run`] の `before_close` に渡す）。
fn until_called(areka: &Arc<FakeServer>) -> Box<dyn FnOnce() + Send> {
    let areka = Arc::clone(areka);
    Box::new(move || {
        let start = Instant::now();
        while areka.requests_of("tools/call").is_empty() {
            assert!(
                start.elapsed() < EXIT_WAIT,
                "tools/call did not reach the receiver within {EXIT_WAIT:?}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    })
}

/// 受け口へ届けた要求の応答が、標準入力が閉じてから 5 秒を越えて来るなら、
/// 中継は rmcp の 5 秒だけ待ち、応答を書かずに終了コード 0 で終わる（応答も 30 秒の上限も待たない）。
/// 標準入力は要求が受け口へ届いてから閉じる（exe の起動の長さが測る長さに入らない）。
/// このテストは約 5 秒かかる（待つだけで、計算はしない）。
#[test]
fn a_reply_coming_more_than_5s_after_stdin_closed_is_dropped_and_the_exit_code_is_0() {
    let late = Reply::Delayed(Duration::from_secs(12), Box::new(called()));
    let areka = Arc::new(FakeServer::start(Script::areka().on("tools/call", late)));
    let profile = TempPath::under_target("bridge-exe");

    let done = run(
        command(areka.port(), profile.path()),
        &call(1),
        true,
        until_called(&areka),
    );

    let Finished { stdout, stderr, .. } = &done;
    assert_eq!(done.code, Some(0), "stdout: {stdout}\nstderr: {stderr}");
    assert!(stdout.is_empty(), "stdout: {stdout:?}\nstderr: {stderr}");
    assert_eq!(areka.requests_of("tools/call").len(), 1, "stderr: {stderr}");
    let waited = done.waited;
    assert!(
        (Duration::from_secs(5)..Duration::from_secs(12)).contains(&waited),
        "the bridge exited {waited:?} after stdin closed\nstderr: {stderr}"
    );
    finished_by_itself(stderr);
}

/// 受け口へ届けた要求の応答が、標準入力が閉じてから 5 秒以内に来るなら、
/// 中継はその応答を書いてから終了コード 0 で終わる。標準入力は要求が受け口へ届いてから閉じる
/// （exe の起動・探索の時間が 5 秒の見込みに入らない）。
#[test]
fn a_reply_coming_within_5s_after_stdin_closed_is_written_before_exit_code_0() {
    let soon = Reply::Delayed(Duration::from_secs(1), Box::new(called()));
    let areka = Arc::new(FakeServer::start(Script::areka().on("tools/call", soon)));
    let profile = TempPath::under_target("bridge-exe");

    let done = run(
        command(areka.port(), profile.path()),
        &call(1),
        true,
        until_called(&areka),
    );

    let Finished { stdout, stderr, .. } = &done;
    assert_eq!(done.code, Some(0), "stdout: {stdout}\nstderr: {stderr}");
    let answers = answer_lines(&done);
    assert_eq!(answers.len(), 1, "stdout: {stdout}\nstderr: {stderr}");
    let answer = answer_to(&answers, 1);
    assert_eq!(answer["result"]["content"][0]["text"], "done", "{answer}");
    assert_eq!(areka.requests_of("tools/call").len(), 1, "stderr: {stderr}");
    finished_by_itself(stderr);
}

/// areka も控えも無い（誰も待ち受けていない番号・空の控えの置き場）とき、
/// `initialize` と `tools/list` に、中継が自分で持っている答えで答え、方法ごとに記録を残す。
/// 組み込みの答えは控えに書かない（置き場にファイルができない）。終了コード 0。
#[test]
fn without_areka_or_a_cache_the_built_in_definitions_answer_and_leave_a_record() {
    // 束ねたまま待ち受けないソケットの番号（落とすまで、並んで走るテストに取られない）。
    let (_held, port) = nobody();
    let profile = TempPath::under_target("bridge-exe");
    let input = [initialize(1), request(2, "tools/list", Value::Null)];

    let done = run_bridge(port, profile.path(), &input.concat());

    let Finished { stdout, stderr, .. } = &done;
    assert_eq!(done.code, Some(0), "stdout: {stdout}\nstderr: {stderr}");
    let answers = answer_lines(&done);
    assert_eq!(answers.len(), 2, "stdout: {stdout}\nstderr: {stderr}");
    let first = answer_to(&answers, 1);
    assert_eq!(
        first["result"]["serverInfo"]["name"], SERVER_NAME,
        "stdout: {stdout}\nstderr: {stderr}"
    );
    let tools = answer_to(&answers, 2)["result"]["tools"].as_array();
    assert!(
        tools.is_some_and(|tools| !tools.is_empty()),
        "stdout: {stdout}\nstderr: {stderr}"
    );
    for method in ["initialize", "tools/list"] {
        built_in_record(stderr, method);
    }
    let cache_dir = profile.child("mcp-bridge");
    let left = std::fs::read_dir(&cache_dir).map_or(0, Iterator::count);
    assert_eq!(left, 0, "files are left in {cache_dir:?}");
}

/// areka が居ない間に `initialize` へ組み込みの答えを返した中継は、後から起動した areka へ
/// 同じプロセスのままつなぎ、ツールの呼び出しに areka の答えを返す。
#[test]
fn an_areka_started_later_answers_through_the_same_bridge() {
    let (_held, port) = nobody();
    let profile = TempPath::under_target("bridge-exe");
    let mut talk = Talk::start(command(port, profile.path()));

    let first = talk.ask(&initialize(1));
    assert_eq!(first["id"], 1, "{first}");
    assert_eq!(
        first["result"]["serverInfo"]["name"], SERVER_NAME,
        "{first}"
    );

    let areka = FakeServer::start_on(port, Script::areka().on("tools/call", called()));
    let answer = talk.ask(&call(2));
    assert_eq!(answer["id"], 2, "{answer}");
    assert_eq!(answer["result"]["content"][0]["text"], "done", "{answer}");
    assert_eq!(areka.requests_of("tools/call").len(), 1);

    let stderr = talk.finish();
    built_in_record(&stderr, "initialize");
}

/// `RUST_LOG=error` で起こすと、info の記録は標準エラーに出ない。応答は変わらない。
#[test]
fn rust_log_error_leaves_no_info_record_on_stderr() {
    let areka = FakeServer::start(Script::areka());
    let profile = TempPath::under_target("bridge-exe");
    let mut command = command(areka.port(), profile.path());
    command.env("RUST_LOG", "error");

    let done = run(command, &initialize(1), true, Box::new(|| ()));

    let Finished { stdout, stderr, .. } = &done;
    assert_eq!(done.code, Some(0), "stdout: {stdout}\nstderr: {stderr}");
    let answers = answer_lines(&done);
    assert_eq!(answers.len(), 1, "stdout: {stdout}\nstderr: {stderr}");
    let first = answer_to(&answers, 1);
    assert_eq!(first["result"]["serverInfo"]["name"], SERVER_NAME);
    assert!(!stderr.contains("INFO"), "an info record: {stderr}");
}

/// 標準エラーに、組み込みの答えで答えた記録の行が、この方法で在ること。
fn built_in_record(stderr: &str, method: &str) {
    let words = "[bridge] areka not found; answered from the built-in definitions";
    let method = format!("method=\"{method}\"");
    let found = |line: &str| line.contains(words) && line.contains(&method);
    assert!(
        stderr.lines().any(found),
        "stderr lacks {words:?} with {method}: {stderr}"
    );
}

/// 失敗の理由は標準エラーに残る。読めない控えは無いものとして扱い（最初の
/// 問い合わせには組み込みの答えで答える）、そのファイルと理由を残す。areka の JSON でない
/// 応答は、状態と本文の頭を残す（要求は送り直さない）。
#[test]
fn a_broken_cache_and_a_broken_answer_leave_their_reason_on_stderr() {
    let profile = TempPath::under_target("bridge-exe");
    let other = FakeServer::start(Script::named("ssp-mcp-server"));
    let broken = profile.child("mcp-bridge").join("server-info.json");
    std::fs::create_dir_all(broken.parent().expect("the cache dir")).expect("make the cache dir");
    std::fs::write(&broken, b"\xff\xfe not json").expect("write a broken cache");

    let done = run_bridge(other.port(), profile.path(), &initialize(1));

    let Finished { stdout, stderr, .. } = &done;
    assert_eq!(done.code, Some(0), "stdout: {stdout}\nstderr: {stderr}");
    let answers = answer_lines(&done);
    // 壊れた控えは使わず、組み込みの答えで答える。壊れた控えの警告は残り、ファイルは書き直さない。
    let first = answer_to(&answers, 1);
    assert_eq!(
        first["result"]["serverInfo"]["name"], SERVER_NAME,
        "stdout: {stdout}\nstderr: {stderr}"
    );
    built_in_record(stderr, "initialize");
    let warned = record(stderr, "[bridge] the cache is not readable JSON");
    assert!(
        warned.contains("WARN") && warned.contains(&broken.display().to_string()),
        "{warned}"
    );
    let kept = std::fs::read(&broken).expect("read the broken cache");
    assert_eq!(kept, b"\xff\xfe not json", "the broken cache was rewritten");

    let areka = FakeServer::start(Script::areka().on("tools/call", Reply::Text(500, "boom")));
    let input = [initialize(1), call(2)];

    let done = run_bridge(areka.port(), profile.path(), &input.concat());

    let Finished { stdout, stderr, .. } = &done;
    assert_eq!(done.code, Some(0), "stdout: {stdout}\nstderr: {stderr}");
    let answers = answer_lines(&done);
    assert_eq!(answers.len(), 2, "stdout: {stdout}\nstderr: {stderr}");
    let error = &answer_to(&answers, 2)["error"];
    assert_eq!(error["code"], -1, "stdout: {stdout}");
    assert_eq!(
        error["message"], "Invalid JSON response from server: HTTP 500 boom",
        "stderr: {stderr}"
    );
    let warned = record(stderr, "[bridge] the answer of areka is not JSON");
    assert!(
        warned.contains("WARN") && warned.contains("500") && warned.contains("boom"),
        "{warned}"
    );
    assert_eq!(areka.requests_of("tools/call").len(), 1);
}
