# ギャップ分析: system-property-values

> 2026-12-23・本ブランチ（`275321d`）の実物で調べた。行番号はこの時点のもの。
> この環境は Linux で、Windows の組み立て・テスト・実測はしていない。
> 印の意味: **確認済**＝コードか Microsoft の文書で見た／**未確認**＝知識か推測で、Windows での測りか文書の確かめが要る。
> Microsoft の文書は `learn.microsoft.com` へ届かなかった。代わりに、同じ文書の公開の元原稿（GitHub の `MicrosoftDocs/sdk-api`・`winrt-api`・`win32`）を読んだ。

## 1. 要約

- 値を読む口・読み手の登録・偽の値の差し方・Win32 の束縛の作り方は、どれも今ある形を使える。足りないのは、OS から採る所と、間隔を置いて測る仕事の 2 つ。
- 要件と今のコードが食い違う所が 4 つある。⑴ 読む道が sylphya の番人のスレッドの返事を待つ（14.1）。⑵ 読み手の登録が起動の後で、最初の台本に間に合う保証が無い（1.1）。⑶ 倒れ先（LogSink）の起動では登録の道が通らない（1.1・1.2）。⑷ ディスクの容量は読み手の中で直に聞けないので、測り終える前の答えが決まっていない（10.4・10.5）。
- OS の側で要件どおりに取れないおそれがあるのは、`source` の `ups`（9.1）と、論理プロセッサが 64 を超える PC の負荷（8.1）。どちらも追加の API が要る。
- `system.dnd.mode` には公開の方法がある（WinRT の `ToastNotificationManagerForUser.NotificationMode`）。パッケージに入っていない areka から読めるかは Windows で測る。
- 規模は 18〜22 タスクの見込みで、分ける目安（20 超）の境目にある。分けるなら「その場で読む値」と「測っておく値」で切れる。

## 2. 今のコード

### 2.1 `register_pull` の約束（確認済）

| 点 | 実物 | 根拠 |
|---|---|---|
| 形 | `register_pull(&self, shape: PullShape, source: Arc<dyn PullSource>)`。読み手は `fn read(&self, path: &PropPath) -> Option<String>`・`Send + Sync` | `crates/areka-sylphya/src/reader.rs:50`・`pull.rs:15` |
| 名前の当て方 | **前方一致ではなく、形の完全一致**。選択子だけを `(*)` に寄せて比べる。`system.cpu.*` のような「残り全部」は登録できず、キーごとに 1 つずつ登録する | `pull.rs:35`・`:65` |
| 番号 | `index(00)` は解読の時に `0` になる（2.4 は今のまま満たす）。`index(-1)`・`index(x)`・`u32` を超える数は `BadIndex` で、読み手まで届かず値なしになる（2.3 の一部） | `crates/areka-sylphya/src/key.rs:153-159` |
| `.` を含むキー | 括弧の外の `.` は区切りになる。`system.cpu.sse4.1` は 4 区切りの形として登録すれば当たる（7.11 は実現できる） | `key.rs:124` |
| 大小 | 名前は小文字に畳まれて届く（1.6 は今のまま満たす）。読み手は小文字で比べ、`features` の表示の綴りは別に持つ | `key.rs:146-147`・`:173` |
| 知らない名前 | 登録の無い形は `find` が `None` を返して値なし（2.5 は今のまま満たす） | `pull.rs:65`・`reader.rs:184` |
| 優先順 | 住み場所の値 → 読み手 → 表の既定値。層を名指しした読みは読み手を見ない | `reader.rs:158-185` |
| 範囲 | 表は `SylphyaReader` の複製どうしで共有される。読み口はゴーストの実行系ごとに 1 つなので、**登録もゴーストごと**に要る。読み手の `Arc` は全ゴーストで共有できる | `reader.rs:27-32`・`crates/areka-ghost/src/runtime.rs:687` |
| 2 度目の登録 | 前の読み手を置き換える | `pull.rs:58` |
| 走るスレッド | 聞いた側のスレッド。MCP は World を持つ UI スレッド、`\![get,property]` は台本のスレッド、SHIORI からの読みはその受け口のスレッド | `crates/areka/src/mcp/get_property.rs:26-44`・`crates/areka-ghost/src/prop_get_sink.rs`・`host_request_sink.rs:67` |
| 禁止 | ほかのスレッドの返事を待つこと・遅れる読み・メッセージを送る関数・チャネルの受け取り | `pull.rs:13` |
| 値なしの記録 | `debug!` の「dotted resolution not found」。解読できない名前は**毎回** `warn!`（`%property[…]` の道だけ `debug!`） | `reader.rs:112`・`crates/areka-ghost/src/sylphya_wiring.rs:241-251` |

今の登録は 3 ファイルで、どれも `currentghost.*`: `ghost_session_scope_rect.rs:144`・`:147`、`ghost_session_scope_monitor.rs:59`、`ghost_session_balloon_props.rs:120`・`:144`（すべて `crates/areka-session/src/`）。`system.*` の登録は 0 件。

語彙の表 `vocab/dotted.rs` は根の名前 `system` だけを持ち、`system.*` のキーは持たない。根が載っているので、鍵の表では `Root` の行（住み場所＝メモリー・名前での書きは断る）に当たる（`crates/areka-sylphya/src/keytable.rs:164`・`:192-198`）。書きは `NotSettable` の警告になり、1.7 は今のまま満たす。**値を足すのに語彙の表の変更は要らない**（説明文の「実導出は `baseware` と `currentghost` の一部」だけが古くなる）。

`system.no_such`・`system.none`・`system.foo` を値なしの例に使う今のテストは、正典に無い名前なのでそのまま通る見込み。

### 2.2 要件と食い違う点

**⑴ 読む道が番人を待つ（14.1）。** `Root` の行は住み場所がメモリーなので、`lookup` は読み手の前に番人へ `Get` を送り、上限なしの `rx.recv()` で返事を待つ（`reader.rs:166-175`・`:194`）。`system.*` には値を書く人がいないので、答えはいつも空になる。直し方の候補:

