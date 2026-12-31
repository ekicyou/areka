# ギャップ分析: double-boot-guard

> 2026-12-23・main `e501787`（と、この spec の初めのコミット `ac118ba`）で測った。Linux で読んだだけで、ビルドもテストもしていない。Win32 の動きは「文書で確かめた」「知識だけ・未検証」を分けて書く。
> この文書は材料と案を並べるもので、決めるのは要件の議論と設計。

## 1. まとめ
- 見張りとプロセスの間の受け渡しは、今のコードに 1 つも無い。一方、受けた頼みを渡す先（ゴーストを呼ぶ・`.nar` を入れる・窓を手前に出す）と、外からの頼みを UI のスレッドへ渡す型（MCP の受け口）は揃っている。
- 仕事が大きいのは 3 か所: ⑴ 起動と終了のどこで見張りを取り、放すか、⑵ `WinApp` より前から答えられる受け口のスレッド、⑶ インストールの窓口が終わりの結果を返さないこと（`deletesource`・`callghost` に要る）。
- 要件に、今のコードと合わない所が 2 つある（4.5 と 4.6 の `callghost`・6.3 の 10 秒の根拠）。ほかに書き足した方がよい所が 7 つある（3 章）。
- 前面へ出る権利は、窓を手前に出すだけなら要らない。今の「手前に出す」が、一度「常に手前」へ上げて戻す作りだからである。要るのは、利用条件の画面を前面へ出すとき。
- 規模は M〜L、危険度は中（9 章）。

## 2. 今のコード

### 2.1 起動の順と、置き場へ書く物
`crates/areka/src/main.rs` の `main`:

