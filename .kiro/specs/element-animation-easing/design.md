# 設計: element-animation-easing

## Overview

**目的**: dola に CSS のイージング関数（名前の 5 語・`step-start`・`step-end`・`cubic-bezier`・`steps`・`linear()`）の式と、CSS の書き方の文字列から形を得る読み手 1 つを足し、実行時の値から変化を始める・印で選んで終わりの値にする・変数の名前で止める・値を読むの 4 つの口を足す。wintf の `DolaAnimator` からそれらを呼べるようにし、フレームの処理の途中から呼べる刻みを出す。

**使い手**: 後に続く `window-timed-directives`（台本の `--easing` と時間つきの窓の指令）・`text-reveal-dance`・`shell-multi-compose`・`currentghost-property-others`。どれもこの spec の形と口だけを使い、補間の式や経過時間の計算を areka の側に書かない。crates.io の dola の利用者も同じ口を使う。

**変えること**: 今の dola は、文書に名前で載ったストーリーボードからしか変化を始められず、値は購読中の変数についてだけ覚える。この設計は、今のストーリーボードの実行の機械（区間の評価・値域・割り込みの始末・自然の終わり・購読の差分）をそのまま使い、1 区間の `CompiledStoryboard` を手で組んで流す道と、変数の名前で値を覚える表を足す。文書の変化の振る舞いは変えない。

### Goals
- CSS Easing Functions（Level 1・Level 2）どおりの値を返す形の型 `CssEasing` と、読み手（`FromStr`）・書き戻し（`Display`）を dola に置く。
- 4 つの口（`start_direct`・`conclude_tagged`・`stop_variable`・`value`）を `DolaRuntime` に足し、`DolaAnimator` から同じ名前で呼べるようにする。
- 時刻を外から渡す決定論のテストで、要件 1〜8 の振る舞いを固定する。

### Non-Goals
- 台本の `--easing`・時間つきの窓の指令・窓の値へ書く係・早送りでどの印をいつ終えるかの決め（`window-timed-directives`）。
- pattern定義のコマ間をつなぐ書き方・element を名指しして動かすこと・回転・`currentghost.*` の途中の値。
- スプリング・パスに沿う動き・3 つ以上のキーフレームをつなぐ書き方。
- dola の今ある 31 語の曲線を直すこと・見本集の名前（`easeOutBack` など）を受けること。

## Boundary Commitments

### This Spec Owns
- CSS の形の型 `CssEasing`（欄は非公開）と、その式・読み手・書き戻し・誤りの型 `CssParseError`。
- `EasingFunction` の 3 つ目の腕 `Css(CssEasing)` と、文書での CSS の文字列の読み書き。
- `EasingFunction::evaluate`（走らせる仕組みを通さない直接の評価の入口）。
- 直接の変化の頼みの型（`DirectRequest`・`DirectTarget`）と、拒む理由の型（`DirectRejection`）。
- `DolaRuntime` の 4 つの口と、それを支える「変数の名前で値を覚える表」・インスタンスの印の欄・変数単位の割り込みと止め。
- `DolaAnimator` の 5 つの委譲の口（4 つの口と購読）・起床の旗・`tick_dola_animators_in_world`。
- dola の README の CSS の形と 4 つの口の節。

### Out of Boundary
- 台本・定義ファイル・ukadoc の書き方（`--easing` の名前・包み方・読めない値の扱いを含む）。
- 窓の位置・不透明度・倍率へ値を書くこと、areka の `frame_system` へ刻みを組み込むこと（使い手の spec）。
- 早送り・クリックでどの印を終えるかの方針（使い手の spec）。印の数の意味は dola が見ない。
- 文書の変化（今のストーリーボード）の割り込みの方針・単位・Conclude の値の出し方。
- `Cargo.toml`・`Cargo.lock`・ワークスペースの依存。
- wintf の `ecs/mod.rs` の再公開の行（新しい刻む関数は `wintf::ecs::dola::` から引く）。

### Allowed Dependencies
- dola: 標準ライブラリと、今ある `serde`・`thiserror`・`interpolation`・`rand` だけ。新しい式・読み手・口は OS に依らない純粋なコードで書く（Windows だけの `windows-core` を使わない）。
- wintf: `dola` の公開の口・`bevy_ecs` の `World`／`Query`・`crate::ecs::world::tick_wake`・`crate::ecs::graphics::FrameTime`・`tracing`。
- 依存の向き: `css_easing`（形・読み手）→ `easing`（`EasingFunction`）→ `runtime`（評価・実行）→ wintf `ecs::dola`。`css_easing` は `runtime` を引かない。

### Revalidation Triggers
- `CssEasing` の読み手が受ける書き方・誤りの種類（`CssParseErrorKind`）・書き戻しの形が変わったとき（`window-timed-directives` の `--easing` の読み）。
- 4 つの口の引数・返り値・出発点の決まり・割り込みの単位が変わったとき（全部の使い手）。
- `DolaAnimator` の口の名前・起床の旗の立ち方・`tick_dola_animators_in_world` の置き場の決まりが変わったとき（areka の毎フレームの処理）。
- `EasingFunction`・`RuntimeError` の腕が増減したとき（網羅の `match` をコンパイラが見張る。dola の使い手は areka だけで、外の利用者への破壊的な変更は気にしない）。

## Architecture

### Existing Architecture Analysis

- 形の評価の入口は `apply_easing`（`runtime/interpolator/mod.rs`・`pub(super)`）1 つで、文書の区間の補間とループの待ちの長さの両方が通る。CSS の形はここへ腕を 1 本足せば両方へ流れる。
- `start_internal`（`runtime/facade.rs`）は、前半で文書から引いてコンパイルし、後半でコンパイル済みの値だけを使ってインスタンスを作り、割り込みを始末し、項目を入れる。後半は文書に依らない。
- 1 区間の値は区間の時刻・出発点・終わりの値・形と、刻んだ時刻だけで決まる（`timeline_manager` の `evaluate_segments`）。長さ 0 の区間は終わりの値を出し、値域（`min_value`・`max_value`）へ収める働きが在る。自然の終わりは `process_loop_ends` が `time >= lap_end` で Conclude し、終わりの値は形を進み具合 1 で評価した値になる。
- 割り込み（`conflict_resolver`）は group_id 単位で、方針ごとに残す値を決め、`SubscriptionManager` の `force_update_last_values` へ書く。`Never` は何かを終える前に全体を拒む。
- 値を覚えるのは購読中の変数の `last_values`（id で引く）だけで、購読を解くと消える。
- wintf の `DolaAnimator` は `DolaRuntime` を包む Component で、中身に触る口はすべて `&mut self`（`unsafe impl Send/Sync` の根拠）。`tick_dola_animators` はどのスケジュールにも載っていない。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Caller[呼び手 使い手の spec]
    subgraph wintf
        Animator[DolaAnimator]
        TickWorld[tick_dola_animators_in_world]
        Wake[tick_wake ANIM]
    end
    subgraph dola
        Css[css_easing 形と読み手]
        Easing[EasingFunction]
        Runtime[DolaRuntime]
        Direct[facade_direct 4 つの口]
        Resolver[conflict_resolver]
        Timeline[TimelineManager]
        Held[SubscriptionManager 持つ値の表]
        Interp[interpolator apply_easing]
    end
    Caller --> Animator
    Caller --> TickWorld
    Caller --> Css
    Animator --> Direct
    Animator --> Wake
    TickWorld --> Animator
    Direct --> Runtime
    Runtime --> Resolver
    Runtime --> Timeline
    Runtime --> Held
    Resolver --> Timeline
    Resolver --> Held
    Timeline --> Interp
    Interp --> Easing
    Easing --> Css