- a. 鍵の表に `system` の根だけの行（住み場所なし）を足す。`home: None` の行は番人へ聞かずに読み手へ進む（`reader.rs:177`）。`KeyMatch` に変種を 1 つ足し、行の数や当て順のテストを直す。
- b. 14.1 を「値の読み手が待たない」と読み替え、sylphya は変えない。`currentghost.*` の読み手も今はこの形で動いている。

なお `\![get,property,…]` は、読む前に書きの列が済むのを待つ（`prop_get_sink.rs:104`）。これは名前によらない読む道の決まりで、範囲外の「プロパティを読む道」に当たる。a を採っても残るので、14.1 の文はどちらでも範囲を絞る必要がある。

**⑵ 登録が起動の後（1.1）。** `boot_wired`（areka-ghost）は、読み口を作り（`runtime.rs:687`）、SHIORI の線を起こし（`:747`）、`KanadeMsg::Boot` を送って（`:830`）から戻る。登録はその後に UI スレッドの `rewire_runtime_consumers` がする（`crates/areka-session/src/ghost_session_runtime.rs:24-58`・呼び手は `ghost_session.rs:700`）。その間に SHIORI が `system.*` を聞くと値なしになる。順の保証はコードに無い。実際に間に合わないことがあるかは**未確認**。`system.*` は窓の表に頼らないので、`Boot` の前に登録できる。候補:

- a. 起動の入口に、読み口を受け取って登録する関数を渡す（areka-ghost の派生の入口を 1 つ増やす。`GhostBootOptions` に欄を足すと全部の構築点を直すことになる、という注記が `runtime.rs:589` にある）。
- b. 今の `rewire_runtime_consumers` で登録し、最初の台本で値が返るかを試験で確かめる（`currentghost-property-tree` の要件 8.8 の前例）。

**⑶ 倒れ先の起動（1.1・1.2）。** 結線が成り立たないときの LogSink の起動は `rewire_runtime_consumers` を通らない（`ghost_session.rs:466-560`）。席を据える `seat_session` が窓の矩形の読み手だけを登録する（`crates/areka-session/src/ghost_seats.rs:187`）。⑵ の a なら倒れ先も覆える。b なら `seat_session` にも登録を足す。

**⑷ ディスクの容量（10.4・10.5）。** 応答しないドライブで `GetDiskFreeSpaceExW` が戻らないと、MCP の読みでは UI スレッドが止まる。読み手の約束からも直に呼べない。別スレッドで測っておくと、**測り終える前の最初の読み**の答えが要る。要件は「取れなければ `-1`」とだけ書き、14.3 の「測っておく項目」はディスクを挙げていない。候補は 4.4。

### 2.3 使い回せるもの

| 今あるもの | 使える所 | 足りない所 |
|---|---|---|
| `os_monitor_of_rect`（`ghost_session_scope_monitor.rs`） | 矩形・作業領域・主の画面・`bpp` を物理の画素で読む。スレッドの DPI の扱いを変えて戻す手順も含む | 窓の矩形からモニターを決める作り。`HMONITOR` を受け取る芯に分ければ、`system.monitor.index(ID)` と `currentmonitor` が同じ読みになる（5.2・5.4 の「同じ」を作りで保証できる）。DPI は読んでいない |
| wintf の `enumerate_monitors`（`crates/wintf/src/ecs/window/monitor.rs:228`・公開） | 矩形・作業領域・DPI・主の画面 | `bpp` と画面の名前（`szDevice`）が無い。読めないモニターを列から抜くので番号がずれる。失敗のたびに `error!` を出し、2.7 と合わない |
| `EnumDisplayMonitors`・`GetDpiForMonitor`・`EnumDisplaySettingsW`・`GetLocalTime`・`GetModuleHandleW` | areka-session の束縛に既に在る（`crates/tool-bindings/src/areka-session.txt`） | — |
| `GetLocalTime` の読み（`crates/areka-session/src/log_history.rs:388-392`） | 時計の本物の読み。日・時・ミリ秒・曜日を 1 回で返すので 3.4 に合う | 偽の時計の差し口は無い |
| テーマの読み（`crates/areka-reactor/src/reactor_thread/host.rs:124-150`） | `AppsUseLightTheme` を `RegGetValueW` で読む書き方 | crate の外へ出ていない。areka-session は areka-reactor に依存せず、`SystemUsesLightTheme` はどこも読んでいない |
| `RtlGetVersion`（`crates/wintf/src/com/display_info.rs:105-112`） | 互換設定に偽られない版の読み方 | 非公開・ビルド番号だけ |
| `dola::now()`（`crates/dola/src/time/clock.rs`） | 眠りの間に進まない時計。均しの窓に使える | 眠ったかどうかは分からない |
| 差し替え口 `ScopeMonitorReadSeam`（World の資源に関数を入れると本物の代わりに使う） | 偽の OS を差す形の手本。MCP と台本の両方の道を同じ偽の値で試せる（15.4） | — |
| 失敗を最初の 1 回だけ `warn!` にする `first_time`（同ファイル） | 2.7 の形そのもの | 項目ごとに印を持つ表が要る |

### 2.4 隣の spec との関係

着地しているものは無い（どれも brief だけ）。**本 spec が先に着地すると、値を取る所の持ち主になる。**

| spec | 重なる値 | 源 |
|---|---|---|
| `os-state-events` | `OnBatteryNotify` の残り・時間・供給元・状態の語 | `system.power.*` と同じ `GetSystemPowerStatus`。変化の知らせはあちらの窓の通知で、値の読みだけを分け合える。あちらの Reference2 は `offline`／`online`／`backup` で語が違うので、語にする前の値を渡せる形にする |
| `desktop-change-events` | `OnDisplayChangeEx` のモニターごとの矩形・ビット深度・主の画面 | モニターの列挙。並びをそろえるには同じ関数を使う |
| `minute-hour-events` | 壁時計の時刻・放置の秒数（Reference4） | `GetLocalTime`・`GetLastInputInfo`。kanade は時計を直に読まず、値を外から受ける |

