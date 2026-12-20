# ギャップ分析: end-task-helper-tree

> 2026-12-19・基準は main `1bdfd4a89`（棚卸58 の後）。要件の草案（`requirements.md`・案 1 を仮定）と今のコードの差を調べた。決めはしない。分かれ道と材料を並べる。

## 1. 要約

- **run7 の閉じ方は、要件の言う「閉じる途中」に入っていない。** run7 の記録 `steady_close_pending` は、kanade が `Phase::Steady{talk: Some}` のまま `State::pending_close` に終了を控えた状態（`schedule/steady.rs` の `on_close_request`）。`OnClose` はまだ送っていない。要件の「閉鎖の受け付け」は「`OnClose`／`OnCloseAll` を送った時点」と定めるので、このままでは run7 の場合が要件 3.1（今までどおり故障）に落ちる。「閉じる途中」の定めに「終了を控えた間」を足すかどうかが最初の裁定になる。
- **故障の入口は 4 つとも `to_unloading_fault`（`schedule/mod.rs` 519 行目）を通る。** 呼び手は `ShioriDown` の腕（241 行目）・`on_shiori_reply`（657 行目）・`host_complete.rs` 125 行目・`translate.rs` 304 行目。run7 で先に効いたのは `on_shiori_reply` の腕（定常の刻みの `OnSecondChange` の NOTIFY が `Failed(Ipc)` で返った）で、`ShioriDown` の腕ではない。1 か所で「閉じる途中か」を見れば 4 つとも揃う、という brief の見立ては正しい。
- **今の `CloseSilent` へそのまま写すと、2 か所で振る舞いがずれる。** ⑴ `post_settle.rs` の `never_sends` は `Fault` だけを「もう送れない相」とみなすので、`CloseSilent` にすると控えの `OnHostComplete` を死んだ手伝いへ送ろうとする。⑵ `talk_record`／`actor_stop::stop_term` は `CloseSilent` のとき別れの台詞の台本を停止の知らせに載せる。内部の `TermCause`（`types.rs`・`pub(crate)`）に値を 1 つ足し、公開の `KanadeStopCause::CloseSilent` へ写す形なら `msg.rs` に触れずに両方を避けられる。
- **案は 3 つ（kanade で分ける・areka-session で分ける・両方）。** areka-session の側は「受け付けた席」を `SeatClosing` で既に知っており、run7 の「控えた間」も UI と kanade の間の順の揺れも自然に含む。kanade の側は要件 2（決まった終わり方を保つ）を純粋関数で固定でき、ログもその場で書ける。
- **調べが要る点**: タスクマネージャーが待たされたときに areka 本体まで終わらせるか（穴 ⑶）、殺された手伝いへの往復が `Ipc` と `Timeout` のどちらで返るか、要件 4.1 の「1 件の記録」に席と終了コードを載せられるか。

## 2. 今のコードの調べ

### 2.1 故障へ進む道（kanade・純粋な運行表）

| 入口 | 場所 | 渡る値 | 今の振る舞い |
|---|---|---|---|
| 死活報告 | `schedule/mod.rs` `route` の `Input::ShioriDown` 腕 | `ShioriDownKind::HelperExited`（理由の文に `Abnormal(1)` などの終了コード） | 相を見ずに `to_unloading_fault` |
| 呼び出しの失敗 | `schedule/mod.rs` `on_shiori_reply` | `ShioriOutcome::Failed(ShioriFailure)`（手伝いの死は `Ipc`） | `awaits_reply(phase)` が真なら `to_unloading_fault`。`Steady`・`ClosePending`・`ChangeClosePending` などが真 |
| `OnHostComplete` の失敗 | `schedule/host_complete.rs` `on_complete_reply` | 同上 | 相を問わず `to_unloading_fault` |
| 翻訳の輸送路の失敗 | `schedule/translate.rs` `on_done` | 同上 | 相を問わず `to_unloading_fault` |

- `to_unloading_fault` は `Phase::Unloading{cause: Fault}`＋`Action::ShioriUnload` を返す。今の相を見ない。`config` を受け取らないので、ゴースト名（`KanadeConfig::ghost_name`）を記録に載せるには引数を足すか、呼び手で記録を書く必要がある（`translate::on_done` も `config` を持たない）。
- SHIORI のエラー応答（`ShioriFailure::Shiori`／`Status`）は `actor.rs` の `round_trip_folding` が GET なら `NoContent`、NOTIFY なら `Notified` に写す。運行表には届かない（`msg.rs` の `from_failure` の注記どおり）。**閉じる途中に SHIORI がエラーを返すと、今は `OnClose` の 204 と同じ無言の閉鎖になる。** 要件 3.3 の「今までどおり SHIORI の故障として扱う」は今の振る舞いと合わない（§4 の議題 3）。
- 手伝いが生きたまま `Failed` になるのは `Timeout`（返事が上限まで来ない）と `Internal`（areka 側の規律違反）だけ。`Handshake` は接続の失敗で、起動の途中にしか起きない。

