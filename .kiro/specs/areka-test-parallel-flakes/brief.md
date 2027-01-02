# Brief: areka-test-parallel-flakes

> 2026-12-03 起票（`animated-image-import` の完了の全体テスト〔PR#530・コミット `100e0fda6`〕で見つけた 2 件・`/kiro-discovery` の Path C）。どちらも `crates/areka` のテストなので 1 本にまとめた。

- 優先度の区分: B（テストの揺れ。製品の振る舞いの誤りは見つかっていない）。

## Problem

全体テスト（`tools/test-all.ps1` の `x64 workspace tests`）で、ほかのテストと並べて回したときだけ赤になるテストがある。完了の手順は、触っていないクレートの赤を調べて回し直すことに時間を使い、開発者は赤の意味を読み分けられない。また実機のテストが同じゴーストを 2 つ同時に画面へ出すので、見ている開発者には areka がバルーンを倍に出したように見えた。

## Current State

- **件 1**: `crates/areka/src/session_tests/readonly_sites_tests.rs` の `every_write_kind_is_withheld_under_the_guard` が、全体テストの中で 1 回赤になった。
  - 赤の文: `読み取りだけで守れなかった書き込み: ["置き場の並び（App・BasewareRoots）: 読み返し "" ≠ 期待 "<target\nar-samples\work\…>|<target\test-roots\areka-readonly-sites-picked-…\present>""]`（[readonly_sites_tests.rs:424](../../../crates/areka/src/session_tests/readonly_sites_tests.rs)）。
  - 同じテストを `cargo test -p areka --bin areka readonly_sites_tests` で単独で回すと緑だった（4.7 秒）。
  - 読み返しが空＝鍵が無い形。「置き場の並び」の判定は 2 か所あり（起動中の投函と、降ろした後の直の書き込み `crate::roots::add_root`）、どちらで外れたかは赤の文から分からない。
  - 期待の値は `areka_session::roots::encode_memory` に `user_root::exe_dir()` を渡して作る。並べて回したときに変わりうるもの（同じ置き場を読み書きするほかのテスト・書き込みの投函の済みの待ち `publisher.barrier()` の後に来る書き込み・exe の置き場の値）が候補。原因は調べていない。
  - （申し送り・tasktray-ghost-icon より）同じテストが `cargo test -p areka` の並列の走りで 1 回赤になった。外れたのは「最後に使ったゴースト」ではなく塗りの確かめ（`paint`・`crates/areka/src/body_rule_tests/readonly_sites_tests.rs` の 152 行）で、期待 `painted`・実際 `emo2-kakukaku`。塗りの書き込みの後に、別の値が書かれたか、塗りが届かなかった。単独の走り 10 回と、後の `cargo test -p areka` は緑。ファイルは `session_tests/` から `body_rule_tests/` へ移っている。
- **件 2**: `crates/areka/tests/startup_install_real_run.rs` の 2 本（`install_option_installs_calls_ghost_and_deletes_source`・`install_option_into_empty_root_boots_the_only_ghost`）は、どちらも同じ書庫 `konnoyayame.nar` を入れて本物の areka を起動する。cargo は同じ実行ファイルの中のテストを並べて回すので、紺野ややめが 2 人同時に起き、同じ起動の台詞が 2 組のバルーン（emo2 の根の既定のバルーンと、空の根に置いた `areka-balloon`）に同時に出る。
  - どちらのテストも緑。`call_until("get_active_ghost_list", …)` のつなぎ先は走りごとに中継の `scan` で名乗りを確かめた `Link`（`crates/real-run-kit/src/mcp.rs`）なので、相手の areka の答えで通ることは無い。
  - ほかの実機のテストの実行ファイル（`smoke_boot_loop_exit` の 5 本など）も中のテストを並べて回している。並べること自体が誤りかどうかは決まっていない。
