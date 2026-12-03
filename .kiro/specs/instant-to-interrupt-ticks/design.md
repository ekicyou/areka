# 設計書: instant-to-interrupt-ticks

## Overview

**目的**: dola の時刻と別の時計（`std::time::Instant`）が出会う所をなくす。刻みを起こす仕組み（wintf の `tick_wake` と `EcsWorld::decide_tick`）が締め切りを dola の時刻（`dola::TimePoint`）で預かり、「今」を `dola::now()` で読んで判定する。dola の締め切りを預ける 2 か所（吹き出しの表示の相・文字の現れる時刻の相）は、フレームの時刻から求めた dola の締め切りをそのまま渡す。

**使う人**: dola のアニメと台詞の時刻で次の刻みを起こしたい areka の相（`areka-runtime`）と、dola と関係なく「◯ミリ秒後にもう一度見たい」呼び手（wintf のツールチップ・`areka-input` の文字入力の見張り・wintf の examples）。

**変わること**: 今は dola の締め切りを `Instant::now() + (締め切り − フレームの時刻)` へ写し替えるので、フレームの時刻から写し替えまでの処理の時間だけ締め切りが遅れ、眠りを挟むと 2 つの時計の差でずれる。付け替えの後は、dola の締め切りは 100ns の物差しのまま預かられ、眠りの間も数えない。dola と関係ない呼び手は「今からの長さ」（`std::time::Duration`）で預け、仕組みの中で `dola::now()` を足して締め切りに直す。

### Goals

- 刻みを起こす仕組みの締め切り・判定・差し込み口を dola の時刻の型にそろえる（`Instant` を公開の口から外す）。
- dola の締め切りが写し替えなしに預かられ、フレームの時刻から預けるまでの処理の時間で遅れない。
- dola と関係ない呼び手は、自分の時計・型・待ちの長さを変えずに「長さ」の口で預けられる。
- 「dola の時刻は `dola::now()` からだけ読む」決まりを `tech.md` に書く。

### Non-Goals

- dola の時刻の型と時計の中身（`dola-interrupt-ticks` の持ち物）。
- dola と関係ない時刻（入力の時刻・所要時間のログ・`TickStart`／`tick_diag`／`transition_diag` の診断・終わりの待ち・メニューの待ち・SHIORI の待ちの予算・IPC の `GetTickCount64`・暦の時刻）。
- いつ起こすかの決まり（`tick-gate-adoption`）・表示の周期の待ち（`DwmFlush` と vblank のスレッドの補い）。
- 待ちの長さと上限の変更。
- 時計の入口を守る機械の検査（clippy・源の走査・型で作り手を縛る形）。

## Boundary Commitments

### This Spec Owns

- `tick_wake` の締め切りの持ち方（dola の時刻の 100ns の値）と、締め切りを預ける 2 つの口（`arm_deadline(TimePoint)`・`arm_after(Duration)`）と、読み取りの口（`take(TimePoint)`）。
- `EcsWorld::decide_tick(now: TimePoint)` の型と、本番の呼び手（`runtime/tick_bridge.rs` の `tick_one_frame`）が `dola::now()` を渡すこと。
- dola の締め切りを預ける 2 か所（`balloon_visibility_phase.rs`・`frame/scale_text.rs`）の待ちの純判断が、預ける時刻（`TimePoint`）を返す形と、預ける所がそれをそのまま `arm_deadline` へ渡すこと。
- dola と関係ない呼び手 4 か所（ツールチップの `system.rs`・`mod.rs`、`areka-input` の `char_watch.rs`、`wintf/examples/tooltip_demo.rs`）の預け方の付け替え。
- 上の付け替えで型の書き換えが要るテスト、`areka-runtime` の共有の旗のテストの錠の置き場（`frame::test_support`）、写し替えの遅れが無いことのテスト、`tooltip/mod.rs` の `//!` の例のコード。
- `tech.md` の「dola の時刻を読む入口は 1 本」の決まり。

### Out of Boundary

- `dola` クレートの中身（型・`dola::now()`・変換）。この spec は既にある公開の口（`TimePoint`・`TimeSpan`・`TryFrom<Duration> for TimeSpan`・`dola::now()`）を使うだけで、dola に口を足さない。
- 旗（`WakeBits`・`mark`・名前表・`KNOWN_MESSAGE_TABLE`・`wake_bits_for_message`）と `tick_gate::should_run`・`decide_tick_with` の判断の中身。
- ツールチップ・文字入力の見張りの中の時計と型（`Instant`・`StepInput.now`・`Effect::ArmDeadline(Instant)`・`wake_at`・`now_ms`）。
- `world/mod.rs` の `TickStart`・`note_skipped_tick`・刻みの所要時間の `Instant::now()`、`tick_bridge.rs` の `vsync_once` の `Instant`（`DwmFlush` の待ちの測り）とテストの待ちの上限。
- 起こしの旗を背景の結果で立てる話（`background-result-tick-wake`）と、起こしの決まりの採用（`tick-gate-adoption`）。

### Allowed Dependencies

- wintf → dola（既にある本番の依存。新しい依存は足さない）。
- `areka-runtime` → dola・wintf（既にある）。
- `areka-input` の本番のコードは dola を引かない。`std::time::Duration` で `arm_after` を呼ぶ。テストは既にある `[dev-dependencies]` の dola（`test-support`）を使う。
- `areka-emo-text` のテストは既にある dola を使う。
- `Cargo.toml`・`Cargo.lock` は変えない。

### Revalidation Triggers

