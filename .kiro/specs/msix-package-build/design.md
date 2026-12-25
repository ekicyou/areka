# Design Document: msix-package-build

## Overview

**Purpose**: 1 回の実行で、x64 と ARM64 の `.msix`・束（`.msixbundle`）・ストア提出用の `.msixupload` を作る手段と、それを開発者のパソコンで署名し、入れ、外し、Windows Sandbox と WACK で確かめる手段を用意する。

**Users**: areka を配る開発者と、このスクリプトを CI から呼ぶ `msix-store-release` が使う。

**Impact**: `tools/package.ps1` に指定 `-Msix` と段を足す。指定を付けない今の呼び方では、作る物も要る道具も変わらない。ただし PowerShell は 7.3 以上が要る。アプリのコードと `Cargo.toml` には触らない。

**この文書の確かさ**: 設計は Linux の環境で書いた。`pwsh` も Windows SDK も無く、PowerShell のコードは 1 行も実行していない。既存のコードについての記述は、2026-12-23 の作業ツリーを読んで確かめた。外の事実には次の印を付ける。

- 【確】元の文書・スキーマ・公開のソースを直接読んだ
- 【抜粋】検索の抜粋だけを読んだ
- 【推】記憶か推測（根拠になる文書を見ていない）
- 【実機】2026-12-25 に Windows 11 の実機で測った（`research.md` 11 節）

Windows で測るまで分からない値は「Windows で測る値」の表に、仮の答えと直す所を並べた。

### Goals

- `tools/package.ps1 -Arch all -Msix` の 1 回で、zip と MSIX の一式が揃うか、1 つも残らないかのどちらかになる。
- できた `.msix` を毎回読み戻し、中身とマニフェストを判定する。
- 版・Identity・要る Windows App Runtime の版を、それぞれ 1 か所から決める。
- Windows でしか分からない値が外れても、マニフェストの雛形・中身の一覧・Sandbox の判定と、小さな関数 1 つずつの直しで済む。

### Non-Goals

- アプリの中で package identity を扱うこと（`msix-app-identity`）。通知を読むこと（`msix-notification-listener`）。
- CI のワークフロー・ストアへの提出・免除の申請（`msix-store-release`）。
- zip の中身・名前・起動確認の変更。zip の exe への署名（`release-code-signing`）。
- 依存のフレームワークの取り寄せの自動化。WACK を CI で回すこと。

## Boundary Commitments

### This Spec Owns

- マニフェストの雛形 `dist/msix/AppxManifest.template.xml` と、値の差し替え・検査。
- MSIX の中身の決まり: 「同じ CPU 種別の zip の中身 − 外す一覧 ＋ マニフェスト・絵・管理用のファイル」。
- areka の版からパッケージの版への変換（`ConvertTo-MsixVersion` の 1 か所）。
- `REQUIRED_RUNTIME` と `FRAMEWORK_FAMILY` を PowerShell から読む口（`Get-RequiredRuntime`）。
- 手元用の Identity の値、手元用の証明書の目印、手元の確かめの手順。
- 手順の文書 `doc/msix-packaging.md`。

### Out of Boundary

- `REQUIRED_RUNTIME` の値そのもの（`areka-reactor` が持つ）。この spec は読むだけ。
- 別名で起こされた後の areka と中継の動き、記憶の置き場（`msix-app-identity`）。
- Partner Center の Identity の値、GitHub の Secrets、`.github/workflows/` の変更。
- `LocalMachine` の証明書の置き場への書き込み、Windows の機能の有効化。スクリプトはコマンドを印字して止まる。

### Allowed Dependencies

- `tools/tool-common.ps1`（`Get-ArekaVersion`・`Show-Ascii`）と `tools/utf8-child.ps1`（`Invoke-Utf8Child`）。
- `tools/package.ps1` が組む `target/package/stage-{arch}/`。MSIX の段だけが読む。
- Windows SDK の `makeappx.exe`・`makepri.exe`・`signtool.exe`・`appcert.exe`。無くても zip は作れること。
- Windows の `Appx`・`PKI` のモジュール（`tools/msix-local.ps1` と Sandbox の中のスクリプトだけ）。
- 新しい外部ライブラリ・NuGet のパッケージ・CLI は足さない。

読み込みの向きは次の 1 方向とし、逆向きの読み込みは誤りとする。

`tool-common.ps1` → `package-common.ps1` → `msix-common.ps1` → `package.ps1`・`msix-local.ps1`

`package.ps1` と `msix-local.ps1` は互いを読み込まない。

### Revalidation Triggers

| 変わる物 | 見直す相手 |
|---|---|
| 指定（`-Msix`・Identity の 3 つ）・環境変数の名前・完成品の名前・終了コード | `msix-store-release` |
| 別名の名前、Application の形 | `msix-app-identity`・`msix-store-release` |
| 宣言する権限 | `msix-notification-listener`・`msix-store-release`（申請の文） |
| `ConvertTo-MsixVersion` の式 | `msix-store-release` |
| `api.rs` の `REQUIRED_RUNTIME` の行や `runtime_check.rs` の `FRAMEWORK_FAMILY` の行の書き方 | この spec の `Get-RequiredRuntime` |
| zip の中身（`package.ps1` の段 `{arch} assemble`） | この spec の外す一覧（ふつうは直さなくてよい。MSIX は zip に従う） |
| ログのファイルの名前・置き場・目印の文言 | この spec の Sandbox の判定 |

`msix-app-identity` の設計は、この設計より先に `main` に入った。その「申し送り」（exe と `AppxManifest.xml` をパッケージの根に並べる・別名 2 つと隠した中継の Application・`MinVersion` は `REQUIRED_RUNTIME` と同じ・中身に `initial_install.nar` を足さない）を、この設計はすべて満たす。向こうは中身を「zip と同じ exe」と書くが、x64 の `.msix` だけは、起動しない `areka-shiori-host.arm64.exe` を外す。`msix-store-release` の設計はまだ無い。

## Architecture

### Existing Architecture Analysis

`tools/package.ps1`（801 行）の今の形のうち、設計に関わる物:

- 段は `Step` で直列に回り、失敗した段で終了コード 1 になる。前提の誤りは段 `preflight` の中の `Exit-Script 3`。
- 後始末は `finally` の `Invoke-Cleanup` の 1 か所。`$script:TmpFiles` のファイルは必ず消し、`$script:Finalized` の完成品は終了コードが 0 でないときに消す。
- `preflight` は、3 で止まる検査が全部済んでから、前の実行の同じ名前の完成品を消す。
- `finalize` は、起動確認と `git status` の確認の後に改名だけをする。
- `package.selftest.ps1` は、段がこの `try` の中にあること・`Invoke-Cleanup` を `finally` に持つ `try` が 1 つだけであることを構文木で見張る。
- `Test-RunLog` と目印の定数 `$LOG_MARKER_*`、`Get-ZipEntryMap`・`Read-ZipEntry`・`Read-PeInfo` は `package.ps1` の中にあり、このファイルを読み込むとビルドが始まるので、他のスクリプトからは使えない。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Dev[Developer or CI] --> Package[package ps1]
    Dev --> Local[msix local ps1]
    Package --> MsixCommon[msix common ps1]
    Local --> MsixCommon
    MsixCommon --> PackageCommon[package common ps1]
    PackageCommon --> ToolCommon[tool common ps1]
    MsixCommon --> Template[Manifest template]
    MsixCommon --> Reactor[areka reactor constants]
    Package --> Sdk[makeappx and makepri]
    Local --> LocalSdk[signtool and appcert]
    Local --> Guest[sandbox guest ps1]
