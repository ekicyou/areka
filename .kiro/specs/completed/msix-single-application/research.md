# ギャップ分析: msix-single-application

> 2026-12-27。対象は `d46f493ac` のソース。ソース・文書・以前の spec の記録を読んで調べた。ビルド・試験・実機の測りはしていない。
> 例外は 2 つで、作業木に残っていた開発ビルドの exe の取り込み表を読み、`cargo tree` で依存を比べた。

## 1. 要約

- **中継の中身はもう部品になっている**。`crates/areka-mcp-bridge/src/lib.rs` が `config`・`service` などを公開している。足りないのは、`main.rs` にある外側（記録の用意・標準入力の見張り・6 秒の見切り）を呼べる関数と、`areka.exe` の分かれ道である。
- **外から足すクレートは 0 個**。`areka-mcp-bridge` の依存 109 個（リポジトリの中のクレートを含む）は、全部 `areka` の依存の木にもう入っている。
- **分かれ道は `main` の 1 行目に要る**。1 行目の `panic_report::install()` は、panic のときに `%TEMP%` へファイルを書く。次の `log_history::init()` は、記録を標準出力へ出す。どちらも要件 1.4・3.2・3.3 に合わない。
- **マニフェストの検査は、期待値を減らすだけでは足りない**。今の F5 と F6 では、一覧に出さず別名も持たない 2 つ目のアプリケーションを見つけられない（3.4 節）。
- **メモリと起動の長さは、分かれ道を早くしても今の中継と同じにはならない**。`areka.exe` は描画の DLL を起動のときに読み込む（3.2 節）。大きさは測らないと分からない。

規模は **M**、危険は **低〜中**（6 節）。

## 2. 要件と今のコードの対応

印: **有**＝今の部品で足りる。**無**＝作る。**約**＝今のコードが縛りになる。**測**＝実機で測るまで分からない。

| 要件 | 今ある物 | 差 |
|---|---|---|
| 1.1 | `areka-mcp-bridge/src/main.rs:54-88`（外側）・`service::run` | **無**: 外側を呼べる関数・`areka` から `areka-mcp-bridge` への依存・`main` の分かれ道 |
| 1.2・1.3・1.5 | `areka/src/main.rs:118-` の並び | **約**: `main` の頭で戻れば全部満たす |
| 1.4 | `panic_report.rs:15`・`log_history::init()` | **約**: この 2 つより前で分ける |
| 1.6〜1.8 | `cli/parse.rs`。名前は大小を区別しない（`:184`）。値を使わない印 `ValueIgnored` がある | **無**: 中継の引数の行と、効かせなかった指定の記録。記録の文字は 3.3 節 |
| 1.9 | `parse_tests.rs` ほか 5 本 | **有**: 今の試験がそのまま見張る |
| 2.1〜2.4 | 中継と areka は番号だけで話す | **有**: 分かれ道が早ければ、印にも番号にも触らない |
| 2.5 | `cache.rs` の書き方・`cache_tests.rs` | **有**: 今の中継を 2 つ起こすのと同じ |
| 3.1〜3.5 | 中継の部品と外側 | **有**: 同じ関数を呼べば同じになる。控えの場所は 3.2 節 |
| 3.6 | リリース版は窓の作り（`main.rs:1`） | **測**: 開発ビルドは端末の作りなので、自動テストでは確かめられない |
| 3.7・3.8 | `tools/package.ps1:203,411,419,436,439,662` | **有**: 直さない |
| 3.9 | 見本は `areka-mcp-bridge/tests/exe_test.rs` と `areka/tests/offline_dump_exe_test/` | **無**: `areka.exe` を起こす試験（3.5 節） |
| 4.1・4.2・4.7 | `dist/msix/AppxManifest.template.xml:32-40` | **無**: 9 行を消す |
| 4.3 | 別名からの `--help` と `--install <相対パス>` は効いた（`msix-app-identity` の `real-machine.md` の M14 と「そのほか」） | **測**: 引数が届くことは分かっている。標準入出力は未確認 |
| 4.4 | `$MSIX_EXCLUDE`（`tools/msix-common.ps1:150`） | **有**: 残すなら直さない |
| 4.5・4.6 | `Test-MsixManifest` の F5・F6 と `tools/msix.selftest.ps1` | **無**: 期待値と、足りない判定（3.4 節） |
| 5.1〜5.6 | `areka-mcp/src/{bridge_command,help,dispatch}.rs`・`cli/listen.rs:125` | **無**: `args`、別名の exe の名前、案内の文 |
| 6.1〜6.8 | 4.3 節の表 | **無**: 文だけ |
| 7.7 | `tools/perf/check-quiet.ps1` | **約**: 取り違えるのはこの 1 本だけ（4.4 節） |

