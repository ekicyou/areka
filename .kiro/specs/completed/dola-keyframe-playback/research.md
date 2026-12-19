# ギャップ分析: dola-keyframe-playback

> 対象: `requirements.md`（要件 1〜15・仮定 1〜7）と、今の `crates/dola/`・`crates/wintf/src/ecs/dola/`。2026-12-19 に main の `1bdfd4a89` の上で調べた。
> この文書は分析と案だけを書く。どの案を採るかは要件の議論と設計の段で決める。

## 分析の要約

- 再生の時刻の土台は今の dola にほぼ揃っている。周回の数え方（`loop_controller`）・倍率（`TimeScale`）・無作為の間（`loop_offset` と `generate_delay`）・全体の終わりの時刻（`StoryboardInstance::planned_end`）・印（`direct_tag`）・割り込みの見積もり（`conflict_resolver`）・`DolaAnimator` の起床の旗と締め切り（`tick_wake::arm_deadline`）は、そのまま使える。遅れは「1 回目の始まり＝頼みの始まり＋遅れ」として `loop_start` に入れれば、倍率を遅れと間に効かせない決まり（要件 5.2）も今の式のまま満たせる。
- 足りないのは、値と状態の側。「当てていない」の状態・2 つと 4 つの数の束・点ごとに「当てていないときの値」を持つつながない値・`fill-mode` で変わる遅れの間と間の間と終わった後の値・次に変わる時刻の問い合わせ・種を与えられる乱数・キーフレームの頼みの型と拒みの理由が、どれも無い。
- 約束のファイルの外で手が要るのは、最小で `crates/dola/src/runtime/mod.rs`（新しい公開の型の再輸出）と新しいファイルだけ。`interpolator/mod.rs` は、私的な関数 `lerp` を束の数ごとに使い回すなら 1 行（`pub(crate)`）変わる。`transition.rs`・`compile/types.rs`・`instance_manager/mod.rs`・`subscription_manager`・`conflict_resolver.rs` は、キーフレームの中身を `TimelineEntry` 側に持ち、「当てていない」を `EvaluatedValue` の腕にすれば触らずに済む。
- 強い制約が 1 つ見つかった。`StoryboardInstance`・`CompiledSegment`・`CompiledVariableTimeline`・`CompiledStoryboard`・`StartResult` に欄を足すと、今のテストの構造体の組み立て（`conflict_resolver_tests.rs`・`loop_controller/tests.rs`・`instance_manager/tests.rs`・`timeline_manager/tests.rs`・`interpolator/tests.rs`・`tests/runtime/facade_test/*.rs`・`loop_integration_test.rs`）がコンパイルできなくなり、要件 13.6（今のテストを書き換えずに通す）に反する。欄を足してよいのは、外で組み立てていない `TimelineEntry` と `DolaRuntime` だけ。
- 案は 3 つ（A: 今のコンパイル結果の型を広げる／B: キーフレームの点の並びを `TimelineEntry` に持たせる／C: 1 つの数とつながない値だけ今の区間の列へ落とし、束と「当てていない」を別に持つ）。規模は M、危険度は中。

## 1. 今のコードの調べ

### 1.1 関わるファイルと役割

| ファイル | 今持っている物 | この spec との関わり |
|---|---|---|
| `crates/dola/src/runtime/types.rs` | `EvaluatedValue`（`Float`・`Integer`・`Object`）・`RuntimeError`・`DirectRequest`・`DirectTarget`・`DirectRejection`・`StartResult`・`UpdateResult`・`MIN_LOOP_DURATION`（100 ms） | 頼みの型・拒みの理由・「当てていない」と数の束の値を足す所 |
| `crates/dola/src/runtime/facade_direct.rs` | `start_direct`・`conclude_tagged`・`stop_variable`・`value`・`check_request`・`direct_storyboard`・`number` | キーフレームの口を並べる手本。`number` は `EvaluatedValue` を全部の腕で見る唯一の非テストの `match` |
| `crates/dola/src/runtime/facade.rs` | `DolaRuntime` の欄・`begin_instance`／`commit_instance`・`update_internal`（毎回 `rand::rng()` を作る）・`next_event_time`（私的）・`conclude_internal`・`lap_length`（無限の 100 ms の下限） | 種つきの乱数・次に変わる時刻・キーフレームの再生の見分け・終わった後の値を置く所 |
| `crates/dola/src/runtime/timeline_manager/mod.rs` | `TimelineEntry`（区間の列・型・値の範囲）・`evaluate`・`evaluate_started_entry`・`collect_final_values`・`value_time`（周回の間は `AfterLastSegment`＝前の周の最後の値）・`evaluate_segments` | `fill-mode` ごとの値と「当てていない」・束の値を出す所 |
| `crates/dola/src/runtime/loop_controller/mod.rs` | `process_loops`・`advance_loop`（周回の終わり＋選んだ間を次の `loop_start` に置く）・`generate_delay(&mut impl Rng)` | 今のまま使える。乱数は引数で受けるので、種は呼び手（facade）の側で持てる |
| `crates/dola/src/runtime/instance_manager/mod.rs` | `StoryboardInstance`（`loop_start`・`lap_length`・`time_scale`・`loop_count: i32`・`loop_offset_min/max/easing`・`direct_tag`）・`planned_end` | 欄を足すとテストが壊れる（1.3）。今の欄だけでキーフレームの時刻は表せる |
| `crates/dola/src/runtime/conflict_resolver.rs` | `plan_conflicts`（`direct_tag` を持つ再生は変数ごとに切る）・`ConflictPlan::written_value` | 直接の変化への引き継ぎ（要件 10.7）は、ここが呼ぶ `evaluate_started_entry` をキーフレームに合わせれば中を変えずに済む |
| `crates/dola/src/runtime/subscription_manager/mod.rs` | 購読の差分（`diff_and_update`）・持つ値の表（`held_values`） | 評価が `None` の変数は前の値を持ち続ける。「当てていない」を `EvaluatedValue` の腕にすれば変えずに済む |
| `crates/dola/src/runtime/interpolator/mod.rs` | `Interpolator::interpolate_with_pool`（`VariableTypeHint` で分ける）・`apply_easing`（`pub(crate)`）・`lerp`（私的）・`ObjectInternPool` | 形の式と補間の式。束の各数に同じ式を使うなら `lerp` を `pub(crate)` にする |
| `crates/dola/src/runtime/mod.rs` | 公開の型の再輸出 | 新しい型を外から使うには必ず触る（約束の一覧に無い） |
| `crates/dola/src/time/scale.rs` | `TimeScale::new(f64) -> Option`（有限で正でなければ `None`） | 要件 2.5 の検査そのもの |
| `crates/dola/src/css_easing/` | `CssEasing`（`FromStr`）・`EasingFunction::Css` | 既定の形 `ease` と、点ごとの CSS の形 |
| `crates/wintf/src/ecs/dola/mod.rs` | `DolaAnimator`（4 つの口が `tick_wake::mark(ANIM)` を立てる）・`tick_all`（変化かトリガーがあるか、`has_instances()` なら毎フレーム `ANIM`）・SAFETY の注記に口の名前の一覧 | 委譲する口を足し、待つだけのキーフレームで毎フレームの起床を止める所 |
| `crates/wintf/src/ecs/world/tick_wake.rs` | `arm_deadline(TimePoint)`（最も早い 1 つを預かる） | そのまま使える。`widget/text/typewriter_draw.rs` が `next_due` → `arm_deadline` で同じ使い方をしている |
| `crates/dola/README.md` | 英語の説明。直接の口の表と使い分け | 要件 15.1 の書き足し先 |

