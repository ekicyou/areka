# ギャップ分析: crate-tangle-tests-home

- 測った版: `59c63ebc0`（`crates/` の中身は main `69fb9a8e7` と同じ）
- 測り方: ソースを読むスクリプトと `cargo metadata --no-deps`。`cargo` のビルドとテストは走らせていない。
- 「確か」は、`use` か定義を読んで確かめたことを指す。「推測」は、名前を字面でたどって得たことを指す。字面でたどる方法は、型の推論で決まるメソッドの持ち主を見落とすことがある。
- パスは `crates/` からの相対で書く。

## 1. 要点

- **移せる**: 4 つの木のテストは、今も下のクレートの `pub` の物だけでコンパイルが通っている。下へ移すために本番のコードの公開を広げる所は見つからなかった。
- **一番大きな決めごとは `SpineHarness` の置き場**: 要件 1 と 4 に従って areka-session の `test-support` へ置くと、`test-support` の付ける物が増え、要件 5.3 とテスト用クレートの決まりに当たる（6 章）。
- **本体に残る数は多い**: 字面で数えると、397 本のうち 155 本ほどが本体の物を使う。うち 21 本は、切替の足場 `switch_rig` が本体の系を登録することだけが理由である。
- **走っている spec と重なる**: `install-package-type` は `session_tests` の支えを使う 3 ファイルを直す。roadmap の順の表には、この組が無い。
- **今は満たしていない要件が 1 つある**: 確保のテストの組は、名前が 1 本も当たらなくても緑になる（要件 6.5）。

## 2. テストごとの置き場

### 2.1 数（推測）

使う物の持ち主のうち、最も上の層で数えた。支えの中もたどった。

| 木 | 本体 | session | input | runtime | placement | どれも使わない | 計 |
|---|---|---|---|---|---|---|---|
| `areka/src/runtime_tests` | 49 | 157 | 4 | 30 | 12 | 2 | 254 |
| `areka/src/session_tests` | 104 | 26 | 0 | 0 | 0 | 0 | 130 |
| `areka/src/placement_tests` | 1 | 9 | 0 | 1 | 2 | 0 | 13 |
| `areka-runtime/src/placement_tests` | — | — | — | 191 | — | — | 191 |

読み方の注意:

- `runtime_tests` の placement 12 本は、試す物から見ると runtime に近い。8 本は `frame_shell_box_align_tests` で、親のファイルの足場 `Cage` を使う。2 本は `assets_tests` で、試す物は runtime の `assets` である。残る 2 本は `alloc_idle_tests` の席の一覧のテストである。
- `placement_tests` の session 9 本は、`areka_session` の `crate_source!` と `crate_path` を通るだけで、試す物は下の層のソースである（4.3）。
- `runtime_tests` の runtime 30 本には、落ちの報告の据え付けを確かめる `runtime_tests/mod.rs` の 1 本を含む。実行ファイルの前提を確かめるテストなので、本体に残る（要件 1.6）。

### 2.2 `areka/src/runtime_tests`

**本体の物を使うファイル**

| ファイル（本数） | 使う本体の物 | 確かさ |
|---|---|---|
| `consumer_ledger_agreement_tests`（5） | `install`・`update`・`seat_cues`・`window_open_cue` | 確か |
| `alloc_talk_tests`（5）・`alloc_talk_shiori_tests`（8）・`alloc_talk_ways_tests`（12） | 支え `alloc_talk_test_support` の `InstallCueSink`・`UpdateCueSink`・`seat_cues` | 確か |
| `frame_stay_on_top_lifecycle_tests`（3） | 支え `switch_rig` だけ | 確か |
| `property_set_ports_tests`（1） | `mcp` と `switch_rig` | 確か |
| `script_impact_tests`（11 のうち 10） | 本体の物。残る 1 本（起動の回数）は runtime まで | 推測 |
| `strict_judges_tests`（4 のうち 3） | 1 本は `mcp::check_script_judge`。2 本は `doc/ssp-mcp/areka-tools.md` を読むだけ。残る 1 本は session | 確か |
| `spine_many_scope_tests`（2 のうち 1） | `menu`。残る 1 本は session | 確か |
| `zorder_wiring_tests`（2 のうち 1） | `include_str!("../main.rs")`。残る 1 本は `crate_source!` | 確か |

