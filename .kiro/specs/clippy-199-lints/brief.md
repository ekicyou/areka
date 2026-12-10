# Brief: clippy-199-lints

> 2026-10-03 `/kiro-discovery` で起票（`areka-P0-mcp-server-core` の `/kiro-complete` の棚卸で回収。セッションのチップ「Fix clippy 1.99 lints across workspace」を spec 化）。file:line は起票時（`claude/areka-p0-mcp-server-core-b1d479` の HEAD）＝着手時に引き直す。

## Problem

開発者と各 spec の実装・レビュー係が `cargo clippy -- -D warnings` を門として使えない。ツールチェーンの clippy が 1.99 に上がって新しい lint が既存のコードに出るようになり、`cargo clippy --workspace --all-targets -- -D warnings` が赤のまま。そのせいで、各 spec の変更が新しい警告を足していないかを clippy で確かめられない（`areka-P0-mcp-server-core` のレビューは `-p areka-mcp` に絞り、`-p areka` は「既存の指摘で赤」と断って通した）。

## Current State

- 実測（2026-10-03・`cargo clippy --workspace --all-targets --keep-going -- -D warnings`）の指摘の場所:
  - `dola`: `validate/rules.rs` 11・`validate/mod.rs` 3・`runtime/timeline_manager/mod.rs` 2・`runtime/loop_controller/tests.rs` 2・`runtime/{subscription_manager,instance_manager}/mod.rs`・`runtime/{conflict_resolver,facade}.rs`・`compile/resolve.rs:284`（`too_many_arguments`）各 1
  - `areka-emo-compose`: `plan.rs:363`（`collapsible_if`）・`composer_tests.rs` 2・`golden_tests_test_support.rs`・`golden_tests_surface1000_bind_tests.rs`・`blit_transparent_alpha_tests.rs`
  - `areka-kanade`: `shiori/real.rs`・`schedule/user_break_tests.rs`・`actor_raise_reply_tests.rs`
  - `areka-shiori-client`: `tests/lifecycle_cyclic_e2e.rs` 4・`tests/lifecycle_kill_e2e.rs` 2
  - `shiori-abi`: `ergonomic.rs`
  - `areka`（上流が赤で止まるため上の実測には出ない。`--no-deps` の別の実測で約 19）: `app_exit.rs`・`boot_config.rs`・`emo2_boot/*`（`frame/wiring.rs:168` ほか）・`ghost_session.rs`・`input_events/balloon.rs`・`placement/*`（`config.rs:165`・`follow/window_move.rs:452`・`spawn.rs:719/732`・`persist.rs:287`・`transition_diag.rs:768`）・`update/procedure.rs`
- `tools/test-all.ps1` に clippy の段は無い（全体の門は fmt と全テスト）。だから赤でも誰も止まらない。
- 新しいクレート `areka-mcp` は `-D warnings` で緑（指摘 0）。

## Desired Outcome

- `cargo clippy --workspace --all-targets -- -D warnings` が緑。
- 振る舞いは変わらない（全体テストが緑のまま・テストの期待値の書き換え 0）。
- `too_many_arguments` のように意図して残す形は、`#[allow]` ではなく `#[expect(clippy::…, reason = "…")]` で理由を書く（使われなくなれば警告で外し忘れに気付ける）。

## Approach

lint ごとに clippy の提案どおりの機械的な直しを当てる（`collapsible_if` は条件の合流・`needless_*` は削る、など）。直すと読みにくくなる・API の形が変わるものだけ `#[expect(reason)]` で残す。クレートごとにまとめて 1 コミットずつ。

## Scope

- **In**: 上の場所の lint の解消（本番コードとテスト）。`#[expect]` を置く場合の理由の文。
- **Out**: 振る舞いの変更・リファクタ（lint を消す以上の書き換え）・公開 API の形の変更・依存の追加・ツールチェーンの版の固定や上げ下げ。

## Boundary Candidates

- クレート単位（dola／areka-emo-compose／areka-kanade／shiori 系／areka）。並走中の spec と触るファイルが重なるクレートは後回しにして、重ならないクレートから順に直せる。

## Out of Boundary

- `tools/test-all.ps1` へ clippy の段を足すこと（下の議題。足すなら別の判断で）。
- `vendors/` 配下（別リポジトリ）。

