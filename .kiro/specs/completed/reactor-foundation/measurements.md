# reactor-foundation の測りと実機の確かめの記録

## 1. 先に確かめる前提の実機の確かめ

### 1.1 走りの条件

走りは 5 回ある。1 回目で `pick` が止まり、土台の窓の不具合が見つかった。2 回目はその直しの後に、`pick` を除いて回した（1.5）。3 回目は画面が使える時刻に `pick` だけを回した（2 の「`pick` の再走の結果」）。4 回目と 5 回目は、見えない状態の登録が通知領域に場所を持たないことを、`areka-reactor` の crate の試験で確かめた（2 の「見えない状態の登録で通知領域に何も見えないこと」）。

- 日時（1 回目）: 2026-12-09 21:55〜22:00（UTC）。排他テストの机を取って 1 回だけ回した
- コミット: `6edb75c60`（作業木 `claude/kiro-start-reactor-foundation-9520e9`）。ビルドは dev（unoptimized + debuginfo）
- コマンド: `AREKA_REACTOR_REAL_RUN=1 cargo test -p areka --test reactor_real_run -- --test-threads=1 --nocapture`
- 記録の段: 試験が `RUST_LOG=info,areka_reactor=debug,areka::reactor=debug` を子へ渡す
- 子の置き場: 作業木の `target\test-roots\areka-rr-<pid>-<回>`（`real-run-kit`）。緑の回の置き場は片付けられ、赤の回（`areka-rr-49024-3`）だけが残った
- 点: 主モニタの作業域の 3 分の 1 の `(960, 568)`（主モニタの DPI 192）

### 1.2 Windows App Runtime

- 要る版: `2.6.4.0`（族 `Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe`）
- 門が見つけた版: `2.7.2.0`
  ```
  event="reactor_runtime_check" outcome="present" found=2.7.2.0 required=2.6.4.0 pretended=false
  ```
- `Get-AppxPackage *WindowsAppRuntime*` で見えた族 `Microsoft.WindowsAppRuntime.2` の版:
  - X64: 2.3.1.0・2.4.0.0・2.5.1.0・2.6.4.0・2.6.5.0・2.7.0.0・2.7.2.0
  - X86: 2.7.2.0
- そのほかに入っていたもの: `Microsoft.WindowsAppRuntime.1.1`〜`1.8`（X64・X86）・`Microsoft.WindowsAppRuntime.CBS.1.6`（6000.900.156.100）・`Microsoft.WindowsAppRuntime.CBS.2`（2.5.1.100）

### 1.3 4 つの走りの結果

| 走り | 1 回目（`6edb75c60`） | 2 回目（`0ff11124a`） | 3 回目（`0ff11124a`） | 要点 |
| --- | --- | --- | --- | --- |
| 無い道（`absent`＋`cycle`） | 緑 | 緑 | 回していない | 在否が「無い」（`pretended=true`）・`reactor_ready` 無し・ダイアログ 0・受け口の窓 0・`Unavailable` が 1 件・終了コード 0 |
| `block` | 緑 | 緑 | 回していない | 開く・閉じるが塞ぎの始まりと終わりのあいだにあり、結果は塞ぎの終わりの後 |
| `cycle` | 緑 | 緑（外からの `WM_CLOSE` に土台の窓が残る確かめを足した形） | 回していない | `reactor_ready`・開くが 20 件で矩形は点の近く・`foreground_kept=true`・受け口の窓は走り中 1・止めた後 0・終了コード 0 |
| `pick` | 赤（前提の確かめで止まった） | 回していない（`--skip present_pick`） | 緑（子を立てる前に前面の窓を確かめる形） | 1 回目は部品が開いた後、試験が前面の窓を読んだときに `GetForegroundWindow()` が 0 を返して止まった。クリックは送られていない。3 回目は項目のクリックで `Selected` と id 1 が返り、前面の窓は変わらなかった |

全体の答え: 1 回目は `test result: FAILED. 4 passed; 1 failed`、2 回目は `test result: ok. 4 passed; 0 failed; ... 1 filtered out`、3 回目は `test result: ok. 1 passed; 0 failed; ... 4 filtered out`。1 回目と 2 回目の 1 本は記録の読み取り器の常時の試験。4 つの走りは、どれも最後に回した回で緑。4 回目と 5 回目は、この表の 4 つの走りとは別の crate の試験の走り（4 回目は判定の書き方の誤りで赤・5 回目は緑）。

以下の抜粋は 1 回目のもの。2 回目の抜粋は 1.5 に置く。

#### 無い道

```
[absent] WARN ... Windows App Runtime not installed event="reactor_runtime_check" outcome="missing" required=2.6.4.0 pretended=true
[absent] INFO ... foundation unavailable event="reactor_trial_outcome" outcome="unavailable" reason=RuntimeMissing
[absent] dialogs=0 receivers=0 ended=Ended { status: ExitStatus(ExitStatus(0)), by: SafetyExit }
```

#### `block`