- `tick_wake` の公開の口（`arm_deadline`・`arm_after`・`take`）または `decide_tick` の引数の型を変えたとき: `tick-gate-adoption`・`background-result-tick-wake`・wintf を crates.io から使う外の利用者。
- dola の `TimePoint` の物差し（100ns・`QueryUnbiasedInterruptTimePrecise` の値）が変わったとき: 預かった締め切りと `dola::now()` の比べ方。
- 待ちの上限の定数（吹き出しの表示の相・文字の現れる時刻の相の 1 時間）の型や値を変えたとき: 相の決定論テスト。
- `windows-rs-boundary-prep`／`windows-rs-migration` が `tick_wake.rs` の `windows` の輸入（メッセージの定数）を書き換えるとき: 同じファイルなので順に取る。

## Architecture

### Existing Architecture Analysis

- `tick_wake` はプロセス共有の 1 つの実体（`static GLOBAL: Wake`）に、旗（`AtomicU32`）と最も早い締め切り（`AtomicU64`・`epoch: OnceLock<Instant>` からのナノ秒・番兵 `u64::MAX`）を錠なしで持つ。`arm_deadline` は `fetch_min`、`take` は旗を `swap` し、締め切りが来ていれば `compare_exchange` で倒す。
- 判定は `EcsWorld::decide_tick(now)` → `tick_wake::take(now)` → `decide_tick_with(snapshot)` → 純関数 `tick_gate::should_run`。`decide_tick_with` が決定論テストの差し込み口で、`Wake` は素の構造体なのでテストは自分の実体を作れる。
- 画面更新の時刻 `FrameTime(pub dola::TimePoint)` は既に `dola::now()` で進む。dola の締め切りの相は `FrameTime`（またはテストの値）を「フレームの時刻」として使い、待ちの純判断で残りの長さを出す。
- 守る形: 錠なしの原子操作・「最も早い 1 つだけ残す」・「到来で倒す」・相が走るたびに預け直す・共有の旗の上では「立てた物が含まれる」側だけを主張するテストの規律（`TICK_WAKE_TEST_LOCK` の説明）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph DolaCallers
        BalloonPhase[balloon visibility phase]
        TextPhase[text scale phase]
    end
    subgraph NonDolaCallers
        Tooltip[wintf tooltip]
        CharWatch[areka input char watch]
        Demo[tooltip demo example]
    end
    BalloonPhase -->|arm_deadline TimePoint| TickWake
    TextPhase -->|arm_deadline TimePoint| TickWake
    Tooltip -->|arm_after Duration| TickWake
    CharWatch -->|arm_after Duration| TickWake
    Demo -->|arm_after Duration| TickWake
    TickWake[tick_wake Wake]
    TickWake -->|reads| DolaNow[dola now]
    TickBridge[tick_bridge tick_one_frame] -->|decide_tick dola now| EcsWorld[EcsWorld decide_tick]
    TickBridge -->|reads| DolaNow
    EcsWorld -->|take TimePoint| TickWake
    EcsWorld --> TickGate[tick_gate should_run]
```

**Architecture Integration**:
- 選んだ形: 既にある `tick_wake` の口の型を替え、長さの口を 1 つ足すだけ。新しい部品・新しいモジュールは作らない。
- 境界: dola の締め切りは呼び手が dola の時刻で作り、`tick_wake` はそれを比べるだけ。dola と関係ない呼び手は長さだけを渡し、dola の時刻への直しは `tick_wake` の中の 1 か所（`arm_after`）に閉じる。
- 守る形: 錠なしの原子操作・最も早い 1 つ・到来で倒す・`decide_tick_with`／`Wake` の差し込み口。
- 依存の向き: `dola`（型と時計） → `wintf::ecs::world::tick_wake` → `wintf::ecs::world::EcsWorld`／`wintf::runtime::tick_bridge` → `areka-runtime`・`areka-input`（呼び手）。呼び手が `tick_wake` より下へ戻ることは無い。
- steering: 「時刻は正確に扱う」（写し替えの遅れを消す）・「3 つ目の時計を作らない」（`dola::now()` の 1 本）・外の crate を足さない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 時刻の型と時計 | `dola`（ワークスペースの版）の `TimePoint`・`TimeSpan`・`TryFrom<Duration> for TimeSpan`・`dola::now()` | 締め切りの値・長さの直し・「今」の読み取り | 既にある公開の口だけを使う |
| UI 基盤 | `wintf`（ワークスペースの版・crates.io へ出す） | `tick_wake`・`EcsWorld::decide_tick` の公開の口の型を替える | 0.x の版の中の壊す変更。版は `/release` の手順で上がる |
| 標準ライブラリ | `std::sync::atomic::AtomicI64` | 締め切りの 100ns の値を錠なしで持つ（`fetch_min`・`compare_exchange`） | `AtomicU64` と `OnceLock<Instant>` を置き換える |

## File Structure Plan

### Modified Files

**wintf（刻みを起こす仕組み）**
- `crates/wintf/src/ecs/world/tick_wake.rs` — 締め切りを `AtomicI64` の 100ns の値（`TimePoint::as_ticks`）で持ち、`epoch` と `to_nanos` を消す。`arm_deadline(at: TimePoint)`・`take(now: TimePoint)` に替え、`arm_after(wait: Duration)` を足す。長さを締め切りに直す純関数（`deadline_after(now, wait)`・非公開）を置く。モジュールの `//!` の「待ち時間（期限）」の節を 2 つの口の説明へ直す。
- `crates/wintf/src/ecs/world/tick_wake_tests.rs` — 締め切りのテストを `TimePoint`（`dola::time::testing::at_ms`・`ms`）へ書き換える。`deadline_after` と 100ns の境と番兵の頭打ちのテストを足す。
- `crates/wintf/src/ecs/world/mod.rs` — `decide_tick(&mut self, now: dola::TimePoint)`。`TickStart` と所要時間の `Instant` はそのまま。
- `crates/wintf/src/ecs/world/world_tick_gate_tests.rs` — `take`／`decide_tick` へ `dola::now()` を渡す。
- `crates/wintf/src/runtime/tick_bridge.rs` — `tick_one_frame` の `world.decide_tick(Instant::now())` を `world.decide_tick(dola::now())` にする。`vsync_once` とテストの待ちはそのまま。