## Upstream / Downstream

- **Upstream**: なし（ツールチェーンの clippy 1.99）。
- **Downstream**: 以後のすべての spec の実装・レビューが `-D warnings` を門に使える。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `areka/src/placement/*`・`emo2_boot/*`・`ghost_session.rs`・`areka-kanade` に触る並走中の spec（roadmap の「直列の列」）と重なりうる。着手のときに台帳の「並び」で空き席を選び、重なるクレートは列が空くまで待つ。直接修正候補 2（`placement/` の `#[allow(dead_code)]` の掃除）と同じファイルに触るので、まとめて片付けてよいかは着手時に決める。

## Constraints

- 1 ファイル 1,000 行の番人（`crates/log-capture-kit/tests/file_length_guard_test.rs`）を超えない。
- 検証は `pwsh -NoProfile -File tools/test-all.ps1`（fmt＋全テスト）と `cargo clippy --workspace --all-targets -- -D warnings`。
- **議題（要件の段）**: `tools/test-all.ps1` に clippy の段（`-D warnings`）を足すか。足せば今後の退行を止められるが、ツールチェーンが上がるたびに既存のコードで赤になり、関係の無い spec の完了が止まる。

## `areka-P0-animated-image-playback` からの申し送り（2026-10-07・完了時の棚卸）

- 実装中（2026-10-06）に `cargo clippy --all-targets -- -D warnings` で、上の列挙の外の赤を 2 件見た: `areka-seriko` の `actor.rs` の `large_enum_variant` と `looper.rs` の `collapsible_if`（どちらも本 spec の前から）。
- 列挙済みの赤も 10-06 時点で残っている: `areka-emo-compose` のテスト 5 か所の `chunks_exact`（`blit_transparent_alpha_tests.rs`・`golden_tests_surface1000_bind_tests.rs`・`golden_tests_test_support.rs`・`composer_tests.rs` ×2）と `dola` の 21 件。
- 本 spec は `areka-seriko` の `table.rs`・`looper.rs`・`parts.rs`・`timeline.rs`・`state.rs`・`actor.rs` を触ったので、着手のときに行の位置を引き直す。

## 2026-10-23 `shiori4-api` からの申し送り

- 開発者の決定（10-23「COM-SHIORI インターフェースの作りかけは排除し、shiori4 に完全移行」）で、`crates/shiori-abi/`（COM の面）と `crates/shiori4-testdll/` は `shiori4-api` が消す。この spec が着手するときに、まだ残っていれば受け持ちから外してよい（直しても消えるファイル）。

## 件 1（2026-10-31 `animated-surface-log-flood` の申し送り）: emo-compose のテストの `chunks_exact` が今も残り、emo-present のテストにも 7 件ある

> 出どころ: `animated-surface-log-flood` の実装中の clippy（rustc・clippy 1.99.1）。どれも同 spec の前からの指摘で、同 spec は自分が変えた所の指摘だけを直した。2026-10-31 に `cargo clippy -p <クレート> --no-deps --all-targets` で測り直した（worktree の HEAD `c7b1fdb47`）。

- **`areka-emo-compose` のテスト 5 か所（列挙済み・今も残る）**: `chunks_exact` を定数の幅で使う（`chunks_exact_to_as_chunks`）。`blit_transparent_alpha_tests.rs:60`・`golden_tests_surface1000_bind_tests.rs:89`・`golden_tests_test_support.rs:168`・`composer_tests.rs:841`・`composer_tests.rs:893`。上の 10-07 の申し送りの 5 か所と同じ（行は動いた）。`-p areka-emo-compose --no-deps --all-targets` の指摘はこの 5 件だけ（`plan.rs` の `collapsible_if` は出ない）。
- **`areka-emo-present` のテスト 7 件（列挙の外・新しく見つけた）**: `--no-deps --all-targets` の指摘は全部テストのファイルで、本番のコードは 0 件。
  - `chunks_exact_to_as_chunks` 4 件: `shell_target_template_tests.rs:153`・`presenter_budget_steady_state_tests.rs:230`・`presenter_budget_equivalence_tests.rs:228`・`presenter_budget_equivalence_tests.rs:341`。
  - `type_complexity` 2 件: `display_tests.rs:63`・`balloon_target_tests.rs:378`。
  - `assertions_on_constants` 1 件: `presenter_budget_equivalence_tests.rs:533`。
  - 実装中に見た `hub.rs:269` の `collapsible_if` は、同 spec のタスク 3.6 の後は出ない（10-31 の測りで 0）。
