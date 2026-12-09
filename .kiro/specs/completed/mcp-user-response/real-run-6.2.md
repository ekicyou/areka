# 6.2 実機の確かめの記録（`wait_user_response`・emo2）

- 日時: 2026-12-08 04:32〜04:35（日本時間）・記録の時刻は協定世界時（2026-12-07T19:3x）
- コミット: `c74125699`（debug 版の `target\debug\areka.exe`・i686／x64 の補助は `sync-helpers.ps1` で置いた）
- 根: `target\mur\root`（`ghost\emo2`・`balloon\emo2-kakukaku`・`balloon\areka-balloon`）・記憶 `target\mur\profile`（空から）・記録 `target\mur\logs\run1.*`
- 起動: `areka.exe --ghost "<w>\target\mur\root\ghost\emo2"`（絶対パス）・pid 43496
- 環境変数: `AREKA_MCP_PORT=9811`（9801 は別の areka が使っていた）・`RUST_LOG=info,kanade=trace,areka_input=debug`（SHIORI への要求の記録 `shiori_request` は kanade の trace）・`AREKA_APP_SMOKE_EXIT_MS=1200000`・`NO_COLOR=1`・`PASTA_DEBUG` は消した
- MCP: `http://127.0.0.1:9811/api/mcp/v1` へ HTTP で `tools/call`
- 机と画面: 排他テストの机を取った間だけ画面上端に「触らないで」の帯を出した

## 段取り

- `get_active_ghost_list` → `えも？？`（答えた）
- `check_script`（`\0x\e`）→ `OK:0 diagnostics`（9811 の相手が areka であることを確かめた）
- `currentghost.scope(0).rect` → `2064,610,2828,1704`・`currentghost.scope(1).rect` → `1392,904,2064,1704`
- 頭の当たり判定: シェルの `collision0,93,62,271,130,Head`（200% で中心はおよそ 2428,802）

## 場面 C: 何もせず待つ（済み・合格）

`sakurascript` で `\w9` を並べた 14 秒ほどのトークを始めた直後に、引数なしの `wait_user_response`（全種別・既定の 8000 ms）を呼び、待ちの間 2 秒おきに `get_status` を読んだ。

答え（呼び出しから返るまで 8,463 ms。呼び出しの側の起動の分を含む）:

```
latest_id=0 missed=false
(no responses)
```

待ちの間の `get_status`（協定世界時）:

```
19:33:30.014 talking,balloon(0=0),scriptbusy
19:33:33.246 talking,balloon(0=0),scriptbusy
19:33:36.178 talking,balloon(0=0),scriptbusy
19:33:39.003 talking,balloon(0=0),scriptbusy
```

待ちの始まり 19:33:28.007、返り 19:33:39.711。ログの抜粋:

```
2026-12-07T19:33:27.730767Z  INFO kanade: 外からの台本を新しいトークとして始める event="sstp_send_started" command="SEND" tagged=false talk_id=5 strict=None
2026-12-07T19:33:28.117126Z TRACE kanade: SHIORI 送出 event="shiori_request" method=NOTIFY id=OnSecondChange references=["151", "0", "0", "0"] status=Some("talking,balloon(0=0)") ...
（19:33:29〜19:33:39 まで毎秒 OnSecondChange の NOTIFY が続く）
2026-12-07T19:33:41.118852Z  INFO kanade: talk 完了——定常運転へ復帰 event="steady_talk_done"
```

- 10 秒の内に `(no responses)` が返り、`isError` は `false`（5.2・5.4）
- 待ちの間もトークは再生され続け（`talking`・`scriptbusy` のまま、待ちの後に `steady_talk_done`）、毎秒の `OnSecondChange` の送りも止まらなかった（5.7・6.1）

## 場面 A・B: 1 回目（run1）は回せなかった（2 回目は下の「回し直し」）

`SendInput` が断られ、利用者の押下を作れなかった。

```
pwsh -NoProfile -File tools\mouse-input.ps1 -Action cursor -X 2600 -Y 300
error SendInput refused (lasterr=5; locked desktop or screen saver?)
```

スクリーンセーバー `C:\WINDOWS\system32\Mystify.scr`（pid 36500。このセッションが起こしたものではないので止めていない）が走っていた。画面の撮影（`mouse-input.ps1 -Action shot`）も `CopyFromScreen` の「ハンドルが無効です」で失敗した。

- 場面 A（`\q[はい,script:]\q[いいえ,script:]` を選び `to_ghost=false` の記録が返り、`OnChoiceSelect`／`OnChoiceSelectEx` が送られないこと）: 選ぶ操作ができないので回していない
- 場面 B（頭のクリック・なでるで click と move の記録が返り `region="Head"`）: 同じ理由で回していない
- この走りの間、areka のログに `OnChoice` の語は 0 件（選択肢を出していないので当然）

