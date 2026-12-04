# 記録の欄の確かめ（タスク 12.1）

席に関わる本体の側の記録の行へ `seat` と `ghost` の欄を足しても、実機の確かめの道具と性能の道具の `.ps1` の読みが変わらないことの確かめ。

## 確かめた範囲

`tools/**/*.ps1`（33 本）と `.kiro/specs/completed/**/*.ps1`（27 本）の全部。`\u{XXXX}` で書かれた日本語は解いて読んだ（`tools/package.ps1`・`tools/load-flake.ps1`・`tools/perf/*` の `$LOG_MARKER_*` と `-match` の文字列）。調べ方は、各 `.ps1` の `Contains`・`-match`・`-like`・`-Pattern`・`WaitFor`・`Has`・`Select-String` と `LOG_MARKER_*` の定義を洗い出し、字面で記録の行を読んでいる文字列を拾い出した。

## `.ps1` が字面で読む記録の行

| 読み手 | 読む字面（記録の行） | 読み方 |
| --- | --- | --- |
| `tools/package.ps1`（パッケージの確かめ） | `smoke 自動 close ゲート有効`・`本物のゴースト窓を開きました`・`SHIORI が動かなくなりました`・`event="connect_failed"`・`event="helper_exited"`・`起動グリーティングを再生起動`・`smoke 自動 close: ゴースト窓を despawn しました`・`バルーンを決めました` と同じ行の `route=Companion`・`\balloon\emo2-kakukaku` | 行の部分一致（`Contains`） |
| `tools/perf/invoke-perf-run.ps1` | `smoke 自動 close ゲート有効` | `Select-String -SimpleMatch` |
| `tools/perf/invoke-followup-checks.ps1` | `apply\(ShowSurface\): 表示・マスクを更新`・`kind=msg msg=WM_DPICHANGED`（wintf の行） | 正規表現の部分一致 |
| `tools/load-flake.ps1` | `sample-ghost-kit:`・`os error 5`・`待ちの打ち切り` で始まる文 | 部分一致 |
| 完了済み spec の `real-machine-run.ps1` 群 | `event="steady_talk" `（後ろに空白）・`event="steady_talk_done"`・`event="?choice_waiting_established`・`choice_resolved`・`choice_timeout_cancelled`・`choice_selected`・`balloon_break_accepted`・`move_applied`・`reset_pos_menu_outcome`・`(boot_talk_done\|steady_talk_done\|talk_done)`・`event="app_exit"` と `origin=Smoke`・`event="?choice_hover_inject"? .*ordinal=(None\|Some\((\d+)\))`・`event=…\s.*ordinal=…`・`id=OnFirstBoot\|id=OnBoot`・`visible=true`・`self_alpha:`／`shell:`／`bake:`／`seriko:` で始まる文と `kind=`・`scope="0"`・`part=10(\s\|$)`・`target_id=TargetId(0)`・`surface_id=(\d+)`・`MCP: …` | 部分一致・`event=` の語の前方一致・`Field $line 'key'`（`(?:^\|\s)key=値` を取る） |
| 同上（行の水準） | `^\S+\s+ERROR\s`・`^\S+\s+WARN\s`・`^\S+\s+(TRACE\|DEBUG\|INFO\|WARN\|ERROR)\s` | 行頭の水準の語 |
| `signoff-*.ps1`（z 順） | `[zorder-pair] owner-established`・`fix`・`skip`（wintf の行） | 部分一致 |

## 欄を足しても読みが変わらない理由