- **`--no-deps` を付けないと**、`-p areka-emo-present -- -D warnings` は依存の `dola` の既存の 21 件（`collapsible_if` ほか）で止まる。上の列挙の段 1（`dola` の `validate/`・`runtime/`・`compile/`）と同じもの＝新しい起票はしない。
- **触るファイル**: 本 spec の段 2 に `crates/areka-emo-present/src/` のテスト 5 本（`balloon_target_tests.rs`・`display_tests.rs`・`presenter_budget_steady_state_tests.rs`・`presenter_budget_equivalence_tests.rs`・`shell_target_template_tests.rs`）が加わる。クレートの数は 9（`areka-emo-present` を足す）。emo-present の `presenter/` を触るほかの spec とは、テストのファイルが重ならないか着手のときに照らす。
- **規模**: +1 タスク（emo-present のテスト 5 本・機械的な直し）。

## 2026-11-13 `audit-dola` の記録（要件 9.4）: dola の分は済んだ

- dola の段 1 の 21 件と統合テストの 3 件・lib test の 2 件は `audit-dola` が直した（枝 `claude/kiro-start-audit-dola-58361c`・タスク 15.1 ほか）。この spec は dola を直し直さなくてよい。
  - 段 1 の 21 件（`validate/rules.rs`・`validate/mod.rs`・`runtime/timeline_manager/mod.rs`・`runtime/{subscription_manager,instance_manager}/mod.rs`・`runtime/{conflict_resolver,facade}.rs`・`compile/resolve.rs`）: `collapsible_if` は振る舞いを変えずに畳んだ（一部は同 spec のほかの直しで消えた）。`instance_manager/mod.rs` の `too_many_arguments` は `create_instance` ごと消した。`compile/resolve.rs` の `too_many_arguments` は `#[expect(clippy::too_many_arguments, reason = "…")]` で理由を書いて残した。`facade.rs` の `doc_lazy_continuation` は字下げを直した。
  - 統合テストの 3 件: `assertions_on_constants`（`tests/cue/schedule_test.rs`・`const { assert!(..) }` にした）・`module_inception`（`tests/runtime/conflict_resolution_test/conflict_detection.rs` の入れ子の mod を外した）・`single_match`（`tests/runtime/facade_test/termination.rs`・`.expect(..)` と `assert_eq!` にした）。
  - lib test の 2 件: `runtime/loop_controller/tests.rs` の `manual_range_contains`（1 件は `contains` へ直し、1 件はテストごと消えた）。
- 着地の後は `cargo clippy -p dola --all-targets --no-deps -- -D warnings` が警告 0。上の 10-07・10-31・11-01 の申し送りの「`dola` の 21 件」もこれで済み。

## 2026-11-14 `audit-shiori-host32` の記録: areka-shiori-* の分は済んだ

- `areka-shiori-client/tests/lifecycle_{cyclic,kill}_e2e.rs` の `clippy::drop_non_drop` の 3 件（Drop を持たない `Shiori3Client` を `drop` していた・借りは最後に使った所で終わる）は `audit-shiori-host32` が `drop(client)` を消して直した。実測の「cyclic 4・kill 2」の残りは、同 spec のほかの直しで先に消えていた。この spec は areka-shiori-* を直し直さなくてよい。
- 着地の後は `cargo clippy -p areka-shiori-client -p areka-shiori-host-ipc --all-targets` と i686 の `cargo clippy -p areka-shiori-host -p areka-shiori-host-ipc -p areka-shiori-testdll -p areka-shiori-testdll-loadu --all-targets --target i686-pc-windows-msvc` がどちらも警告 0。

## 2026-11-14 `audit-emo-atlas` の記録: emo-compose のテストと areka-sakura の `drive.rs` の分は済んだ

