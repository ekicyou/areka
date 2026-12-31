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

## 13. 設計の調べと結論

設計の種類は、今ある仕組みへの追加（テストの引っ越し）である。外のクレートと外の API は使わないので、調べはソースと `cargo` だけで行った。使ったスキルは `kiro-spec-design` と `japanese-writing`。

### 13.1 11 章の調べの答え

試しは `target\` の下に置いたソースの写しで行い、作業ツリーのソースは変えていない。

| 11 章の項 | 答え | 確かめ方 |
|---|---|---|
| 1 `test-support` の行 | areka-runtime の 6 つと areka-input の 1 つは、どれも外すと組めない。areka-session は `areka-interface/test-support` だけ外しても組める（areka-runtime の行から付いてくる）。ほかの 4 つは要る | 1 つずつ外して `cargo check --features <クレート>/test-support` |
| 2 足場の依存 | `dep:areka-emo-compose`・`dep:areka-emo-text`・`areka-placement/test-support`・`dola/test-support` を足せば組める | 足場を `SpineKit` つきで areka-session へ移し、areka-session の `test-support` だけの組み立てと、本体の全部のテストの組み立てが通った |
| 3 推測の組 | 14 章の表。2.2 の `frame_shell_box_{align,arrow,raise}` は runtime・input ではなく areka-session になった（`Cage::boot` が `seat_ghost` を呼ぶ）。`assets_tests` は runtime ではなく本体になった（検体が `png_image::encode_png` を使う） | 1 本ずつ読んだ |
| 4 名前の曖昧さ | areka-runtime の本物の親へ移した子（`frame` の 3 ファイル・`frame/zorder_drain` の 3 ファイル・`assets` の 1 ファイル）で、曖昧な名前は 0 件。足りない `use` は `DPI`・`FrameTime`・`SizeI`・`Receiver`。`balloon_visibility::phase` は、機能を付けない単体テストからは私有だった | `cargo check --tests` と、移した 20 本の実行（全部成功） |
| 5 `alloc_idle` | areka-session に数える確保器を据えると、7 本とも期待する値を変えずに通った。`spine_boot_smoke` の 3 本も通った | areka-session の実行ファイルで 10 本を実行 |
| 6 名前の重なり | `frame_chain_finalize_remembered_tests.rs`（areka-runtime）・`shell_balloon_switch_tests.rs`（areka-session）の 2 つ。ほかは 14 章の名前で重ならない | 表を読み、在るファイルと比べるスクリプト |

組んでいないもの: `seated_frame_tests/`、`session_tests/` から移すテスト、分けるファイル、areka-placement の確保器。段 4〜6 の始めに確かめる。

### 13.2 12 章の選択

| 12 章の項 | 選んだ案 | 選ばなかった案と理由 |
|---|---|---|
| 1 新しい名前 | `transition_judge_tests/`。ほかの 3 ファイルは試すファイルの隣 | `transition_judge/`。`_tests` で終わらないと、道の綴りでテストを見分ける道具が判定器を本番に数える |
| 2 フォルダと `use` | `spine_tests/` と `seated_frame_tests/`。後の方は子が自分の `use` を書く | `frame_tests/` に `use areka_runtime::frame::*` を置く。代わりの親を作ることになる（2.8） |
| 3 重なる名前 | `…_remembered_adjacent_tests.rs`・`shell_balloon_switch_request_tests.rs` | — |
| 4 確保器 | areka-session と areka-placement の `lib.rs` に `#[cfg(test)]` で据える | — |
| 5 `crate_source!` | areka-runtime へ下ろす | 相対の道で書く。別のクレートを相対の `include_str!` で読まない決まりに反する |
| 6 向きの上限 | 背骨の全部の上向きの組に、`normal` と `dev` の行 | — |
| 7 本体の置き場 | 部品の隣、または `body_switch_tests/`・`body_rule_tests/`・`talk_alloc_tests/` | — |

### 13.3 まとめと、作らなかったもの

- **1 つの考えにまとめたもの**: 検体・記録の捕捉・一時フォルダは、どれも `[dev-dependencies]` にしか置けない。支えは受け取るだけにし、使うクレートが渡す。
- **今ある物を使ったもの**: `RigSample` の預かり物の形、`crash_report_tests.rs` の形、`log-capture-kit`・`sample-ghost-kit`・`crate-survey` の数。
- **作らなかったもの**: 支えだけの新しいクレート（areka-session の単体テストから使うと型が合わない）、突き合わせの常設の道具、テストを 0 本にしない確かめの全段への適用。
- `SpineKit` をトレイトにした。`RigSample` のように値で渡すと、`SpineHarness::boot("…")` を呼ぶテストの本体に引数が増えるためである。

### 13.4 危うさ

