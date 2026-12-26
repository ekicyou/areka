# Design Document: real-run-parts

## Overview

**Purpose**: マウスかキーボードを奪う実機の試験の間、触ってはいけないことを画面の上端の帯で知らせる。帯・机・手が離れたかの確かめを、1 行の呼び出しにまとめる。

**Users**: 実機の試験と同じ PC で仕事をする開発者と、実機の試験の道具を書くセッションが使う。

**Impact**: `tools/` に PowerShell 7 のスクリプトを 3 本足し、`tools/mouse-input.ps1` に引数を 2 つ足す。Rust のクレートと `Cargo.lock` は変わらない。

### Goals

- `pwsh -NoProfile -File tools/real-run.ps1 -Desk "<内容>" -- <コマンド>` の 1 行で、机・帯・予告・手の確かめ・後始末が付いた走りを回せる。
- 走りが途中で失敗しても、帯が消え、自分が取った机が返る。
- 押す相手のプロセスを指定すると、違う窓の上では押さない。
- 画面・入力・机に触らずに、上の動きの分かれ道を全部検査できる。

### Non-Goals

- 今ある実機の試験を部品へ移すこと。
- 走りを包む道具からの、見張り（`watch`）の起動・ひとり占めの机・走りの強制終了・帯の出し直し。
- 帯の文・色・予告の秒数を変える引数（走りを包む道具は常に 20 秒）。

## Boundary Commitments

### This Spec Owns

- 帯の見え方・消え方と、帯が標準出力へ書く 2 行（`banner shown n=<数>`・`banner red`）。
- 走りを包む道具の引数・終了コード・出力の文と、机・帯・走りの順番。
- `tools/mouse-input.ps1` の `-TargetPid`・`-Via` と、道筋の確かめ。
- 上の 3 つの自己検査と、全体テストの段 `real run parts check`。
- 帯の要る走りの決まりと呼び方の文書。

### Out of Boundary

- 机の番待ち・回収・停止要請の決まり（`areka-impl-watch`）。
- `kiro-impl` のスキルの文（`impl-check-tools` の `brief.md` に申し送りが在る）。
- 入力の取りこぼしとカーソルのずれの原因（`real-run-input-guard-observations`）。
- `crates/` の下のファイル、`doc/COMPAT_ARCHITECTURE.md` の名前が在る行（`tech.md` の 2 行を含む）。

### Allowed Dependencies

- PowerShell 7 と、それに付く .NET・Windows Forms・`user32.dll`。
- `tools/tool-common.ps1` の `Show-Ascii` と `Invoke-Utf8Child`。
- `areka-impl-watch.exe` の `status`・`request`・`return`・`cancel` だけ。状態のファイルは直に読まない。
- `git rev-parse`（机の識別とリポジトリの名前を求める）。
- 依存の向き: `real-run.selftest.ps1` → `real-run.ps1`・`real-run-banner.ps1` → `tool-common.ps1`。走りを包む道具は、帯の部品を別のプロセスとして起こし、読み込まない。`mouse-input.ps1` は帯にも包みにも依存しない。

### Revalidation Triggers

- 帯の標準出力の 2 行、走りを包む道具の終了コードか引数を変えるとき。
- `areka-impl-watch` の `status` の 1 行目（`test=`）・参加者の行（`<識別> <リポジトリ> working`）・マージの机の行（`merge <リポジトリ>: holder=<識別>`）・申し込みの列の行（`test:` と `impl:` の `queue=`）、`request`・`return`・`cancel` の終了コードが変わるとき。
- `doc/impl-watch.md` の識別の求め方が変わるとき。
- `mouse-input.ps1` の既存の引数か出力の行を変えるとき。

## Architecture

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Caller[呼び手] --> Wrap[real-run.ps1]
    Wrap --> Desk[areka-impl-watch.exe]
    Wrap --> Banner[real-run-banner.ps1 別プロセス]
    Banner -->|標準出力の 2 行| Wrap
    Wrap --> Run[走りのコマンド]
    Direct[1 コマンドに収まらない走り] --> Banner
    Run --> Mouse[mouse-input.ps1]
    Self[real-run.selftest.ps1] --> Wrap
    Self --> Banner