1. 足す欄は `seat`（席の番号）と `ghost`（`seat_ghost_name` が引くゴーストの名前）の 2 つだけで、文の語・`event` の名前・水準は変えない。上の表の字面は文の語・`event="…"`・既存の欄（`kind`・`scope`・`part`・`route`・`origin`・`ordinal`・`target_id`・`surface_id`）で、どれも消えず、並びも変わらない（既存の欄の順は動かさず、`event="…",` の直後か、`event` の無い行では欄の並びの先頭（`target:` があればその直後）へ `seat`・`ghost` の順で足す）。
2. 読み手は「`event="…"` の直後の空白」「`event=… .*ordinal=…` の途中の任意の文字」「`part=10` の直後の空白または行末」のように後ろに続く欄を許す形で書かれている。足す欄は `event="…"` の後ろに空白を挟んで入るだけなので、`event="steady_talk" `（後ろに空白）や `ordinal=` までの `.*` の読みは保たれる。
3. `Field`（`(?:^|\s)key=`）が取る鍵は `kind` などで、`seat` を鍵に取る読み手は無い。`seat=` や `ghost=` を探す・数える・読む `.ps1` は 0 本（`seat`・`ghost=` の字面を grep して確かめた。`tools/perf/perf-loop.selftest.ps1` の `ghost=C:\x=y\z` は鍵値の行を解く道具の自己試験の入力で、記録の行ではない）。
4. `seat` の値は数（`seat=3`）。席が `Option` の行も `GhostSeatId::get` で数に直して渡すので `seat=3` と出て、席が無いときは欄ごと出ない。`ghost` は文字列をそのまま渡すので引用符つき（`ghost="emo2"`、名前の無い席は `ghost=""`）で出て、名前に空白があっても引用符の中に収まる。`ghost=` を読む `.ps1` は 0 本で、`Field`（`\S+` で値を取る）が `ghost` を鍵に取ることも無いので、引用符つきの値で崩れる読み手は無い。
5. wintf（`[zorder-pair]`・`kind=msg msg=WM_DPICHANGED`）・kanade・SHIORI・プロパティのスレッドの行は触っていない。
6. `app_exit`（`origin=Smoke`）・`smoke 自動 close` の行・`boot_talk`・`steady_talk`・`choice_*` の行・`main.rs` の記録の行は、席に関わらない（プロセス全体の出来事）か本タスクの対象の行に該当しないので、欄を足していない。`move_applied` は `event=` の前方一致だけを読まれ、`seat` は `event` の直後に入るので読みは変わらない。

結論: 欄の追加で読みが変わる `.ps1` は無い。

## 欄を足した行の確かめ

`crates/areka`・`areka-session`・`areka-runtime`・`areka-input`・`areka-placement` の `src`（テスト用の兄弟を除く）の `info!`／`warn!`／`error!`／`debug!` のうち、同じ関数に席（`seat`）の束縛があるのに `seat` の欄の無い行を、構文を数える小さな走査（ブレースの対応を取って 1 回の呼び出しを切り出す）で洗い出し、`event` の直後（`event` の無い行は先頭、`target:` があればその直後）へ足した。足した後は `cargo build --workspace --tests --examples` が通ること（席の束縛が見える所だけに残る）で範囲を確かめた。`Option` の席は `seat = seat.map(GhostSeatId::get)`・`ghost = seat.map_or("", |s| seat_ghost_name(world, s))` の形にした。`world` を借りたまま記録する所（書き換えの借用と重なる所・閉包の中）は、借用の前に `let ghost = seat_ghost_name(world, seat).to_owned();` を取って渡した。

回帰の確かめ: `crates/areka-placement/src/reset_pos_tests.rs` の `scope_without_size_is_left_out_and_rest_is_solved` が、`reset_window_pos_skipped` の記録の行が `seat` と `ghost`（席の名前 `emo2`）の欄を持つことを確かめる。

## `seat` だけで `ghost` を載せなかった所

本体の側の crate（`areka`・`areka-session`・`areka-runtime`・`areka-input`）はどれも `areka-placement` に依る（`seat_ghost_name` を引ける）ので、crate の依る向きで載せられない所は無い。`world` に届かない所だけが席だけになる。

- `crates/areka-input/src/user_break.rs` の `drain_seat`（`no_user_break_leave_outside`）: 受け取るのは席の表から借りた `UserBreakWiring` だけで `World` を持たない。毎巡の入力の段で走るので、名前を毎巡写して渡すこともしない。

`crates/areka-runtime/src/frame/window_state.rs` の記録の行の `ghost` は、もとからある欄（その席のゴーストのフォルダの名・無ければ `-`）で、`seat_ghost_name` の引く席の名前ではない。同じ呼び出しに `ghost` を 2 つ並べないよう、ここでは `seat` だけを足した。足した後の差分の全部の記録の呼び出しで、`seat` と `ghost` が 1 回の呼び出しに 2 度出ないことを同じ走査で確かめた。

## 2 つめの部（8.x の統合の後）

1 つめの部で並走の枝との重なりを避けて残した、切り替え・読み直し・終了・メニューの枠のファイルへ、同じ決まりで欄を足した。