- `areka-emo-compose` のテストの `chunks_exact_to_as_chunks` の残り 3 件（`golden_tests_test_support.rs` の `opaque_pixel_count`・`composer_tests.rs` の 2 件）は、`audit-emo-atlas` が完了時の棚卸で `as_chunks::<4>()` に直した（`composer_tests.rs` の 2 件は clippy の勧めどおり `.contains(&[..])`）。`blit_transparent_alpha_tests.rs`・`golden_tests_surface1000_bind_tests.rs` の分は、それより前に消えていた。
- `areka-sakura/src/drive.rs:325` の `drain_collect`（`self.sinks.drain(..).collect()`）は `std::mem::take(&mut self.sinks)` に直した。
- 着地の後は `cargo clippy -p areka-emo-compose -p areka-sakura --all-targets -- -D warnings` が警告 0（ツールチェーンの clippy は rust-1.100.0 の版）。この spec は emo-compose と areka-sakura を直し直さなくてよい。

## 2026-11-15 `audit-placement-core` の記録: 配置の crate の分は重ならず、消えた指摘も無い

- `audit-placement-core`（タスク 8.2）が `cargo clippy -p areka-placement --all-targets --features test-support` を 1 回回し、着手の前（`main` との分かれ目 `2f664eb6`）と比べた。この spec の直しと重なる指摘は 0 件で、消えた指摘も 0 件。直しの途中で足した型の複雑さ（`type_complexity`）2 件（`chain_rule_tests.rs`・`reseed_tests.rs`）は、同じタスクで `type` の別名にして消した。
- 今も残る配置の crate の指摘（どれもこの spec の前から）:
  - 本番のコード 6 件: `type_complexity` 4 件（`follow/window_move.rs:438`・`follow/work_area.rs:285`・`spawn.rs:776`・`spawn.rs:789`）・`needless_lifetimes` 1 件（`persist.rs:329`）・`too_many_arguments` 1 件（`transition_diag.rs:754`）。上の Current State の `follow/window_move.rs:452`・`spawn.rs:719/732`・`persist.rs:287`・`transition_diag.rs:768` と同じもの（行は動いた）。`config.rs:165` は着手の前から出ない。
  - テスト 14 件: `type_complexity` 3 件（`follow_balloon_limit_tests.rs:487`・`follow_drag_end_limit_tests.rs:410`・`persist_restore_tests.rs:654`）・`manual_is_multiple_of` 3 件（`zorder_chain_tail_order_tests.rs:110`・`zorder_chain_inversion_order_tests.rs:46`・`:101`）・`bool_assert_comparison` 4 件（`placement_windowposition_vocab_tests.rs:126`・`:168`・`:201`・`:219`）・`assign_op_pattern` 1 件（`follow_balloon_limit_tests.rs:384`）・`assertions_on_constants` 1 件（`balloon_offset_persist_roundtrip_tests.rs:327`）・`clone_on_copy` 1 件（`spawn_zorder_pair_deferred_tests.rs:184`）・`useless_vec` 1 件（`follow_drag_end_gate_tests.rs:337`）。`follow*`・`transition_*` は追随の持ち物（`audit-placement-follow` は完了済み）。
- 同じ走りで依存の `wintf` に 53 件が出る（`--no-deps` を付けないと `-D warnings` はそこで止まる）。

## 2026-11-22 `audit-areka-input-menu` の記録: areka-input は緑・areka-runtime に clippy 1.100 の指摘が残る
- `cargo clippy -p areka-input --all-targets --no-deps -- -D warnings` は警告 0。
- `cargo clippy -p areka-runtime --all-targets --no-deps -- -D warnings` は、`audit-areka-input-menu` が触らない 9 ファイル（`frame/wiring.rs`・`frame/zorder_drain.rs`・`frame_test_support.rs`・`hover_inject.rs`・`skin_switch.rs`・`switch_assets.rs`・`lib.rs`・`balloon_visibility_tests.rs`・`frame_dpi_reproject_tests.rs`）の clippy 1.100 の指摘 11〜12 件で止まる。`--no-deps` を外すと、依存の `areka-parsers`・`dola` の `collapsible_if` でも止まる（11-13 の dola の記録の後に clippy が 1.100 へ上がって出たもの）。

## 申し送り（seriko-talk-clock-fidelity より・2026-11-28）: clippy 1.100 の残り

