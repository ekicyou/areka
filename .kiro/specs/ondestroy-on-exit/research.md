# ギャップ分析: ondestroy-on-exit

- 調べた日: 2026-12-23（`90a8234`。元の `main` は `23fc674`）
- 入力: `requirements.md`（8 要件・未決 7）、`brief.md`、steering（product / tech / structure。roadmap は該当行だけ）
- 方法: コードを読み、areka-kanade だけは写しに仮の変更を入れてテストを走らせた（2.4 節）。リポジトリのソースは変えていない。要件はまだ承認されていない。
- パスの省略: `kanade/`＝`crates/areka-kanade/src/`、`session/`＝`crates/areka-session/src/`

## 1. 要約

- **送る仕組みは揃っている**。kanade は 1 つの一括に「NOTIFY → 降ろす」を並べて順に実行でき、強制の終了が今そうしている。`OnDestroy` は許可の表にも載っている。
- **降ろす指示を作る所は 8 か所**で、送るのは 7 か所、送らないのは故障の 1 か所。送る 7 か所のうち `kanade/schedule/change.rs:203` だけは、`\![reload,shiori]` のときに送らない分かれ目が要る。kanade は今、これを `\![reload,ghost]` と見分けられない。
- **要件のうち 3 つは今のコードで満たせず、足す働きが要る**。NOTIFY へのエラー応答は読まずに捨てている（6.1）。降ろす前の NOTIFY の失敗は記録に残らない（6.2）。3 秒の打ち切りの記録は `OnDestroy` を「前から待っていた往復」と書く（5.5）。
- **既存のテストは多く変わる**。areka-kanade で 47 本の期待値が変わることを実際に走らせて確かめた。ほかのクレートは、足場の偽の SHIORI が台本に無い NOTIFY で panic するため、足場に既定の答えを足さないと広い範囲で落ちる。
- **3 秒の上限に新しい心配がある**。`OnDestroy` が上限を使い切ると、今は間に合っている unload が走らない。unload で書き出すゴーストが記憶を失いうる（5 章）。

## 2. 今の姿

### 2.1 SHIORI を降ろす指示を作る所（全部）

本番のコードで `Action::ShioriUnload` を作るのは次の 8 か所だけである。

| # | 場所 | 関数 | 降ろす原因（`TermCause`） | 要件の経路 | 終了の `OnDestroy` |
|---|---|---|---|---|---|
| 1 | `kanade/schedule/close.rs:76` | `on_close_pending`（204） | `CloseSilent` | 1・3・4 | 送る |
| 2 | `kanade/schedule/close.rs:180` | `on_close_talk_wait`（上限を超えた） | `DeadlineExceeded` | 1・3・4 | 送る |
| 3 | `kanade/schedule/change.rs:203` | `begin_change`（`raise_event` が偽） | `CloseSilent` | 6・7・**8** | 8 のときだけ送らない |
| 4 | `kanade/schedule/change.rs:277` | `on_reply_wait`（切り替えの `OnClose` が 204） | `CloseSilent` | 6 | 送る |
| 5 | `kanade/schedule/change.rs:333` | `on_talk_wait`（上限を超えた） | `DeadlineExceeded` | 6 | 送る |
| 6 | `kanade/schedule/mod.rs:526` | `force_quit` | `Forced` | 4（隠れた席）・5・9 | 送る |
| 7 | `kanade/schedule/mod.rs:542` | `to_unloading_quit` | `Quit` | 1〜4・6 | 送る |
| 8 | `kanade/schedule/mod.rs:566` | `to_unloading_fault` | `Fault`・`HelperExitedWhileClosing` | 10 | 送らない |

- #7 を呼ぶのは、台本の `\-` と、`\-` を予約した台本の中断（`change.rs:173` の `quit_dropping_pending`）、別れの台詞の終わり（`close.rs` の `on_close_talk_wait`）、送り出しの台詞の終わり（`change.rs` の `on_talk_wait`）。
- 指示を実行するのは `kanade/actor.rs:587` の 1 か所で、`ShioriMsg::Unload` を送るのは `kanade/actor.rs:865` の 1 か所。
- 強制の終了を送るのは `crates/areka-ghost/src/runtime.rs:357`（`GhostRuntime::shutdown`）の 1 か所。kanade が先に止まっていれば送れずに終わるので、握手で降りたゴーストに 2 回目は届かない（要件 1.6・2.5）。
- `KanadeMsg::Close` での停止は unload をしない（`kanade/actor.rs:146`）。本番の `GhostRuntime::shutdown` は使わない。

### 2.2 NOTIFY の返事と `Unloading` の相

次の 3 つから、**NOTIFY と unload は同じ一括に入れる必要がある**。

