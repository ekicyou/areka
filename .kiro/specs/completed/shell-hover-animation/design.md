# 設計: shell-hover-animation

## Overview

**Purpose**: シェルの作者が、名前の付いた当たり判定にマウスが乗っている間だけ動くアニメーションを、シェルの書き方だけで書けるようにする。トークの最中も、トークを止めずに見た目が替わる。

**Users**: シェルの作者（例: 頭に乗るとイヤイヤする・× に乗ると赤くなる）と、それを使うゴースト「窓際のぱすたさん」。

**Impact**: 今は interval の知らない語 `hover` を seriko の表が `debug!` で落とし、bindgroup の `.hover` の鍵は読まれない。本設計は、入力の見張りが決めた当たり判定の出入りを SHIORI とは別の道で seriko へ送り、seriko の「着せ替えが成り立つ間だけ動く」仕組み（`dressed`・`BindOn`・`renew_dressed`・部品の `gate`）を「乗っている間だけ動く」にも広げる。着せ替えは「着ている組」と「見た目の組＝着ている組 ∪ 乗っている組」に分ける。

### Goals

- interval の `hover,名前`（乗っている間ループ）と `hover+runonce,名前`（乗るたびに 1 回）、bindgroup の `<スコープ>.bindgroupN.hover,名前` を読み、要件 1〜4 のとおり動かす。
- 乗る・離れるを SHIORI の `OnMouseEnter`／`OnMouseLeave` と同じ当たり判定の答えで決め、SHIORI へ送る中身と時機を変えない（5.9）。
- 止めたまま面が替わったとき・窓が隠れたとき・メニューが開いているときも、乗っている間の絵を見たとおりに出し消しする。
- 読めない書き方・どこにも無い名前を、シェルの読み込み 1 回につき項目ごとに 1 回 `warn!` で残す。

### Non-Goals

- SHIORI の `OnMouseEnter`／`OnMouseLeave`／`OnMouseHover` の送り方の変更。
- 乗ってから待って始める仕組み・台本の `\i[ID]`・`\![anim,…]`。
- 当たり判定の解き方（`collision`・`collisionex`・手前と奥の決まり）の変更。
- 着せ替えのイベント（`dressup-change-events`）・右クリックメニューの着せ替えの項目・着せ替えの保存。

## Boundary Commitments

### This Spec Owns

- interval の語 `hover` と `hover+runonce` の読み方（`Interval::Hover`）と、読まない形の理由 3 つ（`CombinationFault` の新しい腕）。
- bindgroup の鍵 `.hover` の読み方（`ScopeBinds::hover`）と、その空の名前の `warn!`。
- 入力の見張りの「アニメーション向けの名前」（`HoverState::anim_region`）と、それを決める純関数、seriko への送り（`SerikoSink::send_hover`）。
- 表示層の「面が替わった」の印（`ShownSurface` 部品）を書くこと。読むのは入力の見張りだけ。
- seriko の受け口 `SerikoMsg::Hover`、スコープごとの乗っている名前（`HoverSeat`）、見た目の組と着ている組の分け方、着ている組の写し（`WornBinds`）。
- 「乗っている間だけ動く」の門（`SlotGates`）と、乗るたびの始め直し（`renew_hovered`）。
- 外形の数え方に hover の語の animation を足すこと（8.3）。
- ゴーストの読み直しで持ち越す着せ替えを、着ている組から取ること（4.5）。
- 要件 6 の `warn!`、`doc/COMPAT_ARCHITECTURE.md` §8 の登記、網羅台帳の既存の行の文の直し。

### Out of Boundary

- 当たり判定の解き方（`EmoPresenter::hit_region_client`）。今の答えをそのまま使う。
- SHIORI の出入りの控え `HoverState.region` と、それを決める `plan_hover` の振る舞い。
- `hold::is_held()`・`MouseWiring::set_muted` の門（SHIORI への送りの門で、本書の送りは通らない）。
- 再生の細部（コマの進み・待ち・`-1`・pattern定義からの呼び出し・`stop` の動作フレーム）。ループの形は単独の `always`、1 回の形は単独の `runonce` の決まりに従い、本書は変えない。
- `+` のつなぎ方の決まり（`seriko-interval-combinations`）。本書は語を 1 つ足すだけ。
- wintf の `PointerState`・`PointerLeave`・`WindowHidden`（読むだけ）。

### Allowed Dependencies

- `areka-input` → `areka-seriko`（`Cargo.toml` で試験だけの依存から普通の依存へ移す。`Cargo.lock` は変わらない）・`areka-emo-present`（既存）・`areka-runtime`（既存・`SessionHooks`）・`wintf`（既存・`FrameTime`・`WindowHidden`）。
- `areka-runtime` の `shell_carry.rs` → `SessionHooks::seriko_sink` 経由の `SerikoSink::worn_binds`。
- `areka-seriko` → `areka-parsers`（既存・`Interval::Hover`・`ScopeBinds::hover`・`CollisionName`）。
- `areka-emo-compose` → `areka-parsers`（既存・`Interval::hover`）。
- 依存の向き: `areka-parsers` → `areka-emo-compose` → `areka-seriko` → `areka-emo-present` → `areka-runtime` → `areka-input`。上向きの依存は足さない。seriko は入力も表示層も知らない。

### Revalidation Triggers

- `SerikoMsg`・`SerikoSink` の形（`Hover` の腕・`send_hover`・`worn_binds`）が変わったとき → 入力と `shell_carry.rs` を確かめ直す。
- `ScopeStates::current_binds` の意味（見た目の組）が変わったとき → seriko の再生・部品・`DisplayCommand::Show` の読み手を確かめ直す。
- `ShownSurface` を書く時機（表示成立点）が変わったとき → 入力の見直しの時機を確かめ直す。
- `mouse-hover-event` が `char_watch.rs`・`hover_region.rs` を触るとき → `anim_region` を SHIORI 向けの控えと混ぜないことを確かめる。
- `dressup-change-events` が着せ替えの変化を数えるとき → 着ている組（`WornBinds`）だけを見ること（4.5・4.6）。
- `seriko-animation-options`・`seriko-script-triggers`・`\![anim,…]` の spec が再生の門を触るとき → `SlotGates` を通すこと。

## Architecture

### Existing Architecture Analysis

- 入力の見張り `char_watch`（`Input` の段・排他のシステム）が、窓ごとに `HoverState` を持ち、カーソルが動いたときだけ当たり判定を解いて `plan_hover` で SHIORI の出入りを決める。送りは `MouseWiring::send_mouse` を通り、メニューの間（`hold`）と隠れた席（`muted`）の門がそこに在る。
- seriko は自分のスレッドで受け箱 `SerikoMsg` を順に捌く。外からの知らせの前例は `Stage`（`send_stage` → `on_stage` → `refresh` → 発行）と台本の `\![bind]` の腕（`catch_up` → `before_dressing` → 当てる → `note_dressed` → `refresh` → 発行）。
- 「条件が成り立つ間だけ動く」は着せ替えの側に在る: 再生の表の印 `needs_bind` と `LoopAnimation::dressed`、成り立った時刻 `BindOn`、始め直しの後始末 `renew_dressed`、外れた再生を止める `advance_top_plays` の `undressed`、部品の門 `gate`。
- 表示層の面の確立は `apply_show`（`Update` の段・取り出しの相）で、`current_surface_id` を書く。今は入力へ知らせる仕組みが無い。

### Architecture Pattern & Boundary Map

