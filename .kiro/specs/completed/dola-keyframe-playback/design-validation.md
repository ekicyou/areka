# 設計の検証: dola-keyframe-playback

- 対象: `design.md`（2026-12-19 の生成）・`requirements.md`・`research.md`
- 判定: **GO**（下の 3 件は設計の議論で決める。どれも型の骨組みを変えず、直しは分岐 1 つか引数 1 つ）

## 設計の検証のまとめ

設計は、時刻の仕組み（`StoryboardInstance`・`loop_controller`・`planned_end`・`plan_conflicts`）を今のまま使い、点の並びと `fill-mode` と当て具合だけを `TimelineEntry` の新しい欄に置く。今の口の形を保つ道筋は、コードと照らして成り立つ。残る問題は止め方と起床の答えの細部で、どれも後続の spec が頼る契約なので、タスクに分ける前に決める。

## 重大な問題（3 件）

🔴 **問題 1: 今の `stop_variable` をキーフレームに使うと「その時刻の値を持ち続ける止め方」になる**
**Concern**: `stop_variable` は印つきのインスタンスを `evaluate_started_entry` の値で止めるので、キーフレームでは `Keyframe(Applied{..})` が持つ値に残り続ける。要件の議論の決め 2 は、この止め方を作らないと決めた。設計は OPEN QUESTION 1 で「今のまま」を仮定している。
**Impact**: 同じウェーブの `window-timed-directives` は `DolaAnimator::stop_variable` を変数の名前で呼ぶ。後でその変数をキーフレームが動かすと（`balloon-window-keyframe` など）、止めた後も値が当たったままになり、重ねる側は当てていないときの値へ戻せない。
**Suggestion**: `stop_variable` で、項目が `keyframe: Some(..)` のときだけ `stop_keyframe` と同じく `Keyframe(Unapplied)` を書く分岐を足す。直接の変化と文書の変化の分岐は変えないので、要件 13.2 は保たれる。README には「キーフレームには `stop_keyframe`・`fade_keyframe` を使う」と書く。
**Traceability**: 10.5, 13.2, 要件の議論で決めたこと 2
**Evidence**: design.md「DirectFacade」の 3 つ目の項目・「設計の議論へ回す仮定」1

🔴 **問題 2: 持つ値から揺らす止め方の印を 0 に決め打ちしている**
**Concern**: 再生が終わった後の値から `fade_keyframe` を呼ぶと、揺らす再生の印が 0 になる（OPEN QUESTION 7）。印は呼び手が選ぶ `u64` で、0 も普通の印として使える。
**Impact**: 0 を印に使う別の呼び手（`window-timed-directives` の直接の変化を含む）の `conclude_tagged(0)` が、関わりの無い揺らしを終える。逆に、元の印で終えようとしても揺らしは終わらない。印の意味が「呼び手が選んだ数」と「dola が決めた 0」の 2 通りになる。
**Suggestion**: `fade_keyframe` に引数 `tag: u64` を足し、呼び手がいつも印を渡す形にする。dola の決め（公開の型の変更は気にせず、コンパイラの検査を優先）に合い、表を足さずに済む。
**Traceability**: 10.3, 10.6
**Evidence**: design.md「KeyframeFacade」の `fade_keyframe` の 3 つ目の項目・「設計の議論へ回す仮定」7

🔴 **問題 3: つながない値の 1 回の途中でも「毎フレーム」と答える**
**Concern**: `next_change` は 1 回の途中なら形や値の種類に関わらず `EveryFrame` を返す（OPEN QUESTION 2）。つながない値は区間の途中で値も当て具合も変わらないので、要件 11.3 の「値か当て具合を変えている」に当たらない。
**Impact**: 後続の `element-keyframe-image`（画像を数秒おきに替える無限の動き）は、1 回の長さの間ずっとフレームを起こし続ける。要件 11 の目的（待つ間の CPU を使わない）が、画像の動きでは満たせない。
**Suggestion**: 点の並びがつながない値だけのとき、次の点の時刻 `loop_start + pause_accumulated + first_reaching(次の点の割合 × duration)` を `At` で返す。`steps()` の形は今の仮定どおり `EveryFrame` のままでよい。足すのは `next_change` の分岐 1 つと、時刻ちょうどで切り替わるテスト 1 本。
**Traceability**: 11.2, 11.3, 4.3
**Evidence**: design.md「KeyframeFacade」の `next_change` の 4 つ目の項目・「設計の議論へ回す仮定」2