### 1.2 決まり事

- 口の足し方は `facade_direct.rs` の形に倣う。`facade.rs` の末尾で `#[path = "facade_direct.rs"] mod direct;` として `impl DolaRuntime` を別のファイルへ分け、テストも `#[path]` で兄弟のファイル（`facade_direct_tests.rs`・`facade_direct_stop_tests.rs`）に置く。キーフレームの口も `facade_keyframe.rs` と兄弟のテストに分けられる。
- 拒みは「何も変えずに `RuntimeError` を返す」。見積もり（`plan_conflicts`）は状態を変えず、適用（`apply_plan`）で初めて変える 2 段の形。
- 時刻は呼び手が渡す（`tick(now)`・`start_time`）。dola が今を読むのは `dola::now()` だけで、ランタイムは読まない。
- テストは時刻を `dola::time::testing::{at_ms, ms}` で組み、Windows の時計を使わない。

### 1.3 欄を足せない型（要件 13.6 から来る制約）

テストのファイルが構造体の字面で組み立てている型に欄を足すと、そのテストがコンパイルできなくなる。

| 型 | 字面で組み立てているテスト（本体の外） |
|---|---|
| `StoryboardInstance` | `conflict_resolver_tests.rs`・`instance_manager/tests.rs`・`loop_controller/tests.rs`・`timeline_manager/tests.rs` |
| `CompiledSegment` | `conflict_resolver_tests.rs`・`interpolator/tests.rs`・`timeline_manager/tests.rs` |
| `CompiledVariableTimeline`・`CompiledStoryboard` | `conflict_resolver_tests.rs`・`timeline_manager/tests.rs` |
| `StartResult` | `tests/runtime/facade_test/{load_start,termination,update_flow}.rs`・`tests/runtime/loop_integration_test.rs` |
| `TimelineEntry` | 無し（`timeline_manager/mod.rs` の中だけ） |

`TimelineEntry` と `DolaRuntime` には欄を足せる。キーフレームだけが持つ情報（点の並び・`fill-mode`・「当てていない」の点）は、この 2 つのどちらかに置くことになる。

## 2. 要件と今の部品の対応

印: **有**＝今の部品で足りる／**欠**＝無い（Missing）／**未**＝調べか決めが要る（Unknown）／**制**＝今の作りから来る制約（Constraint）。