1. `Unloading` の間に届いた返事は、中身を見ずに「降ろし終えた」と扱い、`Stopped` へ進む（`kanade/schedule/mod.rs:659` の分岐と `unloading_reply`）。NOTIFY だけを先に送ってその返事を入れ直すと、unload をしないまま止まる。
2. 殻は一括の行動を先頭から全部実行し、**最後の往復の返事だけ**を入れ直す（`kanade/actor.rs` の `execute_batch`。`last_reply` を往復のたびに上書きする）。`[OnDestroy, unload]` なら、`OnDestroy` の返事は状態機械に届かず、成否によらず unload へ進む。要件 1.7・1.8・6.3 と 6.2 の「続ける」はこれで満たす。
3. 一括の実行中、kanade は受信箱を読まない。間にほかのイベントは入らず、画面の更新を待つこともない（要件 1.7・8.4）。

ほかの規則との噛み合わせ:

- 待っている `OnHostComplete` は、一括の最初の往復の前に差し込まれる（`kanade/schedule/post_settle.rs` の `settle_shutdown`）。並びは `[OnHostComplete…, (OnCloseAll, OnClose,) OnDestroy, unload]` になり、要件 1.7 と合う。
- 補助プロセスが `OnDestroy` の間に終わると、shiori のアクターは旗を立てて `ShioriDown` を送る。kanade は受信箱を読む前に unload へ進む。unload は「終わっていた」として成功を返し（`crates/areka-shiori-client/src/lifecycle.rs:141`）、原因は変わらない。席の側の写し直し（`session/seat_closing_helper_exit.rs` の `treats_as_close`）は `Fault` だけを見るので影響しない（要件 6.3）。
- NOTIFY の返事の台本は捨てられ、`Notified` になる（`kanade/shiori/real.rs` の `handle_call`）。2.x の相手にも、ほかの NOTIFY と同じ符号化を通る（`crates/areka-shiori-client/src/client.rs` の `encode_for`）。要件 1.8・1.9 に足す働きは無い。

### 2.3 `\![reload,shiori]` の今の流れ

1. `session/reload.rs:448` の `start_shiori` が、`AwaitTalkGap` に `OnDestroy`（Reference0＝`reload`）を載せて送る。
2. kanade が NOTIFY を送り、切れ目に達したら `Reached` を返す（`kanade/schedule/talk_gap.rs`）。
3. `poll_destroy`（`reload.rs:193`）が次のフレーム以降に読み、`start_switch` → `accept_switch` → `ChangeGhost(raise_event: false)` を送る（`session/ghost_switch_entry.rs:314`）。
4. kanade が `begin_change` で降ろす（2.1 の #3）。

手順 3 で送る `ChangeRequest` は `\![reload,ghost]` と同じ形で、`target.dir`・`raise_event`・`origin` のどれも区別に使えない。印 `ReloadInFlight` は `poll_destroy` が先に取り出し、`accept_switch` が戻った後に置き直すので、`accept_switch` の中で `wants_runtime_only` を読んでも偽になる。

`OnDestroy(reload)` を送った後に降ろさない分かれ道は 4 つある。`TalkGap::Left`（終了か切り替えが割り込んだ）、kanade の停止、`accept_switch` の拒否（`not_accepted`）、kanade の拒否（`change_rejected_phase`）。どれも、kanade に「読み直しをやめた」と知らせる線は無い。

### 2.4 実際に走らせて確かめたこと

Windows が無いので、写しの上で areka-shiori-client の OS 依存の部分と時計を仮の実装に替え、areka-kanade のテストを Linux で走らせた。

| 走らせた形 | 単体（979 本） | 結合（80 本。実の窓を使う 4 本は除外） |
|---|---|---|
| 変更なし | 全部成功 | 全部成功 |
| 案 A2（送る 7 か所が 1 つの関数を呼ぶ） | 40 本が失敗 | 7 本が失敗 |
| 案 A3（`step` の出口で差し込む） | 同じ 40 本 | 同じ 7 本 |

どちらの案も、4.3 節で足す分かれ目（`\![reload,shiori]`）は入れていない。

もう 1 つ、`OnDestroy` に期限切れの失敗を返す偽の相手で `[OnDestroy, unload]` を実行した。残った記録は送出の `trace` 1 件だけで、失敗の記録は 0 件だった（6.2 の不足）。

## 3. 要件と今の資産の対応

印: **済**＝今のコードで満たす、**不足**＝足す働きが要る、**制約**＝今の作りが選び方を縛る、**不明**＝ここでは確かめられない。