`OnNetworkStatusChange`・`OnDarkTheme`・CPU とメモリの負荷のイベントを持つ spec は無い（`os-state-events` の範囲外の一覧に在る）。後で使えるように、採る層はプロパティの文字でなく値の型を返すとよい。

### 2.5 束縛・crate・テストの決まり（確認済）

- 束縛は crate ごとに非公開。使う名前を `crates/tool-bindings/src/<crate>.txt` に足し、`cargo run -p tool-bindings -- <名>` で作り直す。`--check` が全体テストで食い違いを見る。束縛の型は crate の公開の口に出さない（`tech.md`「Windows の API の束縛」）。
- 使わない名前の警告は 0 に保つ。絞れない生成物は `<crate>.<名>.txt` と `mod bindings_<名>` に分ける。`areka-session.txt` は今 101 行。
- `QueryUnbiasedInterruptTimePrecise` と `QueryInterruptTime` の系統を呼べるのは `dola/src/time/clock.rs` だけ（`tech.md` の時計の決まり）。眠りを見分けるには、これ以外の時計と `dola::now()` の差を見る。
- areka-session は areka（本体）に依存せず、sylphya・ghost・wintf・dola・areka-actor には依存している。areka-ghost と areka-sylphya は areka-session を引けない。
- 1 ファイル 1,000 行まで。テストは同じフォルダの `<stem>_tests.rs`。本体どうしをつなぐテストは `crates/areka/src/session_tests/` など本体の側に置く。ログの捕捉は `log-capture-kit` を通す。
- 登録を足すファイルの行数: `ghost_session_runtime.rs` 218・`ghost_seats.rs` 318・`ghost_session.rs` 763・`crates/areka-ghost/src/runtime.rs` 891（余りが少ない）・`keytable.rs` 272。

### 2.6 間隔を置いて測る仕事の置き場

- 専用の細いスレッドには前例がある。カーソルの見張り（12 ミリ秒ごと・`crates/wintf/src/ecs/clickthrough/monitor.rs:33`・`:146`）、性能の記録（止める合図をチャネルで受ける・`crates/areka/src/perf_thread_report.rs:398`）、書きの列（終わりに待たない・`crates/areka/src/write_queue.rs`）。汎用の「定期の仕事」の仕組みは無い。
- 12 ミリ秒ごとの見張りが既に在るので、5 秒に 1 回の起床が足す負担は小さい見込み（未確認）。待機の CPU は `idle-cpu-load` の判定（定常の平均 3.0% 未満）が基準になる。
- スレッドの CPU を記録に出すには、`thread_registry::register_current_thread` に役割の名前を渡す（`crates/wintf/src/ecs/world/thread_registry.rs:359`）。`actor:` を前に付けた名前なら語彙の表の変更が要らない（`:335`・`:342`）。登録しないと `unregistered_rest` に入る。
- 毎フレームの系に載せると、UI スレッドが OS への問い合わせを待つ。加えて、刻みを省く門が閉じている間は走らない。
- ゴーストの刻み役（`spawn_ticker`）はゴーストごとに在るので、複数のゴーストで測りが重なる。
- 終わり方: `exit_wait` の門は「書いている仕事を待つ」ためのもの（`crates/areka-session/src/exit_wait.rs:1-12`）で、書かない測りには要らない。止める合図だけ送って `join` しなければ 14.5 を満たす。

## 3. 要件と資産の対応

「API」は束縛に足す名前。**メタデータの有無は、このリポジトリと同じ版（`windows-bindgen` 0.103.1・`windows-default` 0.102.1）を手元で動かして 1 つずつ確かめた**。断りの無いものは「在る」。

