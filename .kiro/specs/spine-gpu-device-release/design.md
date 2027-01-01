# Design Document: spine-gpu-device-release

検証した時点の main のコミット: `d206c1c90`（2027-01-01。`git rev-parse origin/main` で確かめた）

クレートの名前から始まる道は `crates/` の下を指す。この文書はコードを読んで書いた。ビルドと走りはしていない。測った数は `brief.md` から引いた。

## Overview

**Purpose**: areka の開発者がテストを走らせても、片付けた後に GPU の装置が残らないようにする。文字の層の受け取りの仕事を、片付けの中で UI のループを回して終わらせる。

**Users**: areka のテストを走らせる開発者と、並べて走るほかのビルドやテストが、メモリの空きを得る。

**Impact**: 変えるのはテストの支えとテストだけである。本番のコードは変えない。本番のゴーストの切り替えと終了は、漏れないことを測って確かめる。

### Goals
- 足場 `SpineHarness` を片付けたら、D2D の参照の数が 1 に戻る。
- 同じ形で装置を残す 5 つの支えと、支えを通さないテスト 1 本も直す。
- 足場の片付けと、本番と同じ経路のゴーストの切り替えを、常設のテストで見張る。
- スレッドの数とメモリを、直しの前と後に測って残す。

### Non-Goals
- 装置を握らない仕事の残りを無くすこと。起こす所の数だけを記録する。
- 途中で失敗したテストの装置の残りを無くすこと。
- `areka-actor` と実行器へ取り消しの口を足すこと。
- 全体テストの並べ方・装置の許可の数と仕組みの見直し。

## Boundary Commitments

### This Spec Owns
- `SpineHarness::shutdown_bounded` の中で、受け取りの仕事を終わらせる手順。
- 5 つの支え（`LapRig`・`GpuRig`・`Frontend`・`areka-input` の `Rig`・`areka-emo-text` の `Rig`）の、捨てるときの順。
- テストの支え `finish_ui_task`・`PumpOnDrop`・`D2dRefs`。
- 戻りを防ぐテストと、ゴーストの切り替えのテスト。
- `verification/` に残す計測の記録。

### Out of Boundary
- `GpuPermit` の数・待ち方・`Drop` の中身。
- 本番の `spawn_emo_text`・`prepare_runtime`・`take_down`・`boot_into`。漏れが測れたら、直す前に開発者へ相談する。
- `areka-actor`・`wintf-winmsg-executor` の公開の口。
- 負荷の下で赤になるテストの直し。

### Allowed Dependencies
- `areka-runtime` の `spine` モジュール（`test-support`）。`areka-input`・`areka-session`・`areka` のテストはここから引く。
- `areka-emo-text` は `areka-runtime` の下の層なので、`areka-runtime` を引かない。自分の `actor_test_support.rs` の物だけを使う。
- 新しい外部のクレートは足さない。

### Revalidation Triggers
- `shutdown_bounded` の片付けの順か、`SpineHarness` の欄が変わる。
- 文字の送信端を持つ所が増える（`CueSinkSources` の受け口を長く持つ物が増える、など）。
- `spawn_ui` の仕事の終わり方か、`JoinHandle` の形が変わる。
- ゴーストの切り替えで窓を作る道（`commit_ghost_windows` と `WintfTaskPool`）が変わる。

## Architecture

### Existing Architecture Analysis

受け取りの仕事は `Rc<RefCell<TextLayerRuntime>>` を持つ。字を描くと、その中の `surfaces` が D2D の資源を握る。仕事が終わる条件は、送信端が全部落ちるか、受け手が `Break` を返すかである。どちらでも、終わるには同じスレッドでメッセージを配る必要がある。

足場の片付けは送信端を全部落としてから `drop(text_pump)` を呼ぶ。`JoinHandle` を捨てても仕事は切り離されるだけで、ループも回らないので、仕事が残る。

`pump_until_idle()`（`areka-runtime/src/spine.rs:340`）は、`PostQuitMessage(0)` の後にループを回す。積まれたメッセージが尽きたら抜けるので、仕事が残っていても止まらない。

### 案の比べ