**wintf（dola と関係ない呼び手）**
- `crates/wintf/src/ecs/tooltip/system.rs` — `Effect::ArmDeadline(at)` の適用を `tick_wake::arm_after(wake_at(at, now).saturating_duration_since(now))` にする。`wake_at` と `Instant` の持ち方は変えない。
- `crates/wintf/src/ecs/tooltip/mod.rs` — `wake_next_frame` を `arm_after(Duration::ZERO)` にする。`//!` の例のコードを `arm_after(長さ)` へ直す。
- `crates/wintf/examples/tooltip_demo.rs` — すぐ起こす 3 か所を `arm_after(Duration::ZERO)`、1 秒後の 1 か所を `arm_after(待ち)`（`ready_at` は自分の比べ用に `Instant` のまま持つ）にする。

**wintf（テストだけの付け替え）**
- `crates/wintf/src/ecs/drag/systems.rs`（`#[cfg(test)] mod tests` の中）・`crates/wintf/src/ecs/drag/reentry_tests.rs`・`crates/wintf/src/runtime/wndproc_bridge_drag_cancel_tests.rs` — `tick_wake::take(Instant::now())` を `tick_wake::take(dola::now())` にする。

**areka-runtime（dola の締め切りを預ける所）**
- `crates/areka-runtime/src/balloon_visibility_phase.rs` — `MAX_WAIT` を `TimeSpan`（1 時間）にし、`VisibilityWake::After(Duration)` を `VisibilityWake::At(TimePoint)`（預ける時刻）にする。列の頭の知らせの時刻を出す純関数 `head_deadline(lifecycle_held, frame_now) -> Option<TimePoint>`（`frame_now + head_wait.min(MAX_WAIT)`）を置く。預ける所はどちらも `arm_deadline(at)` の 1 行。`std::time::{Duration, Instant}` の輸入を消す。
- `crates/areka-runtime/src/balloon_visibility_phase_wake_tests.rs` — `After(Duration::from_millis(n))` を `At(フレームの時刻 + ms(n))` へ書き換える（意味は同じ）。上限で切らないとき `At(state.deadline)` そのものになること、`head_deadline` が列の頭の時刻そのものを返すことの単体テスト（U-6）と、配線の確かめ（I-2）を置く。
- `crates/areka-runtime/src/frame_test_support.rs`（`crate::frame::test_support`）— 今 `frame_receiver_wake_tests.rs` の中にある共有の旗の錠（`static WAKE: Mutex<()>`）をここへ移し、crate の中で共有の旗を読むテスト（I-1・I-2）が同じ 1 つの錠を取る。
- `crates/areka-runtime/src/frame/scale_text.rs` — `MAX_WAKE_WAIT` を `TimeSpan`（1 時間）にし、`wake_after` を預ける時刻を返す `wake_deadline(at, frame_now) -> Option<TimePoint>`（`at.min(frame_now + MAX_WAKE_WAIT)`・`at <= frame_now` なら `None`）にする。`arm_wake_at` は `arm_deadline(at)`。`std::time` の輸入を消す。
- `crates/areka-runtime/src/frame_text_advance_tests.rs` — `wake_after`（`wake_deadline` に名を替える）の期待を、預ける時刻（`TimePoint`）へ書き換える。上限で切らないとき合図の時刻そのものになることを単体で示す（U-6）。
- `crates/areka-runtime/src/frame_receiver_wake_tests.rs` — `woken(after)` を `tick_wake::take(TimePoint)` に替え（旗を掃くだけの所は `take(dola::now())`）、配線の確かめ（Testing Strategy の I-1）を置く。錠は `frame::test_support` のものを取る。

**areka-input・areka-emo-text**
- `crates/areka-input/src/char_watch.rs` — `tick_wake::arm_after(Duration::from_millis(until_ms - now_ms))` にする。`Instant` の輸入を消す。
- `crates/areka-input/src/char_watch_tests.rs` — `tick_wake::take(dola::now() + 長さ)` へ書き換える。
- `crates/areka-emo-text/src/actor_held_tests.rs` — `tick_wake::take(dola::now())` へ書き換える。

**文書**
- `.kiro/steering/tech.md` — 「dola クレート依存」の節に、時計の入口の決まりと刻みを起こす仕組みの 2 つの口を書く（Components の tech.md の項）。

変えないもの: `crates/areka/src/tick_gate_config_producers_tests.rs`（`tick_wake::arm_deadline(` の綴りを 2 つの相で探す見張りは、付け替えの後も当たる）・`Cargo.toml`／`Cargo.lock`・`dola` クレート。

## System Flows

