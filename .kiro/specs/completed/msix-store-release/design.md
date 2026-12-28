# Design Document: msix-store-release

## Overview

**Purpose**: タグを 1 つ push すると、zip 版と、ストアへ提出するファイルが同じコミットからでき、winget の更新の PR まで出るようにする。ストアへの提出は、開発者が変数で開けるまで止めておく。合わせて、ストアの申請に要る文と画像、利用者向けの入れ方の文書、開発者の手で行う作業のチェックリストを用意する。

**Users**: リリースを打つ開発者、ストアで areka を見つけた人、入れ方を選ぶ利用者、ストアの認定の担当者が使う。

**Impact**: `release.yml` は今の 1 回のビルドで MSIX も作る。Release の公開より後の仕事は、新しいワークフロー `store-winget.yml` が行う。`/release` は winget の PR を自分で作らず、結果を読む。アプリのコードで変わるのは、バージョン情報の窓の 1 行だけである。

**この文書の確かさ**: 既存のファイルについての記述は、2026-12-28 の作業ツリーを読んで確かめた。`msstore` と GitHub の動きは、ソースと公式の説明を読んで確かめた。ワークフロー・スクリプト・`build.mjs` は動かしていない。動かして確かめる事は「Testing Strategy」に分けて書く。選び方が分かれた所は、「決めたことと理由」に集める。

### Goals

- タグの走りで、zip と提出用のファイルが両方そろうか、何も公開されないかのどちらかになる。
- ストア・winget・crates.io のどれかが失敗しても、ほかの公開は進み、公開済みの Release は消えない。
- 失敗した処理だけを、同じ版でやり直せる。同じ版が二重に提出されない。
- 初回の提出に要る文・画像・手順が、`doc/store/` の 1 か所で読める。

### Non-Goals

- MSIX のマニフェストと、パッケージを作るスクリプトの働きの変更。`Cargo.lock` の変更。
- ストアの掲載情報を CI から書き換えること。認定の結果を待つこと。段階的な公開（rollout）。
- 書きかけの申請を CI が自動で消すこと。
- コード署名、winget-pkgs への MSIX 版の登録。
- Partner Center・Entra ID・GitHub の設定画面での操作、Secrets と変数の設定、`/release 0.4.2` の実行（どれも開発者が行う）。

## Boundary Commitments

### This Spec Owns

- `release.yml` のうち、Identity の値を渡す所・提出用のファイルの確かめ・成果物として残す所。
- ワークフロー `store-winget.yml`（ストアへの提出と winget の PR）と `pr-check.yml`（PR の確かめ）。
- スクリプト `tools/store-submit.ps1` と `tools/winget-pr.ps1`。
- Secrets と変数の名前。
- `/release` のスキルのうち、winget・ストア・PR の確かめに関わる所。
- 申請の文と画像とチェックリスト（`doc/store/`）、リリースの流れの文書（`doc/release-flow.md`）、プライバシーポリシーのページ（`book/src/privacy.md`）。
- 入れ方を 3 通りにする利用者向けの文書の直しと、バージョン情報の窓に出すポリシーの URL。

### Out of Boundary

- `tools/package.ps1` と `tools/msix-common.ps1` の働き。この spec は呼ぶだけで、書き換えない。
- `crates-io.yml` と `tools/crates-io.ps1`。`release.yml` の走り全体の成功を待つ今の形のまま使う。
- 通知の拾い方・同意の求め方（`msix-notification-listener`）。この spec は、着地した動きを文書に写すだけである。
- `manual.yml` と `book/tools/build.mjs` の検査。ポリシーのページは今の検査に通る形で書く。
- `/kiro-complete` とマージの条件。PR の確かめは必須にしない。

### Allowed Dependencies

- `tools/package.ps1 -Arch {x64|arm64|all} -Msix` と引数 `-MsixName`・`-MsixPublisher`・`-MsixPublisherDisplayName`。できる物の名前は `areka-{版}.msixupload` など（`doc/msix-packaging.md`）。
- `tools/tool-common.ps1` の `Show-Ascii` と `Invoke-Utf8Child`、`tools/msix-common.ps1` の `ConvertTo-MsixVersion` と `Get-RequiredRuntime`。
- `dist/winget/` の 4 つの雛形と `pr-body.md`。
- GitHub のランナーに入っている `gh`・`git`・`winget`。
- Microsoft の公式の道具 `msstore`（v0.4.5 に固定）。
- 新しい外部の Action は、GitHub 自身の `actions/upload-artifact` だけ。
- 向きの決まり: `release.yml` は `store-winget.yml` を知らない。`store-winget.yml` が `release.yml` の走りと成果物を読む。スクリプトはワークフローを知らず、引数と環境変数だけを読む。

### Revalidation Triggers

- `package.ps1` の引数・できる物の名前・終了コードが変わったとき。
- `release.yml` のきっかけ・ワークフローの名前・「Release を公開」と「後始末」の並びが変わったとき。
- `REQUIRED_RUNTIME` の置き場か、`dist/winget/` の雛形の印（`@VERSION@` など）が変わったとき。
- `msstore` の版を上げるとき（消す・作り直す動きを読み直す）。
- 通知の拾い方・記録の動き・ネットワークへ出る場面が変わったとき（ポリシーと認定の注意書きを見直す）。

## Architecture

### Existing Architecture Analysis

- `release.yml` は 1 つの job で、版の検査からビルド、Release の公開までを行う。段「後始末」は、始めに Release が無かった走りが失敗すると、**公開済みでも Release を消す**。このため「Release を公開」より後に段を足さない。
- `crates-io.yml` は、`release.yml` の走り全体が `success` で終わるのを待つ。`release.yml` に失敗しうる仕事を足すと、crates.io まで止まる。
- `GITHUB_TOKEN` で公開した Release は、`release: published` のワークフローを起こさない。後の仕事は `workflow_run` で受ける。
- 入力は環境変数で渡し、`${{ }}` をスクリプトの文に埋めない。比べるときは `Ordinal` を使い、印字は ASCII だけにする。新しいワークフローとスクリプトも同じにする。
- `tools/encoding-check.ps1` が、`tools/*.ps1` と `.github/workflows/*.yml` の `run:` を検査する。新しい物も自動で対象になる。

### Architecture Pattern & Boundary Map

作る所は `release.yml` に置き、出す所は `workflow_run` で起きる別のワークフローに置く。

```mermaid
graph TB
    Tag[tag push] --> Rel[release yml]
    Tag --> Crates[crates io yml]
    Rel --> GhRel[GitHub Release zip]
    Rel --> Art[run artifact msixupload]
    Rel --> Crates
    Rel --> Resolve[store winget yml resolve]
    Resolve --> Store[store job]
    Resolve --> Winget[winget job]
    Art --> Store
    Store --> PC[Partner Center]
    GhRel --> Winget
    Winget --> Pkgs[winget pkgs PR]
    Pr[pull request] --> Check[pr check yml]
    Skill[release skill] --> Resolve
```

- `store` と `winget` は互いを待たない。どちらかの失敗は、もう一方にも `release.yml` にも `crates-io.yml` にも伝わらない。
- 2 つの job を 1 つのファイルに置く。版と走りを決める段が共通で、`/release` が探す走りも 1 本で済むからである。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| CI | GitHub Actions・`windows-2025` | ビルド・提出・winget の PR・PR の確かめ | `release.yml` と同じランナー |
| 成果物 | `actions/upload-artifact` v7.0.2（`cf430e030ddbb5b0abf93d22962f4752f3646cd9`） | 提出用のファイルを 90 日残す | 受け取りは `gh run download` を使い、Action を足さない |
| ストア | `msstore` v0.4.5・`MSStoreCLI-win-x64.zip` | 提出の状態を読む・提出する | SHA256 `a47aac4fc8e48ea7a46d9ac6e99988a881000eb9750ecdc9632b90cd05389060` を確かめてから使う |
| winget | `winget validate`・`gh api` | マニフェストの検査・枝・コミット・PR | ランナーの物を使う |
| スクリプト | PowerShell 7.3 以上 | 提出と winget の判断 | `tools/` の今の形に合わせる |

`msstore` を入れる公式の Action（`microsoft/microsoft-store-apppublisher`）は使わない。その Action は CLI を取り寄せるだけで、取り寄せた物のハッシュは固定できない。Release から直に取って SHA256 を比べれば、資格情報を渡す道具の中身まで固定できる。

## File Structure Plan

### New Files

```
.github/workflows/
├── store-winget.yml                # 版と走りを決める・ストアへの提出・winget の PR
└── pr-check.yml                    # PR で zip と MSIX を作れるかを確かめる
tools/
├── store-submit.ps1                # ストアの状態を読み、提出するかを決め、提出する（-SelfTest つき）
└── winget-pr.ps1                   # マニフェストを組んで検査し、PR を出す（-DryRun・-SelfTest つき）
doc/
├── release-flow.md                 # タグの push から各公開先までの流れ・失敗のときの影響とやり直し方
└── store/
    ├── listing.md                  # 掲載情報（日英）と、申請の画面で選ぶ項目の答えの案
    ├── certification-notes.md      # 認定の注意書き・runFullTrust の理由（英語と日本語）
    ├── checklist.md                # 開発者の手で行う作業（行う順）
    └── images/
        └── pasta-desktop.png       # 掲載に使う画面の写し（日英で共用・1366×768 以上）
book/src/
└── privacy.md                      # プライバシーポリシー（日本語と英語）
.kiro/specs/completed/msix-store-release/
└── verification.md                 # 検証の記録（ポリシーの根拠の表・確かめた範囲と確かめられない範囲）
```