| 案 | 良い点 | 足りない点 | 判断 |
|---|---|---|---|
| (a) 捨てるときにループを回す小さな欄 `PumpOnDrop` を、装置と送信端の後・許可の前に置く | 片付けの関数を持たない支えにも効く。順を欄の並びで表せる | 終わらなかった仕事は見つけられない | 5 つの支えに採る |
| (b) 片付けの関数の中で呼ぶ関数 `finish_ui_task` | 仕事の終わりを確かめられる | `Frontend`・`areka-input` の `Rig`・`areka-emo-text` の `Rig` は片付けの関数を持たない | 足場と、`JoinHandle` を手に持つテスト 1 本に採る |
| (c) `GpuPermit` の `Drop` で回す | 変更が 1 か所 | 許可の仕組みを変える（範囲外）。許可を持たない `areka-emo-text` に効かない。終わりも確かめられない | 採らない |

足場に欄 `PumpOnDrop` を足さない理由は 2 つある。足場は `JoinHandle` を持つので (b) で終わりまで確かめられる。また、欄を足すと、足場をほどいて組み直す 2 か所（`areka-session/src/spine_tests/alloc_idle_tests.rs`・`areka/src/talk_alloc_tests/alloc_talk_test_support.rs`）も直すことになる。

支えの型に `impl Drop` を直に書く形も採れない。`Drop` は欄より先に走るので、送信端がまだ生きている。

### Technology Stack

| Layer | Choice | Role |
|---|---|---|
| テストの支え | `areka-runtime` の `spine`（`test-support`） | 3 つの支えを置く |
| 実行器 | `wintf::executor`（今ある物） | ループを回す・`JoinHandle` を poll する |
| COM | `windows-core`（今ある依存） | D2D の参照を数える |
| 計測 | PowerShell 7 の `Get-Process` | スレッドの数とメモリを採る |

## File Structure Plan

### 新しいファイル

| ファイル | 中身 |
|---|---|
| `areka-session/src/spine_tests/gpu_release_tests.rs` | 足場の戻りを防ぐテスト 1 本 |
| `areka-session/src/ghost_session_switch_gpu_release_tests.rs` | A → B → A の切り替えのテスト 1 本 |
| `.kiro/specs/spine-gpu-device-release/verification/` の記録 | 呼び手の一覧・支えごとの数・前と後の計測・切り替えと終了の計測 |

### Modified Files

| ファイル | 変える所 |
|---|---|
| `areka-runtime/src/spine.rs` | `finish_ui_task`・`PumpOnDrop`・`D2dRefs` を `pump_until_idle` の隣に足す |
| `areka-runtime/src/spine_wait_tests.rs` | `finish_ui_task` のテスト 2 本（終わる仕事・終わらない仕事） |
| `areka-session/src/spine_harness_test_support.rs` | `shutdown_bounded` の `drop(text_pump)` を `finish_ui_task` へ替える |
| `areka-session/src/spine_tests/mod.rs` | `mod gpu_release_tests;` の 1 行 |
| `areka-session/src/ghost_session.rs` | `#[cfg(test)]` のテストの接続宣言だけ。`lap_rig_of` が見えるよう、`LapRig` のほかのテストと並べる。本番のコードは変えない |
| `areka-session/src/shell_balloon_switch_session_lap_test_support.rs` | `LapRig` の `_gpu` の前に `_pump` |
| `areka/src/mcp/dump_surface_gpu_test_support.rs` | `GpuRig` の `_gpu` の前に `_pump` |
| `areka-runtime/src/same_script_test_support.rs` | `Frontend` の `_gpu` の前に `_pump` |
| `areka-input/src/link_press_balloon_tests.rs` | `Rig` の `_permit` の前に `_pump` |
| `areka-input/src/balloon_choice_settle_tests.rs` | GPU で描く 1 本の終わりで仕事を終わらせる |
| `areka-emo-text/src/actor_test_support.rs` | 同じ役の小さな型 `PumpOnDrop` |
| `areka-emo-text/src/actor_lookahead_tests.rs` | `Rig` の最後の欄に `_pump` |
| `areka-emo-text/src/actor_choice_marker_tests.rs` | `Scene` の欄 `talk` を `rig` の前へ移す |

