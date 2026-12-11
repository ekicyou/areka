# ギャップ分析: element-animation-easing

- 日付: 2026-12-11。基にしたコミット: `7c2fc4723`（作業場の先頭）。
- 読んだ物: `requirements.md`・`brief.md`・`spec.json`・steering（`product.md`・`tech.md`・`structure.md`）・下書きの控え（`provisional-design.md`・`provisional-design-validation.md`・`doc/ideas/novel-redesign-2026-11-20/07-timed-values.md`）。
- コード: `crates/dola/src/{easing.rs, lib.rs, runtime/{facade.rs, instance_state.rs, types.rs, conflict_resolver.rs, interpolator/mod.rs, timeline_manager/mod.rs, subscription_manager/mod.rs, instance_manager/mod.rs}, compile/types.rs, validate/rules.rs}`・`crates/wintf/src/ecs/{dola/mod.rs, dola/anim_wake_tests.rs, world/tick_wake.rs, graphics/core.rs}`・`crates/areka-runtime/src/frame.rs`（`frame_system` の形だけ）・`interpolation` 0.3.0 の `src/ease.rs`（cargo の取り置き）。
- 外の仕様: W3C CSS Easing Functions Level 1（勧告候補の草案・2023-02-13）・Level 2（初めての作業草案・2024-08-29）。名前つきの形の見本は easings.net の式。
- コードは読んだだけで、ビルドもテストも走らせていない。数値は python で式をそのまま計算した。

---

## 1. 分析の要約

- **形の計算の置き場はもう在る。** `apply_easing`（`interpolator/mod.rs:131`）が全部の形の入口で、文書の変化・ループの待ち（`loop_controller`）の両方がここを通る。CSS の 3 つの形（`cubic-bezier`・`steps`・`linear()`）と名前の 5 語はここへ腕を足せば流れる。ただし `apply_easing` は `pub(super)` で、crate の外から直接は呼べない（Req 3.2 は口が足りない）。読み手（文字列 → 形）と書き戻しは 0 件で、新しく作る。
- **直接の変化を走らせる機械はもう在る。** 1 変数 1 区間の `CompiledStoryboard` を手で組めば、区間の評価（長さ 0 を含む）・値域へ収める・割り込みの始末・自然の終わり・購読の差分は今の仕組みがそのまま扱う。足りないのは、`start_internal` を「文書から引く前半」と「コンパイル済みを走らせる後半」に割ること、印の欄、印で終える・変数の名前で止める・値を読む口である。
- **一番の穴は「変数の値を名前で覚える場所」が無いこと。** dola が覚えている値は購読中の変数の `last_values`（id で引く）だけで、購読していない変数は値を持たない。出発点を省いた始め（Req 4.4・4.5）・印で終えた後の値（Req 6.3）・値を読む口（Req 7.4・7.5）は、購読の有無で振る舞いが変わってしまう。
- **dola の 31 語のうち 9 語（Back・Elastic・Bounce の In・Out・InOut）は easings.net の曲線と違う。** Back の行き過ぎは dola が約 38%、easings.net が約 10%。名前で受けると「見本集の値がそのまま使える」（brief の Desired Outcome）に反する。残りの 22 語（Linear・Quadratic〜Exponential・Sine・Circular）は式が一致する。
- **要件の見本の値は全部正しかった。** ただし要件の中に食い違いが 3 つ在る（終わりの値の正確さと `linear()`・非数の扱いと今あるテスト・割り込みの単位）。6 章に挙げる。

---

## 2. 今の作り（確かめた事実）

### 2.1 形

- `EasingFunction`（`easing.rs:7`）は `#[serde(untagged)]` で、`Named(EasingName)`（snake_case の文字列）か `Parametric(ParametricEasing)`（`"type"` の欄で分ける表）。どちらの enum にも `#[non_exhaustive]` は無い。
- `EasingName` は 31 語。`ParametricEasing` は `QuadraticBezier{x0,x1,x2}`・`CubicBezier{x0,x1,x2,x3}` で、4 つの値を t で評価する 1 次元のベジェ（`interpolation::cub_bez`）。CSS の `cubic-bezier` ではない（要件の語の説明どおり）。`CubicBezier` は t=1 で `x3` を返すので、`x3≠1` なら終わりの値へ着かない。
- `apply_easing(t, Option<&EasingFunction>)`（`interpolator/mod.rs:131`・`pub(super)`）。`None` は等速。名前の式のうち SineIn・SineOut・Elastic の 3 語は外のクレートの `PI_2`（2π）の誤りを避けて自前の式（同 147〜148・`elastic_in`）。
- 進み具合は `interpolate_with_pool` が `clamp(0,1)` してから渡す。**非数は素通り**し、Float は非数、Integer は 0 になる。この振る舞いはテストで固定されている（`interpolator/tests.rs:366` `nan_progress_propagates_nan_for_float`・`:377`）。
- 使い手: 区間の補間（`interpolator`）と、ループの待ちの長さ（`loop_controller/mod.rs:54`、出力を `[0,1]` に収めて使う）。`easing` を持つ欄は `TransitionDef.easing` と `LoopOffsetRange.easing` の 2 つ。

### 2.2 走らせる仕組み