**areka-session が最も上のファイル**

- `SpineHarness` を使うもの: `alloc_idle`（7 のうち 5）・`append_choice`（6）・`append_script`（4）・`spine_boot_smoke`（3）・`spine_close_wiring`（1）・`spine_conformance_lap`（1）・`spine_conformance_support`（10 のうち 1）・`spine_conformance_support_stage`（2）・`spine_display`（4）・`spine_move_cue`（1）・`parallel_script`（6）・`parallel_seat`（3）・`parallel_window`（5）・`spine_seriko_loop`（4）・`spine_talk_close`（2）・`spine_text_scale`（3）・`spine_third_scope_talk`（1）・`timed_window_integration`（3）
- 本番の `areka_session::boot_seam::restore_merged_placements` を使うもの: `frame_chain_finalize_persist`（9）・`…_persist_nowrite`（2）・`…_persist_restart`（2）
- session の本番の物を直に使うもの: `shell_carry`（2・`reload::carries_shell_state`）・`frame_schedule`（2・`ghost_quit`）・`consumer_ledger_parallel`（3 のうち 2）
- 席を組む支え（`seat_for_test`・`seat_slot_for_test`・`GhostSession::for_test`）を通るもの（推測。1 本ずつの確かめは対応表で行う）: `frame/switch_finish`（16 のうち 15）・`switch_finish_box`（3）・`switch_finish_face`（3）・`switch_finish_props`（4）・`switch_reload`（6）・`switch_stay_on_top`（2）・`switch_seat_pair`（2）・`switch_cursor`（1）・`switch_tests`（12 のうち 11）・`status_report`（8）・`status_report_stage`（3）・`window_state`（4）・`balloon_visibility_phase_notice`（5）・`frame_move_order`（1）・`frame_attach_carry`（3）・`frame_visibility_integration`（6 のうち 2）・`frame_shell_box_integration`（3）・`frame_balloon_timeout_notice_e2e`（2）・`frame_scale_notice_integration`（6 のうち 2）

最後の組は試す物が areka-runtime で、session の物は席を組む支えだけである。要件 1.7 の場合に当たる。

**下の層まで**

| ファイル（本数） | 層 | 確かさ |
|---|---|---|
| `frame_shell_box_arrow_tests`（4） | input | 確か |
| `frame_chain_finalize_restart_tests`（4）・`frame_chain_finalize_remembered_tests`（3） | runtime | 確か |
| `frame_shell_box_raise_tests`（3）・`frame_shell_box_align_tests`（8） | runtime | 推測（親の `Cage` を使い、親は `areka_input` と session の支えを引く） |
| `assets_tests`（2） | runtime | 確か。検体 `scope_bind_fixture_test_support` を、本体の `offline_dump` のテストと分け合う |
| `spine_conformance_support_tests`（10 のうち 7） | runtime | 推測。1 本は `SpineHarness`、残る 2 本はほぼ支えだけ |

### 2.3 `areka/src/session_tests`

| 行き先 | ファイル |
|---|---|
| ほとんど areka-session へ移せる | `reload_tests`（13 のうち 11。2 本は `install`・`update` の机の口を使う）・`shell_balloon_switch_tests`（8 のうち 7。1 本は `update`）・`ghost_session_restart_tests`（9 のうち 8。1 本は本体の系の登録と `menu`） |
| `switch_rig` だけが理由で本体に残る（18 本） | `ghost_session_balloon_props_boot`（2）・`…shell_tooltips_boot`（3）・`…shell_tooltips_routes`（3 のうち 2）・`…strict`（3 のうち 1）・`…switch`（6 のうち 5）・`…switch_fallback`（5 のうち 2）・`…switch_memory`（4 のうち 1）・`shell_balloon_switch_session`（5 のうち 2） |
| 本体の `cli` を使う | `boot_config_*` の 5 ファイル（38）。支え `resolve_boot_from` を通るものを含む。`boot_config_module_policy`（1）は `install_boot_context` |
| 本体のソースを読む | `log_history_convention_body`（2）・`readme_body`（1）・`readonly_body`（2）・`session_end_deadline_body`（2） |
| 本体の系の登録・`mcp`・`menu`・`update` を使う | 残りの全部 |