`frame_test_support.rs` は 972 行で、1,000 行の目安に近い。支えはそこへ足さない。

## System Flows

### 足場の片付けの順

```mermaid
sequenceDiagram
    participant T as テストのスレッド
    participant G as ゴースト
    participant J as 受け取りの仕事
    T->>G: shutdown（有界に待つ）
    G-->>T: dispatcher が終わり、文字の送信端が落ちる
    T->>T: tick_sink と席のセッションを捨て、seriko を待つ
    T->>T: wiring・world・runtime を捨てる
    T->>J: pump_until_idle
    J-->>T: 送信端が無いので終わり、描画資源を放す
    T->>J: 1 回だけ poll
    T->>T: zorder_rx・sample・gpu を捨てる
```

1. 今ある順のまま、`drop(runtime)` までを行う。
2. `drop(text_pump)` の代わりに `finish_ui_task("emo-text", text_pump)` を呼ぶ。
3. 残りの `zorder_rx`・`sample`・`gpu` を、今の順で捨てる。

`finish_ui_task` が panic したときも、`gpu` は先頭で束縛されているので最後に返る。

## Requirements Traceability

| Requirement | 要旨 | 受け持つ物 |
|---|---|---|
| 1.1 | 戻る前に同じスレッドで終わらせる | `shutdown_bounded`・`finish_ui_task` |
| 1.2 | 片付けの後は 1 | `gpu_release_tests.rs` |
| 1.3 | 字を描かない走りも終わらせる | `finish_ui_task`（足場を使う全部のテストが通る） |
| 1.4 | 許可は装置の後 | `shutdown_bounded` の順 |
| 1.5 | 待ち続けず、記録を残して失敗させる | `finish_ui_task`・`spine_wait_tests.rs` |
| 1.6 | 4 回のくり返しの増え | 計測 M2 |
| 2.1, 2.2, 2.5 | 前は 1 より大きい・後は 1・数を文に出す | `gpu_release_tests.rs` |
| 2.3 | 直しを外すと赤 | 計測 M3 |
| 2.4 | 実 GPU・`#[ignore]` なし | `gpu_release_tests.rs` |
| 3.1, 3.4 | 呼び手の一覧と、描かない物の数 | 計測 M1 |
| 3.2 | 支えごとに 1 本を測る | 計測 M1・`D2dRefs` |
| 3.3 | 残す支えとテストを直す | `PumpOnDrop`（5 つの支え）・`finish_ui_task`（支えを通さない 1 本） |
| 4.1, 4.2, 4.6 | 切り替えで残らない | `ghost_session_switch_gpu_release_tests.rs` |
| 4.3 | 終了が止まらない | 計測 M5 |
| 4.4 | 本番と同じ経路で測る | 計測 M4・M5 |
| 4.5 | 漏れたら直す | 「Error Handling」の手順 |
| 4.7 | 組めないときの記録 | 「切り替えのテスト」の代わりの手順 |
| 5.1, 5.2, 5.3, 5.4 | 前と後の計測 | 計測 M6 |
| 6.1, 6.2, 6.3, 6.4 | 変えない物 | 「Testing Strategy」の終わりの確かめ |

## Components and Interfaces

### `areka-runtime/src/spine.rs` に足す支え

3 つとも `pump_until_idle` と同じく `#[cfg(any(test, feature = "test-support"))]` の `spine` の中に在る。本番のビルドには入らない。

```rust
/// UI スレッドの仕事を終わらせる（送信端を全部落とした後に呼ぶ・終わらなければ panic）。
#[track_caller]
pub fn finish_ui_task(name: &str, task: JoinHandle<()>) {
    pump_until_idle();
    let mut cx = Context::from_waker(Waker::noop());
    assert!(
        pin!(task).poll(&mut cx).is_ready(),
        "UI の仕事 `{name}` が片付けの後も終わっていない（送信端が残っている）"
    );
}

/// 捨てるときに UI のループを 1 回回す欄（装置と送信端の欄の後・許可の欄の前に置く）。
pub struct PumpOnDrop;

impl Drop for PumpOnDrop {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            pump_until_idle();
        }
    }
}

/// D2D の装置の参照を数える口（自分の 1 件を含む）。
pub struct D2dRefs(IUnknown);

impl D2dRefs {
    pub fn of(world: &World) -> Self;
    pub fn count(&self) -> u32;
}
```