| 要件 | API と作り方 | 状態 | 残る点 |
|---|---|---|---|
| 1 名前と形 | 登録の表と文字にする関数 | 不足 | 2.2 の ⑵⑶ |
| 2 取れない場面 | 項目ごとの「初めて」の印 | 不足 | 数でない番号は読む道が毎回 `warn!` を出す（2.1）。2.7 は「OS から取れなかったとき」なので矛盾ではない |
| 3 時計 | `GetLocalTime` | 在る | `wDayOfWeek` は日曜 0 |
| 4 カーソル | `GetCursorPos`・`SetThreadDpiAwarenessContext` | 不足 | 文書は「入力のデスクトップが今のデスクトップであること」を求める。ロック中に失敗するかは未確認 |
| 5 モニター | `EnumDisplayMonitors`・`GetMonitorInfoW`・`EnumDisplaySettingsW`・`GetDpiForMonitor`・`GetSystemMetrics(SM_CMONITORS)` | 一部在る | 列挙は、画面に出ない擬似モニターも返す（文書で確認済。`SM_CMONITORS` は見えるものだけ数える）。`count` と `index` を同じ列から作り、擬似を外す条件が要る |
| 6 OS | `RtlGetVersion`・`RegGetValueW`（`DisplayVersion`）・`IsWow64Process2`・`GetUserPreferredUILanguages`・`GetDynamicTimeZoneInformation`・`GetTickCount64`・`GetLastInputInfo` | 不足 | 下の「OS の注意」 |
| 6.9・6.10 Wine | `GetModuleHandleW`・`GetProcAddress` で `ntdll` の `wine_get_version`・`wine_get_host_version` を探す | 不足 | この 2 つの名前はメタデータに**無い**ので、関数の型を手で書く |
| 7.1・7.2・7.5 | `GetLogicalProcessorInformationEx`（コア・キャッシュ）・`GetActiveProcessorCount(ALL_PROCESSOR_GROUPS)` | 不足 | 可変長の構造体を歩く `unsafe` が要る。純粋な解読に分けると偽のバイト列で試せる |
| 7.3・7.4 | レジストリの `ProcessorNameString`・`VendorIdentifier`・`~MHz`、CPUID の 0x16 | 不足 | 下の「クロック」 |
| 7.6・7.9・7.10 | CPUID（`std::arch`・x86_64 だけ） | 不足 | arm64 版は値なしになる枝を `cfg` で分ける。arm64 の Windows で動く x64 版は、エミュレーターが作る CPUID を読む（未確認） |
| 7.7・7.8 | CPUID の仮想化の印と 0x40000000 台 | 不足 | 仮想化の機能を有効にした実機も印が立つ。ルートの区画かを 0x40000003 で見分ける案は未確認 |
| 8.1〜8.5 | `GetSystemTimes`・`GlobalMemoryStatusEx`・測るスレッド・均しの純粋な関数 | 不足 | 下の「負荷」 |
| 8.6・8.7 | `GlobalMemoryStatusEx` | 不足 | — |
| 9 電源 | `GetSystemPowerStatus` | 不足 | 下の「電源」 |
| 10 ディスク | `GetLogicalDrives`・`GetDriveTypeW`・`GetDiskFreeSpaceExW`・`SetThreadErrorMode` | 不足 | 2.2 の ⑷・4.4 |
| 11 ネットワーク | 4.5 の 2 案 | 不足 | 4.5 |
| 12.1〜12.3 | `RegGetValueW`（`SystemUsesLightTheme`・`AppsUseLightTheme`） | 一部在る | 値がレジストリに無いときの答え。areka の窓は既定の色に倒す（`host.rs:124-130`）ので、2.2 を字義どおりに読んで値なしにすると窓の明暗と合わない |
| 12.4・12.5 | `ToastNotificationManager.GetDefault()`・`ToastNotificationManagerForUser.NotificationMode` | 不足 | 4.6 |
| 12.6・6.8 | 固定の値 | 不足 | — |
| 13 値なし | 登録しなければ値なし | 今のまま満たす | 値なしのテストと §8 の行だけ |
| 14 負担 | 2.6 | 不足 | 2.2 の ⑴ |
| 15 テスト | 差し替え口と偽の OS | 手本が在る | 15.3 は、返事をしない偽の OS をチャネルで作れば実時間を待たずに試せる |
| 16 台帳・§8 | 台帳の状態の語は `implemented`・`degraded`・`vocabulary-only` が使える（`crates/ukadoc-survey/src/model.rs:254-255`） | 不足 | — |

### OS の注意

- `name`: Windows 11 でもレジストリの `ProductName` は「Windows 10」のままなので、ビルド番号 22000 以上で 11 と決める（未確認）。Windows Server の書き方を要件は決めていない。
- `idletime`: `LASTINPUTINFO.dwTime` は 32 ビットの刻み（文書で確認済）。約 49.7 日で 1 周するので、下位 32 ビットどうしの引き算にする。`GetLastInputInfo` は呼んだセッションの操作だけを見て、値が前より小さくなる場合もある（文書で確認済）。負にならないよう 0 で止める。
- `uptime`: `GetTickCount64` が眠りの時間を含むか、高速スタートアップの後に 0 へ戻るかは未確認。

### クロック

- `CallNtPowerInformation(ProcessorInformation)` の `MaxMhz` を、文書は「仕様上の最大のクロック」としか書かない。基本クロックかブーストの上限かは**文書では決まらない**（`https://learn.microsoft.com/windows/win32/power/processor-power-information-str` と同じ原稿）。構造体 `PROCESSOR_POWER_INFORMATION` はメタデータに無く、文書も「ヘッダーから抜けているので自分で書く」と案内する。
- CPUID の 0x16 は基本と最大の MHz を返す。Intel だけで、AMD と arm64 には無い（未確認）。取れないときは要件 7.4 のとおり `clock` と同じ値になる。
- **Windows で測ること**: Intel・AMD・arm64 の各 1 台で、`~MHz`・`MaxMhz`・CPUID 0x16 をタスクマネージャーの「基本速度」と見比べる。

### 負荷

- `GetSystemTimes` は、論理プロセッサが 64 を超えると**呼んだスレッドの主のグループの分だけ**を返す（文書で確認済・`https://learn.microsoft.com/windows/win32/api/processthreadsapi/nf-processthreadsapi-getsystemtimes`）。8.1 の「PC 全体」を守るには、グループごとに測って足すか、別の API が要る。候補の `NtQuerySystemInformation`・`GetProcessorSystemCycleTime`・PDH の関数はメタデータに在る。64 以下に限って `GetSystemTimes` を使い、超える PC の扱いを登記する手もある。
- 今のタスクマネージャーの CPU の値は「使用時間の割合」と別の計り方（クロックの伸びを含む）と見られる（未確認）。15.7 の見比べでは差が出うる。
- 眠りの検出: 測りの間隔を `dola::now()` と、眠りの間も進む時計の両方で測り、差が大きければその区間を捨てる。`GetSystemTimes` の値が眠りの間に進むかは未確認。
- 5 秒ごとの測りで窓が 60 秒なら 12〜13 点。窓の外の点を時刻で捨てれば、測りが遅れても平均の範囲が延びない。

### 電源

- `GetSystemPowerStatus` の `ACLineStatus` は、オフライン・オンライン・不明の 3 つだけ（文書で確認済・`https://learn.microsoft.com/windows/win32/api/winbase/ns-winbase-system_power_status`）。**`ups` は出せない**。UPS を見分けるには、バッテリーのデバイスを列挙して `IOCTL_BATTERY_QUERY_INFORMATION` の `BATTERY_IS_SHORT_TERM` を見る道が考えられる。名前はメタデータに在るが、意味は文書を開けず未確認で、デバイスへの入出力は遅れうるので読み手からは呼べない。
- `BatteryFlag` は高い 1・低い 2・危険 4・充電中 8・無し 128・不明 255 で、`power_saving` は `SystemStatusFlag` から取る（確認済）。`BatteryLifeTime` は AC につながっていると -1（確認済）で、正典の「不明は -1」と合う。
- 低い 2 と危険 4 が同時に立つかは未確認。要件 9.3 は「当たる状態を順に」なので、立った印を全部並べればよい。