```

**Architecture Integration**:
- 選んだ形: 今の実行の機械を使い回し、直接の変化を「1 区間・1 周・印つきのインスタンス」として流す（research.md 7.2 の案 C＝案 A を基に、直接の変化どうしの割り込みだけ変数単位）。
- 持ち分の分け方: 形と読み手は `css_easing` が閉じて持ち、実行の側は `EasingFunction` を通してしか形を見ない。4 つの口は `facade.rs` の子のファイル `facade_direct.rs` が持ち、値を覚える表は `SubscriptionManager` が持つ（「強制で書く値」はもう全部ここを通っている）。
- 残す流儀: `apply_easing` 1 つの入口・`TimelineManager` の評価の決まり・`conflict_resolver` の方針ごとの値・`DolaAnimator` の `&mut self` の口・兄弟ファイルのテスト。
- 新しいものが要る理由: `CssEasing`（CSS の形は今の型に無い）・`facade_direct.rs`（`facade.rs` を 1,000 行の内に保つ）・持つ値の表（要件 4.4・7.4 の「購読の有無に依らず」）。
- steering との合い方: dola は OS に依らない（`tech.md`）・時刻は正確に扱う（更新が遅れたら刻んだ時刻の値を出す）・失敗は誤りの値で返す（`logging.md` の「記録は呼び手の境目」）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 形・読み手 | Rust 2024・標準ライブラリだけ | `CssEasing` の式・字句の読み・書き戻し | 依存を足さない（10.1） |
| 文書の読み書き | `serde` 1（今ある）・任意の機能 `toml` | 文書の形の欄で CSS の文字列を読み書き | `try_from`／`into` の表し方の型を挟む |
| 実行 | dola の `runtime`（今ある） | 直接の変化を今のインスタンスとして流す | 新しいクレートは無い |
| ECS | `bevy_ecs` 0.20（今ある） | `DolaAnimator` の口と `&mut World` の刻む関数 | wintf の `Cargo.toml` は変えない |

## File Structure Plan

### Directory Structure
```
crates/dola/src/
├── css_easing/                  # 新: CSS の形（OS に依らない純粋なコード）
│   ├── mod.rs                   # CssEasing（欄は非公開）・式（evaluate）・書き戻し（Display）・FromStr
│   ├── parse.rs                 # 読み手（字句と構文）・CssParseError・CssParseErrorKind
│   ├── tests.rs                 # 式・書き戻しの往復のテスト
│   └── parse_tests.rs           # 読み手の受ける書き方と誤りの全種類のテスト
├── runtime/
│   ├── facade_direct.rs         # 新: DolaRuntime の 4 つの口（facade の子のモジュール）
│   └── facade_direct_tests.rs   # 新: 4 つの口の決定論のテスト
crates/wintf/src/ecs/dola/
└── direct_tests.rs              # 新: 委譲の口・起床の旗・同じフレームの読み取りのテスト
```

### Modified Files
- `crates/dola/src/lib.rs` — `mod css_easing;` と `pub use css_easing::{CssEasing, CssParseError, CssParseErrorKind};`。
- `crates/dola/src/easing.rs` — `EasingFunction::Css(CssEasing)` の腕。serde を `#[serde(try_from = "EasingRepr", into = "EasingRepr")]` にし、非公開の `EasingRepr`（`untagged`: `Named(EasingName)`・`Parametric(ParametricEasing)`・`Css(String)` の順）を同じファイルに置く。
- `crates/dola/src/runtime/interpolator/mod.rs` — `apply_easing` に `Css` の腕を足し `pub(crate)` にする。`impl EasingFunction { pub fn evaluate }` を置く。
- `crates/dola/src/runtime/types.rs` — `DirectRequest`・`DirectTarget`・`DirectRejection` と `RuntimeError::DirectRejected`。
- `crates/dola/src/runtime/mod.rs` — 上の 3 つの型の再公開。
- `crates/dola/src/runtime/facade.rs` — `start_internal` の後半を `begin_instance`（インスタンスを入れて割り込みを始末する）と `commit_instance`（項目・トリガーを入れて Playing にする）に割る。`update_internal` で項目を持つ全部の変数を評価して持つ値の表へ書く。`conclude_internal` が持つ値の表へも書く。`#[path = "facade_direct.rs"] mod direct;`。
- `crates/dola/src/runtime/instance_manager/mod.rs` — `StoryboardInstance.direct_tag: Option<u64>`（`None`＝文書の変化、`Some(印)`＝直接の変化）。
- `crates/dola/src/runtime/conflict_resolver.rs` — 始末を `plan_conflicts`（見積もり・状態を変えない）と `apply_plan`（適用）に割る。直接の変化への割り込みを変数単位にする。値を書くのを `SubscriptionManager::record_values` にする。
- `crates/dola/src/runtime/timeline_manager/mod.rs` — `remove_variable_entry`・`has_entries`（テスト専用を外す）・`has_live_entry`・`variable_names`。`evaluate` で、始まっていない直接の変化の項目を飛ばす。
- `crates/dola/src/runtime/subscription_manager/mod.rs` — 持つ値の表 `held_values: HashMap<String, EvaluatedValue>` と `record_values`・`record_value`・`held_value`。
- `crates/dola/src/validate/rules.rs` — `validate_easing_numbers` に `Css(_)` の腕（上限の検査は無し）。
- `crates/dola/README.md` — CSS の形の語彙・今ある 1 次元のベジェとの違い・4 つの口・直接の変化の時刻と出発点の決まり（未来の始まりの時刻では、始まるまで前の値のまま止まること）。
- `crates/wintf/src/ecs/dola/mod.rs` — 委譲の口 5 つ・`tick_dola_animators_in_world`・刻みの共通の内部関数・置き場の説明の直し・SAFETY 注記の口の列挙の更新・`#[path = "direct_tests.rs"] mod direct_tests;`。

行の数の見込み（1,000 行の内）: `facade.rs` 560→約 620・`conflict_resolver.rs` 149→約 220・`timeline_manager/mod.rs` 333→約 390・`subscription_manager/mod.rs` 140→約 190・`types.rs` 175→約 260・wintf `dola/mod.rs` 565→約 690。新しいファイルはどれも 500 行の内に収める。

## System Flows

### 直接の変化を始める

```mermaid
sequenceDiagram
    participant C as 呼び手
    participant F as facade_direct
    participant R as conflict_resolver
    participant T as TimelineManager
    participant S as SubscriptionManager
    C->>F: start_direct request
    F->>F: 頼みの検査 4.10 4.11 4.15
    F->>R: plan_conflicts 何も変えずに始末を見積もる
    R-->>F: ConflictPlan 終える group と各変数に書く値
    F->>F: 見積もりで Never 4.14 と出発点 4.5 を検査
    F->>F: begin_instance 1 区間の CompiledStoryboard
    F->>R: apply_plan 見積もりどおりに始末
    R->>T: 直接の変化は変数単位で切る 文書の変化は方針どおり
    R->>S: 見積もりの値を書く
    F->>F: 区間の出発点を見積もりの値で埋める
    F->>T: commit_instance 項目を入れる
    F-->>C: StartResult group_id end_time
```