- **`finish_ui_task`**: `JoinHandle` は future なので、ループを回した後に 1 回だけ poll する。終わっていれば `Ready` が返る。終わっていなければ待たずに panic する。panic の文が、終わらなかった仕事の記録になる。呼び出しの場所は `#[track_caller]` で出る。
- **`PumpOnDrop`**: 巻き戻りの途中では回さない。受け手が panic すると、二重の panic でプロセスが落ちるためである。失敗したテストの残りは範囲外なので、回さなくてよい。巻き戻りでないときに受け手が panic したら、そのテストが失敗する。
- **`D2dRefs::of`**: `GraphicsCore::d2d_device()` から `as_interface::<crate::bindings::ID2D1Device>()` で借り、`cast::<IUnknown>()` で 1 件持つ。`as_interface` は IID の一致を組み立てのときに確かめる。`areka-runtime` の束縛の `ID2D1Device` は IID が合うので、調べのテストのように型を新しく定義しなくてよい。
- **`D2dRefs::count`**: `AddRef` の後に `Release` を呼び、`Release` の戻り値を返す。`unsafe` には次を書く。

```rust
// SAFETY: `self.0` が参照を 1 件持つので、指す先は呼び出しの間生きている。AddRef と Release は
// 対で呼び、参照の数を変えない。
```

使ってよいのはテストだけである。数は、ほかの参照の持ち主が止まっているときに読む。`D2dRefs` を持つ間は装置が生きるので、数え終わったら捨てる。

### 5 つの支え

欄は宣言の順に捨てられる。どれも `_pump: PumpOnDrop` を 1 つ足し、組み立ての 1 か所へ `_pump: PumpOnDrop` を足す。

| 支え | 今の欄の順 | 最後の送信端が落ちる時 | `_pump` の位置 |
|---|---|---|---|
| `LapRig` | `rig`・`windows`・`ui_moves`・`ui_seen`・`_gpu` | `lap.rig.shutdown()` の中（受け口の束と dispatcher）。描画の実行時を持つ `RuntimeWiring` は、遅くとも `rig.world` と一緒に落ちる | `_gpu` の直前 |
| `GpuRig` | `rig`・`draw_surfaces`・`_gpu` | 同上（`shutdown` は `SwitchRig::shutdown` へ渡すだけ） | `_gpu` の直前 |
| `Frontend` | `wiring`・`world`・`_windows`・`text`・`_text_actor`・`life`・`registered`・`end_ms`・`_gpu` | `text` の欄。`another_text_sink()` の複製はテストの変数が持ち、`front` より後に宣言してあるので先に落ちる | `_gpu` の直前 |
| `areka-input` の `Rig` | `world`・`window`・`runtime`・`selections`・`text`（送信端と `JoinHandle`）・`_permit` | `text` の欄 | `_permit` の直前 |
| `areka-emo-text` の `Rig` | `runtime`・`world`・`sink`・`_drain` | `sink` の欄と、`Talk` の中の複製 | 最後（許可は持たない） |

`SwitchRig::shutdown` の中で回す形は採らない。GPU を使わない多くのテストも通るうえ、その時点では `World` がまだ生きている。

**`areka-emo-text` の `Rig`**: `areka-runtime` を引けないので、`actor_test_support.rs` に同じ中身の `PumpOnDrop` を置く（今ある `pump_until_idle` を呼ぶ）。この `Rig` では、`Talk` が先に落ちる必要がある。
- テストの関数の中では、`talk` を `rig` より後に宣言している。後から宣言した変数が先に落ちるので、直さなくてよい。
- `actor_choice_marker_tests.rs` の `Scene` は `rig` が `talk` より前の欄である。このままでは、ループを回す時点で送信端が残る。`talk` を `rig` の前へ移す。

### 支えを通さないテスト 1 本