- `seriko-talk-clock-fidelity` が触ったクレートを `--no-deps -D warnings` で回すと、この spec の枝で触っていない行の指摘だけで止まる（変えた行には 0 件）。
  - `areka-seriko`: `output.rs:16`・`output.rs:17`・`state.rs:35` の `doc_nested_refdefs`（ここで lib のビルドが止まり、下流の crate の指摘まで届かない）。
  - `areka-emo-text`: clippy 1.100 の指摘が多数（`canvas.rs`・`choice.rs`・`draw_metrics.rs`・`draw_line_store.rs`・`viewbox.rs`・`viewbox_diff.rs`・`sink.rs` と多くのテストファイル。`chunks_exact_to_as_chunks`・`type_complexity`・`collapsible_if`・`manual_is_multiple_of` など）。
  - `areka-runtime`: 11-22 の記録と同じ 9 ファイル（`lib.rs` の `wire_runtime` の `too_many_arguments` は今 428 行目）。
  - `areka`: テスト・`install`・`mcp`・`menu`・`roots`・`session`・`update` の各ファイルと例 2 本。
  - 依存の `areka-parsers` の `shell/decode.rs:251` の `collapsible_if`（`--no-deps` を外すとここで止まる）。
- 測り直しの最初のタスクで、上の範囲を列挙に入れる。

## 申し送り（emo-balloon-merge-log-overlap より・2026-11-28）: clippy 1.100 の残り

- この spec の枝で触ったクレートを `--all-targets --no-deps -D warnings` で回すと、触っていない行の指摘だけで止まる（変えた行と新しいテストのファイルには 0 件）。
  - `areka-emo-present`: テスト 4 本の 5 件（`balloon_target_tests.rs:243`・`mount_extent_tests.rs:27`・`presenter_budget_equivalence_tests.rs:158`・`:162`・`shell_target_template_tests.rs:146`。`type_complexity` と `chunks_exact_to_as_chunks`）。件 1 の 7 件のうち残っているもの。
  - `areka-placement`: 20 件。11-15 の記録と同じもの。
  - `areka-session`: 16 件（`app_exit.rs`・`boot_config.rs`・`boot_resolve_*_tests.rs`・`ghost_session*.rs`・`log_history.rs`・`reload_skin_tests.rs`・`runtime_boot.rs`）。
- 測り直しの最初のタスクで、上の範囲を列挙に入れる。

## 申し送り（extent-element-offset より・2026-11-28）: clippy 1.100 の `collapsible_if`

- `cargo clippy -p areka-parsers --all-targets -- -D warnings` が `crates/areka-parsers/src/shell/decode.rs:245`（`strip_prefix("collision")` の枝）の `clippy::collapsible_if` で止まり、依存する crate の厳しい clippy もそこで止まる。`areka-parsers`・`areka-emo-compose`・`areka-emo-present` とその依存を回すと同じ型の指摘が 14 件あり、`wintf` は 51 件で止まる。
- 測り直しの最初のタスクで、上の範囲を列挙に入れる。

## 申し送り（mcp-set-property より・2026-11-29）

- ツールチェーンが rustc 1.100.1（2026-11-25）に上がり、`cargo clippy -p areka --all-targets -- -D warnings` は上流の `areka-parsers/src/shell/decode.rs:245`（`collapsible_if`）で止まる。`-D warnings` を外すと、ほかに `areka-emo-text`・`areka-placement`・`areka-runtime`・`areka-session` と本体の試験に警告が出る。本体の `mcp/get_status_tests.rs`（43・109 行）と `mcp/mcp_tests.rs`（258・274・284・320 行）には `ok().expect()` の指摘が出る。着手のときに 1.100 の lint で数え直す。

