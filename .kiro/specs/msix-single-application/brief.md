# Brief: msix-single-application

> 起票: 2026-12-25（`/kiro-discovery`・`msix-package-build` の WACK の結果から）。区分 A・版 v0.4.2。ストアへの初回の提出（`msix-store-release`）より前に終える。

## Problem
MSIX 版のマニフェストは、アプリケーション（`<Application>`）を 2 つ登録している。areka 本体と、Claude Desktop が直に起こす中継 `areka-mcp-bridge.exe` である。WACK はこれを「複数のアプリケーションを含むパッケージはサポートされません」と指摘した。Microsoft のマニフェストの文書にも、複数のアプリを含むパッケージはストアの認定を通らないと書かれている。提出で断られると、公開が止まる。

公開した後に中継の起こし方を変えると、Claude Desktop に登録済みの利用者の設定が切れる。だから、初回の提出より前に形を決めておく。

## Current State
- `dist/msix/AppxManifest.template.xml`: Application は `areka` と、一覧に出さない `arekaMcpBridge`（`AppListEntry="none"`）の 2 つ。別名も 1 つずつ持つ。
- WACK（2026-12-25・x64 の `.msix`）: 全体は `WARNING`。「アプリケーション数」は `FAIL` だが、報告書では任意の検査。記録は `msix-package-build` の `research.md` 11.6。
- 実際に断られるかは分かっていない。winget と CPython は、複数の Application を持つパッケージを出している。
- 中継の仕事はライブラリ `crates/areka-mcp-bridge/src/`（`config`・`service`・`http`・`stdio`・`cache`・`scan`）に在る。`main.rs`（106 行）が持つのは、記録を標準エラーへ出す用意、標準入力の終わりの見張り、tokio の 1 本のスレッド、終わりを 6 秒で見切る処理だけ。
- 中継と areka は `127.0.0.1` の番号で話す。別々のプロセスのままでよい。
- `areka.exe` も `areka-mcp-bridge.exe` も、リリース版は窓の作り（`windows_subsystem = "windows"`）。
- `crates/areka/src/main.rs` は、引数を読んだ直後に `--help` と `--offline-dump` を早く戻す。どちらも起動の解決・MCP の待ち受け・窓より前に在る。ただし、記録の用意（`log_history::init`）は引数を読む前に走る。
- `areka` のクレートは、`areka-mcp-bridge` を引いていない。
- help の設定例の `command` は `areka-mcp-bridge.exe` の絶対パス（`crates/areka-mcp/src/help.rs` の `BRIDGE_EXE_FILE_NAME`）。`msix-app-identity` は、MSIX 版ではこれを中継の別名のパスにする要件を持つ（要件 5.1〜5.3）。
- SHIORI の補助の exe は areka が子として起こすので、Application に数えない。

## Desired Outcome
- `areka.exe` に決まった引数を付けて起こすと、中継としてだけ動く。ゴーストも窓もトレイのアイコンも出さず、起動中の印も MCP の待ち受けも作らない。
- areka がすでに動いていても居なくても、中継として起こせる。中継を起こしていても、areka を普通に起動できる。
- 標準出力へ出るのは中継の応答の行だけで、記録は標準エラーへ出る。
- 中継の答え・控え・終わり方は、今の `areka-mcp-bridge.exe` と同じ。
- MSIX のマニフェストの Application は 1 つ、別名は `areka.exe` の 1 つ。WACK の「アプリケーション数」が `PASS` になる。
- help と説明書の設定例は、MSIX 版では `areka.exe` の別名のパスと引数を書く。

## Approach

決めたこと:
- **areka 自身が中継にもなる**。`areka.exe` が引数を見て、自分のプロセスで中継を動かす。
- **ストアへの初回の提出より前に行う**。

提案（未決・要件の議論で決める）:
1. **引数の名前**: `--mcp-bridge`。ukadoc と SSP の起動オプションに同じ名前が無いことを先に確かめる。
2. **分かれる場所**: `main` のできるだけ早い所。areka の記録（ファイル・履歴）を始める前に分け、中継の記録の用意だけを使う。
3. **中継の外側の移し方**: `areka-mcp-bridge` の `main.rs` の中身をライブラリの公開の関数 1 つへ移し、`areka-mcp-bridge.exe` と `areka.exe` の両方が呼ぶ。
4. **zip 版の `areka-mcp-bridge.exe`**: 残す。登録済みの利用者の設定を切らないため。zip 版の設定例を新しい形へ替えるかも、ここで決める。
5. **MSIX の中の `areka-mcp-bridge.exe`**: 入口の登録だけを外し、ファイルは残すか外すかを決める。残せば、zip と同じ並びという今の決まりを保てる。

