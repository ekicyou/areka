# 実機の確かめ（7.2）の記録

## 走りの条件

- 日: 2026-12-17。排他テストの机で 1 回（run1〜run3 の 3 回の起動）。
- 機械: Windows 11 Pro 10.0.26300。主の画面 `\\.\DISPLAY1` は 2880×1800・作業域 `[0, 0, 2880, 1704]`・192 DPI（200%）。もう 1 枚の `\\.\DISPLAY2` は `-2560,195` から 2560×1600・144 DPI（150%）。emo2 は主の画面（192 DPI）に立った。
- 版: このワークツリーの debug 版の `target\debug\areka.exe`。SHIORI の仲介は `tools/sync-helpers.ps1` で x86・x64 を隣に置いた。
- 検体: `tools/sample-fetch.ps1` で取り寄せた emo2（バルーン `emo2-kakukaku`）。根は `target\scale-verify\root`、areka の置き場は `target\scale-verify\profile`。
- 起こし方: `doc/pasta-real-run.md` 4 節と同じ形で `--ghost <根>\ghost\emo2` を直に渡し、`RUST_LOG=info,areka_session::boot_resolve=debug,areka_input=debug`・`AREKA_APP_SMOKE_EXIT_MS=1800000`・`NO_COLOR=1`。
- 操作: MCP（`set_property`・`get_property`・`sakurascript`・`raise_event`・`dump_surface`・`dump_balloon`・`get_log`）だけで行った。終わりは `raise_event OnClose` で、3 回とも終了コード 0（`app_exit origin=KanadeStopped(Quit)`・`session_mark_cleared`）。
- 記録: `target\scale-verify\logs\run<N>.stdout.log`（ほかに `.stderr.log`・`.pid.txt`・`.exitcode.txt`）。
- 写し: `target\scale-verify\shots\run<N>\`。`dump_surface`・`dump_balloon` の絵で、倍率を掛ける前の絵。
- 画面の写しとマウスの操作は、できなかった。`tools/mouse-input.ps1` の `shot` は `BitBlt failed (lasterr=5)`、`move`・`click` は `SendInput refused (lasterr=5; locked desktop or screen saver?)` で、3 回試して 3 回とも断られた。机の画面がロックか画面の保護の下にあったと見ている（`query user` のアイドル 17 時間 25 分）。

## まとめ

| 確かめたこと | 要件 | 答え |
|---|---|---|
| 100% → 150% で窓の大きさが 1.5 倍、下端の中央がその場 | 5.1, 5.2, 6.1 | 満たした |
| 隣り合う 2 体が隙間も重なりも無いまま | 6.3 | 満たした |
| `scaling` が `300,300`（DPI 200%・表示倍率 150%） | 7.6 | 満たした |
| `OnShellScaling` が窓ごとに 1 回、隠れたバルーンの `OnBalloonScaling` は出した時点で 1 回 | 7.1, 7.2, 7.4 | 満たした |
| 150% → 100% で起動したときの矩形にバイトまで同じに戻る | 5.6 | 満たした |
| 150% のまま起動し直すと、最初の絵から 150% で、動いている間に変えた結果と同じ矩形 | 4.1, 5.5, 6.2 | 満たした（run2 と run3） |
| 起動ではイベントを送らない | 7.5 | 満たした |
| 連携を切るとシェルだけ 300%、バルーンは 200% のまま、`OnBalloonScaling` は出ない | 9.3, 2.2, 7.3 | 満たした |
| 400%（上限で 200% に下げる）で落ちない、100% に下げると戻る | 1.6, 5.7 | 満たした |
| バルーンの文字 | 5.2 | 新しい倍率で描き直したことは記録で確かめた。画面の上の文字は写せていない |
| なでた所の当たり判定の名前 | 6.7 | **測れていない**（マウスの操作を断られた） |
| バルーンをドラッグした後の変わりと次の起動の位置 | 6.5 | **測れていない**（マウスの操作を断られた） |
| 画面の写し | 9.2 | **撮れていない**（BitBlt を断られた）。MCP の絵と矩形で代えた |

要件との食い違いは、測れたものの中には無かった。測れていない 3 つ（当たり判定の名前・バルーンのドラッグ・画面の写し）は、画面のロックが解けた机でもう一度回す必要がある。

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

## もう一度回すもの

画面のロックが解けた机で、次の 3 つを回す。

1. 150% で頭（`collision0,93,62,271,130,Head` を描く倍率で拡げた所の中央）を押し、`mouse_event_sent region="Head"` を見る。100% でも同じことをする。
2. バルーンをドラッグした後に表示倍率を変え、ずらした量が 1.5 倍になることを確かめる。次の起動の位置も確かめる。
3. 100%・150%・100% の画面の写しを撮る。