## 2026-12-03 棚卸㊼の再測定（main `75c968c7`）
`cargo clippy` は走らせていない（共通の決まり）。上の記録と git の差分からの数え。ツールチェーンは rustc 1.100.1。
- **前提の変化**: dola・`areka-shiori-*`・emo-compose のテスト・`areka-sakura/src/drive.rs` の分は各 audit が直した（上の記録）。`areka-parsers/src/shell/decode.rs` の `collapsible_if`（11-28・11-29 の申し送り）は ✅ `animated-image-import`（#530）が畳んだ＝`areka-parsers` で止まる件は消えた見込み。✅ `shiori4-api`（#534）が crate を `areka-shiori-*` へ改名し `areka-shiori-client/src/` を書き換えた（32 ファイル）。`shiori-abi` は今も在り、消すのは `shiori4-com-retire`（`shiori4-api` ではない）。✅ `compose-f16-precision` が wintf の描画と emo-present を大きく触った＝wintf の約 53 件・emo-present のテストの件は数え直し。
- **触るファイル**: 残り＝`areka-emo-text`（`canvas.rs`・`choice.rs`・`draw_metrics.rs`・`draw_line_store.rs`・`viewbox.rs`・`viewbox_diff.rs`・`sink.rs` と多くのテスト）・`areka-emo-present` のテスト 4 本・`areka-placement`（本番 6・テスト 14）・`areka-runtime`（`frame/wiring.rs`・`lib.rs` ほか 9 ファイル）・`areka-session`（`boot_config.rs`・`ghost_session*.rs` ほか 16 件）・`areka-seriko`（`output.rs`・`state.rs` の `doc_nested_refdefs`）・`areka-kanade`・`areka` 本体（`mcp/get_status_tests.rs`・`mcp/mcp_tests.rs` ほか）・wintf（約 53 件）。新しいファイル・依存の追加・emo-text の席は無い。
- **規模**: 丸ごと 1 本なら 14〜20（最初のタスクで 1.100 の lint で数え直す）。
- **先に要るもの**: 働きの上では無し。v0.2.0 の未完了と重なる＝`multi-ghost-runtime`（`areka-session` の `boot_config.rs`・`ghost_session*.rs`・`areka-runtime/src/frame/wiring.rs`・placement の `spawn.rs`・`persist.rs`）・`seriko-trigger-lottery-gaps`（seriko）・`instant-to-interrupt-ticks`（wintf・`areka-runtime`・`areka-session`）・`windows-rs-migration`（全部）。wintf の分は v0.2.0 の改造の後に直す方が二度手間にならない。`temp-path-exceptions-to-target` はこの spec の後。人や外の待ち・静かな机・長い走行は要らない。
- **優先度の区分**: C のまま。
- **要件定義のモデル**: Opus のまま。
- **分割の案**: 切らない（v0.2.0 の後に丸ごと 1 本で取る）。棚卸㉝の段 1 は audit が済ませたので消えた。
- **見つけた穴・古くなった記述**: 本文 Current State の dola・`areka-shiori-client`・`shiori-abi`・emo-compose の行は済み（`shiori-abi` は `shiori4-com-retire` が消す）。本文の「`areka` 約 19」は古い（実数は数倍の見込み）。議題（`tools/test-all.ps1` に clippy の段を足すか）は持ち越し。

## 申し送り（shiori4-com-retire より）

- `crates/shiori-abi/` は消えた。Current State の `shiori-abi`: `ergonomic.rs` の行は対象が無い。

## 申し送り（idle-alloc-churn より）

- rustc 1.100.1 の `cargo clippy --all-targets -- -D warnings` が、`idle-alloc-churn` が触っていない既存の行で赤のまま残っている。数は wintf 64 件・`areka-emo-text` 27 件ほか（2026-12-08 の実装中の数え）。
- `idle-alloc-churn` が触ったファイルの中にも、変えていない行の指摘が残る: `areka-emo-text` の `draw_line_store.rs:124`・`actor_runtime_frame_tests.rs:240`・`lookahead_tests.rs:368`/`436`。
- `idle-alloc-churn` は `areka-seriko` の `actor.rs`・`looper.rs` を 1,000 行の目安に収めるため、`actor_shell_arm.rs`・`looper_play.rs` へ関数を逐語で移した。上の 10-06 の記録の `actor.rs` の `large_enum_variant`・`looper.rs` の `collapsible_if` を数え直すときは、移した先のファイルも見る。

## 2026-12-11 棚卸55の申し送り（main cf24ffd7）

- ✅ `idle-talk-growth` の実装の記録: `cargo clippy -p areka --all-targets -- -D warnings` が、触っていない束縛のクレート（`crash-report-kit`・`wintf-winmsg-executor`・`areka-shiori-host-ipc`）の既にある使われない定義（dead_code）で赤。
- ✅ `reactor-foundation` の実装の記録: `cargo clippy -p areka -- -D warnings` が各クレートの `bindings.rs` と既にある試験で赤。`--no-deps` を付けないと `wintf-winmsg-executor` の使われない定数で落ちる。どちらもこの spec の範囲（ワークスペース全体を `-D warnings` で緑にする）で直す。
