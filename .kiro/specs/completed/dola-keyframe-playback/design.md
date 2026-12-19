# 設計: dola-keyframe-playback

## Overview

**Purpose**: この spec は、点の並びで 1 つの変数を動かすキーフレームの再生を dola に足す。使い手の spec（`element-keyframe-motion` ほか）は、経過時間・周回・間・補間を自分で計算せず、頼みを 1 つ渡して、刻むたびに値と当て具合を受け取る。

**Users**: areka の機能のうち、シェルの絵・バルーン・窓・字を CSS の `@keyframes` に倣って動かす後続の spec が、`DolaRuntime` か wintf の `DolaAnimator` から使う。

**Impact**: 今の直接の口の横に、キーフレームの頼みの口・2 通りの止め方・次に変わる時刻の問い合わせ・種つきの作り方を足す。時刻の仕組み（周回・倍率・無作為の間・終わりの時刻・印・割り込みの見積もり）は今の部品をそのまま使い、点の並びと `fill-mode` と当て具合は新しい部品が持つ。今の直接の口・文書の再生・`DolaAnimator` の 4 つの口は形も振る舞いも変えない。

### Goals

- 1 つの頼みで、点の並び・点ごとの形・1 回の長さ・倍率・遅れ・回数・間・`fill-mode`・値の範囲・印を指定して再生できる。
- 値（数 1 つ・2 つの束・4 つの束・つながない値）を当て具合と組で返し、「当てていない」を値と別の状態として返す。
- 遅れや間を待つだけの再生がフレームを起こし続けず、次に変わる時刻に 1 度だけ起きる。
- 無作為の間を種で決まった値にでき、時刻と種を外から与える決定論のテストで振る舞いを確かめる。

### Non-Goals

- 重ね方（`add`・`replace`）の計算、当てていないときの値を決めること、当て具合で値を混ぜること（`element-keyframe-motion` ほか）。
- 合成の名前・単位・割合の書き方の読み、surfaces.txt と台本の読み取り（`keyframe-definition`・`keyframe-script-control`）。
- 一時停止と再開・往復・逆再生、記録を書くこと、areka のクレートを変えること。
- 1 回の途中で、数の値の `steps()` の次の段の時刻を答えること（下の「次に変わる時刻」。つながない値だけの並びは次の点の時刻を答える）。

## Boundary Commitments

### This Spec Owns

- キーフレームの頼みの型（`KeyframeRequest` と、その中の点・回数・間・`fill-mode` の型）と、拒みの理由の型（`KeyframeRejection`）。
- 頼みを受ける口 `DolaRuntime::start_keyframe`、止め方の口 `stop_keyframe`（すぐ戻す）と `fade_keyframe`（長さと形を付けて戻す）、問い合わせの口 `next_change`、種つきの作り方 `DolaRuntime::with_seed`。
- キーフレームの値の求め方: 点の並べ替え・区間の形・`default` の点と当て具合・数の束・つながない値・`fill-mode` ごとの遅れの間と間の間と終わった後の状態。
- 値の型 `EvaluatedValue::Keyframe(KeyframeSample)`（値と当て具合の組か、「当てていない」）。
- `DolaRuntime` が持つ乱数 1 つ（文書の再生の間もこの乱数から選ぶ）。
- `conclude_tagged` で回数が無限のキーフレームの再生を外す絞り込み、直接の変化への引き継ぎで当て具合が 1 でないときに拒む分岐。
- wintf の `DolaAnimator` の 3 つの口（`start_keyframe`・`stop_keyframe`・`fade_keyframe`）と、`tick_all` の起床の判定を `next_change` で行う書き換え。
- dola の README の「Keyframe playback」の節と、決定論のテスト。

### Out of Boundary

- 当てていないときの値が何か、重ね方、当て具合で混ぜる計算（使い手の spec）。
- 同じ値に重なった複数の動き（使い手が動きごとに別の変数を持たせる）。
- 単位の換算・割合の書き方・省いた `0%` と `100%` の補い（`keyframe-definition`。dola は割合 0 と 1 の点が無い頼みを拒むだけ）。
- 文書（ストーリーボード）の再生の振る舞い・直接の変化の振る舞い（どちらも変えない）。
- 記録（`tracing`）。dola は理由を返し、記録は呼び手が書く。
- areka のクレートと、`crates/wintf/src/ecs/dola/` の外の wintf。

### Allowed Dependencies

- dola の中の今の部品: `StoryboardInstance`（欄は変えない）・`loop_controller`・`TimeScale`・`generate_delay`・`planned_end`・`conflict_resolver::{plan_conflicts, apply_plan}`・`SubscriptionManager`・`ObjectInternPool`・`interpolator::{apply_easing, lerp}`・`CssEasing`。
- 外のクレート: `rand` 0.10（ワークスペースの依存のまま。`rand::rngs::SmallRng` と `rand::make_rng`）。新しい依存は足さない。
- wintf の `ecs::world::tick_wake::{mark, arm_deadline}`。
- 依存の向き: `keyframe_types` → `timeline_manager/keyframe` → `timeline_manager` → `facade`（`facade_keyframe`・`facade_direct`）→ wintf の `DolaAnimator`。下の層は上の層を `use` しない。

### Revalidation Triggers

- `KeyframeRequest`・`KeyframeSample`・`SampleValue`・`NextChange`・`KeyframeRejection` の形を変えたとき（使い手の spec 全部）。
- 当て具合の意味（0 を「当てていない」にそろえる決まり・行き過ぎを残す決まり）を変えたとき（`element-keyframe-motion`）。
- `next_change` の答えの範囲（どの再生を「毎フレーム」とするか）を変えたとき（wintf の起床・`window-timed-directives`）。
- `conclude_tagged`・`start_direct` の分岐に手を入れたとき（`window-timed-directives` が今の直接の口を使う）。
- 乱数の持ち方を変えたとき（文書の再生の間の長さのテスト）。

## Architecture

### Existing Architecture Analysis

- `DolaRuntime`（`runtime/facade.rs`）が唯一の入口で、`InstanceManager`（再生ごとの時刻の状態）・`TimelineManager`（変数ごとの項目と値の求め方）・`SubscriptionManager`（持つ値と購読の差分）を持つ。直接の口は `facade_direct.rs` に `impl DolaRuntime` を分けて置き、テストを `#[path]` で兄弟のファイルに置く。
- 再生の開始は「見積もり（`plan_conflicts`）→ インスタンスを入れて始末する（`begin_instance`）→ 項目を入れて `Playing` にする（`commit_instance`）」の順で、拒むときは見積もりまでで止まり何も変えない。
- 周回は `StoryboardInstance` の `loop_start`・`lap_length`・`loop_count`・`loop_offset_*` で表し、`loop_controller::process_loops` が刻みのたびに終わった周回を進め、間を `generate_delay` で選ぶ。全体の終わりの時刻は `planned_end` が求める。
- 今のテストが構造体の字面で組み立てる型（`StoryboardInstance`・`CompiledSegment`・`CompiledVariableTimeline`・`CompiledStoryboard`・`StartResult`）には欄を足せない。外で組み立てていない `TimelineEntry` と `DolaRuntime` には欄を足せる。

### Architecture Pattern & Boundary Map

採る案はギャップ分析の案 B: キーフレームの中身を `TimelineEntry` の新しい欄に持たせ、時刻は今の `StoryboardInstance` の欄で表す。

```mermaid
graph TB
    subgraph wintf_ecs_dola
        Animator[DolaAnimator]
        TickAll[tick_all]
    end
    subgraph dola_runtime
        Facade[DolaRuntime facade]
        KfFacade[facade_keyframe]
        Direct[facade_direct]
        Conflict[conflict_resolver]
        Instances[InstanceManager]
        Loop[loop_controller]
        Timeline[TimelineManager]
        KfTrack[timeline_manager keyframe]
        Subs[SubscriptionManager]
        Types[types and keyframe_types]
    end
    Animator --> KfFacade
    Animator --> Direct
    TickAll --> Facade
    TickAll --> KfFacade
    KfFacade --> Conflict
    KfFacade --> Facade
    Direct --> Conflict
    Facade --> Loop
    Facade --> Instances
    Facade --> Timeline
    Facade --> Subs
    Timeline --> KfTrack
    KfTrack --> Types
    Conflict --> Timeline
```