- **件 3**（申し送り・extra-character-windows より）: `crates/areka/src/mcp/check_script_tests.rs` の `omitted_or_matching_name_answers_with_the_running_ghost` が、機械の負荷が高いときに 1 回赤になった。単独で回すと緑。
  - 答えは製品の中の閉包が符号化のスレッドへ渡して作るので、テストは目印なしの待ち（`Progress::Unknown`・総時間 `SPIN_WAIT` の 30 秒）で答えを待つ（`dispatch_and_wait`）。赤の文は残っていない。待ちが打ち切られたのか、答えの中身が違ったのかは分かっていない。
- **件 4**（申し送り・mcp-ssp-catch-up より）: `crates/areka-session/src/shell_balloon_switch_session_balloon_tests.rs` の `script_balloon_switch_round_trips_and_binds_the_next_talk_to_the_new_slot` が、`cargo test -p areka-session` を回したときに 1 回赤になった（713 緑・1 赤）。単独で回すと緑、その後の全体テストでも緑。赤の文は残っていない。`areka-test-binary-stability` の `load-repro.md` に、同じテストが待ちの打ち切り（`shell_balloon_switch_session_balloon_tests.rs:246`）で赤になった記録がある。
  - （申し送り・resident-ghost-rotation より）同じファイルのテストが `cargo test -p areka-session` で 1 回赤になった（1,012 緑・1 赤）。ほかの走りと重なって所要が 372 秒だった回（ふだんは約 170 秒）で、単独の回し直し 3 回・全体のかけ直し・続く `tools/test-all.ps1` では緑。赤の文は残っていない。
- **件 5**（申し送り・log-history-byte-cap より）: `cargo test -p areka-session` の全体を並列で回したときにだけ、席のテスト 3 本（`ghost_quit::seat_notices_tests::rebuilding_b_drains_only_b_notices`・`seat_closing::call_flow_tests::a_seat_fallen_back_to_the_default_tells_the_others_it_changed`・`seat_closing::app_end_tests::a_seat_still_reaping_past_the_deadline_stays_in_the_mark`）が 1 度赤になった。単独の回し直しと、続く全体の走り 2 回では緑。ほかのセッションと CPU を取り合っていた走りで、待ちの打ち切りの揺れとみられる。赤の形を突き止め、並べて回しても単独で回しても同じ結果にする。
- **件 6**（申し送り・mcp-user-response より）: `crates/areka/src/mcp/dump_balloon_gpu_tests.rs` の `arrows_not_yet_composed_wait_for_the_next_frame` が、`cargo test -p areka --bin areka mcp` を並べて回したときに 1 回赤になった。単独の回し直しと、その後の全体テストでは緑。GPU のフレームを待つ試験で、赤の文は残っていない。赤の形を突き止め、並べて回しても単独で回しても同じ結果にする。
  - （申し送り・reactor-foundation より）同じ試験が `tools/test-all.ps1 -License` の `x64 workspace tests` でも 1 回赤になった（`dump_balloon_gpu_tests.rs:802`・次のフレームの後の印が `Some((true, true))` のところ `Some((false, false))`＝矢印が次のフレームで合成されていない）。続く全体テストでは緑。
  - （申し送り・panic-report-log-reentry より）同じファイルの `balloon_with_arrows_shows_the_arrows_where_the_screen_does` が `tools/test-all.ps1` の `x64 workspace tests` で 1 回赤になった（`dump_balloon_gpu_tests.rs:705`・印の面の読み戻しが `Device { context: "描画面がまだ合成されていない" }`）。単独の回し直しでは緑。同じ合成待ちの揺れとして件 6 で一緒に突き止める。
  - （申し送り・reactor-cycle-first-open より）同じ `balloon_with_arrows_shows_the_arrows_where_the_screen_does` が `cargo test -p areka` でも 1 回赤になった（`dump_balloon_gpu_tests.rs:763`・「描画面がまだ合成されていない」・CPU 94%）。単独の回し直しでは緑。
