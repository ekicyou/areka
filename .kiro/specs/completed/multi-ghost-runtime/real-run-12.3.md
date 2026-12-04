# 実機の確かめ（タスク 12.3）

2026-12-04、`areka.exe --test-extra-ghost` で 2 体を起こし、記録の `seat` の欄を grep で読んだ。

## 走らせ方

- 根: ワークツリーの `target\mgr123`（`nar-sample-path` で展開した emo2 と claudia を写し、debug 版の `areka.exe` と `areka-shiori-host.x86.exe`・`areka-shiori-host.x64.exe` を置いた）。記憶（`profile`・各ゴーストの `profile\areka`）は起動の前に消した。
- 1 体目は emo2（pasta）、2 体目は claudia（pasta でない）。
- 起動: `areka.exe "<根>\ghost\emo2" --test-extra-ghost "<根>\ghost\claudia"`（パスは絶対パス）
- 環境: `AREKA_APP_SMOKE_EXIT_MS=60000`・`AREKA_ROOT`・`AREKA_PROFILE_DIR`・`TMP` は根の下。`RUST_LOG=info,areka=debug,areka_session=debug,areka_runtime=debug,areka_input=trace,areka_placement=debug,areka_kanade=debug`
- 起動の前に `127.0.0.1:9276` を握るものが無いことを確かめた。
- 結果: 自動終了で `exit=0`。記録は 16,021 行・ERROR は 0 行。`seat=` を持つ行は 78 行（`seat=1` 28 行・`seat=2` 50 行）。

## 起動（2 つの席）

`grep -nE '本物のゴースト窓を開きました|extra_seat_booted|INFO areka_runtime::frame::attach' run.log`

```
114:  INFO areka_session::ghost_seat_extra: 検査用の入口でゴーストを起こした event="extra_seat_booted" seat=2 ghost=<根>\ghost\claudia
119:  INFO areka_session::ghost_session: 本物のゴースト窓を開きました（…） seat=1 ghost="えも？？" scopes=[0, 1]
124:  INFO areka_session::ghost_session: 本物のゴースト窓を開きました（…） seat=2 ghost="悪役令嬢クローディア" scopes=[0, 1]
179:  INFO areka_runtime::frame::attach: runtime attach: 装着計画を実行（…） seat=1 ghost="えも？？" planned=2 attached=2 missing=0 unused=0
210:  INFO areka_runtime::frame::attach: runtime attach: 装着計画を実行（…） seat=2 ghost="悪役令嬢クローディア" planned=2 attached=2 missing=0 unused=0
```

## 台本の再生

`grep -nE 'ghost_switch_done|balloon_status_reported|boot_talk' run.log`（抜粋）

```
219:  INFO actor{actor=kanade}: kanade: 起動グリーティングを再生起動 event="boot_talk" talk_id=1
225: DEBUG areka_session::ghost_switch::notice: … event="ghost_switch_done" seat=1 ghost="えも？？" stage=None
488: DEBUG areka_runtime::frame::status_report: … event="balloon_status_reported" seat=1 ghost="えも？？" bindings=[BalloonBinding { character_id: 0, balloon_id: 0 }]
495:  INFO actor{actor=kanade}: kanade: 起動グリーティングを再生起動 event="boot_talk" talk_id=1
502: DEBUG areka_session::ghost_switch::notice: … event="ghost_switch_done" seat=2 ghost="悪役令嬢クローディア" stage=None
7667: DEBUG areka_runtime::frame::status_report: … event="balloon_status_reported" seat=2 ghost="悪役令嬢クローディア" bindings=[BalloonBinding { character_id: 1, balloon_id: 0 }]
```

`balloon_status_reported` は `seat=1` 5 行・`seat=2` 9 行で、席ごとに分かれる。kanade の `boot_talk` の行は 2 体分出るが、kanade の行には `seat` の欄が無い（12.1 で kanade の行は対象の外とした）。

## 入力

撫での道具（`.kiro/specs/completed/hit-id-pass/real-machine-drive.ps1`）は、自身の Per-Monitor v2 の確かめで止まり、SendInput を 1 件も送らなかった。記録にはそれとは別の画面の上のマウスの操作が残っており、席ごとに分かれている。

`grep -nE 'mouse_click_not_sent|choice_click_rejected|cursor_answer' run.log`（抜粋）

```
6719: DEBUG areka_input::char_watch::cursor_answer: キャラクターの窓のカーソルの形を選び直した seat=1 ghost="えも？？" scope=0 scene="Arrow" …
7546:  INFO areka_input::click: 解放をクリックにしない event="mouse_click_not_sent" seat=2 ghost="悪役令嬢クローディア" reason="drag" scope=1 button="0"
9297:  INFO areka_input::click: 解放をクリックにしない event="mouse_click_not_sent" seat=2 ghost="悪役令嬢クローディア" reason="drag" scope=0 button="0"
11469: DEBUG areka_input::balloon::pressed: クリック確定を棄却（非表示中 or 非ヒット）: 非発行 event="choice_click_rejected" seat=2 ghost="悪役令嬢クローディア" scope=0 reason="inactive"
```

## 終了（全部の席が降りる）

`grep -nE 'app_exit|seat_shut_down' run.log`

```
15980:  INFO areka_session::app_exit: [quit_app] 全窓を閉じ、終了を指示した event="app_exit" origin=Smoke closed=8
15993:  INFO areka_session::ghost_seats_shutdown: アプリの終わりに席のゴーストを降ろした event="seat_shut_down" seat=1 ghost=えも？？ reason="user" path="force_quit" shiori_cut=false
16000:  INFO areka_session::ghost_seats_shutdown: アプリの終わりに席のゴーストを降ろした event="seat_shut_down" seat=2 ghost=悪役令嬢クローディア reason="user" path="force_quit" shiori_cut=false
```

`seat_shut_down_failed` は 0 行。2 つの席とも降り、プロセスは `exit=0` で終わった。

## 気づいたこと（直していない）

- 2 つの席とも `path="force_quit"` で降りている（kanade の `force_quit` の WARN が 2 行）。自動終了（`origin=Smoke`）の経路でこの道を通るのが正しいかは確かめていない。
- `seat_shut_down` と `extra_seat_booted` の `ghost` の値は引用符が無い（`%` の書式）。ほかの行は `ghost="…"`。`ghost=` を読む `.ps1` は無い（`log-field-check.md`）ので読み手は壊れない。
