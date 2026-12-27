# Design Document: msix-single-application

## Overview

**Purpose**: `areka.exe` を `--mcp-bridge` 付きで起こすと、Claude Desktop 向けの中継としてだけ動くようにする。MSIX 版のアプリケーションと別名を `areka.exe` の 1 つずつにする。
**Users**: areka をストアに出す開発者と、MSIX 版の areka を Claude Desktop とつなぐ利用者。
**Impact**: `areka.exe` の起動の先頭に分かれ道が 1 つ増える。中継の働きは今のクレート `areka-mcp-bridge` のものを使い、新しいクレートも、外から足すクレートも無い。zip 版の配布物と設定例は変わらない。

### Goals
- `areka.exe --mcp-bridge` が、`areka-mcp-bridge.exe` と同じ応答・控え・終わり方をする。
- WACK の「アプリケーション数」が `PASS` になる。
- MSIX 版の登録のページの設定例を写すだけでつながる。
- 別名の標準入出力と、増えるメモリ・起動の長さを、マニフェストと説明を直す前に実機で測る。

### Non-Goals
- 中継の答え・控え・MCP のツールを変えること。
- 小さい入口のアプリから本体を起こす形（要件の「議論で決めたこと」の 7）。
- `areka.exe` の DLL の遅延読み込み。測った値が線を超えたときに考える。
- `cli/parse.rs` の表への追加。中継の引数はそこへ届かない。

## Boundary Commitments

### This Spec Owns
- 中継の引数の名前（`BridgeCommand::ARG`）と、その読み方。
- 中継のプロセスの外側（記録の用意・標準入力の見張り・6 秒の見切り）を、2 つの exe が呼ぶ 1 つの場所に置くこと。
- `main` の先頭の分かれ道。
- MSIX のマニフェストのアプリケーションと別名の数、その検査、MSIX に入れない物の表の `areka-mcp-bridge.exe` の行。
- 登録のページの Claude Desktop の節の `command`・`args`・exe の名前。

### Out of Boundary
- 中継の `service`・`http`・`stdio`・`cache`・`scan`・`config`・`redirect` の中身。
- package identity の判定（`areka_user_data::detect_package_run`・`areka_session::package`）と、記憶の置き場の決まり。
- `tools/package.ps1` と zip の中身。
- ストアへの提出・下書きの試し・CI（`msix-store-release` と別のセッション）。
- 二重起動の見張り（`double-boot-guard`）。

### Allowed Dependencies
- 新しく足す向きは `areka` → `areka-mcp-bridge` の 1 本。`areka-mcp-bridge` → `areka-mcp`・`areka-user-data` は今のまま。逆向き（`areka-mcp-bridge` → `areka`）は作らない。
- `areka` の本番のコードは tokio を直に引かず、公開の関数に tokio の型を出さない。
- `areka` の `[dev-dependencies]` に、共有する試験のための `tokio`・`serde_json`・`httparse`（偽の areka が使う）を足す。どれも `Cargo.lock` に在る版を使う。

### Revalidation Triggers
- `--mcp-bridge` の名前・別名 `areka.exe`・アプリケーションの `Id="areka"` を変えるとき。公開の後は、登録済みの設定が切れる。
- `main` の先頭（`panic_report::install()` より前）に処理を足すとき。`msix-notification-listener` と `double-boot-guard` は、分かれ道より後ろに足す。
- 中継の外側の約束（標準出力・終了コード・記録の絞り）を変えるとき。2 つの exe の両方に効く。
- MSIX にアプリケーションか別名を足すとき。検査の F5・F6 が不合格にする。

## Architecture

### Existing Architecture Analysis
- 中継の働きは `crates/areka-mcp-bridge/src/lib.rs` が公開している。`main.rs` に残るのは、記録の用意・設定の記録・tokio の `current_thread` 1 本・6 秒の見切りである。
- `areka` の `main` は `panic_report::install()`（panic のとき `%TEMP%` にファイルを書く）→ `log_history::init()`（記録を標準出力へ出す）→ `package::run()` → `cli::read()` の順に進む。初めの 2 つが中継の約束と合わないので、分かれ道はその前に置く。
- 記録の出口は 1 プロセスに 1 回しか据えられない。分かれ道が `log_history::init()` より前に在れば、重ならない。
- 中継は `current_exe` のフォルダに `areka.exe` が在るかで控えの場所を決める（`config.rs` の `Config::from_env`）。`areka.exe` で起きれば自分が見つかるので、直さずに同じ場所になる。

### Architecture Pattern & Boundary Map

```mermaid
graph TD
    Desktop[Claude Desktop] -->|MSIX: alias areka.exe with args| ArekaMain[areka main]
    Desktop -->|zip: areka-mcp-bridge.exe| BridgeMain[areka-mcp-bridge main]
    ArekaMain --> CliBridge[cli bridge]
    CliBridge -->|requested| Shell[areka-mcp-bridge exe module]
    CliBridge -->|not requested| Boot[normal boot]
    BridgeMain --> Shell
    Shell --> Service[config and service]
    Service -->|127.0.0.1| Server[areka-mcp in running areka]
    CliBridge --> Arg[BridgeCommand ARG in areka-mcp]
    Server --> Help[help page]
    Help --> Arg
```

