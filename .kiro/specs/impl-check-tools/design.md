# Design Document: impl-check-tools

## Overview

実装係とレビュー係が手で組み立てている 3 つの確かめを、`tools/` の PowerShell の台本 3 本にする。どの台本も 1 つのコマンドで走り、結果を 10 行以内の ASCII と終了コードで返す。

- **壊して戻す道具**（`tools/impl-check-break.ps1`）: 1 か所を壊し、指定したテストが赤になるかを見て、元のバイト列へ戻す。
- **警告の道具**（`tools/impl-check-warnings.ps1`）: 生成された束縛のファイルの外に出た警告だけを数える。
- **回し直しの道具**（`tools/impl-check-rerun.ps1`）: 全体テストの記録で赤になったテストを、建て済みの実行ファイルで回し直す。

使うのは `/kiro-impl` の実装係とレビュー係、`/kiro-complete` で全体テストを回すセッションである。クレートのコードと `Cargo.lock` は変えない。既存の `tools/test-all.ps1` には自己検査の 3 段だけを足す。

### Goals

- 3 つの確かめを、どのセッションでも同じコマンドで済ませる。
- 壊したファイルを、失敗、時間切れ、強制終了のどの場合も元のバイト列へ戻せるようにする。
- 「確かめた結果の失敗」と「確かめられなかった失敗」を終了コードで分ける。

### Non-Goals

- 赤になった原因の調べと、既存の警告を消すこと。
- 負荷を掛けて揺れるテストを再現すること（`tools/load-flake.ps1` が持つ）。
- 並列で走るときだけ起きる赤の再現。回し直しは 1 本ずつ走らせる。
- 机の取得と帯の表示（`areka-impl-watch` と `tools/real-run.ps1` が持つ）。

## Boundary Commitments

### This Spec Owns