### 欄を足した行

- `crates/areka-session/src/ghost_quit.rs`: `ghost_quit`（`ghost` を足す）・`ghost_quit_no_windows`
- `crates/areka-session/src/ghost_session.rs`: `本物のゴースト窓を開きました`（`event` の無い行・欄の先頭へ）・`task_pool_missing`（`commit_ghost_windows` の行）・`ghost_windows_stale`・`[reopen_ghost_windows]` の行・`fallback_boot_wired_off`・`fallback_boot_origin_missing`・`fallback_boot_failed`・`実 sink 結線で起動しました` の行（この 4 行は席が `Option`＝初回の起動には席がまだ無い）
- `crates/areka-session/src/ghost_session_runtime.rs`: `ghost_switch_down_failed`（2 行）・`ghost_switch_down_ms`・`reload_runtime_slot_lost`
- `crates/areka-session/src/ghost_switch_boot.rs`: `ghost_switch_no_reservation`（2 行）・`boot_context_missing`・`ghost_switch_nothing_to_down`・`ghost_switch_down_failed`・`ghost_switch_down_ms`・`ghost_switch_fatal`
- `crates/areka-session/src/ghost_switch_entry.rs`: `ghost_switch_updating`・`ghost_switch_resolved`・`ghost_switch_unknown`（2 行）・`ghost_switch_busy`・`ghost_switch_no_context`（2 行。入口の `no_boot_context` は席と World を受ける形にした）・`ghost_switch_send_failed`・`ghost_switch_requested`
- `crates/areka-session/src/ghost_switch_notice.rs`: `ghost_switch_no_reservation`・`ghost_switch_not_accepted`・`ghost_switch_target_quit`・`ghost_switch_done`（予約の外の `debug!`）・`ghost_switch_cancelled`（3 行）・`session_mark_untouched_argv`・`session_mark_untouched_seat`
- `crates/areka-session/src/session_end.rs`: `ghost_switch_cancelled`（`ghost` を足す）
- `crates/areka-session/src/shell_balloon_switch.rs`: `skin_switch_busy`・`skin_switch_ghost_switching`・`skin_switch_updating`・`skin_switch_installing`・`skin_switch_unknown`・`skin_switch_requested`・`skin_switch_send_failed`・`skin_switch_no_context`・`skin_switch_dropped`
- `crates/areka/src/menu/shell_frame.rs`: `menu_shell_frame_no_ghost`・`menu_skin_selected`。`balloon_frame.rs`: `menu_balloon_frame_no_context`。`ghost_frame.rs`: `menu_ghost_frame_no_context`・`menu_ghost_selected`

### `seat` だけを足した所（`ghost` の欄がもとから別の意味で在る）

- `crates/areka-session/src/reload.rs` の全部の行（`reload_failed`・`reload_refused`・`reload_descript_*`・`reload_done`）: `ghost` は読み直しの窓口が受付のときに控えた席のゴーストの名前（`get_active_ghost_list` と同じ綴り）で、記録の履歴（`log_history`）が `TARGET_ERROR` の行の `ghost` を読む。値を替えないよう `seat` だけを足した。失敗の記録の口 `failed` は席を受ける形にした。`reload_switch_verdict` には同じ控えの名前を `ghost` として足した（読み直しの行どうしで `ghost` の値をそろえる）。
- `crates/areka-session/src/ghost_switch_boot.rs` の `ghost_switch_boot_failed`・`switch_balloon_resolved`: `ghost` は切替先のフォルダの名。
- `crates/areka-session/src/ghost_switch_notice.rs` の `ghost_switch_target_fault`（切替先の名前）・`ghost_switch_default_fault`（既定ゴーストのフォルダの名）・`session_mark_steady`（起動中の印に書いた名前）。
- もとから `seat` と別の意味の `ghost` を持つので触らなかった行: `ghost_switch_refused`（`ghost` は要求の指し方）・`ghost_switch_no_context`（`boot_into` の切替先のフォルダの名）・`ghost_switch_booted`・`ghost_switch_done`（迎え入れの `info!`・今のゴーストのフォルダの名）・`steady_memory_not_recorded`・`reload_runtime_no_context`（切替先の名前）・`reload_started`・`reload_dropped`。`ghost_seats_shutdown.rs` の `seat_shut_down`・`seat_shut_down_failed` は席から取り出したセッションの名前を `ghost` に持つ（World に席が残らない時点の行なので `seat_ghost_name` は引けない）。