- 公開の口は `DolaRuntime`（`facade.rs`）の `load_document`・`start(name, start_time)`・`pause`・`resume`・`conclude`・`cancel`・`finish`・`subscribe`・`unsubscribe`・`tick`・`last_result`・`has_instances`。始められるのは文書に名前で載ったストーリーボードだけ。
- `start_internal`（`facade.rs:99`）は、106 行で文書から引いてコンパイルし、108 行から後ろはコンパイル済みの値（`CompiledStoryboard`）とインスタンスだけを使う。後半を関数に割り出せば、手で組んだ `CompiledStoryboard` を流せる。
- 1 区間は `CompiledSegment{start_time, end_time, from_value, to_value, easing}`（`compile/types.rs:59`）。区間の時刻は storyboard の頭からの `TimeDelta`。値は区間と時刻だけで決まる（`timeline_manager/mod.rs` の `evaluate_segments`）。長さ 0 の区間は終わりの値を出す。値域（`min_value`・`max_value`）へ収める働きが在る（同 `value_at`）。
- 自然の終わり: `lap_length` が 0 でも 1 回きりのインスタンスは許され（無限ループだけ拒む）、`process_loop_ends` が `time >= lap_end` で Conclude する。Req 5.4（長さ 0 は次の刻みで終える）はこの道で通る。
- 割り込み: `conflict_resolver.rs` は「新しいインスタンスが触る変数のどれかに生きた項目を持つ古いインスタンス」を **group_id 単位で** 終える。方針ごとに残す値が違う: Cancel・Trim＝新しい始まりの時刻の値、Conclude＝今の区間の終わりの値、Compress＝全体の終わりの値、Never＝新しい側を `RuntimeError::Conflict` で拒む。時刻の重なりは見ない。
- Conclude（`conclude_internal`）は終わりの値を `last_values` へ入れるだけで、外へ出るのは次の `tick` の差分。値は `value_at(最後の区間, 1.0)`＝形を 1.0 で評価した値（形が 1.0 で 1 を返さないと、終わりの値にならない）。
- `cancel` は項目を消すだけで、値は最後の `tick` の値のまま残る（渡した時刻での値で止める口は無い）。`evaluate_all_for_group(gid, 時刻)` は在る（Cancel・Trim の始末で使う）。
- インスタンス（`StoryboardInstance`・`instance_manager/mod.rs:26`）に「誰が始めたか」の欄は無い。`instance_state.rs` は状態の enum（`InstanceState`）だけで、印の欄を置く場所ではない。
- 時刻は `TimePoint`（100ns の刻み）。07-timed-values.md の「f64 の秒」は古い（`dola-interrupt-ticks` の後）。

### 2.3 値の覚え方

- `SubscriptionManager`（`subscription_manager/mod.rs`）の `last_values` は **購読中の変数だけ** を id で持つ。`tick` の評価も購読中の変数だけを回す（`diff_and_update`）。`convert_names_to_ids`・`force_update_last_values` も購読していない名前を捨てる。
- 外から値を読む口は無い（差分の `UpdateResult.changes` だけ）。
- 文書の変数の `initial` は、評価されるまで `last_values` に入らない。

### 2.4 wintf

- `DolaAnimator`（`wintf/src/ecs/dola/mod.rs:75`）は `DolaRuntime` を包む Component。口は `new`・`with_runtime`・`tick`・`last_result(&mut self)`・`runtime(&mut self) -> &DolaRuntime` だけで、**包んだ後に始める・止める口が無い**（`&DolaRuntime` しか返さない）。`unsafe impl Send/Sync` の根拠は「中身に触る口はすべて `&mut self`」（同 86〜100 行の SAFETY）。足す口も `&mut self` にすれば根拠は崩れない。
- `tick_dola_animators(Query<&mut DolaAnimator>, Res<FrameTime>)` は bevy の係。どのスケジュールにも載っていない（`crates/` の使い手は `wintf/src/ecs/mod.rs:19` の再公開とテストだけ）。注釈は「Update スケジュール先頭に配置」（Req 8.8 で直す対象）。
- 起床の旗: 係の中で、`has_instances()` か、結果に変化・発火が在れば `tick_wake::mark(ANIM)`。Req 8.3・8.4 の振る舞いは **もう在る**（ただし最後の変化を出した刻みでも 1 回立つ）。`tick_wake::mark` はプロセス共有の原子的な OR で、どこからでも呼べる。
- areka の毎フレームの相 `frame_system`（`areka-runtime/src/frame.rs:176`）は `&mut World` を受ける 1 つの係。Req 8.5 の「フレームの処理の途中から呼べる刻み」は、`&mut World` を受ける関数にすれば、ここからそのまま呼べる。
- `FrameTime(pub dola::TimePoint)`（`wintf/src/ecs/graphics/core.rs:362`）。

### 2.5 文書と検証

- `validate/rules.rs:114` の `validate_easing_numbers` は `match easing` で全部の腕を列挙している（腕を足すと直す所）。ベジェの値は有限かつ `|x| ≤ 1e3`（`BEZIER_POINT_LIMIT`）に限る。
- serde の往復は `tests/general/core_types_test/easing_transition.rs` が 31 語と 2 つのベジェで固定している。TOML は `toml` の機能で同じ serde を通る。

### 2.6 依存

- `dola` の依存は `serde`・`thiserror`・`interpolation 0.3.0`・`rand`（＋Windows だけ `windows-core`）。CSS の式と読み手は自前の純粋な関数で書け、依存は足さずに済む（Req 10.1）。新しいコードは OS に依らない（Req 10.2）。全体テストの段 `dola non-windows check`（`tech.md`）が Windows でない target のコンパイルを見張るので、新しい式・読み手・口もそこで確かめられる。
- dola は crates.io へ出すクレート（`tech.md`「crates.io への公開」）で、版はワークスペースの版に揃う。公開の型の足しは外の利用者に届く（9.1 の決め 15）。

---

## 3. 要件と今の作りの対応

タグ: **Missing**（無い）・**Partial**（一部在る）・**Exists**（在る）・**Constraint**（今の作りが縛る）・**Unknown**（調べか決めが要る）。