| 危うさ | 備え |
|---|---|
| 走っている spec が同じファイルを触る。`install-package-type`・`link-context-copy`・`makoto-dll-host`（`test-all.ps1`）・`element-keyframe-motion`（areka-runtime の `lib.rs`・`frame.rs`） | 段 0 で数え直して報告する。後から着地する側が 14 章で合わせる |
| 機能がまとめて付き、足りない依存に気付けない | 機能だけの組み立てを 1 つずつ回す |
| 分けたファイルの履歴がたどれない | 行の多い側を `git mv` で移す |
| 移した先で、検体の複製と GPU のテストが 1 つの実行ファイルに集まり、並列の組み合わせが変わる | 段 5・6 で areka-session のテストを全部回す。錠と GPU の順番待ちは今の仕組みのまま |

## 14. 対応表

本数の合計は 588 本で、4 つの木の全部のファイルを載せてある（スクリプトで、ファイルの過不足・本数・行き先の名前の重なりを確かめた）。支えの関数ごとの行き先は `design.md` の「移す支えの行き先」にある。行き先が 2 つあるファイルは分ける。

実装の始めに、`origin/main` の `d20c0058b` を取り込んだ `7a4eb67a1` で数え直した。4 つの木は 138 ファイル・588 本で、増えたものも減ったものも無い。行き先の名前は今あるファイルと重ならず、置き場の決まらないテストも無い。

| 木 | areka-placement | areka-runtime | areka-session | areka |
|---|---|---|---|---|
| `areka/src/runtime_tests/`（254） | 2 | 20 | 182 | 50 |
| `areka/src/session_tests/`（130） | — | — | 26 | 104 |
| `areka/src/placement_tests/`（13） | — | 12 | — | 1 |
| `areka-runtime/src/placement_tests/`（191） | — | 191 | — | — |
| 合計（588） | 2 | 223 | 208 | 155 |

ほかに、4 つの木の外から `areka-session/src/crate_source_test_support.rs` の 2 本が `areka-runtime/src/crate_source_test_support.rs` へ移る。

足す前提の宣言は、areka-placement と areka-session の `lib.rs` の数える確保器の 2 つである（3.7）。

#### `crates/areka/src/runtime_tests/`（254 本）