| 行 | すること | 置き場へ書くか |
|---|---|---|
| 124・127 | パニックの受け手・`log_history::init()` | 書かない。`log_file::begin_pending` で記録を溜め始める（`areka-session/src/log_file.rs:101`） |
| 131〜139 | 起動オプションを読む。`--help` は戻り、`--offline-dump` は `log_file::discard()` の後に終わる | 書かない |
| 141 | `StartupInstall::new`。`--install` のパスはここで絶対パスになる（`install/startup.rs:89-105`） | 書かない |
| 143 | `readonly::engage` | 書かない |
| **144** | **`log_file::start()`**。中で `default_app_profile_dir()` を呼ぶ（`log_file.rs:112-155`） | **書く**: 利用者ごとの置き場の作成と初めの 1 回の写し（`layout()`）→ `logs\` の作成 → 溜めた記録 → 古いログの片付け |
| 145〜161 | スレッドの名簿・CPU の報告 | 書かない |
| 168 | `install::startup::resolve_boot` | 書く: `initial_install.nar`・`--install` の展開、ゴーストの写し |
| 176 | `write_failure::check_boot` | 書かない（作る物 0） |
| 185 | MCP の待受 | 書かない |
| 198 | `WinApp` を作る | 書かない |
| 265 | `boot_first_ghost`。起動中の印を書く（`:550`） | 書く |

- **見張りの場所は 143 と 144 の間**。`msix-app-identity` の設計は、同じ間に `check_user_root` を置き、見張りはその後ろに置くと書いている（同 `design.md:93,449,682`）。順は `engage` → `check_user_root` → 見張り → `log_file::start`。
- 見張りの前に出した記録は溜まっているので、2 つ目も `log_file::start()` を通ってから終われば、理由が同じログに残る（8.2・8.4）。待っている間（最大 10 秒）の記録はメモリにあるだけなので、その間に強制終了されると残らない。
- 読み取りだけの起動は溜めた記録を捨てる（`log_file.rs:129-132`）。5.5 の「調べなかった」の記録（8.1）は、標準出力とプロセスの中の履歴だけに出る。
- 2 つ目が `StartupInstall` を作った後に終わると、`Drop` が warn `startup_install_not_submitted`（`reason=boot_stopped`）を出す（`install/startup.rs:279-285`）。引き渡したのに「出さずに終わる」と残るので、引き渡しのために中身を取り出す口が要る。

### 2.2 終了の順と、見張りを放せる所
`main.rs:282-385` の順:

1. `app.run()` から戻る → `mcp::close`（285）→ `exit_wait::begin_close`（293・背景の仕事の門を閉じる）→ 降ろし中の席を待つ（295・上限 3 秒）
2. `shutdown_all_seats`（333・ゴーストごとの記憶の書き出し）
3. `settle_session_mark`（343・起動中の印と「最後に使ったもの」）
4. `closing.wait`（359・書いている最中のインストールと更新。1 と同じ出発点から 3 秒）
5. `ReactorDesk::stop`（362・上限 3 秒・記憶は書かない）
6. `tell_at_close`（369・**告知の画面**）
7. CPU の報告（最後の待ちの上限 2 秒）→ `_mcp` の `Drop`（上限 2 秒）→ 終わり

- 記憶の書き込みは 4 で終わる。**放す所は 4 の直後か 5 の直後**（6.6・6.7 を満たす）。4 の直後なら、次の起動を待たせる時間が最大 3 秒短い。
- 4 が時間切れになると（`exit_wait_timeout`）、書きかけのインストールのスレッドは、プロセスが終わるまで置き場へ書き続けうる。放した後に告知の画面が出ていると、次の areka と重なる。時間切れのときだけ放さない案がある（議題 9）。
- `down?`（375）の早い戻りより 6 の方が前なので、放す所を 1 か所に置けば足りる。
- 起動の途中の告知は 3 か所: 171（場面の告知）・177 と 273（`stop_boot`）・249（窓を開けない）。どれも画面の前に放す。`resolve_boot` の中の利用条件と警告の画面は、起動が続くので放さない。
- **見落としやすい結果**: 告知の画面の前に放すと、次の areka が立つ間、前の areka の MCP の待受はまだ開いている（`_mcp` は `main` の終わりで落ちる）。次の areka の MCP の番号は隣へずれる。
- OS のシャットダウンは窓の手続きの中で後始末まで済ませる（`session_end.rs`）。見張りは OS がプロセスを終わらせるときに空く。
- ミューテックスは取ったスレッドだけが放せる。上の所はどれも UI のスレッドなので足りる。

### 2.3 終了の始まりから印の始末まで

> 今の形: `quit_app`・`close_windows_for_restart` は `areka-runtime/src/app_exit.rs`、`FirstExit` は `areka-interface/src/exit.rs`。`sync_door` は `quit_app` からでなく `exit_wait::begin_close` から呼ぶ。中身は `design.md` が正本。

- 利用者が「終了」を選んでも、`run()` はまだ戻らない。別れの台詞が終わるのを待つ。上限は **30 秒**（`areka-kanade/src/msg.rs:719` の `close_talk_deadline`）。この間に取り消される道は 0 本（`schedule/close.rs` の冒頭）。
- その間 `FirstExit` は無く、`app_exit::quit_app`（`app_exit.rs:112-129`）で初めて置かれる。早い段の判定は `areka_session::seat_closing` の `is_closing`（公開）・`refusal_all`（crate の中だけ・`:533`）にある。
- SHIORI の側の上限は、要求 60 秒・unload 30 秒（`areka-shiori-client/src/process_host.rs:70`・`lifecycle.rs:28`）。`ondestroy-on-exit` は終了に往復を 1 つ足し、答えない SHIORI では最大 60 秒延びうると書いている（同 `design.md:508`）。

### 2.4 頼みを渡す先

| 用途 | 入口 | 起動の途中 | 終了の途中 |
|---|---|---|---|
| ゴーストを呼ぶ | `areka_session::ghost_call::request_ghost_call(world, caller, CallRequest)`（`ghost_call.rs:133`） | `World` と呼ぶ側の席が要る。席があれば受け、台詞の切れ目を待つ | 呼ぶ側が止まりかけなら `CallerUnavailable{closing}` |
| 呼ぶ側の席 | `orderless_target_seat`（`ghost_seats.rs:108`）。交代モードは表示中の席、ほかは最も先に起きた席 | 席が無ければ `None` | **止まりかけの席も返す** |
| もう動いているか | `seat_running`（`ghost_seats.rs:61`・フォルダ名だけで比べる） | 同上 | 同上 |
| `.nar` を入れる | `install::submit(world, InstallOrder)`（`install/mod.rs`） | `register` の後。窓への投げ込みと同じ道（`file_drop.rs:106`） | 門が閉じれば `Closing` |
| 起動の後に呼ぶ | `install::startup_call`（`raise_event: false`・`Automatic`） | 最初の刻みで 1 回 | — |
| 窓を手前に | `raise_seat_windows`（`reactor/icon_actions.rs:125`・席 1 つ） | 窓に HWND が無ければ何もしない | 窓が無ければ何もしない |

**窓を手前に出す作り**
- `BandOp::Raise` は、対象の窓を今の重なりの奥から順に `HWND_TOPMOST` へ上げ、元が帯の外だった窓を `HWND_NOTOPMOST` で戻す（`wintf/src/ecs/window/window_band.rs:184-209`）。`SWP_NOACTIVATE` 付きで、入力先を変えない。裏のプロセスが `HWND_TOP` では前へ出られないことへの手当てが、もう入っている（`:185` のコメント）。
- **席ごとに順に呼ぶと、ゴーストどうしの前後が起きた順に変わる**（2.2 に反する）。全部の席の窓を集め、`WindowBandQueue::push` を 1 回だけ呼べば並びが残る。名指しのゴーストは、その後にもう 1 回積む。
- 見えている窓だけを拾う `visible_windows` は `icon_actions.rs` の私有。席の列を受ける形にして共有する。今の関数は、窓が 0 枚のとき「トレイのクリックを無視した」と記録するので、記録は呼び手へ出す。

**ゴーストの指定の読み方**
- 起動の `--ghost` は `point_ghost`（`boot_config.rs:426-463`・私有）。名前は `resolve_switch_target` に `GhostSpec::Name` を渡し、特別な名前（`random`・`lastinstalled`・`sequential`）を**読まない**。`request_ghost_call` に `GhostSpec::Name` を渡すと特別な名前を**読む**（`ghost_call.rs:298-326`）。3.4 を満たすには、先に起動と同じ読み方でフォルダ名へ直し、`GhostSpec::Folder` で呼ぶ。`resolve_switch_target` は crate の中だけなので、`areka-session` に入口を足す。
- 絶対パスは、親が `ghost_stores()` のどれかと同じか（`same_root`）を見てからフォルダ名で引けば、利用者ごとの置き場へ写したゴーストも同じゴーストとして数えられる。
- もう動いている相手への `request_ghost_call` は、交代モードなら表示を切り替え（`DisplaySwitched`）、普通のモードなら warn `ghost_call_refused` を出して `RunningInOtherSeat` を返す。先に `seat_running` を見て分ければ、要らない warn が出ない。

**インストールの終わり**
- 起動の途中の道は `run_order` の答え `ends` を手元で受け、`sources_to_delete` と `decide_call_ghost` に渡す（`install/startup.rs:166,191-210`）。
- 窓口の道は `ends` を背景のスレッドで debug に出して捨て、窓口へは中身の無い `DeskAsk::OrderDone` だけを送る（`install/worker.rs:127-132`）。**`deletesource`・`callghost`・4.6 の「入れ終えてから」には、終わりの結果を運ぶ道を足す必要がある。**
- `InstallOrder` を組む本番の所は 4 か所、テストも含めると 20 か所ほど。欄を足すと全部に効く。
- 宛先の席は `seat: None` にすると `orderless_target_seat` が選ぶ（`install/order_seat.rs`）。

### 2.5 外からの頼みを UI へ渡す先例
- **MCP の受け口がそのまま型になる**。`main.rs:184` で `WinApp` より前に channel とスレッドを起こし、`mcp::install` で受け側を World へ置き、`Input` の段の `drain` が全件を取り出す。置く前に届いた頼みは溜まり、最初の刻みで扱う（`areka/src/mcp/mod.rs`）。終わりは `mcp::close` が受け側を外す。
- 別のスレッドからの送りは `wintf::ecs::world::WakingSender`（`tick_waker.rs:91`）を使えば、刻みを省いている間でも次の刻みが起きる。UI のスレッドは待たない。
- 違いは 1 つ。MCP は UI の答えを待って返すが、6.1 は起動の途中（UI がまだ回っていない）にも「受け取った」と答える。受け口のスレッドが自分で答えられるように、「受ける／終わる途中」の状態を UI と受け口で共有する。

### 2.6 `WM_COPYDATA` の先例は使えるか
- `areka-shiori-host-ipc` は、長さと種別の確かめ（`copydata_payload`）と、上限つきの送り（`SendMessageTimeoutW`）を持つ。冒頭に「下流と凍結共有する単一ソース」とあり、種別は SHIORI 用の 9 つだけ。**この crate に種別を足すのではなく、考え方（純粋な読み取り・上限・壊れた物は記録して捨てる）を写すのがよい。**
- SHIORI では、親が子を起こして窓の番号を受け取り、送り手のプロセスの番号も確かめる。この spec では互いに知らないプロセスなので、窓を名前で探す所と、送り手の確かめを新しく作ることになる。
- 同期送信は見張りのテスト `log-capture-kit/tests/sync_send_guard_test.rs` の許可表に行を足す必要がある。

### 2.7 束縛
- `windows` クレートは使っていない。`windows-core` 0.101 と `windows-bindgen` 0.103 で、crate ごとに `crates/tool-bindings/src/<名前>.txt` から `bindings.rs` を作る（`cargo run -p tool-bindings -- <名前>`）。機能の旗は無い。
- `CreateMutexW`・`ReleaseMutex`・`WaitForSingleObject`・`CreateNamedPipeW`・`ConnectNamedPipe`・`WaitNamedPipeW`・`GetNamedPipeServerProcessId`・`GetNamedPipeClientProcessId`・`ConvertStringSecurityDescriptorToSecurityDescriptorW`・`ConvertSidToStringSidW`・`GetTokenInformation`・`ProcessIdToSessionId`・`AllowSetForegroundWindow` ほかを、0.103 で束縛にできることを Linux で確かめた（作業用の別のフォルダで生成。コンパイルはしていない）。
- `WAIT_OBJECT_0`・`WAIT_ABANDONED` は `NTSTATUS`、`WAIT_TIMEOUT` は `i32`、`WaitForSingleObject` の戻り値は `DWORD` で出る。比べるときに型をそろえる。

### 2.8 テスト
- **同じ置き場で同時に 2 つ起こすテストは見つからない**。`RealRun` は置き場を必ず渡し、既定は走りごとに別（`real-run-kit/src/launch.rs:185,239`）。同じ置き場を続けて使うのは `window_link_real_run.rs:452,646` で、1 回目を `close()` で終えてから 2 回目を起こす。
- 置き場に普通のファイルを渡すテストは `smoke_boot_loop_exit.rs:314-318`。見張りの名前を作る所で止まらず、`check_boot` の失敗まで進めば今と同じ。
- `offline_dump_exe_test` は見張りより前に終わる。
- 中身が変わるテスト（10.1 で許された物）:
  - `cli/parse_tests.rs:431-449`・`:533-550`・`:633`（`bootunlock`・`standalone` を何もしない語とした表。`:633` は `ParseNote` の値だけなので `layered` などに替える）
  - `cli/mod_tests.rs:26,41`（`option_word_noop` が 1 件出ることを見る）
  - `cli/parse_readonly_tests.rs:73` は `options.boot` と `modules` だけを比べる。新しい値を `BootRequest` の外に置けば**直さずに通る**。
- `session_tests/readonly_body_tests.rs:92` は `engage` が `resolve_boot` より前であることを本文で固定する。間に見張りを足しても通る。同じ形で「`engage` → 見張り → `log_file::start`」を固定できる。
- 道具: `tools/perf/invoke-perf-run.ps1:709` は `AREKA_PROFILE_DIR` が無ければ実行ファイルの隣の置き場を使う。開発者が同じ実行ファイルの areka を開いたまま測ると、測りの areka が立たなくなる（今は 2 つ立って測れていた）。
- 実機のテスト 1 本は、`profile_dir` に同じフォルダを渡した `RealRun` 2 つで組める。2 つ目は MCP を待ち受けずに終わるので、終わりだけを待つ使い方（`smoke_boot_loop_exit.rs` の `run_to_exit`）に合わせる。

## 3. 要件ごとの不足

印: **有**＝今の部品で足りる／**不足**＝作る／**要調査**＝Windows で測る／**制約**＝今の作りに縛られる。

| 要件 | 印 | 中身 |
|---|---|---|
| 1.1〜1.3・1.6 | 不足 | 名前つきの物を包む部品。今は 0 |
| 1.4 | 不足 | 在るいちばん深い親を `std::fs::canonicalize`（中身は `GetFinalPathNameByHandleW`）で直し、残りを継ぎ、小文字にする。先例は `areka-update/src/paths.rs:22-30`・`catalog_roots.rs:399` |
| 1.5 | 不足 | `canonicalize` が失敗したら `std::path::absolute` の綴りで続ける。ファイルにも `canonicalize` は通る |
| 1.7・1.8 | 有 | 2.1 の場所に置けば満たす |
| 2.1〜2.3 | 不足（小） | 全部の席の窓を 1 回で積む関数。`BandOp::Raise` は有 |
| 2.4・2.5 | 有 | 早く戻るだけ。SHIORI は起きていない |
| 3.1・3.6・3.8 | 不足（小） | 位置の引数の絶対化は今は無い |
| 3.2・3.3 | 有＋不足 | `request_ghost_call` の前に読み方の入口を足す |
| 3.4・3.5・3.7 | 制約 | 2.4 の「ゴーストの指定の読み方」 |
| 4.1〜4.3・4.7・4.9 | 有 | `submit`。`bootghost` は `startup.rs` だけが読む（`install-package-type` の `design.md:608`） |
| 4.4〜4.6 | 不足 | 終わりの結果を運ぶ道。**4.5 と 4.6 は合わない**（下） |
| 5.1〜5.9 | 不足（小） | 語の働きと、組み合わせの純粋な判断 |
| 6.1 | 不足 | `WinApp` より前から答えるスレッド |
| 6.2 | 要件の補い | 「終了を始めている」の始まりを決める（下） |
| 6.3〜6.5 | 不足 | 「取れるか見る → 頼む → 少し待つ」のくり返し |
| 6.6・6.7 | 有 | 放す所は 2.2。7.1 の倒れ方も同じ取っ手で表せる |
| 6.8 | 不足（小） | 扱っていない頼みを終わりに記録する |
| 7.1・7.2 | 不足（小） | 記録して続ける |
| 7.3 | 不足・要調査 | 方式で難しさが変わる（4.2） |
| 7.4〜7.6 | 不足 | 長さの上限・版の番号・読む時間の上限 |
| 8・9 | 不足（小） | 記録と文書 |
| 10 | 不足 | 判断を World と Win32 から離せば決定論テストにできる |

### 3.1 今のコードと合わない要件
1. **4.5 と 4.6（`callghost` とゴーストの指定が一緒のとき）**: 今の決まりは、位置の引数・`--ghost`・`--random` のどれかがあれば **`callghost` を使わない**（`install/startup.rs:442-443`。`startup_tests.rs:242` と `startup_flow_tests.rs:133` が固定）。4.5 は「起動の途中と同じ決まり」、4.6 は「`callghost` のゴーストはその後に呼ぶ」なので、両方は満たせない。
   - 説明書は「位置の引数・`--ghost`・`--random` があればそれで起動し、起動した後で最後に入ったゴーストを呼ぶ」と読める（`dist/README.txt:79`）。**説明書とコードが今もう食い違っている**。4.6 は説明書の側の読み方。
2. **6.3 の 10 秒の根拠**: 「今の終了は、背景の 3 秒と WinUI の 3 秒の和より長くする」は、`run()` から戻った後だけの話である。その前に別れの台詞が最大 30 秒ある（2.3）。6.2 の「終了を始めている」に台詞の間を含めると、台詞が 10 秒を超えるゴーストでは、2 つ目が何も出さずに終了コード 1 で終わる。含めないと、終わりかけの 1 つ目が頼みを受け取って、扱わないまま消える（6.8）。どちらも要件 6 の目的（もう 1 度起こし直さなくてよい）に届かない。

### 3.2 書き足した方がよい所
1. **3.7 と、置き場の外のゴースト**: 位置の引数で置き場の外のゴーストを起こした 1 つ目へ、同じショートカットをもう 1 度使うと、相手は動いているのに「並びに無い」になる。動いている席のフォルダ（`ghost_dir`）との比べを、並びを引くより先に置けば 3.3 になる。
2. **先頭のゴーストが止まりかけのとき**: `orderless_target_seat` は止まりかけの席も返す。1 体だけを終わらせている間に頼みが来ると呼べない。止まりかけでない席から選ぶ決まりが要る。
3. **5.4 と 6.5**: `bootunlock` だけで頼みを引き渡すとき、1 つ目が答えなければ終わるのか、自分で立つのかが書かれていない。
4. **7.1 と「在るが開けない」**: 管理者として起こした 1 つ目の見張りを、ふつうの 2 つ目が開けないと `ERROR_ACCESS_DENIED` になりうる（未検証）。これを「仕組みを使えない」と読むと 2 つ立って記憶を書き合う。「1 つ目が居る」と読む方が目的に合う。
5. **4.3 と利用条件の画面**: 1 つ目は裏にいるので、利用条件の画面が隠れないかが問題になる。画面は `HWND_TOPMOST` と `SetForegroundWindow` を使う（`areka-session/src/alert.rs:500-531`）ので見えるはずだが、キーの入力先は取れないかもしれない。2 つ目が送る前に `AllowSetForegroundWindow(1 つ目の番号)` を呼ぶ手当てがある。2.2 の「入力先は変えない」は、画面の無い頼みだけの話だと分かる形にするとよい。
6. **見張りを持たない areka が残るとき**: `bootunlock,standalone` の B が居て 1 つ目の A が終わると、次の C は見張りを取って立ち、B と同じ記憶を書き合う。5.8 の warn は B の起動のときだけ出る。
7. **長すぎる頼みを送る側**: 7.4 は受ける側だけを書く。2 つ目が上限を超える頼みを組んだとき、送らずに 6.5 と同じに終わることを書くと閉じる。

## 4. 進め方の案

### 4.1 見張り

| 案 | 良い所 | 悪い所 |
|---|---|---|
| **A1. `Local\` のミューテックスを取って持つ** | 落ちれば OS が空ける（待っている側は `WAIT_ABANDONED` を受ける）。`WaitForSingleObject` で空くのを待てる。同じログオンの画面の中だけで効くので、「仮に決めたこと」10 と同じ範囲。ファイルを作らない | 置き場のパスから名前を作る（正規化とハッシュ）。綴りの違いを取りこぼすと 2 つ立つ |
| A2. 置き場の中の鍵ファイルを他者に開かせない形で開く | パスの正規化が要らない（同じ場所なら同じファイル）。別のログオンの画面や別の利用者にも効く | 置き場に鍵ファイルができる（1.7・8.4 に反する）。置き場がまだ無い・普通のファイルのときに作れない（1.5）。書けない媒体で失敗する。ネットワークの置き場での動きは未検証 |
| A3. 名前つきパイプの最初の 1 本を見張りに兼ねる（`FILE_FLAG_FIRST_PIPE_INSTANCE`） | 仕組みが 1 つで済む | 「口だけ開けない」（7.2）と「見張りを使えない」（7.1）を分けられない。空くのを待つ手段が、くり返し試すことだけになる。パイプの名前は PC 全体で 1 つなので、名前にログオンの画面の番号が要る |

- 名前の長さの上限は `MAX_PATH`。`\` は `Local\` の後には使えない（後半は知識だけ）。パスのハッシュを使う。`std` の `DefaultHasher` は版で変わりうるので、版の違う areka どうしで名前がずれる。式を固定した物を使う（例: 64 ビットの FNV-1a を手で書く。`areka-update/src/md5.rs` の CNG の MD5 は別の crate）。
- Microsoft の文書は、名前つきミューテックスは先に作られて起動を妨げられうるので、利用者のフォルダの鍵ファイルも使えると書く（A2 に当たる）。相手は同じ利用者のプログラムなので、A1 でも 7.1 と 6.5 の範囲で済む。

### 4.2 受け渡し

| 案 | 良い所 | 悪い所 |
|---|---|---|
| **B1. 名前つきパイプ＋専用のスレッド** | `WinApp` も窓も要らず、見張りを取った直後から答えられる（6.1）。1 本の接続で「頼み → 答え」が終わる。相手のプロセスの番号を取れる。遠くの PC からの接続を断る指定がある | **既定の権限は Everyone と匿名にも読み取りを許す**（文書で確かめた）ので、自分の利用者だけに絞る記述子を作る（7.3）。止まった相手への読み書きの上限に、非同期の入出力か、接続ごとの打ち切りが要る |
| B2. 受け口の窓（message-only）＋`WM_COPYDATA` | 先例がある。上限つきの送りがある。`Local\` と同じく、同じ画面の中だけに届く | 起動の途中は UI のスレッドが窓を回さないので、どのみち専用のスレッドと窓が要る。「同じ利用者か」は、送り手の番号からトークンを開いて自分で比べる。送り手の窓の番号は偽れる。`FindWindowExW` で相手を探す。同期送信の許可表に足す |
| B3. MCP の待受に道具を足す | 待受とスレッドがある | 番号が起動ごとに変わる。`--sstp-listen none` で無くなる。同じ PC のほかの利用者も届く（7.3 に反する）。起動の途中は待ち受けていない |

B1 の作り方は 2 つ:
- **束縛で直に書く**: 依存は増えない。`FILE_FLAG_OVERLAPPED` とイベントで上限を付ける `unsafe` が 100 行ほど増える見込み。`structure.md` の「`unsafe` を 1 か所に集める」に合わせ、OS の口を 1 ファイルに閉じる。
- **`tokio` の named pipe**: `areka-mcp` が `net`・`time` の機能で使っていて、`Cargo.lock` は増えない。上限と切断が短く書ける。ただし `rmcp`・`tokio`・`hyper` は `areka-mcp` の中に閉じる決まり（`crates/areka/Cargo.toml` のコメント）を広げることになる。権限の記述子は、どちらでも自分で作る。

権限の記述子の候補: `D:P(A;;GA;;;<自分の SID>)`。管理者の areka とふつうの areka の間は、整合性の段の規則で止まりうる（未検証）。`S:(ML;;NW;;;ME)` を足せば通る見込みだが、ふつうの権限のプログラムが管理者の areka に `.nar` を入れさせられるようになる。安全の側では通さない方がよい（議題 6）。

パイプの名前は PC 全体で 1 つなので、ログオンの画面の番号（`ProcessIdToSessionId`）を入れる。入れないと、同じ利用者の別の画面の areka とぶつかる。

### 4.3 部品の置き場

| 案 | 中身 | 良い所・悪い所 |
|---|---|---|
| 今のファイルを広げる | `main.rs`・`mcp/`・`install/startup.rs` に足す | 新しいファイルが少ない。`main.rs`（726 行）に判断が混ざり、決定論テストが書きにくい |
| 新しい crate | 見張りと受け渡しだけの crate | 境がはっきりする。crate の追加の手間（指示書・見張りのテスト・公開の設定）に対し中身が小さい |
| **混ぜる** | `areka-session` に見張り・頼みの型・待ちの判断・OS の口。`areka` に受けた頼みを今の入口へ渡す部分 | brief の「見張りは World も窓も知らない」に合う。`main.rs` に足すのは十数行。OS の口を trait にすれば、2 つのプロセスを起こさずに要件 1〜7 を試せる |

`areka-session` は `log_file`・`readonly`・`boot_config` を持ち、`install`・`cli` の型は `areka` にある。頼みの型は `areka-session` に置き、`cli` の値から詰め替える。

### 4.4 インストールの終わりを受け取る道

| 案 | 中身 | 良い所・悪い所 |
|---|---|---|
| **C1. 注文に「終わった後の用」を持たせる** | `InstallOrder` に消すかどうかと、終わりを受け取る番号を足す。背景のスレッドが `ends` で消し（`remove_downloaded` と同じ所）、`OrderDone` に結果を載せて窓口が次の段へ渡す | `sources_to_delete`・`decide_call_ghost` を使い回せる。`InstallOrder` を組む所を直す（`Default` を付けて減らせる） |
| C2. 出どころの語で分ける | `InstallOrigin` に「引き渡し」を足し、背景のスレッドと窓口が語で分かれる | 欄が増えない。「手続きは分岐しない」と書かれた語の役目が変わる |
| C3. 窓口が空くのを見て推し量る | `is_busy` が偽になったら終わったと見なす | 足す物が最小。ほかの入れ物が続くと終わりが分からず、どれが入ったかも分からない（4.4 を満たせない） |

`desk.rs` は 795 行で、1,000 行の目安まで余りが少ない。`install-package-type` もここと `worker.rs`・`startup.rs` を触る。引き渡しの段の進め役は新しいファイルに置く。

## 5. 2 つ目の流れ（A1＋B1 で組んだ例）
1. `engage` → （`check_user_root`）→ 起動オプションの組み合わせから「見張りを取る・取れなければ頼む・調べない」を決める（純粋）。
2. 見張りを 0 ミリ秒で試す。取れたら受け口のスレッドを起こして `log_file::start()` へ進む。
3. 取れず、頼むなら: パイプへつなぐ → 頼みを送る → 答えを読む。
   - 「受け取った」→ `log_file::start()` → 記録 → 終了コード 0
   - 「終わる途中」・つなげない・答えない → ミューテックスを短い上限で待つ → 空けば 2 の続き、空かなければ 3 をやり直す
   - 期限が来た → `log_file::start()` → error → 終了コード 1
4. 答えを読む前に切れたときは、1 つ目が受け取ったかが分からない。やり直すと、同じ頼みが 2 回届きうる。頼みに番号（プロセスの番号と時刻など）を付け、受け口が同じ番号を 1 回だけ積む。

待っている 2 つ目が 2 つ以上あるときは、1 つが見張りを取り、残りは次の回でその areka へ頼む。上のくり返しで足りる。

## 6. 先に main に載っている設計との重なり

| spec | 重なる所 | 合わせ方 |
|---|---|---|
| `msix-app-identity` | `main.rs` の 143〜144 の間、`StartupInstall`・`resolve_boot` の呼び出し | 見張りは `check_user_root` の後。`default_app_profile_dir()` の値をそのまま使う。並びを固定する `main_package_order_tests.rs` に見張りの行が入る形を先に見ておく。入れ先のゴーストの断り（`boot_extra_seat_with` の `BootFailed`）は、引き渡しの呼び出しにもそのまま効く |
| `ghost-uuid` | `cli/parse.rs` の値を読む 2 か所 | `reads_as_value` を通った後の値を渡す。1 つ目での探し方は `resolve_switch_target` の側に UUID が入るので、同じ関数を通せば自動で効く |
| `install-package-type` | `desk.rs`・`worker.rs`・`startup.rs` | `sources_to_delete` に出どころの引数が増え、`ArchiveEnd::Package` が増える。`--install` の束の消し方の条件は出どころごとに違うので、引き渡しの出どころがどちらに入るかを決める。`bootghost` は読まれない |
| `ondestroy-on-exit` | 終了の長さだけ | ファイルは重ならない。答えない SHIORI で終了が最大 60 秒延びる分、6.5 に当たりやすくなる |
| `tasktray-ghost-icon` | なし | `main.rs` と `raise_seat_windows` は変わらない |
| `zorder-property` | なし | 鎖の組の読み書きだけで、`BandOp::Raise` を変えない |

`msix-app-identity`・`ghost-uuid` のほか、**`install-package-type` とも同時に実装しない方がよい**（要件の「実装を始める条件」に無い）。

## 7. Windows で測ること

| 番号 | 仮の答え | 外れたら直す所 | 骨組みが変わるか |
|---|---|---|---|
| W1 | `Local\` のミューテックスは落ちたときも空き、次が取れる | 見張りの OS の口（A2 へ替える） | 変わらない（trait の裏） |
| W2 | `canonicalize` で、短い名前・ジャンクション・`subst` が同じ綴りになる | 名前を作る純粋な関数。ドライブの番号とファイルの番号で比べる形に替える | 変わらない |
| W3 | 自分の SID だけのパイプに、同じ利用者のふつうのプロセスが読み書きでつながる | 記述子の文字列 | 変わらない |
| W4 | 管理者とふつうの間は、見張りもパイプも `ERROR_ACCESS_DENIED` になる | 「在るが開けない」の扱いと、`ML` の行 | 変わらない |
| W5 | MSIX 版どうしは、同じ名前のミューテックスとパイプが見える | パイプの名前に `LOCAL\` を足す、など | 変わらない。見えなければ MSIX 版は 7.1 の動きになり、今と同じに 2 つ立つ |
| W6 | `BandOp::Raise` は、2 つ目を起こした後も、最大化したほかのアプリより手前へ出る | 窓を手前に出す関数。2 つ目が `AllowSetForegroundWindow` を呼ぶ | 変わらない |
| W7 | 呼ばれたゴーストの新しい窓は、ほかのアプリの窓の後ろに出ることがある | 窓が見えた刻みに、その席へもう 1 回 `Raise` を積む | 変わらない（段が 1 つ増える） |
| W8 | 利用条件の画面は見える位置に出る | 3.2 の 5 の手当て | 変わらない |
| W9 | 台詞の無い終了は、終了の指示から見張りが空くまで 1 秒を切る | 待つ上限の定数 | 変わらない |
| W10 | 起動の途中の 1 つ目が、`WinApp` より前から答えられる | 受け口のスレッドを起こす所 | **変わりうる**。窓の要らない B1 なら外れる見込みは小さい。B2 ならスレッドに窓と回し手が要る |

骨組みを左右するのは W10 と、方式の選び方（4.1・4.2）だけである。W1〜W4 は、名前つきの物を作る小さな例を 2 回起こせば、areka を直す前に測れる。

## 8. 設計で決めること（議題の候補）
1. `callghost` とゴーストの指定が一緒のとき: 今のコードどおり使わないか、説明書どおり呼ぶか（4.5・4.6）。説明書とコードの食い違いを、この spec で直すかも決める。
2. 「終了を始めている」の始まり: 別れの台詞の始まりか、`quit_app` か（6.2）。
3. 待つ上限: 一律 10 秒か、「終わる途中」と答えがある間だけ長く待つか（例: 台詞の上限 30 秒に後始末の分を足した 40 秒。答えが無いときは 10 秒のまま）（6.3・6.5）。
4. 見張りの方式: A1・A2・A3。
5. 受け渡しの方式: B1（束縛で直に・`tokio`）・B2。
6. 管理者とふつうの間: 通すか、通さず 6.5 で終わるか。「在るが開けない」を「1 つ目が居る」と読むか（7.1・7.3）。
7. インストールの終わりを受け取る道: C1・C2。
8. 置き場の外の動いているゴーストと、止まりかけの先頭のゴーストの扱い（3.3・3.5・3.7・3.2）。
9. 見張りを放す所: 背景の仕事を待った直後か、WinUI を止めた直後か。待ちが時間切れのときも放すか（6.6・6.7）。
10. `bootunlock` だけで引き渡せなかったとき: 終わるか、自分で立つか（5.4・6.5）。
11. 頼みの上限の長さと形: Windows のコマンドラインは 32,767 文字が上限（知識だけ）なので、頼みは普通は 100 KB ほどに収まる。相対パスを絶対に直すと増える。仮に 1 MiB。`areka-session` に JSON の依存は無いので、版の番号と長さを頭に置く手書きの形が候補。
12. 2 つ目が前面の権利を譲るか（`AllowSetForegroundWindow`）（3.2 の 5）。
13. 開いたままの areka と同じ置き場で測ると立たない `invoke-perf-run.ps1` に、断りを足すか、`--option bootunlock,standalone` を付けるか。

### 8.1 要件の精査（2026-12-23）での振り分け
- **要件で直した**: 1（`callghost` はゴーストの指定が一緒なら使わない。完了 `install-before-boot` の要件 4.5 が正本で、説明書の行を直す）・6 の後半（在るが開けない見張りは「1 つ目が居る」と数える）・8・3.2 の 5 と 7。3.2 の 6 は範囲外に書いた。
- **開発者が決めた**: 2（別れの台詞の始まりから）・3（「終わる途中」の答えがある間は 40 秒、無ければ 10 秒）・10（自分で立つ）。待っても駄目なときは告知の画面を出す。
- **設計で決める**: 4・5・6 の前半（管理者とふつうの間を通すか）・7・9・11・12・13。

## 9. 規模と危険度
- **規模: M〜L**（brief の 12〜17 タスクの上の方）。見張りと語の働きは小さい。受け口のスレッド・終わりの結果を運ぶ道・起動と終了の途中の状態が重い。
- **危険度: 中**。今ある入口に渡すだけの部分が多く、方式も広く使われている。ただし `main.rs` の起動と終了の両方を触り、Win32 の動きを 1 つも測っていない。

**設計へ持ち込むおすすめ**（決めではない）: A1 ＋ B1 ＋「混ぜる」＋ C1。A1 と B1 は要件 1.5・1.7・6.1・7.3 を、ほかの案より少ない手当てで満たす。

**調べ残し**: W1〜W10、`tokio` の named pipe で権限の記述子を渡す書き方、`install-package-type` が着地した後の `worker.rs` の形。

## 10. 参照した外の文書
Microsoft Learn は、この環境からは検索の抜き書きだけを読めた（本文は開けていない）。
- [Named Pipe Security and Access Rights](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights): 既定の権限は LocalSystem・管理者・作った人に全部、Everyone と匿名に読み取り。
- [CreateMutexW](https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-createmutexw): 名前の上限 `MAX_PATH`、`Local\`・`Global\`、`ERROR_ALREADY_EXISTS`、先に作られる危険と鍵ファイルの代わり。
- [Appendix A: SDDL for Mandatory Labels](https://learn.microsoft.com/en-us/previous-versions/dotnet/articles/bb625958(v=msdn.10)): `S:(ML;;NW;;;…)` の書き方。
- [SSP ヘルプ「起動オプション一覧」](https://ukatech.shillest.net/ukadoc-ssp/functions/option/): 要件の正典の表と同じ文であることを確かめた。`--install` の行にはさらに「任せる先のSSPがゴーストがインストールされていない旨の警告ダイアログ…が出ている状態でも対応できる」とある。areka は 6.7 で告知の前に見張りを放すので、2 つ目が自分で起動して入れる。`--ghost` は正典では複数を起こすが、areka は最初の 1 つだけを使う（3.1）。

## 11. 設計の段の調べと決めたこと（2026-12-23）

### 11.1 調べ方
- 種類: 今ある仕組みへの追加（light）に、Win32 のパイプとミューテックスの文書の確かめを足した。main `3558cab` のコードを読み、ビルドもテストもしていない。
- 使った手引き: `kiro-spec-design` の規則 4 つ、`japanese-writing`。

### 11.2 新しく分かったこと
| 分かったこと | 根拠 | 設計への効き方 |
|---|---|---|
| 呼ぶ側が定常に入る前に `OnGhostCalling` を頼むと、`NotSteady` で取りやめになる | `areka-kanade/src/schedule/talk_gap.rs:42-64`・`areka-session/src/ghost_call_progress.rs` の `step` | 起動の途中に届いた `--ghost` は、最初の定常到達を待ってから呼ぶ。`startup_call` は `raise_event: false` なので当たらない |
| `InstallOrder` を組むテストは 14 か所ある。欄を足すと全部を直す | `crates/areka/src` の検索 | C1 を替えた（11.3） |
| `InstallOrigin` は `Copy` で、全部の値で分ける `match` は無い。`install` の `DeskAsk` を全部の値で分けるテストも無い（`worker_tests.rs:352-359` は `_` を持つ） | 同上 | 値を足しても今のテストは通る |
| 席が降りると、その席あての待っている依頼は捨てられる | `install/seat_gone.rs` | 窓口が空いてから出す。札が消えたら `Lost` |
| MCP の待受は `spawn_actor("mcp")` で起き、`main` の終わりで落ちる | `areka-mcp/src/server.rs:72,115` | 見張りを放す前に畳む |
| 後始末の片付けは `exit_wait::register_gate` に登記でき、ふつうの終了と OS のセッションの終了の両方で呼ばれる | `exit_wait.rs`・`session_end.rs` | 6.8 の記録を 1 か所で済ませる |
| `alert::raise` は、`AREKA_APP_SMOKE_EXIT_MS` も自分で足して抑える | `alert.rs` の `raise` | 6.5 の画面に新しい判定は要らない |

外の文書（`MicrosoftDocs/sdk-api` の原稿で確かめた）:
- `DisconnectNamedPipe` は、相手が読んでいない中身を捨てる。だから、答えを書いた後に相手が閉じるのを待つ。
- `PeekNamedPipe` は、同期の取っ手だと別のスレッドの入出力に待たされうる。非同期の取っ手を使う。相手が閉じた後に失敗することは、文書に書かれていない（W11）。
- `FILE_FLAG_FIRST_PIPE_INSTANCE` の 2 つ目は `ERROR_ACCESS_DENIED`。だから、パイプを閉じてから見張りを放す。
- ミューテックスの名前は大文字と小文字を区別する。名前の材料を小文字にそろえる。
- 整合性の段: 印の無い物は中と同じに扱われる（[SDDL for Mandatory Labels](https://learn.microsoft.com/en-us/previous-versions/dotnet/articles/bb625958(v=msdn.10)) ほかの検索の抜き書き）。管理者が作ったパイプに高の印が自動で付くかは、抜き書きどうしで読みが割れたので、自分で `ML` の行を付ける（W4）。

### 11.3 方式の選び方
| 項目 | 決めたこと | 替えた・残した理由 |
|---|---|---|
| 4.1 見張り | A1 | おすすめのまま |
| 4.2 受け渡し | B1 を束縛で直に | `tokio` を MCP のスレッドに閉じる `tech.md` の決まりを守る |
| 4.3 置き場 | 混ぜる。World を知らない `boot_guard/` と、World を見る `boot_handoff` に分けた | `seat_closing` から切り替えを呼ぶには、World の側が `areka-session` に要る |
| 4.4 終わりの道 | **C1 の代わりに、`InstallOrigin::Handoff` に札を持たせる** | C1 は今あるテストを 14 か所直すので 10.1 に反する。運ぶ中身と流れは C1 と同じ。出どころで分かれる所は、今も `remove_downloaded` と消す判断に在る |
| 8 の 6 | 管理者の areka へは通さない | 4.2 の理由 |
| 8 の 9 | `closing.wait` の直後。時間切れなら放さない | 6.7 は書き終えたうえで放すことを求める |
| 8 の 11 | 1 MiB・頭 12 バイト・UTF-16 | JSON の依存を足さない。パスを失わない |
| 8 の 12 | NAR があるときだけ譲る | 窓を手前に出すだけなら要らない |
| 8 の 13 | `--option bootunlock,standalone` を付ける | 今の「2 つ立てて測れる」を保つ |

### 11.4 まとめ方の検討
- **まとめた物**: 「置き場が揃ったパス」（1.4 の名前・3.5 の比べ）は `settle` 1 つ。「全体の終わりが始まったか」（6.2・6.8）は `whole_app_ending` 1 つ。「見えたら手前に出す」（起動の直後・呼ばれたゴースト）は `RaiseWait` 1 つ。
- **作らずに使う物**: ゴーストの呼び出し・インストールの窓口・帯の指令・告知・後始末の片付け・起床の口。
- **やめた物**:
  - 頼みの後に「確定」を送る 3 往復目。相手がつながっているかを列に入れる直前に見れば、古い頼みは捨てられる。残る隙間は、見てから答えを書くまでの間だけ。
  - 受け口のスレッドを 2 本以上にすること。1 本の上限が 2 秒で、2 つ目は送り直す。
  - 列の長さの上限。送れるのは同じ利用者だけで、毎刻み空になる。
  - 門を通さない頼みだけを通す別の口。版の違う areka は 7.6 で終わる。

### 11.5 残した問い
design.md の「未決」の 3 つ（`--random` と `callghost`・待ちきれなかったときの見張り・続けて呼ぶ 2 件目）。