### 2.2 閉じる途中の相（kanade）

| 段 | kanade の状態 | 入る道 | run7 |
|---|---|---|---|
| 終了を控えた間（話の途中） | `Steady{talk: Some}`＋`pending_close: Some` | `steady.rs` `on_close_request`（記録 `steady_close_pending`） | **ここで手伝いが死んだ** |
| 終了を控えた間（起動の途中） | `Boot*`＋`pending_close: Some` | `boot.rs` `record_pending_close`（記録 `boot_pending_close`） | ― |
| 切り替えを取りやめて控えた間 | `ChangePending`／`Steady{Some}`＋`pending_close` | `change.rs` `yield_to_close` | ― |
| 終了の知らせの返事を待つ間 | `ClosePending{then}`（`then: Some` は `OnCloseAll`） | `close::begin_close` | ― |
| 別れの台詞を再生している間 | `CloseTalkWait{talk_id, deadline}` | `close.rs` `start_close_talk` | ― |
| 終わり方が決まった後 | `Unloading{cause}` → `Stopped` | `to_unloading_quit`・`close_silent`・`close_deadline_exceeded`・`force_quit`・`to_unloading_fault` | ― |

- run7 の順: `steady_close_pending` → 定常の刻みが `OnSecondChange` を NOTIFY で送る → shiori アクターが受け取った時点で `report_exit_once` が `helper_exited` を書いて `ShioriDown` を受信箱へ入れる → NOTIFY 自体が `Failed(Ipc)` → `on_shiori_reply` → `shiori_failed` → `Unloading{Fault}`。`ShioriDown` は受信箱に残ったまま、アクターは止まる。
- 別れの台詞の再生中（`CloseTalkWait`）は SHIORI を呼ばない。手伝いの死は shiori アクターの手空き（`IDLE_INTERVAL`＝500 ms）の死活確認で `ShioriDown` として届く。台詞の再生（sakura）自体は SHIORI を使わないので、届いても台詞は最後まで流せる。
- 終了を控えた間に手伝いが死んだまま話が終わると、`steady::on_talk_done` が `close::begin_close` で `OnClose` を死んだ手伝いへ送り、その失敗で故障へ進む。

### 2.3 終わり方が決まった後（穴 ⑴）

- `ShioriDown` の腕は相を見ないので、`Unloading{Quit|CloseSilent|DeadlineExceeded}` でも `Stopped` でも `Fault` で上書きし、`ShioriUnload` をもう 1 度出す。純粋関数の上では穴 ⑴ は実在する。
- ただし殻（`actor.rs` `drive`）は、`Unloading` へ入る一括の中で `ShioriUnload` を同期で往復させ、その返事で `Stopped`＋`StopSelf` まで進んでから受信箱へ戻る。`Unloading` が受信箱の次の知らせまで残ることは今の殻では無い。**本番の道で穴 ⑴ に当たることは今のところ無い。** 要件 2 は運行表の不変条件として固定する意味がある（殻の駆動が変わったときの備え）。
- 降ろしの往復（`ShioriUnload`）が死んだ手伝いで失敗した場合: shiori アクターは `unload_failed` を `error!` で書いて `Failed(Ipc)` を返し、kanade の `unloading_reply` は `unload_failed` を `error!` で書いて `Stopped` へ進む。原因（`cause`）は変えない。停止の知らせの原因は `drive` が step の直前の状態から控える（`stop_term`）ので、ここでも保たれる。**要件 2.2 は今のコードで既に成り立つ**（記録の段が `error!` である点は残る）。

### 2.4 areka-session の側

- `KanadeStopCause` は 5 値（`Quit`・`Forced`・`CloseSilent`・`DeadlineExceeded`・`Fault`）。`app_exit::fault_of`（告知と終了コード）・`session_mark::session_mark_verdict`（印）・`seat_closing::on_seat_stopped`（`StopHow`・名簿の `fall`）・`ghost_switch_notice.rs`（切り替えの相）が網羅の match で読む。kanade が公開の `CloseSilent` を返せば、この 4 か所は触らずに「終了コード 0・告知なし・印を消す・名簿は `end_in_all`」へ揃う。
- 「受け付けた席」は `seat_closing::accept` が `SeatClosing::closing` に積み、記録 `close_request_accepted` を書く（run7 の記録の 3 行目）。`is_closing(world, seat)` で引ける。これは kanade の `pending_close` と `ClosePending`／`CloseTalkWait` の両方を含む「閉じる途中」と一致する。
- 「すべて終了」では表示中の席と交代モードでないときの席にだけ `send`→`accept` が走る。交代モードの隠れている席は `close_hidden`、切り替えの途中や結線の無い席は `close_unwired` で、kanade の握手を経ない（要件 1.8 の範囲の書き方と合う）。
- 降ろしの結果（`ghost_seats_shutdown::SeatsDown::unclean`）は run7 で `seat_shut_down path="handshake"`（成功）だった。手伝いが死んでいても降ろしは成功し、印を残す理由は `ExitOrigin` の `Fault` だけだった。
- 記録: `ghost_quit::quit_without_reservation` が `ghost_quit`（席・ゴースト名・原因）を、`app_exit::quit_app` が `app_exit origin=KanadeStopped(...)` を書く。要件 4.5 の「アプリ全体の終わりの記録」は後者。