画面の写しを 2 枚以上にするときは、同じ `images/` に `pasta-menu.png` のように、写した物の名前で足す。

### Modified Files

| ファイル | 直す所 |
|---|---|
| `.github/workflows/release.yml` | `runs-on` を `windows-2025` にする。段「zip を作る」に `-Msix` と Identity を足す。段「提出用のファイルの確かめ」と「提出用のファイルを残す」を、「5 つの確かめ」と「Release を公開」の間に足す |
| `tools/test-all.ps1` | 段 `store submit check` と `winget pr check` と、冒頭の説明 2 行 |
| `dist/winget/pr-body.md` | 「Validated manifest locally with」を「Validated manifest with」にする（CI が検査しても正しい文にする） |
| `.claude/skills/release/SKILL.md`・`procedure.md` | 「`/release` の手順の直し」の表のとおり |
| `crates/areka/src/menu/version_info.rs`・`version_info_tests.rs` | ポリシーの URL の定数と 1 行、そのテスト |
| `README.md` | 「入手と起動」のコマンド・ストア版の案内・短い違いの表 |
| `dist/README.txt` | 「■ 起動」にストアから入れたときの起動、末尾の案内にポリシーの URL（BOM と LF を保つ） |
| `book/src/install.md` | 冒頭の文・「どちらで入れるか」の列・ストア版の入れ方、起動、上げ直し、外し方・最後の節の文 |
| `book/src/usage-folders.md`・`book/src/claude-desktop.md` | 入れ方を zip と winget の 2 通りとして書いている文（前者は 14 行目、後者は 18・40・67 行目と、その前後） |
| `book/src/usage.md`・`book/src/options.md`・`book/src/index.md` | 起動の表・winget かどうかの見分け方・フォルダの場所と上げ直しの案内。どれも読む人を zip と winget だけに分けている |
| `book/src/authors.md`・`book/src/trouble.md`・`book/src/options-dump.md`・`book/src/usage-menu.md` | 入れ方を zip と winget だけに分けている文と、バージョン情報の窓に足した行の説明 |
| `book/src/SUMMARY.md` | 「プライバシーポリシー」の行 |
| `book/AUTHORING.md` | 2 節に、ポリシーのページは案内役の口調を使わないという例外。4 節の見本を `install.md` の冒頭と同じ文にそろえる。10 節の確かめの一覧を例外に合わせる |
| `doc/README.md` | 表に `release-flow.md` と `store/` の行 |
| `doc/msix-packaging.md` | 3 章「Identity の値」に、CI の設定は `doc/store/checklist.md` を見るという 1 行 |
| `.kiro/steering/roadmap.md` | 配布と公開の決めのうち、winget の決まり・きっかけ・後段の起こし方・CI の 4 か所 |
| `.kiro/steering/tech.md` | GitHub Actions がタグの push のときだけ動くと書いた文・全体テストの段の一覧に新しい 2 段 |
| `.claude/skills/kiro-complete/SKILL.md` | 全体テストの検査の組の一覧に、新しい 2 段 |
| `.kiro/steering/structure.md` | `tools/` と `.github/workflows/` の一覧に、新しい 4 つのファイル |

## System Flows

### タグの push から公開まで

```mermaid
sequenceDiagram
    participant Dev as Developer
    participant Rel as release yml
    participant GH as GitHub
    participant SW as store winget yml
    participant MS as Partner Center
    participant WP as winget pkgs
    Dev->>Rel: push tag
    Rel->>Rel: build zip and msix, check files
    Rel->>GH: upload artifact
    Rel->>GH: publish release
    GH->>SW: workflow run completed
    SW->>GH: check run, tag and sha
    par store
        SW->>MS: read state
        SW->>MS: submit when allowed
    and winget
        SW->>WP: open pull request
    end
```

- 成果物を残す段が失敗すると、Release は公開されない。zip 版だけが先に出ることは無い。
- `crates-io.yml` は図に書いていないが、今と同じく同じタグで起き、`release.yml` の成功を待って公開する。

### ストアへ提出するかの判断

```mermaid
flowchart TD
    A[submit variable is on] -->|no| B[stop as success]
    A -->|yes| C[required values exist]
    C -->|no| D[fail with names]
    C -->|yes| E[app was published before]
    E -->|no| F[fail and show checklist]
    E -->|yes| G[pending submission exists]
    G -->|yes| H[same version in progress]
    H -->|yes| I[success and show state]
    H -->|no| J[fail and leave it untouched]
    G -->|no| K[compare published version]
    K -->|same| I
    K -->|newer on store| L[fail]
    K -->|older on store| M[submit]
```

## Requirements Traceability

