# 受け取りの仕事を起こすテストの一覧（直しの前）

調べた日: 2027-01-01。コミット: `961b4d6e1`。対象は `areka-emo-text`・`areka-input`・`areka-runtime`・`areka-session`・`areka` の 5 つのクレートである。足場 `SpineHarness` の `shutdown_bounded` で片付けるテストは除いた。

## 結果

- GPU の装置で描いて、片付けの後に仕事が残る所は 6 つである。設計が挙げた 5 つの支えと、支えを通さないテスト 1 本と同じである。新しく見つかった支えは無い。
- 描くが、自分で閉じてループを回すテストが 6 本ある。6 本とも、片付けの後の数は 1 だった（`device-refs.md`）。直さなくてよい。
- `LapRig` を使うファイルは、`research.md` の 4 章の表より 2 つ多い。`shell_balloon_switch_composite_tests.rs` と `shared_shell_boot_tests.rs` である。支えを直せば両方に効く。
- 描かないテストでは、仕事を起こす行が合わせて 303 ある（下の表）。仕事は残るが、装置は握らない。

## 調べ方

仕事を起こす本番の関数は `areka_actor::spawn_ui` と `spawn_emo_text` である。テストからは、次の道で届く。

1. `spawn_emo_text`・`spawn_ui` を直に呼ぶ。
2. `prepare_runtime` を呼ぶ。中で `spawn_emo_text` を呼ぶ。
3. `boot_ghost`・`boot_first_ghost`・`boot_extra_seat`・`boot_restored` を呼ぶ。中で `prepare_runtime` を呼ぶ。
4. 1〜3 を包む支えを使う（`Rig`・`Frontend`・`TextOnly`・`SwitchRig`・`LapRig`・`GpuRig`・`spawn_message_drain` など）。

5 つのクレートの `src/` と `tests/` を、この名前の全部で検索した。次に、装置を作る所（`GraphicsCore::new`・`GpuPermit::take`・`gpu_on`・`gpu_attach_world`・`com_world`・`insert_gpu`・`make_world_with_gpu`・`gpu_balloon_world`・`OffscreenRenderer::hardware` など）を検索した。描くテストは、両方が重なる所を 1 件ずつ読んで決めた。文字の層は、世界に `GraphicsCore` が無ければ描かない。

`SpineHarness` を起こすファイルは、どれも最後に `shutdown_bounded` を呼んでいた（`ScriptRig`・`TalkRig` の `shutdown` を通す物を含む）。

支えを使うが仕事を起こさないファイルもある。`ghost_switch_fallback_tests.rs` の `switching_world` は、起動の入力の作り口を据えないので、切り替えても起こさない。これだけを使う `ghost_switch_between_close_tests.rs`・`ghost_switch_drop_write_tests.rs`・`ghost_switch_notice_tests.rs` は表に載せない。`SwitchRig` を作るだけの `boot_scopes_tests.rs`・`ghost_switch_rig_root_tests.rs`・`ghost_switch_rig_wait_tests.rs` も載せない。

`areka/tests/` の実機のテストは、別のプロセスの areka を起こす。テストのプロセスの中では仕事を起こさないので、対象外である。`areka-runtime/tests/alloc_count.rs` は seriko だけを起こすので、対象外である。

## GPU の装置で描く物

### 仕事が残る所（直す）