- **形**: 今のライブラリに外側を移し、2 つの `main` が同じ関数を呼ぶ。違いが生まれる場所は、分かれ道と引数の記録だけになる。
- **引数の名前の持ち主**: `areka-mcp` の `BridgeCommand::ARG`。設定例を作る `help.rs` と、読む `cli/bridge.rs` の両方が届くのは、このクレートだけである。関連定数にすると `areka-mcp/src/lib.rs` を触らずに外から読める。`lib.rs` は、同じウェーブの `mcp-shiori-query` の持ち場に入る。1 の段（下の「作業の順」）で足し、`help.rs` が使うのは 4 の段からになる。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| CLI | `std::env::args_os` | 中継の引数を見る | 引数のクレートは足さない |
| Runtime | tokio `current_thread`・rmcp `=3.12.1` | 中継の実行 | `areka-mcp-bridge` の中に閉じる。版は変えない |
| Packaging | MSIX マニフェスト（`uap5` の別名）・`tools/msix-common.ps1` | 入口を 1 つにする | 新しい道具は無い |
| 試験 | `cargo test`・`tools/package.ps1 -SelfTest`・WACK | | |

## File Structure Plan

「席」は、`roadmap.md` の C52 の表が、この spec の触るファイルに挙げているか。

### 新しいファイル

| ファイル | 役割 | 席 |
|---|---|---|
| `crates/areka-mcp-bridge/src/exe.rs` | 中継のプロセスの外側。`main.rs` から移す | 内 |
| `crates/areka-mcp-bridge/tests/common/exe_cases.rs` | 建てた exe を起こす試験の本体。`exe_test.rs` から移し、起こす exe を呼び手が決める | 内 |
| `crates/areka/src/cli/bridge.rs` | 中継の引数の見分けと、中継の起動 | 内（`cli/` の新しいファイル） |
| `crates/areka/src/cli/bridge_tests.rs` | 見分けの試験 | 内 |
| `crates/areka/tests/mcp_bridge_exe_test.rs` | `areka.exe --mcp-bridge` で `exe_cases.rs` を回す入口と、`areka.exe` だけの試験 | 外（ほかの 5 本と重ならない新しいファイル） |
| `.kiro/specs/msix-single-application/verification/measure.ps1` | 要件 7.1・7.2 の測り | spec の中 |
| `.kiro/specs/msix-single-application/verification/real-machine.md` | 実機の結果 | spec の中 |

### 直すファイル

| ファイル | 変えること | 席 |
|---|---|---|
| `crates/areka-mcp-bridge/src/main.rs` | `exe::init_log()` と `exe::run()` を呼ぶだけにする。`windows_subsystem` の行は残す | 内 |
| `crates/areka-mcp-bridge/src/lib.rs` | `pub mod exe;` | 内 |
| `crates/areka-mcp-bridge/Cargo.toml` | tokio の注釈の「main が回す」を合わせる。依存は変えない | 内 |
| `crates/areka-mcp-bridge/tests/exe_test.rs` | exe のパスを渡して `exe_cases.rs` を読むだけにする | 内 |
| `crates/areka/Cargo.toml`・`Cargo.lock` | `areka-mcp-bridge` と、試験の `tokio`・`serde_json`・`httparse`。28 行の注釈の「rmcp・tokio・hyper は areka-mcp 側に閉じる」を合わせる | 内 |
| `crates/areka/src/main.rs` | 先頭の分かれ道と、先頭の説明の起動の並び（7 行） | 内 |
| `crates/areka/src/cli/mod.rs` | `pub(crate) mod bridge;` | 内 |
| `crates/areka/src/cli/listen.rs`・`listen_tests.rs` | MSIX 版の別名を `areka.exe` にする | 内 |
| `crates/areka/src/main_package_order_tests.rs` | 分かれ道が `panic_report::install()` より前に在ることを足す | 外（本体の試験） |
| `crates/areka-mcp/src/bridge_command.rs`・`bridge_command_tests.rs` | `ARG` と `BridgeView::Alias` | 内 |
| `crates/areka-mcp/src/help.rs`・`help_tests.rs` | `args` と exe の名前 | 内 |
| `dist/msix/AppxManifest.template.xml` | 2 つ目の `Application` を消す | 内 |
| `tools/msix-common.ps1`・`tools/msix.selftest.ps1` | F5・F6・`$MSIX_EXCLUDE` と、その試し | 内 |
| `doc/msix-packaging.md` | 別名・中継の確かめ・WACK の表 | 内 |
| `tools/perf/check-quiet.ps1` | 先頭の説明だけ | **外** |
| `book/src/{claude-desktop,options,usage,install}.md`・`dist/README.txt` | 要件 6.1〜6.7 | **外** |
| `doc/settings-map.md`・`.kiro/steering/structure.md`・`.kiro/specs/msix-store-release/brief.md` | 要件 6.9 | **外** |
| `crates/areka-mcp-bridge/tests/common/fake_server.rs` | 先頭の説明の、読む側のファイル名 | 内 |
| `crates/areka-user-data/examples/package_facts.rs` | 見る別名を `areka.exe` だけにする（53 行） | **外** |
| `doc/ssp-mcp/bridge-diff-areka.md` | `tests/exe_test.rs` と `main.rs` を指す行（39〜109 行のうち 10 行）を、移した先のファイル名に合わせる | **外** |
| `.kiro/steering/tech.md` | tokio の項の「`crates/areka` へは出ない」 | **外** |