| Requirement | Summary | Components | Interfaces / Flows |
|-------------|---------|------------|--------------------|
| 1.1 | 同じコミットから zip と提出用を作る | ReleaseBuild | `package.ps1 -Arch all -Msix` |
| 1.2 | Release の添付 5 つと本文は今のまま | ReleaseBuild | 「5 つの確かめ」「Release を公開」は変えない |
| 1.3 | 版の後ろに `.0` | ReleaseBuild | `ConvertTo-MsixVersion`（既存） |
| 1.4 | 失敗なら何も出さない | ReleaseBuild、StoreWingetWorkflow | 段の並び・成功した走りだけを受ける |
| 1.5 | 足りない Identity の名前を出して止まる | ReleaseBuild | 段「zip を作る」の始め |
| 1.6 | 手元用の物なら止まる | ReleaseBuild | 段「提出用のファイルの確かめ」 |
| 1.7 | 成果物として残し、Release に添付しない | ReleaseBuild | 段「提出用のファイルを残す」 |
| 1.8 | 試しの走りは何も出さない | ReleaseBuild、StoreWingetWorkflow | `PUBLISH`・`resolve` の条件 |
| 1.9 | Identity が無い試しの走りは手元用 | ReleaseBuild | 走りの結果に書く |
| 1.10 | 一部だけなら失敗 | ReleaseBuild | 段「zip を作る」の始め |
| 2.1 | 変数が開いていれば提出 | StoreWingetWorkflow、StoreSubmit | job `store` |
| 2.2 | 止めているときは成功で終える | StoreWingetWorkflow | 段「提出の変数を読む」 |
| 2.3 | 認定を待たない | StoreSubmit | `msstore publish` の終わり方 |
| 2.4 | 足りない項目の名前で失敗 | StoreSubmit | 終了コード 3 |
| 2.5 | 提出の失敗で Release を消さない | StoreWingetWorkflow | 別のワークフロー |
| 2.6 | 提出の失敗でほかを止めない | StoreWingetWorkflow | 独立した job |
| 2.7 | 提出だけをやり直せる | StoreWingetWorkflow | 「やり直し方」 |
| 2.8 | 二重に提出しない | StoreSubmit | 状態の表 |
| 3.1 | winget の PR を 1 本出す | WingetPr | job `winget` |
| 3.2 | 公開された内容と一致 | WingetPr | Release の `digest` と公開日を読む |
| 3.3 | 在る PR の URL を出す | WingetPr | 手順 2 |
| 3.4 | 検査に通らなければ出さない | WingetPr | `winget validate` |
| 3.5 | ランタイムの版の食い違い | WingetPr | `Get-RequiredRuntime` |
| 3.6 | マニフェスト 4 つだけ | WingetPr | 読み直しの判定 |
| 3.7 | URL を出し、承認を待たない | WingetPr | 走りの結果 |
| 3.8 | winget の失敗でほかを止めない | StoreWingetWorkflow | 独立した job |
| 3.9 | winget だけをやり直せる | StoreWingetWorkflow | 「やり直し方」 |
| 3.10 | トークンが無ければ失敗 | WingetPr | 終了コード 3 |
| 4.1 | x64 と arm64 を確かめる | PrCheck | matrix |
| 4.2 | 文書だけなら行わない | PrCheck | `paths-ignore` |
| 4.3 | 何も出さない | PrCheck | `contents: read` |
| 4.4 | 秘密の値を使わない | PrCheck | `secrets` を参照しない |
| 4.5 | 前の確かめを取りやめる | PrCheck | `cancel-in-progress` |
| 4.6 | 失敗した処理の名前 | PrCheck | `package.ps1` の `FAIL {段}` |
| 4.7 | 必須にしない | PrCheck | 枝の保護を設定しない |
| 5.1 | 資格情報は Secrets だけ | StoreWingetWorkflow | 名前の表 |
| 5.2 | 値を記録に出さない | ReleaseBuild、StoreSubmit、WingetPr | 「Security Considerations」 |
| 5.3 | 要る処理だけに渡す | ReleaseBuild、StoreWingetWorkflow | 段ごとの `env` |
| 5.4 | ファイルに値を書かない | StoreDocs、StoreWingetWorkflow | 着地の前の検索 |
| 6.1 | 手元で winget の PR を作らない | ReleaseSkill | 6.4 |
| 6.2 | 4 つの結果を確かめる | ReleaseSkill | 6.1・6.2 |
| 6.3 | 開発者が決めるまでやり直さない | ReleaseSkill | 6.3 |
| 6.4 | 済んだ公開を繰り返さない | ReleaseSkill | 再開の表 |
| 6.5 | 最後の報告 | ReleaseSkill | 段 7 |
| 6.6 | 提出を止めている間の報告 | ReleaseSkill | 段 7 |
| 6.7 | 文書どうしを合わせる | ReleaseSkill | 直す所の表 |
| 6.8 | 直近の PR の確かめを見る | ReleaseSkill | 1.6 |
| 7.1 | 名前と日英の説明文 | StoreDocs | `listing.md` |
| 7.2 | 書く中身 | StoreDocs | `listing.md` |
| 7.3 | 無い機能を書かない | StoreDocs | 着地の前の見直し |
| 7.4 | ライセンスの文 | StoreDocs | `listing.md` の追加のライセンス条項 |
| 7.5 | 画面の写し | StoreDocs | `images/` |
| 7.6 | 欄ごとに分ける | StoreDocs | `listing.md` |
| 7.7 | 選ぶ項目の答えの案 | StoreDocs | `listing.md` |
| 7.8 | 日本語だけであること | StoreDocs | `listing.md` |
| 7.9 | 写してよい物 | StoreDocs | `images/` |
| 8.1 | 公開の URL・日英 | PrivacyPolicy | `privacy.md` |
| 8.2 | 通知の扱い | PrivacyPolicy | 節「Windows の通知」 |
| 8.3 | ゴーストと記録と AI のアプリ | PrivacyPolicy | 節「Windows の通知」 |
| 8.4 | PC に残る情報 | PrivacyPolicy | 節「PC に残る情報」 |
| 8.5 | 外へ出る場面 | PrivacyPolicy | 節「外へ出る情報」 |
| 8.6 | 問い合わせ先と日付 | PrivacyPolicy | 節「問い合わせ先」 |
| 8.7 | 3 つの版に当てはまる | PrivacyPolicy | 版ごとの違い |
| 8.8 | 根拠の表 | VerificationRecord | `verification.md` |
| 8.9 | `dist/README.txt` の URL | UserDocs | `dist/README.txt` |
| 8.10 | バージョン情報の窓の URL | VersionInfoUrl | `header()` |
| 8.11 | 情報の守られ方 | PrivacyPolicy | 節「PC に残る情報」 |
| 9.1 | `runFullTrust` の理由 | StoreDocs | `certification-notes.md` |
| 9.2 | `userNotificationListener` の理由 | StoreDocs | `certification-notes.md` |
| 9.3 | 確かめの手順 | StoreDocs | `certification-notes.md` |
| 9.4 | アカウントなどが要らない | StoreDocs | `certification-notes.md` |
| 9.5 | 英語と日本語 | StoreDocs | `certification-notes.md` |
| 9.6 | WACK の任意の項目 | StoreDocs | `certification-notes.md` |
| 9.7 | 後から入れるゴースト | StoreDocs | `certification-notes.md` |
| 10.1 | ストア版のコマンド | UserDocs | `README.md`・`install.md` |
| 10.2 | winget 版のコマンド | UserDocs | `README.md`・`install.md` |
| 10.3 | 詳しい違いの表 | UserDocs | `install.md` |
| 10.4 | 短い違いの表 | UserDocs | `README.md` |
| 10.5 | ストア版の説明 | UserDocs | `install.md` |
| 10.6 | 公開の後に使えること | UserDocs | 添え書き |
| 10.7 | ストアから入れたときの起動 | UserDocs | `dist/README.txt` |
| 10.8 | 2 通りの文を 3 通りに | UserDocs | 直すファイルの表 |
| 11.1 | 流れと失敗の影響 | DeveloperDocs | `release-flow.md` |
| 11.2 | 初回と毎回を分ける | DeveloperDocs | `release-flow.md` |
| 11.3 | 作り方は参照だけ | DeveloperDocs | `release-flow.md` |
| 11.4 | 残りの作業を行う順に | DeveloperDocs | `checklist.md` |
| 11.5 | 済んだ作業を載せない | DeveloperDocs | `checklist.md` |
| 11.6 | 「申請 1」から続ける | DeveloperDocs | `checklist.md` |
| 11.7 | 2 つの期限 | DeveloperDocs | `checklist.md` |
| 11.8 | 断られたときの直し方 | DeveloperDocs | `checklist.md` |
| 11.9 | 初回の提出の前の確かめ | DeveloperDocs | `checklist.md` |
| 11.10 | トークンと資格情報の扱い | DeveloperDocs | `checklist.md` |
| 11.11 | `doc/README.md` の行 | DeveloperDocs | `doc_tree_guard_test.rs` |
| 11.12 | `roadmap.md` の決め | DeveloperDocs | 4 か所 |
| 11.13 | 開発者の作業の手前で止まる | DeveloperDocs、VerificationRecord | 「着地の順」 |
| 12.1 | 着地した通知に合わせる | VerificationRecord | 「通知の spec に合わせて書く所」 |
| 12.2 | 先に着地しない | VerificationRecord | 「着地の順」 |
| 12.3 | この spec の PR で動く | PrCheck | 最初の走り |
| 12.4 | 確かめた範囲を分けて書く | VerificationRecord | 「Testing Strategy」 |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|-------|--------|--------------|------------------|-----------|
| ReleaseBuild | CI | zip と提出用のファイルを作って残す | 1.1–1.10, 5.2, 5.3 | `package.ps1` (P0) | Batch |
| StoreWingetWorkflow | CI | 版と走りを決め、2 つの仕事を起こす | 1.4, 1.8, 2.1, 2.2, 2.5–2.7, 3.8, 3.9, 5.1, 5.3, 5.4 | ReleaseBuild (P0) | Batch |
| StoreSubmit | tools | 状態を読み、提出する | 2.1, 2.3, 2.4, 2.8, 5.2 | `msstore` (P0) | Service, State |
| WingetPr | tools | マニフェストを組み、PR を出す | 3.1–3.7, 3.10, 5.2 | `gh`・`winget` (P0) | Service |
| PrCheck | CI | PR で作れるかを確かめる | 4.1–4.7, 12.3 | `package.ps1` (P0) | Batch |
| ReleaseSkill | skill | 結果を読んで報告する | 6.1–6.8 | StoreWingetWorkflow (P0) | 手順 |
| VersionInfoUrl | app | ポリシーの URL を出す | 8.10 | PrivacyPolicy (P1) | Service |
| PrivacyPolicy | docs | 情報の扱いを公開する | 8.1–8.7, 8.11 | 通知の spec (P0) | 文書 |
| StoreDocs | docs | 申請に入れる文と画像 | 5.4, 7.1–7.9, 9.1–9.7 | 通知の spec (P0) | 文書 |
| UserDocs | docs | 入れ方の案内 | 8.9, 10.1–10.8 | 通知の spec (P0) | 文書 |
| DeveloperDocs | docs | 流れとチェックリスト | 11.1–11.13 | StoreWingetWorkflow (P1) | 文書 |
| VerificationRecord | docs | 確かめの記録 | 8.8, 11.13, 12.1, 12.2, 12.4 | 全部 (P1) | 文書 |

### Secrets と変数の名前

値は書かない。どれもリポジトリの Secrets と変数に置く。

| 名前 | 種類 | 中身 | 読む段 | 設定する時期 |
|---|---|---|---|---|
| `MSIX_IDENTITY_NAME` | Secret | `Package/Identity/Name` | `release.yml`「zip を作る」 | 次の `/release` の前 |
| `MSIX_IDENTITY_PUBLISHER` | Secret | `Package/Identity/Publisher` | 同上 | 次の `/release` の前 |
| `MSIX_PUBLISHER_DISPLAY_NAME` | 変数 | `Package/Properties/PublisherDisplayName` | 同上 | 次の `/release` の前 |
| `WINGET_PKGS_TOKEN` | Secret | winget のフォークへ書き込むトークン | `store-winget.yml`「winget の PR を出す」 | 次の `/release` の前 |
| `PARTNER_CENTER_TENANT_ID` | Secret | Entra ID のテナント | `store-winget.yml`「ストアへ提出する」 | 初回の公開の後 |
| `PARTNER_CENTER_SELLER_ID` | Secret | 販売者の番号 | 同上 | 初回の公開の後 |
| `PARTNER_CENTER_CLIENT_ID` | Secret | Entra ID のアプリ | 同上 | 初回の公開の後 |
| `PARTNER_CENTER_CLIENT_SECRET` | Secret | そのアプリの秘密の値 | 同上 | 初回の公開の後 |
| `STORE_PRODUCT_ID` | Secret | ストアの製品 ID | 同上 | 初回の公開の後 |
| `STORE_SUBMIT` | 変数 | `on` のときだけ提出する。未設定とほかの値は提出しない | `store-winget.yml`「提出の変数を読む」 | 上の 5 つの後、最後 |