`runtime_tests` の `frame_stay_on_top_lifecycle`（3）を足すと、`switch_rig` だけが理由のテストは 21 本になる。

### 2.4 2 つの `placement_tests`

- 本体の `measure_bake_count`（5）は runtime の `assets` と検体を使う。
- 本体の `measure_template`（4）は、1 本が `examples/emo-present/setup.rs`（本体）を読み、3 本が runtime のソースを読む。
- 本体の `zorder_group_branch_coverage`・`zorder_inversion_branch_coverage` と支え（合わせて 4）は、placement・runtime・wintf のソースだけを読む。
- areka-runtime の 20 ファイルは、どれも areka-placement と runtime の物だけを使う（確か）。要件 2.2 のとおり、runtime に残して名前を変えられる。`transition_judge_offset_tests.rs` の `include_str!` と、`crate::placement_tests::…` の道が変わる。

## 3. 非公開の物

| 物 | 今の見え方 | 移すと要ること |
|---|---|---|
| 下のクレートの本番の物 | `pub`・`test-support` | 広げる所なし（要件 3.2 と食い違わない） |
| `runtime_tests/spine.rs` の `SpineHarness` | 欄とほとんどのメソッドが非公開。子のモジュールが使う | 子がフォルダごと一緒に移るなら、そのまま。クレートをまたいで使うなら `pub` にする |
| `session_tests/mod.rs` の支え | 本体の中の `pub(crate)` | `log-capture-kit` へ移すなら `pub` にする |
| 代わりの親の子 | `use super::*` で代わりの親の `use` を受け取る | 本物の親へ移る子は、本物の親の非公開の物まで見える。名前が増えて、`use super::*` どうしが曖昧にならないかはコンパイルで分かる |

逆に閉じられる物もある。`areka-runtime` の `frame::display_scaling_test_support` は、字面ではほかのクレートから使われていない。要件 5.5 で `#[cfg(test)]` へ戻す候補になる。`shell_carry::test_support` は、代わりの親の `use …::*` を通って `runtime_tests` のテストへ届いている。このように、名前の検索だけでは使う所を見落とすことがある。

## 4. 依存と `test-support`

### 4.1 上の層をテストの依存にできるか

areka-runtime が areka-session をテストの依存に持つと、areka-runtime が「単体テストとして組んだ物」と「areka-session が引く物」の 2 通りになり、型が合わない。これは Cargo の動きから言えることで、この調べではコンパイルして確かめていない。`session-crate-split` の `research.md`（案 T4）も、同じ理由でこの形を推していない。

### 4.2 今のテストの依存に輪は無い

- 背骨の 5 クレートと areka-interface に、テストの依存でできる輪は**無い**。areka-input → areka-runtime、areka-interface → areka-placement は、どちらも下の層への依存である。
- ワークスペースで輪になるのは、`areka-nar` と `areka-parsers` が `sample-ghost-kit` をテストの依存に持つ 2 つだけである。背骨の外なので、この spec の対象ではない。
- 要件 5.7 は今の形と食い違わない。`crates/crate-survey/limits.toml` には、areka-interface と areka-placement から上への `dep_edge` を 0 にする行がある。同じ形で runtime・input・session の行を足せば、5.7 を門で守れる。

### 4.3 `test-support` が付ける物

| クレート | 付ける物 | 使う所 |
|---|---|---|
| areka-session（5） | `areka-shiori-client` | `ghost_switch_test_support.rs`（`ExitKind` ほか） |
| | `areka-emo-present` | `ghost_session_scope_scale_test_support.rs`・`ghost_seats_pair_wiring_test_support.rs`・`ghost_seats_test_support.rs` |
| | `areka-seriko` | `ghost_session_handle.rs` の `with_seriko_sink` |
| | `areka-interface/test-support` | `ghost_session_handle.rs` の `SeatGhost::for_test` |
| | `areka-runtime/test-support` | runtime の `spine` ほか |
| areka-runtime（6） | `areka-shiori-client` | `spine.rs`・`spine_hold_support.rs` |
| | `crash-report-kit` | `crash_report_test_support.rs`（session・input・本体が使う） |
| | `areka-user-data` | `frame_persist_test_support.rs`（使うのは `runtime_tests` の永続化のテストと runtime 自身） |
| | `areka-interface/test-support` | `frame_shared_test_support.rs`・`seat_ghost_test_support.rs` |
| | `areka-placement/test-support` | `frame_shared_test_support.rs`・`frame_persist_test_support.rs` ほか |
| | `dola/test-support` | `consumer_ledger_test_support.rs`・`same_script_test_support.rs` ほか |
| areka-input（1） | `areka-placement/test-support` | `pointer_test_support.rs`（`SeatMapForTest`） |