| 前のファイル | 本数 | クレート | 後のファイル（`src/` から） | 使う物・理由 |
|---|---|---|---|---|
| `mod.rs` | 1 | areka | `crash_report_tests.rs` | テストの実行ファイルの前提 |
| `spine.rs` | — | areka-session | `spine_harness_test_support.rs` | 支え。子の宣言は `spine_tests/mod.rs` へ |
| `alloc_idle_tests.rs` | 5 | areka-session | `spine_tests/alloc_idle_tests.rs` | `SpineHarness` |
| `alloc_idle_tests.rs` | 2 | areka-placement | `seat_alloc_tests.rs` | `seat::seats_in_map` だけを試す（`listing_*`） |
| `alloc_talk_tests.rs` | 5 | areka | `talk_alloc_tests/alloc_talk_tests.rs` | 支え `alloc_talk_test_support` の `InstallCueSink`・`UpdateCueSink`・`seat_cues` |
| `alloc_talk_shiori_tests.rs` | 8 | areka | `talk_alloc_tests/alloc_talk_shiori_tests.rs` | 支え `alloc_talk_test_support` の `InstallCueSink`・`UpdateCueSink`・`seat_cues` |
| `alloc_talk_ways_tests.rs` | 12 | areka | `talk_alloc_tests/alloc_talk_ways_tests.rs` | 支え `alloc_talk_test_support` の `InstallCueSink`・`UpdateCueSink`・`seat_cues` |
| `alloc_talk_test_support.rs` | — | areka | `talk_alloc_tests/alloc_talk_test_support.rs` | 支え |
| `alloc_talk_test_support_shiori.rs` | — | areka | `talk_alloc_tests/alloc_talk_test_support_shiori.rs` | 支え |
| `append_choice_tests.rs` | 6 | areka-session | `spine_tests/append_choice_tests.rs` | `SpineHarness` |
| `append_script_tests.rs` | 4 | areka-session | `spine_tests/append_script_tests.rs` | `SpineHarness` |
| `spine_boot_smoke_tests.rs` | 3 | areka-session | `spine_tests/spine_boot_smoke_tests.rs` | `SpineHarness` |
| `spine_close_wiring_tests.rs` | 1 | areka-session | `spine_tests/spine_close_wiring_tests.rs` | `SpineHarness` |
| `spine_conformance_lap_tests.rs` | 1 | areka-session | `spine_tests/spine_conformance_lap_tests.rs` | `SpineHarness` |
| `spine_conformance_support_stage_tests.rs` | 2 | areka-session | `spine_tests/spine_conformance_support_stage_tests.rs` | `SpineHarness` |
| `spine_display_tests.rs` | 4 | areka-session | `spine_tests/spine_display_tests.rs` | `SpineHarness` |
| `spine_move_cue_tests.rs` | 1 | areka-session | `spine_tests/spine_move_cue_tests.rs` | `SpineHarness` |
| `spine_seriko_loop_tests.rs` | 4 | areka-session | `spine_tests/spine_seriko_loop_tests.rs` | `SpineHarness` |
| `spine_talk_close_tests.rs` | 2 | areka-session | `spine_tests/spine_talk_close_tests.rs` | `SpineHarness` |
| `spine_text_scale_tests.rs` | 3 | areka-session | `spine_tests/spine_text_scale_tests.rs` | `SpineHarness` |
| `spine_third_scope_talk_tests.rs` | 1 | areka-session | `spine_tests/spine_third_scope_talk_tests.rs` | `SpineHarness` |
| `parallel_script_tests.rs` | 6 | areka-session | `spine_tests/parallel_script_tests.rs` | `SpineHarness` |
| `parallel_seat_tests.rs` | 3 | areka-session | `spine_tests/parallel_seat_tests.rs` | `SpineHarness` |
| `parallel_window_tests.rs` | 5 | areka-session | `spine_tests/parallel_window_tests.rs` | `SpineHarness` |
| `timed_window_integration_tests.rs` | 3 | areka-session | `spine_tests/timed_window_integration_tests.rs` | `SpineHarness` |
| `append_script_test_support.rs` | — | areka-session | `spine_tests/append_script_test_support.rs` | 支え |
| `spine_conformance_judge.rs` | — | areka-session | `spine_tests/spine_conformance_judge.rs` | 支え |
| `spine_conformance_script.rs` | — | areka-session | `spine_tests/spine_conformance_script.rs` | 支え |
| `spine_conformance_support.rs` | — | areka-session | `spine_tests/spine_conformance_support.rs` | 支え |
| `spine_test_support.rs` | — | areka-session | `spine_harness_helpers_test_support.rs` | 支え。本体の `menu/` の 1 本も使う |
| `spine_conformance_support_tests.rs` | 9 | areka-session | `spine_tests/spine_conformance_support_tests.rs` | 支え `spine_conformance_support`・`spine_conformance_judge` を試す |
| `spine_conformance_support_tests.rs` | 1 | areka-runtime | `spine_status_ledger_tests.rs` | `status_ledger_reads_choosing_where_references_cannot`。台本の SHIORI と kanade だけを使う |
| `spine_many_scope_tests.rs` | 1 | areka-session | `spine_tests/spine_many_scope_tests.rs` | `SpineHarness`（`spine_three_scopes_…`） |
| `spine_many_scope_tests.rs` | 1 | areka | `menu/menu_four_scope_tests.rs` | `menu` の結線（`spine_four_scopes_…`） |
| `assets.rs` | — | — | （消す） | 代わりの親 |
| `assets_tests.rs` | 2 | areka | `main_scope_bind_assets_tests.rs` | 支え `scope_bind_fixture_test_support` の `png_image::encode_png` |
| `balloon_visibility.rs` | — | — | （消す） | 代わりの親 |
| `balloon_visibility_phase.rs` | — | — | （消す） | 代わりの親 |
| `consumer_ledger.rs` | — | — | （消す） | 代わりの親 |
| `frame.rs` | — | — | （消す） | 代わりの親 |
| `frame/status_report.rs` | — | — | （消す） | 代わりの親 |
| `frame/switch.rs` | — | — | （消す） | 代わりの親 |
| `frame/window_state.rs` | — | — | （消す） | 代わりの親 |
| `shell_carry.rs` | — | — | （消す） | 代わりの親 |
| `strict_judges.rs` | — | — | （消す） | 代わりの親 |
| `balloon_visibility_phase_notice_tests.rs` | 5 | areka-session | `seated_frame_tests/balloon_visibility_phase_notice_tests.rs` | `GhostSession::for_test`・`seat_for_test` |
| `consumer_ledger_agreement_tests.rs` | 5 | areka | `body_register_consumer_ledger_tests.rs` | `install`・`update`・`seat_cues`・`window_open_cue` の受け口 |
| `consumer_ledger_parallel_tests.rs` | 2 | areka-session | `runtime_boot_consumer_ledger_tests.rs` | `runtime_boot::parallel_sinks` |
| `consumer_ledger_parallel_tests.rs` | 1 | areka-runtime | `consumer_ledger_parallel_tests.rs` | 台帳と解析だけを使う |
| `frame/status_report_stage_tests.rs` | 3 | areka-session | `seated_frame_tests/status_report_stage_tests.rs` | `GhostSession::for_test`・`seat_for_test` |
| `frame/status_report_tests.rs` | 8 | areka-session | `seated_frame_tests/status_report_tests.rs` | `GhostSession::for_test`・`seat_for_test` |
| `frame/switch_cursor_tests.rs` | 1 | areka-session | `seated_frame_tests/switch_cursor_tests.rs` | `GhostSession::for_test`・`seat_for_test` |
| `frame/switch_finish_box_tests.rs` | 3 | areka-session | `seated_frame_tests/switch_finish_box_tests.rs` | `GhostSession::for_test`・`seat_for_test` |
| `frame/switch_finish_face_tests.rs` | 3 | areka-session | `seated_frame_tests/switch_finish_face_tests.rs` | `GhostSession::for_test`・`seat_for_test` |
| `frame/switch_finish_props_tests.rs` | 4 | areka-session | `seated_frame_tests/switch_finish_props_tests.rs` | `GhostSession::for_test`・`seat_for_test` |
| `frame/switch_reload_tests.rs` | 6 | areka-session | `seated_frame_tests/switch_reload_tests.rs` | `GhostSession::for_test`・`seat_for_test` |
| `frame/switch_seat_pair_tests.rs` | 2 | areka-session | `seated_frame_tests/switch_seat_pair_tests.rs` | `GhostSession::for_test`・`seat_for_test` |
| `frame/switch_stay_on_top_tests.rs` | 2 | areka-session | `seated_frame_tests/switch_stay_on_top_tests.rs` | `GhostSession::for_test`・`seat_for_test` |
| `frame/window_state_tests.rs` | 4 | areka-session | `seated_frame_tests/window_state_tests.rs` | `GhostSession::for_test`・`seat_for_test` |
| `frame/switch_finish_tests.rs` | 15 | areka-session | `seated_frame_tests/switch_finish_tests.rs` | `GhostSession::for_test`・`seat_for_test` |
| `frame/switch_finish_tests.rs` | 1 | areka-runtime | `frame/switch_split_tests.rs` | `balloon_split_carries_…`。席を据えない |
| `frame/switch_tests.rs` | 11 | areka-session | `seated_frame_tests/switch_tests.rs` | `GhostSession::for_test`・`seat_for_test` |
| `frame/switch_tests.rs` | 1 | areka-runtime | `frame/switch_split_tests.rs` | `shell_split_builds_…`。席を据えない |
| `frame_attach_carry_tests.rs` | 3 | areka-session | `seated_frame_tests/frame_attach_carry_tests.rs` | `GhostSession::for_test`・`seat_for_test` |
| `frame_balloon_timeout_notice_e2e_tests.rs` | 2 | areka-session | `seated_frame_tests/frame_balloon_timeout_notice_e2e_tests.rs` | 支え `seat_ghost` |
| `frame_chain_finalize_persist_nowrite_tests.rs` | 2 | areka-session | `boot_seam_persist_chain_nowrite_tests.rs` | `boot_seam::restore_merged_placements` |
| `frame_chain_finalize_persist_restart_tests.rs` | 2 | areka-session | `boot_seam_persist_chain_restart_tests.rs` | `boot_seam::restore_merged_placements` |
| `frame_chain_finalize_persist_tests.rs` | 9 | areka-session | `boot_seam_persist_chain_tests.rs` | `boot_seam::restore_merged_placements` |
| `frame_chain_finalize_persist_test_support.rs` | — | areka-session | `boot_seam_persist_chain_test_support.rs` | 支え（`MinimalGhost`） |
| `frame_chain_finalize_remembered_tests.rs` | 3 | areka-runtime | `frame_chain_finalize_remembered_adjacent_tests.rs` | runtime と placement だけを使う。同じ名前が在るので替える |
| `frame_chain_finalize_restart_tests.rs` | 4 | areka-runtime | `frame_chain_finalize_restart_tests.rs` | runtime の `frame`・`app_exit` |
| `frame_move_order_tests.rs` | 1 | areka-session | `seated_frame_tests/frame_move_order_tests.rs` | `GhostSession::for_test`・`seat_for_test`。x64 だけの印を保つ |
| `frame_scale_notice_integration_tests.rs` | 4 | areka-runtime | `frame_scale_notice_integration_tests.rs` | runtime の `frame::scale_notice` |
| `frame_scale_notice_integration_tests.rs` | 2 | areka-session | `seated_frame_tests/frame_scale_notice_integration_tests.rs` | `GhostSession::for_test`・`seat_for_test` |
| `frame_schedule_tests.rs` | 2 | areka-session | `ghost_quit_frame_schedule_tests.rs` | `ghost_quit` |
| `frame_shell_box_align_tests.rs` | 8 | areka-session | `seated_frame_tests/frame_shell_box_align_tests.rs` | 支え `Cage::boot` の `seat_ghost` |
| `frame_shell_box_arrow_tests.rs` | 4 | areka-session | `seated_frame_tests/frame_shell_box_arrow_tests.rs` | 支え `Cage::boot` の `seat_ghost` |
| `frame_shell_box_integration_tests.rs` | 3 | areka-session | `seated_frame_tests/frame_shell_box_integration_tests.rs` | 支え `Cage::boot` の `seat_ghost` |
| `frame_shell_box_raise_tests.rs` | 3 | areka-session | `seated_frame_tests/frame_shell_box_raise_tests.rs` | 支え `Cage::boot` の `seat_ghost` |
| `frame_stay_on_top_lifecycle_tests.rs` | 3 | areka | `body_switch_tests/frame_stay_on_top_lifecycle_tests.rs` | 支え `switch_rig` の `register_body` |
| `frame_visibility_integration_tests.rs` | 4 | areka-runtime | `frame_visibility_integration_tests.rs` | runtime の `frame_system` |
| `frame_visibility_integration_tests.rs` | 2 | areka-session | `seated_frame_tests/frame_visibility_integration_tests.rs` | 支え `seat_ghost` |
| `property_set_ports_tests.rs` | 1 | areka | `body_switch_tests/property_set_ports_tests.rs` | `mcp`・`switch_rig` |
| `script_impact_tests.rs` | 10 | areka | `body_register_script_impact_tests.rs` | `install`・`update`・`mcp` の受け口 |
| `script_impact_tests.rs` | 1 | areka-runtime | `script_impact_boot_count_tests.rs` | `a_script_cannot_rewrite_the_boot_count` |
| `shell_carry_tests.rs` | 2 | areka-session | `reload_shell_carry_tests.rs` | `reload::carries_shell_state` |
| `strict_judges_tests.rs` | 3 | areka-session | `log_history_strict_judges_tests.rs` | `log_history::draft` |
| `strict_judges_tests.rs` | 1 | areka | `mcp/check_script_judge_replay_tests.rs` | `mcp::check_script_judge::diagnose` |
| `zorder_wiring_tests.rs` | 1 | areka-session | `runtime_boot_zorder_wiring_tests.rs` | `runtime_boot.rs` の字面 |
| `zorder_wiring_tests.rs` | 1 | areka | `main_zorder_wiring_tests.rs` | `main.rs` の字面 |