`areka-input/src/balloon_choice_settle_tests.rs` の `a_pressed_choice_row_settles_and_pressing_it_again_selects_nothing_without_warn` は、`runtime_in_choice_wait()` で仕事を起こし、同じ実行時を `gpu_balloon_world` へ渡して描く。送信端と `JoinHandle` は `world` と許可より先に宣言してあるので、後に落ちる。

このテストの終わりで、次の順に片付ける。

1. 送信端を捨てる。
2. `finish_ui_task("emo-text", join)` を呼ぶ。
3. `rt` を捨てる。この後、関数の終わりで `world`、許可の順に落ちる。`world` の結線が持つ実行時の複製も、許可より先に落ちる。

同じファイルのほかのテストは GPU を使わないので、変えない。

**ループを回しても数が 1 を超えるとき**: 次の順に調べる。
1. `Rc::downgrade` で取った `Weak` の `strong_count()` を見る。0 でなければ、`TextLayerRuntime` の持ち主が残っている。
2. 0 なら、テストの変数が描画の資源を持っていないか、ほかの席が残っていないかを見る。
3. 持ち主がテストの側なら、その支えで直す。本番のコードなら、進める前に開発者へ相談する。

## Error Handling

| 起きること | 扱い |
|---|---|
| 受け取りの仕事が終わらない | `finish_ui_task` が仕事の名前を出して panic する。待たない |
| 受け手が panic した | ループが panic を呼び手へ渡し、テストが失敗する |
| 切り替えの後に本番の資源が残る | 測った数と持ち主を記録し、直し方を開発者へ相談してから、この spec で直す |
| 直しの後の計測が小さくならない | 支えごとの数（M1）へ戻り、残る持ち主を調べて記録する |

## Testing Strategy

テストはどれも実のハードウェア GPU を使う。コードとテストの名前に、spec の名前や要件の番号を書かない。

### 足場の戻りを防ぐテスト（`gpu_release_tests.rs`）

1. 足場を `\s[0]こんにちは\e` で起こし、絵を装着する。
2. `spine_boot_smoke_tests.rs` の字を出すテストと同じ形で、Tick の注入・`pump_text`・`present_text` を、スコープ 0 の文字の面（`runtime.surface`）ができるまで有界に回す。
3. 片付けの前に、文字の面が在ることと、`D2dRefs` の数が 1 より大きいことを確かめる。
4. `shutdown_bounded` を呼び、数が 1 であることを確かめる。失敗の文に数を出す。

**空振りしない理由**: 起動と装着だけでも片付けの前の数は 9〜23 になる。1 より大きいだけでは、字を描いた証拠にならない。そのため、文字の面が在ることも確かめる。直しを外すと、片付けの後の数は 9 になる（`brief.md` の実測）ので、赤になる。

### `finish_ui_task` のテスト（`spine_wait_tests.rs`）

GPU は要らない。`spawn_local` で起こした仕事を使う。
- すぐ終わる仕事を渡すと、戻る。
- 終わらない仕事（`std::future::pending()`）を渡すと、仕事の名前を含む文で panic する（`#[should_panic(expected = …)]`）。

### 切り替えのテスト（`ghost_session_switch_gpu_release_tests.rs`）

`LapRig` の部品で、窓を出さずに組む。起動は `boot_ghost`、切り替えは `request_ghost_switch` から `take_down`・`boot_into` までの本番の経路を通る。

**土台**: `lap_rig_of` に A と B を渡す。どちらも `OnBoot` と `OnGhostChanged` に同じ字の台本を返す。B の起動の記録と `WintfTaskPool::with_threads(1)` を置く。`shell_balloon_switch_session_abort_tests.rs` の `rig_ab` と同じ形である。

足場を作った後、最初に 1 回だけ `drain_task_pool_commands` を `Input` の段へ登録する。切り替えは、窓を作る閉包を `WintfTaskPool` へ積むだけで、本番では `Input` の段がそれを World へ当てる。`LapRig::frames_until` は `Input` の段を毎回回すが、この系は登録されていない。`boot_switch_notices_tests.rs` が同じ登録をしている。