- 合計は 12。どの行にも、使うコードの候補が見つかった。**今の支えを残す限り、外せる行は字面では見つからない。** ただし支えの中には `#[cfg(test)]` だけで組まれる物もあり、「`test-support` だけを付けたときに使うか」は、機能だけを付けた `cargo check` で行を 1 つずつ外して確かめる必要がある（要調査 1）。
- 要件 5.3（合計を減らす）を満たすには、支えが使われなくなって `#[cfg(test)]` へ戻る所を作る必要がある。
- 本体は areka-interface・areka-runtime・areka-placement の `test-support` を、areka-session と areka-input からの連なりで受け取っている。本体のテストの依存に、この 3 つの行は無い（dola の行は在る）。areka-session のテストも、`dola::time::testing` を areka-runtime からの連なりで使っている。要件 5.2 に合わせると、本体に 3 行、areka-session に dola の機能の行を足す。

### 4.4 ソースを読む支え

`crate_source!` は areka-session に、`crate_path` は areka-runtime の `source_text_test_support` にある。下の層のソースだけを読むテスト（`zorder_*_branch_coverage`・`measure_template` の 3 本・`zorder_wiring` の 1 本）を areka-runtime へ移すなら、`crate_source!` も下に要る。使わずに `include_str!` の相対の道で書く方法もある。

## 5. 支えの引っ越し

### 5.1 `session_tests/mod.rs`

4 つの木の外の 102 ファイルが使う（`install` 27・`menu` 17・`mcp` 15・`update` 14・`settings` 5・`offline_dump` 4 ほか）。

| 種類 | 名前（使うファイルの数） | 頼る物 | 要件 |
|---|---|---|---|
| 記録を読む | `events_named`（86）・`warn_or_worse`（9）・`warns`（8）・`levels_of`（6）・`count`（5）・`position_of`（3） | `log-capture-kit` の型だけ | 4.4 で行き先が決まる |
| ファイルを作る・読む | `write_descript`（19）・`tree`（7）・`junction`（4）・`hold`（3）・`put_ghost`（2）・`unwritable`（2）・`writable`（1） | `std` だけ | **行き先が書かれていない** |
| 本体の物を使う | `resolve_boot_from`（1）ほか | `cli` | 本体に残る |
| 再公開 | `reservation`（6）ほか | `areka_session::session_end::test_support` | 4.6 に従えば、使う側が元の場所から引く |

- 同じ名前の非公開の関数（`events_named`・`levels_of`・`write_descript`）が、areka-input・areka-runtime・areka-session・areka-kanade・wintf などにもある。統合は対象外だが、`log-capture-kit` へ公開すると、`use log_capture_kit::*` と書いたファイルで紛らわしくなりうる。
- `log-capture-kit` は記録を取る道具なので、ファイルを作る関数を入れると役目が広がる。

### 5.2 走っている spec との重なり

| spec | 触る所 | roadmap の順の表 | 重なり方 |
|---|---|---|---|
| `install-package-type` | `install/desk_exit_tests.rs`（`position_of`）・`install/startup_tests.rs`（`events_named`・`hold`・`warn_or_worse`）・`install/procedure_test_support.rs`（`write_descript`）。`package*_tests.rs` などの新しいテストも足す | **待ちの組が無い** | `use crate::session_tests::…` の行が両方で変わる。新しいテストが前の道で書かれると、後に着地する側でコンパイルが止まる |
| `link-context-copy` | `menu/runtime_guide_tests.rs`（`count`）。`menu/` に新しいテストも足す | 組が無い | 同じ形で小さい |
| `makoto-dll-host` | `tools/test-all.ps1` の i686 の段 | 組が無い | 同じファイルの別の段。要件 6.4・6.5 の直しと並ぶ |
| `shiori-error-level-keep-value` | `research.md` が `alloc_talk_test_support_shiori.rs` を名指す | 組が無い | このファイルの場所を変えると、名指しが古くなる |
| `element-keyframe-motion` | areka-runtime の `lib.rs`・`frame.rs` の宣言 | 並走 | 要件の記述どおり |
| `anchor-style-canon` | areka-input の `balloon.rs` ほか | 並走 | 4 つの木とも支えとも重ならない |
| `font-size-keywords` | `strict_judges_tests.rs`・`file_length_guard_test.rs` | この spec を待つ | 移した先で直す |