| 要件 | 今の部品 | 印と中身 |
|---|---|---|
| 1.1〜1.2 頼みの型と口 | `DirectRequest`／`start_direct` の形 | **欠** 新しい型と口。`TimeScale` を欄の型にすれば倍率の検査（2.5）を型で済ませられる |
| 1.3〜1.4 値の範囲 | `TimelineEntry::value_at` の `fit` | **有**（1 つの数）／**欠**（束の数ごとに収める所） |
| 1.5 文書なしで始める | `start_direct` と同じ道 | **有** |
| 1.6・6.5・6.6 終わりの時刻 | `planned_end`（間が範囲で回数 2 以上なら `None`） | **有**。`loop_start＝始まり＋遅れ` にすれば式がそのまま合う |
| 1.7 既定 `ease` | `EasingFunction::Css`・`CssEasing` | **有** |
| 2.1〜2.9 拒み | `check_request` の形 | **欠** 理由の型。`DirectRejection` は腕を足せない（13.1）ので別の型が要る |
| 2.8 文書の型との食い違い | `check_request` の `declared` | **有**（同じ引き方） |
| 3.1〜3.6 点と区間の形 | `CompiledSegment.easing`・`evaluate_segments` | **有**（区間の列に落とすなら）。点の並べ替えと同じ割合の後勝ちは **欠** |
| 4.1〜4.2 数の束 | 無し（`EvaluatedValue` は 1 つの数か `Object`） | **欠** 値の型と、束ごとの補間 |
| 4.3 つながない値 | `VariableTypeHint::Object` の補間（進み具合 1 で次の値） | **有**。`evaluate_segments` は区間の終わりの時刻で次の区間へ移るので、仮定 5 と同じ動き |
| 4.4 つながない値の「当てていない」点 | 無し | **欠**。`TransitionValue`／`DynamicValue` に入れると `Null` などを目印に使うことになる |
| 5.1〜5.2 倍率 | `time_scale.forward(elapsed)` | **有**。遅れと間は `loop_start` の壁の時刻で足すので倍率が効かない |
| 5.3〜5.5 遅れ（負も） | `loop_start` は過去にも置ける | **有**（式）／**未**（遅れが全体を越えるときと、範囲の間を過去の分まで最初の刻みで選ぶ動きのテストが無い） |
| 5.6 長さ 0 | `process_loops` の「長さ＋最大の間が 0 なら終える」 | **未** 間が 0 でないとき、今は間ごとに 0 の回を続ける。要件 5.6 と 6.3・6.5 が食い違う（6 章の 8） |
| 6.1〜6.4 回数と間 | `loop_count`・`loop_offset`・`generate_delay` | **有**。回数は `i32`（-1 が無限）なので、`i32::MAX` を越える回数の扱いが **未** |
| 7.1〜7.4 遅れの間・間の間 | `value_time`（間の間は前の周の最後の値）・始まっていない直接の項目は候補から外す | **欠**／**制** 文書の振る舞いは変えられない（13.4）ので、キーフレームの項目だけ分ける |
| 7.5〜7.6 終わった後 | `conclude_internal` → `collect_final_values`（最後の区間の終わりの値） | **欠** `none`・`backwards` で「当てていない」を置く分 |
| 7.8 「当てていない」 | 無し | **欠** |
| 8.1〜8.4 刻みと受け取り | `tick`・`diff_and_update`・`held_value` | **有**（「当てていない」を値の腕にすれば差分も持つ値もそのまま動く） |
| 9.1〜9.3 無限の下限 | `facade.rs` の `lap_length`・`TooShortDurationWithInfiniteLoop { storyboard, duration }` | **有**（式）／**未**（理由の型。今の腕の欄の名前は `storyboard`） |
| 10.1〜10.2 始め直し | `plan_conflicts`（`direct_tag` を持つ再生は変数ごとに切る） | **有** |
| 10.3〜10.4 印で飛ばす | `conclude_tagged` | **有**＋**欠**（無限を残す絞り込み。直接の変化はいつも 1 回なので、絞り込んでも 13.2 は保てる） |
| 10.5 時刻で止める | `stop_variable` | **欠** 遅れの間に止めたとき、今は値を書かない。キーフレームでは「当てていない」か 0% の値を書く |
| 10.6 すぐ戻す止め方 | 無し | **欠** 新しい口 |
| 10.7〜10.8 直接の変化への引き継ぎ | `plan.written_value` → `held_value` → `number` | **有**（`evaluate_started_entry` をキーフレームに合わせ、`number` に「当てていない」の腕を足せば `NoStartValue` で拒む） |
| 10.9 文書の変化とのぶつかり | `plan_conflicts` | **有** |
| 11.1〜11.4 次に変わる時刻 | 私的な `next_event_time`（期限・周回の終わり・トリガーだけ。遅れの終わりと間の終わりは入らない） | **欠** 公開の問い合わせ |
| 11.5〜11.6 wintf の起床 | `tick_all` の `has_instances()`・`arm_deadline` | **欠**（判定の書き換え）／**有**（締め切りの預け先） |
| 12.1〜12.3 時刻の正確さ | 周回の時刻は `loop_start` と長さだけで決まる | **有** |
| 12.4〜12.6 種 | `update_internal` が毎回 `rand::rng()`（スレッドの乱数・種を与えられない） | **欠** `DolaRuntime` が持つ乱数 |
| 13.1〜13.6 今の口を変えない | — | **制** 1.3 の型に欄を足さない。`EvaluatedValue` の腕を足すときは `PartialEq` と `number` に腕を書く |
| 14.1〜14.3 `DolaAnimator` | 4 つの口・`tick_dola_animators_in_world` | **欠**（口）／**有**（同じフレームの刻み） |
| 15.1〜15.3 README とテスト | 英語の README・決定論のテストの型 | **欠** 書き足し |

## 3. 確かめを頼まれた 5 点

### (a) 約束のファイルの外で要るもの

約束の一覧: `runtime/{types,facade_direct,facade}.rs`・`timeline_manager/mod.rs`・`loop_controller/`・`wintf/src/ecs/dola/mod.rs`・dola の README。

どの案でも要るもの:

1. `crates/dola/src/runtime/mod.rs` — 新しい公開の型（頼み・点・値・`fill-mode`・拒みの理由・次に変わる時刻の答え）を `pub use` する。`types` は私的なモジュールなので、ここを通さないと外から型を名指せない。
2. 新しいファイル — `runtime/facade_keyframe.rs` と兄弟のテスト、点の並びを持つなら `timeline_manager/` の下の新しいモジュール。今あるファイルとぶつからないが、約束の一覧には無い。

案 B と C（2.4 節）で要るかもしれないもの:

3. `crates/dola/src/runtime/interpolator/mod.rs` — 束の数ごとに「形を 1 度だけ求めて数ごとに補間する」なら、私的な `lerp` を `pub(crate)` にする（1 行）。`apply_easing` は既に `pub(crate)`。代わりに数ごとに `CompiledSegment` を組んで `interpolate_with_pool` を呼べばこのファイルは触らないが、`CssEasing::Linear` は点の列を持つので、毎フレーム数ごとに形を複製することになる。

案 A（今のコンパイル結果の型を広げる）でだけ要るもの:

4. `crates/dola/src/compile/types.rs` — `VariableTypeHint` に束の腕を足す。欄を足すとテストが壊れる（1.3）。
5. `crates/dola/src/runtime/interpolator/mod.rs` — `VariableTypeHint` の全部の腕を見る `match` に腕を足す。
6. `crates/dola/src/transition.rs` — `TransitionValue` に束の腕を足す。`#[serde(untagged)]` なので文書の読み書きにも効く。点の「当てていない」は、`Dynamic(DynamicValue::Null)` などを目印にしないと表せない。

