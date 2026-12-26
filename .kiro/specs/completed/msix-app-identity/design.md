# Design Document: msix-app-identity

## Overview
**Purpose**: areka と中継が、MSIX のパッケージとして動いているかを 1 つの関数で判定し、そうであるときだけ、置き場・入れ先への書き込み・Windows App Runtime の確認・help の中継のパスを MSIX の決まりに合わせる。

**Users**: Microsoft Store から areka を入れる利用者と、この判定を使う `msix-notification-listener` などの開発者。

**Impact**: 判定を `areka-user-data` に足し、結果を値として各所へ渡す。zip 版の起動（zip・winget）は、判定の値が「zip」のときに今のコードをそのまま通るので、動きが変わらない。新しい外部クレートとビルドの分岐は無い。

この文書は Linux で書いた。2026-12-26 に `main`（`481d62e29`・タグ `v0.4.1` の後）のコードと突き合わせ、ずれを直した（末尾の「今のコードとの突き合わせ」）。設計した時点では、この spec のコードを Windows で走らせていなかった。実機でしか決まらない所は「実機の測り」の節に、仮の答えと、外れたら直す所を並べた。測った結果は `verification/measure.md` と `verification/real-machine.md` にあり、仮の答えと違った行は無い。

### Goals
- areka と中継が同じ基準で判定する（1.5）。
- MSIX 版の起動では、どの失敗の道でも `%LOCALAPPDATA%\areka` と入れ先へ書かない（2.3・2.5・3.1・3.4）。
- 判定の結果を値で差し込み、本物のパッケージなしで違いを確かめられる（7.3）。

### Non-Goals
- マニフェスト・包み・署名、通知、CI とストア、zip 版からの記憶の引っ越し。
- `areka.exe` の隣が読み取り専用の zip 版の扱いの変更。

## Boundary Commitments

### This Spec Owns
- package identity の判定（`PackageRun`）と、その記録。
- MSIX 版の起動での、利用者ごとの置き場の決め方と、決められないときに起動を止めること。
- 入れ先へ書かない守り（`InstallSide`）と、それを通す所。
- Windows App Runtime の確認を省く値と、省いた記録。
- 中継の別名のパスの組み立てと、help のページでの見せ方。
- 利用者向けの説明（`dist/README.txt` と `book/src/`）の MSIX 版の行と、`doc/msix-packaging.md` 4 章の置き場の説明。
- 実機の測りの道具（`package_facts`）と結果の記録。

### Out of Boundary
- 別名・依存・アイコンなど、マニフェストの宣言（`msix-package-build`）。
- 「スタートメニューに登録」の項目そのもの（`start-menu-entry`）。この spec は、項目が先に在るときだけ条件を 1 つ足す。
- 二重起動の見張り（`double-boot-guard`）。
- zip 版で写しに失敗したときに元のフォルダで続ける今の動き。

### Allowed Dependencies
- `areka-user-data` は `std`・`tracing`・`windows-core` だけに依存する。ワークスペースのほかの本番クレートには依存しない。Windows の関数は `tool-bindings` で作った束縛だけを使う。
- `areka-session` は `areka-user-data` に依存する。`areka` は判定を `areka_session::package` から読み、`areka-user-data` を直には引かない。
- `areka-mcp-bridge` は `areka-user-data` を直に使う。
- `areka-reactor` と `areka-mcp` は package identity を知らない。それぞれ `RuntimeCheck` と `BridgeCommand` の値だけを受け取る。

### Revalidation Triggers
- `PackageRun`・`Signals`・`Layout`・`AppProfile` の形が変わる（中継・`msix-notification-listener`・`double-boot-guard`）。
- MSIX 版の置き場が `LocalState` の直下でなくなる（`dist/README.txt`・`book/src/`・`doc/msix-packaging.md`・`msix-store-release`・`double-boot-guard`）。
- `main.rs` の `log_history::init()` から `log_file::start()` までの順番が変わる（完了した `log-file-retention` と、この spec の起動の止め方）。
- 別名の名前・パッケージの中の exe の並び・`AppxManifest.xml` の位置が変わる（`msix-package-build`）。
- `REQUIRED_RUNTIME` を上げる（マニフェストの `MinVersion` も同じ値にする）。

## Architecture

### Existing Architecture Analysis
- 置き場は `decide(&Signals)`（`crates/areka-user-data/src/lib.rs`）が値だけで決め、`establish` が作り、`areka_session::roots::user_root::layout()` が 1 回だけ決めて覚える。中継は同じ `decide` を、何も作らない `locate_app_profile` で通す。
- 使えないときに exe の隣へ倒れる道は 3 つある（research.md の 2.1）。`decide` の環境変数の腕は、空と相対を `Fallback` で返すので、段を後ろに足すだけでは 2.4 を満たせない。
- 書く前の写しは、すべて `copy_for_write`（`roots/user_root.rs`）を通る。失敗すると元のフォルダを返す。
- ログのファイルは `log_file::start()` が `default_app_profile_dir()` を呼んで開く。ここで初めて `layout()` が走る（`main.rs:144`）。
- 試験は、本物の環境を読まない内側の関数に値を渡す形で統一されている。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    OS[Windows package API] --> Detect[package detect in areka-user-data]
    Detect --> Run[PackageRun value]
    Run --> Decide[decide and establish]
    Decide --> Layout[Layout]
    Run --> SessionPkg[areka-session package]
    Layout --> SessionPkg
    SessionPkg --> Gate[check_user_root at boot]
    SessionPkg --> Side[InstallSide guard]
    SessionPkg --> Env[areka reactor env]
    SessionPkg --> BridgeCmd[areka bridge_command]
    Env --> Reactor[areka-reactor RuntimeCheck]
    BridgeCmd --> Help[areka-mcp help page]
    Run --> Bridge[areka-mcp-bridge config]
    Side --> CopySites[boot switch call install update]