```mermaid
graph LR
    Parsers[parsers interval and bindgroup]
    Compose[emo compose extent]
    Table[seriko table]
    Present[emo present apply show]
    Watch[input char watch]
    Actor[seriko actor hover arm]
    State[seriko scope states]
    Looper[seriko looper gates]
    Carry[runtime shell carry]
    Shiori[kanade SHIORI]

    Parsers --> Compose
    Parsers --> Table
    Table --> Looper
    Present -- ShownSurface --> Watch
    Watch -- send mouse unchanged --> Shiori
    Watch -- send hover --> Actor
    Actor --> State
    Actor --> Looper
    State -- Show with visible binds --> Present
    State -- worn binds copy --> Carry
```

**Architecture Integration**:
- 選んだ形: 既存の拡張＋兄弟の新しいファイル（ギャップ分析の案 C）。再生の決まりは今の `Playback`・`timeline`・`Armed` に 1 か所で保ち、新しく持つのは「スコープごとの乗っている名前」と「見た目の組」だけ。
- 一般化: 「着せ替えが成り立つ間」を「門が開いている間」に広げ、着せ替えと乗っている名前を 1 つの門 `SlotGates` で見る。`LoopTrigger` は変えない（`Copy` のまま）。名前は `LoopAnimation` の欄に持つ。
- 境界: 入力は「どの名前に乗っているか」だけを決めて送る。どの animation を動かすかは seriko だけが決める。表示層は面の替わりを印で知らせるだけで、乗っていることを知らない。
- steering: 失敗を黙って捨てない・1 ファイル 1,000 行・兄弟のテストのファイル・決定論のテスト。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 入力 | `areka-input`・bevy_ecs（workspace の版） | 出入りを決めて seriko へ送る・面の替わりと窓の隠れを変化の検出で知る | 新しい外の依存は無い |
| アニメーション | `areka-seriko` | 乗っている名前を持ち、門と始め直しを決める | 自前の `timeline.rs` のまま |
| 表示 | `areka-emo-present` | 面が替わったら `ShownSurface` を書き、次の刻みを起こす | `NativeExtent` と同じ書き方 |
| 読み手 | `areka-parsers` | 語と鍵を読む | |
| 合成 | `areka-emo-compose` | 外形に hover の animation を数える | |

## File Structure Plan

### New Files

```
crates/areka-seriko/src/
├── actor_sink.rs           # SerikoSink を actor.rs から移す（型と送り口・Clone・組み立て。中身は変えない）
├── actor_hover.rs          # SerikoMsg::Hover の腕（catch_up → 当てる → 始め直し → refresh → 発行）
├── actor_hover_tests.rs    # 受け口の決定論のテスト
├── state_hover.rs          # HoverSeat・見た目の組の計算・WornBinds の写し
├── state_hover_tests.rs
├── looper_hover.rs         # renew_hovered（乗った名前の animation の印を捨てる）
├── looper_hover_tests.rs   # ループの形・1 回の形・面の切り替え・部品
├── table_hover.rs          # Interval::Hover の表への写し・名前の照合の warn!（6.2・6.3）
└── table_hover_tests.rs
crates/areka-input/src/
└── char_watch_anim_tests.rs  # アニメーション向けの出入りの決定論のテスト
crates/areka-parsers/src/shell/
└── interval_hover_tests.rs   # hover の語の読みのテスト
crates/areka-parsers/src/package/
└── resolve_bind_hover_tests.rs
```

兄弟のファイルは今の作法どおり、親のファイルから `#[path = "…"] mod …;` で子として宣言する（`looper.rs` の `looper_trigger.rs` と同じ）。`lib.rs` は触らない。

### Modified Files

- `crates/areka-parsers/src/shell/interval.rs` — 語の表に `hover` を足し、単独の `hover` と `+` の組み合わせを `Interval::Hover` か理由つきの `RefusedCombination` に読む。
- `crates/areka-parsers/src/shell/model.rs` — `Interval::Hover(Box<HoverInterval>)`・`HoverInterval`・`Interval::hover()`・3 つの見分けの腕・`CombinationFault` の 3 つの腕。
- `crates/areka-parsers/src/package/model.rs` — `ScopeBinds::hover: BTreeMap<u32, CollisionName>`。
- `crates/areka-parsers/src/package/resolve_bind.rs` — `.hover` の鍵を読み、空の名前を `warn!`。
- `crates/areka-emo-compose/src/plan_extent.rs` — 外形に数える animation の条件に `interval.hover().is_some()` を足す。
- `crates/areka-emo-present/src/presenter/target.rs` — `ShownSurface(u32)` 部品の定義（`NativeExtent` の隣）。
- `crates/areka-emo-present/src/presenter/show.rs` — 表示成立点で面の番号が替わったら `ShownSurface` を書き、`TickWaker::wake` を呼ぶ。
- `crates/areka-input/Cargo.toml` — `areka-seriko` を普通の依存へ移す。
- `crates/areka-input/src/hover_region.rs` — `HoverState::anim_region` と純関数 `plan_anim`。
- `crates/areka-input/src/char_watch.rs` — 動いた・窓の外・面が替わった・窓が隠れたの 4 つの場合に `plan_anim` を当てて `send_hover` を送る。
- `crates/areka-seriko/src/table.rs` — `Interval::Hover` を `table_hover` へ渡す 1 腕・`LoopAnimation::hover` の欄・表が集めた当たり判定の名前。
- `crates/areka-seriko/src/table_combination.rs` — `dressed` を `SlotGates` を取る `may_start`／`may_continue` にする・新しい理由の文言。
- `crates/areka-seriko/src/state.rs` — `current_binds` を見た目の組に、`worn_binds` を足し、着せ替えを書く 4 か所を `worn_binds` へ。`commit_bind` の `Show` と `removed` を見た目の組で作る。子の `state_hover` の宣言。
- `crates/areka-seriko/src/bind.rs` — `DefaultBinds` が `hover` の表を運ぶ・`\![bind]` の切り替えの形（480 行）が `worn_binds` を見る。
- `crates/areka-seriko/src/trigger.rs` — `Armed::origin` に乗った時刻を足す。
- `crates/areka-seriko/src/looper.rs`・`looper_refresh.rs`・`looper_play.rs`・`looper_calls.rs` — `dressed(binds)` の呼び出しを `SlotGates` へ差し替える（数行ずつ）。子の `looper_hover` の宣言。
- `crates/areka-seriko/src/looper_bind.rs` — 乗った名前の始め直しを `renew_dressed` と同じ時機に呼ぶ。
- `crates/areka-seriko/src/parts_drop.rs`・`parts_trigger.rs`・`parts.rs`（444 行）・`parts_refresh.rs`（154・164 行） — 部品の門 `gate` と部品の側の `dressed(binds)` の呼び出しが `SlotGates` を見る。
- `crates/areka-seriko/src/settle.rs`（40 行） — 書き出しのための落ち着き時刻の計算が `dressed(binds)` を `SlotGates` へ替える。書き出しには乗っている名前が無いので、hover の門は閉じているものとして数える。
- `crates/areka-emo-present/src/presenter.rs`（101 行の `pub use`） — `ShownSurface` を外へ出す。
- `crates/areka-seriko/src/actor.rs` — `SerikoSink`（175 行から）を子の `actor_sink.rs` へ移し、`pub use` で今の道を保つ。そのうえで `SerikoMsg::Hover` の腕・振り分けの 1 行・子の `actor_hover`・`actor_sink` の宣言を足す（今 965 行。移した分だけ減り、後の spec にも余裕を残す）。`SerikoSink` の `worn` の欄は `actor_sink.rs` に足す。
- `crates/areka-seriko/src/actor_scope.rs` — `send_hover`・`worn_binds`。
- `crates/areka-seriko/src/actor_shell_arm.rs` — `rebased()` の組を見た目の組に。差し替えの受け口で `table_hover::check_hover_keys` を 1 回呼ぶ。
- `crates/areka-runtime/src/shell_carry.rs` — `capture_for_reload` の着せ替えを `presenter.last_binds` から `SerikoSink::worn_binds` へ。
- `doc/COMPAT_ARCHITECTURE.md` — §8 の登記と「組める範囲」の文。
- `doc/ukadoc-coverage/ledger/assets.toml` — 組み合わせの語を列挙する既存の 7 行の文。`doc/ukadoc-coverage/report/` は作り直す。