| 要件 | 今の資産 | タグ | 足りない所 |
| ---- | -------- | ---- | ---------- |
| 1.1〜1.2 名前の 5 語 | `EasingName::Linear` だけ | Missing | `ease`・`ease-in`・`ease-out`・`ease-in-out` は `cubic-bezier` の定数として足す |
| 1.3〜1.5 `cubic-bezier` | 1 次元のベジェ（別物） | Missing | x から t を解く式（ニュートン法＋二分法など）。y の行き過ぎは今の流儀（出力を収めない）と合う |
| 1.6〜1.7 `steps`・`step-*` | 無し | Missing | 6 つの位置の語と CSS の算法（4 章） |
| 1.8 `linear()` | 無し | Missing | 点の列の作り方と評価（4 章）。点の範囲外は外挿 |
| 1.9 0 と 1 で正確 | 等速は正確 | Partial | `cubic-bezier` は端を式の外で返す必要 |
| 1.10 範囲外・非数 | `clamp` は在る・非数は素通り | Constraint | 非数を 0 にすると今のテスト（2.1）と食い違う（6 章の 2） |
| 2.1〜2.12 読み手 | 無し | Missing | 文字列 → 形と、位置つきの誤りの型。どの公開の型で返すか |
| 3.1 書き戻し | 無し | Missing | CSS の直列化の規則に合わせるか（4.5） |
| 3.2 直接の評価 | `apply_easing` は `pub(super)` | Partial | 公開の入口（関数か `EasingFunction` のメソッド） |
| 3.3〜3.4・3.6 今の形と口を保つ | 在る | Constraint | 腕を足すときに今の 31 語・2 つのベジェ・serde の形を変えない |
| 3.5 文書で CSS の形 | 無し | Unknown | 文書での書き方（表か文字列か）と検証の決まり（5 章の決め 2・3） |
| 4.1〜4.3・4.9・4.13 直接の変化を始める | 後半の機械は在る（2.2） | Partial | 口・1 区間の `CompiledStoryboard` を組む関数・`start_internal` の割り出し |
| 4.4〜4.5 出発点を省く | 購読中だけ `last_values` | Missing | 名前で値を覚える場所（決め 6） |
| 4.6〜4.7 割り込み | `conflict_resolver` | Constraint | group_id 単位で終える。複数の変数の組の片方だけへの割り込み（決め 7）と Never（決め 8） |
| 4.10〜4.11 誤りの検査 | 無し | Missing | 新しい誤りの種類（`RuntimeError` に足すか別の型か） |
| 4.12・6.1〜6.4 印 | 無し | Missing | `StoryboardInstance` に欄・印で選んで Conclude する口 |
| 5.1〜5.2・5.5・5.7〜5.9 時刻と値 | 在る | Exists | 区間の評価・遅れた刻み・同じ時刻の 2 度目の差分 0・購読の差分 |
| 5.3・6.1 終わりの値が正確 | Conclude は形を 1.0 で評価 | Constraint | 形が 1.0 で 1 を返さないと終わりの値にならない（6 章の 1） |
| 5.4 長さ 0 | 1 回きりの lap 0 は許される | Exists | 始まりの時刻が刻みより未来のときの扱いは Unknown（決め 16） |
| 5.6 値域 | `TimelineEntry` の min・max | Exists | — |
| 7.1〜7.3 名前で止める | `cancel(group_id)`・`evaluate_all_for_group` | Partial | 名前 → group_id の引き・渡した時刻の値で止める・止める単位（決め 7） |
| 7.4〜7.5 値を読む | 無し | Missing | 決め 6 と同じ |
| 8.1 wintf の口 | `runtime()` は `&` だけ | Missing | `&mut self` の委譲の口 |
| 8.2 頼みで旗 | 無し | Missing | 口の中で `tick_wake::mark(ANIM)` |
| 8.3〜8.4 刻みの旗 | 在る | Exists | — |
| 8.5〜8.6 途中から刻む | 係だけ | Missing | `&mut World` を受ける関数。係はそれを呼ぶだけにできる |
| 8.7 誤りを返す | — | Missing | 委譲の口が `Result` をそのまま返す |
| 8.8 注釈 | 「先頭に配置」 | Missing | 文の直し |
| 9.1〜9.4 テスト | 時刻を注入するテストの土台は在る（`time::testing::at_ms`） | Partial | 新しいテスト一式 |
| 9.5 README | 65 行・形の節は 1 行 | Missing | CSS の形・1 次元のベジェとの違い・4 つの口・時刻の決まり |
| 10.1〜10.3 依存・環境・誤り | 依存は足りる | Exists | — |

---

## 4. CSS Easing Functions の確かめ（W3C の本文）

### 4.1 見本の値（要件 9.2）

python で式どおりに計算した（`cubic-bezier` は二分法 200 回）。

| 見本 | 要件の値 | 計算した値 | 判定 |
| ---- | -------- | ---------- | ---- |
| `ease` の 0.5 | 約 0.8024 | 0.802403 | 正しい |
| `steps(4, end)` の 0.3 | 0.25 | floor(1.2)=1 → 1/4=0.25 | 正しい |
| `steps(4, start)` の 0.3 | 0.5 | 1+1=2 → 2/4=0.5 | 正しい |
| `linear(0, 0.25 75%, 1)` の 0.375 | 0.125 | 点 (0,0)・(0.75,0.25)・(1,1) の第 1 区間の中ほど＝0.125 | 正しい |
| `cubic-bezier(0.34,1.56,0.64,1)` の途中で 1 超え | 1 超え | 0.5 で 1.0874・最大 約 1.0978 | 正しい |

参考（テストに使える値）: `ease` 0.25→0.408511・0.75→0.960459／`ease-in` 0.5→0.315357／`ease-out` 0.5→0.684643／`ease-in-out` 0.25→0.129162・0.5→0.5・0.75→0.870838。

### 4.2 名前の語と `step-*`

- `ease`＝`cubic-bezier(0.25, 0.1, 0.25, 1)`・`ease-in`＝`(0.42, 0, 1, 1)`・`ease-out`＝`(0, 0, 0.58, 1)`・`ease-in-out`＝`(0.42, 0, 0.58, 1)`。要件 1.2 と一致。
- `step-start` は `steps(1, start)`、`step-end` は `steps(1, end)` に算出される。要件 1.7 と一致。

### 4.3 `cubic-bezier`

- x1・x2 は [0,1] の内でなければ定義が不正（要件 2.5 と一致）。y に制限は無い（要件 1.5 と一致）。
- 進み具合が [0,1] の外のときの外挿（端の接線を延ばす）も定めているが、dola は進み具合を [0,1] に収めてから評価する（要件 1.10）ので使わない。

### 4.4 `steps`

- 書き方は `steps(<integer>, <step-position>?)`。位置は `jump-start`・`jump-end`・`jump-none`・`jump-both`・`start`・`end`。省いたら `end`（要件 1.6 と一致）。
- 段の数は 0 より大きい正の整数。`jump-none` のときは 1 より大きい（＝2 以上。要件 2.6 と一致）。`<integer>` なので `2.0` は整数の字句でなく不正。
- 算法: 今の段＝floor(進み具合 × 段の数)。`jump-start`・`jump-both` は 1 足す。「前の相の旗」が立っていて積が整数なら 1 引く。進み具合 ≥0 で段 <0 なら 0、進み具合 ≤1 で段 > 跳びの数なら跳びの数へ。跳びの数は `jump-start`・`jump-end` で段の数、`jump-none` で段の数−1、`jump-both` で段の数+1。出力＝段 ÷ 跳びの数。
- 「前の相の旗」は CSS のアニメーションの「始まる前の相」のための入力で、dola には相が無い。旗は常に下ろした扱いになる。その帰結として、`jump-start`・`jump-both` は進み具合 0 で 0 でない値（`steps(4, jump-start)` なら 0.25）を出す。要件 1.9 は 0 で 0 を求める形から `steps` を外しているので食い違いは無いが、説明書に書く値。
- 全部の位置で進み具合 1 の出力は 1（上の端の収めのため）。

