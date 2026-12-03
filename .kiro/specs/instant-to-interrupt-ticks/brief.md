# Brief: instant-to-interrupt-ticks

> 2026-10-15 `/kiro-discovery` で起票（開発者「低優先度の起票。dola の時刻精度を、f64 の秒から、QueryUnbiasedInterruptTimePrecise を起点とした 100ns の u64 に変更し、プロセス間で完全同期アニメーションを行うためのベースを作成する。関連する時刻情報について、すべて、QueryUnbiasedInterruptTimePrecise から取得することを前提とし、必要な spec を起票せよ」）。「時刻の土台」の 3 本の 3 本目（roadmap「テーマ別の決めごと」の「時刻の土台」）。

## Problem

アニメの時刻（dola）と台詞の時刻（ghost・kanade・seriko）を割り込み時刻へ寄せても、ほかの「今」はまだ `std::time::Instant`（中身は QPC）で読まれている。刻みを起こす締め切り・入力の時刻・吹き出しの表示の締め切りなどがそれで、アニメの時刻と同じ物差しで比べられない。新しいコードが `Instant::now()` を足せば、黙って 2 つ目の時計が増える。

## Current State

（2026-10-15・main `574bf0a6` の実測・テストを除く本番のコード）

- **wintf**:
  - 刻みの締め切り: `tick_wake::arm_deadline(Instant)`／`take(Instant)`（`crates/wintf/src/ecs/world/tick_wake.rs`）・`EcsWorld::decide_tick(now: Instant)`（`world/mod.rs`・`runtime/tick_bridge.rs`）。
  - 刻みの診断: `TickStart`・`tick_diag.rs`・`transition_diag.rs`。
  - 入力と UI: ポインタの標本の時刻（`ecs/pointer/types/mod.rs`・`window_proc/mouse_move.rs`）・ドラッグ（`drag/state/mod.rs`・`drag/dispatch.rs`）・ツールチップの遅れ（`ecs/tooltip/mod.rs`・`system.rs`）。
- **areka**: 吹き出しの表示の締め切り（`emo2_boot/balloon_visibility_phase.rs`）・メニューの引き金（`menu/trigger.rs`）・終了の待ち（`exit_wait.rs`）・計測とログの所要時間（`frame.rs`・`ghost_switch.rs`・`switch_assets.rs`・`mcp/dump_*.rs`・`perf_thread_report.rs`・`session_end.rs`・`main.rs`）。
- **そのほか**: `areka-emo-present` の `presenter/timing.rs`（所要時間）・`areka-shiori-client` のプロセスの待ちの締め切り（`job.rs`・`lifecycle.rs`・`parent_window.rs`・`process_host.rs`）・`areka-nar` の `install.rs`。
- 表示の周期の待ちは `DwmFlush()`（専用のスレッド）。DXGI／DirectComposition のフレームの統計・`WM_TIMER`・待ち可能なタイマーは使っていない。
- テストの決定論の口: `decide_tick_with(now)`・`tick_wake::take(now)`・`spine_wait::wait_until_with(Instant::now, sleep, …)`。
- 「今」を読む関数を絞る機械の番人は無い（ワークスペースに `clippy.toml` が無い）。

## Desired Outcome

- 本番のコードで「今」を読む所は、`dola-interrupt-ticks` の時計（`QueryUnbiasedInterruptTimePrecise`）だけ。締め切り・入力の時刻・所要時間が同じ物差しで、アニメの時刻と直接比べられる。
- 機械の番人が、本番のコードに `Instant::now`・`SystemTime::now`・`GetTickCount64`・`QueryPerformanceCounter` などの別の時計が入るのを赤で止める。暦の時刻が要る所（ログの日時・作業フォルダの名前など）だけは名指しで許す。
- 待つ API（`WaitForSingleObject` のミリ秒・`SendMessageTimeoutW` の時間切れなど）に渡す「長さ」はそのままでよい（「今」を読んでいないので）。

## Approach

推す形（要件の段で覆してよい）:

- 番人は clippy の `disallowed_methods`（`clippy.toml`）で書く。新しい道具を作らない。許す所は `#[allow]` に理由を添える。
- 締め切りの型を `Instant` から新しい時刻の型へ替える。`std::thread::sleep` などに渡す所でだけ `Duration` へ変える。
- テストのコード（待ちの上限の `Instant::now()` など）は番人の外にする（アプリの時刻ではない）。テストの偽の時計は今までどおり差し込む。
- 計測の道具（`perf-*`・`areka-impl-watch` など、アプリの外の道具）は範囲外。