| 要件 | 印 | 資産と不足 |
|---|---|---|
| 1.1〜1.4 | 不足 | 2.1 の #1・#2・#7 で一括に 1 本足す |
| 1.5 | 不足 | Reference なしの `OnDestroy` を組む関数が無い。`events::raise` でも組める |
| 1.6・1.7 | 済（同じ一括に入れる場合） | 2.2 |
| 1.8・1.9 | 済 | 2.2 |
| 2.1・2.7 | 済 | 席ごとに kanade が別。`OnOtherGhostClosed` は止まった通知の後に送る（`session/seat_closing.rs:458`） |
| 2.2〜2.4・2.6 | 不足 | #6。隠れた席は `close_hidden` が `UserAll` で強制の終了へ進む（`seat_closing.rs:387`） |
| 2.5 | 済 | 2.1 |
| 3.1〜3.4 | 不足 | #3・#4・#5・#7 |
| 3.5・3.6 | 済 | 降ろし終えてから起こす。中止は `Steady` へ戻り、降ろす指示を作らない |
| 3.7 | 不足 | 終了の手順の側（#1・#2・#7）が 1 回送る。切り替えの側は送らない |
| 4.1 | 不足 | 見分ける材料が無い（2.3） |
| 4.2 | 済・制約 | 送る時点を変える案（4.3 の b4）を縛る |
| 4.3・4.4 | 不足 | 4.3 の選び方しだいで追加の働きが要らない |
| 5.1 | 不足 | #6。例外がある（7 章の 5） |
| 5.2・5.3 | 済 | 見張り（`kanade/shiori/probe.rs`）が、降ろす間のどの往復も合計で数える |
| 5.4 | 済 | `SeatsDown::unclean`（`session/ghost_seats_shutdown.rs`） |
| 5.5 | 不足 | 打ち切りの段の語が無い（5 章） |
| 6.1 | 不足 | NOTIFY へのエラー応答を読んでいない（4.4） |
| 6.2 | 不足 | 途中の往復の失敗が記録に残らない（4.4） |
| 6.3・6.6 | 済 | 2.2。送出の記録は `shiori_request`（`trace`） |
| 6.4 | 済 | #8 に足さない |
| 6.5 | 制約 | 終わりに気づく前の時間差がある（7 章の 3） |
| 7.1〜7.4 | 不足 | 6.3 節 |
| 8.1〜8.3 | 不足・制約 | 6 章。session・areka のテストは Windows でだけ走る |
| 8.4 | 済（同じ一括に入れる場合） | 2.2 |

## 4. 実装の選び方

### 4.1 NOTIFY を入れる場所

| 案 | 内容 | 良い点 | 悪い点 |
|---|---|---|---|
| A1 | 送る 7 か所のそれぞれに書く | 新しい関数が要らない | 降ろす道が増えたときに書き忘れる |
| **A2** | 「相を `Unloading{原因}` にし、原因に応じて `[OnDestroy, unload]` か `[unload]` を返す」関数を 1 つ作り、8 か所が呼ぶ | 原因と送る・送らないを 1 つの表にできる。`TermCause` を余さず分ければ、値が増えたときコンパイルで気づく。今の `to_unloading_quit` と同じ書き方 | 直に `Action::ShioriUnload` を書く道は型では防げない（検査のテストを足せる） |
| A3 | `step_with` の出口で、一括に unload が在り、原因が故障でなければ直前に差し込む（`post_settle` と同じ形） | 1 か所で全部の道に効き、書き忘れが起きない | 各関数を読んでも送ることが見えない。出口の規則が 1 つ増え、ほかの規則との順を決める必要がある |
| A4 | 殻が `Action::ShioriUnload` を実行する所で送る | 状態機械を変えない | 送る判断が殻へ移り、`step` のテストで確かめられない。「運行の判断は `step` に置く」という `schedule/mod.rs` 冒頭の決まりと合わない |
| A5 | `OnDestroy` の返事を待つ相を新しく作る | 返事を見て分けられる | 返事で分ける要件は無い。相を並べた表を全部直す必要がある。返事の失敗が故障の道へ進み、6.3 に反する。返事の出どころ `"OnDestroy"` が読み直しの印の返事（`talk_gap::marked_reply`）と同じ名前になる |

A2 と A3 は、変わる既存のテストが同じだった（2.4）。**推すのは A2**。書き忘れをさらに防ぐなら、「一括に unload が在り、原因が故障でないなら、直前が `OnDestroy`」を全部の道で確かめるテストを足す。

Status のヘッダは、終了の手順のほかの送出と同じ `State::snapshot_without_talk` で組むと揃う。

### 4.2 組み立てる関数の置き場所

`kanade/schedule/events.rs` は **ちょうど 1,000 行**で、1 ファイル 1,000 行の番人のテストがある（`structure.md` 500 行）。ここには行を足せない。`OnCloseAll` と同じく別のファイル（`events_close_all.rs` か新しい兄弟）に置く。冒頭の表（27 行）と許可の表のコメント（143 行）は、行数を増やさずに直す。

`kanade/actor.rs` も 988 行なので、4.4 の記録を足すときは行数に気をつける。

### 4.3 `OnDestroy(reload)` を送り済みと kanade に伝える方法