触らずに済むもの（「当てていない」を `EvaluatedValue` の腕にし、キーフレームの中身を `TimelineEntry` 側に持つとき）:

- `subscription_manager/` — 腕の 1 つとして差分と持つ値に乗る。
- `conflict_resolver.rs` — 引き継ぎの値は `TimelineManager::evaluate_started_entry` から来る。キーフレームのときに遅れの間でも `Some(当てていない)` か 0% の値を返せば、見積もりの中は変えずに済む。
- `instance_manager/mod.rs` — 時刻は今の欄（`loop_start`・`lap_length`・`time_scale`・`loop_count`・`loop_offset_*`・`direct_tag`）で表せる。キーフレームの再生かどうかの見分けは `TimelineEntry` の側か `DolaRuntime` の表で持つ。
- `loop_controller/` — 一覧にあるが、乱数を引数で受けるので変えずに済む見込み。

### (b) 公開の enum に腕を足したときに壊れる `match`

- dola の外で `RuntimeError`・`DirectRejection`・`EvaluatedValue`・`VariableTypeHint`・`TransitionValue` を全部の腕で見る `match` は無い。wintf は `if let TriggerResult::Error`（`tick_all`）と、テストの `match value { EvaluatedValue::Float(v) => …, other => panic!(…) }` だけ。areka の crate が使う dola の値は `DynamicValue::{Null, String, Array}` の組み立てだけで、ランタイムの型は使っていない（`DolaAnimator` の使い手も 0）。
- dola の中で全部の腕を見る非テストの `match` は 2 つ。
  - `facade_direct.rs` の `number`（`EvaluatedValue`）— 約束の一覧の中。「当てていない」なら `None` にすれば、要件 10.8 の `NoStartValue` になる。
  - `interpolator/mod.rs` の `VariableTypeHint` の `match` — 案 A でだけ効く。
- 落とし穴: `EvaluatedValue` の `PartialEq` は最後が `_ => false`。腕を足して等しさを書き忘れると、「当てていない」どうしが等しくならず、購読の差分が毎回その変数を「変わった」と出し続ける。束の腕も同じ。
- dola のテストの `match` は全部 `_` か `other` の腕を持つ（`core_types_test.rs`・`error_handling.rs`・`load_start.rs`・`loop_integration_test.rs`・`loop_offset_compile.rs`・`runtime_chain_test.rs`）。
- `RuntimeError` に腕（例: キーフレームの拒み）を足しても、どこも壊れない。`DirectRejection` は要件 13.1 で腕を足せない。
- 今の 4 つの口の形を保つための注意:
  - `StartResult` に欄を足さない（1.3）。キーフレームの口も今の `StartResult` を返せば要件 1.6 を満たす。
  - `conclude_tagged` で無限の再生を外す絞り込みは、直接の変化がいつも 1 回なので直接の変化の振る舞いを変えない。
  - `stop_variable` にキーフレームの分岐を足すときは、直接の変化と文書の変化の分岐を変えない。
  - `DolaAnimator` の SAFETY の注記は中身に触る口の名前を列挙している。口を足したら同じ注記に名前を足す。
  - `tick_all` の判定を変えても、直接の変化と文書の変化が生きている間（一時停止中を含む）は今のとおり毎フレーム `ANIM` を立てる必要がある（`anim_wake_tests.rs` の `a_running_animator_marks_the_anim_wake` と要件 11.6）。
- 同じウェーブの `window-timed-directives` は `crates/wintf/src/ecs/dola/mod.rs` の口を呼ぶ側なので、型の衝突は無い。同じファイルに手を入れたときの合流の手間は残る。

### (c) 「読んだだけで動かしていない」と brief が書いた 3 つのテスト

brief の書きぶりより、テストは多い。ただし、キーフレームで使う組み合わせのテストは無い。

| 項目 | 今あるテスト | 見つからなかった組み合わせ |
|---|---|---|
| 過去の始まり・遅い刻み | `facade_direct_tests.rs` の `a_late_tick_gives_the_value_of_the_ticked_time`・`zero_and_negative_lengths_end_on_the_first_tick_at_or_after_the_start`／`loop_integration_test.rs` の `multi_loop_batch_processing`／`loop_controller/tests.rs` の `process_loops_multi_loops_at_once`・`process_loops_all_loops_completed_overshoot`／`loop_offset_compile.rs` の `e2e_many_loops_with_wait_stay_exact` | `loop_start` を頼みの時刻より前に置いた再生（負の遅れ）。範囲の間を過去の分まで最初の刻みで選ぶ動き。全体を越える負の遅れ |
| 長さ 0 の区間の列 | `timeline_manager/tests.rs` の `evaluate_zero_duration_segment_returns_to_value`・`instant_segment_does_not_hide_later_segments`・`gap_between_segments_holds_previous_end_value`／`loop_controller/tests.rs` の `process_loops_zero_duration_concludes_after_one_advance`・`process_loops_zero_duration_with_zero_delay_draw_continues`／`tests/compile/time_resolution_test` の `zero_length_at_segments_at_same_time_keep_array_order`・`duration_zero_instant_transition`／`tests/trigger/runtime_chain_test.rs`（長さ 0 の B を挟む連鎖） | 1 周の長さが 0 で、固定の間がある回数つきの再生を `DolaRuntime` から通す組み合わせ |
| `Object` の列 | `interpolator/tests.rs` の `object_before_end`・`object_at_end`・intern の表のテスト／`tests/runtime/facade_test/diff_delivery.rs` の `reload_keeps_animating_object_value_without_spurious_diff`・`object_conclude_twice_reports_no_change`／`domain_integration.rs` の `object_transition_dynamic_value` | 区間が 2 つ以上ある `Object` の列を、周回つきでランタイムから刻み、点の時刻ちょうどで切り替わるかを見るテスト |