```

**決めたこと**:

- **分け方は混ぜる形**。CI が回す「包む」は `package.ps1` の段にする。同じ `stage-{arch}` を使い、後始末も 1 か所のままなので、1.4 と 1.8 が今の仕組みで満たせる。管理者権限や窓が要る「手元の確かめ」は `msix-local.ps1` に分ける。
- **関数は `msix-common.ps1` に置く**。OS に触らない判定をここに集め、Windows SDK なしで検査する。
- **`package-common.ps1` へ移すのは、2 本以上が使う既存の関数と定数だけ**（下の File Structure Plan）。中身は変えない。
- **MSIX の中身の判定は、判定済みの zip との突き合わせにする**。`Test-ZipContent` に MSIX 用の引数を足さない。zip の決まりが変わっても MSIX の側を直さずに済む。

### 14 の設計の決め

| # | 決めること（`research.md` 9 節） | 決め |
|---|---|---|
| 1 | 別名の形と `Subsystem` | Application を 2 つにし、中継は `AppListEntry="none"`。`Subsystem` は書かない |
| 2 | 中身の並び | 判定済みの zip から `$MSIX_EXCLUDE` を引いた物。x64 だけ `areka-shiori-host.arm64.exe` を外す |
| 3 | 分け方と引数 | 混ぜる形。`-Msix`・`-MsixName`・`-MsixPublisher`・`-MsixPublisherDisplayName` |
| 4 | `REQUIRED_RUNTIME` を読む口 | `Get-RequiredRuntime`。2 つの Rust のファイルを正規表現で読み、それぞれちょうど 1 件を求める |
| 5 | 版の変換 | `ConvertTo-MsixVersion`（`msix-common.ps1`）。初めの形は `X.Y.Z.0` |
| 6 | 絵と PRI | 44・50・150 は包むたびに `app.png` から縮める。`targetsize` は今の `app-*.png` を写す。PRI は絵だけを入れた専用のフォルダから作る |
| 7 | 完成品へ移す順 | 仮の置き場に完成品と同じ名前で作り、段 `finalize` で zip → `.sha256` → `.msix` → 束 → upload の順に移す |
| 8 | 完成品の名前 | `areka-{版}-{arch}.msix`・`areka-{版}.msixbundle`・`areka-{版}.msixupload`。手元用は `areka-` が `areka-localdev-` になる |
| 9 | 手元用の Identity と証明書の目印 | Name `areka.LocalDev`・Publisher `CN=areka-localdev`・PublisherDisplayName `areka (local dev)`。証明書は Subject と FriendlyName の両方で見分ける |
| 10 | 版の値 | `VCLibs` の `MinVersion` は `14.0.24217.0`、`MaxVersionTested` は `10.0.26300.0` |
| 11 | 同じ版の入れ直し | 依存を確かめ、記憶が消えることを印字し、外してから入れる |
| 12 | Sandbox | 中のスクリプトは `tools/msix-sandbox-guest.ps1`。別名で起こし、ログのファイルを外へ写し、外の PowerShell 7 が判定する |
| 13 | SDK の道具の探し方 | 入っている Windows Kits の一番新しい版。NuGet では取らない |
| 14 | 自動テストの段 | 今の段 `package check` に混ぜる。`tools/test-all.ps1` は変えない |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 包みと手元の確かめ | PowerShell 7.3 以上 | 全部の段と判定 | 今の `tools/` と同じ |
| Sandbox の中 | Windows PowerShell 5.1 | 入れる・起こす・ログを写す | Sandbox に PowerShell 7 は無い見込み【推】。ASCII だけで書く |
| 包む道具 | Windows SDK の `makeappx`・`makepri` | `.msix`・束・PRI を作る | `-Msix` のときだけ要る |
| 署名と検査の道具 | Windows SDK の `signtool`・`appcert` | 手元の署名と WACK | `msix-local.ps1` だけが使う |
| 絵 | `System.Drawing`（GDI+） | 44・50・150 の絵を縮める | `app-icon.ps1` が今使っている物と同じ |

## File Structure Plan

### Directory Structure

```
tools/
├── package-common.ps1        # 新: zip・PE・起動の記録を読む関数と目印（package.ps1 から移す・. で読み込む）
├── msix-common.ps1           # 新: 版・Identity・マニフェスト・絵・検査・道具探し・報告書の読み（. で読み込む）
├── msix-local.ps1            # 新: 手元の確かめの入口（sign・install・remove・clean-cert・sandbox・wack）
├── msix-sandbox-guest.ps1    # 新: Sandbox の中で回すスクリプト（5.1・ASCII だけ）
└── msix.selftest.ps1         # 新: msix-common.ps1 の自分の検査（package.selftest.ps1 が読み込む）
dist/msix/
├── AppxManifest.template.xml # 新: マニフェストの雛形
└── priconfig.xml             # 新: makepri の設定
doc/
└── msix-packaging.md         # 新: 手順の文書
```

新しい `.ps1` は全部 `tools/` の直下に置く。`tools/encoding-check.ps1` は `tools/*.ps1` の直下だけを見るため、ほかの場所だと検査から外れる。

### Modified Files

- `tools/package.ps1` — 引数 4 つ、`preflight` の検査、MSIX の段、`finalize` の追加分、`Get-Help` の説明。`$SCRIPT_VERSION` を `2.2.0` にする（`BUILD-INFO.txt` の `script=` の行だけが変わる）。次の物は `package-common.ps1` へ移す: `Read-PeInfo`・`Get-DeniedImports`・`$DLL_DENY_PREFIXES`・`Get-ZipEntryMap`・`Read-ZipEntry`・`Test-RunLog`・`$LOG_MARKER_*`。`Get-Help` の較正値の一覧で、移した定数の置き場を書き直す。
- `tools/package.selftest.ps1` — `Test-PackageArgs` に足した検査の項目と、`msix.selftest.ps1` の読み込み。
- `tools/tool-common.ps1` — GDI+ で縮める関数 `Save-ScaledPng` を足す（`app-icon.ps1` の `Invoke-Seed` の中から取り出す）。頭の関数の一覧にも足す。
- `tools/app-icon.ps1` — `Invoke-Seed` が `Save-ScaledPng` を呼ぶ。移すのは縮めて渡されたパスへ書く所だけで、`.tmp` の名前・上書きしない `Move`・`OK`／`FAIL` の行は `Invoke-Seed` に残す。動きは変えない。
- `tools/utf8-child.ps1` — `Invoke-Utf8Child` に、子の出力の読み方を選ぶ `-Encoding` を足す（`makepri` の出力は UTF-16LE）。既定は今までと同じ UTF-8。
- `README.md` — ビルドの前提を直す（PowerShell 7.3 以上。ARM64 の部品は x64 だけを作るときも要る）。
- `doc/README.md` — 直下の表に `msix-packaging.md` の行を足す（照合テスト `doc_tree_guard_test.rs` が求める）。

`tools/test-all.ps1`・`.github/workflows/release.yml`・Rust のコード・`Cargo.toml` は変えない。`.kiro/steering/structure.md` の `tools/` の一覧は `/kiro-complete` で直す。

## System Flows

### 包む流れ

```mermaid
graph TB
    Pre[preflight] --> Build[build and license steps]
    Build --> Zip[zip steps per arch]
    Zip --> Want{Msix given}
    Want -->|no| Check[launch check if asked]
    Want -->|yes| Layout[layout and pri per arch]
    Layout --> Pack[makeappx pack per arch]
    Pack --> Verify[msix check per arch]
    Verify --> Both{both archs}
    Both -->|yes| Bundle[bundle and upload and check]
    Both -->|no| Note[print no bundle]
    Bundle --> Check
    Note --> Check
    Check --> Git[git status unchanged]
    Git --> Final[finalize all products]
    Final --> Done[exit 0]
```

どの段で失敗しても `finally` の `Invoke-Cleanup` へ行く。完成品の名前は `finalize` まで現れない。

### Sandbox の流れ

```mermaid
sequenceDiagram
    participant Dev
    participant Host as msix local ps1
    participant Box as Windows Sandbox
    participant Guest as sandbox guest ps1
    Dev->>Host: sandbox with package and frameworks
    Host->>Host: check prerequisites or exit 3
    Host->>Box: start with wsb file
    Box->>Guest: logon command
    Guest->>Guest: trust cert and install frameworks and package
    Guest->>Guest: start alias areka exe and wait
    Guest->>Host: progress and logs and result in out folder
    Guest->>Box: shut down
    Host->>Host: judge logs
    Host->>Dev: verdict and exit code
```

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 指定なしは zip だけ・SDK 不要 | PackageSteps | `-Msix` が無ければ MSIX の検査も段も回さない | 包む流れ |
| 1.2 | 1 回で 4 種類 | PackageSteps | `-Arch all -Msix` | 包む流れ |
| 1.3 | 1 つだけならその `.msix` だけ | PackageSteps | `msix bundle` を飛ばし、作らなかったことを印字 | 包む流れ |
| 1.4 | exe のバイトが同じ | PackageSteps・MsixCheck | 同じ `stage-{arch}` から写す・判定 M2 | — |
| 1.5 | `target\` の下だけ | PackageSteps | 今の段 `git status unchanged` | — |
| 1.6 | 名前に版と CPU 種別 | PackageSteps | `Get-MsixArtifactNames` | — |
| 1.7 | 道具が無ければビルドの前に 3 | PackageSteps・SdkTools | `Find-SdkTool` を `preflight` で呼ぶ | 包む流れ |
| 1.8 | 失敗なら zip も残さない | PackageSteps | `TmpFiles`・`Finalized`・前の物の削除 | 包む流れ |
| 1.9 | 窓も問いかけも無し | PackageSteps | `makeappx /o`・`makepri /o` | — |
| 1.10 | 署名しない | PackageSteps・MsixCheck | `signtool` を呼ばない・判定 M1 が署名のファイルを断る | — |
| 2.1 | 表示名 `areka` | ManifestTemplate | 判定 F2 | — |
| 2.2 | 項目は 1 つ | ManifestTemplate | `AppListEntry="none"`・判定 F6 | — |
| 2.3 | 2 つの別名 | ManifestTemplate | 判定 F5・Sandbox で `areka.exe` を起こす | Sandbox の流れ |
| 2.4 | 権限は 2 つ | ManifestTemplate | 判定 F4 | — |
| 2.5 | 依存は 2 つ・中身は含めない | ManifestTemplate・MsixCheck | 判定 F3・M1 | — |
| 2.6 | OS の下限 | ManifestTemplate | 判定 F2 | — |
| 2.7 | `ja-JP` だけ | ManifestTemplate | 判定 F2 | — |
| 2.8 | CPU 種別以外は同じ | ManifestTemplate | 1 つの雛形・`New-MsixManifest` | — |
| 3.1 | 3 つを渡せる | MsixIdentity | 引数と環境変数 | — |
| 3.2 | 渡さなければ手元用 | MsixIdentity | `Kind = localdev` と印字 | — |
| 3.3 | 一部だけなら 3 | MsixIdentity | `Resolve-MsixIdentity` の `Error` | — |
| 3.4 | 形に合わなければ 3 | MsixIdentity | `Resolve-MsixIdentity` の `Error` | — |
| 3.5 | 名前で見分ける | PackageSteps | `areka-localdev-` | — |
| 3.6 | ストアの値を持たない | MsixIdentity | 雛形は置き場の印だけ・文書は書き方だけ | — |
| 4.1 | `X.Y.Z.0` | MsixVersion | `ConvertTo-MsixVersion` | — |
| 4.2 | 全部同じ版 | PackageSteps | `makeappx bundle /bv`・判定 F1・B2 | — |
| 4.3 | 変換は 1 か所 | MsixVersion | `ConvertTo-MsixVersion` | — |
| 4.4 | 接尾辞と 65535 超は 3 | MsixVersion | `throw` を `preflight` が 3 にする | — |
| 4.5 | ほかの版は変えない | PackageSteps | `$script:Version` を書き換えない | — |
| 5.1 | 依存の最低の版 | RuntimeReader | `Get-RequiredRuntime` | — |
| 5.2 | 値だけ変えれば追う | RuntimeReader | 写しを持たない | — |
| 5.3 | 作らずに値を得る | RuntimeReader | `.` で読み込んで呼ぶ | — |
| 5.4 | 名前の一致 | RuntimeReader | 名前を `FRAMEWORK_FAMILY` から作る・自動テスト | — |
| 5.5 | 読めなければ止まる | RuntimeReader | `throw` を `preflight` が 3 にする | — |
| 6.1 | 中身は zip ＋管理用 | MsixCheck・IconAssets | 判定 M1 | — |
| 6.2 | 絵は今のアイコンから | IconAssets | `New-MsixAssets` | — |
| 6.3 | 中身の読み戻し | MsixCheck | 判定 M1〜M3 | 包む流れ |
| 6.4 | マニフェストの読み戻し | MsixCheck | 判定 F1〜F7 | 包む流れ |
| 6.5 | 束と upload | MsixCheck | 判定 B1〜B3 | 包む流れ |
| 6.6 | 否を全部印字 | MsixCheck | 否の文の並びを返し、段が全部印字 | — |
| 6.7 | SDK なしの自動テスト | MsixSelfTest | 段 `package check` | — |
| 7.1 | 署名 | LocalSign | `sign` | — |
| 7.2 | 信頼が無ければ止まる | LocalSign・LocalInstall | `Test-DevCertTrusted` | — |
| 7.3 | 入れて印字 | LocalInstall | `install` | — |
| 7.4 | 依存も一緒に | LocalInstall・FrameworkFiles | `-DependencyPath`（足りない物だけを渡す） | — |
| 7.5 | 同じ版の入れ替え | LocalInstall | 外してから入れる | — |
| 7.6 | 足りない依存を印字 | LocalInstall・FrameworkFiles | `Get-MissingFrameworks` | — |
| 7.7 | 手元用だけ外す | LocalInstall | Name と Publisher の両方で絞る | — |
| 7.8 | 自分の証明書だけ消す | LocalSign | `clean-cert` | — |
| 7.9 | 秘密の鍵 | LocalSign | 書き出せない鍵・外に出すのは公開の `.cer` だけ | — |
| 8.1 | 操作なしで起動まで | LocalSandbox・SandboxGuest | `.wsb` の `LogonCommand` | Sandbox の流れ |
| 8.2 | 3 つの条件 | LocalSandbox | `Test-SandboxRun` | Sandbox の流れ |
| 8.3 | 依存が無ければ 3 | LocalSandbox・FrameworkFiles | 開く前に `Find-FrameworkFiles` | Sandbox の流れ |
| 8.4 | Sandbox が無効なら 3 | LocalSandbox | `Test-SandboxAvailable` | Sandbox の流れ |
| 8.5 | 時間切れは不合格 | LocalSandbox | `progress.txt` の最後の段を印字 | Sandbox の流れ |
| 8.6 | 書ける外のフォルダは 1 つ | LocalSandbox | `out` だけ `ReadOnly=false` | — |
| 9.1 | WACK を回す | LocalWack | `wack` | — |
| 9.2 | 結果を印字 | LocalWack | `Read-WackReport` | — |
| 9.3 | 不合格と読めないときは非 0 | LocalWack | 終了コード 2 と 1 | — |
| 9.4 | 前提が無ければ 3 | LocalWack | 管理者・セッション・`appcert` の検査 | — |
| 9.5 | WACK は目安 | PackagingGuide | 文書 | — |
| 10.1 | 1 つの文書 | PackagingGuide | `doc/msix-packaging.md` | — |
| 10.2 | 開発者の作業の一覧 | PackagingGuide | チェックリスト | — |
| 10.3 | 版を断られたとき | PackagingGuide | 変える関数と例 | — |
| 10.4 | 記憶と別のアプリ | PackagingGuide | 文書 | — |
| 10.5 | `Get-Help` | PackageSteps・LocalEntry | コメントのヘルプ | — |

## Components and Interfaces

| Component | 置き場 | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| PackageSteps | `tools/package.ps1` | 指定・段・完成品の出し入れ | 1.1–1.10, 3.5, 4.2, 4.5, 10.5 | MsixCommon の全部 (P0)・`makeappx` (P0) | Batch |
| ManifestTemplate | `dist/msix/AppxManifest.template.xml` | マニフェストの形 | 2.1–2.8 | — | State |
| MsixIdentity | `tools/msix-common.ps1` | Identity の値を決めて検査する | 3.1–3.4, 3.6 | — | Service |
| MsixVersion | `tools/msix-common.ps1` | 版を変換する | 4.1, 4.3, 4.4 | — | Service |
| RuntimeReader | `tools/msix-common.ps1` | 要る Runtime の名前と版を読む | 5.1–5.5 | `areka-reactor` の 2 ファイル (P0) | Service |
| IconAssets | `tools/msix-common.ps1`・`dist/msix/priconfig.xml` | 絵を揃える | 6.1, 6.2 | `Save-ScaledPng` (P0) | Service |
| MsixCheck | `tools/msix-common.ps1` | 読み戻して判定する | 1.4, 1.10, 2.5, 6.1, 6.3–6.6 | PackageCommon (P0) | Service |
| SdkTools | `tools/msix-common.ps1` | Windows SDK の道具を探す | 1.7 | Windows Kits (P0) | Service |
| FrameworkFiles | `tools/msix-common.ps1` | 依存の `.msix` を選ぶ | 7.4, 7.6, 8.3 | — | Service |
| PackageCommon | `tools/package-common.ps1` | zip・PE・起動の記録を読む | 6.3, 8.2 | ToolCommon (P0) | Service |
| MsixSelfTest | `tools/msix.selftest.ps1` | SDK なしの検査 | 5.4, 6.7 | `package.selftest.ps1` (P0) | Batch |
| LocalEntry | `tools/msix-local.ps1` | 操作の名前を読み、下の 4 つへ渡す | 10.5 | — | Batch |
| LocalSign | `tools/msix-local.ps1` | 証明書と署名 | 7.1, 7.2, 7.8, 7.9 | `signtool` (P0)・`PKI` (P0) | Batch |
| LocalInstall | `tools/msix-local.ps1` | 入れる・外す | 7.2–7.7 | `Appx` (P0) | Batch |
| LocalSandbox | `tools/msix-local.ps1` | Sandbox を開いて判定する | 8.1–8.6 | SandboxGuest (P0) | Batch |
| SandboxGuest | `tools/msix-sandbox-guest.ps1` | 中で入れて起こし、ログを写す | 8.1, 8.2, 8.5 | `Appx` (P0) | Batch |
| LocalWack | `tools/msix-local.ps1` | WACK を回して読む | 9.1–9.4 | `appcert` (P0) | Batch |
| PackagingGuide | `doc/msix-packaging.md` | 手順の文書 | 9.5, 10.1–10.4 | — | — |

### 包み

#### PackageSteps

**引数**

| 引数 | 環境変数 | 意味 |
|---|---|---|
| `-Msix` | なし | MSIX も作る |
| `-MsixName` | `AREKA_MSIX_NAME` | Identity の Name |
| `-MsixPublisher` | `AREKA_MSIX_PUBLISHER` | Identity の Publisher |
| `-MsixPublisherDisplayName` | `AREKA_MSIX_PUBLISHER_DISPLAY_NAME` | PublisherDisplayName |

- 値ごとに、引数が環境変数より先に効く。そのうえで揃ったかを見る。
- 空の環境変数は「渡されていない」とする。引数を付けて値が空なら終了コード 3 にする。CI で Secrets が読めずに空の値が渡ったとき、手元用の一式が黙ってできるのを防ぐ。
- `-Msix` なしで Identity の引数を付けたら終了コード 3。環境変数だけなら無視する。この 2 つの検査は `Test-PackageArgs` に足す（足す引数は省けるので、今の検査の項目は直さなくてよい）。
- `-Check` とは一緒に使える。起動確認の相手は今までどおり x64 の zip。

**`preflight` に足す検査**（`-Msix` のときだけ。版を読んだ後・前の完成品を消す前に、この順で回す。どれも外れたら終了コード 3）

1. `Resolve-MsixIdentity` で Identity を決める。
2. `ConvertTo-MsixVersion` で版を変換する。
3. `Get-RequiredRuntime` で要る Runtime を読む。
4. `Find-SdkTool` で `makeappx.exe` と `makepri.exe` を探す。

続けて、前の実行の完成品を消す。`-Msix` のときは、今回の Identity の種類（手元用かストア用か）の `.msix`・束・upload を消す。CPU 種別を 1 つだけ作る回でも、束と upload は消す。古い束が新しい `.msix` の隣に残ると、同じ中身だと取り違えるためである。もう一方の CPU 種別の `.msix` は、zip と同じ扱いで残す。`-Msix` を付けない回は MSIX の完成品に触らない（1.1）。消せない物が在っても残り全部の削除を試し、消せなかった物の絶対パスを全部印字してから終了コード 1 で止まる。

**足す段**（zip の段の並びの後、起動確認の前）

| 段の名前 | すること |
|---|---|
| `{arch} msix layout` | `stage-{arch}` を外す一覧を除いて `target/package/msix-{arch}/` へ写し、マニフェストと絵を置く。`makepri new` で `resources.pri` を作る |
| `{arch} msix pack` | `makeappx pack /o /d <layout> /p <仮の .msix>` |
| `{arch} msix check` | `Test-MsixContent` と `Test-MsixManifest`。否があれば全部印字して throw |
| `msix bundle` | 両方の CPU 種別を作ったときだけ。`makeappx bundle /o /bv <版> /d <仮の .msix のフォルダ> /p <仮の束>` |
| `msix upload` | 仮の束 1 つだけを入れた zip を `.msixupload` の名前で作る |
| `msix bundle check` | `Test-MsixBundle` |

- `/o` を付けるのは、既定だと上書きの問いかけで止まるため【確】。`/bv` を付けるのは、省くと今の日時が束の版になるため【確】。`/nv` は意味の検査を飛ばすので付けない【確】。
- `makepri` の対象を配置の全体にすると、ゴーストのファイル名まで修飾として読まれる恐れがある【推】。絵とマニフェストだけを写した `target/package/msix-pri/` を対象にし、`resources.pri` は配置へ直に書かせる（`/of`）。`makepri` の出力は UTF-16 なので、`Invoke-Utf8Child` に文字コードを渡して読む【実機】。

**仮の置き場と名前**

`Get-MsixArtifactNames` が次の名前を 1 か所で決める。`{p}` は、ストア用なら `areka`、手元用なら `areka-localdev`。

| 物 | 完成品（`target/package/` の下） | 仮（`target/package/msix-work/` の下） |
|---|---|---|
| CPU 種別ごと | `{p}-{版}-x64.msix`・`{p}-{版}-arm64.msix` | `pkg/` の下に同じ名前 |
| 束 | `{p}-{版}.msixbundle` | 同じ名前 |
| 提出用 | `{p}-{版}.msixupload` | 同じ名前 |

`{版}` は areka の版（例 `0.4.1`）で、パッケージの版ではない。仮の名前を末尾の `.tmp` にしないのは、束の中の名前に拡張子が要るため【確】。`pkg/` には今回の `.msix` だけを置く。

**失敗と完成**

- `msix-work/` は最初の MSIX の段で空にする。仮のファイルは作る前に `$script:TmpFiles` へ入れる。
- `Invoke-Cleanup` を、消せないファイルが在っても最後まで進む形に直す。今は最初に消せなかったファイルで例外になり、残りの完成品の削除・子の停止・環境変数の復元が飛ぶ。直した後は、⑴ 完成品を仮のファイルより先に消す ⑵ 1 つずつ `try`／`catch` で囲み、`$REMOVE_RETRY` 回まで `$REMOVE_RETRY_WAIT_SEC` 秒おきにやり直す ⑶ それでも残った物は絶対パスを印字する ⑷ 終了コードは変えない。ほかのプロセスが掴んだままのファイルは残り得るので、⑶ の印字で開発者に知らせる。
- `finalize` は、今の zip と `.sha256` の改名に続けて MSIX を移し、1 つ移すたびに `$script:Finalized` へ入れる。途中で落ちると終了コードが 1 になり、移し終えた zip も消える（1.8）。
- 完成品の名前の印字は、全部の移動が済んでからにする。手元用のときは `local dev identity; this .msixupload cannot be submitted to the Store` を添える。
- 配置のフォルダ `msix-{arch}/` は、`stage-{arch}/` と同じく失敗しても残す。

**CI への約束**（`msix-store-release` が使う形）

```powershell
pwsh -NoProfile -File tools/package.ps1 -Arch all -Msix -MsixName <n> -MsixPublisher <p> -MsixPublisherDisplayName <d>
# target/package/areka-{版}.msixupload を拾う。手元用の名前（areka-localdev-…）は拾わない

. ./tools/msix-common.ps1
(Get-RequiredRuntime).Version   # 2.6.4.0
```

#### ManifestTemplate

雛形の置き場の印は `{{NAME}}`・`{{PUBLISHER}}`・`{{PUBLISHER_DISPLAY_NAME}}`・`{{VERSION}}`・`{{ARCH}}`・`{{RUNTIME_NAME}}`・`{{RUNTIME_VERSION}}` の 7 つ。

```xml
<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
  xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
  xmlns:uap3="http://schemas.microsoft.com/appx/manifest/uap/windows10/3"
  xmlns:uap5="http://schemas.microsoft.com/appx/manifest/uap/windows10/5"
  xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
  IgnorableNamespaces="uap uap3 uap5 rescap">
  <Identity Name="{{NAME}}" Publisher="{{PUBLISHER}}" Version="{{VERSION}}" ProcessorArchitecture="{{ARCH}}"/>
  <Properties>
    <DisplayName>areka</DisplayName>
    <PublisherDisplayName>{{PUBLISHER_DISPLAY_NAME}}</PublisherDisplayName>
    <Logo>Assets\StoreLogo.png</Logo>
  </Properties>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.22000.0" MaxVersionTested="10.0.26300.0"/>
    <PackageDependency Name="{{RUNTIME_NAME}}" MinVersion="{{RUNTIME_VERSION}}"
      Publisher="CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US"/>
    <PackageDependency Name="Microsoft.VCLibs.140.00.UWPDesktop" MinVersion="14.0.24217.0"
      Publisher="CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US"/>
  </Dependencies>
  <Resources><Resource Language="ja-JP"/></Resources>
  <Applications>
    <Application Id="areka" Executable="areka.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="areka" Description="デスクトップマスコット" BackgroundColor="transparent"
        Square150x150Logo="Assets\Square150x150Logo.png" Square44x44Logo="Assets\Square44x44Logo.png"/>
      <Extensions>
        <uap5:Extension Category="windows.appExecutionAlias" Executable="areka.exe" EntryPoint="Windows.FullTrustApplication">
          <uap5:AppExecutionAlias><uap5:ExecutionAlias Alias="areka.exe"/></uap5:AppExecutionAlias>
        </uap5:Extension>
      </Extensions>
    </Application>
    <Application Id="arekaMcpBridge" Executable="areka-mcp-bridge.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="areka-mcp-bridge" Description="Claude Desktop と areka をつなぐ中継" BackgroundColor="transparent"
        Square150x150Logo="Assets\Square150x150Logo.png" Square44x44Logo="Assets\Square44x44Logo.png" AppListEntry="none"/>
      <Extensions>
        <uap5:Extension Category="windows.appExecutionAlias" Executable="areka-mcp-bridge.exe" EntryPoint="Windows.FullTrustApplication">
          <uap5:AppExecutionAlias><uap5:ExecutionAlias Alias="areka-mcp-bridge.exe"/></uap5:AppExecutionAlias>
        </uap5:Extension>
      </Extensions>
    </Application>
  </Applications>
  <Capabilities>
    <uap3:Capability Name="userNotificationListener"/>
    <rescap:Capability Name="runFullTrust"/>
  </Capabilities>
</Package>
```

- 印に値を入れ、`rescap` の行を外した形を、Windows SDK 10.0.28000 の `.xsd` で検証して通した【確】。`rescap` のスキーマは SDK の NuGet に入っていないので、その行は検証していない。読めない参照と正規表現の一部を落として回したので、`makeappx` の意味の検査の代わりにはならない。
- Application を 2 つに分けるのは、文書が「1 つの Application に別名は 1 つ」と書き、winget の CLI が同じ形で MCP サーバーを出しているため【確】。
- `Subsystem` を書かないのは、中継のリリース版が窓の作り（zip の判定 5 が subsystem 2 を求める）で、`console` にすると起動のたびに端末の窓が出る恐れがあるため【推】。
- `VCLibs` の `MinVersion` は、文書に出てくる 2 つの例の低い方を採る【確】。入っている版で足りやすい。
- `MaxVersionTested` は、実機で通した Windows の版（10.0.26300）にする（`research.md` 11.7）。

```powershell
# 雛形の印を全部差し替えた XML の文字列。値は XML として逃がす。印が残るか、XML として読めなければ throw
function New-MsixManifest([string]$Template, [pscustomobject]$Identity, [string]$Version, [string]$Arch, [pscustomobject]$Runtime) # -> [string]
```

#### MsixIdentity

```powershell
$MSIX_DEV_IDENTITY = @{ Name = 'areka.LocalDev'; Publisher = 'CN=areka-localdev'; PublisherDisplayName = 'areka (local dev)' }

# $Given・$EnvValues は Name・Publisher・PublisherDisplayName を鍵に持つ表。$Given に鍵が在れば引数で渡された物
function Resolve-MsixIdentity([hashtable]$Given, [hashtable]$EnvValues)
# -> { Error（通れば $null）; Kind = 'localdev' | 'store'; Name; Publisher; PublisherDisplayName }
```

- 順序: 引数の空の値 → 揃い（足りない値の名前を全部挙げる）→ 形（合わない値の名前を全部挙げる）。
- 形の決まりは SDK の `AppxManifestTypes.xsd` から写す【確】。

| 値 | 決まり |
|---|---|
| Name | `[-.A-Za-z0-9]` の 3〜50 字 |
| Publisher | `CN=…`・`O=…` などの組を `, ` でつないだ形。8192 字まで。値に `,` を含むときは `"` で囲む。スキーマの正規表現をそのまま使う |
| PublisherDisplayName | 1〜256 字。制御文字を含まない |

- エラーの文は値の名前だけを挙げ、値そのものは印字しない。

#### MsixVersion

```powershell
function ConvertTo-MsixVersion([string]$ArekaVersion) # -> '0.4.1.0'。受け付けなければ throw（文は ASCII・版と理由を含む）
```

- 受け付けるのは `X.Y.Z` だけ。接尾辞があるか、変換した後の数字のどれかが 65535 を超えると throw する。
- 式は 1 行に置く。ストアが `0.4.1.0` を断ったら、その行を `(X+1).Y.Z.0` に変え、自動テストの期待値を直す。

#### RuntimeReader

```powershell
# 引数を省くと crates/areka-reactor/src/api.rs と runtime_check.rs を、$PSScriptRoot からの相対で読む（雛形と priconfig.xml も同じ）。自動テストは文字列を渡す
function Get-RequiredRuntime([string]$ApiText, [string]$RuntimeCheckText)
# -> { Name = 'Microsoft.WindowsAppRuntime.2'; Family = 'Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe'; Version = '2.6.4.0' }
```

- `api.rs` からは `pub const REQUIRED_RUNTIME: RuntimeVersion = RuntimeVersion([a, b, c, d]);`、`runtime_check.rs` からは `const FRAMEWORK_FAMILY: PCWSTR = w!("…");` を読む。行の頭に合わせ、`const` の前の `pub`・`pub(crate)` は在っても無くてもよい（今の `FRAMEWORK_FAMILY` は `pub(crate) const`）。語の間の空白と改行の違いは許す。
- どちらも、ちょうど 1 件当たらなければ throw する。`Name` は `Family` から末尾の `_` と 13 字を外した物。末尾が 13 字の形でなければ throw する。
- 名前を `FRAMEWORK_FAMILY` から作るので、マニフェストと起動時の確認は同じ名前になる。

#### IconAssets

```powershell
function New-MsixAssets([string]$IconDir, [string]$AssetsDir)  # 下の表の 18 枚を書く
# tool-common.ps1。原画を GDI+ の高品質の双三次で $Size 四方に縮めて PNG に書く（app-icon.ps1 の今の描き方を移す）
function Save-ScaledPng([string]$Source, [int]$Size, [string]$Path)
```

| `Assets\` の下のファイル | 元 |
|---|---|
| `Square44x44Logo.png`・`Square150x150Logo.png`・`StoreLogo.png`（50） | `app.png` から縮める |
| `Square44x44Logo.targetsize-{16,24,32,48,256}.png` | `app-{16,24,32,48,256}.png` をそのまま写す |
| 同じ 5 寸法の `_altform-unplated`・`_altform-lightunplated` | 同上 |

- 絵をコミットしない。包むたびに今のアイコンから作るので、原画を直したときの作り忘れが起きない。
- 5 つの寸法の PNG が在り、名前どおりの幅と高さであることは確かめた【確】。
- `priconfig.xml` は、既定の言語を `ja-JP` にし、`<packaging>`（言語や倍率ごとに PRI を分ける指定）を書かない。分けると資源だけの包みが要るためである【推】。

#### MsixCheck

3 つの関数とも、否の文の並びを返す（空なら合格）。段が全部印字してから throw する。

```powershell
$MSIX_EXCLUDE   = @{ x64 = @('areka-shiori-host.arm64.exe'); arm64 = @() }
$MSIX_FOOTPRINT = @('AppxManifest.xml', 'AppxBlockMap.xml', '[Content_Types].xml', 'resources.pri')

function Test-MsixContent([string]$MsixPath, [string]$ZipPath, [string]$Arch, [string[]]$AssetNames)  # -> [string[]]
function Test-MsixManifest([string]$MsixPath, [pscustomobject]$Expected)                              # -> [string[]]
function Test-MsixBundle([string]$BundlePath, [string]$UploadPath, [pscustomobject]$Expected)          # -> [string[]]
function ConvertFrom-MsixEntryName([string]$Name)                                                    # % 符号化を復号する
```

| 判定 | 見る事 |
|---|---|
| M1 | `.msix` の項目が「zip の項目 − `$MSIX_EXCLUDE` ＋ `$MSIX_FOOTPRINT` ＋ 絵」と過不足なく一致する。署名のファイルが在れば余計な項目として否になる |
| M2 | zip にもある項目は、バイトが同じ |
| M3 | x64 の `.msix` の `.exe`・`.dll` に、機械種別が Arm の物（0xAA64・0x01C4）が無い |
| F1 | Identity の Name・Publisher・Version・ProcessorArchitecture が期待と同じ |
| F2 | 表示名（`Properties` と 1 つ目の Application）が `areka`・PublisherDisplayName・OS の下限・言語 |
| F3 | `PackageDependency` がちょうど 2 つで、名前と、Runtime の `MinVersion` が期待と同じ |
| F4 | 権限がちょうど 2 つで、名前空間も含めて期待と同じ |
| F5 | 別名がちょうど 2 つで、それぞれの `Extension` の `Executable` が同じ名前の exe を指す |
| F6 | `AppListEntry="none"` の付かない Application がちょうど 1 つで、実行ファイルが `areka.exe` |
| F7 | `Executable`・`Logo`・`Square…Logo` が指すファイルが `.msix` の中に在る |
| B1 | 束の中の `.msix` がちょうど 2 つで、名前が作った物と同じ |
| B2 | `AppxMetadata/AppxBundleManifest.xml` の Identity の版が期待と同じで、`Package` が x64 と arm64 の 1 つずつ |
| B3 | `.msixupload` の項目が束 1 つだけで、作った束とバイトが同じ |

- **6.3 の満たし方**: 相手の zip は、直前の段 `{arch} content check` で `Test-ZipContent` の判定 1〜8（必須の項目・許可の並び・機械種別・VC++ の DLL など）に合格している。項目の並びとバイトが同じなら、`.msix` も同じ判定に合格した事になる。外す exe は CPU 種別ごとに別の物なので、本体と中継の判定は残る。
- 項目の名前は % 符号化されて入る【確】。`shell/master/CityPop/頬差分.pdn` がこれに当たる。復号した名前が重なったら否にする。
- zip の空のフォルダの項目（末尾が `/`）は突き合わせから外す。`.msix` は空のフォルダを持たない見込み【推】。
- 束のマニフェストの要素と属性の名前は、スキーマ `BundleManifestSchema2013.xsd` で確かめた【確】。

#### SdkTools

```powershell
# $Exe = makeappx.exe・makepri.exe・signtool.exe。見つからなければ $null
function Find-SdkTool([string]$Exe, [string]$KitsRoot = "$([Environment]::GetFolderPath('ProgramFilesX86'))\Windows Kits\10")
```

- `<KitsRoot>\bin\<版>\<今の機械の CPU 種別>\` を版の新しい順に見て、最初に在った物を返す。
- `bin\` の直下には、版のフォルダと並んで `x64`・`x86` のような版でない名前のフォルダも在る。版として読めない名前は、並べ替える前に外す。
- 見つからないときの文は、足りない名前と「Visual Studio Installer で Windows 11 SDK を足す」を示す。この配置は文書で確かめた【確】。
- 版の違いで包みの中身が変わる恐れは残るが、判定 M・F・B が毎回見る。使った道具の絶対パスを印字する。

### 手元の確かめ

#### LocalEntry

```powershell
pwsh -NoProfile -File tools/msix-local.ps1 <操作> [-Path <.msix か .msixbundle>] [-DependencyPath <フォルダ>]
```

| 操作 | `-Path` | `-DependencyPath` | すること |
|---|---|---|---|
| `sign` | 要る | — | 写しに署名して `target/msix-local/signed/` に置く |
| `install` | 要る（署名済み） | 省ける | 今の利用者に入れる |
| `remove` | — | — | 手元用のパッケージを外す |
| `clean-cert` | — | — | 手元用の証明書を消す |
| `sandbox` | 要る（署名済み） | 要る | Sandbox で起動を確かめる |
| `wack` | 要る | — | WACK を回す |

終了コード: 0＝成功・合格／1＝操作の失敗／2＝判定の否（Sandbox の不合格と時間切れ・WACK の不合格）／3＝引数の誤りか前提の欠け。意味は `package.ps1` と揃える。書く先は `target/msix-local/` の下だけ。

- `sign`・`install`・`sandbox` は、渡された物の Identity が `$MSIX_DEV_IDENTITY` の Name と Publisher に一致しなければ終了コード 3 で断る。ストア用の物に手元の署名が付くことはない。`wack` はどちらも受け付ける。
- `Appx` と `PKI` のコマンドは、`Import-WindowsModule` の 1 か所で `Import-Module <名> -UseWindowsPowerShell` により読み込む。PowerShell 7 で `Appx` を直に読むと失敗する例が報告されている【抜粋】。`Add-AppxPackage` だけは例外で、下の LocalInstall のとおり `powershell.exe` の子で回す。

#### LocalSign

- **証明書の見分け方**: `CurrentUser\My` の中で、Subject が `CN=areka-localdev`、かつ FriendlyName が `areka MSIX local dev (tools/msix-local.ps1)` の物だけを「自分が作った物」とする。
- **用意**: 期限内で秘密の鍵を持つ物が在れば使う。無ければ `New-SelfSignedCertificate` で作る。用途はコード署名、期限は 2 年、鍵は `-KeyExportPolicy NonExportable`。
- **秘密の鍵**: ファイルに書き出す道を作らない。鍵そのものも書き出せない指定にする。`signtool sign /fd SHA256 /sha1 <拇印>` が証明書の置き場から使う。外に書くのは公開の部分だけの `target/msix-local/areka-localdev.cer`。
- **署名**: 元のファイルは書き換えず、写しに署名する。束に署名すると中の `.msix` にも効く【確】。
- **信頼の確かめ**: `Test-DevCertTrusted` は、渡された物に署名した証明書の拇印を `Get-AuthenticodeSignature` で読み、`LocalMachine\TrustedPeople` を読むだけで開いて探す。今の証明書の拇印は使わない。証明書を作り直した後に古い署名の物を渡すと、確かめを通って前の物を外した後で導入に失敗するためである。`sandbox` では、持ち込む `.cer` の拇印とも同じことを確かめる。`Get-AuthenticodeSignature` は `.msix` と束の両方から拇印を読める【実機・W17】。信頼に入れる前は `Status` が `UnknownError` になるので、拇印だけを読み、`Status` では決めない。拇印が無ければ、次の行を印字する。`sign` は署名を済ませているので 0 で終わり、`install` は 3 で止まる。

  ```
  certutil -addstore TrustedPeople "<絶対パス>\areka-localdev.cer"     (run in an elevated terminal)
  ```

- **片付け**: `clean-cert` は、まず同じ拇印が `LocalMachine\TrustedPeople` に在れば `certutil -delstore TrustedPeople <拇印>` を印字する。次に、`New-SelfSignedCertificate` が `CurrentUser\CA` に置いた同じ拇印の公開の写しを消し、`CurrentUser\My` の自分の証明書を鍵ごと消す（`Remove-Item … -DeleteKey`）。`My` を先に消すと、`CA` の写しを消し損ねたとき、次の回で見つけられない。最後に `.cer` を消す。拇印は消すと分からなくなるので、印字を先にする。

#### LocalInstall

`install` の順序:

1. `Read-MsixInfo` で、Name・Publisher・版・CPU 種別・依存を読む。束なら、今の機械の CPU 種別の `.msix` を開いて読む。
2. 署名（`AppxSignature.p7x`）が在り、証明書が信頼されていて、署名が壊れていない（`Get-AuthenticodeSignature` の `Status` が `Valid`）ことを、この順で確かめる。外れたら 3。壊れた物は、拇印が読めても `Add-AppxPackage` が断る。一緒に入れる依存のファイルにも、同じ壊れの検査を掛ける【実機】。
3. 依存を確かめる。`-DependencyPath` のフォルダの物と、既に入っているフレームワークの両方を合わせ、名前・CPU 種別・版が足りるかを見る。足りなければ、名前と要る版を全部印字して 3 で止まる。
4. 手元用のパッケージが既に入っていて、版が同じか新しければ、記憶が消えることを印字してから外す。古ければ外さない（ふつうの更新になり、記憶は残る【実機】）。同じ版で中身の違う物は、外さないと 0x80073CFB で断られる【実機】。
5. `Add-AppxPackage -Path <物> -DependencyPath <足りない依存のファイル>` で入れる。渡すのは、まだ入っていない（または版が足りない）依存のファイルだけとし、全部足りていれば `-DependencyPath` を付けない。ほかのアプリが使っているフレームワークを渡すと、同じ版が入っていても、そのアプリを閉じるよう求められて 0x80073D02 で失敗する【実機】。要件 7.4 の「一緒に入れる」は、導入が終わったときに依存が全部入っていることを指すと読む。足りている物を渡さなくても、この結果は変わらない。アプリを閉じさせる指定は使わない。
6. 入ったパッケージの名前（PackageFullName）と版を印字する。

- 2 と 3 を外す前に置くので、条件が揃わないときは今の物も記憶も残る。5 で失敗したときは前の物が消えているので、そのことと OS のエラーの文を印字して 1 で終わる。
- 入っている手元用の areka が動いていれば、外す前に 3 で止まる。`Remove-AppxPackage` は、動いている物を断りなく終わらせるためである。
- `-UseWindowsPowerShell` で読み込んだコマンドには、スクリプトの `$ErrorActionPreference` が届かない呼び方が在る。`-ErrorAction Stop` を必ず付ける【実機】。
- 4 の外し方は `Remove-DevPackage` に閉じる。`-PreserveApplicationData` は、開発者モードで配置した物にしか使えず、署名済みの物では 0x80073CFA で断られる【実機・W9】。だから、外すと記憶が消える。
- `-DependencyPath` に複数のファイルを渡すとき、`Import-Module Appx -UseWindowsPowerShell` を通すと並びが 1 つの文字列につながって失敗する【実機】。`Add-AppxPackage` だけは、並びがそのまま渡る呼び方（`powershell.exe` の子）で回す。

`remove` は、記憶が消えることを印字してから外す。相手は `Get-AppxPackage -Name areka.LocalDev` の結果のうち、Publisher も `CN=areka-localdev` と一致する物だけ。ストア版は Name も Publisher も違い、フレームワークと zip 版は検索に掛からない。1 つも無ければ、そう印字して 0 で終わる。

#### FrameworkFiles

```powershell
function Read-MsixInfo([string]$Path, [string]$Arch)
# -> { Name; Publisher; Version = [version]; Archs = [string[]]; Signed = [bool]; Dependencies = { Name; MinVersion = [version] }[] }

# 依存ごとに、名前・CPU 種別が同じで版が足りるファイルのうち一番新しい物を選ぶ
function Find-FrameworkFiles([string]$Folder, [object[]]$Dependencies, [string]$Arch) # -> 依存の名前 → パス

# ファイルにも入っている物（{ Name; Arch; Version }）にも無い依存を返す
function Get-MissingFrameworks([object[]]$Dependencies, [hashtable]$Files, [object[]]$Installed, [string]$Arch) # -> { Name; MinVersion }[]
```

ファイルの名前ではなくマニフェストで見分ける。NuGet の `Microsoft.WindowsAppSDK.Runtime` では、CPU 種別が違っても同じファイル名なので【確】、`-DependencyPath` のフォルダは下の階層まで探し、`.msix` と `.appx` を見る。Sandbox の確かめでは、入っている物を数えない（`$Installed` に空を渡す）。

#### LocalSandbox と SandboxGuest

**開く前の検査**（外れたら 3）: Windows Sandbox が在る（`Test-SandboxAvailable`。`WindowsSandbox.exe` が見つかるか）／ほかの Sandbox が開いていない／物が署名済みで手元用／今の機械の CPU 種別を含む／署名した証明書が、持ち込む `areka-localdev.cer` と同じ／署名が壊れていない／依存のファイルが全部揃う。証明書は中で信頼に入れるので、この PC が信頼していなくてもよい。そのため、物の署名の `Status` は `Valid` のほかに `UnknownError` も通す。依存のファイルは `Valid` だけを通す。有効にする手順は、使えるのは再起動の後であることを先に印字し、管理者の Windows PowerShell で打つ `dism.exe /online /enable-feature /featurename:Containers-DisposableClientVM /all /norestart` を続ける。ストア版の PowerShell 7 から `Enable-WindowsOptionalFeature` を打つと、実機で失敗した。

**置き場**: `target/msix-local/sandbox-{yyyyMMdd-HHmmss}/`

| フォルダ | 中 | Sandbox から |
|---|---|---|
| `in/` | `guest.ps1`・`areka-localdev.cer`・署名済みの物（直下に 1 つだけ）・`frameworks/`（依存の `.msix`・`.appx`。元の名前は重なりうるので、`<依存の名前>` に元の拡張子を付けた名前で写す） | `C:\in`。読むだけ（`ReadOnly=true`） |
| `out/` | `progress.txt`・`logs/`・`result.txt` | `C:\out`。書ける。書けるのはここだけ |

`.wsb` は `Networking` を `Disable`、`vGPU` を `Enable` にする。`LogonCommand` は `powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File C:\in\guest.ps1`。`guest.ps1` は、利用者が `WDAGUtilityAccount` でなければ、何も変えずに終了コード 3 で終わる。

**中の段**: `start` → `cert`（`LocalMachine\TrustedPeople` へ入れる）→ `frameworks` → `package` → `launch` → `logs`。1 段ごとに `progress.txt` へ `<段> ok` か `<段> FAIL <理由>` を足す。

- `launch` は `%LOCALAPPDATA%\Microsoft\WindowsApps\areka.exe`（別名）で起こし、`$RUN_SEC`（90 秒）待つ。
- `logs` は、入ったパッケージの `%LOCALAPPDATA%\Packages\<PackageFamilyName>\` と `%LOCALAPPDATA%\areka\` の下から `logs\areka-*.log` を探して写す。前者は、`msix-app-identity` の着地の前（AppData の仮想化の先）と後（LocalFolder）の両方を含む。写した物の名前は `logs/<番号>-areka-<日付>.log`。1 つも無ければ `FAIL` にする。
- 最後に `result.txt` を仮の名前で書いてから改名し、Sandbox を終わらせる。失敗した段で止まるときも同じ。中は 1 行で、全部の段が通れば `ok`、止まったときは `progress.txt` の最後と同じ `<段> FAIL <理由>`。理由は OS の文なので、ASCII とは限らない（どちらのファイルも UTF-8）。`ok` は段が進んだことだけを示し、合否は外の判定が決める。

環境変数も標準出力も使わない。ログのファイルの既定は info 以上（`log_history.rs` の `env_filter`）で、目印の行はどれも info なので、指定なしで残る。ログは読み書きの共有で開かれる（`log_file.rs`）ので、areka が動いている間に写せる。

**外の判定**: `result.txt` を `$SANDBOX_TIMEOUT_SEC`（600 秒）まで待つ。時間切れなら `progress.txt` の最後の段を印字して 2 で終わり、調べられるように Sandbox は閉じない。`result.txt` が `ok` でなければ、3 つの条件は判定せず、その行を理由として印字して 2 で終わる。

```powershell
# 写したログをつないで Test-RunLog に渡し、要件の 3 つの行だけを返す
function Test-SandboxRun([string]$LogText) # -> { Name; Ok; Detail }[]（ちょうど 3 行）
```

`Test-RunLog` の 7 行のうち `ghost window opened`・`talk started`・`no SHIORI connection failure` を名前で選ぶ。残りの 4 行（番犬・有界の終了・終了コード・バルーン）は、zip の起動確認だけの条件なので見ない。自動終了の目印が無いログでは、`Test-RunLog` は全部の行からトークの始まりを探す（今のコードの動き）。

合否と理由を `sandbox-…/verdict.txt` に書き、画面にも出す。`Test-SandboxRun` と、下の `Read-WackReport` は、自動テストから読めるように `tools/msix-common.ps1` に置く。

#### LocalWack

- 前提の検査（外れたら 3）: 管理者である／セッションの番号が 0 でない／`<KitsRoot>\App Certification Kit\appcert.exe` が在る。
- `appcert.exe reset` の後に `appcert.exe test -appxpackagepath <物> -reportoutputpath <target/msix-local/wack-{日時}.xml>` を回す【確】。
- 手元用の物は署名済みの写しを、ストア用の物は署名の無いまま（要件 1.10）渡すよう文書に書く。署名の有無では断らない。署名済みの `.msix` と署名の無い `.msix` で、結果は同じだった【実機で測った】（`research.md` 11.7）。このときの WACK は、アプリを展開せずに調べると出力した【実機で測った】（`research.md` 11.6）。

```powershell
function Read-WackReport([string]$XmlText) # -> { Overall; Items = { Result; Name; Messages[] }[] }。Overall を読めなければ throw
```

- 根の `REPORT` の属性 `OVERALL_RESULT` を読む。項目は `REPORT/REQUIREMENTS/REQUIREMENT/TEST` で、名前は属性 `NAME`、結果は子の `RESULT` の中の文字（CDATA）、文は `MESSAGES/MESSAGE` の属性 `TEXT`【実機で測った】。名前と文は日本語なので、判定には使わない。
- 項目の数と、結果が `PASS` でない項目を全部印字する。任意の検査（`OPTIONAL="TRUE"`）の `FAIL` は全体を `FAIL` にしないことがある（`FAIL` が 2 つで全体は `WARNING`）【実機で測った】ので、項目は全体の結果と別に拾う。終了コードは全体の結果だけで決める。全体が `PASS` か `WARNING` なら 0、読めなければ 1、それ以外は 2。

### 文書

#### PackagingGuide

`doc/msix-packaging.md` の章立て:

1. 要る道具と入れ方。
2. 作り方と、できる物の一覧。Identity の渡し方（引数と環境変数。値の例はリポジトリに無い架空の物にする）。
3. 開発者の手で行う作業のチェックリスト 4 つ（証明書の信頼・WACK・Sandbox の有効化・Identity の値）。
4. 署名 → 入れる → 外す → 証明書の片付け。外すと記憶が消えること。手元用とストア用は別のアプリとして入り、別名はどちらか一方にだけ効くこと。
5. 依存のフレームワークの取り寄せ元。Windows App Runtime は NuGet の `Microsoft.WindowsAppSDK.Runtime`、VCLibs は Visual Studio の UWP の部品が置くフォルダ。
6. Sandbox と WACK の回し方と結果の読み方。WACK は手元の目安で、合否を決めるのはストアの認定であること。全体が `WARNING`（終了コード 0）でも、任意の検査の `FAIL` が印字されうること。
7. ストアが版を断ったときに変える 1 か所（`tools/msix-common.ps1` の `ConvertTo-MsixVersion`）と、変えた後の例 `1.4.1.0`。

## Windows で測る値

最初のタスクで、実機だけで測れる物（W1・W3・W4・W6・W9・W11〜W13・W15〜W17）を先に測る。W2 と W10 のストアの分は、初回の提出まで分からない。W8 はタグを打つ前の試し上げで、W14 は CI を作るときに分かる（どちらも `msix-store-release`）。

「直す所」が雛形・中身の一覧・Sandbox の判定・1 つの関数に収まらない物には ⚠ を付けた。⚠ は骨組み（スクリプトの分け方と段）を変えないが、要件かアプリの側の決めに戻る。

| # | 測る物 | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| W1 | WACK の「Platform appropriate files」の結果 | x64 は合格（【実機で測った】）。arm64 は合格（文書に決まりが無い。arm64 の機械が無いので測っていない。x64 の機械で掛けることも試していない） | x64: `$MSIX_EXCLUDE.x64`。⚠ arm64: x86 と x64 の補助 exe は外すと同梱のゴーストが動かない。開発者に報告し、ストアの認定で実際に断られるかを `msix-store-release` で確かめる |
| W2 | ストアが隠した Application に免除を求めるか。Application が 2 つあることで断るか | 免除は求めるかもしれない。2 つあることで断るかは分からない。WACK の「アプリケーション数」は `FAIL`（任意の検査）【実機で測った】。Microsoft のマニフェストの文書は、複数のアプリを含むパッケージはストアの認定を通らないと書いている（`research.md` 11.6） | 免除を申請する（`msix-store-release`）。申請が通らなければ、中継を隠さずに見せる形など、別の案を開発者と決める（W3 の形には替えられない）。⚠ 中継を見せても Application は 2 つのままで、「アプリケーション数」の `FAIL` は消えない。2 つあることで断られたら、別の形を開発者と決める |
| W3 | Application 1 つに別名の `Extension` を 2 つ並べた形が、入って両方効くか | 分からない（逃げ道としてだけ測る） | 【実機で測った】`makeappx` が断る（0x80080204。1 つの Application に別名の `Extension` は 1 つだけ）。逃げ道には使えない。雛形は 2 つの Application のままでよい |
| W4 | 別名で起こした中継の標準入出力がつながるか | 【実機で測った】つながる。`Subsystem` は要らない | 雛形で中継の Application に `Subsystem` を足す。⚠ それでも駄目なら中継の exe の作りを変えることになり、この spec の外なので開発者に報告する |
| W5 | 別名で起こした areka に環境変数と標準出力が届くか | 使わないので、どちらでもよい | 直す所は無い |
| W6 | Sandbox でゴーストの窓が開くか（vGPU の有り無し） | 【実機で測った】vGPU ありでもなしでも開く（1 回ずつ）。別名を起こしてからトークまでは 7.1 秒と 5.5 秒 | 直す所は無い（`vGPU`・`$RUN_SEC`・`$SANDBOX_TIMEOUT_SEC` は今の値のまま）。製品の描画は `D3D_DRIVER_TYPE_HARDWARE` だけで作る |
| W7 | マニフェストの依存だけで WinUI が起きるか（`msix-app-identity` の設計は、上流が identity のあるときに `AddPackageDependency` を呼ばないとソースで確かめた） | 起きる | この spec に直す所は無い（`msix-app-identity`） |
| W8 | ストアが `0.4.1.0` を受け付けるか | 断られる見込みが高い | `ConvertTo-MsixVersion` の 1 行と、その期待値 |
| W9 | `-PreserveApplicationData` が署名済みの物に効くか | 効かないものとして作る | 【実機で測った】効かない（0x80073CFA）。直す所は無い |
| W10 | `頬差分.pdn` が `makeappx`・WACK・ストアを通るか | 通る（`makeappx` と WACK は【実機で測った】） | `$MSIX_EXCLUDE` に足す。⚠ 要件 6.1 の例外が増えるので、開発者に報告する |
| W11 | `priconfig.xml` で PRI ができ、タスクバーの地の板が消えるか | 【実機で測った】PRI はできる。暗いタスクバーでも明るいタスクバー（Sandbox の中）でも、地の板は見えない | `priconfig.xml`。使えなければ `makepri` の行と修飾の付いた絵 15 枚をやめ、`$MSIX_FOOTPRINT` から `resources.pri` を外す |
| W12 | WACK の報告書の形 | 【実機で測った】上の LocalWack のとおり | `Read-WackReport` |
| W13 | `makeappx` が雛形と配置を断らないか | 【実機で測った】断らない | 雛形 |
| W14 | GitHub の runner で道具が見つかるか | 見つかる | `Find-SdkTool`（探す場所を足す） |
| W15 | `Import-Module -UseWindowsPowerShell` で `Appx`・`PKI` が使えるか | 【実機で測った】使える。`Add-AppxPackage` の `-DependencyPath` の並びだけは正しく渡らない | `Import-WindowsModule`。駄目なら、そのコマンドを `powershell.exe` の子で回す |
| W16 | `LogonCommand` が管理者の権限で動き、`LocalMachine` へ証明書を入れられるか | 【実機で測った】動く。証明書も入る | 直す所は無い |
| W17 | `Get-AuthenticodeSignature` が `.msix` と束から署名の証明書を読めるか | 【実機で測った】読める | `Test-DevCertTrusted`。読めなければ `signtool verify /pa /v` の出力から拇印を読む |

## Error Handling

### Error Strategy

- **前提の誤りは先に全部見る**。`package.ps1` は `preflight` で、`msix-local.ps1` は操作の頭で検査し、終了コード 3 で止まる。このとき、作る・消す・入れる・外すのどれも始めていない。
- **段の失敗は 1**。段の名前と、外の道具の出力の末尾を印字する（今の `Step` の動き）。
- **判定の否は全部並べてから止まる**（6.6）。
- 端末へ出す文は ASCII だけにする。値やパスは `Show-Ascii` を通す。`encoding-check.ps1` の決まりに従う。注釈の外の文字は全部 ASCII にするので、自動テストで使う日本語のファイル名は文字の番号から組み立てる。

### Error Categories and Responses

| 場面 | 終了コード | 印字する物 |
|---|---|---|
| Identity が一部だけ・形が違う・引数が空 | 3 | 値の名前（値は出さない） |
| 版に接尾辞・数字が大きすぎる | 3 | 版と理由 |
| `REQUIRED_RUNTIME` を読めない | 3 | ファイルの名前と当たった件数 |
| SDK の道具が無い | 3 | 道具の名前と入れ方 |
| `makeappx`・`makepri` の失敗、`.msix`・束の検査の否 | 1 | 段の名前・出力の末尾か、否の項目の全部 |
| `-Check` の否 | 2 | 今と同じ。`-Msix` と一緒なら MSIX も残らない |
| 証明書が信頼されていない・依存が足りない | 3 | 実行できるコマンド・名前と要る版 |
| 署名が中身と合わない（壊れている） | 3 | `Status` の名前と、署名し直しの勧め |
| 入っている手元用の areka が動いている | 3 | 動いている物の名前と pid |
| `Add-AppxPackage` の失敗 | 1 | OS の文。外した後なら、前の物が消えたこと |
| Sandbox の不合格・時間切れ | 2 | 3 つの条件ごとの合否か、中で止まった段と理由か、最後に進んだ段 |

## Testing Strategy

### 自動テスト（段 `package check`・ビルドも SDK も管理者権限もネットワークも使わない）

`tools/msix.selftest.ps1` は検査の表 `$msixChecks` を定義し、`package.selftest.ps1` が読み込んで自分の `$checks` に足す。小さい PE と zip を作る今の関数（`New-Pe`・`New-Zip`）をそのまま使う。

- **版の変換**（4.1, 4.3, 4.4）: `0.4.1` → `0.4.1.0`。`0.4.1-rc.1` と `0.65536.0` は throw。
- **Identity**（3.1–3.4）: 3 つとも無し・3 つとも有り・1 つだけ・2 つだけ・引数の空の値・引数と環境変数の混ぜ合わせ・形の誤り（`ar_eka`・`areka`・51 字）・`O="b, inc"` を含む Publisher。
- **Runtime の口**（5.1, 5.2, 5.4, 5.5）: 本物の 2 ファイルが読め、作ったマニフェストの依存の名前が `FRAMEWORK_FAMILY` の頭と一致する。値だけ変えた文字列で新しい値になる。0 件と 2 件は throw。
- **マニフェスト**（2.1–2.8）: 本物の雛形から x64 と arm64 を作り、`ProcessorArchitecture` を伏せると同じになる。`&` と `"` を含む値が、読み戻すと元に戻る。印が残る雛形は throw。
- **中身の検査**（6.1, 6.3, 6.4）: 偽の zip と `.msix` で、合格の組・ファイルの欠け・余計なファイル・1 バイト違い・x64 に arm64 の exe・署名のファイル・% 符号化した日本語の名前を見る。マニフェストは、権限の追加・別名の `Executable` の違い・見える Application が 2 つ・絵の欠けが否になる。
- **束と upload**（6.5, 6.6）: 片方の欠け・版の違い・中身の違う upload が否になる。否が 2 つあれば 2 つとも返る。
- **手元の確かめの判定**（7.6, 8.2, 8.3, 9.2, 9.3）: 依存の選び方（CPU 種別の違い・版の不足・一番新しい物）、目印の文言で作った記録の 3 条件、合格・不合格・壊れた報告書。
- **後始末**（1.8）: 掴んだままのファイルを 1 つ混ぜても、残りの完成品が消え、環境変数が戻り、残った物のパスが出る。今の項目 `cleanup idempotent` は変えずに通る。
- **引数**（1.1, 3.3）: `-Msix` なしの `-MsixName` を `Test-PackageArgs` が断る。今の項目は変えずに通る。
- **絵**（6.2）: `New-MsixAssets` が 18 枚を書き、寸法が名前どおりになる。`app-icon.ps1 -SelfTest` の `seed keeps existing` も変えずに通る。

### Windows での確かめ（開発者の機械・実装のとき）

1. `tools/package.ps1 -Arch all` を指定なしで回し、変更の前と比べて zip の項目の並びが同じで、`BUILD-INFO.txt` 以外のバイトが変わらない（1.1）。同じソースから建てた exe のバイトが回ごとに変わるなら、その exe は判定の合格で代える。
2. `-Arch all -Msix` で 4 種類がそろう。`-Arch x64 -Msix` では x64 の `.msix` だけになり、古い束と upload が消える（1.2, 1.3）。
3. 雛形をわざと壊して `makeappx` を失敗させ、zip も MSIX も 1 つも残らない（1.8）。`finalize` の途中で `.msix` の移動を失敗させた場合も見る。
4. `sign` → `install` → 別名 2 つの起動 → 同じ版の入れ直し → `remove` → `clean-cert`。ストア版と zip 版の代わりに、別の Name の物が残ることを見る（2.2, 2.3, 7.1–7.8）。
5. `sandbox` の合格と、依存のフォルダを空にしたときの終了コード 3（8.1–8.5）。
6. `wack` の報告書を読めること（9.1–9.3）。

## Security Considerations

- 秘密の鍵は書き出せない指定で作り、証明書の置き場から動かさない。`target\` に置くのは公開の `.cer` だけ（7.9）。
- 自己署名の証明書を `LocalMachine\TrustedPeople` へ入れるのは開発者の手で、用が済んだら `clean-cert` が消すコマンドを出す。
- Partner Center の値は引数か環境変数だけで受け、エラーの文に出さない。完成品のマニフェストには入る（公開される値である）。
- Sandbox から書けるのは `out/` だけ。外のスクリプトは、そこから戻った物を文字として読むだけで、実行しない。ネットワークは切る。

## 設計討議の決め（2026-12-23 開発者が推奨案で一括承認）

1. **共通の関数を `tools/package-common.ps1` へ移す**。判定を 1 か所に保つ。`$SCRIPT_VERSION` は `2.2.0` に上げ、zip の変化は `BUILD-INFO.txt` の `script=` の行だけにする。
2. **⚠ の 4 つ（W1 の arm64・W4・W6・W10）は仮の答えで進め、実装の最初に測る**。W4 と W6 は測り終え、仮の答えのとおりだった。残りが外れたらそこで止めて開発者に報告する。W10 のストアの分だけは提出まで分からない。
3. **手元用の Identity** は `areka.LocalDev`・`CN=areka-localdev`、ファイル名の頭は `areka-localdev-` とする。ストアで予約する Name と同じにしない。
4. **Identity の引数が空なら終了コード 3**。空の環境変数は「渡されていない」とする。
5. **前の MSIX の片付け**: CPU 種別を 1 つだけ作る回でも古い束と upload は消し、もう一方の `.msix` は残す。`-Msix` なしの回は MSIX に触らない。
6. **絵は包むたびに `app.png` から作る**。`MaxVersionTested` は、実機で通した `10.0.26300.0` にする。
7. **WACK の `WARNING` は終了コード 0 とし、項目を印字する**。時間切れの Sandbox は開いたままにする。

入れ直しで記憶が消えるかは W9 で測った。残す指定は署名済みの物に効かないので、外してから入れる形のままにする。