| 案 | 内容 | 4.3・4.4 の「読み直しが成立しない」場合 | 悪い点 |
|---|---|---|---|
| **b1** | `ChangeRequest` に「降ろすときの `OnDestroy` を送る／送り済み」の 2 値の欄を足し、`reload.rs` の shiori の道だけが「送り済み」を渡す。`begin_change` の `raise_event` が偽の枝だけが読む | 欄は受理した要求と一緒に消えるので、何もしなくても正しい。拒否・取りやめ・割り込みの後は、終了の手順が普通に送る | 公開の型に欄が増え、構造体を直に組む所（本番 1・テスト 12）を直す |
| b2 | kanade が `OnDestroy` を送った事実を `State` に覚える | 覚えた値を消す合図が無い。読み直しが `not_accepted` で終わると値が残り、次の終了で送らない（4.3 に反する） | 続く `\![reload,ghost]` と見分けられない |
| b3 | 切り替え先が今のゴーストと同じことから推し量る | — | `\![reload,ghost]`・更新・上書きインストールも同じ形なので使えない |
| b4 | 読み直しの `OnDestroy(reload)` も kanade が unload の直前に送り、`AwaitTalkGap` は切れ目を待つだけにする。`ChangeRequest` は「Reference0 に載せる値」を運ぶ | `OnDestroy(reload)` を送った後に降ろさない場合が無くなり、4.3・4.4 が要らなくなる。SSP の並び（`OnDestroy` の直後に unload）に近づき、今ある間（Tick や台詞が入りうる）も消える | **要件 4.2（送る時点を保つ）と範囲外の決めに反する**。読み直しのテストも変わる |

**推すのは b1**。b4 は動きとしてはきれいだが、採るなら要件 4 を直す必要がある。

b1 の値を session で運ぶ道は 2 つある。

- `SwitchRequest` に欄を足す。直に組む所が約 30 か所（ほとんどテスト）あり、差分が広い。
- `accept_switch` の引数で渡す。呼び手は本番 2（`ghost_switch_entry.rs:246`・`reload.rs:419`）とテスト 2 だけで、差分が小さい。

### 4.4 失敗を記録に残す方法（要件 6.1・6.2）

**6.1 のエラー応答**: NOTIFY の道は返事のバイト列を読まずに捨て、往復ができれば成功とする（`crates/areka-shiori-client/src/client.rs` の `notify_with_headers`）。状態を読むのは、ほかのゴーストから届いたイベント（`EventId::OtherGhost`）だけ（`kanade/shiori/real.rs` の `handle_call`）。このため SHIORI が 500 を返しても `shiori_error_response` は出ない。

- 案 c1: `OnDestroy` のときも `notify_reading_status_with_headers` を呼ぶ。エラー応答は今の `round_trip_folding` が警告にして `Notified` に写すので、続きの動きは変わらない。名前で分けると、読み直しの `OnDestroy(reload)` の記録も変わる。読めない返事の警告は `other_ghost_notify_unreadable` という名前なので、直すか別にする必要がある。
- 案 c2: NOTIFY 全部で状態を読む。`OnSecondChange` などの記録も変わり、範囲が広い。
- 案 c3: 要件 6.1 から警告を外し、「止めずに続ける」だけにする。今の NOTIFY の決まりと揃う。

**6.2 の往復の失敗**: `execute_batch` は途中の往復の失敗を黙って捨てる（2.4 で確かめた）。記録が出るのは、shiori のアクターとの線が切れたとき（`shiori_send_failed`・`shiori_reply_dropped`）、補助プロセスの終わりを見つけたとき（`helper_exited`）、3 秒の打ち切り（`shiori_wait_cut`）だけ。期限切れと送れない場合の記録が無い。

- 案 d1: 終了の `OnDestroy` の失敗だけを警告にする。
- 案 d2: 一括の途中の失敗を全部警告にする。強制の終了の `OnClose` の失敗も見えるようになるが、`OnDestroy` の外の記録も増える。

## 5. 待つ時間

| 場面 | 今の上限 | 足した後 |
|---|---|---|
| 往復（GET・NOTIFY） | 60 秒。環境変数 `AREKA_SHIORI_REQUEST_TIMEOUT_MS` で変えられ、`0` は無限 | 同じ |
| unload の返事 / 終わりの確認 | 30 秒 / 10 秒（`lifecycle.rs:28`・`:30`） | 同じ |
| ふつうの終了・切り替えで SHIORI が固まったとき | unload の 30 秒 → 失敗 → 補助プロセスを終わらせる（最大 5 秒） | **その前に最大 60 秒が加わる** |
| 強制の終了 | `OnClose` 60 秒＋unload 30 秒 | さらに最大 60 秒 |
| OS のシャットダウン | 合計 3 秒（`session/session_end.rs:75`） | 合計 3 秒のまま |