## 6. 実装の進め方の案

### 6.1 `SpineHarness`（`runtime_tests/spine.rs`・875 行）

事実:

- 使うのは session の本番の物（`runtime_boot::parallel_sinks`・`runtime_boot_options`）と session の支えである。本体の物は、検体 emo2 を取る `sample_test_support::acquire_emo2` の 1 か所だけである。
- 使うテストは 2 つに分かれる。約 60 本は areka-session へ移れる。`alloc_talk_*` の 25 本・`spine_many_scope` の 1 本・`session_tests` の 2 本は本体に残る。
- 2 つのクレートのテストが使うので、要件 4.3 では areka-session の `test-support` か、今あるテスト用のクレートに置く。
- `test-support` の下に今の形のまま置くと、`areka-emo-compose`・`areka-emo-text`・`log-capture-kit`・`sample-ghost-kit` と `dola/test-support` が新しく要る。areka-session の通常の依存にはどれも無い。
- `sample-ghost-kit` は「本番のクレートの `[dependencies]` には置かない」と書いてあり、番人のテストもある。任意の依存でも `[dependencies]` に書くことになる。

| 案 | 中身 | 良い点 | 難点 |
|---|---|---|---|
| A 今の場所を広げる | `SpineHarness` を今の形のまま areka-session の `test-support` へ移す | 足場が 1 つで、両方のテストが同じ物を使う | `test-support` の付ける物が増え、要件 5.3 に反する。テスト用クレートの決まりにも反する |
| B 新しく作る | テスト専用のクレートを作り、足場を置く | 番人の決まりに当たらない | areka-session の単体テストからは使えない（4.1 の型の食い違い）。移すテストを `tests/` に置くことになり、要件 1.4 に反する |
| C 検体と記録を外から渡す | 足場を areka-session の `test-support` へ移し、検体の根と、記録の読み取りは呼び手が渡す。各クレートに数行の作り口を `#[cfg(test)]` で置く | `SwitchRig` が同じ形（`RigSample`）で着地している。テスト用クレートが `[dependencies]` に入らない | 足場の作りが変わるので、テストの前提が同じことを確かめる必要がある。`emo-compose`・`emo-text`・`dola/test-support` は残りうる |
| D 本体に残す | 足場と、それを使うテストを全部本体に置く | 足場を変えない | session へ移れる約 60 本が本体に残り、要件 1.6 に反する |

要件と番人の決まりの両方に合わせられる見込みがあるのは C である。C でも `test-support` の付ける物が 2〜3 増えるなら、要件 5.3 の「合計を減らす」は、ほかの行を同じ数より多く外さない限り満たせない。C で何が残るかは設計で測る（要調査 2）。

### 6.2 `switch_rig` だけが理由の 21 本

| 案 | 中身 | 難点 |
|---|---|---|
| A 要件 1.7 のとおり本体に残す | 対応表に `switch_rig` と書く | 試す物が session のテストが本体に残り、「持ち主の中だけで探せる」が満たされない |
| B 口の束を空にした session の足場で移す | areka-session の `SwitchRig` は `NO_BODY` で組める | 走る系が減り、確かめる範囲が変わる。要件 1.7 と 3.6 を変える必要がある |

今の要件の文では A になる。席を組む支え（`seat_for_test`）が理由で session に置くテスト（2.2 の最後の組）も、同じ考えになる。

### 6.3 代わりの親を失う子

要件 2.7 は「子が本物の親のクレートへ移る」場合だけを書いている。実際には、多くの子が areka-session へ移る。本物の親は areka-runtime にあるので、session には隣に置く相手がいない。