**Architecture Integration**:
- 選んだ形: 今の直接の口と同じ「facade を別ファイルの `impl DolaRuntime` に分ける」形。キーフレームの再生は印つき（`direct_tag = Some(tag)`）のインスタンスとして入り、割り込み・差分・持つ値・周回の数え方を今の部品で受ける。
- 境目: 時刻（いつ何回目か）は `StoryboardInstance` と `loop_controller`、値（その時刻に何を見せるか）は `timeline_manager/keyframe.rs` が持つ。facade は両者をつなぐだけ。
- 守る今の形: 2 段の開始（見積もり → 適用）、拒みは何も変えない、時刻は呼び手が渡す、テストは兄弟のファイル。
- 新しい部品の理由: 点の並びと `fill-mode` と当て具合は今の区間の列（`CompiledSegment`）で表せない（`default` の点・束・当て具合が無い）ので、別の値の求め方を 1 つ置く。
- steering: dola はプラットフォーム非依存のまま（Windows の API を使わない）。時刻の「今」を読まない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| ライブラリ（dola） | Rust 2024・dola（ワークスペースの版） | 頼み・値の求め方・次に変わる時刻 | 公開の型を足す。`#[non_exhaustive]` は付けない |
| 乱数 | `rand` 0.10.5（今の依存） | `SmallRng` を `DolaRuntime` に 1 つ持つ | `SmallRng::seed_from_u64`・`rand::make_rng::<SmallRng>()`。`SmallRng` は既定の機能で使える |
| ECS（wintf） | bevy_ecs（今の版）・`tick_wake` | `DolaAnimator` の口と起床の予約 | `arm_deadline(TimePoint)` をそのまま使う |

## File Structure Plan

### Directory Structure

```
crates/dola/src/runtime/
├── keyframe_types.rs              # 新規: キーフレームの公開の型（頼み・点・回数・間・fill-mode・拒みの理由・値と当て具合・次に変わる時刻）
├── facade_keyframe.rs             # 新規: impl DolaRuntime の start_keyframe・stop_keyframe・fade_keyframe・next_change と頼みの検査
├── facade_keyframe_tests.rs       # 新規: 始め方・拒み・遅れ・回数と間・fill-mode・刻みが回をまたぐとき・種
├── facade_keyframe_stop_tests.rs  # 新規: 始め直し・印で飛ばす・2 通りの止め方・直接の変化への引き継ぎ・文書の変化とのぶつかり
├── facade_keyframe_wake_tests.rs  # 新規: next_change の答え・今の直接の変化と文書の変化の答え
└── timeline_manager/
    ├── keyframe.rs                # 新規: 点の並べ替え・区間の値と当て具合・fill-mode の状態・戻す止め方の値
    └── keyframe_tests.rs          # 新規: 区間の形・default の点・束・つながない値・値の範囲・行き過ぎ
crates/wintf/src/ecs/dola/
└── keyframe_tests.rs              # 新規: 委譲・起床の旗・待つ間の締め切りの予約・同じフレームの読み取り
```

### Modified Files

- `crates/dola/src/runtime/types.rs` — `EvaluatedValue` に腕 `Keyframe(KeyframeSample)` を足し、`PartialEq` にその腕を書く。`RuntimeError` に腕 `KeyframeRejected { variable, reason }` を足す。`MIN_LOOP_DURATION` はそのまま使う。
- `crates/dola/src/runtime/facade.rs` — `DolaRuntime` に欄 `rng: SmallRng` と `last_tick: Option<TimePoint>` を足す。`new()` は `rand::make_rng()`、`with_seed(u64)` を足す。`update_internal` と `process_loop_ends` は `rand::rng()` の代わりに `self.rng` を使い、`tick` は `last_tick` を書く。末尾に `#[path = "facade_keyframe.rs"] mod keyframe;` を足す。
- `crates/dola/src/runtime/facade_direct.rs` — `conclude_tagged` の絞り込みに `inst.loop_count != -1` を足す。`number` に `Keyframe` の腕を足す（当て具合 1 の数 1 つだけを出発点にする）。
- `crates/dola/src/runtime/timeline_manager/mod.rs` — `TimelineEntry` に欄 `keyframe: Option<Box<KeyframeBody>>` を足す。`evaluate`・`evaluate_started_entry`・`collect_final_values` の頭でキーフレームの項目を `keyframe.rs` へ分ける。`insert_keyframe_entry` と `keyframe_group_ids` を足す。項目を除く所で、つながない値を持つキーフレームの項目を除いたら `release_unused_intern_values` を呼ぶ。`mod keyframe;` を足す。
- `crates/dola/src/runtime/interpolator/mod.rs` — `lerp` を `pub(crate)` にする（1 行）。
- `crates/dola/src/runtime/mod.rs` — `mod keyframe_types;` と新しい公開の型の `pub use` を足す。
- `crates/dola/README.md` — 英語の節「Keyframe playback」を足す。
- `crates/wintf/src/ecs/dola/mod.rs` — 3 つの口を足し、`tick_all` の `has_instances()` を `next_change()` に替える。モジュールの説明と `unsafe impl Send` の SAFETY の注記の口の一覧に 3 つの名前を足す。`#[path = "keyframe_tests.rs"] mod keyframe_tests;` を足す。

触らないファイル: `instance_manager/`・`loop_controller/`・`conflict_resolver.rs`・`subscription_manager/`・`compile/`・`transition.rs`・`storyboard.rs`・今のテストのファイル全部。

## System Flows

### 頼みから再生を始めるまで

```mermaid
sequenceDiagram
    participant Caller as 呼び手
    participant KF as facade_keyframe
    participant CR as conflict_resolver
    participant RT as DolaRuntime
    participant TM as TimelineManager
    Caller->>KF: start_keyframe(request)
    KF->>KF: 頼みを検べて KeyframeBody を組む
    alt 拒む
        KF-->>Caller: Err(KeyframeRejected)
    end
    KF->>CR: plan_conflicts([variable], start_time)
    alt Never の文書の変化
        CR-->>KF: NeverConflict
        KF-->>Caller: Err(KeyframeRejected NeverInterrupt)
    end
    KF->>RT: begin_instance(1 回目の始まり, 1 回の時間, Some(tag), plan)
    KF->>TM: insert_keyframe_entry(group_id, variable, body)
    KF->>RT: commit_instance(group_id)
    KF-->>Caller: Ok(StartResult)
```

- 検べる順は、点（割合 0 と 1・割合の範囲・数の有限）→ 値の種類 → 文書の型 → 間の範囲 → 値の範囲 → 時刻の範囲 → 無限の下限 → 割り込みの見積もり。最初に当たった理由を返す。見積もりより前で拒めば何も変えていない。
- 1 回目の始まり（`first_start`）は `start_time + delay`。`begin_instance` へは `start_time` の代わりにこれを渡し、`loop_start` に入れる。見積もりは頼みの始まりの時刻（`start_time`）で行う。

### 再生の段階

```mermaid
stateDiagram-v2
    [*] --> Delay: start_keyframe
    Delay --> Active: 1回目の始まり
    Active --> Gap: 1回が終わり次の回がある
    Gap --> Active: 間が終わる
    Active --> Ended: 最後の回が終わる
    Delay --> Ended: 長さ0の有限の再生
    Active --> Fading: fade_keyframe
    Gap --> Fading: fade_keyframe
    Delay --> Fading: fade_keyframe
    Fading --> Unapplied: 長さが過ぎる
    Delay --> Unapplied: stop_keyframe
    Active --> Unapplied: stop_keyframe
    Gap --> Unapplied: stop_keyframe
    Ended --> Unapplied: stop_keyframe
    Fading --> Unapplied: stop_keyframe
```

- 段階はインスタンスの欄から刻みの時刻ごとに求め、別の状態として持たない。`elapsed = now − loop_start − pause_accumulated` として:
  - `elapsed < 0` かつ `loops_completed == 0` → 遅れの間（Delay）
  - `elapsed < 0` かつ `loops_completed > 0` → 間の間（Gap）
  - `0 ≤ elapsed < lap_length` → 1 回の途中（Active）。割合 `p = forward(elapsed) ÷ duration`
  - 最後の回が終わると `conclude_internal` が終わった後の状態（Ended）を持つ値へ書き、インスタンスと項目を除く。
- `elapsed ≥ lap_length` を刻みの前に評価するとき（直接の変化の見積もりや止め方が、最後に刻んだ時刻より後の時刻を渡したとき）は、その回が終わった直後の状態として扱う（最後の回なら Ended、それ以外は Gap）。
- Fading は戻す止め方のための別の再生で、長さ 1 回・`fill-mode` `none`・印は元の再生の印。

### 刻みと起床

```mermaid
sequenceDiagram
    participant Sys as tick_all
    participant RT as DolaRuntime
    participant Wake as tick_wake
    Sys->>RT: tick(now)
    RT->>RT: 周回を進め、値を求め、差分を出し、last_tick を書く
    Sys->>RT: last_result と next_change
    alt 変化かトリガーがある、または EveryFrame
        Sys->>Wake: mark(ANIM)
    end
    alt At(t)
        Sys->>Wake: arm_deadline(t)
    end
```