| 支えか所 | 起こし方 | 使うテスト |
|---|---|---|
| `LapRig`（`areka-session/src/shell_balloon_switch_session_lap_test_support.rs`） | `SwitchRig::boot` → `boot_ghost` → `prepare_runtime` | `areka-session/src/` の `shell_balloon_switch_session_lap_tests.rs`（4 本）・`…_session_abort_tests.rs`（5 本）・`…_session_balloon_tests.rs`（2 本）・`shell_balloon_switch_composite_tests.rs`（3 本）・`shared_shell_boot_tests.rs`（299 行・1 本）。`areka/src/body_switch_tests/shell_balloon_switch_session_update_tests.rs`（2 本） |
| `GpuRig`（`areka/src/mcp/dump_surface_gpu_test_support.rs`） | 同上 | `areka/src/` の `mcp/dump_balloon_gpu_tests.rs`（11 本）・`mcp/dump_surface_gpu_tests.rs`（11 本）・`mcp/named_scope_gpu_tests.rs`（2 本）・`mcp/check_script_tests.rs`（1 本）・`settings/answer_order_gpu_tests.rs`（1 本） |
| `Frontend`（`areka-runtime/src/same_script_test_support.rs`）の `drawn()` を呼ぶ物 | `spawn_emo_text`（243 行と、`another_text_sink` の 294 行） | `receivers_follow_tests.rs` の `a_preview_of_a_future_script_keeps_the_shown_glyphs_in_place`（1 本・中で 3 回作る） |
| `Rig`（`areka-input/src/link_press_balloon_tests.rs`） | `spawn_emo_text`（55 行） | 同じファイルの 12 本 |
| `Rig`（`areka-emo-text/src/actor_lookahead_tests.rs`）に `com_world()` の世界を入れる物 | `spawn_emo_text`（110 行） | `actor_choice_marker_tests.rs`（9 本）と、その `Scene` を使う `actor_anchor_marker_tests.rs`（10 本）・`actor_anchor_marker_pixels_tests.rs`（2 本）。`actor_reveal_motion_margin_tests.rs`（12 本）。`actor_typeset_choice_tests.rs`（6 本のうち 5 本） |
| 支えを通さない 1 本（`areka-input/src/balloon_choice_settle_tests.rs`） | `runtime_in_choice_wait` の中の `spawn_emo_text`（38 行） | `a_pressed_choice_row_settles_and_pressing_it_again_selects_nothing_without_warn` |

`Scene` は `rig` の欄が `talk` より前に在る。`actor_reveal_motion_margin_tests.rs` と `actor_typeset_choice_tests.rs` では、`talk` は関数の中の変数で、`rig` より先に落ちる。`actor_typeset_choice_tests.rs` の支え `Stand` は `talk` を欄に持たない。

### 仕事が残らない所（直さない）

どれも `close()` の後にループを回す。途中で失敗したときだけ残る。

| ファイル（`areka-emo-text/tests/`） | テスト |
|---|---|
| `attach_wiring_test.rs`（179 行） | 1 本 |
| `draw_readback_test.rs`（188・373 行） | 2 本 |
| `typeset_drop_space_readback_test.rs`（103 行） | 2 本 |
| `viewbox_scroll_test.rs`（136 行） | 1 本 |

## GPU の装置で描かない物

数えたのは、テストのコードの中で仕事を起こす関数か支えを呼ぶ行である。支えの定義の行は数えない。同じファイルの中の小さな関数が起こすときは、その関数の中の 1 行を数える。1 行が何度も走ることはある。切り替えや読み直しで本番のコードが起こす分は数えていない。「残る」「残らない」は、コードを読んで決めた。描かない物で測ったのは `Frontend` の 1 本だけである。起動にわざと失敗させるテストの行も入っているので、数は上限である。

| クレート | 起こす行の数 | うち仕事が残らない行 |
|---|---|---|
| `areka-emo-text` | 61 | 14 |
| `areka-input` | 1 | 0 |
| `areka-runtime` | 17 | 1 |
| `areka-session` | 117 | 1 |
| `areka` | 107 | 0 |
| 合計 | 303 | 16 |

### `areka-emo-text`

| ファイル（`src/` の下。最後の 1 つは `tests/`） | 行の数 | 仕事 |
|---|---|---|
| `actor_lookahead_tests.rs`（`Rig`） | 2 | 残る |
| `actor_lookahead_shapes_tests.rs`（`Rig`） | 5 | 残る |
| `actor_append_tests.rs`（`Rig`） | 7 | 残る |
| `actor_append_hidden_tests.rs`（`Rig`） | 1 | 残る |
| `actor_choice_wait_tests.rs`（`Rig`） | 1 | 残る |
| `actor_fade_tests.rs`（`Rig`。描くテストは別の `TextLayerRuntime` を使い、仕事を起こさない） | 3 | 残る |
| `actor_reveal_motion_tests.rs`（同上） | 5 | 残る |
| `actor_parallel_tests.rs`（`Rig`） | 2 | 残る |
| `actor_parallel_split_tests.rs`（`Rig`） | 3 | 残る |
| `actor_typeset_tests.rs`（`Rig`） | 8 | 残る |
| `actor_typeset_choice_tests.rs`（463 行の `Rig`） | 1 | 残る |
| `actor_tests.rs`（128 行） | 1 | 残る |
| `actor_held_tests.rs`（560 行） | 1 | 残る |
| `sink_probe_tests.rs`（59・112 行） | 2 | 残る |
| `sink_parallel_tests.rs`（66・149・167 行） | 3 | 149 行は残らない。ほかは残る |
| `sink_talk_end_tests.rs`（33・61・83・147・184 行） | 5 | 83・147 行は残らない。ほかは残る |
| `sink.rs` の中のテスト | 7 | 残らない（閉じるか送信端を全部捨てた後に回す） |
| `actor_runtime_frame_tests.rs`（49・103・146 行） | 3 | 残らない（同上） |
| `pipeline_test.rs`（55 行） | 1 | 残らない（同上） |