#### `crates/areka/src/session_tests/`（130 本）

| 前のファイル | 本数 | クレート | 後のファイル（`src/` から） | 使う物・理由 |
|---|---|---|---|---|
| `mod.rs` | — | — | （分ける） | 支え。行き先は支えの表 |
| `boot_config_balloon_tests.rs` | 3 | areka | `cli/parse_boot_config_balloon_tests.rs` | 支え `resolve_boot_from` の `cli::parse` |
| `boot_config_copy_tests.rs` | 3 | areka | `cli/parse_boot_config_copy_tests.rs` | 支え `resolve_boot_from` の `cli::parse` |
| `boot_config_input_tests.rs` | 8 | areka | `cli/parse_boot_config_input_tests.rs` | 支え `resolve_boot_from` の `cli::parse` |
| `boot_config_option_tests.rs` | 17 | areka | `cli/parse_boot_config_option_tests.rs` | 支え `resolve_boot_from` の `cli::parse` |
| `boot_config_restore_tests.rs` | 7 | areka | `cli/parse_boot_config_restore_tests.rs` | 支え `resolve_boot_from` の `cli::parse` |
| `boot_config_module_policy_tests.rs` | 1 | areka | `main_module_policy_tests.rs` | `install_boot_context` |
| `boot_resolve_mark_text_tests.rs` | 1 | areka | `body_rule_tests/boot_resolve_mark_text_tests.rs` | 本体の台詞の束 |
| `ghost_session_balloon_props_boot_tests.rs` | 2 | areka | `body_switch_tests/ghost_session_balloon_props_boot_tests.rs` | `switch_rig` の `register_body`、または `mcp`・`menu`・`update` |
| `ghost_session_reload_tests.rs` | 1 | areka | `body_switch_tests/ghost_session_reload_tests.rs` | 支え `boot_round` の `register_body` |
| `ghost_session_scope_rect_boot_tests.rs` | 3 | areka | `body_switch_tests/ghost_session_scope_rect_boot_tests.rs` | `switch_rig` の `register_body`、または `mcp`・`menu`・`update` |
| `ghost_session_scope_scale_boot_tests.rs` | 3 | areka | `body_switch_tests/ghost_session_scope_scale_boot_tests.rs` | `switch_rig` の `register_body`、または `mcp`・`menu`・`update` |
| `ghost_session_shell_tooltips_boot_tests.rs` | 3 | areka | `body_switch_tests/ghost_session_shell_tooltips_boot_tests.rs` | `switch_rig` の `register_body`、または `mcp`・`menu`・`update` |
| `ghost_session_shell_tooltips_routes_tests.rs` | 3 | areka | `body_switch_tests/ghost_session_shell_tooltips_routes_tests.rs` | `switch_rig` の `register_body`、または `mcp`・`menu`・`update` |
| `ghost_session_strict_tests.rs` | 3 | areka | `body_switch_tests/ghost_session_strict_tests.rs` | `switch_rig` の `register_body`、または `mcp`・`menu`・`update` |
| `ghost_session_switch_fallback_tests.rs` | 5 | areka | `body_switch_tests/ghost_session_switch_fallback_tests.rs` | `switch_rig` の `register_body`、または `mcp`・`menu`・`update` |
| `ghost_session_switch_memory_tests.rs` | 4 | areka | `body_switch_tests/ghost_session_switch_memory_tests.rs` | `switch_rig` の `register_body`、または `mcp`・`menu`・`update` |
| `ghost_session_switch_tests.rs` | 6 | areka | `body_switch_tests/ghost_session_switch_tests.rs` | `switch_rig` の `register_body`、または `mcp`・`menu`・`update` |
| `ghost_session_restart_tests.rs` | 8 | areka-session | `ghost_session_restart_tests.rs` | `ghost_session::{prepare_ghost_windows, reopen_ghost_windows}` |
| `ghost_session_restart_tests.rs` | 1 | areka | `body_switch_tests/ghost_session_restart_twice_tests.rs` | `register_body`・`menu`（`boots_twice_…`）。支え `boot_round`・`shutdown_bounded` も一緒に移す |
| `log_history_convention_body_tests.rs` | 2 | areka | `body_rule_tests/log_history_convention_body_tests.rs` | 本体のソースか、本体の書き込みの口 |
| `readme_body_tests.rs` | 1 | areka | `body_rule_tests/readme_body_tests.rs` | 本体のソースか、本体の書き込みの口 |
| `readonly_body_tests.rs` | 2 | areka | `body_rule_tests/readonly_body_tests.rs` | 本体のソースか、本体の書き込みの口 |
| `readonly_run_tests.rs` | 1 | areka | `body_rule_tests/readonly_run_tests.rs` | 本体のソースか、本体の書き込みの口 |
| `readonly_sites_tests.rs` | 1 | areka | `body_rule_tests/readonly_sites_tests.rs` | 本体のソースか、本体の書き込みの口 |
| `session_end_deadline_body_tests.rs` | 2 | areka | `body_rule_tests/session_end_deadline_body_tests.rs` | 本体のソースか、本体の書き込みの口 |
| `write_failure_sites_tests.rs` | 1 | areka | `body_rule_tests/write_failure_sites_tests.rs` | 本体のソースか、本体の書き込みの口 |
| `register_body_order_tests.rs` | 3 | areka | `body_register_order_tests.rs` | `body_register` |
| `reload_tests.rs` | 11 | areka-session | `reload_tests.rs` | `reload::request_reload` |
| `reload_tests.rs` | 2 | areka | `body_switch_tests/reload_desks_tests.rs` | `install::desk`・`update::desk` |
| `session_end_tests.rs` | 3 | areka | `session_end_body_flow_tests.rs` | `session_end_body` |
| `shared_shell_memory_tests.rs` | 4 | areka | `shared_shell_users_memory_tests.rs` | `shared_shell_users` |
| `shell_balloon_switch_session_tests.rs` | 5 | areka | `body_switch_tests/shell_balloon_switch_session_tests.rs` | `switch_rig`・`mcp` |
| `shell_balloon_switch_session_update_tests.rs` | 2 | areka | `body_switch_tests/shell_balloon_switch_session_update_tests.rs` | `update` |
| `shell_balloon_switch_tests.rs` | 7 | areka-session | `shell_balloon_switch_request_tests.rs` | `shell_balloon_switch::request_skin_switch`。同じ名前が在るので替える |
| `shell_balloon_switch_tests.rs` | 1 | areka | `body_switch_tests/shell_balloon_switch_desk_tests.rs` | `update::desk` |