- `next_change` は、キーフレームでない再生（直接の変化・文書の再生。一時停止中を含む）が 1 つでもあれば `EveryFrame` を返す。今の `has_instances()` と同じ条件なので、直接の変化と文書の再生の起床は変わらない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 直接の口の横に頼みの口 | KeyframeFacade | `start_keyframe` | 開始 |
| 1.2 | 1 つの頼みで全部を指定 | KeyframeTypes | `KeyframeRequest` | — |
| 1.3 | 値の範囲で全部の数を収める | KeyframeTrack | `PointTrack::range` | — |
| 1.4 | 範囲が無ければ行き過ぎを返す | KeyframeTrack | `lerp` と形 | — |
| 1.5 | 文書なしで始める | KeyframeFacade | `start_keyframe` | 開始 |
| 1.6 | 番号と終わりの時刻を返す | KeyframeFacade | `StartResult` | 開始 |
| 1.7 | 既定 1・0・1・無し・none・ease | KeyframeTypes | `KeyframeRequest::new`・`Default` | — |
| 2.1 | 割合 0 か 1 の点が無ければ拒む | KeyframeFacade | `MissingEdgePoint` | 開始 |
| 2.2 | 割合が範囲外・有限でない | KeyframeFacade | `OffsetOutOfRange` | 開始 |
| 2.3 | 有限でない数 | KeyframeFacade・KeyframeTypes | `NotFinite`・長さは整数の型 | 開始 |
| 2.4 | 負の長さ・逆の範囲 | KeyframeFacade・KeyframeTypes | `TimeSpan`・`IterationDelayInverted`・`RangeInverted` | 開始 |
| 2.5 | 倍率が 0 以下・有限でない | KeyframeTypes | `TimeScale::new` が `None` | — |
| 2.6 | 回数 0・小数 | KeyframeTypes | `IterationCount::Finite(NonZeroU32)` | — |
| 2.7 | 値の種類が揃わない | KeyframeFacade | `MixedValueKinds` | 開始 |
| 2.8 | 文書の型と食い違う | KeyframeFacade | `NotNumericVariable`・`NotDiscreteVariable` | 開始 |
| 2.9 | 拒むとき何も変えず理由を返す | KeyframeFacade | `RuntimeError::KeyframeRejected` | 開始 |
| 3.1 | 割合の順に並べる | KeyframeTrack | `PointTrack::new` | — |
| 3.2 | 同じ割合は後の点 | KeyframeTrack | `PointTrack::new` | — |
| 3.3 | 両端が値の区間 | KeyframeTrack | `PointTrack::sample` | 段階 Active |
| 3.4 | 点の形→頼みの形 | KeyframeTrack | `PointTrack::sample` | — |
| 3.5 | 割合 1 の点の形を使わない | KeyframeTrack | `PointTrack::sample` | — |
| 3.6 | 点ちょうどでその点の値 | KeyframeTrack | `PointTrack::sample` | — |
| 3.7 | 始まりだけ default | KeyframeTrack | 当て具合 `e(t)` | — |
| 3.8 | 終わりだけ default | KeyframeTrack | 当て具合 `1 − e(t)` | — |
| 3.9 | 両端 default | KeyframeTrack | `KeyframeSample::Unapplied` | — |
| 3.10 | 当て具合の行き過ぎ・範囲を当てない | KeyframeTrack | 当て具合 | — |
| 4.1 | 4 種類の値 | KeyframeTypes | `PointValue`・`SampleValue` | — |
| 4.2 | 束を同じ進み具合で | KeyframeTrack | `PointTrack::sample` | — |
| 4.3 | つながない値は点の時刻で切り替え | KeyframeTrack | `PointTrack::sample` | — |
| 4.4 | つながない値の default | KeyframeTrack | `PointTrack::sample` | — |
| 4.5 | 束の default は 1 つの点 | KeyframeTypes | `PointValue::Default` | — |
| 4.6 | つながない値を手放す | TimelineManager | `release_unused_intern_values` | — |
| 5.1 | 1 回の時間＝長さ÷倍率 | KeyframeFacade | `CompiledStoryboard::lap_length` | 開始 |
| 5.2 | 倍率を遅れと間に効かせない | KeyframeFacade | `loop_start`・`loop_offset` の壁の時刻 | — |
| 5.3 | 正の遅れ | KeyframeFacade | `first_start = start_time + delay` | 段階 Delay |
| 5.4 | 負の遅れ | KeyframeFacade・loop_controller | 過去の `loop_start` | 段階 |
| 5.5 | 負の遅れが全体を越える | KeyframeFacade・loop_controller | 最初の刻みで `conclude_internal` | 段階 Ended |
| 5.6 | 長さ 0 の有限の再生 | KeyframeFacade | 間を外して入れる | 段階 Ended |
| 6.1 | 回数の分だけ繰り返す | loop_controller | `loop_count` | 段階 |
| 6.2 | 無限は止めるまで | loop_controller | `loop_count = -1` | 段階 |
| 6.3 | 間は回と回の間だけ | loop_controller | `advance_loop` | 段階 Gap |
| 6.4 | 範囲の間を一様に選ぶ | loop_controller・DolaRuntimeCore | `generate_delay`・`self.rng` | — |
| 6.5 | 終わりの時刻の式 | KeyframeFacade | `planned_end` | 開始 |
| 6.6 | 長さ 0 は 1 回目の始まり | KeyframeFacade | `planned_end`（間を外す） | 開始 |
| 6.7 | 決まっていない終わり | KeyframeFacade | `planned_end` が `None` | 開始 |
| 7.1 | 遅れの間 none・forwards | KeyframeTrack | `FillMode` | 段階 Delay |
| 7.2 | 遅れの間 backwards・both | KeyframeTrack | `FillMode` | 段階 Delay |
| 7.3 | 間の間 forwards・both | KeyframeTrack | `FillMode` | 段階 Gap |
| 7.4 | 間の間 none・backwards | KeyframeTrack | `FillMode` | 段階 Gap |
| 7.5 | 終わった後 forwards・both | KeyframeTrack・TimelineManager | `collect_final_values` | 段階 Ended |
| 7.6 | 終わった後 none・backwards | KeyframeTrack・TimelineManager | `collect_final_values` | 段階 Ended |
| 7.7 | 途中は fill-mode に関わらない | KeyframeTrack | `PointTrack::sample` | 段階 Active |
| 7.8 | 値と当て具合の組・当てていない | KeyframeTypes・EvaluatedValueArm | `KeyframeSample` | — |
| 7.9 | 端の点が default なら当てていない | KeyframeTrack | `PointTrack::edge_sample` | — |
| 8.1 | 刻みで値と当て具合を求める | TimelineManager | `evaluate` | 刻み |
| 8.2 | 変わった変数を一覧に載せる | EvaluatedValueArm | `PartialEq` の腕 | 刻み |
| 8.3 | 名前で読める | 今の `value` | `value` | — |
| 8.4 | 始まりと同じ時刻の刻みで返す | TimelineManager | 項目はいつも始まった扱い | 刻み |
| 9.1 | 無限で 100 ms 未満を拒む | KeyframeFacade | `TooShortInfiniteLap { lap }` | 開始 |
| 9.2 | 間を含めず 1 回の時間で比べる | KeyframeFacade | `lap_length` | 開始 |
| 9.3 | 記録を書かない | KeyframeFacade | 理由を返すだけ | — |
| 10.1 | 同じ変数へ新しい頼みで頭から | KeyframeFacade | `plan_conflicts` の `Cut` | 開始 |
| 10.2 | 別の変数を変えない | conflict_resolver | 変数ごとの見積もり | — |
| 10.3 | 印で有限の再生を飛ばす | DirectFacade | `conclude_tagged` | — |
| 10.4 | 無限の再生は続ける | DirectFacade | `loop_count != -1` の絞り込み | — |
| 10.5 | すぐ戻す止め方 | KeyframeFacade | `stop_keyframe` | 段階 |
| 10.6 | 長さと形で戻す止め方 | KeyframeFacade・KeyframeTrack | `fade_keyframe`・`FadeTrack` | 段階 Fading |
| 10.7 | 当てていないか長さ 0 ならすぐ | KeyframeFacade | `fade_keyframe` | — |
| 10.8 | 当て具合 1 なら直接の変化へ引き継ぐ | DirectFacade・TimelineManager | `number`・`evaluate_started_entry` | — |
| 10.9 | 当て具合が 1 でなければ拒む | DirectFacade | `DirectRejection::NoStartValue` | — |
| 10.10 | 文書の変化と同じ割り込みの決まり | conflict_resolver | `plan_conflicts` | 開始 |
| 11.1 | 毎フレーム・時刻・無しで答える | KeyframeFacade | `next_change` | 刻みと起床 |
| 11.2 | 待つだけなら最も早い待ちの終わり | KeyframeFacade | `NextChange::At` | 刻みと起床 |
| 11.3 | 途中か戻す止め方なら毎フレーム | KeyframeFacade | `NextChange::EveryFrame` | 刻みと起床 |
| 11.4 | 変わらないなら無し | KeyframeFacade | `NextChange::Never` | 刻みと起床 |
| 11.5 | wintf が 1 度だけ予約する | DolaAnimatorExt | `tick_all`・`arm_deadline` | 刻みと起床 |
| 11.6 | 直接の変化と文書の起床を変えない | DolaAnimatorExt・KeyframeFacade | キーフレームでない再生は `EveryFrame` | 刻みと起床 |
| 11.7 | 待ちの終わりを正確な時刻で | KeyframeFacade | `loop_start + pause_accumulated` | — |
| 12.1 | 今の時刻を読まない | 全部 | 時刻は引数 | — |
| 12.2 | 回と間と終わりを頼みだけで決める | loop_controller | `loop_start` の算術 | — |
| 12.3 | 刻みが回をまたぐ | loop_controller | `process_loops` | 刻み |
| 12.4 | 乱数を 1 つ・種の口 | DolaRuntimeCore | `rng`・`with_seed` | — |
| 12.5 | 同じ種で同じ結果 | DolaRuntimeCore | `SmallRng::seed_from_u64` | — |
| 12.6 | 種が無ければ毎回違う | DolaRuntimeCore | `rand::make_rng` | — |
| 12.7 | Windows Animation Manager を使わない | 全部 | — | — |
| 13.1 | 今の型の欄・腕・引数を変えない | 全部 | 新しい型だけ足す | — |
| 13.2 | 今の口の振る舞いを変えない | DirectFacade | 分岐はキーフレームだけに効く | — |
| 13.3 | `DolaAnimator` の 4 つの口を変えない | DolaAnimatorExt | 足すだけ | — |
| 13.4 | 文書の再生を変えない・乱数の出どころ | DolaRuntimeCore・TimelineManager | `value_time` は触らない | — |
| 13.5 | 今のコードを書き換えずにコンパイル | 全部 | 欄を足せない型に足さない | — |
| 13.6 | 今のテストを書き換えずに通す | 全部 | 同上 | — |
| 14.1 | `DolaAnimator` に口を足す | DolaAnimatorExt | 3 つの口 | — |
| 14.2 | 足した口も起床の旗を立てる | DolaAnimatorExt | `mark(ANIM)` | — |
| 14.3 | 同じフレームで読める | 今の `tick_dola_animators_in_world` | — | 刻み |
| 15.1 | README | Readme | 「Keyframe playback」の節 | — |
| 15.2 | 決定論のテスト | テストのファイル | Testing Strategy | — |
| 15.3 | 時計・実機・GPU を使わない | テストのファイル | `dola::time::testing` | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| KeyframeTypes | dola 公開の型 | 頼みと答えの型 | 1.2, 1.7, 2.3–2.6, 4.1, 4.5, 7.8 | `TimeSpan`・`TimeScale`・`EasingFunction`・`DynamicValue` (P0) | State |
| KeyframeTrack | dola 値の求め方 | 点の並びと fill-mode から値と当て具合を出す | 1.3, 1.4, 3.x, 4.2–4.4, 7.x | `interpolator::{apply_easing, lerp}` (P0) | Service |
| TimelineManager（変更） | dola 項目 | キーフレームの項目を持ち、評価を分け、つながない値を手放す | 4.6, 7.5, 7.6, 8.1, 8.4, 10.8 | KeyframeTrack (P0) | Service |
| KeyframeFacade | dola 入口 | 頼みの検査・開始・止め方・次に変わる時刻 | 1.1, 1.5, 1.6, 2.x, 5.x, 6.5–6.7, 9.x, 10.1, 10.5–10.7, 11.1–11.4, 11.7 | conflict_resolver・begin_instance・commit_instance (P0) | Service |
| DirectFacade（変更） | dola 入口 | 印で飛ばす絞り込みと引き継ぎの分岐 | 10.3, 10.4, 10.8, 10.9, 13.2 | — | Service |
| DolaRuntimeCore（変更） | dola 入口 | 乱数・最後に刻んだ時刻・種つきの作り方 | 6.4, 12.4–12.6, 13.4 | `rand` (P0) | State |
| EvaluatedValueArm（変更） | dola 公開の型 | 値の型に腕と等しさを足す | 7.8, 8.2 | KeyframeTypes (P0) | State |
| DolaAnimatorExt（変更） | wintf ECS | 3 つの口の委譲と起床の判定 | 11.5, 11.6, 13.3, 14.1–14.3 | KeyframeFacade (P0)・`tick_wake` (P0) | Service |
| Readme | 文書 | 使い方の説明 | 15.1 | — | — |