- 案 A: 子ごとに `use` を書き下ろし、session の中に試す事柄を表す名前のフォルダを作る。
- 案 B: 代わりの親を `use` だけのファイルとして session へ移す。別のクレートの写しという形が残る。
- `crate-survey` は `src/` の `<クレート名>_tests` のフォルダを数える。session に `runtime_tests/` を作ると、要件 2.1 に反する。

### 6.4 ファイルを分ける所

- 入れ子の子があるもの: `frame_visibility_integration_tests` は `shell_box_*`・`scale_notice`・`balloon_timeout` の子を持つ。親と子で層が違うので、親の足場（`Cage`）の置き場を先に決める。
- 置き場の違うテストが混ざるもの: `switch_finish`・`switch_tests`・`frame_visibility_integration`・`frame_scale_notice_integration`・`alloc_idle`・`spine_conformance_support`・`spine_many_scope`・`strict_judges`・`zorder_wiring`・`script_impact`・`consumer_ledger_parallel`・`reload`・`shell_balloon_switch`・`ghost_session_restart`・`measure_bake_count`・`measure_template` と、`session_tests` の `ghost_session_{shell_tooltips_routes,strict,switch,switch_fallback,switch_memory}`（6.2 で B を選ぶとき）

## 7. 前提・見張り・道具

| 物 | 今 | 移すと要ること |
|---|---|---|
| 数える確保器 | 本体の `main.rs` と areka-runtime の `lib.rs` に `#[global_allocator]`。session・input には無い | `alloc_idle` を session へ移すなら、session に確保器の宣言と `alloc-count-kit` のテストの依存を足す（要件 3.7 で足せる） |
| 落ちの報告 | 本体は `runtime_tests/mod.rs` の `INSTALL`。session・input・runtime・placement は自分の据え付けを持つ | `runtime_tests/mod.rs` を消すときに、本体の据え付けと確かめのテストを別の場所へ移す |
| 検体 emo2 の受け取り口 | 本体・areka-runtime・areka-placement にある。session には無い | session に足す |
| `tools/test-all.ps1` の `$allocTalk` | 本体の exe を探し、`<組>::` で名前を絞る | 3 組は本体の物を使うので、本体に残る。名前の絞りは途中のモジュールの道が変わっても当たる |
| 同じ所の 0 本 | 絞りが 1 本も当たらないとテストの exe は 0 を返し、緑になる | 要件 6.5 のため、走った本数を読む確かめを足す |
| `log-capture-kit` の見張り | `file_length_guard_test.rs:64`（`transition_judge_verdict_tests.rs`）・`with_default_guard_test.rs:177,181`（`alloc_idle_tests.rs`・`alloc_talk_test_support.rs`）・`workspace_scan_test.rs:322`（`spine_display_tests.rs`） | 場所を書き換える |
| クレートの `src/` を読むテスト | `areka/src/tick_gate_config_producers_tests.rs`・`areka/src/update/worker_tests.rs`・`areka-runtime/src/frame_attach_tests.rs`・`areka-session/src/sylphya_spelling_tests.rs`・`areka-session/src/boot_shell_tests.rs` ほか | 移したファイルが、読む範囲に入るか外れるかを 1 つずつ確かめる（要件 6.2） |
| `limits.toml` | `test_tree_lines` の行が無い | クレートと木を書かない行で、ワークスペース全体の上限を 0 にできる |
| 文書 | `doc/crate-survey.md`・`doc/compat-architecture.md`（17 行ほど）・`doc/emo2-conformance-scope.md`・`doc/ssp-mcp/areka-tools.md`・台帳 `property.toml`・`shiori.toml`・`structure.md`・`tech.md`・`kiro-complete` の `SKILL.md` | 新しい場所へ直す。`tech.md` と `SKILL.md` は、確保の組の説明が変わるときだけ |
| `include_str!` | `strict_judges`（`doc/`）・`zorder_wiring`（`main.rs`）・`transition_judge_offset`（隣のファイル） | 相対の道を直す |

## 8. 要件とコードの照らし合わせ