#### `crates/areka/src/placement_tests/`（13 本）

| 前のファイル | 本数 | クレート | 後のファイル（`src/` から） | 使う物・理由 |
|---|---|---|---|---|
| `mod.rs` | — | — | （消す） | 宣言だけ |
| `measure_bake_count_tests.rs` | 5 | areka-runtime | `assets_measure_bake_count_tests.rs` | runtime の `assets` |
| `measure_template_tests.rs` | 3 | areka-runtime | `assets_measure_template_tests.rs` | `assets.rs`・`frame_test_support.rs`・`assets_tests.rs` の字面 |
| `measure_template_tests.rs` | 1 | areka | `main_examples_shell_parse_tests.rs` | 本体の `examples/` の字面 |
| `zorder_branch_coverage_test_support.rs` | 2 | areka-runtime | `frame/zorder_drain_branch_coverage_test_support.rs` | 支えと、その較正 |
| `zorder_group_branch_coverage_tests.rs` | 1 | areka-runtime | `frame/zorder_drain_group_branch_coverage_tests.rs` | placement・runtime・wintf の字面 |
| `zorder_inversion_branch_coverage_tests.rs` | 1 | areka-runtime | `frame/zorder_drain_inversion_branch_coverage_tests.rs` | placement・runtime・wintf の字面 |