```mermaid
sequenceDiagram
    participant Phase as dola deadline phase
    participant Other as non dola caller
    participant Wake as tick_wake
    participant Bridge as tick_one_frame
    participant World as EcsWorld
    Phase->>Wake: arm_deadline at
    Other->>Wake: arm_after length
    Wake->>Wake: dola now plus length then fetch_min
    Bridge->>World: decide_tick dola now
    World->>Wake: take now
    Wake-->>World: bits and deadline_due
    World-->>Bridge: Run or Skip
```

- dola の相は「今」を読まない。純判断がフレームの時刻（`FrameTime` かテストの値）を基に預ける時刻を返し、預かる値は dola の締め切りそのもの（上限で切ったときだけ「フレームの時刻＋1 時間」）になる。
- `arm_after` だけが仕組みの中で `dola::now()` を読む。読むのは預けるその時で、呼び手の時計とは混ぜない。
- 判定の「今」は `tick_one_frame` が 1 度 `dola::now()` で読み、`decide_tick` → `take` へ渡す。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 締め切りを dola の時刻で持つ | TickWake | `Wake.deadline_ticks: AtomicI64`・`arm_deadline(TimePoint)` | 預ける |
| 1.2 | 判定の「今」を dola の時計で読む | TickWake・EcsWorldDecide・TickBridge | `decide_tick(TimePoint)`・`take(TimePoint)`・`dola::now()` | 判定 |
| 1.3 | dola の締め切りを写し替えない | BalloonVisibilityWake・TextRevealWake | 純判断が預ける時刻を返し、`arm_deadline(at)` | 預ける |
| 1.4 | 待ちの上限を同じ長さに保つ | BalloonVisibilityWake・TextRevealWake | `MAX_WAIT: TimeSpan`（1 時間）・`MAX_WAKE_WAIT: TimeSpan`（1 時間） | — |
| 1.5 | 同じ入力で同じ判定（100ns の上で） | TickWake | `take` の `deadline <= now`（100ns の整数の比べ） | 判定 |
| 1.6 | 眠りの間を数えない | TickWake | 預かる値と比べる「今」がどちらも `dola::now()` の物差し | — |
| 2.1 | 長さで預ける口 | TickWake | `arm_after(Duration)` | 預ける |
| 2.2 | 呼び手の時計と型は今のまま | TooltipArm・CharWatchArm・TooltipDemo | `wake_at`・`StepInput.now`・`now_ms` は不変 | — |
| 2.3 | 待ちの長さは同じ値 | TooltipArm・CharWatchArm・TooltipDemo | `RETRY`・`PATROL`・遅れの設定・`until_ms - now_ms` を長さとしてそのまま渡す | — |
| 2.4 | 長さ 0 ですぐ起こす | TickWake・TooltipArm・TooltipDemo | `arm_after(Duration::ZERO)` | 預ける |
| 3.1 | dola の「今」は `dola::now()` からだけ | TickWake・TickBridge・TechRule | `dola::now()` だけを呼ぶ | — |
| 3.2 | 割り込み時刻の系統を呼ぶのは dola の時計だけ | TechRule | 新しい呼び出しを足さない（今も `crates/dola/src/time/clock.rs` の 1 か所） | — |
| 3.3 | 別の時計と足し引きして締め切りを作らない | BalloonVisibilityWake・TextRevealWake・CharWatchArm | `Instant::now() + …` の 4 か所を消す | 預ける |
| 4.1 | 偽の「今」の差し込み口を保つ | TickWake・EcsWorldDecide | `Wake::take(TimePoint)`・`take(TimePoint)`・`decide_tick_with` | 判定 |
| 4.2 | 差し込んだ値だけで判定する | TickWake | `take(now)` は時計を読まない | 判定 |
| 4.3 | テストの期待を型の書き換えのほかに変えない | TestRewrites | `Duration` → `TimeSpan`・`Instant` → `TimePoint` の書き換えだけ | — |
| 4.4 | 写し替えの遅れが無いことをテストで示す | TextRevealWake・BalloonVisibilityWake・TestRewrites | 純判断の単体テスト（U-6）が預ける時刻 `== at` を示す。I-1・I-2 は配線 | 預ける |
| 5.1 | `tech.md` に入口の決まりと預かり方 | TechRule | — | — |
| 5.2 | `tech.md` に関係ない時刻は今のまま | TechRule | — | — |
| 5.3 | wintf の公開の口を dola の型へ | TickWake・EcsWorldDecide | `arm_deadline(TimePoint)`・`take(TimePoint)`・`decide_tick(TimePoint)`・`arm_after(Duration)` | — |
| 5.4 | examples と文書の例を直す | TooltipDemo・TooltipArm | `tooltip_demo.rs`・`tooltip/mod.rs` の `//!` | — |
| 5.5 | 1,000 行の番人を赤にしない | 全部 | 触るファイルで最も長いのは錠を移す先の `frame_test_support.rs`（939 行）で、増えるのは数行 | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| TickWake | wintf `ecs/world/tick_wake.rs` | 締め切りを dola の時刻で預かり、2 つの口と読み取りの口を出す | 1.1, 1.2, 1.5, 1.6, 2.1, 2.4, 3.1, 4.1, 4.2, 5.3 | dola `TimePoint`・`TimeSpan`・`now` (P0) | Service, State |
| EcsWorldDecide | wintf `ecs/world/mod.rs` | `decide_tick` の「今」の型を dola の時刻にする | 1.2, 4.1, 5.3 | TickWake (P0) | Service |
| TickBridge | wintf `runtime/tick_bridge.rs` | 本番の判定の「今」を `dola::now()` で読む | 1.2, 3.1 | EcsWorldDecide (P0) | — |
| BalloonVisibilityWake | areka-runtime `balloon_visibility_phase.rs` | 吹き出しの表示の時間切れと列の頭の知らせの時刻を dola の時刻で預ける | 1.3, 1.4, 3.3, 4.4 | TickWake (P0) | Service |
| TextRevealWake | areka-runtime `frame/scale_text.rs` | 文字の現れる時刻を dola の時刻で預ける | 1.3, 1.4, 3.3, 4.4 | TickWake (P0) | Service |
| TooltipArm | wintf `ecs/tooltip/system.rs`・`mod.rs` | ツールチップの期限を長さの口で預ける | 2.2, 2.3, 2.4, 5.4 | TickWake (P0) | — |
| CharWatchArm | areka-input `char_watch.rs` | ホイールの溜めの期限を長さの口で預ける | 2.2, 2.3, 3.3 | TickWake (P0) | — |
| TooltipDemo | wintf `examples/tooltip_demo.rs` | 例のコードを長さの口へ直す | 2.2, 2.3, 2.4, 5.4 | TickWake (P1) | — |
| TestRewrites | 上の各テストのファイル | 時刻の型の書き換えと、遅れの無いことのテスト | 4.3, 4.4 | TickWake (P0) | — |
| TechRule | `.kiro/steering/tech.md` | 時計の入口の決まりと 2 つの口を書く | 3.1, 3.2, 5.1, 5.2 | — | — |