### コンポーネントとファイル

| Component | ファイル |
|---|---|
| IntervalReader | `areka-parsers/src/shell/{interval.rs, model.rs}` |
| BindHoverReader | `areka-parsers/src/package/{resolve_bind.rs, model.rs}` |
| ExtentCount | `areka-emo-compose/src/plan_extent.rs` |
| SurfaceShownMark | `areka-emo-present/src/presenter/{target.rs, show.rs}` |
| AnimPlanner | `areka-input/src/{hover_region.rs, char_watch.rs}`・`Cargo.toml` |
| HoverArm | `areka-seriko/src/actor_hover.rs`（新）・`actor_sink.rs`（新・移す）・`actor.rs`・`actor_scope.rs` |
| HoverSeatState | `areka-seriko/src/state_hover.rs`（新）・`state.rs`・`bind.rs`・`actor_shell_arm.rs` |
| SlotGates | `areka-seriko/src/table_combination.rs`・`table.rs`・`looper.rs`・`looper_refresh.rs`・`looper_play.rs`・`looper_calls.rs` |
| HoverRenew | `areka-seriko/src/looper_hover.rs`（新）・`looper_bind.rs`・`trigger.rs` |
| PartsGate | `areka-seriko/src/{parts_drop.rs, parts_trigger.rs}` |
| HoverTable | `areka-seriko/src/table_hover.rs`（新）・`table.rs`・`actor_shell_arm.rs` |
| WornCarry | `areka-runtime/src/shell_carry.rs` |
| CompatDocs | `doc/COMPAT_ARCHITECTURE.md`・`doc/ukadoc-coverage/` |

### ウェーブ C43 の表の外に手が届くファイル

ロードマップのウェーブ C43 の表で ① に載っていないもの。ロードマップの表（この spec の触るファイルの欄と、C44・C45 の入る条件）を直すことを、タスクの 1 つに入れる:

| ファイル | 理由 |
|---|---|
| `crates/areka-emo-compose/src/plan_extent.rs` | 8.3（決め A7） |
| `crates/areka-emo-present/src/{presenter.rs, presenter/target.rs, presenter/show.rs}` | 5.5 の面の替わりを入力へ知らせる印 |
| `crates/areka-seriko/src/{bind.rs, looper_refresh.rs, looper_play.rs, looper_calls.rs, actor_shell_arm.rs, parts.rs, parts_refresh.rs, settle.rs}` と新しい兄弟のファイル | 門の差し替えと hover の鍵の運び |
| `crates/areka-runtime/src/shell_carry.rs` | 4.5 の持ち越し |
| `doc/ukadoc-coverage/ledger/assets.toml`・`report/` | 9.4 |

重なりの確かめ: C43 のほかの 5 本の触るファイル（`other-ghost-talk`＝`areka-session`・`areka-kanade`・`areka-runtime/src/consumer_ledger.rs`、`window-snap`＝`areka-placement`・`areka-runtime/src/{move_cue.rs, frame.rs, frame/*}`、`taskbar-thumbnail`＝`crates/areka/src/taskbar_button.rs`・wintf の `ecs/window_proc/mod.rs`・`ecs/window/{components,mod}.rs`・`ecs/mod.rs`、`scope-currentmonitor-property`＝`areka-session` の新しいファイルと試験、`version-info-menu`＝`areka-reactor`・`crates/areka/src/menu/`・kanade の `schedule/resources.rs`）と見比べ、重なりは 0。wintf の `WindowHidden`・`FrameTime`・`TickWaker` は読むだけで、wintf のファイルは触らない。

## System Flows

### 乗る・離れる（カーソルが動いたとき）

```mermaid
sequenceDiagram
    participant Win as wintf PointerState
    participant Watch as char watch
    participant Kanade as SHIORI path
    participant Seriko as seriko actor
    participant Pres as presenter
    Win->>Watch: cursor moved
    Watch->>Watch: resolve region
    Watch->>Kanade: plan hover then send mouse unchanged
    Watch->>Seriko: plan anim then send hover with frame time
    Seriko->>Seriko: catch up then set hover seat
    Seriko->>Seriko: renew hovered then refresh
    Seriko->>Pres: Show with visible binds and pattern
```

- 2 つの送りは同じ `char_watch` の 1 回の中で決まる（5.2）。SHIORI への送りは今の `send_mouse`（門と間引きつき）のまま、seriko への送りは `send_mouse` を通らない（5.3・5.7・5.9）。

### 止めたまま面が替わったとき

```mermaid
sequenceDiagram
    participant Seriko as seriko actor
    participant Pres as presenter
    participant Watch as char watch
    Seriko->>Seriko: show shell keeps hover name
    Seriko->>Pres: Show new surface with hover frames
    Pres->>Pres: apply show writes ShownSurface and wakes tick
    Note over Watch: next tick Input stage
    Watch->>Watch: Changed ShownSurface then map last screen point by window position and resolve
    Watch->>Seriko: send hover with fresh name always
    Seriko->>Seriko: same name no op or leave and enter
```

- seriko は面が替わっても乗っている名前を捨てず、新しい面で同じ名前に結び付いた animation を `on_surface_changed` の後の `refresh` で始める（8.1）。
- 入力は次の刻みの `Input` の段で、最後に見た画面座標を、その時点の窓の位置で窓の中の座標へ写し直して当たり判定を解き直す。面が替わると窓の大きさが変わり、下揃えで窓が動くことがあるので、前に見た窓の中の座標はそのまま使わない。当たりの α は描き終えた絵から読むので、表示成立点と同じ刻みでは解けない。これが最も早い正しい時点で、1 フレーム遅らせる回避ではない。
- 見直しの答えは前と同じでも送る。seriko は同じ名前なら何もしない（読み直しで作り直した窓でも食い違いが残らない）。
- 見直しは `anim_region` だけを書き換え、`HoverState.region`・`client`・`screen` は書き換えない（5.5）。
- 隠れていた窓がまた見えたとき（`WindowHidden` が外れたとき）も、同じ道で解き直す（5.6 の裏）。

### 乗っている名前の状態（スコープごと・seriko の中）

```mermaid
stateDiagram-v2
    [*] --> Away
    Away --> Over: hover name some
    Over --> Over: other name leave then enter
    Over --> Away: hover none
    Over --> Over: same name no op
```