```

- 帯は、走りとは別のプロセスで動く。走りが CPU を使っても固まっても帯は出続け、包みが強制終了されたことも自分で気付ける。
- 包みは、外へ触る処理をスクリプトブロックの表（`$Ops`）で受け取る。`tools/exe-install.ps1` が確かめの処理を `-Check` で受け取るのと同じ形で、自己検査は偽の物を渡す。
- `real-run.ps1` と `real-run-banner.ps1` は、`.` で読み込まれたときは関数を定義するだけで終わる（`if ($MyInvocation.InvocationName -eq '.') { return }`）。関数だけのファイルを別に作らずに済む。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 道具 | PowerShell 7（開発機は 7.7.1） | 3 本の新しいスクリプトと `mouse-input.ps1` | 5.1 では動かさない |
| 帯の窓 | Windows Forms（.NET に付く） | 帯の窓とタイマー | `samples/desk-banner.ps1` で動いた形 |
| 入力と窓の読み取り | `user32.dll` | `GetCursorPos`・`GetAsyncKeyState`・`WindowFromPoint`・`MonitorFromPoint` | 新しい依存は無い |
| 机 | `areka-impl-watch.exe` | `status`・`request --wait`・`return`・`cancel` | `AREKA_IMPL_WATCH_HOME` の下 |

## File Structure Plan

### 新しいファイル

```
tools/
├── real-run-banner.ps1     # 帯の部品。画面ごとの帯の窓、予告と赤の切り替え、親の見張り
├── real-run.ps1            # 走りを包む道具。引数の読み、机・帯・手の確かめ・走りの順番、後始末
└── real-run.selftest.ps1   # 上の 2 本の自己検査。偽の画面・机・帯・走りで回す
```

### Modified Files

- `tools/mouse-input.ps1` — `-TargetPid`・`-Via`、道筋の確かめ、`-SelfTest` の項目を足す。冒頭の説明にも、新しい引数・道筋の確かめ・自己検査の項目を書く。
- `tools/test-all.ps1` — 検査の組の `mouse input check` の直後に段 `real run parts check`（`tools/real-run.selftest.ps1`）を足す。冒頭の説明の一覧にも 1 行足す。
- `.kiro/steering/tech.md` — 段の一覧の `mouse input check` の後に 1 行足し、次の段 `app icon check` の「の後」を新しい段の名前に直す。
- `.claude/skills/kiro-complete/SKILL.md` — 検査の組の並び（439 行）に新しい段を足す。
- `doc/impl-watch.md` — 「判定の基準」の節の、GUI テストの決まりの後に、帯の決まりを足す。
- `doc/testing.md` — 節「マウスかキーボードを奪う走りに帯を付ける」を足す。
- `doc/pasta-real-run.md` — 「画面の操作と撮影」の節の先頭に、帯の出し方を足す。

`impl-check-tools/brief.md` への申し送りは済んでいるので、この spec では触らない。

## System Flows

### 走りを包む道具の順番

```mermaid
sequenceDiagram
    participant C as 呼び手
    participant W as real-run.ps1
    participant D as 机
    participant B as 帯
    participant R as 走り
    C->>W: -Desk 内容 -- コマンド
    W->>W: 引数とコマンドの在りかを確かめ、作業木の鍵を取る
    opt -Desk が在る
        W->>D: status 見張りと持ち主を読む
        opt 自分が持っていない
            W->>D: request --desk test --wait
        end
    end
    W->>B: 起こす 親は包み自身
    B-->>W: banner shown
    B-->>W: banner red 20 秒の予告の後
    W->>W: 手が 3 秒離れるのを待つ 上限 90 秒
    opt -Desk が在る
        W->>D: status 見張りと持ち主を読み直す
    end
    W->>W: 帯が生きているか
    W->>R: 1 回だけ実行する
    R-->>W: 終了コード
    W->>W: 帯が生きているか
    W->>B: 止める
    opt 自分が机を取った
        W->>D: return 走りを始めなかったときは cancel
    end
    W-->>C: 終了コード