### wintf（刻みを起こす仕組み）

#### TickWake

| Field | Detail |
|-------|--------|
| Intent | 最も早い締め切りを dola の時刻で 1 つ預かり、判定の「今」と比べる |
| Requirements | 1.1, 1.2, 1.5, 1.6, 2.1, 2.4, 3.1, 4.1, 4.2, 5.3 |

**Responsibilities & Constraints**
- 締め切りは `TimePoint::as_ticks()` の `i64`（100ns）をそのまま `AtomicI64` に持つ。基準点（`epoch`）は持たない。`TimePoint` はどのプロセスでも同じ物差しなので、基準点で引く必要が無い。
- 番兵は `NO_DEADLINE = i64::MAX`。預ける値は `i64::MAX - 1` で頭打ちにし、番兵と取り違えない（今の「番兵の 1 つ手前で頭打ち」と同じ不変条件）。
- 過去の時刻を預けると、次の `take` で到来になる（今の「基準点より前は 0 に丸めて到来」と同じ振る舞い。丸めは要らなくなる）。
- 錠を取らない（`fetch_min`・`swap`・`compare_exchange` のまま）。最も早い 1 つだけを残し、到来で倒す。
- `arm_after` だけが `dola::now()` を読む。`arm_deadline` と `take` は時計を読まない。

**Dependencies**
- Inbound: BalloonVisibilityWake・TextRevealWake（`arm_deadline`）、TooltipArm・CharWatchArm・TooltipDemo（`arm_after`）、EcsWorldDecide（`take`） (P0)
- External: `dola::TimePoint`・`dola::TimeSpan`・`TryFrom<Duration> for TimeSpan`・`dola::now()` (P0)

**Contracts**: Service [x] / State [x]

##### Service Interface

```rust
// crates/wintf/src/ecs/world/tick_wake.rs（公開の口）
pub fn arm_deadline(at: dola::TimePoint);
pub fn arm_after(wait: std::time::Duration);
pub fn take(now: dola::TimePoint) -> WakeSnapshot;

// 非公開（テストは子モジュールから呼ぶ）
fn deadline_after(now: dola::TimePoint, wait: std::time::Duration) -> dola::TimePoint;
impl Wake {
    const fn new() -> Wake;
    fn arm_deadline(&self, at: dola::TimePoint);
    fn take(&self, now: dola::TimePoint) -> WakeSnapshot;
}
```

- `arm_deadline(at)`: 事前条件なし。事後条件: 預かる締め切りは `min(今の締め切り, at)`（頭打ちのあと）。
- `arm_after(wait)`: `arm_deadline(deadline_after(dola::now(), wait))` と同じ。
- `deadline_after(now, wait)`: `now + TimeSpan::try_from(wait)` を返す。`TimeSpan` に収まらない長さ（約 2.9 万年を越える）は `TimeSpan::MAX` とみなし、足し算は端で止まる（`TimePoint + TimeSpan` は飽和）。100ns より細かい端数は `TryFrom` の決まりどおり丸める。`wait == Duration::ZERO` なら `now` を返す。
- `take(now)`: 旗を読んで倒し、`deadline != NO_DEADLINE && deadline <= now.as_ticks()` なら `deadline_due = true` にして、読んだ値のままなら締め切りを倒す。時計は読まない。
- 不変条件: 預かる値は `NO_DEADLINE` と等しくならない。`WakeSnapshot` の形は変えない。

##### State Management
- 状態: `bits: AtomicU32`（変えない）・`deadline_ticks: AtomicI64`（`AtomicU64`＋`OnceLock<Instant>` を置き換える）。
- 並行: 今と同じ錠なしの規律。`AtomicI64::fetch_min` は符号つきで比べるので、負の `TimePoint`（テストの組み立てで作れる）も正しく順序づく。