### 4.5 `linear()`（Level 2 だけ）

- Level 1 は `linear` のキーワードだけを定める。`linear()` は Level 2 の追加（Level 2 の変更の欄は「`linear()` を足した」だけ）。
- 書き方: `linear([<linear-stop-list>])`。1 点は `<number> && <percentage>{1,2}?`（数と、百分率 0〜2 個・順はどちらが先でもよい）。要件 2.3 と一致。
- 点が 2 つ未満なら失敗（`linear()` も `linear(0.5)` も不正）。本文の上で不正になるのはこれと字句の誤りだけで、**百分率の範囲（負・100% 超）に制限は無い**。出力の数にも制限は無い。
- 点の列の作り方: 百分率を持つ点の入力は「その百分率と、それまでの最大の入力の大きい方」（前より小さい位置の補正）。百分率 2 つの点は同じ出力の点 2 つになる。百分率の無い最初の点は 0、最後の点は「1 とそれまでの最大の入力の大きい方」。間の入力の無い点は、前後の入力を持つ点の間を均等に割り付ける。
- 評価: 入力が進み具合以下の最後の点を A（無ければ最初の点）、A が最後の点なら 1 つ前へずらし、その次を B とする。A と B の入力が同じなら B の出力（段差）。ほかは A と B の直線の補間。**点の範囲の外は近い 2 点の直線を延ばす（外挿）。** 例: `linear(0 20%, 1 80%)` の 0.1 は −1/6。要件 1.8 はこの外挿を挙げていない。

### 4.6 書き戻し（直列化）の規則

- キーワード（`linear`・`ease` など）はそのまま書く。
- `steps(n, end)` と `steps(n, jump-end)` は `steps(n)` と書く。ほかの位置は書く。`start` と `jump-start`、`end` と `jump-end` は直列化のために区別して持つ。
- `linear()` は百分率を全部書く（`linear(0, 0.25, 1)` → `linear(0 0%, 0.25 50%, 1 100%)`）。
- 要件 3.1 は「読み直すと同じ評価の値」だけを求めるので、これに合わせるかは設計の決め（決め 12）。

### 4.7 字句

- 英字の大小を区別しないのは、イージングの本文ではなく CSS の一般の決まり（CSS Values and Units・CSS Syntax: キーワードと関数の名前は ASCII の大小を区別しない）。要件 2.2 の書き方は正しい。数の字句は符号・小数点・`e` の指数を含む（要件 2.3 と一致）。

---

## 5. dola の 31 語と easings.net の式の比べ

`interpolation` 0.3.0 の `src/ease.rs` と dola の自前の式（Sine In・Out・Elastic）を、easings.net の式と 0〜1 の 1001 点で比べた。

| 語 | dola の系統 | easings.net との最大の差 | 曲線の違い |
| -- | ----------- | ------------------------ | ---------- |
| Quadratic・Cubic・Quartic・Quintic（各 3） | AHEasing | 0（式が一致） | 無し |
| Sine（3）・Circular（3）・Exponential（3） | AHEasing／dola の自前 | 0（式が一致） | 無し |
| BackIn | `p³ − p·sin(pπ)` | 0.328（x=0.633） | 下への行き過ぎが dola −0.379、easings.net −0.100 |
| BackOut | 同上を反転 | 0.328（x=0.367） | 上への行き過ぎが dola 1.379、easings.net 1.100 |
| BackInOut | 同上 | 0.099 | 行き過ぎ dola ±0.189、easings.net ±0.100 |
| ElasticIn・ElasticOut | `sin(13π/2·t)·2^(10(t−1))` | 0.025 | 振れの位相が少し違う |
| ElasticInOut | 同上 | 0.157（x=0.45） | 振れの幅と位相が違う |
| BounceOut（In・InOut も） | AHEasing の 2 次式 | 0.050（x=0.545） | 跳ねの高さが違う（dola 0.70、easings.net 0.75） |

- 一致: Linear を入れて 22 語。違う: Back・Elastic・Bounce の 9 語。
- easings.net の Back は Penner の定数 1.70158（行き過ぎ 10%）で、CSS の近似 `cubic-bezier(0.34, 1.56, 0.64, 1)`（要件 9.2 の見本）もこの曲線の近似である。
- 要件 3.3 は今の 31 語の値を変えないことを求めるので、easings.net の曲線で受けるなら、名前の表を別に作る（今の `EasingName` を書き換えない）ことになる。
- 見本集の名前は camelCase（`easeOutCubic`）、dola の文書の名前は snake_case（`cubic_out`）。語の並びも逆（ease＋向き＋種類 と 種類＋向き）。名前で受けるなら、どちらの綴りを受けるかも決める。

---

## 6. 要件の文面で見つけた食い違い・抜け

事実の誤り（間違った値）は見つからなかった。4.1 の見本の値・4.2〜4.4 の定義は全部 W3C の本文と一致する。下は要件どうし・要件と今のコードの食い違いと、抜けである。