```

- 帯を止める処理と机を返す処理は `finally` に置く。帯を止める処理が失敗しても、机は返す。順番は、帯が先、机が後である。
- 見張りは 2 回確かめる。1 回目は、見張りの無いまま申し込んで参加者になることを防ぐ。2 回目は、手が離れた後、走りを始める直前に行い、番や予告を待つ間に見張りが終わったことと、机を外されたことを見つける。
- 走りの途中で帯が消えても、走りは止めずに最後まで待つ。走りを強制終了しない決まり（4.13）を守るためである。

### 知らせが来ないとき

| 待つもの | 上限 | 上限を過ぎた、または帯のプロセスが終わったとき |
|---|---|---|
| `banner shown` | 60 秒（帯の組み立ては、測った中で最長 11.1 秒） | 走りを始めず 90 |
| `banner red` | 30 秒（予告の 20 秒＋10 秒） | 走りを始めず 90 |
| 手が離れること | 90 秒（要件 4.3） | 走りを始めず 90 |
| 机の番 | 無し | `request --wait` が 0 以外で終わったら 90 |

## Requirements Traceability

| Requirement | Summary | Components | 実現の要点 |
|-------------|---------|------------|------------|
| 1.1 | すべての画面に 1 本ずつ | 帯の部品 | 画面の矩形ごとに窓を 1 つ作る |
| 1.2 | 左端から幅 40% 以下 | 帯の部品 | `Get-BannerRect` |
| 1.3, 1.4, 1.6 | 予告と赤の文・色 | 帯の部品 | `Get-BannerLook`。文と色を変える引数は無い |
| 1.5 | 文を欠けさせない | 帯の部品 | `Get-BannerFontSize` |
| 2.1, 2.2 | クリックを通し、前面を奪わない | 帯の部品 | 拡張スタイルと `ShowWithoutActivation` |
| 2.3 | 出るときと赤で手前へ | 帯の部品 | `SetWindowPos` を 2 回だけ呼ぶ |
| 3.1, 3.4 | 親が終わって 2 秒以内 | 帯の部品 | `-ParentId` のプロセスを開いて持ち、0.5 秒ごとに見る |
| 3.2, 3.3 | 任意の秒数の上限 | 帯の部品 | `-MaxSeconds`。省くと上限なし |
| 3.5 | ほかを終わらせない | 帯の部品 | 自分の終了のほかに、窓とプロセスを閉じる処理を持たない |
| 4.1, 4.17 | 20 秒の予告の後に 1 回だけ、帯は出続ける | 包み | `banner red` を待つ。帯へ `-MaxSeconds` を渡さない |
| 4.2, 4.3, 4.4 | 手が離れるのを待つ | 包み | `Wait-HandsOff` |
| 4.5 | 帯が出たことの確かめ | 包み、帯の部品 | `banner shown` を待つ |
| 4.6, 4.7 | 終了コードと、途中で消えた帯 | 包み | 「終了コード」の表 |
| 4.8, 4.9, 4.11 | 机を取って返す | 包み | `finally` で帯、机の順に片付ける |
| 4.10 | 番を取れない | 包み | 帯より先に机を取る |
| 4.12, 4.14 | 理由の 1 行、ASCII | 包み | `Show-Ascii` を通す |
| 4.13 | ほかを強制終了しない | 包み | 止めるのは、自分が起こした帯のプロセスの取っ手だけ |
| 4.15 | すでに持つ机 | 包み | `status` の `test=` を申し込みの前に読む |
| 4.16 | 見張りの確かめ | 包み | `status` の参加者の行を読む |
| 4.18 | 申し込みを残さない | 包み | 申し込んだ印が在れば `finally` で `cancel` |
| 4.19 | マージの机を持つとき | 包み | `status` のマージの机の行を申し込みの前に読む |
| 4.20 | 同じ作業木の 2 本目 | 包み | 名前つきの Mutex |
| 5.1, 5.2 | 押す前の窓 | マウス入力 | `Assert-PressTarget` |
| 5.3 | 途中の点 | マウス入力 | `-Via` |
| 5.4 | 画面の無い所を断る | マウス入力 | `Find-OffScreenPoint` |
| 5.5 | 必ず離す | マウス入力 | 今の `finally` |
| 5.6 | 指定が無ければ今と同じ | マウス入力 | 新しい引数は省ける |
| 6.1, 6.2, 6.3, 6.5 | 帯と包みの自己検査 | 自己検査 | 「Testing Strategy」 |
| 6.4 | 押さない・断るの自己検査 | マウス入力 | `-SelfTest` に足す |
| 6.6, 6.7 | 全体テストの段と一覧 | 自己検査、文書 | 段 `real run parts check` |
| 7.1 | 帯の決まり | 文書 | `doc/impl-watch.md` |
| 7.2, 7.3, 7.4, 7.5, 7.6, 7.8 | 呼び方と注意 | 文書 | `doc/testing.md` |
| 7.7 | ぱすたの実機の手順 | 文書 | `doc/pasta-real-run.md` |

## Components and Interfaces

| Component | File | Intent | Req Coverage | Key Dependencies |
|-----------|------|--------|--------------|------------------|
| 帯の部品 | `tools/real-run-banner.ps1` | 帯を出し、親が終わったら消える | 1.1〜3.5, 4.5 | Windows Forms（P0） |
| 包み | `tools/real-run.ps1` | 机・帯・走りを順番に扱う | 4.1〜4.20 | 帯の部品（P0）、`areka-impl-watch.exe`（`-Desk` のとき P0） |
| マウス入力 | `tools/mouse-input.ps1` | 相手の窓を確かめて押し、画面の中だけを通って引く | 5.1〜5.6, 6.4 | `user32.dll`（P0） |
| 自己検査 | `tools/real-run.selftest.ps1` | 帯と包みの分かれ道を偽の物で回す | 6.1〜6.3, 6.5, 6.6 | 帯の部品・包みの関数（P0） |
| 文書 | `doc/` の 3 本ほか | 決まりと呼び方 | 6.7, 7.1〜7.8 | − |

### 帯の部品 `tools/real-run-banner.ps1`

**呼び方**

```
pwsh -NoProfile -File tools/real-run-banner.ps1 -ParentId <pid> [-Lead <秒>] [-MaxSeconds <秒>]
```

| 引数 | 意味 |
|---|---|
| `-ParentId` | 必須。このプロセスが終わったら帯を消す。起動した側と別のプロセスでもよい |
| `-Lead` | 予告の秒数。既定 20、1 以上 |
| `-MaxSeconds` | 予告を数え終えてからの上限。省くと上限なし。指定するなら 1 以上 |

**標準出力**（ASCII。1 行ずつ、直ちに書き出す）

| 行 | 時点 |
|---|---|
| `banner shown n=<帯の数>` | 全部の帯を出し、`Refresh` で塗り終え、どの窓も `IsWindowVisible` が真だった後。秒読みはこの行の後に始める |
| `banner red` | 予告を数え終え、赤に塗り終えた後 |
| `error <理由>` | 引数の誤り、親のプロセスを開けない、帯を出せない |

**終了コード**: 0＝親が終わったか上限が来て消えた、1＝帯を出せない・動作中の失敗、2＝引数の誤り。

**内部の関数**（自己検査が呼ぶ）

```powershell
Get-BannerRect     ([Rectangle]$Screen) -> [Rectangle]          # 左上から、幅は floor(幅*0.4)、高さは 高さ/32
Get-BannerFontSize ([Rectangle]$Banner, [string[]]$Texts) -> [single]  # 画素
Get-BannerLook     ([int]$SecondsLeft) -> @{ Text; Back; Fore }  # 1 以上なら黄色の予告、0 以下なら赤
New-BannerForm     ([Rectangle]$Screen, [int]$Lead) -> 帯の窓   # 作るだけで出さない
```

**決めたこと**

- 窓の拡張スタイルは、写しと同じ 5 つ（`WS_EX_LAYERED`・`WS_EX_TRANSPARENT`・`WS_EX_TOOLWINDOW`・`WS_EX_NOACTIVATE`・`WS_EX_TOPMOST`）とする。窓のクラスは、拡張スタイルと `ShowWithoutActivation` を読む公開の口を持つ。自己検査は、窓を出さずにこの 2 つを読む。
- 帯が出るときと赤に変わるときに、`SetWindowPos`（`HWND_TOPMOST`・`SWP_NOMOVE`・`SWP_NOSIZE`・`SWP_NOACTIVATE`）で手前へ出す。
- 字の大きさは、帯の高さの 45% から始める。予告の文（秒数は `-Lead` の値）と赤の文の広い方を `TextRenderer.MeasureText` で測り、帯の幅の 95% を超えたら比で縮める。試すと、1080×1920 の縦置きで 27 画素が 18 画素になり、文の幅 406 が帯の幅 432 に収まった。横長の画面 6 種では縮まなかった。
- 座標と字の大きさは物理画素で扱う。スレッドの DPI の扱いを画面ごと（V1、`-3`）にしてから、画面の矩形を読み、文を測る。拡大率で文が大きくなることは無い。V2 は使わない。拡大率が主画面と違う画面で、Windows Forms が文字の大きさを変えるためである。窓のクラスの `OnDpiChanged` は空にする。Windows Forms が帯の矩形を変えるのを止めるためである。
- 帯の文は `` `u{XXXX} `` の形で書く。`tools/encoding-check.ps1` の規則 A を守るためである。隣のコメントに、読める日本語で同じ文を書く。文は写しと同じ 2 つを使う（「あと N 秒で実機の試験を始めます・手を離してください」「実機の試験中・マウスとキーボードに触らないでください」）。
- 親のプロセスは、起動の直後に取っ手を開いて持つ。番号が別のプロセスに使い回されても、取り違えない。
- 0.5 秒のタイマーで、親の終了、上限、予告の残りの順に見る。
- `Application.SetUnhandledExceptionMode('ThrowException')` を呼ぶ。タイマーの中で失敗したときに Windows Forms の失敗の窓を出さず、プロセスを終わらせるためである。包みは、帯のプロセスが終わったことで気付く。