**切り替えの 1 回**:
1. 相手の起動の回数を控えてから、`request_ghost_switch` を呼ぶ。
2. `frames_until(NO_TICKS, …)` で、次の 3 つがそろうまで回す。`SwitchInFlight` が消える。相手の起動の回数が増える。`seat_windows(world, seat)` が `Some` になる。台詞の時計は進めないので、窓が付く前に台詞が終わることは無い。
3. 新しい窓へ、`give_fake_handles` で偽の `WindowHandle` を付ける。`world.flush()` の後に `DPI::from_dpi(96, 96)` を入れる。`WindowHandle` を足したときのフックが `DPI` を後から書くので、この順にする。最初の窓を作る `spawn_windows` も同じ順である。
4. `frames_until(UNBOUNDED, …)` で、スコープ 0 の文字の面ができ、トークが終わるまで回す。

起動の回数も見るのは、切り替えが始まる前に手順 2 を通り抜けないためである。

**確かめること**:
- A が最初に落ち着いたときの D2D の数を N1、B を経て A に戻ったときの数を N2 とする。N2 が N1 以下である。失敗の文に両方の数を出す。
- どちらの時点でも、文字の面が在る。
- 切り替えるたびに、前のゴーストの `TextLayerRuntime` の `Weak` が `upgrade()` で `None` を返す。

**空振りしない理由**: 前のゴーストの `Rc` の複製を 1 つわざと持って走らせ、`Weak` の確かめが赤になることを 1 回見て記録する（M4）。

**まだ分からないこと**: N1 と N2 が同じ値に落ち着くかは、走らせないと分からない。最初の A の窓は `spawn_windows` が、戻ったときの A の窓は切り替えの閉包が作るので、作り方が違う。最初に使ったときだけ作られる共有の資源も在りうる。

N2 が N1 を超えたら、要件の不成立として扱い、緑にするためにテストを緩めない。まず、もう 1 周した数 N3 と比べて、増え続ける漏れか、1 回だけの増えかを分ける。1 回だけの増えなら、持ち主を突き止め、比べる始点を 1 周の後へずらしてよいかを開発者へ相談する。

**組めないときの代わり**（4.7）: 手順 2〜4 のどれが通らないかを `verification/` に書く。切り替えは、同じ `LapRig` で `Weak` だけを見る使い捨ての走りか、実機の areka で切り替えをくり返す走りで測り、数を残す。

### 計測

記録は `.kiro/specs/spine-gpu-device-release/verification/` に置く。使い捨てのテストと採取のスクリプトはコミットせず、要る所を記録に写す。

| | 測る物 | いつ | 机 |
|---|---|---|---|
| M1 | 受け取りの仕事を起こす所の一覧（`research.md` の 4 章を始まりにする）。5 つの支えごとに 1 本と、支えを通さない 1 本の、片付けの後の D2D の数 | 直しの前と後 | 要らない |
| M2 | 字を描いて片付ける走りを 1 プロセスで 4 回。1 回目と 4 回目の後のスレッドの数とプライベートメモリ | 足場の直しの後 | 要らない |
| M3 | `finish_ui_task` を `drop(text_pump)` へ戻した、戻りを防ぐテストの赤の出力 | 1 回 | 要らない |
| M4 | 切り替えのテストの N1・N2 と `Weak` の結果。`Rc` の複製をわざと持ったときの赤の出力 | テストができた後 | 要らない |
| M5 | 実機の areka の終了。終了の指示からプロセスが消えるまでの時間と、プロセスが残らないこと | 1 回 | 排他テストの机と帯 |
| M6 | `areka-session` と `areka` のテストの、最大のスレッドの数と最大のプライベートメモリ | 直しの前と後に 1 回ずつ | 要らない |