表の「外」は、C52 のほかの 5 本のソースと重ならない。文書は、ほかの spec も着地のときに直すことがあるので、同じ行に手を入れる `structure.md` と `tech.md` は最後のタスクで直す。

触らないファイル: `crates/areka/src/cli/parse.rs`・`crates/areka-mcp/src/{lib,dispatch}.rs`・`help_snapshot_tests.rs`・`tools/package.ps1`（先頭の説明 1 行を除く）・`tools/mcp-bridge-install.ps1`・`THIRD-PARTY-NOTICES.md`。`book/src/trouble.md` の 38 行は、zip 版の案内として今のまま正しい。

## System Flows

```mermaid
sequenceDiagram
    participant D as Claude Desktop
    participant M as areka main
    participant B as cli bridge
    participant X as bridge exe module
    D->>M: areka.exe --mcp-bridge
    M->>B: request
    alt no bridge argument
        B-->>M: None
        M->>M: panic_report install and normal boot
    else bridge argument
        B-->>M: BridgeRequest
        M->>B: run
        B->>X: init_log to stderr
        B->>B: warn about ignored arguments
        B->>X: run
        D->>X: request lines on stdin
        X-->>D: answer lines on stdout
        D->>X: close stdin
        X-->>M: Ok within 6 seconds
        M-->>D: exit code 0
    end
```

分かれ道は `main` の最初の文である。中継として起きたプロセスは、panic の受け手・記録の履歴・起動中の印・MCP の待ち受け・同梱のゴーストの写し・Windows App Runtime の確かめ・窓のどれにも届かない。

## Requirements Traceability

| Requirement | Summary | Components | 確かめ方 |
|---|---|---|---|
| 1.1 | 中継だけを動かす | ArekaBranch・BridgeExe | SharedExeCases |
| 1.2・1.3・1.5 | 窓・印・待ち受け・写しをしない | ArekaBranch（先頭で分かれる） | 並びの試験・実機 |
| 1.4 | ファイルを作らない・panic の知らせも書かない | ArekaBranch | `areka.exe` だけの試験・並びの試験 |
| 1.6 | ほかの指定を効かせず warn | ArekaBranch | `bridge_tests.rs`・`areka.exe` だけの試験 |
| 1.7 | 大文字と小文字を区別しない | ArekaBranch | `bridge_tests.rs` |
| 1.8 | `=` の値を使わず warn | ArekaBranch | `bridge_tests.rs`・`areka.exe` だけの試験 |
| 1.9 | ふつうの起動は同じ | ArekaBranch（`None` なら何もしない） | 今の `cli` の試験 |
| 2.1・2.3 | areka と同時に動く | ArekaBranch | 実機 |
| 2.2 | areka が居ないときの答え | BridgeExe | SharedExeCases（組み込みの答え） |
| 2.4 | 後から起動した areka へつなぐ | BridgeExe | SharedExeCases に 1 本足す |
| 2.5 | 2 つ同時 | BridgeExe | SharedExeCases |
| 3.1〜3.3・3.5 | 今の中継と同じ応答・記録・環境変数・終わり方 | BridgeExe | SharedExeCases |
| 3.4 | 同じ控えの場所 | BridgeExe（`Config::from_env` を変えない） | SharedExeCases・`areka.exe` だけの試験・実機 |
| 3.6 | 標準入出力なしでも窓を出さず終わる | BridgeExe | 実機 |
| 3.7 | zip に中継の exe が残る | `tools/package.ps1`（変えない） | 今の zip の中身の検査 |
| 3.8 | 今の exe の動きが同じ | BridgeExe | SharedExeCases を `areka-mcp-bridge.exe` でも回す |
| 3.9 | `areka.exe` を起こす試験 | SharedExeCases | 同左 |
| 4.1・4.2・4.7 | アプリケーションと別名が 1 つ・ほかは同じ | MsixManifest | MsixCheck の F1〜F7 |
| 4.3 | 別名から identity を持って中継になる | MsixManifest・ArekaBranch | 実機（`package_run` の記録） |
| 4.4 | 中継の exe を入れない | MsixCheck（`$MSIX_EXCLUDE`） | M1 の検査 |
| 4.5・4.6 | 数か指す先が違えば不合格 | MsixCheck | `msix.selftest.ps1` |
| 5.1〜5.6 | 登録のページ | HelpPage | `help_tests.rs`・`bridge_command_tests.rs`・`listen_tests.rs`・`help_snapshot_tests.rs` |
| 6.1〜6.9 | 説明 | Documents | 文書のレビュー |
| 7.1〜7.3 | 先に測る | Measurement | `measure.ps1` |
| 7.4 | 実機の確かめ | Measurement | `real-machine.md` |
| 7.5・7.6 | WACK | Measurement | `msix-local.ps1 wack` |
| 7.7 | 道具が取り違えない | Documents（`check-quiet.ps1`） | 文書のレビュー |
| 8.1〜8.3 | 着地の知らせ | LandingNotice | 伝言の送信 |