```

**採った形**: 判定は 1 か所で行い、結果を値で配る。使う側は「MSIX か」を OS に聞かない。

**依存の向き**: `areka-user-data` → `areka-session` → `areka`。`areka-reactor` と `areka-mcp` は `areka` から値を受けるだけ。中継は `areka-user-data` と `areka-mcp` だけを引く。左向きの依存を足さない。

**主な決め事**（比べた案は research.md の 11 節）:

| 決め事 | 選んだ形 | 理由 |
|---|---|---|
| 判定の置き場 | `areka-user-data` の `package.rs` | areka と中継の両方が使える本番のクレートは、ここと `areka-mcp` だけ |
| 自分のパッケージかの見分け | exe のフォルダが `GetCurrentPackagePath` と同じか、その下か | 名前を埋め込まない。手元の版・ストアの版・`-Register` で同じ |
| 専用のフォルダの場所 | `%LOCALAPPDATA%\Packages\<ファミリー名>\LocalState` を組む | Win32 の関数だけで足り、`main` の頭で WinRT を起こさない |
| `LocalState` の下に 1 段置くか | 置かず、直下を使う | 1 段足すとパスが長くなり、古い SHIORI のパスの長さの上限に近づく。直下なら OS が用意するフォルダをそのまま使える |
| 組んだ場所が正しいかの見分け | 親の `Packages\<ファミリー名>` が在るか。在れば、無い `LocalState` は作る | 要件 2.5 が止めるのは「場所を取れないか、作れない」とき。利用者が `LocalState` を消しただけで起動できなくなるのを避ける |
| 使えないときに止める所 | `readonly::engage` の後、`log_file::start()` の前 | ログのファイルが先に開くと、置き場の無いまま書き先を決めてしまう |
| 入れ先を守る方法 | 今の `copy_for_write` は変えず、答えが入れ先の中なら断る 1 段を被せる | 写しの失敗と、写さない判断の両方を同じ 1 段で止められる。zip 版の道に触らない |
| 「同じか、その下か」の比べ方 | `areka-user-data` の `is_same_or_below` 1 つ。判定と入れ先の守りの両方が使う | 今の `same_root` は綴りを絶対化するだけで、`\\?\` 付き・短い名前・リンク経由の綴りを入れ先の外と見る |
| 「入れ先に居るのに identity が無い」の印 | exe の隣の `AppxManifest.xml` | `WindowsApps` でも `-Register` のフォルダでも同じ。zip の中身の許可表に無い |

`WindowsApps` のパスで見る案は、`-Register` のフォルダと、アプリの入れ先を別のドライブに変えた PC を取りこぼすので採らない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| OS の口 | `kernel32.dll` の `GetCurrentPackageFullName`・`GetCurrentPackageFamilyName`・`GetCurrentPackagePath` | 判定 | `tool-bindings` で束縛を作る。作れることは research.md の 2.2 で確認済み |
| 束縛の土台 | `windows-core` 0.101（ワークスペースに既に在る） | `PWSTR` など | `areka-user-data` の新しい直接の依存。`Cargo.lock` に新しいクレートは増えない |
| UI | `areka-reactor`（`windows-reactor` 0.101.0） | WinUI の起動 | 上流は identity があると `AddPackageDependency` を呼ばない（research.md の 2.5） |
| 記録 | `tracing` | 判定・置き場・断り | `areka-user-data` と中継の記録の文は ASCII だけ |

## File Structure Plan

どのファイルも 1,000 行の目安に収まる（今の行の数は research.md の 2.9）。

### 新しいファイル
```
crates/tool-bindings/src/areka-user-data.txt          # 束縛の指示書（関数 3 つと定数 2 つ）
crates/areka-user-data/src/bindings.rs                # 生成物
crates/areka-user-data/src/within.rs                  # 「同じか、その下か」の比べ（copy.rs の is_within をここへ移す）
crates/areka-user-data/src/within_tests.rs
crates/areka-user-data/src/package.rs                 # OS に聞く・判定する・記録する・専用のフォルダを組む
crates/areka-user-data/src/package_tests.rs           # 判定と組み立ての試験
crates/areka-user-data/src/establish_package_tests.rs # MSIX 版の decide・establish・locate の試験
crates/areka-user-data/examples/package_facts.rs      # 実機の測りの道具（事実を並べて出すだけ）
crates/areka-session/src/package.rs                   # プロセスに 1 つの判定・InstallSide・別名のパス
crates/areka-session/src/package_tests.rs
crates/areka-session/src/roots/user_root_guard_tests.rs    # 入れ先を守る 1 段の試験
crates/areka-session/src/write_failure_user_root_tests.rs  # 起動を止める判断の試験
crates/areka-session/src/ghost_switch_guard_tests.rs       # 切替の断りの試験（ghost_switch_tests.rs は 928 行なので分ける）
crates/areka-mcp/src/bridge_command.rs                # BridgeCommand と、開くたびの別名の確かめ
crates/areka-mcp/src/bridge_command_tests.rs
crates/areka/src/main_package_order_tests.rs          # main.rs の並びの試験
.kiro/specs/msix-app-identity/verification/measure.md       # 最初の測りの結果
.kiro/specs/msix-app-identity/verification/real-machine.md  # 7.4 の結果
```

### 変えるファイル

| ファイル | 変えること |
|---|---|
| `crates/tool-bindings/src/main.rs` | `INSTRUCTIONS` に `areka-user-data` を足す |
| `crates/areka-user-data/Cargo.toml` | `windows-core` を足す |
| `crates/areka-user-data/src/lib.rs` | `Signals` に `package`、`Reason`・`UserRootOrigin`・`Unlocatable`・`Decision`・`AppProfile` に値、`Layout` に `unusable` を足す。`decide` に MSIX 版の腕を足す |
| `crates/areka-user-data/src/establish.rs` | `probe` が判定を受け取る。`create`・`decide_logged`・`locate_app_profile`・記録に MSIX 版の腕を足し、`env_inside_install` を新しく置く |
| `crates/areka-user-data/src/copy.rs` | 非公開の `is_within` を `within.rs` から使う（動きは変えない） |
| `crates/areka-user-data/src/{lib_tests,establish_locate_tests,test_support}.rs`・`crates/areka-mcp-bridge/src/config_prepare_tests.rs`・`crates/areka/src/session_tests/readonly_run_tests.rs`・`crates/areka-session/src/{boot_config_readonly_tests,roots/user_root_tests}.rs` | 増えた欄を埋め、`Decision` を全部の腕で分けている所（`establish_locate_tests.rs`）に `Unusable` の腕を足す（期待する値は変えない） |
| `crates/areka-session/src/lib.rs` | `pub mod package;` |
| `crates/areka-session/src/roots/user_root.rs` | `layout()` が判定を渡す。`CopyRefused`・`refuses_install_folder`・`copy_or_refuse` を足し、`writable_ghost` の答えを `Result` にする。呼び手の無くなる `writable_copy` は消す |
| `crates/areka-session/src/write_failure.rs` | `check_user_root` を足す |
| `crates/areka-session/src/boot_config.rs` | `prepare_ghost` の型と、断りを告知の場面・復元の飛ばしに直す所（10 行ほど） |
| `crates/areka-session/src/{boot_config_roots_tests,boot_config_last_resort_tests}.rs`・`crates/areka/src/session_tests/{mod,boot_config_copy_tests,boot_config_restore_tests}.rs`・`crates/areka/src/install/startup_flow_tests.rs` | `prepare_ghost` の型に合わせる |
| `crates/areka-session/src/ghost_switch.rs`・`ghost_switch_entry.rs`・`ghost_switch_boot.rs` | 切替の前の写しと断り・`SwitchVerdict::CopyRefused`・既定への戻しの断り |
| `crates/areka-session/src/switch_copy.rs` | 冒頭の説明だけ。「UI スレッドは写しを待って止まらない」に、MSIX 版では受け付ける前に同期で写すことを足す |
| `crates/areka-session/src/ghost_switch_fallback_tests.rs` | 既定への戻しの断りの試験 |
| `crates/areka-session/src/ghost_seat_extra.rs` と隣の試験 | 2 体目以降を起こす前の断り |
| `crates/areka-reactor/src/api.rs`・`runtime_check.rs`・`reactor_thread/mod.rs` と隣の試験 | `RuntimeCheck::SkipPackaged`・`RuntimeReport::Skipped` と記録 |
| `crates/areka/src/reactor/env.rs`・`mod.rs`・`env_tests.rs` | 判定の値を受けて `RuntimeCheck` を選ぶ |
| `crates/areka/src/main.rs` | 判定の呼び出し・置き場の確かめ・World への据え付け・`BridgeCommand` の受け渡し（10 行ほど） |
| `crates/areka/src/install/startup.rs`・`startup_tests.rs` | MSIX 版では `initial_install.nar` を見ない。位置の引数と `--ghost` の絶対パスにも断りを当てる |
| `crates/areka/src/install/destination.rs`・`destination_tests.rs` | 入れる先が入れ先になるときの断り |
| `crates/areka/src/install/overwrite.rs` | `SwitchVerdict::CopyRefused` の腕 |
| `crates/areka/src/update/worker.rs`・`mod.rs`・`desk.rs`・`procedure.rs` | 更新の対象が入れ先のときの断りと、その記録（`TargetSpec` に印を 1 つ足す） |
| `crates/areka/src/update/{worker_tests,worker_panic_tests,desk_resolve_tests,procedure_alias_tests,procedure_reload_tests,worker_alias_tests,procedure_test_support,refs_tests}.rs` | 増えた印を埋める。断りの試験は `worker_alias_tests.rs`（35 行）に足す。`worker_tests.rs` は 974 行で上限の 1,000 行に近いので、印を埋めるだけにする |
| `crates/areka/src/cli/listen.rs`・`listen_tests.rs` | `start_mcp` の引数の型と、`BridgeCommand` を決める純粋な関数 |
| `crates/areka-mcp/src/{help,dispatch,server,lib}.rs`・`help_tests.rs`・`server_gate_help_tests.rs` | `BridgeCommand` を受け、ページを開くたびに別名を見る |
| `crates/areka-mcp-bridge/src/config.rs`・`config_tests.rs`・`config_prepare_tests.rs` | 判定を渡す。identity の無い中継の記録 |
| `dist/README.txt`・`book/src/{usage-folders,trouble,options,claude-desktop,install}.md` | MSIX 版の行（要件 8。書き分けは「UserGuide」） |
| `doc/msix-packaging.md` | 4 章の警告・置き場の表・「外す」を、新しい置き場に合わせる |
| `.kiro/steering/structure.md` | 「User Data Crate」の依存と口、「Session Crate」の `package.rs`（実装の段で直す） |

`crates/areka/src/menu/` は変えない。着地のときに「スタートメニューに登録」の項目が先に在れば、その枠のファイルに条件を 1 つ足す（下の「申し送り」）。

## System Flows

### 起動の順（areka）

```mermaid
sequenceDiagram
    participant M as main
    participant P as package
    participant U as user_root layout
    participant W as write_failure
    participant L as log_file
    M->>M: panic_report install and log_history init
    M->>P: run
    P-->>M: PackageRun logged once
    M->>M: cli read and early returns
    M->>M: StartupInstall new
    M->>M: readonly engage
    M->>W: check_user_root
    W->>U: layout
    U-->>W: Layout
    alt unusable
        W-->>M: PersistFailure
        M->>M: stop_boot and exit code 1
    else usable
        M->>L: start
        M->>M: resolve_boot and the rest
    end