### 走りを包む道具 `tools/real-run.ps1`

**呼び方**

```
pwsh -NoProfile -File tools/real-run.ps1 [-Desk "<机の申し込みに書く内容>"] -- <コマンド> [引数...]
```

- `param` を書かず、`[Environment]::GetCommandLineArgs()` のうち、自分のスクリプトのパスの後から最初の `--` までを自分の引数、その後ろを走りのコマンドとして読む。`$args` は `-Quiet:x` のような引数を 2 つに割るので使わない。後ろに在る 2 つ目の `--`（`cargo test ... -- --nocapture`）も、そのまま渡る。Bash と PowerShell の両方から呼んで確かめた。
- 自分の引数は `-Desk <内容>` だけとする。`--` が無い、コマンドが無い、`-Desk` の値が無いか空、ほかの引数が在るときは、始めずに 90 で終わる。
- コマンドは、実行ファイルだけを受ける（`Get-Command -CommandType Application` で解く）。`.ps1` は `pwsh -NoProfile -File <パス>` の形で渡す。見つからなければ、机も帯も取らずに 90 で終わる。

**終了コード**

| 場合 | 終了コード | 出力（標準出力に ASCII で 1 行） |
|---|---|---|
| 走りを始めなかった（引数の誤り・机・見張り・帯・手） | 90 | `real-run: not started: <理由>` |
| 走りが 0 以外で終わった | 走りの終了コードのまま | 帯か机の失敗が重なれば、下の行も出す |
| 走りは 0 で、途中で帯が消えた | 91 | `real-run: FAIL the banner went away during the run (run exit code <n>)` |
| 走りは 0 で、帯を止められなかった | 91 | `real-run: FAIL the banner was not stopped: <理由>` |
| 走りは 0 で、机を返せなかった | 91 | `real-run: FAIL the test desk was not returned: <理由>` に、手で返すコマンドを続ける |
| 走りが 0 で、後始末も済んだ | 0 | 無し |

