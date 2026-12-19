# 設計: seriko-animation-options

## Overview

**Purpose**: シェルの作者が `animation*.option` に書いた `exclusive`・`background`・`shared-index` を、ukadoc の定めどおりに働かせる。働かせられない書き方は、理由を添えて記録に残す。

**Users**: option を書いたシェルの作者（例: 看板を `\i` で出し替える emily4 の surface20、髪を体の後ろで揺らす `background+shared-index` の Thoughtseize）と、そのシェルを使う利用者。

**Impact**: 今は読み手（`crates/areka-parsers/src/shell/decode.rs`）が option の行を `ShellIssue::OptionIgnored` の警告にして捨てる。本設計は、option を読み手の値 `Animation` の欄にし、3 つの働きをそれぞれの持ち場に置く。`exclusive` は seriko の再生の開始の門と相手を止める段、`shared-index` は seriko の面の切り替えでの再生の引き継ぎ、`background` は合成の計画の段ごとの重ね順である。option を書いていないシェルの値・再生・計画・記録は変わらない。

### Goals

- 新旧の書式の option の行を、`+` の組み合わせと `exclusive` の ID の並びまで含めて同じ値に読む（要件 1）。
- 働かせられない書き方を、option の行 1 行につき 1 件の `warn!` に残す（要件 2）。
- `exclusive` の開始・相手の停止・終わりの後の戻り方を、刻みの中の時刻どおりに決める（要件 3・4）。
- `background` の絵を、段ごとにベースサーフェスの後ろへ描く（要件 5）。
- `shared-index` の再生を、`\s` の切り替えをまたいで同じ pattern 番号のコマから続ける（要件 6）。
- option を書いていないシェルの見え方と、待機の毎フレームの確保 0 を守る（要件 7）。

### Non-Goals

- 旧書式の行の見分けと `version` の宣言（`seriko-legacy-pattern-format` が着地済み）。
- 描画メソッドの語の働き、pattern定義の呼び出しの 7 語の決まり。
- interval の抽選と組み合わせの決まり。
- 台本の `\i[ID]`・`\![anim,…]`（後の spec が本設計の門を通す）。
- `animation*.name`、descript.txt の bindoption の `exclusive`、キーフレームの `option,shared`。
- 部品（入れ子のサーフェス・element の子・film の子）の時計の決まり。

## Boundary Commitments

### This Spec Owns

- option の行の読み方: 語の集合（`AnimationOptions`）・ID の並び（`Exclusive::targets`）・崩れの理由（`AnimationOptionFault`）・1 行 1 件の記録（`ShellIssue::AnimationOption`）。
- ID の並びの区切りと括弧の読み方を、pattern定義の呼び出しと 1 つの関数（`split_targets`）で分け合うこと。
- seriko の表の option の写し（`LoopOptions`）と、部品の中の `exclusive` の記録。
- `exclusive` の門（`holder_at`）・相手の停止（`settle`）・終了の記録（`log_exclusive_end`）と、同じ時刻の開始の順（排他のアニメーションを先）。
- `shared-index` の控えと引き継ぎ（`SharedCarry`）と、途中のコマから始める `Pace` の作り方（`Pace::start_at_frame`）。
- 合成の計画の段の中の重ね順（背面の塊 → 静的層 → 前面の塊）と、前面の層のまとめ（`NestWord::Front`）、`base` の置き換えの範囲。
- `doc/COMPAT_ARCHITECTURE.md` §8 の option の節、網羅台帳の option の 4 行、`.kiro/steering/roadmap.md` のウェーブ C44 の表の ② の欄。
- `crates/areka-seriko/src/table.rs` と `crates/areka-seriko/src/bind_tests.rs` の要件番号の除去。

### Out of Boundary

- 旧書式の見分け（`legacy.rs` の `LegacyKey::Option`）。本設計は見分けた答えをそのまま使う。
- 畳み込み（`fold.rs`）の animation 単位の先勝ち。要件 1.10 のとおり変えない。
- 描画メソッドの語の意味（`method.rs`・`draw_plan.rs` の `mix_of`）と、pattern定義の呼び出しの決まり（`calls.rs`・`table_calls.rs`）。
- 着せ替え・`hover` の門（`SlotGates`）の中身と、3 語の引き金の時機の計算（`trigger.rs` の `Armed`）。
- 部品の時計（`parts.rs`・`parts_calls.rs`・`parts_trigger.rs`・`parts_drop.rs`）。本設計は読まず、書かない。
- 外形（`plan_extent.rs`）と当たりの絵。描く順に依らないので変えない。
- バルーンの面の組み立て（`crates/areka-emo-present/src/balloon.rs` の合成した surfaces.txt）。

### Allowed Dependencies

- `areka-seriko` → `areka-parsers`（`Animation`・`AnimationOptions`）・`areka-emo-compose`（`PatternState`・`call_targets`）。今の向きのまま。
- `areka-emo-compose` → `areka-parsers`（`AnimationOptions::background`・`split_targets`）。今の向きのまま。
- 新しいクレートの依存は足さない。`areka-parsers` は seriko と compose を知らない。
- seriko の新しい兄弟のファイルは `LoopRuntime` の欄を `super::` で読むだけで、`LoopRuntime` の外へ公開の口を足さない。

### Revalidation Triggers

- `Animation` の欄の形（`options`）が変わったとき: `Animation` を直に組む 27 ファイルと、合成・seriko の読み手。
- `LoopAnimation` の欄の形（`options`）が変わったとき: seriko の試験の 14 ファイル。
- `fire_top_triggers` の開始の順の決まり（同じ時刻の中は排他を先）を変えるとき: `seriko-script-triggers`・`parallel-visual-script`。
- `on_surface_changed` の引数（`at`）を変えるとき: `dressup-change-events`・`parallel-visual-script`（`actor.rs` の呼び手）。
- 段の積み荷の並び（背面の塊・`Step::Front`）を変えるとき: `element-transform-draw`（`plan.rs`）。
- 台本からの開始（`\i[ID]`・`\![anim,…]`）を作る spec は、`holder_at` を開始の前に通す。

## Architecture

### Existing Architecture Analysis

- 読み手は `decode_animations` が `animationN.<接尾辞>` を ID ごとに 1 つの `Animation` へ束ね、interval は後の行が勝つ。element定義のオプションは「純粋な読み手（`element_options.rs` の `read_options`）が崩れを返し、`Reading` が `ShellIssue` にする」形を取る。本設計はこの形に合わせる。
- seriko の一番上の再生は `LoopRuntime.playback: HashMap<(ActorKey, Slot), HashMap<u32, Playback>>` にある。開始は 6 か所（抽選・3 語の引き金・`always`・呼び出しの `start`・面に入った作り直し・hover の始め直し）。門 `SlotGates::may_start` は状態だけを見る。3 語の引き金は `Armed::commit(playing=true)` で見送った回を消費する道を既に持つ。
- 再生しているかは `frame_at`（`timeline.rs`）が経過から求める。`started_at` をさかのぼらせれば、任意のコマに着く。
- 合成の計画は段（面）ごとに `PlanScratch::open` が「静的層 `[start..mid)` → animation の層 `[mid..)` → `replace_root`」の順で積む。入れ子の段も同じ `open` を通る。`plan_mix.rs` は層の描くものが在る最初の項を `SOURCE_OVER` にし、入れ子の段は中に `SOURCE_OVER` でない項があるときだけまとめにする。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Parsers
        Decode[decode animations]
        OptReader[option line reader]
        Split[split targets]
        Model[Animation options]
    end
    subgraph Compose
        Plan[plan open]
        Base[replace root]
        Mix[plan mix front group]
        Calls[call targets]
    end
    subgraph Seriko
        TableOpt[loop options]
        Gate[exclusive gate]
        Starts[start sites]
        Carry[shared carry]
        Stage[surface leave]
    end
    Decode --> OptReader
    OptReader --> Split
    OptReader --> Model
    Calls --> Split
    Model --> Plan
    Plan --> Base
    Plan --> Mix
    Model --> TableOpt
    TableOpt --> Gate
    Starts --> Gate
    Stage --> Carry
    Carry --> Starts
