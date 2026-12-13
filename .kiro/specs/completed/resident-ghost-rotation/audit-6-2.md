# 点検の記録（6.2）

対象は `origin/main`（`12d40bd9a`）からこの枝の先までの差と、この点検で足した分。

## 交代モードを使わない間の檻

| 項目 | 固定しているテスト |
|---|---|
| 席を持たない注文の宛先・後始末の宛先 | `displayed_seat_tests::while_off_destinations_are_the_earliest_seat`・`closing_everyone_while_off_keeps_the_earliest_seat`。切った後は `off_mode_tests::every_entrance_stays_normal_and_no_window_is_hidden`（新） |
| ほかの席で動いている相手への切り替えの断り | `ghost_switch_pair_tests::ghost_switch_to_a_ghost_running_in_another_seat_is_refused`・`random_skips_a_ghost_running_in_another_seat`。どちらの席からも・切った後も `off_mode_tests::running_ghosts_are_refused_and_everyone_says_farewell`（新） |
| ほかの席で動いている相手を「呼ぶ」の断り | `ghost_call_tests::lastinstalled_is_called_unless_it_is_running` ほか。本物の実行系・切った後は同上（新） |
| 1 体の終了 | `seat_closing_stop_tests::a_handshake_takes_down_only_that_seat_and_the_app_keeps_running`。切った後は `off_mode_tests` の 2 本（新） |
| 全員の終了 | `close_all_tests::close_all_from_off_mode_shakes_hands_with_everyone`・`seat_closing_stop_tests::close_all_stopping_both_in_one_pass_quits_exactly_once`。切った後は `off_mode_tests` の 2 本（新） |
| MCP の `ghost_name` の省略 | `resolve_seats_tests::omitted_script_reaches_only_the_latest_seat`。切った後は `omitted_script_returns_to_the_latest_seat_after_swapping_is_turned_off`（新） |
| どの開始も通る | `board_order_tests::every_start_passes_while_the_mode_is_off_or_everyone_is_closing`・`gate_tests::gate_passes_silently_while_the_mode_is_off`。切った後は `off_mode_tests` の 2 本（新） |
| 隠す印が付かない | `windows_tests::off_mode_touches_nothing`。終了の受け付けの後と、切った後は `off_mode_tests::every_entrance_stays_normal_and_no_window_is_hidden`（新） |
| 交代モードの記録が 1 件も出ない | `off_mode_tests` の 2 本（新） |

`off_mode_tests` の 2 本は「一度も入っていない」と「入ってから切った」の両方を回す。枝を 1 つずつ壊して赤になることを確かめた: 切の間も隠す・切った後に表示中の席が残る・切の間に開始を持つ・切の間に予約を受ける・切の間の全員の終了で記録を出す（5 つとも赤）。

## 書き直したテスト

消したテストは 0 本。名前が無くなった 4 本は、どれも数の語だけを改めたもの。

| テスト | 変えた所 | 意図が同じ理由 |
|---|---|---|
| `production_table_has_15_file_rows_and_4_fast_rows` → `…16_file_rows…`（areka-sylphya） | 行の数 15 → 16 | 鍵が 1 つ増えた。表の行を数で固定する意図のまま |
| `frame_captions_table_is_the_fourteen_rows` → `…fifteen_rows`（areka） | 「交代モード」の行を足した | 表の全部を並べて固定する意図のまま |
| `frame_order_is_the_fourteen_frames_and_matches_slot_indices` → `…fifteen_frames…`（areka） | 同上 | 枠の並びと添字を固定する意図のまま |
| `all_fourteen_frames_follow_the_declared_order_with_three_separators` → `all_fifteen_frames_…`（areka） | 項目を 1 つ足し、後ろの番号を 1 ずつ送った | 並びと区切り線 3 本を固定する意図のまま |
| `frame_is_reset_balloon_position`（areka） | 添字 5 → 6 | 前に枠が 1 つ増えた |
| `boots_twice_in_one_process_without_double_registration`・`script_change_tag_switches_a_to_b_and_reaches_steady`（areka） | 登記された枠の並びに 1 つ足した | 登記の全部を比べる意図のまま |
| `every_key_table_row_round_trips`・`a_table_with_one_added_row_round_trips_the_added_row_too`・`canonical_key_exact_strings`（areka-sylphya） | 行の数と鍵の列に 1 つ足した | 全部の鍵を見る意図のまま |
| `remembered_text_covers_every_key`・`registration_registers_one_seat_forgetter_per_seat_store`（areka-session） | 鍵を 1 行・消し方の数 11 → 12 | 全部を数える意図のまま |
| `skip_line_names_a_distinct_reason_for_every_skip`（wintf） | 理由の表に `Hidden` を足した（6 → 7） | 理由が互いに違うことを見る意図のまま |
| `AREKA_PRODUCERS` の表（areka・`tick_gate` の一覧） | 起こす所 48 → 53 | 一覧の全部を照らす意図のまま |
| `active_lists_both_running_seats_in_boot_order`（areka） | 交代モードに入った後の一覧も比べる | 元の確かめはそのまま残し、足しただけ |