- 走りが 90 か 91 を返すこともある。包みの失敗かどうかは、`real-run: ` で始まる行の有無で見分ける。
- 走りを始めなかったときに、机も返せなければ、返せなかった行も出す。終了コードは 90 のままとする。
- 走りのコマンドを起こせなかったときも、走りは始まっていないので 90 とする。

**走りの起こし方**: `ProcessStartInfo` に引数を 1 つずつ渡し、標準入出力をつなぎ替えずに起こして、終わりを待つ。走りの出力は包みを通らないので、日本語が崩れない。終了コードは、負の値（`-1073741819`）も `pwsh` の呼び手にそのまま返ることを確かめた。

**外へ触る処理の表 `$Ops`**

```powershell
Invoke-RealRun ([string[]]$Command, [string]$Purpose, [string]$Id, [string]$Repo, [hashtable]$Ops)
    -> [int]   # 終了コード。出力の行は $Ops.Say へ直ちに渡す
```

| 鍵 | 引数 → 返り値 | 本物 |
|---|---|---|
| `Desk` | `[string[]]` → `Invoke-Utf8Child` の返り値（`Code`・`Out`・`ErrLines`） | `areka-impl-watch.exe` を呼ぶ |
| `Lock` | 無し → 取れたか | 作業木の鍵を、待たずに取る。包みが終わると OS が外す |
| `BannerStart` | 無し → 帯の取っ手 | 帯の部品を、窓の無い端末で、標準出力だけをつないで起こす（`-ParentId` は包みの番号） |
| `BannerWait` | 取っ手、待つ行の頭、秒 → 空か理由 | `ReadLineAsync` を時間つきで待つ。流れの終わりは「帯のプロセスが終わった」と読む |
| `BannerAlive` | 取っ手 → 真偽 | プロセスが生きているか |
| `BannerStop` | 取っ手 | そのプロセスだけを止め、終わりを待つ |
| `HandsOff` | 無し → 空か理由 | `Wait-HandsOff` に本物の読み取りを渡す |
| `Run` | コマンド → 終了コード | 上の起こし方 |
| `Say` | 1 行 → 無し | `Show-Ascii` を通して直ちに書き出す |

`$Purpose` が空なら `Desk` を 1 度も呼ばない。

**手が離れたかの判定**

```powershell
Wait-HandsOff ([scriptblock]$Read, [scriptblock]$Clock, [scriptblock]$Sleep) -> 空か理由
# $Read -> @{ State = [string]; ButtonDown = [bool] }
```

- 0.1 秒ごとに、カーソルの位置と 254 個のキーの状態を 1 つの文字列にして読む。前回と違うか、マウスのボタンが押されていれば、使われていると見て 3 秒を数え直す。押されたままと報告されるキーは、変わらない限り数えない。
- カーソルの位置を読めないとき（画面のロック中など）は、理由を付けて始めずに終わる。
- 0.1 秒の間に押して離したキーと、カーソルが動かないホイールの操作は見えない。3 秒の間に続けて使えば、どれかは見えるので、この限界を受け入れる。

**作業木の鍵**: 引数を読んだ直後、机より先に、`System.Threading.Mutex` を待たずに取る。`-Desk` の有無によらない。名前は `Local\areka-real-run-<識別>` とし、識別は `tools/` の親のフォルダの名前を小文字にしたものを使う。取れなければ 90 で終わる。前の包みが強制終了されて外れた鍵（`AbandonedMutexException`）は、取れたものとして扱う。別の作業木どうしは、机が順番を守る。