#### `crates/areka-runtime/src/placement_tests/`（191 本）

| 前のファイル | 本数 | クレート | 後のファイル（`src/` から） | 使う物・理由 |
|---|---|---|---|---|
| `mod.rs` | — | areka-runtime | `transition_judge_tests/mod.rs` | 宣言だけ。`transition_*` だけを残す |
| `measure_bake_log_tests.rs` | 3 | areka-runtime | `assets_measure_bake_log_tests.rs` | `assets` の記録 |
| `reset_balloon_pos_tests.rs` | 7 | areka-runtime | `switch_assets_reset_balloon_pos_tests.rs` | `switch_assets` の置き直し |
| `spawn_zorder_pair_deferred_tests.rs` | 4 | areka-runtime | `zorder_cue_pair_deferred_tests.rs` | `zorder_cue` の組の持ち越し |
| `transition_judge.rs` | — | areka-runtime | `transition_judge_tests/transition_judge.rs` | 判定器と支え |
| `transition_judge_coalesced_follow_tests.rs` | 6 | areka-runtime | `transition_judge_tests/transition_judge_coalesced_follow_tests.rs` | 遷移の判定器 |
| `transition_judge_frame_tests.rs` | 7 | areka-runtime | `transition_judge_tests/transition_judge_frame_tests.rs` | 遷移の判定器 |
| `transition_judge_negative_tests.rs` | 14 | areka-runtime | `transition_judge_tests/transition_judge_negative_tests.rs` | 遷移の判定器 |
| `transition_judge_offset.rs` | — | areka-runtime | `transition_judge_tests/transition_judge_offset.rs` | 判定器と支え |
| `transition_judge_offset_negative_tests.rs` | 15 | areka-runtime | `transition_judge_tests/transition_judge_offset_negative_tests.rs` | 遷移の判定器 |
| `transition_judge_offset_signoff_tests.rs` | 6 | areka-runtime | `transition_judge_tests/transition_judge_offset_signoff_tests.rs` | 遷移の判定器 |
| `transition_judge_offset_tests.rs` | 19 | areka-runtime | `transition_judge_tests/transition_judge_offset_tests.rs` | 遷移の判定器 |
| `transition_judge_origin_tests.rs` | 13 | areka-runtime | `transition_judge_tests/transition_judge_origin_tests.rs` | 遷移の判定器 |
| `transition_judge_reobservation_tests.rs` | 10 | areka-runtime | `transition_judge_tests/transition_judge_reobservation_tests.rs` | 遷移の判定器 |
| `transition_judge_test_support.rs` | — | areka-runtime | `transition_judge_tests/transition_judge_test_support.rs` | 判定器と支え |
| `transition_judge_tests.rs` | 28 | areka-runtime | `transition_judge_tests/transition_judge_tests.rs` | 遷移の判定器 |
| `transition_judge_verdict.rs` | — | areka-runtime | `transition_judge_tests/transition_judge_verdict.rs` | 判定器と支え |
| `transition_judge_verdict_tests.rs` | 39 | areka-runtime | `transition_judge_tests/transition_judge_verdict_tests.rs` | 遷移の判定器 |
| `transition_signoff_procedure_tests.rs` | 14 | areka-runtime | `transition_judge_tests/transition_signoff_procedure_tests.rs` | 遷移の判定器 |
| `transition_signoff_tests.rs` | 6 | areka-runtime | `transition_judge_tests/transition_signoff_tests.rs` | 遷移の判定器 |