```

- `check_user_root` は `layout()` を呼ぶだけで、zip 版では必ず通る。`layout()` が走る時点は `log_file::start()` の直前で、今と実質同じ。記録はまだ溜めている間なので、ファイルに入る順も変わらない。
- 止めるときは `write_failure::stop_boot` を使い回す。ログのファイルはまだ無いので、理由は標準出力・プロセスの中の履歴・告知の「理由」の行に出る。
- `--help` と `--offline-dump` は判定だけして戻り、置き場を決めない。

### 置き場の決まり方

```mermaid
flowchart TB
    Start[Signals] --> Pkg{package is Msix}
    Pkg -->|no| Zip[existing decide body unchanged]
    Pkg -->|yes| Inside{either env var points inside install folder}
    Inside -->|yes| Bad
    Inside -->|no| Env{AREKA_USER_ROOT is absolute}
    Env -->|yes| EnvRoot[env folder]
    Env -->|no| Lad{LOCALAPPDATA is absolute}
    Lad -->|no| Bad[Unusable]
    Lad -->|yes| Local[Packages family LocalState]
    EnvRoot --> MakeEnv{exists or can be created}
    MakeEnv -->|yes| Ok[Layout with user root]
    MakeEnv -->|no| Bad
    Local --> Exists{folder exists}
    Exists -->|yes| Ok
    Exists -->|no| Parent{parent folder exists}
    Parent -->|no| Bad
    Parent -->|yes| MakeLocal{LocalState can be created}
    MakeLocal -->|yes| Ok
    MakeLocal -->|no| Bad
```

- MSIX 版の腕は winget の控えと「書けるか」を見ない。`-Register` のフォルダは書けるのがふつうなので、その答えで exe の隣へ倒れないため。
- 親の `Packages\<ファミリー名>` は OS が作る物なので、areka は作らない。親が無ければ、組んだ場所が違うと見て止める。親が在って `LocalState` だけが無ければ作る。
- 図の `Inside` は、`AREKA_USER_ROOT` と `AREKA_PROFILE_DIR` のどちらかが絶対パスで、入れ先か、その下を指すとき。何も作らないうちに見る。ログのファイルもまだ無い。
- 読み取りだけの起動は `Inside` を見ず、`Unusable` でも止まらない。
- 中継は、どの場合も作らない。`LocalState` が無いときと、`Inside` に当たるときは、控えなしで動く。

### ゴーストの切替（MSIX 版で、写しの要る切替先のとき）
今の切替は、受け付けた時点で今のゴーストへ別れを頼み、並行して写す。写しに失敗したと分かるころには今のゴーストが止まっていて、「今のゴーストを続ける」（3.4）を満たせない。そこで MSIX 版では、今のゴーストへ何も送る前に `accept_switch` の中で写す。

1. 写す要が無ければ、今のまま進む。
2. 写せたら、切替先のフォルダを写しに替えて今の道へ進む（後の `switch_copy::start` は「写す要なし」になる）。
3. 写せなければ `ghost_switch_copy_refused` を warn で残し、`SwitchVerdict::CopyRefused` を返す。予約は立てず、今のゴーストには何も届かない。

写しは UI スレッドで同期に行う。起きるのは、初めての起動で別のゴーストを選んだ利用者が、まだ写していない同梱のゴーストへ替えるときの 1 回だけ。既定への戻し（`switch_to_default`）も今は同期で写している。所要時間は `user_data_copied` の `ms` で測り、実機で 1 秒を超えたら背景の写しに替える（切替に待ちの段が 1 つ増える）。実機では `emo2` の写しが 149 ミリ秒と 172 ミリ秒だったので、同期のままにする（`verification/real-machine.md`）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 起動で 1 回判定し、変えない | SessionPackage | `package::run` | 起動の順 |
| 1.2 | 結果とパッケージの名前を 1 件 | PackageDetect | 記録 `package_run` | 起動の順 |
| 1.3 | 読めないときは warn と zip | PackageDetect | `ZipWhy::Unreadable` | — |
| 1.4 | 別のアプリの identity は zip | PackageDetect | `ZipWhy::Foreign` | — |
| 1.5 | 中継も同じ基準 | PackageDetect, BridgeConfig | `detect_package_run` | — |
| 2.1, 2.2 | 専用のフォルダをいつも使う | UserRootDecision | `decide` | 置き場の決まり方 |
| 2.3 | `%LOCALAPPDATA%\areka` に触らない | UserRootDecision, BridgeConfig | `Decision::Unusable`, `AppProfile::NoIdentity` | 置き場の決まり方 |
| 2.4 | 使える環境変数だけ効く。入れ先の中は使わない | UserRootDecision | `decide`, `env_inside_install` | 置き場の決まり方 |
| 2.5 | 使えないときと、環境変数が入れ先の中を指すときは、告知して終わる | UserRootDecision, BootGate | `check_user_root`, `UnusableRoot::InsideInstall` | 起動の順・置き場の決まり方 |
| 2.6 | 更新の後も続きから | UserRootDecision | ファミリー名には版が入らない | — |
| 2.7 | 中継も同じ置き場。環境変数が入れ先の中を指すときは控えなし | BridgeConfig, UserRootDecision | `locate_app_profile`, `env_inside_install` | 置き場の決まり方 |
| 2.8 | 置き場と理由を記録 | UserRootDecision | 記録 `user_data_layout` | — |
| 2.9 | identity の無い中継は控えなし | BridgeConfig | `AppProfile::NoIdentity` | — |
| 3.1 | 入れ先に書かない | InstallGuard, UserRootDecision | `refuses_install_folder`, `copy_or_refuse`, `is_same_or_below`, `env_inside_install` | 切替・置き場の決まり方 |
| 3.2 | 同梱のゴーストは写しで動かす | InstallGuard | 今の `copy_for_write` | — |
| 3.3 | `initial_install.nar` を見ない | StartupInstallGate | `initial_install_dir` | — |
| 3.4 | 写せなければ起こさない・切替は続ける | InstallGuard, BootGate | `CopyRefused`, `SwitchVerdict::CopyRefused` | 切替 |
| 4.1 | 確認を省いて起動し、記録する | RuntimeSkip | `RuntimeCheck::SkipPackaged` | — |
| 4.2 | 案内を出さない | RuntimeSkip | 今の `guide_wanted` | — |
| 4.3 | 起動に失敗したら簡易表示 | RuntimeSkip | 今の `StartFailed` の道 | — |
| 4.4 | 「無いふり」が勝つ | RuntimeSkip | `env::resolve` | — |
| 5.1, 5.2 | 設定例に別名の絶対パス | BridgeCommand | `bridge_command` | — |
| 5.3 | 別名が無いときの案内 | BridgeCommand | `BridgeCommand::view` | — |
| 5.4 | 別名の `areka` に起動オプション | — | 今の argv の読み | 実機の測り |
| 6.1, 6.2 | スタートメニューの項目の条件 | SessionPackage | `package::is_msix` | — |
| 7.1 | zip 版は今のまま | 全部 | zip の腕は今のコード | — |
| 7.2 | 同じ exe | 全部 | ビルドの分岐なし | — |
| 7.3 | 値を差し込む試験 | Testing Strategy | `PackageRun` | — |
| 7.4 | 実機の結果を記録 | 実機の測り | `verification/real-machine.md` | — |
| 7.5, 7.6 | 先に測り、違えば設計を直す | 実機の測り | `package_facts` | — |
| 8.1, 8.2, 8.3, 8.4, 8.5, 8.6 | 説明 | UserGuide | `dist/README.txt`・`book/src/` | — |

## Components and Interfaces

| Component | Layer | Intent | Req | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| PackageDetect | `areka-user-data` | identity を読み、判定し、記録する | 1.1–1.5 | kernel32 (P0) | Service |
| UserRootDecision | `areka-user-data` | MSIX 版の置き場を決め、入れ先の中を指す環境変数を断る | 2.1–2.8, 3.1 | PackageDetect (P0) | Service |
| SessionPackage | `areka-session` | プロセスに 1 つの判定と守りの側を配る | 1.1, 6.1 | PackageDetect (P0) | Service, State |
| BootGate | `areka-session` | 使えない置き場で起動を止める | 2.5, 3.4 | UserRootDecision (P0) | Service |
| InstallGuard | `areka-session`・`areka` | 入れ先への書き込みを断る | 3.1, 3.2, 3.4 | SessionPackage (P0) | Service |
| StartupInstallGate | `areka` | `initial_install.nar` を見ない | 3.3 | SessionPackage (P0) | Service |
| RuntimeSkip | `areka-reactor`・`areka` | 確認を省く | 4.1–4.4 | SessionPackage (P1) | Service |
| BridgeCommand | `areka-mcp`・`areka` | help に載せる中継のパス | 5.1–5.3 | SessionPackage (P1) | Service |
| BridgeConfig | `areka-mcp-bridge` | 控えの置き場 | 1.5, 2.3, 2.7, 2.9 | PackageDetect (P0) | Service |
| UserGuide | `dist/README.txt`・`book/src/`・`doc/msix-packaging.md` | 説明 | 8.1–8.6 | — | — |

### areka-user-data

#### PackageDetect（`package.rs`）

```rust
/// 自分のパッケージの名前。
pub struct PackageIdentity { pub full_name: String, pub family_name: String }