利用者がいるときに、場面 A・B だけを回し直す必要がある。

## 片付け

- `raise_event OnClose` → emo2 が終わりの台詞を返し、`talk_done_quit`（19:34:36.270）→ `app_exit origin=KanadeStopped(Quit) closed=4` → `session_mark_cleared`。終了コード 0
- 走り全体で panic 0・ERROR 0
- 帯は消した（pid 24068）。外から止めたプロセスは無い

## 回し直し（run2）: 場面 A・B

- 日時: 2026-12-08 06:53〜06:57（日本時間）・開発者が画面の前に居て、スクリーンセーバーは出ていなかった
- 準備は run1 と同じ（新しく起こした areka・pid 42984・`AREKA_MCP_PORT=9811`・同じ `RUST_LOG`・空の記憶）。記録は `target\mur\logs\run2.*`、撮った物は `target\mur\shots\run2\`
- 押す前の確かめ: `EnumWindows` で pid 42984 の見えている最上位の窓を並べ、`GetWindowRect` の中に狙いの点が入ることを確かめてから押した（`WindowFromPoint` はクリックが透ける areka の窓を飛ばすので使わない）

### 場面 A: `script:` の選択肢（合格。押したのが誰かは下の注）

`sakurascript` で `\0\s[0]えらんでね\n\q[はい,script:]\n\q[いいえ,script:]\e` を出した。バルーン（`currentghost.balloon.scope(0).rect` → `1744,72,2544,520`）を撮った絵で「はい」の位置を読み、狙いを 1860,262 に決めた。

```
ok point 1860,262 is inside pid 42984 : hwnd=0x2690ec6 rect=1744,72,2544,520
```

`wait_user_response {"kinds":["choice"],"since_id":0}` を呼んで待っている間に押した。答え（呼んでから 3,345 ms で返った）:

```
latest_id=1 missed=false
#1 2026-12-07T21:55:19Z [choice] えも？？ : scope=0 to_ghost=false id="script:" text="はい" refs=[]
```

ログの抜粋（協定世界時）:

```
21:55:04.524132Z  INFO kanade: 選択待ち帳簿を確立 event="choice_waiting_established" talk_id=7 choice_count=2 ...
21:55:18.438480Z DEBUG areka_input::balloon: 選択肢の強調を注入 event="choice_hover_inject" scope=0 ordinal=Some(0)
21:55:19.167174Z  INFO areka_input::balloon: 選択確定: ChoiceSelection を発行 event="choice_selected" scope=0 id=script: label=はい references_len=0
21:55:19.168005Z  INFO kanade: 選択確定を受理 event="choice_accepted" choice_id=script: label=はい scope=0 reference_count=0 plan=Script talk_id=7
21:55:19.168631Z  INFO kanade: script: の後ろが空——トークを始めず選択肢の待ちだけを閉じる event="choice_script_empty" choice_id=script: talk_id=7
21:55:19.169325Z  INFO kanade: 選択待ちの解決を指示 event="choice_resolved" talk_id=7 choice_id=script: outcome="script_empty"
```

- 待ちの中で `to_ghost=false` の記録が返った（1.3・5.2・5.3）
- 押下の前後（選択肢を出した 21:55:04 から run2 の終わりまで）、`shiori_request` に `OnChoiceSelect`・`OnChoiceSelectEx` は 0 件。run2 の記録全体でも `OnChoiceSelect` の語は 0 件（2.1・6.1）
- 新しいトークは始まらず、クリック待ちも作られなかった（6.2）。選択肢の待ちは `choice_resolved` で閉じ、閉じた後はバルーンのタイムアウトの計測が今までどおり始まった（6.3）
- 注（押したのが誰か）: `mouse-input.ps1 -Action click` は動かした後に読み戻したカーソルの位置が 1855,262 で、狙いの 1860,262 と違ったので、押す前に `error cursor at x=1855 y=262, wanted x=1860 y=262` で止まった（終了コード 1）。この道具は位置が違うと押さない。押下が確定したのは、道具が止まったおよそ 1 秒後の 21:55:19.167。画面の前に居た開発者がクリックしたと見られる。areka の側から見れば、選択肢の上での実際の押下なので、場面の判定には差し支えない
- 注（1 回目の選択肢）: run2 では同じ台本を 21:54:03 にも出したが（talk_id=3）、押せないまま 30 秒の既定で時間切れ（21:54:33 の `choice_timeout_fired`）になった。上の判定は 2 回目に出した talk_id=7 によるもの
- 注（直後のトーク）: 選択の 0.06 秒後に始まった talk_id=8 は、毎秒の `OnSecondChange` へのゴーストの応答（`steady_talk` の `origin="OnSecondChange"`）で、選択から起きたものではない

### 場面 B: 頭のクリックとなでる（合格）

頭の点は `currentghost.scope(0).rect` → `2064,610,2828,1704` の左上に、シェルの `collision0,93,62,271,130,Head` の中心 (182,96) の 2 倍を足した 2428,802。

```
ok point 2428,802 is inside pid 42984 : hwnd=0x1eb1240 rect=2064,610,2828,1704
ok click x=2428 y=802
```

`wait_user_response {"kinds":["click"],"since_id":1}` を待っている間にクリックした。答え（呼んでから 4,290 ms で返った）:

```
latest_id=3 missed=false
#3 2026-12-07T21:56:00Z [click] えも？？ : scope=0 x=182 y=96 button=left region="Head" second_of_double=false
```

続けて、頭の上で `move` を 13 回、左右に送った（なでる）。その後の `wait_user_response {"kinds":["click","move"],"since_id":1,"wait_ms":0}`:

```
latest_id=16 missed=false
#2 2026-12-07T21:55:59Z [move] えも？？ : scope=0 x=182 y=96 region="Head"
#3 2026-12-07T21:56:00Z [click] えも？？ : scope=0 x=182 y=96 button=left region="Head" second_of_double=false
#4 2026-12-07T21:56:03Z [move] えも？？ : scope=0 x=152 y=101 region="Head"
#5 2026-12-07T21:56:05Z [move] えも？？ : scope=0 x=167 y=98 region="Head"
#6 2026-12-07T21:56:06Z [move] えも？？ : scope=0 x=182 y=96 region="Head"
#7 2026-12-07T21:56:07Z [move] えも？？ : scope=0 x=197 y=98 region="Head"
#8 2026-12-07T21:56:08Z [move] えも？？ : scope=0 x=212 y=101 region="Head"
#9 2026-12-07T21:56:10Z [move] えも？？ : scope=0 x=197 y=98 region="Head"
#10 2026-12-07T21:56:11Z [move] えも？？ : scope=0 x=182 y=96 region="Head"
#11 2026-12-07T21:56:12Z [move] えも？？ : scope=0 x=167 y=98 region="Head"
#12 2026-12-07T21:56:14Z [move] えも？？ : scope=0 x=152 y=101 region="Head"
#13 2026-12-07T21:56:15Z [move] えも？？ : scope=0 x=167 y=98 region="Head"
#14 2026-12-07T21:56:16Z [move] えも？？ : scope=0 x=182 y=96 region="Head"
#15 2026-12-07T21:56:17Z [move] えも？？ : scope=0 x=197 y=98 region="Head"
#16 2026-12-07T21:56:18Z [move] えも？？ : scope=0 x=212 y=101 region="Head"
```

ゴーストへ送った同じ操作（ログの抜粋）:

```
21:55:59.814258Z TRACE kanade: SHIORI 送出 event="shiori_request" method=GET id=OnMouseMove references=["182", "96", "0", "0", "Head", "0", "mouse"] ...
21:56:00.003810Z TRACE kanade: SHIORI 送出 event="shiori_request" method=GET id=OnMouseUp references=["182", "96", "0", "0", "Head", "0", "mouse"] ...
21:56:00.007748Z TRACE kanade: SHIORI 送出 event="shiori_request" method=GET id=OnMouseClick references=["182", "96", "0", "0", "Head", "0", "mouse"] ...
21:56:03.549138Z TRACE kanade: SHIORI 送出 event="shiori_request" method=GET id=OnMouseMove references=["152", "101", "0", "0", "Head", "0", "mouse"] ...
```

- click と move の記録が返り、当たり判定の名前は `Head`（3.1・3.5）
- 記録の座標・ボタン・当たり判定の名前は、SHIORI へ送った `OnMouseClick`・`OnMouseMove` の Reference（x・y・`Head`）と同じ（3.8）
- 待ちの中でクリックの記録が返った（5.2・5.3）

### 片付け（run2）

- `raise_event OnClose` → `talk_done_quit`（21:56:37.773）→ `app_exit origin=KanadeStopped(Quit) closed=4` → `session_mark_cleared`。終了コード 0
- run2 全体で panic 0・ERROR 0
- 帯は消した（pid 20912）。外から止めたプロセスは無い

## まとめ

| 場面 | 結果 | 走り |
|---|---|---|
| A `script:` の選択肢 | 合格（`to_ghost=false`・`OnChoiceSelect`／`OnChoiceSelectEx` 0 件。押したのは開発者と見られる・上の注） | run2 |
| B 頭のクリック・なでる | 合格（click 1 件・move 14 件・すべて `region="Head"`・SHIORI へ送った値と一致） | run2 |
| C 何もせず待つ | 合格（8,463 ms で `(no responses)`・待ちの間もトークを再生し続けた） | run1 |