- 表示名を Secret にしない。Secret の値は記録の中で伏せ字になる。表示名がリポジトリの URL などに含まれる語だと、関係の無い文まで伏せ字になって読めない。
- 製品 ID は秘密の値ではないが、`msstore` が印字するので、公開の前に記録へ出ないよう Secret に置く。

### CI

#### ReleaseBuild

| Field | Detail |
|-------|--------|
| Intent | タグの走りで zip と提出用のファイルをそろえ、そろわなければ何も公開しない |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9, 1.10, 5.2, 5.3 |

**段の並び**（太字が変わる所。ほかの段は変えない）

改行の設定 → 取り出し → Rust の固定 → 版の検査 → 見どころの検査 → 既存の Release の検査 → リリースノートを作る → 道具の用意 → 環境の記録 → **zip を作る** → 5 つの確かめ → **提出用のファイルの確かめ** → **提出用のファイルを残す** → Release を公開 → 後始末

段の名前「zip を作る」は変えない。`permissions` も今の `contents: write` のままでよい（成果物を残す操作には、走りに自動で渡る権限が使われる）。

**段「zip を作る」**

- `env` は `MSIX_IDENTITY_NAME`・`MSIX_IDENTITY_PUBLISHER`・`MSIX_PUBLISHER_DISPLAY_NAME` の 3 つ。この段だけに渡す。
- 本文は、次の順に行う。
  1. 3 つの値を変数へ写し、このプロセスの環境変数から消す。ビルドで動く子のプロセス（`build.rs` など）に見せないためである。
  2. 値が入っている数を数える。

     | 走り | 入っている数 | 動き |
     |---|---|---|
     | タグの push | 3 | 3 つの引数を渡す |
     | タグの push | 0〜2 | 足りない設定の名前を `::error::` で出し、終了コード 1 |
     | 試しの走り | 3 | 3 つの引数を渡す |
     | 試しの走り | 1〜2 | 足りない設定の名前を `::error::` で出し、終了コード 1 |
     | 試しの走り | 0 | 引数を渡さない（手元用の物ができる） |

  3. `pwsh -NoProfile -NonInteractive -File ./tools/package.ps1 -Arch all -Msix`（と 3 つの引数）を、引数の配列で呼ぶ。終了コードの渡し方は今のまま。

環境変数の名前を `AREKA_MSIX_*` にしない。`package.ps1` がその名前を直に読むので、消し忘れても動いてしまい、誤りに気付けないからである。

**段「提出用のファイルの確かめ」**（`id: upload`）

- `target/package/areka-{版}.msixupload` が在れば、その名前と SHA256 を印字し、出力 `path` に置き場を入れる。
- 無いとき、タグの走りなら失敗で終わる。Identity に手元用の値が設定されていると、できる名前が `areka-localdev-` で始まるので、ここで止まる。
- 無いとき、試しの走りなら、手元用の物を作ったことと、ストアへ提出するファイルを作っていないことを走りの結果（`GITHUB_STEP_SUMMARY`）に書き、成功で終わる。
- 走りの結果に書く文は、英語の短い文にする。`encoding-check.ps1` の規則 A が、`run:` の中の文字列に ASCII だけを許すからである。ほかのワークフローとスクリプトも同じにする。

**段「提出用のファイルを残す」**

- `if: steps.upload.outputs.path != ''`。`actions/upload-artifact` を使い、`name: msixupload`・`retention-days: 90`・`compression-level: 0`・`if-no-files-found: error`・`overwrite: true` とする。`overwrite` は、同じ走りの「Re-run」で名前がぶつからないようにするため。
- 「Release を公開」より前に置く。後に置くと、失敗したときに「後始末」が公開済みの Release を消す。

##### Batch / Job Contract

- Trigger: タグ `v*` の push、または `workflow_dispatch`（今と同じ）。
- Output: Release（タグの走りだけ）と、成果物 `msixupload`（中身は `areka-{版}.msixupload` 1 つ）。
- Idempotency & recovery: 今と同じ。Release が残っていない失敗は「Re-run」できる。

#### StoreWingetWorkflow

| Field | Detail |
|-------|--------|
| Intent | 信用できるタグの走りだけを受け、提出と winget の PR を別々に行う |
| Requirements | 1.4, 1.8, 2.1, 2.2, 2.5, 2.6, 2.7, 3.8, 3.9, 5.1, 5.3, 5.4 |

**全体の設定**

```yaml
name: store-winget
run-name: store-winget ${{ github.event_name == 'workflow_dispatch' && format('v{0}', inputs.version) || github.event.workflow_run.head_branch }}
on:
  workflow_run:
    workflows: [release]
    types: [completed]
  workflow_dispatch:
    inputs:
      version:
        description: 出す版（v を付けない。例 0.4.2）
        required: true
        type: string
permissions:
  contents: read
  actions: read
concurrency:
  group: store-winget-${{ github.event_name == 'workflow_dispatch' && format('v{0}', inputs.version) || github.event.workflow_run.head_branch }}
  cancel-in-progress: false
```

- 走りの題が `store-winget v{版}` になる。`/release` は、この題で版ごとの走りを見分ける。
- `concurrency` は版ごとに分ける。全体で 1 つにすると、試しの走りの終わりで起きた空の走りが、待っている本物の走りを押し出すことがある。

**job `resolve`**

- 条件は次のどちらか。当たらなければ job が飛ばされ、後の 2 つも動かない。
  - `workflow_dispatch` で、`github.ref` が `refs/heads/main`。
  - `workflow_run` で、元の走りの `event` が `push`・`conclusion` が `success`・`head_repository.full_name` が `github.repository` と同じ。
- 段は 1 つ。題の値を環境変数 `TAG` で受け、次を順に確かめる。
  1. `^v[0-9]+\.[0-9]+\.[0-9]+\z` に合う。
  2. `gh api repos/{repo}/commits/refs/tags/{TAG}` でタグのコミットを読む（注釈付きのタグでも、指しているコミットが返る。`tags/{TAG}` の形は 422 になる）。
  3. 元になる `release.yml` の走りを決める。`workflow_run` のときは、`github.event.workflow_run.id` の走りを `gh api repos/{repo}/actions/runs/{id}` で直に読み、`.github/workflows/release.yml` の走りであることと、下と同じ条件を確かめる。終わったばかりの走りは、一覧にすぐ載るとは限らないからである。手での起動のときは、`gh api repos/{repo}/actions/workflows/release.yml/runs`（`event=push`・`branch={TAG}`・`status=success`）から、`head_branch` が `TAG`、`head_sha` がタグのコミット、`head_repository.full_name` が自分のリポジトリの走りを取り、いちばん新しい 1 本を選ぶ。無ければ、何も出さずに失敗で終わる。
- 出力は `version`・`sha`・`run_id`。後の job はこの 3 つだけを使い、元の出来事の値を直に読まない。
- 手での起動でも同じ確かめを通る。タグを付け直した版では、古いコミットの走りが 3 で外れる。

**job `store`**（`needs: resolve`・上限 45 分）

この job にだけ、版によらない `concurrency`（`group: store-submit`・`cancel-in-progress: false`）を足す。2 つの版の job が同時に状態を読み、後の方が先の方の申請を消すことを防ぐ。待っている間にもっと新しい版の job が並ぶと、先に待っていた方は取りやめになる。そのときは、取りやめになった版を提出しなくてよい。

| 順 | 段 | 中身 |
|---|---|---|
| 1 | 提出の変数を読む | `STORE_SUBMIT` が `on` と字のとおり同じなら出力 `submit=true`。違えば「提出を止めている」と走りの結果に書いて成功 |
| 2 | 取り出し | `main` を取り出す（`persist-credentials: false`） |
| 3 | 提出用のファイルを受け取る | `gh run download {run_id} --name msixupload`。`GH_TOKEN` は `github.token` |
| 4 | msstore を取り寄せる | `gh release download v0.4.5 --repo microsoft/msstore-cli` で zip を取り、SHA256 を比べてから開く |
| 5 | ストアへ提出する | `tools/store-submit.ps1`。Secrets の 5 つはこの段だけに渡す |

2〜5 は `if: steps.switch.outputs.submit == 'true'`。止めている間は「ストアへ提出する」が `skipped` になり、`/release` はこれで「止めている」を見分ける。

**job `winget`**（`needs: resolve`・上限 20 分）

| 順 | 段 | 中身 |
|---|---|---|
| 1 | 取り出し | `main` を取り出す（`persist-credentials: false`）。続けて `git fetch --depth 1 origin {sha}` でタグのコミットを足す |
| 2 | winget の PR を出す | `tools/winget-pr.ps1 -Version {版} -SourceCommit {sha}`。`WINGET_PKGS_TOKEN` はこの段だけに渡す |

- スクリプトと雛形は `main` の物を使う。Release の後に見つかった誤りを `main` で直し、同じ版でやり直せるようにするためである。areka が要るランタイムの版は、タグのコミットから読む。
- 公開のリポジトリなので、`git fetch` に資格情報は要らない。

**やり直し方**

| 場面 | やり方 |
|---|---|
| 片方だけが、通信の失敗などで落ちた | `gh run rerun {id} --failed`。落ちた job だけが、同じ中身でもう一度動く |
| スクリプトか設定を直した後・30 日を過ぎた | `gh workflow run store-winget.yml -f version={版}`。両方の job が動くが、済んだ方は「済んでいる」と読んで何もしない |