**要件の段で決める議題**:

1. 所要時間のログ（計測と診断）も割り込み時刻へ寄せるか。寄せると、眠りを挟んだ所要時間から眠りの分が消える（計測としてはむしろ正しい）。
2. 32bit の補助プロセス（`areka-shiori-host`／`areka-shiori-client`）も同じ番人に入れるか。同じ関数は 32bit でも呼べる（Windows 10 から）。

## Scope

- **In**: wintf・areka・`areka-emo-present`・`areka-shiori-client`・`areka-nar` の本番のコードの「今」の読み取りを割り込み時刻の時計へ。締め切りの型の付け替え。clippy の番人と許す所の一覧。`tech.md`（時計は 1 本の決まり）。
- **Out**: dola の型と時計そのもの（`dola-interrupt-ticks`）。ghost の刻み・kanade・seriko の時計（✅ `dola-interrupt-ticks` が替えた）。暦の時刻（`GetLocalTime`・tracing の日時・作業フォルダの名前）。刻みを起こす仕組みの変更（`tick-gate-adoption`）。アプリの外の道具。

## Boundary Candidates

- wintf の刻みの締め切りと入力の時刻（`tick_wake.rs`・`world/mod.rs`・`tick_bridge.rs`・ポインタ・ドラッグ・ツールチップ）。
- areka の締め切りと計測（`emo2_boot`・`menu`・`exit_wait.rs`・`mcp`）。
- 番人（`clippy.toml` と許す所）。

## Out of Boundary

- 待ちの振る舞い（いつ起きるか・何秒待つか）は変えない。時計を替えるだけ。
- 表示の周期（`DwmFlush`）の待ちは変えない。

## Upstream / Downstream

- **Upstream**: `dola-interrupt-ticks`（型と時計）。本番のコードの `GetTickCount64` は 0 になったので、番人で `GetTickCount64` も最初から止める。
- **Downstream**: なし（以後、新しいコードは番人に従う）。

## Existing Spec Touchpoints

- **Extends**: なし（新しい境界）。
- **Adjacent**:
  - `tick-gate-adoption`（保留・区分 D）: 同じ `tick_wake.rs`・`tick_bridge.rs` の締め切りに触る＝同じ時に走らせない。
  - `present-emit-tail-latency`（区分 B）: `show.rs` まわりの所要時間の計測に触る＝同じ時に走らせない。
  - `exit_wait.rs`・`menu/trigger.rs`・ツールチップ・ドラッグを触る spec（`popup-menu-residue`・`shell-tooltip` など）とは、触るファイルを要件の段で照らす。

## Constraints

- 段は**据え置き**・区分 D（開発者の指定「低優先度」）。ウェーブへの組み入れは次の棚卸で決める。
- 時刻は正確に扱う。3 つ目の時計を作らない。外の crate は足さない。
- 1 ファイル 1,000 行の番人に触れない。
- 規模の見込み: M（8〜12 タスク）。
- 要件定義のモデル: Opus で足りる（付け替えが主・判断は番人の許す所の一覧と議題 2 つ）。

## 2026-12-03 棚卸㊼の再測定（main `75c968c7`）