1. **終わりの値の正確さ（5.3・6.1）と `linear()`（1.8）**: `linear(0, 0.5)` は CSS では進み具合 1 で 0.5 を返す（最後の点の出力が 1 でない形は CSS で正しい）。今の dola の Conclude は「形を 1.0 で評価した値」を出すので、5.3「終わりの値を正確に出す」と、1.8「CSS の定義どおり」が両立しない。今の `ParametricEasing::CubicBezier` も `x3≠1` で同じことが起きる。
2. **非数の扱い（1.10）と今のテスト**: 1.10 は「非数は 0 として評価」。今の補間は非数を素通しし、それを `interpolator/tests.rs:366`（Float は非数を返す）が固定している。共通の道で 0 にすると、3.3・3.6（今の振る舞いを変えない）と食い違う。新しい公開の評価の入口だけで 0 にするなら食い違わない。
3. **割り込みの単位（4.2・4.6）**: 4.6 は「前の直接の変化を途中の値で止め」るが、前の変化が x と y を一緒に動かしていて新しい変化が x だけのとき、今の割り込みの仕組みは group_id 単位なので y も止まる。要件は y がどうなるかを書いていない（7.1 の〔仮定〕と同じ根の問い）。
4. **`linear()` の外挿（1.8）**: 1.8 の括弧の中の列挙に、点の範囲の外の外挿（4.5）と、最後の点の入力の既定（1 とそれまでの最大の大きい方）が無い。「定義どおり」で包まれてはいるが、テスト（9.3）の種類の列挙からも漏れる。
5. **`linear()` の不正な形（2.7）**: 「点が 2 つ未満など」の「など」に当たるものは、本文の上では字句の誤り（2.4 が受け持つ）しか無い。百分率の範囲に制限は無い。`linear()`（空）は字句としては通り、点が 0 個で不正になる。
6. **長さ 0 と未来の始まり（5.4）**: 「次に刻んだときに終わりの値」は、始まりの時刻が刻みより未来（始まり > 刻み ≥ 終わり）でも次の刻みで終えるのか、始まりの時刻が来てから終えるのかを書いていない。今の仕組みは後者（`lap_end` は始まりの時刻）。
7. **brief の置き場の誤り**: brief の「触るファイル」の `runtime/instance_state.rs` は状態の enum だけを持つファイルで、印の欄の置き場は `StoryboardInstance`（`runtime/instance_manager/mod.rs`）が自然。触るファイルの列が 1 本増える（同じウェーブのほかの spec とは重ならない）。
8. **brief の Desired Outcome との関係**: 「Web の見本集…で作った値がそのまま使える」は CSS の書き方では成り立つが、名前の語（決め 1）で dola の 31 語の曲線を使うと Back・Elastic・Bounce で成り立たない（5 章）。

---

## 7. 実装の道の案

### 7.1 形の型（CSS の 3 つの形）をどこに持つか

**案 A: `ParametricEasing` に腕を足す**（例: `CssCubicBezier{x1,y1,x2,y2}`・`Steps{count, position}`・`LinearPoints{points}`）
- 文書では `{"type": "css_cubic_bezier", …}` の表で書ける。serde の今の形（`"type"` で分ける）に乗る。`validate_easing_numbers` と `apply_parametric_easing` の腕を足すだけ。
- 欄が公開なので、不正な値（x1=5・段 0・点 1 つ・非数）を型で防げない。読み手を通らない道（文書・コードで直に作る）は検証と、評価の中の守り（異常終了しない）で受ける。
- 名前の 4 語（`ease` など）は `EasingName` に足すか、`CssCubicBezier` の定数にするか、を別に決める。
- 利点: 今の流儀に一番近い。欠点: 文書に CSS の文字列をそのまま書けない（3.5 の「CSS の形」を表で書くことになる）。

**案 B: `EasingFunction` に 3 つ目の腕 `Css(CssEasing)` を足し、serde では CSS の文字列で読み書きする**
- 文書に `"easing": "cubic-bezier(0.2,0,0,1)"` と書ける。untagged なので、文字列はまず `EasingName`（snake_case）を試し、外れたら読み手で読む。`linear` は両方に当たるが値は同じ。`ease-in` と `ease_in` は綴りが違うので衝突しない。
- 読み手と書き戻しを serde がそのまま使うので、3.1 と 3.5 が同じ道になる。`CssEasing` の欄を非公開にして、作れるのは読み手と検証つきの作り手だけにすれば、不正な形が型の外に出ない。
- 欠点: untagged の誤りの文は「どの腕にも合わない」になり、読み手の位置つきの誤りが文書の読み込みの誤りに出にくい（serde の `deserialize_with` で包めば出せる見込み・Research Needed）。

**案 C: 形の型は dola の別の型（`CssEasing`）で持ち、`EasingFunction` には足さない**
- 評価の口・読み手・書き戻しは `CssEasing` だけで閉じる。直接の変化の口は `EasingFunction` か `CssEasing` のどちらかを受ける。
- 文書の形（3.5）は取らない形になる（OPEN QUESTION 3 を「文書では使わない」で閉じる場合だけ成り立つ）。区間（`CompiledSegment.easing`）が `EasingFunction` なので、直接の変化に CSS の形を流すには結局どこかで `EasingFunction` へ入れる必要があり、二重の持ち方になる。

### 7.2 直接の変化の口

**案 A: 今の仕組みを使い回す（1 区間の `CompiledStoryboard`）**
- `start_internal` を前半（文書から引いてコンパイル）と後半（コンパイル済みを走らせる）に割る。口は 1 変数 1 区間の `CompiledVariableTimeline`（`Float`・値域つき）を組み、後半へ渡す。方針は直接の変化用に固定（Cancel か Trim。どちらも新しい始まりの時刻の値で止まる）。
- 長さ 0・自然の終わり・値域・割り込みの始末・購読の差分・`has_instances` は今のまま効く。
- 欠点: 割り込みが group_id 単位（6 章の 3）。出発点を決めるには、割り込みの始末の **後** の値が要る（文書の変化が Conclude で終わったら、その終わりの値が出発点。4.7）。値を名前で覚える場所（7.3）が先に要る。

**案 B: 直接の変化を別の表で持つ（インスタンスを使わない）**
- 変数ごとに「今走っている直接の変化」を 1 つ持つ表を facade に足し、評価・割り込み・終わりを自前で書く。変数単位の割り込みが素直に書ける。
- 欠点: 評価の順（文書の変化と直接の変化のどちらが勝つか）・差分・自然の終わり・`has_instances`・値域を二重に書くことになり、4.6・4.7 の文書の変化との割り込みを 2 つの仕組みの間でつなぐ必要が在る。今の仕組みとずれる危うさが大きい。

**案 C（混ぜる）: 案 A を基に、割り込みの始末だけ変数単位にする**
- 直接の変化どうしの割り込みでは、前の変化の項目のうち重なる変数の項目だけを途中の値で切り、残りの変数は走らせ続ける（インスタンスは項目が 0 になったら終える）。文書の変化に対しては今の方針どおり group_id 単位。
- `conflict_resolver` に「項目単位で切る」道を足すことになり、`TimelineManager` に「group_id と変数の名前で項目を消す」口が要る。決め 7 の答え次第で要るかが決まる。