- `Over` に入るたびに、その名前に結び付いた animation の印（`fired`・`stopped_always`）を捨てる。ただし 1 回の形が再生中なら捨てない（3.3）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | `hover,名前` をループの形に読む | IntervalReader | `Interval::Hover` | — |
| 1.2 | `hover+runonce` を順不同で 1 回の形に | IntervalReader | `read_combination` | — |
| 1.3 | 名前を完全一致で比べる | HoverSeatState・SlotGates | `CollisionName`・`&str` の等価 | — |
| 1.4 | 3 つの書き場所で同じに読む | IntervalReader | `read_interval`（共通の 1 か所） | — |
| 1.5 | 名前の欄が無い・空 | IntervalReader・HoverTable | `CombinationFault::HoverWithoutName` | — |
| 1.6 | 名前の欄の後ろにさらに欄 | IntervalReader・HoverTable | `CombinationFault::HoverExtraField` | — |
| 1.7 | `runonce` 以外の語をつなぐ | IntervalReader・HoverTable | `CombinationFault::HoverWithOther` | — |
| 1.8 | hover を含まない interval は変えない | IntervalReader・ExtentCount | 既存の腕を変えない | — |
| 2.1 | 乗ったら最初のコマから | HoverRenew・SlotGates | `renew_hovered`・`Armed::origin` | 乗る・離れる |
| 2.2 | 乗っている間繰り返す | SlotGates | `LoopTrigger::Always` の時計 | — |
| 2.3 | 1 枚絵を出し続ける | SlotGates | `LoopTrigger::Always` | — |
| 2.4 | 離れたら途中でもすぐ止めて消す | SlotGates・HoverArm | `may_continue`・`undressed` の道 | 乗る・離れる |
| 2.5 | もう一度乗ったら始め直す | HoverRenew | `renew_hovered` | 状態の図 |
| 2.6 | 同じ名前の間の移動は始め直さない | AnimPlanner・HoverArm | 名前の比べ | 状態の図 |
| 2.7 | 乗っていない間は 1 枚も描かない | SlotGates・IntervalReader | `is_always()` は偽・`may_start` | — |
| 3.1 | 乗ったら 1 回だけ | SlotGates・HoverRenew | `LoopTrigger::Runonce`・`may_start` | — |
| 3.2 | 途中で離れても最後まで | SlotGates | `may_continue` は 1 回の形で名前を見ない | — |
| 3.3 | 途中でもう一度乗っても始め直さない | HoverRenew | 再生中は印を捨てない | 状態の図 |
| 3.4 | 終わった後にもう一度乗ったら再生 | HoverRenew | `renew_hovered` | — |
| 3.5 | 終わった後の絵は単独の `runonce` と同じ | SlotGates | 既存の `FinishedResidual` | — |
| 4.1 | `.hover` の鍵を読む | BindHoverReader | `ScopeBinds::hover` | — |
| 4.2 | 乗っている間 animation N を着ているときと同じに | HoverSeatState | `current_binds`＝見た目の組 | 乗る・離れる |
| 4.3 | 離れたら着ている状態どおりへ | HoverSeatState・HoverArm | 見た目の組の計算し直し | — |
| 4.4 | 着ている間は乗り降りに関係なく | HoverSeatState | 和集合 | — |
| 4.5 | 着ている状態と持ち越しに反映しない | HoverSeatState・WornCarry | `worn_binds`・`WornBinds` | — |
| 4.6 | SHIORI へ知らせない | HoverArm | seriko は SHIORI へ送らない | — |
| 4.7 | bindoption を当てない | HoverSeatState | 和集合は `apply_named_bind` を通らない | — |
| 4.8 | 空の名前は読まない | BindHoverReader | `warn!` | — |
| 4.9 | 2 行あれば後の行 | BindHoverReader | KV の読みの後勝ち（既存） | — |
| 5.1 | SHIORI と同じ当たり判定の出入り | AnimPlanner | `resolve_hit_owned` の同じ答え | 乗る・離れる |
| 5.2 | 動きを受けた処理の中で知らせる | AnimPlanner | `char_watch` の同じ回で `send_hover` | 乗る・離れる |
| 5.3 | 間引きで落とさない | AnimPlanner | 間引きを通らない | — |
| 5.4 | 窓の外へ出たら全部離れる | AnimPlanner | `HoverSighting::Away` → `None` | — |
| 5.5 | 止めたまま面が替わったら見直す | SurfaceShownMark・AnimPlanner | `ShownSurface`・`Changed` | 面が替わったとき |
| 5.6 | 窓が隠れたら離れる | AnimPlanner | `Added<WindowHidden>` → `None` | — |
| 5.7 | メニューの間も止めない | AnimPlanner | `send_mouse` を通らない | — |
| 5.8 | 窓ごとに分ける | AnimPlanner・HoverSeatState | 鍵＝窓・スコープ | — |
| 5.9 | SHIORI の出入りを変えない | AnimPlanner | `plan_hover`・`HoverState.region` を変えない | — |
| 6.1 | 読まない理由の `warn!` | HoverTable・BindHoverReader | `warn_refused`・`resolve_bind` の `warn!` | — |
| 6.2 | どの面にも無い名前の `warn!` | HoverTable | `check_hover_words`・`check_hover_keys` | — |
| 6.3 | 組 N の bind animation が無い `warn!` | HoverTable | `check_hover_keys` | — |
| 6.4 | 読み込み 1 回につき項目ごとに 1 回 | HoverTable・HoverArm | 表を作るときと定義を受けるときだけ | — |
| 6.5 | `Hover` は知らない語 | IntervalReader | 小文字の完全一致（既存） | — |
| 7.1 | トークの最中も同じに | HoverArm | 受け箱の順の処理 | — |
| 7.2 | SHIORI へ送らずトークを止めない | HoverArm・AnimPlanner | `send_hover` は seriko だけ | — |
| 7.3 | 台本が面を替えたとき | HoverSeatState・HoverRenew | 名前を持ち越す | 面が替わったとき |
| 8.1 | 面が替わったら前の絵を消し新しい面で始める | HoverRenew・SurfaceShownMark | `on_surface_changed`・`refresh` | 面が替わったとき |
| 8.2 | 入れ子の部品 | PartsGate | `gate` が `SlotGates` を見る | — |
| 8.3 | 全部の pattern を外形に数える | ExtentCount | `plan_extent` の条件 | — |
| 8.4 | hover の鍵の animation の外形は変えない | ExtentCount | `Interval` を変えない | — |
| 9.1 | ほかの行の読み方を変えない | IntervalReader・BindHoverReader | 行ごとの読み | — |
| 9.2 | SSP での見え方を測り §8 へ | CompatDocs | SSP の MCP | — |
| 9.3 | §8 に登記・意味の違い | CompatDocs | — | — |
| 9.4 | 台帳に行を足さず既存の文を直す | CompatDocs | `assets.toml`・`report/` | — |
| 10.1 | 決定論のテスト | 全部 | Testing Strategy | — |
| 10.2 | 実機の確かめ | CompatDocs | 排他テストの机 | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| IntervalReader | 読み手 | hover の語を読む | 1.1〜1.8, 6.5, 9.1 | `read_interval`（P0） | State |
| BindHoverReader | 読み手 | `.hover` の鍵を読む | 4.1, 4.8, 4.9, 6.1, 9.1 | `resolve_bind`（P0） | State |
| ExtentCount | 合成 | 外形に hover の animation を数える | 8.3, 8.4 | `Interval::hover`（P1） | — |
| SurfaceShownMark | 表示 | 面の替わりを印で知らせる | 5.5, 8.1 | `apply_show`（P0）・`TickWaker`（P1） | Event |
| AnimPlanner | 入力 | アニメーション向けの名前を決めて送る | 2.6, 5.1〜5.9, 7.2 | `resolve_hit_owned`（P0）・`SerikoSink`（P0） | Service, Event |
| HoverArm | seriko 受け口 | `Hover` を受けて状態と再生を動かす | 2.4, 4.3, 4.6, 6.4, 7.1, 7.2 | `ScopeStates`・`LoopRuntime`（P0） | Event |
| HoverSeatState | seriko 状態 | 乗っている名前と見た目の組・着ている組 | 1.3, 4.2〜4.5, 4.7, 5.8, 7.3 | `ScopeStates`（P0） | State |
| SlotGates | seriko 再生 | 着せ替えと名前の門 | 1.3, 2.1〜2.4, 2.7, 3.1, 3.2, 3.5 | `LoopAnimation`（P0） | Service |
| HoverRenew | seriko 再生 | 乗るたびの始め直し | 2.1, 2.5, 3.3, 3.4, 7.3, 8.1 | `Armed`・`StoppedAlways`（P0） | Service |
| PartsGate | seriko 部品 | 部品の門に名前を足す | 8.2 | `gate`（P0） | Service |
| HoverTable | seriko 表 | 表への写しと名前の照合 | 1.5〜1.7, 6.1〜6.4 | `AnimationTable`・`DefaultBinds`（P0） | Batch |
| WornCarry | 実行系 | 読み直しで着ている組だけを持ち越す | 4.5 | `SerikoSink::worn_binds`（P0） | State |
| CompatDocs | 文書 | §8・台帳・SSP の測り・実機 | 9.2〜9.4, 10.2 | SSP の MCP（P1） | — |