成果物が 90 日で消えた後は、その版をストアへ提出できない。次の版で提出する。

### tools

#### StoreSubmit

| Field | Detail |
|-------|--------|
| Intent | 今の申請を壊さずに、その版を 1 回だけ提出する |
| Requirements | 2.1, 2.3, 2.4, 2.8, 5.2 |

**呼ぶ形**

```powershell
tools/store-submit.ps1 -Version <X.Y.Z> -Package <.msixupload> -Msstore <msstore.exe>
tools/store-submit.ps1 -SelfTest
```

- 読む環境変数: `PARTNER_CENTER_TENANT_ID`・`PARTNER_CENTER_SELLER_ID`・`PARTNER_CENTER_CLIENT_ID`・`PARTNER_CENTER_CLIENT_SECRET`・`STORE_PRODUCT_ID`。
- 終了コード: 0＝提出した・すでに提出か公開が済んでいる、1＝失敗、3＝値が足りないか引数が不正。

**手順**

1. 5 つの環境変数を確かめる。空の物が在れば、名前だけを全部出して 3 で終わる。
2. `msstore reconfigure --tenantId … --sellerId … --clientId … --clientSecret …`。
3. `msstore apps get {製品 ID}` と `msstore submission get {製品 ID}` の標準出力（JSON）を読む。
   どちらかが申請やアプリの形の JSON でなければ、失敗で終わる。`msstore` は、アプリが見つからないときも `-1` という JSON を書き、終了コード 0 で終わるからである。
4. 関数 `Get-StoreAction` が、下の状態の表で動きを決める。
5. 提出するときは `msstore publish {ファイル} --appId {製品 ID} --replacePackages --uploadTimeout 1800`。終了コードが 0 でなければ失敗。
6. 結果を 1 行で印字し、走りの結果にも書く。形は `store: submitted {版}`・`store: already in progress {版} ({状態})`・`store: already published {版}`。

##### State Management

`Get-StoreAction` の入力は、`PendingApplicationSubmission` の有無・`LastPublishedApplicationSubmission` の有無・`submission get` が返した申請（`Status` と `ApplicationPackages`）・版。上から順に当てはめる。

| 順 | 見えた状態 | 動き |
|---|---|---|
| 1 | 公開済みの申請が無い | 失敗。初回は `doc/store/checklist.md` の手順で開発者が提出する、と出す |
| 2 | 進行中の申請が在り、その版の物を含み、状態が `CommitStarted`・`PreProcessing`・`Certification`・`PendingPublication`・`Publishing`・`Published`・`Release` のどれか | 成功。提出しない |
| 3 | 進行中の申請が在るが、2 に当たらない（書きかけ・別の版・失敗した状態） | 失敗。状態を出し、申請には触らない |
| 4 | 進行中の申請が無く、公開済みの版が同じ | 成功。提出しない |
| 5 | 進行中の申請が無く、公開済みの版がこの版より新しい | 失敗 |
| 6 | 進行中の申請が無く、公開済みの版がこの版より古い | 提出する |
| 7 | 版を読めないなど、どれにも当たらない | 失敗 |

- 「その版の物を含む」は、`FileStatus` が `PendingDelete` でない物のうち、`Version` が `ConvertTo-MsixVersion` の値と同じか、`FileName` が `areka-{版}.msixupload` と同じ物が在ること。
- 3 で止めるのは、`msstore publish` が、進行中の申請を**聞かずに消して**作り直すからである。開発者が Partner Center で書いている申請や、認定中の前の版を失わない。
- アップロードの途中で失敗すると、書きかけの申請が残り、やり直しは 3 で止まる。開発者が Partner Center でその申請を消してからやり直す。この手順は `doc/release-flow.md` に書く。
- `--replacePackages` を付ける。付けないと `msstore` は、同じ拡張子の古い物を 1 つだけ外す。ストアが古い物を別の拡張子の名前で返すと、古い版が残る。

**Implementation Notes**

- `msstore` は JSON を標準出力へ、人が読む文を標準エラーへ出す。`Invoke-Utf8Child` で別々に受ける。
- 標準出力は印字しない。申請の JSON には、期限つきで書き込める URL（`FileUploadUrl`）が入る。失敗のときに出すのは、標準エラーから次の物を消し、残りの末尾を `Show-Ascii` に通した物だけにする。
  - 表の行。罫線（U+2500〜U+257F）を含む行は、行ごと捨てる。`msstore` は申請のエラー・警告・認定の報告を表で書き、エラーの文はパッケージの名前と発行者を含みうる。折り返したセルの中では、値が罫線と空白で分かれるので、伏せ字にできない。捨てたときは、表を省いたことと、詳細が Partner Center に在ることを ASCII で出す。
  - 5 つの環境変数の値。
  - `apps get` が返した `PackageIdentityName`・`PublisherName`・`PackageFamilyName`。`apps get` が成功した後の文から消す。空か、無い項目は飛ばす。
  - URL の `?` より後ろ。
- `msstore` v0.4.5 の表は、出力先が端末でなくても罫線で書かれ、ASCII の枠には替わらない。
- `msstore` に `--verbose` を付けない。付けると、同じ URL が標準エラーにも出る。

#### WingetPr

| Field | Detail |
|-------|--------|
| Intent | 公開された Release と一致するマニフェストで、PR を 1 本だけ出す |
| Requirements | 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 3.10, 5.2 |

**呼ぶ形**

```powershell
tools/winget-pr.ps1 -Version <X.Y.Z> -SourceCommit <sha>   # PR を出す
tools/winget-pr.ps1 -DryRun [-Version <X.Y.Z>]             # 組んで検査するだけ。省いた版はいちばん新しい Release
tools/winget-pr.ps1 -SelfTest
```

- 読む環境変数: `WINGET_PKGS_TOKEN`（`-DryRun` では読まない）。読んだ後に環境変数から消し、`gh` を呼ぶ間だけ `GH_TOKEN` に入れる。
- 終了コード: 0＝PR を出した・すでに在る・`-DryRun` の検査に通った、1＝失敗、3＝値が足りないか引数が不正。

**手順**（今の `/release` の 6.4 と同じ判断を、スクリプトに移す）

1. トークンが無ければ、`WINGET_PKGS_TOKEN` の名前を出して 3 で終わる。
2. `gh pr list --repo microsoft/winget-pkgs --head Areka.Areka.Portable-{版} --state all`。1 本でも在れば、`winget: exists {URL}` を出して終わる。
3. `gh api repos/ekicyou/areka/releases/tags/v{版}` から、2 つの zip の `digest` と公開日（UTC の日付）を読む。`digest` が `sha256:` と 64 桁でなければ失敗。
4. 雛形の 4 つの印を置き換え、`target/winget/{版}/` に書く。`@` で囲んだ印が残っていたら失敗。改行と BOM は雛形のまま変えない。
5. `git show {SourceCommit}:crates/areka-reactor/src/api.rs` と `runtime_check.rs` を `Get-RequiredRuntime` に渡し、頭の 3 つの数字を `MinimumVersion` と比べる。違えば 2 つの版を出して失敗。
6. `winget validate --manifest {フォルダ} --disable-interactivity`。0 でなければ失敗。ただし、警告つきの合格（`0x8A150028`）で、警告が全部「先頭の行の URL が形に合わない」なら通す。ランナーの `winget` は古く、雛形の `ManifestVersion` を知らないので、この警告を必ず出す。`-DryRun` はここで終わる。
7. フォークに枝 `Areka.Areka.Portable-{版}` を作る。先頭は、フォーク自身の `master`。枝が在れば、そのまま使う。
8. `compare` の `ahead_by` が 0 のときだけ、`createCommitOnBranch` で 4 ファイルを 1 つのコミットにして置く。
9. `compare` を読み直し、`ahead_by` が 1、変更が `manifests/a/Areka/Areka/Portable/{版}/` の下の `added` 4 つだけ、各 SHA が手元のファイルの `git hash-object --no-filters` と同じであることを確かめる。違えば PR を出さずに失敗。
10. `gh pr create` で PR を出し、`winget: created {URL}` を印字して走りの結果にも書く。

`-DryRun` の `SourceCommit` は `HEAD` とする。

**枝の元にするコミット**

- フォーク `ekicyou/winget-pkgs` 自身の `master` の先頭を使う。`workflow` の権限が無いトークンでは、フォークに無い中身のワークフローのファイルを含む枝を作れない（GitHub の公式の説明）。上流の `.github/workflows` は変わるので、上流の先頭から作ると、失敗する版が出る。フォークの `master` から作れば、ワークフローのファイルは在る物と同じなので、`public_repo` だけで足りる見込みである。
- 足すのは新しいファイル 4 つだけなので、`master` が上流より古くても、PR の差分は変わらない。
- 手順 8 と 9 の `compare` は、今と同じく上流の `master` と比べる。フォークの `master` に上流に無いコミットが在ると、`ahead_by` が 1 にならず、PR を出さずに失敗する。そのときは、開発者がフォークの画面で「Sync fork」を押し、作った枝を消してからやり直す。
- フォークの `master` は、CI から上流に合わせない。チェックリストに、`/release` の直前に「Sync fork」を押す手順を入れる。

