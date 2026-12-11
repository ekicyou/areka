# 設計の検証: element-animation-easing

- 対象: `design.md`（2026-12-11 生成）・`requirements.md`（承認済み）・`research.md`
- 突き合わせたコード: `crates/dola/src/runtime/{facade.rs, conflict_resolver.rs, timeline_manager/mod.rs, subscription_manager/mod.rs, interpolator/mod.rs, instance_manager/mod.rs, types.rs}`・`crates/dola/src/easing.rs`・`crates/dola/src/compile/types.rs`・`crates/wintf/src/ecs/dola/mod.rs`
- 進め方: 非対話（質問なし）。`rules/design-review.md` の 分析 → 重大な問題 → 良い所 → GO/NO-GO。

## 設計の検証の要約

設計は今の実行の機械（区間の評価・値域・割り込みの始末・自然の終わり・購読の差分）を使い回し、直接の変化を「1 区間・1 周・印つきのインスタンス」として流す形で、要件 1〜10 の全項目に部品と口が対応している。コードとの突き合わせで、設計が前提にした事実（`start_internal` の後半が文書に依らないこと・`conflict_resolver` が group_id 単位で `Never` を先に全体で拒むこと・`SubscriptionManager` が購読中の変数だけを覚えること・自然の終わりの値が `value_at(最後の区間, 1.0)` で形を進み具合 1 で評価した値になること・`DolaAnimator` の口がすべて `&mut self` であること）はどれも正しかった。重大な問題は 1 件で、失敗した頼みが状態を変えてしまう道が設計の言う 1 つより多く残る点だけである。

## 確かめた設計の主張

| 主張（design.md） | コードでの確かめ | 結果 |
|---|---|---|
| `start_internal` の後半は文書に依らない | `facade.rs` 99〜189 行: 前半 `compile_and_validate` の後は `compiled` と `lap_length` だけを使う | 正しい |
| `conflict_resolver` は group_id 単位・`Never` は何かを終える前に全体を拒む | `conflict_resolver.rs` 39〜48 行で `Never` を先に走査し、新しい group_id を外して `Err` | 正しい |
| 割り込みで決まる値は `force_update_last_values` で購読中の変数だけに入る | `terminate_instance`・`conclude_internal` が `convert_names_to_ids`（購読中の名前だけ）を通す | 正しい（持つ値の表が要る根拠になる） |
| 自然の終わりの値は形を進み具合 1 で評価した値 | `collect_final_values` が `value_at(last_seg, 1.0)`、`lerp` は t=1 で `to` ちょうど・値域の `fit` も通る | 正しい（`linear()` の最後の点が 1 でないときも 5.3 どおり） |
| 長さ 0 は自然の終わりの道がそのまま通す | `process_loop_ends` が `time >= lap_end` で Conclude、`next_event_time` は `loop_count != -1` の `lap_end` を拾う | 正しい |
| serde の `try_from`／`into` と `untagged` の `EasingRepr` で読み手の誤りの文が残る | `Css(String)` は文字列なら必ず当たり、`TryFrom` は `untagged` の外で走るので、誤りの文（位置と種類）が serde の `custom` の文として残る | 正しい（`Css` に `CssEasing` を直に持たせると `untagged` が誤りを飲むので、設計の `String` の選びが要） |
| `#[path = "facade_direct.rs"] mod direct;` で非公開の欄に触れる | 子のモジュールは親の非公開の項目に触れる。今の `#[path = "facade_tests.rs"] mod tests;` と同じ置き方 | 正しい |
| `EasingFunction`・`RuntimeError` の網羅の `match` が外に無い | dola の外（wintf・areka）に `EasingFunction`／`RuntimeError::` の `match` は無い。dola の中は `apply_easing`・`validate_easing_numbers` の 2 か所 | 正しい（設計の Modified Files に両方ある） |
| 1,000 行の内 | 今: `facade.rs` 560・`conflict_resolver.rs` 149・`timeline_manager/mod.rs` 333・`subscription_manager/mod.rs` 140・`types.rs` 175・wintf `dola/mod.rs` 565 | 見込みはどれも 700 行以下で余裕がある |
| `tick_wake::mark(ANIM)`・`TICK_WAKE_TEST_LOCK` が在る | wintf の `tick_dola_animators` と `anim_wake_tests.rs` が使っている | 正しい |

## 重大な問題

🔴 **重大な問題 1**: 出発点が決まらない誤りが、前の変化を終えた後に出る道が 2 つある（設計は 1 つと書いている）