### dola 公開の型

#### KeyframeTypes（`runtime/keyframe_types.rs`）

| Field | Detail |
|-------|--------|
| Intent | キーフレームの頼み・答え・拒みの理由・次に変わる時刻の型 |
| Requirements | 1.2, 1.7, 2.3, 2.4, 2.5, 2.6, 4.1, 4.5, 7.8 |

**Responsibilities & Constraints**
- 型で表せない値を作らない: 長さと間は `TimeSpan`（負と有限でない数を持てない）、遅れは `TimeDelta`、倍率は `TimeScale`（`TimeScale::new` が 0 以下と有限でない数で `None` を返す）、回数は `NonZeroU32`。これで 2.3 の長さ・2.4 の負の長さ・2.5・2.6 はコンパイラの検査で拒む。
- 公開の型に `#[non_exhaustive]` を付けない。
- 頼みの型は `Rc` を持たない（つながない値は `DynamicValue` で渡す）。答えの型だけが `Rc<DynamicValue>` を持つ。

**Contracts**: State [x]

```rust
use std::num::NonZeroU32;
use std::ops::RangeInclusive;
use std::rc::Rc;

/// キーフレームの頼み（1 つの変数を点の並びで動かす）。
#[derive(Debug, Clone, PartialEq)]
pub struct KeyframeRequest {
    pub variable: String,
    pub points: Vec<KeyframePoint>,
    /// 点に形が無い区間の形
    pub easing: EasingFunction,
    /// 1 回の長さ（倍率を掛ける前）
    pub duration: TimeSpan,
    pub time_scale: TimeScale,
    /// 負なら途中から始まる
    pub delay: TimeDelta,
    pub iterations: IterationCount,
    pub iteration_delay: IterationDelay,
    pub fill_mode: FillMode,
    /// 数の値を収める範囲（当て具合には当てない）
    pub range: Option<RangeInclusive<f64>>,
    /// dola が意味を見ない数（印）
    pub tag: u64,
    pub start_time: TimePoint,
}

impl KeyframeRequest {
    /// 既定（easing=ease・倍率 1・遅れ 0・回数 1・間なし・fill-mode none・範囲なし・印 0）で組む。
    pub fn new(variable: impl Into<String>, points: Vec<KeyframePoint>, duration: TimeSpan, start_time: TimePoint) -> Self;
}

/// 点。割合は 0〜1。
#[derive(Debug, Clone, PartialEq)]
pub struct KeyframePoint {
    pub offset: f64,
    pub value: PointValue,
    /// この点から次の点までの区間の形。None は頼みの形
    pub easing: Option<EasingFunction>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PointValue {
    Scalar(f64),
    Pair([f64; 2]),
    Quad([f64; 4]),
    /// つながない値（点の時刻で切り替わる）
    Discrete(DynamicValue),
    /// 当てていないときの値
    Default,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IterationCount {
    Finite(NonZeroU32),
    Infinite,
}

impl Default for IterationCount {
    /// 1 回
    fn default() -> Self { Self::Finite(NonZeroU32::MIN) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IterationDelay {
    #[default]
    None,
    Fixed(TimeSpan),
    /// 最小から最大までの間で一様に無作為
    Range { min: TimeSpan, max: TimeSpan },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FillMode {
    #[default]
    None,
    Forwards,
    Backwards,
    Both,
}

/// 刻みの答え（`EvaluatedValue::Keyframe` の中身）。
#[derive(Debug, Clone)]
pub enum KeyframeSample {
    /// weight は 0 でない（0 は Unapplied にそろえる）。形の行き過ぎで 0〜1 の外にもなる
    Applied { value: SampleValue, weight: f64 },
    Unapplied,
}

#[derive(Debug, Clone)]
pub enum SampleValue {
    Scalar(f64),
    Pair([f64; 2]),
    Quad([f64; 4]),
    /// 同じ中身は同じ Rc（等しさは Rc::ptr_eq）
    Discrete(Rc<DynamicValue>),
}

/// キーフレームの頼みを拒む理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyframeRejection {
    /// 割合 0 か割合 1 の点が無い（点が空のときも）
    MissingEdgePoint,
    /// 割合が 0〜1 の外か有限でない
    OffsetOutOfRange,
    /// 点の数・値の範囲に有限でない数
    NotFinite,
    /// 間の範囲の最小が最大より大きい
    IterationDelayInverted,
    /// 値の範囲の下限が上限より大きい
    RangeInverted,
    /// default を除いた点の値の種類が揃わない
    MixedValueKinds,
    /// 文書が Object と定めた変数に数
    NotNumericVariable,
    /// 文書が数と定めた変数につながない値
    NotDiscreteVariable,
    /// 1 回目の始まりか 1 回の時間が時刻の型に収まらない
    TimeOutOfRange,
    /// 回数が無限で、1 回の時間が 100 ms 未満
    TooShortInfiniteLap { lap: TimeSpan },
    /// Never の文書の変化とぶつかった
    NeverInterrupt { group_id: u64 },
}

/// 刻んだ後の、次に値か状態が変わる時刻。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextChange {
    EveryFrame,
    At(TimePoint),
    Never,
}
```