- `tools/impl-check-*.ps1` の 5 本（道具 3 本、共通の部品、自己検査）と、その引数、出力、終了コード。
- `target\impl-check\` の下の記録、写し、状態のファイル。
- `tools/test-all.ps1` の検査の組に足す 3 段。
- `doc/testing.md` の使い方の節、`kiro-impl` の案内の文、`kiro-complete` の全体テストの記録の保存の形、`kiro-complete` の段の説明。
- ステアリングの更新: `tech.md`（段の説明と使う場面）、`structure.md`（道具の一覧）、`workflow.md`（段の説明）。

### Out of Boundary

- `tools/test-all.ps1` のテストの段と、出力の形。
- `tools/real-run.ps1`・`tools/load-flake.ps1`・`tools/tool-common.ps1` の中身。
- 指定されたファイルのほかのソース、クレート、`Cargo.lock`、git の状態。
- 机の有無の判定。呼び手が `-DeskHeld` で明示する。

### Allowed Dependencies

- PowerShell 7、cargo、libtest の標準の出力、`cmd.exe`。新しいクレートと外部の道具は足さない。
- `tools/real-run.ps1` を `. ` で読み込み、`Get-RawArguments` と `Enter-RunLock` を使う。`tool-common.ps1` の `Show-Ascii` と `Get-MsvcLinkPath` もこの読み込みで入る。読み込むだけでは、窓、帯、机、入力に触れない。
- 読み込みの向きは `utf8-child` → `tool-common` → `real-run` → `impl-check-common` → 道具 3 本の一方向とする。道具どうしは読み込まない。
- `crates/tool-bindings/src/*.txt` の `--out` の行を読む。書き換えない。

### Revalidation Triggers

- cargo が `Running ... (...)`、`Doc-tests`、`error: test failed` の行か、`target\debug\build\<クレート>` の並びを変えたとき。
- `tools/test-all.ps1` が段の見出し、終わりの一覧、終わりの行の形を変えたとき（`full-test-speedup`）。
- `alloc_talk_*` を起こす実行ファイルか作業フォルダが変わったとき（`crate-tangle-tests-home`）。
- 束縛の指示書の `--out` の形か置き場が変わったとき。
- `real-run.ps1` の `Get-RawArguments`・`Enter-RunLock` の形が変わったとき。

## Architecture

### Existing Architecture Analysis

- `tools/` の道具は、独立した台本と、`. ` で読み込む部品に分かれている。自己検査は `tools/test-all.ps1` の検査の組が 1 段ずつ別のプロセスで回す。
- `tools/encoding-check.ps1` は、注釈の外の ASCII 以外の文字と、端末の文字コードの変更を断る。
- `tools/load-flake.ps1` は、cmd の `> file 2>&1` で子の出力をバイトのまま 1 つのファイルに保存する。同じ方法を使う。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Caller[Implementer Reviewer Session]
    Break[impl-check-break]
    Warn[impl-check-warnings]
    Rerun[impl-check-rerun]
    Common[impl-check-common]
    RealRun[real-run functions]
    SelfTest[impl-check selftest]
    TestAll[test-all checks]
    Cargo[cargo]
    Exe[built test exe]
    Log[full test log]
    Caller --> Break
    Caller --> Warn
    Caller --> Rerun
    Break --> Common
    Warn --> Common
    Rerun --> Common
    Common --> RealRun
    Break --> Cargo
    Warn --> Cargo
    Rerun --> Log
    Rerun --> Exe
    TestAll --> SelfTest
    SelfTest --> Break
    SelfTest --> Warn
    SelfTest --> Rerun
```

**決めたこと**

- 道具 3 本と共通の部品 1 本に分ける。テストの出力の読み取りと子の起動を、壊して戻す道具と回し直しの道具が共有するためである。
- `load-flake.ps1` の `Stop-Tree` は移さず、写さない。.NET の `Process.Kill($true)` が木を止める。
- 名前は `impl-check` で始め、1 語の検索でそろって見つかるようにする。
- PowerShell の `param` は使わない。`-File` の呼び方では `--` を受け取れず、引数の誤りの文が日本語で出て 6.1 に反するためである。引数は `Get-RawArguments` で受け、共通の部品が読む。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| CLI | PowerShell 7（手元は 7.7.1） | 道具と自己検査 | `#Requires -Version 7` |
| ビルドとテスト | cargo（手元は 1.101.0） | `cargo test`・`cargo check` の JSON | `--locked` を付け、`Cargo.lock` を変えない |
| 保存 | `target\impl-check\` のファイル | 出力の全文、写し、状態 | `target` は git の対象外 |

## File Structure Plan

### Directory Structure

```
tools/
├── impl-check-common.ps1      # 読み込み用: 引数、子の起動と停止、テストの出力の読み取り、10 行の出力
├── impl-check-break.ps1       # 壊して戻す道具
├── impl-check-warnings.ps1    # 警告の道具
├── impl-check-rerun.ps1       # 回し直しの道具
└── impl-check.selftest.ps1    # 3 本の自己検査。引数 break / warnings / rerun で 1 本分を回す

target/impl-check/             # 実行時に作る。git の対象外
├── break-<日時>-<pid>/        # before.log、broken.log、summary.txt
├── warnings-<日時>-<pid>/     # check.json、check.err.log、new.txt、excluded.txt
├── rerun-<日時>-<pid>/        # <テストの番号>-<回>.log、summary.txt
└── pending/                   # 壊している間だけ在る: original.bin、state.json
```

### Modified Files

- `tools/test-all.ps1`: 検査の組の `cursor art check` の後、`perf loop selftest` の前に 3 段を足し、冒頭の説明にも 3 行を足す。
- `doc/testing.md`: 節「実装とレビューの確かめの道具」を足す。
- `.claude/skills/kiro-impl/SKILL.md`: 実装係とレビュー係へ渡す文と、それを付ける場所を足す。
- `.claude/skills/kiro-complete/SKILL.md`: ステップ 5-2 の呼び方を記録の保存つきに直し、7-4 とチェックリストの呼び方を合わせ（7-4 は `target\full-test-2.log` に保存し、1 回目の赤の記録を残す）、検査の組の説明に 3 段を足す。
- `.kiro/steering/tech.md`: 検査の段の説明に 3 段を足し、テストの節に 3 つの道具を使う場面を足す。
- `.kiro/steering/structure.md`: `tools/` の一覧に台本 5 本を足す。
- `.kiro/steering/workflow.md`: Test Gate の検査の段の並びに 3 段を足す。

## System Flows

### 壊して戻す

```mermaid
sequenceDiagram
    participant C as Caller
    participant T as impl-check-break
    participant P as pending
    participant S as Source file
    participant G as cargo
    C->>T: file, find, replace, test args
    T->>T: take lock
    T->>P: look for leftover
    P-->>T: restore leftover first
    T->>S: read and count find text
    T->>G: run tests before break
    G-->>T: green
    T->>P: write original.bin then state.json
    T->>S: replace file with broken bytes
    T->>G: run tests
    G-->>T: red, green or stopped
    T->>S: save edited bytes if changed
    T->>S: put original bytes back
    T->>T: compare hash
    T->>P: remove
    T-->>C: report and exit code
```

- 写しと状態を書き終えてから壊す。どの時点で強制終了されても、次の起動は状態のファイルとハッシュだけで判断できる。
- ファイルの差し替えは `target\impl-check\` に書いた一時ファイルを `File.Move`（上書き）で動かす。途中まで書かれたファイルは残らず、更新時刻は差し替えた時刻になる。

### 残りの扱い

```mermaid
stateDiagram-v2
    [*] --> Look
    Look --> Clean: no state file
    Look --> Restore: hash equals broken
    Look --> Clean: hash equals original
    Look --> Refuse: other content, missing file or damaged copy
    Restore --> Clean: hash equals original after restore
    Restore --> Refuse: hash differs or write failed
    Clean --> [*]
    Refuse --> [*]
```

`Refuse` ではファイルも写しも変えず、両方の場所を出して終了コード 1 で終わる。利用者が中身を確かめて直し、`target\impl-check\pending` を消すまで、次の起動も同じ所で止まる。

### 回し直し

```mermaid
flowchart TB
    Start[log and times] --> InTarget{log under this target}
    InTarget -->|no| Unknown[exit 1]
    InTarget -->|yes| Done{final list and final line}
    Done -->|no| Unknown
    Done -->|yes| Steps[match each step with red tests]
    Steps --> Any{red or problem}
    Any -->|no| Zero[exit 0 with 0 red]
    Any -->|yes| Check[check exe, folder and desk]
    Check --> Run[run each red test N times]
    Run --> Problem{any problem}
    Problem -->|yes| Unknown
    Problem -->|no| Red{any red run}
    Red -->|yes| Result[exit 2]
    Red -->|no| Ok[exit 0]
```

回し直せない赤が在っても、回し直せる赤は走らせてから終える。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 1 か所を置き換えて走らせる | Break | 呼び方、置き換え | 壊して戻す |
| 1.2, 1.3 | 1 回だけ在ること、同じ文字列 | Break | 置き換え | 壊して戻す |
| 1.4, 1.5, 1.6 | 結果の判定 | Break、Common | `Read-TestLog`、結果の表 | 壊して戻す |
| 1.7 | 時間の上限 | Break、Common | `Invoke-Logged` | 壊して戻す |
| 1.8 | ファイルの場所 | Break | 呼び方 | — |
| 1.9, 1.10 | 壊す前のテスト | Break | 結果の表 | 壊して戻す |
| 1.11 | 化けない渡し方 | Break | `-FindFile`・`-ReplaceFile` | — |
| 1.12 | 建て直しの跡 | Break | 結果の表 | — |
| 2.1, 2.2, 2.3 | 必ず戻す、ハッシュ | Break | 状態の管理 | 残りの扱い |
| 2.4, 2.5, 2.10 | 残りの回復、戻すだけ | Break | `-Restore`、状態の管理 | 残りの扱い |
| 2.6 | 同じ作業木の排他 | Break | `Enter-RunLock` | 壊して戻す |
| 2.7, 2.8, 2.9 | 更新時刻、ほかのファイル、git | Break | 差し替え | 壊して戻す |
| 2.11 | 上限の指定 | Break | `-TimeoutSec` | — |
| 2.12 | 走っている間の編集 | Break | 状態の管理 | 壊して戻す |
| 3.1, 3.2, 3.8 | 範囲、クレート、32 ビット | Warnings | 呼び方、数え方 | — |
| 3.3, 3.4, 3.5 | 除いた件数、重なり、くり返し | Warnings | 数え方 | — |
| 3.6, 3.7 | 失敗の区別 | Warnings | 終了コード | — |
| 3.9 | cargo 自身の警告 | Warnings | 数え方 | — |
| 4.1, 4.2, 4.3 | 同じ実行ファイルと作業フォルダ | Rerun | 走らせ方 | 回し直し |
| 4.4, 4.5, 4.6 | 回数と合否 | Rerun | 出力、終了コード | 回し直し |
| 4.7 | `alloc_talk_*` | Rerun | 記録の読み取り | 回し直し |
| 4.8, 4.9, 4.10, 4.11, 4.12 | 回し直せない赤、不完全な記録、0 件 | Rerun、Common | 記録の読み取り | 回し直し |
| 4.13 | 1 回ごとの上限 | Rerun、Common | `Invoke-Logged` | 回し直し |
| 5.1, 5.2 | 窓を出すテスト | Rerun | `-DeskHeld` | 回し直し |
| 6.1, 6.2, 6.3 | ASCII、10 行 | Common | `Write-Report` | — |
| 6.4, 6.5 | 終了コード | 道具 3 本 | 終了コードの表 | — |
| 6.6 | 全文の保存 | Common | `Invoke-Logged` | — |
| 7.1, 7.2, 7.3, 7.4, 7.5 | 自己検査 | SelfTest | Testing Strategy | — |
| 7.6 | 全体テストの段 | TestAllSteps | 段の表 | — |
| 8.1, 8.2, 8.3, 8.4 | `doc/testing.md` | Docs | 節の中身 | — |
| 8.5, 8.6 | `kiro-impl` の文 | Docs | 渡す文 | — |
| 8.7, 8.8 | `kiro-complete`、`tech.md`、`workflow.md` | Docs | 保存の形、段の説明 | — |
| 8.9, 8.10 | `tech.md`、`structure.md` | Docs | 使う場面、道具の一覧 | — |

## Components and Interfaces

| Component | File | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|------|--------|--------------|------------------|-----------|
| Common | `tools/impl-check-common.ps1` | 子の起動、読み取り、出力 | 1.4–1.7, 4.8, 4.13, 6.1–6.3, 6.6 | `real-run.ps1`（P0） | Service |
| Break | `tools/impl-check-break.ps1` | 壊して赤を見て戻す | 1, 2, 6 | Common、cargo（P0） | Batch、State |
| Warnings | `tools/impl-check-warnings.ps1` | 新しい警告を数える | 3, 6 | Common、cargo（P0） | Batch |
| Rerun | `tools/impl-check-rerun.ps1` | 赤を回し直す | 4, 5, 6 | Common、記録、実行ファイル（P0） | Batch |
| SelfTest | `tools/impl-check.selftest.ps1` | 検体で 3 本を確かめる | 7.1–7.5 | 道具 3 本（P0） | Batch |
| TestAllSteps | `tools/test-all.ps1` | 検査の 3 段 | 7.6 | SelfTest（P0） | Batch |
| Docs | `doc/testing.md`、スキル 2 つ、ステアリング 3 つ | 使い方と案内 | 8.1–8.10 | — | — |

### 終了コード（3 本に共通）

| 終了コード | 意味 |
|---|---|
| 0 | 成功 |
| 2 | 確かめた結果による失敗（テストが誤りを捕まえなかった、新しい警告が在る、回し直しで赤になった） |
| 1 とそのほか | 確かめられなかった失敗 |

「確かめられなかった」を 1 にするのは、PowerShell が構文の誤りと捕まえていない例外で 1 を返すためである。道具が壊れたときに、確かめた結果と読み違えない。1 と 2 の両方に当たるときは 1 で終わる。

### 共通の部品

#### Common

| Field | Detail |
|-------|--------|
| Intent | 3 本が使う入出力を 1 か所に置く |
| Requirements | 1.4, 1.5, 1.6, 1.7, 4.8, 4.13, 6.1, 6.2, 6.3, 6.6 |

**Contracts**: Service [x]

##### Service Interface

```powershell
# 引数。$Values は値を 1 つ取る名前、$Switches は値を取らない名前。
# 知らない名前、2 回目の指定、値の不足は ASCII の文で throw する。
# 返り値: @{ <名前> = 文字列 or $true; Rest = [string[]] }   Rest は最初の -- の後ろ
function Read-CheckArgs([string]$ScriptPath, [string[]]$Values, [string[]]$Switches) { }

# target\impl-check\<Tool>-<日時>-<pid>\ を作って返す
function New-RunFolder([string]$Root, [string]$Tool) { }

# cmd の > file で出力をバイトのまま保存する。$ErrLog が空なら標準エラーも $Log へ入れる。
# $TimeoutMs を越えたら、起こした木だけを Process.Kill($true) で止める。-1 は上限なし。
# 返り値: @{ Code = [int]; TimedOut = [bool] }
# 引数に " % 改行 が在れば throw する（cmd が書き換えるため）
function Invoke-Logged([string]$Exe, [string[]]$Arguments, [string]$WorkDir, [string]$Log, [string]$ErrLog, [int]$TimeoutMs) { }

# cargo test、テストの実行ファイル、全体テストの記録を同じ規則で組に分ける
# 返り値: 組の並び [pscustomobject]@{
#   Step = [string]; Exe = [string]; Doc = [bool]
#   Ran = [int]; Failed = [int]; Names = [string[]]; Abnormal = [bool] }
function Read-TestLog([string[]]$Lines) { }

# 1 行の結論、項目、後書きを合わせて 10 行以内で出す。項目が余れば、全体と省いた件数、$FullPath を出す
function Write-Report([string]$Head, [string[]]$Items, [string[]]$Tail, [string]$FullPath) { }
```

**`Read-TestLog` の規則**

- 組は `==> <段>`、`Running ... (<実行ファイル>)`、`Doc-tests <クレート>` の行で始まる。どれも無い出力は全体を 1 組とする。`Running` と `Doc-tests` は行の途中でも見出しと読む。`--test-threads=1` では、テストの途中で終わったプロセスが改行を残さず、次の見出しが同じ行に続くためである。`==>` は行の頭だけで読む。
- 結果は組の最後の `test result:` の行から取る。赤のテストの出力に似た行が入るためである。
- 文書テストの組だけは、`running N tests` から `test result:` までの塊が 2 つ以上並ぶことがある（エディション 2024 の rustdoc は、まとめて建てた分と 1 本ずつ建てた分を別の塊で出す）。塊ごとに最後の結果を取り、走った数、赤の数、名前を足す。塊は、`test result:` の行の後に来る `running N tests` の行で分ける。
- `Names` は、その行の直前の `failures:` から後の、4 字下げの行である。`test ... FAILED` の行は、別の出力が割り込むので使わない。
- `Abnormal` は、`running N tests` か `error: test failed`（`doctest` を含む）が在るのに `test result:` が無い組か、`error: test failed` が在るのに最後の `test result:` が `FAILED` でない組である。後者は、緑の結果を出した後にプロセスが落ちた場合に当たる。
- `Failed` と `Names` の数が違う組は、名前を読めなかった赤として呼び手が扱う。

**Implementation Notes**

- 3 本とも、本体を `try` で囲み、例外の文を `Show-Ascii` に通して 1 行で出し、1 で終わる。
- 子の `PATH` は `Get-MsvcLinkPath` で直し、`CARGO_TERM_COLOR=never` を置く。どちらも自分のプロセスの環境だけを変える。
- `Show-Ascii` は既定で 80 文字に切る。`Write-Report` は上限なし（0）で呼び、パスとテストの名前を切らない。
- 記録と JSON は UTF-8 として読む。端末の文字コードは読まず、変えない。

### 道具

#### Break

| Field | Detail |
|-------|--------|
| Intent | 1 か所を壊して赤を見て、元のバイト列へ戻す |
| Requirements | 1.1–1.12, 2.1–2.12, 6.1–6.6 |

**Contracts**: Batch [x] / State [x]

##### Batch / Job Contract

```text
pwsh -NoProfile -File tools/impl-check-break.ps1 -Path <file>
     (-Find <text> | -FindFile <file>) (-Replace <text> | -ReplaceFile <file>)
     [-TimeoutSec 480] -- <cargo test の引数...>
pwsh -NoProfile -File tools/impl-check-break.ps1 -Restore
```

- 相対パスは作業木の根から数える。作業木の根は台本の場所の 1 つ上である。
- `--` の後ろを `cargo test --locked` にそのまま渡す。2 つ目の `--` も渡る。何も無ければ失敗で終わる。
- `-FindFile` と `-ReplaceFile` は、ファイルのバイト列をそのまま使う。末尾の改行も中身に含む。`-Find` と `-Replace` は UTF-8 のバイト列にする。
- 改行、`/` で始まる文字列、引用符を含むときは、ファイルで渡すよう文書に書く。空の置き換えは許し、空の元の文字列は断る。
- 時間の上限は 1 つの締切とし、起動から数える。壊す前のテストが使った残りを、壊した後のテストが使う。残りが無ければ壊さない。締切に達したら、テストの木を止めて戻す。

**進み方**

1. 引数を読み、`Local\areka-impl-check-break-<作業木のフォルダ名>` の Mutex を `Enter-RunLock` で取る。取れなければ、何にも触らずに 1 で終わる。
2. 残りを調べ、壊れたままなら戻す。`-Restore` はここで終わる。戻したときも、残りが無かったときも 0 である。
3. ファイルが作業木の中に在ることを確かめ、バイト列とハッシュを読む。元の文字列の数を、重なりも含めて数える。
4. 壊す前のテストを走らせる。cargo の終了コードが 0 で、すべて緑で、1 件以上走ったときだけ進む。
5. ファイルのハッシュを読み直す。手順 3 と違えば、壊さずに 1 で終わる。待つ間の編集を失わないためである。
6. 写しと状態を書き、壊し、テストを走らせる。
7. `finally` で、今のファイルのハッシュを `brokenSha256` と比べる。違えば、今の中身を記録のフォルダの `edited.bin` に残してから戻し、その場所を出して 1 で終わる（ファイルが消えていれば、残す物は無い）。残せなければ、上書きせずに `Refuse` と同じ扱いにする。戻した後にハッシュを比べ、一致したら `pending` を消す。

バイト列は Latin-1 の文字列に写して `Ordinal` で探す。1 バイトが 1 文字に対応するので、UTF-8 でないファイルでも残りのバイトは変わらない。

**結果の表**

| 壊す前のテスト | 壊した後のテスト | 終了コード |
|---|---|---|
| 緑 | 名前の読めた赤が 1 件以上 | 0 |
| 緑 | cargo の終了コードが 0 で、すべて緑。`broken.log` に `Compiling` の行が在る | 2 |
| 緑 | すべて緑だが、`broken.log` に `Compiling` の行が無い（何も建て直していない） | 1 |
| 緑 | コンパイルの失敗、走った数が 0、異常終了、時間切れ、cargo の失敗 | 1 |
| 緑でない、または走った数が 0 | 走らせない | 1 |

建て直しの跡を見るのは、壊したクレートを使わないテストを指定したときに、古い実行ファイルの緑を「捕まえなかった」と読まないためである。テストが実行時に読むだけのファイルを壊して緑だったときも 1 になる。文書に書く。

戻せなかったとき、または戻した後のハッシュが違うときは、上の表によらず 1 で終わり、写しの場所と `-Restore` の呼び方を出す。壊した後に名前を読めない組が在れば、名前の読めた赤が在っても 1 とする。

##### State Management

- **State model**: `pending\original.bin`（元のバイト列）と `pending\state.json`（`path`、`originalSha256`、`brokenSha256`）。
- **Persistence & consistency**: `original.bin` → `state.json`（別名で書いてから改名）→ ソースの差し替えの順に書く。`state.json` が無ければ、まだ壊していない。
- 戻す前に `original.bin` のハッシュを `originalSha256` と比べる。違えば、ソースに書かずに `Refuse` と同じ扱いにする。
- **Concurrency strategy**: Mutex は、プロセスが消えると OS が放す。強制終了の後に手で消す物は残らない。
- 差し替えは、ほかのプロセスがファイルを開いていると失敗する。戻すときだけ 300 ミリ秒おきに 10 回まで試し、だめなら残りとして残す。

##### 出力の例

```text
impl-check-break: caught, 2 red
  tests::adds
  tests::adds_negative
restored: crates/x/src/a.rs sha256 82c0155ce58e same as before
log: C:\...\target\impl-check\break-20261231-193000-1234
```

残りを戻してから進んだときは、`recovered: <ファイル>` の行が加わる。

**Implementation Notes**

- Risks: 道具だけが強制終了されると、起こしたテストが残ることがある。残ったテストは自分の実行ファイルを開いているので、終わるまで次のリンクが失敗しうる。文書に書く。
- Risks: 写しと状態は `target\` に在るので、強制終了の後に `cargo clean` をすると消える。先に `-Restore` を走らせるよう文書に書く。
- Risks: 走っている間に同じ作業木で別の cargo を走らせると、壊したコードを建てる。Mutex が防ぐのは同じ道具の 2 本目だけなので、文書に書く。

#### Warnings

| Field | Detail |
|-------|--------|
| Intent | 生成された束縛のファイルの外に出た警告を数える |
| Requirements | 3.1–3.9, 6.1–6.6 |

**Contracts**: Batch [x]

##### Batch / Job Contract

```text
pwsh -NoProfile -File tools/impl-check-warnings.ps1 [-Package <name>[,<name>...]] [-I686]
```

- 走らせるのは `cargo check --locked --all-targets --message-format=json` である。`-Package` が無ければ `--workspace`、在れば名前ごとに `-p` を付ける。`-I686` は `--target i686-pc-windows-msvc` を付ける。
- 標準出力を `check.json`、標準エラーを `check.err.log` に分けて保存する。

**数え方**

- `compiler-message` のうち、段が `warning` の物を数える。場所は主の span のファイル、行、列である。span が無い警告も、クレートの名前を場所として数える。
- 重なりはファイル、行、列、種類、文が同じ物を 1 件とする。並べる順はファイル、行、列とする。
- 除くファイルは `crates/tool-bindings/src/*.txt` の `--out` の行が挙げるパスである。`\` を `/` にそろえて比べる。1 つも読めなければ 1 で終わる。
- `-Package` が在れば、`package_id` の `#` の後ろの名前（`@` が無ければ、直前のパスの最後の名前）が指定と同じ物だけを、除く前に選ぶ。
- cargo 自身の警告（`Cargo.toml` の書き方など）は JSON に入らず、標準エラーに出る。数えずに `check.err.log` に残し、数えないことを文書に書く。
- `new.txt` に新しい警告の全部、`excluded.txt` に除いた警告の全部を書く。

**終わり方**

- cargo の終了コードが 0 でない、または `build-finished` の `success` が真でなければ、最初の誤りの 1 行を出して 1 で終わる。警告の件数は結論にしない。
- 新しい警告が 1 件以上なら 2、0 件なら 0 で終わる。どちらも除いた件数を出す。

#### Rerun

| Field | Detail |
|-------|--------|
| Intent | 記録で赤になったテストを同じ実行ファイルで回し直す |
| Requirements | 4.1–4.13, 5.1, 5.2, 6.1–6.6 |

**Contracts**: Batch [x]

##### Batch / Job Contract

```text
pwsh -NoProfile -File tools/impl-check-rerun.ps1 -Log <file> -Times <n> [-RunTimeoutSec 600] [-DeskHeld]
```

**記録の読み取り**

- 記録は、この作業木の `target\` の下に在る物だけを受ける。ほかの作業木の記録を断るためである。
- 最後の `==== results (` の行の後に、段の一覧と、`all steps green` か `red: <n> steps` が在れば、終わりまで達している。検査の組の `==== check results` は数えない。`red:` の数と一覧の `FAIL` の数が違うとき、または記録全体で `Running` の行を 1 つも読めないときは、読めない記録として 1 で終わる。
- `alloc_talk_*` の段には `Running` の行が無い。`x64 workspace tests` の段の `unittests src\main.rs` のうち、パッケージが `areka` の実行ファイルを使う。

一覧の段ごとに、次のとおりに分ける。「問題」は回し直せないもの、確かめられないものを指し、1 件でも在れば 1 で終わる。

| 段 | 読み取った組 | 扱い |
|---|---|---|
| `SKIP` | — | 問題: 回されなかった段 |
| `FAIL` | 名前の読めた赤 | 回し直す |
| `FAIL` | 文書テストの赤、異常終了、名前の数が合わない赤 | 問題 |
| `FAIL` | 赤の組が 1 つも無い | 問題: テストでない段、コンパイルの失敗など |
| `OK` | 赤の組が在る | 問題: 段の合否と合わない |

**走らせ方**

- テスト 1 本を 1 回ごとに別のプロセスで走らせる: `<実行ファイル> --exact <名前>`。回ごとの上限と、テストごとの回数を分けて数えられる。上限の既定は 600 秒とする。`alloc_talk_*` の組の全体（307〜455 秒）より長く、遅いだけのテストを赤と数えにくい。
- 作業フォルダは `crates\<パッケージ>` とする。パッケージの名前は、実行ファイルのパスの `build\` の次から取る。フォルダに `Cargo.toml` が無ければ問題とする。
- 走らせる前に、実行ファイルが在ることと、更新時刻が記録の更新時刻より新しくないことを確かめる。合わなければ、理由を添えて問題とする。
- 名前の最後の `::` より後が `gui_` で始まるテストと、`gui tests` の段の赤は、窓を出すテストとして扱う。`-DeskHeld` が無ければ走らせず、必要な指定を添えて問題とする。在れば `--ignored --test-threads=1` を付ける。
- 1 回の結果は、赤 1 件か異常終了か上限越えなら赤、緑 1 件で終了コードが 0 なら緑とする。緑の結果を出した後に 0 以外で終わった回は異常終了とする。1 本だけを走らせるので、異常終了したテストの名前は分かっている。走った数が 0 なら、その場で打ち切って問題とする。

**終わり方**: 問題が在れば 1、無くて赤の回が在れば 2、どちらも無ければ 0。赤が 0 件の記録では、`0 red tests in the log` を出して 0 で終わる。

出力は、問題を先に、続けて `<赤の回数>/<回数> red  <段>  <テスト>` の行を並べる。上限を越えた回が在れば、行の終わりに `timed out <回数>` を付ける。

### 自己検査と段

#### SelfTest

```text
pwsh -NoProfile -File tools/impl-check.selftest.ps1 <break|warnings|rerun>
```

- `target\impl-check-selftest\<対象>-<pid>\` に小さな作業木を作り、`tools/` の必要な台本をそこへ写して、写しを別のプロセスで起こす。道具は台本の場所から作業木の根を決めるので、写し、状態、Mutex が本番と分かれる。本番の台本に検査だけの引数は要らない。
- 小さな作業木は、`[workspace]` を持つ `Cargo.toml`、依存の無いクレート `areka` と `dep`、束縛の指示書の検体から成る。`CARGO_NET_OFFLINE=true` で走らせる。
- 道具の終了コードと出力を確かめ、どの呼び出しでも、出力が ASCII で 10 行以内であることを見る。
- 合わなければ `FAIL selftest <名前>` を出して 1 で終わる。すべて合えば 1 行で終わる。終わったら、自分が作ったフォルダだけを消す。

#### TestAllSteps

| 段の名前 | 呼び方 |
|---|---|
| `impl check break` | `pwsh -NoProfile -File tools/impl-check.selftest.ps1 break` |
| `impl check warnings` | `pwsh -NoProfile -File tools/impl-check.selftest.ps1 warnings` |
| `impl check rerun` | `pwsh -NoProfile -File tools/impl-check.selftest.ps1 rerun` |

`nicxlive-rs` の段とは働きの上の前後が無い。後に着地する側が行の順だけを合わせる。

### 文書

#### Docs

- **`doc/testing.md`**: 節「実装とレビューの確かめの道具」を足す。道具ごとに、使う場面、呼び方、終了コードを書く。ほかに次を書く。
  - 壊す所をファイルで渡す例と、強制終了の後に `-Restore` で戻す手順。残りの中身が違うと言われて止まったときの直し方。
  - 強制終了の後は `cargo clean` より先に `-Restore` を走らせること。壊す道具が動いている間は、同じ作業木で別の cargo を走らせず、対象のファイルを編集しないこと（編集は `edited.bin` に残るが、道具は失敗で終わる）。
  - 先に同じ引数の `cargo test --no-run` で建てること。冷えたビルドは 480 秒に収まらないことがある。
  - 全体テストの記録を保存する形（下の `kiro-complete` と同じ 2 つ）と、それを `-Log` に渡す例。長い回し直しはバックグラウンドで呼ぶこと。全体テストが終わるまで同じ作業木で建て直さないこと（記録の途中の建て直しは、道具が見つけられない）。回し直しは 1 本ずつ走るので、並列のときだけ起きる赤は緑になりうること。
  - 窓を出すテストの回し直し: `pwsh -NoProfile -File tools/real-run.ps1 -Desk "rerun gui tests" -- pwsh -NoProfile -File tools/impl-check-rerun.ps1 -Log target\full-test.log -Times 5 -DeskHeld`。主の会話が机を持つときは `-Desk` を省く。
- **`kiro-impl` の `SKILL.md`**: 実装係とレビュー係への文を、机の 2 文と同じ形で置き、各プロンプトの終わりに付ける。`templates/` は変えない。リポジトリに `tools/impl-check-break.ps1` が在るときだけ付けると書き、pasta と同じ文を保てるようにする。
  - 両方へ: 壊して赤を見る、新しい警告を見る、記録の赤を回し直すときは 3 本の道具を使う。呼び方は `doc/testing.md` に在る。
  - 実装係へ: マウスかキーボードを奪う走りには帯が要る。呼び方は `doc/impl-watch.md` と `doc/testing.md` に在る。
- **`kiro-complete` の `SKILL.md`**: 5-2 の呼び方を次の形に直す。どちらも終了コードを失わない。判定は、完了の知らせの終了コードと、`target\full-test.log` の末尾の一覧で行う。

```bash
mkdir -p target && pwsh -NoProfile -File tools/test-all.ps1 -Format -License > target/full-test.log 2>&1
```

```powershell
cmd /d /c 'pwsh -NoProfile -File tools/test-all.ps1 -Format -License > target\full-test.log 2>&1'; exit $LASTEXITCODE
```

- **`kiro-complete` の `SKILL.md`、`tech.md`、`workflow.md`**: 検査の組の説明に、段の名前 3 つを足す。`tech.md` には、段ごとの呼び方と確かめる中身も、ほかの段と同じ形で書く。
- **`tech.md` のテストの節**: 次の 3 つの場面で道具を使うことを、道具の名前つきで書く。呼び方の正本は `doc/testing.md` とし、写さない。
  - テストが誤りを捕まえるかを見るとき。手で壊して戻さない。
  - 自分の変更が足した警告を見るとき。`cargo check` の出力を自分で絞り込まない。
  - 全体テストの赤を回し直すとき。`cargo test -p` で建て直さない。
- **`structure.md`**: `tools/` の一覧に、台本 5 本とそれぞれの役割を、ほかの道具と同じ形で足す。

## Error Handling

- 誤りは 1 行の ASCII で、何が起きたかと次にすることを出す。例: `impl-check-break: not restored: <ファイル>; copy: <写し>; run -Restore`。
- 何も書き換える前の誤り（引数、排他、ファイル、文字列の数）は、状態を残さずに 1 で終わる。
- 壊した後の例外は、`finally` で戻してから 1 で終わる。
- 子の停止は、自分が起こした cmd の番号から始まる木に限る。名前で探して止めない。

## Testing Strategy

自己検査の対象は次のとおり。どの項目も、道具を別のプロセスで起こして確かめる。

**break**（7.2）。どの項目の後でも、ファイルのバイト列が元と同じで、テストが緑になることを見る。

| 項目 | 期待 |
|---|---|
| 赤（引数で渡す） | 0、赤の名前が出る（1.1, 1.4, 2.1） |
| 赤（改行、引用符、日本語、`/` で始まる文字列をファイルで渡す） | 0（1.11） |
| すべて緑 | 2（1.5） |
| 壊す前から赤、壊す前に 0 件 | 1、壊さない（1.10） |
| コンパイルの失敗、異常終了、緑の結果を出した後の異常終了 | 1（1.6） |
| 時間切れ（終わらないテスト、`-TimeoutSec 60`） | 1、テストのプロセスが残らない（1.7, 2.11） |
| 途中の失敗（写した共通の部品の `Invoke-Logged` を、2 回目に例外を出す関数で上書きする） | 1（2.2） |
| 壊れた状態で木ごと強制終了 → `-Restore`、同じく → 新しい起動 | 戻した名前が出る（2.4, 2.10） |
| 残りの中身が違う | 1、どちらも変わらない（2.5） |
| 走っている間にファイルを編集する | 1、`edited.bin` に編集した中身が在る（2.12） |
| 壊したクレートを使わないテストを指定する | 1、建て直されなかったと出る（1.12） |
| 動いている間の 2 本目 | 1、ファイルに触らない（2.6） |
| 0 回と 2 回、同じ文字列、無いファイル、作業木の外 | 1、壊さない（1.2, 1.3, 1.8） |

「戻した後に緑」は、戻した時刻で建て直されること（2.7）の確かめを兼ねる。ほかのファイルのハッシュが変わらないこと（2.8）は、最後に 1 回見る。

**warnings**（7.3）: 新しい警告（2、件数と場所、lib とテストの重なりが 1 件）、除く警告だけ（0、除いた件数）、同じコードの 2 回目（同じ結果）、`-Package`（依存するクレートの警告を数えない）、コンパイルの失敗（1）。使われないキーの在る `Cargo.toml`（件数に入らず、`check.err.log` に残る）。`-I686`（x86 だけのコードの警告が、付けたときだけ 1 件出る。i686 のターゲットは `tools/test-all.ps1` の前の段が入れる）。

**rerun**（7.4）: 検体のクレートの `cargo test` の本物の出力に、段の見出しと一覧を足して記録を作る。

| 記録 | 期待 |
|---|---|
| 毎回赤と、2 回に 1 回赤 | 2、テストごとの回数（4.1–4.6） |
| 赤が無い | 0、`0 red`（4.11） |
| 途中で切れた、検査の組の終わりしか無い | 1（4.10） |
| `alloc_talk_*` の赤 | 回し直す（4.7） |
| `gui_` の赤（窓を出さない検体） | 指定なしは 1 で走らせない。`-DeskHeld` で走る（5.1, 5.2） |
| 段が `FAIL` で赤が 0 件、`SKIP`、`OK` の段に赤 | 1（4.12） |
| 異常終了、同じ段に赤と「緑の結果を出した後の異常終了」が在る記録、文書テスト、テストでない段 | 1（4.8） |
| 実行ファイルが無い、記録より新しい、記録が `target\` の外 | 1、走らせない（4.9） |
| 終わらないテスト | その回を赤と数える（4.13） |

文書は、書いた呼び方を 1 回ずつ実際に走らせて確かめる。全体テストの保存の形は、短い台本に置き換えて終了コードを見る。

## Performance & Scalability

- 3.39 MB・52,600 行の記録の読み取りは約 3 秒だった（試作の実測）。
- 警告 700 件を含む 2.3 MB の JSON の読み取りは約 2 秒だった（同）。
- 自己検査は 3 段で 3〜5 分の見込みである。検査の組はテストの組より早く終わるので、全体テストの時間は延びない見込みである（2026-12-29 の記録では、検査の組が約 17 分、テストの実行が約 27 分）。

## Open Questions / Risks

1. **`-I686` を `-Package` なしで使う場合**: ワークスペース全体が 32 ビット向けに検査できるかは確かめていない。制限せずに受け、コンパイルできなければ 1 で終わる。文書では `-Package` と一緒に使う例を示す。
2. **赤を含む本物の全体の記録**: まだ手に入らない。検体と、絞ったテストの赤の記録で形を合わせた。次に赤が出たときに確かめる。
3. **ワークスペース全体の `cargo check` の時間**: 測っていない。冷えた状態では長くなりうるので、文書でバックグラウンドの呼び方を示す。道具に時間の上限は付けない。
