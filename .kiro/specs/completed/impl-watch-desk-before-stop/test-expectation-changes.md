# 期待を変えた既存のテスト

変更前（`ff294e587`）の常時テストのうち、期待か場面の作り方を変えたものの一覧である。全部で 43 件あり、そのうち 10 件は名前も変えた。消したテストは無い。常時テストの数は、Linux で 334 件から 372 件に増えた。

「訳」の番号は `requirements.md` の要件である。

## `plan_phase_tests.rs`（19 件）

### 名前も変えたもの

| 前の名前 | 今の名前 | 変えた内容 | 訳 |
|---|---|---|---|
| `a_load_request_behind_a_merge_holder_asks_nobody_to_stop` | `a_load_request_behind_a_merge_holder_on_the_test_desk_asks_nobody_to_stop` | マージの机の持ち主が居るだけでは待たない。排他テストの机も持っている場面に替えた | 1.1, 3.1 |
| `a_merge_holder_borrows_the_test_desk_again_and_again_during_the_reserved_phase` | `waiting_merge_holders_get_the_test_desk_again_and_again_during_the_reserved_phase` | 予約の段で机を先に受けるのは、番を待っているマージの机の持ち主である | 1.2, 1.5, 1.6 |
| `the_candidate_waits_for_the_test_holder_and_the_merge_holders_in_repo_order` | `a_reserved_load_request_waits_for_the_test_holder_and_not_for_the_merge_holders` | 予約の段の負荷テストは、排他テストの机の持ち主だけを待つ | 3.1 |
| `a_sole_only_load_request_does_not_wait_for_the_test_desk` | `a_sole_only_load_request_waits_for_the_merge_holders_in_repo_order_and_not_for_the_test_desk` | リポジトリの順の確かめを、上のテストからここへ移した | 1.9 |
| `the_stop_phase_survives_a_stop_requested_participant_borrowing_the_test_desk` | `the_stop_phase_of_a_sole_only_request_survives_a_stop_requested_participant_borrowing_the_test_desk` | 停止の段で机を借りられるのは、ひとり占めだけの申し込みが先頭のときだけになった | 1.6, 1.9 |

### 名前は同じもの

| テスト | 変えた内容 | 訳 |
|---|---|---|
| `a_participant_who_joins_during_the_reserved_phase_is_not_asked_to_stop` | 予約の段を、排他テストの机の持ち主で作る | 3.1, 4.8 |
| `a_reserved_load_request_that_goes_away_changes_nobody` | 同じ | 3.1 |
| `unstop_during_the_reserved_phase_asks_nobody` | 同じ | 3.1 |
| `an_unasked_stopped_during_the_reserved_phase_is_not_applied` | 同じ | 3.1 |
| `the_stop_requests_go_out_in_the_call_that_clears_the_last_blocker` | 停止要請の前に、机を取った出来事が出る | 1.2, 1.9, 3.1 |
| `earlier_test_requests_take_the_freed_test_desk_before_the_load_request_moves_on` | 早い申し込みが済むと、負荷テストの申込者が机を取る | 1.2, 1.4, 3.1 |
| `later_test_requests_wait_until_the_load_turn_is_over` | 後ろの全体テストは、停止の段でも待つ | 1.4, 1.6 |
| `only_the_earliest_load_request_moves_on` | 後ろの負荷テストの申込者へ停止要請を出さない | 2.2, 2.6 |
| `the_incident_order_grants_the_load_test_right_after_merged` | 机を先に取り、`merged` の呼び出しで始まる | 1.2, 1.5, 3.1, 3.3, 3.4 |
| `the_next_load_request_keeps_the_stopped_when_it_can_move_on` | 次の申込者へ机が渡る | 4.4 |
| `the_next_load_request_resumes_the_stopped_when_it_cannot_move_on` | 進めない訳を、排他テストの机の持ち主に替えた | 4.5 |
| `unstop_during_the_stop_phase_asks_again_even_while_the_test_desk_is_lent` | ひとり占めだけの申し込みの場面に替えた | 1.6, 1.9 |
| `a_state_with_stop_requests_from_the_old_rules_is_the_stop_phase` | 古い形を引き継ぐと、申込者が空いた机を取る | 7.3, 7.4 |
| `a_state_without_stop_requests_is_the_reserved_phase_and_moves_on_when_clear` | 進むときに机を取る | 1.2 |

## `plan_stop_tests.rs`（8 件）