- `KeyframeSample`・`SampleValue` の `PartialEq` は手で書く: 数は `f64` の `==`、`Discrete` は `Rc::ptr_eq`、`Unapplied` どうしは等しい。
- `IterationCount::Finite` の数が `i32::MAX` を越えるときは `i32::MAX` 回として入れる。21 億回は見た目では無限と変わらないので、拒む理由を足さない。

#### EvaluatedValueArm（`runtime/types.rs` の変更）

| Field | Detail |
|-------|--------|
| Intent | 値の型に腕を 1 つ、拒みの型に腕を 1 つ足す |
| Requirements | 7.8, 8.2, 2.9 |

```rust
pub enum EvaluatedValue {
    Float(f64),
    Integer(i64),
    Object(Rc<DynamicValue>),
    /// キーフレームの再生の値と当て具合
    Keyframe(KeyframeSample),
}

pub enum RuntimeError {
    // 今の腕はそのまま
    #[error("keyframe request rejected ({variable}): {reason:?}")]
    KeyframeRejected { variable: String, reason: KeyframeRejection },
}
```

- `PartialEq for EvaluatedValue` に `(Self::Keyframe(a), Self::Keyframe(b)) => a == b` を書く。書き忘れると購読の差分が毎回その変数を「変わった」と出す。
- キーフレームの再生は、数の変数でも `Float` を返さず、いつも `Keyframe` を返す。文書が `Integer` と定めた変数でも丸めない（丸めるかは使い手が決める）。

### dola 値の求め方

#### KeyframeTrack（`runtime/timeline_manager/keyframe.rs`）

| Field | Detail |
|-------|--------|
| Intent | 1 つの再生の点の並びと fill-mode を持ち、段階と割合から値と当て具合を出す |
| Requirements | 1.3, 1.4, 3.1–3.10, 4.2, 4.3, 4.4, 7.1–7.7, 7.9, 10.6 |

**Responsibilities & Constraints**
- 頼みの検査を通った後の値だけを持つ（検べるのは KeyframeFacade）。点は割合の昇順・同じ割合は後の点だけ（3.1, 3.2）。つながない値は開始の時に intern 済みの `Rc` で持ち、刻みのたびに引かない。
- 時刻の計算はしない。段階（Delay・Gap・Active の割合 `p`・Ended）を受け取り、値を返す。
- 当て具合が 0 になったら `Unapplied` を返す（0 の `Applied` を作らない）。負や 1 を越える当て具合はそのまま返す（3.10）。

**Contracts**: Service [x]

```rust
pub(crate) struct KeyframeBody {
    /// 1 回の長さ（倍率を掛ける前）。戻す止め方では戻す長さ
    pub duration: TimeSpan,
    pub shape: KeyframeShape,
}

pub(crate) enum KeyframeShape {
    Points(PointTrack),
    Fade(FadeTrack),
}

pub(crate) struct PointTrack {
    /// 割合の昇順。先頭は 0・最後は 1
    points: Vec<TrackPoint>,
    easing: EasingFunction,
    fill_mode: FillMode,
    range: Option<RangeInclusive<f64>>,
    /// つながない値を持つか（手放す時の目印）
    discrete: bool,
}

pub(crate) struct FadeTrack {
    value: SampleValue,
    /// 戻し始めの当て具合（0 でない）
    from_weight: f64,
    easing: EasingFunction,
}

pub(crate) enum Phase {
    Delay,
    Gap,
    /// 1 回の中の割合（0 以上 1 未満）
    Active(f64),
    Ended,
}

impl KeyframeBody {
    /// 段階の値。
    pub(crate) fn sample(&self, phase: Phase) -> KeyframeSample;
    /// つながない値を持つか。
    pub(crate) fn holds_discrete(&self) -> bool;
}

impl PointTrack {
    /// 検査を通った点から組む（並べ替えと同じ割合の後勝ちをここで行う）。
    pub(crate) fn new(points: Vec<(f64, TrackValue, Option<EasingFunction>)>, easing: EasingFunction, fill_mode: FillMode, range: Option<RangeInclusive<f64>>) -> Self;
}

/// 段階を求める（時刻はインスタンスの欄から）。
pub(crate) fn phase(instance: &StoryboardInstance, duration: TimeSpan, now: TimePoint) -> Phase;
```

**値の求め方（`Points`）**

| 段階 | 値 |
|---|---|
| Delay | `fill_mode` が `Backwards`・`Both` なら割合 0 の点（7.2）、`None`・`Forwards` なら `Unapplied`（7.1） |
| Gap | `Forwards`・`Both` なら割合 1 の点（7.3）、`None`・`Backwards` なら `Unapplied`（7.4） |
| Ended | Gap と同じ（7.5, 7.6） |
| Active(p) | `fill_mode` に関わらず下の区間の表（7.7） |

端の点を見せるとき、その点が `Default` なら `Unapplied`、値なら当て具合 1 で範囲に収めた値（7.9, 1.3）。

Active(p) では、`p` がちょうど点の割合なら、その点の値（3.6。形を通さない）。それ以外は `o_i < p < o_{i+1}` の区間 `i` で、`t = (p − o_i) ÷ (o_{i+1} − o_i)`、`e = apply_easing(t, 点 i の形か頼みの形)`（3.4, 3.5）として:

| 区間の始まり | 区間の終わり | 数（1 つ・束） | つながない値 |
|---|---|---|---|
| 値 `a` | 値 `b` | 各数を `lerp(a, b, e)`・範囲に収める・当て具合 1（3.3, 4.2） | `a`・当て具合 1（4.3） |
| `Default` | 値 `b` | `b`・当て具合 `e`（3.7） | `Unapplied`（4.4） |
| 値 `a` | `Default` | `a`・当て具合 `1 − e`（3.8） | `a`・当て具合 1（4.4） |
| `Default` | `Default` | `Unapplied`（3.9） | `Unapplied` |

- 束は形を区間ごとに 1 度だけ求め、束の全部の数に同じ `e` を使う（4.2）。
- 範囲が無ければ行き過ぎをそのまま返す（1.4）。範囲は数にだけ当て、当て具合には当てない（3.10）。範囲で収めるときは今の `TimelineEntry::value_at` と同じく比べて収める（`clamp` は使わない）。

**値の求め方（`Fade`）**

- Active(p): 値は `value` のまま、当て具合は `from_weight × (1 − e(p))`（10.6）。0 になれば `Unapplied`。
- Delay・Gap・Ended: `Unapplied`（戻す止め方は遅れも間も持たず、`fill-mode` は `none`）。

**段階の求め方 `phase`**

- `elapsed = instance.elapsed(now)`。`elapsed < 0` なら `loops_completed` で Delay か Gap。
- `0 ≤ elapsed < lap_length` なら `Active(min(forward(elapsed).ratio_of(duration), 1 未満))`。
- `elapsed ≥ lap_length`（刻む前の時刻を渡されたとき）は、最後の回なら Ended、それ以外は Gap。最後の回かどうかは `loop_count` と `loops_completed + 1` で決める。
- `duration` が 0 の再生は `lap_length` も 0 なので Active にならない。