### (d) 「途中の値からゆっくり戻す」を今の直接の口で書けるか

書ける。ただし限りがある。

- `start_direct` で `from` を省くと、出発点は「割り込みの見積もりがその時刻に書く値（動いている変化のその時刻の値）」か「持っている値」になる。キーフレームの再生に `direct_tag` を持たせ、`evaluate_started_entry` がキーフレームのその時刻の値を返せば、途中の値から戻り先へ、長さと形を付けて動かせる。
- 限り:
  1. 戻り先 `to` は決まった数 1 つ。`add` の「当てていないときの値」は何もしない数（足すなら 0、掛けるなら 1）なので書ける。`replace` の「当てていないときの値」は下に重ねた答えで、刻むたびに変わりうるので、決まった数の `to` では書けない（仮定 4 と同じ問題）。
  2. 文法 6 章の `stop --time` は形を書かなければ `ease`。`DirectRequest.easing` の `None` は等速なので、呼び手が `ease` を明示して渡す。
  3. 直接の変化は終わった後に最後の値を持ち続ける（要件 13.2）。戻り終えた変数を「当てていない」にしたいなら、呼び手が終わりの時刻（`StartResult.end_time`）に、この spec が足す「すぐ戻す止め方」を呼ぶ。
  4. その時刻にキーフレームが「当てていない」なら、戻る元の値が無いので要件 10.8 のとおり `NoStartValue` で拒む。呼び手はすぐ戻す止め方を使う。
  5. つながない値（画像）は直接の口で動かせない（`Object` の変数は拒む）。つながない値はゆっくり戻す意味が無いので困らない。
  6. 束の値（`translate` の x と y）は、今の直接の口では数ごとに別の変数として動かすことになる。キーフレームの再生が束を 1 つの変数で持つなら、束から直接の変化へ引き継げない。束の変数の名前の付け方を決める必要がある。

### (e) 起床と次に変わる時刻・種つきの乱数の場所

- dola には次に変わる時刻を答える公開の口が無い。`facade.rs` の私的な `next_event_time` は、終わりの期限・周回の終わり（トリガーの無い無限の周回は除く）・まだ起きていないトリガーの最小を返し、`update_internal` の中で出来事を時刻の順に回すためだけに使う。遅れの終わり（1 回目の始まり）と間の終わり（次の回の始まり）は入っていない。
- 周回の間の待ちでは、`advance_loop` が周回の終わりを処理した時点で `loop_start` を「前の周の終わり＋選んだ間」へ置き直す。刻んだ後に聞けば、間の終わりの時刻は `loop_start`（＋`pause_accumulated`）で正確に答えられる。遅れの間の終わりも同じく `loop_start`。
- wintf の `tick_all` は、変化かトリガーが 1 件でもあるか、`has_instances()`（終わっていない再生が 1 つでもある）なら毎フレーム `ANIM` を立てる。遅れや間を待つだけの再生でも毎フレーム起こす。
- 締め切りを預ける口 `tick_wake::arm_deadline(TimePoint)` は既にあり、最も早い 1 つだけを残す。`widget/text/typewriter_draw.rs` が「次の時刻を求めて `arm_deadline` に預ける」形を使っている。dola の時刻と `FrameTime` は同じ物差し（`tech.md` の「刻みの締め切りの預け方」）。
- 乱数: `update_internal` は刻むたびに `rand::rng()`（スレッドごとの乱数・種を与えられない）を作り、`process_loop_ends` → `loop_controller::process_loops` → `advance_loop` → `generate_delay(&mut impl Rng)` へ渡す。`loop_controller` は乱数の型を引数で受けるので、`DolaRuntime` に乱数の欄を持たせれば種を与えられる。`loop_controller/tests.rs` の `generate_delay_deterministic_with_same_seed` は `SmallRng::seed_from_u64` を使っており、今の `rand`（0.10）で種つきの乱数が組み立つことは確かめ済み。
- 乱数を `DolaRuntime` の欄にすると、文書の再生の間の選び方も同じ乱数を使うことになる。選ぶ数の分布は変わらないが、乱数の出どころが変わる（要件 13.4 との関わりは 6 章の 5）。

## 4. 実装の案

### 案 A: 今のコンパイル結果の型を広げる

キーフレームの頼みを `CompiledStoryboard` に組み、束を `VariableTypeHint`／`TransitionValue` の新しい腕で、`fill-mode` と「当てていない」の点を区間の側の情報で表す。

- 触るファイル: 約束の一覧＋`runtime/mod.rs`・`compile/types.rs`・`transition.rs`・`interpolator/mod.rs`。`fill-mode` を区間か再生に持たせるなら、欄を足すことになり、1.3 のテストが壊れる。
- 良い所: 区間を探す道が 1 本のまま。
- 悪い所: 要件 13.6 に反する欄の追加が避けにくい。`TransitionValue` は文書の書式（`#[serde(untagged)]`）にも効くので、文書の読み書きの振る舞いまで触る。点の「当てていない」を表すには `DynamicValue::Null` などを目印に使うことになり、本物の `Null` と区別できない。

### 案 B: キーフレームの点の並びを `TimelineEntry` に持たせる

`TimelineEntry` に「キーフレームの中身」（並べ替えた点・点ごとの形・頼み全体の形・`fill-mode`・値の種類・値の範囲）を任意の欄として足し、`timeline_manager` の中にキーフレーム専用の値の求め方を置く。時刻は今の `StoryboardInstance` の欄で持ち、`loop_start＝始まり＋遅れ`・`loop_offset`・`time_scale`・`loop_count`・`direct_tag＝印` を入れる。「当てていない」と束は `EvaluatedValue` の腕にする。