## 設計のよい点

1. **今の型と口を壊さない置き場**: 欄を足すのは外で組み立てていない `TimelineEntry` と `DolaRuntime` だけで、構造体の字面で組むテストの型（`StoryboardInstance`・`CompiledStoryboard` ほか）に触らない。`conclude_tagged` の絞り込み `loop_count != -1` は、直接の変化がいつも `loop_count = 1` なので今の呼び手の結果を変えない。
2. **型で拒む頼みと、置き換えだけで済む起床**: 長さ・倍率・回数を `TimeSpan`・`TimeScale`・`NonZeroU32` で受け、拒みの一部をコンパイラに任せる。`next_change` はキーフレームでない再生に `EveryFrame` を返すので、`tick_all` の `has_instances()` を置き換えても直接の変化と文書の再生の起床は変わらない。

## コードと照らして確かめたこと

- `EvaluatedValue` を全部の腕で見る `match` は `facade_direct.rs` の `number` だけ。ほかはテストの `_`・`other` の腕で、dola と wintf の外に使い手は無い。腕を足しても今のテストは書き換えずにコンパイルできる。
- `PartialEq for EvaluatedValue` は最後が `_ => false`。設計は `Keyframe` どうしの腕を足すと書いており、書き忘れの危険を `research.md` 7.5 のテストで押さえている。
- `update_internal` の `rand::rng()` を `self.rng` に替える案: `process_loop_ends` の中で `self.instance_manager.instances_mut()` と `&mut self.rng` を同時に借りる形になる。Rust 2024 のクロージャは欄ごとに借りるので成り立つ。`process_loop_ends` を呼ぶのは `facade.rs` だけで、テストは呼んでいない。
- `rand` 0.10.5 は既定の機能で `SmallRng` と `rand::make_rng` を持つ（`Cargo.toml` を変えない）。
- `has_instances()` → `next_change()`: インスタンスが無ければ `Never`、キーフレームでない再生があれば `EveryFrame` で、今の判定と同じ答えになる。`anim_wake_tests.rs` と `direct_tests.rs` は書き換えずに通る見込み。締め切りの起床は `tick_gate::should_run` の `deadline_due` で画面更新を回すので、dola の刻みも走る。
- `fill-mode` の値は、`apply_plan` と `conclude_internal` が `record_values` で持つ値と購読の凍結値へ書き、次の `diff_and_update` で配信される。終わった後の `Unapplied` も差分に載る。
- 長さ 0 の有限の再生で間を外すと、`process_loops` の「1 回の長さ＋最大の間 = 0」で残りの回が同じ刻みで終わり、`planned_end` は 1 回目の始まりを返す。

## 実装で気をつけること（重大ではない）

- `LoopOffset::Range` はタプルの腕（`Range(LoopOffsetRange { min, max, easing })`）で、`CompiledStoryboard` には `storyboard_name` の欄もある。`TimeScale::first_reaching` は `TimeDelta` を受けて `Option<TimeDelta>` を返すので、`TimeSpan` との行き来が要る。設計の擬似コードと字面が少し違う。
- wintf の新しいテストで `ANIM` が立たないことを確かめるときは、`direct_tests.rs` と同じく `TICK_WAKE_TEST_LOCK` を取る。取らないと、並んで走る別のテストが立てた旗で結果が揺れる。
- `IterationCount::Once` と `Finite(1)` は同じ意味になる。残すなら README に書く。

## 最終判定

- **判定**: GO
- **理由**: 今の口と文書の再生を変えない道筋がコードと照らして成り立ち、要件 1〜15 の全部に部品と確かめ方が付いている。上の 3 件は契約の細部で、どれも分岐 1 つか引数 1 つの直しで済む。
- **次の手順**: 設計の議論（`/kiro-design-discussion dola-keyframe-playback`）で 3 件と OPEN QUESTIONS の残り（3〜6・8）を決め、design.md へ反映してから `/kiro-spec-tasks dola-keyframe-playback` に進む。