## 3. 調べて分かったこと

### 3.1 `areka.exe` の起動の並び

`main` は次の順に進む（`crates/areka/src/main.rs:118-`）。

1. `panic_report::install()`: panic のときに `%TEMP%\areka-panic-….txt` を書く受け手を据える。
2. `log_history::init()`: 記録の出口を据える。標準出力の層を含む。2 度目はパニックするので、中継の `tracing_subscriber::fmt().init()` と両方は呼べない。
3. `package::run()`: MSIX 版かを判定し、記録する。
4. `cli::read()`: 引数を読み、記録を出す。`--help` と `--offline-dump` はここで戻る。
5. 置き場の確かめ・ログのファイル・MCP の待ち受け・COM と DPI の用意（`WinApp`）・窓。

`main` より前とプロセス全体に効く物は次のとおり。中継の動きを変える物は見つからなかった。

| 物 | 中身 | 中継への影響 |
|---|---|---|
| マニフェスト `areka.manifest` | 標準の部品（comctl32）の版 6 の申告だけ。DPI の申告は無い | 無い。DPI の設定は `WinApp` を作るときなので、中継では走らない |
| メモリの確保の差し替え | 試験のときだけ（`main.rs:25-27`） | 無い |
| `main` より前に走る自前のコード | 無い（`ctor`・`link_section` は 0 件） | 無い |
| 窓の作り | リリース版は 2 つの exe とも窓の作り | 今の中継と同じ |

### 3.2 `areka.exe` で起こしたときに今の中継と違う所

**控えの場所**: 中継は `current_exe` のフォルダに `areka.exe` が在るかを見る（`areka-mcp-bridge/src/config.rs:61-70`）。`areka.exe` で起きれば自分が見つかるので、同じフォルダの `areka-mcp-bridge.exe` と同じ場所になる。

例外が 1 つある。`areka.exe` を指すシンボリックリンクから起こすと、場所がずれる。areka はリンクの先を辿り（`exe_location`）、中継は辿らないからである。winget は今の入れ方ではリンクを作らない（`areka-P0-winget-manifest-submission` の `winget-local-check.md`）。利用者が自分で作ったリンクだけが当たる。

**読み込む DLL**: 開発ビルドの取り込み表を読んだ。遅らせて読み込む DLL は、どちらも 0 個だった。

| exe | 起動のときに読み込む主な DLL |
|---|---|
| `areka-mcp-bridge.exe` | kernel32・ntdll・ws2_32・C のランタイム |
| `areka.exe` | 上に加えて user32・gdi32・d2d1・d3d11・dwrite・dwmapi・comctl32・comdlg32・ole32・shell32・winhttp・coremessaging ほか |

中継として起こしても、この差は残る。減らす手は遅延読み込みだが、本体の起動にも効くので、測ってから考える。

**ファイルの大きさ**: 増えるのは中継のクレート自身のコードと、`rmcp` のクライアント側の機能の分である。`rmcp`・`tokio`・`hyper`・記録の部品は `areka.exe` にもう入っているので、中継の exe の大きさ（約 3.4 MB）がそのまま足されるわけではない。

### 3.3 記録の文字の決まり

中継の記録は ASCII だけで書く決まりがある（`structure.md` の User Data Crate の節・`config.rs:159`）。`cli/parse.rs` の `ParseNote::log` の文は日本語である。要件 1.6・1.8 の warn に `ParseNote::log` をそのまま使うと、この決まりが崩れる。中継の側に ASCII の文を 1 つ持つ必要がある。