- **机**: `doc/impl-watch.md` の決まりでは、窓を出さない GPU のテスト、`cargo test -p`、メモリの量だけを見る走りは机を取らない。M5 は実の窓を出すので、`tools/real-run.ps1 -Desk` で走らせる。
- **M1**: `areka-emo-text` からは `D2dRefs` を引けない。同じ数え方を使い捨てで書いて測る（`viewbox_draw_pictures_tests.rs` の `holders` が先例）。支えの外に `D2dRefs` を持ち、支えを捨てた後に読む。
- **M5**: `AREKA_APP_SMOKE_EXIT_MS` で、字を出した後に自分で閉じさせる。本番と同じ `quit_app` から `shutdown_all_seats` までを通る。検体の根は作業場の `target\` の下に置く。
- **M6**: 今ある `tools/` には、テストのプロセスのスレッドの数とメモリを採る物が無い。`cargo test -p <クレート>` を走らせ、別の PowerShell が 0.5 秒ごとに、この作業場の `target\debug\` の下のテストの実行ファイル（`cargo test --no-run` が名前を出す物）だけを見る。最大を出した実行ファイルの名前も残す。スレッドは `Threads.Count` の最大、メモリは `PrivateMemorySize64` の最大を採る。前と後で、機械と `--test-threads` をそろえ、ほかのビルドが走っていない時に測る。どちらの値も記録に書く。
- **M6 の分け方**: `areka` は、`tools/test-all.ps1` と同じ 3 組（`alloc_talk_tests`・`alloc_talk_shiori_tests`・`alloc_talk_ways_tests`）を `--skip` で外す。全体テストの記録では `areka` が 363 秒、`areka-session` が 358 秒なので、10 分に収まる見込みである。超えたらモジュールの名前で分け、前と後を同じ分け方で測る。ビルドの時間は含めない。

### 終わりの確かめ

- 触ったクレート（`areka-runtime`・`areka-emo-text`・`areka-input`・`areka-session`・`areka`）のテストが全部通り、新しい警告が無い。
- 差分に、今あるテストの期待する値の変更・テストの削除・`#[ignore]` の追加・`GpuPermit` の数の変更が無い。

## 実装の順と、設計の確かめ直し

`tasks.md` の**最初のタスクは、着地後の設計の確かめ直し**とする。ほかの全タスクは、このタスクの後に始める。

- **担当**: `/kiro-impl` の進行役が自分で行う。下請けに出さない。タスクにもそう書く。
- **中身**: 上の「検証した時点の main のコミット」から後の `main` の変更と、この設計が名指すファイルと関数を突き合わせる。
- **ずれの扱い**: 行番号や件数のずれは、文書を直して進める。型や関数の形・処理の順・要件に響くずれは、`/kiro-validate-design spine-gpu-device-release` を実行し、議題を開発者に示して止まる。
- **完了の条件**: 見たコミットの始めと終わり、結果を `tasks.md` の Implementation Notes に書く。ずれが無ければ「無い」と書く。

この設計は、まだ `main` に無いコードに頼らない。そのため、着地後に初めから `/kiro-validate-design` をかける形へ変える必要は無い。

その後の順は次のとおりにする。直しの前の値は、コードを変える前に測る。

1. 直しの前の計測（M6 の前・M1 の前と一覧）。
2. 3 つの支え・足場の直し・戻りを防ぐテスト（M2・M3）。
3. 5 つの支えと、支えを通さない 1 本の直し（M1 の後）。
4. 切り替えのテスト（M4）。
5. 終了の確かめ（M5）。
6. 直しの後の計測（M6 の後）と終わりの確かめ。

M1 の前の測りには `D2dRefs` が要る。この時点では使い捨てで書き、2 で正式に入れる。

## ほかの spec との重なり

| spec | 重なり | 扱い |
|---|---|---|
| `keyframe-script-control` | 足場のファイルの 562 行目の辺り。この spec は片付けの 1 行を変える | 離れた行。後から着地する側が合わせる |
| `balloon-font-file` | 足場の `BootAssets` の組み立て | 同上 |
| `range-choice-tag`・`talk-flow-tags` | テストの登録先（今は `areka-session/src/spine_tests/mod.rs`） | 1 行ずつの追加 |
| `alloc-talk-cage-flakes` | 足場の欄を変えないので、ファイルは重ならない | 無し |
| `areka-test-parallel-flakes` | `GpuRig`・`LapRig` を使うテスト。直しの後は、混み具合が変わる | 着地のときに申し送る |
| `full-test-speedup` | この spec の M6 の後の値を使う | 記録の場所を申し送る |