## Components and Interfaces

| Component | 場所 | Intent | Requirements |
|---|---|---|---|
| BridgeExe | `areka-mcp-bridge/src/exe.rs` | 中継のプロセスの外側 | 1.1, 2.2, 2.4, 2.5, 3.1–3.6, 3.8 |
| ArekaBranch | `areka/src/cli/bridge.rs`・`main.rs` | 中継の引数を見分けて分かれる | 1.1–1.9, 2.1, 2.3, 4.3 |
| HelpPage | `areka-mcp/src/{bridge_command,help}.rs`・`areka/src/cli/listen.rs` | 設定例と案内 | 5.1–5.6 |
| MsixManifest | `dist/msix/AppxManifest.template.xml` | アプリケーション 1 つ | 4.1–4.3, 4.7 |
| MsixCheck | `tools/msix-common.ps1`・`msix.selftest.ps1` | 数と中身の検査 | 4.4–4.6 |
| SharedExeCases | `areka-mcp-bridge/tests/common/exe_cases.rs`・`areka/tests/mcp_bridge_exe_test.rs` | 2 つの exe を同じ試験で見る | 3.9 |
| Documents | 文書のファイル | 説明 | 6.1–6.9, 7.7 |
| Measurement | `verification/` | 測りと記録 | 7.1–7.6 |
| LandingNotice | 完了の後の手順 | 着地の知らせ | 8.1–8.3 |

### 中継

#### BridgeExe

**Contracts**: Service [x]

```rust
//! 中継のプロセスの外側（記録の用意と、標準入力が閉じるまでの実行）。

/// 記録を標準エラーへ出す用意をする。プロセスに 1 回だけ呼ぶ。
pub fn init_log();

/// 標準入力が閉じるまで中継を回す。
pub fn run() -> std::io::Result<()>;
```

- `main.rs` の `DEFAULT_FILTER`・`EXIT_WAIT`・`Stdin`・`serve` と `main` の本文を、中身を変えずに移す。`init_log` は `.init()` まで、`run` は `Config::from_env()` から `runtime.shutdown_background()` までを持つ。
- 関数を 2 つにするのは、`areka.exe` が、効かせなかった引数の warn を記録の用意の後・中継の開始の前に出すためである。
- `run` の前提: `init_log` を呼んである。結果: `Ok(())` で戻り、呼び手が `main` から戻ると終了コード 0。tokio を作れないときだけ `Err`。
- `areka-mcp-bridge.exe` の `main` は 2 つを順に呼ぶ。引数は今と同じく読まない。

#### ArekaBranch

**Contracts**: Service [x]

```rust
//! 中継の引数の見分けと、中継の起動。

/// 中継の起動と一緒に渡され、効かせなかった物。
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct BridgeRequest {
    /// 中継の引数に `=` で値が付いていた。
    value_ignored: bool,
    /// 起動オプションの名前（`=` より前・ASCII に直した綴り）。
    options: Vec<String>,
    /// 起動オプションの名前でない引数の数。
    values: usize,
}

/// 中継の引数が在れば Some。記録の用意より前に呼べる。
pub(crate) fn request() -> Option<BridgeRequest>;
/// `request` の中身（純粋）。`args[0]` は exe。
fn request_from(args: &[String]) -> Option<BridgeRequest>;
/// 中継を動かす。
pub(crate) fn run(request: &BridgeRequest) -> windows_core::Result<()>;
```

`main` の先頭（`use` の後の最初の文）:

```rust
// 中継は標準出力とファイルに記録を出さないので、panic の受け手と記録の用意より前に分かれる。
if let Some(request) = cli::bridge::request() {
    return cli::bridge::run(&request);
}
panic_report::install();
```

- **見分け方**: 引数を最初の `=` で分け、前の部分を `BridgeCommand::ARG` と `eq_ignore_ascii_case` で比べる。`parse.rs` の `read_name` が `--` の名前を読む決まりと同じである。UTF-8 でない引数は `to_string_lossy` で読む。短い形（`/mcp-bridge`・`-mcp-bridge`）は中継と見なさない。
- **どこに書いても中継になる**: `parse` は `-` で始まる引数を値として読まないので、`--option --mcp-bridge` のような並びでも決まりは食い違わない。
- **`=` の後ろが空**（`--mcp-bridge=`）は、`parse.rs` と同じく値なしとして扱い、記録しない。
- **記録**: `init_log` の後に、`value_ignored` なら 1 件、`options` か `values` が空でなければ 1 件の `warn!` を出す。文は ASCII、頭は `[bridge]` にする。名前は `str::escape_default` で ASCII に直す。値は中身を出さず数だけを出す。SSP の `--password` の値が Claude Desktop の記録に残らないようにするためである。`ParseNote::log` は文が日本語なので使わない。
- **失敗**: `exe::run()` の `io::Error` は、`windows_core::Error` への今ある変換（`windows-result` 0.101.0）で `main` の戻り値にする。変える前に `error!` を 1 件、標準エラーに残す。
- 分かれ道のほかに `main` の並びは変えない。

### 登録のページ

#### HelpPage