**Implementation Notes**
- Integration: `GLOBAL` は `const fn new()` のまま作れる（`AtomicI64::new` は `const`）。`use std::sync::OnceLock` と `use std::time::Instant` を消し、`use std::time::Duration` と `dola::{TimePoint, TimeSpan}` を引く。
- Validation: 決定論テストは自分の `Wake` を作って `at_ms`／`ms` で書く（共有の実体に触れない）。
- Risks: 分解能がナノ秒から 100ns へ変わる。100ns 未満の差の締め切りと「今」では判定が変わりうるが、要件 1.5 は 100ns の上での同じ判定を求めており、呼び手が作る締め切りはどれも 100ns の倍数（dola の時刻）か、ミリ秒単位の長さである。

#### EcsWorldDecide

| Field | Detail |
|-------|--------|
| Intent | 判定の「今」を dola の時刻で受け取り、`take` へ渡す |
| Requirements | 1.2, 4.1, 5.3 |

**Contracts**: Service [x]

```rust
// crates/wintf/src/ecs/world/mod.rs
impl EcsWorld {
    pub fn decide_tick(&mut self, now: dola::TimePoint) -> tick_gate::TickDecision; // = decide_tick_with(tick_wake::take(now))
    pub fn decide_tick_with(&mut self, snapshot: tick_wake::WakeSnapshot) -> tick_gate::TickDecision; // 変えない
}
```

- `decide_tick` は「今」を引数で受け取る形を保つ（判定の口と差し込み口を分けたまま）。時計を読むのは呼び手（TickBridge）。
- `world/mod.rs` のほかの `Instant`（`TickStart`・`note_skipped_tick`・刻みの所要時間）は診断なので変えない。

#### TickBridge

- `tick_one_frame` の 1 行だけを `world.decide_tick(dola::now())` にする。`tick_one_frame_with` の形・`vsync_once` の `now: &mut impl FnMut() -> Instant`（`DwmFlush` の待ちの測り）・テストの待ちの上限は変えない。

### areka-runtime（dola の締め切りを預ける所）

#### BalloonVisibilityWake

| Field | Detail |
|-------|--------|
| Intent | 吹き出しの表示の時間切れと列の頭の知らせの時刻を、フレームの時刻から求めた dola の時刻のまま預ける |
| Requirements | 1.3, 1.4, 3.3, 4.4 |

**Contracts**: Service [x]

```rust
// crates/areka-runtime/src/balloon_visibility_phase.rs（crate の中だけ）
const MAX_WAIT: TimeSpan; // 1 時間（TimeSpan::from_millis(3_600_000)）
enum VisibilityWake { At(TimePoint), Now, None }
fn visibility_wake(frame_now: Option<TimePoint>, deadline: Option<TimePoint>, suppressed: bool) -> VisibilityWake;
fn head_deadline(lifecycle_held: &..., frame_now: Option<TimePoint>) -> Option<TimePoint>;
```

- `visibility_wake` の判断（いつ `At`・`Now`・`None` か）は変えない。`At` の中身は預ける時刻 `deadline.min(frame_now + MAX_WAIT)`。上限で切らないとき `state.deadline` そのもの。
- `head_deadline`: `head_wait(lifecycle_held, frame_now)` が `Some(wait)` のとき `frame_now + wait.min(MAX_WAIT)`。`head_wait`（`balloon_visibility_held.rs`）は変えない。
- 預ける所: `At(at)` と `head_deadline` の `Some(at)` は、どちらも `arm_deadline(at)` の 1 行。預ける所で時刻の足し算をしないので、「今」を混ぜる余地が無い。
- `Instant::now()` を読まない。`std::time` の輸入は消える。

#### TextRevealWake

| Field | Detail |
|-------|--------|
| Intent | 文字の現れる時刻と列の頭の合図の時刻を、フレームの時刻から求めた dola の時刻のまま預ける |
| Requirements | 1.3, 1.4, 3.3, 4.4 |

**Contracts**: Service [x]

```rust
// crates/areka-runtime/src/frame/scale_text.rs
const MAX_WAKE_WAIT: TimeSpan; // 1 時間
pub(super) fn wake_deadline(at: TimePoint, frame_now: TimePoint) -> Option<TimePoint>; // at <= frame_now なら None、ほかは at.min(frame_now + MAX_WAKE_WAIT)
fn arm_wake_at(at: TimePoint, frame_now: TimePoint); // Some(t) => arm_deadline(t)、None => mark(REARM)
```

- 上限で切らないとき返す値は `at` そのもの。預かる値は dola の締め切りそのもの。

### dola と関係ない呼び手

#### TooltipArm・CharWatchArm・TooltipDemo（要約）

| 呼び手 | 今 | 付け替えの後 |
|---|---|---|
| `tooltip/system.rs` の `apply_with` | `arm_deadline(wake_at(at, now))` | `arm_after(wake_at(at, now).saturating_duration_since(now))` |
| `tooltip/mod.rs` の `wake_next_frame` | `arm_deadline(Instant::now())` | `arm_after(Duration::ZERO)` |
| `tooltip/mod.rs` の `//!` の例 | `ready_at` を `arm_deadline(ready_at)` | 待ちの長さを 1 つの値に置き、`ready_at = Instant::now() + 待ち` と `arm_after(待ち)` に使う |
| `areka-input/char_watch.rs` | `arm_deadline(Instant::now() + Duration::from_millis(until_ms - now_ms))` | `arm_after(Duration::from_millis(until_ms - now_ms))` |
| `examples/tooltip_demo.rs` の 3 か所 | `arm_deadline(Instant::now())` | `arm_after(Duration::ZERO)` |
| `examples/tooltip_demo.rs` の 1 秒の待ち | `arm_deadline(ready_at)` | 例の文と同じ形 |

