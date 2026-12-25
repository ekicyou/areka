# Brief: msix-app-identity

> 起票: 2026-12-16。MSIX 版とストア公開の 4 本の 1 本目（アプリ側の土台）。区分 A・版 v0.4.2。始めるのはタグ `v0.4.1` の後。

## Problem
areka を MSIX に包んでストアで配るには、包まれて動いているか（package identity があるか）をアプリが知り、包まれたときの決まりに合わせる必要がある。今の areka は zip で動く前提だけで書かれていて、包まれると次の所でつまずく。
- 入れ先（`WindowsApps` の下）は読み取り専用。`initial_install.nar` を入れた後に消すところで失敗する。
- 記憶の置き場は、exe の隣が書けないと `%LOCALAPPDATA%\areka` になる。包まれたアプリが AppData に新しく作る物はパッケージ専用の場所へ仮想化されるが、既に有るフォルダはそのまま使われる。zip 版を使ったことがある人は zip 版と同じ置き場を共有し、無い人は専用の置き場になってアンインストールで消える＝人によって動きが変わる。
- 入れ先のフォルダの名前に版が入るので、更新のたびにパスが変わる。Claude Desktop に登録する `areka-mcp-bridge.exe` のパスも、コマンドの `areka` も、そのままでは更新で切れる。