- 触るファイル: 約束の一覧＋`runtime/mod.rs`＋新しいファイル。束の補間で `lerp` を使い回すなら `interpolator/mod.rs` の 1 行。
- 良い所: 1.3 の型に欄を足さない。文書の再生の道（`evaluate_segments`・`value_time`）は分岐を足すだけで中身を変えない。購読の差分・持つ値・割り込みの見積もり・周回の数え方・終わりの時刻は今のまま使える。
- 悪い所: 区間を探す処理が `evaluate_segments` と別にもう 1 つできる。キーフレームの再生かどうかを、項目の欄か `DolaRuntime` の表（`trigger_store` と同じく、終わり・取り消し・割り込みの終わりで消す）で見分ける必要がある。

### 案 C: 1 つの数とつながない値は今の区間の列へ落とし、残りを別に持つ

1 つの数とつながない値のキーフレームは、点の並びを `CompiledSegment` の列（Float／Object）に直して今の `evaluate_segments` を使う。束と、つながない値の「当てていない」の点だけを案 B の別の持ち方にする。`fill-mode` は `TimelineEntry` の欄で分ける。

- 触るファイル: 案 B と同じか、少し多い。
- 良い所: 1 つの数の補間は今の道と同じ式を通る。
- 悪い所: キーフレームの値の求め方が 2 本になる。つながない値の「当てていない」の点を区間の列で表せない問題は残る。

### 案に共通して決めること

- 「当てていない」の表し方: (i) `EvaluatedValue` に腕を足す（差分・持つ値・`value()`・`number` がそのまま乗る。`PartialEq` に腕が要る）／(ii) 別の型を返す新しい問い合わせと変化の一覧を作る（`UpdateResult.changes` の型を変えると wintf のテストが壊れるので、変化の一覧を 2 本にする）。
- 束の表し方: `EvaluatedValue` の腕（2 つと 4 つの固定の配列）にするか、1 つの腕で長さを持つか。束で `Integer` の丸めを使うか。

## 5. 規模と危険度

- 規模: **M（3〜7 日）**。時刻の土台は今の部品で足り、足すのは頼みの型と検査・値の求め方の分岐・次に変わる時刻・乱数の欄・wintf の口と起床の判定・README・決定論のテスト。brief の見立て（12〜16 タスク）と合う。
- 危険度: **中**。今の口と文書の再生の振る舞いを変えずに、割り込みの見積もり・購読の差分・起床の判定へ新しい状態を通すので、組み合わせの穴が出やすい（`PartialEq` の書き忘れ・遅れの間の `evaluate_started_entry`・`has_instances` に頼る起床）。外の依存と新しい技術は無い。

## 6. 設計の段への申し送り

### 要件の議論で決めること（答えで作業が変わるもの）

1. **「当てていない」の表し方**（4 章）。`EvaluatedValue` に腕を足すか、別の型と別の変化の一覧にするか。
2. **束の表し方**。`EvaluatedValue` の腕の形（固定の 2 と 4 か、長さつきか）・数ごとに値の範囲を収めること・`Integer` の丸めを束に効かせるか。束の変数から直接の変化へ引き継ぐ道（3 章 (d) の 6）。
3. **キーフレームの中身を置く所と、約束のファイルの広げ方**（案 A／B／C）。どの案でも `runtime/mod.rs` と新しいファイルは要る。`interpolator/mod.rs` の `lerp` の 1 行を許すか。
4. **次に変わる時刻の口の形**（仮定 1）。例: `next_change(&self) -> 毎フレーム｜時刻｜無し` を刻んだ後に聞く。直接の変化と文書の変化が生きている間は「毎フレーム」を返して今の起床を保つ。1 回の途中でも、つながない値と `steps()` の形なら次の点の時刻を正確に答えられるが、要件 11.3 は「次の刻みで変わりうる」で足りる。どこまで答えるか。
5. **種の持ち方**（仮定 3）。`DolaRuntime` に乱数の欄を持たせると、文書の再生の間も同じ乱数を使う（分布は同じ・出どころが変わる）。文書の再生だけ今のスレッドの乱数を使い続けるか、同じ欄にまとめるか。種を与える口を本番でも使える口にするか、機能 `test-support` の下に置くか。
6. **無限の下限で拒む理由の型**（仮定 2）。今の `TooShortDurationWithInfiniteLoop { storyboard, duration }` の `storyboard` に変数の名前を入れて使い回すか、キーフレームの拒みの理由の 1 つにするか。要件 2.9 は変数の名前を含む理由を求める。
7. **拒みの型**。`RuntimeError` に新しい腕（例: 変数の名前と理由の型を持つ腕）を足す。`DirectRejection` は腕を足せない（13.1）。
8. **長さ 0 と間の食い違い**。要件 5.6 は「全部の回を 1 回目の始まりの時刻に終えた状態」、要件 6.3・6.5 は回と回の間に間を入れ、終わりの時刻に `(回数−1)×間` を足す。今の `process_loops` は、長さ 0 でも間が 0 でなければ間ごとに 0 の回を続ける。長さ 0 で間があるときにどちらに従うか。
9. **すぐ戻す止め方の口**（要件 10.6）。名前と形。その変数を直接の変化か文書の変化が動かしているときに、止めて「当てていない」にするか、何もしないか。
10. **印で飛ばす口**（要件 10.3〜10.4）。今の `conclude_tagged` に無限を外す絞り込みを足して使い回すか、キーフレーム用の口を別に足すか。使い回しても直接の変化の振る舞いは変わらない（直接の変化はいつも 1 回）。
11. **つながない値の intern の表**。`ObjectInternPool` の使われない値を手放すのは今 `load_document` だけ。文書を読まずにキーフレームでつながない値を使い続けると、使った値の種類の数だけ表が伸び、手放す仕組みが無い。再生の終わりで手放すなど、手放す時を決める。
12. **`replace` の数の点の `default`**（仮定 4）。3 章 (d) の 1 のとおり、刻むたびに変わる下の値へ向かう動きは、決まった数の `to` では書けない。dola の外に式を作らずにどう書くか。
13. **回数の型と上限**（仮定 7）。今の `loop_count` は `i32`（-1 が無限）。頼みの回数を `u32` などで受けるなら、`i32::MAX` を越える数を拒むか無限として扱うか。小数の回数を受けるか。
14. **README の言葉**。今の `crates/dola/README.md` は英語で書かれている。足す節を英語で書くか。