- 誤りで拒む検査（頼みの中身・`Never`・出発点）は、何も変えない見積もり（`plan_conflicts`）の上で全部済ませ、通ったときだけ同じ見積もりを適用する（`apply_plan`）。よって失敗した頼みは例外なく何も変えない。見積もりで値の出ない変数（始まっていない `Conclude` の文書の変化・始まっていない直接の変化だけが在り、持つ値も無い変数）は、始末の前に `NoStartValue` で拒む。
- 出発点は「割り込みの始末の後に、その変数が持つ値」と決める。走っている直接の変化があればその変化の始まりの時刻の途中の値、`Cancel`／`Trim` の文書の変化なら始まりの時刻の値、`Conclude`／`Compress` の文書の変化ならその方針の終わりの値、走っている変化が無ければ最後に出した値になる（4.4・4.6・4.7）。

### 割り込みと止めの単位

```mermaid
flowchart TB
    Hit[同じ変数に生きた項目を持つインスタンス]
    Kind{direct_tag}
    DirectCut[その変数の項目だけ 始まりの時刻の値で切る]
    Empty{項目が残るか}
    EndDirect[インスタンスを終える]
    Keep[残りの変数は走り続ける]
    Policy[文書の割り込みの方針どおりに ストーリーボードの単位で終える]
    Hit --> Kind
    Kind -->|Some| DirectCut
    DirectCut --> Empty
    Empty -->|無い| EndDirect
    Empty -->|在る| Keep
    Kind -->|None| Policy
```

- 新しい変化が直接の変化でも文書の変化でも、前の直接の変化は変数単位で切る（4.6・4.16）。前の文書の変化は今の方針どおり group_id 単位で終える（4.7・3.6）。
- `stop_variable` も同じ単位: 直接の変化はその変数だけ、文書の変化はストーリーボードごと、どちらも渡した時刻の値で止める（7.1・7.6）。

### フレームの中の順

```mermaid
sequenceDiagram
    participant P as 毎フレームの処理
    participant A as DolaAnimator
    participant W as tick_dola_animators_in_world
    P->>A: start_direct conclude_tagged stop_variable
    A->>A: 起床の旗 ANIM
    P->>W: FrameTime で全部を刻む
    W->>A: tick と旗
    P->>A: value または last_result を読み 窓へ書く
```

刻む関数は「口を呼ぶ所より後・値を書く所より前」に置く（8.5・8.6・8.8）。同じフレームで刻む関数と `tick_dola_animators` 係の両方を走らせない（同じ時刻の 2 度目の刻みは差分を出さず、`last_result` が空になる・5.8）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9 | CSS の形の式 | CssEasing | `CssEasing::evaluate` | — |
| 1.10 | 範囲外・非数の進み具合 | CssEasing・EasingEvaluate | `CssEasing::evaluate`・`EasingFunction::evaluate` | — |
| 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8, 2.9, 2.10, 2.11, 2.12 | 読み手 | CssParser | `CssEasing::from_str`・`CssParseError` | — |
| 3.1 | 書き戻し | CssEasing | `Display` | — |
| 3.2 | 直接の評価 | EasingEvaluate | `EasingFunction::evaluate` | — |
| 3.3, 3.4 | 今の形と文書を保つ | EasingSerde・EasingEvaluate | `EasingRepr` | — |
| 3.5 | 文書の CSS の文字列 | EasingSerde | `EasingRepr::Css` | — |
| 3.6 | 今の公開の口を保つ | DirectApi・ConflictResolution・HeldValues | `begin_instance`・`commit_instance` | 割り込みと止めの単位 |
| 4.1, 4.2, 4.3, 4.9, 4.12, 4.13 | 直接の変化を始める | DirectApi | `DolaRuntime::start_direct` | 直接の変化を始める |
| 4.4, 4.5 | 出発点 | DirectApi・HeldValues | `held_value`・`has_live_entry` | 直接の変化を始める |
| 4.6, 4.7, 4.8, 4.14, 4.16 | 割り込み | ConflictResolution | `resolve_conflicts_excluding` | 割り込みと止めの単位 |
| 4.10, 4.11, 4.15 | 頼みの誤り | DirectApi | `RuntimeError::DirectRejected` | 直接の変化を始める |
| 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.9 | 時刻と値 | DirectApi・TimelineEval | 今の `tick`・`evaluate` | — |
| 6.1, 6.2, 6.3, 6.4 | 印で終える | DirectApi | `DolaRuntime::conclude_tagged` | — |
| 7.1, 7.2, 7.3, 7.6 | 止める | DirectApi・ConflictResolution | `DolaRuntime::stop_variable` | 割り込みと止めの単位 |
| 7.4, 7.5 | 値を読む | HeldValues | `DolaRuntime::value` | — |
| 8.1, 8.2, 8.7 | wintf の口と旗 | AnimatorApi | `DolaAnimator` の委譲の口 | フレームの中の順 |
| 8.3, 8.4, 8.5, 8.6, 8.8 | 刻む関数 | AnimatorTick | `tick_dola_animators_in_world` | フレームの中の順 |
| 9.1, 9.2, 9.3, 9.4 | 決定論のテスト | 全部 | テストのファイル | — |
| 9.5 | 説明書 | Readme | `crates/dola/README.md` | — |
| 10.1, 10.2, 10.3 | 依存と環境 | 全部 | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| CssEasing | dola 形 | CSS の形を持ち評価し書き戻す | 1.1〜1.10, 3.1 | 標準ライブラリ (P0) | Service |
| CssParser | dola 形 | CSS の書き方の文字列から形を得る | 2.1〜2.12 | CssEasing (P0) | Service |
| EasingSerde | dola 文書 | 文書の形の欄で CSS の文字列を読み書き | 3.3, 3.4, 3.5 | serde (P0)・CssParser (P0) | State |
| EasingEvaluate | dola 実行 | 全部の形の評価の入口と直接の評価 | 1.10, 3.2, 3.3 | CssEasing (P0) | Service |
| DirectApi | dola 実行 | 4 つの口 | 4.x, 5.x, 6.x, 7.1〜7.3, 7.6 | TimelineManager (P0)・ConflictResolution (P0)・HeldValues (P0) | Service, State |
| ConflictResolution | dola 実行 | 割り込みの始末（直接の変化は変数単位） | 3.6, 4.6, 4.7, 4.14, 4.16, 7.6 | TimelineManager (P0)・HeldValues (P0) | State |
| HeldValues | dola 実行 | 変数の名前で値を覚える | 4.4, 4.5, 7.4, 7.5 | — | State |
| TimelineEval | dola 実行 | 項目の評価・変数単位の項目の除去 | 5.1〜5.8 | EasingEvaluate (P0) | State |
| AnimatorApi | wintf | `DolaAnimator` の委譲の口と起床の旗 | 8.1, 8.2, 8.7 | DirectApi (P0)・tick_wake (P0) | Service |
| AnimatorTick | wintf | フレームの途中から呼べる刻み | 8.3〜8.6, 8.8 | FrameTime (P0)・tick_wake (P0) | Batch |
| Readme | 説明書 | 語彙と口の使い方 | 9.5 | — | — |

### dola 形

#### CssEasing

| Field | Detail |
|-------|--------|
| Intent | CSS の形 1 つを持ち、進み具合を変えた進み具合へ写し、CSS の書き方へ書き戻す |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9, 1.10, 3.1 |