## Current State
- identity を調べるコードは無い（`GetCurrentPackageFullName`・`APPMODEL_ERROR_NO_PACKAGE` は調べの文書にだけ出る。`windows` の `Win32_Storage_Packaging_Appx` の機能は有効でない）。
- Windows App Runtime へは Bootstrapper を使わず、OS の Dynamic Dependency API でつなぐ。`crates/areka-reactor/src/runtime_check.rs` の `check_os()` が `TryCreatePackageDependency`（`FRAMEWORK_FAMILY`）→ `AddPackageDependency` を呼び、無い・古い・失敗を `reactor_thread/mod.rs` の `drive()` が受けて Win32 のメニューへ落とす。上流の `windows-reactor`（`=0.101.0`）も起動時に `AddPackageDependency` を呼ぶ。版の正本は `crates/areka-reactor/src/api.rs` の `REQUIRED_RUNTIME`。
- 記憶の置き場は `crates/areka-user-data/src/lib.rs` の `decide()`：`AREKA_USER_ROOT` → winget の印（`Areka.Areka.Portable_*.db`）が exe の隣に有れば `%LOCALAPPDATA%\areka` → exe の隣が書けなければ（`Denied`）`%LOCALAPPDATA%\areka` → それ以外は exe の隣。
- exe の隣を使う所: `boot_config.rs` の `exe_location()`（140-151）・プロファイル `<exe>\profile\areka`（Beside のとき）・SHIORI の補助 exe（読むだけ）・bridge のパス（`crates/areka/src/main.rs:180`）・`initial_install.nar`（`crates/areka/src/install/startup.rs` で入れた後に必ず消す）・同梱の `ghost/` と `balloon/` の初回の写し（`roots/user_root.rs`）。
- 一時ファイルは `%TEMP%` の下（panic の知らせ・取り寄せ・タスクトレイのアイコン）。
- ログのファイルは `log-file-retention` が記憶の置き場の `logs\` に作る（申し送り（log-file-retention より）: ログは `main.rs` の頭で溜め始め、置き場が決まって読み取りだけでないと分かってからファイルを開く。置き場の決め方か `log_history::init()` から `readonly::engage` までの順番を変えるなら、`completed/log-file-retention/design.md` の「Revalidation Triggers」を見直す）。
- 起動の引数は argv だけを読む。パッケージの起動（AppInstance・プロトコル・ファイルの関連付け）は扱わない。

## Desired Outcome
- identity の有無を 1 つの関数で引け、記録に出る。
- identity があるとき:
  - 記憶の置き場は、パッケージ専用のフォルダ（`ApplicationData` の LocalFolder の下）を明示的に使う。zip 版の置き場とは共有しない。仮想化の有無で動きが変わらない。
  - 読み取り専用の入れ先へ書かない（`initial_install.nar` は入れても消さない・入れたかどうかは記憶の置き場に印を持つなど）。
  - 自前の動的依存の確認（`check_os()`）は通らない（フレームワークはマニフェストの `PackageDependency` で OS が結ぶ）。上流の `AddPackageDependency` が包まれた状態で無害かを最初のタスクで実機で確かめ、無害でなければ手当てを設計で決める（上流はフォークも差し替えもしない）。
  - Claude Desktop へ登録する bridge のパスと、コマンドの `areka` は、App Execution Alias（`%LOCALAPPDATA%\Microsoft\WindowsApps\` の下の名前）を使い、更新で切れない。
  - 右クリックメニューの「スタートメニューに登録」（`start-menu-entry`・未着地なら着地後に）は出さない（MSIX はスタートメニューに自分で出る）。
- identity が無いとき（zip 版・winget 版）は今と何も変わらない。

## Approach
identity の判定を `areka-user-data` か `areka-session` の低い層に 1 つ置き、記憶の置き場の決め（`decide()` に 1 段足す）・入れ先へ書く所・ランタイムの確認・bridge のパスの組み立てがそれを読む。マニフェストそのもの（別名の宣言を含む）は `msix-package-build` が持ち、この spec は「その名前で呼ばれる前提」のアプリ側だけを持つ。

決めたこと:
- **保存先はパッケージ専用で zip 版と共有しない**。アンインストールで消えることは README と説明書に書く。
- **仮想化を切る capability（`unvirtualizedResources`）は使わない**＝Microsoft Learn に「ゲーム向け」と書かれた制限付きの capability で、認定で断られる見込みが高い。
- **Bootstrapper は入れない**＝zip 版は今の Dynamic Dependency API のまま。identity があるときに確認を飛ばすだけ。

採らなかった案:
- **今の `decide()` のまま `%LOCALAPPDATA%\areka` に任せる**: 既に有るかどうかで共有か専用かが変わる。
- **MSIX 版から zip 版の置き場を読み移す（移行）**: 求めが無い。後から要れば別 spec。

## Scope
- **In**: identity の判定と記録・記憶の置き場の段・入れ先へ書かない手当て・ランタイムの確認の分岐と上流の呼び出しの実機の確かめ・別名を前提にした bridge のパスとコマンドの案内・「スタートメニューに登録」を出さない分岐・`dist/README.txt` の置き場の説明（MSIX 版の行）・決定論テスト（identity の有無を差し込める形で）。
- **Out**: マニフェスト・包み・署名（`msix-package-build`）・通知（`msix-notification-listener`）・CI とストア（`msix-store-release`）・zip 版から MSIX 版への記憶の移行・パッケージの起動の引数（プロトコル・ファイルの関連付け）。

## Boundary Candidates
- identity を返す小さな部品（OS を呼ぶ所と、テストで差し替える口）。
- 記憶の置き場の決め（`decide()` の段）。
- 入れ先へ書く所の手当て（`initial_install.nar`）。
- ランタイムの確認の分岐（`areka-reactor`）。
- bridge のパスとメニューの分岐。

## Out of Boundary
- MSIX のマニフェストの中身と別名の宣言。
- 通知の購読とポーリング。
- zip 版の動き（変えない）。

## Upstream / Downstream
- **Upstream**: v0.4.1 のタグ。✅ `user-data-root`・✅ `bridge-store-user-root`（仮想化の調べの前例）・✅ `reactor-foundation`。
- **Downstream**: `msix-notification-listener`（identity の判定を使う）・`msix-package-build`（実機の確かめでこの spec の働きを見る）・`msix-store-release`。

## Existing Spec Touchpoints
- **Extends**: 完了 `user-data-root`（置き場の段を足す）・完了 `reactor-foundation`（確認の分岐）。
- **Adjacent**: `start-menu-entry`（メニューの項目の出し分け・先に着地していれば分岐を足し、後なら向こうの brief に申し送る）・`log-file-retention`（`logs\` は記憶の置き場の下＝この spec の置き場に従う）・`double-boot-guard`（見張りの単位は記憶の置き場）。

## Constraints
- windows-reactor と外部クレートはフォークも `[patch]` もしない。
- 1 つの exe で zip 版と MSIX 版の両方を動かす（ビルドを分けない）。
- 管理者権限の要る手元の操作（自己署名の証明書を入れる）は開発者の手。実機の確かめは `msix-package-build` の手元のスクリプトが使えるまでは、ローカルで `Add-AppxPackage -Register` で包まずに identity を持たせる形（loose file の登録）でもよい。

## 2026-12-25 棚卸62の再測定（main 126e0f177）

- 前提の変化: 始める条件のタグ `v0.4.0` は公開済み。設計（`90ee4190f`）の後に変わったファイルのうち、この spec が触るのは `crates/areka/src/main.rs`・`crates/areka-session/src/boot_config.rs`・`crates/areka-reactor/src/{api,reactor_thread/mod}.rs`・`dist/README.txt`。コードの変わりは小さく、設計の口はそのまま使える。
- 設計とずれた所（`/kiro-validate-design` で直す）: 設計の UserGuide の表が名指す `dist/README.txt` の節のうち、「記録のファイル（ログ）」「--install と initial_install.nar」「Claude Desktop からつなぐ」は無くなった。要件 8.6 のとおりマニュアルへ書く: `book/src/usage-folders.md`（置き場と記憶）・`trouble.md`（記録のファイル）・`options.md`（`initial_install.nar`）・`claude-desktop.md`（中継と控え）・`install.md`（外した後に残る物）。`dist/README.txt` に残すのは「記憶の置き場」と「原因を調べるとき」の行。
- 触るファイル: 設計の File Structure Plan のとおり。`Cargo.lock` は `areka-user-data` の依存に 1 行足すだけで、新しいクレートは増えない。`tool-bindings` の `main.rs` を触る。
- 並べられる相手: `msix-package-build`・`raise-on-talk` とはソースの重なり 0。`crate-tangle-survey` ともソースは重ならないが、2 本とも `Cargo.lock` を動かす＝「依存を足す spec は 1 ウェーブに 1 本」の席に当たるので、並べるかは棚卸で決める。`crate-tangle-owners`・`-interface`・`-tests-home`・`-src-folders` と `audit-app-leftovers`（`ghost_switch.rs`・`ghost_switch_boot.rs`）とは並べない。
- 規模: 20 タスク（そのまま）。先に要るもの: なし。優先度の区分: A。
- 止まる所: 1.3 は開発者の PC で測り、結果しだいで止まる。早めに回す。

## 2026-12-25 `msix-package-build` からの申し送り

- 後の spec `msix-single-application` が、中継の別名をやめ、`areka.exe` の別名と引数で中継を起こす形へ替える。この spec は今の要件のまま進めてよい。
- 別名から起こした中継が標準入出力で答えることは、`msix-package-build` が実機で確かめた（`research.md` 11.2 の W4）。開発機の測り（タスク 1.3）で、Claude Desktop から起こしたときの動きも記録しておくと、`msix-single-application` がそのまま使える。
- 記憶の置き場を替えたら、`doc/msix-packaging.md` 4 章「起動して確かめる」の警告と置き場の表、「外す」の説明を、新しい置き場に合わせて直す。今の文は、パッケージの中で動いていることを areka が見分けない前提で書いてある。