### 席に依らない行（欄を足していない）

- `ghost_quit_extra`: 全部の席の停止通知をまとめて数えた 1 行で、1 つの席に属さない。
- `session_end.rs` の `os_session_end_again`・`os_session_end_begin`・`os_session_end_down_failed`・`boot_context_missing`・`os_session_end_done`: OS のセッションの終了のプロセス全体の後始末の行（席ごとの降ろしは `seat_shut_down*` が席ごとに残す）。
- `session_hooks.rs` の `session_hooks_missing`: 本体の口の束が据わっていない結線の誤りで、口の束を引く `SessionHooks::of` は席を受けない。
- `prepare_ghost_windows` の `task_pool_missing`・`take_boot_shell` の行・`last_installed_recorded`・`ghost_switch_no_hold`・`*_drain_no_wiring`: 席を受けない段（窓の準備は投函で初めて席を受ける）。
- `app_exit`（`origin=Smoke`）は触っていない。

### 道具の読みの確かめ（2 つめの部）

`tools/**/*.ps1` と `.kiro/specs/completed/**/*.ps1`（合わせて 60 本・`\u{XXXX}` を解いた上で）を、今回欄を足した行の `event` の名前（`ghost_quit`・`ghost_switch_*`・`switch_balloon_resolved`・`reload_*`・`skin_switch_*`・`session_mark_*`・`menu_*`・`fallback_boot_*`・`task_pool_missing`・`ghost_windows_stale`・`boot_context_missing`・`os_session_end_*`）と文の語（`実 sink`・`終了系列`・`切替`・`読み直し`・`定常`・`起動中の印` など）で grep した。当たったのは `tools/package.ps1` の `$LOG_MARKER_WINDOWS`（`本物のゴースト窓を開きました`・`Contains` の部分一致）の 1 つだけで、文の語は変えていないので読みは変わらない。ほかに今回の行を読む `.ps1` は無い。

### 欄の確かめ

同じ構文の走査を今回のファイルへかけ直し、席の束縛が見える関数の中で `seat` の無い記録の呼び出しは、上の「席に依らない行」と文書の注釈の中の `warn!(…)` などの字面だけになったことを確かめた。1 回の呼び出しに `ghost` が 2 度出る所は無い（`cargo build` が通る）。

回帰の確かめ: `crates/areka-session/src/ghost_switch_tests.rs` の `second_request_while_reserved_warns_once` が、`ghost_switch_busy` の記録の行が `seat`（最初の席）と `ghost`（席の名前 `A`）の欄を持つことを確かめる（`reserved` の `seat`・`ghost` を外すと落ちることを確かめた）。

## 3 つめの部（欄の形の揃え・据え直しで捨てる要求）

- `seat_shut_down`・`seat_shut_down_failed` の `ghost` を `%`（引用符なし）から文字列のまま（引用符つき・`ghost="A"`）に揃えた。値はセッションの名前のまま。
- `extra_seat_booted` の `ghost` はフォルダの経路だったので、席の名前（`seat_ghost_name`・引用符つき）に替え、経路は `root` の欄へ移した。`extra_seat_unreadable`・`extra_seat_boot_failed` は席ができる前の行なので `ghost` は経路のまま。
- 席の受信端を据え直すときに汲んでいない要求を捨てたら、席ごとに `warn!` で数を残す（数が 0 なら出さない）。欄は `seat`・`ghost`（引用符つき）と数。
  - `seat_cue_requests_dropped`（`install`・`update`）
  - `readme_requests_dropped`（`requests`）
  - `seat_input_requests_dropped`（`choice`＝選択の知らせ・`user_break`＝中断の旗の合図）
  - `switch_requests_dropped`（`change`・`skin`・`reload`）
  - メニューの結線（`MenuWiring`）は送出端だけで受信端を持たないので、捨てる要求は無い。
- 道具の読みの確かめ: `tools/**/*.ps1` と `.kiro/specs/completed/**/*.ps1` を `seat_shut_down`・`extra_seat_booted`・`_requests_dropped` で grep して 0 本。Rust のテストで `seat_shut_down` の `ghost` を読む `ghost_seats_shutdown_tests.rs` は引用符を外した値（`field_str`）で読む形にした。