### `areka-input`

`balloon_choice_settle_tests.rs` の `runtime_in_choice_wait`（38 行）の 1 行を、描かないテスト 3 本が使う。仕事は残る。描く 1 本も同じ行を使う。

### `areka-runtime`

| ファイル（`src/` の下） | 行の数 | 仕事 |
|---|---|---|
| `frame_receiver_wake_tests.rs`（60・94・126・149 行） | 4 | 残る |
| `frame_text_advance_tests.rs`（27 行） | 1 | 残る（ループを回した後に送信端が落ちる） |
| `receivers_follow_tests.rs` の `TextOnly`（50 行） | 1 | 残る |
| `receivers_follow_place_tests.rs` の `TextOnly`（117 行） | 1 | 残る |
| `receivers_follow_tests.rs` の `Frontend`（209・260・317 行） | 3 | 残る。装置は握らない（1 本を測った。`device-refs.md`） |
| `same_script_append_tests.rs` の `Frontend` | 2 | 同上 |
| `same_script_everywhere_tests.rs` の `Frontend` | 3 | 同上 |
| `wire_tests.rs`（67 行の `prepare_runtime`） | 1 | 残る。96 行は資産が無く、仕事を起こす前に戻る |
| `strict_judges_tests.rs`（135 行） | 1 | 残らない |

### `areka-session`

次の表の 47 ファイル・116 行と、`strict_replay_test_support.rs`（147 行）の 1 行である。後者は、送信端を捨てた後にループを回すので残らない。表の仕事は残る。例外は `runtime_boot_tests.rs` の支えを使う `stopped_rig` で、閉じた後に回す。