### 7.3 値を名前で覚える場所

- **案 A: 名前で引く表を facade に足す**。直接の変化が触った変数（と購読中の変数）について、刻み・止める・印で終える・割り込みの始末のたびに名前で値を書く。購読していない変数の値も覚える。刻みで購読していない変数も評価する手間が増える（直接の変化が触った変数だけに限れば小さい）。表は変数の名前ごとに 1 行で、上書きで使い回す。
- **案 B: 直接の変化が触る変数を自動で購読する**。今の `last_values` がそのまま使える。ただし呼び手が購読していない変数の差分が `UpdateResult.changes` に出るようになり、購読の意味が変わる（呼び手は `subscribe` で id を引けば読める）。
- **案 C: 購読を前提にする**。購読していない変数は出発点を省けない・値を読めない、とする。要件 4.4・7.4 の文を「購読中の変数について」に改める必要が在る。
- どの案でも、文書の変数の `initial` を「持っている値」に数えるかを決める（今は数えない）。

### 7.4 wintf の刻む関数

- `pub fn tick_dola_animators_in(world: &mut World)`（仮）を足し、今の係はそれを呼ぶだけにする（または係を残して同じ中身の関数を共有する）。`frame_system` は `&mut World` を受けるのでそのまま呼べる。
- 委譲の口（始める・印で終える・止める・値を読む・購読）は全部 `&mut self`。始める・印で終える・止めるの中で `tick_wake::mark(ANIM)` を立てる。

---

## 8. 規模と危うさ

- **規模: M〜L**（brief の見立て 12〜17 タスクと合う）。形と読み手と書き戻しは純粋な関数で M の下の方。口は今の仕組みの割り出しと値の覚え場の足しで M。wintf は小さい。テストの種類が多い（9.2〜9.4）。
- **危うさ: 中**。式は先例のある算法で、外の依存も足さない。危ういのは、割り込みの単位（決め 7）・値の覚え場（決め 6）・終わりの値（決め 4）の 3 つが今の文書の変化の振る舞い（3.6）に触れること。どれも決め方次第で、今の `conflict_resolver`・`SubscriptionManager`・Conclude の値の出し方に手が入る。

---

## 9. 設計の段への申し送り

### 9.1 決めの項目（要件の議論へ渡す）

1. **名前の語の範囲（OPEN QUESTION 1・2）**: CSS の 5 語だけ／dola の 31 語も受ける（Back・Elastic・Bounce の 9 語は easings.net と曲線が違う。5 章）／easings.net の曲線で別の表を作って受ける（今の 31 語は変えない）／式が一致する 22 語だけ受ける。受けるなら綴り（`easeOutCubic`・`ease-out-cubic`・`cubic_out`）も。
2. **CSS の形の型の置き場**: 7.1 の案 A（`ParametricEasing` に腕）・案 B（`EasingFunction` に CSS の文字列の腕）・案 C（別の型）。文書での書き方（3.5・OPEN QUESTION 3）と一緒に決まる。
3. **不正な形の守り方**: 欄を非公開にして作り手で検証するか、公開の欄にして文書の検証と直接の変化の口で検証するか。要件は「読み手を通らずに作った不正な形を直接の変化の口に渡したとき」を書いていない。
4. **終わりの値の正確さと `linear()`（6 章の 1）**: 終わりの時刻・印で終える・Conclude では、形に関わらず終わりの値（`to`）を出すか、形を 1.0 で評価した値を出すか（CSS どおり）。今の 1 次元のベジェの振る舞い（3.3）にも関わる。
5. **非数の扱い（6 章の 2・OPEN QUESTION 4）**: 0 にするのを新しい公開の評価の入口だけにするか、共通の道も変えて今のテストを改めるか。
6. **値の覚え場（7.3）**: 名前で引く表を足す／自動で購読する／購読を前提にする。文書の `initial` を値に数えるか。
7. **割り込みと止めるの単位（6 章の 3・OPEN QUESTION 5）**: 直接の変化どうしは変数単位で切るか、組（group）単位で切るか。名前で止めるとき、同じ組の別の変数・文書の変化（ストーリーボード全体）も止めるか。
8. **Never の方針の文書の変化**: 直接の変化の始めが Never の文書の変化とぶつかったとき、今どおり誤り（`Conflict`）で拒むか。要件に無い。
9. **直接の変化の値の型**: f64 だけにするか。文書で Integer・Object と定めた変数と同じ名前に直接の変化を始めたときの扱い。
10. **`cubic-bezier` の誤差（1.4・OPEN QUESTION 4）**: 0.001 で足りるか、もっと小さくするか（ニュートン法と二分法を合わせれば 1e-6 程度は回数を固定して出せる見込み）。
11. **`steps` の段の数の上限と型**: CSS の `<integer>` は実装の範囲を超えると端へ収めるのが CSS の一般の決まり。`u32` に収まらない数を誤りにするか収めるか。
12. **書き戻しの形（4.6）**: CSS の直列化の規則（`steps(n, end)` → `steps(n)`・`linear()` は百分率を全部・キーワードはそのまま）に合わせるか、読み直して同じ値になるだけでよいか。数の書き方（f64 の `Display` は指数を使わず、往復で同じ値になる）。
13. **文書の検証の数の上限**: 今のベジェの値の上限 `|x| ≤ 1e3` を CSS の形の y や `linear()` の値にも当てるか。読み手（2.8）は有限だけを求めるので、読み手は通すが文書の検証は拒む、という差が出うる。
14. **wintf の刻む関数の形と今の係**: `&mut World` を受ける関数を足して係を残すか、係を外すか。8.4 の文（変化を出した最後の刻みで旗が 1 回立つ今の振る舞い）を許すか。
15. **公開の型の足しと crates.io の版**: `EasingFunction`・`ParametricEasing`・`RuntimeError` に腕を足すのは、外の利用者の網羅の `match` を壊す変更になる。`#[non_exhaustive]` を付けるか（付けること自体も一度だけの破壊的変更）。
16. **長さ 0 と未来の始まり（6 章の 6）**: 始まりの時刻が来る前の刻みで終えるか。
17. **印の欄の置き場**: brief の `instance_state.rs` でなく `StoryboardInstance`（`instance_manager/mod.rs`）に置く（触るファイルの列の直し）。