**Responsibilities & Constraints**
- 欄は非公開で、作れるのは読み手（`FromStr`）だけ。よって不正な形（x1 が範囲外・段 0・点 1 つ・非数）は型の外に出ず、評価は守りの分岐を持たない（9.1 の決め 3）。
- 中の形（非公開の enum）: `Linear`・`Ease`・`EaseIn`・`EaseOut`・`EaseInOut`・`CubicBezier { x1, y1, x2, y2 }`・`Steps { count: u32, position: StepPosition }`・`LinearPoints(Vec<LinearStop>)`。`StepPosition` は `JumpStart`・`JumpEnd`・`JumpNone`・`JumpBoth`・`Start`・`End` の 6 つ（書き戻しで `start` と `jump-start` を区別するため）。`step-start`・`step-end` は読むときに `Steps { 1, Start }`・`Steps { 1, End }` にする。`LinearStop { output: f64, input_percent: f64 }` は CSS の点の列の作り方（既定の入力・均等な割り付け・前より小さい入力の補正・百分率 2 つの点の 2 点への分け）を済ませた後の点で、入力は書かれた百分率の単位のまま持つ（書き戻しと読み直しで 1 ulp もずれないため）。
- 不変条件: 全部の数が有限。`CubicBezier` の x1・x2 は 0〜1。`Steps` の `count ≥ 1`、`JumpNone` なら `count ≥ 2`。`LinearPoints` は 2 点以上で、入力は前の点以上に並ぶ。

**評価の決まり**（`evaluate`）
- 進み具合を先に整える: 非数→0、0 未満→0、1 超→1（1.10）。
- `Linear`: そのまま返す（1.1）。名前の 4 語は CSS の定める 4 つの `cubic-bezier` の値で評価する（1.2）。
- `CubicBezier`: 進み具合 0 は 0、1 は 1 をそのまま返す（1.9）。間は、x(t) が進み具合になる t を [0,1] の二分法 64 回で求め、y(t) を返す。x1・x2 が 0〜1 なので x(t) は単調で解は 1 つに決まる。t は f64 の精度まで詰まり、y1・y2 の絶対値が 1e3 以下なら返す値と真の値との差は 1e-6 未満を保証する（1.4 の 0.001 より小さい・9.1 の決め 10）。それより大きい y では差が y の大きさに比例して増える（f64 の精度の限り・Risks）。y は丸めない（1.5）。
- `Steps`: CSS の算法（今の段＝floor(進み具合×段の数)、`JumpStart`・`Start`・`JumpBoth` は 1 足す、跳びの数で割る、跳びの数を超えれば跳びの数へ）。「前の相の旗」は常に下ろした扱い（dola に前の相が無い）。進み具合 1 で 1 を返す（1.6・1.7）。
- `LinearPoints`: 入力が進み具合以下の最後の点を A（無ければ最初の点）、A が最後の点なら 1 つ前へずらし、次を B とする。A と B の入力が同じなら B の出力、ほかは A と B の直線の補間（点の範囲の外は近い 2 点の直線の延長）（1.8）。
- 標準ライブラリの四則と `floor` だけで書き、Windows でも他の環境でも同じ値を返す（10.2）。

**書き戻しの決まり**（`Display`・9.1 の決め 12）
- CSS の直列化の規則に合わせる: キーワードはそのまま（`linear`・`ease`・`ease-in`・`ease-out`・`ease-in-out`）。`cubic-bezier(x1, y1, x2, y2)`。`steps(n)`（`End`・`JumpEnd`）か `steps(n, 位置の語)`（ほかの 4 つ。`step-start` は `steps(1, start)`）。`linear(出力 入力%, …)` で全部の点の百分率を書く。
- 数は f64 の `Display`（往復で同じ値になる最短の 10 進の表記・指数を使わない）。読み手で読み直すと同じ中の形になり、同じ評価の値を返す（3.1）。

**Contracts**: Service [x]

##### Service Interface
```rust
#[derive(Debug, Clone, PartialEq)]
pub struct CssEasing { /* 非公開 */ }

impl CssEasing {
    /// 進み具合（0〜1 に整える）を CSS の定義どおりに写す。
    pub fn evaluate(&self, progress: f64) -> f64;
}
impl std::str::FromStr for CssEasing { type Err = CssParseError; }
impl std::fmt::Display for CssEasing {}
```
- Preconditions: 無し（どの f64 も受ける）。
- Postconditions: 名前の 5 語と `cubic-bezier` は `evaluate(0.0) == 0.0`・`evaluate(1.0) == 1.0`。異常終了しない。
- Invariants: 上の不変条件。

#### CssParser

| Field | Detail |
|-------|--------|
| Intent | CSS の書き方の文字列から `CssEasing` を得る、dola の唯一の読み手 |
| Requirements | 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8, 2.9, 2.10, 2.11, 2.12 |

**Responsibilities & Constraints**
- 受ける書き方: 名前の 5 語・`step-start`・`step-end`・`cubic-bezier(n, n, n, n)`・`steps(整数[, 位置の語])`・`linear(点[, 点]…)`。1 点は「数」と「百分率 0〜2 個のまとまり」をどちらが先でもよく空白で並べたもの（2.1・2.3）。
- 字句: キーワード・関数の名前・位置の語は ASCII の英字の大小を区別しない。CSS の空白（空白・タブ・LF・CR・FF）を文字列の前後・`(` の後・`)` の前・カンマの前後に許す。関数の名前と `(` の間の空白は許さない（CSS の関数の字句）（2.2）。
- 数: CSS の `<number-token>`（`[+-]?(数字+(.数字+)?|.数字+)([eE][+-]?数字+)?`）の範囲を走査してから `f64::from_str` で読む。百分率は数の直後の `%`。`steps` の段の数は `<integer>`（`[+-]?数字+`・小数点と指数を含まない）（2.3）。
- 誤り: 何も返さず、文字列の中のバイトの位置と種類を返す（2.4〜2.8）。既定の形へ置き換えない（2.9）。
- 文字は ASCII だけを照合し、ASCII でない字（全角・制御文字）はその位置で誤りにする。再帰を使わず走査は 1 回なので、長い文字列でもスタックを使い切らない（2.10）。`linear()` の点の数に上限を置かない（2.11）。
- 括弧の中の空白だけの区切りと別名（`easeOutBack`・`cubic_out`）は誤り（2.12）。

**Contracts**: Service [x]

##### Service Interface
```rust
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{kind} at byte {position}")]
pub struct CssParseError {
    /// 読めなかった所（入力の先頭からのバイトの位置）
    pub position: usize,
    pub kind: CssParseErrorKind,
}

/// Display は英語の短い理由（`CssParseError` の文に入る）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CssParseErrorKind {
    Empty,                 // 空・空白だけ
    UnknownName,           // 知らないキーワード・関数の名前・位置の語
    UnclosedParenthesis,   // ) が無いまま終わった
    MissingArgument,       // 引数が足りない
    ExtraArgument,         // 引数が多い
    ExpectedComma,         // 括弧の中で区切りがカンマでない
    TrailingCharacters,    // 形の後ろに余計な字
    InvalidNumber,         // 数として読めない字
    NotFinite,             // 有限でない数
    BezierXOutOfRange,     // cubic-bezier の x1・x2 が 0〜1 の外
    InvalidStepCount,      // 段の数が正の整数でない・jump-none で 2 未満・u32 を超える
    TooFewStops,           // linear() の点が 2 つ未満
}
```
- 2.4 の種類との対応: 知らない語＝`UnknownName`・閉じていない括弧＝`UnclosedParenthesis`・足りない引数＝`MissingArgument`・余分な引数＝`ExtraArgument`・括弧の後ろの余計な文字＝`TrailingCharacters`・数として読めない字＝`InvalidNumber`。
- `steps` の段の数が `u32` に収まらないときは `InvalidStepCount`（CSS の「範囲の外は端へ収める」は取らない・設計の議論の決め 4）。

