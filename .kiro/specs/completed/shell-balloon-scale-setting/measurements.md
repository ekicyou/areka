# 実機の確かめ（7.2）の記録

## 走りの条件

- 日: 2026-12-17。排他テストの机を 2 回取り、合わせて 5 回起こした。
  - 1 回目（15:00 ごろ）: run1〜run3。画面がロックされた机で、操作は MCP だけ。
  - 2 回目（18:35 ごろ）: run4・run5。開発者がロックを解いた後の机で、MCP に加えて `tools/mouse-input.ps1` の `click`・`drag`・`shot` を使い、画面の全体を写した。
  - 5 回とも `raise_event OnClose` で終え、終了コードは 0（`app_exit origin=KanadeStopped(Quit)`・`session_mark_cleared`）。
- 機械: Windows 11 Pro 10.0.26300。主の画面 `\\.\DISPLAY1` は 2880×1800・作業域 `[0, 0, 2880, 1704]`・192 DPI（200%）。もう 1 枚の `\\.\DISPLAY2` は `-2560,195` から 2560×1600・144 DPI（150%）。emo2 は主の画面（192 DPI）に立った。
- 版: このワークツリーの debug 版の `target\debug\areka.exe`。SHIORI の仲介は `tools/sync-helpers.ps1` で x86・x64 を隣に置いた。
- 検体: `tools/sample-fetch.ps1` で取り寄せた emo2（バルーン `emo2-kakukaku`）。根は `target\scale-verify\root`、areka の置き場は `target\scale-verify\profile`。
- 起こし方: `doc/pasta-real-run.md` 4 節と同じ形で `--ghost <根>\ghost\emo2` を直に渡し、`RUST_LOG=info,areka_session::boot_resolve=debug,areka_input=debug`・`AREKA_APP_SMOKE_EXIT_MS=1800000`・`NO_COLOR=1`。
- 操作: 値の書きと読みは、どの回も MCP（`set_property`・`get_property`・`sakurascript`・`raise_event`・`dump_surface`・`dump_balloon`・`get_log`）で行った。押す・ドラッグ・画面の写しは run4・run5 だけで、`tools/mouse-input.ps1` を使った。
- 記録: `target\scale-verify\logs\run<N>.stdout.log`（ほかに `.stderr.log`・`.pid.txt`・`.exitcode.txt`）。
- 写し: `target\scale-verify\shots\run<N>\`。run1〜run3 は `dump_surface`・`dump_balloon` の絵で、倍率を掛ける前の絵。run4・run5 は主の画面の全体の写し（`screen-*.png`）。
- run1〜run3 では、画面の写しとマウスの操作ができなかった。`tools/mouse-input.ps1` の `shot` は `BitBlt failed (lasterr=5)`、`move`・`click` は `SendInput refused (lasterr=5; locked desktop or screen saver?)` で、3 回試して 3 回とも断られた。机の画面がロックか画面の保護の下にあったと見ている（`query user` のアイドル 17 時間 25 分）。

## まとめ

| 確かめたこと | 要件 | 答え |
|---|---|---|
| 排他テストの机を取り、実の emo2 を 192 DPI の画面で起こし、根と検体を `target\` の下に置く | 9.1 | 満たした（根は `target\scale-verify\root`、置き場は `target\scale-verify\profile`） |
| 100% → 150% → 100% と変え、150% のまま起動し直して、大きさ・位置・バルーン・当たり判定・`scaling`・イベントを記録と写しで確かめる | 9.2 | 満たした（変える流れは run1、起動し直しは run3、当たり判定と画面の写しは run4） |
| 100% → 150% で窓の大きさが 1.5 倍、下端の中央がその場 | 5.1, 5.2, 6.1 | 満たした |
| 隣り合う 2 体が隙間も重なりも無いまま | 6.3 | 満たした |
| `scaling` が `300,300`（DPI 200%・表示倍率 150%） | 7.6 | 満たした |
| `OnShellScaling` が窓ごとに 1 回、隠れたバルーンの `OnBalloonScaling` は出した時点で 1 回 | 7.1, 7.2, 7.4 | 満たした |
| 150% → 100% で起動したときの矩形にバイトまで同じに戻る | 5.6 | 満たした |
| 150% のまま起動し直すと、最初の絵から 150% で、動いている間に変えた結果と同じ矩形 | 4.1, 5.5, 6.2 | 満たした（run2 と run3） |
| 起動ではイベントを送らない | 7.5 | 満たした |
| 連携を切るとシェルだけ 300%、バルーンは 200% のまま、`OnBalloonScaling` は出ない | 9.3, 2.2, 7.3 | 満たした |
| 400%（上限で 200% に下げる）で落ちない、100% に下げると戻る | 1.6, 5.7 | 落ちないことと戻ることは満たした。描き直しに失敗したときの error の記録（GPU の上限を超える場合を含む）は、この走りでは起きていない。その枝はクレートのテストが受け持つ |
| バルーンの文字 | 5.2 | 満たした（run4 の画面の写しで、150% の枠に文字がにじまずに入った） |
| なでた所の当たり判定の名前 | 6.7 | 満たした（run4。100% と 150% で、描く倍率で拡げた頭の所が `Head`） |
| バルーンをドラッグした後の変わりと次の起動の位置 | 6.5 | 満たした（run4・run5） |

要件との食い違いは無かった。run1〜run3 で測れなかった 3 つ（当たり判定の名前・バルーンのドラッグ・画面の写し）は、画面のロックが解けた後の run4・run5 で測った。

## run1（空の記憶からの起動・pid 15292）

### 起動（100%）

- 記録: `display_scaling_loaded ghost="えも？？" shell=100 balloon_sync=true`。
- 矩形（`get_property`）: `scope(0)` `2116,610,2880,1704`（764×1094）・`scope(1)` `1444,904,2116,1704`（672×800）・`balloon.scope(0)` `1848,352,2648,800`（800×448）・`balloon.scope(1)` `1736,754,2312,1160`。`scaling` は `200,200`。`areka.scaling.shell` は `100`、`areka.scaling.balloonsync` は `true`（既定）。
- 写し: `shots\run1\balloon0-100.png`。

### 100% → 150%

- 答え: `OK:written to the ghost layer`。
- 記録:
  - `display_scaling_changed shell_before=100 shell_after=150`
  - `scale_event_raised id="OnShellScaling" scope=0 before=200 after=300`
  - `scale_event_raised id="OnShellScaling" scope=1 before=200 after=300`
- 矩形:
  - `scope(0)` `1925,63,3071,1704`（1146×1641＝764×1.5・1094×1.5）。下端の中央は 2498 のまま。
  - `scope(1)` `917,504,1925,1704`（1008×1200）。右の辺が `scope(0)` の左の辺 1925 に付いたまま。
  - `balloon.scope(0)` `1523,0,2723,672`（1200×672）。
  - `scope(0).scaling` と `scope(1).scaling` は `300,300`。
- バルーンは隠れていた（`get_status` が `balloon(0=0/1=0)`）。そのため `OnBalloonScaling` はすぐには出ず、`balloon.scope(0).scaling` は `200,200` のままだった。台本で話させると、出した時点で次の 2 行が出て、`balloon.scope(0).scaling` は `300,300` になった（要件 7.4 のとおり）。
  - `scale_event_raised id="OnBalloonScaling" scope=0 before=200 after=300`
  - `scale_event_raised id="OnBalloonScaling" scope=1 before=200 after=300`
- 写し: `shots\run1\balloon0-150.png`（台本の文字「倍率150の確かめ。」が折り返さずに入った）。
- 出したときの `balloon.scope(0)` は `1445,0,2645,672` で、隠れていた間に読んだ `1523` と違った。このとき emo2 自身が倍率のイベントの返事で面を替えていた（面 0 の吹き出しつきの絵 434×687）。キャラクターの窓の大きさが変わったので、それに合わせて付け直したと見ている。

### 150% → 100%

- 矩形は起動のときと同じ値に戻った（`2116,610,2880,1704`・`1444,904,2116,1704`・`1848,352,2648,800`・`1736,754,2312,1160`、`scaling` は `200,200`）。
- 記録: `OnShellScaling` が scope 0・1 で `before=300 after=200`。見えていた scope 0 のバルーンの `OnBalloonScaling` は同じフレームで出て、scope 1 は 1.3 秒後に出した時点で出た。

### 連携を切る（100% で `balloonsync=false`、続けて 150%）

- 記録:
  - 切ったとき: `display_scaling_changed shell_before=100 shell_after=100 balloon_sync_before=true balloon_sync_after=false`。イベントは無い（要件 7.3）。
  - 150% にしたとき: `OnShellScaling` だけが scope 0・1 で `before=200 after=300`。`OnBalloonScaling` は出ていない。
- 矩形: `scope(0).scaling` は `300,300`、`balloon.scope(0).scaling` は `200,200`。`balloon.scope(0)` は `1579,0,2379,448` で、800×448 は 200% の大きさのまま。
- 重なりと離れ: バルーンの左の辺はキャラクターの左の辺から −268（1579 − 1847）で、100% のときの −268（1848 − 2116）と同じだった。y は画面の上の外に出るので 0 に寄せた。作者の位置の決まりのとおり。
- `scope(0)` は `1847,-357,3149,1704`（1302×2061）。emo2 が面 0 の吹き出しつきの絵（434×687、写し `shots\run1\surface0-150-syncoff.png`）に替えていたので、その 3 倍の大きさになる。下端の中央は 2498 のまま。

### 上限に近い値（`balloonsync=true` に戻して 400%）

- 記録:
  - 戻したとき: `OnBalloonScaling` が scope 0・1 で `before=200 after=300`。
  - 400% にしたとき: `display_zoom_capped scope=0 remembered=400 applied=200 screen_scale=200` と同じ行が scope 1 にも出た。その後 `OnShellScaling` と `OnBalloonScaling` が scope 0・1 で `before=300 after=400`。
- 矩形:
  - `scope(0)` `1630,-1044,3366,1704`（1736×2748＝434×4・687×4）。
  - `balloon.scope(0)` `1094,0,2694,896`（1600×896）。
  - `scaling` は `400,400`。`areka.scaling.shell` は覚えた `400` のまま。
- 落ちていない。プロセスは動き続け、作業メモリは約 444 MB だった。記録に ERROR と panic は 0 行。
- 要件 5.7 のうち、この走りで示せたのは「上限の値で落ちないこと」と「値を下げると戻ること」だけ。いちばん大きい面は 1736×2748 で、描き直しは失敗せず、失敗したときの error の記録の枝（GPU の上限を超える場合を含む）は通っていない。その枝はクレートのテストで確かめている。
- 100% に下げると、`scope(0)` は `2064,330,2932,1704`（868×1374＝434×2）、`scaling` は `200,200` になった。`balloon.scope(0)` は `1796,72,2596,520` で、キャラクターから見た位置（-268, -258）は起動のときと同じ。`balloon.scope(1)` も同じく（292, -150）だった。
- 写し: `shots\run1\surface0-100-after400.png`。

### 150% に戻してから終わる

- `scope(0)` は `1847,-357,3149,1704`、`scope(1)` は `917,504,1925,1704`。同じ面で先に 150% にしたときと同じ矩形で、行って戻っても変わらない。
- `raise_event OnClose` の後、終了コード 0。

## run2（記憶を消してしまった起動・pid 33944）

- 準備の誤り: 根を作り直すときに、ゴーストのフォルダの中の areka の記憶（`ghost\master\profile\areka`）まで消した。そのため `display_scaling_loaded shell=100`・`OnFirstBoot` で起きた。表示倍率と位置は、`AREKA_PROFILE_DIR` ではなくゴーストのフォルダの中に覚えている。製品の食い違いではない。
- この回では、100% で起こして 150% に変えた結果だけを取った（面 1000）。
  - `scope(0)` `1925,63,3071,1704`・`scope(1)` `917,504,1925,1704`
  - `balloon.scope(0)` `1523,0,2723,672`・`balloon.scope(1)` `1355,279,2219,888`
  - 写し: `shots\run2\surface1000-150.png`
- `OnClose` で終えて終了コード 0。根を作り直さずに run3 を起こした。

## run3（150% を覚えたまま起動し直す・pid 39340）

- 記録:
  - `display_scaling_loaded ghost="えも？？" shell=150 balloon_sync=true`
  - `merge_scope restore scope=0 anchor=Bottom saved_win_x=Some(2498) saved_win_y=Some(610) ... char_w=1302 char_h=2061 ...`
  - `merge_scope restore scope=1 anchor=Bottom saved_win_x=Some(1780) saved_win_y=Some(904) ... char_w=1008 char_h=1200 ...`
  - 起動のイベントは `OnBoot`。
- 矩形: `scope(0)` `1925,63,3071,1704`・`scope(1)` `917,504,1925,1704`・`balloon.scope(0)` `1523,0,2723,672`・`balloon.scope(1)` `1355,279,2219,888`。run2 で動いている間に変えた結果と、4 つとも同じ値（要件 5.5・6.2・6.3）。`scaling` は `scope(0)` も `balloon.scope(1)` も `300,300`。
- 最初の絵から 150% で、100% の大きさで出た時点は無い（`restore` の時点で 150% の大きさ）。
- 起動の間も、最初にバルーンを出した後も、`scale_event_raised` は 0 行（要件 7.5）。
- 台本の文字「起動し直した150の確かめ。」はバルーン `1523,0,2723,672` に出た。写し: `shots\run3\surface1000-150-boot.png`・`shots\run3\balloon0-150-boot.png`。
- `OnClose` で終えて終了コード 0。

## 気づいたこと（要件との食い違いではない）

- 大きな倍率でキャラクターの窓が作業域より高くなる。そのため、バルーンの付く位置が画面の上の外になり、`[visibility-guard] NearestFallback`・`HiddenAfterClampX` の warn が出て、上の辺 0 に寄せた。run1 で 10 行、run2 で 1 行、run3 で 0 行。寄せは今の決まりのとおりで、`get_log` の error の種別にはこの warn も並ぶ。
- `display_zoom_capped` は 1 つのスコープで 2 行出た（キャラクターの窓とバルーンの窓）。行の欄にはどちらの窓かが無く、同じ文の 2 行に見える。
- 150% で `scope(0)` の右の辺が 3071 になり、作業域の右の辺 2880 を越えた。下端の中央を保つ決まり（要件 6.1）による。見えなくなる位置ではないので、寄せていない。
- 400% から 100% に戻したとき、2 体の間に 307 画素の隙間ができた。間の 150% で emo2 が自分で大きい面に替え、2 体が 78 画素重なっていた。重なっていた組は動かさない決まり（要件 6.3）のとおりで、倍率の変わりから出た隙間ではない。

## run4（画面のロックを解いた後・150% を覚えたまま起動・pid 24776）

- 条件: 同じ日の 18:35 ごろ、開発者が画面のロックを解いた後に、排他テストの机でもう一度回した。根とゴーストのフォルダの中の記憶は run3 のまま残した（作り直していない）。起動の前に `mouse-input.ps1 -Action shot` が通ることを確かめた（`ok shot`）。
- 記録: `display_scaling_loaded shell=150 balloon_sync=true`。

### なでた所の当たり判定の名前（要件 6.7）

- 頭は面 1000 の `collision0,93,62,271,130,Head`。
- 100% にして（`scope(0)` `2116,610,2880,1704`・描く倍率 200%）、頭の中央 `(2480, 802)`＝`2116 + 182×2`・`610 + 96×2` を押した。記録は `mouse_event_sent id="OnMouseUp" scope=0 region="Head"` と `id="OnMouseClick" ... region="Head"`。
- 150% にして（`scope(0)` `1925,63,3071,1704`・描く倍率 300%）、バルーンを `\0\b[-1]\1\b[-1]` で隠し、頭の中央 `(2471, 351)`＝`1925 + 182×3`・`63 + 96×3` を押した。記録は `region="Head"`。
- 150% のまま、100% のときの頭の点 `(2480, 802)` を押すと、`region` の無い `OnMouseClick` になった。絵の上では y＝(802−63)÷3≒246 で、頭（62〜130）と胸（270〜326）の間に当たる。当たり判定は描く倍率に合わせて動き、絵の同じ所が同じ名前になる。

### バルーンのドラッグと表示倍率の変わり（要件 6.5）

- 150% で台本「ドラッグの確かめ。」を出し、`balloon.scope(0)` `1523,0,2723,672` を `(1900, 300)` から `(1600, 600)` へドラッグした（`mouse-input.ps1 -Action drag`・30 歩）。
- ドラッグ後は `balloon.scope(0)` `1223,300,2423,972`。記録は `balloon DragEnd 保存 ... balloon_x=1223 balloon_y=300 char_x=1925 char_y=63 offset_tl_x=-702 offset_tl_y=237 ... persist_x=-702 persist_y=237 char_w=1146 char_h=1641`。
- 100% に下げると `scope(0)` `2116,610,2880,1704`・`balloon.scope(0)` `1648,768,2448,1216`。キャラクターからのずれは（−468, 158）で、（−702, 237）× 200/300 とちょうど同じ比。
- 写し: `shots\run4\screen-150-dragged.png`（150% の枠に文字が大きく入り、ドラッグした位置に出ている）・`shots\run4\screen-100-dragged.png`。
- `OnClose` で終えて終了コード 0。ERROR と panic は 0 行。

### 画面の写し

- `shots\run4\screen-100.png`（100%・起動の台詞の 2 つのバルーン）・`shots\run4\screen-150.png`（150%・バルーンを隠した後）・`shots\run4\screen-150-dragged.png`・`shots\run4\screen-100-dragged.png`。いずれも主の画面の全体（`0,0`〜`2880,1800` の物理画素）。
- 150% では `scope(0)` の右の辺が画面の右の外に出る（下端の中央を保つ決まり。上の「気づいたこと」の 3 つ目）。

## run5（ドラッグの後に起動し直す・pid 6316）

- 根と記憶は run4 のまま。
- 記録:
  - `display_scaling_loaded shell=100 balloon_sync=true`
  - `merge_scope restore scope=0 anchor=Bottom saved_win_x=Some(2498) saved_win_y=Some(610) ... saved_off_x=Some(-702) saved_off_y=Some(237) balloon_off_x=-468 balloon_off_y=158`
  - 覚えたずれ（150% で測った量）を、測ったときの表示倍率から今の倍率へ直して使っている。
- 矩形: `scope(0)` `2116,610,2880,1704`・`balloon.scope(0)` `1648,768,2448,1216`。run4 で 100% に下げた後の位置と同じ。
- 写し: `shots\run5\screen-100-boot.png`。
- `OnClose` で終えて終了コード 0。ERROR と panic は 0 行。