- 要求は `SMTO_ABORTIFHUNG` つきで送るので、Windows が相手を「応答なし」と判定すれば 60 秒より早く戻る可能性がある。実際の長さはここでは測れない（不明）。
- アプリの終わりの強制の終了（`crates/areka/src/main.rs:333`）は予算なしで主スレッドが待つ。このときゴーストの窓は閉じている。ふつうの終了と切り替えでは kanade のスレッドだけが待ち、窓は残って見える。
- 環境変数が `0` のときは、`OnDestroy` に答えない SHIORI で終了が終わらない。今は unload の 30 秒で終わる。`0` は開発者がデバッグのために選ぶ値である。

**3 秒の上限の中身**

- 予算の計算は `session/session_end.rs` の `end_session_from`、席ごとの適用は `session/ghost_seats_shutdown.rs` の `shutdown_all_seats`、打ち切りは `kanade/shiori/probe.rs` の `try_fire`。どれも、往復が 1 つ増えても変えずに上限を守る。
- 打ち切りの段の語は、NOTIFY の `OnClose`・`OnCloseAll` だけが `on_close_notify` で、ほかの往復は `in_flight_request`（`try_fire` の `match`）。今のままだと `OnDestroy` は後者になり、5.5 を満たさない。`shiori_wait_cut` の `id` 欄には `OnDestroy` と出るが、席の記録 `seat_shiori_cut` は段の語しか持たない。
  - 案 e1: 新しい語（例 `on_destroy_notify`）を足す。
  - 案 e2: `on_close_notify` に含める。差分は小さいが、5.5 の「`OnDestroy` の途中だったと書く」には `id` 欄を見る必要がある。
  - 置き場は Reference を持たないので、シャットダウンの瞬間に読み直しの `OnDestroy(reload)` を待っていた場合も同じ語になる。
- **新しい心配**: 打ち切りは補助プロセスを終わらせる。今は `OnClose` の後の残り時間を unload が使えるが、足した後は `OnDestroy` が先に使う。`OnDestroy` と unload の両方で書き出すゴーストや、2 体目以降のゴーストは、今より間に合いにくくなる。書き出しの途中で終わらされる場面も増えうる。要件 5 はこの点を書いていない。

## 6. テストと文書への影響

### 6.1 期待値が変わる既存のテスト（areka-kanade・実際に失敗した 47 本）

行は失敗した表明の場所（`kanade/` から。最後の 2 行は `crates/areka-kanade/tests/kanade/` から）。

| ファイル | 行 | 本数 |
|---|---|---|
| `actor_host_complete_tests.rs` | 103 | 1 |
| `actor_tests.rs` | 231 | 1 |
| `schedule/balloon_events_done_tests.rs` | 401・425 | 2 |
| `schedule/change_tests.rs` | 138（共通の確かめの関数） | 9 |
| `schedule/close.rs`（中のテスト） | 337・375・419・447・482 | 5 |
| `schedule/close_all_tests.rs` | 103・147・185・215・227 | 5 |
| `schedule/external_state_tests.rs` | 412・653・702 | 3 |
| `schedule/post_settle_shutdown_tests.rs` | 219・242・260・275 | 4 |
| `schedule/schedule_tests.rs` | 48・73・93 | 3 |
| `schedule/steady_choice_timeout_tests.rs` | 420・525 | 2 |
| `schedule/talk_gap_tests.rs` | 148・755 | 2 |
| `schedule/user_break_tests.rs` | 485・587 | 2 |
| `shiori/real_shutdown_bound_tests.rs` | 211 | 1 |
| `close_test_handshake_tests.rs` | 79・160・311 | 3 |
| `translate_test.rs` | 396・672（672 は共通の関数で 3 本） | 4 |

- 1 本のテストに後ろの表明があると、最初の失敗しか見えない。直した後にもう一度走らせて確かめる。
- 故障の道の `[Action::ShioriUnload]`（`helper_exit_tests.rs`・`translate_tests.rs`・`sstp_notify_tests.rs` など）は変わらなかった。6.4 の見張りとしてそのまま使える。
- `shiori/probe_tests.rs:107` の段の語の表は今の語のままで通る。5.5 の語を足すなら 1 行増やす。

### 6.2 ほかのクレート（読んで見つけた分・走らせていない）

**足場**: 台本に無い NOTIFY で panic する偽の SHIORI が 2 つある。`crates/areka-runtime/src/spine.rs:266` 付近と `crates/areka-ghost/tests/ghost/spine_e2e_test.rs:415`。`OnDestroy` を台本に書いていないテストは、期待値と関係なく落ちる。台本に無い `OnDestroy` は「記録して成功を返す」既定にすると、`username` や `OnTranslate` の既定と同じ書き方で済む。ただし、2 回送る誤りを足場が見逃すので、回数はテストの側で確かめる。

**並びを丸ごと比べていて、期待値が変わるテスト**:

- `crates/areka-ghost/tests/ghost/spine_e2e_test_s4_close_handshake.rs:129`、`spine_e2e_test_s5_close_deadline.rs:193`
- `session/ghost_call_flow_tests.rs:363`・`:373`
- `session/shell_balloon_switch_session_abort_tests.rs:330`・`:439`・`:505`
- `crates/areka/src/runtime_tests/append_choice_tests.rs:259`（NOTIFY が来たら panic する）・`:275`・`:289`
- `crates/areka/src/runtime_tests/spine_conformance_script.rs:724`（呼び出しの列）・`:876`（Status の列）
- `crates/areka/src/update/worker_path_tests.rs:226`
- `crates/areka/src/session_tests/ghost_session_switch_tests.rs:387`・`:532`

`OnClose` で始まる名前だけを拾うテスト（`seat_closing_*_tests.rs`・`ghost_swap/close_all_tests.rs` など）と、前後の順だけを見るテストは、足場に既定があれば変わらない見込み。Windows で 1 回走らせて一覧を確定する。

**足すテストの土台**: `HoldAt::Notify("OnDestroy")`（`crates/areka-runtime/src/spine_hold_support.rs`）で「`OnDestroy` で固まる」場面を時刻によらず作れる。`session/session_end_deadline_tests.rs` と `seat_closing_app_end_tests.rs` の形をそのまま使える。`ghost_switch_reload_tests.rs:246` は読み直しの `OnDestroy` の位置だけを見ているので、4.1 には「ちょうど 1 回」の確かめを足す。

### 6.3 文書とコメント

- `doc/ukadoc-coverage/ledger/shiori.toml:2059`: 状態は `absent`。`implemented` にするには、ソースに ukadoc の URL が要る。許可の表の `kanade/schedule/events.rs:144` に在るので、足りる見込み（`ukadoc-survey` の検査で確かめる）。
- `doc/compat-architecture.md:551`: 「areka は閉じるときに `OnDestroy` を送らない」が 2 か所ある。
- **要件に無い古くなる記述**: 同 `:342`（OS のシャットダウンの手順と、3 秒に数えるもの）、`:345`（席ごとに送るイベントの並び）、台帳の `OnClose` の行（`shiori.toml:1867`）。どれも「`OnClose` を送ってから SHIORI を降ろす」と書いている。
- 7.4 に当たるソース: `kanade/schedule/events.rs:27`・`:143`、`kanade/change.rs:143`。並びを説明する文は `kanade/schedule/mod.rs` の `force_quit` と `to_unloading_quit`、`session/session_end.rs` の冒頭、`kanade/shiori/probe.rs` の `ShioriCut` にもある。

## 7. 要件の側で直すか決める点

> 2026-12-23 の話し合いで全部決めた。結果は `requirements.md` の「決めたこと」（要件 2.6 を足したので、`OnOtherGhostClosed` の項目は 2.7 になった）。

1. **6.1 は今の決まりだけでは満たせない**。要件は「エラー応答を致命にしない今の決まりをそのまま使う」と書くが、NOTIFY へのエラー応答は今、気づかれもしない。c1〜c3 から選ぶ。
2. **6.2 の記録は今は出ない**。要件は正しく、足す働きとして設計に入れる。
3. **6.5（と 6.4）は言い切れない**。補助プロセスの終わりに気づくのは、次の往復の前か 500 ミリ秒ごとの手空き（`IDLE_INTERVAL`）。別れの台詞の終わりがそれより先に届くと、終わった相手へ `OnDestroy` を送ろうとして失敗し、`Quit` で止まる。このとき害は無いが、「送らず」は守れない。「areka が終わりに気づいた後は」と条件を付けるとテストできる。
4. **語の説明の「全体の終わりでは先に `OnCloseAll`」は事実と違う**。`OnCloseAll` を NOTIFY で送るのは、OS のシャットダウンと「すべて終了」で隠れている席だけ。アプリの終わりに残った席の強制の終了は `CloseReason::User { scope: 0 }` で、`OnClose` だけを送る（`crates/areka/src/main.rs:335`。`session/seat_closing_whole_end_tests.rs:104` が固定）。要件 2.4 の文は「今送っている NOTIFY」なので影響しない。
5. **5.1 には今の例外がある**。すでに終了の握手に入った席には `OnCloseAll` を重ねない（`kanade/schedule/close_all.rs` の `force_quit_calls`）。前から待っていた往復が打ち切られた席は故障の道へ進み、`OnClose` も `OnDestroy` も送らない（`session/session_end_deadline_tests.rs:197`）。「この spec の前に送っていた NOTIFY の後に」と書くと合う。
6. **8.3 の「増える分だけ」は少し狭い**。ほかに、足場の既定の答え、公開の型に欄を足した場合の組み立て、`append_choice_tests.rs:259` の「NOTIFY は来ない」の扱いが変わる。テストの本数は減らない。
7. **8.1 は経路 10 までを 1 つのクレートでは確かめられない**。送る・送らないの判断は areka-kanade で全部見られるが、隠れた席・更新・上書き・シャットダウンの入口は session と areka のテストになり、Windows でだけ走る。
8. **起動の前と途中の強制の終了が書かれていない**。今は `OnInitialize` の前でも `OnClose` を送る（`post_settle_shutdown_tests.rs` の `force_quit_before_boot_still_sends_the_held_completions`）。2.4 をそのまま読むと、`OnDestroy` も `OnInitialize` より先に届きうる。