- 呼び手の中の時計と型（`Instant`・`StepInput.now`・`Effect::ArmDeadline(Instant)`・`wake_at`・`now_ms`）と待ちの長さ（`RETRY` 100ms・`PATROL`・遅れの設定・ホイールの溜めの期限）は変えない（2.2, 2.3）。
- ツールチップは、判定に使ったフレームの `now` からの残りを長さにする。`arm_after` が `dola::now()` を読むのはその少し後なので、締め切りはその間の処理の時間（数 µs）だけ後ろへずれる。ツールチップは dola の締め切りでなく、起こしは画面更新ごとに読まれるので見える物は変わらない。`wake_at` とそのテストは変えずに済む。
- `char_watch.rs` は、差し込まれた ms の時計と新しく読んだ `Instant::now()` を足し合わせる形が消える（3.3。偽の時計を入れたテストで 2 つの物差しが混ざっていた所も解ける）。

### 文書

#### TechRule（`tech.md`）

「dola クレート依存」の節（`windows` の行と「dola を引く crate」の行の近く）に次を書く。
- dola の時刻の「今」は `dola::now()` からだけ読む。`QueryUnbiasedInterruptTimePrecise` とその系統（`QueryUnbiasedInterruptTime`・`QueryInterruptTime`・`QueryInterruptTimePrecise`）を呼ぶのは `crates/dola/src/time/clock.rs` だけ。機械の検査は置かず、この決まりで守る（3.1, 3.2, 5.1）。
- 刻みを起こす仕組み（wintf の `tick_wake`）は締め切りを dola の時刻で預かる。dola の締め切りは `arm_deadline(TimePoint)` でそのまま、dola と関係ない呼び手は `arm_after(Duration)`（今からの長さ）で預ける。判定の「今」は `dola::now()`（5.1）。
- dola と関係ない時刻（入力の時刻・所要時間のログ・刻みの診断・終わりやメニューの待ち・SHIORI の待ちの予算・IPC の `GetTickCount64`・暦の時刻）は今の時計（`Instant`・`GetTickCount64`・`SystemTime` など）のままでよい（5.2）。

## Data Models

### Domain Model

- **締め切り**: `TimePoint`（100ns・`dola::now()` の物差し）。`tick_wake` の中では `i64` の 100ns の数として 1 つだけ持つ。値の意味は「この時刻以後の最初の `take` で到来」。
- **長さ**: dola と関係ない呼び手からは `std::time::Duration`、dola の相の中では `TimeSpan`。`Duration` → `TimeSpan` の直しは `tick_wake::deadline_after` の 1 か所だけ。

## Error Handling

### Error Strategy

- 新しい失敗の経路は無い。`arm_deadline`・`arm_after`・`take`・`decide_tick` は今と同じく `Result` を返さず、錠も OS の呼び出しの失敗も持たない（`dola::now()` は失敗しない）。
- 範囲の外の長さ（`TimeSpan` に収まらない `Duration`）は `TimeSpan::MAX` へ張り付け、足し算は端で止まる。締め切りは番兵の 1 つ手前で頭打ちにする。どちらも「とても遠い締め切り」になるだけで、ログは出さない（呼び手は相が走るたびに預け直すので、見える物は変わらない）。
- `decide_tick` の説明（失敗しうる経路を足すなら `error!` を残して回す側へ倒す）は変えない。

### Monitoring

- 変えない。刻みの診断（`tick_diag`・`transition_diag`）は `Instant` のまま。

## Testing Strategy

### Unit Tests（`tick_wake_tests.rs`・自分の `Wake` の実体の上）

- U-1: 今ある締め切りのテスト（最も早い 1 つ・遅い期限で押し戻さない・早すぎる `take` で残る・締め切りだけで空でない・締め切りなしは到来しない）を `at_ms`／`ms` の `TimePoint` へ書き換え、期待は変えない（1.1, 4.1, 4.2, 4.3）。
- U-2: 過去の締め切りは次の `take` で到来する（今の「基準点より前」のテストを、基準点の無い形で同じ期待に書き換える）（1.5, 4.3）。
- U-3: 100ns の境: `arm_deadline(t)` のあと `take(t − 1 tick)` は未到来、`take(t)` は到来（1.5）。
- U-4: `deadline_after`: `(at_ms(1_000), 250ms)` → `at_ms(1_250)`・長さ 0 → `now` のまま・`Duration::MAX` → `TimePoint::MAX` へ張り付き、それを預けても番兵と取り違えない（`take(TimePoint::MAX)` で到来）（2.1, 2.4）。
- U-5: 相の純判断の書き換え: `visibility_wake` の `At(フレームの時刻 + ms(n))`・上限 `At(フレームの時刻 + MAX_WAIT)`、`wake_deadline` の `Some(フレームの時刻 + ms(250))`・上限 `Some(フレームの時刻 + MAX_WAKE_WAIT)`（1 時間）。期待は長さから時刻への書き換えだけで、意味は変えない（1.4, 4.3）。
- U-6: 写し替えの遅れが無い（共有の実体を使わない決定論のテスト）: 上限で切らないとき、`wake_deadline(at, frame_now) == Some(at)`・`visibility_wake(..) == At(state.deadline)`・`head_deadline(..) == Some(列の頭の時刻)`。預ける所は返った値をそのまま `arm_deadline` へ渡す 1 行なので、これで預かる値が dola の締め切りそのものであることが示せる（4.4, 1.3）。

### Integration Tests（共有の実体の上・「含まれる」側だけを主張）