## 4. 進め方の候補

### 4.1 採る層の置き場

| 案 | 内容 | 良い点 | 悪い点 |
|---|---|---|---|
| A. 今のファイルを広げる | `ghost_session_scope_monitor.rs` などに項目を足す | ファイルが増えない | モニターと無関係の OS の値が混ざる。1,000 行を超えるおそれ |
| B. areka-session に新しい区画 | `crates/areka-session/src/system_env/`（値の型・OS の口・項目ごとの読み・測るスレッド・登録） | 束縛・依存・差し替え口・登録の場所がそろっている。新しい依存が要らない | areka-session の束縛が大きくなる（20 前後の関数を足す）。kanade や wintf から値を使うには渡す道が要る |
| C. 新しい crate | 例 `areka-system-env`。OS から採る層だけを切り出す | `os-state-events` などが同じ関数を引ける。偽の OS の試験が軽い | crate・束縛・指示書・見張りの対象が増える。crate を分ける前例は大きな区画だけ |
| D. 混合 | B で始め、OS の口を値の型だけで書く。モニターの芯は今の `os_monitor_of_rect` と共有する | 隣の spec が使う時に、口ごと動かせる | 動かす手間が後に残る |

設計で勧めるのは **D**。隣の 3 本はどれも未着手で、今 crate を分けても使う側が無い。

### 4.2 OS の口の形

1. **1 つの trait**（例 `SystemPort`・項目ごとのメソッド）: 偽の OS が 1 か所にまとまり、「返事をしない」も書きやすい。メソッドが約 20 になる。
2. **関数の束**（`Arc<dyn Fn>` の欄を並べる）: 今の差し替え口と同じ形。テストで要る欄だけを差し替えられる。

どちらでも、OS の生の値を返す所と、正典の文字にする純粋な関数を分ける。Linux でも型の合う部分は読めるが、テストは Windows だけで走る。

### 4.3 登録の時点

| 案 | 最初の台本 | 倒れ先の起動 | 触る所 |
|---|---|---|---|
| `Boot` の前に渡す | 必ず間に合う | 覆える | areka-ghost の入口（`runtime.rs` 891 行・`runtime_gate`）と、それを呼ぶ areka-session |
| `rewire_runtime_consumers` ＋ `seat_session` | 保証が無い | 覆える | areka-session だけ |

「`system.year` を起動のトークで聞く」のはこの spec の主な使い道なので、前者を勧める。

### 4.4 ディスクの容量

どの案でも、返事をしない呼び出しがほかの測りを止めないよう、ディスクは負荷・ネットワークと別のスレッドにする。10.1〜10.3 の `GetLogicalDrives` はビットの並びを返すだけで、割り当てのあるネットワークドライブも数える（文書で確認済）。

| 案 | 動き | 最初の読み | 気になる点 |
|---|---|---|---|
| a. 固定ドライブだけ直に聞く | `DRIVE_FIXED` は読み手の中で、ほかは別スレッド | 固定は正しい値・ほかは `-1` か値なし | 止まっているハードディスクで遅れるかが未確認。読み手の約束（遅れない）に触れうる |
| b. 全部を別スレッドで、間隔を置いて測る | 起動の時から測り、控えを答える | 起動の直後だけ `-1` か値なし | 読まれなくても測り続ける。眠っているディスクやネットワークの相手を起こすおそれ |
| c. 聞かれた時に測りを頼む | 控えを答え、裏で測り直す | いつも 1 回目は `-1` か値なし | 1 回しか聞かない台本は、正しい値を受け取れない |

要件で決めること: ⑴ 測り終える前の答え（`-1` か値なし。2.1 は「OS から取れない」とき、8.4 は「測り終えていない」とき値なし、で分かれている）。⑵ 容量の値の古さの上限（14.3 はディスクを挙げていない）。⑶ 測りの間隔が 8.8（5 秒に 1 回まで）に含まれるか。

`GetDiskFreeSpaceExW` が切れたネットワークドライブで待つ時間を、文書は書いていない（確認済＝記述が無い）。`GetDriveTypeW` がその場面で遅れるかも未確認。**Windows で測ること**: サーバーを止めた割り当て済みのドライブで、2 つの関数の所要を測る。ほかに、`GetDiskFreeSpaceExW` はエラーの窓を出しうるので `SetThreadErrorMode` を合わせて使う。`free` は「利用者が使える空き」と「全体の空き」の 2 つが返り、割り当て制限のある PC で違う（確認済）。どちらにするかも決める。

### 4.5 ネットワーク

| 案 | 状態 | 種類 | コスト | 速度 | アドレス |
|---|---|---|---|---|---|
| WinRT（`NetworkInformation.GetInternetConnectionProfile`） | 接続のプロファイルが在るか・その水準 | `NetworkAdapter.IanaInterfaceType` | `NetworkCostType`＝`Unknown`・`Unrestricted`・`Fixed`・`Variable`（正典の 4 語と 1 対 1） | `InboundMaxBitsPerSecond` | アダプタの識別子で IP Helper と突き合わせる |
| Win32（IP Helper ＋ `INetworkCostManager`） | 既定の経路が在るか | `IfType` | `INetworkCostManager::GetCost`（決めている途中は `E_PENDING`、つながっていなければ `ERROR_NO_NETWORK`） | `MIB_IF_ROW2.ReceiveLinkSpeed` | `GetAdaptersAddresses` |