要件の議論で、4・5・8〜10・12・13（小数）は要件の側で決めた（requirements.md の「要件の議論で決めたこと」）。12 は値と当て具合を組で返すことで解き、`default` の点を受ける。

### 設計の段で決めること（要件の議論で設計へ回した物）

上の 1〜14 のうち、作り方だけに関わり、要件の振る舞いを変えない物は設計の段で決める。

- 1・2: 「当てていない」と束の型の表し方（`EvaluatedValue` の腕か別の型か・束は固定の 2 と 4 か長さつきか・`Integer` の丸め）。新しい腕を足すなら `PartialEq` の腕を書き忘れない（差分が毎回「変わった」になる）。
- 3: 案 A／B／C の選択と、約束の一覧の外で触るファイル（`runtime/mod.rs`・新しいファイル・`lerp` の 1 行）。どれも dola の中で、同じウェーブのほかの spec は dola に触らない。
- 6・7: 拒みの理由の型（`RuntimeError` に新しい腕を足す。`DirectRejection` には足さない）と、無限の下限で拒む理由の持ち方。
- 13: 回数の型と、`i32` に収まらない回数の扱い。
- 14: README の言葉。今の README に合わせて英語で書く。
- `DolaAnimator` の SAFETY の注記が口の名前を列挙しているので、口を足したら注記にも足す。

### 設計の段で調べること（Research Needed）

- 負の遅れで範囲の間を過去の分まで選ぶとき、最初の刻みで選ぶ回数の上限と重さ（`process_loops` の注にある、時刻が大きく飛んだときの反復の重さと同じ問題）。
- `tick_all` を次に変わる時刻で書き換えたときの、`anim_wake_tests.rs` と `direct_tests.rs` の今のテストへの影響（どれも書き換えずに通るか）。
- 遅れの間の値を `evaluate` の候補の選び方（「始まったか, group_id」の大きい方）にどう入れるか。同じ変数に始まっていない文書の変化の項目が残る場合があるか。
- `CssEasing` の `steps()`・`linear()` を区間ごとに毎フレーム評価するときの割り当ての有無（束の数ごとに形を複製しない作り）。

## 7. 設計の段の調べと決め（2026-12-19）

### 7.1 調べの範囲

- 種類: 今の仕組みを広げる spec なので、軽い調べ（`design-discovery-light`）にした。新しい外の依存は無い。
- 読んだ物: `runtime/{types,facade,facade_direct,conflict_resolver}.rs`・`timeline_manager/mod.rs`・`loop_controller/mod.rs`・`instance_manager/mod.rs`・`subscription_manager/mod.rs`・`interpolator/mod.rs`・`wintf/src/ecs/dola/{mod,anim_wake_tests,direct_tests}.rs`・`tick_wake.rs`・`doc/keyframe-grammar.md` の 2 章と 6 章・dola の README。
- 使ったスキル: `kiro-spec-design`（規則 5 本）と `japanese-writing`（design.md と この節の書き方）。

### 7.2 調べで分かったこと

- `rand` 0.10.5 は既定の機能で `rand::rngs::SmallRng`（`seed_from_u64`）と `rand::make_rng::<R: SeedableRng>()`（スレッドの乱数から種を取る）を持つ。`Cargo.toml` を変えずに種つきの乱数を `DolaRuntime` に持てる。
- `LoopOffset::Scalar(v)` は「0〜v の無作為」で、固定の間ではない。固定の間は `Range { min: g, max: g }` で入れる（`generate_delay` は `min == max` で `min` を返し、`planned_end` も固定として扱う）。
- `process_loops` は「1 回の長さ＋最大の間 = 0」で残りの回を終える。長さ 0 の有限のキーフレームで間を外して入れれば、要件 5.6 と 6.6 の「間を入れず 1 回目の始まりに終える」が今のコードのまま満たせ、`planned_end` も 1 回目の始まりを返す。
- `process_loop_ends` と `rand::rng()` を呼ぶのは `facade.rs` だけ。テストは私的な関数を呼んでいないので、乱数を欄に替えても今のテストは書き換えずに済む。
- dola と wintf の外で `EvaluatedValue` を使うコードは無い（`grep`）。wintf のテストの `match` は `other =>` の腕を持つ。
- `tick_all` の `has_instances()` を「キーフレームでない再生は毎フレーム」とする `next_change` に替えても、`anim_wake_tests.rs`（文書の再生）と `direct_tests.rs`（直接の変化。終わった後の刻みで旗を立てない）の答えは変わらない。

### 7.3 まとめ（design-synthesis）

- **一般化**: 揺らす止め方（要件 10.6）を、点の並びと同じ「キーフレームの項目」の別の形（`KeyframeShape::Fade`）として入れる。時刻・割り込み・印・次に変わる時刻・差分を同じ道で扱え、止め方専用の時刻の仕組みを作らずに済む。
- **作るか使うか**: 時刻（周回・倍率・無作為の間・終わりの時刻・印・割り込み）は今の `StoryboardInstance`・`loop_controller`・`planned_end`・`plan_conflicts` を使う。作るのは、点の並びから値と当て具合を出す部分だけ。Windows Animation Manager は使わない（要件 12.7）。CSS の補間を外のクレートから取る案は、`default` の点と当て具合を持たないので採らない。
- **削ったもの**: 再生がキーフレームかどうかを覚える別の表を作らず、項目の欄（`keyframe_group_ids`）から求める（終わり方が多く、表の掃除の漏れが起きやすいため）。「当てていない」と束は別の変化の一覧を作らず `EvaluatedValue` の腕 1 つに入れる（`UpdateResult.changes` の型を変えない）。`DolaAnimator` に種つきの作り方を足さない（`with_runtime(DolaRuntime::with_seed(..))` で足りる）。