採らなかった案:
- **中継を別のアプリ（別のパッケージ）にする**: ストアの提出と審査と更新が 2 本になり、つなぎたい利用者は 2 つ入れることになる。
- **`areka.exe` が `areka-mcp-bridge.exe` を子として起こし、標準入出力を渡す**: 入口は 1 つになるが、中継の中身はライブラリなので、子を挟む理由が無い。
- **1 つの Application に、違う exe を指す別名を 2 つ付ける**: Microsoft の文書は、別名は Application ごとに 1 つと書いている（`msix-package-build` の `research.md` 4.1）。
- **今の形で提出し、断られたら替える**: 公開が止まる恐れがあり、通った後に替えると利用者の設定が切れる。

## Scope
- **In**: `areka.exe` の引数と中継への分かれ道・中継の外側をライブラリへ移すこと・マニフェストの雛形と検査とその試し（`tools/msix-common.ps1`・`tools/msix.selftest.ps1`）・help の設定例・説明書（`book/src/claude-desktop.md`・`options.md`）・`doc/msix-packaging.md` の該当の所・WACK のかけ直し。
- **Out**: 中継の答えや控えの中身を変えること・MCP のツールの追加・ストアへの提出・SHIORI の補助の exe。

## Boundary Candidates
- 中継の入口（ライブラリの関数 1 つと、2 つの exe からの呼び出し）。
- 起動の引数と分かれ道（`crates/areka/src/cli/`・`main.rs`）。
- マニフェストの形とその検査。
- 設定例（help・説明書）。

## Out of Boundary
- package identity の判定と、MSIX 版の記憶の置き場（`msix-app-identity`）。
- 申請の文・CI（`msix-store-release`）。

## Upstream / Downstream
- **Upstream**: `msix-package-build`（雛形・検査・WACK の操作）・`msix-app-identity`（別名のパスの組み立て・中継の置き場の判定・help の出し分け）。
- **Downstream**: `msix-store-release`（この spec の着地の後に、認定の手順の文と初回の提出）。

## Existing Spec Touchpoints
- **Extends**: `msix-package-build` の要件 2.2・2.3（別名 2 つ）と、`msix-app-identity` の要件 5.1〜5.3（設定例に載せる中継の別名）。着地の後に、この 2 つの決めを新しい形へ替える。
- **Adjacent**: `double-boot-guard`（二重起動の番人が、中継として起きた `areka.exe` を起動中の areka と数えない）・`msix-notification-listener`（本体を触る）。

## Constraints
- 別名から起こした窓の作りの exe は、標準入出力を受け継ぐ。2026-12-25 に、別名の `areka-mcp-bridge.exe` へ `initialize` を 1 行渡して応答が返ることを実機で確かめた（`msix-package-build` の `research.md` 11.2 の W4）。`areka.exe` の別名でも同じになる見込みで、最初に確かめる。Claude Desktop から起こしたときの動きは、まだ確かめていない。
- 中継は Claude Desktop が動いている間ずっと居る。`areka.exe` で起こすと、プロセスの一覧に `areka.exe` が 2 つ並ぶ。プロセスの名前で areka を探す所（配布と実機の道具・入れ直しの前の確かめ）が、中継を本体と取り違えないかを洗い出す。
- `areka.exe` は約 21 MB、`areka-mcp-bridge.exe` は約 3.4 MB（x64・0.4.0）。中継として起きたときのメモリと起動の長さを、今の中継と比べて要件の段で示す。
- zip 版を上げ直すとき、中継として動いている `areka.exe` がファイルを掴む。説明書は、Claude Desktop を終わらせてから上げ直すよう今も案内している（`book/src/install.md`）。
- `areka` が `areka-mcp-bridge` を引くので、`Cargo.lock` と、クレートの依存を見る門（`crates/crate-survey/limits.toml`）に当たるかを確かめる。
- WACK は管理者の窓での開発者の操作が要る（約 85 秒・排他テストの机）。

## 規模と席
- 規模: S〜M（8〜14 タスク）の見込み。要件定義のモデル: Opus。
- 席（提案）: `msix-app-identity` の着地の後、`msix-store-release` の初回の提出の前。`crates/areka/src/main.rs` を触るので、同じファイルを触る spec とは並べない。

## ストアの下書きの試し（受け持ちはこの spec の外）

- **受け持ち**: Claude Code のセッション「areka MSIX化・ストア公開・リリース自動化」。この spec は、着地を知らせるところまでを受け持つ。
- **要件に入れること**: この spec が `main` に着地したら、上のセッションへ次の 3 つを伝言で知らせる。着地したコミット・areka の版・WACK の結果（「アプリケーション数」が `PASS` か）。届かなければ、開発者に知らせる。
- **この spec の中でしないこと**: Partner Center を開くこと、`.msixupload` を下書きへ上げること。着地の条件に、試しの結果を入れない。
- **試しの中身**: 着地した `main` から、ストア用の Identity で `.msixupload` を作る。開発者の了解を取ってから Partner Center の「areka」の下書きへ上げ、先頭が 0 の版（`0.4.1.0` の形）・Application が 1 つの形・`頬差分.pdn` が受け付けの段で断られないかを見る。提出はしない。