確認済:
- 名前はどちらの案もメタデータに在る。`NetworkCostManager`（クラスの識別子）だけは**無い**。`NetworkListManager` から `INetworkCostManager` を引けるかは未確認。
- コストの 4 つの語（`https://learn.microsoft.com/uwp/api/windows.networking.connectivity.networkcosttype`）と、`InboundMaxBitsPerSecond` が「インターフェースの最大の速度で、実際の速度よりずっと高い」こと（`https://learn.microsoft.com/uwp/api/windows.networking.connectivity.networkadapter`）。
- `GetCost` の戻り値（`https://learn.microsoft.com/windows/win32/api/netlistmgr/nf-netlistmgr-inetworkcostmanager-getcost`）。

残る点:
- **推定の速度（11.4）を返す API はどちらの案にも見つからなかった**。要件の「取れなければ `downlink` と同じ値」がいつも働く見込み。見つからなければ「いつも同じ値」と §8 に書く。
- `online` の意味。ルーターにはつながるがインターネットに出られないとき、WinRT は水準で分けられ、経路だけを見る Win32 は `online` になる。要件 11.1 の「外へ出る接続」はどちらとも読める。
- VPN のときの「外へ出る回線」が VPN か物理の回線か。
- パッケージに入っていない areka から WinRT の案が動くかは、文書で確かめられなかった。Windows で測る。
- WinRT は `NetworkStatusChanged` で変化を受けられ、文書も定期の問い合わせよりこちらを勧める。5 秒ごとの測りに相乗りすれば起床は増えず、11.6 の 10 秒に収まる。どちらでも要件を満たせる。

### 4.6 「邪魔しない」モード

| 方法 | 公開か | 合うか |
|---|---|---|
| `ToastNotificationManagerForUser.NotificationMode` | 公開。`Unrestricted`・`PriorityOnly`（文書が「Windows 11 の Do Not Disturb と似ている」と書く）・`AlarmsOnly` | **合う見込み**。`Unrestricted` を `normal`、ほかを `quiet` にする案 |
| `SHQueryUserNotificationState` | 公開 | 合わない。`QUNS_QUIET_TIME` は「初めてサインインした後の 1 時間」で、邪魔しないモードではない |
| `FocusSessionManager.IsFocusActive` | 公開 | 合わない。フォーカスのセッションが動いているかで、邪魔しないモードだけを入れた場合を表さない |
| WNF の状態・レジストリ | 非公開 | 12.4 の「公開の方法」に当たらない |

根拠（元原稿で確認済）: `https://learn.microsoft.com/uwp/api/windows.ui.notifications.toastnotificationmode`・`https://learn.microsoft.com/windows/win32/api/shellapi/ne-shellapi-query_user_notification_state`・`https://learn.microsoft.com/uwp/api/windows.ui.shell.focussessionmanager.isfocusactive`。

**Windows で測ること**: パッケージに入っていないプロセスで `NotificationMode` が読めるか。設定の画面で切り替えた後の値。使える Windows の最小の版（文書の原稿に版の記載が無かった）。フォーカスのセッション中や全画面で自動で入った場合の値。読みの所要（遅ければ測るスレッドへ移す）。前提 14 はこの結果で決められる。

## 5. 要件の見直しの候補

| 要件 | 種類 | 内容 |
|---|---|---|
| 14.1 | 今のコードと矛盾 | 読む道が番人を待ち、`\![get,property]` は書きの列も待つ（2.2 の ⑴） |
| 1.1・1.2 | 今の登録の時点では保証できない | 起動の最初の読み・倒れ先の起動（2.2 の ⑵⑶） |
| 10.4・10.5・14.3・8.8 | あいまい | ディスクの最初の答え・古さの上限・測りの間隔（4.4） |
| 9.1 | 追加の API が無いと実現できない | `ups` を `GetSystemPowerStatus` から出せない。追加の道を持つか、UPS を `battery` などで答えて §8 に書くか |
| 8.1 | 条件つきで実現できない | 論理プロセッサが 64 を超える PC で、`GetSystemTimes` は全体を返さない |
| 11.4 | いつも代わりの値になる見込み | 推定の速度の API が見つからない |
| 11.1・11.3・11.5 | あいまい | インターネットに出られない接続・VPN・2 つの回線の選び方 |
| 5.1 | あいまい | 画面に出ない擬似モニターを数えるか。見えるものだけなら `SM_CMONITORS` に合う |
| 12.2 と 2.2 | 食い違い | テーマの値がレジストリに無いとき、窓は既定の色になるが、2.2 では値なし |
| 6.2 | あいまい | Windows Server の名前 |
| 12.4 | 前提 14 が決めやすくなった | 公開の方法は在る。残りは Windows での測り |
| 7.4 | 測りが要る | `clock` の源（`~MHz`・`MaxMhz`・CPUID）が PC で違いうる |

ほかの要件は、今の口と確かめた API で実現できる見込み。

## 6. 設計で決めること

1. 採る層の置き場（4.1。勧めは D）と、OS の口の形（4.2）。
2. 登録の時点（4.3）と、倒れ先の起動の扱い。
3. `system.*` を番人へ聞かずに読むか（2.2 の ⑴ の a か b）。
4. 測るスレッドの数。負荷とネットワークを 1 本、ディスクを別の 1 本にするか。起動・終わり・役割の名前・眠りの見分け方。
5. ディスクの測り方と、測り終える前の答え（4.4）。
6. ネットワークの API（4.5）。変化の知らせを受けるか、測りに相乗りするか。
7. `dnd.mode`・`ups`・64 を超える PC の扱い。
8. 変わらない値（CPU の諸元・OS の版）を起動の後に 1 回だけ読んで控えるか、毎回読むか。
9. モニターの読みの芯を `currentmonitor` と共有するか（番号のずれを防ぐ規則も含む）。
10. 束縛を 1 枚の指示書に足すか、`areka-session.system.txt` に分けるか。
11. 失敗の「初めて」を覚える範囲（プロセスで 1 回か、ゴーストごとか）。

## 7. 規模と危険

- **手間: L（1〜2 週）**。1 つずつは小さいが、API が約 20・純粋な変換・測るスレッド・登録・実機の確かめが並ぶ。
- **危険: 中**。口と試験の形には前例がある。危ないのは、ディスクとネットワークの遅れ、WinRT を使える条件、起動の順の 3 つ。