| ファイル（`src/` の下） | 起こす行の数 | 行 | ファイルのテストの数 |
|---|---|---|---|
| `boot_composite_shell_tests.rs` | 2 | 81, 112 | 4 |
| `boot_log_ghost_tests.rs` | 3 | 52, 101, 141 | 3 |
| `boot_shell_tests.rs` | 3 | 227, 272, 311 | 5 |
| `boot_switch_notices_tests.rs` | 1 | 230 | 3 |
| `ghost_call_flow_tests.rs` | 1 | 304 | 3 |
| `ghost_call_progress_tests.rs` | 2 | 445, 614 | 10 |
| `ghost_quit_switch_tests.rs` | 1 | 79 | 4 |
| `ghost_seat_extra_roster_tests.rs` | 3 | 37, 41, 156 | 6 |
| `ghost_seat_extra_tests.rs` | 12 | 50, 105, 148, 178, 200, 239, 321, 347, 370, 435, 458, 489 | 11 |
| `ghost_seats_sender_drop_tests.rs` | 1 | 265 | 8 |
| `ghost_seats_shutdown_tests.rs` | 2 | 42, 46 | 5 |
| `ghost_session_runtime_tests.rs` | 4 | 30, 360, 510, 518 | 12 |
| `ghost_session_switch_translate_tests.rs` | 1 | 62 | 1 |
| `ghost_swap/close_all_tests.rs` | 2 | 43, 47 | 9 |
| `ghost_swap/closing_tests.rs` | 2 | 98, 100 | 4 |
| `ghost_swap/director_tests.rs` | 2 | 530, 539 | 11 |
| `ghost_swap/enter_tests.rs` | 5 | 183, 246, 248, 302, 304 | 6 |
| `ghost_swap/handover_boot_tests.rs` | 2 | 46, 48 | 9 |
| `ghost_swap/handover_tests.rs` | 2 | 40, 42 | 10 |
| `ghost_swap/memory_tests.rs` | 4 | 88, 125, 154, 156 | 4 |
| `ghost_swap/off_mode_tests.rs` | 2 | 92, 94 | 2 |
| `ghost_swap/operation_tests.rs` | 5 | 190, 191, 386, 388, 451 | 7 |
| `ghost_swap/rebind_tests.rs` | 2 | 35, 111 | 3 |
| `ghost_swap/switch_flow_tests.rs` | 2 | 132, 135 | 3 |
| `ghost_swap/vacancy_tests.rs` | 6 | 116, 118, 147, 150, 175, 178 | 6 |
| `ghost_swap/windows_tests.rs` | 3 | 319, 325, 345 | 7 |
| `ghost_swap/withhold_tests.rs` | 2 | 114, 118 | 3 |
| `ghost_switch_boot_event_tests.rs` | 1 | 48 | 3 |
| `ghost_switch_last_resort_tests.rs` | 1 | 44 | 4 |
| `ghost_switch_pair_tests.rs` | 4 | 71, 330, 484, 630 | 18 |
| `ghost_switch_reload_tests.rs` | 3 | 473, 535, 715 | 17 |
| `ghost_switch_talk_clock_tests.rs` | 1 | 108 | 1 |
| `reload_skin_tests.rs` | 3 | 524, 596, 798 | 14 |
| `runtime_boot_consumer_ledger_tests.rs` | 1 | 63 | 2 |
| `runtime_boot_tests.rs` | 1 | 65 | 9 |
| `seat_closing_app_end_tests.rs` | 3 | 196, 266, 268 | 6 |
| `seat_closing_stop_tests.rs` | 3 | 120, 124, 525 | 11 |
| `seat_closing_switch_tests.rs` | 2 | 60, 313 | 5 |
| `seat_default_positions_tests.rs` | 1 | 35 | 1 |
| `seat_notices_tests.rs` | 3 | 48, 114, 118 | 3 |
| `seat_reaper_tests.rs` | 2 | 167, 173 | 4 |
| `seat_running_race_tests.rs` | 2 | 235, 643 | 8 |
| `session_end_deadline_tests.rs` | 1 | 83 | 8 |
| `session_end_sync_send_tests.rs` | 1 | 114 | 1 |
| `session_mark_at_exit_tests.rs` | 1 | 274 | 12 |
| `shared_shell_boot_tests.rs` | 2 | 242, 359 | 10 |
| `shell_memory_tests.rs` | 3 | 201, 227, 259 | 6 |

次のファイルは、上のファイルの関数を借りて起こすので、行は 0 である: `ghost_switch_balloon_tests.rs`・`ghost_switch_between_tests.rs`・`runtime_boot_parallel_tests.rs`・`readme_script_e2e_tests.rs`・`script_security_e2e_tests.rs`・`seat_closing_notice_tests.rs`・`seat_closing_whole_end_tests.rs`・`seat_closing_helper_exit_tests.rs`。

### `areka`

次の表の 55 ファイル・107 行である。仕事は残る。