| テスト | 変えた内容 | 訳 |
|---|---|---|
| `a_load_request_asks_the_working_participants_to_stop_with_the_reason` | 停止要請の前に、机を取った出来事が出る | 1.2 |
| `a_stop_round_trip_reports_one_event_per_change` | 同じ | 1.2 |
| `merge_holders_and_merge_waiters_are_not_asked_to_stop_and_the_grant_waits_for_merged` | マージの机の持ち主が居ても、ほかの参加者へ停止要請が出る | 3.1, 3.3, 3.4 |
| `a_participant_who_joins_while_a_load_test_is_wanted_or_held_is_asked_to_stop` | 待たれている間の場面を、机を取った後にする | 4.8 |
| `the_grant_comes_when_the_last_participant_who_has_not_stopped_leaves` | 離脱の呼び出しでは、ひとり占めだけが渡る | 1.7 |
| `unstop_is_followed_by_new_stop_requests_while_a_load_test_without_the_mark_is_wanted` | 机を持つ申込者から出し直される | 4.6 |
| `a_queued_load_test_keeps_everyone_stopped_and_takes_the_desk_next` | 次の申込者が机を取り、止まった者は再開しない。申込者自身の停止要請の理由も、申込者へ付け替わる | 4.4, 1.8 |
| `a_load_request_from_a_stopped_participant_does_not_hold_back_the_candidate` | 同じ | 4.4, 1.8 |

## `plan_turns_tests.rs`（7 件）

| テスト | 変えた内容 | 訳 |
|---|---|---|
| `test_and_sole_are_granted_at_once_in_one_call` → `test_and_sole_are_both_granted_in_one_call_when_everyone_has_stopped` | 全員が止まっていれば、机とひとり占めが同じ呼び出しで順に渡る | 1.2, 1.7 |
| `test_and_sole_get_nothing_while_the_sole_desk_cannot_be_granted` → `a_load_request_only_takes_the_test_desk_while_the_sole_desk_cannot_be_granted` | ひとり占めが渡せなくても、机は先に取る | 1.2, 3.1, 3.3 |
| `while_a_load_test_waits_the_test_desk_goes_only_to_the_asked_and_merge_holders` → `while_a_request_with_sole_waits_the_test_desk_goes_only_to_those_the_phase_allows` | 机を受けられる者を、段と申し込みの種類ごとに分けた | 1.5, 1.6, 1.9 |
| `a_later_test_request_of_a_merge_holder_overtakes_a_waiting_load_test` | 追い越せるのは予約の段だけである | 1.5 |
| `a_stopped_participant_gets_the_test_desk_in_the_call_that_resumes_it` | 番を待つ間に再開しない | 2.8 |
| `reporting_stopped_frees_the_test_desk_and_records_it_once` | 空いた机を、先頭の申込者が取る | 7.4 |
| `return_frees_the_named_desk_or_everything_and_refuses_desks_not_held` | 両方の机の持ち主が、排他テストの机だけを返すことを断る | 4.11 |

## ほかのファイル（9 件）

| ファイル | テスト | 変えた内容 | 訳 |
|---|---|---|---|
| `plan_liveness_tests.rs` | `every_reachable_state_keeps_the_invariants_and_drains_cooperatively` | 不変の決まりを新しい順に合わせ、出来事の検査を足した | 10.1, 10.3 |
| `plan_liveness_tests.rs` | `merge_holder_test_load_wait_and_stop_requested_ui_test_all_drain` | 番の来る順が変わった | 1.2, 1.6 |
| `plan_desk_tests.rs` | `a_load_request_joins_and_gets_the_desk_at_once_when_nobody_has_to_stop` | 出来事が、机とひとり占めの 2 件になった | 1.2, 1.7 |
| `plan_desk_tests.rs` | `watch_start_keeps_the_status_and_clears_the_awaiting_mark` | 待つ間に、申込者が机を持つ | 1.2 |
| `plan_reclaim_tests.rs` | `reclaiming_the_merge_holder_lets_the_waiting_load_test_take_its_desk_in_the_same_call` → `reclaiming_the_merge_holder_lets_the_waiting_load_test_start_in_the_same_call` | 机はすでに持っているので、回収の呼び出しで始まる | 3.3, 3.4 |
| `status_tests.rs` | `load_request_in_the_stopping_phase_shows_no_waiting_for` → `stopping_phase_names_the_participants_and_merge_holders_it_waits_for` | 停止の段でも、待つ相手を出す | 6.4, 6.7 |
| `status_tests.rs` | `load_request_shows_its_phase_and_who_it_waits_for` | 予約の段の待つ相手から、マージの机の持ち主が外れた | 3.1, 6.5 |
| `cli_commands_tests.rs` | `status_changes_nothing_and_keeps_japanese_values_off_the_terminal` | `test=` と `holder=` に申込者が載り、`waiting-for=` が付く | 3.1, 6.1, 6.4 |
| `cli_args_tests.rs` | `usage_shows_the_design_note_under_each_named_command_line` | `request` と `stopped` の注記の前半 | 9.5 |

## 実機テスト `tests/real.rs`（2 件・Linux では走らせていない）

上の 43 件には数えていない。Windows の PC で `--ignored` を付けて走らせて確かめる。

| テスト | 変えた内容 | 訳 |
|---|---|---|
| `a_sole_request_stops_the_others_and_return_resumes_them` | 机を取った記録・停止要請の記録・ひとり占めの記録が、この順に別々の行で残ることを足した。止まった参加者の再開の待ちを殺すと、待ちの記録だけでなく参加者ごと外れる | 4.12, 6.6 |
| `clear_ends_every_running_wait_and_watch_with_3` | マージの机の持ち主が居ても、申し込みの直後に停止要請が出る | 3.1 |