**机の扱い**（`-Desk` が在るとき）

1. `AREKA_IMPL_WATCH_HOME` が空か、その下に `areka-impl-watch.exe` が無ければ、始めない。
2. 識別とリポジトリを、`doc/impl-watch.md` 4 節と同じ求め方で、今のフォルダの `git rev-parse` から求める。どちらかが `^[A-Za-z0-9._-]{1,100}$` に合わなければ、始めない。
3. `status` を読む。終了コードが 0 でなければ、始めない。
   - **見張りが在る**: 参加者の行が、識別・リポジトリ・`working` の 3 語ちょうどである。`absent`・`awaiting-watch` の印が付く、`stop-requested`・`stopped` である、行が無い、のどれも「確かめられない」とする。
   - **机の持ち主が自分**: 1 行目の `test=` の値が自分の識別である。
   - 識別は `areka-impl-watch` が小文字にして出すので、大文字と小文字を区別せずに比べる。
   - **マージの机の持ち主が自分**: `merge ` で始まる行の `holder=` の値が自分の識別である。このときは、申し込まずに終わる。
   - **自分の申し込みがすでに並んでいる**: `test:` か `impl:` で始まる行の `queue=` に自分の識別が在る。同じセッションの別の申し込みなので、申し込まずに終わる。
4. 見張りを確かめられなければ、`watch` のコマンドを同じ行に添えて終わる: `real-run: not started: no live watch for <識別>; run in the background: "<exe>" watch --id <識別> --repo <リポジトリ>`。
5. 自分が持ち主なら、申し込まず、返さない。違えば `real-run: waiting for the test desk` を出し、`request --id --repo --desk test --purpose --wait` を呼ぶ。呼ぶ前に「申し込んだ」の印を付ける。0 以外で終わったら、走りを始めない。終了コード 3 は、申し込みが断られたか、すでに消えたかのどちらかなので、印を外す。断られたときに `cancel` を呼ぶと、同じセッションの別の申し込みを消してしまう。
6. 手が離れた後、走りを始める直前に `status` を読み直し、見張りと持ち主の両方を確かめる。合わなければ、帯を消し、下の 7 で片付けて、始めない。
7. 「申し込んだ」の印が在れば、`finally` で片付ける。走りを始めた後なら `return --id <識別> --desk test`、始めていなければ `cancel --id <識別>` を呼ぶ。`cancel` は、並んでいる申し込みも、渡された机も外す。外すものが無くても、`cancel` は終了コード 0 で終わる。

番を待つ間は見張りが生きているので、`areka-impl-watch` は残った申し込みを自分では外さない。手順 7 が要るのはそのためである。マージの順番待ちだけの状態は `status` の出力から自分だと分からず、`cancel` で一緒に外れる。その場合、`merge --wait` が終了コード 3 で終わるので、呼び手は気付ける。

手順 5 の返り値だけでは、今取ったのか、前から持っていたのかを区別できない。手順 3 で先に読むのは、そのためである。

### マウス入力の道具 `tools/mouse-input.ps1`

**足す引数**

| 引数 | 使える動作 | 意味 |
|---|---|---|
| `-TargetPid <番号>` | `click`・`rightclick`・`drag`・`cursor -Press` | 押す位置の窓が、このプロセスのものでなければ押さない |
| `-Via "x,y;x,y"` | `drag` | 始点と終点の間に通る点。1 つの文字列で受ける（`pwsh -File` は配列を渡せない） |

使えない動作に付けたとき、形が合わないときは、今の引数の誤りと同じく終了コード 2 とする。`-TargetPid` は、ほかの数の引数と同じく文字列で受けて `ConvertTo-Int` で読む。`[int]` で受けると、形の誤りが、地域の言語の文と終了コード 1 になる。

**足す関数**（`-SelfTest` の枝より前に定義し、自己検査から呼べるようにする）

```powershell
Find-OffScreenPoint ([int[]]$Points, [scriptblock]$OnScreen) -> "x,y" か空
Wait-TargetWindow   ([int]$Want, [scriptblock]$ReadPid, [scriptblock]$Clock, [scriptblock]$Sleep) -> 最後に読んだ pid
Assert-PressTarget  ([int]$AtX, [int]$AtY)   # -TargetPid が無ければ何もしない。違えば throw
```

