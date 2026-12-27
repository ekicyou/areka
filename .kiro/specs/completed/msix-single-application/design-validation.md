# 設計検証: msix-single-application

- 検証した日: 2026-12-27
- 対象: `design.md`（`requirements.md`・`research.md`・steering と、変える予定のファイルのコードに照らした。ソースは `ec1a00534`）
- やり方: ファイルを読んだだけで、ビルド・試験・実機の測りはしていない
- 判定: **GO**（致命的な問題は 0 件。小さな指摘 8 件）

## まとめ

設計が引いた名前・行の位置・公開の範囲・依存の向きは、今のコードと合っている。中継の外側を `areka-mcp-bridge` のライブラリへ移し、`main` の先頭で分かれる形で、要件 1〜5 を満たせる。別名の標準入出力と、増えるメモリ・起動の長さはまだ測っていないが、設計はマニフェストと説明を直す前に測り、線を超えたら止まる順にしている。

## 致命的な問題

無い。

## 小さな指摘

どれも骨組みを変えない。1〜3 は `design.md` に書き足し、4〜8 はタスクに入れれば足りる。

1. **古くなる文書が 1 つ、直すファイルの表に無い**: `doc/ssp-mcp/bridge-diff-areka.md` は、固定しているテストの場所として `tests/exe_test.rs` を 10 行（39・41・42・52・75・79・80・95・103・109）で挙げ、95 行では既定の絞りを「`main.rs` の `DEFAULT_FILTER`」と書く。テストの本体は `tests/common/exe_cases.rs` へ、`DEFAULT_FILTER` は `src/exe.rs` へ移る。109 行の補足に移った先を 1 文足し、95 行の `main.rs` を直す。要件 6.9 の並びには無いので、`tech.md` と同じ扱い（「決めきれない点」の 1）にする。
2. **要件 2.4 の試験は、今の `run` では書けない**: 設計は「exe を起こす所だけを替え、1 本足す」と書く。だが `run`（`exe_test.rs` 49〜116 行）は、入力を全部書いてから `before_close` を呼び、標準出力は exe が終わってから返す。「1 つ目の答えが届いてから偽の areka を起こし、2 つ目の要求を書く」には、答えを 1 行ずつ読みながら書く補助が別に要る。偽の areka の側は、`nobody()` と `FakeServer::start_on` がそのまま使える。
3. **`areka.exe` で回すと、時間の上限に当たりうる試験がある**: `a_reply_coming_more_than_5s_after_stdin_closed_is_dropped_and_the_exit_code_is_0`（505 行）は、標準入力を閉じてから終わるまでが 5〜12 秒であることを見る（518 行）。入力は 1 行だけなので、exe が起き切る前に閉じられ、exe の起動の時間もこの 12 秒に入る。開発ビルドの `areka.exe` は約 70 MB で、中継の exe（約 9 MB）より起動が遅い見込みである。全体テストの負荷の中で赤になるのを防ぐため、次の試験（528 行）と同じく、要求が偽の areka に届くのを待ってから閉じる。そうすれば、起動の時間が入らない。
4. **`dist/README.txt` の 33 行**: 「反応しなくなったとき」の手順は、「詳細」の `areka.exe` を選んで止めるよう書いている。Store 版の中継が動いていると `areka.exe` が 2 行になる。要件 6.3 はマニュアルだけを挙げるが、同じ迷いが README にも残る。「`areka.exe` が 2 行以上あるときはマニュアルを見る」の 1 文を足すとよい。
5. **`.kiro/steering/structure.md` の 313 行**: `cli/` のファイルを並べ、「`fn main()` が記録の初期化の後に 1 回だけ読み」と書いている。`bridge.rs` は並びに無く、記録の初期化より前に引数を見る。設計が挙げた 2 つの節（中継・MCP サーバー）に、この行も加える。
6. **事実でなくなるコメント**: `crates/areka/Cargo.toml` の 28 行（「rmcp・tokio・hyper は areka-mcp 側に閉じる」）、`crates/areka/src/main.rs` の冒頭の並び（7 行の「ログ初期化」より前に分かれ道が入る）、`crates/areka-mcp-bridge/tests/common/fake_server.rs` の冒頭（読み手に `tests/exe_test.rs` を挙げる）。変更のついでに合わせる。
7. **診断の example に残る別名**: `crates/areka-user-data/examples/package_facts.rs` の 53 行は、別名 `areka-mcp-bridge.exe` も調べる。着地の後の MSIX では、いつも「無い」と出る。並びから外すか、外れたことの確かめに使うと決める。
8. **`RUST_LOG` の効き方の試験が無い**: 要件の対応表は 3.3 を SharedExeCases で確かめるとするが、今の試験は `RUST_LOG` を外して既定の絞りだけを見る（63 行）。2 つの exe が同じ `init_log` を呼ぶので動きは揃う。対応表に「`RUST_LOG` は同じ関数を呼ぶことで揃える」と書くか、`RUST_LOG=error` で情報の行が出ない 1 本を足す。