### 2.5 手伝いのプロセスの起こし方（案 2 の材料）

- `areka-shiori-client/src/process_host.rs` が `CREATE_NO_WINDOW` で直に起こす（親は areka.exe）。起こした直後に `job.rs` の `attach_kill_on_close_job` で `KILL_ON_JOB_CLOSE | SILENT_BREAKAWAY_OK` の Job Object へ入れる。Job は親が持つので、親が残る限り手伝いは Job では殺されない。run7 で手伝いが親より先に死んだのは Job のせいではなく、タスクマネージャーが手伝いを直に終わらせたため（`Abnormal(1)`＝`TerminateProcess(.., 1)` の形。`process_host.rs` の `ExitKind` の注記）。
- 手伝いを「アプリのプロセスの木」から外すには、親のプロセスの番号を areka 以外にする必要がある（中継のプロセスを挟んで先に終わらせる、`PROC_THREAD_ATTRIBUTE_PARENT_PROCESS` で別の親を指す、など）。どれも `std::process::Command` の外の起こし方で、`bindings.rs` と `crates/tool-bindings/src/areka-shiori-client.txt` に束縛を足す。Job Object との両立は可能（Job の所属は親子の関係と別）。ただし手伝いがタスクマネージャーで areka と別の行に出る。

### 2.6 テストの置き場

- 運行表の決定論テストは `schedule/` の兄弟ファイル。今の振る舞いを固定しているもの:
  - `schedule_tests.rs` `shiori_down_goes_to_unloading_fault`（`Steady{Some}`＋`ShioriDown` → `Fault`）
  - `talk_record_tests.rs` `shiori_down_after_the_farewell_stops_without_the_script`（`CloseTalkWait`＋`ShioriDown` → `Fault`・台本なし）。**案 1 では期待が変わる。**
  - `schedule_log_firing_tests.rs` `error_shiori_down_logs`、`steady_choice_timeout_tests.rs` `shiori_down_clears_choice_ledger`、`balloon_events_cleanup_tests.rs`、`post_settle_shutdown_tests.rs` `fault_unload_sends_nothing_and_warns_the_count_once`
- areka-session の判定は `app_exit_tests.rs`・`session_mark` のテスト・`seat_closing_stop_tests.rs`。
- 結合: `crates/areka-ghost/tests/ghost/spine_e2e_test_s3_helper_liveness_detected.rs`（定常で手伝いが死ぬ→`Fault`）。要件 3.1 の「今までどおり」を守る檻になる。
- 1 ファイル 1,000 行の目安（`structure.md`）: `schedule/mod.rs` は 779 行、`schedule_tests.rs` は 716 行。新しいテストは別の兄弟ファイルに置くほうが収まる。

## 3. 外の調べ（タスクマネージャーの「タスクの終了」）