### 読み手

#### IntervalReader

| Field | Detail |
|-------|--------|
| Intent | interval の欄の `hover` を `Interval::Hover` か理由つきの読まない形に写す |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 6.5, 9.1 |

**Responsibilities & Constraints**
- 語の表 `WORDS` に `hover` を足す。読む所は `read_interval` の 1 か所だけで、`surface*`・`surface.append*`・旧書式の `*interval` の 3 つに同じに効く（1.4）。
- 単独の `hover`: 第 3 欄（名前）が在り空でなく、第 4 欄が無ければ `Interval::Hover { once: false }`。名前の欄が無い・空なら `HoverWithoutName`、第 4 欄が在れば `HoverExtraField` の `RefusedCombination`。
- `+` の組み合わせ: `DuplicateWord` の確かめの後に、`hover` を含み `hover`・`runonce` のほかの語が在れば `HoverWithOther`（1.7・`bind+hover`・`hover+always`・`hover+random` を含む）。`hover+runonce`・`runonce+hover` は名前の欄の確かめ（上と同じ 2 つ）を通って `Interval::Hover { once: true }`（1.2）。
- 語は小文字の完全一致のまま。`Hover` は今と同じく `Interval::Other`（6.5）。
- 名前は `CollisionName` に書いたまま入れる。大文字・小文字を変えない（1.3）。

##### State Management

```rust
pub enum Interval {
    // 既存の腕は変えない（1.8）
    Hover(Box<HoverInterval>),
}

pub struct HoverInterval {
    /// 結び付ける当たり判定の名前（書いたまま）。
    pub region: CollisionName,
    /// 乗るたびに 1 回（`hover+runonce`）か。偽なら乗っている間ループ。
    pub once: bool,
}

impl Interval {
    /// hover の語なら中身を返す。
    pub fn hover(&self) -> Option<&HoverInterval>;
}

pub enum CombinationFault {
    // 既存の 8 つの後ろに足す
    HoverWithoutName,
    HoverExtraField,
    HoverWithOther,
}
```

- 不変条件: `Interval::Hover` の `needs_bind()`・`is_always()`・`is_bind_lottery()`・`is_lottery()` はどれも偽。`is_always()` を偽に保つので、合成は欄の無い経過 0 の絵を描かない（2.7）。
- 単独の `hover` の読まない形も `RefusedCombination` に入れる。記録の形（面・animation・元の綴り・理由）を `warn_refused` 1 か所で保つため。

**Implementation Notes**
- Integration: 3 つの見分けは腕を全部書いた `match` なので、腕を足すとコンパイルが外の使い手（`areka-emo-compose`・`areka-emo-atlas`）の確かめ漏れを教える。外の使い手は見分けのメソッドを経由するので変わらない。`areka-emo-atlas` の `bind_only_paths` は `needs_bind()` が偽の参照として数え、`runonce` が参照する面と同じ扱いになる（変えない）。
- Validation: 理由が複数に当たるときは `CombinationFault` の並びの先を採る今の決まりに合わせ、hover の 3 つは `DuplicateWord` の直後に調べる。
- Risks: 無し。

#### BindHoverReader

| Field | Detail |
|-------|--------|
| Intent | descript.txt の `<スコープ>.bindgroupN.hover,名前` を読む |
| Requirements | 4.1, 4.8, 4.9, 6.1, 9.1 |

**Responsibilities & Constraints**
- スコープの頭は `.name`・`.default` と同じ `split_scope` で受ける。番号は `checked_id` で読む（外れたら今の `warn!`）。
- 値を trim して空なら、鍵・行・スコープ・組の番号・元の綴り・理由を載せた `warn!` を出して入れない（4.8・6.1）。
- 同じ鍵の 2 行目は KV の読み（`parse_kv_with_line`）がすでに後勝ちにしている。本書は足さない（4.9・決め A10）。

##### State Management

```rust
pub struct ScopeBinds {
    // 既存の 4 欄
    /// `bindgroupN.hover,名前` の組の番号 → 結び付ける当たり判定の名前。
    pub hover: BTreeMap<u32, CollisionName>,
}
```

### 合成

#### ExtentCount

- `plan_extent.rs` の外形に数える animation の条件を `needs_bind() || is_always() || hover().is_some()` にする。hover の animation は全部の pattern を数える（`is_bind_lottery()` は偽なので最小の 1 つに絞られない）（8.3）。
- hover の鍵は `Interval` を変えないので、組 N の `bind` の animation の数え方は今のまま（8.4）。

### 表示

#### SurfaceShownMark

| Field | Detail |
|-------|--------|
| Intent | 表示成立点で面の番号が替わったことを、窓の部品の変化で知らせる |
| Requirements | 5.5, 8.1 |

**Contracts**: Event [x]

##### Event Contract
- 書くもの: 窓の entity の `ShownSurface(u32)`（`#[derive(Component, Clone, Copy, PartialEq, Eq)]`・`target.rs` の `NativeExtent` の隣）。
- 対象: キャラクターの窓だけ。`apply_show` はバルーンの描画先も扱うので、バルーンの窓には書かない。
- 時機: `apply_show` が `target.current_surface_id` を書く表示成立点で、前の値と違うとき（前が `None` を含む）だけ書く。同じ値なら書かない（`NativeExtent` と同じ書き方）。書いたら `TickWaker::new().wake()` を 1 回呼び、マウスが止まっていても次の刻みが回るようにする。
- 読むもの: 入力の `char_watch` だけ（`Changed<ShownSurface>`）。表示層は乗っていることを知らない。
- 窓が無いときは、`NativeExtent` と同じく `error!` を 1 行残して書かない。

### 入力

#### AnimPlanner

| Field | Detail |
|-------|--------|
| Intent | 窓ごとにアニメーション向けの名前を決め、変わったら seriko へ送る |
| Requirements | 2.6, 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.9, 7.2 |

**Responsibilities & Constraints**
- `HoverState` に `anim_region: Option<String>` と `screen: (i64, i64)` を足す。`anim_region` は seriko へ最後に送った名前で、SHIORI 向けの `region` とは別に持つ。`screen` はカーソルが動いたときに見た画面座標（物理 px）で、解き直しの位置の元にする。`plan_hover` は 2 つを前の状態から写すか、動いたときに書くだけで、SHIORI の出入りの決め方は変えない（5.9）。
- 次の 5 つの場合に、純関数 `plan_anim` で新しい名前と送るかを決める。