- **件 7**（申し送り・reactor-foundation より）: `crates/areka-session/src/ghost_quit_switch_tests.rs` の `stop_with_handoff_under_reservation_switches_without_exit` が、その試験だけを名前で絞って回すと決まって赤になる（この spec の前の HEAD でも同じ）。全体の走りの中では緑。試験の順に左右される共有の状態とみられる。赤の形を突き止め、単独で回しても並べて回しても同じ結果にする。
- **件 8**（申し送り・taskbar-button より）: `crates/areka-session/src/seat_closing.rs` の兄弟の試験 `seat_closing::notice_tests::close_all_the_last_seat_and_the_app_end_tell_no_one` が、`cargo test -p areka-session` を並列で回したときに 1 回赤になり、単独では 3/3 緑だった。taskbar-button の差分の前から在る時間の揺れとみられる（その後の `tools/test-all.ps1` の全体の走り 2 回は緑）。件 5 と同じ席の試験の塊なので、件 5 と合わせて赤の形を突き止める。
  - （申し送り・taskbar-button より）件 4 の `script_balloon_switch_round_trips_…` と件 6 の `arrows_not_yet_composed_wait_for_the_next_frame` も、taskbar-button の実装中の全体の走りでそれぞれ 1 回赤になった（単独では緑）。
  - （申し送り・popup-menu-redesign より・2026-12-23）件 4 が、完了の全体テスト（`06a0cb617`）で 1 回赤になった。赤の文が初めて残った。食い違いは 1 か所だけで、2 番目に装着したバルーン（335×205）の「消える直前の表示」が、期待の `true` でなく `false` だった。往復・要求の並び・記憶の値はすべて期待どおりである。同じテストの注釈は、古いバルーンが見えている余裕を実時間でおよそ 30 秒（バルーンの時間切れ）と書いている。全体テストの重さでこの余裕を超え、差し替えの前に時間切れで隠れた、と見ている（未確認）。単独では 3 回とも緑（約 2〜3 秒）。
  - （申し送り・taskbar-thumbnail より）同じ席の試験の塊の `seat_closing::stop_tests::near_simultaneous_closes_take_only_the_user_seat_out_of_last` が `tools/test-all.ps1` の `x64 workspace tests` で 1 回赤になった（`seat_closing_stop_tests.rs:406`・「A が先」の回で終了の指示が `false`＝`left: (false, Some("B"))`・`right: (true, Some("B"))`）。この crate だけを回し直すと 1,018 件すべて緑。件 5 と合わせて赤の形を突き止める。
- **件 9**（申し送り・reactor-cycle-first-open より）: `crates/areka-reactor/src/foundation_tests.rs` の `a_body_that_unwinds_without_ending_still_ends_once` が、混んだ機械で 10 回に 1 回赤になった。同じ spec の変更の前のコミットでは 14 回とも緑。赤の文は残っていない。差分を読む限り、変更からこの赤へ至る道は見つからない。次に赤になったら panic の文を控える。
- **件 10**（申し送り・reactor-cycle-first-open より）: 実機の試験（`AREKA_REACTOR_REAL_RUN=1`）の揺れ 4 本。どれも 1 回だけ赤で、原因は分かっていない。記録は `completed/reactor-cycle-first-open/measurements.md` の「直した後の全部の走り（作業 3.2）」と作業 1.2 の申し送り。
  - `reactor_menu_real_run.rs` の `winui3_menu_opens_on_right_click_and_a_clicked_item_acts_once`: 開いて 8.5 秒後にメニューが閉じ、その時の前面は reactor の外の窓だった。その後は 3 回続けて緑で、緑の間はメニューを選ぶまで前面が動かなかった。
  - `reactor_real_run/tray_actions.rs` の `a_delayed_caption_still_opens_the_menu_from_the_icon_and_an_outside_click_closes_it` と `right_click_and_keys_open_the_menu_left_click_raises_only_that_ghost_and_taskkill_ends_all`: 通知領域のアイコンを押した記録が areka に無い。回し直しで緑。
  - `reactor_real_run.rs` の `present_pick…`: メニューを閉じた後の前面の窓が、開く前と違った（`reactor_real_run.rs:375`・前 `0x53118e`・後 `0x30576`）。その後はくり返していない。