タスクの見積もり（18〜22）:

| まとまり | 数 |
|---|---|
| OS の口・偽の OS・登録・番号の読み・失敗の記録 | 2〜3 |
| 起動の前の登録・番人を通らない読み | 1〜2 |
| 時計・カーソル・モニター | 2 |
| OS の情報（版・言語・時間帯・Wine） | 2 |
| CPU の諸元（コアとキャッシュ・CPUID） | 2 |
| 測るスレッドと均し・負荷とメモリ | 2 |
| 電源・テーマ・`dnd`・`platform` | 2 |
| ディスク | 1〜2 |
| ネットワーク | 1〜2 |
| MCP と台本の通しの試験・`#[ignore]` の実機テスト・実機の確かめ | 2 |
| 台帳・§8・申し送り | 1 |

**分けるか**: 20 を超えるかは、`ups`・64 を超える PC・ディスクの扱いの決めで変わる。最小の形を採れば 1 本で収まる。分けるなら次の切り方が自然で、2 本目は 1 本目の口と登録を使うだけになる。

1. その場で読む値: 時計・カーソル・モニター・OS・CPU の諸元・メモリの今の値・電源・テーマ・`dnd`・`platform`・ドライブの数と種類（12〜14 タスク）。
2. 測っておく値: `cpu.load`・`cpu.usage`・`memory.load`・ディスクの容量・ネットワーク（7〜9 タスク）。後で `rx`・`tx` と `network.adapter` を足す場所にもなる。

## 8. 設計へ持ち越す調べ

Windows が要るもの:

1. 切れたネットワークドライブ・止まったハードディスク・空の光学ドライブでの `GetDiskFreeSpaceExW`・`GetDriveTypeW` の所要。
2. パッケージ外での `NotificationMode` と `GetInternetConnectionProfile` の動作と所要。
3. `~MHz`・`MaxMhz`・CPUID 0x16 の値（Intel・AMD・arm64）。
4. Hyper-V や VBS を有効にした実機での CPUID の仮想化の印と、ルートの区画の見分け。
5. ロック中の `GetCursorPos`。
6. 眠りの前後の `GetSystemTimes`・`GetTickCount64`。
7. 起動の最初の SHIORI の読みが、今の登録に間に合うか。
8. 測るスレッドを足した後の待機の CPU（`tools/perf/` の短い計測）。

文書で足りるもの: UPS の見分け方（`BATTERY_INFORMATION`）・64 を超える PC の負荷の測り方・`INetworkCostManager` の作り方。`learn.microsoft.com` に届く環境で調べる。

**次の段**: 5 節を要件ディスカッションの議題にし、決めた後に `/kiro-design system-property-values` へ進む。

## 9. 要件ディスカッションの決め（2026-12-23）

開発者は「全部持つ」「スペックを分けるべきではない」と決め、残りは推奨案で承認した。この文書の 1〜8 節は決める前の分析なので、次の所は要件の「決めの記録」を優先する。

- 7 節の見積もり（18〜22）は、増えた項目を含まない。分ける案は採らない。
- 5 節の議題はすべて決まった（`ups` は返さない・64 を超える PC の負荷は値なし・ディスクの測り終える前は `-1`・`online` はインターネットに出られるときだけ・`theme.app` は窓が実際に使う明暗）。
- 登録は起動の最初の読みに間に合わせる（2.2 の ⑵⑶ は「`Boot` の前」の案が要件に合う）。

増えた項目のために、設計の段で調べること:

1. 変化の知らせを受ける所（モニターの電源・セッション・壁紙・ごみ箱・ネットワーク・RAS）を、wintf の窓の手続きに足すか、測るスレッドが持つ見えない窓にするか。後で `os-state-events`・`desktop-change-events` が同じ所を使えること。
2. 壁紙の読み（`IDesktopWallpaper`）・ごみ箱（`SHQueryRecycleBinW`）・アダプタ（`GetAdaptersAddresses`・`GetIfTable2`・RAS）の API と、メタデータの有無・遅れ方。
3. タブレットモードを Windows 10 と 11 で決める公開の方法。
4. `(名前)` が数字だけのとき、今の解読は番号（`ByIndex`）にする（`crates/areka-sylphya/src/key.rs` の `parse_seg`）。前ゼロの付いた名前（`007`）は元の綴りが失われる。
5. 日本の祝日の計算（移動する祝日・春分と秋分・振替休日・国民の休日）と、照合に使う公表の一覧の置き方。

## 10. 設計の段の調べ（2026-12-23）

実物は本ブランチ `48173bb`、隣の spec は `origin/main` の `e563434` で見た（`os-state-events`・`desktop-change-events`・`minute-hour-events` は `brief.md` だけ）。種別は「今の仕組みへの拡張＋外の API が多い」なので、外の API は全部の項目を調べ、今のコードは結線の所を読んだ。読んで使ったスキルは `kiro-spec-design`・`japanese-writing`・`kiro-wave` の `docs-only.md`。

### 10.1 今のコードで分かったこと

| 分かったこと | 根拠 | 設計への効き目 |
|---|---|---|
| 本番の実行系は、通常・簡易・切替・読み直し・2 体目以降の全部が `boot_with_gate` で起きる。呼び手は 2 か所だけ | `runtime_boot.rs` の `boot_runtime`・`ghost_session.rs` の `boot_ghost` | 起動の入口に関数を 1 つ渡せば、1.9 と 1.10 が同じ仕組みで満たせる |
| `boot_wired` は、読み口を作ってから SHIORI のスレッド・kanade の順に起こす。引数は 7 つ | `crates/areka-ghost/src/runtime.rs` | 読み口を作った直後が登録の場所。引数は束にする |
| `spawn_actor` はスレッドを起こせないと panic する | `crates/areka-actor/src/spawn.rs` の `spawn_named` | 動いている途中に起こす列には使わない |
| `wintf::executor` が見えない最上位の窓とメッセージループを出している | `crates/wintf-winmsg-executor/src/util/window.rs` の `WindowType::TopLevel` | 依存を足さずに知らせの窓を作れる |
| 値なしの `debug!` は、聞かれた名前をそのまま書く。読めない名前は `warn!` で書く | `crates/areka-sylphya/src/reader.rs` の `resolve_dotted`・`resolve_dotted_str` | アダプタ名が記録に残るので、括弧の中を伏せる（11.9） |
| SHIORI へ送る中身を丸ごと書く記録は trace だけ | `crates/areka-kanade/src/actor.rs` の `shiori_request` | 変えない。設計の問い 6 |