### 9.2 調べが要る所（Research Needed）

- untagged の enum で、文字列の腕の誤り（読み手の位置と理由）を文書の読み込みの誤りへ出せるか（案 B を取るとき）。
- 1 区間の `CompiledStoryboard` を `compile` の外で組むときに、`total_base_duration`・`lap_length` の決まり（`lap_length` の検査・時刻の上限）を満たす作り方。
- 変数単位の割り込みを取るとき、`TimelineManager::evaluate` の「始まった項目のうち最大の group_id を取る」決まりと、項目を部分的に消したインスタンスの自然の終わり（`lap_end`）の整合。
- 直接の変化が触った変数を刻みのたびに評価する手間（購読していない変数を評価するなら）。

### 9.3 次の段

- 要件の議論で 9.1 の決めを閉じてから、`/kiro-design element-animation-easing` で設計へ進む。

### 9.4 要件の議論で設計へ回した事項（2026-12-11）

要件の議論の手前で、how に関わる次の項目は設計の段（`/kiro-design`）で決めることにした。番号は 9.1 のもの。

- **決め 2（形の型の置き場）**: 7.1 の案 A・B・C。文書での書き方は要件の議論（議題 2）の答えに従う。
- **決め 3（不正な形の守り方）**: 欄を非公開にして作り手で検証するか、公開の欄にして文書の検証と直接の変化の口で検証するか。どちらでも、不正な形で異常終了しないこと（要件 10.3）。
- **決め 5（非数）**: 要件 1.10 を「CSS の形と直接の評価の入口だけで 0」に直した。共通の道（`interpolate_with_pool`）を変えずにそれを満たす置き場は設計で決める。
- **決め 6（値の覚え場）**: 要件 4.4・7.4 に「購読の有無に依らず」を書いた。7.3 の案 A・B のどちらで満たすかと、文書の変数の `initial` を「持っている値」に数えるかは設計で決める（文書の変化の振る舞いは変えない＝要件 3.6）。
- **決め 9（値の型）**: 要件 4.1 で終わりの値を実数にし、4.15 で数でない型の変数への頼みを誤りにした。文書で `Integer` と定めた変数への直接の変化（誤りにするか、丸めるか）は設計で決める。
- **決め 10（`cubic-bezier` の誤差）**: 要件 1.4 の 0.001 は下限の保証。より小さい誤差（1e-6 程度）にするかは設計で決める。
- **決め 11（`steps` の段の数の上限と型）**。
- **決め 12（書き戻しの形）**: 要件 3.1 は読み直して同じ値になることだけを求める。CSS の直列化の規則（4.6）に合わせるかは設計で決める。
- **決め 13（文書の検証の数の上限）**: `BEZIER_POINT_LIMIT` を CSS の形にも当てるか。
- **決め 14（wintf の刻む関数の形と今の係）**: 係を残すか外すか。変化を出した最後の刻みで旗が 1 回立つ今の振る舞いは、要件 8.4 に反しない（走っている変化がある刻みの続き）扱いでよいかも含めて設計で確かめる。
- **決め 15（公開の型の足しと crates.io の版）**: `#[non_exhaustive]` を付けるか。dola の版はワークスペースの版に揃うので、版上げの形は `/release` の手順に従う。
- **決め 17（印の欄の置き場）**: `StoryboardInstance`（`runtime/instance_manager/mod.rs`）。触るファイルが brief の列より 1 本増える（同じウェーブのほかの spec とは重ならない）。

要件の議論の手前で直した事項（自明な修正）: 決め 8（`Never` の方針の文書の変化には直接の変化を始めず誤り＝要件 4.14）・決め 16（長さ 0 の変化は始まりの時刻以後の最初の刻みで終える＝要件 5.4）・6 章の 4・5（`linear()` の延長と最後の点の既定・不正な形の範囲＝要件 1.8・2.7・9.2）。

---

## 10. 設計の段の調べと決め（2026-12-11・`/kiro-spec-design -y`）

### 10.1 調べの範囲

- 種類: 今の仕組みの拡張（light の調べ）。外の依存を足さず、CSS の本文は 4 章で確かめ済みなので、外の調べは足していない。
- 読み直したコード: `crates/dola/src/{easing.rs, lib.rs, runtime/{facade.rs, conflict_resolver.rs, types.rs, instance_manager/mod.rs, instance_state.rs, interpolator/mod.rs, timeline_manager/mod.rs, subscription_manager/mod.rs, loop_controller/mod.rs}, compile/types.rs, validate/rules.rs, time/{point.rs, scale.rs}}`・`crates/wintf/src/ecs/{dola/mod.rs, dola/anim_wake_tests.rs, mod.rs}`・`crates/areka-runtime/src/frame.rs`（`frame_system` の形）・`tools/test-all.ps1`（dola の段）。
- 使った決まり: `kiro-spec-design` の `rules/`（design-principles・design-discovery-light・design-synthesis・design-review-gate）と、記憶の「時刻は正確に扱う」「外部クレートは足さない」。領域の技能（UI・アクセシビリティ）は当たらない。
- 新しく確かめた事実:
  - `TimePoint - TimePoint` は飽和の引き算（`time/point.rs:68`）。直接の変化の長さの計算は溢れで異常終了しない。
  - `wintf::ecs::dola` は公開のモジュール（`ecs/mod.rs:5`）。新しい刻む関数は `ecs/mod.rs` の再公開の行を触らずに `wintf::ecs::dola::tick_dola_animators_in_world` で引ける。
  - 全体テストは `cargo test -p dola --features toml` を回す（`tools/test-all.ps1:86`）。`#[cfg(feature = "toml")]` の単体テストは全体テストで走る。`crates/dola/tests/` はウェーブの約束の触るファイルの外なので、文書の往復のテストは `src` の兄弟ファイルに置く。
  - `SubscriptionManager::unsubscribe` は `last_values` を消す（`subscription_manager/mod.rs:60`）。持つ値の表は別の欄にしないと、購読を解いた変数の出発点が消える。
  - `CompiledStoryboard` ほかのコンパイル済みの型は公開の欄を持つ公開の型で、欄を足すと外の利用者の構造体の式が壊れる。印の欄は非公開の `StoryboardInstance` に置く。
  - `facade.rs` は 560 行。4 つの口は子のモジュール `facade_direct.rs`（`#[path]`・非公開の欄に届く）に置き、1,000 行の内に保つ。