ほかに手の入った今あるテストは、構造体に増えた欄（`StartTalk::kind`・`CallInFlight::purpose`・`DispatcherState::hold`）を書き下ろしへ足した所、足場の公開範囲と関数の切り出し、テストを足しただけの所。

## 捨てる・断る・見送る道の記録

| 道 | 記録 | 理由の欄 |
|---|---|---|
| 持ち主が止まった | `ghost_swap_dropped` | `owner_stopped` |
| 1 体の終了を受け付けた | `ghost_swap_dropped` | `closing` |
| 全員の終了・アプリの終わり | `ghost_swap_suspended`・1 件ごとの `ghost_swap_dropped` | `close_all`／`app_ending` |
| 完了を待つ操作を受け付けた | `ghost_swap_dropped`（`operation`） | `operation_started` |
| 入った時に隠す側のトークを止めた | `ghost_swap_dropped` | `hidden_on_enter` |
| 新しい開始が置き換えた | `ghost_swap_superseded`・`talk_held_superseded` | `new_start` |
| dispatcher が捨てた・止まった | `talk_held_dropped` | 指示の理由／`dispatcher_close` |
| 番号の違う指示 | `talk_held_stale` | 指示の名前 |
| 放す相手の実行系が無い | `ghost_swap_release_undelivered` | `dispatcher_gone` |
| 切り替え・「呼ぶ」の求めの断り | `ghost_swap_switch_refused` | `not_displayed`・`target_stopped`・`already_displayed`・`no_gate` |
| 予約が外れた | `ghost_swap_switch_refused` | `replaced`・`target_stopped`・`mode_left`・`close_all`／`app_ending` |
| 入り切りの断り | `ghost_swap_switch_refused` | `closing`・`no_gate`・`not_installed` |
| 起こすのを待つ切り替えの取りやめ・重なり | `ghost_call_cancelled`・`ghost_switch_busy` | `mode_left`／`not_displayed`／`closing`・`call_in_flight` |
| 番が塞がっている | `ghost_swap_turn_blocked`（debug） | 塞いでいる物の名前 |
| イベントを送らない | `ghost_swap_event_withheld`（`seat`・`ghost`・`name`） | 欄は無く、文が理由を言う（この記録の理由は 1 つだけ） |
| 隠した席のマウスの知らせ | `mouse_muted`（trace） | 欄は無く、文が理由を言う |
| 隠した席のバルーンを畳めない | `balloon_fold_send_failed`（error）・`balloon_fold_no_wiring`（debug） | 文が理由を言う |
| 門の無い席を隠さない | `ghost_swap_seat_kept_shown`（debug） | `no_gate` |
| 隠れていた席を「すべて終了」で降ろす | `close_hidden` | 文が理由を言う |
| 記憶の知らない値・使えない・書かない | `ghost_swap_memory_unknown`・`ghost_swap_memory_unused`（warn）・`ghost_swap_memory_unwritten`（debug） | 値／`not_installed`／`no_boot_context` |
| 隠れている窓の重なりの直し（wintf） | 見送りの記録 | `Hidden` |

記録の無い道は 0。普通のモードの断りへ進む時（`to_running` の `ModeOff`）だけは自分では記録せず、直後の今までの断り（`ghost_switch_refused`・`ghost_call_refused`）が記録する。「呼ぶ」で起こしている間にモードを切った時の `ModeOff` は断りではない（呼ばれたゴーストが並んで出る）。

設計の文との食い違いは、コードが正しかったので `design.md` の側を直した: 名前の表に 6 つ、誤りの表に 8 行、監視の節に 1 つを足した。

## 決まりの点検

| 点検 | 結果 |
|---|---|
| 1,000 行以下 | 触った `.rs` の最長は `crates/areka-input/src/user_break_tests.rs` の 972 行。超えは 0 |
| 行数の見張りの例外表・`Cargo.toml`・`Cargo.lock` | 差は 0 |
| 足した行の spec の名前・要件とタスクの番号 | コード・テスト・`dist/README.txt` で 0 |
| `dist/README.txt` のメニュー | 15 項目。並びが `Frame::ORDER` と、登記された枠（`boots_twice_in_one_process_without_double_registration`）に一致 |
| `ghost_swap` の公開範囲 | `board` の全部と `withholds_events` を `pub(crate)` へ狭めた。残りの `pub` は `areka` が使う物だけ |
| テスト・clippy・整形 | 触った 12 クレートのテストは 9,562 件緑・赤 0（`areka` は `--bins`）。clippy の警告はこの枝の足した行に 0。`cargo fmt --check` の差は 0 |