| 場合 | 新しい名前 | 名前が前と同じとき |
|---|---|---|
| 動いた（今の `moved`） | 解いた `region`。窓に `WindowHidden` があれば `None` | 送らない（2.6） |
| 窓の外（`Away`） | `None` | 送らない |
| 面が替わった（`Changed<ShownSurface>` で、この回に動いていない窓） | `HoverState.screen` をその時点の窓の位置で窓の中の座標へ写して解き直した答え。窓に `WindowHidden` があれば `None` | 送る（seriko が同じ名前を無視する） |
| 窓が隠れた（`Added<WindowHidden>`） | `None` | 送らない |
| 窓がまた見えた（`WindowHidden` が外れた窓・`RemovedComponents<WindowHidden>`） | 面が替わったときと同じ解き直しの答え | 送る |

- 写し直した座標が窓の外なら、窓の外と同じく `None`。窓の位置は wintf の `WindowPos` 部品を読むだけで、OS を直に呼ばない（決定論のテストで差し込める）。

- 送りは `world.get_resource::<SessionHooks>()` の `seriko_sink` で引いた `SerikoSink::send_hover` で、`send_mouse` を通らない。メニューの間（`hold`）・隠れた席（`muted`）・`OnMouseMove` の間引きのどれにも止められない（5.3・5.7）。時刻は同じ刻みの `FrameTime`。
- 送り先が無い（ゴーストが据わっていない）ときは `anim_region` を書き換えず、記録も出さない（`status_report.rs` の「送り手が無いフレームは見送る」と同じ）。次に解いたときにもう一度決める。
- 面が替わったときの解き直しは `anim_region` だけを書き、`HoverState.region`・`client`・`surface` は書かない（5.5）。
- 鍵は今の `MouseWiring.hover` と同じ窓の entity。スコープは `HoverState.scope`（5.8）。

##### Service Interface

```rust
/// アニメーション向けの名前を決める（hover_region.rs・純関数）。
pub(super) fn plan_anim(
    prev: Option<&str>,
    now: AnimSighting,
) -> AnimPlan;

pub(super) enum AnimSighting {
    /// 動いた・窓の外・隠れた（同じ名前なら送らない）。
    Seen(Option<String>),
    /// 面が替わった後の解き直し（同じ名前でも送る）。
    Rechecked(Option<String>),
}

pub(super) struct AnimPlan {
    pub next: Option<String>,
    pub send: bool,
}
```

```rust
// actor_scope.rs
impl SerikoSink {
    /// 窓のスコープ `scope` の乗っている名前（`None`＝どこにも乗っていない）を、見た時刻 `at` で送る。
    pub fn send_hover(&self, scope: u32, region: Option<String>, at: TimePoint);
}
```
- Preconditions: `at` はその刻みの `FrameTime`。
- Postconditions: 受け箱へ `SerikoMsg::Hover` を 1 件入れる。受け箱が無い（停止の後）ときは `send_stage` と同じく `debug!` で戻る。
- Invariants: 送る名前は同じ刻みで SHIORI へ送る出入りと同じ当たり判定の答え（5.1）。

**Implementation Notes**
- Integration: 面の替わりと窓の隠れは bevy の変化の検出で知る。`char_watch` は排他のシステムなので、`world.query_filtered::<Entity, Changed<ShownSurface>>()` は前に `char_watch` が回った後の変化だけを返す。値を毎刻み比べない。
- Validation: 解き直しは今の `resolve_hit_owned(world, window, scope, x, y)` をそのまま呼ぶ。
- Risks: 右クリックメニュー（Win32 の `TrackPopupMenuEx`）がマウスを取っている間に、wintf が `PointerState` を外すか（離れたことが分かるか）は実装の段で実機で確かめる。外れないと分かったら、実装の段でメニューの間の手当て（カーソルの位置を引くなど）を足す。窓が動いたときに OS が自分からマウスの移動の知らせを出すかも、同じ時に確かめる（出ても解き直しと同じ答えになるだけ）。

### seriko

#### HoverArm

| Field | Detail |
|-------|--------|
| Intent | `SerikoMsg::Hover` を受けて、乗っている名前・見た目の組・再生を動かす |
| Requirements | 2.4, 4.3, 4.6, 6.4, 7.1, 7.2 |

**Contracts**: Event [x]

##### Event Contract
- 受けるもの: `SerikoMsg::Hover { scope: u32, region: Option<String>, at: TimePoint }`。`actor.rs` の振り分けは `actor_hover::on_hover` を呼ぶ 1 行だけ。
- 手順: `ActorKey` を数字の綴りで作る → `catch_up(at)` → 名前が今と同じなら何もせず戻る → `HoverSeatState::set_hover`（見た目の組を計算し直し、外れた組と止まる animation の番号を返す）→ `HoverRenew::renew_hovered` → `refresh` → 単一発行点から発行。台本の `\![bind]` の腕と同じ並び。
- 離れたときは、門が閉じたループの形の animation の絵と、見た目の組から外れた着せ替えの絵を、同じ回の発行で消す（`drop_residual_frames` と `advance_top_plays` の `undressed` の道・2.4・4.3）。
- 順序: 台本の合図・刻みと同じ受け箱を順に捌く。トークの再生を止めず、SHIORI へ何も送らない（4.6・7.1・7.2）。
- 記録: 乗る・離れるのたびの記録は出さない（6.4）。スコープが数でないなどの起こらないはずの形だけ `warn!`。

#### HoverSeatState

| Field | Detail |
|-------|--------|
| Intent | スコープごとの乗っている名前を持ち、着ている組と見た目の組を分ける |
| Requirements | 1.3, 4.2, 4.3, 4.4, 4.5, 4.7, 5.8, 7.3 |

**Contracts**: State [x]

##### State Management
- 置き場: `ScopeStates` に `hover: BTreeMap<ActorKey, HoverSeat>` と `visible: BTreeMap<ActorKey, BindSet>` の 2 欄。計算は子のモジュール `state_hover.rs`。
- `HoverSeat { region: Box<str>, since: TimePoint }`。乗っていないスコープは表に無い。
- 見た目の組 = 着ている組 ∪ `{ N | DefaultBinds の hover の表で N の名前 == region }`。
- `current_binds(scope)` は見た目の組を返す（再生・部品・`Show` の読み手 21 か所は変えない）。`worn_binds(scope)` は今の `current_binds` の中身（`dynamic_binds` か静的な既定）を返す。
- `worn_binds` を使う所: `apply_bind`・`apply_bind_exclusive`・`commit_bind` の等価の確かめ・`bind.rs` の切り替えの形。和集合は `apply_named_bind` を通らないので、bindoption の `exclusive`・`mustselect` は当たらない（4.7）。
- `commit_bind` の `Show` は見た目の組を載せ、`removed` は前の見た目の組から新しい見た目の組を引いたものにする（着ているのを脱いでも乗っている間は絵を残す・4.4）。
- 見た目の組を計算し直す時機: `commit_bind`・`set_hover`・`rebase_shell`（新しいシェルの hover の表で）・`retain_scopes`（外したスコープの `hover` も捨てる）。
- 面が替わっても `hover` は捨てない（7.3・8.1）。`rebased()` の組も見た目の組にする。

```rust
/// スコープごとの着ている組の写し（seriko が書き、読み直しの控えが読む）。
#[derive(Clone, Default)]
pub struct WornBinds(Arc<RwLock<BTreeMap<ActorKey, BindSet>>>);
```
- `WornBinds` は `spawn_seriko` で 1 つ作り、`ScopeStates` と `SerikoSink` が同じ置き場を指す（`facts` と同じ作り）。`ScopeStates` は着ている組を変えた 3 か所（`commit_bind`・`rebase_shell`・`retain_scopes`）で書く。hover では書かない（4.5）。
- 鍵の毒（poison）は `PoisonError::into_inner` で中身を使い、`warn!` を 1 行残す。