```
[start] ... event="reactor_runtime_check" outcome="present" found=2.7.2.0 required=2.6.4.0 pretended=false
[start] ... event="reactor_ready" startup_ms=633 check_ms=40 prepare_ms=68 entry_ms=524
[block] 21:57:02.211071Z ... event="reactor_trial_block_begin" block_ms=1400
[block] 21:57:02.443874Z ... event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=222 foreground_kept=true
[block] 21:57:02.939324Z ... event="reactor_part_closed" ticket=0 outcome=Dismissed foreground_kept=true
[block] 21:57:03.611989Z ... event="reactor_trial_block_end"
[block] 21:57:03.699791Z ... event="reactor_trial_outcome" outcome="dismissed"
[block] ... event="reactor_stop" waited_ms=91
```

#### `cycle`

```
[start] ... event="reactor_runtime_check" outcome="present" found=2.7.2.0 required=2.6.4.0 pretended=false
[start] ... event="reactor_ready" startup_ms=652 check_ms=10 prepare_ms=66 entry_ms=575
[cycle] ... event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=141 foreground_kept=true
[cycle] ... event="reactor_part_opened" ticket=19 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=18 foreground_kept=true
[cycle] ... event="reactor_trial_outcome" outcome="dismissed"
[cycle] ... event="reactor_stop" waited_ms=377
[cycle] receivers running=1 after_stop=0 ended=Ended { status: ExitStatus(ExitStatus(0)), by: SafetyExit }
```

試験は、開くが 20 件で全部の矩形が点の近くにあること、結果が 20 件あること、開く前後の前面の窓が同じであることを確かめてから緑を返した。

#### `pick`（赤）

```
[start] 21:59:09.532690Z ... event="reactor_runtime_check" outcome="present" found=2.7.2.0 required=2.6.4.0 pretended=false
[start] 21:59:10.050417Z ... event="reactor_ready" startup_ms=529 check_ms=12 prepare_ms=67 entry_ms=450
（子の記録）21:59:10.203021Z ... event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=116 foreground_kept=true
panicked at crates\areka\tests\reactor_real_run.rs:387:5:
assertion `left != right` failed: 前面の窓が無い（画面が使えない）
  left: 0
 right: 0
（子の記録）21:59:11.408669Z ... event="reactor_part_closed" ticket=0 outcome=Dismissed foreground_kept=true
（子の記録）21:59:11.412785Z ... event="reactor_trial_outcome" outcome="dismissed"
（子の記録）21:59:30.448495Z WARN ... [host::HostWindow] DestroyWindow failed error=ウィンドウ ハンドルが無効です。 (0x80070578)
（子の記録）21:59:30.532760Z ... event="reactor_stop" waited_ms=87
```

走りの後、試験を回していない状態でも `GetForegroundWindow()` は 0 を返した（開発者が席を外していて、対話の画面が使えない時刻だった）。赤の原因は製品でなく、走りの時刻の画面の状態だった。この後、試験は子を立てる前に前面の窓の有無を確かめる形に直した（同じ文言で、すぐに止まる）。

### 1.4 失敗の記録の洗い出し

`desk52.log` の全体と、残った回の置き場（`areka-rr-49024-3` の `stdout.log`・`stderr.log`）を次の語で探した: `reactor_notify_icon_unavailable`・`reactor_start_failed`・`reactor_ended_unexpectedly`・`reactor_job_failed`・止めの上限切れ・`ERROR`・`panicked`。

- 4 つの走りの記録には、どの語も出なかった。`panicked` は `pick` の試験の側の 1 件だけ
- `pick` の回の子に `WARN` が 1 件あった: `[host::HostWindow] DestroyWindow failed (0x80070578)`。止めの最中に、土台の窓のハンドルがすでに無効だった（止めは `waited_ms=87` で上限の内）。原因と直しは 1.5
- 試験が端末へ写すのは決まった行だけなので、緑の回の `WARN` 以下の行は `desk52.log` からは読めない。2 回目からは、試験が `[host::HostWindow]` も失敗の記録に数える

### 1.5 土台の窓の外からの閉じ

**起きたこと**（1 回目の `pick`）: 試験が止まった後、`real-run-kit` の `stop_on_drop` が子へ `taskkill /PID`（`/F` なし）を送った。子の記録では、その閉鎖の要求が 21:59:12.865 に届いている。

```
2026-12-09T21:59:12.865245Z  INFO wintf::ecs::window_proc::lifecycle: [WM_CLOSE] 閉鎖要求を利用側の関数へ渡す event="os_close_request" entity=36v0
2026-12-09T21:59:12.865401Z  INFO areka_session::app_exit: [os_close] OS の閉鎖要求をメニューの「終了」と同じ終了の指示として判定へ渡す event="os_close_request" scope=1 kind="ghost" seat=1
```