## 良い点

1. **違いが生まれる場所を 1 か所に絞っている**。2 つの exe が同じ `init_log` と `run` を呼び、同じ試験の本体を回す。「今の中継と同じ動き」（要件 3）を、写しでなく同じコードと同じ試験で示せる。`main` の先頭で分かれるので、窓・印・待ち受け・記録のファイルのどれにも届かない。
2. **引き返せるうちに測る順になっている**。別名の標準入出力、続いてメモリと起動の長さを、マニフェスト・設定例・説明より先に確かめる。線を超えたら止まって相談する、と書いてある。

## コードで確かめたこと

| 設計の記述 | 結果 |
|---|---|
| `main.rs` の `DEFAULT_FILTER`・`EXIT_WAIT`・`Stdin`・`serve` と本文を移せる | 合う。使う型は、どれもクレートの `[dependencies]` に在る |
| `areka` → `areka-mcp-bridge` で輪ができない | 合う。中継の依存は `areka-mcp` と `areka-user-data` で、本体に戻らない |
| `areka.exe` で起きても控えの場所が同じ | 合う。`Config::from_env` は `current_exe` のフォルダに `areka.exe` が在るかを見る |
| `io::Error` を `windows_core::Error` にできる | 合う。`windows-result` 0.101.0 の `error.rs` 161 行 |
| `BridgeCommand` は `lib.rs` を触らずに外から読める | 合う。`pub use bridge_command::BridgeCommand` が在る |
| `dispatch.rs` を直さなくてよい | 合う。見るのは `AliasMissing` だけで、`BridgeView` に形を足しても当たらない |
| zip 版のページが変わらない | 合う。`help_snapshot_tests.rs` は `Path` と `None` だけを使う |
| `main` の並びの試験が壊れない | 合う。`main_package_order_tests.rs`・`readonly_body_tests.rs`・`main_winapp_log_tests.rs` が数える字に、分かれ道は当たらない |
| `#[path]` で隣のクレートの試験の本体を読める | 合う見込み。`#[path]` で読んだファイルの中の `#[path = "fake_server.rs"]` は、同じ `tests/common/` から解ける |
| 新しい試験が使う依存 | 合う。足りないのは `tokio` と `serde_json` だけで、`temp-path-kit` と `areka-mcp` は `areka` にもう在る |
| `areka.exe` だけの試験の warn が 2 件 | 合う見込み。控えなしの記録・置き場の記録・箱の見立ては、この場面では全部 info |
| `package.ps1` を直さなくてよい | 合う。729 行が `$MSIX_EXCLUDE` を読んで消し、`Test-MsixContent` も同じ表を読む |
| 今の F5・F6 は、隠した 2 つ目を見逃す | 合う。足す行は全部の `Application` を読むので見つかる |
| 不合格の例ごとの期待（F5・F6・F7 の組） | 合う。F2 の表示名は 1 つ目の `Application` だけを読むので、2 つ目を足しても混ざらない |
| `msix.selftest.ps1` の行の位置 | 合う（49〜56・88・311・495・521〜532・540・546・552〜553） |
| ファイルの長さの見張り | 当たらない。`main.rs` は 743 行、`exe_test.rs` は 653 行 |
| 文字コードの見張り（`tools/encoding-check.ps1`） | `verification/measure.ps1` は対象のフォルダの外。`tools/perf/check-quiet.ps1` に足すのはコメントなので、規則 A に当たらない |
| `log-capture-kit` のほかの見張り・`crate-survey` の許す値 | 当たらない。新しい依存も、標準エラーへの記録の用意も、見張る形に無い |
| C52 のほかの 5 本との重なり | ソースの重なりは無い。設計は `dispatch.rs` と `parse.rs` を触らないので、表に挙げた範囲より狭い |

`areka-mcp-bridge.exe` の名前は、`.kiro/specs/` を除くリポジトリの全体で探した。古くなるのに設計に無い所は、上の指摘 1・7 である。`book/src/trouble.md` の 38 行と `doc/settings-map.md` の 655 行は、今の文のまま正しい。

## 判定

**GO**。今の構成と食い違う所は無く、要件は全部どれかの部品に割り当てられ、残る不確かさは実装の始めの測りで分かる。

次は、設計の議論（`/kiro-design-discussion`）で、設計の「決めきれない点」3 つと、上の指摘を扱う。

## 見ていないこと

- 実機でしか分からないこと（別名の標準入出力・メモリ・WACK の結果）と、依存を足した後にビルドが通ること。
- タスク マネージャーの列の名前。設計も、実機で見てから書くとしている。