- **件 11**（申し送り・reactor-cycle-first-open より）: 道具の自分の検査 `tools/perf/invoke-perf-run.selftest.ps1` の `move-after-kill` が、全体テストの検査の段で 1 回赤になった（`Stop-ArekaProcess reported a timeout`）。Visual Studio の更新が Windows SDK を入れ直していた頃と重なる。単独の回し直しでは緑。
  - （申し送り・readme-viewer より）同じ自己検査が `tools/test-all.ps1 -ChecksOnly -License` でも 1 回赤になった（`move-after-kill: grandchild`）。単独の回し直しでは緑。孫の pwsh の待ちが 20 秒までなので、負荷で間に合わなかったと推測している（測っていない）。

## Desired Outcome

- 件 1: 原因を突き止め、並べて回しても単独で回しても同じ結果になる。製品の側の誤り（読み取りだけの守りが書き込みを漏らす・書き込みが済む前に読める）だったら製品を直し、テストの側の共有の状態だったらテストを直す。どちらだったかを記録する。
- 件 2: 同じゴーストを同時に 2 つ起こす形をやめるか、今の形のままにするかを決める。やめるなら、2 本の所要時間（今は並べて 27.8 秒）がどれだけ延びるかを示す。
- 件 3: 赤の形（待ちの打ち切りか、答えの中身の違いか）を突き止め、並べて回しても単独で回しても同じ結果になる。

## Approach

1. 件 1 は再現から始める。全体テストと同じ `-j 4` の並びで `areka` のテストの実行ファイルを何度か回し、赤の出る組み合わせを絞る。赤の文に、どちらの判定か（投函か直か）と期待の値の中身が出るようにしてから回す。
2. 原因に合わせて直し、直す前に赤になる決定論のテストを 1 本添える（並びに頼らない形で再現できる場合）。
3. 件 2 は、同じ実行ファイルの 2 本を順に回す形（共有の錠・1 本へ合わせる など）と今のままの形を比べて、要件の討議で決める。

## Scope

- **In**: 件 1 の原因の特定と直し。件 2 の決めと、変えるならその直し。
- **Out**: ほかの揺れるテスト（`areka-test-wait-wording` の待ちの文言など）。実機のテスト全体の並べ方の方針を変えること。

## Boundary Candidates

- 置き場の並び（`BasewareRoots`）の書き込みと読み返し（`areka-session` の `roots`・本体の `crate::roots`・テストの `read_back`）。
- 実機の `--install` のテスト（`startup_install_real_run.rs`）の回し方。

## Out of Boundary

- 読み取りだけの守り（`WithholdGuard`）の決まりそのものを変えること（件 1 の原因がそこだと分かったときだけ、直す範囲を要件で決める）。
- `real-run-kit` の作り（件 3 の直しに要る所を除く）。

## Upstream / Downstream

- **Upstream**: ✅ `startup-install-option`・✅ `install-before-boot`（件 2 のテストを作った）。読み取りだけの守りの完了 spec（`readonly_sites_tests.rs` を作ったもの）。
- **Downstream**: なし。全体テストの赤が減るので、完了の手順の回し直しが減る。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `areka-test-wait-wording`（同じ `crates/areka` のテストを触る＝同じウェーブに置かない）。

## Constraints