要件どうしが食い違う所は見つからなかった。

## 8. 規模とリスク

- **規模: M（3〜7 日）**。本番の変更は小さいが、kanade の 47 本と、Windows でだけ走るテストの直し、文書の直しがある。
- **リスク: 中**。使う仕組みは既にあり、骨組みは実際に走らせて確かめた。残る心配は、SSP のメニューからの終了の順、3 秒の上限でのゴーストの書き出し、Windows でのテストの結果の 3 つ。

## 9. 設計で決めること

推す案を添える。決めるのは要件と設計の話し合いである。

1. NOTIFY を入れる場所（A1〜A5）。推す案: A2 と、全部の道を確かめるテスト。
2. 「送り済み」の伝え方（b1〜b4）と、session での運び方。推す案: b1 を `accept_switch` の引数で運ぶ。
3. エラー応答の警告（c1〜c3）。推す案: c1。差分を小さくしたいなら c3 で要件を直す。
4. 往復の失敗の記録の広さ（d1・d2）。推す案: d1。
5. 打ち切りの段の語（e1・e2）。推す案: e1。
6. 3 秒の上限で `OnDestroy` が unload の時間を使い切ることを受け入れるか。受け入れないなら、シャットダウンだけ `OnDestroy` を送らないか、短い上限を別に置く（未決 1・5 と関わる）。
7. ふつうの終了が最大 60 秒延びることを受け入れるか（未決 5）。
8. 補助プロセスが終わっていると分かっているときに送出を省く確かめを足すか、要件 6.5 に条件を付けるか。推す案: 条件を付ける。
9. `OnInitialize` を送っていない SHIORI へ `OnDestroy` を送るか。
10. 足場の偽の SHIORI に `OnDestroy` の既定の答えを足すか、台本に 1 件ずつ書くか。推す案: 既定を足し、回数はテストで見る。
11. 組み立てる関数の置き場所（`events.rs` は 1,000 行で足せない）。
12. 6.3 節の「要件に無い古くなる記述」を要件 7 に足すか。

## 10. ここでは確かめられないこと

- **SSP の動き**（要件の「実装の最初に確かめること」1〜4）。SSP が無い。基にした SSP の記録は、完了した spec を読んだだけで測り直していない。
- **Windows でのビルドとテスト**。areka-session・areka・areka-ghost・areka-runtime のテストは走らせていない。areka-kanade も、OS の部分を仮の実装に替えた Linux での結果で、実の窓を使う 4 本は除いた。
- **固まった SHIORI を待つ実際の長さ**（5 章の `SMTO_ABORTIFHUNG`）。
- **本物のゴースト**（emo2・里々・YAYA・華和梨）が `OnDestroy` の後に unload できるか、2 体で 3 秒に収まるか。
- 外の依存を足す必要は無いので、ライブラリの調査はしていない。

## 11. 設計の段で確かめたことと決めたこと（2026-12-23）

- 探索の種類: 既存の仕組みへの拡張（light）。1〜10 章の調べを `0f1b43b` のコードで読み直し、足りない所だけを調べた。
- 使ったスキル: `kiro-spec-design`（設計の手順と点検）、`japanese-writing`（文の書き方）。

### 11.1 読み直して分かったこと

- **`execute_batch` が受け取る `state` は `step` を終えた後の状態**である（`kanade/actor.rs` の `drive_translating`）。降ろす一括なら相は `Unloading` なので、終了の `OnDestroy` と読み直しの `OnDestroy(reload)`（相は `Steady`）を相で見分けられる。
- **`State::change` は受理した切り替えだけを持つ**。保留の間と、断った・取りやめた後は空である。`\![reload,shiori]` は `raise_event` が偽なので、受理と降ろす一括が同じ `step` で決まる。`State::change` に「送ってある」が残ったまま、別の理由で降ろす道は無い。
- **`State::helper_gone` が立ったまま会話が続く道が 1 つある**。選択肢のイベントが手伝いの死で失敗すると、殻が旗を立てるが、`step` は返事なしとして会話を続ける。死の知らせ `ShioriDown` を読む前に終了が来ると、4.1 の A2 だけでは `OnDestroy` を送る。旗も見れば要件 6.5 を満たす。
- **更新の後の読み直しと上書きインストールは `request_ghost_switch` を通る**（`crates/areka/src/update/desk.rs`・`crates/areka/src/install/overwrite.rs`）。`accept_switch` の本番の呼び手は 2 つのままで、どちらの道も値を渡す所は 1 か所で済む。
- **読めない返事の警告 `other_ghost_notify_unreadable`** を読むのは `areka-shiori-client` のテスト 2 か所だけで、`doc/` と steering には出てこない。
- **`OnOtherGhostClosed` が先になる席がある**。kanade の通知と結線していない席を閉じるときは、`take_down_seat` が周りへ知らせた後に強制の終了を送る（`session/seat_closing.rs` の `close_unwired`）。この spec の前から同じ順なので変えず、§8 に書く。