- 原因: 土台の窓（`host.rs`）の窓の手続きが素の `DefWindowProcW` だった。このため、同じ時刻に土台の窓へ届いた外からの `WM_CLOSE` で、土台の窓と XAML の島が自分で壊れた。reactor のスレッドは走り続け、後で `HostWindow` の `Drop` が無効なハンドルに `DestroyWindow` を呼んで `WARN` になった
- 直し（`0ff11124a`）: 土台の窓に自前の窓の手続き `host_window_proc` を持たせた。`WM_CLOSE` は無視し、それ以外は `DefWindowProcW` へ渡す
- 試験の足し: 実機の確かめが `[host::HostWindow]` の行を失敗の記録に数える。`cycle` の走りで、土台の窓（クラス `areka-reactor-host`）へ `WM_CLOSE` を送り、500 ms 後に同じ窓が残っていることを確かめる

**2 回目の走り**: 2026-12-09 22:14〜22:17（UTC）、排他テストの机でコミット `0ff11124a` を回した。

- コマンド: `AREKA_REACTOR_REAL_RUN=1 cargo test -p areka --test reactor_real_run -- --test-threads=1 --nocapture --skip present_pick`
- 結果: `test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 185.96s`
- `cycle` は、`WM_CLOSE` の後も土台の窓が残る確かめを含めて緑だった
- 端末の出力（`desk52b.log`）に `[host::HostWindow]` の行は 0 件。`cycle` と `block` の試験は、子の記録の全体に失敗の記録（`[host::HostWindow]`・`reactor_start_failed`・`reactor_ended_unexpectedly`・`reactor_job_failed`・`reactor_notify_icon_unavailable`・`reactor_stop_timeout`）が無いことを確かめてから緑を返した

```
[absent] ... event="reactor_runtime_check" outcome="missing" required=2.6.4.0 pretended=true
[absent] ... event="reactor_trial_outcome" outcome="unavailable" reason=RuntimeMissing
[absent] dialogs=0 receivers=0 ended=Ended { status: ExitStatus(ExitStatus(0)), by: SafetyExit }
[start] ... event="reactor_runtime_check" outcome="present" found=2.7.2.0 required=2.6.4.0 pretended=false
[start] ... event="reactor_ready" startup_ms=409 check_ms=8 prepare_ms=32 entry_ms=368
[block] 22:15:04.356518Z ... event="reactor_trial_block_begin" block_ms=1400
[block] 22:15:04.464658Z ... event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=107 foreground_kept=true
[block] 22:15:05.065882Z ... event="reactor_part_closed" ticket=0 outcome=Dismissed foreground_kept=true
[block] 22:15:05.757859Z ... event="reactor_trial_block_end"
[block] 22:15:05.874017Z ... event="reactor_trial_outcome" outcome="dismissed"
[block] ... event="reactor_stop" waited_ms=46
[start] ... event="reactor_runtime_check" outcome="present" found=2.7.2.0 required=2.6.4.0 pretended=false
[start] ... event="reactor_ready" startup_ms=372 check_ms=11 prepare_ms=42 entry_ms=317
[cycle] ... event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=108 foreground_kept=true
[cycle] ... event="reactor_part_opened" ticket=19 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=12 foreground_kept=true
[cycle] ... event="reactor_trial_outcome" outcome="dismissed"
[cycle] ... event="reactor_stop" waited_ms=72
[cycle] receivers running=1 after_stop=0 ended=Ended { status: ExitStatus(ExitStatus(0)), by: SafetyExit }
```

## 2. 前提ごとの答え

| 前提 | 答え | 根拠 |
| --- | --- | --- |
| 前面を取らない土台の窓の上で、メニューの形の部品の項目のクリックが届き、前面の窓が変わらない | 通った | 3 回目の `pick`（下の「`pick` の再走の結果」）。矩形の中のクリックで `reactor_trial_outcome outcome="selected" id=1` が返り、前面の窓はクリックの前後で同じ（`0x1250ed2`）、開く・閉じるとも `foreground_kept=true`。1 回目の `pick` は画面が使えない時刻で、クリックを送る前に止まっていた |
| areka の門と上流が `AddPackageDependency` を 1 回ずつ呼んでよい | 通った | 1 回目の `cycle`・`block`・`pick`、2 回目の `cycle`・`block`、3 回目の `pick` の 6 回とも、`reactor_runtime_check outcome="present" found=2.7.2.0` の後に `reactor_ready` が出た。`reactor_start_failed` は出ていない |
| `tray.ico` が `LoadImageW(LR_LOADFROMFILE, SM_CXSMICON)` で読める | 通った | `reactor_notify_icon_unavailable` が出ず、2 回の走りの `cycle` とも、受け口の窓 `windows-notifyicon` が走り中 1（`receivers running=1`）・止めた後 0（`after_stop=0`） |
| 今の `areka.exe` のマニフェストのままで `DesktopWindowXamlSource` が動く | 通った | `cycle` で `reactor_ready` が出て、部品が 20 回開いた（1 回目の走り: `startup_ms=652`・1 回目 `open_ms=141`・20 回目 `open_ms=18`。2 回目の走り: `startup_ms=372`・`open_ms=108`／`12`） |