```rust
impl BridgeCommand {
    /// areka.exe を中継として起こす起動オプション。
    pub const ARG: &'static str = "--mcp-bridge";
}

pub(crate) enum BridgeView<'a> {
    /// areka.exe の隣の中継。引数は要らない。
    Path(&'a Path),
    /// 起動用の別名。中継の引数を付ける。
    Alias(&'a Path),
    /// 別名が見つからない（引数を付け、有効にする方法を足す）。
    AliasMissing(&'a Path),
}
```

| 場面 | `command` | `args` | 説明の exe の名前 | 案内 |
|---|---|---|---|---|
| MSIX 版・別名が在る | 別名 `areka.exe` の絶対パス | `["--mcp-bridge"]` | `areka.exe` | 無し |
| MSIX 版・別名が無い | 同上 | 同上 | `areka.exe` | 「アプリ実行エイリアス」で `areka.exe` を有効にする |
| zip 版 | 隣の `areka-mcp-bridge.exe` | 載せない | `areka-mcp-bridge.exe` | 無し |
| zip 版・場所が取れない | `areka-mcp-bridge.exe` | 載せない | `areka-mcp-bridge.exe` | 絶対パスに置き換える |

- `view()` は、別名が在るとき `Alias` を返す。`BridgeCommand` の形は変えない。`args` を足すのは `Alias` と `AliasMissing` のときだけで、`help.rs` が `ARG` を読んで組む。
- 説明と案内の exe の名前は、渡されたパスの `file_name` から取る。`None` のときは `BRIDGE_EXE_FILE_NAME`。`command` と同じ HTML の置き換えを通す。
- 並びは `command`・`args`・`env`。`env` の決まりは今のまま。
- `listen.rs` の `bridge_command` は、MSIX 版で `alias_path(local_app_data, "areka.exe")` を返す。関数の形は変えないので、`main_package_order_tests.rs` の今の試験は当たらない。
- 別名が無いときの `bridge_alias_missing` の warn は `dispatch.rs` に在り、直さない。
- zip 版のページの全文は変わらない。`help_snapshot_tests.rs` を直さずに通ることが、その証拠になる。

### MSIX

#### MsixManifest
- 2 つ目の `<Application Id="arekaMcpBridge" …>` を丸ごと消す。1 つ目の要素と、ほかの行は変えない。

#### MsixCheck

| 所 | 変えること |
|---|---|
| `$MSIX_EXCLUDE` | `x64` を `@('areka-shiori-host.arm64.exe', 'areka-mcp-bridge.exe')`、`arm64` を `@('areka-mcp-bridge.exe')` にする |
| F5 aliases | 期待値を `'areka.exe > areka.exe > areka.exe'` の 1 つにする |
| 新しい行 `F6 applications` | `//*[local-name()="Application"]` の全部の `@Executable` を読み、期待値を `areka.exe` の 1 つにする。`F6 visible apps` の前に置く |
| F6 visible apps | そのまま残す。ただ 1 つのアプリケーションが一覧に出ることを見る |

`package.ps1` は `$MSIX_EXCLUDE` を読んで写しから消し、`Test-MsixContent` は同じ表で余りと欠けを見る。このため `package.ps1` は直さない。期待した値と見つけた値の印字は、今の `Test-MsixManifest` の共通の文が行う。

`msix.selftest.ps1` の直し:

| 今の行 | 直し方 |
|---|---|
| 偽の zip（49〜56 行） | `areka-mcp-bridge.exe` を zip にだけ足す。それで通れば、外れることを確かめたことになる。`.msix` に入れた形は `M1 unexpected entry: areka-mcp-bridge.exe` になる例を、x64 と arm64 に足す |
| 88 行の偽の `.msix` の中身 | 中継の exe を外す |
| 311 行の表示名 | `areka` の 1 つ |
| 495・521〜528 行 | 中継の別名を使う例と、入れ替える例を消す |
| 530〜532 行 | 初めの 2 つは消す。`areka` を一覧から隠す例は残す |
| 540・546 行 | 中継の exe を外し、`AppListEntry` を手がかりにした置き換えを `Square44x44Logo` の属性の置き換えに変える |
| 552〜553 行 | F6 の否を、`areka` を一覧から隠す形で作り、期待する文を合わせる |

足す不合格の例（要件 4.6）。2 つ目のアプリケーションは、`</Applications>` の直前に差し込む。

| 例 | 期待する不合格 |
|---|---|
| 一覧に出て、別名も持つ 2 つ目（`areka.exe`） | `F5 aliases`・`F6 applications`・`F6 visible apps` |
| `AppListEntry="none"` で別名を持たない 2 つ目（`areka.exe`） | `F6 applications` |
| 別名が 2 つ | `F5 aliases` |
| 別名の登録が `areka-mcp-bridge.exe` を指す | `F5 aliases`・`F7 file missing` |
| アプリケーションが `areka-mcp-bridge.exe` を指す | `F5 aliases`・`F6 applications`・`F6 visible apps`・`F7 file missing` |

### 説明