### 10.2 統合（synthesis）

- **一般化**: 「直接の変化」は「1 区間・1 周・印つきのストーリーボード」の特別な場合として扱い、区間の評価・値域・自然の終わり・購読の差分・pause／resume／cancel を今の機械から受け継ぐ。新しく持つのは、変数単位で項目を切る道と、名前で値を覚える表だけ。
- **作るか採るか**: CSS の式と読み手は自前の純粋な関数（依存を足さない約束・`interpolation` に CSS の `cubic-bezier` は無い）。数の字句は `f64::from_str`、読み手の口は `FromStr`、書き戻しは `Display`、値の範囲は `RangeInclusive<f64>` と、標準の型と特性を使う。
- **簡素化**: `cubic-bezier` はニュートン法を混ぜず二分法 64 回だけ（単調なので必ず収まり、分岐が少ない）。`CssEasing` は欄を非公開にして作り手を読み手 1 つに絞り、評価の中の守りと検証の腕を要らなくした。誤りの腕は `RuntimeError::DirectRejected` 1 つに理由の enum を持たせた。wintf の刻みは係と関数で中身を共有し、2 つ目の実装を作らない。

### 10.3 決め（9.4 の申し送りへの答え）

| 決め | 選んだもの | 理由 |
| ---- | ---------- | ---- |
| 2 形の型の置き場 | 7.1 の案 B: `EasingFunction::Css(CssEasing)`。serde は `try_from`／`into` で非公開の `EasingRepr`（`Named`→`Parametric`→`Css(String)` の順の untagged）を挟む | 直接の変化も文書も同じ `CompiledSegment.easing` を通り、持ち方が 1 つ。読み手の誤り（位置と種類）が文書の読み込みの誤りの文にそのまま出る（9.2 の調べの答え） |
| 3 不正な形の守り | `CssEasing` の欄を非公開にし、作れるのは読み手だけ | 不正な形が型の外に出ない。直接の変化の口と文書の検証に形の検査が要らない |
| 5 非数 | `CssEasing::evaluate` と `EasingFunction::evaluate` の 2 か所で非数→0。共通の補間の道は変えない | 今のテスト（非数の素通し）と 3.3 を保つ |
| 6 値の覚え場 | 7.3 の案 A を `SubscriptionManager` の `held_values` に置く。`initial` は数えない（OPEN QUESTION 1） | 強制で書く値（Conclude・割り込み・止め）はもう全部 `SubscriptionManager` を通る。購読の意味（案 B）も要件の文（案 C）も変えない |
| 7 割り込みと止めの単位 | 前が直接の変化なら変数単位、前が文書の変化なら今の方針どおり group_id 単位。止めるも同じ単位 | 要件 4.6・4.16・7.1・7.6 の文どおり |
| 9 値の型 | `Object` は誤り・`Integer` は丸める（OPEN QUESTION 3）・ほかは `Float` | 文書の購読者が `Integer` の変数から `Float` を受け取らないように |
| 10 `cubic-bezier` の誤差 | 二分法 64 回・y の絶対値 1e3 以下で 1e-6 未満 | 0.001 の下限を十分に越え、回数が決まっていて決定論 |
| 11 `steps` の段の数 | `u32`・超えたら誤り（OPEN QUESTION 5） | 扱える大きさを型で決める |
| 12 書き戻し | CSS の直列化の規則（OPEN QUESTION 6）。`linear()` の入力は百分率の単位のまま持つ | 作者の書いた `start`・`end` を保つ。百分率→比→百分率の丸めで 1 ulp ずれるのを避ける |
| 13 文書の検証の上限 | CSS の形には当てない（OPEN QUESTION 4） | 読み手と文書の判定を揃える（3.5） |
| 14 wintf の刻む関数 | `tick_dola_animators_in_world(&mut World)` を足し、係を残して中身を共有。最後の 1 回の旗は残す（OPEN QUESTION 7） | `frame_system`（`&mut World` の係）の途中からそのまま呼べる |
| 15 `#[non_exhaustive]` | 付けない（OPEN QUESTION 2） | 0.x の版の小の上げで受ける |
| 17 印の欄 | `StoryboardInstance.direct_tag: Option<u64>`（`instance_manager/mod.rs`） | `None` で文書の変化、`Some` で直接の変化と印を 1 つの欄で表す |

### 10.4 設計で新しく決めたこと（9.4 に無かった物）

- 出発点は「割り込みの始末の後に、その変数が持つ値」と 1 つの決まりで決める（4.4・4.6・4.7 が同じ道になる）。誤りの検査は始末の前に済ませる。
- 始まっていない直接の変化の項目は値を出さず、切るときも止めるときも値を書かない（5.4 の「始まりの時刻より前の刻みでは値を変えない」・OPEN QUESTION 8）。
- `start_internal` を `begin_instance`（インスタンスと割り込み）と `commit_instance`（項目とトリガーと Playing）に割り、直接の変化は 2 つの間で出発点を埋める。
- 刻みは、項目を持つ全部の変数を 1 度ずつ評価して持つ値の表へ書く。購読の差分の手順は今のまま。

### 10.5 危うさ

- 割り込みの始末の後の `NoStartValue`（始まっていない `Conclude` の文書の変化だけが在る変数）は前の変化を終えた後に拒む。未来の始まりの時刻の文書の変化と重ねたときだけ起きる。
- 刻みで購読していない変数も評価するぶん、今の文書の利用者の刻みが少し重くなる（項目を持つ変数の数だけ）。
- `EasingFunction` と `RuntimeError` の腕の足しは、外の網羅の `match` を壊す（0.x の版の上げで受ける）。

### 設計の議論の決め（2026-12-11）
- 開発者: dola は公開だが使い手は開発者だけ。破壊的な変更は問題にしない。ソースの上の使い勝手と、コンパイラの静的な検査がきちんと働く道を取る。
- よって `#[non_exhaustive]` は付けない（網羅の `match` で腕の足しをコンパイラに見つけさせる）。口と型の名前は設計の下書きのまま。
- 検証の重大な問題 1 は、割り込みの始末を見積もり（`plan_conflicts`）と適用（`apply_plan`）に割って直した。