**自分の検査（2 つのスクリプトに共通）**

- 判断の関数は、ネットを使わずに `-SelfTest` で確かめる。`tools/test-all.ps1` に 1 段ずつ足す。
- `store-submit.ps1` は、状態の表の 7 行・足りない値の名前・申請の形でない JSON（`-1`）・URL の `?` より後ろを消すことを確かめる。
- `winget-pr.ps1` は、印の置き換え・残った印・`digest` の形・ランタイムの版の食い違い・読み直しの判定（ファイルが 5 つ・`modified`・SHA の違い）を確かめる。
- 印字は ASCII だけにする。

### PrCheck

| Field | Detail |
|-------|--------|
| Intent | タグを打つ前に、配布物を作れないことに気付く |
| Requirements | 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7, 12.3 |

```yaml
name: pr-check
on:
  pull_request:
    branches: [main]
    paths-ignore: ['.kiro/**', '.claude/**', 'doc/**', 'book/**', 'README.md']
permissions:
  contents: read
concurrency:
  group: pr-check-${{ github.ref }}
  cancel-in-progress: true
```

- **job `package`**: `matrix.arch` は `x64` と `arm64`、`fail-fast: false`、ランナーは `windows-2025`、上限 60 分。段は `release.yml` の「改行の設定」「取り出し」「Rust の固定」「道具の用意」と同じ物の後に、`package.ps1 -Arch {arch} -Msix` を呼ぶ 1 段。引数の Identity は渡さないので、手元用の物ができる。
- **job `winget`**: `tools/winget-pr.ps1 -DryRun`。公開済みのいちばん新しい Release でマニフェストを組み、ランナーの `winget` で検査する。`GH_TOKEN` は読むだけの `github.token`。雛形の誤りと、ランナーで `winget validate` が動くことを、タグの前に確かめられる。
- 外すパスは上の 5 つだけにする。`**/*.md` では外さない。`THIRD-PARTY-NOTICES.md` は zip に入り、`areka.exe` にも埋め込まれるからである。`dist/` も外さない。
- 1 つの CPU 種別ずつ作るので、束と `.msixupload` は確かめない。束まで見ると 1 つの job で約 18 分かかり、分ければ約 10 分で終わる。束は、着地の前の試しの走りと、タグの走りが確かめる。
- PR がすぐマージされても、走りは最後まで続く。今の `manual.yml` の PR の走りで、そうなることを確かめた。
- フォークからの PR でも `pull_request` は秘密の値を渡さない。`pull_request_target` は使わない。

`RUST_TOOLCHAIN` と道具の版は `release.yml` と 2 か所に書く。まとめるための仕組みは足さず、`procedure.md` の「見直すきっかけ」に、2 つをそろえることを書く。

### ReleaseSkill

| Field | Detail |
|-------|--------|
| Intent | 手元で winget を触らず、4 つの公開先の結果を読んで報告する |
| Requirements | 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 6.7, 6.8 |

**`/release` の手順の直し**

`procedure.md`:

| 所 | 直し |
|---|---|
| 冒頭の「使う道具」 | 手元で使わなくなる `winget` を消す |
| 「止まり方の決まり」 | 報告の形の「公開済みの公開先」に、ストアへの提出を足す |
| 段 1（1.6 を新しく足す） | 直近の PR の確かめを見る（下の「1.6 の読み方」） |
| 4.3 | 「PR の CI は待たない」の理由に、「直近に入った PR の確かめは 1.6 で見てある」を足す |
| 6.1 | 題を「走りを見つけて裏で待つ」にし、3 本目 `store-winget.yml` を足す（下の「走りの見分け方」） |
| 6.2 | 表に、ストアと winget の行を足す（下の「結果の読み方」） |
| 6.3 | 1 行目のやり直せる原因に、Identity の設定の漏れか誤りを足す。最後の行を「ストアへの提出か winget の処理だけが赤」に替える。Release と crates.io は出し直さない。してよいことは、`doc/release-flow.md` のやり直し方のどちらか。開発者が決めるまで行わない |
| 6.4 | マニフェストを組む・枝を作る・PR を出す手順を消し、「ストアと winget の結果を読む」にする。`gh pr list --author ekicyou` で前の版の `Needs-Author-Feedback` を読む所は残す |
| 「タグの付け直し」1 | どこにも公開していない条件に、「`store-winget v{版}` の走りで、ストアへの提出が成功していない」を足す |
| 段 7 | 1 行目の条件を「6.2 が全部緑」にする。ストアへの提出の状態（提出した・済んでいた・止めている）を足す。止めているときは、Release の走りの URL（成果物 `msixupload`）と `doc/store/checklist.md` を載せる |
| 「再開のときの事実の読み方」 | タグが在る行の「6.4（PR が在れば 1 だけで済む）」を「6.4 の読み取り」にする。再開は読むだけで、提出も PR も起こさない。次の版が指示されている行で、前の版の赤がストアか winget だけなら、示して止まり、開発者が決めたら次の版へ進む |
| 「見直すきっかけ」 | `store-winget.yml`・`pr-check.yml`・`tools/store-submit.ps1`・`tools/winget-pr.ps1` の名前・題・終わり方・印字の形。`release.yml` と `pr-check.yml` の Rust と道具の版をそろえること。Identity の設定の名前 |
| 「開発者の設定」 | 許可のルールの文から、winget のフォークの枝・コミット・PR の部分を消す。外へ出るコマンドの一覧から「6.4 の 3 と 4 の `gh api`」を消し、`gh workflow run` を足す |

`SKILL.md`: 説明の `update PR to microsoft/winget-pkgs` を「check the Store submission and the winget PR made by CI」に替える。概要の 1 に PR の確かめを、6 に 3 本目の走りを書く。Rules の「the two `gh api` writes of 6.4」を `gh workflow run` に替える。

**1.6 の読み方**

1. `gh run list --workflow pr-check.yml --limit 100 --json headSha,status,conclusion,url,createdAt` を読む。
2. `gh pr list --state merged --base main --limit 50 --json number,title,headRefOid,mergedAt` を、マージの新しい順に見て、`headRefOid` が 1 に在る最初の PR を取る。文書だけの PR は走りが無いので、飛ばされる。
3. その走りが `completed` で `success` なら合格。終わっていないか、失敗しているか、当たる PR が無ければ、PR の番号・走りの URL・状態を示して止まる。

「直近」を、`main` に入った PR の中で決める。開いたままの PR の失敗は、リリースする中身と関わりが無いからである。

**走りの見分け方**

- `gh run list --workflow store-winget.yml --limit 20 --json databaseId,displayTitle,status,conclusion,createdAt` から、`displayTitle` が `store-winget v{版}` の、いちばん新しい走りを取る。`headBranch` は使えない。`workflow_run` の走りでは `main` になる。
- 候補は、`conclusion` が `skipped` でなく、`createdAt` が Release の走りの終わった時刻以後の物に限る。`workflow_run` は元の走りが失敗しても起きるので、タグの走りをやり直した後には、全部の job が飛ばされた同じ題の走りが残っているからである。再開のときと、手で起動した走りを読むときも、同じ条件で選ぶ。
- 当たる走りが無ければ、まだ起きていないと読んで待つ。数分待っても見つからなければ報告する。

**結果の読み方**

| 相手 | やり方 | 緑の条件 |
|---|---|---|
| ストアへの提出 | `gh run view {id} --json jobs` の job `store` と、その段「ストアへ提出する」 | job が `success`。段が `success` なら提出した（記録の `store: …` の行で、提出したか、済んでいたかを読む）。`skipped` なら止めている |
| winget | `gh pr list --repo microsoft/winget-pkgs --head Areka.Areka.Portable-{版} --state all --json number,url,state,author` | job `winget` が `success` で終わり、`ekicyou` が出したその版の PR が 1 本在る（CI は、ほかの人が同じ名前の枝から出した PR でも `winget: exists` で成功する） |

### VersionInfoUrl

| Field | Detail |
|-------|--------|
| Intent | アプリの中からポリシーの場所を読める |
| Requirements | 8.10 |

```rust
pub(crate) const PRIVACY_POLICY_URL: &str = "https://ekicyou.github.io/areka/privacy.html";
```

- `header()` の `REPOSITORY_URL` の次の行に `プライバシーポリシー: {PRIVACY_POLICY_URL}` を足す。空行とライセンスはその後ろ。
- テスト `header_order_and_content` は、行の並びを新しい形で確かめる。加えて、`dist/README.txt` に同じ URL が在ることを確かめる。`build.mjs` が `dist/README.txt` の URL を実際のページと照らすので、窓の URL もページの名前の変更に気付ける。

### 文書

#### PrivacyPolicy

| Field | Detail |
|-------|--------|
| Intent | areka が情報をどう扱うかを、日本語と英語の 1 ページで公開する |
| Requirements | 8.1, 8.2, 8.3, 8.4, 8.5, 8.6, 8.7, 8.11 |

URL は `https://ekicyou.github.io/areka/privacy.html`。`manual.yml` が `main` の push で公開する。日本語の節を先に、同じ並びの英語の節を後に置く。見出しは次のとおり。