- **懸念**: `start_direct` の前検査は、出発点を省いた変数について「持つ値の表に値を持つか、生きた項目を持つ」だけを見る。ところが割り込みの始末で値を書かない項目が 2 種類ある。(a) まだ始まっていない `Conclude` の文書の変化（`collect_current_segment_final_values` が始まっていない区間を飛ばす。設計の Risks に書いてある）、(b) 新しい始まりの時刻にまだ始まっていない直接の変化（ConflictResolution の「値を書かずに除く」）。(b) も、値を一度も持たない変数では前検査を通り、前の変化を切った後に `NoStartValue` を返す。設計の「始末を始めた後に拒むのは 1 つだけ」は (b) を数えていない。
- **影響**: 「失敗した頼みは何も変えない」（Error Strategy）が例外つきになり、使い手（`window-timed-directives`）は誤りを受けても前の動きが消えているかもしれない状態を扱う羽目になる。前検査と始末が同じ判定を別々に書く形なので、方針が増えたときにも食い違いが増える。
- **推奨**: `conflict_resolver` に、何も変えずに「どの group_id がどう終わり、各変数にどの値が書かれるか」を出す見積もりの関数を置き、`start_direct` はそれで `Never`（4.14）と出発点（4.5）の両方を検査してから、同じ見積もりを適用する。見積もりで値の出ない変数は始末の前に `NoStartValue` で拒めるので、Risks の 1 項目目と DirectApi の Postconditions の例外が消える。軽い代わりの案は前検査を「値を書く項目（始まった直接の変化・`Cancel`／`Trim`／`Compress` の文書の変化・始まった `Conclude` の文書の変化）を持つ」に正すこと。どちらでも `detect_overlaps` と同じ数え方を 1 か所にまとめる。
- **追跡**: 要件 4.5・4.6・4.7・4.14・10.3
- **根拠**: design.md「System Flows / 直接の変化を始める」の注記・「DirectApi / Service Interface」の `start_direct` の Postconditions・「ConflictResolution」の直接の変化の項・「Error Strategy」・「Open Questions / Risks」の Risks 1 項目目

## 重大でない指摘（議論で触れてよい）

- **刻みの評価を 1 回にまとめる**: `update_internal` で「項目を持つ全部の変数を評価して持つ値の表へ書く」と「購読中の変数の差分（`diff_and_update` が中で `evaluate` を呼ぶ）」を別々に回すと、購読中の変数を 1 刻みで 2 度評価する。1 回目の結果を `diff_and_update` へ渡す形を設計の Implementation Notes に書いておくと、3.6（今の購読の振る舞い）と性能の両方が読みやすい。
- **未来の始まりの時刻**: 呼んだ時点で前の変化を切るので、始まりの時刻までは最後に出した値で止まり、始まりで評価し直した値へ跳ぶことがある（設計の Risks にある）。要件どおりで、使い手は普通「今」で始めるので重大ではない。README の「時刻と出発点の決まり」に一行書くと親切。

## 良い所

- **今の機械の使い回しで、文書の変化の振る舞いを守る形になっている**: 直接の変化を印つきのインスタンス 1 つとして流し、違いを「直接の変化どうしの割り込みは変数単位」「始まる前の項目は値を出さない」の 2 点に絞った。時刻の正確さ（遅れた刻み・長さ 0・終わりの値）は今の `evaluate_segments`・`process_loop_ends` がそのまま担い、新しい補間の式を作らない。steering の「値を時間で変える仕組みは dola が持つ」と依存の向き（`css_easing` → `easing` → `runtime` → wintf）にも合う。
- **CSS の形を型で閉じた**: `CssEasing` の欄を非公開にして作る道を読み手 1 つにし、不正な形を型の外に出さない。serde は `Css(String)` を `TryFrom` で読み手に通すので、台本と文書が同じ読み方・同じ誤りの判定を使い、誤りの位置と種類も文書の読み込みの文に残る。

## 最終の判定

- **判定: GO**
- **理由**: 既存の構造との食い違いや要件の抜けは無く、実装の道は明確である。重大な問題 1 は、検査を 1 か所の見積もりにまとめれば設計の範囲で直せる局所の問題で、形の全体を変えない。
- **次の手順**:
  1. 設計の議論（`/kiro-design-discussion element-animation-easing`）で、重大な問題 1 の直し方（見積もりの関数か、前検査を正すか）と、設計の Open Questions 1〜10 を決める。
  2. 決めを design.md に反映した後、`/kiro-spec-tasks element-animation-easing` でタスクを作る。