## 15. 着手の前の控え

前の一覧・前の値・突き合わせのスクリプトは `target\tangle-tests\` に置く（コミットしない）。前の物は `before\`、後の物は `after\` に入る。

| 控え | 取り方 | ファイル（`before\` の下） |
|---|---|---|
| テストの一覧と `#[ignore]` の一覧 | `bash target/tangle-tests/list.sh before` | `lists.json`（実行ファイルごと）・`list-all.log`・`list-ignored.log` |
| 取ったときの環境 | 同じスクリプトが書く | `conditions.txt` |
| モジュールの木と Cargo の行 | 同じスクリプトが書く | `modules.json`・`cargo-rows.json` |
| `crate-survey` | `cargo run -p crate-survey -- measure --out target/tangle-tests/before/survey.json` | `survey.json`・`survey.txt` |
| 警告の数 | `cargo check --workspace --all-targets -j 8` | `check.log` |

### 15.1 一覧の条件

- 引数は `cargo test --workspace --no-fail-fast -j 4 -- --list` と、それに `--ignored` を足した物である。`-j 4` は `tools/test-all.ps1` と同じで、一覧の中身には影響しない。
- 先に `cargo test --workspace --no-run -j 4 --message-format=json` で建て、実行ファイルの名前からクレートとターゲットを引く。同じ名前の実行ファイルが 2 つあっても、クレートとターゲットの組で分かれる。文書のテストはクレートごとに分け、行の番号を除いて比べる。
- ターゲットは `x86_64-pc-windows-msvc`（`--target` は付けない）、rustc と cargo は 1.101.0、機能の指定は無し。環境変数は `CARGO_BUILD_JOBS=4`・`RUST_TEST_THREADS=4`・`RUST_BACKTRACE=1` である。

### 15.2 突き合わせのスクリプト（`match.py`）