/// プロセスの判定の結果。
pub enum PackageRun {
    Msix(PackageIdentity),
    /// `in_package_folder`: exe の隣に `AppxManifest.xml` が在る。
    Zip { why: ZipWhy, in_package_folder: bool },
}

pub enum ZipWhy {
    NoIdentity,
    Foreign { full_name: String },
    Unreadable { call: &'static str, code: u32 },
}

/// OS の答え（値）。測りの道具も読むので公開する。
pub enum IdentityAnswer {
    None,
    Found { full_name: String, family_name: String, package_dir: PathBuf },
    Failed { call: &'static str, code: u32 },
}

pub fn read_identity() -> IdentityAnswer;                          // OS に聞くのはここだけ
pub(crate) fn judge(answer: IdentityAnswer, exe_dir: Option<&Path>, manifest_beside: bool) -> PackageRun;
pub fn detect_package_run(exe_dir: Option<&Path>) -> PackageRun;   // 読む → judge → 記録
pub fn package_data_dir(local_app_data: &Path, family_name: &str) -> PathBuf;

impl PackageRun {
    /// 試験と、identity を調べない呼び手のための「ふつうの zip」。
    pub const UNPACKAGED: PackageRun;
    pub fn identity(&self) -> Option<&PackageIdentity>;
}
```

- `GetCurrentPackageFullName` を長さ 0 で呼ぶ。`APPMODEL_ERROR_NO_PACKAGE` は `None`、`ERROR_INSUFFICIENT_BUFFER` は続きを読む、ほかは `Failed`。続きの 2 つの関数の失敗も `Failed`。
- `judge` は、exe のフォルダが `package_dir` そのものかその下なら `Msix`、そうでなければ `Foreign`。exe のフォルダが分からなければ `Foreign`。比べるのは下の `is_same_or_below`。
- 関数は覚えない。1 回だけ呼ぶのは呼び手の役目（areka は `package::run`、中継は `Config::from_env`）。

記録（文は ASCII）:

| event | レベル | いつ | 欄 |
|---|---|---|---|
| `package_run` | info（`Unreadable` だけ warn） | 判定のたびに 1 件 | `run`（`msix`／`zip`）・`why`・`package`・`call`・`code` |
| `package_folder_without_identity` | warn | `in_package_folder` が真の zip | `exe_dir`・`why` |

#### 同じか、その下か（`within.rs`）

```rust
/// `dir` が `outer` と同じか、その下か。どちらも在らなくてよい。
pub fn is_same_or_below(dir: &Path, outer: &Path) -> bool;
/// 今の copy.rs の比べ（部品ごと・大文字と小文字を区別しない・綴りだけを見る）。
pub(crate) fn is_within(inner: &Path, outer: &Path) -> bool;
```

- 両方のパスを同じ手順で揃える: 絶対にする → 在るいちばん深い親を `canonicalize` し、残りの部品をつなぐ → 頭の `\\?\`（`\\?\UNC\` は `\\`）を外す。その後 `is_within` で比べる。
- `canonicalize` に失敗した親は飛ばして 1 つ上を試す。どれも失敗したら、絶対にした綴りで比べる。
- 使う所は `judge`・`env_inside_install`・`areka-session` の `refuses_install_folder`。`copy_tree_atomic` の「写す元の中へは写さない」検査は綴りだけの今のまま（zip 版の動きを変えない）。

#### UserRootDecision（`lib.rs`・`establish.rs`）

足す値だけを示す。

```rust
pub struct Signals { /* 今の 4 つ */ pub package: PackageRun }
pub enum UserRootOrigin { Default, EnvVar, Package }
pub enum Reason { /* 今の 4 つ */ Package { family_name: String } }
pub enum Unlocatable { /* 今の 4 つ */ PackageFolderMissing { dir: PathBuf } }

pub enum Decision {
    Beside { .. }, UserRoot { .. }, Fallback { .. },   // 今のまま
    /// MSIX 版で場所を決められない。隣へは倒れない。
    Unusable { reason: Reason, error: Unlocatable },
}

/// 使えない利用者ごとの置き場（MSIX 版の起動だけ）。
pub enum UnusableRoot {
    Unlocatable(Unlocatable),
    CreateFailed { dir: PathBuf, error: String },
    /// 環境変数 `var` の値が入れ先か、その下を指す。
    InsideInstall { var: &'static str, dir: PathBuf },
}

pub struct Layout {
    pub user_root: Option<UserRoot>,
    pub reason: Reason,
    /// `Some` なら起動を続けない。zip 版と読み取りだけの起動では必ず `None`。
    pub unusable: Option<UnusableRoot>,
}

pub enum AppProfile { /* 今の 4 つ */
    /// 入れ先に居るのに、自分のパッケージの identity が無い。控えを置かない。
    NoIdentity,
}

/// MSIX 版で、絶対パスの AREKA_USER_ROOT・AREKA_PROFILE_DIR の順に見て、入れ先か、その下を指す最初の物。
/// zip 版と、exe のフォルダが分からないときは None。
pub(crate) fn env_inside_install(
    signals: &Signals, exe_dir: Option<&Path>, profile_env: Option<&OsStr>,
) -> Option<UnusableRoot>;

pub fn probe(exe_dir: Option<&Path>, package: &PackageRun) -> Signals;
pub fn establish(exe_dir: Option<&Path>, profile_env: Option<&OsStr>, package: &PackageRun) -> Layout;
pub fn establish_readonly(exe_dir: Option<&Path>, profile_env: Option<&OsStr>, package: &PackageRun) -> Layout;
```

- `decide` は頭で `signals.package` を見て分ける。`Zip` の腕は今の本体をそのまま呼ぶ。`Msix` の腕は「絶対パスの `AREKA_USER_ROOT` → `LocalState` → `Unusable`」。`Msix` の腕は `Beside` と `Fallback` を返さない。
- 空か相対の `AREKA_USER_ROOT` は、MSIX 版では error `user_root_env_unusable` を 1 件残して無いものとして扱う（`usable_profile_env` と同じ形）。
- `probe` は `Msix` のとき、winget の控えと「書けるか」を調べない（控えが在るときに調べない今の形と同じ）。
- `create`: 場所が `Package` のフォルダは、在ればそのまま使う。無ければ、親が在るときだけ 1 段（`create_dir`）作り、作れなければ `CreateFailed`。親も無ければ `UnusableRoot::Unlocatable(PackageFolderMissing)` で、`dir` は `LocalState` のパス。`AREKA_USER_ROOT` のフォルダは今と同じく作り、作れなければ MSIX 版では `CreateFailed`、zip 版では今の「隣で続ける」。
- `establish_from` は、`decide` の後・`create` と `migrate` の前に `env_inside_install` を呼ぶ。`Some` なら error を残し、`user_root: None` と `unusable` を返して、何も作らない。`AREKA_USER_ROOT` が使える値でも、`AREKA_PROFILE_DIR` が入れ先の中なら止める（逆も同じ）。`decide` は綴りだけで決める純粋な関数のままにする。
- `establish_readonly`: `env_inside_install` は呼ばない。`Unusable` は error を残し、`user_root: None`・`unusable: None` を返す。何も書かない走りなので止めない。
- `locate_app_profile`: 頭で `in_package_folder` が真の zip を見て、環境変数より先に `NoIdentity` を返す。次に `env_inside_install` を見て、当たれば error を残して `Unlocatable` を返す（`AREKA_PROFILE_DIR` の値を使う段より前）。`Decision::Unusable` も `Unlocatable`。`LocalState` が無ければ、親の有無によらず今の `RootMissing`。
- 記録 `user_data_layout` は、MSIX 版で `reason="package"`・`origin="package"`（`AREKA_USER_ROOT` なら `env_var`）になる。`Unusable` の error は今の `user_root_unavailable` を使い、文を「隣で続ける」でない物に分ける。`InsideInstall` も同じ event で、`error="env_inside_install"` と環境変数の名前・値を載せる。並びの記録（`roots/report.rs`）の印は環境変数かどうかだけを見るので、MSIX 版でも `default` と出る。置き場の理由は `user_data_layout` で見る。
- `app_profile_dir` は `unusable` が `Some` の `Layout` に `None` を返す。

**Risks**: `Layout` と `Signals` を直に組む試験が組み立てに失敗する。直すのは欄と腕を足すことだけで、期待する値は変えない。

### areka-session

#### SessionPackage（`package.rs`）

```rust
pub use areka_user_data::PackageRun;

pub fn run() -> &'static PackageRun;     // OnceLock。exe のフォルダは exe_location から
pub fn is_msix() -> bool;

/// 入れ先を守るか。
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub enum InstallSide {
    /// 守らない（zip 版・読み取りだけの起動）。
    Open,
    /// `dir`（入れ先）の中を使う答えを断る。
    Sealed { dir: PathBuf },
}
pub fn install_side() -> InstallSide;              // readonly::is_on() なら Open
pub fn install(world: &mut World);                 // main から 1 回
pub fn side_of(world: &World) -> InstallSide;      // 据えていなければ Open

/// `<LOCALAPPDATA>\Microsoft\WindowsApps\areka-mcp-bridge.exe`。
/// `LOCALAPPDATA` が使えなければファイル名だけ。
pub fn alias_path(local_app_data: Option<&OsStr>, exe_name: &str) -> PathBuf;
```

- World の中の守りは `side_of(world)` を読む。試験は自分の World に `Sealed` を足す（`ReadOnlyRun` と同じ形）。
- 読み取りだけの起動を `Open` にすることで、3.2・3.4 の除外を 1 か所で済ませる。3.3 は `is_msix()` を見るので、読み取りだけの起動にも当たる。

#### BootGate（`write_failure.rs`）

```rust
/// main が readonly::engage の後・log_file::start の前に 1 回呼ぶ。
pub fn check_user_root() -> Result<(), PersistFailure>;
pub(crate) fn check_user_root_of(layout: &Layout) -> Result<(), PersistFailure>;
```

- `unusable` を `PersistFailure { scope: App, dir, keys: vec![], cause }` に直す。場所の分かる物（`PackageFolderMissing`・`CreateFailed`・`InsideInstall`）は `dir: Some` と `cause: Io(理由の文)`、分からない物は `dir: None` と `NoRoot`。
- `InsideInstall` の理由の文は「環境変数 <名前> が areka の入れ先の中を指しています。入れ先の中は使えません。」。告知の「置き場」にはその値が出る。続く「直し方」の行は今の文のままで、置き場の変え方は説明書の「■ 記憶の置き場」へ案内する。
- 告知の題と直し方の行は今の `AlertScene::MemoryWrite`（`moment: Boot`）のまま。新しい文面を作らない。
- `AREKA_PROFILE_DIR` が使えても、利用者ごとの置き場を使えなければ止める。ゴーストの写しを置く所が無いため。

#### InstallGuard（`roots/user_root.rs`）

```rust
/// 入れ先を使う答えを断った。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyRefused {
    /// 断ったフォルダ（入れ先の中）。
    pub dir: PathBuf,
    /// 写し先（`<利用者ごとの置き場>\<ghost など>\<フォルダ名>`）。告知の「置き場」に載せる。
    pub to: PathBuf,
}

/// Sealed で、並びに利用者ごとの置き場の印が在り、`dir` が入れ先と同じかその下なら真。
/// 真なら error `install_folder_refused` を 1 件残す。
pub fn refuses_install_folder(side: &InstallSide, roots: &BasewareRoots, dir: &Path) -> bool;

/// 今の copy_for_write を呼び、答えを refuses_install_folder に掛ける。Open なら必ず Ok。
pub fn copy_or_refuse(
    side: &InstallSide, roots: &BasewareRoots, exe_dir: Option<&Path>, kind: StoreKind, dir: &Path,
) -> Result<PathBuf, CopyRefused>;

/// 起動の解決へ渡す本番の口。読み取りだけなら今の copy_unless_readonly（写さない）、
/// ほかは `package::install_side()` を読んで copy_or_refuse を呼ぶ。
pub fn writable_ghost(roots: &BasewareRoots, dir: &Path) -> Result<PathBuf, CopyRefused>;
```

- 比べ方は `is_same_or_below`。`copy.rs` の非公開の `refuse_inside`（写す元の中へ写すのを断る）とは別の守りなので、名前を分けた。
- 並びに印が無いのは `AREKA_ROOT` を設定したときだけ（MSIX 版で置き場が使えなければ、もう止まっている）。要件 3.1 の対象外が、この 1 つの条件で表せる。
- `copy_or_refuse` は `Open` でも写すので、読み取りだけの起動では呼ばない。`writable_ghost` と `switch_to_default` は、先に読み取りだけかを見て今の `copy_unless_readonly` へ分ける。`accept_switch` は `Sealed` のときだけ先に写すので、zip 版と読み取りだけの起動では今の順のまま。
- 写しに失敗した理由は、`install_folder_refused` の前に `copy_for_write` が残す `user_data_copy_failed` にある。
- 環境変数で決めた置き場そのものが入れ先の中のときは、この守りより前に、UserRootDecision と BootGate が起動を止める。

守りを通す所:

| 所 | 今の失敗のときの動き | MSIX 版での動き |
|---|---|---|
| 起動のゴースト（`resolve_boot_with` の `prepare_ghost`） | 元のフォルダで続ける | `AlertScene::MemoryWrite`（Ghost・Boot）を返す。告知の「置き場」は `CopyRefused.to`。「直し方」が入れ先を指さないようにするため。`main` が告知し、終了コード 1 |
| 位置の引数・`--ghost` の絶対パスで入れ先の中を指した起動 | 写さずに起こす | `install::startup::resolve_boot` が決まったゴーストを `refuses_install_folder` に掛け、上と同じに止める。「置き場」は同じ名前の写し先、「理由」は「入れ先のゴーストは直に起こせません」と断ったフォルダ |
| 起動のときの復元の 2 体目以降（`restore_dirs`） | 元のフォルダで起こす | `restore_skipped`（`reason="copy_refused"`）で飛ばす |
| 切替（`accept_switch`） | 元のフォルダから起こす | 先に写し、だめなら `SwitchVerdict::CopyRefused`。今のゴーストを続ける |
| 切替先が壊れていて既定へ戻す（`switch_to_default`） | 元のフォルダから起こす | `side_of(world)` と `copy_or_refuse` で写す（読み取りだけなら写さない）。断られたら今の「既定ゴーストを起こせなかった」致命の道へ。前のゴーストはもう降りているので、続ける相手が居ない |
| 呼び出し・引数の 2 体目（`boot_extra_seat_with`） | 元のフォルダから起こす | 起こす直前に `refuses_install_folder`。`BootFailed` を返し、呼んだゴーストは続く。`switch_copy.rs`（冒頭の説明を除く）と `ghost_call.rs` は変えない |
| 入れる（`CatalogDestinations` の 3 つの答え） | 元の根へ書く。先頭の根が消えていれば次の根へ書く | 答えが入れ先なら、在りえない根（空のパス）を返す。`areka-nar` は在らない根を断るので、`fileio` の失敗としてゴーストへ伝わる |
| 更新（`prepare_target`） | 元のフォルダを更新する | `TargetSpec` に `in_install_folder` の印を付け、エイリアスを断る今の道（`refuse_alias`）で `readonly` の失敗にする。記録の `reason` は `install_folder`、文は「パッケージの入れ先の対象なので、更新しません」。エイリアスのときの記録は変えない。通信も書き込みもしない |

- `CatalogDestinations` と更新の `worker` は、`exe_dir` と同じ形で `InstallSide` を欄に持ち、試験が差し替える。
- `alias_overlap` の「写しに失敗すれば元へ書くので元も見る」は、そのままで害が無いので触らない。
- 同梱のバルーンは今と同じく、表示するだけなら入れ先から読む。

### areka

#### StartupInstallGate（`install/startup.rs`）
```rust
/// 見るフォルダ。MSIX 版なら None（ファイルが在れば info `initial_install_ignored` を 1 件）。
fn initial_install_dir(msix: bool, exe_dir: Option<PathBuf>) -> Option<PathBuf>;
```
`StartupInstall::new` がこれを通して `new_with` へ渡す。`exe_dir` が `None` なら見ない決まりは既に在る。`--install` は今のまま働く。

#### RuntimeSkip（`areka-reactor` の `api.rs`・`runtime_check.rs`・`reactor_thread/mod.rs`、`areka` の `reactor/env.rs`）
```rust
pub enum RuntimeCheck { Os, PretendAbsent, /** パッケージの依存で結ばれているので確かめない。 */ SkipPackaged }
pub(crate) enum RuntimeReport { /* 今の 4 つ */ Skipped }
pub(crate) fn resolve(runtime: Option<&OsStr>, trial: Option<&OsStr>, msix: bool) -> ReactorEnv;
```
- `resolve` の優先: `AREKA_REACTOR_RUNTIME=absent` → `PretendAbsent`。ほか（未設定・空・読めない値）→ `msix` なら `SkipPackaged`、違えば `Os`。
- `drive` は `Skipped` を `Present` と同じく先へ進める。記録は `reactor_runtime_check`（`outcome="skipped"`・`required`）の info 1 件。
- 入口が失敗したときは今の `StartFailed(EntryFailed)` の道で簡易表示のメニューへ移り、案内は出ない。
- zip 版の起動が別のアプリの identity を持つとき（1.4）は `Os` のまま。`check_os()` が先に依存を足し、その寿命はプロセスの終わりまでなので、上流が省いても WinUI は起きる見込み（未確認）。

#### BridgeCommand（`areka-mcp` の `bridge_command.rs`、`areka` の `cli/listen.rs`）
```rust
// areka-mcp
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeCommand {
    /// areka.exe の隣（今の形）。
    Beside(PathBuf),
    /// 起動用の別名。在るかはページを開くたびに見る。
    Alias(PathBuf),
}
pub(crate) enum BridgeView<'a> { Path(&'a Path), AliasMissing(&'a Path) }
impl BridgeCommand {
    /// `exists` は本番では symlink_metadata（リンクを辿らない）。
    pub(crate) fn view(&self, exists: impl FnOnce(&Path) -> bool) -> BridgeView<'_>;
}
pub fn start(candidates: &[u16], registry: ToolRegistry, bridge: Option<BridgeCommand>) -> McpServer;
pub(crate) fn help_html(port: u16, bridge: Option<BridgeView<'_>>) -> String;

// areka の cli/listen.rs
pub(crate) fn bridge_command(msix: bool, exe: Option<&Path>, local_app_data: Option<&OsStr>) -> Option<BridgeCommand>;
```
- `None` は、今と同じく中継の場所が分からないとき。引数を `Option` のままにするので、`None` を渡す今の呼び手（`real-run-kit`・中継と `areka-mcp` の試験）は直さなくてよい。
- `Path` と `None` の HTML は今と 1 字も変えない。`AliasMissing` は、設定例に別名のパスを載せ、設定例の下に「Windows の「設定」で「アプリ実行エイリアス」を開き、`areka-mcp-bridge.exe` を有効にしてください」を足す。画面の名前は実機で確かめた（M12、`verification/measure.md`）。
- `dispatch::help` が要求のたびに `view` を呼び、`AliasMissing` なら warn `bridge_alias_missing` を残す。読むのはファイルの属性 1 件だけで、`mcp` のスレッドを塞がない。
- 別名のファイルは大きさ 0 の再解析ポイントで、開くと断られるという報告があるので、開かずに属性だけを見る。

### areka-mcp-bridge

#### BridgeConfig（`config.rs`）
- `from_env` は exe のフォルダで `detect_package_run` を 1 回呼び、`probe(areka_dir, &run)` で `Signals` に入れる。`areka_dir` を隣の `areka.exe` で絞る今の形は変えない。
- `locate_app_profile` が `NoIdentity` を返したら、今の「隣の答えが `Ready` でなければ控えなし」の道で `cache_dir` が `None` になる。`AREKA_PROFILE_DIR` が在っても読み書きしない。
- 記録は `log_without_cache` に腕を 1 つ足す: warn `"[bridge] this copy sits in a package folder but runs without its package identity; running without the cache"`（`reason="no_package_identity"`）。ASCII だけ。
- 中継の環境変数が入れ先の中を指すときは、`Unlocatable` の今の道で控えなしになる。理由は `user_root_unavailable` の error に出て、続けて今の warn が控えなしで動くことを残す。見るのは中継のプロセスの環境変数で、areka のものとは別。
- identity を持つ中継は `LocalState\profile\areka\mcp-bridge` に控えを置く。areka がまだ 1 度も起きていなければ、今の `RootMissing` などの道で控えなしになる。
- Store 版の Claude Desktop が起こした中継が Claude の identity を受け継いでいても、`Foreign` かつ `in_package_folder` なので同じく控えなしになる。

### UserGuide（`dist/README.txt`・`book/src/`・`doc/msix-packaging.md`）

`user-manual-book` の着地で、くわしい説明はマニュアル（`book/src/`）へ移った。要件 8.6 のとおり、説明は同じ内容の章に書く。`dist/README.txt` に残るのは、ネットにつながらない所でも要る「記憶の置き場」と「原因を調べるとき」だけ。

| 書く所 | 足すこと | Req |
|---|---|---|
| `dist/README.txt` の「記憶の置き場」と、`usage-folders.md` の「利用者ごとの置き場」「記憶の場所」 | 「Microsoft Store から入れたとき」の段: areka の記憶・ゴーストの写し・中継の控えの場所（`%LOCALAPPDATA%\Packages\<areka のパッケージの名前>\LocalState\` の下）、zip 版・winget 版と分けて持ち、引き継がないこと | 8.1, 8.3 |
| 同じ段と、`install.md` の「外した後に残る物」 | アンインストールで記憶と入れたゴースト・バルーンが消えること。残すには、先に areka を終了して `LocalState` のフォルダを別の場所へ写す。「リセット」でも消えると実機で分かったので、それも書く（`verification/real-machine.md`） | 8.2 |
| `dist/README.txt` の「記憶の置き場」の「変え方」と、`usage-folders.md` の「場所を変える」 | 置き場を変えるには、環境変数 `AREKA_USER_ROOT` に書けるフォルダの絶対パスを設定すること。`AREKA_PROFILE_DIR` だけでは、専用のフォルダが使えないときに起動しないこと。2 つとも areka の入れ先の中は指せず、指すと起動しないこと | 2.4, 2.5, 8.1 |
| `dist/README.txt` の「原因を調べるとき」と、`trouble.md` の「記録のファイル」の「場所」 | MSIX 版の `logs` の場所 | 8.1 |
| `options.md` の「`initial_install.nar` を置いておく」 | `initial_install.nar` は zip 版と winget 版だけで働くこと | 8.4 |
| `claude-desktop.md` の「設定例をコピーする」と「控えのファイル」 | MSIX 版では更新しても設定を書き直さなくてよいこと。別名が切れているときは help のページに直し方が出ること。控えのフォルダの表に MSIX 版の行 | 8.1, 8.5 |
| `doc/msix-packaging.md` 4 章（開発者向け） | 「起動して確かめる」の警告と置き場の表、「外す」の説明を、`LocalState` を使い `%LOCALAPPDATA%\areka` に触らない動きに合わせる。環境変数で試し用のフォルダを指す手順は残す | `msix-package-build` の申し送り |

ストア版のパッケージの名前は、ストアへ出すまで決まらない。利用者向けの文では、名前の所を「areka のパッケージの名前」と書く。

## Error Handling

| 失敗 | 扱い | 利用者に見える物 |
|---|---|---|
| identity を読めない | warn・zip 版の起動 | 無し |
| パッケージのフォルダ（`LocalState` の親）が無い・`LocalState` か `AREKA_USER_ROOT` を作れない・`LOCALAPPDATA` が使えない | error・起動を止める・終了コード 1 | 今の「記憶を書けないので…」の告知 |
| `AREKA_USER_ROOT` か `AREKA_PROFILE_DIR` が入れ先か、その下を指す | error・何も作らずに起動を止める・終了コード 1。読み取りだけなら続ける。中継は控えなし | 同上。理由に環境変数の名前が出る |
| 記憶の置き場に書けない（置き場は在る） | 今の `check_boot` | 同上 |
| 同梱のゴーストを写せない（起動） | error・起動を止める | 同上 |
| 同（切替） | warn・切替をやめる | 今のゴーストが続く |
| 同（入れる・更新） | error・その 1 件の失敗 | 今の失敗のイベント |
| WinUI が起きない | error | 簡易表示のメニュー |
| 別名が無い | warn | help のページに有効にする方法 |
| `areka.exe` が入れ先に居るのに identity が無い | warn・zip 版の起動 | 無し（決めたことの 2） |

個人の情報は増えない。`package_run` に出るのはパッケージの名前だけ。

## 実機の測り

### 最初のタスク（ほかの実装より先・7.5）
1. 束縛と `package.rs` の OS の口だけを作り、`examples/package_facts.rs` を足す。この道具は公開の `read_identity`・`detect_package_run`・`package_data_dir` を呼び、判定の答え・`current_exe()`・`GetCurrentPackagePath`・組んだ `LocalState` と在否・別名のパス 2 通り（`WindowsApps` の直下と、その下のファミリー名のフォルダ）・今のフォルダを、標準エラーへ 1 行ずつ出す。引数 `--write` を付けたときだけ、`LocalState` と `%TEMP%` に試しのファイルを 1 つずつ置く。
2. `target\package-facts\` に、`package_facts.exe` を `areka.exe` と `areka-mcp-bridge.exe` の 2 つの名前で置く。マニフェストと絵は、`tools/msix-common.ps1` の `New-MsixManifest`（雛形は `dist/msix/AppxManifest.template.xml`）と `New-MsixAssets` で、手元用の Identity と版 `0.0.1.0` を渡して作る。`makeappx.exe` で包み、`tools/msix-local.ps1` の `sign` と `install` で入れる。使ったマニフェストの文は `verification/measure.md` に写す。
3. ふつうの端末から別名で起こす。Claude の中の端末は使わない。Claude Desktop もパッケージのアプリなので、identity と書き込み先の回され方が結果に混ざるおそれがある。M8 は、`GetCurrentPackagePath` の下の exe を別名を通さずに起こして見る。Claude Desktop の設定に別名のパスを書き、中継の名前の方を起こしてもらい、Claude Desktop の記録から標準エラーを写す。
4. 下の表の「先」の行を埋める。違いがあれば、要件 7.6 のとおり設計を直してから進む。

包む所と署名まではエージェントが行う。証明書をこの PC の信頼に足す `certutil`（管理者の窓。`doc/msix-packaging.md` 3 章）・端末から起こすこと・Claude Desktop の操作は開発者が行う。測り終えたら `msix-local.ps1 remove` で外す。証明書は 6.2 でも使うので、6.2 が終わるまで残す。

`Add-AppxPackage -Register` は使わない。開発者の PC は開発者モードが切れていて（2026-12-26 に確かめた）、登録したフォルダは `WindowsApps` の下でないので、M2・M3・M8 が本番と同じ答えになるか分からないためである。

### 仮の答えと、外れたら直す所

「先」は最初のタスク、「後」は実装の後に測る。測った結果は、「先」の行が `verification/measure.md`、「後」の行が `verification/real-machine.md` にある。「骨組み」が「変わる」の行は、外れたら実装を止めて開発者に報告する。

| 番号 | 測ること | いつ | 仮の答え | 外れたら直す所 | 骨組み |
|---|---|---|---|---|---|
| M1 | 端末の別名から起こした `areka.exe` が identity を持つ | 先 | 持つ | 直す所が無い（MSIX 版の土台が成り立たない） | 変わる |
| M2 | 別名から起こした exe の `current_exe()` が、入れ先の本当のパスを返す | 先 | 返す。測った: 入れ先のパスが返った（`verification/measure.md`） | 別名のパスが返るなら、`exe_location` が `Msix` のとき `GetCurrentPackagePath` を使う。`judge` も exe のフォルダで比べられない | 変わる |
| M3 | 本当の入れ先が `GetCurrentPackagePath` の下にあると判る | 先 | 判る | `is_same_or_below` だけ | 変わらない |
| M4 | 組んだ `LocalState` が、`ApplicationData` の LocalFolder と同じ場所か。入れた直後に親の `Packages\<ファミリー名>` が在るか。`LocalState` を消して自分で作り直した後も、LocalFolder が同じ場所を指すか | 先 | 同じ・在る・指す | 形が違うだけなら `package_data_dir`。親が無いなら `create` の条件。作り直した物が使えないなら、作らずに止める形へ | 変わらない。WinRT でしか取れないなら変わる |
| M5 | `LocalState` へ書いた物が、エクスプローラーで同じ場所に見える | 先 | 見える | 置き場の決め方を見直す | 変わる |
| M6 | Claude Desktop（Store 版と、そうでない版）が別名のパスで中継を起こせる | 先 | 起こせる。測った: パッケージ版は起こせた。そうでない版は測っていない（`verification/measure.md`） | `alias_path` と help の文。どのパスでも起こせないなら 5.1 の要件を直す | 起こせないなら変わる |
| M7 | そのときの中継が、areka の identity を持つ | 先 | 持つ | 持たなければ控えなし（2.9）で動く。コードは直さず、1.5・2.7 の書き方と説明書を直す | 変わらない |
| M8 | identity の無いプロセスから、隣の `AppxManifest.xml` が見える | 先 | 見える | `manifest_beside` の見方（フォルダの名前など） | 変わらない |
| M9 | 別名のファイルが `%LOCALAPPDATA%\Microsoft\WindowsApps\` の直下に在り、属性を読め、切ると消える | 先 | 在る・読める・消える。測った: 属性を読め、設定で切ると直下の物が消えた（`verification/measure.md`） | `alias_path` と `BridgeCommand::view` | 変わらない |
| M10 | マニフェストの依存だけで WinUI が起きる。「無いふり」以外で案内が出ない | 後 | 起きる・出ない | `SkipPackaged` をやめて `Os` に戻す（`env::resolve` の 1 か所）か、マニフェストの依存の版 | 変わらない |
| M11 | 補助の exe が入れ先から起き、ゴーストが話す | 後 | 起きる | `process_host.rs` の起こし方。補助を写して起こす形になるなら広がる | 変わりうる |
| M12 | 「アプリ実行エイリアス」の画面の名前 | 後 | その名前。測った: 同じ（`verification/measure.md`） | help の文だけ | 変わらない |
| M13 | 別名から起こしたときの今のフォルダ（`--install` の相対パス） | 先 | 端末の今のフォルダ | 説明書に「絶対パスで書く」と足す | 変わらない |
| M14 | `--help` で入れ先の `README.txt` が開く | 後 | 開く | `cli/help.rs` で一時フォルダへ写して開く | 変わらない |
| M15 | `%TEMP%` に書いた物がエクスプローラーで見える | 先 | 見える | panic の知らせの置き場。直すかは開発者に聞く | 変わらない |
| M16 | アンインストールと「リセット」で `LocalState` が消える | 後 | どちらも消える。測った: どちらもフォルダごと消えた（`verification/real-machine.md`） | 説明書だけ | 変わらない |
| M17 | 版を上げた後も、記憶と別名が使える | 後 | 使える。測った: 記憶と 2 つの別名が使えた（`verification/real-machine.md`） | 記憶の置き場と別名の決め方を見直す | 変わる |
| M18 | 同梱のゴーストの写しに掛かる時間 | 後 | 1 秒より短い。測った: `emo2` は 149・172 ミリ秒（`verification/real-machine.md`） | `accept_switch` の写しを背景に出す。切替に待ちの段が 1 つ増える | 切替の中だけ変わる |

M4 の LocalFolder は、測りの道具に WinRT の束縛を足さず、PowerShell から `Windows.Management.Core.ApplicationDataManager` の `CreateForPackageFamily` で読む（この読み方で、組んだ `LocalState` と一致した。`verification/measure.md`）。

7.4 の 9 項目は、この表の結果と通しの確かめを合わせて `verification/real-machine.md` に書く。`%LOCALAPPDATA%\areka` の有る PC と無い PC は、フォルダを一時に改名して作る。

## Testing Strategy

どの試験も本物の identity・`%LOCALAPPDATA%`・入れ先に触らず、`PackageRun` と `target\` の下のフォルダを渡す。

### Unit Tests
- `judge`: identity なし・自分・自分のフォルダの下・別のアプリ・読めない・exe のフォルダ不明・大文字小文字だけの違いの 7 通りと、`AppxManifest.xml` の有無（1.1, 1.3, 1.4, 2.9）。
- `is_same_or_below`: 同じ・下・外・相対パス・`\\?\` 付き・短い名前（短い名前を作らないドライブでは、その旨を出して飛ばす）・ジャンクション経由・名前の頭だけ同じ隣のフォルダ（`pkg` と `pkg2`）・まだ無いフォルダ・大文字小文字だけの違い（1.4, 3.1）。
- `detect_package_run` の記録: 3 つの結果で `package_run` がちょうど 1 件、読めないときだけ warn、文が ASCII（1.2, 1.3）。
- `decide`（MSIX）: 環境変数が絶対・空・相対・無しの 4 通りと、`LOCALAPPDATA` の絶対・無し・相対の組。winget の控えが在っても、書ける・書けない・分からないのどれでも答えが同じ。`Beside` と `Fallback` が 1 度も出ない（2.1, 2.2, 2.4, 2.5）。
- `decide`（zip）: 今の試験を、期待する値を変えずに通す（7.1）。
- `env::resolve`: `absent`・未設定・読めない値 × MSIX か zip（4.1, 4.4）。
- `bridge_command` と `help_html`: MSIX 版の設定例が別名の絶対パスで、入れ先のパスを含まない。別名の有る・無しでページが変わり、同じ `BridgeCommand` で無しから有りに変えると次の表示で案内が消える。`Beside`・`None` の HTML は、変更の前に作った全文の控えと一致する（5.1, 5.2, 5.3, 7.1）。
- `initial_install_dir`: MSIX 版で `None`、zip 版でそのまま（3.3）。

### Integration Tests
- `establish_from`（MSIX）: 偽の `LOCALAPPDATA` に `areka\` を置いた木と置かない木で、答えが同じで、`areka\` の木が前後で変わらない（2.2, 2.3）。親は在るが `LocalState` が無いときは、作って使う（2.1）。親も無い・`LocalState` の名前のファイルが在る・`AREKA_USER_ROOT` の親がファイル、の 3 つは `unusable` になり、フォルダが 1 つもできない（2.5）。
- 環境変数が入れ先の中（MSIX）: `AREKA_USER_ROOT` と `AREKA_PROFILE_DIR` のそれぞれで、入れ先そのもの・その下のまだ無いフォルダ・ジャンクション経由を指すと `InsideInstall` になり、入れ先の木も偽の `LOCALAPPDATA` の木も変わらない。片方が正しい値でも止まる。名前の頭だけ同じ隣のフォルダは使える。`establish_readonly_from` は `unusable` が `None` で、木が変わらない。`locate_app_profile` は `Unlocatable` で、中継の `cache_dir` が `None`。zip 版の `Signals` では今と同じ答え（2.4, 2.5, 2.7, 3.1, 7.1）。
- `check_user_root_of`: `LOCALAPPDATA` が使えない・パッケージのフォルダが無い・作れない・環境変数が入れ先の中、の 4 種が、題と理由の入った告知の文になる。最後の物は環境変数の名前を含む。zip 版の `Layout` は必ず通る（2.5）。
- `locate_app_profile`: MSIX 版で areka の `establish_from` と同じ記憶の置き場になる（2.7）。`LocalState` が無いときは、親が在っても `RootMissing` で、何も作らない。identity の無い中継は、`AREKA_PROFILE_DIR` が在っても `cache_dir` が `None` で、控えを使わない理由の記録（`reason="no_package_identity"`）が 1 件（2.9）。判定の側の `package_folder_without_identity` は別に出る。
- 守りの 1 段: 写しを失敗させた木（行き先の親をファイルにする）で `Sealed` は `Err`・`Open` は元のフォルダ。並びに印が無ければ `Ok`。位置の引数で入れ先のゴーストを相対パス・`\\?\` 付き・ジャンクション経由で指しても断る（3.1, 3.4）。
- `resolve_boot_with_env` に断る `prepare_ghost` を渡し、`AlertScene::MemoryWrite` になる。復元の 2 体目だけが断られたら 1 体目は起きる（3.4）。
- `accept_switch` に `Sealed` の World を渡し、写せないときに kanade へ何も届かず予約も立たない。写せたときは写しのフォルダで予約が立つ。読み直しと上書きの切替は写しの試みをしない（3.2, 3.4）。
- `switch_to_default` に `Sealed` の World を渡し、写せないときに入れ先のゴーストを起こさず致命へ進む（3.1）。読み取りだけの World では、今と同じく写しが 1 つもできない（7.1）。
- 入れる・更新: `Sealed` で写しに失敗しても、先頭の根が消えていても、入れ先の木が前後で変わらない。更新の記録の `reason` が、入れ先なら `install_folder`、エイリアスなら今のまま（3.1）。
- `drive` に `SkipPackaged` を渡し、OS に聞かず先へ進み、`outcome="skipped"` が 1 件。入口が失敗したら `StartFailed` で、`guide_wanted` が偽（4.1, 4.2, 4.3）。
- `main.rs` の本文で、判定 → `readonly::engage` → `check_user_root` → `log_file::start` の順と、それぞれ 1 回だけの呼び出しを固定する（1.1, 2.5）。

### E2E
- 今の実機の試験（`smoke_boot_loop_exit`・`startup_install_real_run`・`reactor_real_run` など）を、期待する値を変えずに通す（7.1, 7.2）。前の 2 本は `--ignored gui_` を付けないと 1 本も走らず、`reactor_real_run` は環境変数 `AREKA_REACTOR_REAL_RUN=1` が無いと素通りして緑になる。走った本数も結果に書く。
- MSIX 版の通しは、`verification/real-machine.md` の手順で人が行う（7.4）。

## 実装の順
1. 最初の測り（束縛・OS の口・`package_facts`）。結果で止まるか進むかを決める。
2. `areka-user-data`（判定と置き場）。ほかの全部がこれを待つ。
3. `areka-session`（SessionPackage・BootGate・InstallGuard）と `main.rs`。
4. 並べて進められる: `areka-reactor`／`areka-mcp`／`areka-mcp-bridge`／`install` と `update`。`areka-reactor` と `areka-mcp` は公開の型だけを先に決めれば 2 を待たない。`cli/listen.rs`・`reactor/env.rs` の結線は 3 の後。
5. 説明書・`structure.md`・実機の確かめ。

## 申し送り
この spec の文書にだけ残す。相手の文書は、相手の段で直す。

- **`msix-package-build`**（2026-12-25 着地。別名は中継を別の Application にする形になり、`desktop4:Subsystem` は要らないと分かった。exe の並び・別名・`MinVersion` は、雛形のとおりに出来ている）:
  - exe と `AppxManifest.xml` をパッケージの根に並べる。中継の控えの判断が、この並びに頼る。
  - 別名 `areka.exe` と `areka-mcp-bridge.exe`。1 つの Application に別名を 1 つしか書けないなら中継を別の Application にし、スタートメニューに出さない指定を付ける（6.1 の「1 つだけ」）。中継は標準入出力で話すので、別名の宣言に `desktop4:Subsystem` が要るかを確かめる。
  - Windows App Runtime の `MinVersion` は `REQUIRED_RUNTIME` と同じにする。MSIX 版は自分で版を確かめないため。
  - 中身の許可表に `initial_install.nar` を足さない。zip の許可表に `AppxManifest.xml` を足さない。
  - 自己署名の版とストアの版は発行者が違い、ファミリー名も違うので、記憶は共有されない。両方を入れると別名は後から入れた方に付く。
- **`msix-notification-listener`**: 拾い方は `areka_session::package::is_msix()` で選ぶ。別のアプリの identity を持つ起動は zip 版の扱いで、ポーリングになる。
- **`start-menu-entry`**: 「スタートメニューに登録」の項目を足すとき、`areka_session::package::is_msix()` が真なら項目を計画に入れない（6.1）。先に着地していれば、この spec が同じ条件を足す。
- **`double-boot-guard`**: 見張りの単位の `default_app_profile_dir()` は、MSIX 版では `LocalState\profile\areka` になる。見張りは `check_user_root` より後に置く（前だと、使えない置き場で名前を作る）。MSIX 版のプロセスが作る名前つきの物が、zip 版から見えるかは調べていない。置き場が違うので、この spec の範囲では見えなくても困らない。

## Open Questions / Risks
未決の項目は無い。

### 設計の議論で決めたこと（2026-12-23・開発者が推奨案で承認）
1. `AREKA_USER_ROOT` か `AREKA_PROFILE_DIR` が MSIX 版の入れ先の中を指すときは、何かを作る前に起動を止める。読み取りだけの起動は止めず、中継は控えなしで動く（2.4・2.5・2.7）。
2. 入れ先から直に起こした `areka.exe` が identity を持たないときは、zip 版の起動として動かし、warn `package_folder_without_identity` を残す。このとき `%LOCALAPPDATA%\areka` を使い、書ける `-Register` のフォルダでは入れ先にも書きうる。要件 3.1 は「MSIX 版の起動」に限っているので、違反ではない。
3. MSIX 版の切替の前の写しは同期で行う。M18 で 1 秒を超えたら背景に出す。実機では超えなかった。

### 今のコードとの突き合わせ（2026-12-26・開発者が推奨案で承認）
設計が触る型と関数は、どれも同じ形で在った。要件は変えていない。直したのは次の 6 つ。

1. 最初の測りは `-Register` をやめ、署名したパッケージで行う。
2. 説明を `dist/README.txt` と `book/src/` に書き分ける。
3. `doc/msix-packaging.md` 4 章の直しを足した。
4. 実機の試験の走らせ方を書いた。
5. 実機の確かめを、着地した `package.ps1 -Msix` と `msix-local.ps1` で行う形にし、測りの表に分かった分を書いた。
6. 行数が上限に近い試験のファイルを避け、断りの試験の置き場を変えた。

### 残るリスク
- M1・M2・M5・M6・M17 が外れると骨組みから見直しになるが、実機の測りではどれも仮の答えと同じだった。ただし M6 は、パッケージ版でない Claude Desktop では測っていない。
- 同梱のゴーストの写しは、MSIX 版が更新されても新しくならない（winget 版と同じ）。