### `pick` の再走の結果

- 日時: 2026-12-09 22:24〜22:26（UTC）。排他テストの机を取って 1 回だけ回した
- 画面が使えること: 試験そのものが、子を立てる前に前面の窓が在る（`GetForegroundWindow()` が 0 でない）ことを確かめ、無ければその場で止まる。この走りはその確かめを通った
- コード: コミット `0ff11124a`（土台の窓の `WM_CLOSE` の直しと、子を立てる前に前面の窓を確かめる形を含む）
- コマンド: `AREKA_REACTOR_REAL_RUN=1 cargo test -p areka --test reactor_real_run present_pick -- --test-threads=1 --nocapture`
- 結果: `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 63.98s`
- 失敗の記録（`reactor_start_failed` ほか）と `[host::HostWindow]` の行は 0 件。試験は子の記録の全体でこれを確かめてから緑を返した

```
[start] 22:24:37.302776Z ... event="reactor_runtime_check" outcome="present" found=2.7.2.0 required=2.6.4.0 pretended=false
[start] 22:24:38.129560Z ... event="reactor_ready" startup_ms=847 check_ms=20 prepare_ms=56 entry_ms=769
[pick] 22:24:38.522510Z ... event="reactor_part_opened" ticket=0 x=960 y=568 rect=Some([940, 564, 1289, 694]) windows=1 open_ms=337 foreground_kept=true
[pick] 22:24:39.538397Z ... event="reactor_part_closed" ticket=0 outcome=Selected(ItemId(1)) foreground_kept=true
[pick] 22:24:39.547722Z ... event="reactor_trial_outcome" outcome="selected" id=1
[pick] clicked=(1114,629) foreground before=0x1250ed2 after=0x1250ed2
[pick] 22:25:37.672499Z ... event="reactor_stop" waited_ms=253
```

クリックの点 `(1114, 629)` は出た矩形 `[940, 564, 1289, 694]` の中心。

### 見えない状態の登録で通知領域に何も見えないこと

設計の準備の ⑵（見えない窓を持ち主にした `NIS_HIDDEN` の登録の試し）が通知領域に何も出さないかを、機械の確かめで答えた。

**確かめの作り**: `areka-reactor` の crate の試験 `reactor_thread::notify_icon::tests::hidden_registration_has_no_place_in_the_notification_area`（`AREKA_REACTOR_REAL_RUN` が無ければ飛ばす。本体は `notify_icon_tests.rs`）。

- 本番と同じ見えない持ち主の窓に、試しと同じ中身（`hidden_registration(owner)`。`OsTray::try_register_hidden` と共有する: `uID` 1・`NIF_STATE`・`NIS_HIDDEN`）を登録して持ち続ける
- 比べのために、見える登録（`uID` 2・`NIF_ICON` で `IDI_APPLICATION`・見える状態）も足す
- 両方に `Shell_NotifyIconGetRect` を問い、同じ規則で判じる: 「場所が在る」＝ `S_OK` かつ空でない矩形
- 両方とも、試験が panic しても守りの `Drop` が `NIM_DELETE` で取り消す

**走り**（排他テストの机・Windows 11 build 26300）

- コマンド（4 回目・5 回目とも）: `AREKA_REACTOR_REAL_RUN=1 cargo test -p areka-reactor hidden_registration_has_no_place_in_the_notification_area -- --nocapture`
- 日時: 試験は時刻を出さないので、出力のファイルを書き終えた時刻で示す（4 回目 2026-12-09 22:43:43 UTC・5 回目 2026-12-09 22:50:58 UTC）
- コード: 4 回目は判定を `is_err()` で書いていた直す前の形（コミットしていない）。5 回目はコミット `81240a785`
- 4 回目（`desk52d.log`）: 赤。最初の判定が `is_err()` で書かれていて、成功の符号の `S_FALSE` を「場所が在る」側に数えたため（`notify_icon_tests.rs:279` の `hidden registration has a place in the notification area`）。問いの答えの値は 5 回目と同じ
- 5 回目（`desk52e.log`）: 緑。`test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 91 filtered out; finished in 0.16s`

```
control (visible, icon): hr=HRESULT(0x00000000) rect=RECT { left: 2210, top: 1704, right: 2274, bottom: 1800 }
hidden (NIS_HIDDEN, no icon): hr=HRESULT(0x00000001) rect=RECT { left: 0, top: 0, right: 0, bottom: 0 }
test reactor_thread::notify_icon::tests::hidden_registration_has_no_place_in_the_notification_area ... ok
```

**読み**

- 見える登録は `S_OK` で、タスクバーの通知領域の中の矩形 `{2210, 1704, 2274, 1800}` を得た。問いと判定の規則が場所の在る登録を「在る」と答えることは、この比べで確かめられている
- 見えない登録は `S_FALSE`（`0x00000001`）で矩形は空。シェルは見えない登録に通知領域の場所を与えていない
- 見えない登録への答えが `S_FALSE` と空の矩形になることは、この機械で観測したもので、Microsoft の文書に書かれた振る舞いではない
- 目で通知領域を見た確かめは、どの走りでもしていない。答えはこの機械の確かめで出した