#### SlotGates

| Field | Detail |
|-------|--------|
| Intent | 再生を始めてよいか・続けてよいかを、着せ替えと乗っている名前で決める |
| Requirements | 1.3, 2.1, 2.2, 2.3, 2.4, 2.7, 3.1, 3.2, 3.5 |

**Contracts**: Service [x]

##### Service Interface

```rust
/// 1 つのスコープの門の材料（借りるだけ）。
pub(crate) struct SlotGates<'a> {
    pub binds: &'a BindSet,
    pub hover: Option<&'a str>,
}

impl LoopAnimation {
    /// 始めてよいか: 着せ替えの門と、hover の animation なら名前が一致すること。
    pub(crate) fn may_start(&self, gates: &SlotGates<'_>) -> bool;
    /// 続けてよいか: 着せ替えの門と、ループの形の hover なら名前が一致すること。
    /// 1 回の形の hover は名前を見ない（途中で離れても最後まで・3.2）。
    pub(crate) fn may_continue(&self, gates: &SlotGates<'_>) -> bool;
}
```
- `LoopAnimation` に `hover: Option<Box<str>>` を足す。`LoopTrigger` は変えず `Copy` のまま。
- 表への写し: `hover,名前` → `LoopTrigger::Always { lap, laps }`（単独の `always` と同じ計算）、`hover+runonce,名前` → `LoopTrigger::Runonce`。どちらも `needs_bind` は偽、`once_first` は偽。
- 今 `dressed(binds)` を呼ぶ所（`looper.rs` の 607・614・720・756 行、`looper_refresh.rs` の 160・187・221 行、`looper_play.rs` の `undressed`、`looper_calls.rs` の `start_top_always`、`parts_drop.rs` の `gate`）を、始める判断は `may_start`、続ける判断は `may_continue` に差し替える。
- 単独の `always` と同じ時計で回るので、繰り返し・1 枚絵・`-1`・動作フレームの `stop` は単独の `always` の決まりに従う（2.2・2.3）。1 回の形は単独の `runonce` の決まりに従い、最後の絵を残す（3.5）。
- pattern定義からの呼び出し（`start` など）でループの形の hover の animation を始めても、乗っていなければ `may_continue` が偽で同じ刻みのうちに止まる（2.7）。1 回の形は呼び出しで最後まで動く（単独の `runonce` と同じ）。

#### HoverRenew

| Field | Detail |
|-------|--------|
| Intent | 乗った名前に結び付いた animation を、乗った時刻から始め直せるようにする |
| Requirements | 2.1, 2.5, 3.3, 3.4, 7.3, 8.1 |

**Contracts**: Service [x]

##### Service Interface

```rust
// looper_hover.rs
impl LoopRuntime {
    /// `scope` の名前が `prev` から `now` へ替わった（`now` に乗った）とき、`now` に結び付いた
    /// animation の `fired` と `stopped_always` を捨てる。1 回の形が再生中ならその animation は捨てない。
    pub(crate) fn renew_hovered(&mut self, scope: &ActorKey, now: Option<&str>, table: &AnimationTable);
}
```
- 始まりの時刻: `Armed::origin` が、hover の animation では `visible_since` と `HoverSeat.since` の遅いほうを返す（着せ替えの `BindOn.at` と同じ扱い・2.1）。ループの形は `HoverArm` が `at` の時刻で回す `refresh` の `start_top_always` で始まるので、乗った時刻が最初のコマの時刻になる。
- 面が替わると今の `on_surface_changed` が前の面の再生と `Armed` を捨てる（前の面の絵が消える）。続く `refresh` が新しい面で `may_start` を見て、持ち越した名前に結び付いた animation を始める（8.1）。
- 入力の解き直しで名前が変わったら、`HoverArm` が離れる・乗るとして扱う。名前が同じなら何もしない。

#### PartsGate

- 部品の門 `gate(anim, gates: &SlotGates)` が `may_start` を見る。名前は窓（一番上のスコープ）の `HoverSeat` をそのまま当てる（8.2・決め A8）。部品の時計を捨てる `drop_undressed` は `may_continue` を見る。

#### HoverTable

| Field | Detail |
|-------|--------|
| Intent | `Interval::Hover` を表へ写し、名前の照合の `warn!` をシェルの読み込み 1 回につき 1 回出す |
| Requirements | 1.5, 1.6, 1.7, 6.1, 6.2, 6.3, 6.4 |

**Contracts**: Batch [x]

##### Batch / Job Contract
- Trigger: `AnimationTable::from_world_and_films`（シェルの読み込み）と、seriko がシェルの定義を受けた時（`spawn_seriko` の準備と `actor_shell_arm.rs` の差し替えの受け口）。
- 照合はシェルの表だけで行う（`from_world` はバルーンのスコープごとにも呼ばれるので、そちらでは照合しない）。
- 表を作るとき: 全部の面の `collisions` の名前を集め、表に `collision_names: BTreeSet<Box<str>>` として持つ。hover の語の名前がその集まりに無ければ、名前・面・animation の番号を載せた `warn!` を 1 回（6.2）。
- 読まない形（1.5〜1.7）は今の `warn_refused`（面・animation・元の綴り・理由）へ。新しい 3 つの理由の文言を足す（6.1）。
- 定義を受けたとき（`check_hover_keys`）: `DefaultBinds` の hover の表の組ごとに、名前が `collision_names` に無ければスコープ・組の番号・名前の `warn!`（6.2）、組 N に当たる `needs_bind` の animation が表のどの面にも無ければスコープ・組の番号の `warn!`（6.3）。
- 冪等: 同じ読み込みの間に繰り返さない。乗る・離れるでは呼ばれない（6.4）。

### 実行系

#### WornCarry

- `capture_for_reload` の着せ替えを、`presenter.last_binds(target)` から `SessionHooks::seriko_sink` の `SerikoSink::worn_binds(scope)` に替える。スコープの面がまだ出ていない（`last_binds` が `None`）ときは今と同じく載せない。`WornBinds` にそのスコープの項目が無い（一度も着せ替えを変えていない）ときは、既定のままとして扱う。
- 送り手が無いときは `warn!` を 1 行残し、着せ替えを載せず面だけを控える。
- これで、乗っている最中に読み直しても、hover の鍵で ON にした組は着ているとして持ち越されない（4.5）。

### 文書

#### CompatDocs

- `doc/COMPAT_ARCHITECTURE.md` §8 に「areka が決めた点」として、hover の語・hover の鍵の書き方・動き・記録を、ぱすたの × の例（`sakura.bindgroup1500.hover,閉じる` と `animation1500.interval,hover,閉じる`）とイヤイヤの例を添えて書く。ukadoc の `mousehover*`・`OnMouseHover`（しばらく動かさない）と本書の `hover`（乗っている間・CSS の `:hover` と同じ）の違いを書く（9.3）。「組める範囲は 3 通り」の文を `hover+runonce` を足した範囲に直す（9.4）。
- SSP（2.9 系）に hover の語・hover の鍵を含むシェルを SSP の MCP で読ませ、その行を読み飛ばしてほかの行を生かすかを測り、§8 の行に書く（9.2）。
- `doc/ukadoc-coverage/ledger/assets.toml` の組み合わせの語を列挙する既存の 7 行の文を直し、新しい行は足さない。`report/` を作り直す（9.4）。
- 実機: 画面のロックを外した排他テストの机で、カーソルを動かして 2・4・7 の見た目を確かめる（10.2）。

## Data Models