| 要件 | 状態 |
|---|---|
| 1 置き場 | 1.2・1.3・1.7 の決まりで全部の行き先が決まる。試す物が runtime でも、支えのために session に置くテストが多い |
| 2 木と名前 | 2.7 が、areka-session へ移る子を扱っていない（6.3） |
| 3 中身と数 | 本番のコードを変えずに移せる見込み。確かめ方の道具は無いので作る |
| 4 支え | 4.4 が、ファイルを作る支えを扱っていない（5.1） |
| 5 `test-support` | **5.3 と、4.1・4.3 が `SpineHarness` で食い違う**（6.1）。5.2 は今満たしていない。5.7 は今も満たしている |
| 6 見張り・道具 | **6.5 は今満たしていない**。ほかは書き換えで届く |
| 7 数と steering | `crate-survey` の今の機能で測れる |
| 8 進め方 | 8.4 の重なりは、少なくとも `install-package-type`・`link-context-copy`・`makoto-dll-host` にある |

「調べて分かったこと」の表の本数とファイルの数は、測り直した値と一致した。

## 9. 規模と危うさ

- 規模: **XL**。5 クレートの約 140 ファイルと、支えを使う 102 ファイルを触る。
- 危うさ: **中**。使う仕組みは前の分割の spec で着地している。危ないのは、足場の作りを変えたときに確かめる範囲が静かに変わること、宣言し忘れたテストが走らなくなること、走っている spec と `use` の行がぶつかることの 3 つである。2 つ目は要件 3.3・3.4 の突き合わせで見つかる。

## 10. 要件の話し合いで決めること

結論は `requirements.md` の末尾の表に、設計へ回した事柄は 12 章にある。下の一覧は、分析の時の問いの控えである。

1. `SpineHarness` の置き場と形。案 C を軸に、要件 5.3 の「合計を減らす」を残すか、「使っている物だけにする」に改めるか（6.1）。
2. 試す物は runtime で、席を組む支えだけが session のテストを、要件 1.7 のとおり session に置くか（2.2）。
3. `switch_rig` だけが理由の 21 本を、本体に残すか（6.2）。
4. areka-session へ移る子の、代わりの親の扱いとフォルダの名前（6.3）。
5. 記録を読まない支え（`write_descript`・`tree`・`junction`・`hold` ほか）の置き場。本体に 1 か所残すか、今あるテスト用のクレート（例 `temp-path-kit`）へ移すか（5.1）。
6. ソースを読むだけのテストの置き場。読まれる側の最も上の層に置くか、`crate_source!` を areka-runtime へ下ろすか。`strict_judges` の `doc/` を読む 2 本も同じ（4.4）。
7. `install-package-type` との順。roadmap に待ちの組を足すか、後に着地する側が合わせるか。`link-context-copy`・`makoto-dll-host` も同じ（5.2）。
8. `alloc_idle` を session へ移し、確保器を session のテストに据えるか（7 章）。
9. 要件 6.5 の確かめを、確保の 3 組だけに足すか、名前で絞る段の全部に足すか（7 章）。
10. 要件 5 の「背骨のクレート」に areka-interface を入れるか。5.7 を `limits.toml` の行で守るか（4.2）。
11. areka-runtime の `placement_tests/` の新しい名前（2.4）。

## 11. 設計へ持ち越す調べ（要調査）

1. `test-support` の各行を 1 つずつ外し、機能だけを付けた `cargo check` で本当に要るかを確かめる。
2. 案 C の足場で、`test-support` に残る依存を数える。
3. 2.2 の「推測」の組を、テスト 1 本ずつ、使う支えの名前まで確かめて対応表にする。
4. 本物の親へ移した子で、`use super::*` の名前が曖昧にならないか。
5. `alloc_idle` を areka-session の実行ファイルで走らせたとき、確保の数が前と同じか。
6. 移すファイルと同じ名前のファイルが移す先にある組の、新しい名前。

## 12. 設計で決めること

要件の決まりの範囲で、設計が選ぶ事柄である。

1. areka-runtime の `placement_tests/` の新しい名前（2.4）。
2. areka-session へ移る子のフォルダの名前と、`use` の書き方（6.3）。
3. 名前が重なる組の新しい名前（11 章の 6）。
4. `alloc_idle` を areka-session へ移すときの、数える確保器の据え方（7 章）。
5. `crate_source!` を areka-runtime へ下ろすか、相対の道で書くか（4.4）。
6. 要件 5.7 を `limits.toml` の `dep_edge` の行で守る形（4.2）。
7. 本体に残るテストの、部品ごとの置き場（要件 2.3）。