**答え**: 通った。設計の ⑵ を保つ（⑴ だけへ戻す必要は無い）。

あわせて、1〜3 回目の在る机の 6 回の走りとも、準備の試しは断られなかった（`reactor_notify_icon_unavailable` と通知領域の拒否の `error!` は 0 件で、6 回とも `reactor_ready` まで進んだ）。

## 3. 重さの測り

### 3.1 走りの条件

- 日時: 2026-12-10 00:12〜00:23（UTC）。排他テストの机と単独の机を取り、1 回だけ回した
- ビルド: コミット `6ed892ed7` を `pwsh -NoProfile -File tools/package.ps1 -Arch all` に通した配布物の zip（`target\package\areka-0.2.0-x64.zip`）。中の areka.exe は release。`6ed892ed7` と、その親で 5.2 の記録を足した `83ad01b73` との差は spec の文書（`tasks.md`・`upstream.md`）だけで、ビルドの中身は同じ
- 道具: 付録 A の `measure.ps1`（リポジトリの道具でない一時の道具。測り直すときは付録の全文を作業木の `target\` の下のファイルに写して回す）。起こし方は `tools/package.ps1 -Check` に倣う
  ```
  pwsh -NoProfile -File <作業木>\target\<置き場>\measure.ps1 -Zip <作業木>\target\package\areka-0.2.0-x64.zip
  ```
- 毎回、zip を `target\m63\runs-<時刻>\<回>\app` へ新しく展開して起こした。利用者のデータは exe の隣に置かれる（`user_data_layout mode="beside"`）ので、どの回もまっさらな初回の起動になる。ゴーストは同梱の emo2
- 環境: `AREKA_*`・`WINTF_*` を全部外したうえで、次を入れた
  - `AREKA_APP_SMOKE_EXIT_MS`（待機の走り 85000・`cycle` の走り 25000）
  - `AREKA_NO_ALERT=1`・`NO_COLOR=1`・`AREKA_PERF_THREAD_REPORT_SEC=20`
  - `RUST_LOG=info,areka::perf=debug,areka_reactor=debug,areka::reactor=debug`
  - 土台なしの回だけ `AREKA_REACTOR_RUNTIME=absent`。`cycle` の回だけ `AREKA_REACTOR_TRIAL=cycle:960,568`
- 回数:
  - 待機の走り（筋書きなし・1 本 85 秒）: 土台あり／なしを交互に 3 往復で 6 本
  - `cycle` の走り（土台あり・1 本 25 秒）: 3 本
- Windows App Runtime: 門が見つけた版は `2.7.2.0`（要る版 `2.6.4.0`）。土台なしの回は `outcome="missing" pretended=true`

### 3.2 値の読み方

| 測るもの | 読み方 |
| --- | --- |
| reactor のスレッドの起動 | `reactor_ready` の `startup_ms` と内訳 `check_ms`・`prepare_ms`・`entry_ms` |
| 最初の起動の台詞まで | `event="boot_talk"` の行の時刻（UTC）から、プロセスの起動の時刻（`Process.StartTime`）を引いた値 |
| 待機の常駐のメモリ | 設計の表の出どころの `perf(process)`（`crates/areka/src/perf_thread_report.rs`）は CPU だけを出し、メモリを出さない。そこで OS のプロセスの数え（`WorkingSet64`／`PrivateMemorySize64`）から取った。道具が、起動から 40 秒と 80 秒の時点で areka.exe の `WorkingSet64`（WS）と `PrivateMemorySize64`（private）を読んだ値。SHIORI の補助 exe は含めない |
| 待機の reactor のスレッドの CPU | `perf(thread)` の `role=actor:reactor` の行の `cpu_us` について、`t_s=80` の値から `t_s=40` の値を引いた差（40 秒ぶん）。OS のスレッドの時間は時計の刻み（約 15.6 ms）でしか進まないので、0 は「15.6 ms の刻みを 1 つも越えなかった」と読む |
| 部品が開くまで | `cycle` の走りの `reactor_part_opened` の `open_ms`。20 件のうち 1 件目を「1 回目」、残り 19 件を「2 回目以降」とし、2 回目以降は中央値と最大を出す |
| 大きさ | `tools/package.ps1` の出力の zip の大きさと、zip の中の `areka.exe` の大きさ。この spec の前は 3.4 の分岐点のコミット |

### 3.3 数値

待機の走り（rep は往復の番号）:

| 走り | rep | 終了コード | 起動の台詞まで（ms） | `startup_ms`（check／prepare／entry） | WS 40 s（MB） | private 40 s（MB） | WS 80 s（MB） | private 80 s（MB） | reactor の CPU 40→80 s（µs） |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 土台あり | 1 | 0 | 2447 | 411（15／37／358） | 342.3 | 287.5 | 342.3 | 287.4 | 0 |
| 土台なし | 1 | 0 | 1854 | — | 279.0 | 247.2 | 279.0 | 247.1 | —（スレッドは終わっている） |
| 土台あり | 2 | 0 | 1835 | 321（4／29／287） | 341.6 | 286.4 | 341.6 | 286.3 | 0 |
| 土台なし | 2 | 0 | 1842 | — | 279.4 | 247.7 | 279.4 | 247.6 | — |
| 土台あり | 3 | 0 | 2128 | 328（5／30／293） | 342.8 | 287.7 | 342.7 | 287.6 | 0 |
| 土台なし | 3 | 0 | 1985 | — | 279.2 | 247.4 | 279.1 | 247.3 | — |

`cycle` の走り:

| rep | 終了コード | `startup_ms` | 開いた数 | 1 回目（ms） | 2 回目以降の中央値（ms） | 2 回目以降の最大（ms） | 結果 | `open_ms` の全部 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 0 | 395 | 20 | 153 | 12 | 101 | `dismissed` | 153,44,101,31,39,27,14,13,10,11,12,12,12,11,13,16,11,12,12,11 |
| 2 | 0 | 308 | 20 | 92 | 23 | 58 | `dismissed` | 92,58,33,27,48,35,25,27,24,33,23,9,9,9,10,11,11,13,15,14 |
| 3 | 0 | 321 | 20 | 79 | 12 | 37 | `dismissed` | 79,30,35,27,32,37,10,10,11,11,11,12,12,13,12,11,12,12,12,12 |

中央値と差（3 本の中央値）:

| 測るもの | 土台あり | 土台なし | 差 |
| --- | --- | --- | --- |
| reactor のスレッドの起動 | `startup_ms` 328（待機の走り）・321（`cycle` の走り）。6 本で 308〜411 | — | — |
| 最初の起動の台詞まで | 2128 ms（1835〜2447） | 1854 ms（1842〜1985） | +274 ms。回ごとのばらつき（あり 612 ms・なし 143 ms）の内 |
| 待機の常駐のメモリ（80 s） | WS 342.3 MB・private 287.4 MB | WS 279.1 MB・private 247.3 MB | **WS 約 +63 MB・private 約 +40 MB** |
| 待機の reactor のスレッドの CPU（40 s） | 0 µs（3 本とも） | スレッドなし | 刻み 15.6 ms を越えない |
| 部品が開くまで | 1 回目 92 ms（79〜153）・2 回目以降の中央値 12 ms（12〜23） | — | — |
| areka.exe の大きさ（x64） | 18,070,528 B | 15,945,728 B | +2,124,800 B（約 +2.03 MiB） |
| 配布 zip の大きさ（x64） | 14,341,893 B | 13,608,575 B | +733,318 B |

読み:

- 目立つのは待機のメモリで、土台があると WS で約 63 MB、private で約 40 MB 増える。40 秒と 80 秒の値はほぼ同じで、待機のあいだは伸びていない
- 起動の台詞までの差（+274 ms）は回ごとのばらつきの内で、この回数では差があるとは言えない
- reactor のスレッドの CPU は 3 本とも起動の 20 秒までに 125,000 µs を使い（kernel／user は rep 1 が 78,125／46,875・rep 2 が 93,750／31,250・rep 3 が 109,375／15,625）、その後は 80 秒まで増えなかった。プロセス全体の CPU の 60→80 秒（rep 1）は、土台あり 484,375 µs・なし 531,250 µs で、差は見えない
- 止めの `reactor_stop` の `waited_ms` は 41〜49 ms（土台ありの 6 本）。土台なしの回は待たずに 1 行だけ出る
- 9 本の `run.log`・`run.stderr.log` に `ERROR`・`panicked`・`reactor_start_failed`・`reactor_ended_unexpectedly`・`reactor_job_failed` は 0 件

### 3.4 大きさと配布 zip の一覧（この spec の前との比べ）

- この spec の前: `main` との分岐点 `6281e3bc1`（`git merge-base HEAD origin/main`）。作業木の `target\baseline-wt` に一時の作業木（detached）を置き、`tools/package.ps1 -Arch x64` に通して全段緑。控えた後、`git worktree remove` で消した
- この spec の後: コミット `6ed892ed7` で `tools/package.ps1 -Arch all` が全段緑（3.1 と同じビルド）

| | この spec の前（x64） | 後（x64） | 後（arm64） |
| --- | --- | --- | --- |
| zip の大きさ | 13,608,575 B | 14,341,893 B | 14,012,161 B |
| zip の項目の数 | 201 | 201 | 201 |
| areka.exe | 15,945,728 B | 18,070,528 B | 16,328,192 B |

- この spec の前は x64 だけを組んだ（前の arm64 は組んでいない）。前の x64・後の x64・後の arm64 の 3 つの zip のファイルの名の一覧は同じ。winmd も Windows App Runtime も入っていない（`winmd`・`WindowsAppRuntime`・`Microsoft.` を含む項目は 0 件）
- 大きさが変わった項目は 3 つだけ: `areka.exe`（15,945,728 → 18,070,528）・`README.txt`（80,998 → 81,237）・`THIRD-PARTY-NOTICES.md`（160,650 → 160,857）
- 一覧は付録 A の `ziplist.ps1` で zip から書き出して比べた

### 3.5 arm64

`tools/package.ps1 -Arch all` の中で arm64 の段（`build arm64 areka`・`arm64 assemble`・`arm64 compress`・`arm64 content check`・`arm64 SHA256`）が全部緑で、arm64 の zip ができた。arm64 の組み立てに足りない道具は無かった。

### 3.6 確かめていないこと

- arm64 の実機での土台の動き。arm64 は組めることだけを確かめ、arm64 の機械では一度も起こしていない
- Windows App Runtime の入っていない機械での走り。無い道は、入っている開発者の机で `AREKA_REACTOR_RUNTIME=absent` によって再現しただけ
- `cycle` の点は、この机の画面（主モニタの DPI 192）に合わせて `960,568` に決め打ちした。画面の違う机で測り直すときは、主モニタの作業域の 3 分の 1 の点に合わせる

## 付録 A. 3 の測りに使った道具の全文

### measure.ps1

待機の走りと `cycle` の走りを回し、`results.json` に値を書く。

```powershell
#Requires -Version 7.0
# reactor-foundation 6.3: idle runs (present/absent alternating) and cycle runs from the packaged zip.
param(
    [Parameter(Mandatory)][string]$Zip,
    [int]$Reps = 3,
    [int]$IdleExitMs = 85000,
    [int]$CycleReps = 3,
    [int]$CycleExitMs = 25000,
    [string]$Point = '960,568'
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root = Join-Path $PSScriptRoot ('runs-' + (Get-Date -Format 'HHmmss'))
$null = New-Item -ItemType Directory -Path $root
$PERIOD_SEC = 20
$MEM_AT_SEC = @(40, 80)

function Start-Areka([string]$dir, [hashtable]$extra, [int]$exitMs) {
    $app = Join-Path $dir 'app'
    [IO.Compression.ZipFile]::ExtractToDirectory($Zip, $app)
    $saved = @{}
    $names = @(Get-ChildItem Env: | Where-Object { $_.Name -like 'AREKA_*' -or $_.Name -like 'WINTF_*' } | ForEach-Object Name)
    $set = @{ AREKA_APP_SMOKE_EXIT_MS = "$exitMs"; AREKA_NO_ALERT = '1'; NO_COLOR = '1'
              AREKA_PERF_THREAD_REPORT_SEC = "$PERIOD_SEC"
              RUST_LOG = 'info,areka::perf=debug,areka_reactor=debug,areka::reactor=debug' } + $extra
    foreach ($n in @($names + $set.Keys + 'RUST_LOG' | Select-Object -Unique)) { $saved[$n] = [Environment]::GetEnvironmentVariable($n) }
    try {
        foreach ($n in $names) { [Environment]::SetEnvironmentVariable($n, $null) }
        foreach ($k in $set.Keys) { [Environment]::SetEnvironmentVariable($k, $set[$k]) }
        $p = Start-Process -FilePath (Join-Path $app 'areka.exe') -WorkingDirectory $app `
            -RedirectStandardOutput (Join-Path $dir 'run.log') -RedirectStandardError (Join-Path $dir 'run.stderr.log') -NoNewWindow -PassThru
    } finally { foreach ($k in $saved.Keys) { [Environment]::SetEnvironmentVariable($k, $saved[$k]) } }
    $null = $p.Handle
    $p
}

function Wait-Exit($p, [int]$exitMs) {
    if (-not $p.WaitForExit($exitMs + 60000)) { $p.Kill(); $null = $p.WaitForExit(10000); return 'killed' }
    "$($p.ExitCode)"
}

function Read-Field([string]$line, [string]$name) { if ($line -match "(?:^|\s)$name=(\S+)") { $Matches[1] } }

$rows = [Collections.Generic.List[object]]::new()
for ($i = 1; $i -le $Reps; $i++) {
    foreach ($mode in @('present', 'absent')) {
        $dir = Join-Path $root "idle-$mode-$i"; $null = New-Item -ItemType Directory -Path $dir
        $extra = if ($mode -eq 'absent') { @{ AREKA_REACTOR_RUNTIME = 'absent' } } else { @{} }
        $p = Start-Areka $dir $extra $IdleExitMs
        $startUtc = $p.StartTime.ToUniversalTime()
        $mem = @{}
        foreach ($s in $MEM_AT_SEC) {
            $wait = $startUtc.AddSeconds($s) - [DateTime]::UtcNow
            if ($wait.TotalMilliseconds -gt 0) { Start-Sleep -Milliseconds ([int]$wait.TotalMilliseconds) }
            $p.Refresh(); $mem[$s] = @($p.WorkingSet64, $p.PrivateMemorySize64)
        }
        $code = Wait-Exit $p $IdleExitMs
        $log = Get-Content -LiteralPath (Join-Path $dir 'run.log')
        $talk = $log | Where-Object { $_ -match 'event="boot_talk"' } | Select-Object -First 1
        $talkMs = if ($talk) { [int](([DateTimeOffset]::Parse($talk.Split(' ')[0]).UtcDateTime - $startUtc).TotalMilliseconds) } else { $null }
        $ready = $log | Where-Object { $_ -match 'event="reactor_ready"' } | Select-Object -First 1
        $react = @($log | Where-Object { $_ -match 'perf\(thread\)' -and $_ -match 'role=\S*reactor' })
        $cpuAt = { param($t) $l = $react | Where-Object { (Read-Field $_ 't_s') -eq "$t" } | Select-Object -First 1; if ($l) { [long](Read-Field $l 'cpu_us') } }
        $c0 = & $cpuAt $MEM_AT_SEC[0]; $c1 = & $cpuAt $MEM_AT_SEC[1]
        $rows.Add([pscustomobject]@{
            kind = 'idle'; mode = $mode; rep = $i; exit = $code
            boot_talk_ms = $talkMs
            startup_ms = (Read-Field "$ready" 'startup_ms'); check_ms = (Read-Field "$ready" 'check_ms'); prepare_ms = (Read-Field "$ready" 'prepare_ms'); entry_ms = (Read-Field "$ready" 'entry_ms')
            ws40_mb = [math]::Round($mem[40][0] / 1MB, 1); priv40_mb = [math]::Round($mem[40][1] / 1MB, 1)
            ws80_mb = [math]::Round($mem[80][0] / 1MB, 1); priv80_mb = [math]::Round($mem[80][1] / 1MB, 1)
            reactor_cpu_us_40to80 = if ($null -ne $c0 -and $null -ne $c1) { $c1 - $c0 } else { $null }
            reactor_lines = $react.Count
        })
        $rows[-1] | Format-List | Out-String | Write-Host
    }
}
for ($i = 1; $i -le $CycleReps; $i++) {
    $dir = Join-Path $root "cycle-$i"; $null = New-Item -ItemType Directory -Path $dir
    $p = Start-Areka $dir @{ AREKA_REACTOR_TRIAL = "cycle:$Point" } $CycleExitMs
    $code = Wait-Exit $p $CycleExitMs
    $log = Get-Content -LiteralPath (Join-Path $dir 'run.log')
    $open = @($log | Where-Object { $_ -match 'event="reactor_part_opened"' } | ForEach-Object { [int](Read-Field $_ 'open_ms') })
    $ready = $log | Where-Object { $_ -match 'event="reactor_ready"' } | Select-Object -First 1
    $rest = @($open | Select-Object -Skip 1)
    $rows.Add([pscustomobject]@{
        kind = 'cycle'; mode = 'present'; rep = $i; exit = $code
        startup_ms = (Read-Field "$ready" 'startup_ms'); opened = $open.Count
        open_first_ms = $open | Select-Object -First 1
        open_rest_median_ms = if ($rest.Count) { ($rest | Sort-Object)[[int][math]::Floor($rest.Count / 2)] } else { $null }
        open_rest_max_ms = if ($rest.Count) { ($rest | Measure-Object -Maximum).Maximum } else { $null }
        open_all = ($open -join ',')
        outcome = ($log | Where-Object { $_ -match 'reactor_trial_outcome' } | Select-Object -First 1 | ForEach-Object { Read-Field $_ 'outcome' })
    })
    $rows[-1] | Format-List | Out-String | Write-Host
}
$rows | ConvertTo-Json -Depth 3 | Set-Content -LiteralPath (Join-Path $root 'results.json') -Encoding utf8
Write-Host "results: $(Join-Path $root 'results.json')"
# Remove expanded apps; keep logs.
Get-ChildItem -LiteralPath $root -Directory | ForEach-Object { $a = Join-Path $_.FullName 'app'; if (Test-Path $a) { Remove-Item -LiteralPath $a -Recurse -Force -ErrorAction SilentlyContinue } }
```

### ziplist.ps1

zip の項目の名と大きさの一覧を書き出し、zip と `areka.exe` の大きさを 1 行で出す。

```powershell
param([string]$Zip, [string]$Out)
Add-Type -AssemblyName System.IO.Compression.FileSystem
$z = [IO.Compression.ZipFile]::OpenRead($Zip)
try {
    $z.Entries | ForEach-Object { "{0}`t{1}" -f $_.FullName, $_.Length } | Set-Content -LiteralPath $Out -Encoding utf8
    "zip_bytes={0} entries={1} areka_exe_bytes={2}" -f (Get-Item $Zip).Length, $z.Entries.Count, ($z.Entries | Where-Object FullName -eq 'areka.exe').Length
} finally { $z.Dispose() }
```