- **前提の変化**: ✅ `compose-f16-precision` は「今」の読み取りに触らなかった（`presenter/timing.rs` は 1 行足しただけ・wintf の `render.rs` の読み取りもそのまま）。✅ `shiori4-api` は問い合わせの締め切りに `GetTickCount64` を新しく持ち込んだ＝本番で 2 か所（親の `crates/areka-shiori-client/src/host_inbox.rs` の 96 行・helper の `crates/areka-shiori-host/src/relay_host.rs` の 118 行）と、締め切りを決める `crates/areka-shiori-host-ipc/src/frames.rs` の `query_deadline`。締め切りの値は IPC の枠でプロセスをまたいで運ぶので、時計を替えるなら helper と親を一緒に替える（`QueryUnbiasedInterruptTimePrecise` も機械全体で同じ値）。Upstream の「本番のコードの `GetTickCount64` は 0」は古い。`parent_window.rs`（463 行）の `Instant::now` 2 か所はそのまま。helper（`areka-shiori-host`）は今は x64・arm64・i686 の 3 つ。PR#533 で `multi-ghost-runtime` が v0.2.0 に入った。`clippy.toml` はまだ無い。
- **触るファイル**（本番のもの）: 前回の 44 に `host_inbox.rs` を足して 45（13 の crate）。helper の側も入れるなら `relay_host.rs`・`frames.rs` と `areka-shiori-host` の `Cargo.toml` を足して 47（`dola` を足す crate が 7 つ）。前回の一覧（wintf 16・`areka-runtime` 7・`areka-session` 4・本体 8・`areka-input` 2・ほか各 1）は今の main でも当たる。上限の近く＝wintf の `ecs/window/command.rs` 945・`areka-session` の `ghost_switch.rs` 970（足す分は別のファイルへ）。ほかに新しい `clippy.toml`・6〜7 の `Cargo.toml`・`Cargo.lock`・`tech.md`。
- **規模**: 14〜18 タスク（プロセスをまたぐ締め切りの付け替えとその試験の分を足した）。20 を超えないので切らない。
- **先に要るもの**: 無い。同じウェーブに置けない相手（v0.2.0）＝`background-result-tick-wake`（`crates/areka-runtime/src/switch_assets.rs`・本体の `install/worker.rs`＝取る順はこの spec が先）・`multi-ghost-runtime`（`ghost_switch.rs`・`switch_assets.rs`・`frame/switch.rs`）・`tick-gate-adoption`（`tick_wake.rs`・World の `mod.rs`・`main.rs`）・`shiori4-com-retire`（`Cargo.lock` の席）・`windows-rs-migration`（全部）。`shiori4-host-requests`・`element-clipping-option`・`ghost-call`・`seriko-trigger-lottery-gaps`・`bottom-row-text-clip`・`balloon-webp-names` とは重ならない。版の外は前回のまま（`menu/trigger.rs` の `link-context-copy`・`menu-thumbnail-preview`、`exit_wait.rs` の `install-live-target-hazards`、ツールチップの `shell-tooltip`・`mouse-hover-event`、ドラッグの `window-snap`、`present-emit-tail-latency`）。
- **席**: `Cargo.lock` の席を使う（6〜7 の crate に `dola`）。emo-text に新しいファイルは足さない。
- **優先度の区分**: D（開発者「低優先度」・据え置き）。版は v0.2.0。
- **要件定義のモデル**: Opus（付け替えが主・時計と型は前例どおり・プロセスをまたぐ締め切りも両側の時計を同じに替えるだけで、新しい順の約束は作らない）。
- **分割の案**: 無し。
- **見つけた穴・古くなった記述**: Current State の一覧の `emo2_boot/` の道は全部 `crates/areka-runtime/src/` と `crates/areka-session/src/` へ移った。`ecs/pointer/`・`mouse_move.rs`・`com/wuc.rs`・helper の `shiori_proxy.rs`・`areka-shiori-client` の `job.rs`・`lifecycle.rs`・`process_host.rs`（今はテストの中だけ）は付け替えの相手でない。Approach の `spine_wait::wait_until_with` は今は `crates/areka-runtime/src/spine_wait.rs`。議題 2 は「32bit の補助」でなく「helper（x64・arm64・i686）と IPC の締め切り」になった＝`GetTickCount64` を番人で名指しで許すか、両側を割り込み時刻へ替えるか。最下層の `areka-sylphya` と helper の側に `dola`（serde・rand・interpolation を連れてくる）を持ち込むか、時刻の型だけを小さい crate へ分けるかは、要件の段の議題のまま。

## 申し送り（talk-thread-count-growth より）

- `crates/areka/src/perf_thread_report.rs` の「今」の読み取りは、`run` へ渡す `started`（`Instant::now()`）と `take_and_emit` の `started.elapsed()` の 2 か所だけになった。1 枚の組み立ては純関数 `compose_snapshot(snap, elapsed, process, reading)` に移り、経過は `Duration` で受け取る（時計を替えるときは `take_and_emit` の 1 行を差し替えれば済み、`compose_snapshot` とそのテストは触らなくてよい）。
- `take_and_emit` は名簿の読み出し（`wintf::ecs::world::thread_registry::read_cpu()`）をプロセスの CPU より先に読む順に変わった。経過を読む位置をこの 2 つの読み取りの前後のどこに置くかは、付け替えのときに決める論点として渡す（今は名簿の読み出しの後・プロセスの CPU の前）。

## `ghost-switch-balloon-fallback` からの申し送り
- `ghost_switch.rs` の `boot_into` は、段 `balloon` で起動の文脈から `roots` と `current.balloon` を一緒に取り出し、`resolve_balloon_or_last_resort(.., LastResort::Kept(..), ..)` を呼ぶ形になった（決まらなければ `failed("balloon", <理由の 1 行>)`）。ファイルは 970 行で上限 1,000 行に近い。段の並びを触るときは、この取り出しと失敗の腕を保つことが論点になる。