## 申し送り（`msix-app-identity` より・2026-12-26 着地）

- help の設定例は `areka-mcp` の `BridgeCommand` が作る。MSIX 版は別名 `areka-mcp-bridge.exe` のパスを載せ、別名が切れていれば「アプリ実行エイリアス」で有効にする案内を足す。別名を 1 つにすると、別名のパス・この案内・`book/src/claude-desktop.md`・`dist/README.txt` が変わる。
- `main_package_order_tests.rs` は、`main.rs` が `bridge_command` へ `is_msix()` を渡す行を本文で固定している。引数を足すときは、この試験も見る。
- MSIX 版で help のページを開いて見ることは、していない。この spec の実機の確かめで一緒に見る。
- 中継の置き場の判定は `areka-mcp-bridge/src/config.rs` が起動のときに 1 回だけ行い、areka は `areka_session::package` が行う。どちらも `areka-user-data` の同じ関数を呼ぶ。
- 実機の測りのとき、`Get-AppxPackage` は「リセット」の直後の約 1 秒、パッケージを返さない。
- 出どころ: `completed/msix-app-identity/` の `design.md` と `verification/real-machine.md`。

## 2026-12-27 棚卸66の再測定（main 67bd7f922）

- 前提の変化: 先に要る `msix-app-identity` と `msix-package-build` は、どちらも着地した。今から始められる。
- 依存を見る門（`crates/crate-survey/limits.toml`）の上限は 5 件。`areka-sakura`・`areka-kanade`・`areka-ghost` の再公開と、`areka-placement` から `areka-ghost` への依存だけを見るので、`areka` が `areka-mcp-bridge` を引いても当たらない。
- 触るファイル（本体）: `crates/areka/src/main.rs`（743）・`cli/{mod,parse,listen}.rs`（75・709・166）とテスト（`parse_tests.rs` は 717。足す試験は別のファイルへ）・`crates/areka/Cargo.toml`・`Cargo.lock`・`crates/areka-mcp-bridge/src/{main,lib}.rs` と、中継の外側を移す新しいファイル。
- 触るファイル（設定例）: `crates/areka-mcp/src/{bridge_command,help}.rs`（34・132）とテスト。`BridgeCommand` が持つのはパスだけで、設定例の JSON に `args` は無い。引数を持てるようにする。
- 触るファイル（MSIX と説明）: `dist/msix/AppxManifest.template.xml`・`tools/msix-common.ps1`（期待の表の F5 と F6）・`tools/msix.selftest.ps1`（1,231）・`doc/msix-packaging.md`（別名・「中継を確かめる」・WACK の表）・`book/src/{claude-desktop,options,usage,trouble,install}.md`・`dist/README.txt`。MSIX から中継の exe を外すと決めたら、`tools/package.ps1`（904）も触る。
- 分かれる場所: 今の `main` は、記録の用意（`log_history::init`）→ MSIX 版かの判定 → `cli::read` の順に進む。`cli::read` は記録を出すので、中継への分かれ道は、記録の用意より前に引数を見る別の口にする。
- 控えの場所: 中継は「自分の隣に `areka.exe` が在るか」で決める。`areka.exe` で起きたときは自分自身が見つかるので、コードの上では今の中継と同じ答えになる。実機で確かめる。
- 見つけた穴: `book/src/usage.md` の「反応しなくなったとき」の手順は、名前が `areka.exe` の行を選んでタスクを終わらせる。中継も `areka.exe` になると、どちらの行か見分けられない。見分け方を書く。
- プロセスの名前で探す所: `tools/perf/heap-trace.ps1` は、exe の場所と起動の時刻でも絞る。中継と取り違えるのは、走りの間に同じ exe を中継として起こしたときだけ。`tools/msix-local.ps1` はパッケージのフォルダで見るので間違えない。ただし、Claude Desktop が起こした中継が居ると `install` と `remove` が止まる（今の中継でも同じ）。
- 要件の議題に足す: 中継のコードが入る分だけ `areka.exe` が大きくなる。`THIRD-PARTY-NOTICES.md` は、中継の依存をもう載せているので、変わらない見込み。
- 先に要るもの: なし。`msix-store-release` の初回の提出より前に終える。
- 同じウェーブに置かない相手: `msix-notification-listener`（`main.rs`・`crates/areka/Cargo.toml`・`Cargo.lock`）と `msix-store-release`（`doc/msix-packaging.md`・初回の提出の形）。ほかに依存を足す spec とも並べない。
- 規模: 8〜14 タスク。優先度の区分: A。要件定義のモデル: Opus。クラウド: 文書だけなら可。分割はしない。