### 11.2 網羅台帳の直しを写しで試した結果

リポジトリの写しで `OnDestroy` の状態を `implemented` に変え、Linux で `ukadoc-survey` を走らせた。リポジトリのファイルは変えていない。

| 段 | 整合のテスト（105 本） |
|---|---|
| 状態だけを変えた | 17 本が失敗（報告が古い・`briefing.md` の数が違う） |
| `report` と `report-summary` で報告を作り直した | 3 本が失敗（`briefing.md` の `[[barrier]]`） |
| `briefing.md` の `list_shiori_event` を `implemented` 76・`absent` 210 にした | 全部成功 |

- ソースの URL は今の `events.rs` の 1 件で足りた。
- 単体テストの 6 本（`io::snapshot`）は、Windows のパスの区切りを前提にしているので Linux では落ちる。この変更とは関係が無い。
- 6.3 節に書いていなかった直す所が 3 つ分かった（`report/shiori.md`・`report/summary.md`・`briefing.md`）。

### 11.3 統合の見直し（design-synthesis）

- **まとめたこと**: 降ろす 8 か所を「原因を渡して降ろす相へ移る」1 つの働きと見て、入口を 1 つにした。`OnDestroy` を送るかは、その中の判断になる。
- **作らずに使うもの**: NOTIFY の組み立ては `events::raise`、状態の読みは `notify_reading_status_with_headers`、エラー応答の警告は `round_trip_folding` を使う。新しい口と外の依存は無い。
- **削ったもの**: 返事を待つ相、`OnDestroy` だけの期限、`SwitchRequest` の欄、行動の型の印、`Action::ShioriUnload` をソースの文字列で探す検査。どれも要件に要らない。

### 11.4 決めたこと（9 章への答え）

| 9 章 | 決め | 理由 |
|---|---|---|
| 1 | A2。`unloading::enter` と全部の道のテスト | 原因の値が増えたときコンパイルで気づく |
| 2 | b1。`ChangeRequest::on_destroy: DestroyNotice` を `accept_switch` の引数で運ぶ。読むのは `enter`（`State::change` から） | 読む所を降ろす入口に集めると、8 か所の呼び方が揃う |
| 3 | c1。`EventId::Static("OnDestroy")` で状態を読む。読み直しの `OnDestroy(reload)` も同じ腕を通す | Reference で分けると分かれ目が増える。Reference と時点は変わらない |
| 3 の付け足し | 警告の名前を `notify_reply_unreadable` に変える | 今の名前は他のゴーストだけを指す |
| 4 | d1。`on_destroy_failed`（`warn!`）を、`Unloading` の一括の中だけで出す | 読み直しの失敗は `shiori_failed` が残るので、重ねない |
| 5 | e1。`on_destroy_notify` | 席の記録 `seat_shiori_cut` は段の語しか持たない |
| 6・7・9 | 要件の「決めたこと」の 1・5・9 のとおり受け入れる | 開発者の承認済み |
| 8 | 要件 6.5 は条件つきになった。加えて `helper_gone` を見る | 11.1 の 3 つ目 |
| 10 | 足場に既定の答えを足し、回数はテストで見る | `OnTranslate` の既定と同じ形 |
| 11 | `events_destroy.rs` | `events.rs` は 1,000 行ちょうど |
| 12 | §8 の 342・345・551 に加え、569・330・355・368 も直す | 569 は席ごとに送る NOTIFY を並べている。330・355・368 は「何も送らず降ろす」と読める |

### 11.5 残るリスク

- 他のクレートの期待値の一覧（6.2 節）は読んで見つけたものである。Windows で走らせるまで確定しない。
- SSP の並びが「unload の直前」でなければ、入口の形から変わる。測ることを先頭のタスクに置き、違えば止めて報告する。
- 新しく降ろす道を足す人が `Action::ShioriUnload` を直に書くと、`OnDestroy` を送り忘れる。設計の再確認の条件に書いた。

## 12. 設計の話し合いで決めたこと（2026-12-23）

開発者が 2 件とも推奨案で承認した。

1. **既存のテストを変えてよい範囲に、型とログの名前の変更に伴う書き直しを足す**（要件 8.3）。`ChangeRequest` の欄を足さないと `\![reload,shiori]` の二重送信を防げず、書き足さないとテストがコンパイルできない。テストは削らず、確かめる中身も弱めない。
2. **読めない返事の警告の名前を `notify_reply_unreadable` に変える**。今の名前 `other_ghost_notify_unreadable` のままでは、`OnDestroy` の返事が読めないときに、ほかのゴーストへの通知と取り違える。