### dola 文書

#### EasingSerde

| Field | Detail |
|-------|--------|
| Intent | 文書の形の欄で、今の書き方と CSS の文字列の両方を読み書きする |
| Requirements | 3.3, 3.4, 3.5 |

**Responsibilities & Constraints**
- `EasingFunction` に腕 `Css(CssEasing)` を足す（research.md 7.1 の案 B・9.1 の決め 2）。直接の変化も文書の区間も同じ `CompiledSegment.easing` を通るので、形の持ち方は 1 つになる。
- serde は非公開の表し方の型 `EasingRepr`（`untagged`）を挟む: 読むときは `Named(EasingName)`（snake_case の 31 語）→ `Parametric(ParametricEasing)`（`type` の表）→ `Css(String)` の順に試し、`Css(String)` は `TryFrom` で読み手に通す。読み手の誤りはそのまま文書の読み込みの誤りの文になる（位置と種類が出る）。
- 書くときは `Named` は今の snake_case、`Parametric` は今の表、`Css` は `Display` の文字列。
- 今の文書は今と同じ腕で読まれ、同じ書き方で書かれる（3.4）。`linear` は `Named(Linear)` に当たり、CSS の `linear` と同じ値（3.3）。`cubic_out` は文書では今までどおり受け、読み手は受けない（2.12）。
- 大文字の `"LINEAR"` は `Named` に当たらず `Css` になり、書き戻すと `"linear"` になって次に読むと `Named(Linear)` になる。評価の値は同じ（3.5 の「同じ評価の値を保つ」）で、`PartialEq` だけが違う。

**Contracts**: State [x]

##### State Management
- 表し方: `EasingRepr` は `easing.rs` の中だけの型で、公開しない。
- 往復: 読み手で読めた文字列は `Display` で書き戻し、読み直すと同じ評価の値（3.5）。

### dola 実行

#### EasingEvaluate

| Field | Detail |
|-------|--------|
| Intent | 全部の形の評価の入口（`apply_easing`）と、外から呼べる直接の評価 |
| Requirements | 1.10, 3.2, 3.3 |

**Responsibilities & Constraints**
- `apply_easing` に `Some(EasingFunction::Css(c)) => c.evaluate(t)` の腕を足し、`pub(crate)` にする。今ある形の腕と、非数を素通しする今の補間の道（`interpolate_with_pool`）は変えない（3.3・今のテスト `nan_progress_propagates_nan_for_float` をそのまま通す）。
- `EasingFunction::evaluate` は進み具合を整えて（非数→0・0〜1 に収める）から `apply_easing` を呼ぶ。非数を 0 にするのは、この入口と `CssEasing::evaluate` の 2 か所だけ（9.1 の決め 5）。
- ループの待ちの長さ（`loop_controller`）も同じ入口を通るので、`LoopOffsetRange.easing` に CSS の形を書いても効く。

**Contracts**: Service [x]

##### Service Interface
```rust
impl EasingFunction {
    /// 走らせる仕組みを通さずに、形と進み具合から変えた進み具合を得る。
    pub fn evaluate(&self, progress: f64) -> f64;
}
```

#### DirectApi

| Field | Detail |
|-------|--------|
| Intent | 実行時の値から直接の変化を始める・印で終える・変数の名前で止める・値を読む |
| Requirements | 4.1〜4.16, 5.1〜5.9, 6.1, 6.2, 6.3, 6.4, 7.1, 7.2, 7.3, 7.6 |

**Responsibilities & Constraints**
- 直接の変化 1 つ＝インスタンス 1 つ（`direct_tag: Some(印)`・`loop_count = 1`・`TimeScale::ONE`・`loop_offset` 無し・トリガー無し・方針 `Trim`）。変数ごとに 1 区間（区間の頭からの時刻 0 〜 長さ）の `CompiledVariableTimeline` を持つ。全部の変数が同じ時刻と形で動く（4.2）。
- 長さ＝`end_time − start_time`。0 以下なら 0（5.4: 誤りにせず、始まりの時刻以後の最初の刻みで進み具合 1 の値を出して終える。今の自然の終わりの道 `time >= lap_end` がそのまま通す）。
- 形を省いたら `None`（等速＝`linear` と同じ値・4.9）。
- 値の型: 文書が `Object` と定めた変数は拒む（4.15）。文書が `Integer` と定めた変数は `VariableTypeHint::Integer`（実数で補間して丸める・今の文書の変化と同じ）。ほかは `Float`（9.1 の決め 9・設計の議論の決め 2）。
- 値域: 頼みの `range` を区間の `min_value`・`max_value` にする。今の `fit` が行き過ぎる形でも範囲の外を出さない（5.6）。渡さなければ丸めない（5.7）。
- 始まる前: 始まりの時刻より前の刻みでは、直接の変化の項目は値を出さない（`evaluate` が飛ばす）。変数は持っている値のまま（5.4 の「始まりの時刻より前の刻みでは値を変えない」・設計の議論の決め 7）。
- 時刻と値: 区間の評価は今の `evaluate_segments` で、値は区間の時刻・出発点・終わりの値・形・刻んだ時刻だけで決まる（5.1・5.2・5.5）。終わりの時刻以後は形を進み具合 1 で評価した値で終わる（5.3）。同じ時刻の 2 度目の刻みは差分を出さない（5.8）。購読中の変数には今と同じ差分を出す（5.9）。
- 同じ終わりの値でも省かない（4.8）。印は数としてインスタンスに覚え、終わると一緒に消える（4.12）。