| ファイル | 書くこと | 要件 |
|---|---|---|
| `book/src/claude-desktop.md` | 「中継」の説明を zip 版と Microsoft Store 版に分ける。Store 版の設定例（`command` と `args`）を JSON で足す。別名が切れているときに有効にする名前を `areka.exe` にする。つながらないときに確かめる exe の名前と `args` を、入れ方ごとに書く。Store 版で番号を変える人には、`args` と `env` の両方が載ることを書く | 6.1, 6.6 |
| `book/src/options.md` | 「効く起動オプション」の表の下に `--mcp-bridge` の小さい節を足す。Claude Desktop が使う物なので打つ必要は無いことを書く。表の数（11 個）は変えない。246 行の中継の名前に `areka.exe --mcp-bridge` を足す | 6.2, 6.6 |
| `book/src/usage.md` | 止める手順の「詳細」の後に、`areka.exe` が 2 行以上あるときの見分け方を足す。「プロセス」に移り、列の見出しを右クリックして「コマンド ライン」を出し、`--mcp-bridge` の付いていない行を選ぶ。付いた行を止めたときは、Claude Desktop を起動し直せばつなぎ直せることを、同じ手順の中に書く | 6.3, 6.4, 6.6 |
| `book/src/install.md` | zip の上げ直しと外す手順の注意に、`areka.exe` を中継に使っている人も同じく Claude Desktop を先に終わらせることを足す | 6.5, 6.6 |
| `dist/README.txt` | 起動オプションの一覧に 1 行。`--help` の行の前に置く。タスク マネージャーで `areka.exe` を終わらせる案内（33 行）に、2 行以上あるときはコマンド ラインに `--mcp-bridge` の付いていない行を選ぶことを足す | 6.7 |
| `doc/msix-packaging.md` | 177 行の別名を 1 つにする。「中継を確かめる」のコマンドを `areka.exe` と `--mcp-bridge` にする。WACK の表は、7.5 の結果で書き直す | 6.8 |
| `doc/settings-map.md` | 7.5 節の「親のプログラムから補助のプログラムへ値を渡すためのもの」とは別に、「Claude Desktop が付けるので、利用者が決めない」の行を足し、`--mcp-bridge` を載せる | 6.9 |
| `.kiro/steering/structure.md` | 中継の節の「本体からは 1 行も参照されない leaf の bin」・Modules・試験の並びと、MCP サーバーの節の依存の向き。`cli/` のファイルの並びと、引数を記録の用意の後に読むと書いた所（313 行） | 6.9 |
| `.kiro/steering/tech.md` | tokio の項で、`areka` も中継として起きたときは `areka-mcp-bridge` の `current_thread` を回すことと、試験だけの直接の依存 | 6.9 |
| `doc/ssp-mcp/bridge-diff-areka.md` | 根拠に挙げた試験と定数の置き場 | 6.9 |
| `.kiro/specs/msix-store-release/brief.md` | 残る WACK の指摘を、7.6 の結果で書き直す | 6.9 |
| `tools/perf/check-quiet.ps1` | 先頭の説明に、Claude Desktop が MSIX 版の中継を起こしていると名前が `areka` なので「静かでない」になること、使う前に Claude Desktop を終わらせることを書く。判定と版は変えない | 7.7 |

マニュアルの印は **【0.4.2 から】** で、付け方は `book/AUTHORING.md` 7 章に従う。タスク マネージャーの列の名前は、実機で見てから書く。「詳細」の「列の選択」で「コマンド ライン」にチェックを付けても列が出ない PC が在ったので、見分けには「プロセス」の列を使う。

`dist/README.txt` の同梱物の行（187 行）は zip と MSIX で共通なので、`areka-mcp-bridge.exe` を残す。x64 の MSIX に無い `areka-shiori-host.arm64.exe` も、今そう書いてある。

## Error Handling

| 場面 | 動き | 要件 |
|---|---|---|
| ほかの起動オプションと一緒 | 中継として続け、標準エラーに warn 1 件 | 1.6 |
| `=` で値が付いた | 値を使わず、標準エラーに warn 1 件 | 1.8 |
| areka が居ない・答えが壊れている・控えが壊れている | 今の中継の決まりのまま | 2.2, 3.1 |
| tokio を作れない | 標準エラーに error 1 件、0 でない終了コード。画面には出さない | 1.2 |
| 中継の panic | 既定の受け手が標準エラーに書く。ファイルは書かない | 1.4 |
| 標準出力が読まれない | 標準入力が閉じて 6 秒で見切り、終了コード 0 | 3.5 |

## Testing Strategy

### 単体の試験
- `bridge_tests.rs`: 引数なしと、ほかの起動オプションだけなら `None`（1.9）。`--MCP-Bridge`・`--mcp-bridge=1`・`--mcp-bridge=` の読み方（1.7・1.8）。`--help`・`--offline-dump` の前と後ろのどちらに書いても `Some`（1.6）。`--password=x` と日本語のフォルダを渡し、値の中身が残らず、名前が ASCII になること。
- `main_package_order_tests.rs`: `cli::bridge::request()` が 1 回だけ、`panic_report::install()` より前に在る（1.4）。
- `listen_tests.rs`: MSIX 版は別名 `areka.exe`、zip 版は隣の中継（5.1・5.3）。
- `help_tests.rs`・`bridge_command_tests.rs`: 別名のときの設定例の JSON の全体（既定の番号と、外の番号）、案内の文、説明の exe の名前（5.1・5.2・5.4〜5.6）。