### 3.4 マニフェストの検査の穴

- F5 は、別名ごとに「入っているアプリケーション > 登録 > 別名」を読む。別名の無いアプリケーションは出てこない。
- F6 は、`AppListEntry="none"` の無いアプリケーションだけを読む。

このため、`AppListEntry="none"` を付けて別名を持たない 2 つ目のアプリケーションは、F5 も F6 も通る。要件 4.5 には、全部の `Application` の `Executable` を読む判定が要る。F6 の読む式から条件を外すか、行を 1 つ足す。

自動テストで直す所は `tools/msix.selftest.ps1` の次の行である。

| 行 | 今の形 |
|---|---|
| 311 | 表示名が 2 つ |
| 495・521〜528 | 中継の別名を材料にした不合格の例。2 つを入れ替える例は作れなくなる |
| 530〜532・546 | `AppListEntry="none"` を材料にした例 |
| 540 | マニフェストが指すファイルに中継の exe を含む |
| 552〜553 | 不合格をまとめて出す例 |

逆に、アプリケーションが 2 つの形、別名が 2 つの形を不合格にする例を足す（要件 4.6）。

### 3.5 自動テスト

- `areka.exe` を起こす試験は `crates/areka/tests/` に置く。Cargo が exe のパスを渡すのは、自分のクレートの試験だけである。
- `areka-mcp-bridge/tests/exe_test.rs`（653 行）と同じ項目を `areka.exe` でも確かめるには、偽の受け口 `areka-mcp-bridge/tests/common/fake_server.rs` が要る。`#[path]` で読む形なら公開の口は増えない。`AREKA_MCP_PORT=0` の応答と、番号を束ねない応答だけなら、偽の受け口も要らない。
- `offline_dump_exe_test/common/mod.rs` の `areka_command` は、置き場と一時フォルダを `target\` の下へ向ける形の見本になる。標準入力を渡す口は無い。
- 今の形を固定している試験:

| 試験 | 固定している物 | 当たるか |
|---|---|---|
| `areka/src/main_package_order_tests.rs:9-23` | `main` の並び 4 つと、それぞれ 1 回だけの呼び出し | 当たらない。分かれ道は前に入る |
| 同 `:33-49` | `cli::listen::bridge_command(package::is_msix(),` という本文 | 呼び方を変えなければ当たらない |
| `areka/src/cli/listen_tests.rs:155-181` | MSIX 版は中継の別名、zip 版は隣の exe | MSIX 版の期待値を直す |
| `areka-mcp/src/help_tests.rs`・`help_snapshot_tests.rs`・`bridge_command_tests.rs`・`server_gate_help_tests.rs` | 設定例の JSON の全体と、別名が無いときの文 | 型か関数の形を変えた分だけ直す。zip 版のページの写しは変わらない |
| `areka-mcp/tests/shared_consts_test.rs:12` | 中継の exe の名前 | 当たらない |
| `areka-session/src/package_tests.rs:43` | 別名のパスの組み立て | 当たらない |

### 3.6 WACK

2026-12-25 の結果は `completed/msix-package-build/research.md` の 11.6 にある。24 項目のうち `PASS` でないのは 3 つだった。

- 「アプリケーション数」は `FAIL`。文は「マニフェストに定義された複数のアプリケーション」なので、マニフェストを 1 つにすれば消える見込みがある。
- 「ブロック済みの実行可能ファイル」は `FAIL`。`areka.exe` と `pasta.dll` などが理由で、この spec では消えない。
- 「DPIAwarenessValidation」は `WARNING`。文は 2 つある。「バイナリ areka-mcp-bridge.exe を処理できませんでした」と「アプリ … は DPI 対応ではありません」である。

DPI の警告が中継の exe を外せば消えるかは、**分からない**。11.6 も「処理できなかった理由は、報告書からは分からない」と書いている。2 つ目の文はパッケージについての物で、`areka.exe` のマニフェストには DPI の申告が無い。検査がマニフェストに登録した exe だけを見るなら、ファイルを残しても登録を外すだけで 1 つ目の文は消える。WACK を 1 回掛ければ分かる。

全体の結果は、この spec の後も `PASS` にならない見込みである。要件 7.5 は「アプリケーション数」だけを見るので、そのまま使える。

## 4. 触る場所

### 4.1 Rust

- `crates/areka-mcp-bridge/src/main.rs`（106 行）・`lib.rs`・外側を移す新しいファイル
- `crates/areka/Cargo.toml`・`Cargo.lock`（`areka` の依存の 1 行）
- `crates/areka/src/main.rs`（743 行。上限は 1,000 行）・`cli/`
- `crates/areka-mcp/src/{bridge_command,help}.rs`。`dispatch.rs` の warn は別名のパスを出すだけなので、文を変えなければ触らない
- `crates/areka/src/cli/listen.rs`

`THIRD-PARTY-NOTICES.md` は変わらない見込み。`crates/crate-survey/limits.toml` の 5 件には当たらない。

### 4.2 MSIX

- `dist/msix/AppxManifest.template.xml`・`tools/msix-common.ps1`（F5・F6）・`tools/msix.selftest.ps1`

`.github/` と `dist/winget/` に `areka-mcp-bridge` の名前は無い。`tools/package.ps1` は、zip の側だけがこの名前を使うので、直さない。`tools/mcp-bridge-install.ps1` は開発者の机へ中継の exe を置く道具で、exe を残す限り直さない。

### 4.3 文書

| ファイル | 直す所 |
|---|---|
| `book/src/claude-desktop.md` | 18 行（中継の説明）・51 行（別名）・227 行と 229 行（つながらないとき） |
| `book/src/options.md` | 中継の引数・246 行 |
| `book/src/usage.md` | 85〜92 行。「`areka.exe` の行を選ぶ」手順 |
| `book/src/install.md` | 87 行・108 行 |
| `book/src/trouble.md` | 38 行 |
| `dist/README.txt` | 70 行台の起動オプションの一覧 |
| `doc/msix-packaging.md` | 177 行（2 つのコマンド）・232〜256 行（中継を確かめる）・369〜373 行（WACK の表） |

要件の In scope に**入っていない**が、着地すると古くなる文書がある。

- `doc/settings-map.md` の 7.5 節。「`dist/README.txt` に載っている起動オプションをすべて引いた」と書き、載せない理由の表を持つ。要件 6.7 で README に 1 行足すと、この表にも行が要る。
- `.kiro/steering/structure.md` の MCP Bridge Crate と MCP Server Crate の節（依存の向き）。
- `.kiro/specs/msix-store-release/brief.md` の 89 行（着地の後に残る WACK の指摘）。

### 4.4 `areka` という名前のプロセスを探す所

| 場所 | 探し方 | 取り違えるか |
|---|---|---|
| `tools/perf/check-quiet.ps1:131,310` | 名前が `areka` のプロセスが在るだけで「静かでない」とする | **取り違える**。測る areka の pid だけは除く |
| `tools/perf/goals/{draw-load-parity,idle-cpu-load}.toml:98,116` | 上の道具へ渡す名前の並び | 上と同じ |
| `tools/perf/heap-trace.ps1:396` | 名前・exe の場所・起動の時刻 | 走りの間に同じ exe を中継として起こしたときだけ |
| `tools/perf/heap-trace-broker.ps1:46` | 渡された pid の名前を確かめる | しない |
| `tools/perf/invoke-perf-run*.ps1` | 起こした pid を追う | しない |
| `tools/msix-local.ps1:297` | パッケージのフォルダの exe | しない。中継が居れば `install` と `remove` が止まるのは、今の中継と同じ |
| `doc/msix-packaging.md:221` | `Get-Process areka` でパスを見る | 中継の行も出る。MSIX 版かを見るだけなので、結論は変わらない |
| `crates/real-run-kit` | 起こした pid | しない |

`check-quiet.ps1` が困る場面は少ない。開発者の机は、中継を `AREKA_MCP_HOME` に置いた `areka-mcp-bridge.exe` から起こす（`tech.md` 174 行）。この名前は見張る並びに無い。当たるのは、机の Claude Desktop に MSIX 版の設定を登録している間だけである。

## 5. 実装の案

### 5.1 中継の外側

| 案 | 中身 | 良い点 | 困る点 |
|---|---|---|---|
| **A. ライブラリへ移す** | `areka-mcp-bridge` に公開の関数を 1 つ足し、2 つの exe が呼ぶ | 動きの違いが生まれない。`exe_test.rs` が今の形のまま見張る | ライブラリが記録の出口を据える（呼び手は 2 つの `main` だけ） |
| B. `areka` に写す | 外側の約 60 行を `areka` に書く | 中継のクレートを触らない | 同じ処理が 2 か所になり、片方だけ直す間違いが起きる |
| C. 新しいクレート | 外側だけのクレートを作る | 境界がはっきりする | 呼び手が 2 つの関数 1 つに、クレートが 1 つ増える |

A がいちばん少ない変更で要件 3 を満たす。

### 5.2 引数の見分け方

| 案 | 中身 | 良い点 | 困る点 |
|---|---|---|---|
| **P. 先に見るだけの関数** | `main` の 1 行目で、中継の引数が在るかだけを見る | ふつうの起動の並びが変わらない（要件 1.9） | 大小の無視と `=` の扱いを、`parse.rs` と別に書く。「効かせなかった指定」は、残りの引数をそのまま並べる形になる |
| Q. 表に足し、読む段を前へ移す | `parse` は記録を出さない純粋な関数なので、`main` の頭で読み、記録は後で出す | 名前の表が 1 つで済む。`ValueIgnored` などを使い回せる | `cli::read` を「読む」と「記録する」に分ける。ふつうの起動の並びも動く |
| R. P と Q の間 | 見分けは P。名前の読み方だけ `parse.rs` の関数を使う | 並びが変わらず、名前の読み方も 1 つ | `parse.rs` の中の関数を 1 つ見せる |

どの案でも、値を取る起動オプションの直後に書いた `--mcp-bridge` は値にならない。`parse` は `-` で始まる引数を値として読まないからである。だから「どこに書いても中継を優先する」は、3 案とも同じ結果になる。

### 5.3 設定例の `args`

- **案 1**: `BridgeCommand::Alias` のときだけ、`help.rs` が `args` を足す。引数の名前は `areka-mcp` の定数に置き、`areka` の分かれ道も同じ定数を読む。型は変わらない。
- **案 2**: `BridgeCommand` に引数の並びを持たせる。zip 版の設定例を後で変えるときも型が使えるが、今は使い道が 1 つしかない。

どちらでも、exe の名前を書いている 3 か所（`help.rs:43,52,103`）を、`command` と同じ名前に合わせる。`None`（場所が取れない zip 版）は今のままである。

## 6. 規模と危険

- **規模 M**: Rust の変更は小さい。マニフェストの検査とその試し、文書 7 本、実機の確かめと WACK が仕事の多くを占める。`brief.md` の 8〜14 タスクと合う。
- **危険 低〜中**: 仕組みは今ある物の組み合わせである。残る不確かさは、別名の `areka.exe` の標準入出力と、増えるメモリの大きさの 2 つで、どちらも要件 7 が最初に測る。

## 7. 未決の点（要件の【仮 n】）ごとの費用と材料

| 番号 | 仮の答えの費用 | ほかの答えの費用 | 材料が示す側 |
|---|---|---|---|
| 1 引数の名前 | 定数 1 つ | 同じ | 仮の答えに差し支えは無い。`parse.rs` の表に同じ名前は無く、`dump-` の決まりにも当たらない。`-m` は `--ukagaka-link` の短い形なので、短い形を作らない決めとも合う |
| 2 一緒に渡されたとき | 記録の文 1 つ | エラーで終える形は、終了コードと文の決めが増える | 仮の答え。分かれ道が一番前に在る形と合う |
| 3 zip 版の設定例 | 0 ファイル | 試験 3 本と、マニュアルの設定例 4 つ（45・82・97・352 行）。`exe` は登録済みの設定のために残すので、配布物は減らない | 仮の答え。`areka.exe` は読み込む DLL も多い（3.2 節） |
| 4 MSIX の中の exe | 0 ファイル | `tools/msix-common.ps1:150` の表に名前を足す 1 行と、試しの直し。`package.ps1:729` と中身の検査（`:161-171`）は、同じ表をもう読んでいる。README の同梱物の行（187 行）は zip と共通なので、MSIX では無い exe の名前が残る | **はっきりしない**。外す費用は、要件の表が書くより小さい。使わない約 3.4 MB が減る。DPI の警告が消えるかは分からない（3.6 節）。残せば「zip と同じ並び」の例外が増えない |
| 5 合格の線 | 測る台本 | 線を決めるには、先に今の中継の値が要る | 仮の答え。以前の記録に値は無い。差が出ることは取り込む DLL から見込まれる |
| 6 `check-quiet.ps1` | 説明の 1〜2 行 | `Get-ProcessCpuSnapshot` で、起動の引数に中継の引数を持つプロセスを除く。1 ファイルと自分の検査 | 仮の答え。当たる場面が少ない（4.4 節） |

## 8. 要件の討議へ渡す点

1. **【仮 4】の理由の直し**: 「配布スクリプトと中身の検査に例外が要る」は、表に 1 行足すだけである。「WARNING が消える見込み」は、記録からは言えない。この 2 つを直したうえで、残すか外すかを決める。先に「登録だけ外して」WACK を掛け、警告が残れば決め直す順にもできる。
2. **アプリケーションの数の検査**: 要件 4.5 の不合格に「一覧に出ず、別名も持たない 2 つ目のアプリケーション」も含むことを、4.6 の例に書くか。
3. **記録の文字**: 要件 1.6・1.8 の warn を、中継の決まりどおり ASCII にするか。
4. **panic の知らせのファイル**: 今の中継は書かない。`areka.exe` の中継も書かない、と要件 1.4 から読める。`%TEMP%` は記憶の置き場ではないので、はっきり書くか。
5. **文書の範囲**: `doc/settings-map.md`・`structure.md`・`msix-store-release` の `brief.md` を、この spec で直すか（4.3 節）。
6. **自動テストで確かめる範囲**: 窓の作りでの標準入出力（要件 3.6 と 3.2 のリリース版の分）は、開発ビルドの試験では見られない。実機の要件 7.1 が受け持つ、と書くか。
7. **リンクから起こした zip 版の控え**: 今の中継と同じ「リンクは辿らない」のままにするか（3.2 節）。
8. **【仮 1】〜【仮 3】・【仮 5】・【仮 6】**: 調べた範囲では、仮の答えを変える材料は無かった。

## 9. 設計へ持ち越す調べ

- **測る（最初）**: 別名の `areka.exe` の標準入出力。引数が別名から届くことは分かっている。
- **測る**: 2 つの exe の、最初の応答までの時間・待っている間のメモリ・`areka.exe` の大きさの増え方。中継を足す前の `areka.exe` の大きさを、先に控えておく。
- **測る**: 引数の付いた設定で、Claude Desktop が別名を起こせること。動いている areka へつながること。
- **決める**: 5.1〜5.3 節の案。偽の受け口を `areka` の試験へどう渡すか。
- **順**: `double-boot-guard` の設計は、`--help` と `--offline-dump` の早い戻りの後に見張りを置く（同 `design.md` 374 行・915 行）。中継の分かれ道はそれより前なので、見張りに数えられない。

## 10. 要件・brief とコードの食い違い

| 文 | コード |
|---|---|
| 要件の表の 4「配布スクリプトと中身の検査に例外が要る」・brief「外すと決めたら、`tools/package.ps1` も触る」 | 例外の表はもう在る。`tools/msix-common.ps1:150` を `package.ps1:729` と検査 `msix-common.ps1:161-171` が読むので、`package.ps1` は触らない |
| 要件の表の 4「`WARNING` … が消える見込み」 | 理由は分かっていない。`completed/msix-package-build/research.md` 11.6 の表の `INDEX` 92 |
| brief「`main_package_order_tests.rs` … 引数を足すときは、この試験も見る」 | 固定しているのは呼び出しの頭だけ（`:40`）。`bridge_command` の呼び方を変えなければ当たらない |

ほかに確かめた文（起動の並び・控えの場所の決まり・ファイルの行数・依存の門・設定例の形・`msix-local.ps1` の動き）は、コードと合っていた。

## 11. 設計の段の調べと決め（2026-12-27）

調べの種類は light（今ある仕組みの拡張）。使ったスキルは `kiro-spec-design` と `japanese-writing`。ビルドも試験も回していない。

### 11.1 コードで確かめたこと

| 確かめたこと | 所 | 設計への効き |
|---|---|---|
| 中継の `main.rs` は 106 行で、`Config::from_env()` の後は `service::run(config, stdin, stdout)` を呼ぶだけ | `crates/areka-mcp-bridge/src/main.rs` | 外側を丸ごとライブラリへ移せる |
| `parse` は `-` か `/` で始まる引数を値として読まない | `crates/areka/src/cli/parse.rs` | 中継の引数はどこに書いても、ほかのオプションの値と混ざらない |
| `=` の後ろが空なら値なしと読む | 同上 | `--mcp-bridge=` は warn を出さない |
| `windows_core::Error` は `std::io::Error` から作れる | `windows-result` 0.101.0 | `main` の戻り値の型を変えずに済む |
| 接続の待ちは 300 ミリ秒 | `exe_test.rs` の記録の期待値 `connect=300ms` | 測りの 1 回が約 3 秒に収まる |
| `Cargo.lock` に `tokio` と `serde_json` は在る | `Cargo.lock` | 新しい外のクレートは増えない |
| 今のマニフェストにも別名 `areka.exe` が在る | `dist/msix/AppxManifest.template.xml` | 要件 7.1 を、マニフェストを直す前に確かめられる |
| `areka-mcp/src/lib.rs` は、同じウェーブの `mcp-shiori-query` の持ち場 | `roadmap.md` の C52 の表 | 引数の名前を、公開済みの `BridgeCommand` の関連定数にした |
| tokio は「`crates/areka` へは出ない」と書いてある | `.kiro/steering/tech.md:50` | 事実でなくなる。要件 6.9 の並びには無い |

### 11.2 選んだ形と、採らなかった形

| 点 | 選んだ形 | 採らなかった形と理由 |
|---|---|---|
| 中継の外側 | `areka-mcp-bridge/src/exe.rs` に移し、2 つの `main` が呼ぶ | `areka` へ写す: 6 秒の見切りなどが 2 か所になり、片方だけ直す間違いが起きる。新しいクレート: 使い手が増えない。中継の exe を子として起こす: MSIX から exe を外す決めと合わない |
| 関数の数 | `init_log` と `run` の 2 つ | 1 つにまとめる: 効かせなかった引数の warn を、記録の用意と中継の開始の間に出せない |
| 引数の見分け | 先頭で、専用の小さい関数が読む | `parse.rs` の表に足す: `cli::read()` は panic の受け手と記録の用意の後に走るので、要件 1.4 と 3.2 を満たせない |
| 引数の名前 | `BridgeCommand::ARG` | `help.rs` に置いて `lib.rs` から出す: ほかの spec の持ち場を触る。`areka` に置く: `help.rs` から読めない |
| 設定例の形 | `BridgeView` に `Alias` を足す | `args` を値として持ち回る: 使い手が 1 つしかない |
| 効かせなかった引数の記録 | 名前と値の数だけ | 値も出す: `--password` などの値が Claude Desktop の記録に残る |
| アプリケーションの数の検査 | 全部の `Application` を数える行を 1 つ足す | 今の F5・F6 だけ: 一覧に出ず、別名も無い 2 つ目を見逃す |
| 試験 | 本体を `exe_cases.rs` に移し、2 つのクレートの試験から読む | `areka` 用に書き写す: 2 つの exe が同じだと言えなくなる |

### 11.3 残る不確かさ

- 別名の `areka.exe` の標準入出力（要件 7.1）と、増えるメモリ（7.2）は、まだ測っていない。
- `DPIAwarenessValidation` の警告が消えるかは、WACK を回すまで分からない。
- 2026-12-27 の時点で、この PC に手元用のパッケージも、信頼した手元用の証明書も無い。