**Dependencies**
- Outbound: `TimelineManager` — 項目の追加・変数単位の除去・評価 (P0)
- Outbound: `conflict_resolver` — 割り込みの始末 (P0)
- Outbound: `SubscriptionManager` — 持つ値の表の読み書き (P0)
- Outbound: `InstanceManager` — インスタンスの出し入れと状態 (P0)

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
/// 直接の変化の頼み。
#[derive(Debug, Clone, PartialEq)]
pub struct DirectRequest {
    pub targets: Vec<DirectTarget>,
    pub start_time: TimePoint,
    pub end_time: TimePoint,
    /// None は等速
    pub easing: Option<EasingFunction>,
    pub range: Option<std::ops::RangeInclusive<f64>>,
    /// dola が意味を見ない数（印）
    pub tag: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DirectTarget {
    pub variable: String,
    pub to: f64,
    /// None は「始まりの時刻にその変数が持つ値」から
    pub from: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectRejection {
    NoTargets,                          // targets が空
    DuplicateVariable,                  // 同じ名前が 2 度（4.11）
    NotFinite,                          // to・from・range に有限でない数（4.10）
    RangeInverted,                      // range の下限が上限より大きい（4.10）
    NotNumericVariable,                 // 文書が Object と定めた変数（4.15）
    NoStartValue,                       // 出発点を省き、値をまだ持たない（4.5）
    NeverInterrupt { group_id: u64 },   // Never の文書の変化とぶつかった（4.14）
}

// RuntimeError に足す腕
// DirectRejected { variable: Option<String>, reason: DirectRejection }

impl DolaRuntime {
    pub fn start_direct(&mut self, request: DirectRequest) -> Result<StartResult, RuntimeError>;
    /// 印が合う直接の変化を全部、終わりの時刻に着いたときと同じ値にして終え、終えた数を返す。
    pub fn conclude_tagged(&mut self, tag: u64) -> usize;
    /// 変数を動かしている変化を、渡した時刻の値で止める（直接の変化はその変数だけ・文書の変化はストーリーボードごと）。
    pub fn stop_variable(&mut self, variable: &str, at: TimePoint);
    /// 最後に刻んだ（止めた・印で終えた・割り込みで決まった）その変数の値。持っていなければ None。
    pub fn value(&self, variable: &str) -> Option<&EvaluatedValue>;
}
```
- `start_direct`
  - Preconditions: 無し（文書を読み込んでいなくてよい・4.1）。
  - 検査の順（どれも何かを変える前）: `targets` が空でない → 名前が重ならない（4.11）→ `to`・`from`・`range` の数が有限で下限 ≤ 上限（4.10）→ 文書の型が `Object` でない（4.15）→ `plan_conflicts` で見積もり、`Never` の文書の変化の生きた（Playing・Paused）項目にぶつからない（4.14・`variable` にぶつかった名前）→ 出発点を省いた変数が、見積もりで値を書かれるか、持つ値の表に値を持つ（4.5）。
  - Postconditions: `StartResult { group_id, end_time: Some(始まりの時刻 + 長さ), affected_group_ids }` を返す（4.13）。`affected_group_ids` には、終えた文書の変化と、変数を切った（または終えた）直接の変化を入れる。
  - 失敗したときは何も変えない（見積もりは状態に触らない）。
- `conclude_tagged`: `direct_tag == Some(tag)` のインスタンスだけを今の `conclude_internal` で終える（6.1・6.2）。値は持つ値の表と購読の凍結値へ入り、同じ時刻の次の刻みで差分に出る（6.3）。合う物が無ければ何も変えず 0（6.4）。
- `stop_variable`: 生きた項目ごとに、直接の変化ならその変数の値を `at` で評価して書き（`at` にまだ始まっていなければ書かない）、その項目だけを除く（残りが無ければインスタンスを `Cancelled` で終える）。文書の変化なら `evaluate_all_for_group(at)` の値を全部書き、インスタンスを `Cancelled` で終えて項目とトリガーを除く（7.1・7.6）。止めた変数は次の変化まで値を変えない（7.2）。走っている変化が無ければ何もしない（7.3）。
- `value`: 持つ値の表を引く（7.4・7.5）。

##### State Management
- 印の欄 `StoryboardInstance.direct_tag: Option<u64>` を `runtime/instance_manager/mod.rs` に置く（`instance_state.rs` は状態の enum だけのファイル・9.1 の決め 17）。文書の変化は `None`。
- 直接の変化のインスタンスも `pause`・`resume`・`conclude`・`cancel`・`finish` で group_id から操作でき、`has_instances` に数えられる。

**Implementation Notes**
- Integration: `start_internal` を `begin_instance`（インスタンスを入れ、割り込みを始末する）と `commit_instance`（項目とトリガーを入れて Playing にする）に割り、文書の変化は前半のコンパイルの後に 2 つを続けて呼ぶ。直接の変化は 2 つの間で出発点を埋める。
- Validation: 1 区間の `CompiledStoryboard` は `compile` を通さずに組むので、`lap_length`（`TimeScale::ONE` の `first_reaching`）が長さと同じになることをテストで確かめる。
- Risks: 未来の始まりの時刻の直接の変化は、呼んだ時点で前の変化を切る（文書の変化と同じ）。切ってから始まりの時刻までは、切る前に最後に出した値のまま。

#### ConflictResolution

| Field | Detail |
|-------|--------|
| Intent | 新しい変化と同じ変数に生きた項目を持つ前の変化の始末 |
| Requirements | 3.6, 4.6, 4.7, 4.14, 4.16, 7.6 |

**Responsibilities & Constraints**
- 始末を「見積もり」と「適用」の 2 段に割る。`plan_conflicts(&self 側の参照, 新しい変化が触る変数, 新しい始まりの時刻, 新しい group_id) -> Result<ConflictPlan, ConflictError>` は状態を変えずに、終える group_id と方針・変数単位で切る直接の変化の項目・各変数に書く値を出す。`apply_plan(plan)` はそれをそのまま行う。文書の変化の `start` も同じ 2 段を続けて呼ぶ（振る舞いは今と同じ・3.6）。前検査と始末が同じ判定を別々に持たない。
- ぶつかる group_id を直接の変化（`direct_tag: Some`）と文書の変化に分ける。`Never` の検査は文書の変化だけに今どおり当て、何かを終える前に全体を拒む。
- 直接の変化: 新しい変化が触る変数のうち、その group_id が項目を持つ変数だけを、新しい始まりの時刻で評価して書き（`record_values`）、その項目を除く。項目が残らなければ `Trimmed` で終える（4.6・4.16）。新しい始まりの時刻にまだ始まっていない直接の変化の項目は、値を書かずに除く（始まる前は値に触らない・設計の議論の決め 7）。
- 文書の変化: 今の方針どおり group_id 単位で終える（4.7・3.6）。
- 値を書くのは `SubscriptionManager::record_values`（購読の凍結値と持つ値の表の両方）。今の `convert_names_to_ids` ＋ `force_update_last_values` と同じ効き目を購読中の変数に保つ。
- 直接の変化が 1 つも無い間は、今と同じ結果を返す（3.6）。

**Contracts**: State [x]

#### HeldValues

| Field | Detail |
|-------|--------|
| Intent | 変数の名前で、最後に出した値を購読の有無に依らず覚える |
| Requirements | 4.4, 4.5, 7.4, 7.5 |

**Responsibilities & Constraints**
- `SubscriptionManager` に `held_values: HashMap<String, EvaluatedValue>` を置く（research.md 7.3 の案 A・9.1 の決め 6）。「強制で書く値」（Conclude・割り込みの始末・止め）はもう全部ここを通るので、書く所が 1 つにまとまる。
- 書く時: 刻み（項目を持つ全部の変数を 1 度ずつ評価して書き、購読中の変数の差分の検出にはその評価の結果を渡す＝1 刻みで同じ変数を 2 度評価しない・差分の出し方は今の手順のまま）・`conclude_internal`・割り込みの始末・`stop_variable`。`cancel` は書かない（値は前の刻みのまま・今と同じ）。
- 消さない: 購読を解いても、文書を差し替えても消さない。行は変数の名前ごとに 1 つで上書きで使い回す（変数の名前の数で頭打ち）。
- 文書の変数の `initial` は、評価されるまで「持つ値」に数えない（今の `last_values` と同じ・設計の議論の決め 1）。
- 購読の差分（`last_values`・`last_sent_values`）の振る舞いは変えない（3.6）。

**Contracts**: State [x]

##### State Management
```rust
impl SubscriptionManager {
    /// 名前の値を持つ値の表へ書き、購読中の変数は凍結値も書く。
    pub(crate) fn record_values(&mut self, values: &HashMap<String, EvaluatedValue>);
    pub(crate) fn record_value(&mut self, name: &str, value: EvaluatedValue);
    pub(crate) fn held_value(&self, name: &str) -> Option<&EvaluatedValue>;
}
```

#### TimelineEval

| Field | Detail |
|-------|--------|
| Intent | 項目の評価と、変数単位の項目の除去 |
| Requirements | 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8 |

**Responsibilities & Constraints**
- 足す口: `remove_variable_entry(group_id, variable)`・`has_entries(group_id)`（今はテスト専用）・`has_live_entry(variable)`・`variable_names()`。
- `evaluate` は、始まっていない直接の変化の項目を候補から外す（ほかの項目の選び方は今のまま）。
- 区間の評価・値域へ収める・最後の区間の後の値・自然の終わりの判定は今の作りを使う。

**Contracts**: State [x]

### wintf

#### AnimatorApi

| Field | Detail |
|-------|--------|
| Intent | `DolaAnimator` から 4 つの口と購読を呼び、頼みで起床の旗を立てる |
| Requirements | 8.1, 8.2, 8.7 |

**Responsibilities & Constraints**
- 口はすべて `&mut self`（`unsafe impl Send/Sync` の根拠を保つ）。SAFETY 注記の「中身に触る口」の列挙を新しい口まで含む形に直す。
- `start_direct`・`conclude_tagged`・`stop_variable` は、dola へ渡した後に、結果に依らず `tick_wake::mark(ANIM)` を立てる（8.2）。
- dola の誤りは `Result` のまま返し、捨てない（8.7）。
- `value` は `&mut self` から借りた `Option<&EvaluatedValue>` を返す（中の `Rc` を外へ持ち出さない・`last_result` と同じ扱い）。

**Contracts**: Service [x]

##### Service Interface
```rust
impl DolaAnimator {
    pub fn start_direct(&mut self, request: DirectRequest) -> Result<StartResult, RuntimeError>;
    pub fn conclude_tagged(&mut self, tag: u64) -> usize;
    pub fn stop_variable(&mut self, variable: &str, at: dola::TimePoint);
    pub fn value(&mut self, variable: &str) -> Option<&EvaluatedValue>;
    pub fn subscribe(&mut self, variable: &str) -> i64;
}
```

#### AnimatorTick

| Field | Detail |
|-------|--------|
| Intent | 全部の `DolaAnimator` を `FrameTime` で刻む働きを、`&mut World` から呼べる形で出す |
| Requirements | 8.3, 8.4, 8.5, 8.6, 8.8 |

**Responsibilities & Constraints**
- `pub fn tick_dola_animators_in_world(world: &mut World)` を足す。今の係 `tick_dola_animators` は残し、2 つは非公開の共通の関数（刻む・トリガーの失敗を `error!` に記録する・旗を立てる）を呼ぶだけにする（9.1 の決め 14）。
- 旗の立ち方は今のまま: 刻んだ後に終わっていないインスタンスが残るか、その刻みに変化か発火が載っていれば `ANIM`（8.3）。どれにも無ければ立てない（8.4）。最後の変化を出した刻みでも 1 回立つ（次のフレームは何も出さずに旗が止まる）。
- `FrameTime` が World に無いときは刻まず、`error!` を 1 行書いて戻る（黙って捨てない）。
- 置き場の説明（関数と係の両方の doc）を「口を呼ぶ所より後・値を書く所より前」にし、「Update スケジュール先頭に配置」の文を消す（8.8）。同じフレームで係と関数の両方を走らせないことも書く。
- areka の `frame_system` へ組み込むのは使い手の spec（Out of Boundary）。

**Contracts**: Batch [x]

##### Batch / Job Contract
- Trigger: 呼び手（毎フレームの処理）が 1 フレームに 1 回呼ぶ。
- Input / validation: World の `FrameTime` と、全部の `DolaAnimator`。
- Output / destination: 各 `DolaAnimator` の `last_result` と持つ値の表・`tick_wake` の `ANIM`。
- Idempotency & recovery: 同じ時刻で 2 度呼ぶと 2 度目は差分を出さない（5.8）。

## Data Models

### Domain Model
- **形**: `EasingFunction`（`Named`・`Parametric`・`Css`）。`CssEasing` は値の型で、不変条件を型の中に閉じる。
- **直接の変化**: インスタンス 1 つ（`direct_tag: Some(印)`）と、変数ごとの 1 区間の項目。項目は変数単位で除かれ、0 になるとインスタンスが終わる。
- **持つ値**: 変数の名前 → 最後に出した `EvaluatedValue`。インスタンスの生き死にと独立に残る。

### Data Contracts & Integration
- 文書の形の欄（JSON・TOML）: 今の snake_case の名前と `type` の表に加え、CSS の書き方の文字列（`easing = "cubic-bezier(0.2, 0, 0, 1)"`・`easing = "steps(4)"`・`easing = "ease-out"`）を受ける。書き出しは `Display` の正規の形。
- 文書の検証（`validate_easing_numbers`）は CSS の形に上限を当てない（読み手が有限だけを通す・9.1 の決め 13・設計の議論の決め 3）。

## Error Handling

### Error Strategy
- 読み手の失敗は `CssParseError`（位置と種類）。文書の読み込みでは serde の誤りの文になる。
- 口の失敗は `RuntimeError::DirectRejected { variable, reason }`。失敗した頼みは例外なく何も変えない（検査は状態を変えない見積もりの上で済ませる）。
- `stop_variable`・`conclude_tagged` は失敗しない（走っていなければ何もしない・0 を返す）。
- dola は記録を書かない。wintf の刻みはトリガーの失敗と `FrameTime` の欠けを `error!` で記録する（`logging.md`）。
- 異常終了しない: 読み手は ASCII だけを照合して位置で切り、添字の外へ出ない。式は整えた進み具合と型の不変条件の上でだけ計算する（10.3）。

## Testing Strategy

テストはすべて時刻を外から渡す決定論のテスト（`dola::time::testing::at_ms` ほか）で、本物の時計と実機の走りを使わない（9.1）。置き場は実装と同じディレクトリの兄弟ファイル。

### 形の式（`css_easing/tests.rs`・9.2）
- 見本の値: `ease` の 0.5 で 0.802403（差 0.001 以内・設計の保証は 1e-6）・`steps(4, end)` の 0.3 で 0.25・`steps(4, start)` の 0.3 で 0.5・`linear(0, 0.25 75%, 1)` の 0.375 で 0.125・`linear(0 20%, 1 80%)` の 0.1 で −1/6・`cubic-bezier(0.34,1.56,0.64,1)` の 0.5 で 1 超え。参考の値（research.md 4.1）: `ease` 0.25→0.408511・`ease-in` 0.5→0.315357・`ease-out` 0.5→0.684643・`ease-in-out` 0.25→0.129162。
- 名前の 5 語と `cubic-bezier` の 0 で 0・1 で 1 ちょうど（1.9）。y の行き過ぎを丸めない（1.5）。x1・x2 を 0〜1 で振った `cubic-bezier` が二分法 200 回の参照との差 1e-6 未満（1.4）。
- `steps` の 6 つの位置と `step-start`・`step-end`・`jump-start` の 0 での値（1.6・1.7）。`linear()` の既定の入力・均等な割り付け・前より小さい入力の補正・同じ入力の段差・外挿（1.8）。
- 進み具合 −1・2・NaN・±inf で異常終了せず、0・1・0 として評価（1.10）。
- 書き戻し → 読み直しで同じ評価の値（全部の形・3.1）。今ある 31 語と 2 つのベジェの値がこの spec の前と同じ（今のテストをそのまま通す・3.3）。

### 読み手（`css_easing/parse_tests.rs`・9.3）
- 受ける: 大小の混ざり・前後とカンマの前後と括弧の内側の空白・符号と小数点と指数・百分率・点に百分率 0／1／2 個・数と百分率の順の入れ替え（2.1〜2.3）。
- 誤りの全種類と位置: 知らない語（`easeOutBack`・`cubic_out`・全角の字）・閉じていない括弧・足りない引数・余分な引数・空白だけの区切り・括弧の後ろの字・数でない字・`1e999`・x1 が 1.5・`steps(0)`・`steps(1, jump-none)`・`steps(2.0)`・`linear()`・`linear(0.5)`（2.4〜2.8・2.12）。
- 空・制御文字・とても長い文字列（点 10 万の `linear()` を含む）で異常終了しない（2.10・2.11）。誤りのとき形を返さない（2.9）。

### 文書（`css_easing/tests.rs` の serde の節）
- `serde_json` と、機能 `toml` のときは TOML で、CSS の文字列の欄を読み、同じ値で書き戻す。今の 31 語と `type` の表が同じ形で往復する（3.4・3.5）。読めない文字列の誤りの文に位置が出る。

### 4 つの口（`runtime/facade_direct_tests.rs`・9.4）
- 文書なしで始める・2 変数を同じ時刻で動かす・始めた結果の group_id と終わりの時刻（4.1〜4.3・4.13）。
- 出発点の 3 つの決まり（渡す・走っている変化の途中の値・最後に出した値）と、値を持たない変数の誤り。購読していない変数でも同じ（4.4・4.5）。
- 割り込み: 直接→直接の途中の値・x と y の途中で x だけ（y は終わりの値へ）・文書の変化の 4 つの方針の後の値・`Never` の誤り（4.6・4.7・4.14・4.16）。始まっていない `Conclude` の文書の変化・始まっていない直接の変化だけが在る変数で出発点を省くと `NoStartValue` で、前の変化が切られていないこと（失敗は何も変えない）。同じ終わりの値でも始める（4.8）。形を省くと等速（4.9）。有限でない数・逆の範囲・同じ名前・`Object` の変数の誤りと、誤りで何も変わらないこと（4.10・4.11・4.15）。
- 時刻: 途中の値・終わりの時刻以後は形を 1 で評価した値（`linear(0, 0.5)` で止まる）・長さ 0 と負の長さ・始まりの前の刻みで値を変えない・遅れた刻み・範囲・同じ時刻の 2 度の刻み・購読の差分（5.1〜5.9）。
- 印: 合う物だけ終えて数を返す・文書の変化と別の印は続く・同じ時刻の刻みで終わりの値・合う物が無いと 0（6.1〜6.4）。
- 止める・値を読む: その変数だけ止まり相方は続く・止めた後は変わらない・走っていない変数・文書の変化はストーリーボードごと・購読の有無に依らず値を読む・持たない変数は None（7.1〜7.6）。
- 今の公開の口の振る舞いを変えない: 今の `facade_tests.rs`・`tests/` を全部通す（3.6）。

### wintf（`ecs/dola/direct_tests.rs`・9.4）
- 委譲の口が dola と同じ結果と誤りを返す（8.1・8.7）。
- 始める・印で終える・止めるで `ANIM` が立つ。走っている間は刻みごとに立ち、無くなった後のフレームでは立たない（8.2〜8.4）。共有の旗は `TICK_WAKE_TEST_LOCK` で守る（今の `anim_wake_tests.rs` と同じ）。
- `&mut World` で、口を呼ぶ → `tick_dola_animators_in_world` → `value` を同じフレームで読み、そのフレームの時刻の値（長さ 0 なら終わりの値）が出る（8.5・8.6）。

### 環境
- 全体テストの `dola toml feature tests` と `dola non-windows check`（`x86_64-unknown-linux-gnu` の `cargo check`）で、Windows でない所でもコンパイルできることを確かめる（10.2）。`Cargo.toml`・`Cargo.lock` に差分が無いこと（10.1）。

## Performance & Scalability
- `cubic-bezier` の評価は 1 回あたり二分法 64 回（多項式の評価 64 回）で、1 変数 1 フレームあたり 1 マイクロ秒を大きく下回る。
- 刻みは、購読していない変数も項目を持つものは評価する（直接の変化と文書の変化が触る変数だけ・項目が無い変数は表を引くだけ）。
- 持つ値の表は変数の名前ごとに 1 行で、上書きで使い回す。

## Open Questions / Risks

### 設計の議論で決めたこと（2026-12-11・要件から決まるもの）
1. **文書の変数の `initial` は「持つ値」に数えない**（要件 7.4 が「最後に刻んだ〔止めた・印で終えた〕時点の値」と定めているため。評価されるまで値を持たない・今の `last_values` と同じ）。
2. **文書で `Integer` と定めた変数への直接の変化**は、誤りにせず実数で補間して丸める（`VariableTypeHint::Integer`・今の文書の変化と同じ扱い）。文書の `min`・`max` は当てず、頼みの `range` だけを当てる。
3. **文書の検証で CSS の形に数の上限を当てない**（要件 3.5 の「読み手と同じ読み方・同じ誤りの判定」に揃える）。極端な y のあふれは Risks。
4. **`steps` の段の数が `u32` を超えたら `InvalidStepCount` の誤り**（読み手は誤りを返し置き換えない＝要件 2.9 の流儀。CSS の「端へ収める」は実装の上限の扱いで、意味のある値ではない）。
5. **書き戻しは CSS の直列化の規則に合わせる**（`steps(n)`・`start` と `jump-start` を区別・`step-start` は `steps(1, start)`・`linear()` は百分率を全部書く・キーワードはそのまま。「CSS と同じ意味」に揃える）。
6. **wintf の刻み**: 今の係 `tick_dola_animators` を残し、`tick_dola_animators_in_world` と中身を共有する。最後の変化を出した刻みで旗が 1 回立つ今の振る舞いは、要件 8.4 に反しない（走っていた変化の続きの 1 フレーム）として残す。
7. **始まりの時刻の前の直接の変化は値を出さない**（要件 5.4 の「始まりの時刻より前の刻みでは値を変えない」どおり）。文書の変化（始まる前は出発点を出す）とは振る舞いが違う。
8. **`StartResult.affected_group_ids` には、変数だけ切られて走り続ける直接の変化も入れる**（「影響を受けた」group_id の意味どおり）。
9. **検証の重大な問題 1（失敗した頼みが前の変化を切る道）**: 始末を「見積もり（`plan_conflicts`）」と「適用（`apply_plan`）」に割り、`Never` と出発点を見積もりの上で検査する（ConflictResolution・DirectApi）。

### 開発者の議題の決め（2026-12-11）
- **A. `#[non_exhaustive]` は付けない**。dola は公開のクレートだが使い手は areka だけで、破壊的な変更は気にしない。網羅の `match` でコンパイラが腕の足しを見つける道を取る（`EasingFunction`・`RuntimeError`・`DirectRejection`・`CssParseErrorKind` のどれにも付けない）。
- **B. 口と型の名前は上の設計のとおり**（`start_direct`・`conclude_tagged`・`stop_variable`・`value`・`DirectRequest`・`DirectTarget`・`DirectRejection`・`RuntimeError::DirectRejected`・`u64` の `tag`・`tick_dola_animators_in_world`）。ソースの上の使い勝手と静的な検査を優先し、破壊的な変更の心配で形を曲げない。

**Risks**
- 未来の始まりの時刻の直接の変化は、呼んだ時点で前の変化を切る。切ってから始まりの時刻までは、最後に出した値のまま止まって見え、始まりで評価し直した値へ跳ぶことがある（要件 5.4 どおり。使い手は普通「今」で始める。README の時刻と出発点の決まりに書く）。
- y の絶対値がとても大きい `cubic-bezier`（例 1e300）は、補間が inf／NaN にあふれうる。`range` を渡せば収まる。
- 刻みで購読していない変数も評価するので、文書の変化だけを使う今の利用者の刻みの手間が、項目を持つ購読していない変数の分だけ増える。

## Supporting References
- 判断の比べと調べの記録は `research.md`（4 章の CSS の本文の確かめ・7 章の案・10 章の設計の段の決め）。