### 建てた exe の試験
- **SharedExeCases**: `exe_test.rs` の試験を、そのまま `common/exe_cases.rs` へ移す。exe を起こす所だけを、呼び手の `fn bridge() -> Command`（`super::bridge()`）に替える。
  - `areka-mcp-bridge/tests/exe_test.rs` は `areka-mcp-bridge.exe` を渡す（3.8）。
  - `areka/tests/mcp_bridge_exe_test.rs` は `areka.exe` と `BridgeCommand::ARG` を渡し、`#[path = "../../areka-mcp-bridge/tests/common/exe_cases.rs"]` で同じファイルを読む（3.1〜3.5・2.2・2.5）。Cargo が exe のパスを渡すのは自分のクレートの試験だけなので、入口は 2 つ要る。
  - 1 本足す: 誰も待ち受けない番号で起こして `initialize` に組み込みの答えが返った後、`FakeServer::start_on` で偽の areka を起こし、同じプロセスの `tools/call` に答えが返る（2.4）。今の `run` は、入力を全部書いて exe の終わりまで待つので使えない。応答を 1 行読んでから次の行を書く補助を足す。
  - 1 本足す: `RUST_LOG=error` で起こすと、info の記録が標準エラーに出ない（3.3）。今の `run` は `RUST_LOG` を消すので、値を渡せる形にする。
  - 終わるまでの長さを見る試験（`exe_test.rs` の 505〜518 行）は、要求が偽の areka に届いてから標準入力を閉じる形に直す。測る長さに exe の起動が入ると、大きい `areka.exe` で不安定になるためである。同じファイルの 528 行の試験が、もうこの形を使っている。
- **`areka.exe` だけの試験**（`mcp_bridge_exe_test.rs`）: `--offline-dump x --Ghost あ --MCP-BRIDGE=1` で起こす。`AREKA_MCP_PORT=0` とし、`AREKA_USER_ROOT`・`LOCALAPPDATA`・`TEMP`・`TMP` は `target\` の下の空のフォルダの、まだ無い子を指す。`AREKA_PROFILE_DIR` は外す。
  - 標準出力は応答の行だけ、終了コード 0。
  - 標準エラーに ASCII の warn が 2 件。まだ無い `AREKA_USER_ROOT` のため控えなしで動く記録も 1 件あり、隣の `areka.exe`（自分）を見つけたことが分かる（3.4）。
  - 空のフォルダが空のまま（1.4）。
- どの試験も窓を出さず、机の本物の番号（9801〜9830）を使わないので、机は要らない。待つ長さは、今の `exe_test.rs` と同じ約 6 秒である。

### 道具の試験
- `pwsh -NoProfile -File <作業木>\tools\package.ps1 -SelfTest`（4.5・4.6）。`msix.selftest.ps1` は試しの表だけを持つので、単独で起こしても何も確かめない。
- `cargo test -p areka-mcp-bridge`・`-p areka-mcp`・`-p areka`・`-p log-capture-kit`・`cargo check --workspace --all-targets`。全体テストは `/kiro-complete` の 1 回だけ。

## 作業の順と実機の確かめ

```mermaid
graph TD
    S0[0 Record size before change] --> S1[1 BridgeExe and ArekaBranch with tests]
    S1 --> S2[2 Measure 7.1 alias stdio]
    S2 --> S3[3 Measure 7.2 time memory size]
    S3 --> Gate{within the line}
    Gate -->|no| Ask[Stop and ask developer]
    Gate -->|yes| S4[4 HelpPage and MSIX and check]
    S4 --> S5[5 Documents except WACK]
    S5 --> S6[6 Real machine 7.4 and WACK 7.5]
    S6 --> S7[7 WACK table and steering]