**Implementation Notes**
- テストは兄弟の `keyframe_tests.rs`（`#[cfg(test)] #[path = "keyframe_tests.rs"] mod tests;`）。
- `lerp` は `interpolator` の私的な関数を `pub(crate)` にして使う（両端が等しいときの丸めと、差のあふれを避ける今の式）。

#### TimelineManager（`runtime/timeline_manager/mod.rs` の変更）

| Field | Detail |
|-------|--------|
| Intent | キーフレームの項目を今の項目の表に入れ、評価の入口を分ける |
| Requirements | 4.6, 7.5, 7.6, 8.1, 8.4, 10.8 |

**Responsibilities & Constraints**
- `TimelineEntry` に欄 `keyframe: Option<Box<KeyframeBody>>` を 1 つ足す。キーフレームの項目の `segments` は空にする。
- `evaluate`: キーフレームの項目は「始まった」扱い（候補の鍵は `(true, group_id)`）で、値は `body.sample(phase(instance, body.duration, now))`。始まっていない直接の変化を候補から外す今の分岐は、キーフレームの項目には効かない（遅れの間も値か `Unapplied` を出す。8.4）。
- `evaluate_started_entry`: キーフレームの項目ならいつも `Some(sample)` を返す。直接の変化の見積もり（`plan_conflicts`）はこの値を書き、`start_direct` はこの値から出発点を決める（10.8）。
- `collect_final_values`: キーフレームの項目なら `body.sample(Phase::Ended)`（7.5, 7.6）。
- `evaluate_all_for_group`・`collect_current_segment_final_values` はキーフレームの項目では `segments` が空なので何も返さない。この 2 つは文書の変化の始末でだけ呼ばれ、キーフレームの再生は印つきなので呼ばれない。
- 足す関数:

```rust
impl TimelineManager {
    /// キーフレームの項目を 1 つ入れる。
    pub(crate) fn insert_keyframe_entry(&mut self, group_id: u64, variable: &str, body: KeyframeBody);
    /// キーフレームの項目を持つ group_id。
    pub(crate) fn keyframe_group_ids(&self) -> impl Iterator<Item = u64> + '_;
    /// つながない値を intern して Rc を返す（開始の時に 1 度だけ）。
    pub(crate) fn intern(&mut self, value: &DynamicValue) -> Rc<DynamicValue>;
}
```

- `remove_entries`・`remove_variable_entry`・`evaluate` の取り残しの除き方で、`holds_discrete()` の項目を除いたら `release_unused_intern_values()` を呼ぶ（4.6）。持つ値の表と購読の表が持つ `Rc` は残るので、配信中の値の `Rc` は変わらず、偽の差分は出ない。
- `value_time`・`entry_started`・`evaluate_segments` は変えない（13.4）。

### dola 入口

#### KeyframeFacade（`runtime/facade_keyframe.rs`）

| Field | Detail |
|-------|--------|
| Intent | キーフレームの口 4 つと頼みの検査 |
| Requirements | 1.1, 1.5, 1.6, 2.1–2.9, 5.1–5.6, 6.5–6.7, 9.1–9.3, 10.1, 10.5–10.7, 10.10, 11.1–11.4, 11.7 |

**Dependencies**
- Outbound: `conflict_resolver::plan_conflicts`（割り込みの見積もり, P0）・`DolaRuntime::begin_instance`／`commit_instance`／`cancel`（P0）・`TimelineManager`（P0）・`SubscriptionManager::record_value`／`held_value`（P0）

**Contracts**: Service [x]

```rust
impl DolaRuntime {
    /// キーフレームの再生を始める（文書を読み込んでいなくてよい）。拒むときは何も変えずに Err。
    pub fn start_keyframe(&mut self, request: KeyframeRequest) -> Result<StartResult, RuntimeError>;

    /// 変数のキーフレームの再生（戻す止め方を含む）を終え、変数を当てていないにする。
    pub fn stop_keyframe(&mut self, variable: &str);

    /// 時刻 at の値を持ったまま、当て具合を length と形（None は ease）で 0 へ下げてから当てていないにする。
    /// tag は戻しに付ける印（戻しを始めた側の印。印で飛ばす頼みで終わりの姿へ飛ばせる）。
    pub fn fade_keyframe(&mut self, variable: &str, at: TimePoint, length: TimeSpan, easing: Option<EasingFunction>, tag: u64);

    /// 最後に刻んだ時刻の後で、次に値か状態が変わる時刻。
    pub fn next_change(&self) -> NextChange;
}
```

**`start_keyframe`**
- Preconditions: 無し（文書の有無を問わない。1.5）。
- 検査（最初に当たった理由で `RuntimeError::KeyframeRejected { variable, reason }`。2.9）:
  1. 割合 0 の点と割合 1 の点がある（2.1）。割合が有限で 0〜1 の中（2.2）。
  2. 点の数（`Scalar`・`Pair`・`Quad` の全部の数）と値の範囲の両端が有限（2.3）。
  3. `Default` を除いた点の値の種類が全部同じ（2.7）。
  4. 文書が `Object` と定めた変数に数、数（`Float`・`Integer`）と定めた変数につながない値を渡していない（2.8）。文書が無いか定めていなければ問わない。
  5. 間の範囲 `min ≤ max`（2.4）。値の範囲 `start ≤ end`（2.4）。
  6. `first_start = start_time.checked_add_delta(delay)` と `lap = time_scale.first_reaching(duration を TimeDelta にした値)`（`Option<TimeDelta>` を返す）が型に収まる（`None` なら `TimeOutOfRange`）。
  7. 回数が無限なら `lap ≥ MIN_LOOP_DURATION`（100 ms）。長さ 0 の無限も拒む。比べに間を含めない（9.1, 9.2）。記録は書かない（9.3）。
  8. `plan_conflicts(&[variable], start_time, …)` が `NeverConflict` なら `NeverInterrupt { group_id }`（10.10）。
- 入れ方: 回数が有限で `lap == 0` なら間を外す（5.6）。`CompiledStoryboard { timelines: 空, time_scale, loop_count, interruption_policy: Trim, loop_offset, total_base_duration: duration, triggers: 空 }` を組む。間は `IterationDelay::Fixed(g)` を `LoopOffset::Range(LoopOffsetRange { min: g, max: g, easing: linear })`、`Range { min, max }` を同じ形の `min`・`max` にする（`LoopOffset::Scalar` は 0〜max の無作為なので使わない）。`loop_count` は `Finite(n)` → `n`（`i32::MAX` で止める）・`Infinite` → -1。
- `begin_instance("", &compiled, first_start, lap, Some(tag), plan)` → つながない値を intern して `KeyframeBody { duration, shape: Points(..) }` を組む → `insert_keyframe_entry` → `commit_instance`。
- Postconditions: `StartResult { group_id, end_time, affected_group_ids }`。`end_time` は `begin_instance` が `planned_end` で求めた値（6.5, 6.6, 6.7）。間を外した長さ 0 の再生では `planned_end` が 1 回目の始まりを返す。拒んだ頼みは group_id を使わない。
- 同じ変数を動かしている前の再生（キーフレーム・直接の変化）は見積もりの `Cut` で終わり、文書の変化はその割り込みの方針で終わる（10.1, 10.2, 10.10）。

**`stop_keyframe`**（10.5）
- その変数にキーフレームの項目があれば、その group を `cancel` する（キーフレームの再生は変数を 1 つしか持たない）。
- 項目があったとき、または持つ値が `EvaluatedValue::Keyframe` のとき（`forwards` で終わった後の値を含む。7.5）、`record_value(variable, Keyframe(Unapplied))` を書く。
- 直接の変化と文書の変化が動かしている変数・持つ値が `Keyframe` でない変数には何もしない。

**`fade_keyframe`**（10.6, 10.7）
- 元の値: キーフレームの項目があればその時刻の `evaluate_started_entry(at)`、無ければ持つ値が `Keyframe` ならそれ。どちらも無ければ何もしない。
- 元の値が `Unapplied` か `length == 0` なら `stop_keyframe` と同じ（10.7）。
- それ以外は `plan_conflicts(&[variable], at)` で元の再生を `Cut` し、`begin_instance("", 1 回・間なし・長さ length, at, length, Some(印), plan)` → `KeyframeBody { duration: length, shape: Fade { value, from_weight, easing: easing か ease } }` を入れる。印は呼び手が渡した `tag`（戻しを始めた台本の印。文法 6 章の「読み手が台本を先へ進めたら、その台本が始めた終わりのある変化を終わりの姿へ飛ばす」に合う）。戻している間はほかの再生と同じく次の頼み・`stop_keyframe`・印で飛ばす頼みで終わる。