- Raymond Chen の解説（[The Old New Thing, 2004-07-22](https://devblogs.microsoft.com/oldnewthing/20040722-00/?p=38373)）: 「タスクの終了」は、まず GUI のプログラムへ `WM_CLOSE`、コンソールのプログラムへ `CTRL_CLOSE_EVENT` を送って穏やかに閉じさせようとする。応じないときは `TerminateProcess` に進む（同記事と、詳細タブ・プロセスタブは初めから `TerminateProcess` だという回答）。待つ時間の長さは書かれていない。
- [Terminating a Process（Microsoft Learn）](https://learn.microsoft.com/en-ie/Windows/Win32/procthread/terminating-a-process): プロセスを終わらせても、その子のプロセスは終わらない。run7 で子（手伝い）が先に死んだのは OS の決まりではなく、タスクマネージャーが「アプリ」の行にまとめたプロセス（親と子）を自分で終わらせたため、と読むのが合う（窓を持つ親には `WM_CLOSE`、窓を持たない子には直に終了）。**このまとめ方の一次資料は見つからなかった。** run7 の実測（`WM_CLOSE` の約 190 ms 後に子が `Abnormal(1)`、親は自分の道で終了）が今ある唯一の証拠。
- [Destroying all child processes when the parent exits（2013-12-09）](https://devblogs.microsoft.com/oldnewthing/20131209-00/?p=2433): `KILL_ON_JOB_CLOSE` の Job は最後の取っ手が閉じたときに中のプロセスを全部終わらせる。areka の `job.rs` と同じ仕組みで、「タスクの終了」の振る舞いとは別物。
- **分からないこと（穴 ⑶）**: areka 本体が `WM_CLOSE` の後になかなか終わらないとき、タスクマネージャーが何秒で本体を `TerminateProcess` するか。案 2 で別れの台詞を流す時間を稼ぐなら、この上限が効く。案 1 でも、要件 1.4 で台詞を最後まで流す選択（§4 の議題 4）をするなら効く。実機で測るしかない。

## 4. 要件ごとの差

| 要件 | 今ある資産 | 差 | 種類 |
|---|---|---|---|
| 1.1 閉じる途中の死を無言の閉鎖に | `to_unloading_fault` の 1 か所・`TermCause::CloseSilent`・`KanadeStopCause::CloseSilent` | 「閉じる途中か」の判定が無い。run7 の「控えた間」が要件の定めの外 | Missing・Constraint |
| 1.2 待ち時間の満了を待たない | `to_unloading_*` は即 `ShioriUnload` | 差なし（写す先が即時の遷移） | ― |
| 1.3 台詞を頼み直さない | ― | 差なし。ただし「控えた間」で話が終わると `begin_close` が `OnClose` を送る道があるので、死を先に見て止める必要がある | Constraint |
| 1.4 再生中の台詞を待たずに止める | `CloseTalkWait` | 台詞は SHIORI 無しで最後まで流せる。止めるか流すかは選べる | 裁定 |
| 1.5 終了コード 0・告知なし・印を消す | session の 4 か所の網羅の match | 公開の `CloseSilent` が届けば差なし | ― |
| 1.6 次の起動を通常で | `boot_resolve`・印 | 1.5 が成り立てば差なし | ― |
| 1.7 終了コードの値に関わらず | `ShioriDown` の理由は文、`Failed(Ipc)` は終了コードを持たない | 判定は種類（`HelperExited`／`Ipc`）で行えば足りる。綴りで見ない | ― |
| 1.8 複数の席 | `request_close_all`・名簿 | 席ごとに kanade が `CloseSilent` を返せば `end_in_all` へ揃う | ― |
| 2.1・2.3 決まった後の知らせ | ― | `ShioriDown` の腕が相を見ない（純粋関数の上の穴 ⑴） | Missing |
| 2.2 後始末の失敗 | `unloading_reply` | 既に成り立つ | ― |
| 3.1 受け付けより前 | `spine_e2e_test_s3` | 差なし。穴 ⑵（UI が忙しく受け付けが遅れた場合）は、kanade で分けるか session で分けるかで救える範囲が変わる | 裁定 |
| 3.2 切り替えの相 | `ghost_switch_notice.rs` | `yield_to_close` で終了へ合流した後の相（`ChangePending`＋`pending_close` など）を「切り替え」と「閉じる途中」のどちらに数えるかが未定 | Unknown |
| 3.3 SHIORI のエラー応答 | `round_trip_folding` | 今はエラー応答は 204 と同じ（無言の閉鎖）。要件の「故障として扱う」と合わない。手伝いが生きたままの `Failed` は `Timeout` と `Internal` だけ | Constraint |
| 3.4 死なない終わり方は不変 | 既存のテスト群 | 差なし | ― |
| 4.1 1 件の記録 | `helper_exited`（shiori-actor・終了コードあり）・`ghost_quit`（session・席とゴースト名） | kanade は席を知らない。`to_unloading_fault` は `config`（ゴースト名）を受けない。`Failed(Ipc)` が先に来ると終了コードはその時点で分からない | Constraint |
| 4.2 保った記録 | ― | 新しい記録が要る | Missing |
| 4.3 `helper_exited` を残す | `report_exit_once` | 差なし | ― |
| 4.4 記録の無い決め方を作らない | 各腕の `error!`/`info!` | 新しい腕に記録を付ける | ― |
| 4.5 `app_exit` を無言の閉鎖の語で | `quit_app` の `origin=KanadeStopped(CloseSilent)` | 公開の `CloseSilent` が届けば差なし | ― |
| 5.1・5.2 決定論テスト | `schedule/` と session のテスト | 新しいテストを兄弟ファイルに | Missing |
| 5.3〜5.5 実機 | 排他テストの机 | run7 の手順の再走 | ― |

## 5. 実装の案

### 案 A: kanade で分ける（brief の案 1 の素直な形）

- 直す所: `schedule/mod.rs` の `to_unloading_fault`（または `ShioriDown` の腕と `on_shiori_reply` の腕）で「閉じる途中か」を見る。閉じる途中なら止まり方を変える。`ShioriDown` の腕は `Unloading`／`Stopped` のとき原因を変えずに記録だけ残す（穴 ⑴）。
- 止まり方の写し方は 2 通り:
  - **A1 今の `TermCause::CloseSilent` を使う**: 触るのは `mod.rs` だけ。ただし `post_settle::never_sends` が `CloseSilent` を「送れる相」とみなし、控えの `OnHostComplete` を死んだ手伝いへ送る（失敗の `error!` が並ぶ）。`talk_record` の台本の控えも止まる理由と食い違う。これらを避けるには `post_settle.rs`・`talk_record.rs` にも手を入れ、「本物の 204」と見分ける印が別に要る。
  - **A2 内部の `TermCause` に値を 1 つ足す**（例: 閉じる途中の手伝いの死）: `types.rs` に 1 値、`actor_stop::stop_cause_of` で公開の `KanadeStopCause::CloseSilent` へ写す、`post_settle::never_sends` と `stop_term` は `Fault` と同じ側に置く。`msg.rs` は触らない（同じウェーブの約束を守る）。網羅の match の箇所（`phase_label` は `Unloading{..}` なので不要）がコンパイルで漏れを止める。
- 「閉じる途中」の判定: `pending_close.is_some()` ∨ `ClosePending` ∨ `CloseTalkWait`（＋切り替えから合流した相をどう数えるか）。
- 良い点: 要件 2 を純粋関数で固定できる。分ける所と記録が 1 か所。session の側は無改変で揃う。
- 弱い点: 判定は kanade の受信箱の順に依る。UI が `close_request_accepted` を書いてから kanade が `CloseRequest` を読むまでの間に故障が先に処理されると救えない（穴 ⑵ の一部）。記録に席が載らない（kanade は席を知らない）。
- 触るファイル: `schedule/mod.rs`（779 行）・A2 なら `schedule/types.rs`・`actor_stop.rs`・`schedule/post_settle.rs`、テストの兄弟ファイル。

### 案 B: areka-session で分ける

- 直す所: `seat_closing::on_seat_stopped`（と `app_ending` の枝）で、席が `is_closing` かつ原因が `Fault{kind: Disconnected}` なら、`CloseSilent` として扱う（`StopHow`・名簿・`quit_app` の出所を書き換える）。
- 良い点: 「受け付けた席」の定めが UI の受け付け（`close_request_accepted`）と同じになり、run7 の「控えた間」も、kanade の受信箱の順の揺れも自然に含む。席とゴースト名を記録に載せられる。kanade を触らない。
- 弱い点: kanade は `Fault` のまま止まるので、kanade の記録（`shiori_failed`・`error!`）と session の扱いが食い違う。`Disconnected` は `Ipc` と `HelperExited` の両方で、手伝いの死と見なせるが、kanade の中の情報（今どの段か・`Timeout` か）は失われる。要件 2（穴 ⑴）は kanade の中の話なので、これだけでは閉じない。`seat_closing.rs`（612 行）と `ghost_quit.rs` に触れる。同じウェーブの他の spec と areka-session のファイルが重なるかは未確認。

### 案 C: 両方（kanade で分け、session は受け付けの順の揺れだけを拾う）

- kanade は案 A2 で分け、穴 ⑴ も閉じる。session は、kanade が `Fault{Disconnected}` で止まったが席は既に `is_closing` だった場合（受信箱の順の揺れ）だけを拾い直す。
- 良い点: 両方の弱い点を埋める。弱い点: 分ける所が 2 か所になり、どちらで分けたかを記録で見分ける必要がある。規模が増える。

### 案 2（brief）: 手伝いを木の外に置く

- §2.5 のとおり、起こし方を `std::process::Command` の外へ出し、束縛を足す。タスクマネージャーのまとめ方の一次資料が無く、穴 ⑶（本体を何秒で終わらせるか）も分からない。要件の草案では範囲の外。案 1 と組み合わせない限り、手伝いが別の道で死んだときの故障の扱いは残る。

### 案 3（brief）: 記録だけ足す

- 振る舞いを変えないので、要件 1 を満たさない。比べるための参考として残す。

## 6. 規模と危うさ

- 規模: **S〜M**（案 A2 で 5〜7 タスク、案 C で 7〜9 タスク）。今の型と網羅の match の上に載る。依存のクレートは足さない。
- 危うさ: **低〜中**。運行表の変更は決定論テストで固められる。中にしている理由は 2 つで、実機の順（UI の受け付け・kanade の受信箱・shiori アクターの死活確認の 500 ms の手空き・タスクマネージャーの終わらせ方）が決定論テストに写らないこと、穴 ⑶ が分からないこと。

## 7. 設計の段へ渡すもの

### 要件の議論で決めること（答えで作業が変わるもの）

1. **「閉じる途中」に終了を控えた間を含めるか**（run7 はここ）。含めないと run7 が直らない。含める場合、起動の途中に控えた終了（`boot_pending_close`）も含めるか。
2. **どこで分けるか**（案 A＝kanade／案 B＝session／案 C＝両方）。穴 ⑵ のうち「UI は受け付けたが kanade はまだ `CloseRequest` を読んでいない」場合を救うかで決まる。
3. **要件 3.3 の書き直し**: SHIORI のエラー応答は今は 204 と同じ無言の閉鎖で、故障にならない。「手伝いが生きたまま故障に倒れる」のは `Timeout` と `Internal` だけ。`Timeout`（手伝いが生きていて返事が来ない場合と、殺された直後に返事が来ない場合の両方）を手伝いの死に数えるか。
4. **別れの台詞の再生中に死を知ったとき、台詞を止めるか流しきるか**（要件 1.4）。台詞の再生は SHIORI を使わないので、流しきって `Quit` の終わりにもできる。ただし長い台詞ではタスクマネージャーが本体を終わらせる上限（穴 ⑶）に当たる見込みがある。
5. **止まり方の語彙**: 内部の `TermCause` に値を 1 つ足すこと（`types.rs`・`pub(crate)`）を「語彙を増やさない」の約束の内と見るか。今の `CloseSilent` をそのまま使うと、控えの `OnHostComplete` を死んだ手伝いへ送る・台本の控えが食い違う、の 2 点を別の手で塞ぐ必要がある。
6. **切り替えから終了へ合流した後の相**（`yield_to_close` の後の `ChangePending`＋`pending_close` など）を「切り替えの相（要件 3.2）」と「閉じる途中」のどちらに数えるか。
7. **要件 4.1 の「1 件の記録」**: kanade は席を知らず、`Failed(Ipc)` が先に来ると終了コードも分からない。終了コードは今ある `helper_exited`（shiori-actor）、席は `ghost_quit`（session）に任せ、kanade の記録はゴースト名・段・失敗の種類にとどめる形でよいか。
8. **控えた間に話が終わった後**: 死を先に知っていれば `OnClose` を送らずに止める。死を知らないまま `OnClose` を送って `Failed` になった場合も同じ止まり方にするか（議題 1 を含めるなら自然にそうなる）。

### 設計の段で決めること（要件の議論から回したもの）

- 分ける場所: 案 A（kanade）・案 B（areka-session）・案 C（両方）。要件の「閉じる途中」を UI の受け付けから数えるなら、受信箱の順の揺れをどこで拾うかもここで決める。
- 止まり方の写し方: A1（今の `TermCause::CloseSilent`）か A2（内部の `TermCause` に 1 値を足し、公開の `CloseSilent` へ写す）か。どちらでも `msg.rs` は触らない。
- 死んだ手伝いへ控えの `OnHostComplete` を送らないこと、停止の知らせに別れの台詞の台本を載せないこと（A1 の 2 つのずれの塞ぎ方）。
- 「手伝いのプロセスが終わっていること」を、失敗の種類（`Ipc`・`Timeout`）でなくプロセスの生死でどう確かめるか。

### 調べ（Research Needed）

- タスクマネージャーが `WM_CLOSE` の後に本体を `TerminateProcess` するまでの時間（穴 ⑶）。議題 4 と案 2 に効く。実機で測る。
- 殺された手伝いへの往復が `Ipc` で返るか、`SendMessageTimeout` の上限まで待って `Timeout` で返るか（`areka-shiori-client/src/client.rs`・`parent_window.rs`）。run7 は `Disconnected`（`Ipc` か `HelperExited`）だった。議題 3 に効く。
- タスクマネージャーが「アプリ」の行にまとめるプロセスの決め方（親のプロセスの番号か）。案 2 を採るときだけ要る。
- 同じウェーブの spec と `crates/areka-session/src/seat_closing.rs`・`ghost_quit.rs` が重なるか（案 B・C のときだけ）。

## 8. 設計の段の調べと決め（2026-12-19）

> 進め方は kiro-spec-design の軽い調べ（既存の仕組みの拡張）。使ったスキルは kiro-spec-design の規則（design-principles・design-discovery-light・design-synthesis・design-review-gate）と japanese-writing（文書の書き方）。外の調べは要件の段の §3 で足りたので足していない。

### 8.1 調べたこと

- **死活の観測の流れ**: shiori のアクター（`shiori/real.rs` の `run_shiori_loop`）は、メッセージを受けるたびと手空き 500 ms ごとに `backend.status()`（`HelperLifecycle::status`・sticky）を見て、初めて `Exited` を見たら `helper_exited` を記録し、`ShioriDown` を down-relay 経由で kanade の受信箱へ送る。往復の失敗の返事は kanade の殻（`actor.rs` の `drive_translating`）が同じ処理の中で運行表へ入れ直すので、受信箱の `ShioriDown` はその後で読まれる。失敗の時点で運行表が手伝いの生死を知る道は、今は無い。
- **失敗の種類は生死を表さない**: 手伝いへの往復は `SendMessageTimeout(SMTO_ABORTIFHUNG)`。手伝いが殺されたとき、失敗は `Timeout` にも `Ipc`（`SendFailed`）にもなり得る（`areka-shiori-client/src/client.rs` の振り分け）。`Ipc` は kanade の中の通路の切断（`shiori channel disconnected`）でも作られる。要件 1.7 のとおり、種類でなくプロセスの終わりで決める必要がある。
- **共有の置き場**: `ShioriProbe`（`shiori/probe.rs`）は shiori のアクターと外が共有する `Arc` の置き場で、`GhostRuntime::shiori_probe()` から areka-session も読める。`spawn_shiori_actor` の戻り値の形を変えずに旗を足せる。
- **プロセスの終わりの待ち**: `HelperHandle::wait_for_exit`（`process_host.rs`・`pub(crate)`）が `WaitForSingleObject` 1 回で上限まで待てる。`HelperLifecycle` に上限つきの問い合わせを足せば、失敗の直後に「窓は壊れたがプロセスはまだ終わり切っていない」間を待てる。
- **自分で手伝いを終わらせる道**: 後始末の上限の見張り（`GhostRuntime::shutdown_within`）は、上限で手伝いを終わらせる（`ShioriUnblock`）。閉じる途中にこれが起きた場合も、プロセスが終わったので閉鎖に数える。
- **areka-session の入口**: 席の止まりは `ghost_quit::run_ghost_quit_phase` から、切り替えの予約があれば `ghost_switch::on_ghost_stopped`、無ければ `seat_closing::on_seat_stopped` へ渡る。切り替えの止まりの閉じる道（`drop_switch_for_close`・`stop_closing_target`・受理されなかった切り替え）も最後に `on_seat_stopped` を呼ぶ。止まりかけの席（`SeatClosing::closing`）は `on_seat_stopped` の中の `release` で消える。
- **同じウェーブとの重なり**: C44 の 6 本の触るファイル（`roadmap.md` のウェーブ編成）と比べた。areka-session で触る `seat_closing.rs` と新しい `seat_closing_helper_exit.rs` は、どの spec の一覧にも無い（`window-timed-directives` は決めしだいで `ghost_session_scope_scale.rs` だけ）。新しいファイルは `seat_closing.rs` から `#[path]` で宣言し、`lib.rs` を触らない。`actor.rs` は `mouse-hover-event` が `KanadeMsg` に値を足すと受信の `match` に 1 行入り得るが、こちらの変更は `spawn_kanade_translating` の引数と `drive_translating` の入れ直しの所で、行は離れている。`msg.rs` は触らない。areka-shiori-client の `lifecycle.rs` と areka-ghost の `runtime.rs` はどの spec の一覧にも無い。

### 8.2 決めたこと

#### 決め: 分ける場所は kanade（主）と areka-session（受信箱の順の揺れだけ）
- **背景**: 要件は「閉じる途中」を UI の受け付け（`close_request_accepted`）から数える。kanade は終了の要求を読むまで閉じる途中を知らない。要件の議論で、記録は kanade の側に 1 件（ゴースト名・段・失敗の種類・閉鎖として扱ったこと）と決まった。
- **比べた案**: ⑴ kanade だけ（UI の受け付けを共有の旗で kanade へ見せる）。旗の書き手が areka-input の `MouseWiring::send_close_request` になり、`mouse-hover-event` と areka-input を分け合う。2 つの旗の立った順も分からない。⑵ areka-session だけ。kanade の記録に段が載らず、運行表の不変条件（要件 2）も閉じない。⑶ 両方。
- **採った案**: ⑶。kanade は自分の知る閉じる途中（`pending_close`・`ClosePending`・`CloseTalkWait`）で決めて記録する（run7 を含む大半）。areka-session は「受け付けた後・kanade の未読の間」の死だけを `on_seat_stopped` の先頭で写し直し、同じ event 名で記録する。
- **引き換え**: 決める所が 2 つになる。areka-session の側は、公開の `Fault` だけを写し直すので、kanade が決めた閉鎖と二重にならない。

#### 決め: 手伝いの生死は `ShioriProbe` の旗で運び、殻が失敗の入れ直しの直前だけ写す
- **背景**: 失敗の返事の時点で運行表が生死を知る必要がある（要件 1.7・3.4）。`msg.rs` の `ShioriOutcome`・`ShioriFailure`・`KanadeConfig` は触れない。
- **採った案**: shiori のアクターが `Exited` を初めて見たら旗を立ててから `ShioriDown` を送る。失敗の往復では、返事の前に `status_within(HELPER_EXIT_GRACE)` で終わりを待って確かめる。kanade の殻は、失敗の返事（`ShioriReply{Failed}`・`TranslateDone(Err)`）を入れ直す直前にだけ旗を `State::helper_gone` へ写す（`sync_online` と同じ作法で運行表は純粋のまま）。`spawn_kanade_translating` に `liveness: ShioriProbe` を足す。
- **メッセージの初めに写さない訳**: 受け付けより先に観測された死は、`ShioriDown` が受信箱で終了の要求より先に読まれて故障になる（要件 3.1）。初めに写すと、まだ読まれていない `ShioriDown` より先に死を知り、後から読む終了の要求の後で閉鎖に数えてしまう。
- **areka-session の 3.1**: `accept` の時点で旗を控え、受け付けの時点で観測済みだった席は写し直さない。

#### 決め: 内部の止まり方に 1 値（`TermCause::HelperExitedWhileClosing`）を足し、公開の `CloseSilent` へ写す（ギャップ分析の A2）
- **背景**: 今の `TermCause::CloseSilent` をそのまま使うと、`post_settle::never_sends` が死んだ手伝いへ控えの `OnHostComplete` を送り、`stop_term` が別れの台詞の台本を停止の知らせに載せる。
- **採った案**: 内部の値を 1 つ足す（`pub(crate)`・`types.rs`）。`stop_cause_of` で `CloseSilent` へ写し、`never_sends` と `stop_term` では `Fault` と同じ側に置く。公開の語彙は増えない。wildcard の無い `match` がコンパイルで漏れを止める。

#### 決め: 判定は `to_unloading_fault` の 1 か所に置き、決まった後の保持も同じ所で行う
- 入口 4 つは触らない（`translate::on_done` と `host_complete::on_complete_reply` は `config` を渡すだけ）。判定（保つ・閉鎖・故障）と記録は新しい `schedule/helper_exit.rs` に置く。決まった後は状態を変えず行動も返さない（`ShioriUnload` を 2 度出さない）。

### 8.3 まとめ方の見直し（design-synthesis）

- **一般化**: 4 つの入口の「故障へ進む」は同じ問題の変形なので、1 つの判定（保つ・閉鎖・故障の 3 値）にまとめた。段ごとの特別な扱いは作らない。
- **作るか使うか**: 生死の確かめは、今ある `HelperLifecycle` の sticky の死活と `WaitForSingleObject` の待ちを使う。新しい監視のスレッドは作らない。共有の置き場も今の `ShioriProbe` を使う。
- **削ったもの**: 終了の要求を受けた時点で死が分かっていたら故障へ進める腕は作らない（殻がメッセージの初めに写さないので要らない）。areka-session の写し直しの対象は公開の `Fault` だけにし、切り替えの止まりの道には足さない（どれも最後に `on_seat_stopped` を通る）。実際の手伝いで殺す結合テストは足さない（順の揺れは決定論テストと実機で確かめる）。

### 8.4 残る危うさ

- 失敗の直後の待ち（仮に 100 ms）を超えてプロセスの終わりが観測されると、閉じる途中でも故障になる。実機の記録の順で確かめる。
- 受け付けの前に観測された死でも、down-relay を経た `ShioriDown` が受信箱で終了の要求より後に届くと閉鎖に数える（間はスレッドの切り替え 1 回分）。
- 「受け付けより先に消えた」は観測の時点で決める。観測は最大 500 ms 遅れる（手空きの確かめ）。
- タスクマネージャーが本体を終わらせるまでの時間（穴 ⑶）は分かっていない。実機の確かめで閉じてから終わるまでの時間を報告する。

## 9. 設計の議論の決め（2026-12-19）

- 設計の検証は GO。重大な問題 3 件のうち 2 件（待ちを SHIORI のエラー応答にかけない・拾い直しを `ghost_quit::run_ghost_quit_phase` へ移す）は自明な直しとして design.md に入れた。残り 1 件（要件 3.1 の文と観測の時点のずれ）は、要件 3.1 を観測の時点の文に直して閉じた。理由は、OS から確かに取れるのは観測の時点だけで、決定論テストもそれで固められ、ずれは利用者に有利な側（落ちた扱いにしない）に倒れるから。
- ほかの決め（待ちの上限 100 ms・拾い直しの記録は areka-session・入口の error の記録を残す・端の 2 つを閉鎖に数える）は design.md の「決めたこと」の節。