| 日本語の見出し | 書くこと |
|---|---|
| 最後に直した日と当てはまる版 | 日付。zip 版・winget 版・ストア版のすべてに当てはまること |
| Windows の通知 ◆ | 読む目的・読む項目・動いているゴーストへ渡すこと・areka は保存も送信もしないこと・許可の取り消し方。ゴーストが受け取った中身の扱いは作者によること。通知を受け取ってすぐに返す台詞は記録で省かれるが、選択肢の文字・別のイベントの台詞・ほかのゴーストへ回る台詞に使うと記録に残りうること。バルーンの絵や記録を通じて AI のアプリへ渡りうること |
| PC に残る情報 | 記憶・記録・エラーの知らせ・取り寄せたファイルの置き場（zip 版・winget 版・ストア版の違い）・残る日数・消し方・誰が読めるか |
| 外へ出る情報 | ネットワーク更新・台本が指す URL からのインストール・リンクやファイルを開くこととプログラムの起動・AI のアプリとの接続・ゴーストのプログラムが行う通信。それぞれ、伝わる情報と、利用者が選べること。AI のアプリの待ち受けは、つなぐ設定をしなくても始まり、同じ PC のほかのプログラムからもつなげること |
| 問い合わせ先 | GitHub の Issues。書いた内容が公開されることも添える |

- `build.mjs` は、節の中のどの語で検索しても、その節が上限の件数の内に出ることを確かめる。英語の節を足すと、よくある英語の語でほかの節が押し出されることがある。**最初に、短い仮の日英の文を置いて `node book/tools/build.mjs` を回す。** 落ちたら、英語の節を減らして 1 つの節にまとめる。検査の側は緩めない。
- 書いた動きの 1 つずつに、`verification.md` の表で、根拠のコードか文書を示す。

#### StoreDocs

| Field | Detail |
|-------|--------|
| Intent | 申請の画面へそのまま写せる文と画像を持つ |
| Requirements | 5.4, 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 7.7, 7.8, 7.9, 9.1, 9.2, 9.3, 9.4, 9.5, 9.6, 9.7 |

- `listing.md`: 1 つの欄を 1 つの見出しにし、日本語と英語を並べる。欄は、名前・説明 ◆・短い説明・主な機能 ◆・検索の語・追加のライセンス条項・Web サイト・プライバシーポリシーの URL・画面の写し。続けて、分類・価格（無料）・市場・年齢の区分の質問 ◆ の答えの案を表で置く。
- `certification-notes.md`: 「Restricted capabilities の欄」と「認定の注意書きの欄 ◆」を分ける。英語の文を先に、日本語の文を後に置く。注意書きは、起動・会話・右クリックメニュー・通知への反応・終了の順の手順を番号つきで書く。欄の字数の上限を、着地の前に申請の画面か公式の説明で確かめる。
- `images/pasta-desktop.png`: 実機で「窓際のぱすたさん」を起動して写す。ゴーストの後ろに無地の窓を置いて背景にし、壁紙の設定は変えない。ほかの窓・タスクバー・通知・利用者名を写さない。掲載の前に開発者が中身を確かめる。
- どのファイルにも、Identity の値・製品 ID・資格情報を書かない。着地の前に、差分を `Identity`・`CN=`・`9N`・`secret` で検索し、当たりを 1 つずつ読む。

#### UserDocs

| Field | Detail |
|-------|--------|
| Intent | zip・winget・ストアを比べて選べる |
| Requirements | 8.9, 10.1, 10.2, 10.3, 10.4, 10.5, 10.6, 10.7, 10.8 |

- `install.md` の表の行は、入れ方・上げ直し方・記憶の場所・アンインストールで記憶が消えるか・通知の拾い方 ◆・Claude Desktop の中継の起動のしかた。`README.md` の短い表は、このうち 4 行（更新・記憶の場所・記憶が消えるか・通知 ◆）だけにする。
- ストア版の添え書きは「**【ストアでの公開の後】**」の形にそろえる。公開の後に、開発者がこの印を検索して外せる。
- コマンドは、ストア版が `winget install -e --name areka -s msstore`、winget 版が `winget install -e --id Areka.Areka.Portable`。
- 文の口調は、`book/AUTHORING.md` に従う。

#### DeveloperDocs

| Field | Detail |
|-------|--------|
| Intent | リリースの流れと、開発者の手で行う作業を読める |
| Requirements | 11.1, 11.2, 11.3, 11.4, 11.5, 11.6, 11.7, 11.8, 11.9, 11.10, 11.11, 11.12, 11.13 |

`doc/release-flow.md` の章: 1. 流れの図と順／2. 毎回 CI が行うこと／3. 初回だけ手で行うこと（`doc/store/checklist.md` へのリンク）／4. 失敗したときの影響とやり直し方の表（書きかけの申請と失敗した申請の片づけ方と、提出の走りの間は Partner Center で申請を触らないことを含む）／5. Secrets と変数の名前。パッケージの作り方は `doc/msix-packaging.md`、crates.io のやり直しは `doc/crates-io-publish.md` を参照する。

`doc/store/checklist.md` の順:

| 順 | 作業 | 時期 |
|---|---|---|
| 0 | 目安の 2 つの期限（名前の予約は 2027-03-24 頃まで、アプリ 1 本の公開は 2027-03-23 まで） | — |
| 1 | 登録してある Identity の 3 つの値（Secrets 2 つと変数 1 つ）が、Partner Center の画面と同じことを確かめる | `/release` の前 |
| 2 | 登録してある winget のトークン（classic・`public_repo`・期限は 90 日以内）の権限と期限を確かめ、フォークを「Sync fork」する | `/release` の前。「Sync fork」は直前 |
| 2 の後 | 手元の Claude の設定（`autoMode.allow`）の `/release` の文を、`procedure.md`「開発者の設定」の新しい文に替える | `/release` の前 |
| 3 | `release.yml` を手で起動して試しの走りを回し、成果物 `msixupload` から x64 の `.msix` を取り出して WACK に掛ける。まだ通していない手元の導入の確かめも行う。arm64 の実機で確かめていないことを書く | 試しの走りと値の比べは `/release` の前。残りは初回の提出の前 |
| 4 | 公開されたプライバシーポリシーのページを開けることを確かめてから、`/release` を打つ。提出の変数は設定しない | 1 と 2 の後 |
| 5 | タグの走りの成果物を「申請 1」に上げ、`listing.md` と `certification-notes.md` を欄に写して提出する | Release の後 90 日以内 |
| 6 | 認定で断られたとき: 先頭の 0 は `doc/msix-packaging.md` 7 章、`.pdn` のファイルは `tools/msix-common.ps1` の `$MSIX_EXCLUDE` に足す | 断られたときだけ |
| 7 | 公開の後: Entra ID のアプリを登録し、Partner Center で役割を割り当て、資格情報 4 つと製品 ID を Secrets に入れ、最後に `STORE_SUBMIT` を `on` にする | 公開の後 |
| 8 | 公開の後: 入れ方の文書の「【ストアでの公開の後】」を外す | 公開の後 |

- どの行にも、開く画面・入れる項目・終わったことの確かめ方を書く。トークンと資格情報の表には、期限・書き込める範囲・更新のしかたを書く。classic のトークンは、開発者のすべての公開リポジトリに書き込めることも書く。
- トークンの期限を 90 日以内にするのは、Microsoft の別のリポジトリで、それより長い classic のトークンが断られた例が在るからである。`winget-pkgs` に同じ決まりが掛かるかは確かめていない。
- 済んでいる作業は載せない。
- `.msixupload` と `.msixbundle` は zip と同じ形なので、名前を `.zip` に変えて開けば x64 の `.msix` を取り出せる。

`doc/README.md` の表の行は `crates/log-capture-kit/tests/doc_tree_guard_test.rs` が確かめる。

#### VerificationRecord

| Field | Detail |
|-------|--------|
| Intent | 確かめた事と、最初のタグまで確かめられない事を分けて残す |
| Requirements | 8.8, 11.13, 12.1, 12.2, 12.4 |

`verification.md` に、⑴ ポリシーに書いた動きと根拠の表、⑵ 着地の前に確かめた事（走りの URL とコミット）、⑶ 最初のタグまで確かめられない事、⑷ 通知の spec に合わせて見直した所の一覧を書く。

### 通知の spec に合わせて書く所

上の表で ◆ を付けた所は、`msix-notification-listener` が着地した動きで決まる。要件の承認が済んだ時点の内容（イベント `OnOSNotification`・送り元の名前と題と本文・メニューから求める同意・MSIX 版は知らせの受け取り・zip 版は 5 秒ごとの読み取り）で下書きし、着地の後に `main` を取り込んで 1 か所ずつ見直す。

| ファイル | 所 |
|---|---|
| `book/src/privacy.md` | 節「Windows の通知」の日英 |
| `doc/store/listing.md` | 説明と主な機能・年齢の区分の答えの案 |
| `doc/store/certification-notes.md` | `userNotificationListener` の理由・通知への反応を確かめる手順 |
| `README.md`・`book/src/install.md` | 違いの表の「通知の拾い方」 |
| `verification.md` | 通知の動きの根拠の行 |

## Error Handling

### Error Strategy