### 7.4 決めたこと

| 決め | 選んだ形 | 理由 |
|---|---|---|
| 置き場（案 A／B／C） | 案 B。キーフレームの中身を `TimelineEntry` の欄 `keyframe: Option<Box<KeyframeBody>>` に、時刻を今のインスタンスの欄に | 欄を足せない型（1.3 節）に触らず、割り込み・差分・持つ値・周回を今の道で使える |
| 値と当て具合の型 | `EvaluatedValue::Keyframe(KeyframeSample)`。`KeyframeSample = Applied { value: SampleValue, weight } / Unapplied`、`SampleValue = Scalar / Pair([f64; 2]) / Quad([f64; 4]) / Discrete(Rc<DynamicValue>)` | 「当てていない」を値と違う状態として型で分ける（7.8）。束は長さを型で決める |
| 当て具合 0 | `Unapplied` にそろえる | 用語の定義（当て具合 0 の状態）に合わせ、0 の `Applied` を作らない |
| 頼みの型の検査 | 長さ `TimeSpan`・遅れ `TimeDelta`・倍率 `TimeScale`・回数 `NonZeroU32` | 要件 2.3〜2.6 のうち型で表せる物はコンパイラが拒む |
| 頼みの形の既定 | `easing: EasingFunction`（`KeyframeRequest::new` が `ease` を入れる） | `DirectRequest.easing` の `None`＝等速と取り違えないよう `Option` にしない |
| 拒みの型 | `RuntimeError::KeyframeRejected { variable, reason: KeyframeRejection }` | `DirectRejection` は腕を足せない（13.1）。無限の下限も同じ型の理由の 1 つ（`TooShortInfiniteLap { lap }`） |
| 印で飛ばす | 今の `conclude_tagged` の絞り込みに `loop_count != -1` を足す | 直接の変化はいつも 1 回なので振る舞いが変わらない |
| 引き継ぎ | `number` に腕を足し、当て具合 1 の数 1 つだけを出発点にする | 当て具合 1 でなければ今の `NoStartValue`（10.9） |
| 次に変わる時刻 | `next_change(&self) -> NextChange`。最後に刻んだ時刻（`last_tick`）で段階を求める。キーフレームでない再生は `EveryFrame` | wintf は `has_instances()` を置き換えるだけで、直接の変化と文書の起床が変わらない（11.6） |
| 乱数 | `DolaRuntime` に `SmallRng` を 1 つ。`new()` は `make_rng`、`with_seed(u64)` を公開 | 要件 12.4〜12.6。文書の再生の間もこの乱数 |
| つながない値の表 | 開始の時に intern し、つながない値を持つ項目を除いたら `release_unused` | 要件 4.6。配信中の値の `Rc` は残るので偽の差分が出ない |
| README | 英語 | 今の README が英語 |

### 7.5 危険と手当て

- **`PartialEq` の腕の書き忘れ**: 購読の差分が毎フレーム「変わった」を出す。`keyframe_tests.rs` に「同じ時刻の 2 度目の刻みで変化が 0 件」のテストを置く。
- **乱数の出どころの変更**: 文書の再生の間の長さの列が今と変わる。今のテストが乱数の値そのものを決め打ちしていないことを、実装の最初のタスクで全体のテストを回して確かめる。
- **wintf の起床の書き換え**: 待ちに入った刻みで値が変わると 1 度だけ `ANIM` が立つ。締め切りの預け方は `typewriter_draw.rs` と同じ形で、`take` の `deadline_due` をテストで見る。
- **刻んでいない回の終わりを越えた時刻**: 直接の変化の出発点と `fade_keyframe` の `at` は、その回が終わった直後の状態として扱う（design.md の OPEN QUESTION 4）。刻みの値は正確なまま。
- **同じウェーブの `window-timed-directives`**: `facade_direct.rs` の 2 か所（`conclude_tagged` の絞り込み・`number` の腕）と `wintf/src/ecs/dola/mod.rs` に手が入る。どちらも口の形を変えないので、合流の手間はファイルの重なりだけ。

### 7.6 設計の議論へ回したこと

design.md の「設計の議論へ回す仮定（OPEN QUESTIONS）」の 8 点（今の `stop_variable` をキーフレームに使ったとき・1 回の途中の次に変わる時刻・`i32::MAX` を越える回数・刻んでいない回の終わりを越えた時刻・当て具合 0 の扱い・`Integer` の変数・揺らす止め方の印・`TimeOutOfRange`）。

## 8. 設計の議論で決めたこと

design.md の「設計の議論で決めたこと」の 8 件を推奨案で決めた。根拠の要点:

- `stop_variable` をキーフレームに使ったときに「当てていない」にするのは、要件の議論で「その時刻の値を持ち続ける止め方は作らない」と決めたことと、同じウェーブの `window-timed-directives` が変数の名前で `stop_variable` を呼ぶことから。
- `fade_keyframe` の印を引数にするのは、戻しを始めたのは止めた台本で、文法 6 章の読み進めで終わりの姿へ飛ばす相手がその台本だから。決め打ちの 0 は、関わりの無い呼び手の印とぶつかる。
- つながない値だけの並びで次の点の時刻を答えるのは、区間の途中で値も当て具合も変わらず、絵を数秒おきに替える無限の動きで毎フレームの起床を避けるため。
