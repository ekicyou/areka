# ghost-call 実機の確かめ（2026-12-07）

## 走り

- 試験: `crates/areka/tests/ghost_call_real_run.rs`（`AREKA_GHOST_CALL_REAL_RUN=1`・排他テストの机を持ち、画面のロックが無い間に 1 回）
- コマンド: `$env:AREKA_GHOST_CALL_REAL_RUN='1'; cargo test -p areka --test ghost_call_real_run -- --nocapture`
- 結果: **緑**（1 passed・62.6 秒・終わり方 `UserClose`・終了コード 0）
- 根: emo2 の検体に、写し `ghost\emo2b`（名 `emo2b`）と `ghost\emo2c`（名 `emo2c`）を足したもの。emo2（名 `えも？？`）だけを起こす。
- 記録の段: `info,kanade=trace,areka_session::ghost_call=debug,areka_session::ghost_call_progress=debug,areka_session::other_ghost_notice=debug,areka_session::seat_arrival=debug,areka_runtime::call_cue=debug,areka::menu=debug`
- 証拠の置き場（作業場の `target\gc-signoff\`）: `judgments.txt`・`steps.txt`・`run.log`

## 確かめた結果

| 判定 | 要件 | 結果 |
|---|---|---|
| 1 回目 emo2→emo2b: 受け付け → OnGhostCalling → 起動 → OnGhostCallComplete → OnOtherGhostBooted（受け手なし）の順 | 2.2, 6.1, 6.2 | PASS |
| 2 回目 emo2→emo2c: 同じ順・OnOtherGhostBooted が emo2b へ届く | 2.2, 6.1, 6.2, 6.3 | PASS |
| メニュー「他のゴーストを呼ぶ」: 動いているゴースト（えも？？・emo2b）に印と灰色、動いていない emo2c は印なしで選べる | 1.3 | PASS |

メニューは、キャラクターの窓を `SendInput` で右クリックして出した。出ている popup（`#32768`）の HMENU を `MN_GETHMENU` で取り、`GetMenuState` で各項目の印と灰色を読んだ。読み終えたら Esc で閉じた。

## 記録の該当の行

1 回目（2 体なので周りの受け手は無い）:

```
18:56:43.374718 INFO  ghost_call_requested caller=1 ghost="えも？？" to=emo2b raise_event=true origin="automatic"
18:56:43.374870 TRACE shiori_request method=GET id=OnGhostCalling
18:56:44.275583 INFO  ghost_call_booted caller=1 ghost="えも？？" to=emo2b origin="automatic" seat=2
18:57:01.972348 DEBUG other_ghost_notice_sent notice="OnGhostCallComplete" seat=1 ghost=えも？？
18:57:01.972387 DEBUG other_ghost_notice_none notice="OnOtherGhostBooted"
```

メニュー:

```
18:57:02.350634 INFO  menu_shown scope=0 items=18
他のゴーストを呼ぶ: えも？？ checked=true grayed=true / emo2b checked=true grayed=true / emo2c checked=false grayed=false
18:57:02.923930 DEBUG menu_dismissed scope=0
```

2 回目（周りの emo2b へ OnOtherGhostBooted）:

```
18:57:03.072808 INFO  ghost_call_requested caller=1 ghost="えも？？" to=emo2c raise_event=true origin="automatic"
18:57:03.072875 TRACE shiori_request method=GET id=OnGhostCalling
18:57:03.664157 INFO  ghost_call_booted caller=1 ghost="えも？？" to=emo2c origin="automatic" seat=3
18:57:21.172293 DEBUG other_ghost_notice_sent notice="OnGhostCallComplete" seat=1 ghost=えも？？
18:57:21.172356 DEBUG other_ghost_notice_sent notice="OnOtherGhostBooted" seat=2 ghost=emo2b
```

後片付け（呼ばれた 2 体を `\-` で降ろし、残った emo2 を利用者と同じ閉じ方で閉じた）:

```
18:57:21.324162 INFO  seat_unseated seat=3 ghost=emo2c how=ScriptEnd clean=true
18:57:21.460220 INFO  seat_unseated seat=2 ghost=emo2b how=ScriptEnd clean=true
```

## あわせて回した試験

`cargo test -p areka --test startup_install_real_run`: 緑（2 passed・28.6 秒・2026-12-07）。

`--install`＋`--option callghost` で、起動の後に起動の席から 2 体目を呼ぶ形を確かめた。記録に `startup_callghost_requested`・`ghost_call_booted`・`OnGhostCallComplete`・`seat_unseated` が出て、終わり方は `UserClose`。

2 体が動くと閉じる知らせ 1 回で降りるのは 1 席だけなので、この試験も呼ばれた席を `\-` で先に降ろしてから閉じる。