### Domain Model

- **乗っている名前**（スコープごと）: 入力が決め、seriko が `HoverSeat` に持つ。値は当たり判定の名前（書いたまま）と乗った時刻。
- **着ている組**（スコープごと）: 台本の `\![bind]` と既定が決める。`dynamic_binds` か静的な既定。持ち越しの元。
- **見た目の組**: 着ている組 ∪ 乗っている名前に結び付いた組。`Show` に載る唯一の組。
- 不変条件: 見た目の組 ⊇ 着ている組。`WornBinds` の写しは着ている組と同じ。`HoverState.region` は動いたときだけ書かれる。

### Data Contracts & Integration

- `SerikoMsg::Hover { scope: u32, region: Option<String>, at: TimePoint }`（新しい腕）。
- `DisplayCommand::Show { binds }` の形は変えない。`binds` の意味は「見た目の組」になる（今も表示層にとっては見た目の組）。
- `ShownSurface(u32)`（新しい ECS の部品・`areka-emo-present` が書き、`areka-input` が読む）。

## Error Handling

### Error Strategy
- 書き方の誤り（1.5〜1.7・4.8）と照合の外れ（6.2・6.3）は読み込みの時に `warn!` を 1 回出し、その animation・その行だけを動かさない。シェルのほかの行は生かす（9.1）。
- 受け箱が無い（停止の後）は `send_stage` と同じく `debug!`。
- `WornBinds` の鍵の毒は中身を使って続け、`warn!` を 1 行。
- 表示成立点で窓が無いときの `ShownSurface` は `error!`（`NativeExtent` と同じ）。

### Monitoring
- 記録の項目は `.kiro/steering/logging.md` の形（`event` の欄）に合わせる。新しい `event`: `hover_interval_refused`（今の `warn_refused` の流れ）・`hover_region_unknown`・`hover_bindgroup_name_empty`・`hover_bindgroup_without_bind_animation`・`reload_worn_binds_unavailable`。

## Testing Strategy

10.1 の場面を、実際のマウスと時計を使わない決定論のテストで確かめる。テストは実装と同じディレクトリの兄弟のファイルに置く。

### Unit Tests
- `interval_hover_tests.rs`: `hover,閉じる`・`hover+runonce,頭`・`runonce+hover,頭` の読み、名前の欄が無い・空・欄が多い・`bind+hover`・`hover+always`・`hover+random,5` の理由、`Hover` が `Other`、3 つの見分けがどれも偽（1.1〜1.8・6.5）。
- `resolve_bind_hover_tests.rs`: `sakura.bindgroup1500.hover,閉じる` の読み、空の名前の `warn!`、2 行の後勝ち（4.1・4.8・4.9）。
- `hover_region_tests.rs`（既存に足す）: `plan_anim` の表の 4 つの場合、同じ名前の間の移動で送らない、解き直しは同じ名前でも送る（2.6・5.4〜5.6）。
- `table_hover_tests.rs`: 表への写し（ループ→`Always`・1 回→`Runonce`）、どこにも無い名前・bind の animation の無い組の `warn!` が 1 回だけ（6.1〜6.4）。
- `plan_extent` のテスト（既存の兄弟に足す）: hover の animation の全部の pattern が外形に入る・hover の鍵の組の数え方が変わらない（8.3・8.4）。

### Integration Tests（seriko の受け口と再生）
- `looper_hover_tests.rs`: 乗る→最初のコマ・繰り返し・離れる→同じ回で絵が消える・もう一度乗る→始め直し・1 枚絵が出続ける・乗っていない間は 0 枚（2.1〜2.7）。1 回の形の途中で離れても最後まで・途中で乗り直しても始め直さない・終わった後に乗り直すと再生（3.1〜3.5）。部品の hover（8.2）。
- `actor_hover_tests.rs`: hover の鍵で見た目の組に入る・離れて戻る・着ている間は変わらない・`\![bind,…,0]` を乗っている間に受けても hover の組が着ている組に混ざらない・bindoption が当たらない・`WornBinds` に hover の組が入らない（4.2〜4.7）。トークの再生中（文字・クリック待ち・選択肢）も同じ・台本の `\s` で面が替わったら前の絵が消え新しい面で始まる（7.1〜7.3・8.1）。
- `char_watch_anim_tests.rs`: 窓の外へ出る→`None`、止めたまま `ShownSurface` が変わる→最後の位置で解き直して送り、`HoverState.region` は変わらず SHIORI へは何も送らない、面が替わり窓が動き（大きさと位置が変わり）カーソルは止まっている→画面座標を新しい窓の位置で写して解き直す、`WindowHidden` を足す→`None`、`WindowHidden` を外す→解き直して送る、`hold` が掛かっている間も送る、`muted` の席でも送る、2 つの窓が互いに影響しない（5.1〜5.9）。既存の `no_events_without_movement_even_if_region_changes` は変えずに通す。テストは `char_watch(&mut world)` を直に呼ぶので、`Changed<ShownSurface>`・`Added<WindowHidden>` を確かめる回の間では `world.clear_trackers()` を呼ぶ。
- `shell_carry` のテスト（既存の兄弟に足す）: 乗っている最中の読み直しで、hover の鍵の組が持ち越されない（4.5）。

### E2E / 実機（10.2）
- ぱすたの × と同じ形のシェル（`collision`＋`animation,interval,bind`＋`bindgroup.hover`）で、カーソルを乗せる・離す・トークの最中に乗せる。
- `hover,名前` の動く絵で、乗っている間ループ・離れたら消える。
- 右クリックメニューを開いたまま離れて、絵が残らないこと（メニューの間の `PointerState` の確かめ）。
- 窓が動く面の切り替えで、止めたカーソルの下の当たり判定どおりに絵が出ること。

### Performance
- 乗っていない間に増える処理は、`char_watch` の変化の検出 2 つ（`Changed<ShownSurface>`・`Added<WindowHidden>`）と、seriko の門で hover の animation だけが名前を比べる分。毎刻みの値の比べは足さない。

## 設計の討議で決めたこと（2026-12-18・全議題を推奨案で確定）

- **面の替わりの知らせ**: 表示層が表示成立点で `ShownSurface` を書く押し出しの形（`areka-emo-present` を触る）。毎刻み `current_surface_id` を比べる形は採らない。
- **解き直しの位置**: 最後に見た画面座標（`HoverState.screen`）を、解き直す時点の窓の位置（wintf の `WindowPos`）で窓の中の座標へ写し直す。前に見た窓の中の座標はそのまま使わない。
- **面が替わったときの名前**: seriko は前の面での名前を持ち越し、新しい面ですぐ始める。入力の解き直しで直す。同じ配置の面（ぱすたの 2 つの面）では絵が途切れない。名前が同じで位置が違う面では、解き直しまでの 1〜2 刻みだけ絵が出る。
- **着ている組の持ち越し**: `SerikoSink` が持つ着ている組の写し（`WornBinds`）を `shell_carry.rs` が読む。`Show` に 2 つの組を載せる形は採らない。
- **メニューの間の離れ**: 実装の段で実機で確かめ、`PointerState` が外れなければ実装の段で手当てを足す。
- **窓がまた見えたとき**: 面が替わったときと同じ道で解き直す。
- **`actor.rs` の行数**: `SerikoSink` を兄弟の `actor_sink.rs` へ移してから足す。
- **pattern定義からの呼び出し**: ループの形の hover は、乗っていなければ同じ刻みのうちに止まる。1 回の形は単独の `runonce` と同じに最後まで動く。
- `state.rs`（885）・`looper.rs`（928）も、足す中身は兄弟のファイルへ置く。