| ファイル（`src/` の下） | 起こす行の数 | 行 | ファイルのテストの数 |
|---|---|---|---|
| `body_register_script_impact_tests.rs` | 1 | 482 | 10 |
| `body_rule_tests/boot_resolve_mark_text_tests.rs` | 1 | 58 | 1 |
| `body_rule_tests/readonly_run_tests.rs` | 1 | 129 | 1 |
| `body_rule_tests/readonly_sites_tests.rs` | 2 | 80, 416 | 1 |
| `body_rule_tests/write_failure_sites_tests.rs` | 2 | 105, 331 | 1 |
| `body_switch_tests/frame_stay_on_top_lifecycle_tests.rs` | 1 | 48 | 3 |
| `body_switch_tests/ghost_session_balloon_props_boot_tests.rs` | 1 | 17 | 2 |
| `body_switch_tests/ghost_session_reload_tests.rs` | 1 | 37 | 1 |
| `body_switch_tests/ghost_session_restart_twice_tests.rs` | 3 | 45, 91, 110 | 1 |
| `body_switch_tests/ghost_session_scope_rect_boot_tests.rs` | 5 | 81, 115, 122, 189, 200 | 3 |
| `body_switch_tests/ghost_session_scope_scale_boot_tests.rs` | 1 | 48 | 3 |
| `body_switch_tests/ghost_session_shell_tooltips_boot_tests.rs` | 1 | 32 | 3 |
| `body_switch_tests/ghost_session_shell_tooltips_routes_tests.rs` | 1 | 44 | 3 |
| `body_switch_tests/ghost_session_strict_tests.rs` | 4 | 111, 205, 245, 260 | 3 |
| `body_switch_tests/ghost_session_switch_fallback_tests.rs` | 5 | 135, 205, 260, 434, 488 | 5 |
| `body_switch_tests/ghost_session_switch_memory_tests.rs` | 3 | 130, 270, 307 | 4 |
| `body_switch_tests/ghost_session_switch_tests.rs` | 6 | 63, 113, 140, 303, 439, 488 | 6 |
| `body_switch_tests/property_set_ports_tests.rs` | 1 | 33 | 1 |
| `body_switch_tests/shell_balloon_switch_session_tests.rs` | 5 | 47, 83, 172, 244, 313 | 5 |
| `install/desk_overwrite_tests.rs` | 1 | 197 | 7 |
| `install/desk_record_tests.rs` | 1 | 45 | 10 |
| `install/names_tests.rs` | 1 | 134 | 5 |
| `install/worker_tests.rs` | 1 | 659 | 26 |
| `main_ghost_swap_memory_tests.rs` | 1 | 65 | 1 |
| `main_session_mark_tests.rs` | 1 | 177 | 12 |
| `main_session_mark_write_tests.rs` | 2 | 117, 145 | 3 |
| `mcp/check_script_tests.rs` | 1 | 202 | 7 |
| `mcp/dump_surface_tests.rs` | 1 | 247 | 16 |
| `mcp/get_expression_table_tests.rs` | 1 | 738 | 22 |
| `mcp/get_property_tests.rs` | 4 | 87, 159, 269, 823 | 11 |
| `mcp/get_status_reload_tests.rs` | 1 | 453 | 14 |
| `mcp/get_status_tests.rs` | 1 | 149 | 5 |
| `mcp/mcp_tests.rs` | 3 | 331, 360, 401 | 19 |
| `mcp/resolve_seats_tests.rs` | 3 | 283, 287, 343 | 15 |
| `mcp/set_property_alias_tests.rs` | 1 | 27 | 5 |
| `mcp/set_property_impact_tests.rs` | 1 | 35 | 8 |
| `mcp/set_property_log_keep_tests.rs` | 1 | 52 | 8 |
| `mcp/set_property_raise_on_talk_tests.rs` | 1 | 256 | 6 |
| `mcp/set_property_scaling_tests.rs` | 1 | 205 | 13 |
| `mcp/set_property_tests.rs` | 4 | 96, 375, 440, 500 | 19 |
| `menu/seat_pair_tests.rs` | 2 | 386, 390 | 5 |
| `seat_cues_tests.rs` | 1 | 408 | 14 |
| `seat_extra_boot_tests.rs` | 4 | 82, 86, 114, 121 | 2 |
| `session_end_body_flow_tests.rs` | 1 | 90 | 3 |
| `settings/apply_tests.rs` | 1 | 321 | 21 |
| `settings/flow_tests.rs` | 1 | 44 | 4 |
| `settings/limits_memory_tests.rs` | 1 | 139 | 5 |
| `settings/log_keep_tests.rs` | 2 | 101, 177 | 9 |
| `settings/raise_on_talk_tests.rs` | 3 | 69, 73, 203 | 7 |
| `shared_shell_users_memory_tests.rs` | 6 | 159, 189, 201, 221, 251, 254 | 4 |
| `shared_shell_users_tests.rs` | 2 | 56, 59 | 1 |
| `update/desk_reload_tests.rs` | 2 | 73, 498 | 6 |
| `update/shared_shell_tests.rs` | 2 | 357, 361 | 9 |
| `update/worker_path_tests.rs` | 1 | 90 | 2 |
| `window_open_cue_tests.rs` | 1 | 230 | 5 |

`body_switch_tests/ghost_session_strict_tests.rs` の 111・205・245 行は、資産が無いゴーストかバルーンを渡す。仕事を起こす前に失敗する。次のファイルは、上のファイルの関数を借りて起こすので、行は 0 である: `main_session_mark_fallback_tests.rs`・`install/desk_overwrite_between_tests.rs`。