- I-1: 配線の確かめ（`frame_receiver_wake_tests.rs`）: 合図の時刻 `at_ms(1_250)` を列に置き、偽のフレームの時刻 `at_ms(1_000)` で文字の層を進める相を回したあと、`tick_wake::take(at_ms(1_250))` が `deadline_due` を返す（預けたことが共有の実体に含まれる側だけを主張する）。遅れが無いことの証明は U-6 が持つ（共有の実体ではほかのテストの早い締め切りが残りうるので、ここでは主張しない）（1.3）。
- I-2: 吹き出しの表示の相の同じ形の配線の確かめ（`balloon_visibility_phase_wake_tests.rs`・`balloon_visibility_phase_test_support.rs` の `Harness` と `world_at` を使う）: フレームの時刻 `at_ms(1_000)` の世界で、時刻 `at_ms(1_250)` の表示ライフサイクル信号（`TalkStarted`）を送って相を 1 回回すと、`tick_wake::take(at_ms(1_250))` が `deadline_due` を返す（1.3）。
- I-3: `char_watch_tests.rs` の期限の到来を `take(dola::now() + ms(40))` で確かめる（長さの口が今と同じ待ちで起こす）（2.1, 2.3）。
- I-4: `world_tick_gate_tests.rs`・ドラッグの 3 つのテスト・`actor_held_tests.rs` は `take(dola::now())`／`decide_tick(dola::now())` への型の書き換えだけで、期待は変えない（4.3）。

- 共有の実体では「1 tick 前は未到来」を主張しない（ほかのテストが預けた早い締め切りで崩れる）。その側は U-3 と U-5 が持つ。I-1・I-2 は `frame::test_support` へ移した 1 つの錠を取る。本物の時計の値は起動からの時間ぶん大きいので、旗を掃く `take(dola::now())` は偽の小さな時刻の締め切りも倒す。だから同じテストの束（同じプロセス）で共有の旗を読むテストは、同じ錠を取らないと互いの締め切りを倒し合う。
- `tooltip/system_apply_tests.rs` の `wake_at` のテストは変えない（`wake_at` の型が変わらないため）。

### 静的な確かめ

- S-1: `tick_gate_config_producers_tests.rs` の 2 本（`tick_wake::arm_deadline(` の綴り）が付け替えの後も緑。
- S-2: `cargo test --workspace` と examples のビルド（`tooltip_demo.rs`）が通る。`tooltip/mod.rs` の `//!` の例は ` ```no_run ` の文書のテストなので、wintf の文書のテストとしてコンパイルされる。1,000 行の番人（`file_length_guard_test.rs`）が緑（5.5）。
- S-3: `crates/` の本番のコードで `QueryUnbiasedInterruptTime`／`QueryInterruptTime` を綴るのが `crates/dola/src/time/clock.rs` だけであること、`tick_wake::arm_deadline(Instant` と `Instant::now() +` が刻みを起こす仕組みの呼び手に残らないことを、完了の確かめで grep して記録する（3.2, 3.3）。番人のテストとしては置かない。

## Performance & Scalability

- `arm_after` は預けるたびに `dola::now()`（`QueryUnbiasedInterruptTimePrecise`）を 1 回読む。呼ぶのはツールチップの期限と文字入力の見張りの溜め（画面更新あたり高々数回）。`take` は時計を読まず、判定の「今」は画面更新あたり 1 回（今の `Instant::now()` 1 回と置き換わる）。
- `OnceLock` の初回の確定と `Duration` の 128 ビットの割り算（`to_nanos`）が消える。

## Migration Strategy

- wintf の公開の口が変わる（0.x の版の中の壊す変更）。ワークスペースの呼び手は全部この spec で直す。crates.io の外の利用者向けの移し方は次の 1 行で足りる: `arm_deadline(Instant::now() + d)` → `arm_after(d)`、`take(Instant::now())`／`decide_tick(Instant::now())` → `dola::now()` を渡す。版は `/release` の手順で上がる。
- 1 つの PR で一度に替える（口の型を替えると呼び手は同時に直さないとビルドが通らない）。

## 設計の議論で決めたこと

- 長さで預ける口の名前は `arm_after(Duration)`。`arm_deadline` と頭をそろえ、`arm_` の 1 語で 2 つの口が引ける。
- dola の相の純判断は、残りの長さでなく預ける時刻（`TimePoint`）を返す。遅れが無いことは純判断の単体テスト（U-6）で決定論に示し、共有の実体を使う I-1・I-2 は配線の確かめに留める。共有の実体では、ほかのテストが偽の小さな時刻を預けて `fetch_min` に最も早い締め切りが残るので、遅れの無いことの証明に使えない。
- ツールチップは判定に使ったフレームの `now` からの残りを `arm_after` に渡し、`arm_after` が `dola::now()` を読むまでの数 µs のずれを受け入れる。起こしは画面更新ごとにしか読まれず見た目は変わらない。`wake_at` とそのテストは変えない。

## Risks

- 眠りの扱いが dola と関係ない呼び手にも及ぶ: `arm_after` で預けた締め切りも dola の物差しになるので、眠りを挟むと起きた後に残りの起きている時間だけ待つ（1.6 のとおり）。ツールチップの遅れと文字入力の見張りの溜めは眠りを挟んで待つことが実質無いので、見える違いは無い。
- wintf の公開の口が変わる（0.x の版の中の壊す変更）。`tick-gate-adoption`・`background-result-tick-wake` と `tick_wake.rs` が重なる。