```

**Architecture Integration**:
- 採る形: 読み手の値を 1 つにし（option を `Animation` の欄に置く）、働きは今の持ち場の上に重ねる。新しい境界も並行の保証も作らない。
- 持ち場の分け方: 読み手は書き方と記録だけ、seriko は開始・停止・引き継ぎ（時間）だけ、合成は重ね順（空間）だけを持つ。`background` は seriko を通らない。`exclusive` と `shared-index` は合成を通らない。
- 残す形: `SlotGates` の門、`Armed::commit` の消費の道、`Playback` の形、`frame_at` の決まり、段ごとの `open`、`plan_mix.rs` の最初の項とまとめの決まり。
- 新しい部品の理由: 開始の門と相手の停止は 6 か所の開始が分け合うので 1 つのファイルに集める（`looper_exclusive.rs`）。引き継ぎは面を離れる口と入る口の 2 か所を結ぶ状態なので 1 つのファイルに置く（`looper_shared.rs`）。1,000 行の手前の `looper.rs`・`plan.rs` には呼び出しだけを足す。
- steering との合い方: 待機の毎フレームの確保 0・決定論の試験・`warn!` による沈黙しない記録・GPU（D2D）の合成のまとめ・外部クレートをそのまま使うこと。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 読み手 | `areka-parsers`（今の版） | option の行の読み取りと記録 | 依存の追加なし |
| 再生 | `areka-seriko`（今の版） | `exclusive` の門と相手の停止・`shared-index` の引き継ぎ | 依存の追加なし |
| 合成 | `areka-emo-compose`（今の版）・Direct2D の重ね | `background` の重ね順と前面の層のまとめ | まとめは今の `PlanItem::GroupBegin`／`GroupEnd` を使う |
| 記録 | `tracing` | `warn!`（崩れ）・`info!`（排他の開始と終了・引き継ぎ） | `.kiro/steering/logging.md` の水準 |

## File Structure Plan

### New Files

```
crates/areka-parsers/src/shell/
├── animation_options.rs          # option の行の値の型と純粋な読み手（崩れの理由を返す）
└── animation_options_tests.rs    # 読み手の試験（新旧の書式・+・ID の並び・崩れ）
crates/areka-seriko/src/
├── table_options.rs              # LoopOptions（表の option の写し）・相手の判定・部品の exclusive の記録
├── table_options_tests.rs
├── looper_exclusive.rs           # 開始の門 holder_at・相手の停止 settle・終了の記録
├── looper_exclusive_tests.rs     # 注入した時刻で進める exclusive の試験
├── looper_shared.rs              # shared-index の控え（面を離れる時）と引き継ぎ（面に入る時）
└── looper_shared_tests.rs        # 注入した時刻で進める shared-index の試験
crates/areka-emo-compose/src/
├── plan_stage.rs                 # 段の開き open・Depth・push_bind_layer（plan.rs の増分を抑えるため分けた）
└── plan_background_tests.rs      # 背面の塊・前面の層のまとめ・base の置き換え・入れ子の段の試験
```

### Modified Files

読み手（`areka-parsers`）:
- `crates/areka-parsers/src/shell/model.rs` — `Animation` に `options: AnimationOptions` を足す。`ShellIssue::OptionIgnored` を `ShellIssue::AnimationOption { heading, text, faults }` に替え、`severity`・`message_in` の腕を足す。
- `crates/areka-parsers/src/shell/decode.rs` — 新旧の書式の option の腕で `read_option_line` を呼び、記録をブレスの終わりまで控えて、着せ替えの animation の `exclusive` を落とす（要件 2.5）。`animation_slot` の既定値に `AnimationOptions::default()` を足す。
- `crates/areka-parsers/src/shell/pattern_word.rs` — 括弧を外して `,` と `.` で分ける `split_targets` を足す。
- `crates/areka-parsers/src/shell/mod.rs` — `animation_options` の登録と `AnimationOptions`・`Exclusive`・`AnimationOptionFault`・`split_targets` の再公開。
- `crates/areka-parsers/src/shell/model_format_issue_tests.rs`・`decode_legacy_format_tests.rs` — `OptionIgnored` を見る試験を新しい働きに直す。
- `Animation` を直に組む parsers の試験 6 ファイル（`decode_tests_animation_tests.rs`・`decode_tests_append_tests.rs`・`decode_tests_element_collision_tests.rs`・`decode_tests_lenient_input_tests.rs`・`parse_tests.rs`・`validation_tests.rs`）— `options` の欄を足す。

合成（`areka-emo-compose`）:
- `crates/areka-emo-compose/src/plan.rs` — `open` を「背面の塊 → 静的層 → 前面の塊」に替え、`push_bind_layer` に塊の別（`Depth`）を渡す。`Step::Front`（前面の層の開き・閉じ）を足し、走査で `Mark` に写す。増分は 40 行以内（888 行 → 930 行以内）。
- `crates/areka-emo-compose/src/plan_base.rs` — `replace_root` を 3 つの境（背面の塊の始め・静的層の始め・前面の塊の始め）で読み、`base` の勝ちを背面と前面の両方から探す。`root_base` も同じ探し方にする。
- `crates/areka-emo-compose/src/plan_mix.rs` — `NestWord::Front` の腕を足す（開きで最初の項の読み替えをやり直し、中に `SOURCE_OVER` でない項があるときだけまとめにする）。
- `crates/areka-emo-compose/src/pattern_word.rs` — `call_targets` の中身を `split_targets` に替える（全部か無しの決まりは変えない）。
- `crates/areka-emo-compose/src/golden_tests_determinism_budget_tests.rs` — 背面のある面でも作業場の容量が伸びないことを足す。
- `Animation` を直に組む emo-compose の試験 8 ファイル・emo-atlas の 4 ファイル・`crates/areka-emo-present/src/presenter_test_support.rs` — `options` の欄を足す。

再生（`areka-seriko`）:
- `crates/areka-seriko/src/table.rs` — `LoopAnimation` に `options: LoopOptions` を足し、表を組む所で `table_options::loop_options` を呼ぶ。抽選の順（`lottery`）を「排他のアニメーションを先、それぞれ ID の順」にする。記録の文の要件番号 8 か所を外す。
- `crates/areka-seriko/src/looper.rs` — `LoopRuntime` に `carry: SharedCarry` を足す。抽選の輪に `holder_at` の門、進行の段に `settle` の呼び出しを足す。増分は 25 行以内（966 行 → 991 行以内）。超えるときは抽選の輪を兄弟のファイル `looper_lottery.rs` へ移す。
- `crates/areka-seriko/src/looper_trigger.rs` — `fire_top_triggers` で、同じ時刻の時機は排他のアニメーションを先に回し、`holder_at` に当たる時機は `Armed::commit(playing=true)` で消費する。
- `crates/areka-seriko/src/looper_calls.rs` — `start_top_always` に門（排他のアニメーションを先に回す）、`TopPlays::start` に門、`TopPlays::stop` に終了の記録を足す。記録の文の要件番号を外す。
- `crates/areka-seriko/src/looper_refresh.rs` — 面に入った作り直しで、引き金の前に `SharedCarry::place` を呼び、進行の前に `settle` を呼ぶ。
- `crates/areka-seriko/src/looper_play.rs` — 再生が外れる所（末尾・`-1`・門が閉じた・表に無い）で終了の記録を呼ぶ。記録の文の要件番号を外す。
- `crates/areka-seriko/src/looper_stage.rs` — `on_surface_changed` に時刻 `at` を足し、捨てる前に `SharedCarry::capture` を呼び、終了の記録を残す。`stop_slot_kind`・`retain_scopes` で控えを捨てる。
- `crates/areka-seriko/src/pace.rs` — `Pace::start_at_frame` を足す。
- `crates/areka-seriko/src/actor.rs`（616・687 行目の呼び手）・`crates/areka-seriko/src/actor_shell_arm.rs`（125 行目）・`crates/areka-seriko/src/looper_test_support.rs`（32 行目）— `on_surface_changed` に `at` を渡す。
- `crates/areka-seriko/src/looper_alloc_tests.rs` — 排他・背面・引き継ぎを書いた手作りの表の確保 0 の試験を足す。
- `crates/areka-seriko/src/bind_tests.rs` — 試験の文の要件番号（323・328・333 行目と R の付いた 16 か所）を外す。
- `LoopAnimation` を直に組む seriko の試験（14 ファイル）と `Animation` を直に組む seriko の試験 7 ファイル — `options` の欄を足す。

文書:
- `doc/COMPAT_ARCHITECTURE.md` — §8 の 834 行目（option を働かせない行）を直し、option の節を足す。
- `doc/ukadoc-coverage/ledger/assets.toml` — option の 4 項目（6116・6129・6142・6155 行目）の状態・持ち主・注記。生成物の `doc/ukadoc-coverage/report/*.md` を作り直す。
- `.kiro/steering/roadmap.md` — ウェーブ C44 の表の ② の欄に、一覧の外に手が届くファイルを足す。

### コンポーネントとファイル

| コンポーネント | ファイル |
|---|---|
| AnimationOptions・OptionLineReader | `crates/areka-parsers/src/shell/animation_options.rs` |
| OptionIssue | `crates/areka-parsers/src/shell/model.rs` |
| OptionDecode | `crates/areka-parsers/src/shell/decode.rs` |
| TargetSplit | `crates/areka-parsers/src/shell/pattern_word.rs`・`crates/areka-emo-compose/src/pattern_word.rs` |
| BackLayerPlan | `crates/areka-emo-compose/src/plan.rs` |
| BaseReplace | `crates/areka-emo-compose/src/plan_base.rs` |
| FrontGroup | `crates/areka-emo-compose/src/plan_mix.rs` |
| LoopOptions | `crates/areka-seriko/src/table_options.rs`・`crates/areka-seriko/src/table.rs` |
| ExclusiveGate | `crates/areka-seriko/src/looper_exclusive.rs` |
| StartOrder | `crates/areka-seriko/src/looper_trigger.rs`・`looper.rs`・`looper_calls.rs`・`looper_refresh.rs`・`table.rs` |
| ExclusiveEnd | `crates/areka-seriko/src/looper_exclusive.rs`（記録）・`looper_play.rs`・`looper_calls.rs`・`looper_stage.rs`（呼び手） |
| SharedCarry | `crates/areka-seriko/src/looper_shared.rs`・`crates/areka-seriko/src/pace.rs` |
| SurfaceLeave | `crates/areka-seriko/src/looper_stage.rs`・`actor.rs`・`actor_shell_arm.rs`・`looper_test_support.rs` |
| CompatDocs・CoverageLedger・WaveTable | `doc/COMPAT_ARCHITECTURE.md`・`doc/ukadoc-coverage/ledger/assets.toml`・`.kiro/steering/roadmap.md` |

### ウェーブ C44 の表の外に手が届くファイル

C44 の表の ② の一覧に無く、本設計が触るファイルは次のとおり。同じウェーブのほかの 5 本（`window-timed-directives`・`mouse-hover-event`・`end-task-helper-tree`・`reactor-settings-window`・`dola-keyframe-playback`）はどれも `areka-parsers` の `shell/`・`areka-seriko`・`areka-emo-compose` を触らないので、重なりは 0 のまま。

- parsers: `shell/animation_options.rs`（新）・`shell/animation_options_tests.rs`（新）・`shell/pattern_word.rs`・`shell/mod.rs`・`shell/model_format_issue_tests.rs`・`shell/decode_legacy_format_tests.rs`。
- seriko: `table_options.rs`（新）・`looper_exclusive.rs`（新）・`looper_shared.rs`（新）と兄弟の試験・`looper_trigger.rs`・`looper_calls.rs`・`looper_refresh.rs`・`pace.rs`・`actor_shell_arm.rs`・`looper_test_support.rs`・`looper_alloc_tests.rs`・`bind_tests.rs`・`LoopAnimation` を組む試験。
- emo-compose: `plan_mix.rs`・`pattern_word.rs`・`plan_background_tests.rs`（新）・`golden_tests_determinism_budget_tests.rs`。
- 表の一覧にあって触らないもの: `crates/areka-parsers/src/shell/legacy.rs`・`crates/areka-seriko/src/{looper_bind,looper_hover,parts_drop,parts,state}.rs`。
- 後のウェーブ: `plan_mix.rs` は `element-transform-draw` と分け合う見込み（C45 の棚卸で測り直す）。

## System Flows

### 刻み 1 回の中の開始と相手の停止（`exclusive`）

```mermaid
sequenceDiagram
    participant Tick as tick into
    participant Trig as fire top triggers
    participant Gate as exclusive gate
    participant Lot as lottery
    participant Prog as progress
    Tick->>Trig: due times sorted by time then exclusive first then id
    Trig->>Gate: holder at due
    Gate-->>Trig: blocked or open
    Trig->>Trig: blocked means commit with playing true
    Tick->>Lot: exclusive animations first then others
    Lot->>Gate: holder at now before drawing
    Tick->>Prog: start always exclusive first with gate
    Prog->>Gate: settle at now
    Gate->>Prog: targets removed and pictures cleared
    Prog->>Prog: advance plays
```

- 門はどの開始でも「その開始の時刻 `t` に、`started_at ≤ t` で `frame_at` が `Pending` か `Active` の排他のアニメーションが、候補を相手にするか」で決める（`always` の再生は `started_at ≤ t` なら再生している）。刻みの中で開始を処理する順に依らず、時刻どおりの答えになる。
- 相手の停止（`settle`）は、排他のアニメーションを `playback` に入れたその開始の時刻に呼ぶ（入れた所ごと）。進行の前にも呼ぶが、外す物が無ければ何もしない（同じ答えになる）。相手の呼び出しの働きは、排他の開始の時刻より後には当たらない。
- 刻みの時刻ちょうどの開始は、種類をまたいで「排他のアニメーション（抽選・`always`・引き金）→ ほか」の順に決める。刻みの時刻より手前の引き金は、今どおり時刻の順に先に回す。
- 抽選と `always` は、門に当たる animation で乱数を引かない（着せ替えと `hover` の門と同じ）。

### 面の切り替え（`shared-index` と `exclusive` の終わり）

```mermaid
sequenceDiagram
    participant Actor as actor show shell
    participant Stage as on surface changed
    participant Carry as shared carry
    participant Refresh as refresh
    Actor->>Stage: scope slot left cause at
    Stage->>Carry: capture shared plays at at
    Stage->>Stage: drain plays and log exclusive end if not captured
    Actor->>Refresh: refresh at
    Refresh->>Carry: place exclusive carries first then others
    Carry->>Refresh: back dated plays inserted
    Refresh->>Refresh: triggers and always with gate
    Refresh->>Refresh: settle then advance
```

- 控えは `cause` が `SurfaceChanged` のときだけ取る。`Hidden`・`StageFace`・`TableReplaced` では取らない。
- 置く前に、新しい面の animation の門（`may_start`）と排他の門（`holder_at`）を見る。置けなかった控えは捨て、その animation は今の決まりどおり扱われる。
- 引き継いだ再生は引き金より先に入るので、`runonce` は `Armed::commit(playing=true)` で 1 回として数えられる（要件 6.6）。

### 段の積み荷の並び（`background`）

```mermaid
graph LR
    Back[back block] --> FrontOpen[front open]
    FrontOpen --> Static[static layer]
    Static --> Front[front block]
    Front --> FrontClose[front close]
```

- 背面の塊が空の段は、今と同じ「静的層 → animation の層」で積み、`Step::Front` を積まない（要件 5.4・7.1）。
- 前面の層（静的層＋前面の塊）は `NestWord::Front` の入れ子として扱う。中の最初の項は `SOURCE_OVER` に読み替え、中に `SOURCE_OVER` でない項があるときだけまとめ（`GroupBegin`／`GroupEnd`）にする。まとめにした前面の層は、背面の塊の上に `SOURCE_OVER` で重なる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1, 1.2 | 3 語と `+` の組み合わせ・順を問わない | OptionLineReader | `read_option_line` | — |
| 1.3, 1.4 | ID の並びを `exclusive` にだけ当てる | OptionLineReader・TargetSplit | `read_option_line`・`split_targets` | — |
| 1.5 | 旧書式も同じ値 | OptionDecode | `decode_legacy_line` → `read_option_line` | — |
| 1.6 | 綴りどおりに見比べる | OptionLineReader | `read_option_line` | — |
| 1.7 | 後の行が勝つ | OptionDecode | `animation_slot(..).options = ..` | — |
| 1.8 | `surface`・`surface.append` で同じ | OptionDecode | `decode_animations`（両方のブレスが通る） | — |
| 1.9 | 書いていない animation は変えない | AnimationOptions・BackLayerPlan・LoopOptions | `AnimationOptions::default` | 段の並び |
| 1.10 | 追記の option だけの行は二重定義のまま | OptionDecode（畳み込みは変えない） | `fold.rs` の `add_lines` | — |
| 2.1, 2.2 | 知らない語・空の語 | OptionLineReader・OptionIssue | `AnimationOptionFault::{UnknownWord, EmptyWord}` | — |
| 2.3 | 崩れた並びで `exclusive` を外す | OptionLineReader | `UnclosedList`・`EmptyList` | — |
| 2.4 | `exclusive` の無い行の並び | OptionLineReader | `ListWithoutExclusive` | — |
| 2.5 | 着せ替えの animation の `exclusive` | OptionDecode | `ExclusiveOnBind` | — |
| 2.6 | 読めない要素を飛ばす | OptionLineReader・TargetSplit | `UnreadableTarget` | — |
| 2.7 | 1 行 1 件の `warn!` | OptionDecode・OptionIssue | `ShellIssue::AnimationOption` | — |
| 2.8, 2.9 | 働く行は記録しない・重ねた語 | OptionLineReader | 語の集合（`bool` の欄） | — |
| 2.10 | バルーンの面の option | OptionIssue（入力の道が無いことの確かめ） | — | — |
| 2.11 | 部品の中の `exclusive` | LoopOptions | `log_part_exclusive` | — |
| 3.1 | 相手を止め、残る絵も消す | ExclusiveGate | `settle` | 刻み 1 回 |
| 3.2 | 相手を新しく始めない | ExclusiveGate・StartOrder | `holder_at` | 刻み 1 回 |
| 3.3 | 相手でない animation は今どおり | ExclusiveGate・LoopOptions | `AnimationTable::excludes` | — |
| 3.4 | ほかの排他のアニメーションも始めない | ExclusiveGate | `holder_at` | — |
| 3.5 | 自分の呼び出しの相手も始めない | ExclusiveGate・StartOrder | `TopPlays::start` の門 | — |
| 3.6 | 着せ替えの animation を外す | LoopOptions | `ExclusiveTargets::AllButBinds` | — |
| 3.7 | 部品を相手にしない | ExclusiveGate | 一番上の `playback` だけを見る | — |
| 3.8 | ほかのキャラクターに当てない | ExclusiveGate | `(ActorKey, Slot)` ごとの `playback` | — |
| 3.9 | 開始と止めた相手の記録 | ExclusiveGate | `settle` の `info!` | — |
| 3.10 | 同じ時刻は排他を先 | StartOrder | 抽選の順・`due` の並び・`always` の順 | 刻み 1 回 |
| 4.1 | 終了の定義 | ExclusiveGate | `holder_at` の「再生している」 | — |
| 4.2, 4.3 | `always` の排他の間と、終わった後の始め直し | ExclusiveGate・StartOrder | `start_top_always` の門（`stopped_always` を付けない） | — |
| 4.4 | 抽選をためない | StartOrder | 門に当たる間は乱数を引かない | — |
| 4.5, 4.6 | `periodic`・`talk`・`runonce` をためない | StartOrder | `Armed::commit(playing=true)` | — |
| 4.7, 4.8 | `hover` のループと `hover+runonce` | StartOrder | 4.3・4.6 と同じ道 | — |
| 4.9 | 終了の記録 | ExclusiveEnd | `log_exclusive_end` | 面の切り替え |
| 5.1, 5.2 | 背面へ描き、不透明な所で隠れる | BackLayerPlan・FrontGroup | `open` の並び・`NestWord::Front` | 段の並び |
| 5.3 | 背面どうしの前後 | BackLayerPlan | `merged_ids` の順をそのまま使う | — |
| 5.4 | 背面の無い animation は変えない | BackLayerPlan・FrontGroup | 背面の塊が空なら今の並び | 段の並び |
| 5.5 | interval に依らない | BackLayerPlan | `options.background` だけで分ける | — |
| 5.6 | 描画メソッドと `base` | FrontGroup・BaseReplace | 背面の塊の最初の項・`replace_root` | — |
| 5.7 | 外形と当たり | BackLayerPlan | `plan_extent.rs` を変えない | — |
| 5.8 | 部品の面の中の背面 | BackLayerPlan | 段ごとの `open` | 段の並び |
| 6.1 | 同じ pattern 番号から続ける | SharedCarry・LoopOptions | `capture`・`place`・`shared_patterns` | 面の切り替え |
| 6.2 | 条件が欠けたら最初から | SharedCarry | `place` が置かない | 面の切り替え |
| 6.3 | 待ちを切り替えの時刻から数える | SharedCarry | `Pace::start_at_frame` | — |
| 6.4 | 切り替え後の定義で進める | SharedCarry | 新しい面の `LoopAnimation` で `Playback` を作る | — |
| 6.5 | 門が閉じていれば引き継がない | SharedCarry | `may_start` | 面の切り替え |
| 6.6 | `runonce` を 1 回と数える | SharedCarry・StartOrder | 引き金より先に置く | 面の切り替え |
| 6.7 | 排他の続きと終わり | SharedCarry・ExclusiveEnd | 排他の控えを先に置く・`log_exclusive_end` | 面の切り替え |
| 6.8 | 同じスコープの中だけ・差し替えで捨てる | SharedCarry・SurfaceLeave | 控えの鍵 `(ActorKey, Slot)`・`stop_slot_kind`・`retain_scopes` | — |
| 6.9 | 部品の時計を変えない | SharedCarry | 一番上の `playback` だけ | — |
| 6.10 | 引き継ぎの記録 | SharedCarry | `place` の `info!` | — |
| 7.1 | 書いていないシェルを変えない | 全部 | 既定値で今の道 | — |
| 7.2, 7.3 | 確保 0 | ExclusiveGate・SharedCarry・BackLayerPlan | 走査だけ・控えの使い回し・作業場を足さない | — |
| 8.1 | 読み方の試験 | OptionLineReader・OptionDecode | `animation_options_tests.rs`・`decode_legacy_format_tests.rs` | — |
| 8.2 | `exclusive` の試験 | ExclusiveGate・StartOrder | `looper_exclusive_tests.rs` | — |
| 8.3 | `background` の試験 | BackLayerPlan・BaseReplace・FrontGroup | `plan_background_tests.rs` | — |
| 8.4 | `shared-index` の試験 | SharedCarry | `looper_shared_tests.rs` | — |
| 8.5 | 確保の数の試験 | — | `looper_alloc_tests.rs`・`golden_tests_determinism_budget_tests.rs` | — |
| 9.1, 9.2 | §8 の節と旧書式の節の直し | CompatDocs | — | — |
| 9.3 | 網羅台帳の 4 項目と生成物 | CoverageLedger | `cargo run -p ukadoc-survey -- report`・`report-summary` | — |
| 9.4 | 要件番号の除去 | LoopOptions（`table.rs`）・`bind_tests.rs` | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| AnimationOptions・OptionLineReader | 読み手 | option の行を値と崩れの理由にする | 1.1〜1.6, 2.1〜2.4, 2.6, 2.8, 2.9 | TargetSplit (P0) | Service, State |
| OptionDecode | 読み手 | 新旧の書式の行を読み手へ渡し、1 行 1 件の記録にする | 1.5, 1.7〜1.10, 2.5, 2.7 | OptionLineReader (P0) | Service |
| OptionIssue | 読み手 | 崩れの記録の文 | 2.7, 2.10 | — | State |
| TargetSplit | 読み手・合成 | ID の並びの区切りと括弧の読み方を 1 つにする | 1.3, 2.6 | — | Service |
| BackLayerPlan | 合成 | 段の積み荷を背面・静的・前面に並べる | 5.1〜5.5, 5.7, 5.8 | AnimationOptions (P0) | Service |
| BaseReplace | 合成 | `base` の置き換えを 3 つの境で読む | 5.6 | BackLayerPlan (P0) | Service |
| FrontGroup | 合成 | 前面の層の最初の項の読み替えとまとめ | 5.2, 5.6 | BackLayerPlan (P0) | Service |
| LoopOptions | 再生 | 表の option の写しと相手の判定 | 2.11, 3.3, 3.6, 6.1, 9.4 | AnimationOptions (P0) | State |
| ExclusiveGate | 再生 | 開始の門・相手の停止・終了の記録 | 3.1〜3.9, 4.1〜4.3, 4.9 | LoopOptions (P0) | Service |
| StartOrder | 再生 | 6 つの開始に門を当て、同じ時刻は排他を先にする | 3.2, 3.5, 3.10, 4.4〜4.8 | ExclusiveGate (P0) | Service |
| ExclusiveEnd | 再生 | 再生が外れる所での終了の記録 | 4.1, 4.9, 6.7 | ExclusiveGate (P1) | Event |
| SharedCarry | 再生 | 面を離れる時の控えと、入る時の引き継ぎ | 6.1〜6.10 | LoopOptions (P0)・ExclusiveGate (P1) | Service, State |
| SurfaceLeave | 再生 | 面を離れる口に時刻を渡す | 6.1, 6.8 | SharedCarry (P0) | Service |
| CompatDocs・CoverageLedger・WaveTable | 文書 | §8・網羅台帳・ウェーブの表 | 9.1〜9.3 | — | — |

### 読み手

#### AnimationOptions・OptionLineReader

| Field | Detail |
|-------|--------|
| Intent | option の行の 2 つ目からの欄を、語の集合・ID の並び・崩れの理由にする |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.6, 2.1, 2.2, 2.3, 2.4, 2.6, 2.8, 2.9 |

**Responsibilities & Constraints**
- 純粋な関数で、記録を出さない（`element_options.rs` の `read_options` と同じ形）。崩れの理由は呼び手が `ShellIssue` にする。
- 語は `+` で分け、`exclusive`・`background`・`shared-index` と大文字・小文字まで同じ綴りのものだけを使う（1.6）。語の順と重ねは問わない（1.2・2.9）。
- ID の並びは 3 つ目の欄から `decode::pattern_target(fields, 2)` で継ぎ直した 1 つの文字列を読む。継いだ文字列が `(` で始まり `)` で終わらない、または `[` で始まり `]` で終わらないときは `UnclosedList`。`split_targets` で分けた要素のうち 10 進の数として読めるものだけを使い、読めない要素ごとに `UnreadableTarget` を足す（2.6）。読めた ID が 0 個なら `EmptyList` として `exclusive` を外す（2.3）。
- 括弧の無い並び（`exclusive,30`・`exclusive,1.3`）は、pattern定義の呼び出しと同じく受ける（1.3）。
- ID の並びの後ろに欄が残るときは `ExtraFields` を足し、並びは使う。

**Dependencies**
- Outbound: TargetSplit — 区切りと括弧（P0）
- Outbound: `decode::pattern_target` — 括弧の中のカンマの継ぎ直し（P0）

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
// crates/areka-parsers/src/shell/animation_options.rs
#[derive(Clone, Debug, PartialEq, Default)]
pub struct AnimationOptions {
    pub exclusive: Option<Exclusive>,
    pub background: bool,
    pub shared_index: bool,
}

/// `PartialEq` は手で書き、`line` を比べない（新旧の書式で原文が違っても同じ値にするため）。
#[derive(Clone, Debug)]
pub struct Exclusive {
    /// 相手の ID の並び。`None` は並びなし。`Some` は空でない。
    pub targets: Option<Box<[u32]>>,
    /// 記録に添えるブレスの見出しと行の原文。
    pub line: SourceLine,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnimationOptionFault {
    UnknownWord(Box<str>),
    EmptyWord,
    UnclosedList,
    EmptyList,
    ListWithoutExclusive,
    UnreadableTarget(Box<str>),
    ExclusiveOnBind,
    ExtraFields,
}

pub(crate) struct OptionLine {
    pub(crate) options: AnimationOptions,
    pub(crate) faults: Vec<AnimationOptionFault>,
}

/// `fields[0]` は鍵（`animationN.option` か `Noption`）。2 つ目からを読む。
pub(crate) fn read_option_line(fields: &[String], line: SourceLine) -> OptionLine;
```
- Preconditions: `fields.len() >= 1`。`line` は `Reading` の見出しと `fields.join(",")`。
- Postconditions: `faults` が空 ⇔ 行のすべての語と並びが働く（2.8）。`exclusive` が `Some` なら `targets` は `None` か空でない並び。
- Invariants: 同じ入力には同じ出力（決定論）。
- `Exclusive` の `PartialEq` は `targets` だけを比べる。`line` は記録（部品の中の `exclusive`・2.11）に添えるためだけに持ち、値の比べに入れない。これで旧書式 `0option,exclusive,(1,3)` と新しい書式 `animation0.option,exclusive,(1,3)` が同じ `Animation` になる（1.5）。

#### OptionDecode

| Field | Detail |
|-------|--------|
| Intent | 新旧の書式の option の行を同じ読み手へ渡し、ブレスの終わりに 1 行 1 件の記録にする |
| Requirements | 1.5, 1.7, 1.8, 1.9, 1.10, 2.5, 2.7 |

**Responsibilities & Constraints**
- `decode_animations` の新しい書式の腕（今の 481〜488 行目）と `decode_legacy_line` の旧書式の腕（535〜540 行目）は、どちらも `read_option_line` を呼び、`animation_slot(..).options` を上書きする（1.5・1.7）。`saw_modern`・`saw_legacy` の呼び方は変えない。
- 記録はブレスの終わりまで控える（行ごとに `(animation ID, 原文, faults)`）。ブレスを読み終えたら、各 animation の最後の option の行について、`interval.needs_bind()` が真で `exclusive` があれば `exclusive` を `None` にし、その行の faults に `ExclusiveOnBind` を足す（2.5）。faults が空でない行だけを `ShellIssue::AnimationOption` にして `Reading` へ積む（2.7・2.8）。後の行に上書きされた行の記録も、書かれた行として残す。
- `surface*` と `surface.append*` は同じ `decode_animations` を通るので、読み方は同じ（1.8）。追記の先勝ち（`fold.rs`）は変えず、既にある番号の option だけの追記は今の二重定義の `warn!` で捨てる（1.10）。
- 控えの入れ物はブレス 1 つの読み取りの中だけで使う（読み込みの時の確保で、待機のフレームには関わらない）。

**Contracts**: Service [x]

#### OptionIssue

| Field | Detail |
|-------|--------|
| Intent | 崩れた option の行の `warn!` の文を作る |
| Requirements | 2.7, 2.10 |

**Responsibilities & Constraints**
- `ShellIssue::OptionIgnored { heading, text }` を消し、`ShellIssue::AnimationOption { heading: String, text: String, faults: Box<[AnimationOptionFault]> }` を足す。`severity` は WARN。
- 文は `shell: {file} のブレス `{heading}` の `{text}` は{理由1}・{理由2}…ので{効き}`。理由と効きは faults ごとに決める（例: `UnknownWord("exclusiv")` は「知らない語 `exclusiv` がある」「その語を使わない」、`ExclusiveOnBind` は「着せ替えの animation の `exclusive` は ukadoc で定めが無い」「`exclusive` を働かせない」）。
- バルーンの面は `crates/areka-emo-present/src/balloon.rs` の `synthetic_surfaces_txt` が element だけの surfaces.txt を合成して読むので、animation の行が読み手に届かない（2.10）。`OptionIgnored` は出す場面が無くなるので消す。

**Contracts**: State [x]

#### TargetSplit

| Field | Detail |
|-------|--------|
| Intent | ID の並びの区切りと括弧の読み方を、pattern定義の呼び出しと option の行で分け合う |
| Requirements | 1.3, 2.6 |

**Contracts**: Service [x]

##### Service Interface
```rust
// crates/areka-parsers/src/shell/pattern_word.rs
/// 外側の `(…)` か `[…]` を 1 組外し、`,` と `.` で分けた要素（空の要素も返す）。
pub fn split_targets(target: &str) -> impl Iterator<Item = &str>;
```
- `crates/areka-emo-compose/src/pattern_word.rs` の `call_targets` は、要素を `split_targets` から受け、どれか 1 つでも数でなければ今どおり `Err` を返す（呼び出しの決まりは変えない）。

### 合成

#### BackLayerPlan

| Field | Detail |
|-------|--------|
| Intent | 段の積み荷を、背面の塊 → 前面の層（静的層＋前面の塊）の順に積む |
| Requirements | 5.1, 5.2, 5.3, 5.4, 5.5, 5.7, 5.8 |

**Responsibilities & Constraints**
- `push_bind_layer` は今どおり `merged_ids`（`animation-sort` で並べた ID）と `claims`（`insert` の差し込み）を 1 回だけ作る。積むのは `Depth::Back`（`options.background` が真）と `Depth::Front`（偽）の 2 回に分け、それぞれ `merged_ids` の順を保って絞る（5.3）。新しい作業の列は足さない。
- `open` の並び:
  1. `start = steps.len()`。背面の塊を積む（`Depth::Back`）。
  2. 背面の塊が空でなければ `Step::Front { surface, x, y }`（前面の層の開き）を積む（6 で閉じを積むかの判断は、`replace_root` の後に背面の塊が空でないかで決め直す。背面の塊が `base` のコマだけで、置き換えで空になったときは開きも外す）。
  3. `static_start = steps.len()`。静的層を積む。
  4. `mid = steps.len()`。前面の塊を積む（`Depth::Front`）。
  5. `replace_root(s, level, start, static_start, mid)`。
  6. 背面の塊が空でなければ、前面の層を閉じる印を段の印（`FrameMark`）に持たせ、段の終わりで積む。入れ子の段の予算の切り詰め（`budget.take_up_to`）が段の中身を削っても、開きと閉じの対がずれない。
- 背面の塊が空の段は、1・2・6 で何も積まず、今と同じ積み荷になる（5.4・7.1）。
- 分け方は animation の option だけで決め、interval の種類を見ない（5.5）。入れ子の段も同じ `open` を通るので、部品の面の中の背面はその面のベースサーフェスの後ろに描かれる（5.8）。
- `insert` で差し込まれた animation は、差し込んだ animation の塊の中に描く（差し込まれた側の `background` は使わない）。
- 外形（`plan_extent.rs`）は層の和で描く順に依らず、当たりは描いた絵の α から取るので、変えない（5.7）。

**Dependencies**
- Inbound: `Composer` — 段ごとの `open`（P0）
- Outbound: BaseReplace・FrontGroup（P0）

**Contracts**: Service [x]

##### Service Interface
```rust
// crates/areka-emo-compose/src/plan_stage.rs（Step は plan.rs）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Depth { Back, Front }


pub(crate) enum Step {
    Op(BlitOp),
    Enter { surface: u32, x: i64, y: i64, word: NestWord },
    /// 背面のある段の前面の層（静的層＋前面の塊）の開き。閉じは段の印に持たせる。
    Front { surface: u32, x: i64, y: i64 },
}

pub(crate) fn push_bind_layer(s: &mut PlanScratch, level: &Level<'_>, depth: Depth);
```
- 走査は `Step::Front { surface, x, y }` を `Mark::Open { at, surface, x, y, word: NestWord::Front }` に写し、段の印（`FrameMark.front`）を立てる。段の終わりでその印が立っていれば `Mark::Close { at }` を積む。
- 作業場の列（`PlanScratch::capacities` の 18 項目）は増やさない。

#### BaseReplace

| Field | Detail |
|-------|--------|
| Intent | `base` の置き換えを、背面の塊・静的層・前面の塊の 3 つの境で読む |
| Requirements | 5.6 |

**Responsibilities & Constraints**
- `winner` は描く順の最後の `base` を勝ちにする。前面の塊 `[mid..)` を後ろから、次に背面の塊 `[start..static_start)` を後ろから探す（描く順は背面 → 前面なので、前面の `base` が背面の `base` に勝つ）。
- 勝ちがあれば、背面と前面の両方から `base` の `Step::Enter` を外し（勝ちと負けの両方）、静的層 `[static_start..mid)` を勝ちの面の 1 つの `Step::Enter { word: Base }` に置き換える。背面の塊は残る。
- `root_base` は新しい作業場で `push_bind_layer` を `Back`・`Front` の順に 2 回呼び、同じ探し方で勝ちを求める。

**Contracts**: Service [x]

##### Service Interface
```rust
// crates/areka-emo-compose/src/plan_base.rs
pub(crate) fn replace_root(
    s: &mut PlanScratch,
    level: &Level<'_>,
    start: usize,
    static_start: usize,
    mid: usize,
) -> Option<u32>;
```
- Preconditions: `start <= static_start <= mid <= s.steps.len()`。背面の塊が空なら `start == static_start`（今の呼び方と同じ答え）。

#### FrontGroup

| Field | Detail |
|-------|--------|
| Intent | 前面の層の最初の項を `SOURCE_OVER` に読み替え、要るときだけまとめにする |
| Requirements | 5.2, 5.6 |

**Responsibilities & Constraints**
- `NestWord::Front` を足す。`push_items` は、前面の層をまとめにするときだけ開きの印で「最初の項」の印を立て直す（まとめにしないときに立て直すと、描く項が 1 つも無い層で印が閉じた後まで残る）。まとめにしないのは、前面の層の項がすべて `SOURCE_OVER` のときで、このときは読み替えが要らない。まとめにするかは今の入れ子と同じく、中に `SOURCE_OVER` でない項があるときだけ。まとめの重ね方は `SOURCE_OVER`。
- これで、ベースサーフェスの最初の element の語が `overlay` 以外でも、前面の層は透明の上に描かれてから背面の上に `SOURCE_OVER` で重なり、ベースサーフェスの不透明な所が背面の絵を隠す（5.2）。前面の塊の animation の語は、背面の絵を含まない前面の層の中で働くので、背面の無いときと同じ意味になる（5.4）。
- 背面の塊は段の最初の項から始まるので、背面の塊の最初の項は今の決まりどおり `SOURCE_OVER` に読み替えられ、ほかの項の語は背面の塊の中で働く（5.6）。

**Contracts**: Service [x]

##### Service Interface
```rust
// crates/areka-emo-compose/src/plan_mix.rs
pub(crate) enum NestWord {
    Mix(Mix),
    Asis,
    Base,
    /// 背面のある段の前面の層（まとめにするときは `SOURCE_OVER`）。
    Front,
}
```

### 再生

#### LoopOptions

| Field | Detail |
|-------|--------|
| Intent | 読み手の option を seriko の表へ写し、排他の相手を判定する |
| Requirements | 2.11, 3.3, 3.6, 6.1, 9.4 |

**Responsibilities & Constraints**
- 表を組む所（`table.rs` の `from_world_and_films` の 410〜416・468〜475 行目）で、pattern 番号の昇順に並べた `patterns` から `LoopOptions` を作る。`shared-index` のときだけ、`frames` と同じ並びの pattern 番号の列（`shared_patterns`）を持つ（`LoopFrame` に欄を足さない）。
- `lottery`（面ごとの抽選の順）を「排他のアニメーションを先・それぞれ ID の順」に並べる。排他のアニメーションの無い面は今と同じ順（3.10・7.1）。
- 部品の面（`nest` の部品の鍵が指す面）の animation に `exclusive` があれば、表を組んだ後に (面, animation) ごとに 1 件の `warn!` を残す（2.11）。文に `Exclusive::line` の見出しと原文を添える。
- films と imports の `LoopAnimation` は `LoopOptions::default()`。
- 記録の文の要件番号 8 か所（236・255・379・390・403・423・464・540 行目）を外す。文を読む試験は同じ変更で直す（9.4）。

**Contracts**: State [x]

##### State Management
```rust
// crates/areka-seriko/src/table_options.rs
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoopOptions {
    pub exclusive: Option<ExclusiveTargets>,
    /// `shared-index` のとき、`frames` と同じ並びの pattern 番号。
    pub shared_patterns: Option<Box<[u32]>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExclusiveTargets {
    /// 並びなし: 同じ面の、着せ替えの animation でないすべて。
    AllButBinds,
    Listed(Box<[u32]>),
}

impl AnimationTable {
    /// 面 `surface_id` の排他のアニメーション `exclusive` の相手が `other` か（自分は相手にしない）。
    pub(crate) fn excludes(&self, surface_id: u32, exclusive: &LoopAnimation, other: &LoopAnimation) -> bool;
}
```
- `excludes`: `self.options.exclusive` が `None`、または `other.id == self.id` なら偽。純粋な `bind` は偽（呼び出しの `start` で再生の行を持てるので、表の側で明示して外す・3.6）。`AllButBinds` は着せ替えの animation（`needs_bind` か `bind+random`）でないもの（3.6）。`Listed(ids)` は `ids.contains(&other.id)`（並びに書けば、再生を持つ着せ替えの animation も相手）。純粋な `bind` を知っているのは表だけなので、`LoopAnimation` でなく表に置く。
- `LoopAnimation` の欄 `options` は、ほかの欄と同じ公開の度合いにする。

#### ExclusiveGate

| Field | Detail |
|-------|--------|
| Intent | 排他のアニメーションが再生している間、相手を始めさせず、相手の再生と絵を外す |
| Requirements | 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 3.9, 4.1, 4.2, 4.3, 4.9 |

**Responsibilities & Constraints**
- 状態を持たない。排他の有無は、その (スコープ, スロット) の `playback` と面の表から毎回求める（4.1 の終了に追加の印が要らない・確保 0）。
- 「時刻 `t` に再生している」: `started_at ≤ t` で、`always` なら常に、ほかは `frame_at(frames, pace, t − started_at)` が `Pending` か `Active`。最後のコマを過ぎた（`FinishedResidual`）・`-1` に着いた（`Stopped`）ものは再生していない（4.1・M1）。
- 一番上の `playback` だけを見るので、部品の時計（`parts.rs`）は相手にならない（3.7）。鍵が (スコープ, スロット) なので、ほかのキャラクターに当たらない（3.8）。
- `settle` は相手の再生を `playback` から外し、相手のコマを `PatternState` から外す（再生している相手も、絵が残っている相手も・3.1・M3）。`always` の相手は欄を `set_blank`（何も描かない）にし、合成が経過 0 の絵（`always_rest_target`）を描かないようにする。呼び出しの `stop` とは違い、`stopped_always` に印を付けない（`always` の相手は排他の終了の時刻から頭で始まる・4.3）。外した相手ごとに `info!` を 1 件残す（3.9）。
- `settle` は外す物が無ければ何もしない。進行の前に毎回呼んでよい。外すときは一時の列を作らず、`plays.retain` と `pattern.remove` で外す（確保 0）。

**Dependencies**
- Inbound: StartOrder（P0）・SharedCarry（P1）
- Outbound: `timeline::frame_at`（P0）・`PatternState::remove`（P0）・`push_top`（記録の履歴・P1）

**Contracts**: Service [x]

##### Service Interface
```rust
// crates/areka-seriko/src/looper_exclusive.rs
/// 時刻 `at` に `candidate` の開始を止める、再生中の排他のアニメーションの ID。
pub(super) fn holder_at(
    plays: &SlotPlayback,
    (table, gates): (&AnimationTable, &SlotGates<'_>),
    surface_id: u32,
    candidate: &LoopAnimation,
    at: TimePoint,
) -> Option<u32>;

/// 門が開いた `always` の開始の時刻（排他の終わり＝最後のコマを過ぎた・呼び出しで止めた・門が閉じた時刻のうち最も遅いもの。無ければ `at`）。
pub(super) fn reopened_at(
    plays: &SlotPlayback,
    (table, gates): (&AnimationTable, &SlotGates<'_>),
    history: &CellHistory,
    surface_id: u32,
    candidate: &LoopAnimation,
    at: TimePoint,
) -> TimePoint;

/// 時刻 `at` に再生している排他のアニメーションの相手の再生とコマを外す。
pub(super) fn settle(
    plays: &mut SlotPlayback,
    pattern: &mut PatternState,
    history: &mut CellHistory,
    key: &(ActorKey, Slot),
    (table, gates): (&AnimationTable, &SlotGates<'_>),
    surface_id: u32,
    at: TimePoint,
);

#[derive(Clone, Copy, Debug)]
pub(super) enum ExclusiveEndCause { Finished, Stopped, Called, GateClosed, SurfaceChanged, Evicted, Replaced }

pub(super) fn log_exclusive_end(key: &(ActorKey, Slot), animation_id: u32, cause: ExclusiveEndCause);
```
- 門の閉じた排他（進行が外す `undressed`）は、門の判定にも相手の停止にも数えない。呼び出しで止めた時刻は、この評価の `CellHistory` に残る控えから読む。hover の乗っている間ループは `max(終わり, hover_since)` で始める。
- Postconditions（`settle`）: 戻った後、`at` に再生している排他のアニメーション X について、`table.excludes(surface, X, Y)` な Y は `plays` にも `pattern` の一番上のコマにも無い。
- 記録: 開始の相手の停止は `info!(scope, slot, animation_id = by, stopped = id, "seriko: 排他のアニメーションが相手を止めた")`。終了は `info!(scope, slot, animation_id, cause, "seriko: 排他のアニメーションが終わった")`。

#### StartOrder

| Field | Detail |
|-------|--------|
| Intent | 6 つの開始に排他の門を当て、同じ時刻の開始は排他のアニメーションを先に決める |
| Requirements | 3.2, 3.5, 3.10, 4.4, 4.5, 4.6, 4.7, 4.8 |

**Responsibilities & Constraints**

| 開始 | 門を見る時刻 | 門に当たったとき | 同じ時刻の順 |
|---|---|---|---|
| 抽選（`tick_into`） | 刻みの時刻 `now` | 乱数を引かずに飛ばす（4.4） | 表の `lottery` の順（排他を先） |
| 3 語の引き金（`fire_top_triggers`） | 時機の時刻 `due` | `Armed::commit(anim, due, playing=true, ..)` で消費し、始めない（4.5・4.6・4.8） | `work.due` を (時刻, 排他でない, ID) で並べる |
| `always`・hover のループ（`start_top_always`） | 刻みの時刻（作り直しでは `at`） | 作らない。`stopped_always` に印を付けない（4.2・4.3・4.7）。門が開いたら、排他の終了の時刻（`frame_at` から求めた最後のコマを過ぎた時刻・止めた・門が閉じた時刻）を `started_at` にして頭から作る | 排他のアニメーションを先に回し、次にほかを回す |
| 呼び出しの `start`（`TopPlays::start`） | 呼び出しの時刻 | 始めず、`debug!` を残す（3.5） | 呼び出しの今の順 |
| 面に入った作り直し（`refresh`） | `at` | 上の 2 行と同じ部品を通る（3.2） | 上と同じ |
| hover の始め直し（`renew_hovered`） | — | 始めるのは上の引き金と `always` なので、そこで門に当たる | — |

- `TopPlays::start` は `plays` と `anims` を持つので、`holder_at` をそのまま呼べる。排他のアニメーション自身の呼び出しで始める相手も、自身が再生しているので門に当たる（3.5・M2）。
- 進行の段（`tick_into` の (3)+(4)・`refresh` の `advance_top_plays` の前）で `settle` を呼ぶ。`always` の開始とコマの写し（`draft.copy_from`）の後、`advance_top_plays` の前に置く。
- 同じ時刻の順（3.10）: 刻みの時刻ちょうどの開始は、抽選・`always`・引き金をまたいで排他のアニメーションを先に決める。手順は「(1) 時刻が `now` より前の引き金を時刻の順に回す → (2) `now` の排他のアニメーション（`always`・抽選・`now` ちょうどの引き金）を回す → (3) `now` のほかの開始を回す」。面に入った作り直し（`refresh`）の `at` も同じ順にする。排他のアニメーションどうしが互いを相手にするときは、ID の小さい方が先に始まり、もう一方は門に当たる。どの開始でも、排他のアニメーションを入れた所でその時刻の `settle` を呼ぶので、相手の開始の記録と頭のコマの働きは出ない。

**Contracts**: Service [x]

##### Service Interface
```rust
// crates/areka-seriko/src/looper.rs（TickWork の欄の型だけを替える）
struct TickWork {
    ids: Vec<u32>,
    /// (時機の時刻, 排他のアニメーションでない, animation ID) の昇順。
    due: Vec<(TimePoint, bool, u32)>,
    starts: Vec<TimePoint>,
}
```
- 引き金は `plan_top_triggers`（`work.due` を埋める）と `fire_top_triggers`（`due` の切れ端を回す）に分け、(1)→(2)→(3) の段ごとに回す。段の組み立ては `looper_start.rs` の `start_top_at`。`start_top_always` は新しい `always` を始めたかを返し、「`always` の開始 → `settle` → `run_top_calls`」を新しい `always` が出なくなるまで（面の animation の数を上限に）回す。

#### ExclusiveEnd

| Field | Detail |
|-------|--------|
| Intent | 排他のアニメーションの再生が外れる所で、終了を記録する |
| Requirements | 4.1, 4.9, 6.7 |

**Responsibilities & Constraints**
- 呼ぶ所（排他のアニメーションのときだけ）:
  - `looper_play.rs` の `put_top_play` の `FinishedResidual`（`Finished`）・`Stopped`（`Stopped`）。
  - `looper_play.rs` の `advance_top_plays` の「表に無い」（`Replaced`）・`!may_continue`（`GateClosed`）。
  - `looper_calls.rs` の `TopPlays::stop`（`Called`）。
  - `looper_stage.rs` の `on_surface_changed`（`SurfaceChanged`・引き継ぎの控えに取ったものを除く）・`stop_slot_kind`・`retain_scopes`（`Replaced`）。
  - `settle` がほかの排他のアニメーションを外したとき（`Evicted`）。
  - `SharedCarry::place` が控えた排他の再生を置けなかったとき、または切り替え後の animation に `exclusive` が無いとき（`SurfaceChanged`・6.7）。
- 記録の時刻は、再生が外れる刻みの時刻。門の答え（`holder_at`）は記録の時刻に依らず、`frame_at` の時刻どおりに開く（4.1）。

**Contracts**: Event [x]

##### Event Contract
- Published events: `info!` 1 件（スコープ・スロット・animation ID・原因）。
- Ordering / delivery guarantees: 1 つの再生につき 1 回（再生を `playback` から外す所でだけ出す）。

#### SharedCarry

| Field | Detail |
|-------|--------|
| Intent | `\s` で面を離れる時に `shared-index` の再生の今の pattern 番号を控え、入る時に同じ番号のコマから続ける |
| Requirements | 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 6.7, 6.8, 6.9, 6.10 |

**Responsibilities & Constraints**
- 控え（`capture`）: `on_surface_changed` が `SurfaceChanged` で呼ばれたとき、捨てる前に、離れる面の `playback` のうち `options.shared_patterns` を持ち時刻 `at` に再生している再生について、`frame_at` が `Active(i)` なら `shared_patterns[i]`、`Pending` なら「まだ出していない」を控える。排他のアニメーションかどうかも控える。
- 置き（`place`）: 直後の `refresh(at)` で、`renew_hovered` と `arm_slot` の後、`advance_top_anchors` と引き金の前に呼ぶ。排他のアニメーションの控えを先に置き、次にほかを置く（6.7）。入った面の同じ ID の animation について、次をすべて満たすときだけ置く（6.1・6.2・6.5）:
  - `options.shared_patterns` がある。
  - 控えの pattern 番号と同じ番号のコマ `j` がある（「まだ出していない」の控えは `j = 0` とみなし、`started_at = at` で置く）。
  - `may_start(&top_gates(..))` が真で、`holder_at(.., at)` が `None`。
  - `Pace::start_at_frame` が開始の時刻を返す（下の制約）。
- 置く再生は `Playback { started_at, acts_through: Some(at), pace }`。`acts_through = at` なので、引き継いだコマとその前のコマの働き（呼び出し）は当て直さない。以後は切り替え後の animation の定義・待ち・interval で進む（6.4）。
- 引き金より先に置くので、`runonce` は `Armed::commit(playing=true)` で 1 回として数えられ、面を見せた時刻にもう一度始まらない（6.6）。`always` は `start_top_always` が「既に在る」で作らない。
- 控えは `(ActorKey, Slot)` と時刻 `at` を鍵にし、同じ鍵の `refresh(at)` が使った後に空にする。`stop_slot_kind`・`retain_scopes`・ほかの鍵の `refresh` でも空にする（6.8）。
- 一番上の `playback` だけを扱い、部品の時計の持ち越しを変えない（6.9）。
- 置いたら `info!(scope, slot, animation_id, pattern, "seriko: shared-index で前の面の続きから再生")` を残す（6.10）。

**Dependencies**
- Inbound: SurfaceLeave（P0）・`refresh`（P0）
- Outbound: ExclusiveGate（P1）・`Pace::start_at_frame`（P0）・ExclusiveEnd（P1）

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
// crates/areka-seriko/src/looper_shared.rs
#[derive(Debug, Default)]
pub(super) struct SharedCarry {
    key: Option<((ActorKey, Slot), TimePoint)>,
    /// (animation ID, 控えた pattern 番号（None はまだ出していない）, 排他のアニメーションか)
    items: Vec<(u32, Option<u32>, bool)>,
}

impl SharedCarry {
    pub(super) fn capture(&mut self, key: &(ActorKey, Slot), plays: &SlotPlayback, anims: &[LoopAnimation], at: TimePoint);
    pub(super) fn place(
        &mut self,
        key: &(ActorKey, Slot),
        plays: &mut SlotPlayback,
        anims: &[LoopAnimation],
        gates: &SlotGates<'_>,
        at: TimePoint,
        wait: &mut LoopRng,
    );
    pub(super) fn clear(&mut self);
}

// crates/areka-seriko/src/pace.rs
impl Pace {
    /// コマ `frame` が時刻 `at` にちょうど今のコマになる開始の時刻と選び。
    /// `frame` より前に止めるコマ（`-1`）がある・時刻が引けないときは `None`。
    pub(crate) fn start_at_frame(
        anim: &LoopAnimation,
        frame: usize,
        at: TimePoint,
        wait_rng: &mut LoopRng,
    ) -> Option<(TimePoint, Pace)>;
}
```
- `start_at_frame`: `Pace::start(anim, at, rng)` で選びを引き、周 0 の待ちで `t_j = Σ_{k≤j} wait` を求め、`started_at = at − t_j` として、選びの起点（`lap_start`）を `started_at` に合わせて返す（6.3）。`stop_frame(frames, j)` が `Some` の `always` でない animation と、`at − t_j` が引けないときは `None`（「Open Questions / Risks」の 5）。
- `items` の容量は使い回す（面の切り替えの瞬間だけ伸びる・7.3 は切り替えの瞬間を数えない）。

#### SurfaceLeave

| Field | Detail |
|-------|--------|
| Intent | 面を離れる口に時刻を渡し、引き継ぎの控えを取らせる |
| Requirements | 6.1, 6.8 |

**Responsibilities & Constraints**
- `on_surface_changed(&mut self, scope, slot, left, cause, at: TimePoint)`。呼び手 3 か所（`actor.rs` の 616・687 行目、`actor_shell_arm.rs` の 125 行目）は、直後の `refresh` に渡す `at`（`cue.fire_time`）をそのまま渡す。試験の補助（`looper_test_support.rs` の 32 行目）も同じ。
- 捨てる前に `carry.capture` を呼び（`SurfaceChanged` のときだけ）、捨てた排他のアニメーションのうち控えに取らなかったものの終了を記録する。

**Contracts**: Service [x]

### 文書

#### CompatDocs・CoverageLedger・WaveTable

- `doc/COMPAT_ARCHITECTURE.md` §8 の 834 行目の「`option` の行は…働かせず」の行を、「option の行は新旧どちらも読み、働かせられない書き方だけを 1 行 1 件の `warn!` に残す（節「animation の option」）」に直す（9.2）。836 行目の後に節「animation の option（`exclusive`・`background`・`shared-index`）」を足し、ukadoc の要約・areka の決め（要件 2〜6・`hover` との組み合わせ・SSP の測り M1〜M3・本設計の決め 1〜9）・判定する試験のファイル・出典 spec を書く（9.1）。
- `doc/ukadoc-coverage/ledger/assets.toml` の 4 項目を `status = "implemented"`・`owner = "seriko-animation-options"` にし、注記を「壊れ方: 見た目の差。記録: なし」で始めて、働きの場所と崩れの `warn!` と §8 の節を書く。`cargo run -p ukadoc-survey -- report` と `cargo run -p ukadoc-survey -- report-summary` で生成物を作り直す（9.3）。
- `.kiro/steering/roadmap.md` のウェーブ C44 の表の ② の欄に、「ウェーブ C44 の表の外に手が届くファイル」の一覧を足す（設計の段で済ませる）。

## Data Models

### Domain Model

- **option の値**（`AnimationOptions`）: 読み手の `Animation` の欄。既定は「option なし」。畳み込みは `Animation` を `clone` するので、何もせずに合成と seriko へ運ばれる。
- **排他の相手**（`ExclusiveTargets`）: 並びなし（`AllButBinds`）か、空でない並び（`Listed`）。着せ替えの animation の `exclusive` は読み手が落とすので、seriko に届く排他のアニメーションは着せ替えの animation でない。
- **再生している**: `playback` に在り、時刻 `t` で `started_at ≤ t` かつ `frame_at` が `Pending`／`Active`（`always` は在れば再生している）。排他の門と終了は、この 1 つの定義から決まる。
- **引き継ぎの控え**（`SharedCarry`）: 面を離れた時刻と同じ時刻の作り直しの間だけ在る。シェル・ゴーストの差し替え、スコープの消滅で捨てる。

### Data Contracts & Integration

- `Animation { id, interval, patterns, options }`。`Animation` を直に組む所は `options: AnimationOptions::default()` を足す（読み手 1 か所と試験 26 ファイル）。
- `LoopAnimation { id, trigger, needs_bind, once_first, hover, frames, options }`。直に組む seriko の試験 14 ファイルは `options: LoopOptions::default()` を足す。
- `ShellIssue::AnimationOption { heading, text, faults }` は `ShellIssue` の網羅の `match`（`severity`・`message_in`）に腕を足す。`ShellIssue` は `#[non_exhaustive]` を付けない今の決まりのまま。

## Error Handling

### Error Strategy

- 読み手は崩れた行を捨てず、働く語だけを使う（2.1〜2.4・2.6）。崩れは `ShellIssue::AnimationOption` の `warn!` 1 件にまとめる。
- seriko と合成は失敗を返さない。門に当たった引き金と呼び出しの開始は記録（`debug!`）を残して見送り、相手の停止と終了は `info!` を残す。`panic` は使わない。
- `Pace::start_at_frame` が `None` を返すときは、引き継がずに今の決まりへ戻す（6.2 と同じ見え方）。

### Monitoring

| 出来事 | 水準 | 中身 |
|---|---|---|
| 崩れた option の行 | `warn!` | ファイル名・ブレスの見出し・行の原文・理由と効き |
| 部品の中の `exclusive` | `warn!` | 面・animation ID・見出し・原文 |
| 排他のアニメーションが相手を止めた | `info!` | スコープ・スロット・排他の ID・止めた ID |
| 排他のアニメーションの終了 | `info!` | スコープ・スロット・ID・原因 |
| 門に当たって見送った引き金と呼び出しの開始（抽選と `always` は毎刻み見るので記録しない） | `debug!` | スコープ・スロット・候補の ID・排他の ID・開始の種類 |
| `shared-index` の引き継ぎ | `info!` | スコープ・スロット・animation ID・pattern 番号 |

## Testing Strategy

### 読み手（8.1）

- `animation_options_tests.rs`: `exclusive`・`background`・`shared-index` の単独と `+` の組み合わせ（順の入れ替え・重ね）、`exclusive,(1,3,5)`・`[1,3]`・`1.3`・括弧なし、`exclusive+background,(1,3)` の並びが `exclusive` だけに付くこと、`Exclusive`・`exclusiv`・空の語・`exclusive+`・`(1,3`・`()`・`(1,まばたき,3)`・`background,(1,3)`・並びの後ろの欄、のそれぞれの値と faults。
- `decode_legacy_format_tests.rs`: 旧書式の `0option,exclusive,(1,3)` と新しい書式の `animation0.option,exclusive,(1,3)` が同じ `Animation` になる（1.5）。崩れた行は新旧どちらも 1 行 1 件、働く行は 0 件（2.7・2.8）。同じ ID の 2 行は後の行が勝ち、前の行の崩れも記録に残る（1.7）。
- `decode_tests_append_tests.rs`: `surface.append` の新しい番号の option は読まれ、既にある番号の option だけの追記は二重定義の `warn!` で捨てられる（1.8・1.10）。
- 着せ替えの animation（`bind`・`bind+always`・`bind+random`）の `exclusive` は値から落ち、`ExclusiveOnBind` の記録が 1 件残る（2.5）。option の行の後に interval の行を書いても同じ。
- `model_format_issue_tests.rs`: `AnimationOption` の文（ファイル名・見出し・原文・理由）。

### `exclusive`（8.2）

`looper_exclusive_tests.rs`（注入した時刻で `tick_into`・`refresh` を進める）:
- 排他の開始で、再生中の相手と絵の残る相手が排他の開始の時刻に消え、止めた相手ごとに記録が残る。`always` の相手は欄が空になり（合成の計画に経過 0 の絵が出ない）、`stopped_always` に印が付かない（3.1・3.9・M3）。刻みの途中で始まった排他の後、相手の呼び出しの働きが当たらない。
- 再生中は、抽選（乱数を引かないこと）・`periodic`・`runonce`・`talk`・`always`・呼び出しの `start`・面に入った作り直しの、どれでも相手が始まらない。相手でない animation（並びに無い・着せ替え）は始まる（3.2・3.3・3.5・3.6）。
- ID の並び `(30)` のとき、30 だけが止まり、ほかは動き続ける。
- 終了の後: `always` は頭から、`random` は次の抽選から、`periodic`・`talk` は次の時機から、`runonce` は始まらない。`hover` のループは乗っていれば頭から、`hover+runonce` は始まらない（4.3〜4.8）。終了の記録が原因つきで 1 件残る（4.9）。
- 刻みの途中で終わる排他: 刻み 33 ms の中で 10 ms に最後のコマを過ぎ、20 ms に `periodic` の時機があるとき、`periodic` が 20 ms に始まる（4.1・M1）。
- 同じ時刻: 抽選で ID の小さい相手と排他のアニメーションが同じ刻みに当たったとき、相手の開始の記録が残らない。面に入った時刻に相手の `runonce` と排他の `always` が来たとき、相手の開始の記録も頭のコマの呼び出しも出ない。`now` ちょうどの引き金と抽選の排他でも同じ。互いを相手にする排他のアニメーションどうしは ID の小さい方だけが始まる（3.10）。
- 終了の後の `always` は、排他の最後のコマを過ぎた刻みの途中の時刻から頭のコマで始まる（4.3）。
- 着せ替えの animation の `always` と部品の animation は止まらない。`\0` の排他が `\1` の animation を止めない（3.6〜3.8）。

### `background`（8.3）

`plan_background_tests.rs`（計画の項の並びを見る）:
- 背面の animation のコマが、ベースサーフェスの element より前の項になる。背面が 2 つのとき、`animation-sort` の `descend`・`ascend` で前後が今の決まりどおり（5.1・5.3）。
- ベースサーフェスの最初の element が `overlayfast` のとき、前面の層がまとめになり、その最初の項が `SOURCE_OVER` になる。全部が `overlay` のときはまとめにならない（5.2）。
- 背面の無い面の計画が、今の計画と項ごとに同じ（5.4・7.1）。
- 背面の animation の `base` のコマが静的層を置き換え、背面の塊が残る。前面と背面の両方に `base` があるとき前面が勝つ（5.6）。
- 着せ替え・`always`・`hover`・今のコマ（抽選）の animation のどれでも背面に描かれる（5.5）。入れ子の面の中の背面が、その面のベースサーフェスの後ろに描かれる（5.8）。`insert` で差し込まれた animation は差し込んだ側の塊に描かれる。

### `shared-index`（8.4）

`looper_shared_tests.rs`:
- 両方に `shared-index` があり pattern1 まで進んでいたとき、切り替え後は pattern1 から始まり、次のコマは切り替えの時刻から pattern2 の待ちの後に出る（6.1・6.3）。
- 片方だけ・同じ番号のコマが無い・再生していない・門が閉じている、のそれぞれで今の切り替えと同じ答え（6.2・6.5）。
- 引き継いだ `runonce` は面を見せた時刻に始まり直さない（6.6）。排他のアニメーションの引き継ぎで、切り替え後に `exclusive` があれば相手が止まったまま、無ければ終了の記録が残る（6.7）。
- `\s[-1]`・シェルの差し替え・スコープの消滅の後は引き継がない（6.8）。部品の時計は変わらない（6.9）。引き継ぎの記録が残る（6.10）。待ちが範囲のコマでも同じ種なら同じ答え（決定論）。

### 確保の数（8.5）

- `looper_alloc_tests.rs`: 排他の `random`（相手に `always` と `sometimes`）・`shared-index` の `always`・`background` の `always` を書いた手作りの表で、暖機の 1 周の後の 2 周目の刻みの確保が 0（7.3）。面の切り替えの刻みは数えない。今の emo2 の檻はそのまま緑（7.2）。
- `golden_tests_determinism_budget_tests.rs`: 背面のある面を 8 回計画し直して、作業場の容量（`capacities` の 18 項目）と項の容量が伸びない。

## Performance & Scalability

- 門と相手の停止は、その (スコープ, スロット) の `playback`（多くて十数件）と面の表の走査だけで、確保しない。排他のアニメーションの無い面では、`playback` の各再生について `options.exclusive` の `None` を見るだけになる。
- 背面の塊は `merged_ids` を 2 回絞って読むだけで、作業場の列を足さない。前面の層のまとめは背面のある段で、前面の層に `SOURCE_OVER` でない項があるときだけ GPU の層を 1 つ足す。
- 引き継ぎの控えは面の切り替えの瞬間だけ使い、容量を使い回す。

## Open Questions / Risks

設計の討議（2026-12-19）で全議題を推奨案で確定した。決めた内容:

1. バルーンの面の option（2.10）: 入力の道が無い。要件 2.10 をこの事実に合わせ、`OptionIgnored` を消す。
2. 部品の中の `exclusive` の記録（2.11 と 2.7）: (面, animation) ごとに 1 件を表を組むときに出し、見出しと原文を添える。読み手の崩れの記録と別の 1 件になってよい。
3. 並びに書いた純粋な `bind`（3.6）: 止めない。再生を持つ着せ替えだけが相手になる（要件 3.6 を直した）。
4. 同じ時刻の開始（3.10）: 刻みの時刻ちょうどの開始は種類をまたいで排他のアニメーションを先に決め、排他のアニメーションを入れた所でその時刻の `settle` を呼ぶ（StartOrder）。相手の開始の記録と頭のコマの働きは出ない。
5. 止めるコマ（`-1`）の後のコマへの引き継ぎ（6.1）: 引き継がずに最初から扱う（6.2 と同じ）。
6. 控えを取る切り替えの種類（6.1）: `\s` の切り替え（`SurfaceChanged`）だけで取る。まだ何も出していない再生は、切り替えの時刻から頭で続ける。
7. 背面と前面の `base`（5.6）: 描く順の最後（前面）が勝つ。`insert` で差し込まれた animation は差し込んだ側の塊に描く。
8. `always` の始め直しの時刻（4.3）: 排他の終了の時刻から頭のコマで始める（刻みの時刻に丸めない）。
9. 排他の間の `always` の相手の絵（3.1）: 欄を `set_blank` にして経過 0 の絵も描かない（要件 3.1 の「`stop` と同じ見え方」の添え書きを外した）。

- **危険**: `looper.rs`（966 行）と `plan.rs`（888 行）は 1,000 行の手前。増分の上限（25 行・40 行）を超えるときは、抽選の輪を `looper_lottery.rs` へ、段の並びを兄弟のファイルへ移す。開始の所が 6 か所あるので、試験は開始の種類ごとに置く（見落とすと黙って排他が漏れる）。