| 失敗 | 影響の範囲 | 見え方 | 次にすること |
|---|---|---|---|
| Identity の値が無い・一部だけ | 何も公開されない | `release.yml` が赤。設定の名前が出る | 設定して「Re-run」 |
| MSIX の作成・成果物を残す所 | 何も公開されない | `release.yml` が赤 | 今の 6.3 の表 |
| 条件に合うタグの走りが無い | ストアと winget だけ | `resolve` が赤 | 版とタグを確かめる |
| 提出の値が足りない | ストアだけ | `store` が赤。名前が出る | 設定してやり直す |
| 前の版の申請が認定中か公開の途中 | ストアだけ | `store` が赤。状態が出る | 申請を消さない。前の版の公開が済んでからやり直す |
| 書きかけか失敗した申請が在る | ストアだけ | `store` が赤。状態が出る | 理由を読み、申請を消す。CI が作った申請は Partner Center で書き換えない（誤りの状態になりうる）。直す物が無ければやり直す。申請の欄だけの直しは開発者が新しい申請を作って提出し、パッケージの直しは次の版で出す |
| 提出の通信の失敗 | ストアだけ | `store` が赤 | やり直す。書きかけの申請が残っていて止まったら、消してもう一度やり直す |
| マニフェストの検査・版の食い違い | winget だけ | `winget` が赤 | `main` で直し、手で起動してやり直す |
| トークンの期限切れ | winget だけ | `winget` が赤（401） | トークンを作り直してやり直す |

どの失敗も、同じ走りの中で自動ではやり直さない。二重の提出と二重の PR を避けるためである。

### Monitoring

`/release` が 4 つの公開先の結果を読んで報告する。手で起動した走りは、開発者が走りの結果を見る。新しい通知の仕組みは足さない。

## Testing Strategy

### 着地の前に確かめられる事

| 確かめ | やり方 | 要件 |
|---|---|---|
| `Get-StoreAction` の表の 7 行・足りない値の名前 | `store-submit.ps1 -SelfTest` | 2.4, 2.8 |
| 印の置き換え・ランタイムの版の食い違い・読み直しの判定 | `winget-pr.ps1 -SelfTest` | 3.2, 3.5, 3.6 |
| 0.4.1 の Release でマニフェストを組み、検査に通る | `winget-pr.ps1 -DryRun`（手元と PR の確かめ） | 3.2, 3.4 |
| タグの走り・試しの走りごとの Identity の数の分かれ道 | 段の本文を手元で回す。`package.ps1` は引数を印字する偽物に替える | 1.5, 1.9, 1.10 |
| `resolve` の確かめ | 本文を手元で回す。`TAG` に `v0.4.1` と、形の違う値・無いタグを入れる（読むだけ） | 1.4, 2.7, 3.9 |
| Identity を渡した試しの走りで、zip と `.msixupload` ができ、何も公開されない | `gh workflow run release.yml --ref {枝}`。約 20 分 | 1.1, 1.8 |
| この spec の PR で、x64・arm64・winget の 3 つが成功する | PR を開く | 4.1–4.6, 12.3 |
| `msstore` v0.4.5 を取り寄せて `--help` が動く | 段の本文を手元で回す。資格情報は渡さない | 2.1 |
| 窓の行の並びと URL | `version_info_tests.rs` | 8.9, 8.10 |
| マニュアルの組み立て・検索・URL | `node book/tools/build.mjs` | 8.1 |
| スクリプトの文字・文書の行 | `encoding-check.ps1`・`doc_tree_guard_test.rs` | 11.11 |

完了の全体テストは `/kiro-complete` の 1 回だけにする。

### 着地の後、または最初のタグまで確かめられない事

| 事 | 理由 | 確かめる時 |
|---|---|---|
| `store-winget.yml` が `workflow_run` と手での起動で動くこと | `main` に在るワークフローだけが起きる | 着地の後。`-f version=0.4.1` で起動すると、winget は在る PR を見つけて終わり、ストアは止まっていると出る。外へは何も出ない |
| プライバシーポリシーのページが、サインインせずに開けること | `manual.yml` は `main` からだけ公開する | 着地の後、`/release` の前。チェックリストの 4 |
| 本物のタグの走りで、成果物 `msixupload` が残り、Release の添付が 5 つのままであること | タグを打つまで動かせない | 最初の `/release` |
| winget の枝・コミット・PR、classic のトークンの権限 | 本物の PR になる | 最初の `/release` |
| ストアへの提出・状態の JSON の実物・`--replacePackages` の結果 | 初回の公開が済むまで動かせない | `STORE_SUBMIT` を `on` にした後の最初の版 |
| 無料のアプリの価格を `msstore` が受け付けること | 同上。価格が `Base` という値で返ると、`msstore` は提出を止める | 同上 |
| 前の申請から、認定の注意書きと掲載情報が引き継がれること | 同上。公式の説明は、新しい申請を前の公開済みの申請の写しと書いている | 同上 |

`WINGET_PKGS_TOKEN` は登録してある。着地の後の手での起動で `winget` が赤になり、理由に `401` が出れば、トークンが期限切れか取り消しである。

## Security Considerations

- **`workflow_run` と秘密の値**: `store-winget.yml` は、秘密の値を持って `main` の中身で動く。元の走りから受け取るのは、版の文字・コミット・成果物だけで、元の走りのコードは動かさない。成果物の `.msixupload` は、開いたり実行したりせずに `msstore` へ渡す。
- **受ける走りの条件**: タグの push・成功・同じリポジトリ・版の形・タグが指すコミットとの一致を、すべて満たす走りだけを受ける。フォークの PR の走りと、`v0.4.2` という名前の枝の走りは、`event` とタグの確かめで外れる。
- **文の埋め込み**: 走りの題と `concurrency` のほかでは、タグ・入力・`workflow_run` の値を `${{ }}` で本文に埋めない。環境変数で受け、形を確かめた値だけを後へ渡す。
- **権限**: `store-winget.yml` は `contents: read` と `actions: read`、`pr-check.yml` は `contents: read`。winget への書き込みは `WINGET_PKGS_TOKEN` だけで行う。
- **秘密の値の範囲**: 段の `env` でだけ渡す。job やワークフローの `env` には置かない。取り寄せた `msstore` は、SHA256 を確かめてから資格情報を渡す。
- **記録**: Secrets は GitHub が伏せ字にする。それに頼らず、スクリプトは値を印字しない。`msstore` の標準出力も印字しない。`makepri` が印字するパッケージの名前は、Secret なので伏せ字になる。
- **成果物**: 公開のリポジトリの成果物は、GitHub にサインインした人が取れる見込みである。中の Identity の値は、ストアでの公開の後は入れた人が誰でも読める。この扱いは要件で決めてある。

## Migration Strategy

### 着地の順

1. この枝で、CI・スクリプト・文書を作る。◆ の所は下書きにする。
2. 試しの走りと、手元の確かめを行う。
3. `msix-notification-listener` の着地を待ち、`main` を取り込む。◆ の所を見直す。`doc/README.md` が衝突したら、両方の行を残す。
4. PR を開き、PR の確かめが成功するのを見てからマージする。この spec の PR だけは、要件 12.3 のために終わりを待つ。
5. ここで止まる。登録してある値の確かめ・`/release`・初回の提出と、その後の資格情報と `STORE_SUBMIT` の設定は、開発者がチェックリストで行う。

**着地の後は、チェックリストの 1 と 2 を済ませてから `/release` を打つ。** Identity の 3 つの値は登録してあり、Partner Center の値と同じことを確かめた。winget のトークンは登録してあるが、使えるかは確かめていない。Identity の値が手元用の値なら、タグの走りが何も公開せずに止まる。ほかの誤りなら、Release は出るが、ストアが受け付けないファイルができる。トークンが使えなければ、Release は出るが winget の PR だけが失敗する。`composite-shell` の着地は待たない。

戻し方: `store-winget.yml` だけを止めたいときは、GitHub の画面でそのワークフローを無効にする。Release と crates.io は今までどおり出る。

## 決めたことと理由

| 決めたこと | ほかの選び方と、選ばなかった理由 |
|---|---|
| winget の PR の枝は、フォーク自身の `master` から作る | トークンに `workflow` の権限を足すと、漏れたときに書き換えられる範囲が広がる。上流とのずれを調べて止める形は、「Sync fork」を押す手間が繰り返し要る |
| 秘密の値を、リポジトリの Secrets に置く | GitHub の環境に置くと、使える枝を `main` に限れる。書き込める人が開発者だけで、フォークの PR には渡らないので、設定の手順を増やさない |
| 書きかけか失敗した申請が在るときは、CI は消さずに止まる | 自分が残した申請だけを見分けて消す方法も在る。見分けを誤ると開発者の下書きを失う |
| ポリシーの問い合わせ先は GitHub の Issues | メールの窓口を作れば、公開せずに相談を受けられる。用意と管理の手間が要る |
| PR の確かめに、winget のマニフェストの検査を 1 つ足す | 足さないと、ランナーで `winget validate` が動くかを最初のタグまで確かめられない |
| 1.6 の「直近の PR」は、`main` に入った PR のうち、走りの在るいちばん新しい物 | 開いている PR も含めると、ほかの作業の失敗でリリースが止まる |