- `python target/tangle-tests/match.py compare target/tangle-tests/before target/tangle-tests/after` で、不足・余り・`#[ignore]` の差・表とクレートの違うテスト・表のどの行にも当たらない 4 つの木のテスト・クレートごとの本数を出す。`cover` は、前の一覧だけを表に当てる。
- 前と後のモジュールの名前は、その時点のソースの `mod` の宣言を根から辿って求める。`#[path]` と入れ子の `mod` も辿る。表は、ファイルからファイルへの読み替えにだけ使う。
- 分けるファイル 15 本は、どの関数がどちらへ行くかをスクリプトの `SPLIT` に関数の名前で書いた。14 章の理由の欄が名指す物を関数の本体が使うかどうかで決め、本数が表の行と合うことを確かめた。
- `main` を取り込んでテストの数が変わったら、`list.sh before` で前の一覧を取り直す（3.5）。

### 15.3 前の数

| 数 | 前 |
|---|---|
| テストの総数（226 の実行ファイルと文書のテスト） | 24,970 |
| `#[ignore]` の付いたテスト | 182 |
| 警告（`cargo check --workspace --all-targets`） | 350（すべて `dead_code`） |
| `crate-survey` の `test_trees` | 4 |
| `crate-survey` の `test_tree_lines` | 44,688 |

一覧は 2026-12-31 に `355ca0427` で取った。背骨の 4 クレートの本数は次のとおり。クレートの合計は、`tests/` と文書のテストを含む。ほかのクレートの本数は `match.py compare` が出す。

| クレート | 合計 | `src/` のテスト | そのうち `#[ignore]` |
|---|---|---|---|
| areka-placement | 1,657 | 1,656 | 0 |
| areka-runtime | 2,012 | 2,010 | 3 |
| areka-session | 1,211 | 1,211 | 5 |
| areka | 2,727 | 2,467 | 3 |

- 前の一覧を 14 章の表に当てると、588 本と `crate_source_test_support.rs` の 2 本の合わせて 590 本が 128 行に当たる。本数の違う行も、どの行にも当たらないテストも無い。
- 590 本のうち `#[ignore]` は、`judges_a_real_machine_transition_log` と `judges_a_real_machine_offset_log` の 2 本である。どちらも areka-runtime の中で移る。
- 空の表で比べると、同じ一覧どうしは差が 0 件、1 行消した一覧とは不足が 1 件と出る。

警告のクレートごとの内訳は、areka 17・areka-session 30・areka-runtime 9・areka-placement 21・areka-emo-text 33・areka-emo-present 21・areka-emo-atlas 24・areka-shiori-client 13・areka-shiori-host 24・areka-shiori-host-ipc 20・areka-update 4・crash-report-kit 4・wintf 128・wintf-winmsg-executor 2 である。どれも本番のターゲットから出ていて、テストのターゲットだけから出るものは無い。

`test-support` の行（背骨のクレート）は次のとおり。areka-placement は空、本体は機能を持たない。

- areka-runtime: `dep:areka-shiori-client`・`dep:crash-report-kit`・`dep:areka-user-data`・`areka-interface/test-support`・`areka-placement/test-support`・`dola/test-support`
- areka-input: `areka-placement/test-support`
- areka-session: `dep:areka-shiori-client`・`dep:areka-emo-present`・`dep:areka-seriko`・`areka-interface/test-support`・`areka-runtime/test-support`

`[dev-dependencies]` の行は次のとおり。★ は `test-support` を付けて引く物である。

| クレート | 数 | 行 |
|---|---|---|
| areka-placement | 7 | `async-io`・`crash-report-kit`・`log-capture-kit`・`sample-ghost-kit`・`temp-path-kit`・`tracing-subscriber`・`wintf`★ |
| areka-runtime | 14 | `alloc-count-kit`・`areka-interface`★・`areka-placement`★・`areka-shiori-client`・`areka-user-data`・`async-io`・`crash-report-kit`・`dola`★・`image`・`log-capture-kit`・`sample-ghost-kit`・`temp-path-kit`・`tracing-subscriber`・`wintf`★ |
| areka-input | 10 | `areka-emo-atlas`・`areka-interface`★・`areka-parsers`・`areka-placement`★・`areka-runtime`★・`areka-seriko`・`areka-sylphya`・`dola`★・`log-capture-kit`・`wintf`★ |
| areka-session | 14 | `areka-emo-compose`・`areka-emo-present`・`areka-emo-text`・`areka-input`★・`areka-interface`★・`areka-placement`★・`areka-runtime`★・`areka-seriko`・`areka-shiori-client`・`log-capture-kit`・`rusqlite`・`sample-ghost-kit`・`temp-path-kit`・`wintf`★ |
| areka | 18 | `alloc-count-kit`・`areka-emo-text`★・`areka-input`★・`areka-session`★・`areka-shiori-client`・`areka-shiori-testdll-v4`・`areka-user-data`・`dola`★・`httparse`・`image`・`log-capture-kit`・`real-run-kit`・`sample-ghost-kit`・`serde_json`・`temp-path-kit`・`tokio`・`tracing-subscriber`・`wintf`★ |