- **道筋の確かめ**: 引く動作は、カーソルを動かす前に、始点・途中の点・終点を結ぶ線を 1 画素ごとに見る。`MonitorFromPoint`（`MONITOR_DEFAULTTONULL`）がどの画面も返さない点が在れば、`error drag path leaves the screens at x=<X> y=<Y>` と終了コード 1 で終わる。`-Steps` が粗くても、点と点の間の隙間を見落とさない。開発機では、2700 画素の線で約 0.1 秒かかった。記録に残る 3 つの引き方は、どれも通った。
- **窓の確かめ**: カーソルを動かし、今の読み戻しを済ませた後、`WindowFromPoint` の窓のプロセスを 20 ミリ秒ごとに読む。上限は 1000 ミリ秒とする。一致したら直ちに押す。上限を過ぎたら `error window at x=<X> y=<Y> belongs to pid=<番号> (<名前>), wanted pid=<番号>` と終了コード 1 で終わる。引く動作で確かめるのは始点だけである。
- **途中の点**: 点を順に通り、区間ごとに `-Steps` 回に割って動かす。途中の点が無ければ区間は 1 つで、今と同じ動きになる。位置の読み戻しは、今と同じく始点と終点で行う。
- 押す処理の前後と `finally` の離す処理は変えない。

**実機で確かめたこと**

- 上限は 1000 ミリ秒とする。areka の窓は、カーソルが乗ってからクリックを受ける状態に変わる（見回りの間隔は 12 ミリ秒）。実機では、カーソルの読み戻し（30 ミリ秒の待ちを含む）の後、10 回とも最初の読みで一致し、確かめは 9.9〜17.6 ミリ秒で終わった（`research.md` 17 節）。
- 帯はクリックを通す窓なので、`WindowFromPoint` は帯を飛ばして下の窓を返す。実機の 2 枚の画面で確かめた（`research.md` 17 節）。

### 文書