```

### 0. 変える前の大きさ
実装を始める前に `cargo build --locked --release -p areka -p areka-mcp-bridge` で建て、2 つの exe の大きさを `real-machine.md` に書く。後で同じコマンドで建てて比べる（7.2）。

### 2. 別名の標準入出力（7.1）
- 1 の後、マニフェストを変える前の作業木から `tools/package.ps1 -Arch x64 -Msix` で包み、`msix-local.ps1` の `sign` と `install` で入れる。今のマニフェストにも別名 `areka.exe` が在る。
- 2026-12-27 の時点で、この PC に手元用のパッケージも、信頼した証明書も無い。証明書を信頼に足す `certutil` は、**開発者が管理者の窓で 1 回打つ**。
- `measure.ps1 -Mode alias` が、`doc/msix-packaging.md` の「中継を確かめる」と同じ形で別名を起こし、`initialize` を 1 行渡して閉じる。標準出力が応答の 1 行だけ、終了コード 0、標準エラーの `package_run` が `msix` なら合格。数秒で終わる。
- 不合格なら、3 以降へ進まず設計を直す（7.3）。

### 3. 比べ（7.2）
- 相手は `target\release\` の 2 つの exe。同じフォルダ・同じ環境変数で起こす。窓の作りの exe を `ProcessStartInfo` で標準入出力をつないで起こす。
- `measure.ps1 -Mode compare` は、2 つを交互に 8 回ずつ起こす。1 回は、起こす → `initialize` と `tools/list` を書く → 最初の応答の行が届くまでの時間を測る → 2 つ目の応答の後に 2 秒待つ → `PrivateMemorySize64` と `WorkingSet64` を読む → 標準入力を閉じて終わりを待つ。1 回が約 3 秒なので、全部で約 50 秒になる。
- 番号は、先に束ねたまま待ち受けないソケットで押さえた番号 1 つにする。接続の待ちは 1 回 300 ミリ秒で切れ、2 つとも同じ長さになる。`AREKA_PROFILE_DIR` は `target\` の下の空のフォルダにする。
- 初回は、ウイルス対策の検査とディスクの読み込みが入るので、初回の値と、残り 7 回の中央値を分けて書く。
- **線**: 中央値の差で判定する。最初の応答が 1 秒以上遅いか、`PrivateMemorySize64` と `WorkingSet64` の**どちらか**が 30 MB 以上多ければ、4 へ進まず開発者に示す（7.3）。

### 6. 残りの実機（7.4〜7.6）

| 確かめること | やり方 |
|---|---|
| パッケージの入れ替え | 4 の後に包み直し、`install` で入れる。2 の物は外れる |
| スタートメニューの項目が 1 つ | `Get-StartApps` |
| 登録のページ | 動いている areka のページを取り、`command`・`args` を見る。「アプリ実行エイリアス」で `areka.exe` を切り、案内が出ることを見て、戻す |
| Claude Desktop からの起動とツール | ページの設定例を写し、**Claude Desktop の起動し直しは開発者に頼む**。元の設定ファイルは写しを取り、終わったら戻す |
| 中継の間の areka の起動と終了 | 中継が居る間に areka を起動し、「すべて終了」で終わらせ、もう一度起動する。前回と同じゴーストが出て、中継が動き続ける（2.1・2.3） |
| 控えの場所 | `LocalState\profile\areka\mcp-bridge\` にファイルが在る |
| 標準入出力なし（3.6） | リリース版の `areka.exe` を `Start-Process -PassThru -ArgumentList '--mcp-bridge'` で起こし、窓を出さず終了コード 0 で終わる |
| WACK | `doc/msix-packaging.md` 6 章のとおり、**開発者が管理者の窓で**回す（約 1 分半）。排他テストの机を取る。`PASS` でない項目を 2026-12-25 の 3 項目（「アプリケーション数」・「ブロック済みの実行可能ファイル」・「DPIAwarenessValidation」）と比べて書く |

- 画面を出す確かめは排他テストの机を取り、終わったら手元用のパッケージと証明書を片付ける。
- 「アプリケーション数」が `PASS` にならなければ、この spec は終わらない。ほかの項目は、結果を書けばよい。
- 中継の exe が変わるので、`tech.md` の決まりどおり、最後に `tools/mcp-bridge-install.ps1` で開発者の机の中継を置き直す。

### 着地の知らせ（LandingNotice・要件 8）
`/kiro-complete` でマージした後、同じ担当がセッション「areka MSIX化・ストア公開・リリース自動化」へ伝言を送る。中身は、着地したコミット・areka の版・WACK の「アプリケーション数」の結果。見つからないか送れなければ、同じ 3 つを開発者に知らせる。共通の手順（`kiro-complete`）は直さず、`tasks.md` の末尾に書いて残す。下書きの試しの結果は待たない。

## Security Considerations
- 中継は今と同じく `127.0.0.1` にだけつなぐ。新しい待ち受けは無い。
- 効かせなかった引数の値は記録に出さない。

## Performance & Scalability
- `areka.exe` は `d2d1`・`d3d11`・`dwrite` などを起動のときに読み込むので、中継として起こしても `areka-mcp-bridge.exe` より重い見込みである。どれだけ重いかは 3 で測る。線を超えたときの手は、遅延読み込みか、小さい入口のアプリ（要件の決めの 7）で、開発者と決める。

## 設計の議論で決めたこと

| 番号 | 議題 | 決めたこと | 違う答えで変わること |
|---|---|---|---|
| 1 | `.kiro/steering/tech.md` と `doc/ssp-mcp/bridge-diff-areka.md` も直すか | 両方直し、要件 6.9 の並びに足す。tech.md は、「`crates/areka` へは出ない」の 1 文が事実でなくなるため | 直さなければ、文書に誤りが残る |
| 2 | `areka` の試験に `tokio` と `serde_json` を直の依存として足すか | 足す。2 つの exe を同じ試験で回せて、要件 3 の「今の中継と同じ」を丸ごと確かめられる | 足さなければ、偽の areka を使わない少ない項目だけになり、つながる場面は実機の 7.4 でしか見ない |
| 3 | 効かせなかった引数を、どこまで記録するか | 起動オプションの名前と、値の数だけ | 値も出すと、書き間違いに気付きやすい代わりに、`--password` などの値が Claude Desktop の記録に残る |
| 4 | 要件 7.3 の「待っている間のメモリ」を、どの値で見るか | `PrivateMemorySize64` と `WorkingSet64` のどちらかが 30 MB 以上多ければ、超えたとする | 前者だけにすると、共有の DLL の分を数えない |