**`next_change`**（11.1–11.4, 11.7）
- `last_tick` が無く、インスタンスが 1 つでもあれば `EveryFrame`。インスタンスが無ければ `Never`。
- インスタンスごとに: キーフレームでない（`keyframe_group_ids` に無い）か、一時停止中なら `EveryFrame`（今の `has_instances` と同じ条件。11.6）。キーフレームなら `phase(instance, body.duration, last_tick)` が Active なら `EveryFrame`、Delay・Gap なら `At(loop_start + pause_accumulated)`（11.2, 11.7）。`finish_deadline` があれば `At` の候補に入れる。
- 1 つでも `EveryFrame` なら `EveryFrame`、それ以外は `At` の最小、何も無ければ `Never`（11.4）。
- 1 回の途中で、点の並びがつながない値（と `default` の点）だけなら、区間の途中で値も当て具合も変わらないので、次の点の時刻（`loop_start + pause_accumulated + 次の点の割合までの時間`）を `At` で答える。数の値の 1 回の途中は、`steps()` の形でも `EveryFrame`（11.3）。

**Implementation Notes**
- テストは兄弟の 3 ファイル（`facade_keyframe_tests.rs`・`facade_keyframe_stop_tests.rs`・`facade_keyframe_wake_tests.rs`）を `#[path]` で置く。
- `facade.rs` の `begin_instance`・`commit_instance`・`cancel` は同じ `impl DolaRuntime` の子モジュールから呼べる（`facade_direct.rs` と同じ）。

#### DirectFacade（`runtime/facade_direct.rs` の変更）

| Field | Detail |
|-------|--------|
| Intent | 印で飛ばす頼みで無限の再生を外し、直接の変化の出発点にキーフレームの値を読む |
| Requirements | 10.3, 10.4, 10.8, 10.9, 13.1, 13.2 |

- `conclude_tagged`: 絞り込みを `inst.direct_tag == Some(tag) && inst.loop_count != -1` にする。直接の変化の `loop_count` はいつも 1 なので、直接の変化の振る舞いは変わらない（13.2）。返す数は終えた数（無限の再生を含まない）。
- `number`: `Keyframe(Applied { value: Scalar(v), weight })` で `weight == 1.0` のときだけ `Some(v)`。それ以外の `Keyframe`（当て具合が 1 でない・束・つながない値・`Unapplied`）は `None` で、`start_direct` は今の `NoStartValue` で拒む（10.9）。拒むのは見積もりを当てる前なので、キーフレームの再生は続く。
- `stop_variable`: 止める項目がキーフレームの項目のときだけ、終えた後の持つ値に `Keyframe(Unapplied)` を書く分岐を足す（その時刻の値を持ち続ける止め方は作らない）。直接の変化と文書の変化の分岐は変えない（13.2）。同じウェーブの `window-timed-directives` が変数の名前で `stop_variable` を呼んでも、キーフレームの値が当たったまま残らない。

#### DolaRuntimeCore（`runtime/facade.rs` の変更）

| Field | Detail |
|-------|--------|
| Intent | 乱数を 1 つ持ち、最後に刻んだ時刻を覚える |
| Requirements | 6.4, 12.4, 12.5, 12.6, 13.4 |

```rust
pub struct DolaRuntime {
    // 今の欄はそのまま
    rng: rand::rngs::SmallRng,
    last_tick: Option<TimePoint>,
}

impl DolaRuntime {
    /// 実行ごとに違う乱数で作る。
    pub fn new() -> Self; // rng: rand::make_rng::<SmallRng>()
    /// 種を与えて作る（同じ種・同じ頼み・同じ刻みの時刻なら同じ間の長さ）。
    pub fn with_seed(seed: u64) -> Self; // rng: SmallRng::seed_from_u64(seed)
}
```

- `update_internal` の `let mut rng = rand::rng();` を消し、`process_loop_ends` は引数の乱数の代わりに `self.rng` を使う。文書の再生の間もこの乱数から選ぶ（12.4）。`generate_delay` の式は変えないので、選ぶ長さの分布は変わらない（13.4）。
- `tick(now)` は `last_tick = Some(now)` を書く。
- `has_instances` は残す（今のテストが使う）。

### wintf ECS

#### DolaAnimatorExt（`crates/wintf/src/ecs/dola/mod.rs` の変更）

| Field | Detail |
|-------|--------|
| Intent | 3 つの口を委譲し、待つだけのキーフレームで毎フレームの起床を止める |
| Requirements | 11.5, 11.6, 13.3, 14.1, 14.2, 14.3 |

```rust
impl DolaAnimator {
    /// キーフレームの再生を始める。結果に依らず次の画面更新を予約する。
    pub fn start_keyframe(&mut self, request: KeyframeRequest) -> Result<StartResult, RuntimeError>;
    /// キーフレームの再生を止めて当てていないにする。次の画面更新を予約する。
    pub fn stop_keyframe(&mut self, variable: &str);
    /// 当て具合を下げて戻す。次の画面更新を予約する。
    pub fn fade_keyframe(&mut self, variable: &str, at: dola::TimePoint, length: dola::TimeSpan, easing: Option<dola::EasingFunction>, tag: u64);
}
```

- 3 つとも `self.runtime` へ委譲し、結果に依らず `tick_wake::mark(ANIM)` を立てる（14.2）。
- `tick_all`: `active |= animator.runtime().has_instances();` を次に替える（11.5, 11.6）。

```rust
match animator.runtime().next_change() {
    NextChange::EveryFrame => active = true,
    NextChange::At(t) => tick_wake::arm_deadline(t),
    NextChange::Never => {}
}
```

- 変化かトリガーがある刻みで `ANIM` を立てる今の条件は残す。待ちに入った刻み（値が `Unapplied` へ変わる刻み）は 1 度だけ `ANIM` を立て、次の刻みから締め切りだけを預ける。
- 今の 4 つの口（`start_direct`・`conclude_tagged`・`stop_variable`・`value`）は変えない（13.3）。
- モジュールの説明（`//!` の「中身に触る口」）と `unsafe impl Send` の SAFETY の注記の口の一覧に `start_keyframe`・`stop_keyframe`・`fade_keyframe` を足す。返す値の中の `Rc` に `EvaluatedValue::Keyframe` の `SampleValue::Discrete` が加わることも注記の限界に書く。
- 同じフレームで始めた再生は、今の `tick_dola_animators_in_world` で同じフレームの値を読める（14.3）。

## Data Models

### Domain Model

- **再生** = 印つきの `StoryboardInstance`（時刻の状態）＋変数 1 つの `TimelineEntry`（`keyframe: Some(KeyframeBody)`）。group_id で結ばれ、どちらも再生が終わると除かれる。
- **持つ値** = `SubscriptionManager` の `held_values`（と購読中なら `last_values`）。終わった後の `forwards` の値・止めた後の `Unapplied` はここに残り、次の再生か直接の変化が書くまで変わらない。
- 不変条件:
  - キーフレームの項目を持つ group は、項目をちょうど 1 つ持つ。
  - `KeyframeSample::Applied` の `weight` は 0 でない。
  - `PointTrack::points` は割合の昇順で、先頭の割合は 0・最後は 1・同じ割合は無い。
  - `SampleValue::Discrete` の `Rc` は intern の表の `Rc` と同じ物。

### 時刻の対応

| 頼みの欄 | インスタンスの欄 |
|---|---|
| `start_time + delay` | `loop_start`（初期値） |
| `duration ÷ time_scale` | `lap_length`（`first_reaching`） |
| `time_scale` | `time_scale` |
| `iterations` | `loop_count`（1・n・-1） |
| `iteration_delay` | `loop_offset_min`・`loop_offset_max`・`loop_offset_easing`（linear） |
| `tag` | `direct_tag = Some(tag)` |
| （固定） | `interruption_policy = Trim`・`trigger_states` 空 |

## Error Handling

### Error Strategy

- 頼みの誤りは `RuntimeError::KeyframeRejected { variable, reason }` で返し、何も変えない。dola は記録を書かない（9.3）。呼び手（`keyframe-definition` ほか）が記録を書く。
- 止め方の口と `next_change` は失敗しない（相手が無ければ何もしない）。
- 型で表せない誤り（負の長さ・0 以下の倍率・0 回）は、呼び手が型を組めないのでコンパイル時か `TimeScale::new` の `None` で止まる。

### Error Categories and Responses