- 揺れるテストの手当ては、テストの本質を外さない（期待を緩める・再試行で通すは取らない）。
- 高負荷の再現は何度も回さない。2 回目からは赤の出たテストだけに絞る。再現の走行は排他テストの机を取って行う。
- 実機・一時フォルダはワークツリーの `target\` の下だけ。

## 申し送り（reactor-popup-menu より）

- **変わった事実**: `reactor-popup-menu` の完了時の全体テストで、`crates/real-run-kit/tests/fake_mcp_test.rs` の `dropped_listener_is_unreachable` が 1 回だけ赤になった。偽の子が受け口を閉じた後の呼び出しが `McpError::Unreachable` でなく `Ok(ToolReply { text: "", is_error: false })` を返した。同じ crate だけを 3 回回し直して 3 回とも緑。
- **見直しが要る論点**: この brief の Out に挙げた「`fake_mcp_test` の一度だけの赤」が再び出た。閉じた番号を並走するほかのテストの待ち受けが拾うと、つなぎが通って空の答えになる見込み（確かめていない）。Out のままにするか、この spec か別の小さな spec で扱うかを次の棚卸で決める。直すなら、閉じた受け口へのつなぎに空の答えが来たときの扱い（`real-run-kit` の呼び出しの側）か、偽の子が番号を手放さずにつなぎを断る形か。
- **参照先**: `completed/reactor-popup-menu/tasks.md` の Implementation Notes の最後の行。

## 申し送り（freeshell-install より）

- **件を 1 つ足す**: `crates/areka/src/mcp/dump_balloon_gpu_tests.rs` の 2 本が、ビルドとほかの試験を並べて回した `cargo test -p areka` で 1 回ずつ赤になった。`balloon_with_arrows_shows_the_arrows_where_the_screen_does`（「描画面がまだ合成されていない」・単独の回し直しは 4 回とも緑）と `arrows_not_yet_composed_wait_for_the_next_frame`（次のフレームの後も印を積めないまま）。
- **見直しが要る論点**: どちらも、矢印の印の合成が決まったフレーム数で済むと見込んでいる。原因は確かめていない。
- **参照先**: `completed/freeshell-install/` の `tasks.md` の Implementation Notes。

## 申し送り（parallel-visual-script より）

- **件 12**: `crates/areka/src/markdown/builder_tests.rs` の `hostile_texts_of_full_size_are_converted_in_linear_time`（1 本 3 秒まで）と `crates/areka/src/markdown/images_tests.rs` の `jpeg_headers_are_read_in_one_pass`（10 秒まで）が、混んだ機械で赤になることがある。単独の回し直しでは緑。どちらも実時間の上限で「入力の長さに比例する」ことを確かめている。
- **見直しが要る論点**: 機械の混み具合に左右されずに、比例することを確かめる形（読んだ量を数える・長さを倍にして比べる など）。
- **参照先**: `.kiro/specs/completed/parallel-visual-script/` の `tasks.md` の Implementation Notes の 6.4。

## 申し送り（crate-tangle-survey より）

- **件 13**: 全体テストの中で、確保を数えるテスト 2 本が 1 回ずつ赤になった。同じ実行ファイルで 1 本ずつ 3 回回すと、どちらも 3 回とも緑だった。
  - `crates/areka/src/runtime_tests/alloc_talk_tests.rs` の `a_long_talk_leaves_nothing_beyond_a_short_one`: 短い → 短いの区間に 1,168 バイト（確保 3,764・解放 3,743）が残り、長い → 短いの 0 と合わない。
  - `crates/areka/src/runtime_tests/alloc_talk_ways_tests.rs` の `a_long_decorated_talk_leaves_nothing_beyond_a_short_one`: 長い → 短いの区間に 4,396 バイト（確保 76,378・解放 76,354）が残り、短い → 短いの 0 を超える。
  - `areka` だけを建て済みの実行ファイルで回し直すと（`alloc_talk_*` の 3 組と残りを並べる・全体テストと同じ形）、上の 2 本は緑になり、別の 5 本が赤になった。`alloc_talk_shiori_tests` の `a_second_emo2_talk_through_shiori_leaves_no_live_bytes`（+496 バイト）、`alloc_talk_tests` の `one_allocation_carried_out_of_the_second_talk_turns_the_residue_cage_red`（40 のはずが −728）、`alloc_talk_ways_tests` の `one_allocation_carried_out_of_the_decorated_talk_turns_the_residue_cage_red`（40 のはずが −124）・`a_second_balloon_timeout_through_shiori_leaves_no_live_bytes`（−508）・`a_second_box_talk_through_shiori_leaves_no_live_bytes`（+768）。この 5 本も 1 本ずつ回すと緑だった（各 1 回）。
  - 回し直しの直後の機械は、6 つのセッションが作業中で、CPU の使用率は 68〜90% だった。
- **件 12 の追加**: `jpeg_headers_are_read_in_one_pass` も同じ全体テストで 10 秒を超えて赤になった。単独では 2〜3 秒で、3 回とも緑だった。回し直しでは `hostile_texts_of_full_size_are_converted_in_linear_time` が赤になり、混んだまま単独で回しても 1 回赤だった。
- **見直しが要る論点**: 別のスレッドの解放が、数える区間を閉じるまでに済まないことがあるか。1 本目には前に似た赤が在り、返信端が落ちるのを待つ形に直してある（`completed/windows-rs-migration/tasks.md` の 5.5）。今回も同じ原因かは確かめていない。
- **参照先**: `completed/crate-tangle-survey/tasks.md` の Implementation Notes。

## 件 3: `fake_mcp_test` の `dropped_listener_is_unreachable` がまれに赤くなる（開発者の決めで範囲に入れた）

- **中身**: 上の「申し送り（reactor-popup-menu より）」のとおり。偽の子が受け口を閉じた後の呼び出しが、`McpError::Unreachable` でなく空の答えの成功になる。
- **見込み（確かめていない）**: 閉じた番号を、並走するほかのテストの待ち受けが拾う。
- **範囲**: 原因の特定と直し。期待を緩める・再試行で通す、は取らない。

## 申し送り（audit-app-leftovers より）

- **件 13 の追加**: `alloc_talk_*` の赤が、`cargo test -p areka` を並べて回した走りでも出た。1〜2 本だけで回すとどれも緑だった。
  - `alloc_talk_tests` の `a_long_talk_leaves_nothing_beyond_a_short_one`: 長い → 短いと短い → 短いの残りが、1 回目の赤は 0 と +164、2 回目の赤は +164 と −164 だった。164 バイトの確保と解放が、数える区間の境をまたいでいるように見える（推定）。2 回目は `alloc_talk_tests::` の 5 本だけを並べた走りである。
  - ほかの走りの赤: `alloc_talk_shiori_tests` の `a_second_silent_second_change_round_trip_leaves_no_live_bytes`、`alloc_talk_tests` の `one_allocation_carried_out_of_the_second_talk_turns_the_residue_cage_red`、`alloc_talk_ways_tests` の `one_allocation_carried_out_of_the_balloon_timeout_turns_the_residue_cage_red` と `a_long_decorated_talk_leaves_nothing_beyond_a_short_one`。
  - 調べの手がかり: `emo-text-color-glyph-reuse` が、同じ足場の区間の始めと終わりに `drop_unused_pictures` を足している。
- **参照先**: `completed/audit-app-leftovers/tasks.md` の Implementation Notes（タスク 4・6.1・6.2）。

## 申し送り（reactor-list-wait-cursor より）

- **件 13 の追加**: 全体テストの段 `alloc_talk_ways_tests` で、`a_balloon_timeout_after_a_long_talk_leaves_nothing_beyond_one_after_a_short_talk` が 1 回赤になった。長い → 短いの区間に +1,168 バイト（確保 261,195・解放 261,174）が残り、短い → 短いは −1,168 バイト（確保 15,865・解放 15,886）だった。21 個の確保と解放が、2 つの区間の境をまたいだように見える（推定）。
- 同じ実行ファイルで、この 1 本だけを 5 回、組の 12 本を 1 回回し直すと、すべて緑だった。
- 1,168 バイトと 21 個は、`crate-tangle-survey` の申し送りの `a_long_talk_leaves_nothing_beyond_a_short_one` の残りと同じ数である。同じ物が境をまたいでいるかが、調べる論点になる。
- **参照先**: `completed/reactor-list-wait-cursor/tasks.md` の Implementation Notes。

## 申し送り（real-run-parts より）

- **件 13 の追加**: 全体テスト（`7b5bf7676`）の段 `alloc_talk_tests` で、`one_allocation_carried_out_of_the_second_talk_turns_the_residue_cage_red` が 1 回赤になった。残りは 40 バイトのはずが −124 バイトだった（確保 2,401 回・319,910 バイト、解放 2,405 回・320,034 バイト）。期待との差は 164 バイトで、`audit-app-leftovers` の申し送りの 164 バイトと同じ数である。
- 同じコードで、組の 5 本を 1 回、この 1 本だけを 1 回回し直すと、どちらも緑だった。`real-run-parts` はクレートと `Cargo.lock` を変えていない。
- **参照先**: `completed/real-run-parts/tasks.md` の Implementation Notes。

## 件 13 の移し先

- 件 13（`alloc_talk_*` の揺れ）は `alloc-talk-cage-flakes` へ移した。この spec では扱わない。上の件 13 の記録は、移した先が根拠として読む。

## 申し送り（text-typesetting より）

- **件 14**: `areka-emo-text` の `viewbox_draw::glyphs::reuse::tests::bake::baked_and_placed_vertical_emoji_match_the_direct_draw` が、`cargo test -p areka-emo-text -p areka-parsers` の中で 1 回赤になった（2026-12-27）。
  - 赤の文: `👨‍👩‍👧 3 縦書き=true k=1 (-1.0, 1.0) U8 Vector2 { x: 81.75, y: 79.75 } 大きい下敷き: 違う画素 8`。
  - `text-typesetting` がコードを変える前の木で出たので、その変更が原因ではない。この 1 本だけを 4 回回すと、4 回とも緑だった。原因は調べていない。
  - 色つきの字を焼いて置いた絵と、直に描いた絵の画素を比べる実 GPU の試験である。焼いた絵が誤っているのか、直の描きが揺れたのかは、赤の文からは分からない。
  - `full-test-speedup` も、所要の長い試験としてこの試験を挙げている。
- **参照先**: `completed/text-typesetting/verification/baseline.md`。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化 1: `mcp/check_script_tests.rs` の揺れ（Current State の件 3）は、`check-script-arg-checks` が直す（要件・設計・タスクが `main` に在る）。原因も分かっている（裏のスレッドの答えが、「まだ答えが無い」ことの確かめより先に届く）。**この spec の範囲から外す。**
- 前提の変化 2: 件 13 は `alloc-talk-cage-flakes` へ移した。件 3 という番号は 2 つ在る。残る件 3 は `fake_mcp_test` の方である。
- 提案（未決）: 件 14（`areka-emo-text` の色つきの字の画素）は、GPU の読み戻しの揺れをまとめて見る `wintf-gpu-test-load-flakes` へ移す。
- 触るファイル: `crates/areka/src/session_tests/readonly_sites_tests.rs`（件 1）、`crates/areka/src/mcp/dump_balloon_gpu_tests.rs`（件 6）、`crates/areka/src/markdown/{builder,images}_tests.rs`（件 12）、`areka-session` の `shell_balloon_switch_session_balloon_tests.rs`・`seat_notices_tests.rs`・`seat_closing_*_tests.rs`・`ghost_call_flow_tests.rs`・`ghost_quit_switch_tests.rs`（件 4・5・7・8）、`areka-reactor` の `foundation_tests.rs`、`real-run-kit` の `tests/fake_mcp_test.rs`、`crates/areka/tests/` の 4 ファイル（件 2・10）、`tools/perf/invoke-perf-run.selftest.ps1`。
- 件 1 のファイルは `crate-tangle-tests-home` が引っ越す木に在る。実装はその着地の後に始める。
- 規模: 10〜14 タスク。先に要るもの: 上の引っ越し。負荷を掛けて赤を再現するときは、負荷テストの机が要る。優先度の区分: B。要件定義のモデル: Opus。

## 申し送り（crate-tangle-tests-home より・2027-01-01）

- この文書が名指す `crates/areka/src/runtime_tests/` と `session_tests/` はもう無い。前の場所から後の場所を引く対応表は `.kiro/specs/completed/crate-tangle-tests-home/research.md` の 14。

## 申し送り（anchor-style-canon より・2027-01-01）

- **件 14 の追加**: 同じファイル（`viewbox_draw_glyph_bake_tests.rs`）の横書きの方 `baked_and_placed_emoji_match_the_direct_draw` も、同じテスト一式を 2 本同時に走らせたときに 1 回赤になった。単独では 2 回とも緑だった。選択肢の印もアンカーも使わない試験である。赤の文は残していない。原因は調べていない。

## 申し送り（start-menu-entry より・2027-01-01）

- **件 14 の追加**: 横書きの `baked_and_placed_emoji_match_the_direct_draw` が、完了の全体テストでも 1 回赤になった。赤の文は「位置 625.3219: 同じ描きの画素が違う」（`viewbox_draw_test_support.rs` の `switches`。同じ位置を 2 回描いた絵が違う）。同じ実行ファイルで 1 本だけを回し直すと、3 回とも緑だった。原因は調べていない。

## 申し送り（font-size-keywords より・2027-01-01）

- **件 14 の追加**: 横書きの `baked_and_placed_emoji_match_the_direct_draw` が、`cargo test -p areka-emo-text` の中で 1 回赤になった（違う画素 2）。その後の 3 回の走りでは緑だった。原因は調べていない。

## 申し送り（spine-gpu-device-release より・2027-01-01）

- **件 15**: `crates/areka-session/src/shell_balloon_switch_composite_tests.rs` の `a_composite_shell_is_switched_to_and_reloaded_with_the_tables_of_its_lenders` が、`cargo test -p areka-session` の通しの走り（`--test-threads=4`・ほかの作業場のビルドと重なった回）で 1 回赤になった。
  - 赤の文: 175 行の `assert_eq!` で `left: []`。`OnShellChanged` の呼び出しがまだ記録されていない。組に分けた走りと、回し直し 1 回では緑だった。
  - 原因の見込み（コードの読み。再現はしていない）: テストの `change()` は、切り替えの印（`SkinSwitchInFlight`）が消えるのだけを待つ。本番の `areka-runtime/src/frame/switch.rs` は、印を外すフレームで `OnShellChanged` を送るだけで、届くのを待たない。記録は SHIORI のスレッドが後から足すので、空のまま数えることがある。製品の誤りではない。
  - 直し方の案: 数える前に `frames_until(UNBOUNDED, |rig| got(rig, "OnShellChanged", 1))` で待つ。きょうだいのテスト（`shell_balloon_switch_session_lap_tests.rs`）は `got(…) && idle(…)` で待っている。
- **変わった事実**: 背骨の足場と支えは、片付けで GPU の装置を放すようになった。`areka-session` の通しの走りの最大は、1,016 スレッド・7,512 MB から 200 スレッド・1,451 MB へ減った。件 4・5・8 の赤は、前の混み方で出たものである。今も出るかを、先に確かめる。
- **参照先**: `completed/spine-gpu-device-release/verification/peak-after.md` と `tasks.md` の Implementation Notes の 7.1。

## 申し送り（`element-keyframe-motion` より・2027-01-02）

- wintf の `emit_group_sampling_tests::shrunken_group_averages_one_line_in_eight_pixels` が、絞り込んで並行に回すと時々赤になった。`element-keyframe-motion` で描画を直す前のコードでも出た。別の走りでは再現していない。原因は調べていない。

## 申し送り（`makoto-dll-host` より・2027-01-02・着地）

- **件**: SHIORI の補助のプロセスが落ちたときに、「落ちた」でなく「時間切れ」と記録される疑いが在る。**再現は確かめていない**。
- **根拠**: 落ちたプロセスへの送信も `Ipc(Timeout)` で戻るので、誤りの種類では見分けられない。MAKOTO の側では、同じ 100 ミリ秒（`HELPER_EXIT_GRACE`）の待ちで、通しのテストを何本も並べたときに取り違えが起きた。SHIORI の側（`crates/areka-kanade/src/shiori/real.rs` の `run_shiori_loop`）は、今もこの 100 ミリ秒で決める。
- **MAKOTO の側の直し**: 上限より前の失敗なら、上限を越えない範囲で 5 秒までプロセスの終わりを待つ（`crates/areka-ghost/src/makoto_peer.rs` の `exit_grace`）。
- **ここへ書く訳**: 確かめるのに、負荷をかけた走りを何度も回す必要が在る。