### 10.2 API

- 使う名前の262 個を `windows-bindgen` 0.103.1・`windows-default` 0.102.1 で 1 つずつ作り、在るかを確かめた。結果は設計の「API の名前の確かめ」。
- **知らせの窓**: message-only の窓は一斉の知らせを受けない（`winmsg/window-features`）。`WM_WTSSESSION_CHANGE` は登録した窓にだけ届く（`WTSRegisterSessionNotification`）。モニターの電源は、対話の画面のアプリなら `GUID_SESSION_DISPLAY_STATUS` を使うよう文書が勧める（`Power/power-setting-guids`）。値は 0＝消灯・1＝点灯・2＝減光。
- **ごみ箱**: `SHQueryRecycleBinW` は道に `NULL` を渡すと全ドライブの合計を返す。`SHChangeNotifyRegister` は、短い間の知らせを 1 つにまとめることがある。
- **壁紙**: `GetWallpaper` は、単色なら空の文字列。モニターごとに違う・スライドショーのときに `NULL` を渡すと空になるので、モニターを名指しして読む。`GetMonitorRECT` は画面の座標を返し、外れているモニターには `S_FALSE` を返す。
- **タブレットモード**: Windows 11 では無くなった（`UIViewSettings.UserInteractionMode` の文書）。文書は変換できる PC の状態を見るよう案内する。`SM_CONVERTIBLESLATEMODE` は 0 がタブレットの形で、「据え置きの PC には当たらない」とも書くので、`GetAutoRotationState` で確かめる条件を足した。
- **IP Helper の知らせ**: 呼び戻しの中から `CancelMibChangeNotify2` を呼ぶと止まる（文書で確認）。外すのは知らせのスレッドでする。
- **RAS**: `RasConnectionNotificationW` は合図の取っ手を要る。待つ仕事が 1 つ増えるので使わず、IP の口の変化で気づく形にした。

### 10.3 祝日の計算の確かめ

春分・秋分の式、振替休日、国民の休日を Python で書き、公開の `holiday-jp/holiday_jp` の `holidays.yml`（GitHub）と 2022〜2050 年を比べた。29 年の全部で日付が同じだった。名前の違いは振替休日の書き方だけ（あちらは「元日 振替休日」のように書く）。「休日」になるのは 2026・2032・2037・2043・2049 年の 9 月の 1 日ずつ。

内閣府の `www8.cao.go.jp`・国立天文台の `eco.mtk.nao.ac.jp` は、この環境のプロキシが 403 で断った。要件 15.7 の照合に使う一覧は、実装の段に Windows の机で取る。`holidays.yml` は内閣府の一覧の代わりにしない。

### 10.4 比べた案

| 論点 | 採った案 | 採らなかった案と理由 |
|---|---|---|
| OS の口 | すぐ終わるもの・遅れうるものの 2 つの trait | 1 つの trait は、読み手から遅れうる問い合わせを呼べてしまう。関数の束は、30 近い欄を並べることになる |
| 遅い問い合わせ | 種類ごとの列を 1 つの部品で作る | 1 本のスレッドで順に測る案は、返らないドライブがほかのドライブまで止める（10.5 に合わない）。毎回スレッドを起こす案は、5 秒ごとに WinRT の支度をやり直す |
| 知らせを受ける所 | 専用のスレッドの見えない最上位の窓 | ゴーストの窓の手続き（`os-state-events` の brief の案）は、窓の無い間に届かず、窓の数だけ重なり、World の借用と競う |
| 登録の時点 | 起動の入口へ関数を渡す | `rewire_runtime_consumers` での登録は、最初のやりとりに間に合う保証が無い |
| 番人を通すか | 通す（変えない） | 要件 14.1 が求めていない。鍵の表は隣の spec も触る |
| 外へ出る回線の決め方 | 経路表 | WinRT のプロファイルのアダプタは、VPN のときに何を返すかを文書で決められない |
| 数字だけのアダプタ名 | `key.rs` を、この道だけ名前として読むよう直す | 限りとして登記する案は、20.3 の「数字だけのときも引ける」に合わない |

### 10.5 まとめて見て決めたこと

- **ひとつにした所**: 応答しないドライブ・ごみ箱の頼みのまとめ・壁紙・ネットワークは、どれも「重ねずに 1 本ずつ・頼みはまとめる・返らなくても外を止めない」という同じ問題なので、`QueryLane` 1 つで持つ。古さの決まりも `Slot` 1 つで持つ。
- **今ある物を使う所**: 命令の判定は標準の `is_x86_feature_detected!`、窓は `wintf::executor`、CPU の記録は `thread_registry`、モニターの芯は `os_monitor_of_rect` の中身。祝日の外部クレートは入れない（1 つの関数で済み、依存の席を使わない）。
- **作らないもの**: 後の spec のための知らせの配り先・汎用の「定期の仕事」の仕組み・祝日表の読み込み。

### 10.6 危ない所

- 測る前の設計なので、M1〜M20 の仮の答えが外れうる。どれも `os/` か `value/` の中の直しで済むように分けた。要件の文に戻るのは M7（ドライブの種類の読みが遅れる）と M8（眠っているディスクを起こす）だけ。
- 約 36 タスクで、`roadmap.md` の上限「1 spec 30 タスク」を超える。