- **`doc/impl-watch.md`**: マウスかキーボードを奪う走りには帯が要る。帯は走り 1 本ごとに出して消す。画面の全体は覆わない。呼び方は `doc/testing.md` を指す。
- **`doc/testing.md`** の新しい節に、次を書く。
  - 机を取る呼び方（主の会話だけが使い、番を待つのでバックグラウンドで呼ぶ）と、`-Desk` を省く呼び方（すでに机を持つとき。サブエージェントはこちらを使う）。
  - Rust の実機の試験の例。先に建てて、帯が出ている時間を短くする。

    ```powershell
    cargo test -p areka --test reactor_real_run --no-run
    $env:AREKA_REACTOR_REAL_RUN="1"; pwsh -NoProfile -File tools/real-run.ps1 -Desk "reactor_real_run present" -- cargo test -p areka --test reactor_real_run -- present_ --test-threads=1 --nocapture
    ```

  - 終了コードの表、`-TargetPid` と `-Via` の例。
  - 1 つのコマンドに収まらない走りでの、帯の出し方。`<番号>` は試験の相手のプロセスである。

    ```powershell
    $log = "$PWD\target\real-run-banner.log"
    $b = Start-Process pwsh -PassThru -WindowStyle Hidden -RedirectStandardOutput $log -ArgumentList '-NoProfile', '-File', "`"$PWD\tools\real-run-banner.ps1`"", '-ParentId', <番号>
    while (-not (Select-String -Quiet 'banner red' $log)) { if ($b.HasExited) { throw 'the banner did not start' }; Start-Sleep 1 }
    ```

  - 帯は画面の写しに写る。試験の相手の窓を帯の下に置かない。
  - 包みが強制終了されると帯は 2 秒以内に消えるが、走りと、机またはその申し込みは残りうる。残った走りを自分で止め、机を持っていれば `return`、申し込みだけなら `cancel` で片付ける。
- **`doc/pasta-real-run.md`**: 6 節のマウスの操作の前に、`areka pid=` の番号を親にした上の 3 行を打つ。このとき机を取るのは、今の手順のとおり別の呼び出しである。

## Error Handling

- 始める前の失敗は、すべて「始めずに 90」に集める。後始末は、帯を起こしたか、机を申し込んだか、走りを始めたかの 3 つの印だけで決める。
- 自分が書く失敗の文は、例外の文を含めて `Show-Ascii` を通す。
- Ctrl+C では、走りも同じ端末で止まるので、包みは `finally` まで進む見込みである。強制終了では `finally` が走らない。帯は親の終了に気付いて消え、走りと机は残りうる（要件の「決めたこと」のとおり、文書に書く）。

## Testing Strategy

### 自己検査 `tools/real-run.selftest.ps1`（画面・入力・机に触らない）

1 項目 1 行の `ok selftest <名前>`／`FAIL selftest <名前>: <理由>` を出し、1 つでも落ちたら終了コード 1 とする。形は `tools/exe-install.selftest.ps1` に合わせる。

- **帯の組み立て**（1.1, 1.2, 1.5, 2.1, 2.2）: 横長 2 枚と縦置き 1 枚の偽の矩形から窓を作り、出さずに捨てる。本数、左端、幅 40% 以下、5 つの拡張スタイル、`ShowWithoutActivation`、2 つの文が帯の幅に収まることを見る。
- **文と色**（1.3, 1.4, 1.6）: 残り 20・1・0 秒で、秒数の入った黄色の文と赤の文が切り替わることを見る。
- **手の判定**（4.2, 4.3, 4.4）: 偽の時計で、動きが止まって 3 秒・動き続けて 90 秒・押されたままのキー・押したままのボタンを見る。
- **机の読み取り**（4.15, 4.16）: `status` の見本の文で、`working` だけ・`absent`・`awaiting-watch`・`stop-requested`・行が無い・`no state file`・持ち主が自分とほかの人・マージの机の持ち主が自分とほかの人、を見分ける。
- **順番と後始末**（4.1, 4.5〜4.13, 4.15〜4.17）: 偽の `$Ops` が呼ばれた順を記録し、次の場合の呼び出しの順・走りの回数・終了コード・出力の行を見る: 全部うまくいく（机あり・机なし）、帯が出ない、赤にならない、手が離れない、机の番を取れない、番を待つ途中で終わる（`cancel` を呼ぶ）、走りの直前に見張りが無い、申し込みを断られる（`cancel` を呼ばない）、自分の申し込みがすでに並んでいる、マージの机を持っている、鍵を取れない、机をすでに持っている、見張りが無い、走りが失敗する、走りを起こせない、走りの途中で帯が消える、机を返せない。
- **知らせの受け取り**（4.5）: 本物の `BannerWait` を、行を書くだけの短い子のプロセスにつなぎ、行が来る・来ないまま終わる・時間切れの 3 つを見る。
- **引数**: 2 つ目の `--` と `-Quiet:x` の形の引数がそのまま残ること、`--` が無い・コマンドが無い・知らない引数を断ること。
- **ASCII**（4.14, 6.5）: 出力の行が全部 ASCII であること。

### `tools/mouse-input.ps1 -SelfTest`（画面と入力に触らない）

- 今の `release-in-finally` を残す（5.5）。
- 道筋（5.3, 5.4）: 開発機と同じ配置の偽の 2 枚で、(-300,300)→(300,50) を断り、途中の点 (300,300) を足すと通ること。
- 窓の確かめ（5.1, 5.2）: 3 回目で一致したら成功を返すことと、上限を過ぎたら最後の番号を返すこと。
- つながり（5.1, 5.2, 5.4）: 構文木を読み、ボタンを押す `Send-Mouse` のどれにも、同じ枝の前の行に `Assert-PressTarget` が在ることと、引く枝では道筋の確かめが最初の `Send-Mouse` より前に在ること。

### 実機の確かめ（実装の段で、排他テストの机を取って短く回す）

1. `real-run.ps1 -Desk` で数秒の無害なコマンドを回す。200% と 150% の 2 枚で、帯が黄色から赤に変わり、文が欠けず、終わると消えることを画面の写しで見る。前後で前面の窓が同じことも読む（1.1〜1.5, 2.2, 4.1, 4.8）。
2. 帯の下に置いた自分の試験の窓へクリックを送り、届くことと、`WindowFromPoint` がその窓を返すことを見る（2.1, 5.1）。
3. areka の窓へ `-TargetPid` で押し、確かめにかかった時間を測る。別のプロセスの番号では押さずに終わることも見る（5.1, 5.2）。
4. 包みのプロセスを止め、帯が 2 秒以内に消えることを見る（3.1）。止めるのは、この確かめで自分が起こした包みだけである。

拡大率 100% は、開発機の設定を変えずに、100% の画面に多い 1920×1080 の矩形を使った自己検査で確かめる。帯は物理画素で組むので、文の収まりは拡大率ではなく画素の数で決まる。

## 議論で決めたこと

1. 机を申し込んだ後に走りを始めずに終わるときは、`cancel` で申し込みと机を外す。`cancel` はマージの机も外すので、自分がマージの机を持つときは `-Desk` を最初に断る。
2. 同じ作業木からの 2 本目は、名前つきの Mutex で断る。
3. 走りを始めなかったときは 90、走りは成功したが帯か机の後始末に失敗したときは 91 とする。走りが失敗していれば、その終了コードを優先する。
4. 走りを始める直前に見張りが無ければ、机を返して 90 で終わる。それまでに呼び手が見張りを立て直せば、走りを始める。
5. 窓の確かめの上限は 1000 ミリ秒とする（実機では 10 回とも最初の読みで一致した）。引く動作の `-Steps` は、途中の点が在るとき、区間ごとの回数とする。
6. 拡大率 100% の画面は、実機で確かめず、自己検査の計算で確かめる。