| 理由 | 起きる時 | 呼び手の扱い |
|---|---|---|
| `MissingEdgePoint`・`OffsetOutOfRange`・`NotFinite`・`MixedValueKinds`・`IterationDelayInverted`・`RangeInverted` | 定義の誤り | 記録を書き、その動きだけ使わない |
| `NotNumericVariable`・`NotDiscreteVariable` | 文書の型と食い違う | 同上 |
| `TooShortInfiniteLap { lap }` | 無限で 1 回の時間が 100 ms 未満 | 1 回の時間を記録に書く |
| `TimeOutOfRange` | 時刻の型に収まらない遅れ・長さ | 同上 |
| `NeverInterrupt { group_id }` | Never の文書の変化が同じ変数を動かしている | 同上 |
| `DirectRejected { NoStartValue }` | 当て具合 1 でないキーフレームへ出発点を省いた直接の変化 | すぐ戻す止め方を使う |

## Testing Strategy

テストは全部、時刻を `dola::time::testing::{at_ms, ms}` で組み、乱数は `DolaRuntime::with_seed` で決め、Windows の時計・実機・GPU を使わない（15.3）。今のテストのファイルは書き換えない（13.6）。

### Unit Tests（`timeline_manager/keyframe_tests.rs`）

- 並べ替えと後勝ち: 渡した順が逆の点と同じ割合の 2 点で、値が割合の順と後の点で決まる（3.1, 3.2）。
- 区間の形: 点の形・頼みの形の順に効き、割合 1 の点の形を使わない。点の割合ちょうどで形を通さずその点の値（3.4, 3.5, 3.6）。
- `default` の点: 始まりだけ・終わりだけ・両端の 3 通りで値と当て具合（3.7, 3.8, 3.9）。`back` の形で当て具合が 0〜1 の外へ出て、範囲を当て具合に当てない（3.10）。当て具合 0 が `Unapplied` になる。
- 束: 2 つと 4 つの数が同じ `e` で動き、範囲で全部の数が収まる。束の `default` の点（1.3, 1.4, 4.2, 4.5）。
- つながない値: 区間が 2 つ以上の並びで、点の割合ちょうどで切り替わり、`default` の点の区間が `Unapplied`（4.3, 4.4）。
- `fill-mode` の 4 つ × Delay・Gap・Ended の 12 通りと、端の点が `default` のとき（7.1–7.6, 7.9）。戻す止め方の当て具合（10.6）。

### Integration Tests（`facade_keyframe_tests.rs`）

- 正の遅れと負の遅れ: 頼みの始まりと同じ時刻の刻みで遅れの間の状態か途中の値が出る（5.3, 5.4, 8.4）。負の遅れが全体を越えると最初の刻みで終わった後の状態（5.5）。
- 回数と間: 固定の間の終わりの時刻と `end_time` の式（6.3, 6.5）。範囲の間を種で決め、同じ種で 2 回走らせて同じ値の列（6.4, 12.5）。負の遅れで範囲の間を過去の分まで最初の刻みで選ぶ。範囲の間で回数 2 以上の `end_time` が `None`（6.7）。
- 長さ 0 の回: 回数 3・間 1 秒で、1 回目の始まりの刻みで終わった後の状態になり `end_time` が 1 回目の始まり（5.6, 6.6）。
- 刻みが複数の回と間をまたぐ: 1 回の刻みで数回先へ飛び、値がその時刻の値（12.2, 12.3）。
- つながない値を周回つきで刻み、点の時刻ちょうどの刻みで切り替わる。再生が終わった後に intern の表が伸びない（4.3, 4.6）。
- 拒み: 2.1〜2.8 と 9.1・9.2 の各理由と、拒んだときに今の再生・持つ値・group_id の採番が変わらない（2.9）。文書なしで始まる（1.5）。既定の値（1.7）。

### Integration Tests（`facade_keyframe_stop_tests.rs`）

- 始め直し: 同じ変数へ 2 つ目の頼みで頭から、別の変数の再生は続く（10.1, 10.2）。
- 印で飛ばす: 有限は終わった後の状態へ、無限は続き、返す数に入らない（10.3, 10.4）。今の直接の変化の `conclude_tagged` の結果が変わらない（13.2）。
- すぐ戻す止め方: 途中・間の間・`forwards` で終わった後に `Unapplied`。直接の変化が動かす変数には何もしない（10.5）。
- 今の `stop_variable` をキーフレームの再生に使うと `Unapplied` になり、直接の変化に使ったときの結果は今と同じ（13.2）。
- 戻す止め方: その時刻の値と当て具合から長さと形（省けば `ease`）で 0 へ、長さの後に `Unapplied`。当てていない時と長さ 0 ならすぐ（10.6, 10.7）。
- 直接の変化への引き継ぎ: 当て具合 1 の途中から出発点を省いた直接の変化が始まる。`default` の区間の途中では `NoStartValue` で拒み、キーフレームが続く（10.8, 10.9）。
- 文書の変化とのぶつかり: Never の文書の変化で拒み、Trim の文書の変化がキーフレームを切る（10.10）。

### Integration Tests（`facade_keyframe_wake_tests.rs`）

- 遅れの間・間の間で `At(待ちの終わり)` を正確に、途中と戻している間は `EveryFrame`、終わった後は `Never`（11.1–11.4, 11.7）。複数の再生で最も早い時刻。
- つながない値だけの並びの 1 回の途中で、次の点の時刻を `At` で答える。数の値の `steps()` の途中は `EveryFrame`。
- 直接の変化と文書の再生が生きている間は `EveryFrame`（11.6）。
- 違う種の 2 つの `with_seed` で範囲の間の長さが違う（12.4）。種を与えない `new()` は `rand::make_rng` で作ることをコードで確かめ、乱数の値を比べるテストは置かない（12.6。結果が実行ごとに変わるテストを作らない）。

### wintf Tests（`crates/wintf/src/ecs/dola/keyframe_tests.rs`）

- 3 つの口が dola と同じ結果を返し、拒んでも `ANIM` を立てる（14.1, 14.2）。
- 間を待つだけのキーフレームの刻みは `ANIM` を立てず、締め切りを次の回の始まりに預ける（`tick_wake::take` の `deadline_due` で確かめる）（11.5）。
- フレームの途中で始めて `tick_dola_animators_in_world` で同じフレームの値を読む（14.3）。
- 今の `anim_wake_tests.rs` と `direct_tests.rs` は書き換えずに通る（11.6, 13.3）。
- `ANIM` が立たないことを確かめるテストは、今の起床のテストと同じく `TICK_WAKE_TEST_LOCK` を取ってから走らせる（ほかのテストの旗が混ざらないように）。

## Performance & Scalability

- 刻みごとの仕事はキーフレームの再生ごとに区間の探索 1 回（点の数に比例）と形の評価 1 回。束の数ごとに形を求め直さない。
- 待つだけの再生は `next_change` が `At` を返すので、まばたき（1 回 150 ms・間 2〜6 秒）の間はフレームを起こさない。
- 負の遅れや時刻の飛びで多くの回を一度に進める重さは、今の `process_loops` の注と同じ（無限は 100 ms の下限で回数に上限がある）。

## 設計の議論で決めたこと

1. **今の `stop_variable` をキーフレームの再生に使ったとき**: 「当てていない」にする分岐を足す（DirectFacade）。直接の変化と文書の変化の振る舞いは変えない。README では、キーフレームには `stop_keyframe`・`fade_keyframe` を使うと書く。
2. **戻す止め方の印**: `fade_keyframe` が引数 `tag` で受ける。呼び手は戻しを始めた側の印を渡す。
3. **1 回の途中の次に変わる時刻**: つながない値だけの並びは次の点の時刻を `At` で答える。数の値の `steps()` は `EveryFrame`。
4. **`i32::MAX` を越える回数**: `i32::MAX` 回として入れる。
5. **刻んでいない回の終わりを越えた時刻を渡されたとき**（直接の変化の出発点・`fade_keyframe` の `at`）: その回が終わった直後の状態（最後の回なら終わった後、それ以外は間の間）として扱う。間の長さはまだ選んでいないので、間を越えた先の回の値は求めない。刻みの値はいつも正確。
6. **当て具合 0**: いつも「当てていない」にそろえる。`steps()` の形で `default` の点から始まる区間は、段が上がるまで「当てていない」になる。
7. **文書が `Integer` と定めた変数**: キーフレームの数を丸めない（いつも `f64`）。
8. **拒みの理由 `TimeOutOfRange`**: 1 回目の始まり（頼みの始まり＋遅れ）か 1 回の時間が時刻の型に収まらないときに拒む。今の直接の口は長さを 0 に丸めるが、キーフレームでは拒む。

## Supporting References

- 文法: `doc/keyframe-grammar.md` 2 章（表と「動いていない間の値」）・6 章（割り込みと終わり方）。
- ギャップ分析と決めごとの経緯: `research.md`。
